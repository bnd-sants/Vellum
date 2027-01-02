use serde::{Deserialize, Serialize};

/// Specification of a CLI tool managed by Vellum.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolSpec {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub binary_name: String,
    pub scoop_bucket: String,
    pub github_repo: String,
    pub managed_by_default: bool,
    #[serde(default)]
    pub ai_recommended: bool,
    pub homepage: String,
}

/// Read-only metadata for external tools intentionally excluded from Vellum management.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExternalToolInfo {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub managed_by: String,
    pub reason: String,
    pub read_only: bool,
}

/// Returns the catalog of CLI tools managed by Vellum:
/// 12 essential tools (`managed_by_default: true`) plus optional AI/Dev extras
/// (`managed_by_default: false`) compatible with both Scoop and GitHub Releases.
pub fn default_catalog() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            id: "bat".to_string(),
            display_name: "bat".to_string(),
            description: "Substituto do cat com syntax highlighting, numeração e integração Git.".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "bat".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "sharkdp/bat".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://github.com/sharkdp/bat".to_string(),
        },
        ToolSpec {
            id: "bottom".to_string(),
            display_name: "bottom".to_string(),
            description: "Monitor gráfico de CPU, RAM, disco, rede e processos no terminal.".to_string(),
            category: "Sistema".to_string(),
            binary_name: "btm".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "ClementTsang/bottom".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://clementtsang.github.io/bottom/".to_string(),
        },
        ToolSpec {
            id: "delta".to_string(),
            display_name: "delta".to_string(),
            description: "Pager com syntax highlighting lado a lado para git diff e git log.".to_string(),
            category: "Git".to_string(),
            binary_name: "delta".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "dandavison/delta".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://dandavison.github.io/delta/".to_string(),
        },
        ToolSpec {
            id: "eza".to_string(),
            display_name: "eza".to_string(),
            description: "Substituto moderno do ls com ícones, árvore e status Git.".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "eza".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "eza-community/eza".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://eza.rocks".to_string(),
        },
        ToolSpec {
            id: "fd".to_string(),
            display_name: "fd".to_string(),
            description: "Alternativa rápida e amigável ao find que respeita o .gitignore.".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "fd".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "sharkdp/fd".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://github.com/sharkdp/fd".to_string(),
        },
        ToolSpec {
            id: "fzf".to_string(),
            display_name: "fzf".to_string(),
            description: "Buscador fuzzy interativo para arquivos, pastas, histórico e Git.".to_string(),
            category: "Atalhos".to_string(),
            binary_name: "fzf".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "junegunn/fzf".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://junegunn.github.io/fzf/".to_string(),
        },
        ToolSpec {
            id: "jq".to_string(),
            display_name: "jq".to_string(),
            description: "Processador leve e flexível de JSON na linha de comando.".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "jq".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "jqlang/jq".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://jqlang.github.io/jq/".to_string(),
        },
        ToolSpec {
            id: "lazygit".to_string(),
            display_name: "lazygit".to_string(),
            description: "Interface TUI simples e poderosa para comandos Git.".to_string(),
            category: "Git".to_string(),
            binary_name: "lazygit".to_string(),
            scoop_bucket: "extras".to_string(),
            github_repo: "jesseduffield/lazygit".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://github.com/jesseduffield/lazygit".to_string(),
        },
        ToolSpec {
            id: "ripgrep".to_string(),
            display_name: "ripgrep".to_string(),
            description: "Busca recursiva ultrarrápida de texto e regex dentro de arquivos.".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "rg".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "BurntSushi/ripgrep".to_string(),
            managed_by_default: true,
            ai_recommended: true,
            homepage: "https://github.com/BurntSushi/ripgrep".to_string(),
        },
        ToolSpec {
            id: "tealdeer".to_string(),
            display_name: "tealdeer".to_string(),
            description: "Cliente tldr em Rust com exemplos práticos e rápidos de comandos.".to_string(),
            category: "Ajuda".to_string(),
            binary_name: "tldr".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "tealdeer-rs/tealdeer".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://tealdeer-rs.github.io/tealdeer/".to_string(),
        },
        ToolSpec {
            id: "yazi".to_string(),
            display_name: "yazi".to_string(),
            description: "Gerenciador de arquivos TUI rápido com I/O assíncrono em Rust.".to_string(),
            category: "Navegação".to_string(),
            binary_name: "yazi".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "sxyazi/yazi".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://yazi-rs.github.io".to_string(),
        },
        ToolSpec {
            id: "zoxide".to_string(),
            display_name: "zoxide".to_string(),
            description: "Navegação inteligente de diretórios (cd com memória de frequência).".to_string(),
            category: "Navegação".to_string(),
            binary_name: "zoxide".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "ajeetdsouza/zoxide".to_string(),
            managed_by_default: true,
            ai_recommended: false,
            homepage: "https://github.com/ajeetdsouza/zoxide".to_string(),
        },
        // --- Extras opcionais do Kit AI-Ready ---
        ToolSpec {
            id: "yq".to_string(),
            display_name: "yq".to_string(),
            description: "Processador portátil de YAML, TOML e XML (irmão do jq para configs e CI).".to_string(),
            category: "Arquivos".to_string(),
            binary_name: "yq".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "mikefarah/yq".to_string(),
            managed_by_default: false,
            ai_recommended: true,
            homepage: "https://mikefarah.gitbook.io/yq/".to_string(),
        },
        ToolSpec {
            id: "ast-grep".to_string(),
            display_name: "ast-grep".to_string(),
            description: "Busca e refatoração estrutural de código por AST (árvore sintática) para devs e IAs.".to_string(),
            category: "Dev".to_string(),
            binary_name: "ast-grep".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "ast-grep/ast-grep".to_string(),
            managed_by_default: false,
            ai_recommended: true,
            homepage: "https://ast-grep.github.io".to_string(),
        },
        ToolSpec {
            id: "tokei".to_string(),
            display_name: "tokei".to_string(),
            description: "Estatísticas ultrarrápidas de código por linguagem respeitando o .gitignore.".to_string(),
            category: "Dev".to_string(),
            binary_name: "tokei".to_string(),
            scoop_bucket: "main".to_string(),
            github_repo: "XAMPPRocky/tokei".to_string(),
            managed_by_default: false,
            ai_recommended: true,
            homepage: "https://github.com/XAMPPRocky/tokei".to_string(),
        },
    ]
}

