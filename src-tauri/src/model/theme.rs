use serde::{Deserialize, Serialize};

/// Palette keys used in the user's Oh My Posh JSON theme (`catppuccin_mocha.omp.json`).
/// Each value may be a hex color (`#RRGGBB`) or an Oh My Posh palette reference (`p:*`, e.g. `p:os`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OmpPalette {
    pub os: String,
    pub closer: String,
    pub pink: String,
    pub lavender: String,
    pub blue: String,
    pub peach: String,
}

/// Colors passed to `Set-PSReadLineOption -Colors`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PsReadLineColors {
    pub inline_prediction: String,
    pub list_prediction: String,
    pub list_prediction_selected: String,
}

/// UI tokens used by the Vellum desktop interface to preview and reflect the active theme.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiTokens {
    pub bg: String,
    pub surface: String,
    pub surface_alt: String,
    pub border: String,
    pub fg: String,
    pub muted: String,
    pub accent: String,
    pub accent_2: String,
    pub danger: String,
    pub success: String,
    pub warning: String,
}

/// Unified theme preset targeting bat, delta, Oh My Posh, fzf, PSReadLine, and the Vellum UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemePreset {
    pub id: String,
    pub name: String,
    pub is_dark: bool,
    pub bat_theme: String,
    pub delta_theme: String,
    pub omp_palette: OmpPalette,
    pub fzf_opts: String,
    pub psreadline_colors: PsReadLineColors,
    pub ui_tokens: UiTokens,
}

#[allow(clippy::too_many_arguments)]
fn build_fzf_opts(
    bg: &str,
    bg_plus: &str,
    selected_bg: &str,
    border: &str,
    fg: &str,
    spinner: &str,
    hl: &str,
    info: &str,
    marker: &str,
) -> String {
    format!(
        "--color=bg+:{bg_plus},bg:{bg},spinner:{spinner},hl:{hl} \
         --color=fg:{fg},header:{hl},info:{info},pointer:{spinner} \
         --color=marker:{marker},fg+:{fg},prompt:{info},hl+:{hl} \
         --color=selected-bg:{selected_bg},border:{border},label:{fg} \
         --height 60% --layout=reverse --border=rounded"
    )
}

