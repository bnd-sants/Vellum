import React, { useCallback, useEffect, useState } from "react";
import { openPath, openUrl } from "@tauri-apps/plugin-opener";
import {
  Activity,
  AlertTriangle,
  Bot,
  Check,
  CheckCircle2,
  CloudDownload,
  Copy,
  Eraser,
  ExternalLink,
  FileCode2,
  FolderOpen,
  Gauge,
  Loader2,
  RefreshCw,
  Sparkles,
  Terminal,
  XCircle,
} from "lucide-react";
import { formatError, tauriApi } from "../lib/tauri";
import { formatBytes } from "../lib/themeUtils";
import type {
  AppUpdateReport,
  AstCacheStats,
  BootTimingReport,
  ConfigHealthReport,
  EnvironmentDiagnostics,
  McpSetupStatus,
} from "../lib/types";

interface DiagnosticsPageProps {
  onToast: (
    kind: "success" | "warning" | "error" | "info",
    title: string,
    description?: string,
  ) => void;
}

function buildUserPathCleanupSnippet(
  orphans: string[],
  applyImmediately: boolean,
): string {
  const escaped = orphans.map((p) => `'${p.replace(/'/g, "''")}'`).join(", ");
  const applyLine = applyImmediately
    ? "[Environment]::SetEnvironmentVariable('Path', ($cleaned -join ';'), 'User'); Write-Host 'PATH do usuário atualizado! Clique em Verificar novamente no Vellum.' -ForegroundColor Green"
    : "# Descomente a linha abaixo depois de revisar para aplicar:\n# [Environment]::SetEnvironmentVariable('Path', ($cleaned -join ';'), 'User')";
  return [
    applyImmediately
      ? "# Remove as entradas órfãs abaixo APENAS do PATH do usuário (não altera o sistema):"
      : "# Simulação (dry-run) — não altera nada até descomentar a última linha:",
    `$orphans = @(${escaped})`,
    "$current = [Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | Where-Object { $_ }",
    "$cleaned = $current | Where-Object { $orphans -notcontains $_ }",
    "Write-Host 'Removidas:' (($current.Count) - ($cleaned.Count))",
    applyLine,
  ].join("\n");
}

