use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::model::config::{CheatsheetItem, ProfileAliases, ProfileConfig, ProfileFunctions};
use crate::services::fs_util::read_text_lossless_legacy;
use crate::services::profile_gen::MANAGED_MARKER;

/// Non-destructive summary of settings detected in an existing PowerShell profile script.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportSummary {
    pub source_path: String,
    pub uses_managed_loader: bool,
    pub detected_profile: ProfileConfig,
    pub detected_cheatsheet: Vec<CheatsheetItem>,
    pub detected_bat_theme: Option<String>,
    pub detected_omp_config_path: Option<String>,
    pub detected_cache_dir: Option<String>,
    pub detected_features: Vec<String>,
    pub line_count: usize,
    pub warnings: Vec<String>,
}

/// Unescapes doubled PowerShell single-quote delimiters symmetrically with `ps_single_quote`.
fn unescape_ps_single(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}')
            && chars.peek() == Some(&ch)
        {
            out.push(ch);
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out
}

fn expand_ps_home_vars(raw: &str, warnings: &mut Vec<String>, label: &str) -> String {
    static HOME_PREFIX_RE: OnceLock<Regex> = OnceLock::new();
    static UNEXPANDED_VAR_RE: OnceLock<Regex> = OnceLock::new();

    let home_re = HOME_PREFIX_RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:\$HOME|\$\{HOME\}|\$env:USERPROFILE|\$\{env:USERPROFILE\})([\\/].*)?$")
            .expect("valid home prefix regex")
    });
    let var_re = UNEXPANDED_VAR_RE
        .get_or_init(|| Regex::new(r"\$(?:env:)?[A-Za-z_{]").expect("valid ps var regex"));

    let expanded = if let Some(caps) = home_re.captures(raw.trim()) {
        if let Some(home) = dirs::home_dir() {
            let home_str = home.to_string_lossy();
            let suffix = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            format!("{home_str}{suffix}")
        } else {
            raw.to_string()
        }
    } else {
        raw.to_string()
    };

    if var_re.is_match(&expanded) {
        warnings.push(format!(
            "O caminho detectado em '{label}' contém variável PowerShell não expandida: {expanded}"
        ));
    }

    expanded
}

fn extract_ps_var_string(
    content: &str,
    single_re: &Regex,
    double_re: &Regex,
) -> Option<String> {
    if let Some(caps) = single_re.captures(content) {
        return Some(unescape_ps_single(&caps[1]));
    }
    double_re.captures(content).map(|caps| caps[1].to_string())
}

fn extract_cheatsheet_items(content: &str) -> Vec<CheatsheetItem> {
    static ITEM_RE: OnceLock<Regex> = OnceLock::new();
    let item_re = ITEM_RE.get_or_init(|| {
        Regex::new(
            r"(?im)\[pscustomobject\]@\{\s*Cat\s*=\s*'((?:[^']|'')*)'\s*;\s*Comando\s*=\s*'((?:[^']|'')*)'\s*;\s*Desc\s*=\s*'((?:[^']|'')*)'\s*\}",
        )
        .expect("valid cheatsheet regex")
    });

    item_re
        .captures_iter(content)
        .map(|caps| CheatsheetItem {
            category: unescape_ps_single(&caps[1]),
            command: unescape_ps_single(&caps[2]),
            description: unescape_ps_single(&caps[3]),
        })
        .collect()
}

struct ProfileRegexes {
    bat_single: Regex,
    bat_double: Regex,
    omp_single: Regex,
    omp_double: Regex,
    cache_single: Regex,
    cache_double: Regex,
    ls_eza: Regex,
    ll: Regex,
    la: Regex,
    lt: Regex,
    cat_bat: Regex,
    lg_lazygit: Regex,
    cheats_ajuda: Regex,
    fn_y: Regex,
    fn_mkcd: Regex,
    fn_which: Regex,
    fn_ports: Regex,
    fn_reload: Regex,
    fn_ajuda: Regex,
    fn_update_cache: Regex,
    oh_my_posh: Regex,
    cached_init: Regex,
    bat_theme: Regex,
    fzf_theme: Regex,
    fzf_previews: Regex,
    terminal_icons: Regex,
    completion_predictor: Regex,
    psreadline_options: Regex,
    psfzf_lazy: Regex,
    winget_completer: Regex,
    zoxide: Regex,
    gh_completion: Regex,
}