/// Returns the 8 built-in theme presets.
/// Every `bat_theme` and `delta_theme` value is verified to exist in both `bat --list-themes`
/// and `delta --list-syntax-themes` on this machine.
pub fn builtin_themes() -> Vec<ThemePreset> {
    vec![
        ThemePreset {
            id: "catppuccin-mocha".to_string(),
            name: "Catppuccin Mocha".to_string(),
            is_dark: true,
            bat_theme: "Catppuccin Mocha".to_string(),
            delta_theme: "Catppuccin Mocha".to_string(),
            omp_palette: OmpPalette {
                os: "#ACB0BE".to_string(),
                closer: "p:os".to_string(),
                pink: "#F5C2E7".to_string(),
                lavender: "#B4BEFE".to_string(),
                blue: "#89B4FA".to_string(),
                peach: "#FAB387".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#1e1e2e", "#313244", "#45475a", "#313244", "#cdd6f4", "#f5e0dc", "#f38ba8",
                "#cba6f7", "#b4befe",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#6c7086".to_string(),
                list_prediction: "#cba6f7".to_string(),
                list_prediction_selected: "#313244".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#1e1e2e".to_string(),
                surface: "#181825".to_string(),
                surface_alt: "#313244".to_string(),
                border: "#45475a".to_string(),
                fg: "#cdd6f4".to_string(),
                muted: "#a6adc8".to_string(),
                accent: "#cba6f7".to_string(),
                accent_2: "#89b4fa".to_string(),
                danger: "#f38ba8".to_string(),
                success: "#a6e3a1".to_string(),
                warning: "#f9e2af".to_string(),
            },
        },
        ThemePreset {
            id: "catppuccin-macchiato".to_string(),
            name: "Catppuccin Macchiato".to_string(),
            is_dark: true,
            bat_theme: "Catppuccin Macchiato".to_string(),
            delta_theme: "Catppuccin Macchiato".to_string(),
            omp_palette: OmpPalette {
                os: "#a5adcb".to_string(),
                closer: "#a5adcb".to_string(),
                pink: "#f5bde6".to_string(),
                lavender: "#b7bdf8".to_string(),
                blue: "#8aadf4".to_string(),
                peach: "#f5a97f".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#24273a", "#363a4f", "#494d64", "#363a4f", "#cad3f5", "#f4dbd6", "#ed8796",
                "#c6a0f6", "#b7bdf8",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#6e738d".to_string(),
                list_prediction: "#c6a0f6".to_string(),
                list_prediction_selected: "#363a4f".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#24273a".to_string(),
                surface: "#1e2030".to_string(),
                surface_alt: "#363a4f".to_string(),
                border: "#494d64".to_string(),
                fg: "#cad3f5".to_string(),
                muted: "#a5adcb".to_string(),
                accent: "#c6a0f6".to_string(),
                accent_2: "#8aadf4".to_string(),
                danger: "#ed8796".to_string(),
                success: "#a6da95".to_string(),
                warning: "#eed49f".to_string(),
            },
        },
        ThemePreset {
            id: "catppuccin-frappe".to_string(),
            name: "Catppuccin Frappe".to_string(),
            is_dark: true,
            bat_theme: "Catppuccin Frappe".to_string(),
            delta_theme: "Catppuccin Frappe".to_string(),
            omp_palette: OmpPalette {
                os: "#a5adce".to_string(),
                closer: "#a5adce".to_string(),
                pink: "#f4b8e4".to_string(),
                lavender: "#babbf1".to_string(),
                blue: "#8caaee".to_string(),
                peach: "#ef9f76".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#303446", "#414559", "#51576d", "#414559", "#c6d0f5", "#f2d5cf", "#e78284",
                "#ca9ee6", "#babbf1",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#737994".to_string(),
                list_prediction: "#ca9ee6".to_string(),
                list_prediction_selected: "#414559".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#303446".to_string(),
                surface: "#292c3c".to_string(),
                surface_alt: "#414559".to_string(),
                border: "#51576d".to_string(),
                fg: "#c6d0f5".to_string(),
                muted: "#a5adce".to_string(),
                accent: "#ca9ee6".to_string(),
                accent_2: "#8caaee".to_string(),
                danger: "#e78284".to_string(),
                success: "#a6d189".to_string(),
                warning: "#e5c890".to_string(),
            },
        },
        ThemePreset {
            id: "catppuccin-latte".to_string(),
            name: "Catppuccin Latte".to_string(),
            is_dark: false,
            bat_theme: "Catppuccin Latte".to_string(),
            delta_theme: "Catppuccin Latte".to_string(),
            omp_palette: OmpPalette {
                os: "#6c6f85".to_string(),
                closer: "#6c6f85".to_string(),
                pink: "#ea76cb".to_string(),
                lavender: "#7287fd".to_string(),
                blue: "#1e66f5".to_string(),
                peach: "#fe640b".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#eff1f5", "#ccd0da", "#bcc0cc", "#ccd0da", "#4c4f69", "#dc8a78", "#d20f39",
                "#8839ef", "#7287fd",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#9ca0b0".to_string(),
                list_prediction: "#8839ef".to_string(),
                list_prediction_selected: "#ccd0da".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#eff1f5".to_string(),
                surface: "#e6e9ef".to_string(),
                surface_alt: "#ccd0da".to_string(),
                border: "#bcc0cc".to_string(),
                fg: "#4c4f69".to_string(),
                muted: "#6c6f85".to_string(),
                accent: "#8839ef".to_string(),
                accent_2: "#1e66f5".to_string(),
                danger: "#d20f39".to_string(),
                success: "#40a02b".to_string(),
                warning: "#df8e1d".to_string(),
            },
        },
        ThemePreset {
            id: "dracula".to_string(),
            name: "Dracula".to_string(),
            is_dark: true,
            bat_theme: "Dracula".to_string(),
            delta_theme: "Dracula".to_string(),
            omp_palette: OmpPalette {
                os: "#6272a4".to_string(),
                closer: "#6272a4".to_string(),
                pink: "#ff79c6".to_string(),
                lavender: "#bd93f9".to_string(),
                blue: "#8be9fd".to_string(),
                peach: "#ffb86c".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#282a36", "#44475a", "#44475a", "#6272a4", "#f8f8f2", "#ffb86c", "#ff79c6",
                "#bd93f9", "#50fa7b",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#6272a4".to_string(),
                list_prediction: "#bd93f9".to_string(),
                list_prediction_selected: "#44475a".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#282a36".to_string(),
                surface: "#21222c".to_string(),
                surface_alt: "#343746".to_string(),
                border: "#44475a".to_string(),
                fg: "#f8f8f2".to_string(),
                muted: "#a4adc6".to_string(),
                accent: "#bd93f9".to_string(),
                accent_2: "#8be9fd".to_string(),
                danger: "#ff5555".to_string(),
                success: "#50fa7b".to_string(),
                warning: "#f1fa8c".to_string(),
            },
        },
        ThemePreset {
            id: "nord".to_string(),
            name: "Nord".to_string(),
            is_dark: true,
            bat_theme: "Nord".to_string(),
            delta_theme: "Nord".to_string(),
            omp_palette: OmpPalette {
                os: "#d8dee9".to_string(),
                closer: "#d8dee9".to_string(),
                pink: "#b48ead".to_string(),
                lavender: "#81a1c1".to_string(),
                blue: "#88c0d0".to_string(),
                peach: "#d08770".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#2e3440", "#3b4252", "#434c5e", "#4c566a", "#eceff4", "#ebcb8b", "#bf616a",
                "#88c0d0", "#a3be8c",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#616e88".to_string(),
                list_prediction: "#88c0d0".to_string(),
                list_prediction_selected: "#3b4252".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#2e3440".to_string(),
                surface: "#272c36".to_string(),
                surface_alt: "#3b4252".to_string(),
                border: "#4c566a".to_string(),
                fg: "#eceff4".to_string(),
                muted: "#d8dee9".to_string(),
                accent: "#88c0d0".to_string(),
                accent_2: "#81a1c1".to_string(),
                danger: "#bf616a".to_string(),
                success: "#a3be8c".to_string(),
                warning: "#ebcb8b".to_string(),
            },
        },
        ThemePreset {
            id: "gruvbox-dark".to_string(),
            name: "Gruvbox Dark".to_string(),
            is_dark: true,
            bat_theme: "gruvbox-dark".to_string(),
            delta_theme: "gruvbox-dark".to_string(),
            omp_palette: OmpPalette {
                os: "#a89984".to_string(),
                closer: "#a89984".to_string(),
                pink: "#d3869b".to_string(),
                lavender: "#83a598".to_string(),
                blue: "#458588".to_string(),
                peach: "#fe8019".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#282828", "#3c3836", "#504945", "#504945", "#ebdbb2", "#fabd2f", "#fb4934",
                "#d3869b", "#b8bb26",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#928374".to_string(),
                list_prediction: "#fabd2f".to_string(),
                list_prediction_selected: "#3c3836".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#282828".to_string(),
                surface: "#1d2021".to_string(),
                surface_alt: "#3c3836".to_string(),
                border: "#504945".to_string(),
                fg: "#ebdbb2".to_string(),
                muted: "#a89984".to_string(),
                accent: "#fe8019".to_string(),
                accent_2: "#83a598".to_string(),
                danger: "#fb4934".to_string(),
                success: "#b8bb26".to_string(),
                warning: "#fabd2f".to_string(),
            },
        },
        ThemePreset {
            id: "gruvbox-light".to_string(),
            name: "Gruvbox Light".to_string(),
            is_dark: false,
            bat_theme: "gruvbox-light".to_string(),
            delta_theme: "gruvbox-light".to_string(),
            omp_palette: OmpPalette {
                os: "#7c6f64".to_string(),
                closer: "#7c6f64".to_string(),
                pink: "#8f3f71".to_string(),
                lavender: "#076678".to_string(),
                blue: "#458588".to_string(),
                peach: "#af3a03".to_string(),
            },
            fzf_opts: build_fzf_opts(
                "#fbf1c7", "#ebdbb2", "#d5c4a1", "#bdae93", "#3c3836", "#b57614", "#9d0006",
                "#8f3f71", "#79740e",
            ),
            psreadline_colors: PsReadLineColors {
                inline_prediction: "#928374".to_string(),
                list_prediction: "#af3a03".to_string(),
                list_prediction_selected: "#ebdbb2".to_string(),
            },
            ui_tokens: UiTokens {
                bg: "#fbf1c7".to_string(),
                surface: "#f2e5bc".to_string(),
                surface_alt: "#ebdbb2".to_string(),
                border: "#d5c4a1".to_string(),
                fg: "#3c3836".to_string(),
                muted: "#7c6f64".to_string(),
                accent: "#af3a03".to_string(),
                accent_2: "#076678".to_string(),
                danger: "#9d0006".to_string(),
                success: "#79740e".to_string(),
                warning: "#b57614".to_string(),
            },
        },
    ]
}

