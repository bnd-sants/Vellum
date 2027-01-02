use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::model::catalog::default_catalog;
use crate::providers::ProviderRegistry;
use crate::services::config_store;
use crate::services::diagnostics::{generate_ai_agent_guide, run_diagnostics};

const MAX_READ_BYTES: u64 = 2 * 1024 * 1024;
const DEFAULT_MAP_DEPTH: usize = 4;
const DEFAULT_MAP_ENTRIES: usize = 300;
const DEFAULT_MAX_MATCHES: usize = 100;
const MAX_SLICE_LINES: usize = 400;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".svelte-kit",
    "__pycache__",
    ".venv",
    "venv",
    ".idea",
    ".vs",
    ".cargo",
    "bin",
    "obj",
    "coverage",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoMapReport {
    pub root: String,
    pub max_depth: usize,
    pub total_dirs: usize,
    pub total_files: usize,
    pub truncated: bool,
    pub extensions: BTreeMap<String, usize>,
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OutlineSymbol {
    pub kind: String,
    pub name: String,
    pub line: usize,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileOutlineReport {
    pub path: String,
    pub language: String,
    pub total_lines: usize,
    pub symbols: Vec<OutlineSymbol>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchMatch {
    pub file: String,
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CodeSearchReport {
    pub root: String,
    pub pattern: String,
    pub total_matches: usize,
    pub truncated: bool,
    pub matches: Vec<SearchMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileSliceReport {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub total_lines: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliToolReport {
    pub provider: String,
    pub total_catalog: usize,
    pub installed_count: usize,
    pub tools: Vec<CliToolRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliToolRow {
    pub id: String,
    pub binary: String,
    pub category: String,
    pub managed_by_default: bool,
    pub ai_recommended: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub source: Option<String>,
}

/// Collects catalog and live installation statuses for CLI & MCP tools.
pub fn collect_tools_report(provider_override: Option<String>) -> AppResult<CliToolReport> {
    let cfg = config_store::load_config()?;
    let provider_id = provider_override.unwrap_or_else(|| cfg.active_provider.clone());
    let registry = ProviderRegistry::default_registry();
    let provider = registry.get(&provider_id).ok_or_else(|| {
        AppError::NotFound(format!("Provider '{provider_id}' não encontrado."))
    })?;
    let catalog = default_catalog();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::Other(format!("Erro ao inicializar runtime CLI: {e}")))?;
    let statuses = rt.block_on(provider.list_statuses(&catalog))?;

    let rows: Vec<CliToolRow> = catalog
        .iter()
        .map(|spec| {
            let st = statuses.iter().find(|s| s.id == spec.id);
            CliToolRow {
                id: spec.id.clone(),
                binary: spec.binary_name.clone(),
                category: spec.category.clone(),
                managed_by_default: spec.managed_by_default,
                ai_recommended: spec.ai_recommended,
                installed: st.is_some_and(|s| s.installed),
                version: st.and_then(|s| s.installed_version.clone()),
                source: st.and_then(|s| s.source.clone()),
            }
        })
        .collect();

    let installed_count = rows.iter().filter(|r| r.installed).count();
    Ok(CliToolReport {
        provider: provider_id,
        total_catalog: rows.len(),
        installed_count,
        tools: rows,
    })
}

/// Writes to stdout safely without panicking on `BrokenPipe` (e.g. `| Select-Object -First 15`).
fn write_stdout(text: &str) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    match handle.write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

fn write_stdout_line(text: &str) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    let res = handle
        .write_all(text.as_bytes())
        .and_then(|()| handle.write_all(b"\n"));
    match res {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

fn serialize_json<T: Serialize>(value: &T, pretty: bool) -> AppResult<String> {
    if pretty {
        Ok(serde_json::to_string_pretty(value)?)
    } else {
        Ok(serde_json::to_string(value)?)
    }
}

/// On Windows GUI builds (`vellum.exe`), attaches to the parent console only when stdout
/// is not already redirected to a pipe or file. For `vellum-cli.exe` (console subsystem),
/// this is skipped completely.
#[cfg(windows)]
fn attach_parent_console_if_needed() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const FILE_TYPE_UNKNOWN: u32 = 0;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> isize;
        fn GetFileType(hFile: isize) -> u32;
        fn AttachConsole(dwProcessId: u32) -> i32;
    }

    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle == 0 || handle == -1 || GetFileType(handle) == FILE_TYPE_UNKNOWN {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console_if_needed() {}

fn read_root_gitignore_names(root: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(content) = fs::read_to_string(root.join(".gitignore")) else {
        return names;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('!')
            || trimmed.contains('*')
        {
            continue;
        }
        let cleaned = trimmed.trim_start_matches('/').trim_end_matches('/');
        if !cleaned.is_empty() && !cleaned.contains('/') {
            names.insert(cleaned.to_ascii_lowercase());
        }
    }
    names
}

fn is_ignored_dir(lower_name: &str, gitignore_names: &HashSet<String>) -> bool {
    IGNORED_DIRS
        .iter()
        .any(|d| d.eq_ignore_ascii_case(lower_name))
        || gitignore_names.contains(lower_name)
}

/// Builds a compact, `.gitignore`-aware repository map for fast human/AI navigation.
pub fn build_repo_map(
    root: &Path,
    max_depth: usize,
    max_entries: usize,
) -> AppResult<RepoMapReport> {
    if !root.exists() {
        return Err(AppError::NotFound(format!(
            "Diretório não encontrado: {}",
            root.display()
        )));
    }
    if !root.is_dir() {
        return Err(AppError::Validation(format!(
            "O caminho '{}' não é um diretório.",
            root.display()
        )));
    }

    let gitignore_names = read_root_gitignore_names(root);
    let mut entries = Vec::new();
    let mut extensions: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_dirs = 0usize;
    let mut total_files = 0usize;
    let mut truncated = false;

    #[allow(clippy::too_many_arguments)]
    fn walk(
        base: &Path,
        dir: &Path,
        depth: usize,
        max_depth: usize,
        max_entries: usize,
        gitignore_names: &HashSet<String>,
        entries: &mut Vec<String>,
        extensions: &mut BTreeMap<String, usize>,
        total_dirs: &mut usize,
        total_files: &mut usize,
        truncated: &mut bool,
    ) {
        if depth > max_depth {
            return;
        }
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };

        let mut children: Vec<(PathBuf, bool)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();

            if is_dir && is_ignored_dir(&lower, gitignore_names) {
                continue;
            }
            if !is_dir && gitignore_names.contains(&lower) {
                continue;
            }

            children.push((path, is_dir));
        }

        children.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| {
                a.0.to_string_lossy()
                    .to_ascii_lowercase()
                    .cmp(&b.0.to_string_lossy().to_ascii_lowercase())
            })
        });

        for (path, is_dir) in children {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");

            if is_dir {
                *total_dirs += 1;
            } else {
                *total_files += 1;
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| format!(".{}", e.to_ascii_lowercase()))
                    .unwrap_or_else(|| "(sem ext)".to_string());
                *extensions.entry(ext).or_insert(0) += 1;
            }

            if entries.len() < max_entries {
                entries.push(if is_dir { format!("{rel}/") } else { rel });
            } else {
                *truncated = true;
            }

            if is_dir && depth < max_depth {
                walk(
                    base,
                    &path,
                    depth + 1,
                    max_depth,
                    max_entries,
                    gitignore_names,
                    entries,
                    extensions,
                    total_dirs,
                    total_files,
                    truncated,
                );
            }
        }
    }

    walk(
        root,
        root,
        1,
        max_depth,
        max_entries,
        &gitignore_names,
        &mut entries,
        &mut extensions,
        &mut total_dirs,
        &mut total_files,
        &mut truncated,
    );

    Ok(RepoMapReport {
        root: root.to_string_lossy().into_owned(),
        max_depth,
        total_dirs,
        total_files,
        truncated,
        extensions,
        entries,
    })
}

/// Fast `.gitignore`-aware recursive regex code search that never blocks on stdin.
pub fn search_code(
    root: &Path,
    pattern: &str,
    ignore_case: bool,
    max_matches: usize,
) -> AppResult<CodeSearchReport> {
    if pattern.trim().is_empty() {
        return Err(AppError::Validation(
            "Informe um padrão de busca não vazio.".to_string(),
        ));
    }
    if !root.exists() {
        return Err(AppError::NotFound(format!(
            "Caminho não encontrado: {}",
            root.display()
        )));
    }

    let regex = RegexBuilder::new(pattern)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| AppError::Validation(format!("Regex inválido '{pattern}': {e}")))?;

    let gitignore_names = if root.is_dir() {
        read_root_gitignore_names(root)
    } else {
        HashSet::new()
    };

    let mut matches = Vec::new();
    let mut total_matches = 0usize;
    let mut truncated = false;

    fn search_file(
        base: &Path,
        file_path: &Path,
        regex: &Regex,
        max_matches: usize,
        matches: &mut Vec<SearchMatch>,
        total_matches: &mut usize,
        truncated: &mut bool,
    ) {
        let Ok(meta) = fs::metadata(file_path) else {
            return;
        };
        if !meta.is_file() || meta.len() > MAX_READ_BYTES {
            return;
        }
        let Ok(bytes) = fs::read(file_path) else {
            return;
        };
        if bytes.iter().take(4096).any(|&b| b == 0) {
            return;
        }
        let content = String::from_utf8_lossy(&bytes);
        let rel = file_path
            .strip_prefix(base)
            .unwrap_or(file_path)
            .to_string_lossy()
            .replace('\\', "/");

        for (idx, raw_line) in content.lines().enumerate() {
            if regex.is_match(raw_line) {
                *total_matches += 1;
                if matches.len() < max_matches {
                    let trimmed = raw_line.trim();
                    let text = if trimmed.chars().count() > 140 {
                        let short: String = trimmed.chars().take(137).collect();
                        format!("{short}...")
                    } else {
                        trimmed.to_string()
                    };
                    matches.push(SearchMatch {
                        file: rel.clone(),
                        line: idx + 1,
                        text,
                    });
                } else {
                    *truncated = true;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_search(
        base: &Path,
        dir: &Path,
        gitignore_names: &HashSet<String>,
        regex: &Regex,
        max_matches: usize,
        matches: &mut Vec<SearchMatch>,
        total_matches: &mut usize,
        truncated: &mut bool,
    ) {
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<(PathBuf, bool)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let lower = item.file_name().to_string_lossy().to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            if is_dir && is_ignored_dir(&lower, gitignore_names) {
                continue;
            }
            if !is_dir && gitignore_names.contains(&lower) {
                continue;
            }
            children.push((path, is_dir));
        }

        children.sort_by(|a, b| {
            a.0.to_string_lossy()
                .to_ascii_lowercase()
                .cmp(&b.0.to_string_lossy().to_ascii_lowercase())
        });

        for (path, is_dir) in children {
            if is_dir {
                walk_search(
                    base,
                    &path,
                    gitignore_names,
                    regex,
                    max_matches,
                    matches,
                    total_matches,
                    truncated,
                );
            } else {
                search_file(
                    base,
                    &path,
                    regex,
                    max_matches,
                    matches,
                    total_matches,
                    truncated,
                );
            }
        }
    }

    if root.is_file() {
        let base = root.parent().unwrap_or(Path::new("."));
        search_file(
            base,
            root,
            &regex,
            max_matches,
            &mut matches,
            &mut total_matches,
            &mut truncated,
        );
    } else {
        walk_search(
            root,
            root,
            &gitignore_names,
            &regex,
            max_matches,
            &mut matches,
            &mut total_matches,
            &mut truncated,
        );
    }

    Ok(CodeSearchReport {
        root: root.to_string_lossy().into_owned(),
        pattern: pattern.to_string(),
        total_matches,
        truncated,
        matches,
    })
}

/// Reads a bounded 1-indexed inclusive line slice from a text file (`start:end`).
pub fn slice_file_lines(path: &Path, start_line: usize, end_line: usize) -> AppResult<FileSliceReport> {
    if start_line == 0 || end_line < start_line {
        return Err(AppError::Validation(
            "Intervalo inválido. Use formato 1-indexado '<inicio>:<fim>' (ex.: 40:95).".to_string(),
        ));
    }
    if end_line - start_line + 1 > MAX_SLICE_LINES {
        return Err(AppError::Validation(format!(
            "Intervalo excede o limite de {MAX_SLICE_LINES} linhas por slice."
        )));
    }
    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "Arquivo não encontrado: {}",
            path.display()
        )));
    }
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(AppError::Validation(format!(
            "O caminho '{}' não é um arquivo.",
            path.display()
        )));
    }
    if meta.len() > MAX_READ_BYTES {
        return Err(AppError::Validation(format!(
            "Arquivo excede o limite de {} MB para leitura.",
            MAX_READ_BYTES / (1024 * 1024)
        )));
    }

    let bytes = fs::read(path)?;
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return Err(AppError::Validation(
            "Arquivo binário não suportado para slice.".to_string(),
        ));
    }

    let content = String::from_utf8_lossy(&bytes);
    let all_lines: Vec<&str> = content.lines().collect();
    let total_lines = all_lines.len();
    let clamped_start = start_line.min(total_lines.max(1));
    let clamped_end = end_line.min(total_lines);

    let mut lines = Vec::new();
    if total_lines > 0 && clamped_start <= clamped_end {
        for (idx, line) in all_lines[clamped_start - 1..clamped_end].iter().enumerate() {
            let line_no = clamped_start + idx;
            lines.push(format!("{line_no}: {line}"));
        }
    }

    Ok(FileSliceReport {
        path: path.to_string_lossy().into_owned(),
        start_line: clamped_start,
        end_line: clamped_end,
        total_lines,
        lines,
    })
}

