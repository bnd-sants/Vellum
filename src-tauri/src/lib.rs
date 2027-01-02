pub mod commands;
pub mod error;
pub mod model;
pub mod providers;
pub mod services;

use tokio::sync::Mutex;

use crate::providers::ProviderRegistry;

/// Shared application state managed by Tauri across IPC commands.
pub struct AppState {
    pub registry: ProviderRegistry,
    pub config_lock: Mutex<()>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            registry: ProviderRegistry::default_registry(),
            config_lock: Mutex::new(()),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            // Tools
            commands::tools::list_providers,
            commands::tools::get_catalog,
            commands::tools::get_external_tools,
            commands::tools::list_tool_statuses,
            commands::tools::check_tool_updates,
            commands::tools::install_tool,
            commands::tools::update_tool,
            commands::tools::update_all_tools,
            commands::tools::uninstall_tool,
            commands::tools::export_tool_manifest,
            // Profile & config
            commands::profile::get_config,
            commands::profile::save_config,
            commands::profile::inspect_profile,
            commands::profile::preview_profile,
            commands::profile::diff_profile_apply,
            commands::profile::apply_all,
            commands::profile::import_existing_profile,
            commands::profile::clear_cache,
            // Themes
            commands::themes::list_themes,
            commands::themes::save_custom_theme,
            commands::themes::delete_custom_theme,
            commands::themes::apply_theme,
            // Backup / Export / Import
            commands::backup::export_config,
            commands::backup::export_config_to_file,
            commands::backup::import_config_from_content,
            commands::backup::import_config_from_file,
            commands::backup::restore_profile_backup,
            commands::backup::diff_backup,
            commands::backup::prune_backups,
            // Diagnostics
            commands::diagnostics::get_diagnostics,
            commands::diagnostics::get_backups_dir,
            commands::diagnostics::measure_boot_time,
            commands::diagnostics::get_ai_agent_guide,
            commands::diagnostics::get_cli_executable_path,
            commands::diagnostics::get_ast_cache_stats,
            commands::diagnostics::clear_ast_cache,
            commands::diagnostics::check_app_update,
            commands::diagnostics::get_config_health,
            commands::diagnostics::get_mcp_setup_status,
            commands::diagnostics::install_antigravity_mcp_setup,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar o aplicativo Vellum");
}
