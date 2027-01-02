use std::collections::BTreeMap;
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
    ".output",
    ".tanstack",
    ".lovable",
    ".agents",
    ".agent",
    ".turbo",
    ".cache",
    ".vercel",
    ".netlify",
    ".parcel-cache",
    ".pnpm-store",
    ".gradle",
    ".dart_tool",
    "__pycache__",
    ".venv",
    "venv",
    ".idea",
    ".vs",
    ".cargo",
    "bin",
    "obj",
    "coverage",
    "storybook-static",
    "playwright-report",
    "test-results",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapFormat {
    Tree,
    Flat,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoMapReport {
    pub root: String,
    pub max_depth: usize,
    pub total_dirs: usize,
    pub total_files: usize,
    pub truncated: bool,
    pub extensions: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OutlineSymbol {
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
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

// ---------------------------------------------------------------------------
// Scoped nested `.gitignore` matcher (works in multi-repo workspaces without root `.git`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum IgnorePattern {
    Exact(String),
    Suffix(String),
    Prefix(String),
    RelPath(String),
}

#[derive(Debug, Clone)]
struct IgnoreRule {
    base_dir: PathBuf,
    dir_only: bool,
    negated: bool,
    pattern: IgnorePattern,
}

impl IgnoreRule {
    fn parse(base_dir: &Path, raw: &str) -> Option<Self> {
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let negated = if let Some(rest) = line.strip_prefix('!') {
            line = rest.trim();
            true
        } else {
            false
        };
        if line.is_empty() {
            return None;
        }

        let dir_only = line.ends_with('/');
        let cleaned = line
            .trim_start_matches("./")
            .trim_start_matches('/')
            .trim_end_matches('/')
            .replace('\\', "/")
            .to_ascii_lowercase();
        if cleaned.is_empty() {
            return None;
        }

        let pattern = if cleaned.contains('/') {
            let stripped = cleaned.trim_start_matches("**/");
            IgnorePattern::RelPath(stripped.to_string())
        } else if let Some(suffix) = cleaned.strip_prefix('*') {
            if suffix.contains('*') || suffix.is_empty() {
                return None;
            }
            IgnorePattern::Suffix(suffix.to_string())
        } else if let Some(prefix) = cleaned.strip_suffix('*') {
            if prefix.contains('*') || prefix.is_empty() {
                return None;
            }
            IgnorePattern::Prefix(prefix.to_string())
        } else if cleaned.contains('*') {
            return None;
        } else {
            IgnorePattern::Exact(cleaned)
        };

        Some(Self {
            base_dir: base_dir.to_path_buf(),
            dir_only,
            negated,
            pattern,
        })
    }

    fn matches(&self, path: &Path, lower_name: &str, is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        match &self.pattern {
            IgnorePattern::Exact(name) => lower_name == name,
            IgnorePattern::Suffix(suffix) => lower_name.ends_with(suffix),
            IgnorePattern::Prefix(prefix) => lower_name.starts_with(prefix),
            IgnorePattern::RelPath(rel_pat) => {
                let Ok(rel) = path.strip_prefix(&self.base_dir) else {
                    return false;
                };
                let rel_norm = rel.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
                rel_norm == *rel_pat || rel_norm.starts_with(&format!("{rel_pat}/"))
            }
        }
    }
}

fn load_gitignore_rules_for_dir(dir: &Path) -> Vec<IgnoreRule> {
    let Ok(content) = fs::read_to_string(dir.join(".gitignore")) else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| IgnoreRule::parse(dir, line))
        .collect()
}

fn build_extra_exclude_rules(root: &Path, excludes: &[String]) -> Vec<IgnoreRule> {
    excludes
        .iter()
        .filter_map(|pat| IgnoreRule::parse(root, pat))
        .collect()
}

fn is_path_ignored(path: &Path, lower_name: &str, is_dir: bool, rules: &[IgnoreRule]) -> bool {
    if is_dir && IGNORED_DIRS.iter().any(|d| d.eq_ignore_ascii_case(lower_name)) {
        return true;
    }
    let mut ignored = false;
    for rule in rules {
        if rule.matches(path, lower_name, is_dir) {
            ignored = !rule.negated;
        }
    }
    ignored
}

/// Collects all non-ignored files in a workspace (recursively respecting nested `.gitignore`
/// files, `IGNORED_DIRS`, and optional `extra_excludes`) up to `max_files`.
pub(crate) fn collect_workspace_files(
    root: &Path,
    extra_excludes: &[String],
    max_files: usize,
) -> AppResult<Vec<PathBuf>> {
    let mut rules = build_extra_exclude_rules(root, extra_excludes);
    let mut files = Vec::new();

    fn walk_files(
        dir: &Path,
        rules: &mut Vec<IgnoreRule>,
        files: &mut Vec<PathBuf>,
        max_files: usize,
    ) {
        if files.len() >= max_files {
            return;
        }
        let prev_len = rules.len();
        rules.extend(load_gitignore_rules_for_dir(dir));

        let Ok(read_dir) = fs::read_dir(dir) else {
            rules.truncate(prev_len);
            return;
        };

        let mut children: Vec<(PathBuf, String, bool)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            if is_path_ignored(&path, &lower, is_dir, rules) {
                continue;
            }
            children.push((path, name, is_dir));
        }

        children.sort_by_key(|a| a.1.to_ascii_lowercase());

        for (path, _, is_dir) in children {
            if files.len() >= max_files {
                break;
            }
            if is_dir {
                walk_files(&path, rules, files, max_files);
            } else {
                files.push(path);
            }
        }

        rules.truncate(prev_len);
    }

    walk_files(root, &mut rules, &mut files, max_files);
    Ok(files)
}

