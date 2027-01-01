import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { AlertCircle, Loader2, RefreshCw } from "lucide-react";
import { CommandPalette } from "./components/CommandPalette";
import { Layout } from "./components/Layout";
import {
  ToastContainer,
  type ToastKind,
  type ToastMessage,
} from "./components/Toast";
import { ToolDemoModal } from "./components/ToolDemoModal";
import { WelcomeModal } from "./components/WelcomeModal";
import { formatError, tauriApi } from "./lib/tauri";
import { applyUiTokensToRoot, deepEqualJson } from "./lib/themeUtils";
import type {
  AppRoute,
  CheatsheetItem,
  ExternalToolInfo,
  ImportSummary,
  ProfileConfig,
  ProfileInspection,
  ProviderInfo,
  ThemeConfig,
  ThemePreset,
  ToolSpec,
  ToolStatus,
  VellumConfig,
} from "./lib/types";
import { BackupPage } from "./pages/BackupPage";
import { CheatsheetPage } from "./pages/CheatsheetPage";
import { DiagnosticsPage } from "./pages/DiagnosticsPage";
import { ProfilePage } from "./pages/ProfilePage";
import { ThemesPage } from "./pages/ThemesPage";
import { ToolsPage } from "./pages/ToolsPage";

const APP_VERSION = "0.7.0-beta.3";
const ONBOARDING_STORAGE_KEY = "vellum.onboarding.done.v1";

