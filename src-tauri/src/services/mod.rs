pub mod app_update;
pub mod cli;
pub mod code_intel;
pub mod config_store;
pub mod dev_runner;
pub mod diagnostics;
pub mod diff_util;
pub mod fs_util;
pub mod mcp;
pub mod profile_gen;
pub mod profile_import;
pub mod theme_apply;
pub mod theme_store;

pub use config_store::{
    backups_dir, config_path, ensure_dirs, export_config_to_str, import_config_from_str,
    load_config, load_config_from_path, save_config, save_config_to_path, themes_dir,
    validate_config, vellum_dir,
};
pub use diagnostics::{run_diagnostics, DiagnosticCheck, EnvironmentDiagnostics};
pub use diff_util::{compute_line_diff, DiffLine, FileDiff};
pub use fs_util::atomic_write_utf8;
pub use theme_store::{
    all_themes, delete_custom_theme, list_custom_themes, save_custom_theme, validate_theme_id,
    VERIFIED_SYNTAX_THEMES,
};
pub use profile_gen::{
    apply_profile, backup_profile, build_loader_line, clear_profile_cache, ensure_loader_line,
    ensure_loader_line_with_mode, generate_profile_script, inspect_profile_state, preview_profile,
    ps_single_quote, ApplyReport, BackupInfo, ProfileInspection, MANAGED_MARKER,
};
pub use profile_import::{import_from_existing_profile, ImportSummary};
pub use theme_apply::{apply_delta_theme, apply_omp_palette, apply_theme_targets, resolve_active_theme};
