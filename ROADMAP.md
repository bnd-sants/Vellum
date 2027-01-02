# Roadmap — Vellum

Este documento descreve o progresso concluído e a evolução planejada do **Vellum**, bem como os critérios para promoção de **Alpha → Beta → RC → Estável (`v1.0.0`)**.

> **Nota sobre governança:** durante a fase **Alpha**, o desenvolvimento segue leve com releases `alpha` contínuas (sem Milestones no GitHub). Ao atingir a primeira **Beta (`v0.5.0-beta.1`)**, abriremos **Milestones** e labels (`good first issue`, `help wanted`) para engajar contribuidores externos.

---

## Histórico Entregue (Alpha)

| Versão | Status | Principais entregas |
| --- | --- | --- |
| **`v0.1.0-alpha`** | ✅ Concluído | MVP: Rust + Tauri 2 + React, 5 telas, `ToolProvider` + `ScoopProvider`, stub `GitHubReleaseProvider`, 8 temas verificados (`bat`/`delta`), gerador seguro com cache e export/import `.toml`/`.json`. |
| **`v0.2.0-alpha.2`** | ✅ Concluído | Ordem segura `apply_profile → save_config`, `tauri-plugin-opener`, `fs_util::atomic_write_utf8`, aba **Diagnóstico**, guarda PowerShell 5.1, `<Modal>` acessível com focus trap, chaves estáveis na Colinha, seletor `.ps1`, `AppError` estruturado, `deepEqualJson` determinístico e workflow automático de Release. |
| **`v0.3.0-alpha.1`** | ✅ Concluído | Editor visual de temas customizados (`~/.config/vellum/themes/*.toml`), **diff visual** (perfil e backups), helper copiável de limpeza de entradas órfãs no PATH e **sincronização ao vivo com Windows Terminal** (`settings.json`). |
| **`v0.4.0-alpha.1`** | ✅ Concluído | Correção dos 12 bugs/lints encontrados na auditoria real: rotação automática de backups (`10` por tipo + botão limpar), remoção de scheme órfão no Windows Terminal, export/import com temas customizados, validação `.ps1`, suporte JSONC no WT, `resolve_omp_color_hex` multi-hop, fallback seguro de tema ausente, `VellumError` + `formatError`, derivação de `fzf`/`PSReadLine`, **Boot Profiler** e **0 warnings no `clippy`**. |
| **`v0.4.1-alpha.1`** | ✅ Concluído | Leitura **ao vivo** do PATH no Registro do Windows, expansão de `%VAR%`, scripts `dry-run` vs `aplicar`, filtro preciso em `ajuda`/`cheats` (`(?<!\w)...(?!\w)`), sincronia Perfil × Colinha e acoplamento de `Update-ProfileCache` ao cache. |
| **`v0.5.0-beta.1`** | ✅ Concluído | **Primeiro Beta!** Implementação real do **`GitHubReleaseProvider`** (download paralelo via HTTP `Range`, validação **SHA-256** nativa/sidecar, extração ZIP com proteção Zip Slip, armazenamento isolado em `~/.config/vellum/managed/bin`, zero dependência do Scoop), check no Diagnóstico e abertura das **Milestones + labels** no GitHub. |
| **`v0.6.0-beta.2`** | ✅ Concluído | **Redesign Visual & Onboarding (referência Prism):** sidebar flutuante retrátil, topbar de comandos, paleta **`Ctrl+K`**, barra de status inferior, visualização **Tabela / Cards** em Ferramentas, **Portal de Boas-Vindas** em 4 etapas e **screencasts interativos** para todas as 12 CLIs. |
| **`v0.7.0-beta.3`** | ✅ Concluído | **Vellum AI-Ready (Níveis 1 e 2):** expansão com **Kit IA** (`yq`, `ast-grep`, `tokei` + demos interativas + instalação 1-clique), diagnóstico `pwsh -NoProfile` + gerador **`AGENTS.md`/`CLAUDE.md`**, binário console dedicado **`vellum-cli.exe`** e comandos compactos JSON (`map`, `search`, `outline`, `slice`, `doctor`, `tools`). |
| **`v0.8.0-beta.4`** | ✅ Concluído | **Vellum MCP Server (Nível 3):** servidor **Model Context Protocol (JSON-RPC 2.0 via `stdio`)** em Rust puro (`vellum-cli mcp`, zero daemon) com `.gitignore` aninhados, saída `tree` compacta e bloco pronto de configuração MCP na aba **Diagnóstico**. |
| **`v0.9.0-beta.5`** | ✅ Concluído | **Motor AST de Inteligência de Código:** parsers **`tree-sitter`** nativos para 7 gramáticas (TS/TSX, JS/JSX, Rust, Python, Go, CSS, JSON), **10 tools MCP** (`smart_map` com **Personalized PageRank** + orçamento de tokens, `find_references`, `read_symbol`, `read_compressed`, `read_outline` AST) e **cache incremental em disco** por `mtime + size`. |
| **`v0.9.5-beta.6`** | ✅ Concluído | **Base Técnica, Polimento MCP v2, Dev Runner & Setup 1-clique:** `smart_map` compacto (−50% payload) sem `.json`/`.lock`, `find_references` AST puro (ignora strings/comentários + `reexport`), saída texto compacto + modo **batch** (`paths`/`targets`/`slices`) + `compact: true` no `read_outline`, **`vellum-cli exec` / `check` / `self-deploy` + 11ª tool MCP `project_check`** (auto-env MSVC/Cargo + filtro de ruído), store dedicada no frontend (`useReducer`), checagem sob demanda de atualização via GitHub Releases, migrations `v1 → v2` + aviso de chaves TOML desconhecidas, perfis legados (`UTF-16`/`Windows-1252`), setup 1-clique Antigravity MCP + Regra Global e CI/Release em **Node 24**. |

