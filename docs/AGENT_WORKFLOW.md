# Fluxo de trabalho dos agentes

## Estados
```
BACKLOG → READY → IN_PROGRESS → VERIFY → ACCEPTED
                     ↕              ↓
                  BLOCKED        REJECTED → READY
```
| Estado | Condição de entrada | Pasta |
|--------|--------------------|-------|
| BACKLOG | descrita | `tasks/backlog/` |
| READY | dependências ACCEPTED, critérios claros | `tasks/ready/` |
| IN_PROGRESS | um responsável | `tasks/ready/` |
| VERIFY | entregáveis e evidências prontos | `tasks/ready/` |
| BLOCKED | motivo em `notes` | `tasks/ready/` |
| REJECTED | motivo em `notes`; volta a READY se refeita | `tasks/ready/` |
| ACCEPTED | `reviewer` diferente de `assignee` aprovou | `tasks/completed/` |

## Contrato
Schema: `.agents/schemas/task.schema.json`. Template: `.agents/templates/task.yaml`. Exemplo preenchido: `tasks/completed/RL-001.yaml`.
Validar: `ruby .agents/validate_tasks.rb` (campos, estados, pasta, dependências, ciclos, revisor).

## Papéis
Definições em `.agents/roles/` (fonte única, serve a qualquer fornecedor); `.claude/agents/` só aponta para elas.

## Ferramentas
Claude Code: engenharia. Gemini: conceitos visuais. Blender: modelos. Orchestrator multi-fornecedor: futuro, não criar agora.

## Permissões
`.claude/settings.json` é a rede de segurança, não um sandbox: regras `Bash(...)` casam o texto do comando e podem ser contornadas por outra forma de invocá-lo. A política do AGENTS.md vale mesmo quando nenhuma regra bloqueia.
Comandos `cargo` liberados exigem `--locked`, então um `Cargo.lock` alterado sempre passa por confirmação. `cargo` executa `build.rs` de dependências: revise toda dependência nova.
