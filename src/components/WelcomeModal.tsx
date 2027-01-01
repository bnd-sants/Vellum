import React, { useEffect, useMemo, useState } from "react";
import {
  Activity,
  Archive,
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Check,
  FileCode2,
  HardDrive,
  Palette,
  ShieldCheck,
  Sparkles,
  TerminalSquare,
  Wrench,
  Zap,
} from "lucide-react";
import { AnimatedTerminal } from "./ToolDemoModal";
import { getToolDemo } from "../lib/toolDemos";
import type { AppRoute, ProviderInfo, ThemePreset } from "../lib/types";

const STEP_LABELS = [
  "Introdução",
  "Como configurar",
  "Preview ao vivo",
  "Motor & Tema",
] as const;

const FEATURED_DEMO_IDS = ["eza", "bat", "delta", "lazygit"] as const;

const TAB_GUIDE: Array<{
  route: AppRoute;
  title: string;
  desc: string;
  icon: React.ComponentType<{ className?: string }>;
  tip: string;
}> = [
  {
    route: "tools",
    title: "Ferramentas CLI",
    desc: "Instale, atualize ou remova as 12 CLIs e veja uma demo animada antes de instalar.",
    icon: Wrench,
    tip: "Suporta Scoop e motor próprio GitHub Releases",
  },
  {
    route: "profile",
    title: "Perfil PowerShell",
    desc: "Ligue/desligue cache rápido, PSReadLine, PSFzf, aliases (ls, cat, lg) e funções (y, mkcd, ports).",
    icon: FileCode2,
    tip: "Mostra diff visual antes de aplicar",
  },
  {
    route: "themes",
    title: "Temas unificados",
    desc: "Aplique uma paleta de uma vez no Oh My Posh, bat, delta, fzf, PSReadLine e Windows Terminal.",
    icon: Palette,
    tip: "8 presets verificados + editor customizado",
  },
  {
    route: "cheatsheet",
    title: "Colinha",
    desc: "Edite os atalhos que alimentam o comando ajuda / cheats direto no seu terminal.",
    icon: BookOpen,
    tip: "Sincronizada com os toggles do Perfil",
  },
  {
    route: "backup",
    title: "Backup & Exportar",
    desc: "Exporte tudo em 1 arquivo .toml/.json para replicar em outro PC ou restaure backups automáticos.",
    icon: Archive,
    tip: "Rotação automática mantém os 10 mais recentes",
  },
  {
    route: "diagnostics",
    title: "Diagnóstico",
    desc: "Valida pwsh 7, módulos, PATH ao vivo no Registro e mede o tempo de boot do seu terminal.",
    icon: Activity,
    tip: "Scripts de limpeza com modo dry-run",
  },
];

interface WelcomeModalProps {
  open: boolean;
  providers: ProviderInfo[];
  activeProviderId: string;
  themes: ThemePreset[];
  activeThemeId: string;
  dontShowAgain: boolean;
  onToggleDontShowAgain: (value: boolean) => void;
  onSelectProvider: (providerId: string) => void;
  onPreviewTheme: (theme: ThemePreset) => void;
  onNavigateAndClose: (route: AppRoute) => void;
  onClose: () => void;
}

