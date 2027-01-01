use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::model::config::{VellumConfig, CURRENT_SCHEMA_VERSION};
use crate::model::theme::builtin_themes;
use crate::services::fs_util::atomic_write_utf8;

const CONFIG_FILENAME: &str = "vellum.toml";

/// Base Vellum directory: `~/.config/vellum` (explicitly under home dir, even on Windows).
pub fn vellum_dir() -> AppResult<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| {
        AppError::NotFound("Não foi possível resolver o diretório HOME do usuário.".to_string())
    })?;
    Ok(home.join(".config").join("vellum"))
}

/// Path to the main TOML configuration file: `~/.config/vellum/vellum.toml`.
pub fn config_path() -> AppResult<PathBuf> {
    Ok(vellum_dir()?.join(CONFIG_FILENAME))
}

/// Directory storing profile/config backups: `~/.config/vellum/backups`.
pub fn backups_dir() -> AppResult<PathBuf> {
    Ok(vellum_dir()?.join("backups"))
}

/// Directory storing custom theme presets: `~/.config/vellum/themes`.
pub fn themes_dir() -> AppResult<PathBuf> {
    Ok(vellum_dir()?.join("themes"))
}

/// Ensures the Vellum base directory and subdirectories exist.
pub fn ensure_dirs() -> AppResult<()> {
    fs::create_dir_all(vellum_dir()?)?;
    fs::create_dir_all(backups_dir()?)?;
    fs::create_dir_all(themes_dir()?)?;
    Ok(())
}

/// Performs basic schema and content validation on a `VellumConfig`.
pub fn validate_config(cfg: &VellumConfig) -> AppResult<()> {
    if cfg.schema_version == 0 || cfg.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(AppError::UnsupportedSchema {
            found: cfg.schema_version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    if cfg.active_provider.trim().is_empty() {
        return Err(AppError::Validation(
            "O campo 'active_provider' não pode ficar vazio.".to_string(),
        ));
    }

    if cfg.theme.active_theme_id.trim().is_empty() {
        return Err(AppError::Validation(
            "O campo 'theme.active_theme_id' não pode ficar vazio.".to_string(),
        ));
    }

    for (label, value) in [
        ("meta.profile_path", &cfg.meta.profile_path),
        ("meta.generated_script_path", &cfg.meta.generated_script_path),
        ("meta.cache_dir", &cfg.meta.cache_dir),
        ("meta.omp_config_path", &cfg.meta.omp_config_path),
    ] {
        if value.trim().is_empty() {
            return Err(AppError::Validation(format!(
                "O campo '{label}' não pode ficar vazio."
            )));
        }
        if value.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
            return Err(AppError::Validation(format!(
                "O campo '{label}' não pode conter quebras de linha ou caractere nulo."
            )));
        }
    }

    let mut managed_set: HashSet<&str> = HashSet::with_capacity(cfg.tools.managed.len());
    for tool in &cfg.tools.managed {
        let trimmed = tool.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "A lista 'tools.managed' contém uma entrada vazia.".to_string(),
            ));
        }
        if !managed_set.insert(trimmed) {
            return Err(AppError::Validation(format!(
                "A lista 'tools.managed' contém entrada duplicada: '{trimmed}'."
            )));
        }
    }

    let mut ignored_set: HashSet<&str> = HashSet::with_capacity(cfg.tools.ignored_external.len());
    for tool in &cfg.tools.ignored_external {
        let trimmed = tool.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "A lista 'tools.ignored_external' contém uma entrada vazia.".to_string(),
            ));
        }
        if !ignored_set.insert(trimmed) {
            return Err(AppError::Validation(format!(
                "A lista 'tools.ignored_external' contém entrada duplicada: '{trimmed}'."
            )));
        }
        if managed_set.contains(trimmed) {
            return Err(AppError::Validation(format!(
                "A ferramenta '{trimmed}' não pode estar simultaneamente em 'tools.managed' e 'tools.ignored_external'."
            )));
        }
    }

    let builtins = builtin_themes();
    let mut custom_theme_ids: HashSet<&str> =
        HashSet::with_capacity(cfg.theme.custom_themes.len());
    for custom in &cfg.theme.custom_themes {
        let id = custom.id.trim();
        if id.is_empty() {
            return Err(AppError::Validation(
                "Um tema em 'theme.custom_themes' está com 'id' vazio.".to_string(),
            ));
        }
        if builtins.iter().any(|b| b.id == id) {
            return Err(AppError::Validation(format!(
                "O tema customizado '{id}' conflita com um tema embutido de mesmo ID."
            )));
        }
        if !custom_theme_ids.insert(id) {
            return Err(AppError::Validation(format!(
                "A lista 'theme.custom_themes' contém 'id' duplicado: '{id}'."
            )));
        }
    }

    let active_theme_id = cfg.theme.active_theme_id.trim();
    let disk_theme_exists = crate::services::theme_store::list_custom_themes()
        .map(|list| list.iter().any(|t| t.id == active_theme_id))
        .unwrap_or(false);
    let theme_exists = builtins.iter().any(|t| t.id == active_theme_id)
        || custom_theme_ids.contains(active_theme_id)
        || disk_theme_exists;
    if !theme_exists {
        return Err(AppError::ThemeNotFound(active_theme_id.to_string()));
    }

    if cfg.cheatsheet.iter().any(|item| item.command.trim().is_empty()) {
        return Err(AppError::Validation(
            "Um ou mais itens do cheatsheet estão com o comando vazio.".to_string(),
        ));
    }

    Ok(())
}

