import React, { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  AlertTriangle,
  Archive,
  Check,
  Copy,
  Download,
  FileDiff as FileDiffIcon,
  FileJson,
  FolderOpen,
  History,
  Loader2,
  Package,
  RotateCcw,
  Upload,
} from "lucide-react";
import { DiffViewer } from "../components/DiffViewer";
import { Modal } from "../components/Modal";
import { formatBytes, formatDateTime } from "../lib/themeUtils";
import { formatError, tauriApi } from "../lib/tauri";
import type { BackupInfo, FileDiff, ProfileInspection, VellumConfig } from "../lib/types";

interface BackupPageProps {
  inspection: ProfileInspection | null;
  activeProviderId: string;
  isDirty: boolean;
  onConfigImported: (config: VellumConfig) => void;
  onRefreshInspection: () => void;
  onToast: (
    kind: "success" | "warning" | "error" | "info",
    title: string,
    description?: string,
  ) => void;
}

export const BackupPage: React.FC<BackupPageProps> = ({
  inspection,
  activeProviderId,
  isDirty,
  onConfigImported,
  onRefreshInspection,
  onToast,
}) => {
  const [exportFormat, setExportFormat] = useState<"toml" | "json">("toml");
  const [exportPreview, setExportPreview] = useState<string>("");
  const [loadingExport, setLoadingExport] = useState(false);
  const [copiedExport, setCopiedExport] = useState(false);

  const [importText, setImportText] = useState("");
  const [importHint, setImportHint] = useState<"auto" | "toml" | "json">("auto");
  const [importing, setImporting] = useState(false);

  const [manifest, setManifest] = useState<string[]>([]);
  const [loadingManifest, setLoadingManifest] = useState(false);
  const [copiedManifest, setCopiedManifest] = useState(false);

  const [confirmRestore, setConfirmRestore] = useState<BackupInfo | null>(null);
  const [restoring, setRestoring] = useState(false);

  const [diffTarget, setDiffTarget] = useState<BackupInfo | null>(null);
  const [backupDiff, setBackupDiff] = useState<FileDiff | null>(null);
  const [loadingDiff, setLoadingDiff] = useState(false);

  const handleOpenDiff = async (bk: BackupInfo) => {
    setDiffTarget(bk);
    setBackupDiff(null);
    setLoadingDiff(true);
    try {
      const result = await tauriApi.diffBackup(bk.path);
      setBackupDiff(result);
    } catch (err) {
      onToast("error", "Falha ao comparar backup", formatError(err));
      setDiffTarget(null);
    } finally {
      setLoadingDiff(false);
    }
  };

  const handleGenerateExport = async (fmt: "toml" | "json") => {
    setExportFormat(fmt);
    setLoadingExport(true);
    try {
      const content = await tauriApi.exportConfig(fmt);
      setExportPreview(content);
    } catch (err) {
      onToast(
        "error",
        "Falha ao exportar configuração",
        formatError(err),
      );
    } finally {
      setLoadingExport(false);
    }
  };

  const handleSaveExportFile = async () => {
    try {
      const ext = exportFormat;
      const chosen = await save({
        title: "Salvar backup do Vellum",
        defaultPath: `vellum-config.${ext}`,
        filters: [
          {
            name: ext === "toml" ? "TOML" : "JSON",
            extensions: [ext],
          },
        ],
      });
      if (!chosen) return;
      const savedPath = await tauriApi.exportConfigToFile(chosen, exportFormat);
      onToast("success", "Configuração exportada", savedPath);
    } catch (err) {
      onToast(
        "error",
        "Erro ao salvar arquivo",
        formatError(err),
      );
    }
  };

  const handleCopyExport = async () => {
    let text = exportPreview;
    if (!text) {
      try {
        text = await tauriApi.exportConfig(exportFormat);
        setExportPreview(text);
      } catch (err) {
        onToast("error", "Falha ao copiar", formatError(err));
        return;
      }
    }
    try {
      await navigator.clipboard.writeText(text);
      setCopiedExport(true);
      setTimeout(() => setCopiedExport(false), 1800);
      onToast("success", `Configuração ${exportFormat.toUpperCase()} copiada`);
    } catch {
      onToast("error", "Não foi possível acessar a área de transferência");
    }
  };

  const handleImportFile = async () => {
    try {
      const selected = await open({
        title: "Importar configuração do Vellum",
        multiple: false,
        directory: false,
        filters: [
          { name: "Configuração Vellum", extensions: ["toml", "json"] },
        ],
      });
      if (!selected || typeof selected !== "string") return;
      setImporting(true);
      const cfg = await tauriApi.importConfigFromFile(selected);
      onConfigImported(cfg);
      onToast("success", "Configuração importada com sucesso", selected);
    } catch (err) {
      onToast(
        "error",
        "Falha ao importar arquivo",
        formatError(err),
      );
    } finally {
      setImporting(false);
    }
  };

  const handleImportText = async () => {
    if (!importText.trim()) return;
    setImporting(true);
    try {
      const hint = importHint === "auto" ? null : importHint;
      const cfg = await tauriApi.importConfigFromContent(importText, hint);
      onConfigImported(cfg);
      setImportText("");
      onToast("success", "Configuração importada do texto");
    } catch (err) {
      onToast(
        "error",
        "Conteúdo inválido para importação",
        formatError(err),
      );
    } finally {
      setImporting(false);
    }
  };

  const handleExportManifest = async () => {
    setLoadingManifest(true);
    try {
      const list = await tauriApi.exportToolManifest(activeProviderId);
      setManifest(list);
      onToast("success", `Manifesto gerado (${list.length} itens)`);
    } catch (err) {
      onToast(
        "error",
        "Falha ao gerar manifesto",
        formatError(err),
      );
    } finally {
      setLoadingManifest(false);
    }
  };

  const handleCopyManifest = async () => {
    if (manifest.length === 0) return;
    try {
      await navigator.clipboard.writeText(manifest.join("\n"));
      setCopiedManifest(true);
      setTimeout(() => setCopiedManifest(false), 1800);
      onToast("success", "Manifesto copiado");
    } catch {
      onToast("error", "Não foi possível copiar o manifesto");
    }
  };

  const handleConfirmRestore = async () => {
    if (!confirmRestore) return;
    setRestoring(true);
    try {
      const restoredPath = await tauriApi.restoreProfileBackup(confirmRestore.path);
      onToast(
        "success",
        "Backup restaurado",
        `Perfil restaurado em ${restoredPath} (backup prévio salvo automaticamente).`,
      );
      setConfirmRestore(null);
      onRefreshInspection();
    } catch (err) {
      onToast(
        "error",
        "Falha ao restaurar backup",
        formatError(err),
      );
    } finally {
      setRestoring(false);
    }
  };

  const backups = inspection?.backups ?? [];

  return (
    <div className="space-y-6">
      {/* Header */}
      <header>
        <h2 className="text-[24px] font-bold tracking-tight text-text">
          Backup & Portabilidade
        </h2>
        <p className="mt-1 text-[13.5px] text-muted">
          Exporte ou importe sua configuração em <code className="font-mono text-[12px] text-accent-2">.toml</code> /{" "}
          <code className="font-mono text-[12px] text-accent-2">.json</code>, gere o manifesto de pacotes e restaure backups do perfil.
        </p>
      </header>

      {isDirty && (
        <div className="v-tint-warning border rounded-xl px-3.5 py-2.5 flex items-center gap-2.5 text-[12.5px]">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>
            Você possui alterações não aplicadas. A exportação salva apenas o último estado gravado em disco — clique em{" "}
            <strong>Aplicar</strong> antes se quiser incluí-las.
          </span>
        </div>
      )}

      {/* Export + Import */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Export */}
        <section className="v-card p-4 space-y-3 flex flex-col">
          <div className="flex items-start justify-between gap-2">
            <div>
              <h3 className="text-[15px] font-semibold text-text flex items-center gap-2">
                <Download className="w-4 h-4 text-accent" />
                Exportar configuração
              </h3>
              <p className="text-[12px] text-muted mt-0.5">
                Salva a configuração atualmente gravada em disco.
              </p>
            </div>
            <div className="flex items-center gap-1 bg-canvas border border-border rounded-lg p-0.5">
              {(["toml", "json"] as const).map((fmt) => (
                <button
                  key={fmt}
                  type="button"
                  onClick={() => handleGenerateExport(fmt)}
                  className={`px-2.5 py-1 rounded-md text-[11.5px] font-mono uppercase transition-colors ${
                    exportFormat === fmt
                      ? "bg-surface-alt text-text font-semibold"
                      : "text-muted hover:text-text"
                  }`}
                >
                  {fmt}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={handleSaveExportFile}
              className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
            >
              <Download className="w-3.5 h-3.5" />
              <span>Salvar .{exportFormat}</span>
            </button>
            <button
              type="button"
              onClick={handleCopyExport}
              className="v-btn-secondary flex items-center gap-2 px-3 py-2 text-[13px]"
            >
              {copiedExport ? (
                <Check className="w-3.5 h-3.5 text-success" />
              ) : (
                <Copy className="w-3.5 h-3.5" />
              )}
              <span>{copiedExport ? "Copiado" : "Copiar texto"}</span>
            </button>
            <button
              type="button"
              onClick={() => handleGenerateExport(exportFormat)}
              disabled={loadingExport}
              className="v-btn-secondary flex items-center gap-2 px-3 py-2 text-[13px]"
            >
              {loadingExport ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <FileJson className="w-3.5 h-3.5 text-accent-2" />
              )}
              <span>Visualizar</span>
            </button>
          </div>

          {exportPreview && (
            <textarea
              readOnly
              value={exportPreview}
              rows={8}
              className="v-input w-full p-2.5 font-mono text-[11.5px] leading-relaxed resize-y"
              aria-label="Conteúdo exportado"
            />
          )}
        </section>

        {/* Import */}
        <section className="v-card p-4 space-y-3 flex flex-col">
          <div className="flex items-start justify-between gap-2">
            <div>
              <h3 className="text-[15px] font-semibold text-text flex items-center gap-2">
                <Upload className="w-4 h-4 text-accent-2" />
                Importar configuração
              </h3>
              <p className="text-[12px] text-muted mt-0.5">
                Carregue um arquivo salvo ou cole o conteúdo TOML/JSON abaixo.
              </p>
            </div>
            <select
              value={importHint}
              onChange={(e) => setImportHint(e.target.value as "auto" | "toml" | "json")}
              className="v-input px-2 py-1 text-[11.5px] font-mono"
              aria-label="Formato do conteúdo colado"
            >
              <option value="auto">Auto</option>
              <option value="toml">TOML</option>
              <option value="json">JSON</option>
            </select>
          </div>

          <button
            type="button"
            onClick={handleImportFile}
            disabled={importing}
            className="v-btn-secondary w-full flex items-center justify-center gap-2 px-3.5 py-2 text-[13px]"
          >
            <FolderOpen className="w-4 h-4 text-accent-2" />
            <span>Selecionar arquivo .toml ou .json</span>
          </button>

          <textarea
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
            rows={6}
            placeholder="Ou cole aqui o conteúdo TOML/JSON de uma configuração do Vellum…"
            className="v-input w-full p-2.5 font-mono text-[11.5px] leading-relaxed resize-y"
          />

          <div className="flex justify-end">
            <button
              type="button"
              onClick={handleImportText}
              disabled={importing || !importText.trim()}
              className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
            >
              {importing ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Upload className="w-3.5 h-3.5" />
              )}
              <span>Importar texto</span>
            </button>
          </div>
        </section>
      </div>

      {/* Scoop Manifest */}
      <section className="v-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-[15px] font-semibold text-text flex items-center gap-2">
              <Package className="w-4 h-4 text-accent" />
              Manifesto de pacotes ({activeProviderId})
            </h3>
            <p className="text-[12px] text-muted mt-0.5">
              Gera a lista de ferramentas instaladas para reinstalação rápida em outra máquina.
            </p>
          </div>
          <div className="flex items-center gap-2">
            {manifest.length > 0 && (
              <button
                type="button"
                onClick={handleCopyManifest}
                className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12.5px]"
              >
                {copiedManifest ? (
                  <Check className="w-3.5 h-3.5 text-success" />
                ) : (
                  <Copy className="w-3.5 h-3.5" />
                )}
                <span>{copiedManifest ? "Copiado" : "Copiar lista"}</span>
              </button>
            )}
            <button
              type="button"
              onClick={handleExportManifest}
              disabled={loadingManifest}
              className="v-btn-secondary flex items-center gap-1.5 px-3.5 py-1.5 text-[12.5px]"
            >
              {loadingManifest ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Archive className="w-3.5 h-3.5 text-accent-2" />
              )}
              <span>Gerar manifesto</span>
            </button>
          </div>
        </div>

        {manifest.length > 0 && (
          <div className="rounded-xl bg-canvas border border-border p-3 font-mono text-[12px] text-text space-y-1 max-h-[220px] overflow-y-auto">
            {manifest.map((line, i) => (
              <div key={i}>{line}</div>
            ))}
          </div>
        )}
      </section>

      {/* Profile Backups */}
      <section className="v-card overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 border-b border-border">
          <div>
            <h3 className="text-[15px] font-semibold text-text flex items-center gap-2">
              <History className="w-4 h-4 text-accent-2" />
              Backups do perfil PowerShell ({backups.length})
            </h3>
            <p className="text-[12px] text-muted mt-0.5">
              Snapshots criados automaticamente em <code className="font-mono text-[11px]">~/.config/vellum/backups</code> antes de alterações.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={async () => {
                try {
                  const removed = await tauriApi.pruneBackups(10);
                  onRefreshInspection();
                  onToast(
                    "success",
                    removed > 0
                      ? `${removed} backup(s) antigo(s) removido(s)`
                      : "Nenhum backup excedente para limpar",
                    "Mantidos os 10 mais recentes de cada tipo (perfil, OMP e Windows Terminal).",
                  );
                } catch (err) {
                  onToast("error", "Falha ao limpar backups antigos", formatError(err));
                }
              }}
              className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
            >
              <span>Limpar antigos</span>
            </button>
            <button
              type="button"
              onClick={async () => {
                try {
                  const dir = await tauriApi.getBackupsDir();
                  await openPath(dir);
                } catch (err) {
                  onToast("error", "Não foi possível abrir a pasta de backups", formatError(err));
                }
              }}
              className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
            >
              <FolderOpen className="w-3.5 h-3.5 text-accent-2" />
              <span>Abrir pasta</span>
            </button>
            <button
              type="button"
              onClick={onRefreshInspection}
              className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              <span>Atualizar lista</span>
            </button>
          </div>
        </div>

        {backups.length === 0 ? (
          <div className="p-8 text-center text-[13px] text-muted">
            Nenhum backup registrado ainda. Um backup será criado automaticamente ao aplicar alterações no perfil.
          </div>
        ) : (
          <div className="divide-y divide-border">
            {backups.map((bk) => (
              <div
                key={bk.path}
                className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 hover:bg-surface-alt transition-colors"
              >
                <div className="min-w-0">
                  <div className="font-mono text-[12.5px] font-medium text-text truncate">
                    {bk.filename}
                  </div>
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-3 text-[11.5px] text-muted">
                    <span>{formatDateTime(bk.modified_at)}</span>
                    <span className="font-mono">{formatBytes(bk.size_bytes)}</span>
                  </div>
                </div>
                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    type="button"
                    onClick={() => void handleOpenDiff(bk)}
                    className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                  >
                    <FileDiffIcon className="w-3.5 h-3.5 text-accent-2" />
                    <span>Comparar</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => setConfirmRestore(bk)}
                    className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
                  >
                    <RotateCcw className="w-3.5 h-3.5 text-warning" />
                    <span>Restaurar</span>
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Backup diff modal */}
      <Modal
        open={diffTarget !== null}
        onClose={() => setDiffTarget(null)}
        title="Comparar backup com perfil atual"
        subtitle={
          <span className="font-mono text-[11.5px]">{diffTarget?.filename}</span>
        }
        maxWidthClass="max-w-[780px]"
        footer={
          <button
            type="button"
            onClick={() => setDiffTarget(null)}
            className="v-btn-secondary px-3.5 py-2 text-[13px]"
          >
            Fechar
          </button>
        }
      >
        {loadingDiff ? (
          <div className="p-8 flex items-center justify-center gap-2 text-[13px] text-muted">
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>Calculando diferenças…</span>
          </div>
        ) : backupDiff ? (
          <DiffViewer diff={backupDiff} />
        ) : null}
      </Modal>

      {/* Restore confirmation modal */}
      <Modal
        open={confirmRestore !== null}
        onClose={() => {
          if (!restoring) setConfirmRestore(null);
        }}
        title="Restaurar backup do perfil?"
        maxWidthClass="max-w-[440px]"
        footer={
          <>
            <button
              type="button"
              onClick={() => setConfirmRestore(null)}
              disabled={restoring}
              className="v-btn-secondary px-3.5 py-2 text-[13px]"
            >
              Cancelar
            </button>
            <button
              type="button"
              onClick={handleConfirmRestore}
              disabled={restoring}
              className="v-btn-primary flex items-center gap-2 px-3.5 py-2 text-[13px]"
            >
              {restoring && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
              <span>Confirmar restauração</span>
            </button>
          </>
        }
      >
        <p className="text-[12.5px] text-muted leading-relaxed">
          O arquivo atual será salvo em um novo backup antes de restaurar{" "}
          <code className="font-mono text-[11.5px] text-accent-2">
            {confirmRestore?.filename}
          </code>
          .
        </p>
      </Modal>
    </div>
  );
};
