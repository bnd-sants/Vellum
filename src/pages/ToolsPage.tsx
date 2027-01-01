import React, { useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowUpCircle,
  Bot,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Download,
  ExternalLink,
  HardDrive,
  LayoutGrid,
  List,
  Loader2,
  Lock,
  Play,
  Search,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";
import { Modal } from "../components/Modal";
import { getToolDemo } from "../lib/toolDemos";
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
  installingAiKit: boolean;
  busyToolId: string | null;
  onRefreshStatuses: () => void;
  onCheckUpdates: () => void;
  onInstallTool: (toolId: string) => void;
  onUpdateTool: (toolId: string) => void;
  onUpdateAll: () => void;
  onInstallAiKit: () => void;
  onUninstallTool: (toolId: string) => void;
  onPreviewTool: (tool: ToolSpec) => void;
}

type StatusFilter = "all" | "ai" | "installed" | "updates" | "missing";
type ViewMode = "list" | "grid";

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
  installingAiKit,
  busyToolId,
  onInstallTool,
  onUpdateTool,
  onUninstallTool,
  onUpdateAll,
  onInstallAiKit,
  onPreviewTool,
}) => {
  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [categoryFilter, setCategoryFilter] = useState<string>("Todas");
  const [viewMode, setViewMode] = useState<ViewMode>("list");
  const [showExternal, setShowExternal] = useState(false);
  const [confirmUninstall, setConfirmUninstall] = useState<ToolSpec | null>(null);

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
    let aiTotal = 0;
    let aiMissing = 0;
    for (const tool of catalog) {
      const st = statusMap.get(tool.id);
      if (tool.ai_recommended) {
        aiTotal += 1;
        if (!st?.installed) aiMissing += 1;
      }
      if (st?.installed) {
        installed += 1;
        if (st.update_available) updates += 1;
      } else {
        missing += 1;
      }
    }
    return { total: catalog.length, installed, updates, missing, aiTotal, aiMissing };
  }, [catalog, statusMap]);

  const filteredTools = useMemo(() => {
    const q = query.trim().toLowerCase();
    return catalog.filter((tool) => {
      const st = statusMap.get(tool.id);
      if (categoryFilter !== "Todas" && tool.category !== categoryFilter) {
        return false;
      }
      if (statusFilter === "ai" && !tool.ai_recommended) return false;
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
  const anyBusy =
    loadingStatuses ||
    checkingUpdates ||
    updatingAll ||
    installingAiKit ||
    busyToolId !== null;

  return (
    <div className="space-y-5">
      {/* Prism-inspired Page Title + Segmented Tabs + View Toggle */}
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[22px] font-bold tracking-tight text-text leading-tight">
            Ferramentas CLI
          </h2>
          <p className="mt-1 text-[12.5px] text-muted v-tabular">
            {counts.total} no catálogo · {counts.installed} instalada(s)
            {counts.updates > 0 ? ` · ${counts.updates} atualização(ões)` : ""}
            {" · "}clique em <strong className="text-text/90 font-medium">Demo</strong> para ver cada ferramenta em ação
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="v-segmented">
            {(
              [
                { id: "all", label: "Todas", count: counts.total },
                { id: "ai", label: "Kit IA", count: counts.aiTotal },
                { id: "installed", label: "Instaladas", count: counts.installed },
                { id: "updates", label: "Atualizações", count: counts.updates },
                { id: "missing", label: "Ausentes", count: counts.missing },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                data-active={statusFilter === tab.id}
                onClick={() => setStatusFilter(tab.id)}
                className="v-segmented-item"
              >
                <span>{tab.label}</span>
                <span
                  className={`v-tabular font-mono text-[11px] ${
                    tab.id === "updates" && tab.count > 0
                      ? "text-warning font-semibold"
                      : statusFilter === tab.id
                        ? "text-accent"
                        : "text-muted/80"
                  }`}
                >
                  {tab.count}
                </span>
              </button>
            ))}
          </div>

          <div className="v-segmented">
            <button
              type="button"
              data-active={viewMode === "grid"}
              onClick={() => setViewMode("grid")}
              className="v-segmented-item px-2"
              title="Visualização em cards"
              aria-label="Visualização em cards"
            >
              <LayoutGrid className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              data-active={viewMode === "list"}
              onClick={() => setViewMode("list")}
              className="v-segmented-item px-2"
              title="Visualização em tabela"
              aria-label="Visualização em tabela"
            >
              <List className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </header>

      {/* Compact Provider Strip + Inline Filter/Search */}
      <section className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          {providers.map((provider) => {
            const isSelected = provider.id === activeProviderId;
            return (
              <button
                key={provider.id}
                type="button"
                onClick={() => onSelectProvider(provider.id)}
                className="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl border text-[12px] transition-all"
                style={
                  isSelected
                    ? {
                        backgroundColor:
                          "color-mix(in srgb, var(--v-accent) 14%, var(--v-surface))",
                        borderColor:
                          "color-mix(in srgb, var(--v-accent) 55%, transparent)",
                        color: "var(--v-fg)",
                      }
                    : {
                        backgroundColor: "var(--v-surface)",
                        borderColor:
                          "color-mix(in srgb, var(--v-border) 70%, transparent)",
                        color: "var(--v-muted)",
                      }
                }
                title={provider.description}
              >
                <HardDrive
                  className={`w-3.5 h-3.5 ${isSelected ? "text-accent" : ""}`}
                />
                <span className="font-medium">{provider.display_name}</span>
                {provider.capabilities.supports_parallel_download && (
                  <span className="v-tint-accent-2 border rounded px-1 py-0.2 text-[9.5px] font-mono">
                    SHA-256
                  </span>
                )}
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{
                    backgroundColor: provider.available
                      ? "var(--v-success)"
                      : "var(--v-warning)",
                  }}
                />
              </button>
            );
          })}

          {counts.aiMissing > 0 && providerAvailable && (
            <button
              type="button"
              onClick={onInstallAiKit}
              disabled={anyBusy || !activeProvider?.capabilities.can_install}
              className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] border-accent/45"
              title="Instalar todas as ferramentas recomendadas do Kit IA que ainda estão ausentes"
            >
              {installingAiKit ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin text-accent" />
              ) : (
                <Bot className="w-3.5 h-3.5 text-accent" />
              )}
              <span>
                {installingAiKit
                  ? "Instalando Kit IA…"
                  : `Instalar Kit IA (+${counts.aiMissing})`}
              </span>
            </button>
          )}

          {counts.updates > 0 && providerAvailable && (
            <button
              type="button"
              onClick={onUpdateAll}
              disabled={anyBusy}
              className="v-btn-primary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
            >
              {updatingAll ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Download className="w-3.5 h-3.5" />
              )}
              <span>Atualizar tudo ({counts.updates})</span>
            </button>
          )}
        </div>

        <div className="relative w-full sm:w-[240px]">
          <Search className="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-muted pointer-events-none" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filtrar ferramentas…"
            className="v-input w-full pl-8 pr-7 py-1.5 text-[12.5px]"
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery("")}
              className="absolute right-2 top-1/2 -translate-y-1/2 text-muted hover:text-text"
              aria-label="Limpar busca"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </section>

      {/* Category pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        {categories.map((cat) => {
          const active = categoryFilter === cat;
          return (
            <button
              key={cat}
              type="button"
              onClick={() => setCategoryFilter(cat)}
              className={`px-2.5 py-1 rounded-full text-[11px] border transition-colors ${
                active
                  ? "v-tint-accent font-medium"
                  : "bg-surface/60 border-border/70 text-muted hover:text-text"
              }`}
            >
              {cat}
            </button>
          );
        })}
        {loadingStatuses && (
          <span className="ml-auto inline-flex items-center gap-1.5 text-[11.5px] text-muted">
            <Loader2 className="w-3 h-3 animate-spin text-accent" />
            Atualizando status…
          </span>
        )}
      </div>

      {/* Unavailable provider notice */}
      {activeProvider && !activeProvider.available && (
        <div className="v-tint-warning border rounded-xl p-3.5 flex items-start gap-3 text-[12.5px]">
          <ShieldAlert className="w-4 h-4 shrink-0 mt-0.5" />
          <div>
            <p className="font-semibold">
              {activeProvider.display_name} não está disponível nesta máquina
            </p>
            <p className="text-[12px] opacity-90 mt-0.5">
              Alterne para <strong>GitHub Releases</strong> (motor próprio, zero dependência) ou instale o Scoop.
            </p>
          </div>
        </div>
      )}

      {/* Main list / grid */}
      {filteredTools.length === 0 ? (
        <div className="v-card p-10 text-center space-y-2">
          <p className="text-[13.5px] font-medium text-text">
            Nenhuma ferramenta encontrada
          </p>
          <p className="text-[12.5px] text-muted">
            Tente limpar a busca ou escolher outra categoria acima.
          </p>
        </div>
      ) : viewMode === "list" ? (
        /* Prism-inspired sleek table view */
        <section className="v-card overflow-hidden">
          <div className="hidden md:grid grid-cols-[minmax(0,2.2fr)_92px_124px_104px_168px] gap-3 px-4 py-2.5 border-b border-border/70 text-[11.5px] font-medium text-muted bg-surface/50">
            <span>Ferramenta</span>
            <span>Binário</span>
            <span>Status</span>
            <span>Versão</span>
            <span className="text-right">Ações</span>
          </div>

          <div className="divide-y divide-border/55">
            {filteredTools.map((tool) => {
              const st = statusMap.get(tool.id);
              const isInstalled = st?.installed ?? false;
              const hasUpdate = st?.update_available ?? false;
              const isBusy = busyToolId === tool.id || updatingAll;
              const hasDemo = getToolDemo(tool.id) !== null;

              return (
                <div
                  key={tool.id}
                  className="group grid grid-cols-1 md:grid-cols-[minmax(0,2.2fr)_92px_124px_104px_168px] gap-3 items-center px-4 py-3 hover:bg-surface-alt/35 transition-colors"
                >
                  {/* Name + icon tile + description */}
                  <div className="flex items-center gap-3 min-w-0">
                    <button
                      type="button"
                      onClick={() => onPreviewTool(tool)}
                      className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-colors group-hover:border-accent/55"
                      style={{
                        backgroundColor:
                          "color-mix(in srgb, var(--v-accent) 14%, var(--v-surface-alt))",
                        borderColor:
                          "color-mix(in srgb, var(--v-accent) 26%, var(--v-border))",
                        color: "var(--v-accent)",
                      }}
                      title={`Ver demonstração de ${tool.display_name}`}
                    >
                      <Play className="w-3.5 h-3.5 fill-current" />
                    </button>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="text-[13.5px] font-semibold text-text truncate">
                          {tool.display_name}
                        </span>
                        <span className="text-[10px] px-1.5 py-0.5 rounded bg-canvas border border-border/70 text-muted shrink-0">
                          {tool.category}
                        </span>
                        {tool.ai_recommended && (
                          <span className="v-tint-accent border text-[9.5px] font-mono font-semibold px-1.5 py-[1px] rounded shrink-0">
                            IA
                          </span>
                        )}
                        {!tool.managed_by_default && (
                          <span className="text-[9.5px] font-mono px-1.5 py-[1px] rounded bg-surface-alt/80 text-muted shrink-0">
                            Extra
                          </span>
                        )}
                      </div>
                      <p className="text-[11.5px] text-muted truncate mt-0.5">
                        {tool.description}
                      </p>
                    </div>
                  </div>

                  {/* Binary */}
                  <div className="hidden md:block">
                    <code className="font-mono text-[11.5px] text-accent-2">
                      {tool.binary_name}
                    </code>
                  </div>

                  {/* Status pill */}
                  <div>
                    {isInstalled ? (
                      hasUpdate ? (
                        <span className="v-tint-warning border rounded-full px-2 py-0.5 text-[11px] font-medium inline-flex items-center gap-1">
                          <ArrowUpCircle className="w-3 h-3" />
                          Update
                        </span>
                      ) : (
                        <span className="v-tint-success border rounded-full px-2 py-0.5 text-[11px] font-medium inline-flex items-center gap-1">
                          <CheckCircle2 className="w-3 h-3" />
                          Instalada
                        </span>
                      )
                    ) : (
                      <span className="rounded-full px-2 py-0.5 text-[11px] font-medium bg-canvas border border-border/80 text-muted inline-flex items-center">
                        Ausente
                      </span>
                    )}
                  </div>

                  {/* Version */}
                  <div className="v-tabular font-mono text-[11.5px] text-muted">
                    <span className={isInstalled ? "text-text" : ""}>
                      {st?.installed_version ?? "—"}
                    </span>
                    {hasUpdate && st?.available_version && (
                      <span className="text-warning ml-1">
                        → {st.available_version}
                      </span>
                    )}
                  </div>

                  {/* Actions */}
                  <div className="flex items-center md:justify-end gap-1">
                    {hasDemo && (
                      <button
                        type="button"
                        onClick={() => onPreviewTool(tool)}
                        className="v-btn-secondary h-7 inline-flex items-center gap-1 px-2 text-[11.5px]"
                        title={`Ver demonstração de ${tool.display_name}`}
                      >
                        <Play className="w-3 h-3 text-accent" />
                        <span>Demo</span>
                      </button>
                    )}

                    <button
                      type="button"
                      onClick={() => {
                        if (/^https?:\/\//i.test(tool.homepage)) {
                          void openUrl(tool.homepage);
                        }
                      }}
                      className="v-icon-btn h-7 w-7"
                      title={`Abrir ${tool.homepage}`}
                      aria-label={`Documentação de ${tool.display_name}`}
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                    </button>

                    {!isInstalled ? (
                      <button
                        type="button"
                        onClick={() => onInstallTool(tool.id)}
                        disabled={
                          isBusy ||
                          !providerAvailable ||
                          !activeProvider?.capabilities.can_install
                        }
                        className="v-btn-primary h-7 inline-flex items-center gap-1 px-2.5 text-[11.5px]"
                      >
                        {busyToolId === tool.id ? (
                          <Loader2 className="w-3 h-3 animate-spin" />
                        ) : (
                          <Download className="w-3 h-3" />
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
                            className="v-btn-primary h-7 inline-flex items-center gap-1 px-2 text-[11.5px]"
                            title={`Atualizar ${tool.display_name}`}
                          >
                            {busyToolId === tool.id ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <ArrowUpCircle className="w-3 h-3" />
                            )}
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
                          className="v-icon-btn h-7 w-7 hover:text-danger"
                          title={`Remover ${tool.display_name}`}
                          aria-label={`Remover ${tool.display_name}`}
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      ) : (
        /* Grid card view */
        <section className="grid grid-cols-1 lg:grid-cols-2 gap-3">
          {filteredTools.map((tool) => {
            const st = statusMap.get(tool.id);
            const isInstalled = st?.installed ?? false;
            const hasUpdate = st?.update_available ?? false;
            const isBusy = busyToolId === tool.id || updatingAll;

            return (
              <article
                key={tool.id}
                className="v-card v-card-hover p-4 flex flex-col justify-between gap-3"
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <h4 className="text-[14.5px] font-semibold text-text leading-tight">
                          {tool.display_name}
                        </h4>
                        <code className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-canvas border border-border/80 text-accent-2">
                          {tool.binary_name}
                        </code>
                        <span className="text-[10px] px-1.5 py-0.5 rounded bg-surface-alt/80 text-muted">
                          {tool.category}
                        </span>
                        {tool.ai_recommended && (
                          <span className="v-tint-accent border text-[9.5px] font-mono font-semibold px-1.5 py-[1px] rounded">
                            IA
                          </span>
                        )}
                        {!tool.managed_by_default && (
                          <span className="text-[9.5px] font-mono px-1.5 py-[1px] rounded bg-canvas border border-border/70 text-muted">
                            Extra
                          </span>
                        )}
                      </div>
                      <p className="mt-1.5 text-[12px] text-muted leading-relaxed">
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

                  <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] font-mono text-muted v-tabular">
                    <span>
                      origem:{" "}
                      <strong className="text-text font-normal">
                        {st?.source ??
                          (activeProviderId === "scoop"
                            ? tool.scoop_bucket
                            : tool.github_repo)}
                      </strong>
                    </span>
                    <span>
                      versão:{" "}
                      <strong className="text-text font-normal">
                        {st?.installed_version ?? "—"}
                      </strong>
                    </span>
                    {st?.available_version && hasUpdate && (
                      <span className="text-warning">
                        nova: {st.available_version}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-between gap-2 pt-2.5 border-t border-border/65">
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => onPreviewTool(tool)}
                      className="v-btn-secondary inline-flex items-center gap-1.5 px-2.5 py-1 text-[11.5px]"
                    >
                      <Play className="w-3 h-3 text-accent" />
                      <span>Ver demo</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        if (/^https?:\/\//i.test(tool.homepage)) {
                          void openUrl(tool.homepage);
                        }
                      }}
                      className="v-icon-btn h-7 w-7"
                      title={`Abrir ${tool.homepage}`}
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                    </button>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {!isInstalled ? (
                      <button
                        type="button"
                        onClick={() => onInstallTool(tool.id)}
                        disabled={
                          isBusy ||
                          !providerAvailable ||
                          !activeProvider?.capabilities.can_install
                        }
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
        </section>
      )}

      {/* Collapsible External Read-Only Tools */}
      <section className="v-card overflow-hidden">
        <button
          type="button"
          onClick={() => setShowExternal((v) => !v)}
          className="w-full px-4 py-3 flex items-center justify-between gap-3 text-left hover:bg-surface-alt/35 transition-colors"
        >
          <div className="flex items-center gap-2.5">
            <Lock className="w-4 h-4 text-muted" />
            <span className="text-[13px] font-semibold text-text">
              Ferramentas externas (somente leitura)
            </span>
            <span className="v-tabular text-[11px] font-mono px-1.5 py-0.5 rounded bg-canvas border border-border/70 text-muted">
              {externalTools.length}
            </span>
          </div>
          <div className="flex items-center gap-2 text-[12px] text-muted">
            <span className="hidden sm:inline">Ignoradas para evitar conflitos</span>
            {showExternal ? (
              <ChevronUp className="w-4 h-4" />
            ) : (
              <ChevronDown className="w-4 h-4" />
            )}
          </div>
        </button>

        {showExternal && (
          <div className="px-4 pb-4 pt-1 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-2.5 border-t border-border/60">
            {externalTools.map((ext) => (
              <div
                key={ext.id}
                className="rounded-xl border border-border/70 bg-canvas/70 p-3 space-y-1"
              >
                <div className="flex items-start justify-between gap-2">
                  <h4 className="text-[13px] font-semibold text-text">
                    {ext.display_name}
                  </h4>
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-surface border border-border/70 text-muted shrink-0">
                    {ext.managed_by}
                  </span>
                </div>
                <p className="text-[11.5px] text-muted leading-relaxed">
                  {ext.description}
                </p>
                <p className="text-[11px] text-muted/85 pt-1">{ext.reason}</p>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Uninstall confirmation modal */}
      <Modal
        open={confirmUninstall !== null}
        onClose={() => setConfirmUninstall(null)}
        title={confirmUninstall ? `Remover ${confirmUninstall.display_name}?` : ""}
        maxWidthClass="max-w-[420px]"
        footer={
          <>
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
                if (!confirmUninstall) return;
                const id = confirmUninstall.id;
                setConfirmUninstall(null);
                onUninstallTool(id);
              }}
              className="v-btn-danger px-3.5 py-2 text-[13px] font-semibold"
            >
              Confirmar remoção
            </button>
          </>
        }
      >
        <p className="text-[12.5px] text-muted leading-relaxed">
          Isso executará a desinstalação via{" "}
          <strong>{activeProvider?.display_name ?? activeProviderId}</strong> e
          removerá a ferramenta da lista gerenciada.
        </p>
      </Modal>
    </div>
  );
};
