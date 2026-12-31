use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::theme::ThemePreset;

/// Current configuration schema version written by this build of Vellum.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Default package provider ID.
pub const DEFAULT_PROVIDER: &str = "scoop";

/// Default theme ID matching the user's current Catppuccin Mocha setup.
pub const DEFAULT_THEME_ID: &str = "catppuccin-mocha";

/// Default managed CLI tool IDs installed via Scoop.
pub const DEFAULT_MANAGED_TOOLS: &[&str] = &[
    "bat", "bottom", "delta", "eza", "fd", "fzf", "jq", "lazygit", "ripgrep", "tealdeer", "yazi",
    "zoxide",
];

/// Default external tools ignored from package management (read-only).
pub const DEFAULT_IGNORED_EXTERNAL: &[&str] = &["oh-my-posh", "git", "gh", "puro", "punkbuster"];

fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

fn default_active_provider() -> String {
    DEFAULT_PROVIDER.to_string()
}

fn default_true() -> bool {
    true
}

fn default_active_theme_id() -> String {
    DEFAULT_THEME_ID.to_string()
}

fn resolve_home_dir() -> PathBuf {
    dirs::home_dir()
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_documents_dir(home: &std::path::Path) -> PathBuf {
    dirs::document_dir().unwrap_or_else(|| home.join("Documents"))
}

fn path_to_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// Top-level persisted configuration stored in `~/.config/vellum/vellum.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct VellumConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_active_provider")]
    pub active_provider: String,
    pub meta: MetaConfig,
    pub tools: ToolSelection,
    pub profile: ProfileConfig,
    pub theme: ThemeConfig,
    pub cheatsheet: Vec<CheatsheetItem>,
}

impl Default for VellumConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            active_provider: DEFAULT_PROVIDER.to_string(),
            meta: MetaConfig::default(),
            tools: ToolSelection::default(),
            profile: ProfileConfig::default(),
            theme: ThemeConfig::default(),
            cheatsheet: default_cheatsheet(),
        }
    }
}

/// Filesystem paths and metadata describing the user's PowerShell environment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MetaConfig {
    pub profile_path: String,
    pub generated_script_path: String,
    pub cache_dir: String,
    pub omp_config_path: String,
}

impl Default for MetaConfig {
    fn default() -> Self {
        let home = resolve_home_dir();
        let documents = resolve_documents_dir(&home);
        Self {
            profile_path: path_to_string(
                documents
                    .join("PowerShell")
                    .join("Microsoft.PowerShell_profile.ps1"),
            ),
            generated_script_path: path_to_string(
                home.join(".config")
                    .join("vellum")
                    .join("vellum-generated.ps1"),
            ),
            cache_dir: path_to_string(documents.join("PowerShell").join("cache")),
            omp_config_path: path_to_string(home.join("catppuccin_mocha.omp.json")),
        }
    }
}

/// Managed CLI selection and ignored external (read-only) tools.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ToolSelection {
    pub managed: Vec<String>,
    pub ignored_external: Vec<String>,
}

impl Default for ToolSelection {
    fn default() -> Self {
        Self {
            managed: DEFAULT_MANAGED_TOOLS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            ignored_external: DEFAULT_IGNORED_EXTERNAL
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        }
    }
}

/// Feature toggles controlling the generated PowerShell profile script.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileConfig {
    #[serde(default = "default_true")]
    pub enable_oh_my_posh: bool,
    #[serde(default = "default_true")]
    pub enable_cached_init: bool,
    #[serde(default = "default_true")]
    pub enable_bat_theme: bool,
    #[serde(default = "default_true")]
    pub enable_fzf_theme: bool,
    #[serde(default = "default_true")]
    pub enable_fzf_previews: bool,
    #[serde(default = "default_true")]
    pub enable_terminal_icons_lazy: bool,
    #[serde(default = "default_true")]
    pub enable_completion_predictor: bool,
    #[serde(default = "default_true")]
    pub enable_psreadline_options: bool,
    #[serde(default = "default_true")]
    pub enable_psfzf_lazy: bool,
    #[serde(default = "default_true")]
    pub enable_winget_completer: bool,
    #[serde(default = "default_true")]
    pub enable_zoxide: bool,
    #[serde(default = "default_true")]
    pub enable_gh_completion: bool,
    pub aliases: ProfileAliases,
    pub functions: ProfileFunctions,
}

impl Default for ProfileConfig {
    fn default() -> Self {
        Self {
            enable_oh_my_posh: true,
            enable_cached_init: true,
            enable_bat_theme: true,
            enable_fzf_theme: true,
            enable_fzf_previews: true,
            enable_terminal_icons_lazy: true,
            enable_completion_predictor: true,
            enable_psreadline_options: true,
            enable_psfzf_lazy: true,
            enable_winget_completer: true,
            enable_zoxide: true,
            enable_gh_completion: true,
            aliases: ProfileAliases::default(),
            functions: ProfileFunctions::default(),
        }
    }
}