export const App: React.FC = () => {
  const [route, setRoute] = useState<AppRoute>("tools");

  const [bootLoading, setBootLoading] = useState(true);
  const [bootError, setBootError] = useState<string | null>(null);

  const [savedConfig, setSavedConfig] = useState<VellumConfig | null>(null);
  const [draftConfig, setDraftConfig] = useState<VellumConfig | null>(null);

  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [selectedProviderId, setSelectedProviderId] = useState<string>("scoop");
  const [catalog, setCatalog] = useState<ToolSpec[]>([]);
  const [externalTools, setExternalTools] = useState<ExternalToolInfo[]>([]);
  const [themes, setThemes] = useState<ThemePreset[]>([]);
  const [inspection, setInspection] = useState<ProfileInspection | null>(null);

  const [statuses, setStatuses] = useState<ToolStatus[]>([]);
  const [loadingStatuses, setLoadingStatuses] = useState(false);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updatingAll, setUpdatingAll] = useState(false);
  const [installingAiKit, setInstallingAiKit] = useState(false);
  const [busyToolId, setBusyToolId] = useState<string | null>(null);

  const [isApplying, setIsApplying] = useState(false);
  const [showLegacyModal, setShowLegacyModal] = useState(false);
  const [applyingThemeId, setApplyingThemeId] = useState<string | null>(null);
  const [clearingCache, setClearingCache] = useState(false);

  const [showPalette, setShowPalette] = useState(false);
  const [previewTool, setPreviewTool] = useState<ToolSpec | null>(null);
  const [showWelcome, setShowWelcome] = useState(false);
  const [dontShowWelcomeAgain, setDontShowWelcomeAgain] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem(ONBOARDING_STORAGE_KEY) === "1";
    } catch {
      return false;
    }
  });

  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const toastSeq = useRef(1);

  const pushToast = useCallback(
    (kind: ToastKind, title: string, description?: string) => {
      const id = toastSeq.current++;
      setToasts((prev) => [...prev.slice(-4), { id, kind, title, description }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, kind === "error" ? 6500 : 4200);
    },
    [],
  );

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const refreshInspection = useCallback(async () => {
    try {
      const info = await tauriApi.inspectProfile();
      setInspection(info);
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
      setLoadingStatuses(true);
      try {
        const list = await tauriApi.listToolStatuses(providerId);
        setStatuses(list);
      } catch (err) {
        if (!silent) {
          pushToast(
            "error",
            "Falha ao consultar ferramentas",
            formatError(err),
          );
        }
      } finally {
        setLoadingStatuses(false);
      }
    },
    [pushToast],
  );

  const bootstrap = useCallback(async () => {
    setBootLoading(true);
    setBootError(null);
    try {
      const [cfg, provs, cat, ext, themeList, insp] = await Promise.all([
        tauriApi.getConfig(),
        tauriApi.listProviders(),
        tauriApi.getCatalog(),
        tauriApi.getExternalTools(),
        tauriApi.listThemes(),
        tauriApi.inspectProfile(),
      ]);

      setSavedConfig(cfg);
      setDraftConfig(cfg);
      setProviders(provs);
      setCatalog(cat);
      setExternalTools(ext);
      setThemes(themeList);
      setInspection(insp);
      setSelectedProviderId(cfg.active_provider || "scoop");

      const active =
        themeList.find((t) => t.id === cfg.theme.active_theme_id) ?? themeList[0];
      if (active) applyUiTokensToRoot(active);

      try {
        if (window.localStorage.getItem(ONBOARDING_STORAGE_KEY) !== "1") {
          setShowWelcome(true);
        }
      } catch {
        // ignore storage errors
      }

      void loadStatuses(cfg.active_provider || "scoop", true);
    } catch (err) {
      setBootError(formatError(err));
    } finally {
      setBootLoading(false);
    }
  }, [loadStatuses]);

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
      setIsApplying(true);
      setShowLegacyModal(false);
      try {
        const report = await tauriApi.applyAll(draftConfig, migrateReplace);
        setSavedConfig(draftConfig);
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
        setIsApplying(false);
      }
    },
    [draftConfig, themes, refreshInspection, pushToast],
  );

  const handleRequestApply = useCallback(() => {
    if (!draftConfig || isApplying) return;
    if (inspection?.has_legacy_content && !inspection?.uses_managed_loader) {
      setShowLegacyModal(true);
      return;
    }
    void executeApply(false);
  }, [draftConfig, isApplying, inspection, executeApply]);

  // Global shortcuts: Ctrl+K (Command Palette) & Ctrl+S (Apply)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setShowPalette((prev) => !prev);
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
    setDraftConfig(savedConfig);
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
    setDontShowWelcomeAgain(value);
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
    setSelectedProviderId(providerId);
    setStatuses([]);
    const prov = providers.find((p) => p.id === providerId);
    if (prov?.available) {
      void loadStatuses(providerId);
    }
  };

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true);
    try {
      const updated = await tauriApi.checkToolUpdates(selectedProviderId);
      setStatuses(updated);
      const count = updated.filter((s) => s.installed && s.update_available).length;
      if (count > 0) {
        pushToast("info", `${count} atualização(ões) disponível(is)`);
      } else {
        pushToast("success", "Todas as ferramentas estão atualizadas");
      }
    } catch (err) {
      pushToast("error", "Falha ao verificar atualizações", formatError(err));
    } finally {
      setCheckingUpdates(false);
    }
  };

  const syncManagedAfterToolChange = useCallback(async () => {
    try {
      const latest = await tauriApi.getConfig();
      setSavedConfig((prev) =>
        prev ? { ...prev, tools: latest.tools } : latest,
      );
      setDraftConfig((prev) =>
        prev ? { ...prev, tools: latest.tools } : latest,
      );
    } catch {
      // ignore non-critical refresh failure
    }
  }, []);

  const handleInstallTool = async (toolId: string) => {
    setBusyToolId(toolId);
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
      setBusyToolId(null);
    }
  };

  const handleUpdateTool = async (toolId: string) => {
    setBusyToolId(toolId);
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
      setBusyToolId(null);
    }
  };

  const handleUpdateAll = async () => {
    setUpdatingAll(true);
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
      setUpdatingAll(false);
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

    setInstallingAiKit(true);
    let ok = 0;
    const failed: string[] = [];
    try {
      for (const tool of missing) {
        setBusyToolId(tool.id);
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
      setBusyToolId(null);
      setInstallingAiKit(false);
    }
  };

  const handleUninstallTool = async (toolId: string) => {
    setBusyToolId(toolId);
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
      setBusyToolId(null);
    }
  };

  // Profile handlers
  const handleUpdateProfile = (updater: (profile: ProfileConfig) => ProfileConfig) => {
    setDraftConfig((prev) =>
      prev ? { ...prev, profile: updater(prev.profile) } : prev,
    );
  };

  const hasUnexpandedPsVar = (path: string | null): boolean => {
    if (!path) return false;
    return /(\$HOME|\$\{HOME\}|\$env:USERPROFILE|\$\{env:USERPROFILE\}|\$[A-Za-z_])/i.test(
      path,
    );
  };

  const handleApplyImportSummary = (summary: ImportSummary) => {
    setDraftConfig((prev) => {
      if (!prev) return prev;
      return {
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
      };
    });
    pushToast(
      "success",
      "Importação carregada no rascunho",
      "Revise as opções e clique em Aplicar para gravar.",
    );
  };

  const handleClearCache = async () => {
    setClearingCache(true);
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
      setClearingCache(false);
    }
  };

  // Theme handlers
  const handleUpdateThemeConfig = (updater: (theme: ThemeConfig) => ThemeConfig) => {
    setDraftConfig((prev) =>
      prev ? { ...prev, theme: updater(prev.theme) } : prev,
    );
  };

  const handlePreviewThemeDraft = (theme: ThemePreset) => {
    applyUiTokensToRoot(theme);
    setDraftConfig((prev) =>
      prev
        ? { ...prev, theme: { ...prev.theme, active_theme_id: theme.id } }
        : prev,
    );
  };

  const handleApplyTheme = async (theme: ThemePreset) => {
    if (!draftConfig || !savedConfig) return;

    if (inspection?.has_legacy_content && !inspection?.uses_managed_loader) {
      setDraftConfig((prev) =>
        prev
          ? { ...prev, theme: { ...prev.theme, active_theme_id: theme.id } }
          : prev,
      );
      setShowLegacyModal(true);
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

    setApplyingThemeId(theme.id);
    try {
      const report = await tauriApi.applyAll(nextConfig, false);
      applyUiTokensToRoot(theme);

      setSavedConfig((prev) =>
        prev ? { ...prev, theme: nextTheme } : nextConfig,
      );
      setDraftConfig((prev) =>
        prev
          ? {
              ...prev,
              theme: { ...prev.theme, active_theme_id: theme.id },
            }
          : prev,
      );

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
      setApplyingThemeId(null);
    }
  };

  // Cheatsheet handler
  const handleUpdateCheatsheet = (items: CheatsheetItem[]) => {
    setDraftConfig((prev) => (prev ? { ...prev, cheatsheet: items } : prev));
  };

  // Backup import handler
  const handleConfigImported = async (cfg: VellumConfig) => {
    setSavedConfig(cfg);
    setDraftConfig(cfg);
    const themeList = await tauriApi.listThemes().catch(() => themes);
    setThemes(themeList);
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
        onNavigate={setRoute}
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
        onOpenCommandPalette={() => setShowPalette(true)}
        onOpenWelcome={() => setShowWelcome(true)}
        appVersion={APP_VERSION}
        inspection={inspection}
        showLegacyModal={showLegacyModal}
        onCloseLegacyModal={() => setShowLegacyModal(false)}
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
            onPreviewTool={(tool) => setPreviewTool(tool)}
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
              setThemes(updated);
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
        onClose={() => setShowPalette(false)}
        catalog={catalog}
        themes={themes}
        providers={providers}
        activeProviderId={selectedProviderId}
        onNavigate={setRoute}
        onPreviewTool={(tool) => setPreviewTool(tool)}
        onApplyTheme={(theme) => void handleApplyTheme(theme)}
        onSelectProvider={handleSelectProvider}
        onOpenWelcome={() => setShowWelcome(true)}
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
        onClose={() => setPreviewTool(null)}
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
          setShowWelcome(false);
          setRoute(target);
        }}
        onClose={() => setShowWelcome(false)}
      />

      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </>
  );
};

export default App;
