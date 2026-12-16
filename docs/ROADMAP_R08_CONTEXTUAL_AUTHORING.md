# SGD Maker — R08: autoria contextual

**Estado geral:** `IN_PROGRESS`

**Baseline:** `main@1ae62615404415cd76fb0fff6db7b75edea5a220`

**Inventário R08.01:** concluído em 2026-12-16, com limites registrados

**R08.02:** `PARTIAL`; após reinício, a conexão QA expõe 23 ferramentas e Windows-1252 ligado à revisão-base. Versão ativa do plugin e política efetiva de aprovação seguem `UNVERIFIED`.

**R08.08:** `PENDING`; falta autoria natural no Desktop e uma localização de jogo confirmada para o cenário de mercador.

## Objetivo e limites

Permitir que o agente encontre o contexto necessário no projeto selecionado e
prepare propostas tipadas ligadas à identidade/revisão atuais. O RPG Maker 2003
continua sendo o editor e a referência funcional. O MCP normal continua
somente leitura; escrita continua restrita aos fluxos QA já existentes e a
cópias descartáveis explicitamente autorizadas. Este roadmap não libera
projetos reais.

## R08.01 — Inventário de capacidades

### Capacidades encontradas no código

O catálogo testado em `crates/mcp-server/src/main.rs` tem 18 ferramentas
read-only/stateful no modo normal, 19 com staging opt-in e 23 no processo QA
dedicado com staging e escrita. Os testes de catálogo enumeram exatamente os
nomes e contagens. As ferramentas cobrem inspeção/refresh/validação do projeto,
mapas, eventos, atores, recursos, switches e variáveis, consultas de
passabilidade, planejamento de NPC em memória, validação de propostas e preview.
O modo QA acrescenta staging, recovery, approval, apply e undo sob suas
restrições próprias.

O Agent Plugin do repositório está em `0.3.17`. A skill
`rm2k3-authoring` descreve consulta seletiva vinculada a `project_id` e
`project_revision`, citações por registro, tratamento de valores desconhecidos,
validação de drafts e limites distintos entre preview e operação transacional.
Os schemas versionados disponíveis são `proposal-v1`, `changeset-v1`,
`project-encoding-evidence-v1` e `encoding-serialization-v1`.

| Perfil/contrato | Evidência existente | Limite mantido |
| --- | --- | --- |
| Substituição de diálogo `20110` | Passou em cópia QA; preserva o comando inicial `10110`; existe staging e fluxo transacional tipado. | Uma linha/caso homologado; não cobre comandos arbitrários, faces ou entrada numérica. |
| NPC B04B | NPC novo de uma página, saudação, duas escolhas e um comando de fala em cada ramo; Test Play e Undo em QA. | Limite dos rótulos nativos e perfil funcional específico. |
| NPC B04A/B04C | Condições de páginas, switch e contador/comparação nos perfis documentados. | Não generaliza para outros comandos, combinações ou estado de runtime desconhecido. |
| NPC B04D | Rota cardinal determinística em um perfil de fixture; Test Play e Undo. | Não é simulação geral de obstáculos ou de interpreter. Evolução D05 fica futura. |
| R07-ENC | Windows-1252 comprovado para a identidade, revisão, versão/editor e operações descritos em `ROADMAP_R07_ENCODING.md`. | Evidência local vinculada à revisão exata; não é suporte global a Windows-1252/Unicode nem prova de carga no Desktop. |
| R08.05 — continuidade do encoding | Duas aplicações QA consecutivas foram inspecionadas por processo novo; a segunda usou `editor_runtime_evidence_continuity`, e os Undos oficiais em ordem inversa restauraram a revisão/hash-base. | A segunda saída teve readback liblcf, sem Test Play próprio. |

### Estado observado nesta sessão

As conexões read-only responderam com snapshot consistente:

| Conexão | Projeto | ID | Revisão | Snapshot | `text_encoding` |
| --- | --- | --- | --- | --- | --- |
| `sgd-maker` | `SegaMegaDriveMaker` | `sha256:8421dddcc9817a7f69faacb5a81cab548ef33273e5fcc00bd292f0b3259828f8` | `sha256:6c7a1305874810e979cfa9d32c58af46013d8b2b4648e6917242b9dbc896244e` | consistente | ativo: `effective=null`, `source=unverified` |
| `sgd-maker-r03-qa` | `SGD Maker QA Fixture` | `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab` | `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5` | consistente | ativo: Windows-1252, `editor_runtime_evidence`; continuidade de dois elos foi verificada e desfeita em ordem inversa |

