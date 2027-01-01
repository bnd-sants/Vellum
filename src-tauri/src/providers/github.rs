use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use futures_util::future::try_join_all;
use reqwest::header::{ACCEPT, ACCEPT_RANGES, CONTENT_LENGTH, RANGE, USER_AGENT};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use zip::ZipArchive;

use crate::error::{AppError, AppResult};
use crate::model::catalog::{is_external_ignored, ToolSpec};
use crate::providers::{OperationResult, ProviderCapabilities, ToolProvider, ToolStatus};
use crate::services::config_store;
use crate::services::fs_util::atomic_write_utf8;

pub const GITHUB_PROVIDER_ID: &str = "github";

const PARALLEL_THRESHOLD_BYTES: u64 = 2 * 1024 * 1024;
const PARALLEL_CHUNKS: usize = 4;
const HTTP_TIMEOUT_SECS: u64 = 60;
const API_TIMEOUT_SECS: u64 = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstalledRecord {
    tool_id: String,
    repo: String,
    version: String,
    asset_name: String,
    sha256: String,
    binary_filename: String,
    installed_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ManagedManifest {
    packages: BTreeMap<String, InstalledRecord>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// Native package provider installing Windows CLI binaries directly from GitHub Releases
/// with parallel HTTP `Range` downloads, SHA-256 verification, and isolated storage under
/// `~/.config/vellum/managed/` (zero Control Panel entries and zero Scoop dependency).
#[derive(Clone, Debug)]
pub struct GitHubReleaseProvider {
    root_dir: Option<PathBuf>,
    op_lock: Arc<Mutex<()>>,
}

impl Default for GitHubReleaseProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl GitHubReleaseProvider {
    pub fn new() -> Self {
        Self {
            root_dir: None,
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    #[cfg(test)]
    pub fn with_root(root_dir: PathBuf) -> Self {
        Self {
            root_dir: Some(root_dir),
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    fn managed_root(&self) -> AppResult<PathBuf> {
        if let Some(ref root) = self.root_dir {
            return Ok(root.clone());
        }
        Ok(config_store::vellum_dir()?.join("managed"))
    }

    fn bin_dir(&self) -> AppResult<PathBuf> {
        Ok(self.managed_root()?.join("bin"))
    }

    fn packages_dir(&self) -> AppResult<PathBuf> {
        Ok(self.managed_root()?.join("packages"))
    }

    fn manifest_path(&self) -> AppResult<PathBuf> {
        Ok(self.managed_root()?.join("manifest.json"))
    }

    fn load_manifest(&self) -> AppResult<ManagedManifest> {
        let path = self.manifest_path()?;
        if !path.exists() {
            return Ok(ManagedManifest::default());
        }
        let raw = fs::read_to_string(&path)?;
        let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let parsed: ManagedManifest = serde_json::from_str(stripped)?;
        Ok(parsed)
    }

    fn save_manifest(&self, manifest: &ManagedManifest) -> AppResult<()> {
        let path = self.manifest_path()?;
        let serialized = serde_json::to_string_pretty(manifest)?;
        atomic_write_utf8(&path, &serialized)
    }

    fn build_client(timeout_secs: u64) -> AppResult<Client> {
        Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .map_err(|e| AppError::Provider(format!("Falha ao criar cliente HTTP: {e}")))
    }

    fn github_headers(accept: &str) -> reqwest::header::HeaderMap {
        let mut headers = reqwest::header::HeaderMap::new();
        if let Ok(val) = reqwest::header::HeaderValue::from_str(accept) {
            headers.insert(ACCEPT, val);
        }
        headers.insert(
            USER_AGENT,
            reqwest::header::HeaderValue::from_static("Vellum-Hub/0.5 (Windows x86_64)"),
        );
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                if let Ok(auth) =
                    reqwest::header::HeaderValue::from_str(&format!("Bearer {trimmed}"))
                {
                    headers.insert(reqwest::header::AUTHORIZATION, auth);
                }
            }
        }
        headers
    }

    async fn fetch_latest_release(&self, repo: &str) -> AppResult<GitHubRelease> {
        validate_github_repo(repo)?;
        let client = Self::build_client(API_TIMEOUT_SECS)?;
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let resp = client
            .get(&url)
            .headers(Self::github_headers("application/vnd.github+json"))
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("Erro ao consultar GitHub ({repo}): {e}")))?;

        if resp.status() == reqwest::StatusCode::FORBIDDEN
            || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            return Err(AppError::Provider(format!(
                "Limite de requisições da API do GitHub atingido para '{repo}'. Defina GITHUB_TOKEN ou tente novamente em alguns minutos."
            )));
        }
        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "GitHub API retornou status {} para '{repo}'.",
                resp.status()
            )));
        }

        let release: GitHubRelease = resp
            .json()
            .await
            .map_err(|e| AppError::Provider(format!("Resposta inválida do GitHub ({repo}): {e}")))?;
        if release.draft || release.prerelease {
            return Err(AppError::Provider(format!(
                "Última release de '{repo}' é rascunho ou pré-lançamento."
            )));
        }
        Ok(release)
    }

    async fn download_bytes(&self, url: &str) -> AppResult<Vec<u8>> {
        let client = Self::build_client(HTTP_TIMEOUT_SECS)?;
        let headers = Self::github_headers("application/octet-stream");

        // Probe server for Range support and content length to enable parallel downloads.
        if let Ok(head) = client.head(url).headers(headers.clone()).send().await {
            let supports_ranges = head
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.eq_ignore_ascii_case("bytes"));
            let total_len = head
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);

            if supports_ranges && total_len >= PARALLEL_THRESHOLD_BYTES {
                if let Ok(bytes) =
                    download_parallel(&client, url, &headers, total_len, PARALLEL_CHUNKS).await
                {
                    return Ok(bytes);
                }
            }
        }

        // Clean single-stream fallback.
        let resp = client
            .get(url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("Erro ao baixar asset: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "Falha no download (HTTP {}).",
                resp.status()
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::Provider(format!("Erro ao ler stream de download: {e}")))?;
        Ok(bytes.to_vec())
    }

    async fn resolve_expected_sha256(
        &self,
        release: &GitHubRelease,
        asset: &GitHubAsset,
    ) -> Option<String> {
        // 1. Prefer GitHub's native asset digest (`sha256:<hex>`).
        if let Some(ref digest) = asset.digest {
            if let Some(hex) = digest.strip_prefix("sha256:") {
                if is_valid_sha256_hex(hex) {
                    return Some(hex.to_ascii_lowercase());
                }
            }
        }

        // 2. Fallback to sidecar checksum files in the same release.
        let lower_asset = asset.name.to_ascii_lowercase();
        let candidates: Vec<&GitHubAsset> = release
            .assets
            .iter()
            .filter(|a| {
                let n = a.name.to_ascii_lowercase();
                n == format!("{lower_asset}.sha256")
                    || n == format!("{lower_asset}.sha256sum")
                    || n == "sha256sums"
                    || n == "sha256sums.txt"
                    || n == "checksums.txt"
                    || n.ends_with("_checksums.txt")
            })
            .collect();

        for checksum_asset in candidates {
            if checksum_asset.size > 512 * 1024 {
                continue;
            }
            if let Ok(bytes) = self.download_bytes(&checksum_asset.browser_download_url).await {
                if let Ok(text) = String::from_utf8(bytes) {
                    if let Some(hex) = parse_checksum_from_text(&text, &asset.name) {
                        return Some(hex);
                    }
                }
            }
        }

        None
    }

    async fn install_or_update_inner(
        &self,
        tool: &ToolSpec,
        is_update: bool,
    ) -> AppResult<OperationResult> {
        ensure_managed_tool(tool)?;
        let _guard = self.op_lock.lock().await;

        let mut manifest = self.load_manifest()?;
        let previous_version = manifest.packages.get(&tool.id).map(|r| r.version.clone());

        let release = self.fetch_latest_release(&tool.github_repo).await?;
        let target_version = normalize_version(&release.tag_name).to_string();

        if is_update {
            if let Some(ref prev) = previous_version {
                if !is_newer_version(prev, &target_version) {
                    return Ok(OperationResult {
                        tool_id: tool.id.clone(),
                        success: true,
                        message: format!("{} já está na versão mais recente ({prev}).", tool.display_name),
                        previous_version: Some(prev.clone()),
                        new_version: Some(prev.clone()),
                    });
                }
            }
        }

        let asset = select_windows_asset(&release.assets, &tool.id).ok_or_else(|| {
            AppError::Provider(format!(
                "Nenhum asset Windows x64 (.zip/.exe) compatível encontrado na release {} de '{}'.",
                release.tag_name, tool.github_repo
            ))
        })?;

        let bytes = self.download_bytes(&asset.browser_download_url).await?;
        let actual_sha256 = compute_sha256_hex(&bytes);

        let expected_sha256 = self.resolve_expected_sha256(&release, asset).await;
        if let Some(ref expected) = expected_sha256 {
            if actual_sha256 != *expected {
                return Err(AppError::Provider(format!(
                    "Falha na verificação SHA-256 de '{}': esperado {expected}, recebido {actual_sha256}. Download abortado por segurança.",
                    asset.name
                )));
            }
        }

        let bin_dir = self.bin_dir()?;
        let pkg_dir = self.packages_dir()?.join(&tool.id);
        fs::create_dir_all(&bin_dir)?;
        if pkg_dir.exists() {
            let _ = fs::remove_dir_all(&pkg_dir);
        }
        fs::create_dir_all(&pkg_dir)?;

        let binary_filename = ensure_exe_extension(&tool.binary_name);
        let lower_name = asset.name.to_ascii_lowercase();
        let target_bin_path = bin_dir.join(&binary_filename);

        if lower_name.ends_with(".zip") {
            let extracted_bin = extract_zip_safely(&bytes, &pkg_dir, &binary_filename)?;
            fs::copy(&extracted_bin, &target_bin_path)?;
        } else if lower_name.ends_with(".exe") {
            let staged = pkg_dir.join(&binary_filename);
            fs::write(&staged, &bytes)?;
            fs::copy(&staged, &target_bin_path)?;
        } else {
            return Err(AppError::Provider(format!(
                "Formato de asset não suportado: '{}'.",
                asset.name
            )));
        }

        manifest.packages.insert(
            tool.id.clone(),
            InstalledRecord {
                tool_id: tool.id.clone(),
                repo: tool.github_repo.clone(),
                version: target_version.clone(),
                asset_name: asset.name.clone(),
                sha256: actual_sha256.clone(),
                binary_filename,
                installed_at: Utc::now().to_rfc3339(),
            },
        );
        self.save_manifest(&manifest)?;

        let verify_note = if expected_sha256.is_some() {
            "SHA-256 verificado".to_string()
        } else {
            format!("SHA-256: {}… (sem checksum oficial)", &actual_sha256[..12])
        };

        Ok(OperationResult {
            tool_id: tool.id.clone(),
            success: true,
            message: format!(
                "{} {} instalado via GitHub Releases ({verify_note}).",
                tool.display_name, target_version
            ),
            previous_version,
            new_version: Some(target_version),
        })
    }
}