fn parse_line_range(spec: &str) -> AppResult<(usize, usize)> {
    let (a, b) = spec
        .split_once(':')
        .or_else(|| spec.split_once('-'))
        .ok_or_else(|| {
            AppError::Validation(format!(
                "Intervalo inválido '{spec}'. Use '<inicio>:<fim>' (ex.: 1:60)."
            ))
        })?;
    let start = a
        .trim()
        .parse::<usize>()
        .map_err(|_| AppError::Validation(format!("Linha inicial inválida em '{spec}'.")))?;
    let end = b
        .trim()
        .parse::<usize>()
        .map_err(|_| AppError::Validation(format!("Linha final inválida em '{spec}'.")))?;
    Ok((start, end))
}

fn detect_language(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("rs") => "rust",
        Some("ts" | "tsx" | "mts" | "cts") => "typescript",
        Some("js" | "jsx" | "mjs" | "cjs") => "javascript",
        Some("py") => "python",
        Some("ps1" | "psm1" | "psd1") => "powershell",
        Some("go") => "go",
        Some("css" | "scss") => "css",
        Some("md") => "markdown",
        _ => "text",
    }
}

fn regex_rust() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(fn|struct|enum|trait|mod|type|const|impl(?:<[^>]*>)?)\s+([A-Za-z_][A-Za-z0-9_:<>]*)",
        )
        .expect("valid rust outline regex")
    })
}