/// Alias flags generated in the PowerShell profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileAliases {
    #[serde(default = "default_true")]
    pub ls_eza: bool,
    #[serde(default = "default_true")]
    pub ll: bool,
    #[serde(default = "default_true")]
    pub la: bool,
    #[serde(default = "default_true")]
    pub lt: bool,
    #[serde(default = "default_true")]
    pub cat_bat: bool,
    #[serde(default = "default_true")]
    pub lg_lazygit: bool,
    #[serde(default = "default_true")]
    pub cheats_ajuda: bool,
}

impl Default for ProfileAliases {
    fn default() -> Self {
        Self {
            ls_eza: true,
            ll: true,
            la: true,
            lt: true,
            cat_bat: true,
            lg_lazygit: true,
            cheats_ajuda: true,
        }
    }
}

/// Helper function flags generated in the PowerShell profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileFunctions {
    #[serde(default = "default_true")]
    pub y: bool,
    #[serde(default = "default_true")]
    pub mkcd: bool,
    #[serde(default = "default_true")]
    pub which: bool,
    #[serde(default = "default_true")]
    pub ports: bool,
    #[serde(default = "default_true")]
    pub reload: bool,
    #[serde(default = "default_true")]
    pub ajuda: bool,
    #[serde(default = "default_true")]
    pub update_profile_cache: bool,
}

impl Default for ProfileFunctions {
    fn default() -> Self {
        Self {
            y: true,
            mkcd: true,
            which: true,
            ports: true,
            reload: true,
            ajuda: true,
            update_profile_cache: true,
        }
    }
}

/// Active theme selection and per-tool synchronization flags.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ThemeConfig {
    #[serde(default = "default_active_theme_id")]
    pub active_theme_id: String,
    #[serde(default = "default_true")]
    pub sync_bat: bool,
    #[serde(default = "default_true")]
    pub sync_delta: bool,
    #[serde(default = "default_true")]
    pub sync_fzf: bool,
    #[serde(default = "default_true")]
    pub sync_omp: bool,
    #[serde(default = "default_true")]
    pub sync_psreadline: bool,
    #[serde(default = "default_true")]
    pub sync_windows_terminal: bool,
    #[serde(default)]
    pub custom_themes: Vec<ThemePreset>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            active_theme_id: DEFAULT_THEME_ID.to_string(),
            sync_bat: true,
            sync_delta: true,
            sync_fzf: true,
            sync_omp: true,
            sync_psreadline: true,
            sync_windows_terminal: true,
            custom_themes: Vec::new(),
        }
    }
}

/// Single entry displayed by the `ajuda` (alias: `cheats`) PowerShell function.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheatsheetItem {
    pub category: String,
    pub command: String,
    pub description: String,
}

impl CheatsheetItem {
    pub fn new(category: &str, command: &str, description: &str) -> Self {
        Self {
            category: category.to_string(),
            command: command.to_string(),
            description: description.to_string(),
        }
    }
}

