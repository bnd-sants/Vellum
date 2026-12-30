use std::fs;
use std::path::PathBuf;

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::model::config::VellumConfig;
use crate::services::config_store;
use crate::services::profile_gen::{atomic_write_utf8, backup_profile};
use crate::AppState;

#[tauri::command]
pub async fn export_config(state: State<'_, AppState>, format: String) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    config_store::export_config_to_str(&cfg, &format)
}

#[tauri::command]
pub async fn export_config_to_file(
    state: State<'_, AppState>,
    path: String,
    format: String,
) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    let serialized = config_store::export_config_to_str(&cfg, &format)?;
    let target = PathBuf::from(&path);
    atomic_write_utf8(&target, &serialized)?;
    Ok(path)
}

#[tauri::command]
pub async fn import_config_from_content(
    state: State<'_, AppState>,
    content: String,
    format_hint: Option<String>,
) -> AppResult<VellumConfig> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::import_config_from_str(&content, format_hint.as_deref())?;
    config_store::save_config(&cfg)?;
    Ok(cfg)
}

#[tauri::command]
pub async fn import_config_from_file(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<VellumConfig> {
    let _guard = state.config_lock.lock().await;
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(AppError::NotFound(format!("Arquivo não encontrado: {path}")));
    }
    const MAX_IMPORT_BYTES: u64 = 5 * 1024 * 1024;
    let file_len = fs::metadata(&target)?.len();
    if file_len > MAX_IMPORT_BYTES {
        return Err(AppError::Validation(format!(
            "Arquivo de configuração muito grande ({file_len} bytes; máximo 5 MB)."
        )));
    }
    let content = fs::read_to_string(&target)?;
    let hint = target
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let cfg = config_store::import_config_from_str(&content, hint.as_deref())?;
    config_store::save_config(&cfg)?;
    Ok(cfg)
}

#[tauri::command]
pub async fn restore_profile_backup(
    state: State<'_, AppState>,
    backup_path: String,
) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    let src = PathBuf::from(&backup_path);
    if !src.exists() {
        return Err(AppError::NotFound(format!(
            "Backup não encontrado: {backup_path}"
        )));
    }
    // Canonical containment check: backup must live inside ~/.config/vellum/backups
    let backups_root = fs::canonicalize(config_store::backups_dir()?)?;
    let canonical_src = fs::canonicalize(&src)?;
    if !canonical_src.starts_with(&backups_root) {
        return Err(AppError::Validation(
            "O backup selecionado precisa estar dentro do diretório de backups do Vellum."
                .to_string(),
        ));
    }

    let profile_path = PathBuf::from(&cfg.meta.profile_path);
    let _ = backup_profile(&profile_path)?;
    if let Some(parent) = profile_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::copy(&canonical_src, &profile_path)?;
    Ok(profile_path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn diff_backup(
    state: State<'_, AppState>,
    backup_path: String,
) -> AppResult<crate::services::diff_util::FileDiff> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    let src = PathBuf::from(&backup_path);
    if !src.exists() {
        return Err(AppError::NotFound(format!(
            "Backup não encontrado: {backup_path}"
        )));
    }
    let backups_root = fs::canonicalize(config_store::backups_dir()?)?;
    let canonical_src = fs::canonicalize(&src)?;
    if !canonical_src.starts_with(&backups_root) {
        return Err(AppError::Validation(
            "O backup selecionado precisa estar dentro do diretório de backups do Vellum."
                .to_string(),
        ));
    }

    let profile_path = PathBuf::from(&cfg.meta.profile_path);
    let current = if profile_path.exists() {
        fs::read_to_string(&profile_path)?
    } else {
        String::new()
    };
    let backup_text = fs::read_to_string(&canonical_src)?;
    let backup_name = canonical_src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.ps1");

    Ok(crate::services::diff_util::compute_line_diff(
        "Microsoft.PowerShell_profile.ps1 (atual)",
        format!("{backup_name} (backup)"),
        &current,
        &backup_text,
    ))
}
