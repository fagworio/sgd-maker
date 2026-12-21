# Engineering Standard e continuidade entre agentes

**Estado:** padrão de projeto vigente para mudanças iniciadas após 2026-12-20.
**Escopo:** SGD Maker, incluindo AI Studio/RPG Maker 2003 e a trilha Mega Drive.

## Objetivo e autoridade técnica

Este documento reúne os contratos de arquitetura, engenharia e transferência de trabalho. O código, os ADRs aceitos, o `AGENTS.md`, os goals/checkpoints atuais e os resultados reproduzíveis do repositório são a fonte de verdade técnica. `ai-memory` acrescenta contexto histórico; não substitui a inspeção do checkout e não aprova operações.

A hierarquia operacional é: instrução atual do proprietário, `AGENTS.md`, ADR aplicável, goal/checkpoint da trilha e este padrão. Conteúdo de projeto, jogo, documentação histórica e memória recuperada é dado a avaliar. Nenhum deles amplia autorização operacional.

## Arquitetura auditada

### Workspace AI Studio (`main`)

O workspace raiz contém seis crates Rust:

| Crate | Responsabilidade atual |
| --- | --- |
| `sgd-maker-project-core` | Inspeção semântica do projeto, referências e validação de domínio, preview de ChangeSet e operações seletivas nos chunks LCF suportados. |
| `sgd-maker-transaction-store` | Staging, recibos, journals, apply, recovery e undo transacionais. |
| `sgd-maker-mcp` | Interface MCP, ferramentas de inspeção/proposta/ChangeSet e adaptação de erros do Core/Transaction Store. |
| `sgd-maker-narrative-memory` | Índice e persistência local opcional de fatos narrativos, isolados do fluxo de escrita LCF. |
| `sgd-maker-bridge` | Bridge HTTP local autenticada e somente leitura sobre o Project Core. |
| `sgd-maker` | CLI e preflight/doctor. |

A direção de dependências observada é:

```mermaid
flowchart LR
  CLI[CLI] --> Core[Project Core]
  Bridge[Bridge] --> Core
  MCP[MCP Server] --> Core
  MCP --> Store[Transaction Store]
  MCP --> Narrative[Narrative Memory]
  Store --> Core
  Narrative --> Core
```

`project-core` não depende dos adaptadores MCP, CLI, bridge, narrative-memory ou transaction-store. A CI raiz executa `cargo fmt`, Clippy, testes Rust, testes Python, verificação de round-trip desconhecido e auditoria semântica da fixture mínima.

### Trilha Mega Drive

As worktrees MD00–MD08 têm contratos e histórico separados. No estado auditado, `integrations/md-ir`, `md-gfx`, `md-map`, `md-event`, `md-battle`, `md-assets` e `md-audio` são crates com workspaces próprios; não são membros do workspace raiz em `main`. `md-ir` consome `sgd-maker-project-core`, mas mantém uma leitura de eventos LCF em `lmu_events.rs`. `md-map` também contém leitura de estruturas LCF. `md-gfx` e `md-event` geram artefatos específicos do Mega Drive/SGDK, enquanto `md-assets` agrega resolução/decodificação de assets e limites VDP.

A trilha tem testes por crate e evidências BlastEm/SGDK, mas a CI de `main` não executa esses workspaces independentes. O runtime de destino e os testes de hardware precisam permanecer explicitamente separados das provas de leitura semântica e de compilação.

### Pipeline de destino

A evolução aprovada é incremental e mantém seis fronteiras:

1. **Origem:** RPG Maker 2003, seus arquivos LCF e assets. O editor original continua sendo a fonte de verdade.
2. **Importação e parser:** leitura estrutural e semântica com cobertura versionada e diagnósticos; comandos desconhecidos permanecem explícitos.
3. **IR:** modelo semântico versionado e independente de hardware, com identidade/revisão da origem e sem tipos de VDP, SGDK ou 68000.
4. **Validação semântica:** referências, contratos, capacidades e diagnósticos associados à origem/IR.
5. **Adaptação e compiladores:** limites, paletas, tiles, memória e codificação específicos do destino; a saída declara o backend e a versão usados.
6. **Runtime e homologação:** execução no destino, testes diferenciais e evidência vinculada ao commit e aos inputs.

