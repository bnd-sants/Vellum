use async_trait::async_trait;

use crate::error::{AppError, AppResult};
use crate::model::catalog::ToolSpec;
use crate::providers::{OperationResult, ProviderCapabilities, ToolProvider, ToolStatus};

pub const GITHUB_PROVIDER_ID: &str = "github";

const NOT_ENABLED_MSG: &str =
    "GitHubReleaseProvider não ativado na v1. Utilize o provider 'scoop' por enquanto.";

/// Stub `ToolProvider` reserved for Vellum v2.
///
/// Planned contract for v2:
/// - Resolve latest release metadata from the GitHub Releases API using `ToolSpec.github_repo`.
/// - Download release archives in parallel using HTTP range requests where supported.
/// - Verify SHA-256 checksums published in release assets / `checksums.txt` before extraction.
/// - Extract binaries into a Vellum-managed directory (e.g. `~/.config/vellum/bin`) and expose
///   them on user `PATH` without polluting Windows Control Panel or interfering with Scoop/WinGet.
/// - Maintain an isolated local manifest/lockfile tracking installed tags, asset URLs, and hashes.
#[derive(Debug, Clone, Default)]
pub struct GitHubReleaseProvider;

impl GitHubReleaseProvider {
    pub fn new() -> Self {
        Self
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
        "Planejado para v2: download paralelo via GitHub Releases API, verificação SHA-256 e diretório gerenciado isolado sem poluir o Painel de Controle."
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            can_install: false,
            can_update: false,
            can_uninstall: false,
            supports_parallel_download: true,
            supports_sha256_verify: true,
        }
    }

    async fn is_available(&self) -> bool {
        false
    }

    async fn list_statuses(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        Ok(tools
            .iter()
            .map(|tool| ToolStatus {
                id: tool.id.clone(),
                installed: false,
                installed_version: None,
                available_version: None,
                update_available: false,
                source: (!tool.github_repo.is_empty()).then(|| tool.github_repo.clone()),
                provider_id: GITHUB_PROVIDER_ID.to_string(),
            })
            .collect())
    }

    async fn check_updates(&self, _tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>> {
        Err(AppError::Provider(NOT_ENABLED_MSG.to_string()))
    }

    async fn install(&self, _tool: &ToolSpec) -> AppResult<OperationResult> {
        Err(AppError::Provider(NOT_ENABLED_MSG.to_string()))
    }

    async fn update(&self, _tool: &ToolSpec) -> AppResult<OperationResult> {
        Err(AppError::Provider(NOT_ENABLED_MSG.to_string()))
    }

    async fn update_all(&self, _tools: &[ToolSpec]) -> AppResult<Vec<OperationResult>> {
        Err(AppError::Provider(NOT_ENABLED_MSG.to_string()))
    }

    async fn uninstall(&self, _tool: &ToolSpec) -> AppResult<OperationResult> {
        Err(AppError::Provider(NOT_ENABLED_MSG.to_string()))
    }

    async fn export_manifest(&self, _tools: &[ToolSpec]) -> AppResult<Vec<String>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::catalog::default_catalog;

    #[tokio::test]
    async fn stub_declares_v2_capabilities_and_blocks_mutations() {
        let provider = GitHubReleaseProvider::new();
        assert_eq!(provider.id(), "github");
        assert!(!provider.is_available().await);

        let caps = provider.capabilities();
        assert!(!caps.can_install);
        assert!(!caps.can_update);
        assert!(!caps.can_uninstall);
        assert!(caps.supports_parallel_download);
        assert!(caps.supports_sha256_verify);

        let catalog = default_catalog();
        let statuses = provider.list_statuses(&catalog).await.expect("stub status");
        assert_eq!(statuses.len(), catalog.len());
        assert!(statuses.iter().all(|s| !s.installed && s.provider_id == "github"));

        let first = &catalog[0];
        assert!(matches!(
            provider.check_updates(&catalog).await,
            Err(AppError::Provider(_))
        ));
        assert!(matches!(
            provider.install(first).await,
            Err(AppError::Provider(_))
        ));
        assert!(matches!(
            provider.update(first).await,
            Err(AppError::Provider(_))
        ));
        assert!(matches!(
            provider.update_all(&catalog).await,
            Err(AppError::Provider(_))
        ));
        assert!(matches!(
            provider.uninstall(first).await,
            Err(AppError::Provider(_))
        ));
        assert!(provider.export_manifest(&catalog).await.expect("manifest").is_empty());
    }
}