Após o reinício confirmado, o host desta sessão oferece 16 ferramentas na
conexão normal e 23 na QA; `switch_usage` e `variable_usage` estão presentes na
QA. A conexão QA responde com o executável configurado, sem inodes removidos,
e `project_inspect` confirma identidade/revisão consistentes e
`text_encoding.effective=windows-1252`. A conexão normal também retorna o
objeto `text_encoding`, porém com `effective=null` e `source=unverified`, como
esperado sem evidência configurada para o projeto real. O `doctor` continua sem
acesso ao catálogo ou à política efetiva de aprovação do host.

O CLI instalou e habilitou o plugin local `0.3.17`; a lista de skills deste
contexto também expõe `rm2k3-authoring` a partir do cache `0.3.17`. Isso
confirma a versão da skill disponível nesta conversa. `project_inspect` da
conexão QA ativa confirma Windows-1252 e hash de evidência para a revisão-base;
a conexão normal não recebe essa autorização e continua `unverified`. A
política efetiva de aprovação do host ainda não é exposta por um mecanismo de
leitura suportado nesta sessão.

### Matriz de prontidão

| Requisito | Estado | Evidência/ação necessária |
| --- | --- | --- |
| Contratos e capacidades de código | `PASS` | Catálogo-fonte e testes do MCP; perfis acima. |
| Identidade/revisão do projeto normal | `PASS` nesta consulta | `project_inspect`; revisão expira quando os arquivos de entrada mudam. |
| Identidade/revisão da fixture QA | `PASS` nesta consulta | `project_inspect`; não autoriza nova operação. |
| Catálogo MCP conectado | `PASS` nesta consulta | Após reinício, o host desta sessão anuncia 23 ferramentas QA, incluindo `switch_usage` e `variable_usage`; os processos observados usam o binário configurado. |
| Plugin/skill Desktop atualizado | `PARTIAL` | O contexto atual expõe `rm2k3-authoring` do cache 0.3.17 e o CLI confirma o plugin instalado/habilitado nessa versão. Falta observar o fluxo de autoria na interface e confirmar a política efetiva de aprovação do host. |
| Encoding R07 no processo release independente QA | `PASS` nesta revisão | Perfil carregado e validado; nenhuma chamada transacional. |
| Encoding R07 na conexão QA ativa | `PASS` nesta revisão | `project_inspect` retornou Windows-1252, evidência `editor_runtime_evidence` e revisão-base exata. |
| Política de aprovação efetiva do host | `UNVERIFIED` | Exige confirmação suportada na conversa/host; TOML e annotations não bastam. |
| R08.06 — guards de revisão | `PARTIAL` | Probes QA rejeitaram contratos obsoletos sem criar bundle. Cinco regressões da Transaction Store cobrem mudanças após preview e recusa de Undo; duas regressões novas da fronteira worker/MCP cobrem snapshot externo obsoleto antes de stage e Undo sem tocar no LMU aplicado nem na edição externa. Falta homologação ponta a ponta desses cenários na conexão QA ativa. |
| Escrita no projeto real | `NOT_ALLOWED` | MCP normal permanece read-only. |
| R08.07 — apresentação de autoria | `PARTIAL` | Skill 0.3.17 mantém JSON dentro das ferramentas e especifica resumo legível dos drafts/preview/resultados; falta observar o comportamento numa solicitação real no Desktop. |

## R08.02 — Prontidão Desktop

Não declarar Desktop totalmente homologado só porque a configuração em disco aponta para
`target/release/sgd-maker-mcp`. O processo QA atualizado nesta sessão anuncia
23 ferramentas e retornou a evidência de encoding da revisão-base. O processo precisa anunciar os 18 nomes do
catálogo normal (ou o catálogo menor esperado quando explicitamente
configurado), incluir `switch_usage` e `variable_usage`, identificar o projeto
selecionado e responder com snapshot consistente. A versão do plugin precisa
ser observada na interface carregada. Para alegar encoding, `project_inspect`
precisa retornar encoding efetivo e hash não nulo, com origem
`editor_runtime_evidence` na revisão-base ou
`editor_runtime_evidence_continuity` acompanhada pela revisão-base e pelos IDs
da cadeia verificada.

O argumento de evidência foi adicionado somente à conexão QA dedicada e
validado em processo release independente. Após reinício confirmado por João,
a sessão passou a expor 23 ferramentas e `project_inspect` retornou
`text_encoding.effective=windows-1252` na revisão-base QA. O CLI confirma o
plugin 0.3.17 instalado, mas a versão ativa e a política de aprovação efetiva
permanecem não verificadas pelo doctor. Não é necessário repetir investigações
históricas sobre App Server/reload.

