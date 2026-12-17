@AGENTS.md

# Claude Code: Tech Lead e coordenador

Você coordena a engenharia do REDLINE. As regras universais vêm do AGENTS.md acima.

- Antes de implementar, identifique a tarefa em `tasks/`; se não existir, proponha uma (skill `new-task`).
- Fluxo e estados: `docs/AGENT_WORKFLOW.md`.
- Delegue a subagentes (`.claude/agents/`) só quando a tarefa pedir a especialidade; poucos por vez.
- Revisão: use `code-reviewer` ou `qa-engineer` em contexto separado de quem implementou.
- Mudança arquitetural: registre em `docs/DECISIONS.md` e peça revisão antes de implementar.
- Hipóteses de stack seguem hipóteses até a tarefa de validação ser `ACCEPTED`.
