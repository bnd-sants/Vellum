import React, { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Loader2,
  RotateCcw,
  Terminal,
} from "lucide-react";
import { Modal } from "./Modal";
import {
  getToolDemo,
  type DemoTokenTone,
  type ToolDemoScenario,
} from "../lib/toolDemos";
import type { ToolSpec, ToolStatus } from "../lib/types";

const TONE_COLOR: Record<DemoTokenTone, string> = {
  default: "var(--v-fg)",
  muted: "var(--v-muted)",
  accent: "var(--v-accent)",
  accent2: "var(--v-accent-2)",
  success: "var(--v-success)",
  warning: "var(--v-warning)",
  danger: "var(--v-danger)",
  bold: "var(--v-fg)",
};

interface AnimatedTerminalProps {
  scenario: ToolDemoScenario;
  playKey: number;
  compact?: boolean;
}

export const AnimatedTerminal: React.FC<AnimatedTerminalProps> = ({
  scenario,
  playKey,
  compact = false,
}) => {
  const [typedLen, setTypedLen] = useState(0);
  const [visibleLines, setVisibleLines] = useState(0);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setTypedLen(0);
    setVisibleLines(0);

    let cancelled = false;
    let charIdx = 0;
    let lineTimer: number | undefined;

    const typeTimer = window.setInterval(() => {
      if (cancelled) return;
      charIdx += 1;
      setTypedLen(charIdx);
      if (charIdx >= scenario.command.length) {
        window.clearInterval(typeTimer);
        let lIdx = 0;
        const stepLines = () => {
          if (cancelled) return;
          lIdx += 1;
          setVisibleLines(lIdx);
          if (lIdx < scenario.lines.length) {
            lineTimer = window.setTimeout(
              stepLines,
              scenario.lines[lIdx]?.delayMs ?? 70,
            );
          }
        };
        lineTimer = window.setTimeout(stepLines, 160);
      }
    }, 28);

    return () => {
      cancelled = true;
      window.clearInterval(typeTimer);
      if (lineTimer !== undefined) window.clearTimeout(lineTimer);
    };
  }, [scenario, playKey]);

  const isTyping = typedLen < scenario.command.length;
  const isDone = !isTyping && visibleLines >= scenario.lines.length;

  const handleCopy = () => {
    void navigator.clipboard?.writeText(scenario.command).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };

  return (
    <div
      className="rounded-xl border overflow-hidden font-mono"
      style={{
        backgroundColor: "color-mix(in srgb, var(--v-bg) 94%, #000 6%)",
        borderColor: "color-mix(in srgb, var(--v-border) 85%, transparent)",
      }}
    >
      {/* Terminal window chrome */}
      <div
        className="flex items-center justify-between gap-2 px-3 py-2 border-b text-[11px]"
        style={{
          backgroundColor: "color-mix(in srgb, var(--v-surface) 75%, var(--v-bg))",
          borderColor: "color-mix(in srgb, var(--v-border) 70%, transparent)",
        }}
      >
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-danger/80" />
            <span className="h-2.5 w-2.5 rounded-full bg-warning/80" />
            <span className="h-2.5 w-2.5 rounded-full bg-success/80" />
          </div>
          <span className="text-muted ml-1.5 flex items-center gap-1.5">
            <Terminal className="w-3 h-3 text-accent" />
            <span>PowerShell 7 · {scenario.label}</span>
          </span>
        </div>

        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10.5px] text-muted hover:text-text hover:bg-surface-alt/70 transition-colors"
          title="Copiar comando"
        >
          {copied ? (
            <>
              <Check className="w-3 h-3 text-success" />
              <span className="text-success">Copiado</span>
            </>
          ) : (
            <>
              <Copy className="w-3 h-3" />
              <span>Copiar</span>
            </>
          )}
        </button>
      </div>

      {/* Terminal body */}
      <div
        className={`overflow-x-auto leading-relaxed select-text ${
          compact ? "p-3 text-[11.5px] min-h-[155px]" : "p-4 text-[12.5px] min-h-[210px]"
        }`}
      >
        {/* Prompt line */}
        <div className="whitespace-pre">
          <span style={{ color: "var(--v-accent)" }}>~/Vellum</span>{" "}
          <span style={{ color: "var(--v-accent-2)" }}>main</span>{" "}
          <span style={{ color: "var(--v-success)" }}>&gt;</span>{" "}
          <span style={{ color: "var(--v-fg)", fontWeight: 500 }}>
            {scenario.command.slice(0, typedLen)}
          </span>
          {isTyping && <span className="v-cursor ml-0.5" />}
        </div>

        {/* Output lines */}
        <div className="mt-2 space-y-0.5">
          {scenario.lines.slice(0, visibleLines).map((line, i) => (
            <div key={i} className="whitespace-pre min-h-[1.25em]">
              {line.segments.map((seg, j) => (
                <span
                  key={j}
                  style={{
                    color: TONE_COLOR[seg.tone ?? "default"],
                    fontWeight: seg.tone === "bold" ? 700 : undefined,
                  }}
                >
                  {seg.text}
                </span>
              ))}
            </div>
          ))}
        </div>

        {/* Ready prompt after finish */}
        {isDone && (
          <div className="mt-2 whitespace-pre">
            <span style={{ color: "var(--v-accent)" }}>~/Vellum</span>{" "}
            <span style={{ color: "var(--v-success)" }}>&gt;</span>{" "}
            <span className="v-cursor" />
          </div>
        )}
      </div>
    </div>
  );
};

