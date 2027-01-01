use std::fs;
use std::path::{Path, PathBuf};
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

/// Resolves Oh My Posh palette references (`p:os`, `p:closer`, etc.) with multi-hop and cycle protection.
fn resolve_omp_color_hex<'a>(palette: &'a crate::model::theme::OmpPalette, val: &'a str) -> &'a str {
    let mut current = val;
    for _ in 0..6 {
        if let Some(key) = current.strip_prefix("p:") {
            let next = match key {
                "os" => &palette.os,
                "closer" => &palette.closer,
                "pink" => &palette.pink,
                "lavender" => &palette.lavender,
                "blue" => &palette.blue,
                "peach" => &palette.peach,
                _ => return "#89B4FA",
            };
            if next == current {
                return "#89B4FA";
            }
            current = next;
        } else {
            return current;
        }
    }
    "#89B4FA"
}

/// Strips JSONC comments (`//`, `/* ... */`) and trailing commas outside string literals so
/// Windows Terminal `settings.json` files with user comments parse cleanly.
fn strip_jsonc(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escape = false;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if ch == ',' {
            let mut look = i + 1;
            while look < bytes.len() && (bytes[look] as char).is_ascii_whitespace() {
                look += 1;
            }
            if look < bytes.len() && matches!(bytes[look], b'}' | b']') {
                i += 1;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }

    out
}

/// Builds a complete Windows Terminal colorScheme JSON object for `theme`.
/// Uses official verified palettes for built-in themes and derives clean colors for custom themes.
pub fn build_windows_terminal_scheme(theme: &ThemePreset) -> Value {
    let name = &theme.name;
    match theme.id.as_str() {
        "catppuccin-mocha" => json!({
            "name": name, "background": "#1E1E2E", "foreground": "#CDD6F4",
            "cursorColor": "#F5E0DC", "selectionBackground": "#585B70",
            "black": "#45475A", "red": "#F38BA8", "green": "#A6E3A1", "yellow": "#F9E2AF",
            "blue": "#89B4FA", "purple": "#F5C2E7", "cyan": "#94E2D5", "white": "#BAC2DE",
            "brightBlack": "#585B70", "brightRed": "#F38BA8", "brightGreen": "#A6E3A1", "brightYellow": "#F9E2AF",
            "brightBlue": "#89B4FA", "brightPurple": "#F5C2E7", "brightCyan": "#94E2D5", "brightWhite": "#A6ADC8"
        }),
        "catppuccin-macchiato" => json!({
            "name": name, "background": "#24273A", "foreground": "#CAD3F5",
            "cursorColor": "#F4DBD6", "selectionBackground": "#5B6078",
            "black": "#494D64", "red": "#ED8796", "green": "#A6DA95", "yellow": "#EED49F",
            "blue": "#8AADF4", "purple": "#F5BDE6", "cyan": "#8BD5CA", "white": "#B8C0E0",
            "brightBlack": "#5B6078", "brightRed": "#ED8796", "brightGreen": "#A6DA95", "brightYellow": "#EED49F",
            "brightBlue": "#8AADF4", "brightPurple": "#F5BDE6", "brightCyan": "#8BD5CA", "brightWhite": "#A5ADCB"
        }),
        "catppuccin-frappe" => json!({
            "name": name, "background": "#303446", "foreground": "#C6D0F5",
            "cursorColor": "#F2D5CF", "selectionBackground": "#626880",
            "black": "#51576D", "red": "#E78284", "green": "#A6D189", "yellow": "#E5C890",
            "blue": "#8CAAEE", "purple": "#F4B8E4", "cyan": "#81C8BE", "white": "#B5BFE2",
            "brightBlack": "#626880", "brightRed": "#E78284", "brightGreen": "#A6D189", "brightYellow": "#E5C890",
            "brightBlue": "#8CAAEE", "brightPurple": "#F4B8E4", "brightCyan": "#81C8BE", "brightWhite": "#A5ADCE"
        }),
        "catppuccin-latte" => json!({
            "name": name, "background": "#EFF1F5", "foreground": "#4C4F69",
            "cursorColor": "#DC8A78", "selectionBackground": "#ACB0BE",
            "black": "#5C5F77", "red": "#D20F39", "green": "#40A02B", "yellow": "#DF8E1D",
            "blue": "#1E66F5", "purple": "#EA76CB", "cyan": "#179299", "white": "#ACB0BE",
            "brightBlack": "#6C6F85", "brightRed": "#D20F39", "brightGreen": "#40A02B", "brightYellow": "#DF8E1D",
            "brightBlue": "#1E66F5", "brightPurple": "#EA76CB", "brightCyan": "#179299", "brightWhite": "#BCC0CC"
        }),
        "dracula" => json!({
            "name": name, "background": "#282A36", "foreground": "#F8F8F2",
            "cursorColor": "#F8F8F2", "selectionBackground": "#44475A",
            "black": "#21222C", "red": "#FF5555", "green": "#50FA7B", "yellow": "#F1FA8C",
            "blue": "#BD93F9", "purple": "#FF79C6", "cyan": "#8BE9FD", "white": "#F8F8F2",
            "brightBlack": "#6272A4", "brightRed": "#FF6E6E", "brightGreen": "#69FF94", "brightYellow": "#FFFFA5",
            "brightBlue": "#D6ACFF", "brightPurple": "#FF92DF", "brightCyan": "#A4FFFF", "brightWhite": "#FFFFFF"
        }),
        "nord" => json!({
            "name": name, "background": "#2E3440", "foreground": "#D8DEE9",
            "cursorColor": "#D8DEE9", "selectionBackground": "#434C5E",
            "black": "#3B4252", "red": "#BF616A", "green": "#A3BE8C", "yellow": "#EBCB8B",
            "blue": "#81A1C1", "purple": "#B48EAD", "cyan": "#88C0D0", "white": "#E5E9F0",
            "brightBlack": "#4C566A", "brightRed": "#BF616A", "brightGreen": "#A3BE8C", "brightYellow": "#EBCB8B",
            "brightBlue": "#81A1C1", "brightPurple": "#B48EAD", "brightCyan": "#8FBCBB", "brightWhite": "#ECEFF4"
        }),
        "gruvbox-dark" => json!({
            "name": name, "background": "#282828", "foreground": "#EBDBB2",
            "cursorColor": "#EBDBB2", "selectionBackground": "#504945",
            "black": "#282828", "red": "#CC241D", "green": "#98971A", "yellow": "#D79921",
            "blue": "#458588", "purple": "#B16286", "cyan": "#689D6A", "white": "#A89984",
            "brightBlack": "#928374", "brightRed": "#FB4934", "brightGreen": "#B8BB26", "brightYellow": "#FABD2F",
            "brightBlue": "#83A598", "brightPurple": "#D3869B", "brightCyan": "#8EC07C", "brightWhite": "#EBDBB2"
        }),
        "gruvbox-light" => json!({
            "name": name, "background": "#FBF1C7", "foreground": "#3C3836",
            "cursorColor": "#3C3836", "selectionBackground": "#D5C4A1",
            "black": "#FBF1C7", "red": "#CC241D", "green": "#98971A", "yellow": "#D79921",
            "blue": "#458588", "purple": "#B16286", "cyan": "#689D6A", "white": "#7C6F64",
            "brightBlack": "#928374", "brightRed": "#9D0006", "brightGreen": "#79740E", "brightYellow": "#B57614",
            "brightBlue": "#076678", "brightPurple": "#8F3F71", "brightCyan": "#427B58", "brightWhite": "#3C3836"
        }),
        _ => {
            let ui = &theme.ui_tokens;
            let pink = resolve_omp_color_hex(&theme.omp_palette, &theme.omp_palette.pink);
            let blue = resolve_omp_color_hex(&theme.omp_palette, &theme.omp_palette.blue);
            let lavender = resolve_omp_color_hex(&theme.omp_palette, &theme.omp_palette.lavender);
            let peach = resolve_omp_color_hex(&theme.omp_palette, &theme.omp_palette.peach);
            json!({
                "name": name, "background": ui.bg, "foreground": ui.fg,
                "cursorColor": ui.accent, "selectionBackground": ui.surface_alt,
                "black": ui.surface, "red": ui.danger, "green": ui.success, "yellow": ui.warning,
                "blue": blue, "purple": pink, "cyan": ui.accent_2, "white": ui.fg,
                "brightBlack": ui.muted, "brightRed": ui.danger, "brightGreen": ui.success, "brightYellow": peach,
                "brightBlue": lavender, "brightPurple": pink, "brightCyan": ui.accent_2, "brightWhite": ui.fg
            })
        }
    }
}

fn find_windows_terminal_settings() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let base = PathBuf::from(local);
    let candidates = [
        base.join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json"),
        base.join("Packages")
            .join("Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json"),
        base.join("Microsoft")
            .join("Windows Terminal")
            .join("settings.json"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

pub(crate) fn apply_windows_terminal_theme_to_path(
    wt_path: &Path,
    theme: &ThemePreset,
    backups_dir: Option<&Path>,
) -> AppResult<bool> {
    let raw = fs::read_to_string(wt_path)?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let clean_json = strip_jsonc(stripped);
    let mut root: Value = serde_json::from_str(&clean_json)?;
    let original_snapshot = root.clone();

    let scheme = build_windows_terminal_scheme(theme);
    let scheme_name = theme.name.clone();

    let root_obj = root.as_object_mut().ok_or_else(|| {
        AppError::Validation(format!(
            "settings.json do Windows Terminal inválido: {}",
            wt_path.display()
        ))
    })?;

    // Upsert scheme inside "schemes" preserving all other user schemes.
    let schemes_val = root_obj
        .entry("schemes".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !schemes_val.is_array() {
        *schemes_val = Value::Array(Vec::new());
    }
    if let Some(schemes) = schemes_val.as_array_mut() {
        if let Some(existing) = schemes
            .iter_mut()
            .find(|s| s.get("name").and_then(Value::as_str) == Some(scheme_name.as_str()))
        {
            *existing = scheme;
        } else {
            schemes.push(scheme);
        }
    }

    // Update only profiles.defaults.colorScheme, preserving opacity, useAcrylic, font, etc.
    let profiles_val = root_obj
        .entry("profiles".to_string())
        .or_insert_with(|| json!({}));
    if let Some(profiles_obj) = profiles_val.as_object_mut() {
        let defaults_val = profiles_obj
            .entry("defaults".to_string())
            .or_insert_with(|| json!({}));
        if let Some(defaults_obj) = defaults_val.as_object_mut() {
            defaults_obj.insert("colorScheme".to_string(), Value::String(scheme_name));
        }
    }

    if root == original_snapshot {
        return Ok(false);
    }

    if let Some(dir) = backups_dir {
        backup_file_to_dir(wt_path, dir, "wt", "json")?;
    }

    let mut serialized = serde_json::to_string_pretty(&root)?;
    serialized.push('\n');
    atomic_write_utf8(wt_path, &serialized)?;
    Ok(true)
}

/// Applies the active theme's full colorScheme (background, foreground, cursor, 16 ANSI colors)
/// to Windows Terminal's `settings.json` so the terminal updates immediately without losing opacity,
/// acrylic, fonts, or keybindings.
pub fn apply_windows_terminal_theme(theme: &ThemePreset) -> AppResult<Option<String>> {
    let Some(wt_path) = find_windows_terminal_settings() else {
        return Ok(Some(
            "Windows Terminal settings.json não encontrado — o fundo do terminal não foi alterado."
                .to_string(),
        ));
    };
    let dir = config_store::backups_dir()?;
    apply_windows_terminal_theme_to_path(&wt_path, theme, Some(&dir))?;
    Ok(None)
}

/// Removes an orphaned scheme entry by name from Windows Terminal's `settings.json`.
pub fn remove_windows_terminal_scheme(scheme_name: &str) -> AppResult<bool> {
    let Some(wt_path) = find_windows_terminal_settings() else {
        return Ok(false);
    };
    let raw = fs::read_to_string(&wt_path)?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let clean_json = strip_jsonc(stripped);
    let mut root: Value = serde_json::from_str(&clean_json)?;
    let Some(schemes) = root.get_mut("schemes").and_then(Value::as_array_mut) else {
        return Ok(false);
    };
    let before = schemes.len();
    schemes.retain(|s| s.get("name").and_then(Value::as_str) != Some(scheme_name));
    if schemes.len() == before {
        return Ok(false);
    }
    let dir = config_store::backups_dir()?;
    backup_file_to_dir(&wt_path, &dir, "wt", "json")?;
    let mut serialized = serde_json::to_string_pretty(&root)?;
    serialized.push('\n');
    atomic_write_utf8(&wt_path, &serialized)?;
    Ok(true)
}

/// Applies external theme targets outside the PowerShell script (Oh My Posh JSON, git/delta,
/// and Windows Terminal colorScheme/background).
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

    if cfg.theme.sync_windows_terminal {
        match apply_windows_terminal_theme(theme) {
            Ok(Some(msg)) => warnings.push(msg),
            Ok(None) => {}
            Err(err) => warnings.push(format!(
                "Falha ao atualizar fundo/esquema do Windows Terminal: {err}"
            )),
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

    #[test]
    fn apply_windows_terminal_upserts_scheme_and_preserves_user_settings() {
        let dir = temp_dir("wt-sync");
        let wt_path = dir.join("settings.json");
        let backups_dir = dir.join("backups");

        let original = json!({
            "defaultProfile": "{574e775e-4f2a-5b96-ac1e-a2962a402336}",
            "profiles": {
                "defaults": {
                    "colorScheme": "Catppuccin Mocha",
                    "opacity": 94,
                    "useAcrylic": true,
                    "font": { "face": "JetBrainsMono Nerd Font" }
                },
                "list": [
                    { "name": "PowerShell", "guid": "{574e775e-4f2a-5b96-ac1e-a2962a402336}" }
                ]
            },
            "schemes": [
                { "name": "My Existing Scheme", "background": "#101010" }
            ]
        });
        fs::write(&wt_path, serde_json::to_string_pretty(&original).unwrap()).unwrap();

        let gruvbox = find_theme("gruvbox-light").unwrap();
        let changed = apply_windows_terminal_theme_to_path(&wt_path, &gruvbox, Some(&backups_dir))
            .expect("apply gruvbox-light");
        assert!(changed);

        let updated: Value = serde_json::from_str(&fs::read_to_string(&wt_path).unwrap()).unwrap();
        assert_eq!(updated["profiles"]["defaults"]["colorScheme"], "Gruvbox Light");
        assert_eq!(updated["profiles"]["defaults"]["opacity"], 94);
        assert_eq!(updated["profiles"]["defaults"]["useAcrylic"], true);
        assert_eq!(
            updated["profiles"]["defaults"]["font"]["face"],
            "JetBrainsMono Nerd Font"
        );
        assert_eq!(updated["profiles"]["list"], original["profiles"]["list"]);

        let schemes = updated["schemes"].as_array().unwrap();
        assert_eq!(schemes.len(), 2);
        assert!(schemes.iter().any(|s| s["name"] == "My Existing Scheme"));
        assert!(schemes
            .iter()
            .any(|s| s["name"] == "Gruvbox Light" && s["background"] == "#FBF1C7"));

        // Second identical apply must be a no-op without extra backup.
        let changed_again =
            apply_windows_terminal_theme_to_path(&wt_path, &gruvbox, Some(&backups_dir))
                .expect("reapply gruvbox-light");
        assert!(!changed_again);
        assert_eq!(fs::read_dir(&backups_dir).unwrap().count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn strip_jsonc_handles_comments_trailing_commas_and_strings() {
        let raw = r#"{
            // comment with "url": "https://example.com"
            "url": "https://example.com//not-a-comment",
            /* block comment */
            "arr": [1, 2, ],
        }"#;
        let cleaned = strip_jsonc(raw);
        let val: Value = serde_json::from_str(&cleaned).expect("parse cleaned jsonc");
        assert_eq!(val["url"], "https://example.com//not-a-comment");
        assert_eq!(val["arr"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn resolve_omp_color_hex_handles_chains_and_cycles() {
        let palette = crate::model::theme::OmpPalette {
            os: "p:blue".to_string(),
            closer: "p:os".to_string(),
            pink: "#F5C2E7".to_string(),
            lavender: "p:lavender".to_string(), // cycle!
            blue: "#89B4FA".to_string(),
            peach: "#FAB387".to_string(),
        };
        assert_eq!(resolve_omp_color_hex(&palette, &palette.closer), "#89B4FA");
        assert_eq!(resolve_omp_color_hex(&palette, &palette.lavender), "#89B4FA");
    }
}
