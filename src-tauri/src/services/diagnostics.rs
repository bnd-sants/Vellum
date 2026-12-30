use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::model::config::VellumConfig;
use crate::services::config_store;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
    pub scoop_shims_dir: String,
    pub scoop_shims_in_path: bool,
    pub pwsh_version: Option<String>,
    pub installed_ps_modules: Vec<String>,
    pub backups_dir: String,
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
        if !Path::new(trimmed).exists() {
            orphans.push(trimmed.to_string());
        }
    }
    orphans
}

fn path_contains_dir(raw_path: &str, target: &str) -> bool {
    let normalized = target.trim_end_matches(['\\', '/']).to_ascii_lowercase();
    raw_path.split(';').any(|entry| {
        entry
            .trim()
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
            == normalized
    })
}

fn probe_pwsh_modules() -> (Option<String>, Vec<String>) {
    let mut cmd = Command::new("pwsh");
    cmd.args([
        "-NoProfile",
        "-Command",
        "$v = $PSVersionTable.PSVersion.ToString(); $m = (Get-Module -ListAvailable PSReadLine, CompletionPredictor, Terminal-Icons, PSFzf | Select-Object -ExpandProperty Name -Unique) -join ','; Write-Output \"VER=$v\"; Write-Output \"MODS=$m\"",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(output) = cmd.output() else {
        return (None, Vec::new());
    };
    if !output.status.success() {
        return (None, Vec::new());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut ver = None;
    let mut mods = Vec::new();
    for line in stdout.lines() {
        if let Some(v) = line.strip_prefix("VER=") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                ver = Some(trimmed.to_string());
            }
        } else if let Some(m) = line.strip_prefix("MODS=") {
            mods = m
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
        }
    }
    (ver, mods)
}

/// Runs a non-destructive diagnostic scan of PATH, Scoop shims, PowerShell 7, modules, and profile files.
pub fn run_diagnostics(cfg: &VellumConfig) -> AppResult<EnvironmentDiagnostics> {
    let raw_path = std::env::var("PATH").unwrap_or_default();
    let orphaned_path_entries = find_orphaned_path_entries(&raw_path);

    let scoop_shims = dirs::home_dir()
        .map(|h| h.join("scoop").join("shims"))
        .unwrap_or_default();
    let scoop_shims_str = scoop_shims.to_string_lossy().into_owned();
    let scoop_shims_exists = scoop_shims.exists();
    let scoop_shims_in_path = path_contains_dir(&raw_path, &scoop_shims_str);

    let (pwsh_version, installed_ps_modules) = probe_pwsh_modules();
    let backups_dir_str = config_store::backups_dir()?
        .to_string_lossy()
        .into_owned();

    let mut checks = Vec::new();

    if let Some(ref ver) = pwsh_version {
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
            format!("Ativo no PATH: {scoop_shims_str}")
        } else if scoop_shims_exists {
            format!("Existe em {scoop_shims_str}, mas este processo ainda não herdou no PATH.")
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
            !installed_ps_modules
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
            "Nenhuma entrada inexistente encontrada no PATH atual.".to_string()
        } else {
            format!(
                "{} entrada(s) no PATH apontam para pastas que não existem mais.",
                orphaned_path_entries.len()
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

    Ok(EnvironmentDiagnostics {
        checks,
        orphaned_path_entries,
        scoop_shims_dir: scoop_shims_str,
        scoop_shims_in_path,
        pwsh_version,
        installed_ps_modules,
        backups_dir: backups_dir_str,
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
}