interface ToolDemoModalProps {
  tool: ToolSpec | null;
  status: ToolStatus | null;
  providerAvailable: boolean;
  canInstall: boolean;
  isBusy: boolean;
  onClose: () => void;
  onInstall: (toolId: string) => void;
}

export const ToolDemoModal: React.FC<ToolDemoModalProps> = ({
  tool,
  status,
  providerAvailable,
  canInstall,
  isBusy,
  onClose,
  onInstall,
}) => {
  const demo = tool ? getToolDemo(tool.id) : null;
  const [scenarioIdx, setScenarioIdx] = useState(0);
  const [playKey, setPlayKey] = useState(1);

  useEffect(() => {
    setScenarioIdx(0);
    setPlayKey((k) => k + 1);
  }, [tool?.id]);

  const scenario = demo?.scenarios[scenarioIdx] ?? demo?.scenarios[0] ?? null;

  return (
    <Modal
      open={tool !== null}
      onClose={onClose}
      title={tool ? `Preview · ${tool.display_name}` : ""}
      subtitle={demo?.tagline ?? tool?.description}
      maxWidthClass="max-w-[700px]"
      leading={
        <div className="v-tint-accent border p-2 rounded-xl shrink-0">
          <Terminal className="w-4 h-4" />
        </div>
      }
      footer={
        tool && (
          <div className="w-full flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              onClick={() => {
                if (/^https?:\/\//i.test(tool.homepage)) {
                  void openUrl(tool.homepage);
                }
              }}
              className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12.5px]"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              <span>Documentação</span>
            </button>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setPlayKey((k) => k + 1)}
                className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12.5px]"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                <span>Reproduzir</span>
              </button>

              {!status?.installed && (
                <button
                  type="button"
                  onClick={() => onInstall(tool.id)}
                  disabled={isBusy || !providerAvailable || !canInstall}
                  className="v-btn-primary inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12.5px]"
                >
                  {isBusy ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <Download className="w-3.5 h-3.5" />
                  )}
                  <span>Instalar {tool.display_name}</span>
                </button>
              )}

              <button
                type="button"
                onClick={onClose}
                className="v-btn-secondary px-3 py-1.5 text-[12.5px]"
              >
                Fechar
              </button>
            </div>
          </div>
        )
      }
    >
      {tool && demo && scenario && (
        <div className="space-y-3.5">
          {/* Scenario tabs + aliases chips */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            {demo.scenarios.length > 1 ? (
              <div className="v-segmented">
                {demo.scenarios.map((sc, idx) => (
                  <button
                    key={sc.id}
                    type="button"
                    data-active={idx === scenarioIdx}
                    onClick={() => {
                      setScenarioIdx(idx);
                      setPlayKey((k) => k + 1);
                    }}
                    className="v-segmented-item"
                  >
                    {sc.label}
                  </button>
                ))}
              </div>
            ) : (
              <span className="text-[12px] text-muted">
                Substitui:{" "}
                <strong className="text-text font-medium">
                  {demo.replaces ?? "—"}
                </strong>
              </span>
            )}

            <div className="flex flex-wrap items-center gap-1.5">
              {demo.aliases.map((alias) => (
                <code
                  key={alias}
                  className="font-mono text-[11px] px-2 py-0.5 rounded-md bg-canvas border border-border text-accent-2"
                >
                  {alias}
                </code>
              ))}
            </div>
          </div>

          <AnimatedTerminal scenario={scenario} playKey={playKey} />

          <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-muted">
            <p className="leading-relaxed">{scenario.caption}</p>
            <span className="font-mono text-[11px] shrink-0 text-muted/85">
              Tema ao vivo
            </span>
          </div>
        </div>
      )}
    </Modal>
  );
};
