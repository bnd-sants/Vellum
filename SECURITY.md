# Política de Segurança

> **Aviso:** o Vellum ainda está em fase **Alpha (`v0.1.0`)**. Ainda não houve auditoria formal de segurança independente.

## Escopo de Segurança
Por lidar com execução de comandos locais (`scoop`, `git`), edição do perfil PowerShell e leitura/escrita de configurações do usuário, tratamos com prioridade máxima problemas envolvendo:
- Injeção de comandos no gerador `vellum-generated.ps1` ou nos providers de pacotes.
- Escape de diretório (*path traversal*) em backups, restaurações ou imports.
- Modificação ou remoção acidental de ferramentas fora da lista gerenciada.
- Exposições na configuração de CSP/capabilities do Tauri.

## Como Reportar uma Vulnerabilidade
- **Não** abra uma Issue pública para vulnerabilidades exploráveis.
- Utilize o recurso **Private Vulnerability Reporting** (aba *Security* → *Report a vulnerability*) deste repositório no GitHub, ou entre em contato diretamente com o mantenedor `@bnd-sants`.
- Inclua, se possível: passos para reproduzir, impacto estimado e sugestão de mitigação.

O mantenedor analisará e priorizará correções conforme a gravidade assim que o reporte for recebido.
