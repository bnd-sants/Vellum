import React, { useEffect, useMemo, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Gauge,
  Loader2,
  Pause,
  Play,
  Repeat,
  RotateCcw,
  Terminal,
} from "lucide-react";
import { Modal } from "./Modal";
import {
  getToolDemo,
  type DemoLine,
  type DemoSegment,
  type DemoTokenTone,
  type ScreencastScreen,
  type ToolDemoSpec,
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

const SPEEDS = [0.75, 1, 1.5] as const;

function formatClock(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

const RenderSegments: React.FC<{ segments: DemoSegment[] }> = ({ segments }) => (
  <>
    {segments.map((seg, idx) => (
      <span
        key={idx}
        className={seg.highlightBg ? "rounded px-0.5" : undefined}
        style={{
          color: TONE_COLOR[seg.tone ?? "default"],
          fontWeight: seg.tone === "bold" ? 700 : undefined,
          backgroundColor:
            seg.highlightBg === "add"
              ? "color-mix(in srgb, var(--v-success) 20%, transparent)"
              : seg.highlightBg === "remove"
                ? "color-mix(in srgb, var(--v-danger) 20%, transparent)"
                : seg.highlightBg === "accent"
                  ? "color-mix(in srgb, var(--v-accent) 22%, transparent)"
                  : undefined,
        }}
      >
        {seg.text}
      </span>
    ))}
  </>
);

const RenderLines: React.FC<{ lines: DemoLine[] }> = ({ lines }) => (
  <div className="space-y-0.5">
    {lines.map((line, i) => (
      <div key={i} className="whitespace-pre min-h-[1.25em]">
        <RenderSegments segments={line.segments} />
      </div>
    ))}
  </div>
);

const OmpPrompt: React.FC<{ cwd: string; command: string; showCursor?: boolean }> = ({
  cwd,
  command,
  showCursor,
}) => (
  <div className="flex flex-wrap items-center gap-1.5 whitespace-pre">
    <span
      className="px-1.5 py-[1px] rounded text-[10.5px] font-semibold"
      style={{
        backgroundColor: "color-mix(in srgb, var(--v-accent) 22%, transparent)",
        color: "var(--v-accent)",
      }}
    >
      {cwd}
    </span>
    <span
      className="px-1.5 py-[1px] rounded text-[10.5px]"
      style={{
        backgroundColor: "color-mix(in srgb, var(--v-accent-2) 18%, transparent)",
        color: "var(--v-accent-2)",
      }}
    >
      main
    </span>
    <span style={{ color: "var(--v-success)" }}>&gt;</span>
    <span style={{ color: "var(--v-fg)", fontWeight: 500 }}>{command}</span>
    {showCursor && <span className="v-cursor" />}
  </div>
);

const ScreenViewport: React.FC<{
  screen: ScreencastScreen;
  stepProgress: number;
  compact?: boolean;
}> = ({ screen, stepProgress, compact }) => {
  const pad = compact ? "p-3 text-[11px]" : "p-4 text-[12px]";

  if (screen.kind === "terminal") {
    const active = screen.activePrompt;
    const shownCmd = active
      ? active.typing
        ? active.command.slice(
            0,
            Math.max(
              0,
              Math.ceil(active.command.length * Math.min(1, stepProgress * 1.25)),
            ),
          )
        : active.command
      : "";

    const shownLines =
      active?.lines && active.lines.length > 0
        ? active.lines.slice(
            0,
            Math.max(1, Math.ceil(active.lines.length * Math.min(1, stepProgress * 2.2))),
          )
        : [];

    return (
      <div className={`${pad} space-y-2.5 leading-relaxed font-mono`}>
        {screen.history?.map((block, idx) => (
          <div key={idx} className="space-y-1 opacity-70">
            <OmpPrompt cwd={block.cwd} command={block.command} />
            {block.lines.length > 0 && <RenderLines lines={block.lines} />}
          </div>
        ))}

        {active && (
          <div className="space-y-1.5">
            <OmpPrompt
              cwd={active.cwd}
              command={shownCmd}
              showCursor={!active.lines || active.lines.length === 0}
            />
            {shownLines.length > 0 && <RenderLines lines={shownLines} />}
            {active.lines &&
              active.lines.length > 0 &&
              shownLines.length >= active.lines.length && (
                <div className="pt-1">
                  <OmpPrompt cwd={active.cwd} command="" showCursor />
                </div>
              )}
          </div>
        )}
      </div>
    );
  }

  if (screen.kind === "delta") {
    return (
      <div className={`${pad} font-mono space-y-2`}>
        <div className="flex items-center justify-between pb-1.5 border-b border-border/70">
          <span className="font-bold text-text">Δ {screen.file}</span>
          <span className="text-[10.5px] text-muted">delta · side-by-side</span>
        </div>
        <div className="rounded-lg border border-border/70 overflow-hidden divide-y divide-border/40">
          {screen.rows.map((row, idx) => {
            const focused = screen.highlightRow === idx;
            return (
              <div
                key={idx}
                className="grid grid-cols-2 divide-x divide-border/50 transition-colors"
                style={
                  focused
                    ? {
                        boxShadow:
                          "inset 0 0 0 1px color-mix(in srgb, var(--v-accent) 45%, transparent)",
                      }
                    : undefined
                }
              >
                <div
                  className="px-2 py-1 whitespace-pre overflow-hidden text-ellipsis"
                  style={{
                    backgroundColor:
                      row.leftKind === "remove"
                        ? "color-mix(in srgb, var(--v-danger) 11%, transparent)"
                        : undefined,
                  }}
                >
                  <span className="text-muted mr-2 select-none">{row.leftNo}</span>
                  {row.left && <RenderSegments segments={row.left} />}
                </div>
                <div
                  className="px-2 py-1 whitespace-pre overflow-hidden text-ellipsis"
                  style={{
                    backgroundColor:
                      row.rightKind === "add"
                        ? "color-mix(in srgb, var(--v-success) 11%, transparent)"
                        : undefined,
                  }}
                >
                  <span className="text-muted mr-2 select-none">{row.rightNo}</span>
                  {row.right && <RenderSegments segments={row.right} />}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  if (screen.kind === "fzf") {
    const shownQuery = screen.typingQuery
      ? screen.query.slice(
          0,
          Math.max(1, Math.ceil(screen.query.length * Math.min(1, stepProgress * 1.5))),
        )
      : screen.query;

    return (
      <div className={`${pad} font-mono grid grid-cols-12 gap-2.5 h-full`}>
        {/* Left fuzzy picker */}
        <div className="col-span-7 flex flex-col gap-1.5 min-w-0">
          <div className="flex items-center gap-1.5 px-2 py-1 rounded-lg border border-accent/45 bg-surface/60">
            <span className="text-accent font-bold">&gt;</span>
            <span className="text-text font-medium">{shownQuery}</span>
            <span className="v-cursor" />
            <span className="ml-auto text-[10px] text-muted v-tabular">
              {screen.matches.length}/{screen.totalCount}
            </span>
          </div>

          <div className="space-y-0.5">
            {screen.matches.map((item, idx) => {
              const selected = idx === screen.selectedIdx;
              const matchSet = new Set(item.matchIndices ?? []);
              return (
                <div
                  key={item.path}
                  className="px-2 py-1 rounded-md truncate transition-colors"
                  style={
                    selected
                      ? {
                          backgroundColor:
                            "color-mix(in srgb, var(--v-accent) 18%, var(--v-surface-alt))",
                        }
                      : undefined
                  }
                >
                  <span className={selected ? "text-accent mr-1" : "text-transparent mr-1"}>
                    ▸
                  </span>
                  {item.path.split("").map((ch, cIdx) => (
                    <span
                      key={cIdx}
                      style={{
                        color: matchSet.has(cIdx)
                          ? "var(--v-warning)"
                          : selected
                            ? "var(--v-fg)"
                            : "var(--v-muted)",
                        fontWeight: matchSet.has(cIdx) || selected ? 600 : undefined,
                      }}
                    >
                      {ch}
                    </span>
                  ))}
                </div>
              );
            })}
          </div>
        </div>

        {/* Right live preview pane */}
        <div className="col-span-5 rounded-lg border border-border/75 bg-surface/40 p-2.5 space-y-1.5 overflow-hidden">
          <div className="text-[10.5px] font-semibold text-accent-2 border-b border-border/60 pb-1 truncate">
            {screen.previewTitle}
          </div>
          <RenderLines lines={screen.previewLines} />
        </div>
      </div>
    );
  }

  if (screen.kind === "lazygit") {
    const commitMsg = screen.commitModal
      ? screen.commitModal.typing
        ? screen.commitModal.message.slice(
            0,
            Math.max(
              1,
              Math.ceil(
                screen.commitModal.message.length * Math.min(1, stepProgress * 1.4),
              ),
            ),
          )
        : screen.commitModal.message
      : "";

    return (
      <div className={`${pad} font-mono relative space-y-2`}>
        <div className="grid grid-cols-12 gap-2">
          {/* Left Files pane */}
          <div
            className="col-span-5 rounded-lg border p-2 space-y-1.5"
            style={{
              borderColor:
                screen.activePane === "files"
                  ? "var(--v-accent)"
                  : "color-mix(in srgb, var(--v-border) 75%, transparent)",
            }}
          >
            <div className="text-[10.5px] font-semibold text-accent">[2] Files</div>
            <div className="space-y-1">
              {screen.files.map((f, idx) => {
                const selected = idx === screen.selectedFileIdx;
                return (
                  <div
                    key={f.name}
                    className="flex items-center gap-1.5 px-1.5 py-0.5 rounded truncate"
                    style={
                      selected
                        ? {
                            backgroundColor:
                              "color-mix(in srgb, var(--v-accent) 18%, var(--v-surface-alt))",
                          }
                        : undefined
                    }
                  >
                    <span
                      className="font-bold"
                      style={{
                        color: f.staged ? "var(--v-success)" : "var(--v-warning)",
                      }}
                    >
                      {f.status}
                    </span>
                    <span className="truncate text-text">{f.name}</span>
                  </div>
                );
              })}
            </div>
          </div>

          {/* Right Diff pane */}
          <div className="col-span-7 rounded-lg border border-border/75 p-2 space-y-1.5 overflow-hidden">
            <div className="text-[10.5px] font-semibold text-accent-2">Diff</div>
            <RenderLines lines={screen.diffLines} />
          </div>
        </div>

        {/* Commit modal overlay */}
        {screen.commitModal && (
          <div
            className="rounded-lg border p-2.5 space-y-1 shadow-lg"
            style={{
              backgroundColor: "var(--v-surface)",
              borderColor: "var(--v-accent)",
            }}
          >
            <div className="flex items-center justify-between text-[10.5px]">
              <span className="text-accent font-semibold">Commit message</span>
              <span className="text-muted">{screen.statusBanner}</span>
            </div>
            <div className="px-2 py-1 rounded bg-canvas border border-border/80 text-text">
              {commitMsg}
              <span className="v-cursor ml-0.5" />
            </div>
          </div>
        )}

        <div className="text-[10.5px] text-muted flex flex-wrap gap-3 pt-0.5">
          <span>
            <strong className="text-accent">space</strong> stage
          </span>
          <span>
            <strong className="text-accent">c</strong> commit
          </span>
          <span>
            <strong className="text-accent">P</strong> push
          </span>
          <span>
            <strong className="text-accent">q</strong> sair
          </span>
        </div>
      </div>
    );
  }

  if (screen.kind === "yazi") {
    return (
      <div className={`${pad} font-mono space-y-2`}>
        <div className="text-[10.5px] text-accent-2 truncate">{screen.cwd}</div>
        <div className="grid grid-cols-12 gap-2">
          <div className="col-span-3 rounded-lg border border-border/60 p-2 space-y-0.5 text-muted">
            {screen.parent.map((p) => (
              <div key={p} className="truncate">
                {p}
              </div>
            ))}
          </div>
          <div className="col-span-4 rounded-lg border border-accent/55 p-2 space-y-0.5">
            {screen.current.map((item, idx) => {
              const sel = idx === screen.selectedIdx;
              return (
                <div
                  key={item.name}
                  className="px-1.5 py-0.5 rounded truncate"
                  style={
                    sel
                      ? {
                          backgroundColor:
                            "color-mix(in srgb, var(--v-accent) 22%, var(--v-surface-alt))",
                          color: "var(--v-fg)",
                          fontWeight: 600,
                        }
                      : { color: item.isDir ? "var(--v-accent-2)" : "var(--v-fg)" }
                  }
                >
                  {item.name}
                </div>
              );
            })}
          </div>
          <div className="col-span-5 rounded-lg border border-border/70 bg-surface/40 p-2 space-y-1 overflow-hidden">
            <div className="text-[10px] text-accent font-semibold border-b border-border/60 pb-0.5 truncate">
              {screen.previewTitle}
            </div>
            <RenderLines lines={screen.previewLines} />
          </div>
        </div>
        <div className="flex items-center justify-between text-[10.5px] text-muted">
          <span className="text-success font-semibold">NOR</span>
          <span>
            <strong className="text-accent">→</strong> entrar ·{" "}
            <strong className="text-accent">q</strong> sair &amp; cd
          </span>
        </div>
      </div>
    );
  }

  // bottom TUI
  const ramPct = Math.round((screen.ramUsedGb / screen.ramTotalGb) * 100);
  const sparkPoints = screen.cpuSeries
    .map((v, i) => {
      const x = (i / Math.max(1, screen.cpuSeries.length - 1)) * 180;
      const y = 34 - (v / 50) * 30;
      return `${x.toFixed(1)},${Math.max(2, y).toFixed(1)}`;
    })
    .join(" ");

  return (
    <div className={`${pad} font-mono space-y-2.5`}>
      <div className="grid grid-cols-2 gap-2.5">
        <div className="rounded-lg border border-border/75 p-2 space-y-1">
          <div className="flex items-center justify-between text-[10.5px]">
            <span className="text-accent-2 font-semibold">CPU</span>
            <span className="text-text font-bold v-tabular">{screen.cpuPct}%</span>
          </div>
          <svg viewBox="0 0 180 36" className="w-full h-9 overflow-visible">
            <polyline
              fill="none"
              stroke="var(--v-accent)"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
              points={sparkPoints}
            />
          </svg>
        </div>

        <div className="rounded-lg border border-border/75 p-2 space-y-2">
          <div className="flex items-center justify-between text-[10.5px]">
            <span className="text-success font-semibold">RAM</span>
            <span className="text-text font-bold v-tabular">
              {screen.ramUsedGb.toFixed(1)}/{screen.ramTotalGb} GB
            </span>
          </div>
          <div className="h-2.5 w-full rounded-full bg-surface-alt overflow-hidden">
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{
                width: `${ramPct}%`,
                backgroundColor: "var(--v-success)",
              }}
            />
          </div>
          <div className="text-[10px] text-muted v-tabular">Uso atual: {ramPct}%</div>
        </div>
      </div>

      <div className="rounded-lg border border-border/75 overflow-hidden">
        <div className="grid grid-cols-[62px_1fr_68px_68px] px-2.5 py-1 border-b border-border/60 text-[10.5px] text-muted bg-surface/50">
          <span>PID</span>
          <span>Processo</span>
          <span className={screen.sortBy === "CPU%" ? "text-accent font-semibold" : ""}>
            CPU% {screen.sortBy === "CPU%" ? "▼" : ""}
          </span>
          <span className={screen.sortBy === "MEM%" ? "text-accent font-semibold" : ""}>
            MEM% {screen.sortBy === "MEM%" ? "▼" : ""}
          </span>
        </div>
        <div className="divide-y divide-border/40">
          {screen.processes.map((p) => (
            <div
              key={p.pid}
              className="grid grid-cols-[62px_1fr_68px_68px] px-2.5 py-1 v-tabular"
            >
              <span className="text-muted">{p.pid}</span>
              <span className={p.hot ? "text-warning font-semibold" : "text-text"}>
                {p.name}
              </span>
              <span className={p.hot ? "text-warning" : "text-text"}>{p.cpu}</span>
              <span className="text-accent-2">{p.mem}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};

interface ScreencastPlayerProps {
  demo: ToolDemoSpec;
  compact?: boolean;
}

export const ScreencastPlayer: React.FC<ScreencastPlayerProps> = ({
  demo,
  compact = false,
}) => {
  const [playing, setPlaying] = useState(true);
  const [loop, setLoop] = useState(true);
  const [speedIdx, setSpeedIdx] = useState(1); // 1x
  const [elapsedMs, setElapsedMs] = useState(0);
  const [copied, setCopied] = useState(false);

  const speed = SPEEDS[speedIdx];

  const { totalDurationMs, stepOffsets } = useMemo(() => {
    let acc = 0;
    const offsets: number[] = [];
    for (const st of demo.steps) {
      offsets.push(acc);
      acc += st.durationMs;
    }
    return { totalDurationMs: Math.max(1, acc), stepOffsets: offsets };
  }, [demo]);

  // Reset timeline when switching demo
  useEffect(() => {
    setElapsedMs(0);
    setPlaying(true);
  }, [demo.toolId]);

  const lastTickRef = useRef<number | null>(null);

  useEffect(() => {
    if (!playing) {
      lastTickRef.current = null;
      return;
    }

    let rafId = 0;
    const tick = (now: number) => {
      if (lastTickRef.current !== null) {
        const dt = (now - lastTickRef.current) * speed;
        setElapsedMs((prev) => {
          const next = prev + dt;
          if (next >= totalDurationMs) {
            if (loop) return next % totalDurationMs;
            setPlaying(false);
            return totalDurationMs;
          }
          return next;
        });
      }
      lastTickRef.current = now;
      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => {
      window.cancelAnimationFrame(rafId);
      lastTickRef.current = null;
    };
  }, [playing, speed, loop, totalDurationMs]);

  // Locate active step + local progress (0..1)
  let stepIdx = demo.steps.length - 1;
  for (let i = 0; i < demo.steps.length; i++) {
    const start = stepOffsets[i];
    const end = start + demo.steps[i].durationMs;
    if (elapsedMs < end) {
      stepIdx = i;
      break;
    }
  }
  const activeStep = demo.steps[stepIdx] ?? demo.steps[0];
  const stepStart = stepOffsets[stepIdx] ?? 0;
  const stepProgress = Math.min(
    1,
    Math.max(0, (elapsedMs - stepStart) / Math.max(1, activeStep.durationMs)),
  );
  const progressPct = Math.min(100, (elapsedMs / totalDurationMs) * 100);

  const handleScrub = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    setElapsedMs(ratio * totalDurationMs);
  };

  const handleJumpStep = (idx: number) => {
    setElapsedMs(stepOffsets[idx] ?? 0);
    setPlaying(true);
  };

  const handleCopy = () => {
    void navigator.clipboard?.writeText(demo.copyCommand).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };

  const isClickActive = Boolean(activeStep.cursor.click && stepProgress < 0.45);

  return (
    <div className="space-y-2.5">
      {/* Chapter pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        {demo.steps.map((st, idx) => {
          const isCurrent = idx === stepIdx;
          const isPast = idx < stepIdx;
          return (
            <button
              key={st.id}
              type="button"
              onClick={() => handleJumpStep(idx)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] border transition-all"
              style={
                isCurrent
                  ? {
                      backgroundColor:
                        "color-mix(in srgb, var(--v-accent) 16%, var(--v-surface-alt))",
                      borderColor:
                        "color-mix(in srgb, var(--v-accent) 50%, transparent)",
                      color: "var(--v-fg)",
                      fontWeight: 600,
                    }
                  : {
                      backgroundColor: "var(--v-surface)",
                      borderColor:
                        "color-mix(in srgb, var(--v-border) 70%, transparent)",
                      color: isPast ? "var(--v-fg)" : "var(--v-muted)",
                    }
              }
            >
              <span className="font-mono text-[10px] opacity-75">{idx + 1}.</span>
              <span>{st.label}</span>
            </button>
          );
        })}
      </div>

      {/* Interactive Screencast Stage */}
      <div
        className="relative rounded-2xl border overflow-hidden select-none shadow-lg"
        style={{
          backgroundColor: "color-mix(in srgb, var(--v-bg) 94%, #000 6%)",
          borderColor: "color-mix(in srgb, var(--v-border) 85%, transparent)",
        }}
      >
        {/* Authentic Windows Terminal Tab Bar */}
        <div
          className="flex items-center justify-between gap-2 px-3 py-2 border-b text-[11px]"
          style={{
            backgroundColor: "color-mix(in srgb, var(--v-surface) 82%, var(--v-bg))",
            borderColor: "color-mix(in srgb, var(--v-border) 70%, transparent)",
          }}
        >
          <div className="flex items-center gap-2 min-w-0">
            <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-t-lg rounded-b-sm bg-canvas border border-border/70 text-text font-medium">
              <Terminal className="w-3 h-3 text-accent shrink-0" />
              <span className="truncate">PowerShell 7 · {demo.toolId}</span>
            </div>
            <span className="text-muted/70 text-[10px] hidden sm:inline">
              Demo interativa · Tema ao vivo
            </span>
          </div>

          <button
            type="button"
            onClick={handleCopy}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10.5px] text-muted hover:text-text hover:bg-surface-alt/70 transition-colors shrink-0"
            title={`Copiar "${demo.copyCommand}"`}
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

        {/* Main Viewport */}
        <div
          className={`relative overflow-hidden ${
            compact ? "h-[205px]" : "h-[268px]"
          }`}
        >
          <ScreenViewport
            screen={activeStep.screen}
            stepProgress={stepProgress}
            compact={compact}
          />

          {/* Floating Keystroke HUD (bottom-right) */}
          {activeStep.keys && activeStep.keys.length > 0 && (
            <div
              key={`${activeStep.id}-keys`}
              className="v-keycap-pop pointer-events-none absolute right-3 bottom-3 flex items-center gap-1 px-2.5 py-1.5 rounded-xl border backdrop-blur-md shadow-md"
              style={{
                backgroundColor: "color-mix(in srgb, var(--v-surface) 84%, transparent)",
                borderColor: "color-mix(in srgb, var(--v-accent) 42%, var(--v-border))",
              }}
            >
              {activeStep.keys.map((k, i) => (
                <React.Fragment key={`${k}-${i}`}>
                  {i > 0 && <span className="text-[10px] text-muted">+</span>}
                  <kbd className="v-kbd text-text font-semibold">{k}</kbd>
                </React.Fragment>
              ))}
            </div>
          )}

          {/* Animated Virtual Mouse Cursor + Click Ripple */}
          <div
            className="pointer-events-none absolute z-20"
            style={{
              left: `${activeStep.cursor.x}%`,
              top: `${activeStep.cursor.y}%`,
              transition:
                "left 520ms cubic-bezier(0.22, 1, 0.36, 1), top 520ms cubic-bezier(0.22, 1, 0.36, 1)",
            }}
          >
            {isClickActive && (
              <span
                key={`${activeStep.id}-ripple`}
                className="v-click-ripple absolute left-0 top-0 h-6 w-6 rounded-full border-2"
                style={{
                  borderColor: "var(--v-accent)",
                  backgroundColor: "color-mix(in srgb, var(--v-accent) 22%, transparent)",
                }}
              />
            )}
            <svg
              width="20"
              height="20"
              viewBox="0 0 24 24"
              className="drop-shadow-[0_2px_6px_rgba(0,0,0,0.6)] transition-transform duration-150"
              style={{
                transform: isClickActive ? "scale(0.86)" : "scale(1)",
              }}
            >
              <path
                d="M4 2.5L4 19.5L8.8 15.2L12.1 21.5L14.7 20.1L11.4 13.8L17.8 13.5L4 2.5Z"
                fill="#ffffff"
                stroke="#0f111a"
                strokeWidth="1.8"
                strokeLinejoin="round"
              />
            </svg>
          </div>
        </div>

        {/* Subtitle / Narration Bar */}
        <div
          className="px-3.5 py-2 border-t text-[12px] text-text/90 flex items-center justify-between gap-3"
          style={{
            backgroundColor: "color-mix(in srgb, var(--v-surface) 72%, var(--v-bg))",
            borderColor: "color-mix(in srgb, var(--v-border) 65%, transparent)",
          }}
        >
          <p className="truncate">{activeStep.caption}</p>
          <span className="font-mono text-[10.5px] text-muted shrink-0 v-tabular">
            {stepIdx + 1}/{demo.steps.length}
          </span>
        </div>

        {/* Video-style Player Controls */}
        <div
          className="px-3 py-2 border-t flex items-center gap-2.5"
          style={{
            backgroundColor: "color-mix(in srgb, var(--v-surface) 92%, var(--v-bg))",
            borderColor: "color-mix(in srgb, var(--v-border) 70%, transparent)",
          }}
        >
          <button
            type="button"
            onClick={() => {
              if (!playing && elapsedMs >= totalDurationMs) {
                setElapsedMs(0);
              }
              setPlaying((p) => !p);
            }}
            className="v-icon-btn h-7 w-7 text-accent"
            title={playing ? "Pausar" : "Reproduzir"}
            aria-label={playing ? "Pausar" : "Reproduzir"}
          >
            {playing ? (
              <Pause className="w-3.5 h-3.5 fill-current" />
            ) : (
              <Play className="w-3.5 h-3.5 fill-current" />
            )}
          </button>

          <button
            type="button"
            onClick={() => {
              setElapsedMs(0);
              setPlaying(true);
            }}
            className="v-icon-btn h-7 w-7"
            title="Reiniciar do começo"
            aria-label="Reiniciar"
          >
            <RotateCcw className="w-3.5 h-3.5" />
          </button>

          {/* Scrubbable progress timeline */}
          <div
            onClick={handleScrub}
            className="relative flex-1 h-5 flex items-center cursor-pointer group"
            title="Clique para avançar ou voltar na demonstração"
          >
            <div className="w-full h-1.5 rounded-full bg-canvas border border-border/60 overflow-hidden">
              <div
                className="h-full rounded-full"
                style={{
                  width: `${progressPct}%`,
                  background:
                    "linear-gradient(90deg, var(--v-accent), var(--v-accent-2))",
                }}
              />
            </div>

            {/* Chapter ticks */}
            {stepOffsets.slice(1).map((offset, idx) => (
              <span
                key={idx}
                className="pointer-events-none absolute top-1/2 -translate-y-1/2 w-[2px] h-2.5 rounded-full bg-canvas/90"
                style={{ left: `${(offset / totalDurationMs) * 100}%` }}
              />
            ))}
          </div>

          <span className="font-mono text-[11px] text-muted v-tabular shrink-0">
            {formatClock(elapsedMs)} / {formatClock(totalDurationMs)}
          </span>

          <button
            type="button"
            onClick={() => setSpeedIdx((i) => (i + 1) % SPEEDS.length)}
            className="v-btn-secondary h-6 px-2 text-[10.5px] font-mono inline-flex items-center gap-1 shrink-0"
            title="Alterar velocidade de reprodução"
          >
            <Gauge className="w-3 h-3 text-accent-2" />
            <span>{speed}x</span>
          </button>

          <button
            type="button"
            onClick={() => setLoop((l) => !l)}
            className={`v-icon-btn h-7 w-7 shrink-0 ${loop ? "text-accent" : ""}`}
            title={loop ? "Loop ativado" : "Loop desativado"}
            aria-label="Alternar repetição automática"
          >
            <Repeat className="w-3.5 h-3.5" />
          </button>
        </div>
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

  return (
    <Modal
      open={tool !== null}
      onClose={onClose}
      title={tool ? `Demonstração interativa · ${tool.display_name}` : ""}
      subtitle={demo?.tagline ?? tool?.description}
      maxWidthClass="max-w-[760px]"
      leading={
        <div className="v-tint-accent border p-2 rounded-xl shrink-0">
          <Play className="w-4 h-4 fill-current" />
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
      {tool && demo && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-[12px]">
            <span className="text-muted">
              Substitui:{" "}
              <strong className="text-text font-medium">{demo.replaces}</strong>
            </span>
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

          <ScreencastPlayer demo={demo} />
        </div>
      )}
    </Modal>
  );
};
