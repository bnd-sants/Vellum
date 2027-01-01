import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  Archive,
  ArrowUpCircle,
  BookOpen,
  Compass,
  CornerDownLeft,
  FileCode2,
  HardDrive,
  Palette,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Wrench,
  X,
} from "lucide-react";
import type { AppRoute, ProviderInfo, ThemePreset, ToolSpec } from "../lib/types";

interface CommandItem {
  id: string;
  group: string;
  title: string;
  subtitle: string;
  icon: React.ComponentType<{ className?: string }>;
  keywords: string;
  shortcut?: string;
  swatch?: string;
  action: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  catalog: ToolSpec[];
  themes: ThemePreset[];
  providers: ProviderInfo[];
  activeProviderId: string;
  onNavigate: (route: AppRoute) => void;
  onPreviewTool: (tool: ToolSpec) => void;
  onApplyTheme: (theme: ThemePreset) => void;
  onSelectProvider: (providerId: string) => void;
  onOpenWelcome: () => void;
  onRequestApply: () => void;
  onCheckUpdates: () => void;
  onRefreshStatuses: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  catalog,
  themes,
  providers,
  activeProviderId,
  onNavigate,
  onPreviewTool,
  onApplyTheme,
  onSelectProvider,
  onOpenWelcome,
  onRequestApply,
  onCheckUpdates,
  onRefreshStatuses,
}) => {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const items = useMemo<CommandItem[]>(() => {
    const closeAnd = (fn: () => void) => () => {
      onClose();
      fn();
    };

    const actions: CommandItem[] = [
      {
        id: "act-apply",
        group: "Ações rápidas",
        title: "Aplicar alterações",
        subtitle: "Salvar config, gerar vellum-generated.ps1 e sincronizar tema",
        icon: ShieldCheck,
        keywords: "aplicar salvar sincronizar profile tema",
        shortcut: "Ctrl+S",
        action: closeAnd(onRequestApply),
      },
      {
        id: "act-updates",
        group: "Ações rápidas",
        title: "Verificar atualizações",
        subtitle: "Consultar versões disponíveis no provider ativo",
        icon: ArrowUpCircle,
        keywords: "atualizar updates verificar versoes",
        action: closeAnd(onCheckUpdates),
      },
      {
        id: "act-refresh",
        group: "Ações rápidas",
        title: "Recarregar status local",
        subtitle: "Releitura instantânea das ferramentas instaladas",
        icon: RefreshCw,
        keywords: "recarregar atualizar status refresh",
        action: closeAnd(onRefreshStatuses),
      },
      {
        id: "act-welcome",
        group: "Ações rápidas",
        title: "Abrir Portal de Boas-Vindas",
        subtitle: "Tour guiado, configuração inicial e preview rápido",
        icon: Compass,
        keywords: "boas vindas onboarding guia tutorial intro",
        action: closeAnd(onOpenWelcome),
      },
    ];

    const nav: CommandItem[] = [
      {
        id: "nav-tools",
        group: "Navegação",
        title: "Ferramentas CLI",
        subtitle: "Instalar, atualizar e testar demonstrações das 12 CLIs",
        icon: Wrench,
        keywords: "ferramentas cli pacotes scoop github",
        action: closeAnd(() => onNavigate("tools")),
      },
      {
        id: "nav-profile",
        group: "Navegação",
        title: "Perfil PowerShell",
        subtitle: "Toggles, aliases, funções, cache e diff visual",
        icon: FileCode2,
        keywords: "perfil powershell aliases funcoes cache",
        action: closeAnd(() => onNavigate("profile")),
      },
      {
        id: "nav-themes",
        group: "Navegação",
        title: "Temas unificados",
        subtitle: "Paleta sincronizada com Oh My Posh, bat, delta, fzf e WT",
        icon: Palette,
        keywords: "temas cores paleta catppuccin dracula nord gruvbox",
        action: closeAnd(() => onNavigate("themes")),
      },
      {
        id: "nav-cheatsheet",
        group: "Navegação",
        title: "Colinha",
        subtitle: "Atalhos pesquisáveis que alimentam ajuda/cheats",
        icon: BookOpen,
        keywords: "colinha ajuda cheats atalhos",
        action: closeAnd(() => onNavigate("cheatsheet")),
      },
      {
        id: "nav-backup",
        group: "Navegação",
        title: "Backup & Exportar",
        subtitle: "Exportar/importar TOML ou JSON e restaurar backups",
        icon: Archive,
        keywords: "backup exportar importar restaurar toml json",
        action: closeAnd(() => onNavigate("backup")),
      },
      {
        id: "nav-diagnostics",
        group: "Navegação",
        title: "Diagnóstico",
        subtitle: "PATH ao vivo, módulos PowerShell e Boot Profiler",
        icon: Activity,
        keywords: "diagnostico path modulos boot profiler",
        action: closeAnd(() => onNavigate("diagnostics")),
      },
    ];

    const providerItems: CommandItem[] = providers.map((prov) => ({
      id: `prov-${prov.id}`,
      group: "Providers",
      title: `Usar ${prov.display_name}`,
      subtitle:
        prov.id === activeProviderId
          ? "Provider ativo no momento"
          : prov.description,
      icon: HardDrive,
      keywords: `provider motor ${prov.id} ${prov.display_name}`,
      action: closeAnd(() => {
        onSelectProvider(prov.id);
        onNavigate("tools");
      }),
    }));

    const demoItems: CommandItem[] = catalog.map((tool) => ({
      id: `demo-${tool.id}`,
      group: "Demonstrações de CLIs",
      title: `${tool.display_name}`,
      subtitle: `Ver demo animada · ${tool.description}`,
      icon: Play,
      keywords: `demo preview ver ${tool.id} ${tool.binary_name} ${tool.category} ${tool.description}`,
      action: closeAnd(() => onPreviewTool(tool)),
    }));

    const themeItems: CommandItem[] = themes.map((theme) => ({
      id: `theme-${theme.id}`,
      group: "Aplicar tema",
      title: theme.name,
      subtitle: theme.is_dark ? "Tema escuro" : "Tema claro",
      icon: Sparkles,
      keywords: `tema aplicar ${theme.name} ${theme.id}`,
      swatch: theme.ui_tokens.accent,
      action: closeAnd(() => onApplyTheme(theme)),
    }));

    return [...actions, ...nav, ...providerItems, ...demoItems, ...themeItems];
  }, [
    activeProviderId,
    catalog,
    onApplyTheme,
    onCheckUpdates,
    onClose,
    onNavigate,
    onOpenWelcome,
    onPreviewTool,
    onRefreshStatuses,
    onRequestApply,
    onSelectProvider,
    providers,
    themes,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items.slice(0, 18);
    return items.filter(
      (item) =>
        item.title.toLowerCase().includes(q) ||
        item.subtitle.toLowerCase().includes(q) ||
        item.group.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q),
    );
  }, [items, query]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((prev) =>
          filtered.length === 0 ? 0 : (prev + 1) % filtered.length,
        );
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((prev) =>
          filtered.length === 0
            ? 0
            : (prev - 1 + filtered.length) % filtered.length,
        );
      } else if (e.key === "Enter" && filtered[activeIndex]) {
        e.preventDefault();
        filtered[activeIndex].action();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, filtered, activeIndex, onClose]);

  useEffect(() => {
    const el = listRef.current?.querySelector(`[data-idx="${activeIndex}"]`);
    if (el instanceof HTMLElement) {
      el.scrollIntoView({ block: "nearest" });
    }
  }, [activeIndex]);

  if (!open) return null;

  const grouped = filtered.reduce<Array<{ group: string; entries: Array<{ item: CommandItem; idx: number }> }>>(
    (acc, item, idx) => {
      let bucket = acc.find((b) => b.group === item.group);
      if (!bucket) {
        bucket = { group: item.group, entries: [] };
        acc.push(bucket);
      }
      bucket.entries.push({ item, idx });
      return acc;
    },
    [],
  );

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[12vh] px-4 v-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Paleta de comandos do Vellum"
        className="w-full max-w-[580px] rounded-2xl v-shell-panel overflow-hidden v-toast-enter"
        style={{ backgroundColor: "var(--v-surface)" }}
      >
        {/* Search header */}
        <div className="flex items-center gap-3 px-4 py-3 border-b border-border">
          <Search className="w-4 h-4 text-muted shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Ir para aba, ver demo de CLI, aplicar tema ou ação…"
            className="flex-1 bg-transparent text-[14px] text-text placeholder:text-muted outline-none"
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery("")}
              className="v-icon-btn h-6 w-6"
              aria-label="Limpar busca"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
          <kbd className="v-kbd">Esc</kbd>
        </div>

        {/* Results */}
        <div ref={listRef} className="max-h-[380px] overflow-y-auto p-2 space-y-2">
          {grouped.length === 0 ? (
            <div className="py-10 text-center text-[13px] text-muted">
              Nenhum comando encontrado para “{query}”.
            </div>
          ) : (
            grouped.map((section) => (
              <div key={section.group}>
                <div className="v-section-label px-2.5 pt-1.5 pb-1">
                  {section.group}
                </div>
                <div className="space-y-0.5">
                  {section.entries.map(({ item, idx }) => {
                    const Icon = item.icon;
                    const active = idx === activeIndex;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        data-idx={idx}
                        onMouseEnter={() => setActiveIndex(idx)}
                        onClick={item.action}
                        className="w-full flex items-center gap-3 px-2.5 py-2 rounded-xl text-left transition-colors"
                        style={
                          active
                            ? {
                                backgroundColor:
                                  "color-mix(in srgb, var(--v-accent) 16%, var(--v-surface-alt))",
                                boxShadow:
                                  "inset 0 0 0 1px color-mix(in srgb, var(--v-accent) 34%, transparent)",
                              }
                            : undefined
                        }
                      >
                        <span
                          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border"
                          style={{
                            backgroundColor: item.swatch
                              ? item.swatch
                              : "color-mix(in srgb, var(--v-bg) 70%, var(--v-surface))",
                            borderColor: item.swatch
                              ? "transparent"
                              : "color-mix(in srgb, var(--v-border) 75%, transparent)",
                            color: active ? "var(--v-accent)" : "var(--v-muted)",
                          }}
                        >
                          {!item.swatch && <Icon className="w-3.5 h-3.5" />}
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="text-[13px] font-medium text-text truncate">
                            {item.title}
                          </div>
                          <div className="text-[11.5px] text-muted truncate">
                            {item.subtitle}
                          </div>
                        </div>
                        {item.shortcut ? (
                          <kbd className="v-kbd shrink-0">{item.shortcut}</kbd>
                        ) : active ? (
                          <CornerDownLeft className="w-3.5 h-3.5 text-accent shrink-0" />
                        ) : null}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))
          )}
        </div>

        {/* Footer hint */}
        <div className="flex items-center justify-between px-4 py-2 border-t border-border text-[11px] text-muted">
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1">
              <kbd className="v-kbd">↑↓</kbd> navegar
            </span>
            <span className="inline-flex items-center gap-1">
              <kbd className="v-kbd">Enter</kbd> executar
            </span>
          </div>
          <span>Paleta Vellum</span>
        </div>
      </div>
    </div>
  );
};
