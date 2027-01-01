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
| **`v0.4.0-alpha.1`** | 🚧 Em PR | Correção dos 12 bugs/lints encontrados na auditoria real: rotação automática de backups (`10` por tipo + botão limpar), remoção de scheme órfão no Windows Terminal ao excluir tema custom, export/import incluindo temas customizados em disco, validação `.ps1` em `restore`/`diff`, suporte JSONC no Windows Terminal, `resolve_omp_color_hex` multi-hop com detecção de ciclo, fallback seguro de tema ausente, `VellumError` preservando `.code`, substituição de `String(err)` por `formatError(err)`, derivação automática de `fzf`/`PSReadLine` no Editor de Temas, **Profiler de tempo de abertura do PowerShell** no Diagnóstico e **0 warnings no `cargo clippy`**. |

---

## Próximas Atualizações (Rumo à Beta & Estável)

| Versão | Fase | Foco principal | Entregas planejadas |
| --- | --- | --- | --- |
| **`v0.5.0-beta.1`** | **Beta** *(Teto do Alpha)* | **Independência do Scoop** | Implementação real do **`GitHubReleaseProvider`** (download paralelo, validação **SHA-256**, diretório isolado sem poluir Painel de Controle), catálogo multi-provider (`sources: BTreeMap<String, PackageSource>`) e abertura das primeiras **Milestones + labels** no GitHub. |
| **`v0.6.0-beta.2`** | **Beta** | **Onboarding & Experiência** | Assistente de primeiro uso (para PCs sem Scoop/módulos/WT), checagem **sob demanda** de nova versão do Vellum via GitHub Releases (sem background), screenshots/GIFs reais no `README.md`, suporte a encodings legados (Windows-1252/UTF-16), *migrations* de schema (`v1 → v2`), extração de store dedicada no frontend (`useReducer`/Zustand) e upgrade das Actions do CI para Node 24. |
| **`v0.9.0-rc.1`** | **RC** | **Congelamento & Validação** | *Feature freeze* (apenas correções), testes reais em PCs Windows 10/11 limpos, revisão final de CSP/capabilities/escaping PowerShell e testes de migração/rollback. |
| **`v1.0.0`** | **Estável** | **Release Oficial** | Primeira versão sem sufixo de pré-release, schema estável com compatibilidade garantida, portátil + instalador NSIS + `SHA256SUMS.txt` e documentação consolidada. |

---

## Critérios de Promoção

### Alpha → Beta (`v0.5.0-beta.1`)
- [ ] Dois providers funcionais (`ScoopProvider` + `GitHubReleaseProvider` com validação SHA-256).
- [ ] Zero perda de dados (backup com rotação + rollback + *migrations* de schema `v1 → v2`).
- [ ] Sem bugs críticos abertos (crash, travamento, dessincronia de config ou falha de import/export).
- [ ] Temas customizados e diff visual consolidados em fonte canônica única.
- [ ] CI 100% verde (`cargo test` + `cargo clippy` + `npm run build`).

### Beta → Estável (`v1.0.0`)
- [ ] Validado fora da máquina principal (Windows 10/11 limpo, OneDrive/Documentos redirecionado, PowerShell 5.1/7).
- [ ] Fluxo completo para iniciantes em menos de 5 minutos.
- [ ] Contrato de schema congelado (compatibilidade retroativa em exports/imports).
- [ ] Zero warnings de build/CI, revisão final de segurança e ciclo de RC (`v0.9.0-rc.1`) sem regressões graves.