---

## Próximas Atualizações (Beta → Estável)

| Versão | Fase | Foco principal | Entregas planejadas |
| --- | --- | --- | --- |
| **`v0.9.9-rc.1`** | **RC** | **Congelamento & Validação** | *Feature freeze* (apenas correções), testes reais em PCs Windows 10/11 limpos (OneDrive, PS 5.1/7, sem Scoop), screenshots/GIFs reais no `README.md`, revisão final de CSP/capabilities/escaping PowerShell e testes de migração/rollback. |
| **`v1.0.0`** | **Estável** | **Release Oficial** | Primeira versão sem sufixo de pré-release, schema `v2` estável com compatibilidade garantida, portátil + instalador NSIS + `vellum-cli.exe` + `SHA256SUMS.txt` e documentação consolidada. |

---

## Critérios de Promoção

### Alpha → Beta (`v0.5.0-beta.1`) — ✅ Atingido
- [x] Dois providers funcionais (`ScoopProvider` + `GitHubReleaseProvider` com validação SHA-256).
- [x] Zero perda de dados (backup com rotação + rollback seguro; *migrations* `v1 → v2` agendadas para `v0.7.0-beta.3`).
- [x] Sem bugs críticos abertos (crash, travamento, dessincronia de config ou falha de import/export).
- [x] Temas customizados e diff visual consolidados em fonte canônica única.
- [x] CI 100% verde (`cargo test` + `cargo clippy` + `npm run build`).

### Beta → Estável (`v1.0.0`)
- [ ] Validado fora da máquina principal (Windows 10/11 limpo, OneDrive/Documentos redirecionado, PowerShell 5.1/7).
- [ ] Fluxo completo para iniciantes em menos de 5 minutos.
- [ ] Contrato de schema congelado (compatibilidade retroativa em exports/imports).
- [ ] Zero warnings de build/CI, revisão final de segurança e ciclo de RC (`v0.9.0-rc.1`) sem regressões graves.
