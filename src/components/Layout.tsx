import React, { useState } from "react";
import {
  Activity,
  AlertTriangle,
  Archive,
  ArrowUpCircle,
  BookOpen,
  Check,
  Compass,
  Download,
  Eraser,
  FileCode2,
  FolderOpen,
  HardDrive,
  Loader2,
  Palette,
  PanelLeftClose,
  PanelLeftOpen,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  TerminalSquare,
  Wrench,
} from "lucide-react";
import { Modal } from "./Modal";
import type { AppRoute, ProfileInspection, ProviderInfo } from "../lib/types";

interface LayoutProps {
  activeRoute: AppRoute;
  onNavigate: (route: AppRoute) => void;
  isDirty: boolean;
  isApplying: boolean;
  onRequestApply: () => void;
  onDiscardChanges: () => void;
  activeThemeName: string;
  activeThemeAccent: string;
  managedCount: number;
  installedCount: number;
  totalCatalogCount: number;
  updatesCount: number;
  themesCount: number;
  cheatsheetCount: number;
  providers: ProviderInfo[];
  activeProviderId: string;
  onSelectProvider: (providerId: string) => void;
  loadingStatuses: boolean;
  checkingUpdates: boolean;
  updatingAll: boolean;
  clearingCache: boolean;
  onRefreshStatuses: () => void;
  onCheckUpdates: () => void;
  onUpdateAll: () => void;
  onClearCache: () => void;
  onOpenBackupsFolder: () => void;
  onOpenCommandPalette: () => void;
  onOpenWelcome: () => void;
  appVersion: string;
  inspection: ProfileInspection | null;
  showLegacyModal: boolean;
  onCloseLegacyModal: () => void;
  onConfirmLegacyApply: (migrateReplace: boolean) => void;
  children: React.ReactNode;
}

const NAV_ITEMS: Array<{
  id: AppRoute;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  { id: "tools", label: "Ferramentas", icon: Wrench },
  { id: "profile", label: "Perfil", icon: FileCode2 },
  { id: "themes", label: "Temas", icon: Palette },
  { id: "cheatsheet", label: "Colinha", icon: BookOpen },
  { id: "backup", label: "Backup", icon: Archive },
  { id: "diagnostics", label: "Diagnóstico", icon: Activity },
];

