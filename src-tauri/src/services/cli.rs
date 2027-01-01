use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::model::catalog::default_catalog;
use crate::providers::ProviderRegistry;
use crate::services::config_store;
use crate::services::diagnostics::{generate_ai_agent_guide, run_diagnostics};

const MAX_OUTLINE_BYTES: u64 = 2 * 1024 * 1024;
const DEFAULT_MAP_DEPTH: usize = 4;
const DEFAULT_MAP_ENTRIES: usize = 300;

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
pub struct RepoMapEntry {
    pub path: String,
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoMapReport {
    pub root: String,
    pub max_depth: usize,
    pub total_dirs: usize,
    pub total_files: usize,
    pub truncated: bool,
    pub extensions: BTreeMap<String, usize>,
    pub entries: Vec<RepoMapEntry>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CliToolReport {
    provider: String,
    total_catalog: usize,
    installed_count: usize,
    tools: Vec<CliToolRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CliToolRow {
    id: String,
    binary: String,
    category: String,
    managed_by_default: bool,
    ai_recommended: bool,
    installed: bool,
    version: Option<String>,
    source: Option<String>,
}

/// On Windows release builds (`windows_subsystem = "windows"`), attaches to the parent
/// terminal console **only** when stdout is not already redirected to a pipe or file.
/// This keeps GUI launches windowless while allowing both interactive CLI output and
/// captured AI agent subprocess pipes to work cleanly.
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
        entries: &mut Vec<RepoMapEntry>,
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

        let mut children: Vec<(PathBuf, bool, u64)> = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();

            if is_dir
                && (IGNORED_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&lower))
                    || gitignore_names.contains(&lower))
            {
                continue;
            }
            if !is_dir && gitignore_names.contains(&lower) {
                continue;
            }

