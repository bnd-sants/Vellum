import React, { useEffect, useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowUpCircle,
  CheckCircle2,
  Download,
  ExternalLink,
  HardDrive,
  Loader2,
  Lock,
  RefreshCw,
  Search,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";
import type {
  ExternalToolInfo,
  ProviderInfo,
  ToolSpec,
  ToolStatus,
} from "../lib/types";

interface ToolsPageProps {
  providers: ProviderInfo[];
  activeProviderId: string;
  onSelectProvider: (providerId: string) => void;
  catalog: ToolSpec[];
  externalTools: ExternalToolInfo[];
  statuses: ToolStatus[];
  loadingStatuses: boolean;
  checkingUpdates: boolean;
  updatingAll: boolean;
  busyToolId: string | null;
  onRefreshStatuses: () => void;
  onCheckUpdates: () => void;
  onInstallTool: (toolId: string) => void;
  onUpdateTool: (toolId: string) => void;
  onUpdateAll: () => void;
  onUninstallTool: (toolId: string) => void;
}

type StatusFilter = "all" | "installed" | "updates" | "missing";

export const ToolsPage: React.FC<ToolsPageProps> = ({
  providers,
  activeProviderId,
  onSelectProvider,
  catalog,
  externalTools,
  statuses,
  loadingStatuses,
  checkingUpdates,
  updatingAll,
  busyToolId,
  onRefreshStatuses,
  onCheckUpdates,
  onInstallTool,
  onUpdateTool,
  onUninstallTool,
  onUpdateAll,
}) => {
  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [categoryFilter, setCategoryFilter] = useState<string>("Todas");
  const [confirmUninstall, setConfirmUninstall] = useState<ToolSpec | null>(null);

  useEffect(() => {
    if (!confirmUninstall) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setConfirmUninstall(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [confirmUninstall]);

  const statusMap = useMemo(() => {
    const map = new Map<string, ToolStatus>();
    for (const s of statuses) map.set(s.id, s);
    return map;
  }, [statuses]);

  const categories = useMemo(() => {
    const set = new Set<string>(catalog.map((t) => t.category));
    return ["Todas", ...Array.from(set).sort((a, b) => a.localeCompare(b, "pt-BR"))];
  }, [catalog]);

  const counts = useMemo(() => {
    let installed = 0;
    let updates = 0;
    let missing = 0;
    for (const tool of catalog) {
      const st = statusMap.get(tool.id);
      if (st?.installed) {
        installed += 1;
        if (st.update_available) updates += 1;
      } else {
        missing += 1;
      }
    }
    return { total: catalog.length, installed, updates, missing };
  }, [catalog, statusMap]);

  const filteredTools = useMemo(() => {
    const q = query.trim().toLowerCase();
    return catalog.filter((tool) => {
      const st = statusMap.get(tool.id);
      if (categoryFilter !== "Todas" && tool.category !== categoryFilter) {
        return false;
      }
      if (statusFilter === "installed" && !st?.installed) return false;
      if (statusFilter === "updates" && !st?.update_available) return false;
      if (statusFilter === "missing" && st?.installed) return false;

      if (!q) return true;
      return (
        tool.display_name.toLowerCase().includes(q) ||
        tool.description.toLowerCase().includes(q) ||
        tool.binary_name.toLowerCase().includes(q) ||
        tool.category.toLowerCase().includes(q) ||
        tool.scoop_bucket.toLowerCase().includes(q)
      );
    });
  }, [catalog, statusMap, query, statusFilter, categoryFilter]);

  const activeProvider = providers.find((p) => p.id === activeProviderId);
  const providerAvailable = activeProvider?.available ?? false;
  const anyBusy = loadingStatuses || checkingUpdates || updatingAll || busyToolId !== null;

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[24px] font-bold tracking-tight text-text">
            Ferramentas CLI
          </h2>
          <p className="mt-1 text-[13.5px] text-muted">
            Instale, atualize e monitore as ferramentas gerenciadas do seu terminal.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={onRefreshStatuses}
            disabled={anyBusy}
            className="v-btn-secondary flex items-center gap-2 px-3 py-2 text-[13px]"
            title="Recarregar status local"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loadingStatuses ? "animate-spin" : ""}`} />
            <span>Recarregar</span>
          </button>

          <button
            type="button"
            onClick={onCheckUpdates}
            disabled={anyBusy || !providerAvailable}
            className="v-btn-secondary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {checkingUpdates ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <ArrowUpCircle className="w-3.5 h-3.5 text-accent-2" />
            )}
            <span>Verificar atualizações</span>
          </button>

          <button
            type="button"
            onClick={onUpdateAll}
            disabled={anyBusy || !providerAvailable || counts.updates === 0}
            className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {updatingAll ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Download className="w-3.5 h-3.5" />
            )}
            <span>
              Atualizar tudo{counts.updates > 0 ? ` (${counts.updates})` : ""}
            </span>
          </button>
        </div>
      </header>

      {/* Provider Switcher */}
      <section className="grid grid-cols-1 md:grid-cols-2 gap-3">
        {providers.map((provider) => {
          const isSelected = provider.id === activeProviderId;
          const isComingSoon = !provider.available && provider.id === "github";
          return (
            <button
              key={provider.id}
              type="button"
              onClick={() => onSelectProvider(provider.id)}
              className="v-card p-3.5 text-left transition-all"
              style={
                isSelected
                  ? {
                      borderColor: "var(--v-accent)",
                      boxShadow:
                        "0 0 0 1px color-mix(in srgb, var(--v-accent) 40%, transparent)",
                    }
                  : undefined
              }
            >
              <div className="flex items-start justify-between gap-2">
                <div className="flex items-center gap-2">
                  <HardDrive
                    className={`w-4 h-4 ${isSelected ? "text-accent" : "text-muted"}`}
                  />
                  <span className="text-[14px] font-semibold text-text">
                    {provider.display_name}
                  </span>
                </div>
                {provider.available ? (
                  <span className="v-tint-success border rounded-full px-2 py-0.5 text-[10.5px] font-medium">
                    Disponível
                  </span>
                ) : (
                  <span className="v-tint-warning border rounded-full px-2 py-0.5 text-[10.5px] font-medium">
                    {isComingSoon ? "Em breve (v2)" : "Indisponível"}
                  </span>
                )}
              </div>
              <p className="mt-1.5 text-[12px] text-muted leading-relaxed">
                {provider.description}
              </p>
              <div className="mt-2.5 flex flex-wrap gap-1.5">
                {provider.capabilities.can_install && (
                  <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-canvas border border-border text-muted">
                    Instalar
                  </span>
                )}
                {provider.capabilities.can_update && (
                  <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-canvas border border-border text-muted">
                    Atualizar
                  </span>
                )}
                {provider.capabilities.supports_parallel_download && (
                  <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-canvas border border-border text-accent-2">
                    Download paralelo
                  </span>
                )}
                {provider.capabilities.supports_sha256_verify && (
                  <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-canvas border border-border text-accent">
                    SHA-256
                  </span>
                )}
              </div>
            </button>
          );
        })}
      </section>

      {/* Summary metrics + Search / Filters */}
      <section className="v-card p-3.5 space-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative flex-1 min-w-[220px]">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted pointer-events-none" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar ferramenta, binário, bucket…"
              className="v-input w-full pl-9 pr-8 py-2 text-[13px]"
            />
            {query && (
              <button
                type="button"
                onClick={() => setQuery("")}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted hover:text-text"
                aria-label="Limpar busca"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-1 bg-canvas border border-border rounded-xl p-1">
            {(
              [
                { id: "all", label: `Todas (${counts.total})` },
                { id: "installed", label: `Instaladas (${counts.installed})` },
                { id: "updates", label: `Atualizações (${counts.updates})` },
                { id: "missing", label: `Ausentes (${counts.missing})` },
              ] as const
            ).map((tab) => {
              const active = statusFilter === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setStatusFilter(tab.id)}
                  className={`px-2.5 py-1 rounded-lg text-[12px] font-medium transition-colors ${
                    active
                      ? "bg-surface-alt text-text"
                      : "text-muted hover:text-text"
                  }`}
                >
                  {tab.label}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {categories.map((cat) => {
            const active = categoryFilter === cat;
            return (
              <button
                key={cat}
                type="button"
                onClick={() => setCategoryFilter(cat)}
                className={`px-2.5 py-1 rounded-full text-[11.5px] border transition-colors ${
                  active
                    ? "v-tint-accent font-medium"
                    : "bg-canvas border-border text-muted hover:text-text"
                }`}
              >
                {cat}
              </button>
            );
          })}
        </div>
      </section>

      {/* Unavailable provider notice */}
      {activeProvider && !activeProvider.available && (
        <div className="v-tint-warning border rounded-xl p-3.5 flex items-start gap-3 text-[13px]">
          <ShieldAlert className="w-4 h-4 shrink-0 mt-0.5" />
          <div>
            <p className="font-semibold">
              {activeProvider.display_name} ainda não está disponível para operações
            </p>
            <p className="text-[12px] opacity-90 mt-0.5">
              O catálogo continua visível abaixo. Selecione o provider{" "}
              <strong>Scoop</strong> para instalar, atualizar ou remover ferramentas agora.
            </p>
          </div>
        </div>
      )}

      {/* Managed tools grid */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-[14px] font-semibold text-text">
            Catálogo gerenciado ({filteredTools.length})
          </h3>
          {loadingStatuses && (
            <span className="flex items-center gap-1.5 text-[12px] text-muted">
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
              Consultando status…
            </span>
          )}
        </div>

        {filteredTools.length === 0 ? (
          <div className="v-card p-8 text-center text-[13px] text-muted">
            Nenhuma ferramenta encontrada com os filtros atuais.
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
            {filteredTools.map((tool) => {
              const st = statusMap.get(tool.id);
              const isInstalled = st?.installed ?? false;
              const hasUpdate = st?.update_available ?? false;
              const isBusy = busyToolId === tool.id || updatingAll;

              return (
                <article
                  key={tool.id}
                  className="v-card p-4 flex flex-col justify-between gap-3 hover:border-accent transition-colors"
                >
                  <div className="space-y-2">
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <h4 className="text-[15px] font-semibold text-text leading-tight">
                            {tool.display_name}
                          </h4>
                          <code className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-canvas border border-border text-accent-2">
                            {tool.binary_name}
                          </code>
                          <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-surface-alt text-muted">
                            {tool.category}
                          </span>
                        </div>
                        <p className="mt-1 text-[12.5px] text-muted leading-relaxed">
                          {tool.description}
                        </p>
                      </div>

                      {isInstalled ? (
                        hasUpdate ? (
                          <span className="v-tint-warning border rounded-full px-2 py-0.5 text-[10.5px] font-medium shrink-0">
                            Atualização
                          </span>
                        ) : (
                          <span className="v-tint-success border rounded-full px-2 py-0.5 text-[10.5px] font-medium shrink-0 flex items-center gap-1">
                            <CheckCircle2 className="w-3 h-3" />
                            Instalada
                          </span>
                        )
                      ) : (
                        <span className="rounded-full px-2 py-0.5 text-[10.5px] font-medium bg-canvas border border-border text-muted shrink-0">
                          Ausente
                        </span>
                      )}
                    </div>

                    {/* Meta row */}
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] font-mono text-muted">
                      <span>
                        origem:{" "}
                        <strong className="text-text font-normal">
                          {st?.source ?? (activeProviderId === "scoop" ? tool.scoop_bucket : activeProviderId)}
                        </strong>
                      </span>
                      <span>
                        instalada:{" "}
                        <strong className="text-text font-normal">
                          {st?.installed_version ?? "—"}
                        </strong>
                      </span>
                      {st?.available_version && (
                        <span>
                          disponível:{" "}
                          <strong
                            className={`font-normal ${
                              hasUpdate ? "text-warning" : "text-text"
                            }`}
                          >
                            {st.available_version}
                          </strong>
                        </span>
                      )}
                    </div>
                  </div>

                  {/* Actions */}
                  <div className="flex items-center justify-between gap-2 pt-2 border-t border-border">
                    <button
                      type="button"
                      onClick={() => {
                        if (/^https?:\/\//i.test(tool.homepage)) {
                          void openUrl(tool.homepage);
                        }
                      }}
                      className="inline-flex items-center gap-1 text-[11.5px] text-muted hover:text-accent-2 transition-colors truncate"
                      title={`Abrir ${tool.homepage} no navegador`}
                    >
                      <ExternalLink className="w-3 h-3 shrink-0" />
                      <span className="truncate">{tool.github_repo}</span>
                    </button>

                    <div className="flex items-center gap-1.5 shrink-0">
                      {!isInstalled ? (
                        <button
                          type="button"
                          onClick={() => onInstallTool(tool.id)}
                          disabled={isBusy || !providerAvailable || !activeProvider?.capabilities.can_install}
                          className="v-btn-primary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                        >
                          {busyToolId === tool.id ? (
                            <Loader2 className="w-3.5 h-3.5 animate-spin" />
                          ) : (
                            <Download className="w-3.5 h-3.5" />
                          )}
                          <span>Instalar</span>
                        </button>
                      ) : (
                        <>
                          {hasUpdate && (
                            <button
                              type="button"
                              onClick={() => onUpdateTool(tool.id)}
                              disabled={
                                isBusy ||
                                !providerAvailable ||
                                !activeProvider?.capabilities.can_update
                              }
                              className="v-btn-primary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                            >
                              {busyToolId === tool.id ? (
                                <Loader2 className="w-3.5 h-3.5 animate-spin" />
                              ) : (
                                <ArrowUpCircle className="w-3.5 h-3.5" />
                              )}
                              <span>Atualizar</span>
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => setConfirmUninstall(tool)}
                            disabled={
                              isBusy ||
                              !providerAvailable ||
                              !activeProvider?.capabilities.can_uninstall
                            }
                            className="v-btn-danger flex items-center gap-1.5 px-2.5 py-1.5 text-[12px]"
                            title={`Remover ${tool.display_name}`}
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                            <span>Remover</span>
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      {/* External read-only tools */}
      <section className="space-y-3 pt-2">
        <div className="flex items-center gap-2">
          <Lock className="w-4 h-4 text-muted" />
          <h3 className="text-[14px] font-semibold text-text">
            Ferramentas externas — Somente leitura ({externalTools.length})
          </h3>
        </div>
        <p className="text-[12.5px] text-muted">
          Instaladas fora do Scoop. O Vellum ignora estes itens nas operações de pacote para evitar conflitos.
        </p>

        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
          {externalTools.map((ext) => (
            <div
              key={ext.id}
              className="rounded-xl border border-border bg-surface p-3.5 opacity-90"
            >
              <div className="flex items-start justify-between gap-2">
                <h4 className="text-[13.5px] font-semibold text-text">
                  {ext.display_name}
                </h4>
                <span className="text-[10px] px-1.5 py-0.5 rounded bg-canvas border border-border text-muted shrink-0">
                  Somente leitura
                </span>
              </div>
              <p className="mt-1 text-[12px] text-muted">{ext.description}</p>
              <div className="mt-2 pt-2 border-t border-border space-y-1 text-[11px]">
                <div className="text-muted">
                  Origem: <span className="text-text">{ext.managed_by}</span>
                </div>
                <p className="text-muted leading-relaxed">{ext.reason}</p>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Uninstall confirmation modal */}
      {confirmUninstall && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 v-backdrop"
          role="dialog"
          aria-modal="true"
        >
          <div className="v-card w-full max-w-[420px] p-5 shadow-2xl space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h3 className="text-[16px] font-semibold text-text">
                  Remover {confirmUninstall.display_name}?
                </h3>
                <p className="mt-1 text-[12.5px] text-muted leading-relaxed">
                  Isso executará a desinstalação via{" "}
                  <strong>{activeProvider?.display_name ?? activeProviderId}</strong> e
                  removerá a ferramenta da lista gerenciada.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setConfirmUninstall(null)}
                className="p-1 rounded text-muted hover:text-text"
                aria-label="Fechar"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmUninstall(null)}
                className="v-btn-secondary px-3.5 py-2 text-[13px]"
              >
                Cancelar
              </button>
              <button
                type="button"
                onClick={() => {
                  const id = confirmUninstall.id;
                  setConfirmUninstall(null);
                  onUninstallTool(id);
                }}
                className="v-btn-danger px-3.5 py-2 text-[13px] font-semibold"
              >
                Confirmar remoção
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