fn regex_ts() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*(?:export\s+(?:default\s+)?)?(?:async\s+)?(function|class|interface|type|enum)\s+([A-Za-z_$][A-Za-z0-9_$]*)",
        )
        .expect("valid ts outline regex")
    })
}

fn regex_ts_export_const() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*export\s+const\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*(?::[^=]+)?=\s*(?:async\s+)?(?:\(|[A-Za-z0-9_]+\s*=>|\{)",
        )
        .expect("valid ts export const outline regex")
    })
}

/// Captures named React/TS arrow functions and `useCallback` handlers inside components
/// (e.g. `const handleApply = async (...) => {` or `const buildSnippet = (`) while skipping
/// plain state hooks and trivial variables.
fn regex_ts_local_fn() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*const\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*(?::[^=]+)?=\s*(?:useCallback\(\s*)?(?:async\s+)?\([^)]*\)\s*(?::[^=]+)?=>",
        )
        .expect("valid ts local fn regex")
    })
}

fn regex_py() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*(?:async\s+)?(def|class)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid py outline regex")
    })
}

fn regex_ps() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^\s*(function|filter|class)\s+([A-Za-z0-9_:-]+)")
            .expect("valid ps outline regex")
    })
}

fn regex_go() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*(?:(func)\s+(?:\([^)]+\)\s+)?([A-Za-z_][A-Za-z0-9_]*)|(type)\s+([A-Za-z_][A-Za-z0-9_]*)\s+(?:struct|interface))",
        )
        .expect("valid go outline regex")
    })
}

