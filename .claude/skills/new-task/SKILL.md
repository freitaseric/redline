---
name: new-task
description: Cria ou atualiza uma tarefa REDLINE em tasks/ seguindo o schema. Use quando surgir trabalho sem tarefa ou ao mudar o estado de uma.
---
1. Copie `.agents/templates/task.yaml` para `tasks/backlog/RL-NNN.yaml`, com o próximo ID livre.
2. Preencha todos os campos; critérios de aceitação devem ser verificáveis.
3. Ao mudar o estado, mova o arquivo conforme a tabela de `docs/AGENT_WORKFLOW.md`.
4. Rode `ruby .agents/validate_tasks.rb`.
