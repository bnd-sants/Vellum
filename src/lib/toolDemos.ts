export type DemoTokenTone =
  | "default"
  | "muted"
  | "accent"
  | "accent2"
  | "success"
  | "warning"
  | "danger"
  | "bold";

export interface DemoSegment {
  text: string;
  tone?: DemoTokenTone;
  highlightBg?: "add" | "remove" | "accent";
}

export interface DemoLine {
  segments: DemoSegment[];
}

export type ScreencastScreen =
  | {
      kind: "terminal";
      history?: Array<{
        cwd: string;
        command: string;
        lines: DemoLine[];
      }>;
      activePrompt?: {
        cwd: string;
        command: string;
        typing?: boolean;
        lines?: DemoLine[];
      };
      scrollOffset?: number;
    }
  | {
      kind: "delta";
      file: string;
      rows: Array<{
        leftNo?: string;
        left?: DemoSegment[];
        leftKind?: "same" | "remove";
        rightNo?: string;
        right?: DemoSegment[];
        rightKind?: "same" | "add";
      }>;
      highlightRow?: number;
    }
  | {
      kind: "fzf";
      query: string;
      typingQuery?: boolean;
      totalCount: number;
      matches: Array<{ path: string; matchIndices?: number[] }>;
      selectedIdx: number;
      previewTitle: string;
      previewLines: DemoLine[];
    }
  | {
      kind: "lazygit";
      activePane: "files" | "diff" | "commit";
      files: Array<{ status: "M" | "A"; staged: boolean; name: string }>;
      selectedFileIdx: number;
      commitModal?: { message: string; typing?: boolean };
      statusBanner?: string;
      diffLines: DemoLine[];
    }
  | {
      kind: "yazi";
      cwd: string;
      parent: string[];
      current: Array<{ name: string; isDir?: boolean }>;
      selectedIdx: number;
      previewTitle: string;
      previewLines: DemoLine[];
    }
  | {
      kind: "bottom";
      cpuPct: number;
      cpuSeries: number[];
      ramUsedGb: number;
      ramTotalGb: number;
      sortBy: "CPU%" | "MEM%";
      processes: Array<{
        pid: number;
        name: string;
        cpu: string;
        mem: string;
        hot?: boolean;
      }>;
    };

export interface ScreencastStep {
  id: string;
  label: string;
  durationMs: number;
  caption: string;
  /** Cursor position in % of stage (0..100) */
  cursor: { x: number; y: number; click?: boolean };
  /** Keycaps shown in the floating HUD */
  keys?: string[];
  screen: ScreencastScreen;
}

export interface ToolDemoSpec {
  toolId: string;
  tagline: string;
  replaces: string;
  aliases: string[];
  copyCommand: string;
  steps: ScreencastStep[];
}

const s = (
  text: string,
  tone: DemoTokenTone = "default",
  highlightBg?: "add" | "remove" | "accent",
): DemoSegment => ({ text, tone, highlightBg });

const l = (...segments: DemoSegment[]): DemoLine => ({ segments });