/// Default 22 cheatsheet entries mapped to the generated `ajuda` function in
/// `%USERPROFILE%\Documents\PowerShell\Microsoft.PowerShell_profile.ps1`.
pub fn default_cheatsheet() -> Vec<CheatsheetItem> {
    vec![
        CheatsheetItem::new(
            "Navegação",
            "z / zi <termo>",
            "Pular para pasta frequente (zi = interativo via fzf)",
        ),
        CheatsheetItem::new(
            "Navegação",
            "y",
            "Abrir Yazi (gerenciador de arquivos) e ir para a pasta ao sair",
        ),
        CheatsheetItem::new(
            "Navegação",
            "Alt+c",
            "Escolher subpasta com fzf + preview e fazer cd",
        ),
        CheatsheetItem::new("Navegação", "mkcd <pasta>", "Criar pasta e entrar nela"),
        CheatsheetItem::new(
            "Arquivos",
            "ls / ll / la / lt",
            "eza: lista, detalhado+git, ocultos, árvore",
        ),
        CheatsheetItem::new(
            "Arquivos",
            "cat <arquivo>",
            "bat: visualizar arquivo com cores e linhas",
        ),
        CheatsheetItem::new(
            "Arquivos",
            "fd <padrao>",
            "Encontrar arquivos rápido (ignora .gitignore)",
        ),
        CheatsheetItem::new(
            "Arquivos",
            "rg <texto>",
            "Buscar texto dentro de arquivos (ripgrep)",
        ),
        CheatsheetItem::new("Arquivos", "jq", "Filtrar e formatar JSON no terminal"),
        CheatsheetItem::new(
            "Atalhos",
            "Ctrl+t / Ctrl+r",
            "Buscar arquivos (Ctrl+t) ou histórico (Ctrl+r) com fzf",
        ),
        CheatsheetItem::new(
            "Atalhos",
            "Alt+a / Tab",
            "Argumentos do histórico (Alt+a) / menu de Tab",
        ),
        CheatsheetItem::new(
            "Atalhos",
            "Seta Cima/Baixo",
            "Filtrar histórico pelo que já foi digitado",
        ),
        CheatsheetItem::new(
            "Git",
            "lg",
            "Abrir Lazygit (TUI de Git integrada com delta)",
        ),
        CheatsheetItem::new(
            "Git",
            "git diff / log -p",
            "Diff colorido lado a lado via delta",
        ),
        CheatsheetItem::new(
            "Git",
            "Ctrl+g, Ctrl+b/f/h/s",
            "PSFzf Git: branches, arquivos, hashes, stashes (após 1º fzf)",
        ),
        CheatsheetItem::new("Git", "gh", "GitHub CLI (com autocompletar de Tab)"),
        CheatsheetItem::new(
            "Sistema",
            "btm",
            "Monitor de CPU, RAM, disco e processos (bottom)",
        ),
        CheatsheetItem::new("Sistema", "ports", "Listar portas TCP abertas e processos"),
        CheatsheetItem::new(
            "Sistema",
            "which <cmd>",
            "Mostrar onde um comando está instalado",
        ),
        CheatsheetItem::new(
            "Ajuda",
            "tldr <cmd>",
            "Exemplos rápidos de uso de comandos padrão (tealdeer)",
        ),
        CheatsheetItem::new(
            "Ajuda",
            "ajuda [filtro]",
            "Mostrar ou filtrar esta colinha (alias: cheats)",
        ),
        CheatsheetItem::new(
            "Ajuda",
            "reload / Update-ProfileCache",
            "Recarregar perfil / limpar cache do perfil",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_expected_counts_and_flags() {
        let cfg = VellumConfig::default();
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(cfg.active_provider, "scoop");
        assert_eq!(cfg.tools.managed.len(), 12);
        assert_eq!(cfg.tools.ignored_external.len(), 5);
        assert_eq!(cfg.cheatsheet.len(), 22);
        assert_eq!(cfg.theme.active_theme_id, "catppuccin-mocha");

        let expected_cache = resolve_documents_dir(&resolve_home_dir())
            .join("PowerShell")
            .join("cache");
        assert!(std::path::Path::new(&cfg.meta.profile_path)
            .ends_with("Microsoft.PowerShell_profile.ps1"));
        assert!(std::path::Path::new(&cfg.meta.generated_script_path)
            .ends_with("vellum-generated.ps1"));
        assert_eq!(std::path::Path::new(&cfg.meta.cache_dir), expected_cache.as_path());
        assert!(std::path::Path::new(&cfg.meta.omp_config_path)
            .ends_with("catppuccin_mocha.omp.json"));

        assert!(cfg.profile.enable_oh_my_posh);
        assert!(cfg.profile.enable_cached_init);
        assert!(cfg.profile.enable_bat_theme);
        assert!(cfg.profile.enable_fzf_theme);
        assert!(cfg.profile.enable_fzf_previews);
        assert!(cfg.profile.enable_terminal_icons_lazy);
        assert!(cfg.profile.enable_completion_predictor);
        assert!(cfg.profile.enable_psreadline_options);
        assert!(cfg.profile.enable_psfzf_lazy);
        assert!(cfg.profile.enable_winget_completer);
        assert!(cfg.profile.enable_zoxide);
        assert!(cfg.profile.enable_gh_completion);

        assert!(cfg.profile.aliases.ls_eza);
        assert!(cfg.profile.aliases.ll);
        assert!(cfg.profile.aliases.la);
        assert!(cfg.profile.aliases.lt);
        assert!(cfg.profile.aliases.cat_bat);
        assert!(cfg.profile.aliases.lg_lazygit);
        assert!(cfg.profile.aliases.cheats_ajuda);

        assert!(cfg.profile.functions.y);
        assert!(cfg.profile.functions.mkcd);
        assert!(cfg.profile.functions.which);
        assert!(cfg.profile.functions.ports);
        assert!(cfg.profile.functions.reload);
        assert!(cfg.profile.functions.ajuda);
        assert!(cfg.profile.functions.update_profile_cache);
    }

    #[test]
    fn default_config_roundtrips_toml_and_json() {
        let cfg = VellumConfig::default();
        let toml_str = toml::to_string_pretty(&cfg).expect("serialize toml");
        let parsed_toml: VellumConfig = toml::from_str(&toml_str).expect("deserialize toml");
        assert_eq!(cfg, parsed_toml);

        let json_str = serde_json::to_string_pretty(&cfg).expect("serialize json");
        let parsed_json: VellumConfig = serde_json::from_str(&json_str).expect("deserialize json");
        assert_eq!(cfg, parsed_json);
    }
}