#[async_trait]
impl ToolProvider for GitHubReleaseProvider {
    fn id(&self) -> &str {
        GITHUB_PROVIDER_ID
    }

    fn display_name(&self) -> &str {
        "GitHub Releases"
    }

    fn description(&self) -> &str {
        "Motor próprio do Vellum: download paralelo direto das Releases do GitHub com validação SHA-256 em ~/.config/vellum/managed/bin (sem depender do Scoop)."
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            can_install: true,
            can_update: true,
            can_uninstall: true,
            supports_parallel_download: true,
            supports_sha256_verify: true,
        }
    }

    async fn is_available(&self) -> bool {
        true
    }

    async fn list_statuses(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        let manifest = self.load_manifest()?;
        Ok(tools
            .iter()
            .map(|tool| {
                let record = manifest.packages.get(&tool.id);
                ToolStatus {
                    id: tool.id.clone(),
                    installed: record.is_some(),
                    installed_version: record.map(|r| r.version.clone()),
                    available_version: None,
                    update_available: false,
                    source: Some(tool.github_repo.clone()),
                    provider_id: GITHUB_PROVIDER_ID.to_string(),
                }
            })
            .collect())
    }

    async fn check_updates(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        let manifest = self.load_manifest()?;
        let mut handles = Vec::with_capacity(tools.len());
        for tool in tools {
            let tool = tool.clone();
            let installed_ver = manifest.packages.get(&tool.id).map(|r| r.version.clone());
            let provider = self.clone();
            handles.push(tokio::spawn(async move {
                let latest = provider
                    .fetch_latest_release(&tool.github_repo)
                    .await
                    .ok()
                    .map(|r| normalize_version(&r.tag_name).to_string());
                let update_available = match (&installed_ver, &latest) {
                    (Some(inst), Some(avail)) => is_newer_version(inst, avail),
                    _ => false,
                };
                ToolStatus {
                    id: tool.id,
                    installed: installed_ver.is_some(),
                    installed_version: installed_ver,
                    available_version: latest,
                    update_available,
                    source: Some(tool.github_repo),
                    provider_id: GITHUB_PROVIDER_ID.to_string(),
                }
            }));
        }

        let mut statuses = Vec::with_capacity(handles.len());
        for h in handles {
            let st = h
                .await
                .map_err(|e| AppError::Provider(format!("Falha ao verificar atualização: {e}")))?;
            statuses.push(st);
        }
        Ok(statuses)
    }

    async fn install(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        self.install_or_update_inner(tool, false).await
    }

    async fn update(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        self.install_or_update_inner(tool, true).await
    }

    async fn update_all(&self, tools: &[ToolSpec]) -> AppResult<Vec<OperationResult>> {
        let statuses = self.check_updates(tools).await?;
        let mut results = Vec::new();
        for tool in tools {
            if is_external_ignored(&tool.id) {
                continue;
            }
            let needs_update = statuses
                .iter()
                .find(|s| s.id == tool.id)
                .is_some_and(|s| s.installed && s.update_available);
            if !needs_update {
                continue;
            }
            match self.install_or_update_inner(tool, true).await {
                Ok(res) => results.push(res),
                Err(err) => results.push(OperationResult {
                    tool_id: tool.id.clone(),
                    success: false,
                    message: err.to_string(),
                    previous_version: None,
                    new_version: None,
                }),
            }
        }
        Ok(results)
    }

    async fn uninstall(&self, tool: &ToolSpec) -> AppResult<OperationResult> {
        ensure_managed_tool(tool)?;
        let _guard = self.op_lock.lock().await;

        let mut manifest = self.load_manifest()?;
        let Some(record) = manifest.packages.remove(&tool.id) else {
            return Ok(OperationResult {
                tool_id: tool.id.clone(),
                success: true,
                message: format!("{} não estava instalado pelo GitHub Releases.", tool.display_name),
                previous_version: None,
                new_version: None,
            });
        };

        let bin_path = self.bin_dir()?.join(&record.binary_filename);
        if bin_path.exists() {
            let _ = fs::remove_file(&bin_path);
        }
        let pkg_dir = self.packages_dir()?.join(&tool.id);
        if pkg_dir.exists() {
            let _ = fs::remove_dir_all(&pkg_dir);
        }
        self.save_manifest(&manifest)?;

        Ok(OperationResult {
            tool_id: tool.id.clone(),
            success: true,
            message: format!("{} {} removido.", tool.display_name, record.version),
            previous_version: Some(record.version),
            new_version: None,
        })
    }

    async fn export_manifest(&self, tools: &[ToolSpec]) -> AppResult<Vec<String>> {
        let manifest = self.load_manifest()?;
        Ok(tools
            .iter()
            .filter_map(|t| {
                manifest
                    .packages
                    .get(&t.id)
                    .map(|r| format!("{}@{} ({})", r.repo, r.version, GITHUB_PROVIDER_ID))
            })
            .collect())
    }
}

