# ADR 0029 — Fronteiras de arquitetura e continuidade multiagente

## Estado

Aceito para evolução incremental em 2026-12-20. Esta decisão define fronteiras e gates; não declara a implementação completa do parser, da IR, dos backends ou do runtime.

## Contexto

O workspace `main` tem seis crates de AI Studio com `project-core` como dependência de base. As trilhas Mega Drive mantêm crates MD em workspaces separados. A IR `md-ir` já consome o Core, mas contém `lmu_events.rs`; `md-map` contém leitura LCF própria. O pipeline de assets inclui lógica de budget VDP em `md-assets`, e as saídas de compilação atuais incluem artefatos SGDK/M68K. A CI raiz não executa os workspaces MD isolados.

A inspeção do Git encontrou worktrees dedicadas e histórico incremental. Commits examinados registram `fagworio` como autor; a ferramenta/modelo que produziu cada alteração não está codificada. Portanto, o padrão separa diferenças observadas de qualquer atribuição individual a Antigravity, Codex ou outro agente.

## Decisão

1. A importação e a interpretação semântica de RPG Maker 2003 ficam em módulos de origem independentes do destino. `project-core` é a implementação canônica durante a consolidação.
2. A IR tem versão explícita, carrega proveniência da origem e não depende de paletas, VDP, SGDK, 68000 ou SRAM.
3. Validação semântica ocorre sobre dados de origem/IR antes da adaptação a hardware. Diagnósticos não são convertidos em sucesso implícito.
4. Adaptação e compilação pertencem a backends nomeados e versionados. Um contrato de backend será introduzido quando a consolidação do parser/IR e os gates de MD08 permitirem demonstrá-lo.
5. O runtime permanece uma fronteira de destino. Seu estado, recursos e ABI não são adicionados à IR.
6. A migração remove leitores duplicados apenas após testes diferenciais mostrarem paridade para os comandos/campos movidos. Sem fixtures e evidência, o comportamento permanece localizado e explicitamente pendente.
7. Nenhuma decisão deste ADR relaxa a fronteira de escrita LCF ou os gates de Editor/runtime. Leitura estrutural, round-trip de payload conhecido e execução no destino são evidências distintas.
8. Cada agente trabalha em worktree própria, usa locks de trilha e `shared-architecture` para arquivos transversais, mantém checkpoints reproduzíveis e trata memória histórica como contexto auxiliar.
9. A continuidade é agendada por tarefas num DAG. Locks ocupados colocam apenas tarefas que requerem aquele recurso em `WAITING_LOCK`; o goal segue ativo se restar tarefa independente executável. O scheduler classifica e observa locks, mas a sessão deve adquirir os locks reais antes de editar.

## Evidência observada

- `cargo metadata --no-deps` na `main` lista seis pacotes raiz e dependências locais direcionais; `sgd-maker-project-core` não declara dependências locais.
- `integrations/md-*` contém crates e testes próprios, fora do workspace raiz.
- `md-ir/src/reader.rs` transforma relatórios do Project Core e chama um parser de eventos em `md-ir/src/lmu_events.rs`.
- `md-map/src/audit.rs` também implementa leitura de cabeçalho/chunks LCF.
- APIs de erro da trilha MD incluem `Result<_, String>` ao lado de tipos como `IrError` e `InventoryCompileError`; o Core usa estruturas de erro com código/mensagem/detalhes.
- Worktree `feat/md08-real-rtp-graphics` avançou no remoto para `0a2b0e2`; o lock `megadrive` estava ocupado nesta auditoria. O branch e suas alterações locais foram preservados.
- O checkout original de `main` continha alterações locais R10.12/QA. Esta auditoria ocorreu em outra worktree e não as incorporou nem sobrescreveu.

## Consequências e gates

A P0 publica o padrão, o mapa de dependências e a verificação automatizada do workspace raiz. Não há refatoração de parser/IR nesta etapa.

O adendo [DAG_SCHEDULING.md](../DAG_SCHEDULING.md) e o manifesto `task-graph.json` operacionalizam a seleção de tarefas. Os locks legados mantêm exclusividade e compatibilidade; bundles são adquiridos pelo mesmo `session_lock.py`, ordenados lexicalmente, com rollback parcial e liberação reversa. Não se introduzem locks de componente até todos os clientes legados participarem do mesmo protocolo de conflito.

A consolidação P1 deve definir a cobertura semântica e as fontes de verdade antes de migrar parsers. A integração P1 da IR deve manter serialização determinística, diagnósticos de compatibilidade e nenhuma dependência de hardware. A P2 pode introduzir contratos de compilador/runtime após esses gates. A P3 precisa separar EasyRPG, BlastEm, RetroArch, MiSTer e hardware físico por adaptador e evidência próprios.

`MD08.00-A` continua com seu lock e gates existentes. Sua evidência visual/auditiva precisa ser avaliada no checkpoint da trilha sem esta auditoria editar a worktree ativa. `R10.12` continua na trilha AI Studio com as alterações locais preservadas.
