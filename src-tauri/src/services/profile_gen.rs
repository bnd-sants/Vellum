use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::model::config::VellumConfig;
use crate::model::theme::ThemePreset;
use crate::services::config_store;
pub(crate) use crate::services::fs_util::atomic_write_utf8;

/// Marker appended to the single managed dot-source line inside `Microsoft.PowerShell_profile.ps1`.
pub const MANAGED_MARKER: &str = "# vellum:managed-loader";

/// Summary returned after generating and applying a PowerShell profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplyReport {
    pub generated_path: String,
    pub profile_path: String,
    pub backup_path: Option<String>,
    pub cache_cleared_count: usize,
    pub applied_theme: String,
    pub warnings: Vec<String>,
}

/// Metadata describing a single backup file inside `~/.config/vellum/backups`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_at: String,
}

/// Diagnostic snapshot of the user's current PowerShell profile state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileInspection {
    pub profile_path: String,
    pub profile_exists: bool,
    pub generated_path: String,
    pub generated_exists: bool,
    pub uses_managed_loader: bool,
    pub has_legacy_content: bool,
    pub size_bytes: u64,
    pub line_count: usize,
    pub backups: Vec<BackupInfo>,
}

/// Safely formats a string as a PowerShell single-quoted literal (`'...'`).
///
/// Strips `\r`, `\n`, and `\0` to prevent line/command injection, and doubles
/// PowerShell single-quote delimiters (`'` and typographic variants `‘` `’` `‚` `‛`).
pub fn ps_single_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\r' | '\n' | '\0' => {}
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => {
                out.push(ch);
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

fn sanitize_comment(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0'))
        .collect()
}

fn has_managed_tool(cfg: &VellumConfig, tool_id: &str) -> bool {
    cfg.tools
        .managed
        .iter()
        .any(|t| t.eq_ignore_ascii_case(tool_id))
}

/// Builds the canonical single-line idempotent loader placed in `Microsoft.PowerShell_profile.ps1`.
pub fn build_loader_line(generated_path: &Path) -> String {
    let quoted = ps_single_quote(&generated_path.to_string_lossy());
    format!("if (Test-Path {quoted}) {{ . {quoted} }} {MANAGED_MARKER}")
}

/// Generates the full PowerShell script (`vellum-generated.ps1`) from `cfg` and `theme`.
pub fn generate_profile_script(cfg: &VellumConfig, theme: &ThemePreset) -> String {
    let mut out = String::with_capacity(6144);
    let p = &cfg.profile;
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let theme_name = sanitize_comment(&theme.name);
    let theme_id = sanitize_comment(&theme.id);

    let _ = writeln!(
        out,
        "# Gerado automaticamente pelo Vellum — não edite manualmente."
    );
    let _ = writeln!(
        out,
        "# Tema ativo: {theme_name} ({theme_id}) | Gerado em: {now}"
    );
    let _ = writeln!(
        out,
        "# Altere suas preferências no aplicativo Vellum ou em ~/.config/vellum/vellum.toml."
    );
    out.push('\n');

    // 0. Cache infrastructure
    if p.enable_cached_init {
        let _ = writeln!(
            out,
            "$script:ProfileCacheDir = {}",
            ps_single_quote(&cfg.meta.cache_dir)
        );
        out.push_str(
            r#"if (-not (Test-Path $script:ProfileCacheDir)) {
    New-Item -ItemType Directory -Path $script:ProfileCacheDir -Force | Out-Null
}

function Invoke-CachedInit {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][scriptblock]$Generator,
        [string[]]$WatchPaths = @()
    )

    $cacheFile = Join-Path $script:ProfileCacheDir "$Name.ps1"
    $needsRegen = -not (Test-Path $cacheFile)

    if (-not $needsRegen -and $WatchPaths.Count -gt 0) {
        $cacheTime = (Get-Item $cacheFile).LastWriteTime
        foreach ($path in $WatchPaths) {
            if ($path -and (Test-Path $path) -and ((Get-Item $path).LastWriteTime -gt $cacheTime)) {
                $needsRegen = $true
                break
            }
        }
    }

    if ($needsRegen) {
        $generated = & $Generator
        if ($generated) {
            $generated | Set-Content $cacheFile -Encoding UTF8
        }
    }

    if (Test-Path $cacheFile) {
        . $cacheFile
    }
}

"#,
        );
    }

    if p.enable_cached_init && p.functions.update_profile_cache {
        let cache_expr = "$script:ProfileCacheDir".to_string();
        let _ = writeln!(
            out,
            "function Update-ProfileCache {{
    <# Regera os scripts em cache (oh-my-posh, zoxide e gh) na próxima abertura ou imediatamente. #>
    $cacheDir = {cache_expr}
    if (Test-Path $cacheDir) {{
        Remove-Item (Join-Path $cacheDir '*.ps1') -Force -ErrorAction SilentlyContinue
    }}
    Write-Host 'Cache limpo. Recarregue o perfil com: . $PROFILE' -ForegroundColor Green
}}
"
        );
    }

    // 1. Oh My Posh prompt
    if p.enable_oh_my_posh {
        out.push_str("# 1. Prompt visual (Oh My Posh)\n");
        let _ = writeln!(out, "$ompConfig = {}", ps_single_quote(&cfg.meta.omp_config_path));
        out.push_str("$ompExe    = (Get-Command oh-my-posh -ErrorAction SilentlyContinue).Source\n");
        out.push_str("if ($ompExe -and (Test-Path $ompConfig)) {\n");
        if p.enable_cached_init {
            out.push_str(
                "    Invoke-CachedInit -Name 'oh-my-posh' -WatchPaths @($ompConfig, $ompExe) -Generator {\n",
            );
            out.push_str("        oh-my-posh init pwsh --config $ompConfig\n");
            out.push_str("    }\n");
        } else {
            out.push_str(
                "    oh-my-posh init pwsh --config $ompConfig | Out-String | Invoke-Expression\n",
            );
        }
        out.push_str("    $env:POSH_SESSION_ID = [guid]::NewGuid().ToString()\n");
        out.push_str("}\n\n");
    }

    // 2. Theme environment variables (bat & fzf)
    let emit_bat = p.enable_bat_theme && cfg.theme.sync_bat;
    let emit_fzf_theme = p.enable_fzf_theme && cfg.theme.sync_fzf;
    let emit_fzf_previews = p.enable_fzf_previews;
    if emit_bat || emit_fzf_theme || emit_fzf_previews {
        let _ = writeln!(out, "# 2. Cores ({theme_name}) para bat e fzf + previews");
        if emit_bat {
            let _ = writeln!(out, "$env:BAT_THEME = {}", ps_single_quote(&theme.bat_theme));
        }
        if emit_fzf_theme {
            let _ = writeln!(
                out,
                "$env:FZF_DEFAULT_OPTS = {}",
                ps_single_quote(&theme.fzf_opts)
            );
        }
        if emit_fzf_previews {
            let has_bat = has_managed_tool(cfg, "bat");
            let has_eza = has_managed_tool(cfg, "eza");
            match (has_bat, has_eza) {
                (true, true) => {
                    out.push_str(
                        "$env:FZF_CTRL_T_OPTS = '--preview \"bat -n --color=always --line-range=:200 {} 2>nul || eza --tree --level=2 --color=always --icons=always {}\"'\n",
                    );
                    out.push_str(
                        "$env:FZF_ALT_C_OPTS  = '--preview \"eza --tree --level=2 --color=always --icons=always {}\"'\n",
                    );
                }
                (true, false) => {
                    out.push_str(
                        "$env:FZF_CTRL_T_OPTS = '--preview \"bat -n --color=always --line-range=:200 {} 2>nul\"'\n",
                    );
                    out.push_str("# eza desabilitado: FZF_ALT_C_OPTS omitido.\n");
                }
                (false, true) => {
                    out.push_str(
                        "$env:FZF_CTRL_T_OPTS = '--preview \"eza --tree --level=2 --color=always --icons=always {}\"'\n",
                    );
                    out.push_str(
                        "$env:FZF_ALT_C_OPTS  = '--preview \"eza --tree --level=2 --color=always --icons=always {}\"'\n",
                    );
                }
                (false, false) => {
                    out.push_str("# bat e eza desabilitados: previews do fzf omitidos.\n");
                }
            }
        }
        out.push('\n');
    }

    // 3. eza aliases & Terminal-Icons lazy load
    let any_eza_alias = p.aliases.ls_eza || p.aliases.ll || p.aliases.la || p.aliases.lt;
    if any_eza_alias || p.enable_terminal_icons_lazy {
        out.push_str("# 3. Listagem moderna com eza + lazy-load do Terminal-Icons\n");
        if p.aliases.ls_eza {
            out.push_str("Remove-Alias ls -Force -ErrorAction SilentlyContinue\n");
            out.push_str("function ls { eza --icons=auto --group-directories-first @args }\n");
        }
        if p.aliases.ll {
            out.push_str(
                "function ll { eza -la --icons=auto --group-directories-first --git @args }\n",
            );
        }
        if p.aliases.la {
            out.push_str("function la { eza -a --icons=auto --group-directories-first @args }\n");
        }
        if p.aliases.lt {
            out.push_str(
                "function lt { eza --tree --level=2 --icons=auto --group-directories-first @args }\n",
            );
        }
        if p.enable_terminal_icons_lazy {
            if any_eza_alias {
                out.push('\n');
            }
            out.push_str(
                r#"function global:Get-ChildItem {
    Remove-Item Function:\Get-ChildItem -Force
    Import-Module -Name Terminal-Icons -Global
    Microsoft.PowerShell.Management\Get-ChildItem @args
}
"#,
            );
        }
        out.push('\n');
    }

    // 4. Interactive block (CompletionPredictor, PSReadLine, PSFzf)
    if p.enable_completion_predictor || p.enable_psreadline_options || p.enable_psfzf_lazy {
        out.push_str(
            "# 4. Autocompletar, histórico inteligente e PSFzf (apenas em terminal interativo)\n",
        );
        out.push_str(
            "if (-not [Console]::IsOutputRedirected -and -not [Console]::IsInputRedirected) {\n",
        );
        if p.enable_completion_predictor {
            out.push_str("    Import-Module CompletionPredictor -ErrorAction SilentlyContinue\n");
        }
        if p.enable_psreadline_options {
            let prediction_source = if p.enable_completion_predictor {
                "HistoryAndPlugin"
            } else {
                "History"
            };
            out.push_str("    $psrlVer = (Get-Module PSReadLine).Version\n");
            out.push_str("    if ($psrlVer -and $psrlVer -ge [version]'2.2.0') {\n");
            out.push_str("        Set-PSReadLineOption `\n");
            let _ = writeln!(out, "            -PredictionSource {prediction_source} `");
            out.push_str("            -PredictionViewStyle ListView `\n");
            out.push_str("            -HistoryNoDuplicates `\n");
            out.push_str("            -HistorySearchCursorMovesToEnd `\n");
            if cfg.theme.sync_psreadline {
                out.push_str("            -BellStyle None `\n");
                out.push_str("            -Colors @{\n");
                let _ = writeln!(
                    out,
                    "                InlinePrediction       = {}",
                    ps_single_quote(&theme.psreadline_colors.inline_prediction)
                );
                let _ = writeln!(
                    out,
                    "                ListPrediction         = {}",
                    ps_single_quote(&theme.psreadline_colors.list_prediction)
                );
                let _ = writeln!(
                    out,
                    "                ListPredictionSelected = {}",
                    ps_single_quote(&theme.psreadline_colors.list_prediction_selected)
                );
                out.push_str("            }\n");
            } else {
                out.push_str("            -BellStyle None\n");
            }
            out.push_str("    } else {\n");
            out.push_str("        Set-PSReadLineOption -HistoryNoDuplicates -HistorySearchCursorMovesToEnd -BellStyle None\n");
            out.push_str("    }\n");
            out.push('\n');
            out.push_str("    Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete\n");
            out.push_str(
                "    Set-PSReadLineKeyHandler -Key UpArrow -Function HistorySearchBackward\n",
            );
            out.push_str(
                "    Set-PSReadLineKeyHandler -Key DownArrow -Function HistorySearchForward\n",
            );
        }
        if p.enable_psfzf_lazy {
            if p.enable_completion_predictor || p.enable_psreadline_options {
                out.push('\n');
            }
            out.push_str(
                r#"    # PSFzf com fd + atalhos extras (carrega sob demanda na primeira tecla)
    function global:__Init-PSFzf {
        Import-Module PSFzf -Global
        Set-PsFzfOption `
            -PSReadlineChordProvider 'Ctrl+t' `
            -PSReadlineChordReverseHistory 'Ctrl+r' `
            -PSReadlineChordSetLocation 'Alt+c' `
            -PSReadlineChordReverseHistoryArgs 'Alt+a' `
            -EnableFd `
            -GitKeyBindings `
            -EnableAliasFuzzyEdit `
            -EnableAliasFuzzyKillProcess `
            -EnableAliasFuzzyGitStatus
    }
    Set-PSReadLineKeyHandler -Chord 'Ctrl+t' -ScriptBlock { __Init-PSFzf; Invoke-FzfPsReadlineHandlerProvider }
    Set-PSReadLineKeyHandler -Chord 'Ctrl+r' -ScriptBlock { __Init-PSFzf; Invoke-FzfPsReadlineHandlerHistory }
    Set-PSReadLineKeyHandler -Chord 'Alt+c'  -ScriptBlock { __Init-PSFzf; Invoke-FzfPsReadlineHandlerSetLocation }
    Set-PSReadLineKeyHandler -Chord 'Alt+a'  -ScriptBlock { __Init-PSFzf; Invoke-FzfPsReadlineHandlerHistoryArgs }
"#,
            );
        }
        out.push_str("}\n\n");
    }

    // 5. winget completer
    if p.enable_winget_completer {
        out.push_str(
            r#"# 5. Autocompletar nativo do winget
Register-ArgumentCompleter -Native -CommandName winget -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    [Console]::InputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()
    $localWord = $wordToComplete.Replace('"', '""')
    $localAst  = $commandAst.ToString().Replace('"', '""')
    winget complete --word="$localWord" --commandline "$localAst" --position $cursorPosition | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}

"#,
        );
    }

    // 6. zoxide and gh completion
    if p.enable_zoxide || p.enable_gh_completion {
        out.push_str("# 6. zoxide e gh completion\n");
        if p.enable_zoxide {
            out.push_str("$zoxideExe = (Get-Command zoxide -ErrorAction SilentlyContinue).Source\n");
            out.push_str("if ($zoxideExe) {\n");
            if p.enable_cached_init {
                out.push_str(
                    "    Invoke-CachedInit -Name 'zoxide' -WatchPaths @($zoxideExe) -Generator {\n",
                );
                out.push_str("        zoxide init powershell\n");
                out.push_str("    }\n");
            } else {
                out.push_str("    zoxide init powershell | Out-String | Invoke-Expression\n");
            }
            out.push_str("}\n");
        }
        if p.enable_gh_completion {
            if p.enable_zoxide {
                out.push('\n');
            }
            out.push_str("$ghExe = (Get-Command gh -ErrorAction SilentlyContinue).Source\n");
            out.push_str("if ($ghExe) {\n");
            if p.enable_cached_init {
                out.push_str(
                    "    Invoke-CachedInit -Name 'gh-completion' -WatchPaths @($ghExe) -Generator {\n",
                );
                out.push_str("        gh completion -s powershell\n");
                out.push_str("    }\n");
            } else {
                out.push_str(
                    "    gh completion -s powershell | Out-String | Invoke-Expression\n",
                );
            }
            out.push_str("}\n");
        }
        out.push('\n');
    }

    // Aliases: cat -> bat, lg -> lazygit
    if p.aliases.cat_bat || p.aliases.lg_lazygit {
        if p.aliases.cat_bat {
            out.push_str("Set-Alias -Name cat -Value bat -Option AllScope\n");
        }
        if p.aliases.lg_lazygit {
            out.push_str("Set-Alias -Name lg  -Value lazygit -Option AllScope\n");
        }
        out.push('\n');
    }

    // 7. Utility functions
    let any_util = p.functions.y
        || p.functions.mkcd
        || p.functions.which
        || p.functions.ports
        || p.functions.reload
        || p.functions.ajuda;
    if any_util {
        out.push_str("# 7. Utilitários rápidos e yazi wrapper\n");
        if p.functions.y {
            out.push_str(
                r#"function y {
    $tmp = [System.IO.Path]::GetTempFileName()
    yazi @args --cwd-file="$tmp"
    $cwd = Get-Content -LiteralPath $tmp -Encoding UTF8 -ErrorAction SilentlyContinue
    if (-not [String]::IsNullOrEmpty($cwd) -and $cwd -ne $PWD.Path) {
        Set-Location -LiteralPath ([System.IO.Path]::GetFullPath($cwd))
    }
    Remove-Item -Path $tmp -ErrorAction SilentlyContinue
}

"#,
            );
        }
        if p.functions.mkcd {
            out.push_str(
                r#"function mkcd {
    param([Parameter(Mandatory)][string]$Path)
    New-Item -ItemType Directory -Path $Path -Force | Out-Null
    Set-Location $Path
}

"#,
            );
        }
        if p.functions.which {
            out.push_str(
                r#"function which {
    param([Parameter(Mandatory)][string]$Name)
    Get-Command $Name -ErrorAction SilentlyContinue | Select-Object CommandType, Name, Source
}

"#,
            );
        }
        if p.functions.ports {
            out.push_str(
                r#"function ports {
    Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue |
        Select-Object LocalAddress, LocalPort, OwningProcess, @{
            Name = 'Process'
            Expression = { (Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName }
        } |
        Sort-Object LocalPort -Unique |
        Format-Table -AutoSize
}

"#,
            );
        }
        if p.functions.reload {
            out.push_str("function reload { . $PROFILE }\n\n");
        }
        if p.functions.ajuda {
            let active_items: Vec<_> = cfg
                .cheatsheet
                .iter()
                .filter(|item| is_cheatsheet_item_active(&item.command, p))
                .collect();
            out.push_str("function ajuda {\n");
            out.push_str("    param([string]$Filter)\n");
            if active_items.is_empty() {
                out.push_str("    $items = @()\n");
            } else {
                out.push_str("    $items = @(\n");
                for item in active_items {
                    let _ = writeln!(
                        out,
                        "        [pscustomobject]@{{ Cat = {}; Comando = {}; Desc = {} }}",
                        ps_single_quote(&item.category),
                        ps_single_quote(&item.command),
                        ps_single_quote(&item.description),
                    );
                }
                out.push_str("    )\n");
            }
            out.push_str(
                r#"    if ($Filter) {
        $escaped = [regex]::Escape($Filter)
        $pattern = "(?<!\w)$escaped(?!\w)"
        $items = $items | Where-Object { $_.Cat -match $pattern -or $_.Comando -match $pattern -or $_.Desc -match $pattern }
    }
    $items | Format-Table -AutoSize -Wrap
}
"#,
            );
            if p.aliases.cheats_ajuda {
                out.push_str("Set-Alias -Name cheats -Value ajuda -Option AllScope\n");
            }
        }
    }

    out
}

/// Returns whether a built-in cheatsheet command corresponds to an active profile toggle.
/// Unrecognized (user-authored) entries always return `true`.
pub fn is_cheatsheet_item_active(command: &str, p: &crate::model::config::ProfileConfig) -> bool {
    let key = command.trim().to_ascii_lowercase();
    match key.as_str() {
        "y" => p.functions.y,
        "mkcd <pasta>" => p.functions.mkcd,
        "which <cmd>" => p.functions.which,
        "ports" => p.functions.ports,
        "cat <arquivo>" => p.aliases.cat_bat,
        "lg" => p.aliases.lg_lazygit,
        "z / zi <termo>" => p.enable_zoxide,
        "alt+c" | "ctrl+t / ctrl+r" | "ctrl+g, ctrl+b/f/h/s" => p.enable_psfzf_lazy,
        "alt+a / tab" | "seta cima/baixo" => p.enable_psreadline_options,
        "gh" => p.enable_gh_completion,
        "ls / ll / la / lt" => p.aliases.ls_eza || p.aliases.ll || p.aliases.la || p.aliases.lt,
        "reload / update-profilecache" => {
            p.functions.reload || (p.enable_cached_init && p.functions.update_profile_cache)
        }
        _ => true,
    }
}

/// Returns the generated PowerShell script without touching the filesystem.
pub fn preview_profile(cfg: &VellumConfig, theme: &ThemePreset) -> String {
    generate_profile_script(cfg, theme)
}

/// Maximum number of rotated backups retained per `<prefix>-*.<ext>` group.
pub const MAX_BACKUPS_PER_PREFIX: usize = 10;

/// Keeps only the `keep` most recent backup files matching `<prefix>-*.<extension>`.
pub fn prune_backups_for_prefix(
    backups_dir: &Path,
    prefix: &str,
    extension: &str,
    keep: usize,
) -> AppResult<usize> {
    if !backups_dir.exists() {
        return Ok(0);
    }
    let needle = format!("{prefix}-");
    let mut matching: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(backups_dir)?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext_ok = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(extension));
        if !ext_ok {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if name.starts_with(&needle) {
            matching.push((name, path));
        }
    }

    if matching.len() <= keep {
        return Ok(0);
    }
    // Newest first because timestamps are YYYYMMDD-HHmmss.
    matching.sort_by(|a, b| b.0.cmp(&a.0));
    let mut removed = 0usize;
    for (_, old_path) in matching.into_iter().skip(keep) {
        if fs::remove_file(old_path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Rotates `profile-*.ps1`, `omp-*.json`, and `wt-*.json` backups, keeping `keep` per group.
pub fn prune_all_backups(keep: usize) -> AppResult<usize> {
    let dir = config_store::backups_dir()?;
    let mut total = 0usize;
    total += prune_backups_for_prefix(&dir, "profile", "ps1", keep)?;
    total += prune_backups_for_prefix(&dir, "omp", "json", keep)?;
    total += prune_backups_for_prefix(&dir, "wt", "json", keep)?;
    Ok(total)
}

pub(crate) fn backup_file_to_dir(
    source_path: &Path,
    backups_dir: &Path,
    prefix: &str,
    extension: &str,
) -> AppResult<Option<PathBuf>> {
    if !source_path.exists() {
        return Ok(None);
    }

    fs::create_dir_all(backups_dir)?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let mut candidate = backups_dir.join(format!("{prefix}-{stamp}.{extension}"));
    let mut seq = 1u32;
    while candidate.exists() {
        candidate = backups_dir.join(format!("{prefix}-{stamp}-{seq}.{extension}"));
        seq += 1;
    }

    fs::copy(source_path, &candidate)?;
    let _ = prune_backups_for_prefix(backups_dir, prefix, extension, MAX_BACKUPS_PER_PREFIX);
    Ok(Some(candidate))
}

/// Copies `profile_path` into `~/.config/vellum/backups/profile-YYYYMMDD-HHmmss.ps1` if it exists.
pub fn backup_profile(profile_path: &Path) -> AppResult<Option<PathBuf>> {
    let dir = config_store::backups_dir()?;
    backup_file_to_dir(profile_path, &dir, "profile", "ps1")
}

/// Ensures `profile_path` contains exactly one `# vellum:managed-loader` line, preserving any
/// existing manual lines outside the marker (`migrate_replace = false`).
///
/// Creates a backup before modifying an existing file. Returns the backup path when one was created.
pub fn ensure_loader_line(
    profile_path: &Path,
    generated_path: &Path,
) -> AppResult<Option<PathBuf>> {
    let dir = config_store::backups_dir()?;
    ensure_loader_line_in_dir(profile_path, generated_path, &dir, false)
}

/// Same as [`ensure_loader_line`], with explicit control over whether legacy manual content is
/// replaced (`migrate_replace = true`) after backing it up.
pub fn ensure_loader_line_with_mode(
    profile_path: &Path,
    generated_path: &Path,
    migrate_replace: bool,
) -> AppResult<Option<PathBuf>> {
    let dir = config_store::backups_dir()?;
    ensure_loader_line_in_dir(profile_path, generated_path, &dir, migrate_replace)
}

fn ensure_loader_line_in_dir(
    profile_path: &Path,
    generated_path: &Path,
    backups_dir: &Path,
    migrate_replace: bool,
) -> AppResult<Option<PathBuf>> {
    let loader_line = build_loader_line(generated_path);

    if !profile_path.exists() {
        atomic_write_utf8(profile_path, &format!("{loader_line}\n"))?;
        return Ok(None);
    }

    let raw = fs::read_to_string(profile_path)?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let line_ending = if stripped.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    let desired = if migrate_replace {
        format!("{loader_line}{line_ending}")
    } else {
        let mut kept: Vec<&str> = stripped
            .lines()
            .filter(|line| !line.contains(MANAGED_MARKER))
            .collect();
        while kept.last().is_some_and(|l| l.trim().is_empty()) {
            kept.pop();
        }
        if kept.is_empty() {
            format!("{loader_line}{line_ending}")
        } else {
            let mut buf = kept.join(line_ending);
            buf.push_str(line_ending);
            buf.push_str(line_ending);
            buf.push_str(&loader_line);
            buf.push_str(line_ending);
            buf
        }
    };

    if stripped == desired {
        return Ok(None);
    }

    let backup_path = backup_file_to_dir(profile_path, backups_dir, "profile", "ps1")?;
    atomic_write_utf8(profile_path, &desired)?;
    Ok(backup_path)
}

/// Removes only `*.ps1` files directly inside `cache_dir`, returning how many files were deleted.
pub fn clear_profile_cache(cache_dir: &Path) -> AppResult<usize> {
    if !cache_dir.exists() {
        return Ok(0);
    }

    let mut removed = 0usize;
    for entry in fs::read_dir(cache_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_ps1 = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ps1"));
        if is_ps1 {
            fs::remove_file(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Validates config, writes `vellum-generated.ps1` (UTF-8 without BOM), ensures the managed loader
/// line in `Microsoft.PowerShell_profile.ps1` (with backup), and clears cached `*.ps1` scripts.
pub fn apply_profile(
    cfg: &VellumConfig,
    theme: &ThemePreset,
    migrate_replace: bool,
) -> AppResult<ApplyReport> {
    config_store::validate_config(cfg)?;

    let generated_path = PathBuf::from(&cfg.meta.generated_script_path);
    let profile_path = PathBuf::from(&cfg.meta.profile_path);
    let cache_dir = PathBuf::from(&cfg.meta.cache_dir);
    let mut warnings = Vec::new();

    let had_legacy_before = if profile_path.exists() {
        let raw = fs::read_to_string(&profile_path)?;
        let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        stripped
            .lines()
            .any(|line| !line.trim().is_empty() && !line.contains(MANAGED_MARKER))
    } else {
        false
    };

    if let Some(parent) = generated_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let script = generate_profile_script(cfg, theme);
    let backup_path = ensure_loader_line_with_mode(&profile_path, &generated_path, migrate_replace)?;

    if let Err(err) = atomic_write_utf8(&generated_path, &script) {
        if let Some(ref bp) = backup_path {
            let _ = fs::copy(bp, &profile_path);
        }
        return Err(err);
    }

    if had_legacy_before && !migrate_replace {
        warnings.push(
            "Conteúdo manual existente foi preservado no perfil. Use a migração assistida se quiser substituí-lo totalmente pelo loader do Vellum."
                .to_string(),
        );
    }

    let cache_cleared_count = match clear_profile_cache(&cache_dir) {
        Ok(count) => count,
        Err(err) => {
            warnings.push(format!("Não foi possível limpar o cache do perfil: {err}"));
            0
        }
    };

    Ok(ApplyReport {
        generated_path: generated_path.to_string_lossy().into_owned(),
        profile_path: profile_path.to_string_lossy().into_owned(),
        backup_path: backup_path.map(|p| p.to_string_lossy().into_owned()),
        cache_cleared_count,
        applied_theme: theme.id.clone(),
        warnings,
    })
}

/// Inspects the current PowerShell profile, generated script, and available backups.
pub fn inspect_profile_state(cfg: &VellumConfig) -> ProfileInspection {
    let profile_path = PathBuf::from(&cfg.meta.profile_path);
    let generated_path = PathBuf::from(&cfg.meta.generated_script_path);
    let backups_dir = config_store::backups_dir().ok();

    let profile_exists = profile_path.is_file();
    let generated_exists = generated_path.is_file();

    let (uses_managed_loader, has_legacy_content, size_bytes, line_count) = if profile_exists {
        let content = fs::read_to_string(&profile_path).unwrap_or_default();
        let stripped = content.strip_prefix('\u{feff}').unwrap_or(&content);
        let size = fs::metadata(&profile_path).map(|m| m.len()).unwrap_or(0);
        let lines: Vec<&str> = stripped.lines().collect();
        let uses_loader = lines.iter().any(|l| l.contains(MANAGED_MARKER));
        let has_legacy = lines
            .iter()
            .any(|l| !l.trim().is_empty() && !l.contains(MANAGED_MARKER));
        (uses_loader, has_legacy, size, lines.len())
    } else {
        (false, false, 0, 0)
    };

    let mut backups = Vec::new();
    if let Some(dir) = backups_dir {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let is_ps1 = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("ps1"));
                if !is_ps1 {
                    continue;
                }
                let meta = fs::metadata(&path).ok();
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified_at = meta
                    .and_then(|m| m.modified().ok())
                    .map(|t| {
                        let dt: DateTime<Local> = t.into();
                        dt.to_rfc3339()
                    })
                    .unwrap_or_default();
                let filename = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string();
                backups.push(BackupInfo {
                    filename,
                    path: path.to_string_lossy().into_owned(),
                    size_bytes,
                    modified_at,
                });
            }
        }
    }
    backups.sort_by(|a, b| b.filename.cmp(&a.filename));

    ProfileInspection {
        profile_path: profile_path.to_string_lossy().into_owned(),
        profile_exists,
        generated_path: generated_path.to_string_lossy().into_owned(),
        generated_exists,
        uses_managed_loader,
        has_legacy_content,
        size_bytes,
        line_count,
        backups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use crate::model::config::CheatsheetItem;
    use crate::model::theme::find_theme;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vellum_profile_gen_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ps_single_quote_escapes_quotes_and_strips_injection_chars() {
        assert_eq!(ps_single_quote("simple"), "'simple'");
        assert_eq!(ps_single_quote("O'Brien"), "'O''Brien'");
        assert_eq!(ps_single_quote("a\nb\rc\0d"), "'abcd'");
        assert_eq!(
            ps_single_quote("x'; Remove-Item -Recurse C:\\\r\n"),
            "'x''; Remove-Item -Recurse C:\\'"
        );
        assert_eq!(ps_single_quote("Navegação"), "'Navegação'");
        assert_eq!(ps_single_quote("smart\u{2019}quote"), "'smart\u{2019}\u{2019}quote'");
    }

    #[test]
    fn generate_profile_script_all_enabled_contains_all_blocks() {
        let mut cfg = VellumConfig::default();
        cfg.cheatsheet.push(CheatsheetItem::new(
            "Teste",
            "echo 'oi'",
            "linha1\nlinha2",
        ));
        let theme = find_theme("catppuccin-mocha").unwrap();

        let script = generate_profile_script(&cfg, &theme);

        assert!(script.starts_with("# Gerado automaticamente pelo Vellum"));
        assert!(script.contains("function Invoke-CachedInit"));
        assert!(script.contains("function Update-ProfileCache"));
        assert!(script.contains("oh-my-posh init pwsh --config $ompConfig"));
        assert!(script.contains("$env:POSH_SESSION_ID"));
        assert!(script.contains("$env:BAT_THEME = 'Catppuccin Mocha'"));
        assert!(script.contains("$env:FZF_DEFAULT_OPTS = "));
        assert!(script.contains("$env:FZF_CTRL_T_OPTS = "));
        assert!(script.contains("$env:FZF_ALT_C_OPTS  = "));
        assert!(script.contains("Remove-Alias ls -Force"));
        assert!(script.contains("function ls { eza"));
        assert!(script.contains("function ll { eza"));
        assert!(script.contains("function la { eza"));
        assert!(script.contains("function lt { eza"));
        assert!(script.contains("function global:Get-ChildItem"));
        assert!(script.contains("Import-Module CompletionPredictor"));
        assert!(script.contains("Set-PSReadLineOption"));
        assert!(script.contains("InlinePrediction       = '#6c7086'"));
        assert!(script.contains("function global:__Init-PSFzf"));
        assert!(script.contains("Register-ArgumentCompleter -Native -CommandName winget"));
        assert!(script.contains("zoxide init powershell"));
        assert!(script.contains("gh completion -s powershell"));
        assert!(script.contains("Set-Alias -Name cat -Value bat"));
        assert!(script.contains("Set-Alias -Name lg  -Value lazygit"));
        assert!(script.contains("function y {"));
        assert!(script.contains("function mkcd {"));
        assert!(script.contains("function which {"));
        assert!(script.contains("function ports {"));
        assert!(script.contains("function reload { . $PROFILE }"));
        assert!(script.contains("function ajuda {"));
        assert!(script.contains("Set-Alias -Name cheats -Value ajuda"));
        assert!(script.contains("Comando = 'echo ''oi'''"));
        assert!(script.contains("Desc = 'linha1linha2'"));
    }

    #[test]
    fn ajuda_hides_items_for_disabled_profile_toggles() {
        let mut cfg = VellumConfig::default();
        cfg.profile.functions.y = false;
        cfg.profile.functions.mkcd = false;
        cfg.profile.aliases.lg_lazygit = false;
        cfg.profile.enable_zoxide = false;
        cfg.cheatsheet.push(CheatsheetItem {
            category: "Custom".to_string(),
            command: "my-custom-cmd".to_string(),
            description: "Deve continuar aparecendo".to_string(),
        });
        let theme = find_theme("catppuccin-mocha").unwrap();
        let script = generate_profile_script(&cfg, &theme);
        assert!(!script.contains("Comando = 'y'"));
        assert!(!script.contains("Comando = 'mkcd <pasta>'"));
        assert!(!script.contains("Comando = 'lg'"));
        assert!(!script.contains("Comando = 'z / zi <termo>'"));
        assert!(script.contains("Comando = 'my-custom-cmd'"));
        assert!(script.contains("(?<!\\w)$escaped(?!\\w)"));
    }

    #[test]
    fn update_profile_cache_requires_enable_cached_init() {
        let mut cfg = VellumConfig::default();
        cfg.profile.enable_cached_init = false;
        cfg.profile.functions.update_profile_cache = true;
        let theme = find_theme("catppuccin-mocha").unwrap();
        let script = generate_profile_script(&cfg, &theme);
        assert!(!script.contains("function Update-ProfileCache"));
    }

    #[test]
    fn generate_profile_script_respects_disabled_flags_and_tool_fallbacks() {
        let mut cfg = VellumConfig::default();
        cfg.profile.enable_cached_init = false;
        cfg.profile.enable_oh_my_posh = false;
        cfg.profile.enable_terminal_icons_lazy = false;
        cfg.profile.enable_completion_predictor = false;
        cfg.profile.enable_psreadline_options = false;
        cfg.profile.enable_psfzf_lazy = false;
        cfg.profile.enable_winget_completer = false;
        cfg.profile.enable_zoxide = true;
        cfg.profile.enable_gh_completion = true;
        cfg.profile.aliases.ls_eza = false;
        cfg.profile.aliases.ll = false;
        cfg.profile.aliases.la = false;
        cfg.profile.aliases.lt = false;
        cfg.profile.aliases.cat_bat = false;
        cfg.profile.aliases.lg_lazygit = false;
        cfg.profile.aliases.cheats_ajuda = false;
        cfg.profile.functions.y = false;
        cfg.profile.functions.mkcd = false;
        cfg.profile.functions.which = false;
        cfg.profile.functions.ports = false;
        cfg.profile.functions.reload = false;
        cfg.profile.functions.ajuda = false;
        cfg.profile.functions.update_profile_cache = false;
        cfg.theme.sync_bat = false;
        cfg.theme.sync_fzf = false;
        cfg.tools.managed.retain(|t| t != "bat" && t != "eza");

        let theme = find_theme("nord").unwrap();
        let script = generate_profile_script(&cfg, &theme);

        assert!(!script.contains("function Invoke-CachedInit"));
        assert!(script.contains("zoxide init powershell | Out-String | Invoke-Expression"));
        assert!(script.contains("gh completion -s powershell | Out-String | Invoke-Expression"));
        assert!(!script.contains("oh-my-posh init pwsh"));
        assert!(!script.contains("$env:BAT_THEME"));
        assert!(!script.contains("$env:FZF_DEFAULT_OPTS"));
        assert!(!script.contains("$env:FZF_CTRL_T_OPTS"));
        assert!(!script.contains("$env:FZF_ALT_C_OPTS"));
        assert!(!script.contains("function global:Get-ChildItem"));
        assert!(!script.contains("IsOutputRedirected"));
        assert!(!script.contains("Register-ArgumentCompleter"));
        assert!(!script.contains("function ls"));
        assert!(!script.contains("function y {"));
        assert!(!script.contains("function ajuda {"));
        assert!(!script.contains("Set-Alias -Name cheats"));
    }

    #[test]
    fn ensure_loader_line_is_idempotent_with_preserve_mode() {
        let dir = temp_dir("preserve");
        let profile = dir.join("Microsoft.PowerShell_profile.ps1");
        let generated = dir.join("vellum-generated.ps1");
        let backups = dir.join("backups");

        fs::write(&profile, "Write-Host 'manual'\n# comment\n").unwrap();

        let b1 = ensure_loader_line_in_dir(&profile, &generated, &backups, false)
            .expect("first apply");
        assert!(b1.is_some());
        assert!(b1.unwrap().exists());

        let content1 = fs::read_to_string(&profile).unwrap();
        assert!(content1.contains("Write-Host 'manual'"));
        assert!(content1.contains("# comment"));
        assert_eq!(content1.matches(MANAGED_MARKER).count(), 1);

        // Second call must be a no-op (no duplicate lines, no new backup).
        let b2 = ensure_loader_line_in_dir(&profile, &generated, &backups, false)
            .expect("second apply");
        assert!(b2.is_none());
        let content2 = fs::read_to_string(&profile).unwrap();
        assert_eq!(content1, content2);

        // Deduplicates if multiple marker lines existed manually.
        let duplicated = format!("{content1}\n. 'old.ps1' {MANAGED_MARKER}\n");
        fs::write(&profile, duplicated).unwrap();
        let b3 = ensure_loader_line_in_dir(&profile, &generated, &backups, false)
            .expect("dedup apply");
        assert!(b3.is_some());
        let content3 = fs::read_to_string(&profile).unwrap();
        assert_eq!(content3.matches(MANAGED_MARKER).count(), 1);
        assert!(content3.contains("Write-Host 'manual'"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_loader_line_replaces_legacy_content_when_migrate_replace_true() {
        let dir = temp_dir("replace");
        let profile = dir.join("Microsoft.PowerShell_profile.ps1");
        let generated = dir.join("O'Brien\\vellum-generated.ps1");
        let backups = dir.join("backups");

        let legacy = "Write-Host 'old profile'\nSet-Alias foo bar\n";
        fs::write(&profile, legacy).unwrap();

        let backup = ensure_loader_line_in_dir(&profile, &generated, &backups, true)
            .expect("replace apply")
            .expect("backup created");
        assert_eq!(fs::read_to_string(&backup).unwrap(), legacy);

        let content = fs::read_to_string(&profile).unwrap();
        assert!(!content.contains("Write-Host 'old profile'"));
        assert_eq!(content.lines().count(), 1);
        assert!(content.contains("O''Brien"));
        assert!(content.contains(MANAGED_MARKER));

        // Second run is idempotent.
        let backup2 = ensure_loader_line_in_dir(&profile, &generated, &backups, true)
            .expect("second replace apply");
        assert!(backup2.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_profile_cache_removes_only_ps1_files() {
        let dir = temp_dir("cache");
        fs::write(dir.join("oh-my-posh.ps1"), "# cached").unwrap();
        fs::write(dir.join("zoxide.PS1"), "# cached uppercase").unwrap();
        fs::write(dir.join("notes.txt"), "keep me").unwrap();
        fs::create_dir_all(dir.join("subdir.ps1")).unwrap();

        let removed = clear_profile_cache(&dir).expect("clear cache");
        assert_eq!(removed, 2);
        assert!(!dir.join("oh-my-posh.ps1").exists());
        assert!(!dir.join("zoxide.PS1").exists());
        assert!(dir.join("notes.txt").exists());
        assert!(dir.join("subdir.ps1").is_dir());

        let missing = dir.join("does-not-exist");
        assert_eq!(clear_profile_cache(&missing).unwrap(), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_yazi_wrapper_uses_literal_path() {
        let cfg = VellumConfig::default();
        let theme = find_theme("catppuccin-mocha").unwrap();
        let script = generate_profile_script(&cfg, &theme);
        assert!(script.contains("Get-Content -LiteralPath $tmp"));
    }

    #[test]
    fn atomic_write_handles_multiple_sequential_writes_and_no_leftovers() {
        let dir = temp_dir("atomic-seq");
        let target = dir.join("out.ps1");

        for i in 0..5 {
            atomic_write_utf8(&target, &format!("# write {i}\n")).expect("write ok");
        }
        assert_eq!(fs::read_to_string(&target).unwrap(), "# write 4\n");

        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