async fn download_parallel(
    client: &Client,
    url: &str,
    headers: &reqwest::header::HeaderMap,
    total_len: u64,
    chunks: usize,
) -> AppResult<Vec<u8>> {
    let chunk_size = total_len.div_ceil(chunks as u64);
    let mut tasks = Vec::with_capacity(chunks);

    for idx in 0..chunks {
        let start = idx as u64 * chunk_size;
        if start >= total_len {
            break;
        }
        let end = ((start + chunk_size).min(total_len)) - 1;
        let client = client.clone();
        let url = url.to_string();
        let mut req_headers = headers.clone();
        req_headers.insert(
            RANGE,
            reqwest::header::HeaderValue::from_str(&format!("bytes={start}-{end}"))
                .map_err(|e| AppError::Provider(format!("Header Range inválido: {e}")))?,
        );
        tasks.push(tokio::spawn(async move {
            let resp = client
                .get(&url)
                .headers(req_headers)
                .send()
                .await
                .map_err(|e| AppError::Provider(format!("Falha em chunk paralelo: {e}")))?;
            if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                return Err(AppError::Provider(format!(
                    "Servidor não respondeu 206 Partial Content (HTTP {}).",
                    resp.status()
                )));
            }
            resp.bytes()
                .await
                .map(|b| b.to_vec())
                .map_err(|e| AppError::Provider(format!("Erro ao ler chunk: {e}")))
        }));
    }

    let parts = try_join_all(tasks)
        .await
        .map_err(|e| AppError::Provider(format!("Task de download falhou: {e}")))?;

    let mut assembled = Vec::with_capacity(total_len as usize);
    for part in parts {
        assembled.extend_from_slice(&part?);
    }
    if assembled.len() as u64 != total_len {
        return Err(AppError::Provider(format!(
            "Tamanho do download paralelo diverge ({} != {total_len}).",
            assembled.len()
        )));
    }
    Ok(assembled)
}

