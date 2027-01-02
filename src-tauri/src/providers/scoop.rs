use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use regex::Regex;
use serde::Deserialize;
use tokio::process::Command;
use tokio::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::model::catalog::{is_external_ignored, ToolSpec};
use crate::providers::{OperationResult, ProviderCapabilities, ToolProvider, ToolStatus};

pub const SCOOP_PROVIDER_ID: &str = "scoop";

const EXPORT_TIMEOUT: Duration = Duration::from_secs(20);
const MUTATION_TIMEOUT: Duration = Duration::from_secs(120);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// JSON structure returned by `scoop export` (Scoop v0.6.0).
#[derive(Debug, Clone, Deserialize)]
struct ScoopExport {
    #[serde(default)]
    #[allow(dead_code)]
    buckets: Vec<ScoopBucketEntry>,
    #[serde(default)]
    apps: Vec<ScoopAppEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct ScoopBucketEntry {
    #[serde(rename = "Name", default)]
    #[allow(dead_code)]
    name: String,
    #[serde(rename = "Source", default)]
    #[allow(dead_code)]
    source: String,
    #[serde(rename = "Updated", default)]
    #[allow(dead_code)]
    updated: String,
    #[serde(rename = "Manifests", default)]
    #[allow(dead_code)]
    manifests: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct ScoopAppEntry {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Version")]
    version: String,
    #[serde(rename = "Source", default)]
    source: String,
    #[serde(rename = "Updated", default)]
    #[allow(dead_code)]
    updated: String,
    #[serde(rename = "Info", default)]
    #[allow(dead_code)]
    info: String,
}

/// Minimal view of a Scoop bucket manifest (`<bucket>/bucket/<name>.json`).
#[derive(Debug, Clone, Deserialize)]
struct ScoopManifest {
    version: Option<String>,
}

/// `ToolProvider` implementation backed by Scoop on Windows.
///
/// Uses `scoop export` + direct reads of local bucket manifests for fast status
/// inspection (<100ms), avoiding the slow `scoop status` command.
#[derive(Debug, Clone, Default)]
pub struct ScoopProvider {
    scoop_root_override: Option<PathBuf>,
    scoop_exe_override: Option<PathBuf>,
    op_lock: Arc<Mutex<()>>,
}

impl ScoopProvider {
    /// Creates a `ScoopProvider` that auto-discovers Scoop via `SCOOP`, `PATH`,
    /// and `%USERPROFILE%\scoop`.
    pub fn new() -> Self {
        Self {
            scoop_root_override: None,
            scoop_exe_override: None,
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    #[cfg(test)]
    fn with_paths(scoop_root: PathBuf, scoop_exe: Option<PathBuf>) -> Self {
        Self {
            scoop_root_override: Some(scoop_root),
            scoop_exe_override: scoop_exe,
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    fn resolve_root(&self) -> Option<PathBuf> {
        if let Some(ref root) = self.scoop_root_override {
            return Some(root.clone());
        }
        resolve_scoop_root_from_env()
    }

    fn resolve_executable(&self) -> Option<PathBuf> {
        if let Some(ref exe) = self.scoop_exe_override {
            return exe.is_file().then(|| exe.clone());
        }
        resolve_scoop_executable()
    }

    async fn run_scoop(&self, args: &[&str]) -> AppResult<String> {
        let exe = self.resolve_executable().ok_or_else(|| {
            AppError::Provider(
                "Scoop não encontrado no PATH, na variável SCOOP ou em %USERPROFILE%\\scoop\\shims\\scoop.cmd."
                    .to_string(),
            )
        })?;

        let mut cmd = build_scoop_command(&exe, args);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let display_cmd = format!("scoop {}", args.join(" "));
        let timeout = timeout_for_args(args);
        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| {
                AppError::Provider(format!(
                    "Comando '{display_cmd}' excedeu o tempo limite de {}s.",
                    timeout.as_secs()
                ))
            })?
            .map_err(|err| {
                AppError::Provider(format!("Falha ao executar '{display_cmd}': {err}"))
            })?;

        let stdout = strip_bom(&String::from_utf8_lossy(&output.stdout)).to_string();
        let stderr = strip_ansi_codes(strip_bom(&String::from_utf8_lossy(&output.stderr)))
            .trim()
            .to_string();

        if !output.status.success() {
            let detail = if !stderr.is_empty() {
                stderr
            } else {
                strip_ansi_codes(&stdout).trim().to_string()
            };
            return Err(AppError::CommandFailed {
                command: display_cmd,
                code: output.status.code(),
                stderr: detail,
            });
        }

        Ok(stdout)
    }

    async fn load_export(&self) -> AppResult<ScoopExport> {
        let raw = self.run_scoop(&["export"]).await?;
        parse_scoop_export(&raw)
    }

    async fn find_installed_version(&self, tool_id: &str) -> Option<String> {
        let export = self.load_export().await.ok()?;
        find_app(&export, tool_id).map(|a| a.version.clone())
    }
}

#[async_trait]
impl ToolProvider for ScoopProvider {
    fn id(&self) -> &str {
        SCOOP_PROVIDER_ID
    }

    fn display_name(&self) -> &str {
        "Scoop"
    }

    fn description(&self) -> &str {
        "Gerencia CLIs via Scoop local com leitura rápida de manifests dos buckets."
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            can_install: true,
            can_update: true,
            can_uninstall: true,
            supports_parallel_download: false,
            supports_sha256_verify: true,
        }
    }

    async fn is_available(&self) -> bool {
        self.resolve_executable().is_some()
    }

    async fn list_statuses(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        let export = self.load_export().await?;
        let scoop_root = self.resolve_root();
        Ok(build_statuses(tools, &export, scoop_root.as_deref()))
    }

    async fn check_updates(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        let _guard = self.op_lock.lock().await;
        self.run_scoop(&["update"]).await?;
        let export = self.load_export().await?;
        let scoop_root = self.resolve_root();
        Ok(build_statuses(tools, &export, scoop_root.as_deref()))
    }

    async fn install(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        ensure_managed_and_safe(tool)?;
        let _guard = self.op_lock.lock().await;
        let previous_version = self.find_installed_version(&tool.id).await;
        let target = format_install_target(tool);

        self.run_scoop(&["install", &target]).await?;
        let new_version = self.find_installed_version(&tool.id).await;

        let message = match &new_version {
            Some(ver) => format!("{} instalado na versão {ver} via Scoop.", tool.display_name),
            None => format!("{} instalado via Scoop.", tool.display_name),
        };

        Ok(OperationResult {
            tool_id: tool.id.clone(),
            success: true,
            message,
            previous_version,
            new_version,
        })
    }

    async fn update(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        ensure_managed_and_safe(tool)?;
        let _guard = self.op_lock.lock().await;
        let previous_version = self.find_installed_version(&tool.id).await;

        self.run_scoop(&["update", &tool.id]).await?;
        let new_version = self.find_installed_version(&tool.id).await;

        let message = format_update_message(&tool.display_name, &previous_version, &new_version);

        Ok(OperationResult {
            tool_id: tool.id.clone(),
            success: true,
            message,
            previous_version,
            new_version,
        })
    }

    async fn update_all(&self, tools: &[ToolSpec]) -> AppResult<Vec<OperationResult>> {
        let _guard = self.op_lock.lock().await;
        let initial_export = self.load_export().await?;
        let scoop_root = self.resolve_root();
        let statuses = build_statuses(tools, &initial_export, scoop_root.as_deref());

        let mut results: Vec<OperationResult> = Vec::new();
        let mut updated_indices: Vec<(usize, String)> = Vec::new();

        // Update only catalog tools that are installed, safe, not externally ignored,
        // and actually have an update available. Never run blind `scoop update *`.
        // Reuses the initial export snapshot and does a single final refresh instead
        // of running `scoop export` twice per tool.
        for tool in tools {
            if is_external_ignored(&tool.id) {
                continue;
            }
            let status = statuses
                .iter()
                .find(|s| s.id.eq_ignore_ascii_case(&tool.id));
            let Some(status) = status else {
                continue;
            };
            if !status.installed || !status.update_available {
                continue;
            }

            if let Err(err) = ensure_managed_and_safe(tool) {
                results.push(OperationResult {
                    tool_id: tool.id.clone(),
                    success: false,
                    message: err.to_string(),
                    previous_version: status.installed_version.clone(),
                    new_version: status.installed_version.clone(),
                });
                continue;
            }

            match self.run_scoop(&["update", &tool.id]).await {
                Ok(_) => {
                    let idx = results.len();
                    updated_indices.push((idx, tool.display_name.clone()));
                    results.push(OperationResult {
                        tool_id: tool.id.clone(),
                        success: true,
                        message: format!("{} atualizado via Scoop.", tool.display_name),
                        previous_version: status.installed_version.clone(),
                        new_version: status.available_version.clone(),
                    });
                }
                Err(err) => results.push(OperationResult {
                    tool_id: tool.id.clone(),
                    success: false,
                    message: err.to_string(),
                    previous_version: status.installed_version.clone(),
                    new_version: status.installed_version.clone(),
                }),
            }
        }

        if !updated_indices.is_empty() {
            if let Ok(final_export) = self.load_export().await {
                for (idx, display_name) in updated_indices {
                    let res = &mut results[idx];
                    if let Some(app) = find_app(&final_export, &res.tool_id) {
                        res.new_version = Some(app.version.trim().to_string());
                    }
                    res.message =
                        format_update_message(&display_name, &res.previous_version, &res.new_version);
                }
            }
        }

        Ok(results)
    }

    async fn uninstall(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        ensure_managed_and_safe(tool)?;
        let _guard = self.op_lock.lock().await;
        let previous_version = self.find_installed_version(&tool.id).await;

        self.run_scoop(&["uninstall", &tool.id]).await?;

        Ok(OperationResult {
            tool_id: tool.id.clone(),
            success: true,
            message: format!("{} removido via Scoop.", tool.display_name),
            previous_version,
            new_version: None,
        })
    }

    async fn export_manifest(&self, tools: &[ToolSpec]) -> AppResult<Vec<String>> {
        let export = self.load_export().await?;
        Ok(format_manifest_entries(tools, &export))
    }
}

/// Validates that a Scoop package or bucket identifier only contains `[a-zA-Z0-9._-]`,
/// does not start with `-` (flag injection), and does not contain `..` (path traversal).
pub fn is_safe_identifier(value: &str) -> bool {
    if value.is_empty() || value.starts_with('-') || value.contains("..") {
        return false;
    }
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Ensures a `ToolSpec` is allowed to be mutated by Scoop and contains only safe identifiers.
pub fn ensure_managed_and_safe(tool: &ToolSpec) -> AppResult<()> {
    if !is_safe_identifier(&tool.id) {
        return Err(AppError::Validation(format!(
            "Identificador de ferramenta inválido para Scoop: '{}'. Permitido apenas [a-zA-Z0-9._-] sem '..' ou hífen inicial.",
            tool.id
        )));
    }

    if is_external_ignored(&tool.id) {
        return Err(AppError::Validation(format!(
            "A ferramenta '{}' é externa/ignorada e não pode ser gerenciada pelo Vellum via Scoop.",
            tool.id
        )));
    }

    if !tool.scoop_bucket.is_empty() && !is_safe_identifier(&tool.scoop_bucket) {
        return Err(AppError::Validation(format!(
            "Nome de bucket Scoop inválido para '{}': '{}'. Permitido apenas [a-zA-Z0-9._-].",
            tool.id, tool.scoop_bucket
        )));
    }

    Ok(())
}

fn format_install_target(tool: &ToolSpec) -> String {
    if tool.scoop_bucket.is_empty() {
        tool.id.clone()
    } else {
        format!("{}/{}", tool.scoop_bucket, tool.id)
    }
}

fn timeout_for_args(args: &[&str]) -> Duration {
    match args.first().copied() {
        Some("export") => EXPORT_TIMEOUT,
        _ => MUTATION_TIMEOUT,
    }
}

fn format_update_message(
    display_name: &str,
    previous_version: &Option<String>,
    new_version: &Option<String>,
) -> String {
    match (previous_version, new_version) {
        (Some(old), Some(new)) if old != new => {
            format!("{display_name} atualizado de {old} para {new}.")
        }
        (_, Some(ver)) => format!("{display_name} já está na versão {ver}."),
        _ => format!("{display_name} atualizado via Scoop."),
    }
}

fn strip_bom(input: &str) -> &str {
    input.strip_prefix('\u{feff}').unwrap_or(input)
}

/// Removes ANSI escape sequences (`ESC [ ... letter`) from CLI output before displaying errors.
pub(crate) fn strip_ansi_codes(input: &str) -> String {
    static ANSI_RE: OnceLock<Regex> = OnceLock::new();
    let re = ANSI_RE.get_or_init(|| {
        Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").expect("valid ANSI regex")
    });
    re.replace_all(input, "").into_owned()
}

fn parse_scoop_export(raw: &str) -> AppResult<ScoopExport> {
    let trimmed = strip_bom(raw).trim();
    if trimmed.is_empty() {
        return Err(AppError::Provider(
            "Saída vazia recebida de 'scoop export'.".to_string(),
        ));
    }
    serde_json::from_str::<ScoopExport>(trimmed).map_err(|err| {
        AppError::Provider(format!(
            "Falha ao interpretar JSON de 'scoop export': {err}"
        ))
    })
}

fn parse_manifest_version(raw: &str) -> Option<String> {
    let manifest: ScoopManifest = serde_json::from_str(strip_bom(raw).trim()).ok()?;
    manifest
        .version
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn read_local_manifest_version(scoop_root: &Path, bucket: &str, name: &str) -> Option<String> {
    if !is_safe_identifier(bucket) || !is_safe_identifier(name) {
        return None;
    }
    let manifest_path = scoop_root
        .join("buckets")
        .join(bucket)
        .join("bucket")
        .join(format!("{name}.json"));
    let content = std::fs::read_to_string(manifest_path).ok()?;
    parse_manifest_version(&content)
}

fn find_app<'a>(export: &'a ScoopExport, tool_id: &str) -> Option<&'a ScoopAppEntry> {
    export
        .apps
        .iter()
        .find(|app| app.name.eq_ignore_ascii_case(tool_id))
}

fn build_statuses(
    tools: &[ToolSpec],
    export: &ScoopExport,
    scoop_root: Option<&Path>,
) -> Vec<ToolStatus> {
    tools
        .iter()
        .map(|tool| {
            let app = find_app(export, &tool.id);
            let installed = app.is_some();
            let installed_version = app.map(|a| a.version.trim().to_string());

            let source = match app {
                Some(a) if !a.source.trim().is_empty() => Some(a.source.trim().to_string()),
                _ if !tool.scoop_bucket.trim().is_empty() => {
                    Some(tool.scoop_bucket.trim().to_string())
                }
                _ => None,
            };

            let manifest_bucket = source
                .as_deref()
                .filter(|b| is_safe_identifier(b))
                .or_else(|| {
                    let b = tool.scoop_bucket.trim();
                    is_safe_identifier(b).then_some(b)
                });

            let available_version = match (scoop_root, manifest_bucket) {
                (Some(root), Some(bucket)) => {
                    read_local_manifest_version(root, bucket, &tool.id)
                }
                _ => None,
            };

            let update_available = match (&installed_version, &available_version) {
                (Some(inst), Some(avail)) => is_newer_version(inst, avail),
                _ => false,
            };

            ToolStatus {
                id: tool.id.clone(),
                installed,
                installed_version,
                available_version,
                update_available,
                source,
                provider_id: SCOOP_PROVIDER_ID.to_string(),
            }
        })
        .collect()
}

fn format_manifest_entries(tools: &[ToolSpec], export: &ScoopExport) -> Vec<String> {
    let mut entries = Vec::new();
    for tool in tools {
        if is_external_ignored(&tool.id) {
            continue;
        }
        let Some(app) = find_app(export, &tool.id) else {
            continue;
        };
        let bucket = if !app.source.trim().is_empty() {
            app.source.trim()
        } else {
            tool.scoop_bucket.trim()
        };
        let version = app.version.trim();
        if bucket.is_empty() {
            entries.push(format!("{}@{version}", tool.id));
        } else {
            entries.push(format!("{bucket}/{}@{version}", tool.id));
        }
    }
    entries
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedVersion<'a> {
    core: Vec<u64>,
    pre: Option<&'a str>,
}

fn parse_version(raw: &str) -> Option<ParsedVersion<'_>> {
    let trimmed = raw.trim();
    // Strip optional leading 'v'/'V' only when followed by an ASCII digit.
    let without_v = match trimmed.as_bytes() {
        [b'v' | b'V', next, ..] if next.is_ascii_digit() => &trimmed[1..],
        _ => trimmed,
    };

    // Ignore optional '+build' metadata per SemVer.
    let no_build = without_v.split('+').next().unwrap_or(without_v);
    let (core_str, pre) = match no_build.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some((c, _)) => (c, None),
        None => (no_build, None),
    };

    if core_str.is_empty() {
        return None;
    }

    let core: Option<Vec<u64>> = core_str
        .split('.')
        .map(|s| s.parse::<u64>().ok())
        .collect();
    Some(ParsedVersion { core: core?, pre })
}

fn compare_prerelease(inst: &str, avail: &str) -> std::cmp::Ordering {
    let mut i_parts = inst.split('.');
    let mut a_parts = avail.split('.');
    loop {
        match (i_parts.next(), a_parts.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(ip), Some(ap)) if ip == ap => continue,
            (Some(ip), Some(ap)) => {
                let ord = match (ip.parse::<u64>(), ap.parse::<u64>()) {
                    (Ok(in_num), Ok(av_num)) => in_num.cmp(&av_num),
                    (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                    (Err(_), Err(_)) => ip.cmp(ap),
                };
                return ord;
            }
        }
    }
}

/// Compares dotted numeric versions (with optional `v` prefix, `+build`, and `-pre` suffix).
/// Returns `false` when either string is not parseable as a numeric version to avoid false
/// positives on pins, downgrades, or non-standard tags.
fn is_newer_version(installed: &str, available: &str) -> bool {
    let Some(inst) = parse_version(installed) else {
        return false;
    };
    let Some(avail) = parse_version(available) else {
        return false;
    };

    let len = inst.core.len().max(avail.core.len());
    for idx in 0..len {
        let iv = *inst.core.get(idx).unwrap_or(&0);
        let av = *avail.core.get(idx).unwrap_or(&0);
        if av != iv {
            return av > iv;
        }
    }

    match (inst.pre, avail.pre) {
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => false,
        (Some(ip), Some(ap)) => compare_prerelease(ip, ap) == std::cmp::Ordering::Less,
    }
}

fn resolve_scoop_root_from_env() -> Option<PathBuf> {
    if let Some(scoop_env) = std::env::var_os("SCOOP") {
        if !scoop_env.is_empty() {
            return Some(PathBuf::from(scoop_env));
        }
    }

    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        if !userprofile.is_empty() {
            return Some(PathBuf::from(userprofile).join("scoop"));
        }
    }

    dirs::home_dir().map(|home| home.join("scoop"))
}

fn resolve_scoop_executable() -> Option<PathBuf> {
    // 1. Explicit SCOOP environment variable shims directory.
    if let Some(scoop_env) = std::env::var_os("SCOOP") {
        if !scoop_env.is_empty() {
            let shims = PathBuf::from(scoop_env).join("shims");
            if let Some(found) = find_scoop_in_dir(&shims) {
                return Some(found);
            }
        }
    }

    // 2. Search PATH for scoop.cmd / scoop.ps1.
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if let Some(found) = find_scoop_in_dir(&dir) {
                return Some(found);
            }
        }
    }

    // 3. Explicit fallback to %USERPROFILE%\scoop\shims\scoop.{cmd,ps1}.
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        if !userprofile.is_empty() {
            let shims = PathBuf::from(userprofile).join("scoop").join("shims");
            if let Some(found) = find_scoop_in_dir(&shims) {
                return Some(found);
            }
        }
    }

    if let Some(home) = dirs::home_dir() {
        let shims = home.join("scoop").join("shims");
        if let Some(found) = find_scoop_in_dir(&shims) {
            return Some(found);
        }
    }

    None
}