/// Returns read-only info about external tools intentionally ignored by Vellum's package manager.
pub fn external_tools_info() -> Vec<ExternalToolInfo> {
    vec![
        ExternalToolInfo {
            id: "oh-my-posh".to_string(),
            display_name: "Oh My Posh".to_string(),
            description: "Motor de prompt personalizável para PowerShell.".to_string(),
            managed_by: "WinGet / WindowsApps".to_string(),
            reason: "Instalado fora do Scoop; Vellum apenas gerencia a paleta e o cache do tema."
                .to_string(),
            read_only: true,
        },
        ExternalToolInfo {
            id: "git".to_string(),
            display_name: "Git".to_string(),
            description: "Sistema de controle de versão distribuído.".to_string(),
            managed_by: "Git for Windows (Program Files)".to_string(),
            reason: "Instalado globalmente fora do Scoop; não gerenciado para evitar conflitos."
                .to_string(),
            read_only: true,
        },
        ExternalToolInfo {
            id: "gh".to_string(),
            display_name: "GitHub CLI".to_string(),
            description: "CLI oficial do GitHub para PRs, issues e autenticação.".to_string(),
            managed_by: "Instalador oficial (Program Files)".to_string(),
            reason: "Instalado fora do Scoop; Vellum apenas carrega o completion em cache."
                .to_string(),
            read_only: true,
        },
        ExternalToolInfo {
            id: "puro".to_string(),
            display_name: "Puro".to_string(),
            description: "Gerenciador de versões e ambientes Flutter.".to_string(),
            managed_by: "WinGet".to_string(),
            reason: "Ferramenta externa de SDK fora do escopo do shell hub.".to_string(),
            read_only: true,
        },
        ExternalToolInfo {
            id: "punkbuster".to_string(),
            display_name: "PunkBuster".to_string(),
            description: "Serviço/utilitário anti-cheat de jogos.".to_string(),
            managed_by: "Sistema / Instalador de jogo".to_string(),
            reason: "Componente externo do sistema; ignorado explicitamente pelo Vellum."
                .to_string(),
            read_only: true,
        },
    ]
}

/// Finds a managed tool specification by its ID.
pub fn find_tool(id: &str) -> Option<ToolSpec> {
    default_catalog().into_iter().find(|t| t.id == id)
}

/// Checks whether a tool ID belongs to the built-in read-only external tools list.
pub fn is_external_ignored(id: &str) -> bool {
    external_tools_info().iter().any(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_contains_twelve_defaults_and_ai_extras() {
        let catalog = default_catalog();
        assert_eq!(catalog.len(), 15);

        let default_count = catalog.iter().filter(|t| t.managed_by_default).count();
        assert_eq!(default_count, 12);

        let ai_count = catalog.iter().filter(|t| t.ai_recommended).count();
        assert_eq!(ai_count, 9);

        let unique_ids: HashSet<&str> = catalog.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(unique_ids.len(), catalog.len());

        let lazygit = catalog
            .iter()
            .find(|t| t.id == "lazygit")
            .expect("lazygit present");
        assert_eq!(lazygit.scoop_bucket, "extras");

        for tool in &catalog {
            assert!(tool.github_repo.contains('/'), "invalid repo for {}", tool.id);
            assert!(!tool.binary_name.is_empty());
        }
    }

    #[test]
    fn external_tools_are_all_read_only() {
        let external = external_tools_info();
        assert_eq!(external.len(), 5);
        assert!(external.iter().all(|t| t.read_only));
        assert!(is_external_ignored("oh-my-posh"));
        assert!(is_external_ignored("punkbuster"));
        assert!(!is_external_ignored("bat"));
    }
}
