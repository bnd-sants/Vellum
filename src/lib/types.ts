// Espelho 1:1 dos contratos Rust em src-tauri/src/

export interface MetaConfig {
  profile_path: string;
  generated_script_path: string;
  cache_dir: string;
  omp_config_path: string;
}

export interface ToolSelection {
  managed: string[];
  ignored_external: string[];
}

export interface ProfileAliases {
  ls_eza: boolean;
  ll: boolean;
  la: boolean;
  lt: boolean;
  cat_bat: boolean;
  lg_lazygit: boolean;
  cheats_ajuda: boolean;
}

export interface ProfileFunctions {
  y: boolean;
  mkcd: boolean;
  which: boolean;
  ports: boolean;
  reload: boolean;
  ajuda: boolean;
  update_profile_cache: boolean;
}

export interface ProfileConfig {
  enable_oh_my_posh: boolean;
  enable_cached_init: boolean;
  enable_bat_theme: boolean;
  enable_fzf_theme: boolean;
  enable_fzf_previews: boolean;
  enable_terminal_icons_lazy: boolean;
  enable_completion_predictor: boolean;
  enable_psreadline_options: boolean;
  enable_psfzf_lazy: boolean;
  enable_winget_completer: boolean;
  enable_zoxide: boolean;
  enable_gh_completion: boolean;
  aliases: ProfileAliases;
  functions: ProfileFunctions;
}

export interface OmpPalette {
  os: string;
  closer: string;
  pink: string;
  lavender: string;
  blue: string;
  peach: string;
}

export interface PsReadLineColors {
  inline_prediction: string;
  list_prediction: string;
  list_prediction_selected: string;
}

export interface UiTokens {
  bg: string;
  surface: string;
  surface_alt: string;
  border: string;
  fg: string;
  muted: string;
  accent: string;
  accent_2: string;
  danger: string;
  success: string;
  warning: string;
}

export interface ThemePreset {
  id: string;
  name: string;
  is_dark: boolean;
  bat_theme: string;
  delta_theme: string;
  omp_palette: OmpPalette;
  fzf_opts: string;
  psreadline_colors: PsReadLineColors;
  ui_tokens: UiTokens;
}

export interface ThemeConfig {
  active_theme_id: string;
  sync_bat: boolean;
  sync_delta: boolean;
  sync_fzf: boolean;
  sync_omp: boolean;
  sync_psreadline: boolean;
  sync_windows_terminal: boolean;
  custom_themes: ThemePreset[];
}

export interface CheatsheetItem {
  category: string;
  command: string;
  description: string;
}

export interface VellumConfig {
  schema_version: number;
  active_provider: string;
  meta: MetaConfig;
  tools: ToolSelection;
  profile: ProfileConfig;
  theme: ThemeConfig;
  cheatsheet: CheatsheetItem[];
}

export interface ToolSpec {
  id: string;
  display_name: string;
  description: string;
  category: string;
  binary_name: string;
  scoop_bucket: string;
  github_repo: string;
  managed_by_default: boolean;
  ai_recommended?: boolean;
  homepage: string;
}

export interface ExternalToolInfo {
  id: string;
  display_name: string;
  description: string;
  managed_by: string;
  reason: string;
  read_only: boolean;
}

export interface ToolStatus {
  id: string;
  installed: boolean;
  installed_version: string | null;
  available_version: string | null;
  update_available: boolean;
  source: string | null;
  provider_id: string;
}

export interface ProviderCapabilities {
  can_install: boolean;
  can_update: boolean;
  can_uninstall: boolean;
  supports_parallel_download: boolean;
  supports_sha256_verify: boolean;
}

export interface ProviderInfo {
  id: string;
  display_name: string;
  available: boolean;
  capabilities: ProviderCapabilities;
  description: string;
}

export interface OperationResult {
  tool_id: string;
  success: boolean;
  message: string;
  previous_version: string | null;
  new_version: string | null;
}

export interface ApplyReport {
  generated_path: string;
  profile_path: string;
  backup_path: string | null;
  cache_cleared_count: number;
  applied_theme: string;
  warnings: string[];
}

export interface BackupInfo {
  filename: string;
  path: string;
  size_bytes: number;
  modified_at: string;
}

export interface ProfileInspection {
  profile_path: string;
  profile_exists: boolean;
  generated_path: string;
  generated_exists: boolean;
  uses_managed_loader: boolean;
  has_legacy_content: boolean;
  size_bytes: number;
  line_count: number;
  backups: BackupInfo[];
}

export interface ImportSummary {
  source_path: string;
  uses_managed_loader: boolean;
  detected_profile: ProfileConfig;
  detected_cheatsheet: CheatsheetItem[];
  detected_bat_theme: string | null;
  detected_omp_config_path: string | null;
  detected_cache_dir: string | null;
  detected_features: string[];
  line_count: number;
  warnings: string[];
}

export interface DiffLine {
  kind: "same" | "add" | "remove";
  old_line: number | null;
  new_line: number | null;
  text: string;
}

export interface FileDiff {
  old_label: string;
  new_label: string;
  lines: DiffLine[];
  added: number;
  removed: number;
  unchanged: number;
  is_identical: boolean;
  truncated: boolean;
}

export interface BootTimingReport {
  no_profile_ms: number;
  with_profile_ms: number;
  profile_overhead_ms: number;
  status: "fast" | "moderate" | "slow";
}

export interface DiagnosticCheck {
  id: string;
  label: string;
  status: "ok" | "warning" | "error";
  detail: string;
}

export interface EnvironmentDiagnostics {
  checks: DiagnosticCheck[];
  orphaned_path_entries: string[];
  orphaned_user_entries: string[];
  orphaned_machine_entries: string[];
  scoop_shims_dir: string;
  scoop_shims_in_path: boolean;
  pwsh_version: string | null;
  installed_ps_modules: string[];
  backups_dir: string;
  ai_ready_binaries: string[];
  ai_missing_binaries: string[];
  utf8_output_ready: boolean;
  console_encoding?: string;
}

export interface AstCacheStats {
  cache_dir: string;
  workspace_files: number;
  total_bytes: number;
}

export interface AppUpdateReport {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  is_prerelease: boolean;
  release_url: string;
  release_name: string;
  published_at: string | null;
  notes_excerpt: string;
}

export interface ConfigHealthReport {
  path: string;
  schema_version: number;
  current_schema_version: number;
  migrated_from: number | null;
  unknown_keys: string[];
  detected_encoding: string;
}

export interface McpSetupStatus {
  cli_deployed: boolean;
  cli_path: string;
  mcp_configured: boolean;
  mcp_config_path: string;
  global_rule_installed: boolean;
  global_rule_path: string;
}

export type AppRoute =
  | "tools"
  | "profile"
  | "themes"
  | "cheatsheet"
  | "backup"
  | "diagnostics";