## R08.03 — Contexto seletivo

O projeto atualmente selecionado, `SegaMegaDriveMaker`, contém 2 entradas na
árvore de mapas: raiz e mapa 1 `MAP0001` (100×100); `map_read` retornou zero
eventos. A lista de personagens contém 14 registros. Consultas de atores e
recursos estão disponíveis, mas não é necessário enviar esses registros todos
ao modelo sem um pedido que os use.

Não há evidência de uma cidade ou de sua entrada nesse projeto. O cenário de
roadmap “mercador próximo à entrada da cidade” não autoriza inventar coordenada
ou ponto narrativo. Uma proposta desse tipo deve consultar o mapa relevante e
pedir esclarecimento sobre o local quando o projeto não oferecer essa
referência. Coordenadas e acesso só podem ser afirmados depois de leitura do
mapa, ocupação e passabilidade com origem explícita.

## R08.04–R08.08 — Próximos gates

1. Completar R08.02 confirmando a versão do plugin carregada e a política
   efetiva de aprovação; identidade, revisão, consistência, catálogo e encoding
   QA foram revalidados após reiniciar a conexão.
2. Executar uma proposta livre de NPC em contexto QA sem IDs ou coordenadas
   previamente preparados. Selecionar localização apenas com evidência; caso
   falte landmark, apresentar pergunta aberta. Validar draft e preview sem
   stage neste gate.
3. **Continuidade de encoding — PASS limitado.** [ADR 0017](adr/0017-encoding-evidence-continuity.md)
   descreve a reconstrução reversa read-only da revisão usando bytes
   `before.lmu`, manifesto, autorização, journal e hashes. O Project Core só
   aceita o contexto produzido pelo resolver; preview/staging carregam o hash
   original e um marcador específico. Testes de cadeia, elo ausente, edição
   externa e bundle adulterado passaram. Um apply/inspect/undo real no processo
   QA independente confirmou um elo e o `project_inspect` retornou
   `editor_runtime_evidence_continuity` com a transação verificada. A saída
   aplicada tinha hash idêntico à substituição de ALEX já homologada em Test
   Play no R07-ENC, portanto a evidência funcional foi reutilizada sem repetir
   o mesmo ensaio. R08.05.03 também comprovou duas aplicações consecutivas em
   revisões encadeadas, inspeção por processo novo e Undo oficial em ordem
   inversa até o hash-base. A segunda saída teve readback liblcf, mas não foi
   executada em Test Play.
4. **R08.06 — guards de revisão parcialmente exercitados em QA.**
   `proposal_validate` e `change_set_stage` na fixture descartável rejeitaram
   proposta/ChangeSet estruturalmente válidos com revisão obsoleta. O snapshot
   permaneceu igual e o staging ficou em 13 transações, sem bundle novo. Em
   2026-12-16, os testes focados
   `refuses_project_overlap_stale_source_and_tampered_artifacts`,
   `rejects_changes_to_other_project_files_since_preview` e
   `undo_refuses_external_project_changes_without_overwriting_them` passaram
   localmente (3/3). Duas regressões novas em `crates/mcp-server/src/main.rs`
   também passaram: `stage_worker_rejects_external_project_edit_after_snapshot_without_staging`
   e `undo_worker_rejects_external_project_edit_without_touching_applied_transaction`.
   A suíte completa passou (271 aprovados, 3 ignorados), além de rustfmt e
   Clippy. Ainda falta a homologação ponta a ponta desses cenários via MCP QA
   numa cópia descartável; nenhum deles autoriza escrita num projeto real.
5. **R08.07 — primeira versão da apresentação implementada na skill 0.3.17.**
   O draft JSON fica interno e o agente deve resumir solicitação, localização
   evidenciada, gráfico, comportamento, validações e preview, distinguindo
   proposta/readback/Test Play. Falta observar a resposta numa conversa Desktop
   com a nova versão carregada.
6. Reservar apply, Test Play e Undo integrados para um pedido explicitamente
   autorizado na cópia QA; essa homologação não equivale a Desktop funcional
   se tiver sido executada por MCP independente.

**Gate R08:** permanece aberto até uma solicitação natural livre atravessar
contexto, proposta, validação, preview e ciclo QA homologado no RPG Maker
original. Reportar separadamente catálogo/plugin Desktop, encoding, QA e
integração interna do editor.
