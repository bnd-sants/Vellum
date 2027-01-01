import React, { useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  BookOpen,
  Check,
  Pencil,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type { CheatsheetItem, ProfileConfig } from "../lib/types";

interface CheatsheetPageProps {
  items: CheatsheetItem[];
  profile: ProfileConfig;
  onChange: (items: CheatsheetItem[]) => void;
}

function getInactiveProfileReason(
  command: string,
  p: ProfileConfig,
): string | null {
  const key = command.trim().toLowerCase();
  switch (key) {
    case "y":
      return p.functions.y ? null : "Função y desligada";
    case "mkcd <pasta>":
      return p.functions.mkcd ? null : "Função mkcd desligada";
    case "which <cmd>":
      return p.functions.which ? null : "Função which desligada";
    case "ports":
      return p.functions.ports ? null : "Função ports desligada";
    case "cat <arquivo>":
      return p.aliases.cat_bat ? null : "Alias cat → bat desligado";
    case "lg":
      return p.aliases.lg_lazygit ? null : "Alias lg → lazygit desligado";
    case "z / zi <termo>":
      return p.enable_zoxide ? null : "zoxide desligado";
    case "alt+c":
    case "ctrl+t / ctrl+r":
    case "ctrl+g, ctrl+b/f/h/s":
      return p.enable_psfzf_lazy ? null : "PSFzf desligado";
    case "alt+a / tab":
    case "seta cima/baixo":
      return p.enable_psreadline_options ? null : "PSReadLine desligado";
    case "gh":
      return p.enable_gh_completion ? null : "gh completion desligado";
    case "ls / ll / la / lt":
      return p.aliases.ls_eza || p.aliases.ll || p.aliases.la || p.aliases.lt
        ? null
        : "Aliases eza desligados";
    case "reload / update-profilecache":
      return p.functions.reload ||
        (p.enable_cached_init && p.functions.update_profile_cache)
        ? null
        : "reload e cache desligados";
    default:
      return null;
  }
}

const DEFAULT_CATEGORIES = [
  "Navegação",
  "Arquivos",
  "Atalhos",
  "Git",
  "Sistema",
  "Ajuda",
];

export const CheatsheetPage: React.FC<CheatsheetPageProps> = ({
  items,
  profile,
  onChange,
}) => {
  const [query, setQuery] = useState("");
  const [categoryFilter, setCategoryFilter] = useState("Todas");

  // New item form
  const [adding, setAdding] = useState(false);
  const [newCategory, setNewCategory] = useState("Atalhos");
  const [newCommand, setNewCommand] = useState("");
  const [newDescription, setNewDescription] = useState("");

  // Edit state (index in full `items` array)
  const [editingIndex, setEditingIndex] = useState<number | null>(null);
  const [editCategory, setEditCategory] = useState("");
  const [editCommand, setEditCommand] = useState("");
  const [editDescription, setEditDescription] = useState("");

  // Stable client-side row keys without mutating persisted CheatsheetItem schema
  const rowIdSeqRef = useRef(0);
  const rowIdMapRef = useRef(new WeakMap<CheatsheetItem, number>());
  const getRowKey = (item: CheatsheetItem): number => {
    const existing = rowIdMapRef.current.get(item);
    if (existing !== undefined) return existing;
    const nextId = ++rowIdSeqRef.current;
    rowIdMapRef.current.set(item, nextId);
    return nextId;
  };

  const categories = useMemo(() => {
    const set = new Set<string>(items.map((it) => it.category));
    return ["Todas", ...Array.from(set).sort((a, b) => a.localeCompare(b, "pt-BR"))];
  }, [items]);

  const suggestionCategories = useMemo(() => {
    const set = new Set<string>([...DEFAULT_CATEGORIES, ...items.map((i) => i.category)]);
    return Array.from(set);
  }, [items]);

  const isFiltered = query.trim().length > 0 || categoryFilter !== "Todas";

  const inactiveCount = useMemo(
    () =>
      items.filter((it) => getInactiveProfileReason(it.command, profile) !== null)
        .length,
    [items, profile],
  );

  const visibleRows = useMemo(() => {
    const q = query.trim().toLowerCase();
    return items
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => {
        if (categoryFilter !== "Todas" && item.category !== categoryFilter) {
          return false;
        }
        if (!q) return true;
        return (
          item.category.toLowerCase().includes(q) ||
          item.command.toLowerCase().includes(q) ||
          item.description.toLowerCase().includes(q)
        );
      });
  }, [items, query, categoryFilter]);

  const handleAdd = (e: React.FormEvent) => {
    e.preventDefault();
    const cat = newCategory.trim() || "Geral";
    const cmd = newCommand.trim();
    const desc = newDescription.trim();
    if (!cmd || !desc) return;
    onChange([...items, { category: cat, command: cmd, description: desc }]);
    setNewCommand("");
    setNewDescription("");
    setAdding(false);
  };

  const startEdit = (index: number) => {
    const it = items[index];
    setEditingIndex(index);
    setEditCategory(it.category);
    setEditCommand(it.command);
    setEditDescription(it.description);
  };

  const saveEdit = () => {
    if (editingIndex === null) return;
    const cat = editCategory.trim() || "Geral";
    const cmd = editCommand.trim();
    const desc = editDescription.trim();
    if (!cmd || !desc) return;
    const next = [...items];
    const updated = { category: cat, command: cmd, description: desc };
    const prevKey = getRowKey(items[editingIndex]);
    rowIdMapRef.current.set(updated, prevKey);
    next[editingIndex] = updated;
    onChange(next);
    setEditingIndex(null);
  };

  const removeItem = (index: number) => {
    const next = items.filter((_, i) => i !== index);
    onChange(next);
    if (editingIndex === index) setEditingIndex(null);
  };

  const moveItem = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= items.length) return;
    const next = [...items];
    [next[index], next[target]] = [next[target], next[index]];
    onChange(next);
    if (editingIndex === index) setEditingIndex(target);
    else if (editingIndex === target) setEditingIndex(index);
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[24px] font-bold tracking-tight text-text">
            Atalhos & Colinha
          </h2>
          <p className="mt-1 text-[13.5px] text-muted">
            Edite os itens exibidos pelos comandos{" "}
            <code className="font-mono text-[12px] text-accent-2">ajuda</code> e{" "}
            <code className="font-mono text-[12px] text-accent-2">cheats</code> no PowerShell.
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          <span className="font-mono text-[12px] px-2.5 py-1.5 rounded-lg bg-surface border border-border text-muted">
            {visibleRows.length} de {items.length} itens
          </span>
          <button
            type="button"
            onClick={() => setAdding((v) => !v)}
            className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {adding ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
            <span>{adding ? "Fechar" : "Novo item"}</span>
          </button>
        </div>
      </header>

      {/* Add form */}
      {inactiveCount > 0 && (
        <div className="v-tint-warning border rounded-xl px-4 py-2.5 text-[12.5px] flex items-center gap-2">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>
            <strong>{inactiveCount}</strong> item(ns) desta colinha dependem de opções desligadas na aba <strong>Perfil</strong> — eles ficam ocultos automaticamente do comando <code className="font-mono text-[11.5px]">ajuda</code> até serem religados.
          </span>
        </div>
      )}

      {adding && (
        <form onSubmit={handleAdd} className="v-card p-4 space-y-3">
          <h3 className="text-[14px] font-semibold text-text">
            Adicionar atalho à colinha
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
            <div className="md:col-span-3">
              <label htmlFor="cs-new-category" className="block text-[11.5px] text-muted mb-1">
                Categoria
              </label>
              <input
                id="cs-new-category"
                type="text"
                list="vellum-categories"
                value={newCategory}
                onChange={(e) => setNewCategory(e.target.value)}
                placeholder="Ex: Git"
                className="v-input w-full px-3 py-2 text-[13px]"
                required
              />
            </div>
            <div className="md:col-span-4">
              <label htmlFor="cs-new-command" className="block text-[11.5px] text-muted mb-1">
                Comando / Atalho
              </label>
              <input
                id="cs-new-command"
                type="text"
                value={newCommand}
                onChange={(e) => setNewCommand(e.target.value)}
                placeholder="Ex: gs / git status -sb"
                className="v-input w-full px-3 py-2 text-[13px] font-mono"
                required
              />
            </div>
            <div className="md:col-span-5">
              <label htmlFor="cs-new-description" className="block text-[11.5px] text-muted mb-1">
                Descrição
              </label>
              <input
                id="cs-new-description"
                type="text"
                value={newDescription}
                onChange={(e) => setNewDescription(e.target.value)}
                placeholder="O que este comando ou atalho faz"
                className="v-input w-full px-3 py-2 text-[13px]"
                required
              />
            </div>
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setAdding(false)}
              className="v-btn-secondary px-3 py-1.5 text-[12.5px]"
            >
              Cancelar
            </button>
            <button
              type="submit"
              disabled={!newCommand.trim() || !newDescription.trim()}
              className="v-btn-primary px-3.5 py-1.5 text-[12.5px]"
            >
              Adicionar item
            </button>
          </div>
        </form>
      )}

      <datalist id="vellum-categories">
        {suggestionCategories.map((c) => (
          <option key={c} value={c} />
        ))}
      </datalist>

      {/* Filters */}
      <section className="v-card p-3.5 space-y-3">
        <div className="relative">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted pointer-events-none" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filtrar por categoria, comando ou descrição…"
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

        <div className="flex flex-wrap items-center justify-between gap-2">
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
          {isFiltered && (
            <span className="text-[11.5px] text-muted">
              Limpe os filtros para reordenar itens.
            </span>
          )}
        </div>
      </section>

      {/* Editable Table */}
      <section className="v-card overflow-hidden">
        {visibleRows.length === 0 ? (
          <div className="p-8 text-center text-[13px] text-muted flex flex-col items-center gap-2">
            <BookOpen className="w-6 h-6 opacity-50" />
            <span>Nenhum item encontrado.</span>
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="bg-surface-alt border-b border-border text-[11.5px] font-semibold uppercase tracking-wider text-muted">
                  <th className="px-4 py-2.5 w-[140px]">Categoria</th>
                  <th className="px-4 py-2.5 w-[230px]">Comando</th>
                  <th className="px-4 py-2.5">Descrição</th>
                  <th className="px-4 py-2.5 w-[150px] text-right">Ações</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border text-[13px]">
                {visibleRows.map(({ item, index }) => {
                  const isEditing = editingIndex === index;

                  if (isEditing) {
                    return (
                      <tr key={getRowKey(item)} className="bg-canvas">
                        <td className="px-3 py-2">
                          <input
                            type="text"
                            list="vellum-categories"
                            value={editCategory}
                            onChange={(e) => setEditCategory(e.target.value)}
                            className="v-input w-full px-2.5 py-1.5 text-[12.5px]"
                          />
                        </td>
                        <td className="px-3 py-2">
                          <input
                            type="text"
                            value={editCommand}
                            onChange={(e) => setEditCommand(e.target.value)}
                            className="v-input w-full px-2.5 py-1.5 text-[12.5px] font-mono"
                          />
                        </td>
                        <td className="px-3 py-2">
                          <input
                            type="text"
                            value={editDescription}
                            onChange={(e) => setEditDescription(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") saveEdit();
                              if (e.key === "Escape") setEditingIndex(null);
                            }}
                            className="v-input w-full px-2.5 py-1.5 text-[12.5px]"
                          />
                        </td>
                        <td className="px-3 py-2">
                          <div className="flex items-center justify-end gap-1.5">
                            <button
                              type="button"
                              onClick={saveEdit}
                              disabled={!editCommand.trim() || !editDescription.trim()}
                              className="v-btn-primary p-1.5"
                              title="Salvar item"
                              aria-label="Salvar item"
                            >
                              <Check className="w-3.5 h-3.5" />
                            </button>
                            <button
                              type="button"
                              onClick={() => setEditingIndex(null)}
                              className="v-btn-secondary p-1.5"
                              title="Cancelar edição"
                              aria-label="Cancelar edição"
                            >
                              <X className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        </td>
                      </tr>
                    );
                  }

                  const inactiveReason = getInactiveProfileReason(
                    item.command,
                    profile,
                  );

                  return (
                    <tr
                      key={getRowKey(item)}
                      className={`hover:bg-surface-alt transition-colors ${
                        inactiveReason ? "opacity-65" : ""
                      }`}
                    >
                      <td className="px-4 py-2.5">
                        <span className="inline-block px-2 py-0.5 rounded-full text-[11px] bg-canvas border border-border text-muted">
                          {item.category}
                        </span>
                      </td>
                      <td className="px-4 py-2.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <code className="font-mono text-[12px] text-accent-2">
                            {item.command}
                          </code>
                          {inactiveReason && (
                            <span
                              className="v-tint-warning border rounded-full px-1.5 py-0.5 text-[10px] font-medium"
                              title={inactiveReason}
                            >
                              Inativo no Perfil
                            </span>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-2.5 text-text">{item.description}</td>
                      <td className="px-4 py-2.5">
                        <div className="flex items-center justify-end gap-1">
                          <button
                            type="button"
                            onClick={() => moveItem(index, -1)}
                            disabled={isFiltered || index === 0}
                            className="p-1.5 rounded-lg text-muted hover:text-text hover:bg-canvas disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
                            title="Subir"
                            aria-label="Subir item"
                          >
                            <ArrowUp className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => moveItem(index, 1)}
                            disabled={isFiltered || index === items.length - 1}
                            className="p-1.5 rounded-lg text-muted hover:text-text hover:bg-canvas disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
                            title="Descer"
                            aria-label="Descer item"
                          >
                            <ArrowDown className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => startEdit(index)}
                            className="p-1.5 rounded-lg text-muted hover:text-accent hover:bg-canvas transition-colors"
                            title="Editar"
                            aria-label="Editar item"
                          >
                            <Pencil className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => removeItem(index)}
                            className="p-1.5 rounded-lg text-muted hover:text-danger hover:bg-canvas transition-colors"
                            title="Remover"
                            aria-label="Remover item"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
};
