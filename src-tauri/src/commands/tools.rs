use std::sync::Arc;

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::model::catalog::{default_catalog, external_tools_info, find_tool, is_external_ignored, ExternalToolInfo, ToolSpec};
use crate::providers::{OperationResult, ProviderInfo, ToolProvider, ToolStatus};
use crate::services::config_store;
use crate::AppState;

async fn resolve_provider(state: &State<'_, AppState>, provider_id: Option<String>) -> AppResult<Arc<dyn ToolProvider>> {
    let target_id = match provider_id {
        Some(id) if !id.trim().is_empty() => id,
        _ => {
            let _guard = state.config_lock.lock().await;
            config_store::load_config()?.active_provider
        }
    };
    state
        .registry
        .get(&target_id)
        .ok_or_else(|| AppError::Provider(format!("Provider não encontrado: {target_id}")))
}

async fn find_catalog_tool(state: &State<'_, AppState>, tool_id: &str) -> AppResult<ToolSpec> {
    let custom_ignored = {
        let _guard = state.config_lock.lock().await;
        config_store::load_config()
            .map(|c| {
                c.tools
                    .ignored_external
                    .iter()
                    .any(|i| i.eq_ignore_ascii_case(tool_id))
            })
            .unwrap_or(false)
    };
    if is_external_ignored(tool_id) || custom_ignored {
        return Err(AppError::Validation(format!(
            "A ferramenta externa '{tool_id}' é somente leitura e não é gerenciada pelo Vellum."
        )));
    }
    find_tool(tool_id)
        .ok_or_else(|| AppError::NotFound(format!("Ferramenta não encontrada no catálogo: {tool_id}")))
}

#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> AppResult<Vec<ProviderInfo>> {
    Ok(state.registry.list_info().await)
}

#[tauri::command]
pub fn get_catalog() -> Vec<ToolSpec> {
    default_catalog()
}

#[tauri::command]
pub fn get_external_tools() -> Vec<ExternalToolInfo> {
    external_tools_info()
}

#[tauri::command]
pub async fn list_tool_statuses(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> AppResult<Vec<ToolStatus>> {
    let provider = resolve_provider(&state, provider_id).await?;
    provider.list_statuses(&default_catalog()).await
}

#[tauri::command]
pub async fn check_tool_updates(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> AppResult<Vec<ToolStatus>> {
    let provider = resolve_provider(&state, provider_id).await?;
    provider.check_updates(&default_catalog()).await
}

#[tauri::command]
pub async fn install_tool(
    state: State<'_, AppState>,
    tool_id: String,
    provider_id: Option<String>,
) -> AppResult<OperationResult> {
    let spec = find_catalog_tool(&state, &tool_id).await?;
    let provider = resolve_provider(&state, provider_id).await?;
    let res = provider.install(&spec).await?;
    if res.success {
        let _guard = state.config_lock.lock().await;
        let mut cfg = config_store::load_config()?;
        if !cfg.tools.managed.iter().any(|t| t == &tool_id) {
            cfg.tools.managed.push(tool_id);
            config_store::save_config(&cfg)?;
        }
    }
    Ok(res)
}

#[tauri::command]
pub async fn update_tool(
    state: State<'_, AppState>,
    tool_id: String,
    provider_id: Option<String>,
) -> AppResult<OperationResult> {
    let spec = find_catalog_tool(&state, &tool_id).await?;
    let provider = resolve_provider(&state, provider_id).await?;
    provider.update(&spec).await
}

#[tauri::command]
pub async fn update_all_tools(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> AppResult<Vec<OperationResult>> {
    let provider = resolve_provider(&state, provider_id).await?;
    let managed_specs: Vec<ToolSpec> = {
        let _guard = state.config_lock.lock().await;
        let cfg = config_store::load_config()?;
        default_catalog()
            .into_iter()
            .filter(|t| {
                cfg.tools.managed.iter().any(|id| id == &t.id)
                    && !cfg
                        .tools
                        .ignored_external
                        .iter()
                        .any(|i| i.eq_ignore_ascii_case(&t.id))
            })
            .collect()
    };
    provider.update_all(&managed_specs).await
}

#[tauri::command]
pub async fn uninstall_tool(
    state: State<'_, AppState>,
    tool_id: String,
    provider_id: Option<String>,
) -> AppResult<OperationResult> {
    let spec = find_catalog_tool(&state, &tool_id).await?;
    let provider = resolve_provider(&state, provider_id).await?;
    let res = provider.uninstall(&spec).await?;
    if res.success {
        let _guard = state.config_lock.lock().await;
        let mut cfg = config_store::load_config()?;
        cfg.tools.managed.retain(|t| t != &tool_id);
        config_store::save_config(&cfg)?;
    }
    Ok(res)
}

#[tauri::command]
pub async fn export_tool_manifest(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> AppResult<Vec<String>> {
    let provider = resolve_provider(&state, provider_id).await?;
    provider.export_manifest(&default_catalog()).await
}