fn ensure_managed_tool(tool: &ToolSpec) -> AppResult<()> {
    if is_external_ignored(&tool.id) {
        return Err(AppError::Validation(format!(
            "A ferramenta '{}' é externa e não é gerenciada pelo Vellum.",
            tool.id
        )));
    }
    validate_github_repo(&tool.github_repo)
}

fn validate_github_repo(repo: &str) -> AppResult<()> {
    let mut parts = repo.split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return Err(AppError::Validation(format!(
            "Repositório GitHub inválido: '{repo}' (esperado 'owner/repo')."
        )));
    }
    let valid_part = |p: &str| {
        !p.starts_with('-')
            && !p.contains("..")
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !valid_part(owner) || !valid_part(name) {
        return Err(AppError::Validation(format!(
            "Repositório GitHub contém caracteres inválidos: '{repo}'."
        )));
    }
    Ok(())
}

fn ensure_exe_extension(binary_name: &str) -> String {
    let trimmed = binary_name.trim();
    if trimmed.to_ascii_lowercase().ends_with(".exe") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.exe")
    }
}

fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_checksum_from_text(text: &str, asset_name: &str) -> Option<String> {
    let target_lower = asset_name.to_ascii_lowercase();
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    // Exact filename match first (`<hash>  <filename>` or `<hash> *<filename>`).
    for line in &lines {
        let mut tokens = line.split_whitespace();
        let Some(first) = tokens.next() else {
            continue;
        };
        if !is_valid_sha256_hex(first) {
            continue;
        }
        if let Some(rest) = tokens.next() {
            let clean = rest.trim_start_matches('*').to_ascii_lowercase();
            let base = clean.rsplit(['/', '\\']).next().unwrap_or(&clean);
            if clean == target_lower || base == target_lower {
                return Some(first.to_ascii_lowercase());
            }
        }
    }

    // Single-file `.sha256` containing just the bare 64-hex hash.
    if lines.len() == 1 {
        let token = lines[0].split_whitespace().next().unwrap_or("");
        if is_valid_sha256_hex(token) {
            return Some(token.to_ascii_lowercase());
        }
    }

    None
}

