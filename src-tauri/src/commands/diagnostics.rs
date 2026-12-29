use tauri::State;

use crate::error::AppResult;
use crate::services::config_store;
use crate::services::diagnostics::{run_diagnostics, EnvironmentDiagnostics};
use crate::AppState;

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