/// Loads `~/.config/vellum/vellum.toml`, creating and saving defaults if it does not exist yet.
pub fn load_config() -> AppResult<VellumConfig> {
    ensure_dirs()?;
    load_config_from_path(&config_path()?)
}

/// Atomically validates and saves `cfg` to `~/.config/vellum/vellum.toml`.
pub fn save_config(cfg: &VellumConfig) -> AppResult<()> {
    ensure_dirs()?;
    save_config_to_path(&config_path()?, cfg)
}

/// Loads configuration from an explicit path, creating defaults if missing.
pub fn load_config_from_path(path: &Path) -> AppResult<VellumConfig> {
    if !path.exists() {
        let default_cfg = VellumConfig::default();
        save_config_to_path(path, &default_cfg)?;
        return Ok(default_cfg);
    }

    let raw = fs::read_to_string(path)?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut cfg: VellumConfig = toml::from_str(stripped)?;
    // Graceful recovery: if the previously active custom theme was deleted outside the app,
    // fall back to the built-in default instead of blocking startup.
    if let Err(AppError::ThemeNotFound(_)) = validate_config(&cfg) {
        cfg.theme.active_theme_id = crate::model::config::DEFAULT_THEME_ID.to_string();
    }
    validate_config(&cfg)?;
    Ok(cfg)
}

/// Atomically writes `cfg` as pretty TOML to `path` via a sibling temp file + rename.
pub fn save_config_to_path(path: &Path, cfg: &VellumConfig) -> AppResult<()> {
    validate_config(cfg)?;
    if path.parent().is_none() {
        return Err(AppError::Validation(format!(
            "Caminho de configuração sem diretório pai: {}",
            path.display()
        )));
    }
    let serialized = toml::to_string_pretty(cfg)?;
    atomic_write_utf8(path, &serialized)
}

/// Exports a validated `VellumConfig` to either `"toml"` or `"json"`.
pub fn export_config_to_str(cfg: &VellumConfig, format: &str) -> AppResult<String> {
    validate_config(cfg)?;
    match format.trim().to_ascii_lowercase().as_str() {
        "toml" => Ok(toml::to_string_pretty(cfg)?),
        "json" => Ok(serde_json::to_string_pretty(cfg)?),
        other => Err(AppError::InvalidFormat(format!(
            "Formato de exportação não suportado: '{other}'. Use 'toml' ou 'json'."
        ))),
    }
}

