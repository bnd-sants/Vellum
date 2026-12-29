import React, { useEffect } from "react";
import {
  Activity,
  AlertTriangle,
  Archive,
  BookOpen,
  Check,
  FileCode2,
  Loader2,
  Palette,
  RotateCcw,
  ShieldCheck,
  TerminalSquare,
  Wrench,
  X,
} from "lucide-react";
import type { AppRoute, ProfileInspection } from "../lib/types";

interface LayoutProps {
  activeRoute: AppRoute;
  onNavigate: (route: AppRoute) => void;
  isDirty: boolean;
  isApplying: boolean;
  onRequestApply: () => void;
  onDiscardChanges: () => void;
  activeThemeName: string;
  managedCount: number;
  updatesCount: number;
  inspection: ProfileInspection | null;
  showLegacyModal: boolean;
  onCloseLegacyModal: () => void;
  onConfirmLegacyApply: (migrateReplace: boolean) => void;
  children: React.ReactNode;
}

const NAV_ITEMS: Array<{
  id: AppRoute;
  label: string;
  subtitle: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  { id: "tools", label: "Ferramentas", subtitle: "Pacotes CLI", icon: Wrench },
  { id: "profile", label: "Perfil", subtitle: "PowerShell", icon: FileCode2 },
  { id: "themes", label: "Temas", subtitle: "Paleta unificada", icon: Palette },
  { id: "cheatsheet", label: "Colinha", subtitle: "Atalhos & ajuda", icon: BookOpen },
  { id: "backup", label: "Backup", subtitle: "Exportar & restaurar", icon: Archive },
  { id: "diagnostics", label: "Diagnóstico", subtitle: "PATH & módulos", icon: Activity },
];

