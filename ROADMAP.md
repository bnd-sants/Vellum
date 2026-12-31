# Roadmap — Vellum

Este documento descreve a evolução planejada do **Vellum** a partir da **`v0.2.0-alpha.2`**, bem como os critérios claros para promoção de **Alpha → Beta → RC → Estável (`v1.0.0`)**.

> **Nota sobre governança:** durante a fase **Alpha**, o desenvolvimento segue leve com releases `alpha` contínuas (sem Milestones no GitHub). Ao atingir a primeira **Beta (`v0.5.0-beta.1`)**, abriremos Milestones e labels (`good first issue`, `help wanted`) para engajar contribuidores externos.

---

## Próximas Atualizações

| Versão | Fase | Foco principal | Entregas concretas |
| --- | --- | --- | --- |
| **`v0.3.0-alpha.1`** | Alpha | **Temas & Visibilidade** | Editor visual de temas customizados (fonte canônica `~/.config/vellum/themes/*.toml`), **diff visual** antes de aplicar perfil ou restaurar backup, e helper seguro/copiável para entradas órfãs no **Diagnóstico**. |
| **`v0.4.0-alpha`** | Alpha | **Robustez & Base Interna** | Suporte/aviso para perfis em Windows-1252/UTF-16, *migrations* de schema (`v1 → v2`) + aviso de chaves desconhecidas no `vellum.toml`, extração do estado de `App.tsx` para store dedicada (`useReducer`/Zustand) e atualização das Actions do CI para Node 24. |
| **`v0.5.0-beta.1`** | **Beta** *(Teto do Alpha)* | **Independência do Scoop** | Implementação real do **`GitHubReleaseProvider`** (download paralelo, validação **SHA-256**, diretório isolado sem poluir Painel de Controle) e catálogo multi-provider (`sources: BTreeMap<String, PackageSource>`). |
| **`v0.6.0-beta.2`** | **Beta** | **Onboarding & Experiência** | Assistente de primeiro uso (para PCs sem Scoop/módulos), checagem **sob demanda** de nova versão do Vellum via GitHub Releases (sem background), screenshots/GIFs reais no `README.md` e revisão de erros usando `AppError.code`. |
| **`v0.9.0-rc.1`** | **RC** | **Congelamento & Validação** | *Feature freeze* (apenas correções), testes reais em PCs Windows 10/11 limpos, revisão de CSP/capabilities/escaping PowerShell e testes de migração/rollback. |
| **`v1.0.0`** | **Estável** | **Release Oficial** | Primeira versão sem sufixo de pré-release, schema estável com compatibilidade garantida, portátil + instalador NSIS + `SHA256SUMS.txt` e documentação consolidada. |

---

## Critérios de Promoção

### Alpha → Beta (`v0.5.0-beta.1`)
- [ ] Dois providers funcionais (`ScoopProvider` + `GitHubReleaseProvider` com validação SHA-256).
- [ ] Zero perda de dados (backup + rollback + *migrations* de schema `v1 → v2`).
- [ ] Sem bugs críticos abertos (crash, travamento, dessincronia de config ou falha de import/export).
- [ ] Temas customizados e diff visual consolidados em fonte canônica única.
- [ ] CI 100% verde com cobertura de testes nos providers e serviços críticos.

### Beta → Estável (`v1.0.0`)
- [ ] Validado fora da máquina principal (Windows 10/11 limpo, OneDrive/Documentos redirecionado, PowerShell 5.1/7).
- [ ] Fluxo completo para iniciantes em menos de 5 minutos.
- [ ] Contrato de schema congelado (compatibilidade retroativa em exports/imports).
- [ ] Zero warnings de build/CI, revisão final de segurança e ciclo de RC (`v0.9.0-rc.1`) sem regressões graves.