fn regex_md_heading() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(#{1,3})\s+(.+)$").expect("valid md heading regex"))
}

/// Extracts top-level and structural symbols with 1-indexed line numbers so AI agents
/// can inspect a file's skeleton before reading targeted slices.
pub fn extract_file_outline(path: &Path) -> AppResult<FileOutlineReport> {
    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "Arquivo não encontrado: {}",
            path.display()
        )));
    }
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(AppError::Validation(format!(
            "O caminho '{}' não é um arquivo.",
            path.display()
        )));
    }
    if meta.len() > MAX_READ_BYTES {
        return Err(AppError::Validation(format!(
            "Arquivo excede o limite de {} MB para outline.",
            MAX_READ_BYTES / (1024 * 1024)
        )));
    }

    let bytes = fs::read(path)?;
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return Err(AppError::Validation(
            "Arquivo binário não suportado para outline.".to_string(),
        ));
    }

    let content = String::from_utf8_lossy(&bytes);
    let language = detect_language(path);
    let mut symbols = Vec::new();
    let mut total_lines = 0usize;

    for (idx, raw_line) in content.lines().enumerate() {
        total_lines = idx + 1;
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let matched: Option<(String, String)> = match language {
            "rust" => regex_rust().captures(raw_line).map(|c| {
                let kind = c[1].split('<').next().unwrap_or(&c[1]).to_string();
                (kind, c[2].to_string())
            }),
            "typescript" | "javascript" => regex_ts()
                .captures(raw_line)
                .map(|c| (c[1].to_string(), c[2].to_string()))
                .or_else(|| {
                    regex_ts_export_const()
                        .captures(raw_line)
                        .map(|c| ("component".to_string(), c[1].to_string()))
                })
                .or_else(|| {
                    regex_ts_local_fn()
                        .captures(raw_line)
                        .map(|c| ("fn".to_string(), c[1].to_string()))
                }),
            "python" => regex_py()
                .captures(raw_line)
                .map(|c| (c[1].to_string(), c[2].to_string())),
            "powershell" => regex_ps()
                .captures(raw_line)
                .map(|c| (c[1].to_ascii_lowercase(), c[2].to_string())),
            "go" => regex_go().captures(raw_line).and_then(|c| {
                if let (Some(k), Some(n)) = (c.get(1), c.get(2)) {
                    Some((k.as_str().to_string(), n.as_str().to_string()))
                } else if let (Some(k), Some(n)) = (c.get(3), c.get(4)) {
                    Some((k.as_str().to_string(), n.as_str().to_string()))
                } else {
                    None
                }
            }),
            "markdown" => regex_md_heading()
                .captures(raw_line)
                .map(|c| (format!("h{}", c[1].len()), c[2].trim().to_string())),
            _ => None,
        };

        if let Some((kind, name)) = matched {
            let signature = if trimmed.chars().count() > 110 {
                let short: String = trimmed.chars().take(107).collect();
                format!("{short}...")
            } else {
                trimmed.to_string()
            };
            symbols.push(OutlineSymbol {
                kind,
                name,
                line: line_no,
                signature,
            });
        }
    }

    Ok(FileOutlineReport {
        path: path.to_string_lossy().into_owned(),
        language: language.to_string(),
        total_lines,
        symbols,
    })
}