export const Layout: React.FC<LayoutProps> = ({
  activeRoute,
  onNavigate,
  isDirty,
  isApplying,
  onRequestApply,
  onDiscardChanges,
  activeThemeName,
  managedCount,
  updatesCount,
  inspection,
  showLegacyModal,
  onCloseLegacyModal,
  onConfirmLegacyApply,
  children,
}) => {
  useEffect(() => {
    if (!showLegacyModal) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCloseLegacyModal();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showLegacyModal, onCloseLegacyModal]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-canvas text-text">
      {/* Sidebar fixa */}
      <aside className="v-sidebar flex flex-col w-[224px] shrink-0 border-r border-border bg-surface select-none">
        {/* Brand */}
        <div className="px-4 pt-5 pb-4 border-b border-border">
          <div className="flex items-center gap-3">
            <div
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border"
              style={{
                background:
                  "linear-gradient(135deg, color-mix(in srgb, var(--v-accent) 26%, var(--v-surface-alt)), color-mix(in srgb, var(--v-accent-2) 22%, var(--v-surface-alt)))",
                borderColor: "color-mix(in srgb, var(--v-accent) 45%, var(--v-border))",
              }}
            >
              <TerminalSquare className="w-[18px] h-[18px] text-accent" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <h1 className="text-[16px] font-bold tracking-tight text-text leading-none">
                  Vellum
                </h1>
                <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-canvas border border-border text-muted">
                  MVP
                </span>
              </div>
              <p className="mt-1 text-[11.5px] text-muted truncate">
                PowerShell Hub
              </p>
            </div>
          </div>
        </div>

        {/* Navigation */}
        <nav className="flex-1 px-2.5 py-3 flex flex-col gap-1 overflow-y-auto" aria-label="Navegação principal">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = activeRoute === item.id;
            const showUpdateBadge = item.id === "tools" && updatesCount > 0;

            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onNavigate(item.id)}
                className={`group relative flex items-center gap-3 rounded-xl px-3 py-2.5 text-left transition-all duration-150 ${
                  active
                    ? "text-text font-semibold"
                    : "text-muted hover:text-text hover:bg-surface-alt"
                }`}
                style={
                  active
                    ? {
                        backgroundColor:
                          "color-mix(in srgb, var(--v-accent) 14%, var(--v-surface-alt))",
                        boxShadow:
                          "inset 0 0 0 1px color-mix(in srgb, var(--v-accent) 36%, transparent)",
                      }
                    : undefined
                }
              >
                {active && (
                  <span
                    className="absolute left-0 top-2.5 bottom-2.5 w-[3px] rounded-r-full"
                    style={{ backgroundColor: "var(--v-accent)" }}
                  />
                )}
                <span
                  className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg transition-colors"
                  style={{
                    color: active ? "var(--v-accent)" : undefined,
                  }}
                >
                  <Icon className="w-[17px] h-[17px]" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13.5px] leading-tight truncate">
                      {item.label}
                    </span>
                    {showUpdateBadge && (
                      <span className="v-tint-warning border rounded-full px-1.5 py-0.5 text-[10px] font-mono font-semibold leading-none">
                        {updatesCount}
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-muted truncate mt-0.5">
                    {item.subtitle}
                  </p>
                </div>
              </button>
            );
          })}
        </nav>

        {/* Bottom Status + Apply CTA */}
        <div className="p-3 border-t border-border flex flex-col gap-2.5">
          {/* Quick meta summary */}
          <div className="rounded-xl bg-canvas border border-border px-3 py-2 text-[11.5px] flex flex-col gap-1">
            <div className="flex items-center justify-between gap-2">
              <span className="text-muted">Tema</span>
              <span className="text-text font-medium truncate max-w-[116px]">
                {activeThemeName}
              </span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="text-muted">Gerenciadas</span>
              <span className="font-mono text-accent-2 font-medium">
                {managedCount}
              </span>
            </div>
          </div>

          {/* Dirty indicator */}
          {isDirty ? (
            <div className="v-tint-warning border rounded-lg px-2.5 py-1.5 flex items-center justify-between gap-2 text-[11.5px]">
              <span className="flex items-center gap-1.5 font-medium truncate">
                <span
                  className="h-2 w-2 rounded-full shrink-0"
                  style={{ backgroundColor: "var(--v-warning)" }}
                />
                Alterações pendentes
              </span>
              <button
                type="button"
                onClick={onDiscardChanges}
                className="text-muted hover:text-text transition-colors shrink-0"
                title="Descartar alterações não aplicadas"
                aria-label="Descartar alterações"
              >
                <RotateCcw className="w-3.5 h-3.5" />
              </button>
            </div>
          ) : (
            <div className="flex items-center gap-1.5 px-1 text-[11.5px] text-muted">
              <Check className="w-3.5 h-3.5 text-success shrink-0" />
              <span>Tudo sincronizado</span>
            </div>
          )}

          {/* Global Apply button */}
          <button
            type="button"
            onClick={onRequestApply}
            disabled={isApplying}
            className="v-btn-primary w-full flex items-center justify-center gap-2 px-3 py-2.5 text-[13.5px]"
            title="Salvar configuração, regenerar vellum-generated.ps1 e aplicar tema (Ctrl+S)"
          >
            {isApplying ? (
              <>
                <Loader2 className="w-4 h-4 animate-spin" />
                <span>Aplicando…</span>
              </>
            ) : (
              <>
                <ShieldCheck className="w-4 h-4" />
                <span>Aplicar</span>
                <kbd className="ml-auto font-mono text-[10px] px-1.5 py-0.5 rounded opacity-75 border border-current">
                  Ctrl+S
                </kbd>
              </>
            )}
          </button>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 min-w-0 h-full overflow-y-auto bg-canvas">
        <div className="mx-auto max-w-[1160px] px-6 py-6 v-page-enter" key={activeRoute}>
          {children}
        </div>
      </main>

      {/* Modal de confirmação de migração de perfil legado */}
      {showLegacyModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 v-backdrop"
          role="dialog"
          aria-modal="true"
          aria-labelledby="legacy-modal-title"
        >
          <div className="v-card w-full max-w-[520px] shadow-2xl overflow-hidden">
            <div className="flex items-start justify-between gap-3 px-5 pt-5 pb-3 border-b border-border">
              <div className="flex items-center gap-2.5">
                <div className="v-tint-warning border p-2 rounded-xl">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div>
                  <h2
                    id="legacy-modal-title"
                    className="text-[16px] font-semibold text-text"
                  >
                    Perfil PowerShell existente detectado
                  </h2>
                  <p className="text-[12px] text-muted mt-0.5">
                    Escolha como integrar o Vellum com segurança
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={onCloseLegacyModal}
                className="p-1 rounded-lg text-muted hover:text-text hover:bg-surface-alt transition-colors"
                aria-label="Fechar modal"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="px-5 py-4 space-y-3 text-[13px] leading-relaxed text-text">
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

            <div className="px-5 py-3 bg-canvas border-t border-border flex justify-end">
              <button
                type="button"
                onClick={onCloseLegacyModal}
                className="v-btn-secondary px-3.5 py-2 text-[13px]"
              >
                Cancelar
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
