use std::path::PathBuf;

use tauri::State;

use crate::error::AppResult;
use crate::model::config::VellumConfig;
use crate::services::config_store;
use crate::services::profile_gen::{
    apply_profile, clear_profile_cache, inspect_profile_state, preview_profile as gen_preview,
    ApplyReport, ProfileInspection,
};
use crate::services::profile_import::{import_from_existing_profile, ImportSummary};
use crate::services::theme_apply::{apply_theme_targets, resolve_active_theme};
use crate::AppState;

#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> AppResult<VellumConfig> {
    let _guard = state.config_lock.lock().await;
    config_store::load_config()
}

#[tauri::command]
pub async fn save_config(
    state: State<'_, AppState>,
    config: VellumConfig,
) -> AppResult<VellumConfig> {
    let _guard = state.config_lock.lock().await;
    config_store::save_config(&config)?;
    Ok(config)
}

#[tauri::command]
pub async fn inspect_profile(state: State<'_, AppState>) -> AppResult<ProfileInspection> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    Ok(inspect_profile_state(&cfg))
}

#[tauri::command]
pub fn preview_profile(config: VellumConfig) -> AppResult<String> {
    let theme = resolve_active_theme(&config)?;
    Ok(gen_preview(&config, &theme))
}

#[tauri::command]
pub async fn diff_profile_apply(
    config: VellumConfig,
) -> AppResult<crate::services::diff_util::FileDiff> {
    let theme = resolve_active_theme(&config)?;
    let next_script = gen_preview(&config, &theme);
    let generated_path = PathBuf::from(&config.meta.generated_script_path);
    let current_script = if generated_path.exists() {
        std::fs::read_to_string(&generated_path)?
    } else {
        String::new()
    };
    let old_label = if generated_path.exists() {
        "vellum-generated.ps1 (atual)"
    } else {
        "vellum-generated.ps1 (novo arquivo)"
    };
    Ok(crate::services::diff_util::compute_line_diff(
        old_label,
        "vellum-generated.ps1 (rascunho)",
        &current_script,
        &next_script,
    ))
}

#[tauri::command]
pub async fn apply_all(
    state: State<'_, AppState>,
    config: VellumConfig,
    migrate_replace: bool,
) -> AppResult<ApplyReport> {
    let _guard = state.config_lock.lock().await;
    config_store::validate_config(&config)?;
    let theme = resolve_active_theme(&config)?;

    // Apply profile to disk before persisting vellum.toml so a failed profile write
    // never leaves the saved config out of sync with the actual PowerShell profile.
    let mut report = apply_profile(&config, &theme, migrate_replace)?;
    config_store::save_config(&config)?;

    let cfg_for_theme = config.clone();
    let theme_for_apply = theme.clone();
    let theme_warnings = tokio::task::spawn_blocking(move || {
        apply_theme_targets(&cfg_for_theme, &theme_for_apply)
    })
    .await
    .map_err(|e| crate::error::AppError::Other(format!("Falha ao aplicar tema: {e}")))??;
    report.warnings.extend(theme_warnings);
    Ok(report)
}

#[tauri::command]
pub async fn import_existing_profile(
    state: State<'_, AppState>,
    path: Option<String>,
) -> AppResult<ImportSummary> {
    let target = match path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => {
            let _guard = state.config_lock.lock().await;
            PathBuf::from(config_store::load_config()?.meta.profile_path)
        }
    };
    import_from_existing_profile(&target)
}

#[tauri::command]
pub async fn clear_cache(state: State<'_, AppState>) -> AppResult<usize> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    clear_profile_cache(&PathBuf::from(cfg.meta.cache_dir))
}
