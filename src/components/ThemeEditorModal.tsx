import React, { useEffect, useState } from "react";
import { Loader2, Palette, Save } from "lucide-react";
import { Modal } from "./Modal";
import { TerminalPreview } from "./TerminalPreview";
import { resolveOmpColor } from "../lib/themeUtils";
import type { ThemePreset } from "../lib/types";

function deriveFzfOpts(theme: ThemePreset): string {
  const ui = theme.ui_tokens;
  const info = resolveOmpColor(theme.omp_palette, theme.omp_palette.lavender);
  const pointer = resolveOmpColor(theme.omp_palette, theme.omp_palette.peach);
  return [
    `--color=bg+:${ui.surface_alt},bg:${ui.bg},spinner:${pointer},hl:${ui.danger}`,
    `--color=fg:${ui.fg},header:${ui.danger},info:${info},pointer:${pointer}`,
    `--color=marker:${ui.accent_2},fg+:${ui.fg},prompt:${info},hl+:${ui.danger}`,
    `--color=selected-bg:${ui.surface_alt},border:${ui.border},label:${ui.fg}`,
    "--height 60% --layout=reverse --border=rounded",
  ].join(" ");
}

function derivePsReadLineColors(theme: ThemePreset): ThemePreset["psreadline_colors"] {
  return {
    inline_prediction: theme.ui_tokens.muted,
    list_prediction: theme.ui_tokens.accent,
    list_prediction_selected: theme.ui_tokens.surface_alt,
  };
}

const VERIFIED_SYNTAX_THEMES = [
  "Catppuccin Mocha",
  "Catppuccin Macchiato",
  "Catppuccin Frappe",
  "Catppuccin Latte",
  "Dracula",
  "Nord",
  "gruvbox-dark",
  "gruvbox-light",
];

interface ThemeEditorModalProps {
  open: boolean;
  initialTheme: ThemePreset | null;
  isEditingExisting: boolean;
  onClose: () => void;
  onSave: (theme: ThemePreset) => Promise<void>;
}

const ColorField: React.FC<{
  label: string;
  value: string;
  onChange: (hex: string) => void;
}> = ({ label, value, onChange }) => {
  const pickerValue = /^#[0-9a-fA-F]{6}$/.test(value) ? value : "#89b4fa";
  return (
    <label className="flex items-center justify-between gap-2 rounded-lg bg-canvas border border-border px-2.5 py-1.5 text-[11.5px]">
      <span className="text-muted truncate">{label}</span>
      <div className="flex items-center gap-1.5 shrink-0">
        <input
          type="color"
          value={pickerValue}
          onChange={(e) => onChange(e.target.value)}
          className="w-6 h-5 rounded cursor-pointer border-0 bg-transparent p-0"
          aria-label={`Cor ${label}`}
        />
        <input
          type="text"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className="w-[74px] font-mono text-[11px] bg-transparent text-text focus:outline-none text-right"
        />
      </div>
    </label>
  );
};