fn select_windows_asset<'a>(assets: &'a [GitHubAsset], _tool_id: &str) -> Option<&'a GitHubAsset> {
    let mut best: Option<(i32, &'a GitHubAsset)> = None;

    for asset in assets {
        let name = asset.name.to_ascii_lowercase();
        if !(name.ends_with(".zip") || name.ends_with(".exe")) {
            continue;
        }
        // Reject non-Windows, non-x64, and installer/signature assets.
        let bad = [
            "linux", "darwin", "macos", "apple", "freebsd", "openbsd", "android", "arm64",
            "aarch64", "armv7", "i686", "i386", "x86.", "32bit", "win32", "ia32", "msi",
            "setup", "installer", "symbols", "debug", ".sha256", ".asc", ".sig",
        ];
        if bad.iter().any(|b| name.contains(b)) {
            continue;
        }
        let is_win = name.contains("windows")
            || name.contains("win64")
            || name.contains("win-x64")
            || name.contains("win_x64")
            || name.contains("msvc")
            || name.contains("pc-win")
            || name.ends_with(".exe");
        if !is_win {
            continue;
        }
        let is_x64 = name.contains("x86_64")
            || name.contains("amd64")
            || name.contains("x64")
            || name.contains("win64");
        if !is_x64 && !name.ends_with(".exe") {
            continue;
        }

        let mut score = 0i32;
        if name.contains("pc-windows-msvc") {
            score += 40;
        } else if name.contains("windows") {
            score += 20;
        }
        if name.contains("x86_64") {
            score += 20;
        } else if name.contains("amd64") || name.contains("x64") || name.contains("win64") {
            score += 15;
        }
        if name.ends_with(".zip") {
            score += 5;
        }
        if name.contains("gnu") {
            score -= 5;
        }
        if name.contains("portable") {
            score += 3;
        }

        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, asset));
        }
    }

    best.map(|(_, a)| a)
}