export const TOOL_DEMOS: Record<string, ToolDemoSpec> = {
  eza: {
    toolId: "eza",
    tagline:
      "Listagem moderna de arquivos com ícones Nerd Font, status Git e visualização em árvore.",
    replaces: "ls / dir",
    aliases: ["ls", "ll", "la", "lt"],
    copyCommand: "ll",
    steps: [
      {
        id: "focus",
        label: "Abrir terminal",
        durationMs: 1100,
        caption: "Usuário clica no Windows Terminal para iniciar uma listagem detalhada.",
        cursor: { x: 34, y: 42, click: true },
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "" },
        },
      },
      {
        id: "type-ll",
        label: "Digitar ll",
        durationMs: 1300,
        caption: "Digita o alias `ll` (criado automaticamente pelo Vellum usando eza).",
        cursor: { x: 46, y: 44 },
        keys: ["l", "l", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "ll", typing: true },
        },
      },
      {
        id: "result-ll",
        label: "Lista + Git",
        durationMs: 2600,
        caption: "Saída colorida com permissões, tamanhos legíveis, pastas e status Git [M]/[N].",
        cursor: { x: 64, y: 56 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "ll",
            lines: [
              l(s("Mode   Size  Name              Git", "muted")),
              l(s("d----   -    ", "muted"), s(" src/", "accent2"), s("            "), s("M", "warning")),
              l(s("d----   -    ", "muted"), s(" src-tauri/", "accent2"), s("      "), s("-", "muted")),
              l(s("-a---  1.2k  ", "muted"), s(" package.json", "default"), s("    "), s("M", "warning")),
              l(s("-a---  4.8k  ", "muted"), s(" README.md", "default"), s("       "), s("-", "muted")),
              l(s("-a---  3.1k  ", "muted"), s(" ROADMAP.md", "success"), s("      "), s("N", "success")),
            ],
          },
        },
      },
      {
        id: "type-lt",
        label: "Árvore (lt)",
        durationMs: 1300,
        caption: "Em seguida, digita `lt` para inspecionar a estrutura em árvore do projeto.",
        cursor: { x: 28, y: 76, click: true },
        keys: ["l", "t", "Enter"],
        screen: {
          kind: "terminal",
          history: [
            {
              cwd: "~/Vellum",
              command: "ll",
              lines: [
                l(s("d----   -    ", "muted"), s(" src/", "accent2"), s("            "), s("M", "warning")),
                l(s("-a---  1.2k  ", "muted"), s(" package.json", "default"), s("    "), s("M", "warning")),
              ],
            },
          ],
          activePrompt: { cwd: "~/Vellum", command: "lt", typing: true },
        },
      },
      {
        id: "result-lt",
        label: "Resultado árvore",
        durationMs: 2600,
        caption: "A hierarquia aparece na hora, respeitando a profundidade configurada.",
        cursor: { x: 52, y: 66 },
        screen: {
          kind: "terminal",
          history: [
            {
              cwd: "~/Vellum",
              command: "ll",
              lines: [
                l(s("d----   -    ", "muted"), s(" src/", "accent2"), s("            "), s("M", "warning")),
              ],
            },
          ],
          activePrompt: {
            cwd: "~/Vellum",
            command: "lt",
            lines: [
              l(s(".", "bold")),
              l(s("├── ", "muted"), s(" src/", "accent2")),
              l(s("│   ├── ", "muted"), s(" components/", "accent2")),
              l(s("│   │   ├── ", "muted"), s(" Layout.tsx", "default")),
              l(s("│   │   └── ", "muted"), s(" WelcomeModal.tsx", "success")),
              l(s("│   └── ", "muted"), s(" pages/", "accent2")),
              l(s("└── ", "muted"), s(" src-tauri/", "accent2")),
            ],
          },
        },
      },
    ],
  },

  bat: {
    toolId: "bat",
    tagline:
      "Substituto do cat com syntax highlighting, numeração de linhas e marcadores Git.",
    replaces: "cat / Get-Content",
    aliases: ["cat → bat"],
    copyCommand: "cat src/main.rs",
    steps: [
      {
        id: "focus",
        label: "Focar prompt",
        durationMs: 1000,
        caption: "Usuário clica no terminal para ler um arquivo Rust.",
        cursor: { x: 30, y: 38, click: true },
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "" },
        },
      },
      {
        id: "type-cat",
        label: "Digitar cat",
        durationMs: 1700,
        caption: "Digita `cat src/main.rs` — o Vellum mapeia `cat` para o `bat` com seu tema ativo.",
        cursor: { x: 48, y: 40 },
        keys: ["c", "a", "t", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "cat src/main.rs",
            typing: true,
          },
        },
      },
      {
        id: "output",
        label: "Syntax + Git",
        durationMs: 2800,
        caption: "Código colorido com números de linha e marcadores `+` / `~` das alterações Git.",
        cursor: { x: 60, y: 58 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "cat src/main.rs",
            lines: [
              l(s("───────┬────────────────────────────────────────────", "muted")),
              l(s("       │ File: ", "muted"), s("src/main.rs", "bold")),
              l(s("───────┼────────────────────────────────────────────", "muted")),
              l(s("   1   │ ", "muted"), s("use ", "accent"), s("vellum_lib::run;", "accent2")),
              l(s("   2   │ ", "muted")),
              l(s("   3 ", "muted"), s("+", "success"), s(" │ ", "muted"), s("fn ", "accent"), s("main", "accent2"), s("() {")),
              l(s("   4 ", "muted"), s("~", "warning"), s(" │ ", "muted"), s("    let ", "accent"), s("mode = ", "default"), s("\"beta\"", "success"), s(";")),
              l(s("   5   │ ", "muted"), s("    run(mode);", "default")),
              l(s("   6   │ ", "muted"), s("}")),
              l(s("───────┴────────────────────────────────────────────", "muted")),
            ],
          },
        },
      },
      {
        id: "range",
        label: "Intervalo (-r)",
        durationMs: 2400,
        caption: "Também permite filtrar apenas linhas específicas com `bat -r 3:6`.",
        cursor: { x: 24, y: 66, click: true },
        keys: ["b", "a", "t", "-r"],
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "bat -r 3:6 src/main.rs",
            lines: [
              l(s("   3 ", "muted"), s("+", "success"), s(" │ ", "muted"), s("fn ", "accent"), s("main", "accent2"), s("() {")),
              l(s("   4 ", "muted"), s("~", "warning"), s(" │ ", "muted"), s("    let ", "accent"), s("mode = ", "default"), s("\"beta\"", "success"), s(";")),
              l(s("   5   │ ", "muted"), s("    run(mode);", "default")),
              l(s("   6   │ ", "muted"), s("}")),
            ],
          },
        },
      },
    ],
  },

  delta: {
    toolId: "delta",
    tagline:
      "Pager de Git lado a lado com realce palavra por palavra sincronizado ao tema do Vellum.",
    replaces: "git diff padrão",
    aliases: ["git diff / git log -p"],
    copyCommand: "git diff",
    steps: [
      {
        id: "cmd",
        label: "Rodar git diff",
        durationMs: 1500,
        caption: "Usuário roda `git diff` — o Vellum já configurou o delta no `.gitconfig`.",
        cursor: { x: 38, y: 38, click: true },
        keys: ["g", "i", "t", "diff", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "git diff", typing: true },
        },
      },
      {
        id: "split",
        label: "Diff lado a lado",
        durationMs: 2600,
        caption: "Antes (esquerda) vs Depois (direita), destacando exatamente os tokens alterados.",
        cursor: { x: 72, y: 52 },
        screen: {
          kind: "delta",
          file: "src/components/Layout.tsx",
          rows: [
            {
              leftNo: "83",
              left: [s("  <span className=\"badge\">")],
              leftKind: "same",
              rightNo: "83",
              right: [s("  <span className=\"badge\">")],
              rightKind: "same",
            },
            {
              leftNo: "84",
              left: [s("    "), s("MVP", "danger", "remove")],
              leftKind: "remove",
              rightNo: "84",
              right: [s("    "), s("BETA", "success", "add")],
              rightKind: "add",
            },
            {
              leftNo: "85",
              left: [s("  </span>")],
              leftKind: "same",
              rightNo: "85",
              right: [s("  </span>")],
              rightKind: "same",
            },
            {
              leftNo: "86",
              left: [s("  const width = "), s("224", "danger", "remove"), s(";")],
              leftKind: "remove",
              rightNo: "86",
              right: [s("  const width = collapsed ? "), s("66 : 236", "success", "add"), s(";")],
              rightKind: "add",
            },
          ],
          highlightRow: 1,
        },
      },
      {
        id: "inspect",
        label: "Inspecionar linha",
        durationMs: 2400,
        caption: "Fica fácil revisar mudanças complexas sem precisar sair do terminal.",
        cursor: { x: 78, y: 74, click: true },
        keys: ["↓", "↓"],
        screen: {
          kind: "delta",
          file: "src/components/Layout.tsx",
          rows: [
            {
              leftNo: "83",
              left: [s("  <span className=\"badge\">")],
              leftKind: "same",
              rightNo: "83",
              right: [s("  <span className=\"badge\">")],
              rightKind: "same",
            },
            {
              leftNo: "84",
              left: [s("    "), s("MVP", "danger", "remove")],
              leftKind: "remove",
              rightNo: "84",
              right: [s("    "), s("BETA", "success", "add")],
              rightKind: "add",
            },
            {
              leftNo: "85",
              left: [s("  </span>")],
              leftKind: "same",
              rightNo: "85",
              right: [s("  </span>")],
              rightKind: "same",
            },
            {
              leftNo: "86",
              left: [s("  const width = "), s("224", "danger", "remove"), s(";")],
              leftKind: "remove",
              rightNo: "86",
              right: [s("  const width = collapsed ? "), s("66 : 236", "success", "add"), s(";")],
              rightKind: "add",
            },
          ],
          highlightRow: 3,
        },
      },
    ],
  },

  fzf: {
    toolId: "fzf",
    tagline:
      "Buscador fuzzy interativo com preview instantâneo de arquivos (Ctrl+T), histórico (Ctrl+R) e Git (Ctrl+G).",
    replaces: "Navegação manual de pastas",
    aliases: ["Ctrl+T", "Ctrl+R", "Ctrl+G"],
    copyCommand: "fd | fzf",
    steps: [
      {
        id: "shortcut",
        label: "Apertar Ctrl+T",
        durationMs: 1300,
        caption: "No meio de qualquer comando, o usuário aperta Ctrl+T para abrir o PSFzf.",
        cursor: { x: 42, y: 46, click: true },
        keys: ["Ctrl", "T"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "code " },
        },
      },
      {
        id: "filter-1",
        label: "Digitar filtro",
        durationMs: 2000,
        caption: "Digita apenas `them` fora de ordem — a lista reduz na hora e o preview carrega ao lado.",
        cursor: { x: 26, y: 26 },
        keys: ["t", "h", "e", "m"],
        screen: {
          kind: "fzf",
          query: "them",
          typingQuery: true,
          totalCount: 48,
          matches: [
            { path: "src/pages/ThemesPage.tsx", matchIndices: [10, 11, 12, 13] },
            { path: "src/lib/themeUtils.ts", matchIndices: [8, 9, 10, 11] },
            { path: "src/components/ThemeEditorModal.tsx", matchIndices: [15, 16, 17, 18] },
            { path: "src-tauri/src/services/theme_apply.rs", matchIndices: [23, 24, 25, 26] },
          ],
          selectedIdx: 0,
          previewTitle: "ThemesPage.tsx",
          previewLines: [
            l(s("1 ", "muted"), s("export const ", "accent"), s("ThemesPage", "accent2"), s(" = () => {")),
            l(s("2 ", "muted"), s("  // 8 temas verificados", "muted")),
            l(s("3 ", "muted"), s("  return ", "accent"), s("<ThemeGrid />", "success"), s(";")),
            l(s("4 ", "muted"), s("};")),
          ],
        },
      },
      {
        id: "move-down",
        label: "Trocar item",
        durationMs: 2100,
        caption: "Aperta ↓ e o painel direito atualiza instantaneamente para o arquivo Rust.",
        cursor: { x: 26, y: 58 },
        keys: ["↓", "↓", "↓"],
        screen: {
          kind: "fzf",
          query: "them",
          totalCount: 48,
          matches: [
            { path: "src/pages/ThemesPage.tsx", matchIndices: [10, 11, 12, 13] },
            { path: "src/lib/themeUtils.ts", matchIndices: [8, 9, 10, 11] },
            { path: "src/components/ThemeEditorModal.tsx", matchIndices: [15, 16, 17, 18] },
            { path: "src-tauri/src/services/theme_apply.rs", matchIndices: [23, 24, 25, 26] },
          ],
          selectedIdx: 3,
          previewTitle: "theme_apply.rs",
          previewLines: [
            l(s("1 ", "muted"), s("pub fn ", "accent"), s("apply_windows_terminal", "accent2"), s("(")),
            l(s("2 ", "muted"), s("  theme: ", "default"), s("&ThemePreset", "warning")),
            l(s("3 ", "muted"), s(") -> ", "default"), s("AppResult<()>", "success"), s(" {")),
            l(s("4 ", "muted"), s("  sync_wt_settings(theme)", "default")),
          ],
        },
      },
      {
        id: "selected",
        label: "Confirmar Enter",
        durationMs: 2000,
        caption: "Aperta Enter e o caminho selecionado cai direto no prompt do PowerShell!",
        cursor: { x: 56, y: 42 },
        keys: ["Enter"],
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "code src-tauri/src/services/theme_apply.rs",
          },
        },
      },
    ],
  },

  lazygit: {
    toolId: "lazygit",
    tagline:
      "Interface TUI completa para Git: stage, diff, commit, branches e push em segundos pelo teclado.",
    replaces: "Sequências longas de git add / commit / push",
    aliases: ["lg → lazygit"],
    copyCommand: "lg",
    steps: [
      {
        id: "launch",
        label: "Abrir com lg",
        durationMs: 1300,
        caption: "Usuário clica no terminal e digita `lg` (alias gerenciado pelo Vellum).",
        cursor: { x: 32, y: 42, click: true },
        keys: ["l", "g", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "lg", typing: true },
        },
      },
      {
        id: "files",
        label: "Ver arquivos",
        durationMs: 2000,
        caption: "O painel abre mostrando arquivos modificados à esquerda e diff colorido à direita.",
        cursor: { x: 24, y: 44, click: true },
        screen: {
          kind: "lazygit",
          activePane: "files",
          files: [
            { status: "M", staged: false, name: "src/components/Layout.tsx" },
            { status: "A", staged: false, name: "src/components/WelcomeModal.tsx" },
          ],
          selectedFileIdx: 0,
          diffLines: [
            l(s("@@ -82,3 +82,4 @@", "accent2")),
            l(s("- <span className=\"badge\">MVP</span>", "danger")),
            l(s("+ <span className=\"badge\">BETA</span>", "success")),
            l(s("+ <CommandPalette open={showPalette} />", "success")),
          ],
        },
      },
      {
        id: "stage",
        label: "Dar stage (Space)",
        durationMs: 2000,
        caption: "Aperta Space para colocar o arquivo em stage — o marcador fica verde na hora.",
        cursor: { x: 24, y: 44 },
        keys: ["Space"],
        screen: {
          kind: "lazygit",
          activePane: "files",
          files: [
            { status: "M", staged: true, name: "src/components/Layout.tsx" },
            { status: "A", staged: true, name: "src/components/WelcomeModal.tsx" },
          ],
          selectedFileIdx: 1,
          diffLines: [
            l(s("@@ -0,0 +1,4 @@", "accent2")),
            l(s("+ export const WelcomeModal = () => {", "success")),
            l(s("+   // Guia interativo em 4 etapas", "success")),
            l(s("+ };", "success")),
          ],
        },
      },
      {
        id: "commit",
        label: "Commitar (c)",
        durationMs: 2600,
        caption: "Aperta `c`, digita a mensagem de commit e confirma com Enter — pronto!",
        cursor: { x: 52, y: 54 },
        keys: ["c", "Enter"],
        screen: {
          kind: "lazygit",
          activePane: "commit",
          files: [
            { status: "M", staged: true, name: "src/components/Layout.tsx" },
            { status: "A", staged: true, name: "src/components/WelcomeModal.tsx" },
          ],
          selectedFileIdx: 1,
          commitModal: {
            message: "feat(ui): redesign estilo Prism e Welcome Portal",
            typing: true,
          },
          statusBanner: "2 arquivos em stage prontos para commit",
          diffLines: [
            l(s("@@ -0,0 +1,4 @@", "accent2")),
            l(s("+ export const WelcomeModal = () => {", "success")),
          ],
        },
      },
    ],
  },

  yazi: {
    toolId: "yazi",
    tagline:
      "Gerenciador de arquivos TUI em 3 painéis; o wrapper `y` muda sua pasta do PowerShell ao sair.",
    replaces: "Alternar para o Windows Explorer",
    aliases: ["y (wrapper cd)", "yazi"],
    copyCommand: "y",
    steps: [
      {
        id: "launch",
        label: "Digitar y",
        durationMs: 1200,
        caption: "Usuário digita `y` (função wrapper do Vellum) para navegar visualmente.",
        cursor: { x: 30, y: 40, click: true },
        keys: ["y", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "y", typing: true },
        },
      },
      {
        id: "browse",
        label: "Navegar pastas",
        durationMs: 2200,
        caption: "Painel triplo: pasta pai, pasta atual e preview instantâneo do conteúdo.",
        cursor: { x: 46, y: 42 },
        keys: ["↓", "→"],
        screen: {
          kind: "yazi",
          cwd: "C:\\Projetos\\Vellum\\src",
          parent: ["docs/", "src/", "src-tauri/"],
          current: [
            { name: "components/", isDir: true },
            { name: "lib/", isDir: true },
            { name: "pages/", isDir: true },
            { name: "App.tsx" },
          ],
          selectedIdx: 0,
          previewTitle: "components/",
          previewLines: [
            l(s("CommandPalette.tsx", "accent2")),
            l(s("Layout.tsx", "default")),
            l(s("ToolDemoModal.tsx", "success")),
            l(s("WelcomeModal.tsx", "success")),
          ],
        },
      },
      {
        id: "preview-file",
        label: "Preview de arquivo",
        durationMs: 2200,
        caption: "Entra em `components/` e visualiza o código sem abrir o editor.",
        cursor: { x: 74, y: 50, click: true },
        keys: ["→", "↓"],
        screen: {
          kind: "yazi",
          cwd: "C:\\Projetos\\Vellum\\src\\components",
          parent: ["components/", "lib/", "pages/"],
          current: [
            { name: "CommandPalette.tsx" },
            { name: "Layout.tsx" },
            { name: "ToolDemoModal.tsx" },
            { name: "WelcomeModal.tsx" },
          ],
          selectedIdx: 1,
          previewTitle: "Layout.tsx",
          previewLines: [
            l(s("export const ", "accent"), s("Layout", "accent2"), s(" = () => {")),
            l(s("  // Sidebar flutuante Prism", "muted")),
            l(s("  return <aside>…</aside>;", "default")),
            l(s("};")),
          ],
        },
      },
      {
        id: "exit-cd",
        label: "Sair e mudar pasta (q)",
        durationMs: 2200,
        caption: "Ao apertar `q`, o wrapper `y` já deixa seu PowerShell dentro de `src/components`!",
        cursor: { x: 38, y: 52 },
        keys: ["q"],
        screen: {
          kind: "terminal",
          history: [
            {
              cwd: "~/Vellum",
              command: "y",
              lines: [l(s("# Diretório atualizado automaticamente pelo wrapper y", "muted"))],
            },
          ],
          activePrompt: { cwd: "~/Vellum/src/components", command: "" },
        },
      },
    ],
  },

  bottom: {
    toolId: "bottom",
    tagline:
      "Monitor gráfico de CPU, RAM, disco, rede e processos direto no terminal.",
    replaces: "Gerenciador de Tarefas",
    aliases: ["btm"],
    copyCommand: "btm",
    steps: [
      {
        id: "run",
        label: "Abrir btm",
        durationMs: 1200,
        caption: "Usuário abre o monitor de sistema digitando `btm`.",
        cursor: { x: 32, y: 40, click: true },
        keys: ["b", "t", "m", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "btm", typing: true },
        },
      },
      {
        id: "live-1",
        label: "Monitor ao vivo",
        durationMs: 2300,
        caption: "Gráficos em tempo real de CPU, memória e tabela de processos.",
        cursor: { x: 30, y: 36 },
        screen: {
          kind: "bottom",
          cpuPct: 24,
          cpuSeries: [18, 22, 19, 25, 29, 24, 21, 24],
          ramUsedGb: 6.2,
          ramTotalGb: 16,
          sortBy: "CPU%",
          processes: [
            { pid: 1902, name: "cargo.exe", cpu: "18.4%", mem: "4.1%", hot: true },
            { pid: 4120, name: "pwsh.exe", cpu: "1.2%", mem: "0.8%" },
            { pid: 8824, name: "vellum.exe", cpu: "0.3%", mem: "0.5%" },
          ],
        },
      },
      {
        id: "live-2",
        label: "Ordenar por RAM",
        durationMs: 2400,
        caption: "Clica na coluna MEM% (ou tecla `m`) para identificar quem usa mais memória.",
        cursor: { x: 78, y: 66, click: true },
        keys: ["m"],
        screen: {
          kind: "bottom",
          cpuPct: 37,
          cpuSeries: [22, 19, 25, 29, 24, 31, 39, 37],
          ramUsedGb: 6.8,
          ramTotalGb: 16,
          sortBy: "MEM%",
          processes: [
            { pid: 1902, name: "cargo.exe", cpu: "26.1%", mem: "5.2%", hot: true },
            { pid: 5210, name: "msedgewebview2", cpu: "2.4%", mem: "2.1%" },
            { pid: 4120, name: "pwsh.exe", cpu: "1.1%", mem: "0.8%" },
          ],
        },
      },
    ],
  },

  fd: {
    toolId: "fd",
    tagline:
      "Alternativa ultrarrápida ao find que ignora .gitignore, node_modules e target automaticamente.",
    replaces: "find / Get-ChildItem -Recurse",
    aliases: ["fd <padrão>"],
    copyCommand: "fd Modal src",
    steps: [
      {
        id: "type",
        label: "Buscar arquivos",
        durationMs: 1600,
        caption: "Usuário busca todos os modais em `src/` com apenas `fd Modal src`.",
        cursor: { x: 38, y: 40, click: true },
        keys: ["f", "d", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "fd Modal src", typing: true },
        },
      },
      {
        id: "res",
        label: "Resultado instantâneo",
        durationMs: 2600,
        caption: "Resultados retornam em milissegundos sem poluição de pastas ignoradas.",
        cursor: { x: 54, y: 56 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "fd Modal src",
            lines: [
              l(s("src/components/", "muted"), s("Modal.tsx", "accent2")),
              l(s("src/components/", "muted"), s("ThemeEditorModal.tsx", "accent2")),
              l(s("src/components/", "muted"), s("ToolDemoModal.tsx", "success")),
              l(s("src/components/", "muted"), s("WelcomeModal.tsx", "success")),
            ],
          },
        },
      },
    ],
  },

  ripgrep: {
    toolId: "ripgrep",
    tagline:
      "Busca recursiva de texto e regex dentro de milhares de arquivos em milissegundos.",
    replaces: "grep / Select-String",
    aliases: ["rg"],
    copyCommand: "rg \"atomic_write_utf8\" src-tauri/src",
    steps: [
      {
        id: "type",
        label: "Rodar rg",
        durationMs: 1800,
        caption: "Procura todas as chamadas de `atomic_write_utf8` no backend Rust.",
        cursor: { x: 40, y: 40, click: true },
        keys: ["r", "g", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "rg atomic_write_utf8 src-tauri/src",
            typing: true,
          },
        },
      },
      {
        id: "hits",
        label: "Matches destacados",
        durationMs: 2800,
        caption: "Agrupa por arquivo, mostra número da linha e destaca exatamente o trecho encontrado.",
        cursor: { x: 58, y: 60 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "rg atomic_write_utf8 src-tauri/src",
            lines: [
              l(s("src-tauri/src/services/fs_util.rs", "accent")),
              l(s("14:", "success"), s("pub fn "), s("atomic_write_utf8", "danger", "remove"), s("(path: &Path)")),
              l(s("src-tauri/src/services/config_store.rs", "accent")),
              l(s("89:", "success"), s("    "), s("atomic_write_utf8", "danger", "remove"), s("(&path, &toml)?;")),
              l(s("src-tauri/src/providers/github.rs", "accent")),
              l(s("118:", "success"), s("    "), s("atomic_write_utf8", "danger", "remove"), s("(&manifest, &json)?;")),
            ],
          },
        },
      },
    ],
  },

  jq: {
    toolId: "jq",
    tagline: "Filtra, formata e transforma dados JSON direto na linha de comando.",
    replaces: "Inspeção manual de JSON",
    aliases: ["jq"],
    copyCommand: "cat package.json | jq '{name, version}'",
    steps: [
      {
        id: "type",
        label: "Filtrar JSON",
        durationMs: 1800,
        caption: "Extrai somente `name` e `version` do `package.json` em um pipeline.",
        cursor: { x: 44, y: 40, click: true },
        keys: ["j", "q", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "cat package.json | jq '{name, version}'",
            typing: true,
          },
        },
      },
      {
        id: "out",
        label: "JSON colorido",
        durationMs: 2500,
        caption: "Saída indentada, válida e colorida pronta para ler ou encadear.",
        cursor: { x: 46, y: 60 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "cat package.json | jq '{name, version}'",
            lines: [
              l(s("{")),
              l(s("  \"name\"", "accent2"), s(": "), s("\"vellum\"", "success"), s(",")),
              l(s("  \"version\"", "accent2"), s(": "), s("\"0.6.0-beta.2\"", "success")),
              l(s("}")),
            ],
          },
        },
      },
    ],
  },

  tealdeer: {
    toolId: "tealdeer",
    tagline: "Cliente tldr em Rust com exemplos diretos ao ponto de qualquer comando.",
    replaces: "Páginas --help extensas",
    aliases: ["tldr <comando>"],
    copyCommand: "tldr tar",
    steps: [
      {
        id: "type",
        label: "Consultar tldr",
        durationMs: 1500,
        caption: "Esqueceu as flags do `tar`? Basta digitar `tldr tar`.",
        cursor: { x: 36, y: 40, click: true },
        keys: ["t", "l", "d", "r", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~/Vellum", command: "tldr tar", typing: true },
        },
      },
      {
        id: "examples",
        label: "Exemplos prontos",
        durationMs: 2600,
        caption: "Recebe apenas os comandos mais úteis com exemplos copiáveis.",
        cursor: { x: 52, y: 58 },
        screen: {
          kind: "terminal",
          activePrompt: {
            cwd: "~/Vellum",
            command: "tldr tar",
            lines: [
              l(s("  tar", "bold"), s(" — Utilitário de arquivamento", "muted")),
              l(s("  - Criar .tar.gz:", "success")),
              l(s("      tar czf ", "accent2"), s("backup.tar.gz pasta/", "default")),
              l(s("  - Extrair .tar.gz:", "success")),
              l(s("      tar xzf ", "accent2"), s("backup.tar.gz", "default")),
            ],
          },
        },
      },
    ],
  },

  zoxide: {
    toolId: "zoxide",
    tagline: "Substituto inteligente do cd que aprende suas pastas mais frequentes.",
    replaces: "cd C:\\Users\\...\\Projetos\\Vellum",
    aliases: ["z <trecho>", "zi (interativo)"],
    copyCommand: "z vell",
    steps: [
      {
        id: "type",
        label: "Digitar z vell",
        durationMs: 1400,
        caption: "A partir de qualquer pasta, digita só `z vell`.",
        cursor: { x: 36, y: 40, click: true },
        keys: ["z", "Space", "v", "e", "l", "l", "Enter"],
        screen: {
          kind: "terminal",
          activePrompt: { cwd: "~", command: "z vell", typing: true },
        },
      },
      {
        id: "jumped",
        label: "Salto imediato",
        durationMs: 2200,
        caption: "O prompt pula direto para `~/Documents/Projetos/Vellum` instantaneamente!",
        cursor: { x: 50, y: 54 },
        screen: {
          kind: "terminal",
          history: [
            {
              cwd: "~",
              command: "z vell",
              lines: [],
            },
          ],
          activePrompt: { cwd: "~/Documents/Projetos/Vellum", command: "" },
        },
      },
      {
        id: "zi",
        label: "Interativo (zi)",
        durationMs: 2400,
        caption: "E digitando `zi`, o zoxide abre uma busca fuzzy com todas as pastas recentes.",
        cursor: { x: 30, y: 42, click: true },
        keys: ["z", "i", "Enter"],
        screen: {
          kind: "fzf",
          query: "proj",
          totalCount: 19,
          matches: [
            { path: "C:\\Users\\Admin\\Documents\\Projetos\\Vellum", matchIndices: [25, 26, 27, 28] },
            { path: "C:\\Users\\Admin\\Documents\\Projetos\\API", matchIndices: [25, 26, 27, 28] },
            { path: "C:\\Users\\Admin\\.config\\vellum", matchIndices: [] },
          ],
          selectedIdx: 0,
          previewTitle: "Vellum/",
            previewLines: [
              l(s(" src/", "accent2")),
              l(s(" src-tauri/", "accent2")),
              l(s(" package.json", "default")),
              l(s(" ROADMAP.md", "success")),
            ],
          },
        },
      ],
    },

    yq: {
      toolId: "yq",
      tagline:
        "Processador portátil de YAML, TOML e XML — lê e filtra arquivos de CI e configuração sem despejar texto gigante.",
      replaces: "Leitura manual de YAML/TOML",
      aliases: ["yq"],
      copyCommand: "yq '.jobs.build-windows.runs-on' .github/workflows/release.yml",
      steps: [
        {
          id: "type",
          label: "Consultar YAML/TOML",
          durationMs: 1700,
          caption: "Extrai exatamente a chave desejada de um workflow YAML ou Cargo.toml.",
          cursor: { x: 42, y: 40, click: true },
          keys: ["y", "q", "Enter"],
          screen: {
            kind: "terminal",
            activePrompt: {
              cwd: "~/Vellum",
              command: "yq '.package.version' src-tauri/Cargo.toml",
              typing: true,
            },
          },
        },
        {
          id: "out",
          label: "Valor extraído",
          durationMs: 2400,
          caption: "Retorna só o campo pedido — ideal para scripts e agentes de IA economizarem tokens.",
          cursor: { x: 46, y: 58 },
          screen: {
            kind: "terminal",
            activePrompt: {
              cwd: "~/Vellum",
              command: "yq '.package.version' src-tauri/Cargo.toml",
              lines: [
                l(s("0.7.0-beta.3", "success")),
                l(s("# Também lê JSON, XML e workflows .yml com a mesma sintaxe do jq", "muted")),
              ],
            },
          },
        },
      ],
    },

    "ast-grep": {
      toolId: "ast-grep",
      tagline:
        "Busca estrutural de código pela árvore sintática (AST) — encontra código real sem falsos positivos em comentários.",
      replaces: "Regex frágil em refatorações",
      aliases: ["sg --pattern"],
      copyCommand: "sg --pattern 'pub async fn $NAME($$$) -> AppResult<$T>' src-tauri/src",
      steps: [
        {
          id: "type",
          label: "Busca por AST",
          durationMs: 1900,
          caption: "Procura todas as funções async que retornam AppResult usando padrão sintático.",
          cursor: { x: 44, y: 40, click: true },
          keys: ["s", "g", "Enter"],
          screen: {
            kind: "terminal",
            activePrompt: {
              cwd: "~/Vellum",
              command: "sg -p 'pub async fn $NAME($$$)' src-tauri/src/commands",
              typing: true,
            },
          },
        },
        {
          id: "hits",
          label: "Matches estruturais",
          durationMs: 2700,
          caption: "Ignora comentários e strings — captura somente declarações reais de função.",
          cursor: { x: 56, y: 60 },
          screen: {
            kind: "terminal",
            activePrompt: {
              cwd: "~/Vellum",
              command: "sg -p 'pub async fn $NAME($$$)' src-tauri/src/commands",
              lines: [
                l(s("src-tauri/src/commands/diagnostics.rs", "accent")),
                l(s("38:", "success"), s("pub async fn ", "accent2"), s("measure_boot_time", "bold"), s("() -> AppResult<BootTimingReport>")),
                l(s("67:", "success"), s("pub async fn ", "accent2"), s("get_diagnostics", "bold"), s("(state: State<'_, AppState>)")),
                l(s("84:", "success"), s("pub async fn ", "accent2"), s("get_ai_agent_guide", "bold"), s("(state: State<'_, AppState>)")),
              ],
            },
          },
        },
      ],
    },

    tokei: {
      toolId: "tokei",
      tagline:
        "Radiografia instantânea do projeto por linguagem, arquivos e linhas de código respeitando .gitignore.",
      replaces: "Contagem manual de código",
      aliases: ["tokei"],
      copyCommand: "tokei",
      steps: [
        {
          id: "type",
          label: "Rodar tokei",
          durationMs: 1300,
          caption: "Usuário roda `tokei` na raiz do repositório.",
          cursor: { x: 34, y: 40, click: true },
          keys: ["t", "o", "k", "e", "i", "Enter"],
          screen: {
            kind: "terminal",
            activePrompt: { cwd: "~/Vellum", command: "tokei", typing: true },
          },
        },
        {
          id: "table",
          label: "Resumo por linguagem",
          durationMs: 2700,
          caption: "Em milissegundos exibe o tamanho real do projeto por linguagem.",
          cursor: { x: 54, y: 58 },
          screen: {
            kind: "terminal",
            activePrompt: {
              cwd: "~/Vellum",
              command: "tokei",
              lines: [
                l(s("============================================================", "muted")),
                l(s(" Language            Files     Lines      Code   Comments", "bold")),
                l(s("============================================================", "muted")),
                l(s(" Rust                   21      5420      4612        318", "accent")),
                l(s(" TSX                    14      3890      3410        142", "accent2")),
                l(s(" TypeScript              4      1380      1260         48", "success")),
                l(s(" CSS                     1       395       340         18", "warning")),
                l(s("============================================================", "muted")),
              ],
            },
          },
        },
      ],
    },
  };

export function getToolDemo(toolId: string): ToolDemoSpec | null {
  return TOOL_DEMOS[toolId] ?? null;
}
