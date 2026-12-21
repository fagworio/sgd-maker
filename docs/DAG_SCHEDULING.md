# Agendamento por dependências e recursos

## Regra operacional

Uma sessão `IN_PROGRESS` ocupa somente os locks que adquiriu. O goal ou roadmap de nível superior permanece ativo enquanto houver qualquer tarefa independente `READY`. Um lock ocupado faz uma tarefa passar a `WAITING_LOCK`; dependências não concluídas produzem `WAITING_DEPENDENCY`. `BLOCKED` requer evidência de que não há alternativa segura executável. Não derive `BLOCKED` para o goal inteiro de uma única tarefa em espera.

Decomponha tarefas amplas por evidência e contratos, não apenas por etapa de roadmap. Por exemplo, compilação de uma descrição declarativa para SGDP host pode ser concluída como tarefa independente enquanto integração com Semantic IR/runtime espera os gates MD08. O aceite de uma subtarefa precisa nomear seu limite (host, fixture, emulador ou hardware); não promove automaticamente seu goal pai a `COMPLETED`.

O agendador não adquire, libera nem contorna locks. `scripts/dag_scheduler.py` lê o DAG e usa o probe de kernel de `scripts/session_lock.py` para classificar tarefas. O probe apenas tenta um lock não bloqueante e libera imediatamente o próprio descriptor; ele não altera metadata nem o holder. A classificação é uma fotografia, sujeita a corrida: antes de começar, a tarefa precisa adquirir seu bundle real de locks.

## Manifesto e estados

`docs/task-graph.json` registra, por tarefa: `id`, `depends_on`, `resources`, `files`, `contracts`, `locks`, `acceptance` e `state`. IDs são únicos, dependências precisam existir e o grafo deve ser acíclico. Os estados são:

| Estado | Significado |
| --- | --- |
| `READY` | Dependências concluídas e locks livres no probe atual. |
| `IN_PROGRESS` | Sessão ativa que adquiriu os locks requeridos; exige holder real no protocolo. |
| `WAITING_LOCK` | Dependências concluídas, pelo menos um lock ocupado. |
| `WAITING_DEPENDENCY` | Uma ou mais dependências ainda não estão `COMPLETED`. |
| `BLOCKED` | Impedimento confirmado sem alternativa segura; registrar causa e condição de retomada no checkpoint. |
| `REVIEW_REQUIRED` | Implementação aguarda revisão/decisão explícita. |
| `COMPLETED` | Critérios de aceite e evidências foram verificados. |

Estados `IN_PROGRESS`, `BLOCKED`, `REVIEW_REQUIRED` e `COMPLETED` são explícitos. O scheduler só aceita `IN_PROGRESS` quando todos os locks declarados estão no kernel e a metadata aponta para o `goal_id` da tarefa. `READY`, `WAITING_LOCK` e `WAITING_DEPENDENCY` são reavaliados a cada execução. Uma tarefa pode ficar `WAITING_LOCK` enquanto outra tarefa sem conflito continua `READY`.

Um lock livre não prova que uma worktree esteja limpa nem que não exista trabalho a preservar. Se houver alterações locais cujo owner/checkpoint/lock não esteja reconciliado, marque a tarefa `REVIEW_REQUIRED`; não gere outra cópia concorrente do mesmo trabalho.

## Locks, hierarquia e compatibilidade

Os nomes legados (`megadrive`, `shared-architecture`, `ai-studio`) continuam sendo locks exclusivos. Esta revisão não introduz locks de componente que possam contornar uma sessão antiga usando apenas o lock da trilha. Locks de componente só poderão ser introduzidos depois que todos os holders/clients relevantes adotarem o mesmo protocolo de conflitos.

Quando uma tarefa precisa de mais de um lock, use `session_lock.py hold-bundle --track <id>` repetido. O script ordena lexicalmente, adquire de modo não bloqueante e mantém todos no mesmo processo. Se qualquer aquisição falhar, libera apenas os locks que a chamada adquiriu, em ordem inversa. Isso evita inversão de ordem entre clientes atualizados; falhas de aquisição são `WAITING_LOCK`, não retry bloqueante.

`shared-architecture` protege contratos/documentos consumidos por mais de uma trilha. O lock de trilha protege implementação específica. Os locks existentes não são removidos pelo scheduler. Uma nova worktree é isolamento de arquivos Git, não autorização para alterar um recurso lógico que continua bloqueado.

## Uso

```sh
python3 scripts/dag_scheduler.py docs/task-graph.json
python3 scripts/session_lock.py probe --track megadrive
python3 scripts/session_lock.py hold-bundle \
  --goal-id md08-runtime --track megadrive --track shared-architecture \
  --baseline <sha> --branch <branch> --worktree <absolute-path>
```

Os comandos `probe`/scheduler são somente leitura sobre metadata e locks existentes. `hold-bundle` é a autoridade de aquisição. Configure `CARGO_TARGET_DIR`, diretórios de emulador, fixture, SRAM e evidências por worktree/sessão quando executar tarefas paralelas; não compartilhe temporários mutáveis.

## Limites desta etapa

O DAG é um manifesto explícito, não um executor que inicia agentes ou processos automaticamente. Ele não afirma que uma tarefa está concluída, não cria locks por path, não decide propriedade de arquivo automaticamente e não substitui CI, revisão ou gates funcionais. Novos recursos/locks exigem análise de conflito e migração coordenada dos clients legados.