            children.push((path, is_dir, if is_dir { 0 } else { meta.len() }));
        }

        // Directories first, then alphabetical by lowercase path.
        children.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| {
                a.0.to_string_lossy()
                    .to_ascii_lowercase()
                    .cmp(&b.0.to_string_lossy().to_ascii_lowercase())
            })
        });

        for (path, is_dir, size_bytes) in children {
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
                entries.push(RepoMapEntry {
                    path: if is_dir { format!("{rel}/") } else { rel },
                    is_dir,
                    size_bytes: if is_dir { None } else { Some(size_bytes) },
                });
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

fn regex_ts_const() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*export\s+const\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*(?::[^=]+)?=\s*(?:async\s+)?(?:\(|[A-Za-z0-9_]+\s*=>|\{)",
        )
        .expect("valid ts const outline regex")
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
/// can inspect a file's skeleton before reading full file contents.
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
    if meta.len() > MAX_OUTLINE_BYTES {
        return Err(AppError::Validation(format!(
            "Arquivo excede o limite de {} MB para outline.",
            MAX_OUTLINE_BYTES / (1024 * 1024)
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
                    regex_ts_const()
                        .captures(raw_line)
                        .map(|c| ("const".to_string(), c[1].to_string()))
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

fn print_help() {
    println!(
        "Vellum CLI v{} — Hub PowerShell & Auxiliar AI-Ready (Windows)\n\
\n\
USO:\n\
  vellum                          Abre a interface gráfica do Hub\n\
  vellum doctor [--json]          Diagnóstico do ambiente, PATH e Kit IA (pwsh -NoProfile)\n\
  vellum tools [--provider ID] [--json]\n\
                                  Lista catálogo, versões instaladas e status do provider\n\
  vellum guide                    Gera snippet AGENTS.md / CLAUDE.md com as CLIs ativas\n\
  vellum map [pasta] [--max-depth N] [--max-entries N] [--json]\n\
                                  Mapa enxuto do repositório respeitando .gitignore\n\
  vellum outline <arquivo> [--json]\n\
                                  Extrai símbolos/assinaturas com número de linha exato\n\
  vellum --version                Exibe a versão do Vellum\n\
  vellum --help                   Exibe esta ajuda",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn run_cli_subcommand(sub: &str, rest: &[String]) -> AppResult<()> {
    let as_json = rest.iter().any(|a| a == "--json");

    match sub {
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "version" | "--version" | "-V" => {
            if as_json {
                println!(
                    "{}",
                    serde_json::json!({
                        "name": "vellum",
                        "version": env!("CARGO_PKG_VERSION")
                    })
                );
            } else {
                println!("vellum {}", env!("CARGO_PKG_VERSION"));
            }
            Ok(())
        }
        "doctor" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            if as_json {
                println!("{}", serde_json::to_string_pretty(&diag)?);
            } else {
                println!("Vellum Doctor — v{}", env!("CARGO_PKG_VERSION"));
                for chk in &diag.checks {
                    println!("[{:^7}] {} — {}", chk.status.to_uppercase(), chk.label, chk.detail);
                }
                println!(
                    "AI-Ready (pwsh -NoProfile): {}/{} ({})",
                    diag.ai_ready_binaries.len(),
                    diag.ai_ready_binaries.len() + diag.ai_missing_binaries.len(),
                    diag.ai_ready_binaries.join(", ")
                );
            }
            Ok(())
        }
        "guide" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            print!("{}", generate_ai_agent_guide(&diag));
            Ok(())
        }
        "tools" => {
            let cfg = config_store::load_config()?;
            let provider_id =
                parse_flag_value(rest, "--provider").unwrap_or_else(|| cfg.active_provider.clone());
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
            let report = CliToolReport {
                provider: provider_id,
                total_catalog: rows.len(),
                installed_count,
                tools: rows,
            };

            if as_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Vellum Tools ({}) — {}/{} instaladas",
                    report.provider, report.installed_count, report.total_catalog
                );
                for row in &report.tools {
                    let mark = if row.installed { "OK " } else { "---" };
                    let ai = if row.ai_recommended { "[IA]" } else { "    " };
                    println!(
                        "  [{mark}] {ai} {:<10} ({:<8}) {}",
                        row.id,
                        row.binary,
                        row.version.as_deref().unwrap_or("não instalada")
                    );
                }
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

            let mut target: Option<&str> = None;
            let mut skip_next = false;
            for arg in rest {
                if skip_next {
                    skip_next = false;
                    continue;
                }
                if arg == "--max-depth" || arg == "--max-entries" {
                    skip_next = true;
                    continue;
                }
                if arg.starts_with('-') {
                    continue;
                }
                target = Some(arg.as_str());
                break;
            }

            let root = target
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let report = build_repo_map(&root, max_depth, max_entries)?;

            if as_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Mapa: {} ({} pastas, {} arquivos{})",
                    report.root,
                    report.total_dirs,
                    report.total_files,
                    if report.truncated { ", truncado" } else { "" }
                );
                for entry in &report.entries {
                    println!("  {}", entry.path);
                }
            }
            Ok(())
        }
        "outline" => {
            let file_arg = rest
                .iter()
                .find(|a| !a.starts_with('-'))
                .ok_or_else(|| {
                    AppError::Validation(
                        "Informe o caminho do arquivo: vellum outline <arquivo> [--json]"
                            .to_string(),
                    )
                })?;
            let report = extract_file_outline(Path::new(file_arg))?;
            if as_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "{} ({}, {} linhas, {} símbolos)",
                    report.path,
                    report.language,
                    report.total_lines,
                    report.symbols.len()
                );
                for sym in &report.symbols {
                    println!("  L{:<4} {:<10} {}", sym.line, sym.kind, sym.signature);
                }
            }
            Ok(())
        }
        other => Err(AppError::Validation(format!(
            "Subcomando desconhecido: '{other}'. Use 'vellum --help' para ver os comandos disponíveis."
        ))),
    }
}

/// Checks CLI arguments before starting the Tauri GUI.
/// Returns `None` when no CLI subcommand was passed so the desktop Hub launches normally.
pub fn try_run_cli(args: &[String]) -> Option<i32> {
    if args.len() <= 1 {
        return None;
    }

    attach_parent_console_if_needed();

    let sub = args[1].as_str();
    let rest = &args[2..];
    match run_cli_subcommand(sub, rest) {
        Ok(()) => Some(0),
        Err(err) => {
            let as_json = rest.iter().any(|a| a == "--json");
            if as_json {
                let payload = serde_json::json!({
                    "error": true,
                    "code": err.code(),
                    "message": err.to_string()
                });
                eprintln!("{payload}");
            } else {
                eprintln!("Erro [{}]: {}", err.code(), err);
            }
            Some(1)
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
        let paths: Vec<&str> = report.entries.iter().map(|e| e.path.as_str()).collect();

        assert!(paths.contains(&"src/"));
        assert!(paths.contains(&"src/main.rs"));
        assert!(!paths.iter().any(|p| p.contains("node_modules")));
        assert!(!paths.iter().any(|p| p.contains("target")));
        assert!(!paths.iter().any(|p| p.contains("ignored_local")));
        assert!(!paths.iter().any(|p| p.contains("secret.log")));
        assert_eq!(report.extensions.get(".rs"), Some(&1));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_file_outline_handles_rust_ts_python_and_powershell() {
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
        assert_eq!(rs.symbols[0].line, 1);
        assert_eq!(rs.symbols[1].kind, "fn");
        assert_eq!(rs.symbols[1].name, "start_hub");
        assert_eq!(rs.symbols[1].line, 5);

        let ts_file = dir.join("App.tsx");
        fs::write(
            &ts_file,
            "export interface Props { a: string }\nexport const Demo = () => null;\nexport function runApp() {}\n",
        )
        .unwrap();
        let ts = extract_file_outline(&ts_file).unwrap();
        assert_eq!(ts.language, "typescript");
        assert_eq!(ts.symbols.len(), 3);
        assert_eq!(ts.symbols[0].name, "Props");
        assert_eq!(ts.symbols[1].name, "Demo");
        assert_eq!(ts.symbols[2].name, "runApp");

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
