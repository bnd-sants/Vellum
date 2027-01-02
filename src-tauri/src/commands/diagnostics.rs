use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::services::app_update::{check_for_app_update, AppUpdateReport};
use crate::services::config_store::{self, ConfigHealthReport};
use crate::services::diagnostics::{
    generate_ai_agent_guide, run_diagnostics, EnvironmentDiagnostics,
};
use crate::services::fs_util::atomic_write_utf8;
use crate::AppState;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Startup timing snapshot comparing bare `pwsh -NoProfile` against loading the user profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootTimingReport {
    pub no_profile_ms: u64,
    pub with_profile_ms: u64,
    pub profile_overhead_ms: u64,
    pub status: String, // "fast" | "moderate" | "slow"
}

fn measure_pwsh_ms(with_profile: bool) -> AppResult<u64> {
    let mut cmd = Command::new("pwsh");
    if with_profile {
        cmd.args(["-Command", "exit"]);
    } else {
        cmd.args(["-NoProfile", "-Command", "exit"]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let start = Instant::now();
    let _ = cmd.output()?;
    Ok(start.elapsed().as_millis() as u64)
}

#[tauri::command]
pub async fn measure_boot_time() -> AppResult<BootTimingReport> {
    tokio::task::spawn_blocking(|| {
        let no_profile_ms = measure_pwsh_ms(false)?;
        let with_profile_ms = measure_pwsh_ms(true)?;
        let profile_overhead_ms = with_profile_ms.saturating_sub(no_profile_ms);
        let status = if profile_overhead_ms <= 250 {
            "fast"
        } else if profile_overhead_ms <= 700 {
            "moderate"
        } else {
            "slow"
        }
        .to_string();
        Ok(BootTimingReport {
            no_profile_ms,
            with_profile_ms,
            profile_overhead_ms,
            status,
        })
    })
    .await
    .map_err(|e| crate::error::AppError::Other(format!("Falha ao medir inicialização: {e}")))?
}

#[tauri::command]
pub async fn get_diagnostics(state: State<'_, AppState>) -> AppResult<EnvironmentDiagnostics> {
    let cfg = {
        let _guard = state.config_lock.lock().await;
        config_store::load_config()?
    };
    tokio::task::spawn_blocking(move || run_diagnostics(&cfg))
        .await
        .map_err(|e| crate::error::AppError::Other(format!("Falha no diagnóstico: {e}")))?
}

#[tauri::command]
pub fn get_backups_dir() -> AppResult<String> {
    Ok(config_store::backups_dir()?.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn get_ai_agent_guide(state: State<'_, AppState>) -> AppResult<String> {
    let cfg = {
        let _guard = state.config_lock.lock().await;
        config_store::load_config()?
    };
    tokio::task::spawn_blocking(move || {
        let diag = run_diagnostics(&cfg)?;
        Ok(generate_ai_agent_guide(&diag))
    })
    .await
    .map_err(|e| crate::error::AppError::Other(format!("Falha ao gerar guia de IA: {e}")))?
}

/// Resolves the companion `vellum-cli.exe` path alongside the running Vellum binary
/// so the Diagnostics screen can generate a copy-pasteable MCP configuration snippet.
#[tauri::command]
pub fn get_cli_executable_path() -> AppResult<String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let companion = dir.join("vellum-cli.exe");
            if companion.exists() {
                return Ok(companion.to_string_lossy().into_owned());
            }
            return Ok(companion.to_string_lossy().into_owned());
        }
    }
    Ok("vellum-cli.exe".to_string())
}

#[tauri::command]
pub fn get_ast_cache_stats() -> AppResult<crate::services::code_intel::AstCacheStats> {
    crate::services::code_intel::get_ast_cache_stats()
}

#[tauri::command]
pub fn clear_ast_cache() -> AppResult<usize> {
    crate::services::code_intel::clear_ast_cache()
}

/// Checks GitHub Releases on demand (never in background) for a newer Vellum release.
#[tauri::command]
pub async fn check_app_update(include_prereleases: Option<bool>) -> AppResult<AppUpdateReport> {
    check_for_app_update(include_prereleases.unwrap_or(true)).await
}

/// Inspects `vellum.toml` schema version, legacy migrations, encoding, and unknown TOML keys.
#[tauri::command]
pub async fn get_config_health(state: State<'_, AppState>) -> AppResult<ConfigHealthReport> {
    let _guard = state.config_lock.lock().await;
    config_store::inspect_config_health()
}

const VELLUM_GLOBAL_RULE_MARKER: &str = "# Vellum Code Intelligence (Global Rule)";

const VELLUM_GLOBAL_RULE_CONTENT: &str = concat!(
    "---\n",
    "description: Prefer Vellum MCP AST Code Intelligence tools for source code exploration across all workspaces.\n",
    "---\n\n",
    "# Vellum Code Intelligence (Global Rule)\n\n",
    "When the `vellum` MCP server is available, prefer its AST Code Intelligence tools over raw full-file reads or ad-hoc shell searches whenever exploring or analyzing source code (`ts`, `tsx`, `js`, `jsx`, `rs`, `py`, `go`, `ps1`, etc.):\n\n",
    "1. **Map architecture first:**\n",
    "   - Use `smart_map` (Personalized PageRank AST RepoMap; pass `focus_files` when working on specific files, `max_tokens: 1500`–`2500`) to locate the most central files and symbols quickly.\n",
    "   - Use `map_repo` when you need the directory layout (respects nested `.gitignore` in multi-repo workspaces).\n",
    "2. **Inspect file structure & contracts in batch:**\n",
    "   - Use `read_compressed` (preserves imports, types, interfaces, and signatures while eliding long bodies) or `read_outline` (exact symbol line spans).\n",
    "   - Whenever inspecting multiple files, batch them in a single call using `paths: [...]` (up to 15 files in `read_compressed`, 20 in `read_outline`; pass `compact: true` on large `read_outline` batches to omit signatures and stay inline).\n",
    "3. **Read exact implementations in batch:**\n",
    "   - Use `read_symbol` with `targets: [{ path, symbol, context_lines? }, ...]` (up to 20 symbols in one call) or `read_slice` with `slices: [{ path, start_line, end_line }, ...]` (up to 15 ranges).\n",
    "4. **Trace references & search cleanly:**\n",
    "   - Use `find_references` for AST-accurate cross-file usages (`def`, `reexport`, `import`, `ref` — ignores strings and comments).\n",
    "   - Use `search_code` for fast nested-`.gitignore`-aware regex search.\n",
    "5. **Run build/lint/tests cleanly on Windows:**\n",
    "   - Prefer `project_check` (MCP) or `vellum-cli check [path]` to run `build`/`typecheck`/`clippy`/`test` with automatic Windows MSVC (`vcvars64.bat`) + Cargo PATH setup and noise-filtered output.\n",
    "   - When running custom Rust/C++/Tauri commands in shell, wrap with `vellum-cli exec -- <cmd>` instead of hand-writing `vcvars64.bat` boilerplate.\n",
    "6. **Keep payloads compact:**\n",
    "   - Default output is already compact plain text (`output: \"text\"`). Only pass `output: \"json\"` when structured JSON is strictly needed.\n",
    "   - Rely on `instructions.md` for Vellum's tool signatures before opening individual tool schema `.json` files.\n\n",
    "## When to use built-in `read_file`\n",
    "Keep using built-in `read_file` for non-code assets (images, PDFs, spreadsheets, media), small config/markdown/JSON/SQL/env files, or when you need exact raw bytes immediately before an `edit_file` call.\n"
);

/// Current local integration state for Antigravity MCP + Global Rule.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpSetupStatus {
    pub cli_deployed: bool,
    pub cli_path: String,
    pub mcp_configured: bool,
    pub mcp_config_path: String,
    pub global_rule_installed: bool,
    pub global_rule_path: String,
}

