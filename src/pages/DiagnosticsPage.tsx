import React, { useCallback, useEffect, useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  Copy,
  FolderOpen,
  Gauge,
  Loader2,
  RefreshCw,
  XCircle,
} from "lucide-react";
import { formatError, tauriApi } from "../lib/tauri";
import type { BootTimingReport, EnvironmentDiagnostics } from "../lib/types";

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

  const runScan = useCallback(async () => {
    setLoading(true);
    try {
      const result = await tauriApi.getDiagnostics();
      setData(result);
    } catch (err) {
      onToast("error", "Falha ao executar diagnóstico", formatError(err));
    } finally {
      setLoading(false);
    }
  }, [onToast]);

  useEffect(() => {
    void runScan();
  }, [runScan]);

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