/// Finds a built-in theme preset by its stable ID.
pub fn find_theme(id: &str) -> Option<ThemePreset> {
    builtin_themes().into_iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn builtin_themes_match_verified_set_and_counts() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 8);

        let ids: HashSet<&str> = themes.iter().map(|t| t.id.as_str()).collect();
        for expected in [
            "catppuccin-mocha",
            "catppuccin-macchiato",
            "catppuccin-frappe",
            "catppuccin-latte",
            "dracula",
            "nord",
            "gruvbox-dark",
            "gruvbox-light",
        ] {
            assert!(ids.contains(expected), "missing theme {expected}");
        }

        let dark_count = themes.iter().filter(|t| t.is_dark).count();
        let light_count = themes.iter().filter(|t| !t.is_dark).count();
        assert_eq!(dark_count, 6);
        assert_eq!(light_count, 2);

        for t in &themes {
            assert_eq!(t.bat_theme, t.delta_theme);
            assert!(t.fzf_opts.contains("--height 60% --layout=reverse --border=rounded"));
        }
    }

    #[test]
    fn mocha_matches_user_profile_colors() {
        let mocha = find_theme("catppuccin-mocha").expect("mocha exists");
        assert_eq!(
            mocha.fzf_opts,
            "--color=bg+:#313244,bg:#1e1e2e,spinner:#f5e0dc,hl:#f38ba8 \
             --color=fg:#cdd6f4,header:#f38ba8,info:#cba6f7,pointer:#f5e0dc \
             --color=marker:#b4befe,fg+:#cdd6f4,prompt:#cba6f7,hl+:#f38ba8 \
             --color=selected-bg:#45475a,border:#313244,label:#cdd6f4 \
             --height 60% --layout=reverse --border=rounded"
        );
        assert_eq!(mocha.psreadline_colors.inline_prediction, "#6c7086");
        assert_eq!(mocha.psreadline_colors.list_prediction, "#cba6f7");
        assert_eq!(mocha.psreadline_colors.list_prediction_selected, "#313244");
        assert_eq!(mocha.omp_palette.closer, "p:os");
        assert_eq!(mocha.omp_palette.pink, "#F5C2E7");
        assert_eq!(mocha.omp_palette.lavender, "#B4BEFE");
        assert_eq!(mocha.omp_palette.blue, "#89B4FA");
        assert_eq!(mocha.omp_palette.peach, "#FAB387");
    }
}
