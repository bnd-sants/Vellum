<div align="center">

<img src="src-tauri/icons/128x128.png" alt="Vellum Logo" width="88" height="88" />

# Vellum

**Hub desktop moderno para instalar, atualizar e configurar seu ambiente PowerShell no Windows — sem editar arquivos na mão e sem poluir o Painel de Controle.**

![Status](https://img.shields.io/badge/status-beta%20(v0.9.5--beta.6)-89b4fa?style=flat-square&labelColor=1e1e2e)
![Platform](https://img.shields.io/badge/plataforma-Windows%2010%2F11-89b4fa?style=flat-square&labelColor=1e1e2e)
![Stack](https://img.shields.io/badge/stack-Rust%20%7C%20Tauri%202%20%7C%20React-cba6f7?style=flat-square&labelColor=1e1e2e)
![License](https://img.shields.io/badge/licen%C3%A7a-MIT-a6e3a1?style=flat-square&labelColor=1e1e2e)
![CI](https://github.com/bnd-sants/Vellum/actions/workflows/ci.yml/badge.svg)

[Visão Geral](#-visão-geral) • [Funcionalidades](#-telas-e-possibilidades) • [Arquitetura](#-arquitetura-modular) • [Como Rodar](#-como-executar-e-compilar) • [Roadmap](#-limitações-conhecidas-e-roadmap) • [Contribuir](#-como-contribuir)

</div>

---

> [!WARNING]
> **Projeto em desenvolvimento ativo (Beta `v0.9.5-beta.6`)**
>
> O Vellum já funciona diariamente no Windows com suíte automatizada (**84 testes Rust** + `clippy -D warnings` limpo + build TypeScript/Vite), mas ainda está em fase Beta rumo ao `v1.0.0`:
> - **Faça backup** das suas configurações antes de testar em máquinas de produção (o Vellum também cria backup automático com rotação e migra `vellum.toml` `v1 → v2` com segurança).
> - **Dois motores de pacotes ativos:** `ScoopProvider` e o motor próprio **`GitHubReleaseProvider`** (download paralelo com verificação SHA-256 em `~/.config/vellum/managed/bin`, sem depender do Scoop).
> - **Motor AST, Dev Runner & Servidor MCP nativo (`vellum-cli.exe`):** 11 ferramentas via `stdio` (`smart_map` com Personalized PageRank, `read_compressed`, `read_symbol`, `read_outline`, `find_references`, **`project_check`** com ambiente MSVC/Cargo automático e saída filtrada, modo lote/batch e configuração 1-clique para Antigravity).
> - **Bugs e ajustes finais rumo ao RC** ainda podem ocorrer. Use as [Issues](https://github.com/bnd-sants/Vellum/issues) para relatar problemas ou sugerir melhorias!

---

## ✨ Visão Geral

Montar um PowerShell produtivo no Windows geralmente envolve instalar dezenas de CLIs, editar `Microsoft.PowerShell_profile.ps1` manualmente, sincronizar cores entre Oh My Posh, `bat`, `fzf` e `delta`, e torcer para o terminal não demorar 3 segundos para abrir.

O **Vellum** resolve isso sendo um **Hub visual permanente**:
- **Abre sob demanda e fecha** — não fica em segundo plano consumindo RAM.
- **Zero poluição no Painel de Controle** — gerencia CLIs via **Scoop** (v1) em vez de empilhar instaladores soltos no *"Desinstalar ou alterar um programa"*.
- **Isolamento total do perfil** — ao clicar em **Aplicar**, gera um arquivo separado (`~/.config/vellum/vellum-generated.ps1`), cria backup automático com timestamp do seu perfil e garante **1 única linha** no `Microsoft.PowerShell_profile.ps1`:
  ```powershell
  if (Test-Path 'C:\Users\<voce>\.config\vellum\vellum-generated.ps1') { . 'C:\Users\<voce>\.config\vellum\vellum-generated.ps1' } # vellum:managed-loader
  ```
- **Abertura rápida** — invalida e limpa o cache (`oh-my-posh`, `zoxide`, `gh`) automaticamente ao aplicar mudanças.

### Números reais medidos (MVP v0.1.0)
| Métrica | Valor verificado |
| --- | --- |
| **Executável release (`vellum.exe`)** | `12,34 MB` (standalone, WebView2 nativo) |
| **Carregamento frio do perfil gerado** | `1020 ms` (criando scripts de cache) |
| **Carregamento com cache ativo** | **`93 ms`** |
| **Testes unitários Rust (`cargo test`)** | `41/41` passando (`0 warnings`) |
| **Erros de sintaxe AST (`pwsh`)** | `0` |

---

## 🖥️ Telas e Possibilidades

| Tela | O que você faz |
| --- | --- |
| **1. Ferramentas** | Cards das 12 CLIs do catálogo (`bat`, `bottom`, `delta`, `eza`, `fd`, `fzf`, `jq`, `lazygit`, `ripgrep`, `tealdeer`, `yazi`, `zoxide`), inspeção rápida via `scoop export` (JSON) + manifests locais, instalar/atualizar/remover, **Verificar atualizações** e **Atualizar tudo**, além de seção *Somente leitura* para ferramentas externas (`oh-my-posh`, `git`, `gh`, `puro`, `punkbuster`). |
| **2. Perfil PowerShell** | Toggles visuais para cache rápido (`Invoke-CachedInit` / `Update-ProfileCache`), Oh My Posh, `eza` (`ls/ll/la/lt`), `Terminal-Icons` (lazy-load), `PSReadLine`, `CompletionPredictor`, `PSFzf` (lazy-load com `fd`), completions (`winget`, `gh`), `zoxide`, aliases (`cat`→`bat`, `lg`→`lazygit`), utilitários (`y`, `mkcd`, `which`, `ports`, `reload`), importador read-only do perfil legado e **pré-visualização em tempo real** do script gerado. |
| **3. Temas Unificados** | Preview visual ao vivo de terminal e aplicação unificada em **Oh My Posh**, **`bat`**, **`fzf`**, **`delta`** (`git config --global delta.syntax-theme`) e **`PSReadLine`**. Preserva seus `blocks`/`segments` customizados do Oh My Posh e referências `p:*`. |
| **4. Atalhos & Colinha** | Tabela pesquisável, filtrável e editável que gera automaticamente a função `ajuda` (alias `cheats`) no PowerShell — chega de esquecer aquele atalho de `fzf` ou `zoxide`. |
| **5. Backup / Exportar** | Exporta e importa **1 único arquivo `.toml` ou `.json`** com ferramentas, preferências, tema e colinha para replicar o ambiente inteiro em outro PC. Também exporta manifesto Scoop e lista/restaura backups anteriores do perfil com verificação de segurança. |

### Temas embutidos (100% verificados em `bat` e `delta`)
- **Escuros:** `Catppuccin Mocha` *(padrão)*, `Catppuccin Macchiato`, `Catppuccin Frappe`, `Dracula`, `Nord`, `Gruvbox Dark` (`gruvbox-dark`)
- **Claros:** `Catppuccin Latte`, `Gruvbox Light` (`gruvbox-light`)

> 💡 A própria interface do Vellum atualiza suas variáveis CSS (`:root`) dinamicamente com a paleta do tema selecionado!

---

## 🏗️ Arquitetura Modular

O backend Rust desacopla o gerenciador de pacotes do restante da aplicação por meio da trait assíncrona **`ToolProvider`**, permitindo plugar novos motores (como download direto via GitHub Releases ou WinGet) sem reescrever a UI nem o gerador do perfil PowerShell.

```mermaid
flowchart LR
    UI["Frontend React + TS + Vite\n(5 telas + preview ao vivo)"] -->|invoke() IPC - 24 comandos| CMD["Tauri 2 Commands\n(tools, profile, themes, backup)"]
    CMD --> SVC["Services\nconfig_store | profile_gen\nprofile_import | theme_apply"]
    CMD --> REG["ProviderRegistry\nArc&lt;dyn ToolProvider&gt;"]
    REG --> SCOOP["ScoopProvider (v1)\nscoop export JSON + manifests locais"]
    REG -.->|v2 pluggable| GH["GitHubReleaseProvider (stub)\nRange paralelo + SHA-256"]
    SVC --> DISK["~/.config/vellum/\nvellum.toml | vellum-generated.ps1\nbackups/ | themes/"]
    SVC --> PS["Microsoft.PowerShell_profile.ps1\n(1 linha gerenciada + backup)"]
    SVC --> GIT[".gitconfig [delta]\nsyntax-theme + omp.json palette"]
```

### Estrutura de Pastas
```text
Vellum/
├── src/                          # React 18 + TypeScript + Tailwind CSS
│   ├── lib/                      # Tipos espelho Rust, wrappers Tauri IPC, utils de tema
│   ├── components/               # Layout, TerminalPreview, Toggle, Toast
│   └── pages/                    # Tools, Profile, Themes, Cheatsheet, Backup
├── src-tauri/                    # Backend Rust + Tauri 2
│   └── src/
│       ├── error.rs              # AppError serializável (thiserror)
│       ├── model/                # VellumConfig, catálogo de CLIs, presets de temas
│       ├── providers/            # Trait ToolProvider, ScoopProvider, stub GitHub
│       ├── services/             # config_store, profile_gen, profile_import, theme_apply
│       └── commands/             # 24 comandos Tauri registrados em lib.rs
└── .github/                      # Issue templates, PR template e CI Windows
```

### Configuração persistida
Todos os dados do usuário ficam fora do repositório em **`~/.config/vellum/`**:
- `vellum.toml` — configuração principal (esquema versionado `schema_version = 1`)
- `vellum-generated.ps1` — script gerado automaticamente pelo Hub
- `backups/` — backups com timestamp de `Microsoft.PowerShell_profile.ps1` e `*.omp.json`
- `themes/` — reservado para evolução de temas customizados

---

## 🛡️ Segurança e Salvaguardas Integradas

- **Escrita atômica com retry no Windows** (arquivo temporário único com contador atômico + `sync_all` + retry contra locks transitórios de antivírus/indexer).
- **Backup automático antes de sobrescrever** o perfil PowerShell ou a paleta do Oh My Posh (pula backup se nada mudou).
- **Migração segura:** se o perfil atual ainda não for gerenciado pelo Vellum, o app oferece escolher entre **preservar** as linhas manuais ou **substituir** (após salvar backup).
- **Proteção contra injeção PowerShell:** todo texto interpolado no script gerado passa por `ps_single_quote` (remove `\r`, `\n`, `\0` e duplica aspas simples e variantes tipográficas).
- **Proteção de externos:** ferramentas em `ignored_external` (fixas e configuradas pelo usuário em `vellum.toml`) nunca são instaladas, atualizadas ou removidas pelo provider.
- **Restauração confinada:** `restore_profile_backup` valida via caminho canônico que o arquivo pertence a `~/.config/vellum/backups`.
- **CSP explícita** configurada em `src-tauri/tauri.conf.json`.

---

## 🚀 Como Executar e Compilar

### Pré-requisitos (Windows 10/11)
- [Rust](https://rustup.rs/) (toolchain `x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools / Community** com workload *Desktop development with C++* **e Windows 10/11 SDK**
- [Node.js](https://nodejs.org/) (LTS) + `npm`
- **Microsoft Edge WebView2 Runtime** (já presente no Windows 11)
- [Scoop](https://scoop.sh/) com buckets `main` e `extras` (para gerenciar CLIs na v1)
- [PowerShell 7 (`pwsh`)](https://github.com/PowerShell/PowerShell) com módulos opcionais `PSReadLine`, `CompletionPredictor`, `Terminal-Icons`, `PSFzf`

### Passo a passo
```powershell
git clone https://github.com/bnd-sants/Vellum.git
cd Vellum

# Instalar dependências do frontend
npm install

# Rodar em modo desenvolvimento (hot reload)
npm run tauri dev
```

### Testes e Build
```powershell
# Frontend (TypeScript + Vite)
npm run build

# Backend (testes unitários Rust)
cd src-tauri
cargo test --no-fail-fast

# Build release standalone (sem gerar instalador no Painel de Controle)
cd ..
npx tauri build --no-bundle
```
O executável final será gerado em `src-tauri\target\release\vellum.exe`.

---

## 🗺️ Limitações Conhecidas e Roadmap

Veja o roadmap completo com os critérios de promoção **Alpha → Beta → RC → `v1.0.0`** em **[ROADMAP.md](ROADMAP.md)**.

### Em aberto / v1.1 (próximos passos)
- [ ] Inverter ordem em `apply_all` / `apply_theme` para gravar `vellum.toml` somente **após** `apply_profile` concluir com sucesso.
- [ ] Adicionar `tauri-plugin-opener` para abrir links `homepage` das CLIs no navegador padrão e abrir a pasta de backups pelo app.
- [ ] Rejeitar colisão de IDs entre `custom_themes` e temas embutidos em `validate_config`.
- [ ] Travar toggles `sync_*` durante aplicação de tema em voo.
- [ ] Unificar helper `atomic_write_utf8` entre `config_store.rs` e `profile_gen.rs`.
- [ ] Painel de **Diagnóstico de Ambiente / PATH** (detectar entradas órfãs no PATH, presença de `scoop/shims`, módulos do `pwsh` e tempo de inicialização).
- [ ] Suporte à leitura/aviso para perfis antigos em encodings Windows-1252 / UTF-16 e guarda de compatibilidade para PowerShell 5.1.
- [ ] Expor `AppError` estruturado (`{ code, message }`) no IPC e melhorar acessibilidade/reuso de `<Modal>` no frontend.

### Visão v2
- [ ] Implementar **`GitHubReleaseProvider`** (download direto paralelo, validação SHA-256 e diretório isolado sem depender do Scoop).
- [ ] Evoluir catálogo para suportar múltiplos providers (`sources: BTreeMap<String, PackageSource>` — Scoop, GitHub Releases, WinGet).
- [ ] Editor visual de temas customizados com fonte canônica única e *migrations* de `schema_version` (`v1 → v2`).
- [ ] Extrair estado centralizado de `App.tsx` para store dedicada (`useReducer` / Zustand).

---

## 🤝 Como Contribuir

Contribuições são muito bem-vindas! O repositório é aberto para **Pull Requests** e **Issues**, com revisão e priorização feitas pelo mantenedor antes de cada merge.

- Encontrou um bug ou comportamento inesperado? [Abra uma Bug Report](https://github.com/bnd-sants/Vellum/issues/new?template=bug_report.yml).
- Tem uma ideia de melhoria ou novo `ToolProvider`? [Abra uma Feature Request](https://github.com/bnd-sants/Vellum/issues/new?template=feature_request.yml).
- Quer enviar código ou documentação? Confira o [CONTRIBUTING.md](CONTRIBUTING.md) antes de abrir sua PR.

Leia também nosso [Código de Conduta](CODE_OF_CONDUCT.md) e a [Política de Segurança](SECURITY.md).

---

## 📄 Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE) para mais detalhes.