fn print_help() -> io::Result<()> {
    write_stdout_line(&format!(
        "Vellum CLI v{} — Hub PowerShell & Auxiliar AI-Ready (Windows)\n\
\n\
USO (use vellum-cli para execução síncrona em terminal/agentes de IA):\n\
  vellum-cli doctor [--json] [--pretty]\n\
                                      Diagnóstico do ambiente, PATH e Kit IA (pwsh -NoProfile)\n\
  vellum-cli tools [--provider ID] [--json] [--pretty]\n\
                                      Lista catálogo, versões instaladas e status do provider\n\
  vellum-cli guide                    Gera snippet AGENTS.md / CLAUDE.md com as CLIs ativas\n\
  vellum-cli map [pasta] [--max-depth N] [--max-entries N] [--json] [--pretty]\n\
                                      Mapa compacto do repositório respeitando .gitignore\n\
  vellum-cli search <regex> [pasta] [-i] [--max-matches N] [--json] [--pretty]\n\
                                      Busca recursiva respeitando .gitignore (nunca trava em stdin)\n\
  vellum-cli outline <arquivo> [--json] [--pretty]\n\
                                      Extrai símbolos/funções/handlers com número de linha exato\n\
  vellum-cli slice <arquivo> <inicio>:<fim> [--json] [--pretty]\n\
                                      Lê apenas o trecho exato indicado pelo outline ou search\n\
  vellum-cli mcp                      Inicia servidor MCP (JSON-RPC 2.0 via stdio — zero background)\n\
  vellum-cli --version                Exibe a versão do Vellum\n\
  vellum-cli --help                   Exibe esta ajuda",
        env!("CARGO_PKG_VERSION")
    ))
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn positional_args<'a>(args: &'a [String], value_flags: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if value_flags.iter().any(|f| f == arg) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        out.push(arg.as_str());
    }
    out
}