/// Extracts a ZIP archive safely into `dest_dir` (blocking Zip Slip traversal) and returns
/// the path to `target_binary`.
fn extract_zip_safely(zip_bytes: &[u8], dest_dir: &Path, target_binary: &str) -> AppResult<PathBuf> {
    let reader = Cursor::new(zip_bytes);
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| AppError::Provider(format!("Arquivo ZIP inválido: {e}")))?;
    let target_lower = target_binary.to_ascii_lowercase();
    let mut found_binary: Option<PathBuf> = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::Provider(format!("Erro ao ler entrada ZIP: {e}")))?;
        let Some(safe_rel) = entry.enclosed_name() else {
            return Err(AppError::Validation(format!(
                "Arquivo ZIP contém caminho inseguro (Zip Slip): '{}'.",
                entry.name()
            )));
        };
        if safe_rel.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(AppError::Validation(format!(
                "Caminho proibido dentro do ZIP: '{}'.",
                entry.name()
            )));
        }

        let out_path = dest_dir.join(&safe_rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut out_file = File::create(&out_path)?;
        let mut buf = [0u8; 16 * 1024];
        loop {
            let n = entry
                .read(&mut buf)
                .map_err(|e| AppError::Provider(format!("Erro ao extrair '{}': {e}", entry.name())))?;
            if n == 0 {
                break;
            }
            out_file.write_all(&buf[..n])?;
        }

        let file_name_lower = out_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_ascii_lowercase);
        if file_name_lower.as_deref() == Some(target_lower.as_str()) {
            found_binary = Some(out_path);
        }
    }

    found_binary.ok_or_else(|| {
        AppError::Provider(format!(
            "Executável '{target_binary}' não encontrado dentro do pacote ZIP."
        ))
    })
}

fn normalize_version(raw: &str) -> &str {
    let trimmed = raw.trim();
    match trimmed.as_bytes() {
        [b'v' | b'V', next, ..] if next.is_ascii_digit() => &trimmed[1..],
        _ => trimmed,
    }
}

