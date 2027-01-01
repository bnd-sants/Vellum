import React, { useMemo, useState } from "react";
import {
  Check,
  Copy,
  Loader2,
  Moon,
  Palette,
  Pencil,
  Plus,
  Sun,
  Trash2,
} from "lucide-react";
import { TerminalPreview } from "../components/TerminalPreview";
import { ThemeEditorModal } from "../components/ThemeEditorModal";
import { Toggle } from "../components/Toggle";
import { formatError, tauriApi } from "../lib/tauri";
import { resolveOmpColor } from "../lib/themeUtils";
import type { ThemeConfig, ThemePreset, VellumConfig } from "../lib/types";

const BUILTIN_THEME_IDS = new Set([
  "catppuccin-mocha",
  "catppuccin-macchiato",
  "catppuccin-frappe",
  "catppuccin-latte",
  "dracula",
  "nord",
  "gruvbox-dark",
  "gruvbox-light",
]);

interface ThemesPageProps {
  themes: ThemePreset[];
  draft: VellumConfig;
  applyingThemeId: string | null;
  onUpdateThemeConfig: (updater: (theme: ThemeConfig) => ThemeConfig) => void;
  onApplyTheme: (theme: ThemePreset) => void;
  onRefreshThemes: () => Promise<void>;
  onToast: (
    kind: "success" | "warning" | "error" | "info",
    title: string,
    description?: string,
  ) => void;
}