fn run_cli_subcommand(sub: &str, rest: &[String]) -> AppResult<()> {
    let as_json = rest.iter().any(|a| a == "--json");
    let pretty = rest.iter().any(|a| a == "--pretty");

    match sub {
        "help" | "--help" | "-h" => {
            print_help()?;
            Ok(())
        }
        "version" | "--version" | "-V" => {
            if as_json {
                let payload = serde_json::json!({
                    "name": "vellum",
                    "version": env!("CARGO_PKG_VERSION")
                });
                write_stdout_line(&serialize_json(&payload, pretty)?)?;
            } else {
                write_stdout_line(&format!("vellum {}", env!("CARGO_PKG_VERSION")))?;
            }
            Ok(())
        }
        "doctor" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            if as_json {
                write_stdout_line(&serialize_json(&diag, pretty)?)?;
            } else {
                let mut buf = format!("Vellum Doctor — v{}\n", env!("CARGO_PKG_VERSION"));
                for chk in &diag.checks {
                    buf.push_str(&format!(
                        "[{:^7}] {} — {}\n",
                        chk.status.to_uppercase(),
                        chk.label,
                        chk.detail
                    ));
                }
                buf.push_str(&format!(
                    "AI-Ready (pwsh -NoProfile): {}/{} ({})\n",
                    diag.ai_ready_binaries.len(),
                    diag.ai_ready_binaries.len() + diag.ai_missing_binaries.len(),
                    diag.ai_ready_binaries.join(", ")
                ));
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "guide" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            write_stdout(&generate_ai_agent_guide(&diag))?;
            Ok(())
        }
        "tools" => {
            let report = collect_tools_report(parse_flag_value(rest, "--provider"))?;

            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "Vellum Tools ({}) — {}/{} instaladas\n",
                    report.provider, report.installed_count, report.total_catalog
                );
                for row in &report.tools {
                    let mark = if row.installed { "OK " } else { "---" };
                    let ai = if row.ai_recommended { "[IA]" } else { "    " };
                    buf.push_str(&format!(
                        "  [{mark}] {ai} {:<10} ({:<8}) {}\n",
                        row.id,
                        row.binary,
                        row.version.as_deref().unwrap_or("não instalada")
                    ));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "map" => {
            let max_depth = parse_flag_value(rest, "--max-depth")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(DEFAULT_MAP_DEPTH);
            let max_entries = parse_flag_value(rest, "--max-entries")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(DEFAULT_MAP_ENTRIES);

            let pos = positional_args(rest, &["--max-depth", "--max-entries"]);
            let root = pos
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = build_repo_map(&root, max_depth, max_entries)?;

            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "Mapa: {} ({} pastas, {} arquivos{})\n",
                    report.root,
                    report.total_dirs,
                    report.total_files,
                    if report.truncated { ", truncado" } else { "" }
                );
                for entry in &report.entries {
                    buf.push_str(&format!("  {entry}\n"));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "search" => {
            let ignore_case = rest.iter().any(|a| a == "-i" || a == "--ignore-case");
            let max_matches = parse_flag_value(rest, "--max-matches")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(DEFAULT_MAX_MATCHES);
            let pos = positional_args(rest, &["--max-matches"]);
            let pattern = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Informe o padrão: vellum-cli search <regex> [pasta] [--json]".to_string(),
                )
            })?;
            let root = pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

            let report = search_code(&root, pattern, ignore_case, max_matches)?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "Busca '{}': {} ocorrência(s){}\n",
                    report.pattern,
                    report.total_matches,
                    if report.truncated { " (truncado)" } else { "" }
                );
                for m in &report.matches {
                    buf.push_str(&format!("{}:{}: {}\n", m.file, m.line, m.text));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "outline" => {
            let pos = positional_args(rest, &[]);
            let file_arg = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Informe o caminho do arquivo: vellum-cli outline <arquivo> [--json]"
                        .to_string(),
                )
            })?;
            let report = extract_file_outline(Path::new(file_arg))?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "{} ({}, {} linhas, {} símbolos)\n",
                    report.path,
                    report.language,
                    report.total_lines,
                    report.symbols.len()
                );
                for sym in &report.symbols {
                    buf.push_str(&format!(
                        "  L{:<4} {:<10} {}\n",
                        sym.line, sym.kind, sym.signature
                    ));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "slice" => {
            let pos = positional_args(rest, &[]);
            let file_arg = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Uso: vellum-cli slice <arquivo> <inicio>:<fim> [--json]".to_string(),
                )
            })?;
            let range_arg = pos.get(1).copied().ok_or_else(|| {
                AppError::Validation(
                    "Informe o intervalo '<inicio>:<fim>' (ex.: 40:95).".to_string(),
                )
            })?;
            let (start_line, end_line) = parse_line_range(range_arg)?;
            let report = slice_file_lines(Path::new(file_arg), start_line, end_line)?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "{} (linhas {}-{} de {})\n",
                    report.path, report.start_line, report.end_line, report.total_lines
                );
                for line in &report.lines {
                    buf.push_str(&format!("{line}\n"));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "mcp" => {
            crate::services::mcp::run_mcp_stdio()?;
            Ok(())
        }
        other => Err(AppError::Validation(format!(
            "Subcomando desconhecido: '{other}'. Use 'vellum-cli --help' para ver os comandos disponíveis."
        ))),
    }
}

