# Checkpoint — DAG Scheduling e concorrência incremental

## Relatório de bloqueio MD08 — 2026-12-21

- **Objetivo/trilha:** registrar evidência do lock sem owner e solicitar reconciliação segura; `concurrency-policy` + `shared-architecture` adquiridos em ordem lexical para esta mudança documental.
- **Baseline:** branch `codex/dag-scheduling`, HEAD `81cc5d1c83f4a460ba736bef5564d86c6234b65a`; worktree `/home/joaofagner/.codex/worktrees/codex/dag-scheduling/sgd-maker`.
- **Evidência:** `scripts/session_lock.py probe --track megadrive` retornou `available=false, owner=null`; processo kernel `flock` ativo, sem arquivo `.lock.json`. Worktree titular aparente `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, HEAD `5e6b935063fdc9b0bc88ad861bc1720f10e4d7b1`, 21 arquivos sujos e `RPG_RT.edb` não rastreado. Não foi editada nem atribuída ao processo.
- **Arquivos:** `docs/MD08_LOCK_BLOCKER_REPORT_2026-12-21.md`, `docs/ROADMAP_CONSOLIDADO.md`, `docs/DEVLOG.md` e este checkpoint.
- **Decisão:** não matar PID/filho nem remover lock; titular deve checkpointar e liberar normalmente, depois revalidar locks compartilhados e reexecutar scheduler. Branch e PR/CI têm os limites descritos no relatório.
- **Gate:** relatório e consistência documental local; MD08 runtime, semantic IR, AOT end-to-end e downstream continuam pendentes. `git diff --check` executado; sem testes de runtime por ser mudança documental.
- **Commits/push:** a registrar após commit e confirmação remota desta atualização. Locks próprios devem ser liberados após publicação; lock `megadrive` permanece de terceiro.

## Tarefa AOT independente — compilador de UI host (2026-12-21)

- O DAG agora contém `md08-ui-host-compiler` como tarefa separada, com `aot-runtime` + `shared-architecture` e aceite restrito à conversão determinística JSON autoral→SGDP binário, validação C host de `PRES` v1/v2 e referências, negativos de entrada e preservação de output existente.
- Estado `COMPLETED` para a subtarefa, evidenciado por `codex/md08-aot-runtime-audit@14fa5ab940f00d025cdf432d7de8de864938fb08` e CI `50708668894` success. O DAG/roadmap AOT pai não está concluído: `aot-compiler-contracts` espera IR consolidada e homologação MD08; runtime e compilação end-to-end permanecem gates distintos.
- `docs/DAG_SCHEDULING.md` explicita decomposição por contrato e proíbe promover automaticamente subtarefas host a conclusão de goal que exige execução no alvo.
- Commit da granularidade DAG: `ff0c3bfae2c52c3b2d72c9e42f5cba2c41059d44` (`docs(continuity): track independent host UI compiler gate`). Validação: JSON, scheduler, arquitetura e `git diff --check` passaram. Após liberar os locks desta sessão, o scheduler classificou a tarefa host `COMPLETED`, MD08/parser `WAITING_LOCK` somente por `megadrive` e AOT/runtime downstream `WAITING_DEPENDENCY`.
- Locks usados nesta atualização: `concurrency-policy` + `shared-architecture`; liberá-los após publicar este checkpoint. Holder `megadrive` não alterado.

**Goal:** revisão de política de concorrência e continuidade autônoma

**Estado:** `REVIEW_REQUIRED`

**Trilha:** `concurrency-policy`

**Baseline:** `main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`

**Branch/worktree:** `codex/dag-scheduling` — `/home/joaofagner/.codex/worktrees/codex/dag-scheduling/sgd-maker`
**Locks adquiridos:** `concurrency-policy`, depois `shared-architecture` (ordem lexical; holders desta sessão mantidos vivos até checkpoint/validação).

## Continuação de publicação — 2026-12-21

- `main` revalidada por fetch em `fcc2a371f25bbb38a3548ae7d23a2641129ed148`; a branch estava 3 commits à frente e o nome ainda não existia no remoto.
- Revalidação: 59 testes Python passaram; `scripts/verify_architecture_contracts.py` passou; `git diff --check` passou. Nenhum código foi alterado nesta retomada.
- Push por SSH criou `origin/codex/dag-scheduling`; `git ls-remote` confirmou `dda88d6ff5c6c9be4c34350cf01e69ddc1b56b74`. Nenhuma PR ou CI remota foi criada/observada. Estado segue `REVIEW_REQUIRED` até review e gates de integração.
- Commit de checkpoint `e410b1dad69a8c138762a4792834f22c6f7004a1` também foi publicado e confirmado. A criação de PR draft tentou via conector GitHub e recebeu 403 `Resource not accessible by integration`; `gh` CLI não existe neste host. Não houve modificação de autenticação local. A branch continua disponível para revisão, mas PR e CI estão pendentes.
- A sessão atual adquiriu `concurrency-policy` + `shared-architecture` para esta atualização de checkpoint. Após commit/push do registro, liberar somente esses dois locks; `megadrive` pertence a outra sessão e permanece ativo.

## Objetivo e decisão

Revisar a concorrência para que uma tarefa que espera um lock não paralise atividades independentes. Locks legados continuam sendo exclusões reais por recurso. O DAG classifica elegibilidade e dependências; não inicia processos, não adquire locks por conta própria e não contorna exclusividade. Recursos compartilhados só podem receber locks finos depois de migração compatível de todos os clients relevantes.

## Alterações nesta branch

- `scripts/session_lock.py`: probe somente leitura do estado do kernel; bundles de locks ordenados lexicalmente, rollback parcial em falha e release reverso; comando `hold-bundle`.
- `scripts/dag_scheduler.py` e `docs/task-graph.json`: validação de DAG acíclico e IDs/dependências/estados; classificação entre ready, lock/dependency wait e estados explícitos.
- `docs/DAG_SCHEDULING.md`, `AGENTS.md`, Engineering Standard e ADR 0029: protocolo e semântica dos estados.
- DEVLOG e roadmap: trilha de política registrada separadamente das trilhas MD08/R10.12.

## Snapshot externo e preservação

O holder MD08 encontrado durante esta continuação foi `codex-md08-runtime-evidence-20261221` na worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`, baseline `23fedc4`. O probe relatou `megadrive` ocupado; a worktree não foi editada. A main original mantinha `RPG_RT.edb` não rastreado; foi preservado. A worktree R10.12 também não foi editada.