fn find_scoop_in_dir(dir: &Path) -> Option<PathBuf> {
    for candidate in ["scoop.cmd", "scoop.ps1"] {
        let path = dir.join(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn build_scoop_command(exe: &Path, args: &[&str]) -> Command {
    let is_ps1 = exe
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ps1"));

    let mut cmd = if is_ps1 {
        let shell = find_powershell_shell();
        let mut c = Command::new(shell);
        c.args(["-NoProfile", "-ExecutionPolicy", "Unrestricted", "-File"])
            .arg(exe)
            .args(args);
        c
    } else {
        let mut c = Command::new(exe);
        c.args(args);
        c
    };

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

fn find_powershell_shell() -> &'static Path {
    static PS_SHELL: OnceLock<PathBuf> = OnceLock::new();
    PS_SHELL
        .get_or_init(|| {
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    let candidate = dir.join("pwsh.exe");
                    if candidate.is_file() {
                        return candidate;
                    }
                }
                for dir in std::env::split_paths(&path_var) {
                    let candidate = dir.join("powershell.exe");
                    if candidate.is_file() {
                        return candidate;
                    }
                }
            }
            PathBuf::from("powershell.exe")
        })
        .as_path()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::catalog::default_catalog;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time ok")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vellum_scoop_test_{prefix}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_manifest(root: &Path, bucket: &str, name: &str, content: &str) {
        let bucket_dir = root.join("buckets").join(bucket).join("bucket");
        std::fs::create_dir_all(&bucket_dir).expect("create bucket dir");
        std::fs::write(bucket_dir.join(format!("{name}.json")), content)
            .expect("write manifest");
    }

    fn sample_export_json() -> &'static str {
        r#"{
            "buckets": [
                {
                    "Name": "main",
                    "Source": "https://github.com/ScoopInstaller/Main.git",
                    "Updated": "2026-12-29T13:24:19-03:00",
                    "Manifests": 1771
                },
                {
                    "Name": "extras",
                    "Source": "https://github.com/ScoopInstaller/Extras",
                    "Updated": "2026-12-29T09:28:19-03:00",
                    "Manifests": 2484
                }
            ],
            "apps": [
                {
                    "Name": "bat",
                    "Version": "0.27.0",
                    "Source": "main",
                    "Updated": "2026-12-29T13:59:25.5161724-03:00",
                    "Info": ""
                },
                {
                    "Name": "lazygit",
                    "Version": "0.68.0",
                    "Source": "extras",
                    "Updated": "2026-12-29T13:59:28.4131585-03:00",
                    "Info": ""
                },
                {
                    "Name": "oh-my-posh",
                    "Version": "24.0.0",
                    "Source": "main",
                    "Updated": "2026-12-29T13:59:29-03:00",
                    "Info": ""
                },
                {
                    "Name": "some-other-cli",
                    "Version": "1.2.3",
                    "Source": "main",
                    "Updated": "2026-12-29T13:59:29-03:00",
                    "Info": ""
                }
            ]
        }"#
    }

    fn make_spec(id: &str, bucket: &str) -> ToolSpec {
        ToolSpec {
            id: id.to_string(),
            display_name: id.to_string(),
            description: String::new(),
            category: "Test".to_string(),
            binary_name: id.to_string(),
            scoop_bucket: bucket.to_string(),
            github_repo: format!("owner/{id}"),
            managed_by_default: true,
            ai_recommended: false,
            homepage: String::new(),
        }
    }

    #[test]
    fn parse_scoop_export_json_and_bom() {
        let export = parse_scoop_export(sample_export_json()).expect("valid json");
        assert_eq!(export.buckets.len(), 2);
        assert_eq!(export.apps.len(), 4);
        assert_eq!(export.apps[0].name, "bat");
        assert_eq!(export.apps[0].version, "0.27.0");
        assert_eq!(export.apps[1].source, "extras");

        let with_bom = format!("\u{feff}{}", sample_export_json());
        let parsed_bom = parse_scoop_export(&with_bom).expect("valid json with BOM");
        assert_eq!(parsed_bom.apps.len(), 4);

        assert!(parse_scoop_export("   ").is_err());
        assert!(parse_scoop_export("{not-json").is_err());
    }

    #[test]
    fn parse_bucket_manifest_and_detect_updates() {
        let root = make_temp_dir("manifests");
        write_manifest(&root, "main", "bat", r#"{ "version": "0.27.0" }"#);
        write_manifest(&root, "extras", "lazygit", r#"{ "version": "0.69.0" }"#);
        write_manifest(&root, "main", "jq", "\u{feff}{ \"version\": \"1.8.2\" }");

        let export = parse_scoop_export(sample_export_json()).expect("export");
        let tools = vec![
            make_spec("bat", "main"),
            make_spec("lazygit", "extras"),
            make_spec("jq", "main"),
            make_spec("ripgrep", "main"),
        ];

        let statuses = build_statuses(&tools, &export, Some(&root));
        assert_eq!(statuses.len(), 4);

        // bat: installed & up to date
        assert!(statuses[0].installed);
        assert_eq!(statuses[0].installed_version.as_deref(), Some("0.27.0"));
        assert_eq!(statuses[0].available_version.as_deref(), Some("0.27.0"));
        assert!(!statuses[0].update_available);
        assert_eq!(statuses[0].source.as_deref(), Some("main"));
        assert_eq!(statuses[0].provider_id, "scoop");

        // lazygit: installed & update available (0.68.0 -> 0.69.0)
        assert!(statuses[1].installed);
        assert_eq!(statuses[1].installed_version.as_deref(), Some("0.68.0"));
        assert_eq!(statuses[1].available_version.as_deref(), Some("0.69.0"));
        assert!(statuses[1].update_available);
        assert_eq!(statuses[1].source.as_deref(), Some("extras"));

        // jq: not installed, local manifest still resolved
        assert!(!statuses[2].installed);
        assert_eq!(statuses[2].installed_version, None);
        assert_eq!(statuses[2].available_version.as_deref(), Some("1.8.2"));
        assert!(!statuses[2].update_available);

        // ripgrep: not installed, missing manifest -> None
        assert!(!statuses[3].installed);
        assert_eq!(statuses[3].available_version, None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_malformed_returns_none() {
        assert_eq!(parse_manifest_version("{broken"), None);
        assert_eq!(parse_manifest_version(r#"{ "version": "   " }"#), None);
        assert_eq!(parse_manifest_version(r#"{}"#), None);
        assert_eq!(
            parse_manifest_version(r#"{ "version": "0.27.0" }"#),
            Some("0.27.0".to_string())
        );
    }

    #[test]
    fn version_comparison_semantics() {
        assert!(is_newer_version("0.27.0", "0.28.0"));
        assert!(is_newer_version("v0.27.0", "V0.28.0"));
        assert!(is_newer_version("1.9.0", "1.10.0"));
        assert!(is_newer_version("26.9.1", "26.10.0"));
        assert!(!is_newer_version("0.27.0", "0.27.0"));
        assert!(!is_newer_version("v0.27.0", "0.27.0"));
        assert!(!is_newer_version("0.28.0", "0.27.0"));
        assert!(!is_newer_version("1.0", "1.0.0"));
        assert!(is_newer_version("1.0", "1.0.1"));
        assert!(is_newer_version("1.0.0-alpha", "1.0.0-beta"));
        assert!(is_newer_version("1.0.0-rc.1", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
        assert!(is_newer_version("1.0.0-rc.2", "1.0.0-rc.10"));
        assert!(!is_newer_version("1.0.0-rc.10", "1.0.0-rc.2"));
        assert!(!is_newer_version("1.0.0", "nightly"));
        assert!(!is_newer_version("nightly", "1.0.0"));
        assert!(!is_newer_version("custom-a", "custom-b"));
    }

    #[test]
    fn strip_ansi_removes_escape_sequences() {
        let raw = "\x1b[31mERROR\x1b[0m: \x1b[1;33mscoop update\x1b[0m falhou";
        assert_eq!(strip_ansi_codes(raw), "ERROR: scoop update falhou");
        assert_eq!(strip_ansi_codes("plain text"), "plain text");
    }

    #[test]
    fn timeout_distinguishes_export_and_mutations() {
        assert_eq!(timeout_for_args(&["export"]), EXPORT_TIMEOUT);
        assert_eq!(timeout_for_args(&["update"]), MUTATION_TIMEOUT);
        assert_eq!(timeout_for_args(&["install", "main/bat"]), MUTATION_TIMEOUT);
    }

    #[test]
    fn sanitize_identifier_blocks_injection_and_traversal() {
        for valid in ["bat", "lazygit", "oh-my-posh", "ripgrep", "v2.1_beta-1", "extras"] {
            assert!(is_safe_identifier(valid), "expected valid: {valid}");
        }

        for invalid in [
            "",
            "-flag",
            "--purge",
            "../evil",
            "bat; calc",
            "bat && whoami",
            "bat | dir",
            "bat`id`",
            "bat$(id)",
            "main/bat",
            "main\\bat",
            "bat space",
            "bat\nwhoami",
        ] {
            assert!(!is_safe_identifier(invalid), "expected invalid: {invalid:?}");
        }
    }

    #[tokio::test]
    async fn blocks_external_ignored_tools_without_executing_scoop() {
        let root = make_temp_dir("blocked");
        let provider = ScoopProvider::with_paths(root.clone(), None);

        for ext_id in ["oh-my-posh", "git", "gh", "puro", "punkbuster"] {
            let spec = make_spec(ext_id, "main");
            let err_install = provider.install(&spec).await.expect_err("install blocked");
            assert!(matches!(err_install, AppError::Validation(_)));

            let err_update = provider.update(&spec).await.expect_err("update blocked");
            assert!(matches!(err_update, AppError::Validation(_)));

            let err_uninstall = provider
                .uninstall(&spec)
                .await
                .expect_err("uninstall blocked");
            assert!(matches!(err_uninstall, AppError::Validation(_)));
        }

        let bad_spec = make_spec("bat;whoami", "main");
        assert!(matches!(
            provider.install(&bad_spec).await,
            Err(AppError::Validation(_))
        ));

        let bad_bucket = make_spec("bat", "../evil");
        assert!(matches!(
            provider.install(&bad_bucket).await,
            Err(AppError::Validation(_))
        ));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn format_manifest_filters_catalog_and_ignores_external() {
        let export = parse_scoop_export(sample_export_json()).expect("export");
        let mut tools = default_catalog();
        tools.push(make_spec("oh-my-posh", "main"));

        let entries = format_manifest_entries(&tools, &export);
        assert_eq!(
            entries,
            vec![
                "main/bat@0.27.0".to_string(),
                "extras/lazygit@0.68.0".to_string(),
            ]
        );
    }

    #[test]
    fn find_scoop_in_dir_prefers_cmd_over_ps1() {
        let dir = make_temp_dir("shims");
        let ps1 = dir.join("scoop.ps1");
        std::fs::write(&ps1, "").expect("write ps1");
        assert_eq!(find_scoop_in_dir(&dir), Some(ps1));

        let cmd = dir.join("scoop.cmd");
        std::fs::write(&cmd, "").expect("write cmd");
        assert_eq!(find_scoop_in_dir(&dir), Some(cmd));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