fn profile_regexes() -> &'static ProfileRegexes {
    static REGEXES: OnceLock<ProfileRegexes> = OnceLock::new();
    REGEXES.get_or_init(|| ProfileRegexes {
        bat_single: Regex::new(r"(?im)\$env:BAT_THEME\s*=\s*'((?:[^']|'')*)'").unwrap(),
        bat_double: Regex::new(r#"(?im)\$env:BAT_THEME\s*=\s*"([^"]*)""#).unwrap(),
        omp_single: Regex::new(r"(?im)\$ompConfig\s*=\s*'((?:[^']|'')*)'").unwrap(),
        omp_double: Regex::new(r#"(?im)\$ompConfig\s*=\s*"([^"]*)""#).unwrap(),
        cache_single: Regex::new(r"(?im)\$script:ProfileCacheDir\s*=\s*'((?:[^']|'')*)'").unwrap(),
        cache_double: Regex::new(r#"(?im)\$script:ProfileCacheDir\s*=\s*"([^"]*)""#).unwrap(),
        ls_eza: Regex::new(r"(?im)^\s*function\s+ls\b[^\r\n]*\beza\b").unwrap(),
        ll: Regex::new(r"(?im)^\s*function\s+ll\b[^\r\n]*\beza\b").unwrap(),
        la: Regex::new(r"(?im)^\s*function\s+la\b[^\r\n]*\beza\b").unwrap(),
        lt: Regex::new(r"(?im)^\s*function\s+lt\b[^\r\n]*\beza\b").unwrap(),
        cat_bat: Regex::new(r"(?im)Set-Alias\s+(?:-Name\s+)?cat\s+(?:-Value\s+)?bat\b").unwrap(),
        lg_lazygit: Regex::new(r"(?im)Set-Alias\s+(?:-Name\s+)?lg\s+(?:-Value\s+)?lazygit\b")
            .unwrap(),
        cheats_ajuda: Regex::new(r"(?im)Set-Alias\s+(?:-Name\s+)?cheats\s+(?:-Value\s+)?ajuda\b")
            .unwrap(),
        fn_y: Regex::new(r"(?im)^\s*function\s+y\b").unwrap(),
        fn_mkcd: Regex::new(r"(?im)^\s*function\s+mkcd\b").unwrap(),
        fn_which: Regex::new(r"(?im)^\s*function\s+which\b").unwrap(),
        fn_ports: Regex::new(r"(?im)^\s*function\s+ports\b").unwrap(),
        fn_reload: Regex::new(r"(?im)^\s*function\s+reload\b").unwrap(),
        fn_ajuda: Regex::new(r"(?im)^\s*function\s+ajuda\b").unwrap(),
        fn_update_cache: Regex::new(r"(?im)^\s*function\s+Update-ProfileCache\b").unwrap(),
        oh_my_posh: Regex::new(r"(?im)\boh-my-posh\s+init\b").unwrap(),
        cached_init: Regex::new(r"(?im)^\s*function\s+Invoke-CachedInit\b").unwrap(),
        bat_theme: Regex::new(r"(?im)\$env:BAT_THEME\s*=").unwrap(),
        fzf_theme: Regex::new(r"(?im)\$env:FZF_DEFAULT_OPTS\s*=").unwrap(),
        fzf_previews: Regex::new(r"(?im)\$env:FZF_(?:CTRL_T|ALT_C)_OPTS\s*=").unwrap(),
        terminal_icons: Regex::new(r"(?im)Import-Module\s+(?:-Name\s+)?Terminal-Icons\b").unwrap(),
        completion_predictor: Regex::new(
            r"(?im)Import-Module\s+(?:-Name\s+)?CompletionPredictor\b",
        )
        .unwrap(),
        psreadline_options: Regex::new(r"(?im)\bSet-PSReadLineOption\b").unwrap(),
        psfzf_lazy: Regex::new(r"(?im)\b__Init-PSFzf\b|Import-Module\s+(?:-Name\s+)?PSFzf\b")
            .unwrap(),
        winget_completer: Regex::new(
            r"(?im)Register-ArgumentCompleter\b[^\r\n]*-CommandName\s+winget\b",
        )
        .unwrap(),
        zoxide: Regex::new(r"(?im)\bzoxide\s+init\b").unwrap(),
        gh_completion: Regex::new(r"(?im)\bgh\s+completion\b").unwrap(),
    })
}

/// Inspects an existing `Microsoft.PowerShell_profile.ps1` and detects enabled features, aliases,
/// helper functions, theme/path variables, and `ajuda` cheatsheet entries without modifying disk.
pub fn import_from_existing_profile(profile_path: &Path) -> AppResult<ImportSummary> {
    if !profile_path.exists() {
        return Err(AppError::NotFound(format!(
            "Perfil PowerShell não encontrado: {}",
            profile_path.display()
        )));
    }

    let (raw, encoding) = read_text_lossless_legacy(profile_path)?;
    let content = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let line_count = content.lines().count();
    let uses_managed_loader = content.contains(MANAGED_MARKER);
    let mut warnings = Vec::new();

    if matches!(encoding, "utf-16-le" | "utf-16-be" | "windows-1252") {
        warnings.push(format!(
            "Codificação legada detectada ({encoding}) no perfil; o conteúdo foi convertido com segurança para leitura UTF-8."
        ));
    }

    if uses_managed_loader {
        warnings.push(
            "Este perfil já usa o loader gerenciado do Vellum. Para importar as definições reais, aponte para o script gerado (vellum-generated.ps1) ou para um backup anterior."
                .to_string(),
        );
    }

    let rx = profile_regexes();

    let aliases = ProfileAliases {
        ls_eza: rx.ls_eza.is_match(content),
        ll: rx.ll.is_match(content),
        la: rx.la.is_match(content),
        lt: rx.lt.is_match(content),
        cat_bat: rx.cat_bat.is_match(content),
        lg_lazygit: rx.lg_lazygit.is_match(content),
        cheats_ajuda: rx.cheats_ajuda.is_match(content),
    };

    let functions = ProfileFunctions {
        y: rx.fn_y.is_match(content),
        mkcd: rx.fn_mkcd.is_match(content),
        which: rx.fn_which.is_match(content),
        ports: rx.fn_ports.is_match(content),
        reload: rx.fn_reload.is_match(content),
        ajuda: rx.fn_ajuda.is_match(content),
        update_profile_cache: rx.fn_update_cache.is_match(content),
    };

    let detected_profile = ProfileConfig {
        enable_oh_my_posh: rx.oh_my_posh.is_match(content),
        enable_cached_init: rx.cached_init.is_match(content),
        enable_bat_theme: rx.bat_theme.is_match(content),
        enable_fzf_theme: rx.fzf_theme.is_match(content),
        enable_fzf_previews: rx.fzf_previews.is_match(content),
        enable_terminal_icons_lazy: rx.terminal_icons.is_match(content),
        enable_completion_predictor: rx.completion_predictor.is_match(content),
        enable_psreadline_options: rx.psreadline_options.is_match(content),
        enable_psfzf_lazy: rx.psfzf_lazy.is_match(content),
        enable_winget_completer: rx.winget_completer.is_match(content),
        enable_zoxide: rx.zoxide.is_match(content),
        enable_gh_completion: rx.gh_completion.is_match(content),
        aliases,
        functions,
    };

    let detected_bat_theme = extract_ps_var_string(content, &rx.bat_single, &rx.bat_double);
    let detected_omp_config_path = extract_ps_var_string(content, &rx.omp_single, &rx.omp_double)
        .map(|p| expand_ps_home_vars(&p, &mut warnings, "omp_config_path"));
    let detected_cache_dir = extract_ps_var_string(content, &rx.cache_single, &rx.cache_double)
        .map(|p| expand_ps_home_vars(&p, &mut warnings, "cache_dir"));
    let detected_cheatsheet = extract_cheatsheet_items(content);

    let mut detected_features = Vec::new();
    for (enabled, label) in [
        (detected_profile.enable_cached_init, "cache (Invoke-CachedInit)"),
        (detected_profile.enable_oh_my_posh, "oh-my-posh"),
        (detected_profile.enable_bat_theme, "BAT_THEME"),
        (detected_profile.enable_fzf_theme, "FZF_DEFAULT_OPTS"),
        (detected_profile.enable_fzf_previews, "fzf previews"),
        (detected_profile.enable_terminal_icons_lazy, "Terminal-Icons (lazy)"),
        (detected_profile.enable_completion_predictor, "CompletionPredictor"),
        (detected_profile.enable_psreadline_options, "PSReadLine options"),
        (detected_profile.enable_psfzf_lazy, "PSFzf (lazy)"),
        (detected_profile.enable_winget_completer, "winget completer"),
        (detected_profile.enable_zoxide, "zoxide"),
        (detected_profile.enable_gh_completion, "gh completion"),
        (detected_profile.aliases.ls_eza, "alias ls (eza)"),
        (detected_profile.aliases.ll, "alias ll"),
        (detected_profile.aliases.la, "alias la"),
        (detected_profile.aliases.lt, "alias lt"),
        (detected_profile.aliases.cat_bat, "alias cat (bat)"),
        (detected_profile.aliases.lg_lazygit, "alias lg (lazygit)"),
        (detected_profile.aliases.cheats_ajuda, "alias cheats (ajuda)"),
        (detected_profile.functions.y, "função y (yazi)"),
        (detected_profile.functions.mkcd, "função mkcd"),
        (detected_profile.functions.which, "função which"),
        (detected_profile.functions.ports, "função ports"),
        (detected_profile.functions.reload, "função reload"),
        (detected_profile.functions.ajuda, "função ajuda"),
        (
            detected_profile.functions.update_profile_cache,
            "função Update-ProfileCache",
        ),
    ] {
        if enabled {
            detected_features.push(label.to_string());
        }
    }

    Ok(ImportSummary {
        source_path: profile_path.to_string_lossy().into_owned(),
        uses_managed_loader,
        detected_profile,
        detected_cheatsheet,
        detected_bat_theme,
        detected_omp_config_path,
        detected_cache_dir,
        detected_features,
        line_count,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_file(name: &str, content: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vellum_profile_import_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn imports_flags_paths_and_cheatsheet_items_from_profile() {
        let sample = r#"
$script:ProfileCacheDir = "$HOME\Documents\PowerShell\cache"
function Invoke-CachedInit { param([string]$Name) }
function Update-ProfileCache { }
$ompConfig = "$HOME\catppuccin_mocha.omp.json"
oh-my-posh init pwsh --config $ompConfig
$env:BAT_THEME = 'Catppuccin Mocha'
$env:FZF_DEFAULT_OPTS = '--height 60%'
$env:FZF_CTRL_T_OPTS = '--preview "bat {}"'
function ls { eza @args }
function ll { eza -la @args }
Import-Module Terminal-Icons -Global
Import-Module CompletionPredictor
Set-PSReadLineOption -PredictionSource HistoryAndPlugin
function global:__Init-PSFzf { Import-Module PSFzf -Global }
Register-ArgumentCompleter -Native -CommandName winget -ScriptBlock {}
zoxide init powershell
gh completion -s powershell
Set-Alias -Name cat -Value bat -Option AllScope
Set-Alias -Name lg  -Value lazygit -Option AllScope
function y { }
function mkcd { }
function ajuda {
    $items = @(
        [pscustomobject]@{ Cat = 'Navegação'; Comando = 'z'; Desc = 'Pular com ''fzf''' }
        [pscustomobject]@{ Cat = 'Git'; Comando = 'lg'; Desc = 'Lazygit' }
    )
}
Set-Alias -Name cheats -Value ajuda -Option AllScope
"#;

        let path = temp_file("profile.ps1", sample);
        let summary = import_from_existing_profile(&path).expect("import ok");

        assert!(!summary.uses_managed_loader);
        assert!(summary.detected_profile.enable_cached_init);
        assert!(summary.detected_profile.enable_oh_my_posh);
        assert!(summary.detected_profile.enable_bat_theme);
        assert!(summary.detected_profile.enable_fzf_theme);
        assert!(summary.detected_profile.enable_fzf_previews);
        assert!(summary.detected_profile.enable_terminal_icons_lazy);
        assert!(summary.detected_profile.enable_completion_predictor);
        assert!(summary.detected_profile.enable_psreadline_options);
        assert!(summary.detected_profile.enable_psfzf_lazy);
        assert!(summary.detected_profile.enable_winget_completer);
        assert!(summary.detected_profile.enable_zoxide);
        assert!(summary.detected_profile.enable_gh_completion);
        assert!(summary.detected_profile.aliases.ls_eza);
        assert!(summary.detected_profile.aliases.ll);
        assert!(!summary.detected_profile.aliases.la);
        assert!(!summary.detected_profile.aliases.lt);
        assert!(summary.detected_profile.aliases.cat_bat);
        assert!(summary.detected_profile.aliases.lg_lazygit);
        assert!(summary.detected_profile.aliases.cheats_ajuda);
        assert!(summary.detected_profile.functions.y);
        assert!(summary.detected_profile.functions.mkcd);
        assert!(!summary.detected_profile.functions.ports);
        assert!(summary.detected_profile.functions.ajuda);
        assert!(summary.detected_profile.functions.update_profile_cache);

        assert_eq!(summary.detected_bat_theme.as_deref(), Some("Catppuccin Mocha"));
        if let Some(home) = dirs::home_dir() {
            assert_eq!(
                summary.detected_omp_config_path.as_deref(),
                Some(
                    home.join("catppuccin_mocha.omp.json")
                        .to_string_lossy()
                        .as_ref()
                )
            );
            assert_eq!(
                summary.detected_cache_dir.as_deref(),
                Some(
                    home.join("Documents\\PowerShell\\cache")
                        .to_string_lossy()
                        .as_ref()
                )
            );
        }
        assert_eq!(summary.detected_cheatsheet.len(), 2);
        assert_eq!(summary.detected_cheatsheet[0].description, "Pular com 'fzf'");
        assert!(summary.warnings.is_empty());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn expands_home_vars_and_warns_on_unknown_ps_vars() {
        let mut warnings = Vec::new();
        let expanded = expand_ps_home_vars(r"${env:USERPROFILE}\theme.omp.json", &mut warnings, "omp");
        if let Some(home) = dirs::home_dir() {
            assert!(expanded.starts_with(home.to_string_lossy().as_ref()));
            assert!(expanded.ends_with("theme.omp.json"));
        }
        assert!(warnings.is_empty());

        let unknown = expand_ps_home_vars(r"$env:CUSTOM_DIR\cache", &mut warnings, "cache_dir");
        assert_eq!(unknown, r"$env:CUSTOM_DIR\cache");
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn unescape_handles_ascii_and_typographic_quotes() {
        assert_eq!(unescape_ps_single("a''b"), "a'b");
        assert_eq!(unescape_ps_single("a\u{2019}\u{2019}b"), "a\u{2019}b");
        assert_eq!(unescape_ps_single("plain"), "plain");
    }

    #[test]
    fn warns_when_profile_uses_managed_loader() {
        let content = format!("if (Test-Path 'a.ps1') {{ . 'a.ps1' }} {MANAGED_MARKER}\n");
        let path = temp_file("managed.ps1", &content);
        let summary = import_from_existing_profile(&path).expect("import managed");
        assert!(summary.uses_managed_loader);
        assert!(!summary.warnings.is_empty());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn returns_not_found_when_profile_missing() {
        let err = import_from_existing_profile(Path::new("C:\\__vellum_missing_profile__.ps1"))
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound(_)));
    }

    #[test]
    fn imports_utf16_le_and_windows1252_legacy_profiles_safely() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-legacy-enc-{nanos}"));
        fs::create_dir_all(&dir).unwrap();

        let utf16_path = dir.join("utf16_profile.ps1");
        let script = "$env:BAT_THEME = 'Catppuccin Mocha'\nfunction mkcd { param($d) }\n";
        let mut bytes = vec![0xFF, 0xFE];
        for u in script.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        fs::write(&utf16_path, &bytes).unwrap();
        let summary = import_from_existing_profile(&utf16_path).unwrap();
        assert_eq!(summary.detected_bat_theme.as_deref(), Some("Catppuccin Mocha"));
        assert!(summary.detected_profile.functions.mkcd);
        assert!(summary.warnings.iter().any(|w| w.contains("utf-16-le")));

        let win_path = dir.join("win1252_profile.ps1");
        let mut ansi: Vec<u8> = b"# Configura".to_vec();
        ansi.extend_from_slice(&[0xE7, 0xE3, b'o', b'\n']);
        ansi.extend_from_slice(b"Set-Alias -Name lg -Value lazygit\n");
        fs::write(&win_path, &ansi).unwrap();
        let summary2 = import_from_existing_profile(&win_path).unwrap();
        assert!(summary2.detected_profile.aliases.lg_lazygit);
        assert!(summary2.warnings.iter().any(|w| w.contains("windows-1252")));

        let _ = fs::remove_dir_all(&dir);
    }
}
