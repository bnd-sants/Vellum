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
}

export interface DemoLine {
  segments: DemoSegment[];
  delayMs?: number;
}

export interface ToolDemoScenario {
  id: string;
  label: string;
  command: string;
  caption: string;
  lines: DemoLine[];
}

export interface ToolDemoSpec {
  toolId: string;
  tagline: string;
  replaces?: string;
  aliases: string[];
  scenarios: ToolDemoScenario[];
}

const s = (text: string, tone: DemoTokenTone = "default"): DemoSegment => ({
  text,
  tone,
});

export const TOOL_DEMOS: Record<string, ToolDemoSpec> = {
  bat: {
    toolId: "bat",
    tagline: "Visualizador de código no terminal com syntax highlighting, numeração e marcadores Git.",
    replaces: "cat / Get-Content",
    aliases: ["cat → bat"],
    scenarios: [
      {
        id: "highlight",
        label: "Syntax + Git",
        command: "cat src/main.rs",
        caption: "Realça a sintaxe automaticamente no tema ativo e destaca linhas modificadas no Git.",
        lines: [
          { segments: [s("───────┬───────────────────────────────────────────────", "muted")] },
          { segments: [s("       │ File: ", "muted"), s("src/main.rs", "bold")] },
          { segments: [s("───────┼───────────────────────────────────────────────", "muted")] },
          { segments: [s("   1   ", "muted"), s("use ", "accent"), s("std::env;", "accent2")] },
          { segments: [s("   2   ", "muted")] },
          { segments: [s("   3 ", "muted"), s("+", "success"), s(" fn ", "accent"), s("main", "accent2"), s("() {")] },
          { segments: [s("   4 ", "muted"), s("~", "warning"), s("     let ", "accent"), s("hub = ", "default"), s("\"Vellum\"", "success"), s(";")] },
          { segments: [s("   5   ", "muted"), s("     println!", "accent2"), s("("), s("\"Olá, {hub}!\"" , "success"), s(");")] },
          { segments: [s("   6   ", "muted"), s("}")] },
          { segments: [s("───────┴───────────────────────────────────────────────", "muted")] },
        ],
      },
      {
        id: "plain",
        label: "Trecho rápido",
        command: "bat -r 1:6 package.json",
        caption: "Mostre apenas um intervalo de linhas com o mesmo visual limpo.",
        lines: [
          { segments: [s("   1 │ ", "muted"), s("{")] },
          { segments: [s("   2 │ ", "muted"), s("  \"name\"", "accent2"), s(": "), s("\"vellum\"", "success"), s(",")] },
          { segments: [s("   3 │ ", "muted"), s("  \"version\"", "accent2"), s(": "), s("\"0.6.0-beta.2\"", "success"), s(",")] },
          { segments: [s("   4 │ ", "muted"), s("  \"type\"", "accent2"), s(": "), s("\"module\"", "success")] },
          { segments: [s("   5 │ ", "muted"), s("}")] },
        ],
      },
    ],
  },

  bottom: {
    toolId: "bottom",
    tagline: "Monitor gráfico de CPU, memória, disco, rede e processos direto no PowerShell.",
    replaces: "Gerenciador de Tarefas (no terminal)",
    aliases: ["btm"],
    scenarios: [
      {
        id: "overview",
        label: "Dashboard ao vivo",
        command: "btm --basic",
        caption: "Acompanha uso de CPU, RAM e processos em uma TUI leve e responsiva.",
        lines: [
          { segments: [s("┌─ CPU ────────────────────────┐ ┌─ Memória ──────────────┐", "muted")] },
          { segments: [s("│ ", "muted"), s("AVG ", "accent2"), s("██████░░░░░░░░░░░░", "accent"), s("  28%", "bold"), s(" │ │ ", "muted"), s("RAM ", "accent2"), s("███████████░░", "success"), s(" 6.4/16G", "bold"), s("│", "muted")] },
          { segments: [s("│ ", "muted"), s("C0  ", "muted"), s("████████░░░░░░░░░░", "accent2"), s("  41%", "default"), s(" │ │ ", "muted"), s("SWP ", "muted"), s("██░░░░░░░░░░░", "warning"), s(" 0.8/8G ", "default"), s("│", "muted")] },
          { segments: [s("└──────────────────────────────┘ └────────────────────────┘", "muted")] },
          { segments: [s("┌─ Processos ─────────────────────────────────────────────┐", "muted")] },
          { segments: [s("│ ", "muted"), s("PID    Nome            CPU%   RAM%", "bold"), s("                        │", "muted")] },
          { segments: [s("│ ", "muted"), s("4120   pwsh.exe         1.4%   0.8%                       ", "success"), s("│", "muted")] },
          { segments: [s("│ ", "muted"), s("8824   vellum.exe       0.2%   0.5%                       ", "accent2"), s("│", "muted")] },
          { segments: [s("│ ", "muted"), s("1902   cargo.exe       24.1%   4.2%                       ", "warning"), s("│", "muted")] },
          { segments: [s("└─────────────────────────────────────────────────────────┘", "muted")] },
        ],
      },
    ],
  },

  delta: {
    toolId: "delta",
    tagline: "Pager elegante para git diff e git log com destaque palavra por palavra e lado a lado.",
    replaces: "git diff padrão",
    aliases: ["git diff / git log -p"],
    scenarios: [
      {
        id: "side",
        label: "Side-by-side",
        command: "git diff src/Layout.tsx",
        caption: "Integrado automaticamente ao .gitconfig com o mesmo tema escolhido no Vellum.",
        lines: [
          { segments: [s("Δ src/Layout.tsx", "bold")] },
          { segments: [s("───────────────────────────────────────────────────────────", "muted")] },
          { segments: [s("│ 84│ ", "muted"), s("<span className=\"badge\">", "default"), s("MVP", "danger"), s("</span>", "default")] },
          { segments: [s("│ 84│ ", "muted"), s("<span className=\"badge\">", "default"), s("BETA", "success"), s("</span>", "default")] },
          { segments: [s("│ 85│ ", "muted"), s("const title = \"", "default"), s("Vellum Hub", "default"), s("\";", "default")] },
          { segments: [s("│ 86│ ", "muted"), s("const shortcut = \"", "default"), s("Ctrl+K", "success"), s("\";", "default")] },
        ],
      },
    ],
  },

  eza: {
    toolId: "eza",
    tagline: "Listagem moderna de arquivos com ícones Nerd Font, status Git e visualização em árvore.",
    replaces: "ls / dir",
    aliases: ["ls", "ll", "la", "lt"],
    scenarios: [
      {
        id: "ll",
        label: "Detalhado (ll)",
        command: "ll",
        caption: "Mostra permissões, tamanho, data, ícones e status do Git em colunas limpas.",
        lines: [
          { segments: [s("d---- ", "muted"), s("  -  ", "muted"), s("src/", "accent2"), s("          [M]", "warning")] },
          { segments: [s("d---- ", "muted"), s("  -  ", "muted"), s("src-tauri/", "accent2"), s("    [--]", "muted")] },
          { segments: [s("-a--- ", "muted"), s("1.2k ", "success"), s("package.json", "default"), s("  [M]", "warning")] },
          { segments: [s("-a--- ", "muted"), s("4.8k ", "success"), s("README.md", "default"), s("     [--]", "muted")] },
          { segments: [s("-a--- ", "muted"), s("3.1k ", "success"), s("ROADMAP.md", "default"), s("    [N]", "success")] },
        ],
      },
      {
        id: "tree",
        label: "Árvore (lt)",
        command: "lt",
        caption: "Visualiza rapidamente a estrutura do projeto com profundidade limitada.",
        lines: [
          { segments: [s(".", "bold")] },
          { segments: [s("├── ", "muted"), s("src/", "accent2")] },
          { segments: [s("│   ├── ", "muted"), s("components/", "accent2")] },
          { segments: [s("│   │   ├── ", "muted"), s("Layout.tsx", "default")] },
          { segments: [s("│   │   └── ", "muted"), s("WelcomeModal.tsx", "success")] },
          { segments: [s("│   └── ", "muted"), s("pages/", "accent2")] },
          { segments: [s("└── ", "muted"), s("src-tauri/", "accent2")] },
        ],
      },
    ],
  },

  fd: {
    toolId: "fd",
    tagline: "Busca de arquivos ultrarrápida em Rust que já ignora .gitignore e pastas pesadas.",
    replaces: "find / Get-ChildItem -Recurse",
    aliases: ["fd <padrão>"],
    scenarios: [
      {
        id: "search",
        label: "Buscar por nome",
        command: "fd Modal src",
        caption: "Ignora node_modules e target automaticamente, devolvendo resultados em milissegundos.",
        lines: [
          { segments: [s("src/components/Modal.tsx", "accent2")] },
          { segments: [s("src/components/ThemeEditorModal.tsx", "accent2")] },
          { segments: [s("src/components/ToolDemoModal.tsx", "success")] },
          { segments: [s("src/components/WelcomeModal.tsx", "success")] },
        ],
      },
    ],
  },

  fzf: {
    toolId: "fzf",
    tagline: "Buscador fuzzy interativo para arquivos, histórico (Ctrl+R) e fluxos Git (Ctrl+G).",
    replaces: "Navegação manual / busca linear",
    aliases: ["Ctrl+R", "Ctrl+T", "Ctrl+G"],
    scenarios: [
      {
        id: "fuzzy",
        label: "Filtro fuzzy",
        command: "Ctrl+T  (ou fd | fzf)",
        caption: "Digite pedaços fora de ordem e pré-visualize o arquivo na hora.",
        lines: [
          { segments: [s("> ", "accent"), s("them", "bold"), s("▍", "accent")] },
          { segments: [s("  4/24", "muted")] },
          { segments: [s("▸ ", "accent"), s("src/pages/", "muted"), s("Them", "warning"), s("esPage.tsx", "bold")] },
          { segments: [s("  src/lib/", "muted"), s("them", "warning"), s("eUtils.ts", "default")] },
          { segments: [s("  src/components/", "muted"), s("Them", "warning"), s("eEditorModal.tsx", "default")] },
          { segments: [s("  src-tauri/src/services/", "muted"), s("them", "warning"), s("e_apply.rs", "default")] },
        ],
      },
    ],
  },

  jq: {
    toolId: "jq",
    tagline: "Filtra, formata e transforma respostas JSON direto no terminal.",
    replaces: "Inspeção manual de JSON",
    aliases: ["jq"],
    scenarios: [
      {
        id: "filter",
        label: "Filtrar campos",
        command: "cat package.json | jq '{name, version}'",
        caption: "Extrai exatamente os campos que você precisa com cor e indentação automática.",
        lines: [
          { segments: [s("{")] },
          { segments: [s("  \"name\"", "accent2"), s(": "), s("\"vellum\"", "success"), s(",")] },
          { segments: [s("  \"version\"", "accent2"), s(": "), s("\"0.6.0-beta.2\"", "success")] },
          { segments: [s("}")] },
        ],
      },
    ],
  },

  lazygit: {
    toolId: "lazygit",
    tagline: "Interface TUI completa para Git: stage por linha, commits, branches, stashes e rebase.",
    replaces: "Comandos Git repetitivos",
    aliases: ["lg → lazygit"],
    scenarios: [
      {
        id: "tui",
        label: "Interface TUI",
        command: "lg",
        caption: "Controle todo o repositório pelo teclado com diff instantâneo via delta.",
        lines: [
          { segments: [s("┌─[1] Status─────┐ ┌─Diff──────────────────────────────┐", "accent")] },
          { segments: [s("│ ", "muted"), s("main ", "success"), s("↑1 ↓0", "warning"), s("     │ │ ", "muted"), s("diff --git a/Layout.tsx", "bold"), s("         │", "muted")] },
          { segments: [s("├─[2] Files──────┤ │ ", "muted"), s("+ // Prism-inspired toolbar", "success"), s("     │", "muted")] },
          { segments: [s("│ ", "muted"), s("M Layout.tsx", "warning"), s("   │ │ ", "muted"), s("- // Legacy sidebar", "danger"), s("             │", "muted")] },
          { segments: [s("│ ", "muted"), s("A ToolDemo.tsx", "success"), s(" │ │                                   │", "muted")] },
          { segments: [s("└────────────────┘ └───────────────────────────────────┘", "muted")] },
          { segments: [s("space", "accent"), s(" stage  ", "muted"), s("c", "accent"), s(" commit  ", "muted"), s("p", "accent"), s(" pull  ", "muted"), s("P", "accent"), s(" push  ", "muted"), s("q", "accent"), s(" sair", "muted")] },
        ],
      },
    ],
  },

  ripgrep: {
    toolId: "ripgrep",
    tagline: "Busca recursiva de texto e regex dentro de arquivos — absurdamente rápida.",
    replaces: "grep / Select-String",
    aliases: ["rg"],
    scenarios: [
      {
        id: "rg",
        label: "Buscar código",
        command: "rg \"atomic_write_utf8\" src-tauri/src",
        caption: "Destaca arquivo, número da linha e trecho exato respeitando o .gitignore.",
        lines: [
          { segments: [s("src-tauri/src/services/fs_util.rs", "accent")] },
          { segments: [s("14:", "success"), s("pub fn "), s("atomic_write_utf8", "danger"), s("(path: &Path, content: &str)")] },
          { segments: [] },
          { segments: [s("src-tauri/src/services/config_store.rs", "accent")] },
          { segments: [s("89:", "success"), s("    "), s("atomic_write_utf8", "danger"), s("(&path, &toml_str)?;")] },
          { segments: [s("src-tauri/src/providers/github.rs", "accent")] },
          { segments: [s("118:", "success"), s("    "), s("atomic_write_utf8", "danger"), s("(&manifest_path, &json)?;")] },
        ],
      },
    ],
  },

  tealdeer: {
    toolId: "tealdeer",
    tagline: "Versão resumida e prática do manual (tldr) com exemplos reais de comandos.",
    replaces: "man / --help gigantes",
    aliases: ["tldr <comando>"],
    scenarios: [
      {
        id: "tldr",
        label: "Exemplos rápidos",
        command: "tldr tar",
        caption: "Mostra os 4 casos mais usados em vez de páginas enormes de flags.",
        lines: [
          { segments: [s("  tar", "bold")] },
          { segments: [s("  Utilitário de arquivamento.", "muted")] },
          { segments: [] },
          { segments: [s("  - Criar um arquivo .tar.gz:", "success")] },
          { segments: [s("      tar czf ", "accent2"), s("arquivo.tar.gz pasta/", "default")] },
          { segments: [s("  - Extrair um arquivo .tar.gz:", "success")] },
          { segments: [s("      tar xzf ", "accent2"), s("arquivo.tar.gz", "default")] },
        ],
      },
    ],
  },

  yazi: {
    toolId: "yazi",
    tagline: "Gerenciador de arquivos TUI em Rust com 3 painéis; o wrapper `y` muda sua pasta ao sair.",
    replaces: "Explorer para tarefas rápidas",
    aliases: ["y (wrapper cd)", "yazi"],
    scenarios: [
      {
        id: "panes",
        label: "3 painéis (y)",
        command: "y",
        caption: "Navegue com setas/Vim; ao apertar q, o PowerShell já fica na pasta escolhida.",
        lines: [
          { segments: [s("Vellum/", "accent2"), s("          │ ", "muted"), s("src/", "bold"), s("             │ ", "muted"), s("Layout.tsx", "accent")] },
          { segments: [s("  docs/", "muted"), s("          │ ", "muted"), s("▸ components/", "accent"), s("    │ ", "muted"), s("export const Layout", "default")] },
          { segments: [s("▸ src/", "accent"), s("           │ ", "muted"), s("  lib/", "default"), s("           │ ", "muted"), s("  = ({ activeRoute })", "muted")] },
          { segments: [s("  src-tauri/", "muted"), s("     │ ", "muted"), s("  pages/", "default"), s("         │ ", "muted"), s("  => { ... }", "muted")] },
          { segments: [s("───────────────────────────────────────────────────────────", "muted")] },
          { segments: [s("NOR", "success"), s("  C:\\Projetos\\Vellum\\src\\components   ", "muted"), s("q", "accent"), s(" sair e cd", "muted")] },
        ],
      },
    ],
  },

  zoxide: {
    toolId: "zoxide",
    tagline: "Substituto inteligente do cd que aprende suas pastas mais usadas.",
    replaces: "cd ../../../../pasta",
    aliases: ["z <trecho>", "zi (interativo)"],
    scenarios: [
      {
        id: "jump",
        label: "Pulo inteligente",
        command: "z vell",
        caption: "Salta direto para o projeto mais frequente sem digitar o caminho completo.",
        lines: [
          { segments: [s("C:\\Users\\Admin> ", "muted"), s("z vell", "accent2")] },
          { segments: [s("C:\\Users\\Admin\\Documents\\Projetos\\Vellum> ", "success"), s("▌", "accent")] },
          { segments: [] },
          { segments: [s("# Dica: use ", "muted"), s("zi", "accent"), s(" para escolher com fzf entre pastas recentes.", "muted")] },
        ],
      },
    ],
  },
};

export function getToolDemo(toolId: string): ToolDemoSpec | null {
  return TOOL_DEMOS[toolId] ?? null;
}
