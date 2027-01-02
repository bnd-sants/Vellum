import type { ToastMessage } from "../components/Toast";
import type {
  AppRoute,
  CheatsheetItem,
  ExternalToolInfo,
  ProfileConfig,
  ProfileInspection,
  ProviderInfo,
  ThemeConfig,
  ThemePreset,
  ToolSpec,
  ToolStatus,
  VellumConfig,
} from "../lib/types";

export const ONBOARDING_STORAGE_KEY = "vellum.onboarding.done.v1";

export interface VellumStoreState {
  route: AppRoute;
  bootLoading: boolean;
  bootError: string | null;

  savedConfig: VellumConfig | null;
  draftConfig: VellumConfig | null;

  providers: ProviderInfo[];
  selectedProviderId: string;
  catalog: ToolSpec[];
  externalTools: ExternalToolInfo[];
  themes: ThemePreset[];
  inspection: ProfileInspection | null;

  statuses: ToolStatus[];
  loadingStatuses: boolean;
  checkingUpdates: boolean;
  updatingAll: boolean;
  installingAiKit: boolean;
  busyToolId: string | null;

  isApplying: boolean;
  showLegacyModal: boolean;
  applyingThemeId: string | null;
  clearingCache: boolean;

  showPalette: boolean;
  previewTool: ToolSpec | null;
  showWelcome: boolean;
  dontShowWelcomeAgain: boolean;

  toasts: ToastMessage[];
}

export type VellumAction =
  | { type: "SET_ROUTE"; route: AppRoute }
  | { type: "BOOT_START" }
  | {
      type: "BOOT_SUCCESS";
      config: VellumConfig;
      providers: ProviderInfo[];
      catalog: ToolSpec[];
      externalTools: ExternalToolInfo[];
      themes: ThemePreset[];
      inspection: ProfileInspection;
      showWelcome: boolean;
    }
  | { type: "BOOT_ERROR"; error: string }
  | { type: "SET_INSPECTION"; inspection: ProfileInspection }
  | { type: "SET_THEMES"; themes: ThemePreset[] }
  | { type: "SELECT_PROVIDER"; providerId: string }
  | { type: "SET_LOADING_STATUSES"; value: boolean }
  | { type: "SET_STATUSES"; statuses: ToolStatus[] }
  | { type: "SET_CHECKING_UPDATES"; value: boolean }
  | { type: "SET_UPDATING_ALL"; value: boolean }
  | { type: "SET_INSTALLING_AI_KIT"; value: boolean }
  | { type: "SET_BUSY_TOOL"; toolId: string | null }
  | { type: "SET_APPLYING"; value: boolean }
  | { type: "SET_SHOW_LEGACY_MODAL"; value: boolean }
  | { type: "SET_APPLYING_THEME"; themeId: string | null }
  | { type: "SET_CLEARING_CACHE"; value: boolean }
  | { type: "SET_SHOW_PALETTE"; value: boolean }
  | { type: "TOGGLE_PALETTE" }
  | { type: "SET_PREVIEW_TOOL"; tool: ToolSpec | null }
  | { type: "SET_SHOW_WELCOME"; value: boolean }
  | { type: "SET_DONT_SHOW_WELCOME"; value: boolean }
  | { type: "COMMIT_DRAFT_TO_SAVED" }
  | { type: "DISCARD_DRAFT" }
  | { type: "SYNC_MANAGED_TOOLS"; tools: VellumConfig["tools"]; fallbackConfig: VellumConfig }
  | { type: "UPDATE_PROFILE"; updater: (profile: ProfileConfig) => ProfileConfig }
  | { type: "UPDATE_THEME_CONFIG"; updater: (theme: ThemeConfig) => ThemeConfig }
  | { type: "UPDATE_CHEATSHEET"; items: CheatsheetItem[] }
  | { type: "SET_DRAFT_CONFIG"; updater: (prev: VellumConfig) => VellumConfig }
  | { type: "THEME_APPLIED"; appliedTheme: ThemeConfig; fallbackConfig: VellumConfig; themeId: string }
  | { type: "CONFIG_IMPORTED"; config: VellumConfig; themes: ThemePreset[] }
  | { type: "PUSH_TOAST"; toast: ToastMessage }
  | { type: "DISMISS_TOAST"; id: number };

export function createInitialVellumState(): VellumStoreState {
  let dontShowWelcomeAgain = false;
  try {
    dontShowWelcomeAgain = window.localStorage.getItem(ONBOARDING_STORAGE_KEY) === "1";
  } catch {
    dontShowWelcomeAgain = false;
  }

  return {
    route: "tools",
    bootLoading: true,
    bootError: null,

    savedConfig: null,
    draftConfig: null,

    providers: [],
    selectedProviderId: "scoop",
    catalog: [],
    externalTools: [],
    themes: [],
    inspection: null,

    statuses: [],
    loadingStatuses: false,
    checkingUpdates: false,
    updatingAll: false,
    installingAiKit: false,
    busyToolId: null,

    isApplying: false,
    showLegacyModal: false,
    applyingThemeId: null,
    clearingCache: false,

    showPalette: false,
    previewTool: null,
    showWelcome: false,
    dontShowWelcomeAgain,

    toasts: [],
  };
}

