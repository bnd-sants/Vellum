# Política de Versionamento e Releases — Vellum

O **Vellum** segue [Semantic Versioning (`MAJOR.MINOR.PATCH`)](https://semver.org/lang/pt-BR/) com tags de pré-lançamento enquanto está na fase `0.x`:

## Convenção de Versões
- **`0.x.y-alpha.z` / `0.x.y`** — MVP / Alpha em desenvolvimento ativo. Mudanças de schema ou UI ainda podem ocorrer.
  - **PATCH (`0.1.1`)**: correções de bugs, segurança ou pequenos ajustes sem quebrar compatibilidade.
  - **MINOR (`0.2.0`)**: novas funcionalidades (ex.: Diagnóstico de Ambiente, `GitHubReleaseProvider`, editor de temas customizados).
  - **MAJOR (`1.0.0`)**: primeira versão estável com schema maduro e uso consolidado.

## Fonte Única de Verdade
A versão do app deve ser atualizada **sempre junta** no mesmo commit (`chore: release vX.Y.Z`) nos 3 arquivos:
1. `package.json` (`"version"`)
2. `src-tauri/Cargo.toml` (`version`)
3. `src-tauri/tauri.conf.json` (`"version"`)

## Quando Criar uma GitHub Release
Usamos a aba **Releases** do GitHub para publicar **binários prontos** (`vellum.exe` standalone + instalador NSIS opcional + `SHA256SUMS.txt`), evitando que usuários finais precisem instalar Rust, Visual Studio C++, Windows SDK e Node.js.

### Como publicar uma release (automático via CI)
```powershell
# 1. Atualize a versão nos 3 arquivos e faça commit/PR em main
# 2. Crie e envie a tag:
git tag v0.1.1
git push origin v0.1.1
```
O workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) compila no `windows-latest`, gera `SHA256SUMS.txt` e cria automaticamente o **draft** da Release no GitHub para você revisar e publicar.