export const DiagnosticsPage: React.FC<DiagnosticsPageProps> = ({ onToast }) => {
  const [data, setData] = useState<EnvironmentDiagnostics | null>(null);
  const [loading, setLoading] = useState(true);
  const [copiedCleanup, setCopiedCleanup] = useState(false);

  const [bootReport, setBootReport] = useState<BootTimingReport | null>(null);
  const [measuringBoot, setMeasuringBoot] = useState(false);

  const [aiGuide, setAiGuide] = useState<string | null>(null);
  const [loadingGuide, setLoadingGuide] = useState(false);
  const [copiedGuide, setCopiedGuide] = useState(false);
  const [copiedCliCmd, setCopiedCliCmd] = useState<string | null>(null);
  const [cliPath, setCliPath] = useState<string>("vellum-cli.exe");
  const [copiedMcpConfig, setCopiedMcpConfig] = useState(false);
  const [astCache, setAstCache] = useState<AstCacheStats | null>(null);
  const [clearingAstCache, setClearingAstCache] = useState(false);

  const [updateReport, setUpdateReport] = useState<AppUpdateReport | null>(null);
  const [checkingAppUpdate, setCheckingAppUpdate] = useState(false);
  const [configHealth, setConfigHealth] = useState<ConfigHealthReport | null>(null);
  const [mcpSetup, setMcpSetup] = useState<McpSetupStatus | null>(null);
  const [installingMcp, setInstallingMcp] = useState(false);

  const runScan = useCallback(async () => {
    setLoading(true);
    try {
      const [result, health, setup] = await Promise.all([
        tauriApi.getDiagnostics(),
        tauriApi.getConfigHealth().catch(() => null),
        tauriApi.getMcpSetupStatus().catch(() => null),
      ]);
      setData(result);
      setConfigHealth(health);
      setMcpSetup(setup);
    } catch (err) {
      onToast("error", "Falha ao executar diagnóstico", formatError(err));
    } finally {
      setLoading(false);
    }
  }, [onToast]);

  const refreshAstCache = useCallback(async () => {
    try {
      const stats = await tauriApi.getAstCacheStats();
      setAstCache(stats);
    } catch {
      // ignore non-critical cache stats lookup
    }
  }, []);

  useEffect(() => {
    void runScan();
    void refreshAstCache();
    void tauriApi
      .getCliExecutablePath()
      .then((p) => {
        if (p) setCliPath(p);
      })
      .catch(() => {});
  }, [runScan, refreshAstCache]);

  const handleOpenBackups = async () => {
    if (!data?.backups_dir) return;
    try {
      await openPath(data.backups_dir);
    } catch (err) {
      onToast("error", "Não foi possível abrir a pasta de backups", formatError(err));
    }
  };

  const handleMeasureBoot = async () => {
    setMeasuringBoot(true);
    try {
      const result = await tauriApi.measureBootTime();
      setBootReport(result);
    } catch (err) {
      onToast("error", "Falha ao medir tempo de abertura", formatError(err));
    } finally {
      setMeasuringBoot(false);
    }
  };

  const handleCopyAiGuide = async () => {
    setLoadingGuide(true);
    try {
      const snippet = aiGuide ?? (await tauriApi.getAiAgentGuide());
      setAiGuide(snippet);
      await navigator.clipboard.writeText(snippet);
      setCopiedGuide(true);
      window.setTimeout(() => setCopiedGuide(false), 1800);
      onToast(
        "success",
        "Snippet AGENTS.md / CLAUDE.md copiado",
        "Cole no arquivo de instruções do seu projeto para ensinar a IA a usar suas CLIs rápidas.",
      );
    } catch (err) {
      onToast("error", "Falha ao gerar guia de IA", formatError(err));
    } finally {
      setLoadingGuide(false);
    }
  };

  const handleToggleGuidePreview = async () => {
    if (aiGuide) {
      setAiGuide(null);
      return;
    }
    setLoadingGuide(true);
    try {
      const snippet = await tauriApi.getAiAgentGuide();
      setAiGuide(snippet);
    } catch (err) {
      onToast("error", "Falha ao gerar guia de IA", formatError(err));
    } finally {
      setLoadingGuide(false);
    }
  };

  const handleCopyCli = async (cmd: string) => {
    try {
      await navigator.clipboard.writeText(cmd);
      setCopiedCliCmd(cmd);
      window.setTimeout(() => setCopiedCliCmd(null), 1500);
    } catch {
      onToast("error", "Não foi possível copiar o comando");
    }
  };

  const mcpConfigJson = JSON.stringify(
    {
      mcpServers: {
        vellum: {
          command: cliPath,
          args: ["mcp"],
        },
      },
    },
    null,
    2,
  );

  const handleCopyMcpConfig = async () => {
    try {
      await navigator.clipboard.writeText(mcpConfigJson);
      setCopiedMcpConfig(true);
      window.setTimeout(() => setCopiedMcpConfig(false), 1800);
      onToast(
        "success",
        "Configuração MCP copiada",
        "Cole em Antigravity, Cursor, Claude Code ou VS Code para conectar as 10 tools AST do Vellum.",
      );
    } catch {
      onToast("error", "Não foi possível copiar a configuração MCP");
    }
  };

  const handleClearAstCache = async () => {
    setClearingAstCache(true);
    try {
      const removed = await tauriApi.clearAstCache();
      await refreshAstCache();
      onToast(
        "success",
        "Cache AST limpo",
        `${removed} índice(s) de workspace removido(s).`,
      );
    } catch (err) {
      onToast("error", "Falha ao limpar cache AST", formatError(err));
    } finally {
      setClearingAstCache(false);
    }
  };

  const handleCheckAppUpdate = async () => {
    setCheckingAppUpdate(true);
    try {
      const report = await tauriApi.checkAppUpdate(true);
      setUpdateReport(report);
      if (report.update_available) {
        onToast(
          "info",
          `Nova versão disponível: v${report.latest_version}`,
          `Você está na v${report.current_version}.`,
        );
      } else {
        onToast(
          "success",
          `Vellum atualizado (v${report.current_version})`,
          `Última release publicada: v${report.latest_version}.`,
        );
      }
    } catch (err) {
      onToast("error", "Falha ao verificar atualização do Vellum", formatError(err));
    } finally {
      setCheckingAppUpdate(false);
    }
  };

  const handleInstallAntigravityMcp = async () => {
    setInstallingMcp(true);
    try {
      const status = await tauriApi.installAntigravityMcpSetup(true);
      setMcpSetup(status);
      if (status.cli_path) setCliPath(status.cli_path);
      onToast(
        "success",
        "Antigravity configurado com Vellum MCP + Regra Global",
        "Clique em Refresh em MCP Servers no Antigravity para carregar imediatamente.",
      );
    } catch (err) {
      onToast("error", "Falha ao configurar Antigravity MCP", formatError(err));
    } finally {
      setInstallingMcp(false);
    }
  };

  const handleCopyCleanup = async (applyImmediately: boolean) => {
    const userOrphans = data?.orphaned_user_entries ?? [];
    if (userOrphans.length === 0) return;
    try {
      await navigator.clipboard.writeText(
        buildUserPathCleanupSnippet(userOrphans, applyImmediately),
      );
      setCopiedCleanup(true);
      window.setTimeout(() => setCopiedCleanup(false), 1800);
      onToast(
        "success",
        applyImmediately
          ? "Script de limpeza (aplicar) copiado"
          : "Script de simulação (dry-run) copiado",
        applyImmediately
          ? "Cole no PowerShell, execute e depois clique em Verificar novamente."
          : "Ele apenas conta quantas entradas seriam removidas.",
      );
    } catch {
      onToast("error", "Não foi possível copiar o script");
    }
  };

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[24px] font-bold tracking-tight text-text">
            Diagnóstico do Ambiente
          </h2>
          <p className="mt-1 text-[13.5px] text-muted">
            Inspeção somente leitura do PowerShell 7, módulos, tempo de abertura, Scoop shims e entradas órfãs no PATH.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {data?.backups_dir && (
            <button
              type="button"
              onClick={() => void handleOpenBackups()}
              className="v-btn-secondary flex items-center gap-2 px-3.5 py-2 text-[13px]"
            >
              <FolderOpen className="w-3.5 h-3.5 text-accent-2" />
              <span>Abrir backups</span>
            </button>
          )}
          <button
            type="button"
            onClick={() => void runScan()}
            disabled={loading}
            className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {loading ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <RefreshCw className="w-3.5 h-3.5" />
            )}
            <span>Verificar novamente</span>
          </button>
        </div>
      </header>

      {loading && !data ? (
        <div className="v-card p-8 flex items-center justify-center gap-3 text-muted">
          <Loader2 className="w-5 h-5 animate-spin text-accent" />
          <span className="text-[13.5px]">Analisando ambiente Windows e PowerShell…</span>
        </div>
      ) : data ? (
        <>
          <section className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {data.checks.map((check) => {
              const Icon =
                check.status === "ok"
                  ? CheckCircle2
                  : check.status === "warning"
                    ? AlertTriangle
                    : XCircle;
              const colorClass =
                check.status === "ok"
                  ? "text-success"
                  : check.status === "warning"
                    ? "text-warning"
                    : "text-danger";

              return (
                <article key={check.id} className="v-card p-4 flex items-start gap-3">
                  <Icon className={`w-5 h-5 shrink-0 mt-0.5 ${colorClass}`} />
                  <div className="min-w-0 space-y-1">
                    <h3 className="text-[14px] font-semibold text-text">
                      {check.label}
                    </h3>
                    <p className="text-[12.5px] text-muted break-words">
                      {check.detail}
                    </p>
                  </div>
                </article>
              );
            })}
          </section>

          {/* PowerShell Boot Profiler */}
          <section className="v-card p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-[14.5px] font-semibold text-text flex items-center gap-2">
                  <Gauge className="w-4 h-4 text-accent-2" />
                  <span>Tempo de abertura do PowerShell 7</span>
                </h3>
                <p className="text-[12px] text-muted mt-0.5">
                  Compara o boot puro (`-NoProfile`) com o boot carregando seu perfil gerenciado pelo Vellum.
                </p>
              </div>
              <button
                type="button"
                onClick={() => void handleMeasureBoot()}
                disabled={measuringBoot}
                className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
              >
                {measuringBoot ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Gauge className="w-3.5 h-3.5 text-accent-2" />
                )}
                <span>{bootReport ? "Medir novamente" : "Medir agora"}</span>
              </button>
            </div>

            {bootReport && (
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                <div className="rounded-xl bg-canvas border border-border p-3">
                  <div className="text-[11px] text-muted">Sem perfil (-NoProfile)</div>
                  <div className="font-mono text-[18px] font-bold text-text mt-0.5">
                    {bootReport.no_profile_ms} ms
                  </div>
                </div>
                <div className="rounded-xl bg-canvas border border-border p-3">
                  <div className="text-[11px] text-muted">Com perfil Vellum</div>
                  <div className="font-mono text-[18px] font-bold text-accent mt-0.5">
                    {bootReport.with_profile_ms} ms
                  </div>
                </div>
                <div className="rounded-xl bg-canvas border border-border p-3">
                  <div className="text-[11px] text-muted">Impacto do perfil</div>
                  <div
                    className={`font-mono text-[18px] font-bold mt-0.5 ${
                      bootReport.status === "fast"
                        ? "text-success"
                        : bootReport.status === "moderate"
                          ? "text-warning"
                          : "text-danger"
                    }`}
                  >
                    +{bootReport.profile_overhead_ms} ms
                  </div>
                </div>
              </div>
            )}
          </section>

          <section className="v-card p-4 space-y-4">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div>
                <h3 className="text-[14.5px] font-semibold text-text flex items-center gap-2">
                  <Bot className="w-4 h-4 text-accent" />
                  <span>Pronto para Agentes de IA (pwsh -NoProfile)</span>
                </h3>
                <p className="text-[12px] text-muted mt-0.5">
                  Valida quais binários rápidos respondem em shells não-interativos (onde agentes de código rodam) e gera instruções prontas para{" "}
                  <code className="font-mono text-[11px] text-accent-2">AGENTS.md</code> /{" "}
                  <code className="font-mono text-[11px] text-accent-2">CLAUDE.md</code>.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => void handleToggleGuidePreview()}
                  disabled={loadingGuide}
                  className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                >
                  <span>{aiGuide ? "Ocultar preview" : "Ver snippet"}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleCopyAiGuide()}
                  disabled={loadingGuide}
                  className="v-btn-primary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                >
                  {loadingGuide ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : copiedGuide ? (
                    <Check className="w-3.5 h-3.5" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                  <span>{copiedGuide ? "Copiado" : "Copiar AGENTS.md"}</span>
                </button>
              </div>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {data.ai_ready_binaries.map((bin) => (
                <span
                  key={`ok-${bin}`}
                  className="v-tint-success border rounded-full px-2.5 py-0.5 font-mono text-[11.5px] inline-flex items-center gap-1"
                >
                  <CheckCircle2 className="w-3 h-3" />
                  {bin}
                </span>
              ))}
              {data.ai_missing_binaries.map((bin) => (
                <span
                  key={`miss-${bin}`}
                  className="rounded-full px-2.5 py-0.5 font-mono text-[11.5px] bg-canvas border border-border text-muted inline-flex items-center gap-1"
                  title="Ausente no PATH não-interativo"
                >
                  {bin}
                </span>
              ))}
            </div>

            {aiGuide && (
              <pre className="rounded-xl bg-canvas border border-border p-3 font-mono text-[11.5px] text-text overflow-x-auto leading-relaxed whitespace-pre-wrap">
                {aiGuide}
              </pre>
            )}

            {/* Nível 2: Comandos CLI estruturados para agentes */}
            <div className="pt-3 border-t border-border/70 space-y-2">
              <div className="flex items-center gap-1.5 text-[12px] font-semibold text-text">
                <Terminal className="w-3.5 h-3.5 text-accent-2" />
                <span>Modo CLI Estruturado (Nível 2 — saída JSON para IAs)</span>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
                {[
                  {
                    cmd: "vellum-cli smart-map . --max-tokens 1500 --json",
                    desc: "Mapa arquitetural com Personalized PageRank + cache AST",
                  },
                  {
                    cmd: "vellum-cli refs atomic_write_utf8 . --json",
                    desc: "Referências entre arquivos (definições, imports e usos)",
                  },
                  {
                    cmd: "vellum-cli symbol src/App.tsx handleApplyTheme --json",
                    desc: "Lê somente o corpo exato de um símbolo pelo nome",
                  },
                  {
                    cmd: "vellum-cli compress src/App.tsx --json",
                    desc: "Esqueleto AST sem corpos longos (-80% tokens)",
                  },
                  {
                    cmd: "vellum-cli map . --json",
                    desc: "Árvore compacta respeitando .gitignore aninhados",
                  },
                  {
                    cmd: "vellum-cli outline src/pages/ToolsPage.tsx --json",
                    desc: "Símbolos tree-sitter com start_line..end_line",
                  },
                ].map((item) => (
                  <button
                    key={item.cmd}
                    type="button"
                    onClick={() => void handleCopyCli(item.cmd)}
                    className="rounded-xl bg-canvas border border-border/80 hover:border-accent/60 px-3 py-2 text-left transition-colors flex items-center justify-between gap-2"
                    title="Clique para copiar comando"
                  >
                    <div className="min-w-0">
                      <code className="font-mono text-[11.5px] text-accent-2 block truncate">
                        {item.cmd}
                      </code>
                      <span className="text-[11px] text-muted block truncate">
                        {item.desc}
                      </span>
                    </div>
                    {copiedCliCmd === item.cmd ? (
                      <Check className="w-3.5 h-3.5 text-success shrink-0" />
                    ) : (
                      <Copy className="w-3.5 h-3.5 text-muted shrink-0" />
                    )}
                  </button>
                ))}
              </div>
            </div>

            {/* Nível 3: Servidor MCP nativo (stdio) + Motor AST */}
            <div className="pt-3 border-t border-border/70 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="flex items-center gap-2 text-[12.5px] font-semibold text-text">
                    <Bot className="w-3.5 h-3.5 text-accent" />
                    <span>Servidor MCP Nativo — Motor AST Tree-sitter &amp; Dev Runner (11 tools via stdio)</span>
                  </div>
                  <p className="text-[11.5px] text-muted mt-0.5">
                    Conecta diretamente em <strong>Antigravity</strong>, <strong>Cursor</strong>,{" "}
                    <strong>Claude Code</strong> ou <strong>VS Code</strong> (zero processo em segundo plano).
                    {astCache && (
                      <>
                        {" "}Cache AST:{" "}
                        <strong className="text-text font-mono">
                          {astCache.workspace_files} workspace(s) · {formatBytes(astCache.total_bytes)}
                        </strong>
                      </>
                    )}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2 shrink-0">
                  {astCache && astCache.workspace_files > 0 && (
                    <button
                      type="button"
                      onClick={() => void handleClearAstCache()}
                      disabled={clearingAstCache}
                      className="v-btn-secondary inline-flex items-center gap-1.5 px-2.5 py-1.5 text-[12px]"
                      title="Remover arquivos de índice AST em ~/.config/vellum/cache/ast-index"
                    >
                      {clearingAstCache ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <Eraser className="w-3.5 h-3.5 text-muted" />
                      )}
                      <span>Limpar cache AST</span>
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handleInstallAntigravityMcp()}
                    disabled={installingMcp}
                    className="v-btn-primary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                    title="Implanta vellum-cli.exe em ~/.config/vellum/bin, registra mcpServers.vellum em ~/.gemini/config/mcp_config.json (preservando outros servidores) e instala a regra global ~/.gemini/GEMINI.md"
                  >
                    {installingMcp ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <Sparkles className="w-3.5 h-3.5" />
                    )}
                    <span>
                      {mcpSetup?.mcp_configured && mcpSetup?.global_rule_installed
                        ? "Atualizar setup Antigravity"
                        : "Configurar Antigravity (1-clique)"}
                    </span>
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleCopyMcpConfig()}
                    className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                  >
                    {copiedMcpConfig ? (
                      <Check className="w-3.5 h-3.5 text-success" />
                    ) : (
                      <Copy className="w-3.5 h-3.5 text-muted" />
                    )}
                    <span>{copiedMcpConfig ? "Copiado" : "Copiar config MCP"}</span>
                  </button>
                </div>
              </div>

              {mcpSetup && (
                <div className="flex flex-wrap items-center gap-2 text-[11px]">
                  <span
                    className={`border rounded-full px-2.5 py-0.5 font-mono ${
                      mcpSetup.cli_deployed ? "v-tint-success" : "bg-canvas border-border text-muted"
                    }`}
                  >
                    vellum-cli.exe: {mcpSetup.cli_deployed ? "implantado" : "pendente"}
                  </span>
                  <span
                    className={`border rounded-full px-2.5 py-0.5 font-mono ${
                      mcpSetup.mcp_configured ? "v-tint-success" : "bg-canvas border-border text-muted"
                    }`}
                  >
                    mcp_config.json: {mcpSetup.mcp_configured ? "registrado" : "não registrado"}
                  </span>
                  <span
                    className={`border rounded-full px-2.5 py-0.5 font-mono ${
                      mcpSetup.global_rule_installed
                        ? "v-tint-success"
                        : "bg-canvas border-border text-muted"
                    }`}
                  >
                    GEMINI.md: {mcpSetup.global_rule_installed ? "regra global ativa" : "opcional"}
                  </span>
                </div>
              )}

              <div className="flex flex-wrap gap-1.5">
                {[
                  "smart_map",
                  "map_repo",
                  "find_references",
                  "search_code",
                  "read_outline",
                  "read_symbol",
                  "read_compressed",
                  "read_slice",
                  "project_check",
                  "env_health",
                  "list_tools",
                ].map((tool) => (
                  <span
                    key={tool}
                    className="v-tint-accent-2 border rounded-md px-2 py-0.5 font-mono text-[11px]"
                  >
                    {tool}
                  </span>
                ))}
              </div>

              <pre className="rounded-xl bg-canvas border border-border p-3 font-mono text-[11.5px] text-text overflow-x-auto leading-relaxed">
                {mcpConfigJson}
              </pre>
            </div>
          </section>

          {/* Atualizações do Vellum (sob demanda) & Saúde do Schema */}
          <section className="grid grid-cols-1 lg:grid-cols-2 gap-3.5">
            <div className="v-card p-4 space-y-3">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <h3 className="text-[14.5px] font-semibold text-text flex items-center gap-2">
                    <CloudDownload className="w-4 h-4 text-accent" />
                    <span>Atualizações do Vellum (sob demanda)</span>
                  </h3>
                  <p className="text-[12px] text-muted mt-0.5">
                    Consulta GitHub Releases apenas quando você clicar — zero processo em segundo plano.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => void handleCheckAppUpdate()}
                  disabled={checkingAppUpdate}
                  className="v-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] shrink-0"
                >
                  {checkingAppUpdate ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <RefreshCw className="w-3.5 h-3.5 text-accent" />
                  )}
                  <span>Verificar versão</span>
                </button>
              </div>

              {updateReport && (
                <div
                  className={`rounded-xl border p-3 text-[12px] space-y-2 ${
                    updateReport.update_available
                      ? "v-tint-accent"
                      : "bg-canvas border-border"
                  }`}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-semibold text-text">
                      {updateReport.update_available
                        ? `Nova release disponível: v${updateReport.latest_version}`
                        : `Você está na versão mais recente (v${updateReport.current_version})`}
                    </span>
                    <button
                      type="button"
                      onClick={() => void openUrl(updateReport.release_url)}
                      className="v-btn-secondary inline-flex items-center gap-1 px-2.5 py-1 text-[11.5px]"
                    >
                      <span>Ver no GitHub</span>
                      <ExternalLink className="w-3 h-3" />
                    </button>
                  </div>
                  {updateReport.notes_excerpt && (
                    <p className="text-[11.5px] text-muted leading-relaxed">
                      {updateReport.notes_excerpt}
                    </p>
                  )}
                </div>
              )}
            </div>

            <div className="v-card p-4 space-y-3">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <h3 className="text-[14.5px] font-semibold text-text flex items-center gap-2">
                    <FileCode2 className="w-4 h-4 text-accent-2" />
                    <span>Saúde do Schema (vellum.toml)</span>
                  </h3>
                  <p className="text-[12px] text-muted mt-0.5">
                    Migração automática <code className="font-mono">v1 → v2</code> e detecção de chaves TOML desconhecidas.
                  </p>
                </div>
                {configHealth && (
                  <span className="v-tint-success border rounded-full px-2.5 py-0.5 font-mono text-[11px] shrink-0">
                    schema v{configHealth.schema_version} · {configHealth.detected_encoding}
                  </span>
                )}
              </div>

              {configHealth && (
                <div className="space-y-2 text-[12px]">
                  <div className="rounded-lg bg-canvas border border-border px-3 py-2 font-mono text-[11.5px] text-muted break-all">
                    {configHealth.path}
                  </div>
                  {configHealth.unknown_keys.length > 0 ? (
                    <div className="rounded-lg v-tint-warning border px-3 py-2 space-y-1">
                      <div className="font-semibold text-[11.5px] flex items-center gap-1.5">
                        <AlertTriangle className="w-3.5 h-3.5" />
                        <span>
                          {configHealth.unknown_keys.length} chave(s) TOML desconhecida(s) ignorada(s):
                        </span>
                      </div>
                      <p className="font-mono text-[11px] break-all">
                        {configHealth.unknown_keys.join(", ")}
                      </p>
                    </div>
                  ) : (
                    <p className="text-[11.5px] text-muted flex items-center gap-1.5">
                      <CheckCircle2 className="w-3.5 h-3.5 text-success shrink-0" />
                      <span>Nenhuma chave desconhecida detectada; arquivo compatível com schema v{configHealth.current_schema_version}.</span>
                    </p>
                  )}
                </div>
              )}
            </div>
          </section>

          <section className="v-card p-4 space-y-3">
            <div className="flex items-center gap-2">
              <Activity className="w-4 h-4 text-accent" />
              <h3 className="text-[14.5px] font-semibold text-text">
                Módulos PowerShell detectados
              </h3>
            </div>
            <div className="flex flex-wrap gap-2">
              {data.installed_ps_modules.length > 0 ? (
                data.installed_ps_modules.map((mod) => (
                  <span
                    key={mod}
                    className="v-tint-success border rounded-full px-3 py-1 font-mono text-[11.5px]"
                  >
                    {mod}
                  </span>
                ))
              ) : (
                <span className="text-[12.5px] text-muted">
                  Nenhum dos módulos recomendados foi detectado.
                </span>
              )}
            </div>
          </section>

          {data.orphaned_path_entries.length > 0 && (
            <section className="v-card p-4 space-y-3 border-warning/40">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h3 className="text-[14.5px] font-semibold text-warning flex items-center gap-2">
                    <AlertTriangle className="w-4 h-4" />
                    <span>Entradas órfãs no PATH ({data.orphaned_path_entries.length})</span>
                  </h3>
                  <p className="text-[12px] text-muted mt-0.5">
                    Leitura direta do Registro do Windows. O Vellum nunca altera o PATH sozinho — use um dos scripts abaixo e depois clique em <strong>Verificar novamente</strong>.
                  </p>
                </div>
                {data.orphaned_user_entries.length > 0 && (
                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() => void handleCopyCleanup(false)}
                      className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                    >
                      <Copy className="w-3.5 h-3.5 text-muted" />
                      <span>Simular (dry-run)</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleCopyCleanup(true)}
                      className="v-btn-primary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                    >
                      {copiedCleanup ? (
                        <Check className="w-3.5 h-3.5" />
                      ) : (
                        <Copy className="w-3.5 h-3.5" />
                      )}
                      <span>{copiedCleanup ? "Copiado" : "Copiar script para limpar"}</span>
                    </button>
                  </div>
                )}
              </div>
              <ul className="space-y-1.5">
                {data.orphaned_user_entries.map((entry) => (
                  <li
                    key={`user-${entry}`}
                    className="flex items-center justify-between gap-3 font-mono text-[12px] px-3 py-1.5 rounded-lg bg-canvas border border-border text-text break-all"
                  >
                    <span>{entry}</span>
                    <span className="shrink-0 font-sans text-[10.5px] px-2 py-0.5 rounded-full bg-surface border border-border text-muted">
                      Usuário
                    </span>
                  </li>
                ))}
                {data.orphaned_machine_entries.map((entry) => (
                  <li
                    key={`machine-${entry}`}
                    className="flex items-center justify-between gap-3 font-mono text-[12px] px-3 py-1.5 rounded-lg bg-canvas border border-border text-text break-all"
                  >
                    <span>{entry}</span>
                    <span className="shrink-0 font-sans text-[10.5px] px-2 py-0.5 rounded-full bg-surface border border-border text-warning">
                      Sistema (Admin)
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </>
      ) : null}
    </div>
  );
};
