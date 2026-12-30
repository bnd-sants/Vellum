import type { OmpPalette, ThemePreset } from "./types";

/**
 * Aplica os tokens do tema selecionado diretamente nas variáveis CSS do :root
 * para que a própria interface do Vellum acompanhe o tema do terminal.
 */
export function applyUiTokensToRoot(theme: ThemePreset): void {
  const root = document.documentElement;
  const t = theme.ui_tokens;
  root.style.setProperty("--v-bg", t.bg);
  root.style.setProperty("--v-surface", t.surface);
  root.style.setProperty("--v-surface-alt", t.surface_alt);
  root.style.setProperty("--v-border", t.border);
  root.style.setProperty("--v-fg", t.fg);
  root.style.setProperty("--v-muted", t.muted);
  root.style.setProperty("--v-accent", t.accent);
  root.style.setProperty("--v-accent-2", t.accent_2);
  root.style.setProperty("--v-danger", t.danger);
  root.style.setProperty("--v-success", t.success);
  root.style.setProperty("--v-warning", t.warning);
  root.style.colorScheme = theme.is_dark ? "dark" : "light";
}

/**
 * Resolve referências Oh My Posh do tipo `p:os`, `p:blue`, etc.
 */
export function resolveOmpColor(palette: OmpPalette, value: string): string {
  if (!value.startsWith("p:")) return value;
  const key = value.slice(2) as keyof OmpPalette;
  const target = palette[key];
  if (typeof target === "string" && !target.startsWith("p:")) {
    return target;
  }
  return "#89b4fa";
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatDateTime(isoOrText: string): string {
  if (!isoOrText) return "—";
  const parsed = new Date(isoOrText);
  if (Number.isNaN(parsed.getTime())) return isoOrText;
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(parsed);
}

function canonicalizeValue(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(canonicalizeValue);
  }
  if (value && typeof value === "object") {
    const record = value as Record<string, unknown>;
    const sorted: Record<string, unknown> = {};
    for (const key of Object.keys(record).sort()) {
      const entry = record[key];
      if (entry !== undefined) {
        sorted[key] = canonicalizeValue(entry);
      }
    }
    return sorted;
  }
  return value;
}

/**
 * Comparação estrutural determinística independente da ordem das chaves JSON.
 */
export function deepEqualJson(a: unknown, b: unknown): boolean {
  return (
    JSON.stringify(canonicalizeValue(a)) ===
    JSON.stringify(canonicalizeValue(b))
  );
}
