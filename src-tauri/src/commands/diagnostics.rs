use std::process::Command;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::AppResult;
use crate::services::config_store;
use crate::services::diagnostics::{
    generate_ai_agent_guide, run_diagnostics, EnvironmentDiagnostics,
};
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
