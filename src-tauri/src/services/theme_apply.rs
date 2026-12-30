use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{json, Map, Value};

use crate::error::{AppError, AppResult};
use crate::model::config::VellumConfig;
use crate::model::theme::{builtin_themes, ThemePreset};
use crate::services::config_store;
use crate::services::profile_gen::{atomic_write_utf8, backup_file_to_dir};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Resolves the active theme by searching built-in presets, canonical disk custom themes
/// (`~/.config/vellum/themes/*.toml`), and legacy `cfg.theme.custom_themes`.
pub fn resolve_active_theme(cfg: &VellumConfig) -> AppResult<ThemePreset> {
    let target = cfg.theme.active_theme_id.trim();

    if let Some(found) = builtin_themes().into_iter().find(|t| t.id == target) {
        return Ok(found);
    }

    if let Ok(disk_themes) = crate::services::theme_store::list_custom_themes() {
        if let Some(found) = disk_themes.into_iter().find(|t| t.id == target) {
            return Ok(found);
        }
    }

    if let Some(found) = cfg
        .theme
        .custom_themes
        .iter()
        .find(|t| t.id == target)
        .cloned()
    {
        return Ok(found);
    }

    Err(AppError::ThemeNotFound(target.to_string()))
}

fn minimal_omp_config() -> Value {
    json!({
        "$schema": "https://raw.githubusercontent.com/JanDeDobbeleer/oh-my-posh/main/themes/schema.json",
        "palette": {},
        "blocks": [
            {
                "alignment": "left",
                "type": "prompt",
                "segments": [
                    {
                        "foreground": "p:os",
                        "style": "plain",
                        "template": "{{.Icon}} ",
                        "type": "os"
                    },
                    {
                        "foreground": "p:blue",
                        "style": "plain",
                        "template": "{{ .UserName }}@{{ .HostName }} ",
                        "type": "session"
                    },
                    {
                        "foreground": "p:pink",
                        "options": {
                            "folder_icon": "..\u{e5fe}..",
                            "home_icon": "~",
                            "style": "agnoster_short"
                        },
                        "style": "plain",
                        "template": "{{ .Path }} ",
                        "type": "path"
                    },
                    {
                        "foreground": "p:lavender",
                        "options": {
                            "branch_icon": "\u{e725} ",
                            "fetch_status": true
                        },
                        "style": "plain",
                        "template": "{{ .HEAD }}{{ if .BranchStatus }} {{ .BranchStatus }}{{ end }} ",
                        "type": "git"
                    },
                    {
                        "foreground": "p:peach",
                        "options": {
                            "threshold": 2000,
                            "style": "roundrock"
                        },
                        "style": "plain",
                        "template": "\u{f04c9} {{ .FormattedMs }} ",
                        "type": "executiontime"
                    },
                    {
                        "foreground": "p:closer",
                        "style": "plain",
                        "template": "\u{f105}",
                        "type": "text"
                    }
                ]
            }
        ],
        "final_space": true,
        "version": 4
    })
}

fn apply_omp_palette_with_backup(
    omp_path: &Path,
    theme: &ThemePreset,
    backups_dir: Option<&Path>,
) -> AppResult<()> {
    let (original_snapshot, mut root) = if omp_path.exists() {
        let raw = fs::read_to_string(omp_path)?;
        let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let parsed: Value = serde_json::from_str(stripped)?;
        if !parsed.is_object() {
            return Err(AppError::Validation(format!(
                "Arquivo Oh My Posh inválido (raiz deve ser um objeto JSON): {}",
                omp_path.display()
            )));
        }
        (Some(parsed.clone()), parsed)
    } else {
        (None, minimal_omp_config())
    };

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| AppError::Validation("Objeto JSON OMP inválido.".to_string()))?;

    let palette_value = root_obj
        .entry("palette".to_string())
        .or_insert_with(|| Value::Object(Map::new()));

    if !palette_value.is_object() {
        *palette_value = Value::Object(Map::new());
    }

    if let Some(palette) = palette_value.as_object_mut() {
        palette.insert("os".to_string(), Value::String(theme.omp_palette.os.clone()));
        palette.insert(
            "closer".to_string(),
            Value::String(theme.omp_palette.closer.clone()),
        );
        palette.insert(
            "pink".to_string(),
            Value::String(theme.omp_palette.pink.clone()),
        );
        palette.insert(
            "lavender".to_string(),
            Value::String(theme.omp_palette.lavender.clone()),
        );
        palette.insert(
            "blue".to_string(),
            Value::String(theme.omp_palette.blue.clone()),
        );
        palette.insert(
            "peach".to_string(),
            Value::String(theme.omp_palette.peach.clone()),
        );
    }

    if original_snapshot.as_ref() == Some(&root) {
        return Ok(());
    }

    if original_snapshot.is_some() {
        if let Some(dir) = backups_dir {
            backup_file_to_dir(omp_path, dir, "omp", "json")?;
        }
    }

    let mut serialized = serde_json::to_string_pretty(&root)?;
    serialized.push('\n');
    atomic_write_utf8(omp_path, &serialized)?;
    Ok(())
}

