import { invoke } from "@tauri-apps/api/core";
import type {
  ApplyReport,
  AppUpdateReport,
  AstCacheStats,
  BootTimingReport,
  ConfigHealthReport,
  EnvironmentDiagnostics,
  ExternalToolInfo,
  FileDiff,
  ImportSummary,
  McpSetupStatus,
  OperationResult,
  ProfileInspection,
  ProviderInfo,
  ThemePreset,
  ToolSpec,
  ToolStatus,
  VellumConfig,
} from "./types";

export class VellumError extends Error {
  public readonly code: string | null;

  constructor(message: string, code: string | null = null) {
    super(message);
    this.name = "VellumError";
    this.code = code;
  }
}

export function getErrorCode(err: unknown): string | null {
  if (err instanceof VellumError) return err.code;
  if (err && typeof err === "object" && "code" in err) {
    const code = (err as { code?: unknown }).code;
    return typeof code === "string" ? code : null;
  }
  return null;
}

export function formatError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  if (err && typeof err === "object" && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return "Ocorreu um erro inesperado ao comunicar com o backend.";
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw new VellumError(formatError(err), getErrorCode(err));
  }
}

export const tauriApi = {
  // Providers & Tools
  listProviders: () => call<ProviderInfo[]>("list_providers"),
  getCatalog: () => call<ToolSpec[]>("get_catalog"),
  getExternalTools: () => call<ExternalToolInfo[]>("get_external_tools"),
  listToolStatuses: (providerId?: string) =>
    call<ToolStatus[]>("list_tool_statuses", { providerId: providerId ?? null }),
  checkToolUpdates: (providerId?: string) =>
    call<ToolStatus[]>("check_tool_updates", { providerId: providerId ?? null }),
  installTool: (toolId: string, providerId?: string) =>
    call<OperationResult>("install_tool", {
      toolId,
      providerId: providerId ?? null,
    }),
  updateTool: (toolId: string, providerId?: string) =>
    call<OperationResult>("update_tool", {
      toolId,
      providerId: providerId ?? null,
    }),
  updateAllTools: (providerId?: string) =>
    call<OperationResult[]>("update_all_tools", {
      providerId: providerId ?? null,
    }),
  uninstallTool: (toolId: string, providerId?: string) =>
    call<OperationResult>("uninstall_tool", {
      toolId,
      providerId: providerId ?? null,
    }),
  exportToolManifest: (providerId?: string) =>
    call<string[]>("export_tool_manifest", { providerId: providerId ?? null }),

  // Config & Profile
  getConfig: () => call<VellumConfig>("get_config"),
  saveConfig: (config: VellumConfig) => call<VellumConfig>("save_config", { config }),
  inspectProfile: () => call<ProfileInspection>("inspect_profile"),
  previewProfile: (config: VellumConfig) =>
    call<string>("preview_profile", { config }),
  diffProfileApply: (config: VellumConfig) =>
    call<FileDiff>("diff_profile_apply", { config }),
  applyAll: (config: VellumConfig, migrateReplace: boolean) =>
    call<ApplyReport>("apply_all", { config, migrateReplace }),
  importExistingProfile: (path?: string) =>
    call<ImportSummary>("import_existing_profile", { path: path ?? null }),
  clearCache: () => call<number>("clear_cache"),

  // Themes
  listThemes: () => call<ThemePreset[]>("list_themes"),
  saveCustomTheme: (theme: ThemePreset) =>
    call<ThemePreset>("save_custom_theme", { theme }),
  deleteCustomTheme: (themeId: string) =>
    call<void>("delete_custom_theme", { themeId }),
  applyTheme: (themeId: string) =>
    call<ApplyReport>("apply_theme", { themeId }),

  // Backup / Import / Export
  exportConfig: (format: "toml" | "json") =>
    call<string>("export_config", { format }),
  exportConfigToFile: (path: string, format: "toml" | "json") =>
    call<string>("export_config_to_file", { path, format }),
  importConfigFromContent: (content: string, formatHint?: "toml" | "json" | null) =>
    call<VellumConfig>("import_config_from_content", {
      content,
      formatHint: formatHint ?? null,
    }),
  importConfigFromFile: (path: string) =>
    call<VellumConfig>("import_config_from_file", { path }),
  restoreProfileBackup: (backupPath: string) =>
    call<string>("restore_profile_backup", { backupPath }),
  diffBackup: (backupPath: string) =>
    call<FileDiff>("diff_backup", { backupPath }),
  pruneBackups: (keepPerPrefix?: number) =>
    call<number>("prune_backups", { keepPerPrefix: keepPerPrefix ?? null }),

  // Diagnostics
  getDiagnostics: () => call<EnvironmentDiagnostics>("get_diagnostics"),
  getBackupsDir: () => call<string>("get_backups_dir"),
  measureBootTime: () => call<BootTimingReport>("measure_boot_time"),
  getAiAgentGuide: () => call<string>("get_ai_agent_guide"),
  getCliExecutablePath: () => call<string>("get_cli_executable_path"),
  getAstCacheStats: () => call<AstCacheStats>("get_ast_cache_stats"),
  clearAstCache: () => call<number>("clear_ast_cache"),
  checkAppUpdate: (includePrereleases = true) =>
    call<AppUpdateReport>("check_app_update", { includePrereleases }),
  getConfigHealth: () => call<ConfigHealthReport>("get_config_health"),
  getMcpSetupStatus: () => call<McpSetupStatus>("get_mcp_setup_status"),
  installAntigravityMcpSetup: (installGlobalRule = true) =>
    call<McpSetupStatus>("install_antigravity_mcp_setup", { installGlobalRule }),
};
