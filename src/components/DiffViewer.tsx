import React from "react";
import { CheckCircle2, AlertTriangle } from "lucide-react";
import type { FileDiff } from "../lib/types";

interface DiffViewerProps {
  diff: FileDiff;
  maxHeightClass?: string;
}

export const DiffViewer: React.FC<DiffViewerProps> = ({
  diff,
  maxHeightClass = "max-h-[460px]",
}) => {
  if (diff.is_identical) {
    return (
      <div className="rounded-xl border border-border bg-canvas p-6 flex flex-col items-center justify-center gap-2 text-center">
        <CheckCircle2 className="w-6 h-6 text-success" />
        <p className="text-[13.5px] font-medium text-text">
          Nenhuma diferença encontrada
        </p>
        <p className="text-[12px] text-muted">
          O conteúdo de <code className="font-mono text-[11px]">{diff.old_label}</code> e{" "}
          <code className="font-mono text-[11px]">{diff.new_label}</code> é idêntico.
        </p>
      </div>
    );
  }

  return (
    <div className="rounded-xl border border-border overflow-hidden bg-canvas">
      <div className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2 bg-surface-alt border-b border-border text-[11.5px]">
        <div className="flex flex-wrap items-center gap-2 font-mono text-muted min-w-0">
          <span className="truncate">{diff.old_label}</span>
          <span>→</span>
          <span className="truncate text-text">{diff.new_label}</span>
        </div>
        <div className="flex items-center gap-2 shrink-0 font-mono font-semibold">
          <span className="text-success">+{diff.added}</span>
          <span className="text-danger">-{diff.removed}</span>
          <span className="text-muted font-normal">({diff.unchanged} iguais)</span>
        </div>
      </div>

      {diff.truncated && (
        <div className="px-3.5 py-2 border-b border-border v-tint-warning text-[11.5px] flex items-center gap-1.5">
          <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
          <span>Arquivo muito grande: exibindo blocos removidos/adicionados em modo simplificado.</span>
        </div>
      )}

      <div className={`${maxHeightClass} overflow-auto font-mono text-[12px] leading-[1.55]`}>
        <table className="w-full border-collapse">
          <tbody>
            {diff.lines.map((line, idx) => {
              const isAdd = line.kind === "add";
              const isRem = line.kind === "remove";
              const rowStyle = isAdd
                ? { backgroundColor: "color-mix(in srgb, var(--v-success) 13%, transparent)" }
                : isRem
                  ? { backgroundColor: "color-mix(in srgb, var(--v-danger) 13%, transparent)" }
                  : undefined;
              const prefix = isAdd ? "+" : isRem ? "-" : " ";
              const prefixClass = isAdd
                ? "text-success"
                : isRem
                  ? "text-danger"
                  : "text-muted opacity-50";

              return (
                <tr key={idx} style={rowStyle}>
                  <td className="select-none px-2 py-0.5 text-right text-[10.5px] text-muted border-r border-border w-[42px] opacity-60">
                    {line.old_line ?? ""}
                  </td>
                  <td className="select-none px-2 py-0.5 text-right text-[10.5px] text-muted border-r border-border w-[42px] opacity-60">
                    {line.new_line ?? ""}
                  </td>
                  <td className={`select-none px-2 py-0.5 w-[20px] font-bold ${prefixClass}`}>
                    {prefix}
                  </td>
                  <td className="pr-3 py-0.5 whitespace-pre text-text">
                    {line.text || " "}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