/// Updates only the `"palette"` entries inside the Oh My Posh JSON config (`os`, `closer`, `pink`,
/// `lavender`, `blue`, `peach`), preserving all existing `blocks`, `segments`, and custom keys.
///
/// Creates a backup before overwriting an existing file (skipping both backup and write when no
/// values changed), or creates a minimal layout if missing.
pub fn apply_omp_palette(omp_path: &Path, theme: &ThemePreset) -> AppResult<()> {
    let dir = config_store::backups_dir()?;
    apply_omp_palette_with_backup(omp_path, theme, Some(&dir))
}

/// Sets `delta.syntax-theme` via `git config --global` using separate arguments (no shell).
/// Never rewrites any other section of `.gitconfig`.
///
/// Note: executes synchronously; async Tauri commands should invoke this via `spawn_blocking`.
pub fn apply_delta_theme(delta_theme: &str) -> AppResult<()> {
    if delta_theme.trim().is_empty() {
        return Err(AppError::Validation(
            "O nome do tema do delta não pode ficar vazio.".to_string(),
        ));
    }
    if delta_theme.trim_start().starts_with('-') {
        return Err(AppError::Validation(
            "O nome do tema do delta não pode começar com '-'.".to_string(),
        ));
    }
    if delta_theme.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::Validation(
            "O nome do tema do delta contém caracteres de controle inválidos.".to_string(),
        ));
    }

    let mut cmd = Command::new("git");
    cmd.args(["config", "--global", "delta.syntax-theme", delta_theme]);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output().map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound(
                "Comando 'git' não encontrado no PATH; não foi possível atualizar o tema do delta."
                    .to_string(),
            )
        } else {
            AppError::Io(err)
        }
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::CommandFailed {
            command: "git config --global delta.syntax-theme".to_string(),
            code: output.status.code(),
            stderr,
        });
    }

    Ok(())
}