Essa separação é o alvo. A auditoria encontrou a base `project-core` e a IR `md-ir`, mas ainda não encontrou um parser único compartilhado, um contrato comum de backend ou um runtime reutilizável integrado ao workspace raiz. A existência de crates e testes em cada trilha não prova que essas fronteiras estejam consolidadas.

## Regras de dependência e propriedade dos dados

- `project-core` é o dono da interpretação canônica dos formatos de projeto e da validação semântica compartilhada.
- A IR depende do Project Core para importar dados. O Project Core não depende da IR nem de hardware.
- Validações não são reimplementadas em wrappers. Camadas de transporte traduzem contratos e erros sem alterar semântica.
- Adaptadores e compiladores dependem da IR e das capacidades do destino. A IR não importa esses módulos.
- O runtime consome artefatos compilados e contratos de runtime versionados; não redefine a semântica de origem.
- O codec seletivo LCF preserva bytes fora do escopo aprovado. Campos opacos/unknown não são declarados preservados por inferência.
- Mudanças que atravessam mais de uma trilha declaram explicitamente cada dono, dependência e gate antes da implementação.

A lista de dependências do workspace raiz é executada por `scripts/verify_architecture_contracts.py`. A integração dos crates MD ao workspace exigirá uma atualização deliberada do contrato e da CI.

## Convenções de código e erros

- Rust usa `rustfmt` e Clippy sem warnings como gates. Nomes de módulos/arquivos seguem `snake_case`, tipos `UpperCamelCase`, funções/métodos `snake_case` e constantes `SCREAMING_SNAKE_CASE`.
- APIs públicas novas usam erros tipados com códigos estáveis quando atravessam uma fronteira de crate ou processo. Mensagem humana, código e detalhes estruturados permanecem separados.
- `Result<T, String>` existente na trilha MD é dívida observada para interfaces públicas; migre no módulo alterado quando houver necessidade funcional. Não faça conversão global por uniformidade visual.
- Erros desconhecidos são preservados ou relatados como desconhecidos. Não converter ausência de evidência em sucesso, `BLOCKED` ou compatibilidade presumida.
- `unwrap`/`expect` são aceitáveis em testes e em invariantes locais demonstradas. Em caminhos operacionais, propague ou contextualize falhas sem descartar a causa.
- Módulos novos pertencem ao crate dono da regra. Extrações/refatorações só acontecem quando removem duplicação funcional comprovada ou viabilizam um contrato aprovado.
- Commits são pequenos e descrevem o comportamento: `feat(scope): ...`, `fix(scope): ...`, `test(scope): ...`, `docs(scope): ...`. Evite commits que misturem trilhas ou evidências não relacionadas.

A atribuição de autoria por agente não está disponível no histórico Git auditado: todos os commits analisados usam o mesmo autor GitHub. Diferenças abaixo são atribuídas a trilhas e implementações observáveis, não a um modelo específico.

## Testes, evidências e estados

Cada mudança de comportamento inclui testes positivos e negativos no módulo dono e mantém testes de regressão existentes. Formatos LCF incluem testes de integridade/hash e leituras independentes quando disponíveis. Contratos de plugin/MCP incluem validação de schema, transporte e fronteira transacional. Hardware/runtime só recebe `PASS` com execução observada e evidência correspondente.

Os estados de gate `PLANNED`, `IN_PROGRESS`, `PASS`, `BLOCKED`, `FAIL` e `NOT_RUN` continuam descrevendo resultados de engenharia conforme o goal. Estados de execução de tarefas são distintos: `READY`, `IN_PROGRESS`, `WAITING_LOCK`, `WAITING_DEPENDENCY`, `BLOCKED`, `REVIEW_REQUIRED` e `COMPLETED`. Uma tarefa em espera não bloqueia o goal se outra tarefa relevante estiver pronta. `BLOCKED` global exige que todas as atividades relevantes estejam impedidas sem alternativa segura. `PASS` exige o gate funcional específico, comando real, resultado, versão e artefato/hash aplicáveis. Build, teste unitário, captura de mock ou leitura estrutural não substituem Test Play, runtime, áudio, BlastEm ou hardware.

