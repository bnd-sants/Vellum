import React, { useCallback, useEffect, useMemo, useReducer, useRef } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { AlertCircle, Loader2, RefreshCw } from "lucide-react";
import { CommandPalette } from "./components/CommandPalette";
import { Layout } from "./components/Layout";
import { ToastContainer, type ToastKind } from "./components/Toast";
import { ToolDemoModal } from "./components/ToolDemoModal";
import { WelcomeModal } from "./components/WelcomeModal";
import { formatError, tauriApi } from "./lib/tauri";
import { applyUiTokensToRoot, deepEqualJson } from "./lib/themeUtils";
import type {
  CheatsheetItem,
  ImportSummary,
  ProfileConfig,
  ThemeConfig,
  ThemePreset,
  VellumConfig,
} from "./lib/types";
import { BackupPage } from "./pages/BackupPage";
import { CheatsheetPage } from "./pages/CheatsheetPage";
import { DiagnosticsPage } from "./pages/DiagnosticsPage";
import { ProfilePage } from "./pages/ProfilePage";
import { ThemesPage } from "./pages/ThemesPage";
import { ToolsPage } from "./pages/ToolsPage";
import {
  createInitialVellumState,
  ONBOARDING_STORAGE_KEY,
  vellumReducer,
} from "./store/vellumStore";

const APP_VERSION = "0.9.5-beta.6";