/// Applies external theme targets outside the PowerShell script (Oh My Posh JSON and git/delta).
///
/// `bat`, `fzf`, and `PSReadLine` are applied automatically through `vellum-generated.ps1`.
/// Non-fatal failures are returned as human-readable warnings.
pub fn apply_theme_targets(cfg: &VellumConfig, theme: &ThemePreset) -> AppResult<Vec<String>> {
    let mut warnings = Vec::new();

    if cfg.theme.sync_omp {
        let omp_path = Path::new(&cfg.meta.omp_config_path);
        if let Err(err) = apply_omp_palette(omp_path, theme) {
            warnings.push(format!("Falha ao atualizar paleta do Oh My Posh: {err}"));
        }
    }

    if cfg.theme.sync_delta {
        if let Err(err) = apply_delta_theme(&theme.delta_theme) {
            warnings.push(format!("Falha ao atualizar tema do delta via git: {err}"));
        }
    }

    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::model::theme::find_theme;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vellum_theme_apply_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolve_active_theme_finds_builtin_custom_and_errors() {
        let mut cfg = VellumConfig::default();
        cfg.theme.active_theme_id = "nord".to_string();
        assert_eq!(resolve_active_theme(&cfg).unwrap().name, "Nord");

        let mut custom = find_theme("dracula").unwrap();
        custom.id = "my-custom".to_string();
        custom.name = "My Custom".to_string();
        cfg.theme.custom_themes.push(custom);
        cfg.theme.active_theme_id = "my-custom".to_string();
        assert_eq!(resolve_active_theme(&cfg).unwrap().name, "My Custom");

        cfg.theme.active_theme_id = "nonexistent-theme".to_string();
        let err = resolve_active_theme(&cfg).unwrap_err();
        assert!(matches!(err, AppError::ThemeNotFound(_)));
    }

    #[test]
    fn apply_omp_palette_preserves_blocks_and_custom_fields() {
        let dir = temp_dir("omp-preserve");
        let omp_path = dir.join("custom.omp.json");
        let backups_dir = dir.join("backups");

        let original = json!({
            "$schema": "https://example.com/schema.json",
            "palette": {
                "os": "#000000",
                "closer": "p:os",
                "pink": "#111111",
                "lavender": "#222222",
                "blue": "#333333",
                "peach": "#444444",
                "custom_accent": "#abcdef"
            },
            "blocks": [
                {
                    "type": "prompt",
                    "alignment": "left",
                    "segments": [
                        { "type": "os", "template": "custom-os" },
                        { "type": "custom_seg", "foreground": "p:custom_accent" }
                    ]
                }
            ],
            "final_space": true,
            "version": 4,
            "my_custom_top_level": 42
        });
        fs::write(&omp_path, serde_json::to_string_pretty(&original).unwrap()).unwrap();

        let nord = find_theme("nord").unwrap();
        apply_omp_palette_with_backup(&omp_path, &nord, Some(&backups_dir))
            .expect("apply nord palette");

        let updated: Value =
            serde_json::from_str(&fs::read_to_string(&omp_path).unwrap()).unwrap();

        // Palette keys updated to Nord.
        let palette = updated["palette"].as_object().unwrap();
        assert_eq!(palette["os"], nord.omp_palette.os);
        assert_eq!(palette["closer"], nord.omp_palette.closer);
        assert_eq!(palette["pink"], nord.omp_palette.pink);
        assert_eq!(palette["lavender"], nord.omp_palette.lavender);
        assert_eq!(palette["blue"], nord.omp_palette.blue);
        assert_eq!(palette["peach"], nord.omp_palette.peach);
        // Unrelated palette entry preserved.
        assert_eq!(palette["custom_accent"], "#abcdef");

        // All blocks, segments, and top-level fields preserved untouched.
        assert_eq!(updated["blocks"], original["blocks"]);
        assert_eq!(updated["$schema"], original["$schema"]);
        assert_eq!(updated["final_space"], true);
        assert_eq!(updated["version"], 4);
        assert_eq!(updated["my_custom_top_level"], 42);

        // Backup created once when changed.
        let backup_count = fs::read_dir(&backups_dir).unwrap().count();
        assert_eq!(backup_count, 1);

        // Re-applying the same palette must be a no-op (no extra backup created).
        apply_omp_palette_with_backup(&omp_path, &nord, Some(&backups_dir))
            .expect("reapply nord palette");
        let backup_count_after = fs::read_dir(&backups_dir).unwrap().count();
        assert_eq!(backup_count_after, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_delta_theme_rejects_flag_like_and_control_values() {
        assert!(apply_delta_theme("").is_err());
        assert!(apply_delta_theme("--unset").is_err());
        assert!(apply_delta_theme("  -c").is_err());
        assert!(apply_delta_theme("Nord\n--evil").is_err());
    }

    #[test]
    fn apply_omp_palette_creates_minimal_config_when_missing() {
        let dir = temp_dir("omp-create");
        let omp_path = dir.join("missing.omp.json");
        let mocha = find_theme("catppuccin-mocha").unwrap();

        apply_omp_palette_with_backup(&omp_path, &mocha, None).expect("create omp");
        assert!(omp_path.exists());

        let parsed: Value =
            serde_json::from_str(&fs::read_to_string(&omp_path).unwrap()).unwrap();
        assert_eq!(parsed["version"], 4);
        assert_eq!(parsed["final_space"], true);
        assert!(parsed["blocks"].is_array());
        assert_eq!(parsed["palette"]["pink"], mocha.omp_palette.pink);

        let _ = fs::remove_dir_all(&dir);
    }
}