export const ThemesPage: React.FC<ThemesPageProps> = ({
  themes,
  draft,
  applyingThemeId,
  onUpdateThemeConfig,
  onApplyTheme,
  onRefreshThemes,
  onToast,
}) => {
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorInitial, setEditorInitial] = useState<ThemePreset | null>(null);
  const [editorExisting, setEditorExisting] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);

  const activeTheme = useMemo(
    () =>
      themes.find((t) => t.id === draft.theme.active_theme_id) ??
      themes[0] ??
      null,
    [themes, draft.theme.active_theme_id],
  );

  const setSync = (
    key:
      | "sync_omp"
      | "sync_bat"
      | "sync_fzf"
      | "sync_delta"
      | "sync_psreadline"
      | "sync_windows_terminal",
    value: boolean,
  ) => {
    onUpdateThemeConfig((prev) => ({ ...prev, [key]: value }));
  };

  const openNewTheme = (base?: ThemePreset) => {
    const source = base ?? activeTheme ?? themes[0];
    if (!source) return;
    setEditorInitial({
      ...structuredClone(source),
      id: `${source.id}-custom`,
      name: `${source.name} Custom`,
    });
    setEditorExisting(false);
    setEditorOpen(true);
  };

  const openEditTheme = (theme: ThemePreset) => {
    setEditorInitial(structuredClone(theme));
    setEditorExisting(true);
    setEditorOpen(true);
  };

  const handleSaveCustomTheme = async (theme: ThemePreset) => {
    try {
      const saved = await tauriApi.saveCustomTheme(theme);
      await onRefreshThemes();
      onToast("success", `Tema "${saved.name}" salvo`, `~/.config/vellum/themes/${saved.id}.toml`);
    } catch (err) {
      onToast("error", "Falha ao salvar tema customizado", formatError(err));
      throw err;
    }
  };

  const handleDeleteCustomTheme = async (theme: ThemePreset) => {
    setDeletingId(theme.id);
    try {
      await tauriApi.deleteCustomTheme(theme.id);
      await onRefreshThemes();
      onToast("success", `Tema "${theme.name}" removido`);
    } catch (err) {
      onToast("error", "Não foi possível excluir tema", formatError(err));
    } finally {
      setDeletingId(null);
    }
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[24px] font-bold tracking-tight text-text">
            Temas Unificados
          </h2>
          <p className="mt-1 text-[13.5px] text-muted">
            Escolha ou crie uma paleta única para o prompt, syntax highlighting, diffs, fuzzy finder e a interface do Vellum.
          </p>
        </div>

        <button
          type="button"
          onClick={() => openNewTheme()}
          disabled={themes.length === 0}
          className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
        >
          <Plus className="w-4 h-4" />
          <span>Novo tema</span>
        </button>
      </header>

      {/* Sync targets + Active Preview */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <section className="v-card p-4 xl:col-span-5 space-y-1">
          <div className="px-3 pb-2 border-b border-border mb-1">
            <h3 className="text-[14.5px] font-semibold text-text">
              Alvos sincronizados
            </h3>
            <p className="text-[12px] text-muted">
              Defina quais ferramentas acompanham o tema ativo ao aplicar.
            </p>
          </div>
          <Toggle
            checked={draft.theme.sync_omp}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_omp", v)}
            label="Oh My Posh"
            codeHint="omp.json"
            description="Atualiza as cores do objeto palette (com backup automático)."
          />
          <Toggle
            checked={draft.theme.sync_bat}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_bat", v)}
            label="bat"
            codeHint="BAT_THEME"
            description="Define o tema de syntax highlighting para cat/previews."
          />
          <Toggle
            checked={draft.theme.sync_fzf}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_fzf", v)}
            label="fzf"
            codeHint="FZF_DEFAULT_OPTS"
            description="Sincroniza fundo, borda, destaque e prompt do fuzzy finder."
          />
          <Toggle
            checked={draft.theme.sync_delta}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_delta", v)}
            label="delta (Git)"
            codeHint=".gitconfig"
            description="Atualiza delta.syntax-theme via git config --global."
          />
          <Toggle
            checked={draft.theme.sync_psreadline}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_psreadline", v)}
            label="PSReadLine"
            codeHint="Colors"
            description="Sincroniza cores de predição inline e seleção em lista."
          />
          <Toggle
            checked={draft.theme.sync_windows_terminal}
            disabled={applyingThemeId !== null}
            onChange={(v) => setSync("sync_windows_terminal", v)}
            label="Windows Terminal"
            codeHint="settings.json"
            description="Aplica fundo, texto, cursor e 16 cores ANSI ao vivo (preserva opacidade/acrílico/fonte)."
          />
        </section>

        <section className="v-card p-4 xl:col-span-7 flex flex-col justify-between gap-3">
          <div className="flex items-center justify-between gap-2">
            <div>
              <h3 className="text-[14.5px] font-semibold text-text flex items-center gap-2">
                <Palette className="w-4 h-4 text-accent" />
                <span>Pré-visualização ativa</span>
              </h3>
              <p className="text-[12px] text-muted mt-0.5">
                {activeTheme ? (
                  <>
                    <strong className="text-text">{activeTheme.name}</strong> · bat:{" "}
                    <code className="font-mono text-[11px]">{activeTheme.bat_theme}</code> ·
                    delta:{" "}
                    <code className="font-mono text-[11px]">{activeTheme.delta_theme}</code>
                  </>
                ) : (
                  "Selecione um tema abaixo"
                )}
              </p>
            </div>
            {activeTheme && (
              <span className="inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] bg-canvas border border-border text-muted">
                {activeTheme.is_dark ? (
                  <>
                    <Moon className="w-3 h-3" /> Escuro
                  </>
                ) : (
                  <>
                    <Sun className="w-3 h-3" /> Claro
                  </>
                )}
              </span>
            )}
          </div>

          {activeTheme && <TerminalPreview theme={activeTheme} />}
        </section>
      </div>

      {/* Theme Presets Grid */}
      <section className="space-y-3">
        <h3 className="text-[14px] font-semibold text-text">
          Galeria de temas ({themes.length})
        </h3>

        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-3.5">
          {themes.map((theme) => {
            const isActive = theme.id === draft.theme.active_theme_id;
            const isCustom = !BUILTIN_THEME_IDS.has(theme.id);
            const isApplying = applyingThemeId === theme.id;
            const isDeleting = deletingId === theme.id;
            const swatches = [
              resolveOmpColor(theme.omp_palette, theme.omp_palette.pink),
              resolveOmpColor(theme.omp_palette, theme.omp_palette.lavender),
              resolveOmpColor(theme.omp_palette, theme.omp_palette.blue),
              resolveOmpColor(theme.omp_palette, theme.omp_palette.peach),
              theme.ui_tokens.success,
              theme.ui_tokens.danger,
            ];

            return (
              <article
                key={theme.id}
                className="v-card p-3 flex flex-col gap-3 transition-all"
                style={
                  isActive
                    ? {
                        borderColor: "var(--v-accent)",
                        boxShadow:
                          "0 0 0 1px color-mix(in srgb, var(--v-accent) 44%, transparent)",
                      }
                    : undefined
                }
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <h4 className="text-[14px] font-semibold text-text truncate">
                      {theme.name}
                    </h4>
                    <div className="mt-1 flex items-center gap-1.5 text-[11px] text-muted">
                      {theme.is_dark ? (
                        <Moon className="w-3 h-3" />
                      ) : (
                        <Sun className="w-3 h-3" />
                      )}
                      <span>{theme.is_dark ? "Escuro" : "Claro"}</span>
                      {isCustom && (
                        <span className="px-1.5 py-0.2 rounded bg-canvas border border-border text-[10px] text-accent-2">
                          Custom
                        </span>
                      )}
                    </div>
                  </div>
                  {isActive && (
                    <span className="v-tint-success border rounded-full px-2 py-0.5 text-[10px] font-semibold flex items-center gap-1 shrink-0">
                      <Check className="w-3 h-3" />
                      Ativo
                    </span>
                  )}
                </div>

                {/* Swatches */}
                <div className="flex items-center gap-1.5">
                  {swatches.map((hex, i) => (
                    <span
                      key={i}
                      className="h-4 flex-1 rounded-md border border-border"
                      style={{ backgroundColor: hex }}
                      title={hex}
                    />
                  ))}
                </div>

                <TerminalPreview theme={theme} compact />

                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => onApplyTheme(theme)}
                    disabled={applyingThemeId !== null || isDeleting}
                    className={`flex-1 flex items-center justify-center gap-1.5 px-3 py-2 text-[12.5px] ${
                      isActive ? "v-btn-secondary" : "v-btn-primary"
                    }`}
                  >
                    {isApplying ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        <span>Aplicando…</span>
                      </>
                    ) : isActive ? (
                      <>
                        <Check className="w-3.5 h-3.5 text-success" />
                        <span>Reaplicar</span>
                      </>
                    ) : (
                      <span>Aplicar</span>
                    )}
                  </button>

                  {isCustom ? (
                    <>
                      <button
                        type="button"
                        onClick={() => openEditTheme(theme)}
                        className="v-btn-secondary p-2"
                        title="Editar tema customizado"
                        aria-label={`Editar ${theme.name}`}
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleDeleteCustomTheme(theme)}
                        disabled={isActive || isDeleting}
                        className="v-btn-secondary p-2 hover:text-danger disabled:opacity-40"
                        title={
                          isActive
                            ? "Ative outro tema antes de excluir"
                            : "Excluir tema customizado"
                        }
                        aria-label={`Excluir ${theme.name}`}
                      >
                        {isDeleting ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <Trash2 className="w-3.5 h-3.5" />
                        )}
                      </button>
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() => openNewTheme(theme)}
                      className="v-btn-secondary p-2"
                      title="Duplicar como tema customizado"
                      aria-label={`Duplicar ${theme.name}`}
                    >
                      <Copy className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      </section>

      <ThemeEditorModal
        open={editorOpen}
        initialTheme={editorInitial}
        isEditingExisting={editorExisting}
        onClose={() => setEditorOpen(false)}
        onSave={handleSaveCustomTheme}
      />
    </div>
  );
};
