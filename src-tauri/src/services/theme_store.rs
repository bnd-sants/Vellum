use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::model::config::VellumConfig;
use crate::model::theme::{builtin_themes, ThemePreset};
use crate::services::config_store;
use crate::services::fs_util::atomic_write_utf8;

/// Verified `bat` / `delta` theme names available on this machine.
pub const VERIFIED_SYNTAX_THEMES: &[&str] = &[
    "Catppuccin Mocha",
    "Catppuccin Macchiato",
    "Catppuccin Frappe",
    "Catppuccin Latte",
    "Dracula",
    "Nord",
    "gruvbox-dark",
    "gruvbox-light",
];

/// Validates a custom theme identifier: lowercase ASCII, digits, and hyphens only.
pub fn validate_theme_id(raw_id: &str) -> AppResult<String> {
    let id = raw_id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return Err(AppError::Validation(
            "O identificador (id) do tema customizado não pode ficar vazio.".to_string(),
        ));
    }
    if id.starts_with('-') || id.ends_with('-') || id.contains("..") {
        return Err(AppError::Validation(format!(
            "ID de tema inválido: '{id}'. Não use '-' no início/fim."
        )));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(AppError::Validation(format!(
            "ID de tema inválido: '{id}'. Use apenas letras minúsculas, números e hífen ('-')."
        )));
    }
    if builtin_themes().iter().any(|b| b.id == id) {
        return Err(AppError::Validation(format!(
            "O ID '{id}' pertence a um tema embutido. Escolha outro identificador."
        )));
    }
    Ok(id)
}

fn validate_theme_text(label: &str, value: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(AppError::Validation(format!(
            "O campo '{label}' do tema não pode ficar vazio."
        )));
    }
    if value.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::Validation(format!(
            "O campo '{label}' do tema contém caracteres de controle inválidos."
        )));
    }
    Ok(())
}

/// Validates a custom `ThemePreset` before saving it to disk.
pub fn validate_custom_theme(preset: &ThemePreset) -> AppResult<ThemePreset> {
    let mut normalized = preset.clone();
    normalized.id = validate_theme_id(&preset.id)?;
    normalized.name = preset.name.trim().to_string();
    validate_theme_text("name", &normalized.name)?;
    validate_theme_text("bat_theme", &normalized.bat_theme)?;
    validate_theme_text("delta_theme", &normalized.delta_theme)?;
    validate_theme_text("fzf_opts", &normalized.fzf_opts)?;
    if normalized.delta_theme.trim_start().starts_with('-') {
        return Err(AppError::Validation(
            "O campo 'delta_theme' não pode começar com '-'.".to_string(),
        ));
    }
    Ok(normalized)
}

fn theme_file_path_in_dir(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.toml"))
}

pub(crate) fn list_custom_themes_in_dir(dir: &Path) -> AppResult<Vec<ThemePreset>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let builtins = builtin_themes();
    let mut themes = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let Ok(preset) = toml::from_str::<ThemePreset>(stripped) else {
            continue;
        };
        let id = preset.id.trim();
        if id.is_empty() || builtins.iter().any(|b| b.id == id) {
            continue;
        }
        themes.push(preset);
    }
    themes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(themes)
}

pub(crate) fn save_custom_theme_in_dir(dir: &Path, preset: &ThemePreset) -> AppResult<ThemePreset> {
    let normalized = validate_custom_theme(preset)?;
    fs::create_dir_all(dir)?;
    let target = theme_file_path_in_dir(dir, &normalized.id);
    let serialized = toml::to_string_pretty(&normalized)?;
    atomic_write_utf8(&target, &serialized)?;
    Ok(normalized)
}

pub(crate) fn delete_custom_theme_in_dir(dir: &Path, raw_id: &str) -> AppResult<()> {
    let id = validate_theme_id(raw_id)?;
    let target = theme_file_path_in_dir(dir, &id);
    if !target.exists() {
        return Err(AppError::ThemeNotFound(id));
    }
    fs::remove_file(target)?;
    Ok(())
}

/// Lists all custom themes stored in the canonical directory `~/.config/vellum/themes/*.toml`.
pub fn list_custom_themes() -> AppResult<Vec<ThemePreset>> {
    list_custom_themes_in_dir(&config_store::themes_dir()?)
}

/// Validates and atomically persists a custom theme to `~/.config/vellum/themes/<id>.toml`.
pub fn save_custom_theme(preset: &ThemePreset) -> AppResult<ThemePreset> {
    save_custom_theme_in_dir(&config_store::themes_dir()?, preset)
}

/// Deletes a custom theme file from `~/.config/vellum/themes/<id>.toml`.
pub fn delete_custom_theme(raw_id: &str) -> AppResult<()> {
    delete_custom_theme_in_dir(&config_store::themes_dir()?, raw_id)
}

/// Returns built-ins merged with canonical disk custom themes and any legacy `cfg.theme.custom_themes`.
pub fn all_themes(cfg: &VellumConfig) -> AppResult<Vec<ThemePreset>> {
    let mut result = builtin_themes();
    let disk_themes = list_custom_themes().unwrap_or_default();
    for theme in disk_themes {
        if !result.iter().any(|existing| existing.id == theme.id) {
            result.push(theme);
        }
    }
    for legacy in &cfg.theme.custom_themes {
        if !result.iter().any(|existing| existing.id == legacy.id) {
            result.push(legacy.clone());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::theme::find_theme;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "vellum_theme_store_{label}_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn validates_theme_id_and_blocks_builtin_collisions() {
        assert_eq!(validate_theme_id("My-Theme-1").unwrap(), "my-theme-1");
        assert!(validate_theme_id("").is_err());
        assert!(validate_theme_id("-bad").is_err());
        assert!(validate_theme_id("bad/path").is_err());
        assert!(validate_theme_id("catppuccin-mocha").is_err());
        assert!(validate_theme_id("nord").is_err());
    }

    #[test]
    fn save_list_and_delete_custom_theme_roundtrip() {
        let dir = temp_dir("roundtrip");
        let mut custom = find_theme("catppuccin-mocha").unwrap();
        custom.id = "tokyo-custom".to_string();
        custom.name = "Tokyo Custom".to_string();

        let saved = save_custom_theme_in_dir(&dir, &custom).unwrap();
        assert_eq!(saved.id, "tokyo-custom");

        let list = list_custom_themes_in_dir(&dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Tokyo Custom");

        delete_custom_theme_in_dir(&dir, "tokyo-custom").unwrap();
        assert!(list_custom_themes_in_dir(&dir).unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