fn resolve_mcp_paths() -> AppResult<(PathBuf, PathBuf, PathBuf)> {
    let home = dirs::home_dir()
        .ok_or_else(|| AppError::Other("Não foi possível resolver o diretório HOME.".to_string()))?;
    let cli_target = config_store::vellum_dir()?.join("bin").join("vellum-cli.exe");
    let mcp_config = home.join(".gemini").join("config").join("mcp_config.json");
    let global_rule = home.join(".gemini").join("GEMINI.md");
    Ok((cli_target, mcp_config, global_rule))
}

fn read_mcp_setup_status_inner() -> AppResult<McpSetupStatus> {
    let (cli_target, mcp_config, global_rule) = resolve_mcp_paths()?;
    let cli_deployed = cli_target.is_file();

    let mcp_configured = fs::read_to_string(&mcp_config)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("mcpServers").and_then(|m| m.get("vellum")).cloned())
        .is_some();

    let global_rule_installed = fs::read_to_string(&global_rule)
        .map(|s| s.contains(VELLUM_GLOBAL_RULE_MARKER))
        .unwrap_or(false);

    Ok(McpSetupStatus {
        cli_deployed,
        cli_path: cli_target.to_string_lossy().into_owned(),
        mcp_configured,
        mcp_config_path: mcp_config.to_string_lossy().into_owned(),
        global_rule_installed,
        global_rule_path: global_rule.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub fn get_mcp_setup_status() -> AppResult<McpSetupStatus> {
    read_mcp_setup_status_inner()
}

/// Deploys companion `vellum-cli.exe` to `~/.config/vellum/bin/vellum-cli.exe` (rename-swap safe),
/// merges `mcpServers.vellum` into `~/.gemini/config/mcp_config.json` preserving existing servers,
/// and optionally installs/updates `~/.gemini/GEMINI.md` global rule.
#[tauri::command]
pub fn install_antigravity_mcp_setup(install_global_rule: Option<bool>) -> AppResult<McpSetupStatus> {
    let (cli_target, mcp_config, global_rule) = resolve_mcp_paths()?;

    // 1. Deploy companion vellum-cli.exe if present beside the running executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let companion = dir.join("vellum-cli.exe");
            if companion.is_file() && companion != cli_target {
                if let Some(parent) = cli_target.parent() {
                    fs::create_dir_all(parent)?;
                    if let Ok(entries) = fs::read_dir(parent) {
                        for entry in entries.flatten() {
                            let name = entry.file_name().to_string_lossy().into_owned();
                            if name.starts_with("vellum-cli.old") && name.ends_with(".exe") {
                                let _ = fs::remove_file(entry.path());
                            }
                        }
                    }
                }
                if cli_target.exists() {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0);
                    let old_path = cli_target.with_file_name(format!("vellum-cli.old-{stamp}.exe"));
                    let _ = fs::rename(&cli_target, &old_path);
                }
                fs::copy(&companion, &cli_target)?;
            }
        }
    }

    let resolved_cli = if cli_target.is_file() {
        cli_target.to_string_lossy().into_owned()
    } else {
        get_cli_executable_path()?
    };

    // 2. Safely merge `mcpServers.vellum` into `~/.gemini/config/mcp_config.json`
    let mut root_val: Value = if mcp_config.is_file() {
        let existing = fs::read_to_string(&mcp_config)?;
        serde_json::from_str(&existing).map_err(|e| {
            AppError::InvalidFormat(format!(
                "O arquivo {} contém JSON inválido e não foi sobrescrito: {e}",
                mcp_config.display()
            ))
        })?
    } else {
        json!({ "mcpServers": {} })
    };

    let root_obj = root_val.as_object_mut().ok_or_else(|| {
        AppError::InvalidFormat("mcp_config.json precisa ter um objeto JSON na raiz.".to_string())
    })?;
    let servers = root_obj
        .entry("mcpServers".to_string())
        .or_insert_with(|| json!({}));
    let servers_obj = servers.as_object_mut().ok_or_else(|| {
        AppError::InvalidFormat("O campo 'mcpServers' em mcp_config.json deve ser um objeto.".to_string())
    })?;
    servers_obj.insert(
        "vellum".to_string(),
        json!({
            "command": resolved_cli,
            "args": ["mcp"]
        }),
    );

    let serialized = serde_json::to_string_pretty(&root_val)?;
    atomic_write_utf8(&mcp_config, &format!("{serialized}\n"))?;

    // 3. Optionally install/update `~/.gemini/GEMINI.md` global rule without clobbering unrelated rules
    if install_global_rule.unwrap_or(true) {
        if global_rule.is_file() {
            let existing = fs::read_to_string(&global_rule)?;
            if existing.contains(VELLUM_GLOBAL_RULE_MARKER) {
                if existing.trim_start().starts_with("---") && existing.contains("Prefer Vellum MCP AST") {
                    atomic_write_utf8(&global_rule, VELLUM_GLOBAL_RULE_CONTENT)?;
                }
            } else {
                let appended = format!(
                    "{}\n\n{}",
                    existing.trim_end(),
                    VELLUM_GLOBAL_RULE_CONTENT
                        .split_once(VELLUM_GLOBAL_RULE_MARKER)
                        .map(|(_, rest)| format!("{VELLUM_GLOBAL_RULE_MARKER}{rest}"))
                        .unwrap_or_else(|| VELLUM_GLOBAL_RULE_CONTENT.to_string())
                );
                atomic_write_utf8(&global_rule, &appended)?;
            }
        } else {
            atomic_write_utf8(&global_rule, VELLUM_GLOBAL_RULE_CONTENT)?;
        }
    }

    read_mcp_setup_status_inner()
}