export function vellumReducer(
  state: VellumStoreState,
  action: VellumAction,
): VellumStoreState {
  switch (action.type) {
    case "SET_ROUTE":
      return { ...state, route: action.route };
    case "BOOT_START":
      return { ...state, bootLoading: true, bootError: null };
    case "BOOT_SUCCESS":
      return {
        ...state,
        bootLoading: false,
        bootError: null,
        savedConfig: action.config,
        draftConfig: action.config,
        providers: action.providers,
        catalog: action.catalog,
        externalTools: action.externalTools,
        themes: action.themes,
        inspection: action.inspection,
        selectedProviderId: action.config.active_provider || "scoop",
        showWelcome: action.showWelcome,
      };
    case "BOOT_ERROR":
      return { ...state, bootLoading: false, bootError: action.error };
    case "SET_INSPECTION":
      return { ...state, inspection: action.inspection };
    case "SET_THEMES":
      return { ...state, themes: action.themes };
    case "SELECT_PROVIDER":
      return { ...state, selectedProviderId: action.providerId, statuses: [] };
    case "SET_LOADING_STATUSES":
      return { ...state, loadingStatuses: action.value };
    case "SET_STATUSES":
      return { ...state, statuses: action.statuses };
    case "SET_CHECKING_UPDATES":
      return { ...state, checkingUpdates: action.value };
    case "SET_UPDATING_ALL":
      return { ...state, updatingAll: action.value };
    case "SET_INSTALLING_AI_KIT":
      return { ...state, installingAiKit: action.value };
    case "SET_BUSY_TOOL":
      return { ...state, busyToolId: action.toolId };
    case "SET_APPLYING":
      return { ...state, isApplying: action.value };
    case "SET_SHOW_LEGACY_MODAL":
      return { ...state, showLegacyModal: action.value };
    case "SET_APPLYING_THEME":
      return { ...state, applyingThemeId: action.themeId };
    case "SET_CLEARING_CACHE":
      return { ...state, clearingCache: action.value };
    case "SET_SHOW_PALETTE":
      return { ...state, showPalette: action.value };
    case "TOGGLE_PALETTE":
      return { ...state, showPalette: !state.showPalette };
    case "SET_PREVIEW_TOOL":
      return { ...state, previewTool: action.tool };
    case "SET_SHOW_WELCOME":
      return { ...state, showWelcome: action.value };
    case "SET_DONT_SHOW_WELCOME":
      return { ...state, dontShowWelcomeAgain: action.value };
    case "COMMIT_DRAFT_TO_SAVED":
      return state.draftConfig ? { ...state, savedConfig: state.draftConfig } : state;
    case "DISCARD_DRAFT":
      return state.savedConfig ? { ...state, draftConfig: state.savedConfig } : state;
    case "SYNC_MANAGED_TOOLS":
      return {
        ...state,
        savedConfig: state.savedConfig
          ? { ...state.savedConfig, tools: action.tools }
          : action.fallbackConfig,
        draftConfig: state.draftConfig
          ? { ...state.draftConfig, tools: action.tools }
          : action.fallbackConfig,
      };
    case "UPDATE_PROFILE":
      return state.draftConfig
        ? {
            ...state,
            draftConfig: {
              ...state.draftConfig,
              profile: action.updater(state.draftConfig.profile),
            },
          }
        : state;
    case "UPDATE_THEME_CONFIG":
      return state.draftConfig
        ? {
            ...state,
            draftConfig: {
              ...state.draftConfig,
              theme: action.updater(state.draftConfig.theme),
            },
          }
        : state;
    case "UPDATE_CHEATSHEET":
      return state.draftConfig
        ? {
            ...state,
            draftConfig: { ...state.draftConfig, cheatsheet: action.items },
          }
        : state;
    case "SET_DRAFT_CONFIG":
      return state.draftConfig
        ? { ...state, draftConfig: action.updater(state.draftConfig) }
        : state;
    case "THEME_APPLIED":
      return {
        ...state,
        savedConfig: state.savedConfig
          ? { ...state.savedConfig, theme: action.appliedTheme }
          : action.fallbackConfig,
        draftConfig: state.draftConfig
          ? {
              ...state.draftConfig,
              theme: {
                ...state.draftConfig.theme,
                active_theme_id: action.themeId,
              },
            }
          : action.fallbackConfig,
      };
    case "CONFIG_IMPORTED":
      return {
        ...state,
        savedConfig: action.config,
        draftConfig: action.config,
        themes: action.themes,
      };
    case "PUSH_TOAST":
      return { ...state, toasts: [...state.toasts.slice(-4), action.toast] };
    case "DISMISS_TOAST":
      return { ...state, toasts: state.toasts.filter((t) => t.id !== action.id) };
    default:
      return state;
  }
}
