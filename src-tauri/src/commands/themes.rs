use tauri::State;

use crate::error::AppResult;
use crate::model::theme::{builtin_themes, ThemePreset};
use crate::services::config_store;
use crate::services::profile_gen::{apply_profile, ApplyReport};
use crate::services::theme_apply::{apply_theme_targets, resolve_active_theme};
use crate::AppState;

#[tauri::command]
pub async fn list_themes(state: State<'_, AppState>) -> AppResult<Vec<ThemePreset>> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    let mut themes = builtin_themes();
    themes.extend(cfg.theme.custom_themes);
    Ok(themes)
}

#[tauri::command]
pub async fn apply_theme(state: State<'_, AppState>, theme_id: String) -> AppResult<ApplyReport> {
    let _guard = state.config_lock.lock().await;
    let mut cfg = config_store::load_config()?;
    cfg.theme.active_theme_id = theme_id;
    let theme = resolve_active_theme(&cfg)?;
    config_store::validate_config(&cfg)?;

    let mut report = apply_profile(&cfg, &theme, false)?;
    config_store::save_config(&cfg)?;

    let cfg_for_theme = cfg.clone();
    let theme_for_apply = theme.clone();
    let theme_warnings = tokio::task::spawn_blocking(move || {
        apply_theme_targets(&cfg_for_theme, &theme_for_apply)
    })
    .await
    .map_err(|e| crate::error::AppError::Other(format!("Falha ao aplicar tema: {e}")))??;
    report.warnings.extend(theme_warnings);
    Ok(report)
}
