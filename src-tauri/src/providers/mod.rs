pub mod github;
pub mod scoop;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::model::catalog::ToolSpec;

pub use github::GitHubReleaseProvider;
pub use scoop::ScoopProvider;

/// Runtime installation and update status of a managed CLI tool for a given provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolStatus {
    pub id: String,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub available_version: Option<String>,
    pub update_available: bool,
    pub source: Option<String>,
    pub provider_id: String,
}

/// Feature flags advertised by a `ToolProvider` implementation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub can_install: bool,
    pub can_update: bool,
    pub can_uninstall: bool,
    pub supports_parallel_download: bool,
    pub supports_sha256_verify: bool,
}

/// Outcome of an install, update, or uninstall operation on a single tool.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationResult {
    pub tool_id: String,
    pub success: bool,
    pub message: String,
    pub previous_version: Option<String>,
    pub new_version: Option<String>,
}

/// Serializable metadata describing a registered provider for the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderInfo {
    pub id: String,
    pub display_name: String,
    pub available: bool,
    pub capabilities: ProviderCapabilities,
    pub description: String,
}

/// Abstraction over package sources capable of inspecting and managing Vellum's CLI catalog.
#[async_trait]
pub trait ToolProvider: Send + Sync {
    /// Stable identifier used in config (`active_provider`) and IPC payloads.
    fn id(&self) -> &str;

    /// Human-readable provider name for UI display.
    fn display_name(&self) -> &str;

    /// Short description of how the provider installs and tracks tools.
    fn description(&self) -> &str;

    /// Static capability flags supported by this provider.
    fn capabilities(&self) -> ProviderCapabilities;

    /// Checks whether the underlying provider runtime/tooling is usable on this machine.
    async fn is_available(&self) -> bool;

    /// Fast inspection of installed status and locally known available versions.
    async fn list_statuses(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>>;

    /// Refreshes remote metadata/buckets and returns updated statuses.
    async fn check_updates(&self, tools: &[ToolSpec]) -> AppResult<Vec<ToolStatus>>;

    /// Installs a single catalog tool.
    async fn install(&self, tool: &ToolSpec) -> AppResult<OperationResult>;

    /// Updates a single catalog tool.
    async fn update(&self, tool: &ToolSpec) -> AppResult<OperationResult>;

    /// Updates all managed tools from `tools` that are installed and have updates available.
    async fn update_all(&self, tools: &[ToolSpec]) -> AppResult<Vec<OperationResult>>;

    /// Uninstalls a single catalog tool.
    async fn uninstall(&self, tool: &ToolSpec) -> AppResult<OperationResult>;

    /// Exports installed catalog tools in `<source>/<id>@<version>` format.
    async fn export_manifest(&self, tools: &[ToolSpec]) -> AppResult<Vec<String>>;
}

/// Registry holding available `ToolProvider` implementations in deterministic order.
pub struct ProviderRegistry {
    providers: Vec<Arc<dyn ToolProvider>>,
}

impl ProviderRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    /// Creates the default Vellum registry containing `scoop` (v1) and `github` (v2 stub).
    pub fn default_registry() -> Self {
        let mut registry = Self::new();
        registry.register(Arc::new(ScoopProvider::new()));
        registry.register(Arc::new(GitHubReleaseProvider::new()));
        registry
    }

    /// Registers a provider, replacing an existing entry with the same `id` if present.
    pub fn register(&mut self, provider: Arc<dyn ToolProvider>) {
        if let Some(existing) = self
            .providers
            .iter_mut()
            .find(|p| p.id() == provider.id())
        {
            *existing = provider;
        } else {
            self.providers.push(provider);
        }
    }

    /// Looks up a provider by its stable identifier.
    pub fn get(&self, id: &str) -> Option<Arc<dyn ToolProvider>> {
        self.providers.iter().find(|p| p.id() == id).cloned()
    }

    /// Returns metadata and live availability for every registered provider.
    pub async fn list_info(&self) -> Vec<ProviderInfo> {
        let mut infos = Vec::with_capacity(self.providers.len());
        for provider in &self.providers {
            infos.push(ProviderInfo {
                id: provider.id().to_string(),
                display_name: provider.display_name().to_string(),
                available: provider.is_available().await,
                capabilities: provider.capabilities(),
                description: provider.description().to_string(),
            });
        }
        infos
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::default_registry()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn default_registry_contains_scoop_and_github() {
        let registry = ProviderRegistry::default_registry();
        assert!(registry.get("scoop").is_some());
        assert!(registry.get("github").is_some());
        assert!(registry.get("nonexistent").is_none());

        let infos = registry.list_info().await;
        assert_eq!(infos.len(), 2);
        assert_eq!(infos[0].id, "scoop");
        assert_eq!(infos[1].id, "github");
        assert!(!infos[1].available);
    }

    #[test]
    fn register_replaces_existing_provider_id() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(GitHubReleaseProvider::new()));
        registry.register(Arc::new(GitHubReleaseProvider::new()));
        assert_eq!(registry.providers.len(), 1);
    }
}