/// Imports and validates a `VellumConfig` from a TOML or JSON string.
/// When `format_hint` is `None` or `Some("auto")`, the format is auto-detected.
pub fn import_config_from_str(content: &str, format_hint: Option<&str>) -> AppResult<VellumConfig> {
    let trimmed = content.strip_prefix('\u{feff}').unwrap_or(content).trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidFormat(
            "Conteúdo de configuração vazio.".to_string(),
        ));
    }

    let format = match format_hint.map(|s| s.trim().to_ascii_lowercase()) {
        Some(ref s) if s == "json" => "json",
        Some(ref s) if s == "toml" => "toml",
        Some(ref s) if s.is_empty() || s == "auto" => {
            if trimmed.starts_with('{') {
                "json"
            } else {
                "toml"
            }
        }
        Some(other) => {
            return Err(AppError::InvalidFormat(format!(
                "Formato de importação desconhecido: '{other}'. Use 'toml', 'json' ou 'auto'."
            )));
        }
        None => {
            if trimmed.starts_with('{') {
                "json"
            } else {
                "toml"
            }
        }
    };

    let cfg: VellumConfig = match format {
        "json" => serde_json::from_str(trimmed)?,
        "toml" => toml::from_str(trimmed)?,
        _ => unreachable!(),
    };

    validate_config(&cfg)?;
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("vellum_test_{}_{}", std::process::id(), nanos))
            .join(name)
    }

    #[test]
    fn load_creates_default_and_save_overwrites_atomically() {
        let path = unique_temp_path("vellum.toml");
        let parent = path.parent().unwrap().to_path_buf();

        let loaded = load_config_from_path(&path).expect("creates default");
        assert!(path.exists());
        assert_eq!(loaded, VellumConfig::default());

        let mut updated = loaded.clone();
        updated.theme.active_theme_id = "nord".to_string();
        save_config_to_path(&path, &updated).expect("save updated");

        let reloaded = load_config_from_path(&path).expect("reload updated");
        assert_eq!(reloaded.theme.active_theme_id, "nord");

        // Ensure no temp files were left behind.
        let leftover: Vec<_> = fs::read_dir(&parent)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover.is_empty());

        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn export_and_import_autodetect_toml_and_json() {
        let cfg = VellumConfig::default();

        let toml_out = export_config_to_str(&cfg, "toml").expect("export toml");
        let json_out = export_config_to_str(&cfg, "JSON").expect("export json");

        assert_eq!(
            import_config_from_str(&toml_out, None).expect("auto toml"),
            cfg
        );
        assert_eq!(
            import_config_from_str(&json_out, None).expect("auto json"),
            cfg
        );
        assert_eq!(
            import_config_from_str(&json_out, Some("auto")).expect("explicit auto json"),
            cfg
        );
        assert!(export_config_to_str(&cfg, "yaml").is_err());
        assert!(import_config_from_str(&toml_out, Some("xml")).is_err());
    }

    #[test]
    fn import_rejects_unsupported_schema_version() {
        let cfg = VellumConfig {
            schema_version: CURRENT_SCHEMA_VERSION + 1,
            ..Default::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();

        let err = import_config_from_str(&json, Some("json")).unwrap_err();
        assert!(matches!(err, AppError::UnsupportedSchema { .. }));
    }

    #[test]
    fn import_handles_utf8_bom() {
        let cfg = VellumConfig::default();
        let json_with_bom = format!("\u{feff}{}", export_config_to_str(&cfg, "json").unwrap());
        assert_eq!(
            import_config_from_str(&json_with_bom, None).expect("parse with bom"),
            cfg
        );
    }

    #[test]
    fn validate_rejects_duplicates_intersection_control_chars_and_unknown_theme() {
        let mut dup_managed = VellumConfig::default();
        dup_managed.tools.managed.push("bat".to_string());
        assert!(matches!(
            validate_config(&dup_managed),
            Err(AppError::Validation(_))
        ));

        let mut dup_ignored = VellumConfig::default();
        dup_ignored.tools.ignored_external.push("git".to_string());
        assert!(matches!(
            validate_config(&dup_ignored),
            Err(AppError::Validation(_))
        ));

        let mut overlap = VellumConfig::default();
        overlap.tools.managed.push("oh-my-posh".to_string());
        assert!(matches!(
            validate_config(&overlap),
            Err(AppError::Validation(_))
        ));

        let mut bad_meta = VellumConfig::default();
        bad_meta.meta.profile_path.push('\n');
        assert!(matches!(
            validate_config(&bad_meta),
            Err(AppError::Validation(_))
        ));

        let mut bad_theme = VellumConfig::default();
        bad_theme.theme.active_theme_id = "does-not-exist".to_string();
        assert!(matches!(
            validate_config(&bad_theme),
            Err(AppError::ThemeNotFound(_))
        ));

        let mut custom_empty = VellumConfig::default();
        let mut preset = builtin_themes().into_iter().next().unwrap();
        preset.id = "   ".to_string();
        custom_empty.theme.custom_themes.push(preset);
        assert!(matches!(
            validate_config(&custom_empty),
            Err(AppError::Validation(_))
        ));

        let mut custom_dup = VellumConfig::default();
        let mut p1 = builtin_themes().into_iter().next().unwrap();
        p1.id = "custom-alpha".to_string();
        let p2 = p1.clone();
        custom_dup.theme.custom_themes = vec![p1, p2];
        assert!(matches!(
            validate_config(&custom_dup),
            Err(AppError::Validation(_))
        ));

        let mut custom_collision = VellumConfig::default();
        let builtin_clone = builtin_themes().into_iter().next().unwrap();
        custom_collision.theme.custom_themes.push(builtin_clone);
        assert!(matches!(
            validate_config(&custom_collision),
            Err(AppError::Validation(_))
        ));
    }
}
