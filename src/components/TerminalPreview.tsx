import React from "react";
import type { ThemePreset } from "../lib/types";
import { resolveOmpColor } from "../lib/themeUtils";

interface TerminalPreviewProps {
  theme: ThemePreset;
  compact?: boolean;
}

export const TerminalPreview: React.FC<TerminalPreviewProps> = ({
  theme,
  compact = false,
}) => {
  const { ui_tokens: ui, omp_palette: omp, psreadline_colors: ps } = theme;
  const osColor = resolveOmpColor(omp, omp.os);
  const pink = resolveOmpColor(omp, omp.pink);
  const lavender = resolveOmpColor(omp, omp.lavender);
  const blue = resolveOmpColor(omp, omp.blue);
  const peach = resolveOmpColor(omp, omp.peach);

  return (
    <div
      className={`rounded-xl border overflow-hidden font-mono select-none ${
        compact ? "text-[10.5px] leading-[1.45]" : "text-[12px] leading-[1.55]"
      }`}
      style={{
        backgroundColor: ui.bg,
        borderColor: ui.border,
        color: ui.fg,
      }}
    >
      {/* Window chrome */}
      <div
        className="flex items-center justify-between px-3 py-1.5 border-b"
        style={{
          backgroundColor: ui.surface,
          borderColor: ui.border,
        }}
      >
        <div className="flex items-center gap-1.5">
          <span
            className="w-2.5 h-2.5 rounded-full"
            style={{ backgroundColor: ui.danger }}
          />
          <span
            className="w-2.5 h-2.5 rounded-full"
            style={{ backgroundColor: ui.warning }}
          />
          <span
            className="w-2.5 h-2.5 rounded-full"
            style={{ backgroundColor: ui.success }}
          />
        </div>
        <span style={{ color: ui.muted }} className="text-[10px]">
          PowerShell · {theme.name}
        </span>
        <span className="w-9" />
      </div>

      {/* Terminal body */}
      <div className={compact ? "p-2.5 space-y-1.5" : "p-3.5 space-y-2.5"}>
        {/* Oh My Posh prompt pills */}
        <div className="flex flex-wrap items-center gap-1">
          <span
            className="px-1.5 py-0.5 rounded font-semibold"
            style={{ backgroundColor: osColor, color: ui.bg }}
          >
            ⊞
          </span>
          <span
            className="px-1.5 py-0.5 rounded font-semibold"
            style={{ backgroundColor: pink, color: ui.bg }}
          >
            dev
          </span>
          <span
            className="px-1.5 py-0.5 rounded font-semibold"
            style={{ backgroundColor: lavender, color: ui.bg }}
          >
            ~/Vellum
          </span>
          <span
            className="px-1.5 py-0.5 rounded font-semibold"
            style={{ backgroundColor: blue, color: ui.bg }}
          >
            main ≡
          </span>
          <span
            className="px-1.5 py-0.5 rounded font-semibold"
            style={{ backgroundColor: peach, color: ui.bg }}
          >
            12ms
          </span>
        </div>

        {/* ls (eza) */}
        <div className="space-y-0.5">
          <div>
            <span style={{ color: ui.success }}>❯</span>{" "}
            <span style={{ color: ui.accent_2 }}>ls</span>
          </div>
          <div className="flex flex-wrap gap-x-3 gap-y-0.5 pl-3">
            <span style={{ color: ui.accent_2 }}>src/</span>
            <span style={{ color: ui.accent_2 }}>src-tauri/</span>
            <span style={{ color: ui.fg }}>Cargo.toml</span>
            <span style={{ color: ui.success }}>vellum.toml</span>
          </div>
        </div>

        {!compact && (
          <>
            {/* bat preview */}
            <div className="space-y-0.5">
              <div>
                <span style={{ color: ui.success }}>❯</span>{" "}
                <span style={{ color: ui.accent_2 }}>cat</span>{" "}
                <span style={{ color: ui.fg }}>vellum.toml</span>
              </div>
              <div
                className="rounded-lg border px-2.5 py-1.5 text-[11px]"
                style={{
                  backgroundColor: ui.surface,
                  borderColor: ui.border,
                }}
              >
                <div className="flex gap-2">
                  <span style={{ color: ui.muted }}>1</span>
                  <span>
                    <span style={{ color: ui.accent }}>active_theme_id</span>{" "}
                    = <span style={{ color: ui.success }}>"{theme.id}"</span>
                  </span>
                </div>
                <div className="flex gap-2">
                  <span style={{ color: ui.muted }}>2</span>
                  <span>
                    <span style={{ color: ui.accent }}>delta_theme</span> ={" "}
                    <span style={{ color: ui.success }}>"{theme.delta_theme}"</span>
                  </span>
                </div>
              </div>
            </div>

            {/* delta diff preview */}
            <div
              className="rounded-lg border overflow-hidden text-[11px]"
              style={{ borderColor: ui.border }}
            >
              <div
                className="px-2.5 py-0.5 flex items-center justify-between"
                style={{ backgroundColor: ui.surface_alt, color: ui.muted }}
              >
                <span>delta · git diff</span>
                <span>src/main.rs</span>
              </div>
              <div
                className="px-2.5 py-0.5"
                style={{
                  backgroundColor: `color-mix(in srgb, ${ui.danger} 16%, ${ui.bg})`,
                  color: ui.fg,
                }}
              >
                <span style={{ color: ui.danger }}>-</span>{" "}
                <span>let theme = "default";</span>
              </div>
              <div
                className="px-2.5 py-0.5"
                style={{
                  backgroundColor: `color-mix(in srgb, ${ui.success} 16%, ${ui.bg})`,
                  color: ui.fg,
                }}
              >
                <span style={{ color: ui.success }}>+</span>{" "}
                <span>let theme = "{theme.id}";</span>
              </div>
            </div>
          </>
        )}

        {/* PSReadLine inline + list prediction */}
        <div className="space-y-1">
          <div>
            <span style={{ color: ui.success }}>❯</span>{" "}
            <span>git </span>
            <span style={{ color: ps.inline_prediction }}>
              diff --stat
            </span>
          </div>
          {!compact && (
            <div
              className="rounded-lg border px-2 py-1 text-[11px] space-y-0.5"
              style={{
                backgroundColor: ui.surface,
                borderColor: ui.border,
              }}
            >
              <div
                className="px-1.5 py-0.5 rounded"
                style={{
                  backgroundColor: ps.list_prediction_selected,
                  color: ui.fg,
                }}
              >
                &gt; git diff --stat
              </div>
              <div className="px-1.5" style={{ color: ps.list_prediction }}>
                &nbsp; git status -sb
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