export const ThemeEditorModal: React.FC<ThemeEditorModalProps> = ({
  open,
  initialTheme,
  isEditingExisting,
  onClose,
  onSave,
}) => {
  const [draft, setDraft] = useState<ThemePreset | null>(null);
  const [saving, setSaving] = useState(false);
  const [syncAdvanced, setSyncAdvanced] = useState(true);

  useEffect(() => {
    if (open && initialTheme) {
      setDraft(structuredClone(initialTheme));
      setSyncAdvanced(true);
    }
  }, [open, initialTheme]);

  if (!draft) return null;

  const setUi = (key: keyof ThemePreset["ui_tokens"], value: string) => {
    setDraft((prev) =>
      prev ? { ...prev, ui_tokens: { ...prev.ui_tokens, [key]: value } } : prev,
    );
  };

  const setOmp = (key: keyof ThemePreset["omp_palette"], value: string) => {
    setDraft((prev) =>
      prev
        ? { ...prev, omp_palette: { ...prev.omp_palette, [key]: value } }
        : prev,
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const finalTheme: ThemePreset = syncAdvanced
        ? {
            ...draft,
            fzf_opts: deriveFzfOpts(draft),
            psreadline_colors: derivePsReadLineColors(draft),
          }
        : draft;
      await onSave(finalTheme);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={isEditingExisting ? "Editar tema customizado" : "Novo tema customizado"}
      subtitle="Salvo em ~/.config/vellum/themes/<id>.toml"
      maxWidthClass="max-w-[780px]"
      leading={
        <div className="v-tint-accent border p-2 rounded-xl shrink-0">
          <Palette className="w-4 h-4" />
        </div>
      }
      footer={
        <>
          <button
            type="button"
            onClick={onClose}
            disabled={saving}
            className="v-btn-secondary px-3.5 py-2 text-[13px]"
          >
            Cancelar
          </button>
          <button
            type="submit"
            form="vellum-theme-editor-form"
            disabled={saving || !draft.id.trim() || !draft.name.trim()}
            className="v-btn-primary flex items-center gap-2 px-4 py-2 text-[13px]"
          >
            {saving ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Save className="w-3.5 h-3.5" />
            )}
            <span>Salvar tema</span>
          </button>
        </>
      }
    >
      <form id="vellum-theme-editor-form" onSubmit={handleSubmit} className="space-y-4">
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          <label className="block space-y-1 text-[12px]">
            <span className="text-muted">ID (slug único)</span>
            <input
              type="text"
              value={draft.id}
              disabled={isEditingExisting}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  id: e.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"),
                })
              }
              placeholder="meu-tema"
              className="v-input w-full px-3 py-1.5 text-[12.5px] font-mono disabled:opacity-60"
              required
            />
          </label>
          <label className="block space-y-1 text-[12px]">
            <span className="text-muted">Nome de exibição</span>
            <input
              type="text"
              value={draft.name}
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              placeholder="Meu Tema Custom"
              className="v-input w-full px-3 py-1.5 text-[12.5px]"
              required
            />
          </label>
          <label className="block space-y-1 text-[12px]">
            <span className="text-muted">Tema base (bat & delta)</span>
            <select
              value={draft.bat_theme}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  bat_theme: e.target.value,
                  delta_theme: e.target.value,
                })
              }
              className="v-input w-full px-2.5 py-1.5 text-[12.5px]"
            >
              {VERIFIED_SYNTAX_THEMES.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="flex flex-wrap items-center gap-5 text-[12.5px] text-text">
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.is_dark}
              onChange={(e) => setDraft({ ...draft, is_dark: e.target.checked })}
            />
            <span>Tema escuro</span>
          </label>
          <label className="inline-flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={syncAdvanced}
              onChange={(e) => setSyncAdvanced(e.target.checked)}
            />
            <span>Derivar cores de <code className="font-mono text-[11px]">fzf</code> e <code className="font-mono text-[11px]">PSReadLine</code> automaticamente</span>
          </label>
        </div>

        <TerminalPreview theme={draft} />

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-2">
            <h4 className="text-[12px] font-semibold uppercase tracking-wide text-muted">
              Paleta Oh My Posh
            </h4>
            <div className="grid grid-cols-1 gap-1.5">
              <ColorField label="os" value={draft.omp_palette.os} onChange={(v) => setOmp("os", v)} />
              <ColorField label="closer" value={draft.omp_palette.closer} onChange={(v) => setOmp("closer", v)} />
              <ColorField label="pink" value={draft.omp_palette.pink} onChange={(v) => setOmp("pink", v)} />
              <ColorField label="lavender" value={draft.omp_palette.lavender} onChange={(v) => setOmp("lavender", v)} />
              <ColorField label="blue" value={draft.omp_palette.blue} onChange={(v) => setOmp("blue", v)} />
              <ColorField label="peach" value={draft.omp_palette.peach} onChange={(v) => setOmp("peach", v)} />
            </div>
          </div>

          <div className="space-y-2">
            <h4 className="text-[12px] font-semibold uppercase tracking-wide text-muted">
              Tokens da Interface (UI)
            </h4>
            <div className="grid grid-cols-1 gap-1.5">
              <ColorField label="bg" value={draft.ui_tokens.bg} onChange={(v) => setUi("bg", v)} />
              <ColorField label="surface" value={draft.ui_tokens.surface} onChange={(v) => setUi("surface", v)} />
              <ColorField label="border" value={draft.ui_tokens.border} onChange={(v) => setUi("border", v)} />
              <ColorField label="fg" value={draft.ui_tokens.fg} onChange={(v) => setUi("fg", v)} />
              <ColorField label="accent" value={draft.ui_tokens.accent} onChange={(v) => setUi("accent", v)} />
              <ColorField label="accent_2" value={draft.ui_tokens.accent_2} onChange={(v) => setUi("accent_2", v)} />
            </div>
          </div>
        </div>
      </form>
    </Modal>
  );
};
