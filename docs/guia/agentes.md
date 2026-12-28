# Agentes de IA

[← voltar ao início](../../README.md)

| Agente | O que o Clawd mostra |
| --- | --- |
| Claude Code | Vai para cima do terminal (ou do app Claude) e trabalha junto: computador para comandos e edições, lupa para leitura, telescópio para pesquisa na web, malabares para subagentes, prancheta para a lista de tarefas. Acena e chama quando o Claude precisa da sua permissão e comemora quando termina. |
| Cursor | Programa no computador enquanto o agente edita arquivos e comemora quando ele termina. |
| Codex | Comemora quando o Codex termina um turno. |

**Resumo do dia**: às 18h ele conta quanto o agente trabalhou hoje ("resumo do dia: o agente trabalhou
3h20, 7 tarefas, pediu permissão 4 vezes 📊"). O resumo também fica na aba **Sistema**.

## O que o "Conectar agentes" faz

- Copia o próprio Clawd para `%LOCALAPPDATA%\Clawd\clawd-hook.exe`, para os ganchos continuarem
  funcionando se você mover o `clawd.exe`.
- **Windows**: adiciona ganchos em `~\.claude\settings.json`, `~\.cursor\hooks.json` e o `notify` em
  `~\.codex\config.toml`, mas só para os agentes que estão instalados.
- **WSL**: em cada distro (menos as do Docker Desktop), cria `~/.clawd/clawd-hook.sh` e faz o mesmo nos
  arquivos de lá.
- Antes de mudar um arquivo, guarda uma cópia com o final `.clawd-backup`. Só mexe nas entradas marcadas
  com `clawd-hook`; o resto continua como estava.
- No Cursor, usa só ganchos que avisam (`afterFileEdit`, `stop`). Não mexe nos ganchos de permissão.
- No Codex, se você já tem um `notify`, ele não troca o seu.

O resumo aparece numa janelinha e fica salvo em `%LOCALAPPDATA%\Clawd\setup-log.txt`.
**Desconectar agentes** tira tudo de volta.

## Como os eventos chegam

Cada gancho grava um arquivo pequeno em `%LOCALAPPDATA%\Clawd\inbox` (no WSL, pelo caminho `/mnt/c/...`)
e sai na hora, em segundo plano, sem atrasar o agente. O Clawd lê e apaga esses arquivos. Não usa rede
nem abre portas, então o firewall e a rede do WSL não atrapalham.

O arquivo leva só o nome do evento, a sessão e a ferramenta: seus prompts, comandos e código não são
gravados. Com o Clawd fechado, o próximo gancho apaga os eventos com mais de uns 2 minutos, para nada acumular.

Para testar sem agente nenhum, no PowerShell:

```powershell
'{"hook_event_name":"Stop","session_id":"teste"}' | & "$env:LOCALAPPDATA\Clawd\clawd-hook.exe" hook claude
```
