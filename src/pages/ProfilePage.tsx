import React, { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Code2,
  Copy,
  FileDiff as FileDiffIcon,
  FileInput,
  FolderOpen,
  Loader2,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
  Trash,
} from "lucide-react";
import { DiffViewer } from "../components/DiffViewer";
import { Modal } from "../components/Modal";
import { Toggle } from "../components/Toggle";
import { formatBytes } from "../lib/themeUtils";
import { formatError, tauriApi } from "../lib/tauri";
import type {
  FileDiff,
  ImportSummary,
  ProfileAliases,
  ProfileConfig,
  ProfileFunctions,
  ProfileInspection,
  VellumConfig,
} from "../lib/types";

interface ProfilePageProps {
  draft: VellumConfig;
  inspection: ProfileInspection | null;
  onUpdateProfile: (updater: (profile: ProfileConfig) => ProfileConfig) => void;
  onApplyImportSummary: (summary: ImportSummary) => void;
  onClearCache: () => void;
  onRefreshInspection: () => void;
  clearingCache: boolean;
  onToast: (kind: "success" | "warning" | "error" | "info", title: string, description?: string) => void;
}

type ProfileTab = "settings" | "preview" | "diff";

export const ProfilePage: React.FC<ProfilePageProps> = ({
  draft,
  inspection,
  onUpdateProfile,
  onApplyImportSummary,
  onClearCache,
  onRefreshInspection,
  clearingCache,
  onToast,
}) => {
  const [tab, setTab] = useState<ProfileTab>("settings");
  const [previewCode, setPreviewCode] = useState<string>("");
  const [loadingPreview, setLoadingPreview] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const [profileDiff, setProfileDiff] = useState<FileDiff | null>(null);
  const [loadingDiff, setLoadingDiff] = useState(false);
  const [diffError, setDiffError] = useState<string | null>(null);
  const diffSeqRef = useRef(0);

  const [importing, setImporting] = useState(false);
  const [importSummary, setImportSummary] = useState<ImportSummary | null>(null);
  const previewSeqRef = useRef(0);

  const loadDiff = async () => {
    const reqId = ++diffSeqRef.current;
    setLoadingDiff(true);
    setDiffError(null);
    try {
      const result = await tauriApi.diffProfileApply(draft);
      if (reqId !== diffSeqRef.current) return;
      setProfileDiff(result);
    } catch (err) {
      if (reqId !== diffSeqRef.current) return;
      setDiffError(formatError(err));
    } finally {
      if (reqId === diffSeqRef.current) {
        setLoadingDiff(false);
      }
    }
  };

  const loadPreview = async () => {
    const reqId = ++previewSeqRef.current;
    setLoadingPreview(true);
    setPreviewError(null);
    try {
      const code = await tauriApi.previewProfile(draft);
      if (reqId !== previewSeqRef.current) return;
      setPreviewCode(code);
    } catch (err) {
      if (reqId !== previewSeqRef.current) return;
      setPreviewError(formatError(err));
    } finally {
      if (reqId === previewSeqRef.current) {
        setLoadingPreview(false);
      }
    }
  };

  useEffect(() => {
    if (tab === "preview") {
      void loadPreview();
    } else if (tab === "diff") {
      void loadDiff();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, draft]);

  const handleImportExisting = async (customPath?: string) => {
    setImporting(true);
    try {
      const summary = await tauriApi.importExistingProfile(customPath);
      setImportSummary(summary);
    } catch (err) {
      onToast("error", "Falha ao importar perfil", formatError(err));
    } finally {
      setImporting(false);
    }
  };

  const handleImportCustomFile = async () => {
    try {
      const selected = await open({
        multiple: false,
        title: "Selecionar script PowerShell para importar",
        filters: [{ name: "PowerShell Script", extensions: ["ps1"] }],
      });
      if (typeof selected === "string" && selected.trim()) {
        await handleImportExisting(selected);
      }
    } catch (err) {
      onToast("error", "Não foi possível abrir o seletor de arquivo", formatError(err));
    }
  };

  const handleCopyPreview = async () => {
    if (!previewCode) return;
    try {
      await navigator.clipboard.writeText(previewCode);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
      onToast("success", "Script copiado para a área de transferência");
    } catch {
      onToast("error", "Não foi possível copiar o script");
    }
  };

  const setFlag = <K extends Exclude<keyof ProfileConfig, "aliases" | "functions">>(
    key: K,
    value: boolean,
  ) => {
    onUpdateProfile((prev) => ({ ...prev, [key]: value }));
  };

  const setAlias = <K extends keyof ProfileAliases>(key: K, value: boolean) => {
    onUpdateProfile((prev) => ({
      ...prev,
      aliases: { ...prev.aliases, [key]: value },
    }));
  };

  const setFn = <K extends keyof ProfileFunctions>(key: K, value: boolean) => {
    onUpdateProfile((prev) => ({
      ...prev,
      functions: { ...prev.functions, [key]: value },
    }));
  };

  const p = draft.profile;
  const previewLines = previewCode ? previewCode.split(/\r?\n/) : [];

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[24px] font-bold tracking-tight text-text">
            Perfil PowerShell
          </h2>
          <p className="mt-1 text-[13.5px] text-muted">
            Configure os módulos, aliases e funções geradas em{" "}
            <code className="font-mono text-[12px] text-accent-2">vellum-generated.ps1</code>.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void handleImportExisting()}
            disabled={importing}
            className="v-btn-secondary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {importing ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <FileInput className="w-3.5 h-3.5 text-accent-2" />
            )}
            <span>Importar do perfil atual</span>
          </button>

          <button
            type="button"
            onClick={() => void handleImportCustomFile()}
            disabled={importing}
            className="v-btn-secondary flex items-center gap-2 px-3.5 py-2 text-[13px]"
            title="Importar configurações de um backup ou arquivo .ps1"
          >
            <FolderOpen className="w-3.5 h-3.5 text-accent-2" />
            <span>Escolher .ps1…</span>
          </button>

          <button
            type="button"
            onClick={onClearCache}
            disabled={clearingCache}
            className="v-btn-secondary flex items-center gap-2 px-3.5 py-2 text-[13px]"
          >
            {clearingCache ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Trash className="w-3.5 h-3.5 text-warning" />
            )}
            <span>Limpar cache</span>
          </button>
        </div>
      </header>

      {/* Status banner */}
      <section className="v-card p-4 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-start gap-3 min-w-0 flex-1">
          <div
            className={`p-2 rounded-xl border shrink-0 ${
              inspection?.uses_managed_loader
                ? "v-tint-success"
                : inspection?.has_legacy_content
                  ? "v-tint-warning"
                  : "v-tint-accent-2"
            }`}
          >
            {inspection?.uses_managed_loader ? (
              <CheckCircle2 className="w-5 h-5" />
            ) : inspection?.has_legacy_content ? (
              <AlertTriangle className="w-5 h-5" />
            ) : (
              <Sparkles className="w-5 h-5" />
            )}
          </div>
          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-[14px] font-semibold text-text">
                {inspection?.uses_managed_loader
                  ? "Loader gerenciado ativo"
                  : inspection?.has_legacy_content
                    ? "Perfil legado detectado"
                    : inspection?.profile_exists
                      ? "Perfil existente vazio"
                      : "Perfil ainda não criado"}
              </h3>
              {inspection && (
                <span className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-canvas border border-border text-muted">
                  {inspection.line_count} linhas · {formatBytes(inspection.size_bytes)}
                </span>
              )}
            </div>
            <p className="font-mono text-[11.5px] text-muted truncate" title={draft.meta.profile_path}>
              {inspection?.profile_path ?? draft.meta.profile_path}
            </p>
            {inspection?.has_legacy_content && !inspection?.uses_managed_loader && (
              <p className="text-[12px] text-warning">
                Ao clicar em <strong>Aplicar</strong>, você poderá escolher entre substituir pelo loader limpo (com backup automático) ou preservar o conteúdo atual.
              </p>
            )}
          </div>
        </div>

        <button
          type="button"
          onClick={onRefreshInspection}
          className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
          title="Reinspecionar arquivo de perfil"
        >
          <RefreshCw className="w-3.5 h-3.5" />
          <span>Inspecionar</span>
        </button>
      </section>

      {/* Tabs */}
      <div className="flex items-center gap-1 bg-surface border border-border rounded-xl p-1 w-fit">
        <button
          type="button"
          onClick={() => setTab("settings")}
          className={`flex items-center gap-2 px-3.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors ${
            tab === "settings" ? "bg-surface-alt text-text" : "text-muted hover:text-text"
          }`}
        >
          <SlidersHorizontal className="w-3.5 h-3.5" />
          <span>Opções do perfil</span>
        </button>
        <button
          type="button"
          onClick={() => setTab("preview")}
          className={`flex items-center gap-2 px-3.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors ${
            tab === "preview" ? "bg-surface-alt text-text" : "text-muted hover:text-text"
          }`}
        >
          <Code2 className="w-3.5 h-3.5" />
          <span>Pré-visualização (.ps1)</span>
        </button>
        <button
          type="button"
          onClick={() => setTab("diff")}
          className={`flex items-center gap-2 px-3.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors ${
            tab === "diff" ? "bg-surface-alt text-text" : "text-muted hover:text-text"
          }`}
        >
          <FileDiffIcon className="w-3.5 h-3.5" />
          <span>Diff antes de aplicar</span>
        </button>
      </div>

      {tab === "settings" ? (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* Core */}
          <section className="v-card p-4 space-y-1">
            <div className="px-3 pb-2 border-b border-border mb-1">
              <h3 className="text-[14.5px] font-semibold text-text">Core & Prompt</h3>
              <p className="text-[12px] text-muted">
                Inicialização rápida, prompt Oh My Posh e temas do terminal.
              </p>
            </div>
            <Toggle
              checked={p.enable_oh_my_posh}
              onChange={(v) => setFlag("enable_oh_my_posh", v)}
              label="Oh My Posh"
              codeHint="omp"
              description="Carrega o prompt estilizado com a paleta sincronizada do Vellum."
            />
            <Toggle
              checked={p.enable_cached_init}
              onChange={(v) => setFlag("enable_cached_init", v)}
              label="Cache de inicialização"
              codeHint="cache/*.ps1"
              description="Armazena scripts de init (omp, zoxide, gh) em cache para abrir o PowerShell mais rápido."
            />
            <Toggle
              checked={p.enable_bat_theme}
              onChange={(v) => setFlag("enable_bat_theme", v)}
              label="Tema do bat"
              codeHint="BAT_THEME"
              description="Exporta a variável de ambiente BAT_THEME conforme o tema ativo."
            />
            <Toggle
              checked={p.enable_fzf_theme}
              onChange={(v) => setFlag("enable_fzf_theme", v)}
              label="Tema do fzf"
              codeHint="FZF_DEFAULT_OPTS"
              description="Aplica cores e layout arredondado do tema selecionado ao fzf."
            />
            <Toggle
              checked={p.enable_fzf_previews}
              onChange={(v) => setFlag("enable_fzf_previews", v)}
              label="Previews no fzf"
              codeHint="bat / eza"
              description="Mostra pré-visualização de arquivos com bat e diretórios com eza."
            />
            <Toggle
              checked={p.enable_terminal_icons_lazy}
              onChange={(v) => setFlag("enable_terminal_icons_lazy", v)}
              label="Terminal-Icons (lazy)"
              description="Carrega o módulo apenas quando necessário para não atrasar o boot."
            />
          </section>

          {/* Completions */}
          <section className="v-card p-4 space-y-1">
            <div className="px-3 pb-2 border-b border-border mb-1">
              <h3 className="text-[14.5px] font-semibold text-text">
                Completions & Predição
              </h3>
              <p className="text-[12px] text-muted">
                Autocompletar inteligente, histórico e integrações de navegação.
              </p>
            </div>
            <Toggle
              checked={p.enable_psreadline_options}
              onChange={(v) => setFlag("enable_psreadline_options", v)}
              label="Opções do PSReadLine"
              codeHint="colors"
              description="Configura busca no histórico com setas, menu Tab e cores de predição."
            />
            <Toggle
              checked={p.enable_completion_predictor}
              onChange={(v) => setFlag("enable_completion_predictor", v)}
              label="Predição de comandos"
              codeHint="HistoryAndPlugin"
              description="Ativa sugestões inline e em lista (requer PSReadLine 2.2+)."
            />
            <Toggle
              checked={p.enable_psfzf_lazy}
              onChange={(v) => setFlag("enable_psfzf_lazy", v)}
              label="PSFzf (lazy)"
              codeHint="Ctrl+t / Ctrl+r"
              description="Adia o carregamento completo do PSFzf até o primeiro atalho fuzzy."
            />
            <Toggle
              checked={p.enable_zoxide}
              onChange={(v) => setFlag("enable_zoxide", v)}
              label="zoxide"
              codeHint="z / zi"
              description="Habilita navegação rápida para diretórios frequentes."
            />
            <Toggle
              checked={p.enable_gh_completion}
              onChange={(v) => setFlag("enable_gh_completion", v)}
              label="Autocompletar GitHub CLI"
              codeHint="gh"
              description="Registra completions do gh usando cache local."
            />
            <Toggle
              checked={p.enable_winget_completer}
              onChange={(v) => setFlag("enable_winget_completer", v)}
              label="Autocompletar WinGet"
              codeHint="winget"
              description="Adiciona ArgumentCompleter nativo para subcomandos do winget."
            />
          </section>

          {/* Aliases */}
          <section className="v-card p-4 space-y-1">
            <div className="px-3 pb-2 border-b border-border mb-1">
              <h3 className="text-[14.5px] font-semibold text-text">Aliases</h3>
              <p className="text-[12px] text-muted">
                Substitutos modernos e atalhos curtos para o dia a dia.
              </p>
            </div>
            <Toggle
              checked={p.aliases.ls_eza}
              onChange={(v) => setAlias("ls_eza", v)}
              label="ls → eza"
              codeHint="ls"
              description="Listagem moderna com ícones e diretórios primeiro."
            />
            <Toggle
              checked={p.aliases.ll}
              onChange={(v) => setAlias("ll", v)}
              label="ll (detalhado + git)"
              codeHint="ll"
              description="Exibe permissões, tamanho, data e status do Git."
            />
            <Toggle
              checked={p.aliases.la}
              onChange={(v) => setAlias("la", v)}
              label="la (incluir ocultos)"
              codeHint="la"
              description="Inclui arquivos e pastas ocultas na listagem."
            />
            <Toggle
              checked={p.aliases.lt}
              onChange={(v) => setAlias("lt", v)}
              label="lt (árvore)"
              codeHint="lt"
              description="Visualização em árvore com profundidade padrão."
            />
            <Toggle
              checked={p.aliases.cat_bat}
              onChange={(v) => setAlias("cat_bat", v)}
              label="cat → bat"
              codeHint="cat"
              description="Visualização com syntax highlighting e numeração de linhas."
            />
            <Toggle
              checked={p.aliases.lg_lazygit}
              onChange={(v) => setAlias("lg_lazygit", v)}
              label="lg → lazygit"
              codeHint="lg"
              description="Atalho rápido para abrir a interface TUI do Git."
            />
            <Toggle
              checked={p.aliases.cheats_ajuda}
              onChange={(v) => setAlias("cheats_ajuda", v)}
              label="cheats → ajuda"
              codeHint="cheats"
              description="Alias alternativo para exibir a colinha do Vellum."
            />
          </section>

          {/* Functions */}
          <section className="v-card p-4 space-y-1">
            <div className="px-3 pb-2 border-b border-border mb-1">
              <h3 className="text-[14.5px] font-semibold text-text">
                Funções utilitárias
              </h3>
              <p className="text-[12px] text-muted">
                Helpers produtivos incluídos diretamente no script gerado.
              </p>
            </div>
            <Toggle
              checked={p.functions.y}
              onChange={(v) => setFn("y", v)}
              label="y (Yazi com cd automático)"
              codeHint="y"
              description="Abre o Yazi e muda o diretório atual do shell ao sair."
            />
            <Toggle
              checked={p.functions.mkcd}
              onChange={(v) => setFn("mkcd", v)}
              label="mkcd"
              codeHint="mkcd <dir>"
              description="Cria uma pasta (se não existir) e entra nela."
            />
            <Toggle
              checked={p.functions.which}
              onChange={(v) => setFn("which", v)}
              label="which"
              codeHint="which <cmd>"
              description="Mostra o caminho exato onde um comando está instalado."
            />
            <Toggle
              checked={p.functions.ports}
              onChange={(v) => setFn("ports", v)}
              label="ports"
              codeHint="ports"
              description="Lista portas TCP abertas e o processo correspondente."
            />
            <Toggle
              checked={p.functions.reload}
              onChange={(v) => setFn("reload", v)}
              label="reload"
              codeHint="reload"
              description="Recarrega o perfil PowerShell na sessão atual."
            />
            <Toggle
              checked={p.functions.ajuda}
              onChange={(v) => setFn("ajuda", v)}
              label="ajuda"
              codeHint="ajuda [filtro]"
              description="Imprime a colinha configurada na tela Colinha."
            />
            <Toggle
              checked={p.enable_cached_init && p.functions.update_profile_cache}
              disabled={!p.enable_cached_init}
              onChange={(v) => setFn("update_profile_cache", v)}
              label="Update-ProfileCache"
              codeHint="Update-ProfileCache"
              description={
                p.enable_cached_init
                  ? "Limpa os arquivos de cache de inicialização do perfil."
                  : "Requer Cache de inicialização ativado acima."
              }
            />
          </section>
        </div>
      ) : tab === "diff" ? (
        <section className="v-card p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-[14.5px] font-semibold text-text">
                Comparação com o script atual em disco
              </h3>
              <p className="text-[12px] text-muted mt-0.5">
                Veja exatamente quais linhas serão adicionadas ou removidas ao clicar em <strong>Aplicar</strong>.
              </p>
            </div>
            <button
              type="button"
              onClick={() => void loadDiff()}
              disabled={loadingDiff}
              className="v-btn-secondary flex items-center gap-1.5 px-3 py-1.5 text-[12px]"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loadingDiff ? "animate-spin" : ""}`} />
              <span>Recalcular</span>
            </button>
          </div>
          {loadingDiff && !profileDiff ? (
            <div className="p-8 flex items-center justify-center gap-2 text-[13px] text-muted">
              <Loader2 className="w-4 h-4 animate-spin" />
              <span>Calculando diff…</span>
            </div>
          ) : diffError ? (
            <div className="p-4 text-[13px] text-danger">
              Erro ao calcular diff: {diffError}
            </div>
          ) : profileDiff ? (
            <DiffViewer diff={profileDiff} />
          ) : null}
        </section>
      ) : (
        /* Code preview panel */
        <section className="v-card overflow-hidden">
          <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 bg-surface-alt border-b border-border">
            <div className="flex items-center gap-2 min-w-0">
              <Code2 className="w-4 h-4 text-accent shrink-0" />
              <span className="font-mono text-[12px] text-text truncate">
                {draft.meta.generated_script_path}
              </span>
              <span className="text-[11px] font-mono text-muted">
                ({previewLines.length} linhas)
              </span>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={loadPreview}
                disabled={loadingPreview}
                className="v-btn-secondary flex items-center gap-1.5 px-2.5 py-1 text-[12px]"
              >
                <RefreshCw className={`w-3 h-3 ${loadingPreview ? "animate-spin" : ""}`} />
                <span>Atualizar</span>
              </button>
              <button
                type="button"
                onClick={handleCopyPreview}
                disabled={!previewCode}
                className="v-btn-secondary flex items-center gap-1.5 px-2.5 py-1 text-[12px]"
              >
                {copied ? <Check className="w-3 h-3 text-success" /> : <Copy className="w-3 h-3" />}
                <span>{copied ? "Copiado" : "Copiar"}</span>
              </button>
            </div>
          </div>

          {loadingPreview && !previewCode ? (
            <div className="p-8 flex items-center justify-center gap-2 text-[13px] text-muted">
              <Loader2 className="w-4 h-4 animate-spin" />
              <span>Gerando pré-visualização…</span>
            </div>
          ) : previewError ? (
            <div className="p-6 text-[13px] text-danger">
              Erro ao gerar preview: {previewError}
            </div>
          ) : (
            <div className="bg-canvas overflow-x-auto max-h-[540px] overflow-y-auto p-3">
              <pre className="font-mono text-[12px] leading-[1.6] m-0">
                {previewLines.map((line, i) => {
                  const isComment = line.trimStart().startsWith("#");
                  return (
                    <div key={i} className="flex hover:bg-surface">
                      <span className="w-10 pr-3 text-right select-none text-muted opacity-55 shrink-0">
                        {i + 1}
                      </span>
                      <code
                        className={isComment ? "text-muted" : "text-text"}
                        style={{ whiteSpace: "pre" }}
                      >
                        {line || " "}
                      </code>
                    </div>
                  );
                })}
              </pre>
            </div>
          )}
        </section>
      )}

      {/* Import summary modal */}
      <Modal
        open={importSummary !== null}
        onClose={() => setImportSummary(null)}
        title="Resumo da importação do perfil"
        subtitle={
          <span className="font-mono text-[11.5px]">
            {importSummary?.source_path}
          </span>
        }
        maxWidthClass="max-w-[560px]"
        footer={
          <>
            <button
              type="button"
              onClick={() => setImportSummary(null)}
              className="v-btn-secondary px-3.5 py-2 text-[13px]"
            >
              Cancelar
            </button>
            <button
              type="button"
              onClick={() => {
                if (!importSummary) return;
                onApplyImportSummary(importSummary);
                setImportSummary(null);
              }}
              className="v-btn-primary px-3.5 py-2 text-[13px]"
            >
              Aplicar ao rascunho
            </button>
          </>
        }
      >
        {importSummary && (
          <div className="space-y-4 text-[13px]">
            <div className="grid grid-cols-3 gap-2.5">
              <div className="rounded-xl bg-canvas border border-border p-3">
                <div className="text-[11px] text-muted">Linhas lidas</div>
                <div className="font-mono text-[18px] font-bold text-text mt-0.5">
                  {importSummary.line_count}
                </div>
              </div>
              <div className="rounded-xl bg-canvas border border-border p-3">
                <div className="text-[11px] text-muted">Recursos</div>
                <div className="font-mono text-[18px] font-bold text-accent mt-0.5">
                  {importSummary.detected_features.length}
                </div>
              </div>
              <div className="rounded-xl bg-canvas border border-border p-3">
                <div className="text-[11px] text-muted">Itens na colinha</div>
                <div className="font-mono text-[18px] font-bold text-accent-2 mt-0.5">
                  {importSummary.detected_cheatsheet.length}
                </div>
              </div>
            </div>

            {importSummary.detected_features.length > 0 && (
              <div>
                <h4 className="text-[12px] font-semibold text-muted uppercase tracking-wide mb-2">
                  Recursos detectados
                </h4>
                <div className="flex flex-wrap gap-1.5">
                  {importSummary.detected_features.map((feat) => (
                    <span
                      key={feat}
                      className="v-tint-accent border rounded-full px-2.5 py-0.5 text-[11.5px]"
                    >
                      {feat}
                    </span>
                  ))}
                </div>
              </div>
            )}

            {(importSummary.detected_bat_theme ||
              importSummary.detected_omp_config_path ||
              importSummary.detected_cache_dir) && (
              <div className="rounded-xl bg-canvas border border-border p-3 space-y-1.5 text-[12px] font-mono">
                {importSummary.detected_bat_theme && (
                  <div>
                    <span className="text-muted">BAT_THEME: </span>
                    <span className="text-text">{importSummary.detected_bat_theme}</span>
                  </div>
                )}
                {importSummary.detected_omp_config_path && (
                  <div className="break-all">
                    <span className="text-muted">OMP: </span>
                    <span className="text-text">{importSummary.detected_omp_config_path}</span>
                  </div>
                )}
                {importSummary.detected_cache_dir && (
                  <div className="break-all">
                    <span className="text-muted">Cache: </span>
                    <span className="text-text">{importSummary.detected_cache_dir}</span>
                  </div>
                )}
              </div>
            )}

            {importSummary.warnings.length > 0 && (
              <div className="v-tint-warning border rounded-xl p-3 space-y-1 text-[12px]">
                <div className="font-semibold flex items-center gap-1.5">
                  <AlertTriangle className="w-3.5 h-3.5" />
                  Avisos
                </div>
                <ul className="list-disc pl-5 space-y-0.5">
                  {importSummary.warnings.map((w, idx) => (
                    <li key={idx}>{w}</li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}
      </Modal>
    </div>
  );
};