export const WelcomeModal: React.FC<WelcomeModalProps> = ({
  open,
  providers,
  activeProviderId,
  themes,
  activeThemeId,
  dontShowAgain,
  onToggleDontShowAgain,
  onSelectProvider,
  onPreviewTheme,
  onNavigateAndClose,
  onClose,
}) => {
  const [step, setStep] = useState(0);
  const [selectedDemoId, setSelectedDemoId] =
    useState<(typeof FEATURED_DEMO_IDS)[number]>("eza");
  const [playKey, setPlayKey] = useState(1);

  const demoSpec = useMemo(() => getToolDemo(selectedDemoId), [selectedDemoId]);
  const demoScenario = demoSpec?.scenarios[0] ?? null;

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const isFirst = step === 0;
  const isLast = step === STEP_LABELS.length - 1;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 v-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Portal de Boas-Vindas do Vellum"
        className="w-full max-w-[780px] max-h-[90vh] flex flex-col rounded-2xl v-shell-panel overflow-hidden v-toast-enter"
        style={{ backgroundColor: "var(--v-surface)" }}
      >
        {/* Top stepper bar */}
        <header className="px-6 py-4 border-b border-border/75 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div
              className="flex h-8 w-8 items-center justify-center rounded-xl border"
              style={{
                background:
                  "linear-gradient(135deg, color-mix(in srgb, var(--v-accent) 32%, var(--v-surface-alt)), color-mix(in srgb, var(--v-accent-2) 24%, var(--v-surface-alt)))",
                borderColor: "color-mix(in srgb, var(--v-accent) 45%, transparent)",
              }}
            >
              <TerminalSquare className="w-4 h-4 text-accent" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-[15px] font-bold tracking-tight text-text leading-none">
                  Bem-vindo ao Vellum
                </h2>
                <span className="v-tint-accent border text-[9.5px] font-mono font-semibold px-1.5 py-[2px] rounded-md leading-none">
                  BETA
                </span>
              </div>
              <p className="text-[11.5px] text-muted mt-0.5">
                Guia rápido do seu hub PowerShell moderno
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1">
            {STEP_LABELS.map((label, idx) => {
              const active = idx === step;
              const done = idx < step;
              return (
                <button
                  key={label}
                  type="button"
                  onClick={() => setStep(idx)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11.5px] transition-colors"
                  style={
                    active
                      ? {
                          backgroundColor:
                            "color-mix(in srgb, var(--v-accent) 18%, var(--v-surface-alt))",
                          color: "var(--v-text, var(--v-fg))",
                          boxShadow:
                            "inset 0 0 0 1px color-mix(in srgb, var(--v-accent) 38%, transparent)",
                        }
                      : undefined
                  }
                >
                  <span
                    className={`h-4 w-4 rounded-full text-[10px] font-mono flex items-center justify-center ${
                      done
                        ? "bg-success/20 text-success"
                        : active
                          ? "bg-accent text-canvas font-bold"
                          : "bg-canvas text-muted border border-border/70"
                    }`}
                  >
                    {done ? <Check className="w-2.5 h-2.5" /> : idx + 1}
                  </span>
                  <span className="hidden sm:inline text-muted data-[a=true]:text-text" data-a={active}>
                    {label}
                  </span>
                </button>
              );
            })}
          </div>
        </header>

        {/* Step content */}
        <div className="flex-1 overflow-y-auto px-6 py-5">
          {step === 0 && (
            <div className="space-y-5">
              <div
                className="rounded-2xl border p-5 space-y-2.5"
                style={{
                  background:
                    "linear-gradient(135deg, color-mix(in srgb, var(--v-accent) 14%, var(--v-bg)), color-mix(in srgb, var(--v-accent-2) 10%, var(--v-bg)))",
                  borderColor: "color-mix(in srgb, var(--v-accent) 32%, var(--v-border))",
                }}
              >
                <span className="v-tint-accent border rounded-full px-2.5 py-0.5 text-[10.5px] font-semibold inline-flex items-center gap-1.5">
                  <Sparkles className="w-3 h-3" />
                  Um único lugar para configurar seu PowerShell
                </span>
                <h3 className="text-[21px] font-bold tracking-tight text-text">
                  Bonito, rápido e sem bagunçar o Windows.
                </h3>
                <p className="text-[13px] text-muted leading-relaxed max-w-[600px]">
                  O Vellum unifica a instalação de CLIs, aliases, funções utilitárias,
                  temas e colinha de atalhos — substituindo a edição manual do{" "}
                  <code className="font-mono text-[12px] text-accent-2">
                    Microsoft.PowerShell_profile.ps1
                  </code>.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <div className="rounded-xl bg-canvas/80 border border-border/75 p-4 space-y-1.5">
                  <Zap className="w-4 h-4 text-accent" />
                  <h4 className="text-[13px] font-semibold text-text">
                    Zero segundo plano
                  </h4>
                  <p className="text-[12px] text-muted leading-relaxed">
                    Abre só quando você quer ajustar algo e fecha sem consumir RAM.
                  </p>
                </div>

                <div className="rounded-xl bg-canvas/80 border border-border/75 p-4 space-y-1.5">
                  <ShieldCheck className="w-4 h-4 text-success" />
                  <h4 className="text-[13px] font-semibold text-text">
                    Backup automático
                  </h4>
                  <p className="text-[12px] text-muted leading-relaxed">
                    Gera <code className="font-mono text-[11px]">vellum-generated.ps1</code>{" "}
                    e faz backup antes de cada alteração.
                  </p>
                </div>

                <div className="rounded-xl bg-canvas/80 border border-border/75 p-4 space-y-1.5">
                  <HardDrive className="w-4 h-4 text-accent-2" />
                  <h4 className="text-[13px] font-semibold text-text">
                    2 motores plugáveis
                  </h4>
                  <p className="text-[12px] text-muted leading-relaxed">
                    Use <strong>Scoop</strong> ou o motor próprio{" "}
                    <strong>GitHub Releases</strong> (SHA-256 + paralelo).
                  </p>
                </div>
              </div>
            </div>
          )}

          {step === 1 && (
            <div className="space-y-4">
              <div>
                <h3 className="text-[17px] font-bold text-text">
                  Como configurar cada área do Hub
                </h3>
                <p className="text-[12.5px] text-muted mt-0.5">
                  Clique em qualquer card para ir direto para aquela aba depois — ou use{" "}
                  <kbd className="v-kbd">Ctrl K</kbd> a qualquer momento.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                {TAB_GUIDE.map((item) => {
                  const Icon = item.icon;
                  return (
                    <button
                      key={item.route}
                      type="button"
                      onClick={() => onNavigateAndClose(item.route)}
                      className="rounded-xl bg-canvas/80 border border-border/75 p-3.5 text-left hover:border-accent/60 transition-colors space-y-1.5 group"
                    >
                      <div className="flex items-center gap-2.5">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-surface border border-border/80 text-accent group-hover:border-accent/50">
                          <Icon className="w-3.5 h-3.5" />
                        </span>
                        <span className="text-[13.5px] font-semibold text-text">
                          {item.title}
                        </span>
                      </div>
                      <p className="text-[12px] text-muted leading-relaxed">
                        {item.desc}
                      </p>
                      <p className="text-[11px] font-mono text-accent-2">
                        {item.tip}
                      </p>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {step === 2 && demoScenario && demoSpec && (
            <div className="space-y-3.5">
              <div className="flex flex-wrap items-end justify-between gap-2">
                <div>
                  <h3 className="text-[17px] font-bold text-text">
                    Veja as CLIs em ação
                  </h3>
                  <p className="text-[12.5px] text-muted mt-0.5">
                    Na aba <strong>Ferramentas</strong>, todas as 12 CLIs têm uma demo animada no tema ativo.
                  </p>
                </div>

                <div className="v-segmented">
                  {FEATURED_DEMO_IDS.map((id) => (
                    <button
                      key={id}
                      type="button"
                      data-active={selectedDemoId === id}
                      onClick={() => {
                        setSelectedDemoId(id);
                        setPlayKey((k) => k + 1);
                      }}
                      className="v-segmented-item font-mono"
                    >
                      {id}
                    </button>
                  ))}
                </div>
              </div>

              <AnimatedTerminal scenario={demoScenario} playKey={playKey} compact />

              <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-muted">
                <span>{demoSpec.tagline}</span>
                <div className="flex gap-1.5">
                  {demoSpec.aliases.map((a) => (
                    <code
                      key={a}
                      className="font-mono text-[11px] px-2 py-0.5 rounded bg-canvas border border-border text-accent-2"
                    >
                      {a}
                    </code>
                  ))}
                </div>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="space-y-5">
              <div className="space-y-2.5">
                <h3 className="text-[16px] font-bold text-text">
                  1. Escolha o motor de pacotes
                </h3>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                  {providers.map((prov) => {
                    const active = prov.id === activeProviderId;
                    return (
                      <button
                        key={prov.id}
                        type="button"
                        onClick={() => onSelectProvider(prov.id)}
                        className="rounded-xl border p-3.5 text-left transition-all"
                        style={
                          active
                            ? {
                                backgroundColor:
                                  "color-mix(in srgb, var(--v-accent) 14%, var(--v-canvas, var(--v-bg)))",
                                borderColor: "var(--v-accent)",
                              }
                            : {
                                backgroundColor:
                                  "color-mix(in srgb, var(--v-bg) 80%, var(--v-surface))",
                                borderColor:
                                  "color-mix(in srgb, var(--v-border) 75%, transparent)",
                              }
                        }
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[13px] font-semibold text-text">
                            {prov.display_name}
                          </span>
                          <span
                            className={`text-[10px] px-1.5 py-0.5 rounded-full border ${
                              prov.available
                                ? "v-tint-success"
                                : "v-tint-warning"
                            }`}
                          >
                            {prov.available ? "Disponível" : "Indisponível"}
                          </span>
                        </div>
                        <p className="text-[11.5px] text-muted mt-1 leading-relaxed">
                          {prov.description}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="space-y-2.5">
                <h3 className="text-[16px] font-bold text-text">
                  2. Experimente um tema ao vivo
                </h3>
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                  {themes.slice(0, 8).map((theme) => {
                    const active = theme.id === activeThemeId;
                    return (
                      <button
                        key={theme.id}
                        type="button"
                        onClick={() => onPreviewTheme(theme)}
                        className="rounded-xl border p-2.5 text-left transition-all"
                        style={
                          active
                            ? {
                                borderColor: theme.ui_tokens.accent,
                                backgroundColor: theme.ui_tokens.surface,
                                boxShadow: `0 0 0 1px ${theme.ui_tokens.accent}`,
                              }
                            : {
                                borderColor: "color-mix(in srgb, var(--v-border) 75%, transparent)",
                                backgroundColor: theme.ui_tokens.bg,
                              }
                        }
                      >
                        <div className="flex items-center gap-1 mb-1.5">
                          <span
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ backgroundColor: theme.ui_tokens.accent }}
                          />
                          <span
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ backgroundColor: theme.ui_tokens.accent_2 }}
                          />
                          <span
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ backgroundColor: theme.ui_tokens.success }}
                          />
                        </div>
                        <span
                          className="text-[11.5px] font-medium block truncate"
                          style={{ color: theme.ui_tokens.fg }}
                        >
                          {theme.name}
                        </span>
                      </button>
                    );
                  })}
                </div>
                <p className="text-[11.5px] text-muted">
                  A prévia muda a interface agora; para sincronizar também o terminal, clique em{" "}
                  <strong>Aplicar</strong> no topo.
                </p>
              </div>
            </div>
          )}
        </div>

        {/* Bottom navigation bar */}
        <footer className="px-6 py-3.5 border-t border-border/75 bg-canvas/55 flex flex-wrap items-center justify-between gap-3">
          <label className="inline-flex items-center gap-2 text-[12px] text-muted cursor-pointer select-none">
            <input
              type="checkbox"
              checked={dontShowAgain}
              onChange={(e) => onToggleDontShowAgain(e.target.checked)}
              className="rounded accent-[var(--v-accent)]"
            />
            <span>Não mostrar automaticamente ao abrir</span>
          </label>

          <div className="flex items-center gap-2">
            {!isFirst && (
              <button
                type="button"
                onClick={() => setStep((s) => Math.max(0, s - 1))}
                className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12.5px]"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                <span>Voltar</span>
              </button>
            )}
            {isLast ? (
              <button
                type="button"
                onClick={onClose}
                className="v-btn-primary inline-flex items-center gap-1.5 px-4 py-1.5 text-[12.5px]"
              >
                <Check className="w-3.5 h-3.5" />
                <span>Começar a usar</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() =>
                  setStep((s) => Math.min(STEP_LABELS.length - 1, s + 1))
                }
                className="v-btn-primary inline-flex items-center gap-1.5 px-4 py-1.5 text-[12.5px]"
              >
                <span>Próximo</span>
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </footer>
      </div>
    </div>
  );
};