## Evidência e pendências

- O probe do lock `megadrive` detectou holder ativo enquanto a faixa de política continuou executável. Este é o comportamento que o DAG deve preservar.
- `python3 -m unittest discover -s scripts -p 'test_*.py' -v`: 59 testes passaram.
- Após o endurecimento final da validação de tipos, revisão de worktree e locks do parser, repetidos os focados: `test_session_lock.py` 8/8 e `test_dag_scheduler.py` 7/7.
- `python3 scripts/verify_architecture_contracts.py`: passou e agora valida a presença/referências DAG e o manifesto acíclico.
- `python3 scripts/dag_scheduler.py docs/task-graph.json`: MD08 `WAITING_LOCK` com owner `codex-md08-runtime-evidence-20261221`; parser declara e espera `megadrive` + `shared-architecture` porque sua área inclui `md-ir`; downstream `WAITING_DEPENDENCY`. A inspeção da worktree R10.12 encontrou alterações locais não commitadas apesar do lock `ai-studio` livre, então esse item está `REVIEW_REQUIRED`, não `READY`. A própria tarefa de política também está `REVIEW_REQUIRED` após os gates locais.
- `python3 -m json.tool docs/task-graph.json`, `python3 -m py_compile` nos scripts tocados e `git diff --check`: passaram. Nenhum código Rust foi alterado, então fmt/Clippy/Cargo não são gates desta mudança Python/docs.
- Integração/push e CI remota ainda não executados. A integração futura precisa revisar conflitos por path/recurso e os gates da main.
- Commit local: `6e0e103362c96b1926ca818240c63d62280ae0da` (`feat(continuity): schedule independent work by DAG`). `git push -u origin codex/dag-scheduling` falhou: HTTPS não conseguiu ler Username; `gh` e credential helper/token local não foram encontrados. O conector GitHub também devolveu 403 `Resource not accessible by integration`; nenhum PR ou CI remota foi criado.
- Drive: tentativas `update_file` in-place para roadmap `1vceJG6GqnqVuL1pw3SF-SEGFjZk1_zJm` e checkpoint `1OxOr2f0ddwrExTEPHzEW7Fy8XXvN6Dtw` retornaram 403 `appNotAuthorizedToFile`. Readback confirmou que ambos mantêm os IDs, tamanhos, MD5s e `modifiedTime` anteriores; `current-goal.md` `1uArX2upmjYTBnrqnhmbRi44Ywkp58FmY` ficou intacto. Nenhuma permissão foi alterada e nenhuma cópia foi criada.
- A revisão não prova homologação final MD08 nem altera status de gates funcionais dessa trilha.

## Próxima ação

Revisar o diff, fazer commit rastreável e tentar push da branch; depois liberar somente os locks desta sessão. A integração segue sujeita a CI/review remotos.
