use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::model::config::{VellumConfig, CURRENT_SCHEMA_VERSION};
use crate::model::theme::builtin_themes;
use crate::services::fs_util::{atomic_write_utf8, read_text_lossless_legacy};

const CONFIG_FILENAME: &str = "vellum.toml";

/// Diagnostic snapshot of `vellum.toml` schema version, migration state, and unknown TOML keys.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConfigHealthReport {
    pub path: String,
    pub schema_version: u32,
    pub current_schema_version: u32,
    pub migrated_from: Option<u32>,
    pub unknown_keys: Vec<String>,
    pub detected_encoding: String,
}

const KNOWN_ROOT_KEYS: &[&str] = &[
    "schema_version",
    "active_provider",
    "meta",
    "tools",
    "profile",
    "theme",
    "cheatsheet",
];
const KNOWN_META_KEYS: &[&str] = &[
    "profile_path",
    "generated_script_path",
    "cache_dir",
    "omp_config_path",
];
const KNOWN_TOOLS_KEYS: &[&str] = &["managed", "ignored_external"];
const KNOWN_PROFILE_KEYS: &[&str] = &[
    "enable_oh_my_posh",
    "enable_cached_init",
    "enable_bat_theme",
    "enable_fzf_theme",
    "enable_fzf_previews",
    "enable_terminal_icons_lazy",
    "enable_completion_predictor",
    "enable_psreadline_options",
    "enable_psfzf_lazy",
    "enable_winget_completer",
    "enable_zoxide",
    "enable_gh_completion",
    "aliases",
    "functions",
];
const KNOWN_ALIASES_KEYS: &[&str] = &[
    "ls_eza",
    "ll",
    "la",
    "lt",
    "cat_bat",
    "lg_lazygit",
    "cheats_ajuda",
];
const KNOWN_FUNCTIONS_KEYS: &[&str] = &[
    "y",
    "mkcd",
    "which",
    "ports",
    "reload",
    "ajuda",
    "update_profile_cache",
];
const KNOWN_THEME_KEYS: &[&str] = &[
    "active_theme_id",
    "sync_bat",
    "sync_delta",
    "sync_fzf",
    "sync_omp",
    "sync_psreadline",
    "sync_windows_terminal",
    "custom_themes",
];

fn collect_unknown_in_map(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    allowed: &[&str],
    out: &mut Vec<String>,
) {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            let full = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            out.push(full);
        }
    }
}

/// Detects unrecognized keys in a parsed TOML/JSON config value so typos in manual edits
/// surface as non-fatal warnings instead of being silently ignored.
pub fn detect_unknown_keys(val: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(root) = val.as_object() else {
        return out;
    };
    collect_unknown_in_map(root, "", KNOWN_ROOT_KEYS, &mut out);
    if let Some(meta) = root.get("meta").and_then(Value::as_object) {
        collect_unknown_in_map(meta, "meta", KNOWN_META_KEYS, &mut out);
    }
    if let Some(tools) = root.get("tools").and_then(Value::as_object) {
        collect_unknown_in_map(tools, "tools", KNOWN_TOOLS_KEYS, &mut out);
    }
    if let Some(profile) = root.get("profile").and_then(Value::as_object) {
        collect_unknown_in_map(profile, "profile", KNOWN_PROFILE_KEYS, &mut out);
        if let Some(aliases) = profile.get("aliases").and_then(Value::as_object) {
            collect_unknown_in_map(aliases, "profile.aliases", KNOWN_ALIASES_KEYS, &mut out);
        }
        if let Some(functions) = profile.get("functions").and_then(Value::as_object) {
            collect_unknown_in_map(
                functions,
                "profile.functions",
                KNOWN_FUNCTIONS_KEYS,
                &mut out,
            );
        }
    }
    if let Some(theme) = root.get("theme").and_then(Value::as_object) {
        collect_unknown_in_map(theme, "theme", KNOWN_THEME_KEYS, &mut out);
    }
    out.sort();
    out
}