fn is_newer_version(installed: &str, available: &str) -> bool {
    let inst = normalize_version(installed);
    let avail = normalize_version(available);
    if inst == avail {
        return false;
    }
    fn parse_core(v: &str) -> Option<(Vec<u64>, Option<&str>)> {
        let no_build = v.split('+').next().unwrap_or(v);
        let (core, pre) = match no_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p)),
            Some((c, _)) => (c, None),
            None => (no_build, None),
        };
        let nums: Option<Vec<u64>> = core.split('.').map(|p| p.parse::<u64>().ok()).collect();
        Some((nums?, pre))
    }
    let (Some((ic, ip)), Some((ac, ap))) = (parse_core(inst), parse_core(avail)) else {
        return false;
    };
    let max_len = ic.len().max(ac.len());
    for idx in 0..max_len {
        let iv = *ic.get(idx).unwrap_or(&0);
        let av = *ac.get(idx).unwrap_or(&0);
        if av != iv {
            return av > iv;
        }
    }
    match (ip, ap) {
        (Some(_), None) => true,
        (None, Some(_)) | (None, None) => false,
        (Some(i_pre), Some(a_pre)) => i_pre < a_pre,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "vellum_gh_provider_{label}_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    fn make_asset(name: &str) -> GitHubAsset {
        GitHubAsset {
            name: name.to_string(),
            browser_download_url: format!("https://example.invalid/{name}"),
            size: 100,
            digest: None,
        }
    }

    #[test]
    fn selects_best_windows_x64_msvc_asset() {
        let assets = vec![
            make_asset("bat-v0.27.0-x86_64-unknown-linux-gnu.tar.gz"),
            make_asset("bat-v0.27.0-aarch64-pc-windows-msvc.zip"),
            make_asset("bat-v0.27.0-x86_64-pc-windows-gnu.zip"),
            make_asset("bat-v0.27.0-x86_64-pc-windows-msvc.zip"),
            make_asset("bat-v0.27.0-x86_64-pc-windows-msvc.zip.sha256"),
        ];
        let picked = select_windows_asset(&assets, "bat").unwrap();
        assert_eq!(picked.name, "bat-v0.27.0-x86_64-pc-windows-msvc.zip");
    }

    #[test]
    fn selects_windows_amd64_and_raw_exe() {
        let assets = vec![
            make_asset("lazygit_0.69.0_Linux_x86_64.tar.gz"),
            make_asset("lazygit_0.69.0_Windows_arm64.zip"),
            make_asset("lazygit_0.69.0_Windows_x86_64.zip"),
        ];
        assert_eq!(
            select_windows_asset(&assets, "lazygit").unwrap().name,
            "lazygit_0.69.0_Windows_x86_64.zip"
        );

        let jq_assets = vec![
            make_asset("jq-linux-amd64"),
            make_asset("jq-windows-amd64.exe"),
        ];
        assert_eq!(
            select_windows_asset(&jq_assets, "jq").unwrap().name,
            "jq-windows-amd64.exe"
        );
    }

    #[test]
    fn parses_sha256_checksums_correctly() {
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let multi = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.zip\n\
             {hash} *bat-windows.zip\n"
        );
        assert_eq!(
            parse_checksum_from_text(&multi, "bat-windows.zip").as_deref(),
            Some(hash)
        );
        assert_eq!(
            parse_checksum_from_text(hash, "any.zip").as_deref(),
            Some(hash)
        );
        assert_eq!(compute_sha256_hex(b""), hash);
    }

    #[test]
    fn extracts_zip_safely_and_blocks_zip_slip() {
        let dir = temp_dir("zip-safe");
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(Cursor::new(&mut buf));
            w.start_file("nested/rg.exe", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"fake-bin").unwrap();
            w.finish().unwrap();
        }
        let bin = extract_zip_safely(&buf, &dir, "rg.exe").unwrap();
        assert_eq!(fs::read(&bin).unwrap(), b"fake-bin");

        let mut bad_buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(Cursor::new(&mut bad_buf));
            w.start_file("../evil.exe", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"bad").unwrap();
            w.finish().unwrap();
        }
        assert!(extract_zip_safely(&bad_buf, &dir, "evil.exe").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn declares_real_capabilities_and_manages_local_manifest() {
        let dir = temp_dir("manifest");
        let provider = GitHubReleaseProvider::with_root(dir.clone());
        assert!(provider.is_available().await);
        let caps = provider.capabilities();
        assert!(caps.can_install && caps.can_update && caps.can_uninstall);
        assert!(caps.supports_parallel_download && caps.supports_sha256_verify);

        let tool = ToolSpec {
            id: "bat".to_string(),
            display_name: "bat".to_string(),
            description: "cat with wings".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "bat".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "sharkdp/bat".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://github.com/sharkdp/bat".to_string(),
        };

        let statuses = provider
            .list_statuses(std::slice::from_ref(&tool))
            .await
            .unwrap();
        assert_eq!(statuses.len(), 1);
        assert!(!statuses[0].installed);

        let ext = ToolSpec {
            id: "oh-my-posh".to_string(),
            github_repo: "JanDeDobbeleer/oh-my-posh".to_string(),
            ..tool.clone()
        };
        assert!(provider.install(&ext).await.is_err());
        assert!(provider.uninstall(&ext).await.is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_github_repo_and_version_comparison() {
        assert!(validate_github_repo("sharkdp/bat").is_ok());
        assert!(validate_github_repo("bad").is_err());
        assert!(validate_github_repo("../evil/repo").is_err());
        assert!(is_newer_version("v0.27.0", "0.28.0"));
        assert!(is_newer_version("1.0.0-alpha", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
        assert!(!is_newer_version("0.27.0", "v0.27.0"));
    }
}