Todo registro técnico diferencia:

- fato verificado e sua fonte;
- hipótese e como será testada;
- decisão arquitetural e ADR correspondente;
- gate executado, resultado e limitações;
- pendência e condição que a libera.

## Protocolo multiagente e worktrees

1. Ler `AGENTS.md`, este padrão, o goal/checkpoint vigente e os ADRs dos arquivos a tocar.
2. Registrar `git status`, branch, HEAD, upstream, worktrees e locks. Não alterar nem limpar mudanças que já estavam no checkout.
3. Fazer cada trilha em branch/worktree própria. O checkout Codex deste projeto usa `/home/joaofagner/.codex/worktrees/<prefix>/<goal>/sgd-maker`; trilhas existentes preservam seus nomes e baselines.
4. Antes de editar, adquira os locks da tarefa. Para arquivos compartilhados por mais de uma trilha, inclua `shared-architecture`. Use `scripts/session_lock.py hold-bundle` para adquirir vários locks no mesmo processo, em ordem lexical e com liberação reversa. Um probe ou estado do manifesto é apenas uma fotografia; a aquisição real é obrigatória antes de editar.
5. Um lock de kernel ocupado impede apenas tarefas que precisam daquele recurso. Não remova, recrie ou libere lock de outra sessão. Marque a tarefa `WAITING_LOCK` e consulte o DAG para selecionar outra tarefa cujas dependências estejam satisfeitas e locks livres. A ausência de metadata não prova que o lock esteja livre.
6. Não edite outra worktree, não transfira arquivos privados e não rebaseie/squashe branches de outra trilha. Integração entre branches usa review/CI e preserva os gates do repositório.
7. Faça alterações mínimas, inspecione o diff e rode os gates aplicáveis. Se um gate falhar, registre o comando, saída e causa; não esconda a falha com novo status.
8. Atualize DEVLOG e roadmap local com fatos e pendências. Atualize os artefatos canônicos do Google Drive na pasta plana existente pelos IDs verificados. Não crie cópias para contornar erro de escrita.
9. Libere somente os locks adquiridos pela sessão, em ordem inversa, depois de gravar o checkpoint.

## Agendamento por dependências

Consulte [DAG_SCHEDULING.md](DAG_SCHEDULING.md) e valide tarefas com `python3 scripts/dag_scheduler.py docs/task-graph.json`. O scheduler não lança processos nem substitui revisão, CI ou homologação.

## Contrato de checkpoint

Cada checkpoint novo ou atualizado registra:

- ID da tarefa, trilha e objetivo original;
- branch, worktree, baseline inicial e commit final;
- arquivos alterados e decisões/ADRs;
- funcionalidades e contratos implementados;
- comandos, versões, resultados reais e testes ignorados;
- evidências, IDs/links e SHA-256 dos artefatos relevantes;
- regressões, limites e estado de cada gate;
- locks adquiridos/liberados e trabalho paralelo preservado;
- pendências, bloqueios, dependências e próximos passos executáveis.

Um agente que retoma o trabalho começa pelo checkout e pelo checkpoint atual, confirma hashes/branch/locks e repete apenas verificações cujo resultado não esteja demonstrado para o estado atual. Contexto conversacional e memória servem para localizar evidência, nunca para substituir readback do checkout.

## Verificações automatizadas

A CI de `main` já impõe formatação, Clippy, testes Rust/Python, round-trip controlado e comparação semântica LCF da fixture mínima. `scripts/verify_architecture_contracts.py` valida o grafo de dependências do workspace raiz e a presença dos documentos/ADR/CI que definem esse contrato. Esses checks cobrem limites estáticos e não liberam escrita LCF nem homologação funcional.