/// Applies forward schema migrations (`v1 -> v2`) in-place on a parsed config `Value`.
/// Returns `Ok(Some(original_version))` when a migration occurred, or `Ok(None)` when already current.
pub fn migrate_config_value(val: &mut Value) -> AppResult<Option<u32>> {
    let obj = val.as_object_mut().ok_or_else(|| {
        AppError::InvalidFormat("A raiz da configuração deve ser uma tabela/objeto.".to_string())
    })?;

    let found_version = match obj.get("schema_version") {
        Some(v) => v.as_u64().ok_or_else(|| {
            AppError::Validation("O campo 'schema_version' deve ser um inteiro positivo.".to_string())
        })? as u32,
        None => 1,
    };

    if found_version == 0 || found_version > CURRENT_SCHEMA_VERSION {
        return Err(AppError::UnsupportedSchema {
            found: found_version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    if found_version == CURRENT_SCHEMA_VERSION {
        return Ok(None);
    }

    let original = found_version;
    let mut ver = found_version;

    // Migration v1 -> v2:
    // - Promote schema_version to 2
    // - Ensure `theme.sync_windows_terminal` exists (default true)
    // - Align `profile.functions.update_profile_cache` with `profile.enable_cached_init` when missing
    if ver == 1 {
        if let Some(theme) = obj.get_mut("theme").and_then(Value::as_object_mut) {
            theme
                .entry("sync_windows_terminal".to_string())
                .or_insert(Value::Bool(true));
        }
        if let Some(profile) = obj.get_mut("profile").and_then(Value::as_object_mut) {
            let cached_init = profile
                .get("enable_cached_init")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let funcs = profile
                .entry("functions".to_string())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(funcs_obj) = funcs.as_object_mut() {
                funcs_obj
                    .entry("update_profile_cache".to_string())
                    .or_insert(Value::Bool(cached_init));
            }
        }
        obj.insert("schema_version".to_string(), Value::from(2u32));
        ver = 2;
    }

    debug_assert_eq!(ver, CURRENT_SCHEMA_VERSION);
    Ok(Some(original))
}

fn parse_and_migrate_toml(raw: &str) -> AppResult<(VellumConfig, Option<u32>, Vec<String>)> {
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let toml_val: toml::Value = toml::from_str(stripped)?;
    let mut json_val = serde_json::to_value(toml_val)?;
    let unknown_keys = detect_unknown_keys(&json_val);
    let migrated_from = migrate_config_value(&mut json_val)?;
    let cfg: VellumConfig = serde_json::from_value(json_val)?;
    Ok((cfg, migrated_from, unknown_keys))
}

fn parse_and_migrate_json(raw: &str) -> AppResult<(VellumConfig, Option<u32>, Vec<String>)> {
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut json_val: Value = serde_json::from_str(stripped)?;
    let unknown_keys = detect_unknown_keys(&json_val);
    let migrated_from = migrate_config_value(&mut json_val)?;
    let cfg: VellumConfig = serde_json::from_value(json_val)?;
    Ok((cfg, migrated_from, unknown_keys))
}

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

/// Loads configuration from an explicit path, creating defaults if missing,
/// and auto-migrating older supported schemas (`v1 -> v2`) cleanly on disk.
pub fn load_config_from_path(path: &Path) -> AppResult<VellumConfig> {
    if !path.exists() {
        let default_cfg = VellumConfig::default();
        save_config_to_path(path, &default_cfg)?;
        return Ok(default_cfg);
    }

    let (raw, _encoding) = read_text_lossless_legacy(path)?;
    let (mut cfg, migrated_from, _unknown) = parse_and_migrate_toml(&raw)?;
    // Graceful recovery: if the previously active custom theme was deleted outside the app,
    // fall back to the built-in default instead of blocking startup.
    if let Err(AppError::ThemeNotFound(_)) = validate_config(&cfg) {
        cfg.theme.active_theme_id = crate::model::config::DEFAULT_THEME_ID.to_string();
    }
    validate_config(&cfg)?;
    if migrated_from.is_some() {
        let _ = save_config_to_path(path, &cfg);
    }
    Ok(cfg)
}

/// Inspects `~/.config/vellum/vellum.toml` for schema version, legacy migrations, encoding,
/// and unrecognized TOML keys without failing on typos.
pub fn inspect_config_health() -> AppResult<ConfigHealthReport> {
    ensure_dirs()?;
    let path = config_path()?;
    if !path.exists() {
        let default_cfg = VellumConfig::default();
        save_config_to_path(&path, &default_cfg)?;
        return Ok(ConfigHealthReport {
            path: path.to_string_lossy().into_owned(),
            schema_version: CURRENT_SCHEMA_VERSION,
            current_schema_version: CURRENT_SCHEMA_VERSION,
            migrated_from: None,
            unknown_keys: Vec::new(),
            detected_encoding: "utf-8".to_string(),
        });
    }

    let (raw, encoding) = read_text_lossless_legacy(&path)?;
    let (cfg, migrated_from, unknown_keys) = parse_and_migrate_toml(&raw)?;
    Ok(ConfigHealthReport {
        path: path.to_string_lossy().into_owned(),
        schema_version: cfg.schema_version,
        current_schema_version: CURRENT_SCHEMA_VERSION,
        migrated_from,
        unknown_keys,
        detected_encoding: encoding.to_string(),
    })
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

    let (cfg, _migrated_from, _unknown) = match format {
        "json" => parse_and_migrate_json(trimmed)?,
        "toml" => parse_and_migrate_toml(trimmed)?,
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

    #[test]
    fn migrates_v1_toml_and_json_to_v2_and_detects_unknown_keys() {
        let v1_toml = r#"
schema_version = 1
active_provider = "scoop"
rogue_root_key = true

[profile]
enable_cached_init = false
legacy_typo = "abc"

[theme]
active_theme_id = "catppuccin-mocha"
extra_theme_flag = 42
"#;
        let (cfg, migrated_from, unknown) = parse_and_migrate_toml(v1_toml).expect("migrate v1");
        assert_eq!(migrated_from, Some(1));
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert!(cfg.theme.sync_windows_terminal);
        assert!(!cfg.profile.functions.update_profile_cache);
        assert_eq!(
            unknown,
            vec![
                "profile.legacy_typo".to_string(),
                "rogue_root_key".to_string(),
                "theme.extra_theme_flag".to_string()
            ]
        );

        let v1_json = r#"{"schema_version":1,"active_provider":"github"}"#;
        let imported = import_config_from_str(v1_json, Some("json")).expect("import v1 json");
        assert_eq!(imported.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(imported.active_provider, "github");
    }
}
