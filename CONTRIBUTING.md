# Guia de Contribuição — Vellum

Obrigado por se interessar em contribuir com o **Vellum**! Este projeto está em **desenvolvimento ativo (Alpha `v0.1.0`)**, então tanto correções de bugs quanto melhorias de UX, documentação e novos `ToolProvider`s são super bem-vindos.

> **Fluxo de aprovação:** o repositório é aberto para contribuições da comunidade. Todas as **Pull Requests** e **Issues** passam por triagem, priorização e revisão do mantenedor (`@bnd-sants`) antes de serem mescladas em `main`.

---

## Como Reportar Bugs ou Sugerir Ideias

1. Verifique primeiro se já existe uma [Issue](https://github.com/bnd-sants/Vellum/issues) aberta sobre o mesmo tema.
2. Use os templates disponíveis:
   - **Bug Report** (`.github/ISSUE_TEMPLATE/bug_report.yml`) — informe versão do Windows, versão do PowerShell (`pwsh --version`), se usa Scoop e logs/passos para reproduzir.
   - **Feature Request** (`.github/ISSUE_TEMPLATE/feature_request.yml`) — explique o problema que a ideia resolve e o impacto esperado.
3. Para falhas de **segurança**, **não** abra uma issue pública — siga o [SECURITY.md](SECURITY.md).

---

## Configurando o Ambiente Local

### Pré-requisitos
- Windows 10/11
- Rust (toolchain `x86_64-pc-windows-msvc`) via `rustup`
- Visual Studio Build Tools / Community (C++ Desktop + **Windows 10/11 SDK**)
- Node.js LTS + `npm`
- WebView2 Runtime

### Rodando e Validando
```powershell
npm install
npm run tauri dev      # Desenvolvimento com hot reload
npm run build          # Validação TypeScript + build Vite
cd src-tauri
cargo test --no-fail-fast
```

Antes de abrir uma PR, garanta que:
- `npm run build` passa com **0 erros**.
- `cargo test --no-fail-fast` passa sem falhas e **sem warnings novos**.
- Alterações em structs compartilhados entre Rust (`src-tauri/src/`) e TypeScript (`src/lib/types.ts` / `src/lib/tauri.ts`) estão sincronizadas **1:1**.

---

## Diretrizes de Arquitetura

- **Não acople UI ou gerador de perfil ao Scoop:** qualquer operação de pacote deve passar pela trait `ToolProvider` (`src-tauri/src/providers/mod.rs`).
- **Segurança no PowerShell:** toda string interpolada em `vellum-generated.ps1` deve usar `ps_single_quote` e bloquear caracteres de controle (`\r`, `\n`, `\0`).
- **Sem efeitos colaterais destrutivos:** operações que alteram arquivos do usuário (`Microsoft.PowerShell_profile.ps1`, `*.omp.json`) devem fazer backup antes e usar escrita atômica.
- **Mantenha PRs focadas:** prefira uma mudança clara e revisável por PR (ex.: 1 bug fix ou 1 funcionalidade) em vez de refatorações gigantes misturadas com features.

---

## Fluxo de Pull Request

1. Faça um **fork** do repositório e crie uma branch descritiva a partir de `main`:
   - `fix/ordem-save-apply-profile`
   - `feat/plugin-opener-links`
   - `docs/melhora-exemplos-readme`
2. Escreva commits claros (ex.: `fix: salvar vellum.toml apenas após apply_profile`).
3. Para mudanças de comportamento no backend, inclua testes unitários (`#[cfg(test)]`).
4. Abra a PR preenchendo o template, descrevendo **o que mudou**, **como testar** e anexando **prints** se houver mudança visual.
5. Aguarde a validação do CI e a revisão do mantenedor.
