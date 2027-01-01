use tauri::State;

use crate::error::{AppError, AppResult};
use crate::model::theme::ThemePreset;
use crate::services::config_store;
use crate::services::profile_gen::{apply_profile, ApplyReport};
use crate::services::theme_apply::{apply_theme_targets, resolve_active_theme};
use crate::services::theme_store;
use crate::AppState;

#[tauri::command]
pub async fn list_themes(state: State<'_, AppState>) -> AppResult<Vec<ThemePreset>> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    theme_store::all_themes(&cfg)
}

#[tauri::command]
pub async fn save_custom_theme(
    state: State<'_, AppState>,
    theme: ThemePreset,
) -> AppResult<ThemePreset> {
    let _guard = state.config_lock.lock().await;
    theme_store::save_custom_theme(&theme)
}

#[tauri::command]
pub async fn delete_custom_theme(
    state: State<'_, AppState>,
    theme_id: String,
) -> AppResult<()> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    if cfg.theme.active_theme_id == theme_id {
        return Err(AppError::Validation(
            "Não é possível excluir o tema que está ativo. Ative outro tema primeiro.".to_string(),
        ));
    }
    let deleted_name = theme_store::list_custom_themes()
        .ok()
        .and_then(|list| list.into_iter().find(|t| t.id == theme_id).map(|t| t.name));
    theme_store::delete_custom_theme(&theme_id)?;
    if let Some(name) = deleted_name {
        let _ = tokio::task::spawn_blocking(move || {
            crate::services::theme_apply::remove_windows_terminal_scheme(&name)
        })
        .await;
    }
    Ok(())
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
    .map_err(|e| AppError::Other(format!("Falha ao aplicar tema: {e}")))??;
    report.warnings.extend(theme_warnings);
    Ok(report)
}