// ---------------------------------------------------------------------------
// Repository Mapper (`map_repo` / `vellum-cli map`)
// ---------------------------------------------------------------------------

/// Builds a compact, nested-`.gitignore`-aware repository map (works in multi-repo workspaces
/// even when the parent root has no `.git`).
pub fn build_repo_map(
    root: &Path,
    max_depth: usize,
    max_entries: usize,
    format: MapFormat,
    extra_excludes: &[String],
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

    let mut rules = build_extra_exclude_rules(root, extra_excludes);
    let mut flat_entries = Vec::new();
    let mut tree_lines = Vec::new();
    let mut extensions: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_dirs = 0usize;
    let mut total_files = 0usize;
    let mut captured_count = 0usize;
    let mut truncated = false;

    #[allow(clippy::too_many_arguments)]
    fn walk(
        base: &Path,
        dir: &Path,
        depth: usize,
        max_depth: usize,
        max_entries: usize,
        format: MapFormat,
        rules: &mut Vec<IgnoreRule>,
        flat_entries: &mut Vec<String>,
        tree_lines: &mut Vec<String>,
        extensions: &mut BTreeMap<String, usize>,
        total_dirs: &mut usize,
        total_files: &mut usize,
        captured_count: &mut usize,
        truncated: &mut bool,
    ) {
        if depth > max_depth {
            return;
        }

        // Load nested `.gitignore` rules scoped to this directory and its subtree.
        let prev_len = rules.len();
        rules.extend(load_gitignore_rules_for_dir(dir));

        let Ok(read_dir) = fs::read_dir(dir) else {
            rules.truncate(prev_len);
            return;
        };

        let mut children: Vec<(PathBuf, String, bool)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();

            if is_path_ignored(&path, &lower, is_dir, rules) {
                continue;
            }
            children.push((path, name, is_dir));
        }

        children.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
        });

        let indent = "  ".repeat(depth.saturating_sub(1));

        for (path, name, is_dir) in children {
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

            if *captured_count < max_entries {
                *captured_count += 1;
                match format {
                    MapFormat::Tree => {
                        if is_dir {
                            tree_lines.push(format!("{indent}{name}/"));
                        } else {
                            tree_lines.push(format!("{indent}{name}"));
                        }
                    }
                    MapFormat::Flat => {
                        let rel = path
                            .strip_prefix(base)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        flat_entries.push(if is_dir { format!("{rel}/") } else { rel });
                    }
                }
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
                    format,
                    rules,
                    flat_entries,
                    tree_lines,
                    extensions,
                    total_dirs,
                    total_files,
                    captured_count,
                    truncated,
                );
            }
        }

        rules.truncate(prev_len);
    }

    walk(
        root,
        root,
        1,
        max_depth,
        max_entries,
        format,
        &mut rules,
        &mut flat_entries,
        &mut tree_lines,
        &mut extensions,
        &mut total_dirs,
        &mut total_files,
        &mut captured_count,
        &mut truncated,
    );

    Ok(RepoMapReport {
        root: root.to_string_lossy().into_owned(),
        max_depth,
        total_dirs,
        total_files,
        truncated,
        extensions,
        tree: (format == MapFormat::Tree).then(|| tree_lines.join("\n")),
        entries: (format == MapFormat::Flat).then_some(flat_entries),
    })
}