/// Entry point for the dedicated console binary (`vellum-cli.exe`).
pub fn run_cli_console(args: &[String]) -> i32 {
    let sub = args.get(1).map(String::as_str).unwrap_or("--help");
    let rest = if args.len() > 2 { &args[2..] } else { &[] };
    execute_and_report(sub, rest)
}

/// Entry point for the GUI binary (`vellum.exe`) when CLI arguments are passed directly.
/// Returns `None` when no CLI subcommand was passed so the desktop Hub launches normally.
pub fn try_run_cli(args: &[String]) -> Option<i32> {
    if args.len() <= 1 {
        return None;
    }
    attach_parent_console_if_needed();
    Some(execute_and_report(args[1].as_str(), &args[2..]))
}

fn execute_and_report(sub: &str, rest: &[String]) -> i32 {
    match run_cli_subcommand(sub, rest) {
        Ok(()) => 0,
        Err(err) => {
            let as_json = rest.iter().any(|a| a == "--json");
            if as_json {
                let payload = serde_json::json!({
                    "error": true,
                    "code": err.code(),
                    "message": err.to_string()
                });
                let _ = writeln!(io::stderr(), "{payload}");
            } else {
                let _ = writeln!(io::stderr(), "Erro [{}]: {}", err.code(), err);
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-cli-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn build_repo_map_ignores_noisy_dirs_and_respects_gitignore() {
        let dir = temp_dir("map");
        fs::write(dir.join(".gitignore"), "ignored_local/\nsecret.log\n").unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
        fs::create_dir_all(dir.join("target/debug")).unwrap();
        fs::create_dir_all(dir.join("ignored_local")).unwrap();

        fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        fs::write(dir.join("node_modules/pkg/index.js"), "x").unwrap();
        fs::write(dir.join("target/debug/app.exe"), "x").unwrap();
        fs::write(dir.join("ignored_local/a.txt"), "x").unwrap();
        fs::write(dir.join("secret.log"), "x").unwrap();

        let report = build_repo_map(&dir, 4, 100).unwrap();

        assert!(report.entries.iter().any(|p| p == "src/"));
        assert!(report.entries.iter().any(|p| p == "src/main.rs"));
        assert!(!report.entries.iter().any(|p| p.contains("node_modules")));
        assert!(!report.entries.iter().any(|p| p.contains("target")));
        assert!(!report.entries.iter().any(|p| p.contains("ignored_local")));
        assert!(!report.entries.iter().any(|p| p.contains("secret.log")));
        assert_eq!(report.extensions.get(".rs"), Some(&1));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_code_finds_matches_and_skips_ignored_dirs() {
        let dir = temp_dir("search");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("node_modules/lib")).unwrap();

        fs::write(
            dir.join("src/app.rs"),
            "fn alpha() {}\nfn atomic_write_utf8() {}\n",
        )
        .unwrap();
        fs::write(
            dir.join("node_modules/lib/dup.rs"),
            "fn atomic_write_utf8() {}\n",
        )
        .unwrap();

        let res = search_code(&dir, "atomic_write_utf8", false, 50).unwrap();
        assert_eq!(res.total_matches, 1);
        assert_eq!(res.matches[0].file, "src/app.rs");
        assert_eq!(res.matches[0].line, 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slice_file_lines_returns_exact_range() {
        let dir = temp_dir("slice");
        let file = dir.join("demo.txt");
        fs::write(&file, "line one\nline two\nline three\nline four\n").unwrap();

        let res = slice_file_lines(&file, 2, 3).unwrap();
        assert_eq!(res.total_lines, 4);
        assert_eq!(res.lines, vec!["2: line two", "3: line three"]);
        assert!(slice_file_lines(&file, 0, 2).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_file_outline_handles_rust_react_handlers_and_powershell() {
        let dir = temp_dir("outline");

        let rs_file = dir.join("sample.rs");
        fs::write(
            &rs_file,
            "pub struct Hub {\n  x: i32,\n}\n\npub async fn start_hub() {}\n",
        )
        .unwrap();
        let rs = extract_file_outline(&rs_file).unwrap();
        assert_eq!(rs.language, "rust");
        assert_eq!(rs.symbols.len(), 2);
        assert_eq!(rs.symbols[0].kind, "struct");
        assert_eq!(rs.symbols[0].name, "Hub");
        assert_eq!(rs.symbols[1].kind, "fn");
        assert_eq!(rs.symbols[1].line, 5);

        let ts_file = dir.join("App.tsx");
        fs::write(
            &ts_file,
            "export interface Props { a: string }\nexport const Demo = () => {\n  const handleClick = async (id: string) => {\n    return id;\n  };\n  return null;\n};\n",
        )
        .unwrap();
        let ts = extract_file_outline(&ts_file).unwrap();
        assert_eq!(ts.language, "typescript");
        assert_eq!(ts.symbols.len(), 3);
        assert_eq!(ts.symbols[0].name, "Props");
        assert_eq!(ts.symbols[1].name, "Demo");
        assert_eq!(ts.symbols[2].name, "handleClick");
        assert_eq!(ts.symbols[2].line, 3);

        let ps_file = dir.join("helper.ps1");
        fs::write(&ps_file, "function Invoke-CachedInit {\n  param()\n}\n").unwrap();
        let ps = extract_file_outline(&ps_file).unwrap();
        assert_eq!(ps.language, "powershell");
        assert_eq!(ps.symbols.len(), 1);
        assert_eq!(ps.symbols[0].name, "Invoke-CachedInit");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn try_run_cli_returns_none_without_args() {
        let args = vec!["vellum.exe".to_string()];
        assert_eq!(try_run_cli(&args), None);
    }
}
