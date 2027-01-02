use std::fs;
use std::path::{Path, PathBuf};

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::model::config::VellumConfig;
use crate::services::config_store;
use crate::services::profile_gen::{atomic_write_utf8, backup_profile, prune_all_backups, MAX_BACKUPS_PER_PREFIX};
use crate::services::theme_store;
use crate::AppState;

fn ensure_ps1_backup_contained(backup_path: &str) -> AppResult<PathBuf> {
    let src = PathBuf::from(backup_path);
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
    let is_ps1 = canonical_src
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ps1"));
    if !is_ps1 {
        return Err(AppError::Validation(
            "Apenas arquivos de backup do perfil (.ps1) podem ser comparados ou restaurados aqui."
                .to_string(),
        ));
    }
    Ok(canonical_src)
}

fn build_export_config(mut cfg: VellumConfig) -> VellumConfig {
    if let Ok(disk_themes) = theme_store::list_custom_themes() {
        for theme in disk_themes {
            if !cfg.theme.custom_themes.iter().any(|t| t.id == theme.id) {
                cfg.theme.custom_themes.push(theme);
            }
        }
    }
    cfg
}

fn persist_imported_config(mut cfg: VellumConfig) -> AppResult<VellumConfig> {
    // Move imported custom themes into canonical `~/.config/vellum/themes/*.toml` storage.
    let imported_themes = std::mem::take(&mut cfg.theme.custom_themes);
    for theme in imported_themes {
        let _ = theme_store::save_custom_theme(&theme)?;
    }
    config_store::save_config(&cfg)?;
    Ok(cfg)
}

#[tauri::command]
pub async fn export_config(state: State<'_, AppState>, format: String) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = build_export_config(config_store::load_config()?);
    config_store::export_config_to_str(&cfg, &format)
}

#[tauri::command]
pub async fn export_config_to_file(
    state: State<'_, AppState>,
    path: String,
    format: String,
) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = build_export_config(config_store::load_config()?);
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
    persist_imported_config(cfg)
}

#[tauri::command]
pub async fn import_config_from_file(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<VellumConfig> {
    let _guard = state.config_lock.lock().await;
    let target = Path::new(&path);
    if !target.exists() {
        return Err(AppError::NotFound(format!("Arquivo não encontrado: {path}")));
    }
    const MAX_IMPORT_BYTES: u64 = 5 * 1024 * 1024;
    let file_len = fs::metadata(target)?.len();
    if file_len > MAX_IMPORT_BYTES {
        return Err(AppError::Validation(format!(
            "Arquivo de configuração muito grande ({file_len} bytes; máximo 5 MB)."
        )));
    }
    let (content, _encoding) = crate::services::fs_util::read_text_lossless_legacy(target)?;
    let hint = target
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let cfg = config_store::import_config_from_str(&content, hint.as_deref())?;
    persist_imported_config(cfg)
}

#[tauri::command]
pub async fn restore_profile_backup(
    state: State<'_, AppState>,
    backup_path: String,
) -> AppResult<String> {
    let _guard = state.config_lock.lock().await;
    let cfg = config_store::load_config()?;
    let canonical_src = ensure_ps1_backup_contained(&backup_path)?;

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
    let canonical_src = ensure_ps1_backup_contained(&backup_path)?;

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

#[tauri::command]
pub async fn prune_backups(keep_per_prefix: Option<usize>) -> AppResult<usize> {
    let keep = keep_per_prefix.unwrap_or(MAX_BACKUPS_PER_PREFIX).max(1);
    prune_all_backups(keep)
}