// ---------------------------------------------------------------------------
// Recursive Code Search (`search_code` / `vellum-cli search`)
// ---------------------------------------------------------------------------

/// Fast nested-`.gitignore`-aware recursive regex code search that never blocks on stdin.
pub fn search_code(
    root: &Path,
    pattern: &str,
    ignore_case: bool,
    max_matches: usize,
    extra_excludes: &[String],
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

    let mut rules = build_extra_exclude_rules(root, extra_excludes);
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
        rules: &mut Vec<IgnoreRule>,
        regex: &Regex,
        max_matches: usize,
        matches: &mut Vec<SearchMatch>,
        total_matches: &mut usize,
        truncated: &mut bool,
    ) {
        let prev_len = rules.len();
        rules.extend(load_gitignore_rules_for_dir(dir));

        let Ok(read_dir) = fs::read_dir(dir) else {
            rules.truncate(prev_len);
            return;
        };
        let mut children: Vec<(PathBuf, String, bool)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            if is_path_ignored(&path, &lower, is_dir, rules) {
                continue;
            }
            children.push((path, name, is_dir));
        }

        children.sort_by_key(|a| a.1.to_ascii_lowercase());

        for (path, _, is_dir) in children {
            if is_dir {
                walk_search(
                    base,
                    &path,
                    rules,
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

        rules.truncate(prev_len);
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
            &mut rules,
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

// ---------------------------------------------------------------------------
// File Line Slice (`read_slice` / `vellum-cli slice`)
// ---------------------------------------------------------------------------

/// Reads a bounded 1-indexed inclusive line slice from a text file (`start:end`).
pub fn slice_file_lines(
    path: &Path,
    start_line: usize,
    end_line: usize,
) -> AppResult<FileSliceReport> {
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

// ---------------------------------------------------------------------------
// File Outline (`read_outline` / `vellum-cli outline`)
// ---------------------------------------------------------------------------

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

fn regex_ps() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^\s*(function|filter|class)\s+([A-Za-z0-9_:-]+)")
            .expect("valid ps outline regex")
    })
}

fn regex_md_heading() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(#{1,3})\s+(.+)$").expect("valid md heading regex"))
}

/// Extracts top-level symbols, class methods, and handlers with 1-indexed line spans.
/// Uses native `tree-sitter` AST parsing for TypeScript/TSX, JavaScript/JSX, Rust, Python,
/// Go, CSS, and JSON, with clean regex fallback for PowerShell and Markdown.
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
    let total_lines = content.lines().count();

    if let Some(ast_lang) = crate::services::code_intel::detect_ast_language(path) {
        let extracted = crate::services::code_intel::extract_ast_symbols(ast_lang, &content)?;
        let symbols = extracted
            .into_iter()
            .map(|s| OutlineSymbol {
                kind: s.kind,
                name: s.name,
                parent: s.parent,
                line: s.start_line,
                end_line: Some(s.end_line),
                signature: s.signature,
            })
            .collect();
        return Ok(FileOutlineReport {
            path: path.to_string_lossy().into_owned(),
            language: ast_lang.as_str().to_string(),
            total_lines,
            symbols,
        });
    }

    // Fallback for PowerShell and Markdown
    let language = detect_language(path);
    let mut symbols = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let matched: Option<(String, String)> = match language {
            "powershell" => regex_ps()
                .captures(raw_line)
                .map(|c| (c[1].to_ascii_lowercase(), c[2].to_string())),
            "markdown" => regex_md_heading()
                .captures(raw_line)
                .map(|c| (format!("h{}", c[1].len()), c[2].trim().to_string())),
            _ => None,
        };
        if let Some((kind, name)) = matched {
            symbols.push(OutlineSymbol {
                kind,
                name,
                parent: None,
                line: line_no,
                end_line: None,
                signature: truncate_signature(trimmed),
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

fn truncate_signature(trimmed: &str) -> String {
    if trimmed.chars().count() > 110 {
        let short: String = trimmed.chars().take(107).collect();
        format!("{short}...")
    } else {
        trimmed.to_string()
    }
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
  vellum-cli map [pasta] [--max-depth N] [--max-entries N] [--format tree|flat] [--exclude PAT] [--json] [--pretty]\n\
                                      Mapa compacto respeitando .gitignore aninhados\n\
  vellum-cli search <regex> [pasta] [-i] [--max-matches N] [--exclude PAT] [--json] [--pretty]\n\
                                      Busca recursiva respeitando .gitignore aninhados (nunca trava em stdin)\n\
  vellum-cli outline <arquivo> [--json] [--pretty]\n\
                                      Extrai símbolos, métodos e spans exatos via tree-sitter AST\n\
  vellum-cli symbol <arquivo> <nome> [--context N] [--json] [--pretty]\n\
                                      Lê o corpo exato de uma função/método por nome (ex.: Classe.metodo)\n\
  vellum-cli compress <arquivo> [--min-body-lines N] [--json] [--pretty]\n\
                                      Retorna esqueleto AST sem corpos longos (estilo Repomix)\n\
  vellum-cli refs <simbolo> [pasta] [--max-results N] [--exclude PAT] [--json] [--pretty]\n\
                                      Busca definições, imports e usos entre arquivos (com cache AST)\n\
  vellum-cli smart-map [pasta] [--focus arquivo] [--max-tokens N] [--exclude PAT] [--json] [--pretty]\n\
                                      Mapa arquitetural com Personalized PageRank dentro do orçamento de tokens\n\
  vellum-cli slice <arquivo> <inicio>:<fim> [--json] [--pretty]\n\
                                      Lê apenas o trecho exato indicado pelo outline ou search\n\
  vellum-cli cache-clear              Limpa o cache incremental do índice AST (~/.config/vellum/cache/ast-index)\n\
  vellum-cli exec [--msvc] [--cwd DIR] -- <cmd> [args...]\n\
                                      Executa comando com ambiente MSVC + Cargo + shims auto-configurado\n\
  vellum-cli check [pasta] [--steps build,clippy,test] [--no-fail-fast] [--json] [--pretty]\n\
                                      Roda build/clippy/test auto-detectados com saída resumida (zero ruído)\n\
  vellum-cli self-deploy [--gui]      Compila vellum-cli (e opcionalmente vellum.exe) e atualiza o MCP local\n\
  vellum-cli mcp                      Inicia servidor MCP (11 tools JSON-RPC 2.0 via stdio — zero background)\n\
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

fn parse_repeated_flag(args: &[String], flag: &str) -> Vec<String> {
    args.windows(2)
        .filter(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .collect()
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
            let format = match parse_flag_value(rest, "--format").as_deref() {
                Some("flat") => MapFormat::Flat,
                _ => MapFormat::Tree,
            };
            let excludes = parse_repeated_flag(rest, "--exclude");

            let pos = positional_args(
                rest,
                &["--max-depth", "--max-entries", "--format", "--exclude"],
            );
            let root = pos
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = build_repo_map(&root, max_depth, max_entries, format, &excludes)?;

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
                if let Some(ref tree) = report.tree {
                    buf.push_str(tree);
                    buf.push('\n');
                } else if let Some(ref entries) = report.entries {
                    for entry in entries {
                        buf.push_str(&format!("  {entry}\n"));
                    }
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
            let excludes = parse_repeated_flag(rest, "--exclude");
            let pos = positional_args(rest, &["--max-matches", "--exclude"]);
            let pattern = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Informe o padrão: vellum-cli search <regex> [pasta] [--json]".to_string(),
                )
            })?;
            let root = pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

            let report = search_code(&root, pattern, ignore_case, max_matches, &excludes)?;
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
        "symbol" => {
            let context_lines = parse_flag_value(rest, "--context")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            let pos = positional_args(rest, &["--context"]);
            let file_arg = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Uso: vellum-cli symbol <arquivo> <simbolo> [--context N] [--json]".to_string(),
                )
            })?;
            let sym_arg = pos.get(1).copied().ok_or_else(|| {
                AppError::Validation("Informe o nome do símbolo (ex.: Classe.metodo).".to_string())
            })?;
            let report =
                crate::services::code_intel::read_symbol(Path::new(file_arg), sym_arg, context_lines)?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else if let Some(ref lines) = report.lines {
                let mut buf = format!("{} :: {}\n", report.path, report.query);
                for line in lines {
                    buf.push_str(&format!("{line}\n"));
                }
                write_stdout(&buf)?;
            } else {
                write_stdout_line(&format!(
                    "Símbolo '{}' {} ({} candidato(s)).",
                    report.query,
                    if report.ambiguous { "ambíguo" } else { "não encontrado" },
                    report.candidates.len()
                ))?;
            }
            Ok(())
        }
        "compress" => {
            let min_lines = parse_flag_value(rest, "--min-body-lines")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(4);
            let pos = positional_args(rest, &["--min-body-lines"]);
            let file_arg = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Uso: vellum-cli compress <arquivo> [--min-body-lines N] [--json]".to_string(),
                )
            })?;
            let report =
                crate::services::code_intel::read_compressed(Path::new(file_arg), min_lines)?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                write_stdout(&format!(
                    "// {} ({} -> {} linhas, -{}%, {} blocos colapsados)\n{}\n",
                    report.path,
                    report.original_lines,
                    report.compressed_lines,
                    report.saved_pct,
                    report.elided_blocks,
                    report.content
                ))?;
            }
            Ok(())
        }
        "refs" => {
            let max_results = parse_flag_value(rest, "--max-results")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(100);
            let excludes = parse_repeated_flag(rest, "--exclude");
            let pos = positional_args(rest, &["--max-results", "--exclude"]);
            let sym_arg = pos.first().copied().ok_or_else(|| {
                AppError::Validation(
                    "Uso: vellum-cli refs <simbolo> [pasta] [--max-results N] [--json]".to_string(),
                )
            })?;
            let root = pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = crate::services::code_intel::find_references(
                &root,
                sym_arg,
                max_results,
                &excludes,
            )?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                let mut buf = format!(
                    "Referências '{}': {} total ({} def, {} reexp, {} imp, {} ref | cache hits: {})\n",
                    report.symbol,
                    report.total_matches,
                    report.definitions,
                    report.reexports,
                    report.imports,
                    report.references,
                    report.cache_hits
                );
                for m in &report.matches {
                    buf.push_str(&format!("[{:^10}] {}:{} {}\n", m.kind, m.file, m.line, m.text));
                }
                write_stdout(&buf)?;
            }
            Ok(())
        }
        "smart-map" => {
            let max_tokens = parse_flag_value(rest, "--max-tokens")
                .and_then(|v| v.parse::<usize>().ok());
            let include_scores = rest.iter().any(|a| a == "--include-scores");
            let focus = parse_repeated_flag(rest, "--focus");
            let excludes = parse_repeated_flag(rest, "--exclude");
            let pos = positional_args(rest, &["--max-tokens", "--focus", "--exclude"]);
            let root = pos
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = crate::services::code_intel::smart_map(
                &root,
                &focus,
                max_tokens,
                include_scores,
                &excludes,
            )?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                write_stdout(&format!(
                    "SmartMap ({}/{} arquivos, ~{}/{} tokens, cache hits: {})\n{}\n",
                    report.included_files,
                    report.indexed_files,
                    report.estimated_tokens,
                    report.max_tokens,
                    report.cache_hits,
                    report.map
                ))?;
            }
            Ok(())
        }
        "cache-clear" => {
            let removed = crate::services::code_intel::clear_ast_cache()?;
            if as_json {
                write_stdout_line(&serialize_json(&serde_json::json!({ "removed": removed }), pretty)?)?;
            } else {
                write_stdout_line(&format!("Cache AST limpo ({removed} arquivo(s) removido(s))."))?;
            }
            Ok(())
        }
        "self-deploy" => {
            let include_gui = rest.iter().any(|a| a == "--gui");
            let pos = positional_args(rest, &[]);
            let root = pos
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = crate::services::dev_runner::run_self_deploy(&root, include_gui)?;
            if as_json {
                write_stdout_line(&serialize_json(&report, pretty)?)?;
            } else {
                write_stdout_line(&format!(
                    "Deploy concluído em {:.1}s -> {} (gui: {})",
                    report.duration_ms as f64 / 1000.0,
                    report.cli_deployed_path,
                    if report.gui_built { "sim" } else { "não" }
                ))?;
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
    if sub == "exec" {
        let mut force_msvc = false;
        let mut cwd: Option<PathBuf> = None;
        let mut cmd_start = None;
        let mut i = 0;
        while i < rest.len() {
            match rest[i].as_str() {
                "--" => {
                    cmd_start = Some(i + 1);
                    break;
                }
                "--msvc" => {
                    force_msvc = true;
                    i += 1;
                }
                "--cwd" => {
                    if let Some(val) = rest.get(i + 1) {
                        cwd = Some(PathBuf::from(val));
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                other if !other.starts_with('-') => {
                    cmd_start = Some(i);
                    break;
                }
                _ => i += 1,
            }
        }
        let Some(start) = cmd_start.filter(|&idx| idx < rest.len()) else {
            let _ = writeln!(
                io::stderr(),
                "Uso: vellum-cli exec [--msvc] [--cwd DIR] -- <comando> [args...]"
            );
            return 1;
        };
        let program = &rest[start];
        let cmd_args = &rest[start + 1..];
        return match crate::services::dev_runner::run_exec_command(
            cwd.as_deref(),
            force_msvc,
            program,
            cmd_args,
        ) {
            Ok(code) => code,
            Err(err) => {
                let _ = writeln!(io::stderr(), "Erro [{}]: {}", err.code(), err);
                1
            }
        };
    }

    if sub == "check" {
        let as_json = rest.iter().any(|a| a == "--json");
        let pretty = rest.iter().any(|a| a == "--pretty");
        let fail_fast = !rest.iter().any(|a| a == "--no-fail-fast");
        let steps: Vec<String> = parse_flag_value(rest, "--steps")
            .map(|raw| {
                raw.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let pos = positional_args(rest, &["--steps"]);
        let root = pos
            .first()
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        return match crate::services::dev_runner::run_project_check(&root, &steps, fail_fast) {
            Ok(report) => {
                if as_json {
                    if let Ok(s) = serialize_json(&report, pretty) {
                        let _ = write_stdout_line(&s);
                    }
                } else {
                    let _ = write_stdout_line(
                        &crate::services::dev_runner::format_project_check_text(&report),
                    );
                }
                if report.passed { 0 } else { 1 }
            }
            Err(err) => {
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
        };
    }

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
    fn build_repo_map_respects_nested_gitignore_multi_repo_and_excludes() {
        let dir = temp_dir("multi-repo-map");
        // Parent workspace has NO .git or .gitignore — only subprojects do!
        fs::create_dir_all(dir.join("sub-a/src")).unwrap();
        fs::create_dir_all(dir.join("sub-a/.output/public")).unwrap();
        fs::create_dir_all(dir.join("sub-a/generated")).unwrap();
        fs::create_dir_all(dir.join(".agents/skills")).unwrap();
        fs::create_dir_all(dir.join("sub-b/custom_skip")).unwrap();

        fs::write(dir.join("sub-a/.gitignore"), "generated/\n*.log\n").unwrap();
        fs::write(dir.join("sub-a/src/index.ts"), "export const x = 1;\n").unwrap();
        fs::write(dir.join("sub-a/debug.log"), "noise").unwrap();
        fs::write(dir.join("sub-a/.output/public/app.js"), "compiled").unwrap();
        fs::write(dir.join("sub-a/generated/schema.ts"), "gen").unwrap();
        fs::write(dir.join(".agents/skills/font.ttf"), "font").unwrap();
        fs::write(dir.join("sub-b/custom_skip/a.ts"), "skip").unwrap();
        fs::write(dir.join("sub-b/keep.ts"), "keep").unwrap();

        let excludes = vec!["custom_skip/".to_string()];
        let flat = build_repo_map(&dir, 4, 200, MapFormat::Flat, &excludes).unwrap();
        let entries = flat.entries.unwrap();

        assert!(entries.iter().any(|p| p == "sub-a/src/index.ts"));
        assert!(entries.iter().any(|p| p == "sub-b/keep.ts"));
        assert!(!entries.iter().any(|p| p.contains(".output")));
        assert!(!entries.iter().any(|p| p.contains(".agents")));
        assert!(!entries.iter().any(|p| p.contains("generated")));
        assert!(!entries.iter().any(|p| p.contains("debug.log")));
        assert!(!entries.iter().any(|p| p.contains("custom_skip")));

        let tree_rep = build_repo_map(&dir, 4, 200, MapFormat::Tree, &excludes).unwrap();
        let tree = tree_rep.tree.unwrap();
        assert!(tree.contains("sub-a/\n"));
        assert!(tree.contains("    index.ts"));
        assert!(tree_rep.entries.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_code_respects_nested_gitignore_and_excludes() {
        let dir = temp_dir("search");
        fs::create_dir_all(dir.join("sub/src")).unwrap();
        fs::create_dir_all(dir.join("sub/ignored_gen")).unwrap();

        fs::write(dir.join("sub/.gitignore"), "ignored_gen/\n").unwrap();
        fs::write(
            dir.join("sub/src/app.rs"),
            "fn alpha() {}\nfn atomic_write_utf8() {}\n",
        )
        .unwrap();
        fs::write(
            dir.join("sub/ignored_gen/dup.rs"),
            "fn atomic_write_utf8() {}\n",
        )
        .unwrap();

        let res = search_code(&dir, "atomic_write_utf8", false, 50, &[]).unwrap();
        assert_eq!(res.total_matches, 1);
        assert_eq!(res.matches[0].file, "sub/src/app.rs");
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
    fn extract_file_outline_handles_ts_imports_class_methods_and_classification() {
        let dir = temp_dir("outline-ts");

        let ts_file = dir.join("Repo.tsx");
        fs::write(
            &ts_file,
            concat!(
                "import {\n",
                "  type Cents,\n",
                "  type LocalDate,\n",
                "} from './types';\n",
                "\n",
                "export type PlanId = string;\n",
                "export const PAYMENT_METHOD_LABELS: Record<string, string> = {\n",
                "  pix: 'PIX',\n",
                "};\n",
                "export const appRouter = createBrowserRouter([]);\n",
                "export const isToothFDI = (n: number) => n > 10;\n",
                "export const PlanCard: React.FC<{ id: string }> = ({ id }) => {\n",
                "  const handleApprove = async () => {};\n",
                "  return null;\n",
                "};\n",
                "\n",
                "export class InMemoryTreatmentPlansRepository {\n",
                "  constructor(private seed: number) {}\n",
                "  async approvePlan(id: PlanId): Promise<void> {\n",
                "    if (id) {\n",
                "      return;\n",
                "    }\n",
                "  }\n",
                "  private updateDraftPlan(id: PlanId) {}\n",
                "}\n",
            ),
        )
        .unwrap();

        let ts = extract_file_outline(&ts_file).unwrap();
        let summary: Vec<(&str, &str)> = ts
            .symbols
            .iter()
            .map(|s| (s.kind.as_str(), s.name.as_str()))
            .collect();

        // Must NOT contain inline imported types
        assert!(!summary.iter().any(|(_, n)| *n == "Cents" || *n == "LocalDate"));
        // Accurate declarations & classifications
        assert!(summary.contains(&("type", "PlanId")));
        assert!(summary.contains(&("const", "PAYMENT_METHOD_LABELS")));
        assert!(summary.contains(&("const", "appRouter")));
        assert!(summary.contains(&("fn", "isToothFDI")));
        assert!(summary.contains(&("component", "PlanCard")));
        assert!(summary.contains(&("fn", "handleApprove")));
        // Class + methods (and NOT `if`!)
        assert!(summary.contains(&("class", "InMemoryTreatmentPlansRepository")));
        assert!(summary.contains(&("method", "constructor")));
        assert!(summary.contains(&("method", "approvePlan")));
        assert!(summary.contains(&("method", "updateDraftPlan")));
        assert!(!summary.iter().any(|(_, n)| *n == "if"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_file_outline_handles_rust_and_powershell() {
        let dir = temp_dir("outline-rs");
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
        assert_eq!(rs.symbols[1].kind, "fn");

        let ps_file = dir.join("helper.ps1");
        fs::write(&ps_file, "function Invoke-CachedInit {\n  param()\n}\n").unwrap();
        let ps = extract_file_outline(&ps_file).unwrap();
        assert_eq!(ps.language, "powershell");
        assert_eq!(ps.symbols[0].name, "Invoke-CachedInit");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn try_run_cli_returns_none_without_args() {
        let args = vec!["vellum.exe".to_string()];
        assert_eq!(try_run_cli(&args), None);
    }
}
