use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::model::config::VellumConfig;
use crate::services::config_store;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Core binaries expected by AI coding agents in non-interactive Windows shells (`pwsh -NoProfile`).
pub const AI_AGENT_BINARIES: &[&str] = &[
    "rg", "fd", "jq", "yq", "ast-grep", "tokei", "eza", "bat", "delta", "git", "gh",
];

/// Single environment check item displayed in the Diagnostics panel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiagnosticCheck {
    pub id: String,
    pub label: String,
    pub status: String, // "ok" | "warning" | "error"
    pub detail: String,
}

/// Snapshot of the user's Windows / PowerShell environment health.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnvironmentDiagnostics {
    pub checks: Vec<DiagnosticCheck>,
    pub orphaned_path_entries: Vec<String>,
    pub orphaned_user_entries: Vec<String>,
    pub orphaned_machine_entries: Vec<String>,
    pub scoop_shims_dir: String,
    pub scoop_shims_in_path: bool,
    pub pwsh_version: Option<String>,
    pub installed_ps_modules: Vec<String>,
    pub backups_dir: String,
    pub ai_ready_binaries: Vec<String>,
    pub ai_missing_binaries: Vec<String>,
    pub utf8_output_ready: bool,
    pub console_encoding: String,
}

fn expand_windows_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let end = i + 1 + rel_end;
                let var_name: String = chars[i + 1..end].iter().collect();
                if !var_name.is_empty() {
                    if let Ok(val) = std::env::var(&var_name) {
                        out.push_str(&val);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn find_orphaned_path_entries(raw_path: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut orphans = Vec::new();
    for entry in raw_path.split(';') {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let expanded = expand_windows_env_vars(trimmed);
        if !Path::new(&expanded).exists() {
            orphans.push(trimmed.to_string());
        }
    }
    orphans
}

fn path_contains_dir(raw_path: &str, target: &str) -> bool {
    let normalized = target.trim_end_matches(['\\', '/']).to_ascii_lowercase();
    raw_path.split(';').any(|entry| {
        expand_windows_env_vars(entry.trim())
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
            == normalized
    })
}

fn partition_ai_binaries(found: &[String]) -> (Vec<String>, Vec<String>) {
    let mut ready = Vec::new();
    let mut missing = Vec::new();
    for &bin in AI_AGENT_BINARIES {
        if found.iter().any(|f| f.eq_ignore_ascii_case(bin)) {
            ready.push(bin.to_string());
        } else {
            missing.push(bin.to_string());
        }
    }
    (ready, missing)
}

struct ProbedEnv {
    pwsh_version: Option<String>,
    installed_ps_modules: Vec<String>,
    live_user_path: Option<String>,
    live_machine_path: Option<String>,
    found_ai_bins: Vec<String>,
    utf8_output_ready: bool,
    console_encoding: String,
}

/// Probes `pwsh` version, recommended modules, live User/Machine PATH from the Windows Registry,
/// and non-interactive AI binary availability (`pwsh -NoProfile`) in a single fast call.
fn probe_pwsh_and_live_path() -> ProbedEnv {
    let ai_list = AI_AGENT_BINARIES
        .iter()
        .map(|b| format!("'{b}'"))
        .collect::<Vec<_>>()
        .join(",");

    let script = format!(
        "$v = $PSVersionTable.PSVersion.ToString(); \
         $m = (Get-Module -ListAvailable PSReadLine, CompletionPredictor, Terminal-Icons, PSFzf | Select-Object -ExpandProperty Name -Unique) -join ','; \
         $u = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         $s = [Environment]::GetEnvironmentVariable('Path', 'Machine'); \
         $aiFound = @({ai_list}) | Where-Object {{ $null -ne (Get-Command $_ -ErrorAction SilentlyContinue) }}; \
         $enc = [Console]::OutputEncoding.WebName; \
         Write-Output \"VER=$v\"; \
         Write-Output \"MODS=$m\"; \
         Write-Output \"USER_PATH=$u\"; \
         Write-Output \"MACHINE_PATH=$s\"; \
         Write-Output (\"AI_BINS=\" + ($aiFound -join ',')); \
         Write-Output \"UTF8=$enc\""
    );

    let mut cmd = Command::new("pwsh");
    cmd.args(["-NoProfile", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(output) = cmd.output() else {
        return ProbedEnv {
            pwsh_version: None,
            installed_ps_modules: Vec::new(),
            live_user_path: None,
            live_machine_path: None,
            found_ai_bins: Vec::new(),
            utf8_output_ready: false,
            console_encoding: "unknown".to_string(),
        };
    };
    if !output.status.success() {
        return ProbedEnv {
            pwsh_version: None,
            installed_ps_modules: Vec::new(),
            live_user_path: None,
            live_machine_path: None,
            found_ai_bins: Vec::new(),
            utf8_output_ready: false,
            console_encoding: "unknown".to_string(),
        };
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut pwsh_version = None;
    let mut installed_ps_modules = Vec::new();
    let mut live_user_path = None;
    let mut live_machine_path = None;
    let mut found_ai_bins = Vec::new();
    let mut utf8_output_ready = false;
    let mut console_encoding = "unknown".to_string();

    for line in stdout.lines() {
        if let Some(v) = line.strip_prefix("VER=") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                pwsh_version = Some(trimmed.to_string());
            }
        } else if let Some(m) = line.strip_prefix("MODS=") {
            installed_ps_modules = m
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
        } else if let Some(u) = line.strip_prefix("USER_PATH=") {
            live_user_path = Some(u.to_string());
        } else if let Some(s) = line.strip_prefix("MACHINE_PATH=") {
            live_machine_path = Some(s.to_string());
        } else if let Some(bins) = line.strip_prefix("AI_BINS=") {
            found_ai_bins = bins
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
        } else if let Some(enc) = line.strip_prefix("UTF8=") {
            let trimmed = enc.trim();
            if !trimmed.is_empty() {
                console_encoding = trimmed.to_string();
                utf8_output_ready = trimmed.to_ascii_lowercase().contains("utf-8");
            }
        }
    }

    ProbedEnv {
        pwsh_version,
        installed_ps_modules,
        live_user_path,
        live_machine_path,
        found_ai_bins,
        utf8_output_ready,
        console_encoding,
    }
}

/// Generates a concise, ready-to-paste `AGENTS.md` / `CLAUDE.md` / `GEMINI.md` snippet
/// documenting the fast CLIs verified live in non-interactive Windows `PATH` plus Vellum CLI commands.
pub fn generate_ai_agent_guide(diag: &EnvironmentDiagnostics) -> String {
    let mut out = String::new();
    out.push_str("## Windows CLI Toolchain (managed by Vellum)\n\n");
    out.push_str("Use these fast native binaries available in non-interactive `PATH` instead of slower PowerShell defaults (`Get-ChildItem`, `Select-String`, `Get-Content`):\n\n");

    let descriptions: &[(&str, &str)] = &[
        ("rg", "`rg <pattern> [path]` — fast recursive code/regex search respecting `.gitignore`"),
        ("fd", "`fd <pattern> [path]` — fast file discovery respecting `.gitignore`"),
        ("ast-grep", "`ast-grep --pattern '<ast>' [path]` — structural AST code search"),
        ("jq", "`jq '<filter>' <file>` — extract JSON fields without reading huge payloads"),
        ("yq", "`yq '<filter>' <file>` — extract YAML/TOML/XML fields cleanly"),
        ("tokei", "`tokei [path]` — instant codebase language & line-count overview"),
        ("eza", "`eza --tree --level=2` — compact directory tree overview"),
        ("bat", "`bat -n -r <start>:<end> <file>` — numbered slice inspection"),
        ("delta", "`git diff` — syntax-highlighted diffs via `delta`"),
        ("git", "`git` — version control"),
        ("gh", "`gh` — GitHub PRs, issues, CI runs, and releases"),
    ];

    let mut any_listed = false;
    for &(bin, desc) in descriptions {
        if diag
            .ai_ready_binaries
            .iter()
            .any(|b| b.eq_ignore_ascii_case(bin))
        {
            out.push_str(&format!("- {desc}\n"));
            any_listed = true;
        }
    }
    if !any_listed {
        out.push_str("- *(Nenhum binário do Kit IA detectado ainda no PATH — instale pela aba Ferramentas no Vellum.)*\n");
    }

    if !diag.ai_missing_binaries.is_empty() {
        out.push_str(&format!(
            "\nNot currently in `PATH`: `{}`.\n",
            diag.ai_missing_binaries.join("`, `")
        ));
    }

    out.push_str("\n### Vellum AST Code Intelligence (`vellum-cli` / 10 MCP tools)\n");
    out.push_str("- `vellum-cli smart-map [path] --max-tokens 1500 --json` — Personalized PageRank architectural RepoMap (incremental AST cache)\n");
    out.push_str("- `vellum-cli map [path] --json` — compact nested-`.gitignore`-aware directory tree\n");
    out.push_str("- `vellum-cli refs <symbol> [path] --json` — cross-file definitions, imports, and call sites\n");
    out.push_str("- `vellum-cli search <regex> [path] --json` — fast `.gitignore`-aware regex search (never hangs on stdin)\n");
    out.push_str("- `vellum-cli outline <file> --json` — native `tree-sitter` AST symbols with `start_line..end_line` and parent class/impl\n");
    out.push_str("- `vellum-cli symbol <file> <Class.method> --json` — read ONLY the exact body of a named symbol\n");
    out.push_str("- `vellum-cli compress <file> --json` — AST skeleton preserving imports/types/signatures while eliding long bodies\n");
    out.push_str("- `vellum-cli slice <file> <start>:<end> --json` — read targeted lines\n");
    out.push_str("- `vellum-cli mcp` — native MCP stdio server exposing all 10 tools (`smart_map`, `map_repo`, `find_references`, `search_code`, `read_outline`, `read_symbol`, `read_compressed`, `read_slice`, `env_health`, `list_tools`)\n");

    out
}

/// Runs a non-destructive diagnostic scan of live PATH, Scoop shims, PowerShell 7, modules,
/// non-interactive AI binary availability, and profile files.
pub fn run_diagnostics(cfg: &VellumConfig) -> AppResult<EnvironmentDiagnostics> {
    let probed = probe_pwsh_and_live_path();

    let (orphaned_user_entries, orphaned_machine_entries, combined_path) =
        match (&probed.live_user_path, &probed.live_machine_path) {
            (Some(user), Some(machine)) => {
                let u_orph = find_orphaned_path_entries(user);
                let m_orph = find_orphaned_path_entries(machine);
                let combined = format!("{machine};{user}");
                (u_orph, m_orph, combined)
            }
            _ => {
                let fallback = std::env::var("PATH").unwrap_or_default();
                (
                    find_orphaned_path_entries(&fallback),
                    Vec::new(),
                    fallback,
                )
            }
        };

    let mut orphaned_path_entries = orphaned_user_entries.clone();
    for entry in &orphaned_machine_entries {
        if !orphaned_path_entries
            .iter()
            .any(|e| e.eq_ignore_ascii_case(entry))
        {
            orphaned_path_entries.push(entry.clone());
        }
    }

    let (ai_ready_binaries, ai_missing_binaries) = partition_ai_binaries(&probed.found_ai_bins);

    let scoop_shims = dirs::home_dir()
        .map(|h| h.join("scoop").join("shims"))
        .unwrap_or_default();
    let scoop_shims_str = scoop_shims.to_string_lossy().into_owned();
    let scoop_shims_exists = scoop_shims.exists();
    let scoop_shims_in_path = path_contains_dir(&combined_path, &scoop_shims_str);

    let backups_dir_str = config_store::backups_dir()?
        .to_string_lossy()
        .into_owned();

    let mut checks = Vec::new();

    if let Some(ref ver) = probed.pwsh_version {
        checks.push(DiagnosticCheck {
            id: "pwsh".to_string(),
            label: "PowerShell 7 (pwsh)".to_string(),
            status: "ok".to_string(),
            detail: format!("Versão {ver} detectada."),
        });
    } else {
        checks.push(DiagnosticCheck {
            id: "pwsh".to_string(),
            label: "PowerShell 7 (pwsh)".to_string(),
            status: "error".to_string(),
            detail: "Executável pwsh não encontrado no PATH.".to_string(),
        });
    }

    let core_ai_missing: Vec<&str> = ["rg", "fd", "jq"]
        .into_iter()
        .filter(|b| !ai_ready_binaries.iter().any(|r| r.eq_ignore_ascii_case(b)))
        .collect();
    checks.push(DiagnosticCheck {
        id: "ai-ready".to_string(),
        label: "Pronto para Agentes de IA (pwsh -NoProfile)".to_string(),
        status: if core_ai_missing.is_empty() {
            "ok".to_string()
        } else {
            "warning".to_string()
        },
        detail: if ai_missing_binaries.is_empty() {
            if probed.utf8_output_ready {
                format!(
                    "Todos os {} binários do Kit IA respondem fora do perfil (console UTF-8 ativo).",
                    ai_ready_binaries.len()
                )
            } else {
                format!(
                    "Todos os {} binários do Kit IA respondem fora do perfil (console Windows padrão: {}; vellum-cli/MCP sempre emite UTF-8 puro).",
                    ai_ready_binaries.len(),
                    probed.console_encoding
                )
            }
        } else {
            format!(
                "{}/{} binários prontos no PATH não-interativo (console: {}). Opcionais ausentes: {}.",
                ai_ready_binaries.len(),
                AI_AGENT_BINARIES.len(),
                probed.console_encoding,
                ai_missing_binaries.join(", ")
            )
        },
    });

    checks.push(DiagnosticCheck {
        id: "scoop-shims".to_string(),
        label: "Scoop shims".to_string(),
        status: if scoop_shims_exists && scoop_shims_in_path {
            "ok".to_string()
        } else if scoop_shims_exists {
            "warning".to_string()
        } else {
            "error".to_string()
        },
        detail: if scoop_shims_exists && scoop_shims_in_path {
            format!("Ativo no PATH do Windows: {scoop_shims_str}")
        } else if scoop_shims_exists {
            format!("Existe em {scoop_shims_str}, mas não está configurado no PATH do usuário.")
        } else {
            "Diretório scoop/shims não encontrado.".to_string()
        },
    });

    let expected_modules = [
        "PSReadLine",
        "CompletionPredictor",
        "Terminal-Icons",
        "PSFzf",
    ];
    let missing_modules: Vec<&str> = expected_modules
        .iter()
        .copied()
        .filter(|m| {
            !probed
                .installed_ps_modules
                .iter()
                .any(|inst| inst.eq_ignore_ascii_case(m))
        })
        .collect();
    checks.push(DiagnosticCheck {
        id: "ps-modules".to_string(),
        label: "Módulos PowerShell".to_string(),
        status: if missing_modules.is_empty() {
            "ok".to_string()
        } else {
            "warning".to_string()
        },
        detail: if missing_modules.is_empty() {
            "Todos os 4 módulos recomendados estão instalados.".to_string()
        } else {
            format!("Ausentes: {}", missing_modules.join(", "))
        },
    });

    checks.push(DiagnosticCheck {
        id: "path-orphans".to_string(),
        label: "Entradas órfãs no PATH".to_string(),
        status: if orphaned_path_entries.is_empty() {
            "ok".to_string()
        } else {
            "warning".to_string()
        },
        detail: if orphaned_path_entries.is_empty() {
            "Nenhuma entrada inexistente encontrada no PATH atual do Windows.".to_string()
        } else {
            format!(
                "{} entrada(s) apontam para pastas inexistentes ({} usuário, {} sistema).",
                orphaned_path_entries.len(),
                orphaned_user_entries.len(),
                orphaned_machine_entries.len()
            )
        },
    });

    let omp_exists = Path::new(&cfg.meta.omp_config_path).exists();
    checks.push(DiagnosticCheck {
        id: "omp-config".to_string(),
        label: "Configuração Oh My Posh".to_string(),
        status: if omp_exists {
            "ok".to_string()
        } else {
            "warning".to_string()
        },
        detail: if omp_exists {
            cfg.meta.omp_config_path.clone()
        } else {
            format!("Arquivo não encontrado: {}", cfg.meta.omp_config_path)
        },
    });

    if let Ok(vdir) = config_store::vellum_dir() {
        let managed_bin = vdir.join("managed").join("bin");
        if managed_bin.exists() {
            let managed_bin_str = managed_bin.to_string_lossy().into_owned();
            let in_path = path_contains_dir(&combined_path, &managed_bin_str);
            checks.push(DiagnosticCheck {
                id: "vellum-managed-bin".to_string(),
                label: "Binários Vellum (GitHub Releases)".to_string(),
                status: if in_path {
                    "ok".to_string()
                } else {
                    "warning".to_string()
                },
                detail: if in_path {
                    format!("Ativo no PATH do Windows: {managed_bin_str}")
                } else {
                    format!(
                        "Adicione '{managed_bin_str}' ao PATH do usuário para chamar binários instalados via GitHub Releases."
                    )
                },
            });
        }
    }

    Ok(EnvironmentDiagnostics {
        checks,
        orphaned_path_entries,
        orphaned_user_entries,
        orphaned_machine_entries,
        scoop_shims_dir: scoop_shims_str,
        scoop_shims_in_path,
        pwsh_version: probed.pwsh_version,
        installed_ps_modules: probed.installed_ps_modules,
        backups_dir: backups_dir_str,
        ai_ready_binaries,
        ai_missing_binaries,
        utf8_output_ready: probed.utf8_output_ready,
        console_encoding: probed.console_encoding,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_orphaned_and_ignores_duplicates() {
        let existing = std::env::temp_dir().to_string_lossy().into_owned();
        let fake = r"C:\__vellum_does_not_exist_1__\bin";
        let raw = format!("{existing};{fake};{fake};;");
        let orphans = find_orphaned_path_entries(&raw);
        assert_eq!(orphans, vec![fake.to_string()]);
    }

    #[test]
    fn detects_path_entry_case_insensitively() {
        let raw = r"C:\Windows\System32;C:\Users\Demo\scoop\shims\;C:\Tools";
        assert!(path_contains_dir(raw, r"c:\users\demo\scoop\shims"));
        assert!(!path_contains_dir(raw, r"C:\Missing"));
    }

    #[test]
    fn expands_windows_percent_env_vars() {
        let temp = std::env::var("TEMP").or_else(|_| std::env::var("TMP"));
        if let Ok(val) = temp {
            assert_eq!(expand_windows_env_vars("%TEMP%\\sub"), format!("{val}\\sub"));
        }
        assert_eq!(
            expand_windows_env_vars("%__VELLUM_UNSET_VAR__%\\bin"),
            "%__VELLUM_UNSET_VAR__%\\bin"
        );
    }

    #[test]
    fn partitions_ai_binaries_and_generates_guide() {
        let found = vec!["rg".to_string(), "fd".to_string(), "JQ".to_string()];
        let (ready, missing) = partition_ai_binaries(&found);
        assert_eq!(ready, vec!["rg", "fd", "jq"]);
        assert!(missing.contains(&"ast-grep".to_string()));
        assert!(missing.contains(&"yq".to_string()));

        let diag = EnvironmentDiagnostics {
            checks: vec![],
            orphaned_path_entries: vec![],
            orphaned_user_entries: vec![],
            orphaned_machine_entries: vec![],
            scoop_shims_dir: String::new(),
            scoop_shims_in_path: true,
            pwsh_version: Some("7.7.1".to_string()),
            installed_ps_modules: vec![],
            backups_dir: String::new(),
            ai_ready_binaries: ready,
            ai_missing_binaries: missing,
            utf8_output_ready: true,
            console_encoding: "utf-8".to_string(),
        };

        let guide = generate_ai_agent_guide(&diag);
        assert!(guide.contains("rg <pattern>"));
        assert!(guide.contains("fd <pattern>"));
        assert!(guide.contains("jq '<filter>'"));
        assert!(guide.contains("vellum-cli outline <file> --json"));
        assert!(guide.contains("Not currently in `PATH`"));
    }
}