export const Layout: React.FC<LayoutProps> = ({
  activeRoute,
  onNavigate,
  isDirty,
  isApplying,
  onRequestApply,
  onDiscardChanges,
  activeThemeName,
  activeThemeAccent,
  managedCount,
  installedCount,
  totalCatalogCount,
  updatesCount,
  themesCount,
  cheatsheetCount,
  providers,
  activeProviderId,
  onSelectProvider,
  loadingStatuses,
  checkingUpdates,
  updatingAll,
  clearingCache,
  onRefreshStatuses,
  onCheckUpdates,
  onUpdateAll,
  onClearCache,
  onOpenBackupsFolder,
  onOpenCommandPalette,
  onOpenWelcome,
  appVersion,
  inspection,
  showLegacyModal,
  onCloseLegacyModal,
  onConfirmLegacyApply,
  children,
}) => {
  const [collapsed, setCollapsed] = useState(false);

  const activeProvider = providers.find((p) => p.id === activeProviderId);
  const providerAvailable = activeProvider?.available ?? false;
  const anyToolBusy = loadingStatuses || checkingUpdates || updatingAll;
  const installPct =
    totalCatalogCount > 0
      ? Math.round((installedCount / totalCatalogCount) * 100)
      : 0;

  const getBadge = (id: AppRoute): { text: string; tone?: "warning" | "muted" } | null => {
    if (id === "tools") {
      if (updatesCount > 0) return { text: String(updatesCount), tone: "warning" };
      return { text: String(installedCount), tone: "muted" };
    }
    if (id === "themes") return { text: String(themesCount), tone: "muted" };
    if (id === "cheatsheet") return { text: String(cheatsheetCount), tone: "muted" };
    if (id === "backup" && inspection) {
      return { text: String(inspection.backups.length), tone: "muted" };
    }
    return null;
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-canvas text-text p-2 gap-2">
      {/* Sidebar flutuante estilo Prism */}
      <aside
        className={`v-sidebar v-shell-panel flex flex-col shrink-0 rounded-2xl overflow-hidden select-none transition-[width] duration-200 ${
          collapsed ? "w-[66px]" : "w-[236px]"
        }`}
      >
        {/* Brand + collapse button */}
        <div
          className={`flex items-center h-[52px] border-b border-border/70 ${
            collapsed ? "justify-center px-2" : "justify-between px-3.5"
          }`}
        >
          {!collapsed && (
            <div className="flex items-center gap-2.5 min-w-0">
              <div
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border"
                style={{
                  background:
                    "linear-gradient(135deg, color-mix(in srgb, var(--v-accent) 32%, var(--v-surface-alt)), color-mix(in srgb, var(--v-accent-2) 24%, var(--v-surface-alt)))",
                  borderColor: "color-mix(in srgb, var(--v-accent) 48%, transparent)",
                }}
              >
                <TerminalSquare className="w-[15px] h-[15px] text-accent" />
              </div>
              <div className="flex items-center gap-1.5 min-w-0">
                <span className="text-[14.5px] font-bold tracking-tight text-text leading-none">
                  Vellum
                </span>
                <span className="v-tint-accent border text-[9.5px] font-mono font-semibold px-1.5 py-[2px] rounded-md leading-none">
                  BETA
                </span>
              </div>
            </div>
          )}

          <button
            type="button"
            onClick={() => setCollapsed((c) => !c)}
            className="v-icon-btn h-7 w-7 shrink-0"
            title={collapsed ? "Expandir barra lateral" : "Recolher barra lateral"}
            aria-label={collapsed ? "Expandir barra lateral" : "Recolher barra lateral"}
          >
            {collapsed ? (
              <PanelLeftOpen className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* Navigation sections */}
        <nav
          className="flex-1 overflow-y-auto px-2 py-3 space-y-4"
          aria-label="Navegação principal"
        >
          {/* HUB section */}
          <div className="space-y-0.5">
            {!collapsed && (
              <div className="v-section-label px-2.5 pb-1.5">Hub</div>
            )}
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = activeRoute === item.id;
              const badge = getBadge(item.id);

              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onNavigate(item.id)}
                  title={collapsed ? item.label : undefined}
                  className={`group relative w-full flex items-center rounded-xl transition-all duration-150 ${
                    collapsed ? "justify-center h-9 px-0" : "gap-2.5 px-2.5 py-2"
                  } ${
                    active
                      ? "text-text font-medium"
                      : "text-muted hover:text-text hover:bg-surface-alt/60"
                  }`}
                  style={
                    active
                      ? {
                          backgroundColor:
                            "color-mix(in srgb, var(--v-accent) 18%, var(--v-surface-alt))",
                          boxShadow:
                            "inset 0 0 0 1px color-mix(in srgb, var(--v-accent) 36%, transparent)",
                        }
                      : undefined
                  }
                >
                  <Icon
                    className={`w-[16px] h-[16px] shrink-0 transition-colors ${
                      active ? "text-accent" : "text-muted group-hover:text-text"
                    }`}
                  />
                  {!collapsed && (
                    <>
                      <span className="text-[13px] truncate flex-1 text-left">
                        {item.label}
                      </span>
                      {badge && (
                        <span
                          className={`v-tabular text-[11px] font-mono leading-none ${
                            badge.tone === "warning"
                              ? "v-tint-warning border px-1.5 py-0.5 rounded-full font-semibold"
                              : active
                                ? "text-accent font-medium"
                                : "text-muted/80"
                          }`}
                        >
                          {badge.text}
                        </span>
                      )}
                    </>
                  )}
                </button>
              );
            })}
          </div>

          {/* Providers section */}
          {!collapsed && (
            <div className="space-y-0.5">
              <div className="v-section-label px-2.5 pb-1.5">Motores</div>
              {providers.map((prov) => {
                const isActive = prov.id === activeProviderId;
                return (
                  <button
                    key={prov.id}
                    type="button"
                    onClick={() => {
                      onSelectProvider(prov.id);
                      onNavigate("tools");
                    }}
                    className={`w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-xl text-[12.5px] transition-colors ${
                      isActive
                        ? "text-text bg-surface-alt/70 font-medium"
                        : "text-muted hover:text-text hover:bg-surface-alt/45"
                    }`}
                  >
                    <HardDrive
                      className={`w-3.5 h-3.5 shrink-0 ${
                        isActive ? "text-accent-2" : "text-muted"
                      }`}
                    />
                    <span className="truncate flex-1 text-left">
                      {prov.display_name}
                    </span>
                    <span
                      className="h-1.5 w-1.5 rounded-full shrink-0"
                      style={{
                        backgroundColor: prov.available
                          ? "var(--v-success)"
                          : "var(--v-warning)",
                      }}
                      title={prov.available ? "Disponível" : "Indisponível"}
                    />
                  </button>
                );
              })}
            </div>
          )}

          {/* Resources / Onboarding section */}
          <div className="space-y-0.5">
            {!collapsed && (
              <div className="v-section-label px-2.5 pb-1.5">Recursos</div>
            )}
            <button
              type="button"
              onClick={onOpenWelcome}
              title={collapsed ? "Portal de Boas-Vindas" : undefined}
              className={`w-full flex items-center rounded-xl text-muted hover:text-text hover:bg-surface-alt/60 transition-colors ${
                collapsed ? "justify-center h-9 px-0" : "gap-2.5 px-2.5 py-1.5"
              }`}
            >
              <Compass className="w-[15px] h-[15px] shrink-0 text-accent" />
              {!collapsed && (
                <>
                  <span className="text-[12.5px] truncate flex-1 text-left">
                    Boas-vindas
                  </span>
                  <span className="v-tint-accent-2 border text-[9.5px] font-mono font-semibold px-1.5 py-[2px] rounded leading-none">
                    GUIA
                  </span>
                </>
              )}
            </button>
          </div>
        </nav>

        {/* Bottom Telemetry Card (Prism-inspired) */}
        {!collapsed && (
          <div className="px-2.5 pb-2.5">
            <div className="rounded-xl bg-canvas/85 border border-border/75 p-3 space-y-2.5">
              <div className="flex items-center justify-between gap-2">
                <span className="v-section-label">Ambiente</span>
                <span
                  className="inline-flex items-center gap-1.5 text-[10.5px] font-medium"
                  style={{
                    color: isDirty ? "var(--v-warning)" : "var(--v-success)",
                  }}
                >
                  <span
                    className="h-1.5 w-1.5 rounded-full"
                    style={{
                      backgroundColor: isDirty
                        ? "var(--v-warning)"
                        : "var(--v-success)",
                    }}
                  />
                  {isDirty ? "Pendente" : "Sincronizado"}
                </span>
              </div>

              <div className="flex items-baseline justify-between gap-2">
                <div className="v-tabular">
                  <span className="text-[20px] font-bold tracking-tight text-text">
                    {installedCount}
                  </span>
                  <span className="text-[12px] text-muted font-medium">
                    /{totalCatalogCount} CLIs
                  </span>
                </div>
                <span className="v-tabular text-[11px] font-mono text-muted">
                  {installPct}%
                </span>
              </div>

              <div className="h-[3px] w-full rounded-full bg-surface-alt overflow-hidden">
                <div
                  className="h-full rounded-full transition-all duration-300"
                  style={{
                    width: `${installPct}%`,
                    background:
                      "linear-gradient(90deg, var(--v-accent), var(--v-accent-2))",
                  }}
                />
              </div>

              <div className="flex items-center justify-between gap-2 pt-0.5 text-[11px] text-muted">
                <span className="inline-flex items-center gap-1.5 truncate">
                  <span
                    className="h-2 w-2 rounded-full shrink-0"
                    style={{ backgroundColor: activeThemeAccent }}
                  />
                  <span className="truncate text-text/90">{activeThemeName}</span>
                </span>
                <span className="v-tabular shrink-0 font-mono text-[10.5px]">
                  {managedCount} ger.
                </span>
              </div>
            </div>
          </div>
        )}

        {/* Sidebar bottom mini footer */}
        <div
          className={`flex items-center border-t border-border/70 px-3 py-2 text-[11.5px] ${
            collapsed ? "justify-center" : "justify-between gap-2"
          }`}
        >
          {collapsed ? (
            <button
              type="button"
              onClick={onRequestApply}
              disabled={isApplying}
              className="v-icon-btn h-7 w-7 text-accent"
              title="Aplicar alterações (Ctrl+S)"
              aria-label="Aplicar alterações"
            >
              {isApplying ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <ShieldCheck className="w-4 h-4" />
              )}
            </button>
          ) : (
            <>
              <div className="flex items-center gap-1.5 min-w-0">
                {isDirty ? (
                  <>
                    <span className="text-warning font-medium truncate">
                      Não aplicado
                    </span>
                    <button
                      type="button"
                      onClick={onDiscardChanges}
                      className="v-icon-btn h-6 w-6"
                      title="Descartar alterações não aplicadas"
                      aria-label="Descartar alterações"
                    >
                      <RotateCcw className="w-3 h-3" />
                    </button>
                  </>
                ) : (
                  <span className="inline-flex items-center gap-1.5 text-muted truncate">
                    <Check className="w-3.5 h-3.5 text-success shrink-0" />
                    <span className="truncate">Perfil em dia</span>
                  </span>
                )}
              </div>

              <button
                type="button"
                onClick={onOpenWelcome}
                className="v-icon-btn h-6 w-6"
                title="Abrir Portal de Boas-Vindas"
                aria-label="Abrir Portal de Boas-Vindas"
              >
                <Compass className="w-3.5 h-3.5" />
              </button>
            </>
          )}
        </div>
      </aside>

      {/* Main workspace column */}
      <div className="flex-1 min-w-0 flex flex-col overflow-hidden rounded-2xl border border-border/55 bg-canvas">
        {/* Top Command Toolbar (Prism style) */}
        <header className="h-[52px] shrink-0 px-4 flex items-center justify-between gap-3 border-b border-border/70 bg-surface/40">
          <div className="flex items-center gap-2 min-w-0">
            <button
              type="button"
              onClick={onRequestApply}
              disabled={isApplying}
              className="v-btn-primary h-[32px] inline-flex items-center gap-2 px-3.5 text-[12.5px] shrink-0"
              title="Salvar configuração, regenerar vellum-generated.ps1 e aplicar tema (Ctrl+S)"
            >
              {isApplying ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <ShieldCheck className="w-3.5 h-3.5" />
              )}
              <span>{isApplying ? "Aplicando…" : "Aplicar"}</span>
              {isDirty && !isApplying && (
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{ backgroundColor: "var(--v-bg)" }}
                />
              )}
            </button>

            <span className="h-4 w-px bg-border/80 mx-1 shrink-0" />

            <div className="flex items-center gap-0.5">
              <button
                type="button"
                onClick={onRefreshStatuses}
                disabled={anyToolBusy}
                className="v-icon-btn"
                title="Recarregar status das CLIs"
                aria-label="Recarregar status das CLIs"
              >
                <RefreshCw
                  className={`w-[15px] h-[15px] ${
                    loadingStatuses ? "animate-spin text-accent" : ""
                  }`}
                />
              </button>
              <button
                type="button"
                onClick={onCheckUpdates}
                disabled={anyToolBusy || !providerAvailable}
                className="v-icon-btn"
                title="Verificar atualizações"
                aria-label="Verificar atualizações"
              >
                <ArrowUpCircle
                  className={`w-[15px] h-[15px] ${
                    checkingUpdates ? "animate-pulse text-accent-2" : ""
                  }`}
                />
              </button>
              <button
                type="button"
                onClick={onUpdateAll}
                disabled={anyToolBusy || !providerAvailable || updatesCount === 0}
                className="v-icon-btn"
                title={
                  updatesCount > 0
                    ? `Atualizar tudo (${updatesCount})`
                    : "Nenhuma atualização pendente"
                }
                aria-label="Atualizar tudo"
              >
                <Download
                  className={`w-[15px] h-[15px] ${
                    updatesCount > 0 ? "text-warning" : ""
                  }`}
                />
              </button>

              <span className="h-4 w-px bg-border/70 mx-1 shrink-0 hidden sm:inline-block" />

              <button
                type="button"
                onClick={onClearCache}
                disabled={clearingCache}
                className="v-icon-btn hidden sm:inline-flex"
                title="Limpar cache do perfil PowerShell"
                aria-label="Limpar cache do perfil"
              >
                <Eraser className="w-[15px] h-[15px]" />
              </button>
              <button
                type="button"
                onClick={onOpenBackupsFolder}
                className="v-icon-btn hidden sm:inline-flex"
                title="Abrir pasta de backups"
                aria-label="Abrir pasta de backups"
              >
                <FolderOpen className="w-[15px] h-[15px]" />
              </button>
            </div>
          </div>

          {/* Right search pill -> Command Palette */}
          <button
            type="button"
            onClick={onOpenCommandPalette}
            className="flex items-center gap-2.5 h-[32px] w-[220px] md:w-[270px] px-3 rounded-lg bg-canvas/85 border border-border/80 hover:border-accent/60 text-muted hover:text-text transition-colors text-left shrink-0"
            title="Abrir paleta de comandos (Ctrl+K)"
          >
            <Search className="w-3.5 h-3.5 shrink-0" />
            <span className="text-[12.5px] flex-1 truncate">Buscar…</span>
            <kbd className="v-kbd shrink-0">Ctrl K</kbd>
          </button>
        </header>

        {/* Scrollable page body */}
        <main className="flex-1 min-h-0 overflow-y-auto">
          <div
            className="mx-auto max-w-[1200px] px-6 py-5 v-page-enter"
            key={activeRoute}
          >
            {children}
          </div>
        </main>

        {/* Thin bottom status bar (Prism style) */}
        <footer className="h-[28px] shrink-0 px-4 flex items-center justify-between gap-4 border-t border-border/70 bg-surface/35 text-[11px] text-muted select-none">
          <div className="flex items-center gap-3 min-w-0 v-tabular">
            <span className="truncate">
              Instaladas: <strong className="text-text font-medium">{installedCount}</strong>
              {" · "}Atualizações:{" "}
              <strong
                className={`font-medium ${
                  updatesCount > 0 ? "text-warning" : "text-text"
                }`}
              >
                {updatesCount}
              </strong>
            </span>
            <span className="hidden sm:inline text-border">|</span>
            <span className="hidden sm:inline truncate">
              Motor:{" "}
              <strong className="text-text font-medium">
                {activeProvider?.display_name ?? activeProviderId}
              </strong>
            </span>
          </div>

          <div className="flex items-center gap-3 shrink-0 v-tabular">
            <span className="hidden md:inline-flex items-center gap-1.5">
              <span
                className="h-1.5 w-1.5 rounded-full"
                style={{ backgroundColor: activeThemeAccent }}
              />
              {activeThemeName}
            </span>
            <span className="hidden md:inline text-border">|</span>
            <span className="font-mono text-muted/90">v{appVersion}</span>
          </div>
        </footer>
      </div>

      {/* Modal de confirmação de migração de perfil legado */}
      <Modal
        open={showLegacyModal}
        onClose={onCloseLegacyModal}
        title="Perfil PowerShell existente detectado"
        subtitle="Escolha como integrar o Vellum com segurança"
        maxWidthClass="max-w-[520px]"
        leading={
          <div className="v-tint-warning border p-2 rounded-xl shrink-0">
            <AlertTriangle className="w-5 h-5" />
          </div>
        }
        footer={
          <button
            type="button"
            onClick={onCloseLegacyModal}
            className="v-btn-secondary px-3.5 py-2 text-[13px]"
          >
            Cancelar
          </button>
        }
      >
        <div className="space-y-3 text-[13px] leading-relaxed text-text">
          <p className="text-muted">
            Seu arquivo{" "}
            <code className="font-mono text-[12px] text-accent-2 bg-canvas px-1.5 py-0.5 rounded border border-border">
              Microsoft.PowerShell_profile.ps1
            </code>{" "}
            possui conteúdo manual ({inspection?.line_count ?? 0} linhas) e ainda
            não usa o loader gerenciado do Vellum. Um{" "}
            <strong className="text-text">backup automático</strong> será criado
            antes de qualquer alteração.
          </p>

          <div className="grid grid-cols-1 gap-2.5 pt-1">
            <button
              type="button"
              onClick={() => onConfirmLegacyApply(true)}
              className="text-left rounded-xl border border-border bg-canvas hover:border-accent p-3.5 transition-colors"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold text-text">
                  Substituir pelo loader limpo (recomendado)
                </span>
                <span className="v-tint-accent border rounded-full px-2 py-0.5 text-[10.5px] font-medium">
                  Mais limpo
                </span>
              </div>
              <p className="text-[12px] text-muted mt-1">
                Faz backup do perfil atual e deixa apenas 1 linha carregando{" "}
                <code className="font-mono text-[11px]">vellum-generated.ps1</code>,
                evitando aliases e inicializações duplicadas.
              </p>
            </button>

            <button
              type="button"
              onClick={() => onConfirmLegacyApply(false)}
              className="text-left rounded-xl border border-border bg-canvas hover:border-accent-2 p-3.5 transition-colors"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold text-text">
                  Preservar conteúdo atual e anexar loader
                </span>
                <span className="text-[11px] text-muted">Conservador</span>
              </div>
              <p className="text-[12px] text-muted mt-1">
                Mantém suas linhas existentes e adiciona a linha do Vellum ao final.
                Pode causar duplicação caso você já tenha configurado os mesmos aliases.
              </p>
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
};