export const App: React.FC = () => {
  const [state, dispatch] = useReducer(
    vellumReducer,
    undefined,
    createInitialVellumState,
  );
  const {
    route,
    bootLoading,
    bootError,
    savedConfig,
    draftConfig,
    providers,
    selectedProviderId,
    catalog,
    externalTools,
    themes,
    inspection,
    statuses,
    loadingStatuses,
    checkingUpdates,
    updatingAll,
    installingAiKit,
    busyToolId,
    isApplying,
    showLegacyModal,
    applyingThemeId,
    clearingCache,
    showPalette,
    previewTool,
    showWelcome,
    dontShowWelcomeAgain,
    toasts,
  } = state;

  const toastSeq = useRef(1);

  const pushToast = useCallback(
    (kind: ToastKind, title: string, description?: string) => {
      const id = toastSeq.current++;
      dispatch({ type: "PUSH_TOAST", toast: { id, kind, title, description } });
      window.setTimeout(() => {
        dispatch({ type: "DISMISS_TOAST", id });
      }, kind === "error" ? 6500 : 4200);
    },
    [],
  );

  const dismissToast = useCallback((id: number) => {
    dispatch({ type: "DISMISS_TOAST", id });
  }, []);

  const refreshInspection = useCallback(async () => {
    try {
      const info = await tauriApi.inspectProfile();
      dispatch({ type: "SET_INSPECTION", inspection: info });
    } catch (err) {
      pushToast(
        "warning",
        "Não foi possível inspecionar o perfil",
        formatError(err),
      );
    }
  }, [pushToast]);

  const loadStatuses = useCallback(
    async (providerId: string, silent = false) => {
      dispatch({ type: "SET_LOADING_STATUSES", value: true });
      try {
        const list = await tauriApi.listToolStatuses(providerId);
        dispatch({ type: "SET_STATUSES", statuses: list });
      } catch (err) {
        if (!silent) {
          pushToast(
            "error",
            "Falha ao consultar ferramentas",
            formatError(err),
          );
        }
      } finally {
        dispatch({ type: "SET_LOADING_STATUSES", value: false });
      }
    },
    [pushToast],
  );

  const bootstrap = useCallback(async () => {
    dispatch({ type: "BOOT_START" });
    try {
      const [cfg, provs, cat, ext, themeList, insp, cfgHealth] = await Promise.all([
        tauriApi.getConfig(),
        tauriApi.listProviders(),
        tauriApi.getCatalog(),
        tauriApi.getExternalTools(),
        tauriApi.listThemes(),
        tauriApi.inspectProfile(),
        tauriApi.getConfigHealth().catch(() => null),
      ]);

      let openWelcome = false;
      try {
        openWelcome = window.localStorage.getItem(ONBOARDING_STORAGE_KEY) !== "1";
      } catch {
        openWelcome = false;
      }

      dispatch({
        type: "BOOT_SUCCESS",
        config: cfg,
        providers: provs,
        catalog: cat,
        externalTools: ext,
        themes: themeList,
        inspection: insp,
        showWelcome: openWelcome,
      });

      const active =
        themeList.find((t) => t.id === cfg.theme.active_theme_id) ?? themeList[0];
      if (active) applyUiTokensToRoot(active);

      if (cfgHealth && cfgHealth.unknown_keys.length > 0) {
        pushToast(
          "warning",
          `Chaves TOML desconhecidas em vellum.toml (${cfgHealth.unknown_keys.length})`,
          cfgHealth.unknown_keys.slice(0, 5).join(", "),
        );
      }

      void loadStatuses(cfg.active_provider || "scoop", true);
    } catch (err) {
      dispatch({ type: "BOOT_ERROR", error: formatError(err) });
    }
  }, [loadStatuses, pushToast]);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  // Apply CSS tokens dynamically whenever active theme changes in draft
  useEffect(() => {
    if (!draftConfig || themes.length === 0) return;
    const active = themes.find((t) => t.id === draftConfig.theme.active_theme_id);
    if (active) applyUiTokensToRoot(active);
  }, [draftConfig?.theme.active_theme_id, themes]);

  const isDirty = useMemo(() => {
    if (!savedConfig || !draftConfig) return false;
    return !deepEqualJson(savedConfig, draftConfig);
  }, [savedConfig, draftConfig]);

  const activeThemePreset = useMemo(() => {
    if (!draftConfig) return null;
    return themes.find((t) => t.id === draftConfig.theme.active_theme_id) ?? null;
  }, [themes, draftConfig]);

  const activeThemeName =
    activeThemePreset?.name ?? draftConfig?.theme.active_theme_id ?? "—";
  const activeThemeAccent =
    activeThemePreset?.ui_tokens.accent ?? "var(--v-accent)";

  const installedCount = useMemo(
    () => statuses.filter((s) => s.installed).length,
    [statuses],
  );

  const updatesCount = useMemo(
    () => statuses.filter((s) => s.installed && s.update_available).length,
    [statuses],
  );

  const activeProvider = useMemo(
    () => providers.find((p) => p.id === selectedProviderId) ?? null,
    [providers, selectedProviderId],
  );

  const executeApply = useCallback(
    async (migrateReplace: boolean) => {
      if (!draftConfig) return;
      dispatch({ type: "SET_APPLYING", value: true });
      dispatch({ type: "SET_SHOW_LEGACY_MODAL", value: false });
      try {
        const report = await tauriApi.applyAll(draftConfig, migrateReplace);
        dispatch({ type: "COMMIT_DRAFT_TO_SAVED" });
        const appliedPreset = themes.find(
          (t) => t.id === draftConfig.theme.active_theme_id,
        );
        if (appliedPreset) applyUiTokensToRoot(appliedPreset);

        await refreshInspection();

        if (report.warnings.length > 0) {
          pushToast(
            "warning",
            "Aplicado com avisos",
            report.warnings.join(" • "),
          );
        } else {
          const backupNote = report.backup_path
            ? " Backup criado automaticamente."
            : "";
          pushToast(
            "success",
            `Perfil e tema "${report.applied_theme}" aplicados`,
            `Script atualizado em vellum-generated.ps1.${backupNote}`,
          );
        }
      } catch (err) {
        pushToast("error", "Falha ao aplicar configurações", formatError(err));
      } finally {
        dispatch({ type: "SET_APPLYING", value: false });
      }
    },
    [draftConfig, themes, refreshInspection, pushToast],
  );

  const handleRequestApply = useCallback(() => {
    if (!draftConfig || isApplying) return;
    if (inspection?.has_legacy_content && !inspection?.uses_managed_loader) {
      dispatch({ type: "SET_SHOW_LEGACY_MODAL", value: true });
      return;
    }
    void executeApply(false);
  }, [draftConfig, isApplying, inspection, executeApply]);

  // Global shortcuts: Ctrl+K (Command Palette) & Ctrl+S (Apply)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        dispatch({ type: "TOGGLE_PALETTE" });
        return;
      }
      if (
        showLegacyModal ||
        showPalette ||
        showWelcome ||
        previewTool !== null ||
        document.querySelector('[role="dialog"]')
      ) {
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        handleRequestApply();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleRequestApply, showLegacyModal, showPalette, showWelcome, previewTool]);

  const handleDiscardChanges = () => {
    if (!savedConfig) return;
    dispatch({ type: "DISCARD_DRAFT" });
    pushToast("info", "Alterações descartadas");
  };

  const handleOpenBackupsFolder = async () => {
    try {
      const dir = await tauriApi.getBackupsDir();
      await openPath(dir);
    } catch (err) {
      pushToast("error", "Não foi possível abrir a pasta de backups", formatError(err));
    }
  };

  const handleToggleDontShowWelcome = (value: boolean) => {
    dispatch({ type: "SET_DONT_SHOW_WELCOME", value });
    try {
      if (value) {
        window.localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
      } else {
        window.localStorage.removeItem(ONBOARDING_STORAGE_KEY);
      }
    } catch {
      // ignore storage errors
    }
  };

  // Tool handlers
  const handleSelectProvider = (providerId: string) => {
    dispatch({ type: "SELECT_PROVIDER", providerId });
    const prov = providers.find((p) => p.id === providerId);
    if (prov?.available) {
      void loadStatuses(providerId);
    }
  };

  const handleCheckUpdates = async () => {
    dispatch({ type: "SET_CHECKING_UPDATES", value: true });
    try {
      const updated = await tauriApi.checkToolUpdates(selectedProviderId);
      dispatch({ type: "SET_STATUSES", statuses: updated });
      const count = updated.filter((s) => s.installed && s.update_available).length;
      if (count > 0) {
        pushToast("info", `${count} atualização(ões) disponível(is)`);
      } else {
        pushToast("success", "Todas as ferramentas estão atualizadas");
      }
    } catch (err) {
      pushToast("error", "Falha ao verificar atualizações", formatError(err));
    } finally {
      dispatch({ type: "SET_CHECKING_UPDATES", value: false });
    }
  };

  const syncManagedAfterToolChange = useCallback(async () => {
    try {
      const latest = await tauriApi.getConfig();
      dispatch({
        type: "SYNC_MANAGED_TOOLS",
        tools: latest.tools,
        fallbackConfig: latest,
      });
    } catch {
      // ignore non-critical refresh failure
    }
  }, []);

  const handleInstallTool = async (toolId: string) => {
    dispatch({ type: "SET_BUSY_TOOL", toolId });
    try {
      const res = await tauriApi.installTool(toolId, selectedProviderId);
      pushToast(
        res.success ? "success" : "error",
        res.success ? `${toolId} instalado` : `Falha ao instalar ${toolId}`,
        res.message,
      );
      await Promise.all([
        loadStatuses(selectedProviderId, true),
        syncManagedAfterToolChange(),
      ]);
    } catch (err) {
      pushToast("error", `Erro ao instalar ${toolId}`, formatError(err));
    } finally {
      dispatch({ type: "SET_BUSY_TOOL", toolId: null });
    }
  };

  const handleUpdateTool = async (toolId: string) => {
    dispatch({ type: "SET_BUSY_TOOL", toolId });
    try {
      const res = await tauriApi.updateTool(toolId, selectedProviderId);
      pushToast(
        res.success ? "success" : "error",
        res.success ? `${toolId} atualizado` : `Falha ao atualizar ${toolId}`,
        res.message,
      );
      await loadStatuses(selectedProviderId, true);
    } catch (err) {
      pushToast("error", `Erro ao atualizar ${toolId}`, formatError(err));
    } finally {
      dispatch({ type: "SET_BUSY_TOOL", toolId: null });
    }
  };

  const handleUpdateAll = async () => {
    dispatch({ type: "SET_UPDATING_ALL", value: true });
    try {
      const results = await tauriApi.updateAllTools(selectedProviderId);
      const ok = results.filter((r) => r.success).length;
      const fail = results.length - ok;
      if (results.length === 0) {
        pushToast("info", "Nenhuma atualização aplicada");
      } else if (fail > 0) {
        pushToast(
          "warning",
          `${ok} atualizada(s), ${fail} falha(s)`,
          results
            .filter((r) => !r.success)
            .map((r) => r.tool_id)
            .join(", "),
        );
      } else {
        pushToast("success", `${ok} ferramenta(s) atualizada(s)`);
      }
      await loadStatuses(selectedProviderId, true);
    } catch (err) {
      pushToast("error", "Falha ao atualizar ferramentas", formatError(err));
    } finally {
      dispatch({ type: "SET_UPDATING_ALL", value: false });
    }
  };

  const handleInstallAiKit = async () => {
    const installedSet = new Set(
      statuses.filter((s) => s.installed).map((s) => s.id),
    );
    const missing = catalog.filter(
      (t) => t.ai_recommended && !installedSet.has(t.id),
    );
    if (missing.length === 0) {
      pushToast("success", "Kit IA já está completo!");
      return;
    }

    dispatch({ type: "SET_INSTALLING_AI_KIT", value: true });
    let ok = 0;
    const failed: string[] = [];
    try {
      for (const tool of missing) {
        dispatch({ type: "SET_BUSY_TOOL", toolId: tool.id });
        try {
          const res = await tauriApi.installTool(tool.id, selectedProviderId);
          if (res.success) ok += 1;
          else failed.push(tool.id);
        } catch {
          failed.push(tool.id);
        }
      }
      await Promise.all([
        loadStatuses(selectedProviderId, true),
        syncManagedAfterToolChange(),
      ]);
      if (failed.length > 0) {
        pushToast(
          "warning",
          `Kit IA: ${ok} instalada(s), ${failed.length} falha(s)`,
          `Falharam: ${failed.join(", ")}`,
        );
      } else {
        pushToast(
          "success",
          `Kit IA instalado (${ok} ferramenta(s))`,
          "Agora você pode copiar o snippet AGENTS.md na aba Diagnóstico.",
        );
      }
    } finally {
      dispatch({ type: "SET_BUSY_TOOL", toolId: null });
      dispatch({ type: "SET_INSTALLING_AI_KIT", value: false });
    }
  };

  const handleUninstallTool = async (toolId: string) => {
    dispatch({ type: "SET_BUSY_TOOL", toolId });
    try {
      const res = await tauriApi.uninstallTool(toolId, selectedProviderId);
      pushToast(
        res.success ? "success" : "error",
        res.success ? `${toolId} removido` : `Falha ao remover ${toolId}`,
        res.message,
      );
      await Promise.all([
        loadStatuses(selectedProviderId, true),
        syncManagedAfterToolChange(),
      ]);
    } catch (err) {
      pushToast("error", `Erro ao remover ${toolId}`, formatError(err));
    } finally {
      dispatch({ type: "SET_BUSY_TOOL", toolId: null });
    }
  };

  // Profile handlers
  const handleUpdateProfile = (updater: (profile: ProfileConfig) => ProfileConfig) => {
    dispatch({ type: "UPDATE_PROFILE", updater });
  };

  const hasUnexpandedPsVar = (path: string | null): boolean => {
    if (!path) return false;
    return /(\$HOME|\$\{HOME\}|\$env:USERPROFILE|\$\{env:USERPROFILE\}|\$[A-Za-z_])/i.test(
      path,
    );
  };

  const handleApplyImportSummary = (summary: ImportSummary) => {
    dispatch({
      type: "SET_DRAFT_CONFIG",
      updater: (prev) => ({
        ...prev,
        profile: summary.detected_profile,
        cheatsheet:
          summary.detected_cheatsheet.length > 0
            ? summary.detected_cheatsheet
            : prev.cheatsheet,
        meta: {
          ...prev.meta,
          omp_config_path:
            summary.detected_omp_config_path &&
            !hasUnexpandedPsVar(summary.detected_omp_config_path)
              ? summary.detected_omp_config_path
              : prev.meta.omp_config_path,
          cache_dir:
            summary.detected_cache_dir &&
            !hasUnexpandedPsVar(summary.detected_cache_dir)
              ? summary.detected_cache_dir
              : prev.meta.cache_dir,
        },
      }),
    });
    pushToast(
      "success",
      "Importação carregada no rascunho",
      "Revise as opções e clique em Aplicar para gravar.",
    );
  };

  const handleClearCache = async () => {
    dispatch({ type: "SET_CLEARING_CACHE", value: true });
    try {
      const removed = await tauriApi.clearCache();
      pushToast(
        "success",
        "Cache limpo",
        `${removed} arquivo(s) removido(s) do cache do PowerShell.`,
      );
    } catch (err) {
      pushToast("error", "Falha ao limpar cache", formatError(err));
    } finally {
      dispatch({ type: "SET_CLEARING_CACHE", value: false });
    }
  };

  // Theme handlers
  const handleUpdateThemeConfig = (updater: (theme: ThemeConfig) => ThemeConfig) => {
    dispatch({ type: "UPDATE_THEME_CONFIG", updater });
  };

  const handlePreviewThemeDraft = (theme: ThemePreset) => {
    applyUiTokensToRoot(theme);
    dispatch({
      type: "UPDATE_THEME_CONFIG",
      updater: (prev) => ({ ...prev, active_theme_id: theme.id }),
    });
  };

  const handleApplyTheme = async (theme: ThemePreset) => {
    if (!draftConfig || !savedConfig) return;

    if (inspection?.has_legacy_content && !inspection?.uses_managed_loader) {
      dispatch({
        type: "UPDATE_THEME_CONFIG",
        updater: (prev) => ({ ...prev, active_theme_id: theme.id }),
      });
      dispatch({ type: "SET_SHOW_LEGACY_MODAL", value: true });
      return;
    }

    const nextTheme: ThemeConfig = {
      ...draftConfig.theme,
      active_theme_id: theme.id,
    };
    const nextConfig: VellumConfig = {
      ...savedConfig,
      theme: nextTheme,
    };

    dispatch({ type: "SET_APPLYING_THEME", themeId: theme.id });
    try {
      const report = await tauriApi.applyAll(nextConfig, false);
      applyUiTokensToRoot(theme);

      dispatch({
        type: "THEME_APPLIED",
        appliedTheme: nextTheme,
        fallbackConfig: nextConfig,
        themeId: theme.id,
      });

      await refreshInspection();

      if (report.warnings.length > 0) {
        pushToast(
          "warning",
          `Tema "${theme.name}" aplicado com avisos`,
          report.warnings.join(" • "),
        );
      } else {
        pushToast(
          "success",
          `Tema "${theme.name}" aplicado`,
          "Paleta sincronizada com o terminal e a interface.",
        );
      }
    } catch (err) {
      pushToast("error", `Falha ao aplicar tema "${theme.name}"`, formatError(err));
    } finally {
      dispatch({ type: "SET_APPLYING_THEME", themeId: null });
    }
  };

  // Cheatsheet handler
  const handleUpdateCheatsheet = (items: CheatsheetItem[]) => {
    dispatch({ type: "UPDATE_CHEATSHEET", items });
  };

  // Backup import handler
  const handleConfigImported = async (cfg: VellumConfig) => {
    const themeList = await tauriApi.listThemes().catch(() => themes);
    dispatch({ type: "CONFIG_IMPORTED", config: cfg, themes: themeList });
    const active = themeList.find((t) => t.id === cfg.theme.active_theme_id);
    if (active) applyUiTokensToRoot(active);
    await refreshInspection();
  };

  if (bootLoading) {
    return (
      <div className="h-screen w-screen flex flex-col items-center justify-center bg-canvas text-text gap-3">
        <Loader2 className="w-7 h-7 animate-spin text-accent" />
        <p className="text-[13.5px] text-muted">Carregando Vellum…</p>
      </div>
    );
  }

  if (bootError || !draftConfig) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-canvas text-text p-6">
        <div className="v-card max-w-[460px] w-full p-6 space-y-4">
          <div className="flex items-start gap-3">
            <div className="v-tint-danger border p-2 rounded-xl shrink-0">
              <AlertCircle className="w-5 h-5" />
            </div>
            <div>
              <h1 className="text-[16px] font-semibold text-text">
                Não foi possível inicializar o Vellum
              </h1>
              <p className="mt-1 text-[12.5px] text-muted leading-relaxed break-words">
                {bootError ?? "Configuração não disponível."}
              </p>
            </div>
          </div>
          <div className="flex justify-end">
            <button
              type="button"
              onClick={() => void bootstrap()}
              className="v-btn-primary flex items-center gap-2 px-4 py-2 text-[13px]"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              <span>Tentar novamente</span>
            </button>
          </div>
        </div>
      </div>
    );
  }

  const previewStatus = previewTool
    ? statuses.find((s) => s.id === previewTool.id) ?? null
    : null;

  return (
    <>
      <Layout
        activeRoute={route}
        onNavigate={(next) => dispatch({ type: "SET_ROUTE", route: next })}
        isDirty={isDirty}
        isApplying={isApplying}
        onRequestApply={handleRequestApply}
        onDiscardChanges={handleDiscardChanges}
        activeThemeName={activeThemeName}
        activeThemeAccent={activeThemeAccent}
        managedCount={draftConfig.tools.managed.length}
        installedCount={installedCount}
        totalCatalogCount={catalog.length}
        updatesCount={updatesCount}
        themesCount={themes.length}
        cheatsheetCount={draftConfig.cheatsheet.length}
        providers={providers}
        activeProviderId={selectedProviderId}
        onSelectProvider={handleSelectProvider}
        loadingStatuses={loadingStatuses}
        checkingUpdates={checkingUpdates}
        updatingAll={updatingAll}
        clearingCache={clearingCache}
        onRefreshStatuses={() => void loadStatuses(selectedProviderId)}
        onCheckUpdates={() => void handleCheckUpdates()}
        onUpdateAll={() => void handleUpdateAll()}
        onClearCache={() => void handleClearCache()}
        onOpenBackupsFolder={() => void handleOpenBackupsFolder()}
        onOpenCommandPalette={() => dispatch({ type: "SET_SHOW_PALETTE", value: true })}
        onOpenWelcome={() => dispatch({ type: "SET_SHOW_WELCOME", value: true })}
        appVersion={APP_VERSION}
        inspection={inspection}
        showLegacyModal={showLegacyModal}
        onCloseLegacyModal={() => dispatch({ type: "SET_SHOW_LEGACY_MODAL", value: false })}
        onConfirmLegacyApply={(migrateReplace) => void executeApply(migrateReplace)}
      >
        {route === "tools" && (
          <ToolsPage
            providers={providers}
            activeProviderId={selectedProviderId}
            onSelectProvider={handleSelectProvider}
            catalog={catalog}
            externalTools={externalTools}
            statuses={statuses}
            loadingStatuses={loadingStatuses}
            checkingUpdates={checkingUpdates}
            updatingAll={updatingAll}
            installingAiKit={installingAiKit}
            busyToolId={busyToolId}
            onRefreshStatuses={() => void loadStatuses(selectedProviderId)}
            onCheckUpdates={() => void handleCheckUpdates()}
            onInstallTool={(id) => void handleInstallTool(id)}
            onUpdateTool={(id) => void handleUpdateTool(id)}
            onUpdateAll={() => void handleUpdateAll()}
            onInstallAiKit={() => void handleInstallAiKit()}
            onUninstallTool={(id) => void handleUninstallTool(id)}
            onPreviewTool={(tool) => dispatch({ type: "SET_PREVIEW_TOOL", tool })}
          />
        )}

        {route === "profile" && (
          <ProfilePage
            draft={draftConfig}
            inspection={inspection}
            onUpdateProfile={handleUpdateProfile}
            onApplyImportSummary={handleApplyImportSummary}
            onClearCache={() => void handleClearCache()}
            onRefreshInspection={() => void refreshInspection()}
            clearingCache={clearingCache}
            onToast={pushToast}
          />
        )}

        {route === "themes" && (
          <ThemesPage
            themes={themes}
            draft={draftConfig}
            applyingThemeId={applyingThemeId}
            onUpdateThemeConfig={handleUpdateThemeConfig}
            onApplyTheme={(theme) => void handleApplyTheme(theme)}
            onRefreshThemes={async () => {
              const updated = await tauriApi.listThemes();
              dispatch({ type: "SET_THEMES", themes: updated });
            }}
            onToast={pushToast}
          />
        )}

        {route === "cheatsheet" && (
          <CheatsheetPage
            items={draftConfig.cheatsheet}
            profile={draftConfig.profile}
            onChange={handleUpdateCheatsheet}
          />
        )}

        {route === "backup" && (
          <BackupPage
            inspection={inspection}
            activeProviderId={selectedProviderId}
            isDirty={isDirty}
            onConfigImported={(cfg) => void handleConfigImported(cfg)}
            onRefreshInspection={() => void refreshInspection()}
            onToast={pushToast}
          />
        )}

        {route === "diagnostics" && <DiagnosticsPage onToast={pushToast} />}
      </Layout>

      <CommandPalette
        open={showPalette}
        onClose={() => dispatch({ type: "SET_SHOW_PALETTE", value: false })}
        catalog={catalog}
        themes={themes}
        providers={providers}
        activeProviderId={selectedProviderId}
        onNavigate={(next) => dispatch({ type: "SET_ROUTE", route: next })}
        onPreviewTool={(tool) => dispatch({ type: "SET_PREVIEW_TOOL", tool })}
        onApplyTheme={(theme) => void handleApplyTheme(theme)}
        onSelectProvider={handleSelectProvider}
        onOpenWelcome={() => dispatch({ type: "SET_SHOW_WELCOME", value: true })}
        onRequestApply={handleRequestApply}
        onCheckUpdates={() => void handleCheckUpdates()}
        onRefreshStatuses={() => void loadStatuses(selectedProviderId)}
      />

      <ToolDemoModal
        tool={previewTool}
        status={previewStatus}
        providerAvailable={activeProvider?.available ?? false}
        canInstall={activeProvider?.capabilities.can_install ?? false}
        isBusy={previewTool !== null && busyToolId === previewTool.id}
        onClose={() => dispatch({ type: "SET_PREVIEW_TOOL", tool: null })}
        onInstall={(id) => void handleInstallTool(id)}
      />

      <WelcomeModal
        open={showWelcome}
        providers={providers}
        activeProviderId={selectedProviderId}
        themes={themes}
        activeThemeId={draftConfig.theme.active_theme_id}
        dontShowAgain={dontShowWelcomeAgain}
        onToggleDontShowAgain={handleToggleDontShowWelcome}
        onSelectProvider={handleSelectProvider}
        onPreviewTheme={handlePreviewThemeDraft}
        onNavigateAndClose={(target) => {
          dispatch({ type: "SET_SHOW_WELCOME", value: false });
          dispatch({ type: "SET_ROUTE", route: target });
        }}
        onClose={() => dispatch({ type: "SET_SHOW_WELCOME", value: false })}
      />

      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </>
  );
};

export default App;
