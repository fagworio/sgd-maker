# SGD Maker — R08: autoria contextual

**Estado geral:** `PARTIAL`; autoria contextual e ciclo QA desta solicitação passaram. Política efetiva de aprovação do Codex Desktop: `HOST_APPROVAL_UNVERIFIED`.

**Baseline da retomada:** `main@796057f998247c1d4a45c20948d656c7e5fb74f5`

**Inventário R08.01:** concluído em 2026-12-16, com limites registrados

**R08.02:** `PARTIAL`; a conexão QA ativa expõe 23 ferramentas e Windows-1252 ligado à revisão-base. A skill 0.3.17 está disponível nesta conversa; a política efetiva de aprovação segue `HOST_APPROVAL_UNVERIFIED`.

**R08.04:** `PASS` para a localização contextual consultada na fixture QA.

**R08.05:** `PASS` limitado; a continuidade de encoding já está implementada e homologada conforme ADR 0017.

**R08.06:** `PASS` nos dois cenários de revisão desta execução, em clones descartáveis separados, pelo cliente MCP release QA.

**R08.07–R08.08:** `PASS` para a solicitação natural desta conversa Desktop e o perfil funcional testado; política efetiva do host permanece `UNVERIFIED`.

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

## R08.04–R08.08 — Resultado da retomada de 2026-12-16

### Contexto e autoria contextual

A solicitação natural foi “Crie um mercador próximo à posição inicial do
jogador. Utilize um personagem gráfico existente, com uma saudação e duas
opções de diálogo: conhecer a cidade ou encerrar a conversa.” O `project_inspect`
release acrescentado nesta retomada lê o início do jogador de LMT e validou
`Brian's House`, mapa 2, coordenadas `(10,6)`. O catálogo conectado QA tinha 23
ferramentas. `map_passability` e `npc_candidate_plan` consultados na mesma
revisão identificaram `(10,7)` como posição livre e alcançável para interação
desde `(10,6)`, gráfico existente `Actor1`, índice 0 e próximo ID 20. O mapa
continha 19 eventos antes da proposta.

O draft foi produzido após essas consultas e validado; o preview planejou
`event.npc.create`, `preservation_verified=true`, `write_applied=false` e
`staging_status=not_staged`. A fala foi `Olá, viajante! Deseja conhecer a
cidade?`, com opções `Conhecer cidade` e `Encerrar`; as respostas foram
`Ainda não tenho novidades sobre a cidade.` e `Até logo, viajante!`. Não foram
inventados nomes, pontos ou informações de uma cidade. A leitura LCF e o perfil
version-bound confirmaram Windows-1252 para a revisão QA-base.

### Ciclo funcional R08.08

- Transação: `tx-cc4f9e9f3b59416fd790f85a`, raiz da fixture QA descartável já
autorizada. Staging, autorização `qa_automatic`, apply atômico, backup,
readback e Test Play foram concluídos pelo fluxo oficial. `Map0002.lmu` passou
do hash original `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`
para `sha256:f19a0635b6389e04aefacae9dd453633f76717d935b4d7fcff2a11550ec21c30`;
o Undo restaurou o hash original e deixou o journal `undone`. Isso não cria
recibo de aprovação humana nem comprova a política efetiva do host.
- Readback viu evento 20 com gráfico, posição, camada, movimento, trigger,
saudação, duas escolhas e ambos os ramos. O Test Play do RPG Maker 2003
original, Wine 10.0 em Xephyr `:100`, mostrou os acentos e as duas respostas.
Capturas fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/r08-merchant-20261216/`
(`02-greeting.png`, `03-city-choice.png`, `05-exit-choice.png`,
`06-exit-branch.png`).
- `change_set_undo` oficial retornou `undone`; a raiz voltou à revisão inicial
`sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`,
snapshot consistente, 36 eventos no projeto e evento 20 ausente. Os sete
arquivos do projeto original Steam coincidiram com o manifesto inicial.

### R08.06 — alteração externa e proteção de revisão

Dois clones QA independentes foram criados sob
`experiments/r08-revision-guards-20261216/`. Tentou-se salvar uma alteração
pela interface original no Xephyr; o editor não marcou o mapa como alterado e
os hashes permaneceram intactos, portanto essa tentativa não foi tratada como
edição externa. Para manter a prova reproduzível, a alteração controlada foi
produzida com `lcf2xml`/liblcf 0.8.1 em diretórios temporários: o título de um
ator foi alterado, o LDB convertido de volta e relido com liblcf, copiando o
resultado somente para cada clone.

- **Cenário A — proposta obsoleta:** draft/preview na revisão
`sha256:0a691095…`; após a alteração LDB, o refresh encontrou
`sha256:fc201b4a…`. A chamada de staging respondeu com `valid=false` e
`project_revision_mismatch`; o inventário do staging não mudou e nenhum bundle
novo foi criado. Uma proposta nova na revisão atual validou e o preview ficou
`not_staged`. O inventário conserva um bundle de probe anterior feito após um
save sem alteração real; ele foi preservado e não conta como resultado deste
gate.
- **Cenário B — Undo conflitante:** transação QA
`tx-06162ce378299baf3ba465f0` foi staged e aplicada em outro clone. Depois de
uma alteração externa válida no LDB, `change_set_undo` recusou com
`project_revision_changed`. O hash aplicado de `Map0002.lmu` permaneceu
`sha256:18f7f53e…`; o evento 20 continua no mapa, a edição externa
`Survivor QA B` foi preservada e `journal.json` continua `applied`. Os
artefatos conflitantes foram mantidos, sem recovery, replay ou Undo forçado.

### Estado do host e início independente de R09

A skill `rm2k3-authoring` 0.3.17 está disponível nesta conversa e a solicitação
foi conduzida nesta sessão Codex Desktop com contexto MCP. As operações
mutáveis usaram o cliente MCP QA release configurado para `QA_AUTOMATIC`.
Nenhum mecanismo suportado nesta execução expôs a política de aprovação
efetivamente carregada pelo Desktop; `HOST_APPROVAL_UNVERIFIED` permanece. A
homologação por MCP release não é apresentada como prova dessa política nem
como execução transacional pelo processo Desktop.

R09 depende de R08 para fluxo integrado. Como atividade independente permitida,
iniciou-se somente o inventário read-only: a busca no workspace não encontrou
módulo de memória narrativa de projeto; o roadmap R09 já define indexação
derivada, revisão/IDs, isolamento entre projetos e invalidação após mudanças.
Implementação e persistência continuam pendentes até resolver o gate R08 do
host. Não foi criada memória narrativa nem índice.

**Gate geral R08:** `PARTIAL` unicamente porque a política efetiva de aprovação
do host não foi verificável por interface suportada nesta sessão. R08.04,
R08.06, R08.07 e R08.08 passaram nos limites descritos; R08.05 já estava
implementada. Escrita em projetos reais permanece proibida.
