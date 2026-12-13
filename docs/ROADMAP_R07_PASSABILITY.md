# SGD Maker — R07-PASSABILITY

- **Prioridade:** P0
- **Estado:** IN_PROGRESS
- **Escopo:** análise de movimento, rota e posicionamento em modo somente leitura
- **Baseline R04-HARDEN:** `main@996e8df`
- **Baseline R07 desta evolução:** `main@dbe7262`
- **Baseline da validação gráfica:** `main@50e062c`
- **Baseline da comparação de camada/autotile:** `main@0685463`

## Ordem e dependências

R04-HARDEN foi implementada antes desta trilha (`9640aef`, `996e8df`). Sua reconciliação transacional e confirmações humanas continuam obrigatórias antes de qualquer expansão futura de escrita. R04 não é dependência do analisador read-only. R01-QA-FINAL está concluída no escopo registrado em `docs/QA_FIXTURE_R01.md`; os casos funcionais já observados são reutilizados sem repetir Test Play.

R07 reutiliza o snapshot e o parser do Project Core. Não cria outro parser, não grava LCF, não executa eventos e não habilita ChangeSet de NPC.

## Estado das fases

| Fase | Estado | Implementação e limite |
|---|---|---|
| PASS-01 — dados LMU/ChipSet | **IMPLEMENTED** | O snapshot compartilhado contém dimensões, `chipset_id`, `scroll_type`, camadas LMU e máscaras LDB (162 inferiores/144 superiores). Limites, comprimentos, IDs duplicados e bits fora do schema falham fechados. Os dados permanecem internos aos contratos antigos. |
| PASS-02 — terreno direcional | **PARTIAL** | Movimento combina origem/destino, direções e regra de camada superior/inferior, com blocos e exceções de autotile conhecidos. No Test Play foram confirmados passos leste/norte, bloqueio de evento same-layer, a passagem nos dois sentidos `(7,6)→(6,6)` e `(6,6)→(7,6)` em tile superior sem flag de passagem acima, passagem pela abertura do autotile inferior 4533 (ID 33, máscara 48) e bloqueio do autotile inferior 4541 (ID 41, máscara 48), além de bloqueios por camada superior em `(8,4)→(8,3)` e, a partir de `(11,5)`, inferior norte para `(11,4)` pelo tile 5092/máscara 0. A partir de `(10,5)`, uma tentativa norte para `(10,4)` também foi bloqueada pelo lower tile 3078/máscara 0; o caminho leste de `(11,5)` para `(12,5)` foi permitido. As amostras especiais concordaram com consultas MCP. A cobertura permanece amostral; dados e semânticas fora da tabela suportada retornam `UNKNOWN`. |
| PASS-03 — eventos dinâmicos | **PARTIAL** | Páginas são selecionadas por prioridade usando apenas switches e variáveis explicitamente fornecidos. No Test Play, ALEX bloqueou entrada com variável 100=0 e permitiu entrada com 100=1, em acordo com as consultas MCP. O evento `Basement` (mapa 2, `(12,4)`) foi lido como `touched`/`same`; tentar entrar nele a partir de `(12,5)` mostrou o prompt e a escolha “No” encerrou sem transferência. A consulta MCP retorna `UNKNOWN` (`event_trigger_effect_unmodeled`) para a aresta e a rota até o tile. Eventos touch não são simulados; estados ausentes, coordenadas desconhecidas, movimento e Auto Start/Parallel não neutros mantêm `UNKNOWN`. Não há VM de eventos. |
| PASS-04 — rota e posições | **PARTIAL** | BFS intramapa é limitado a 10.000 nós. Busca Manhattan tem raio máximo 4 e até 20 resultados. Cada posição informa ocupação, entrada por uma aresta conhecida e acesso de interação até um tile adjacente. Além da rota até tile adjacente a ALEX, uma consulta MCP com origem real `(10,6)` retornou o caminho `(10,6)→(11,6)→(11,5)→(12,5)` e `PASSABLE`; o jogador percorreu esse mesmo caminho no Test Play, após confirmar que o passo norte alternativo `(11,5)→(11,4)` era bloqueado. Essa posição adjacente também permitiu acionar o evento touch `Basement`; a busca candidata identificou o tile ocupado `(12,4)` como `BLOCKED`. Busca ampla de rotas, posições e eventos ainda requer cobertura adicional. Quando a rota fica inconclusiva, a resposta traz até 16 exemplos das arestas desconhecidas observadas, com direção, regra de terreno e diagnósticos de evento limitados; isso explica a incerteza, mas não elimina o gate de cobertura. |
| PASS-05 — MCP e proposta | **IMPLEMENTED (read-only)** | `map_passability` aceita movimento, rota e candidatos com schema e validação Rust. `proposal_validate` acrescenta diagnóstico consultivo para posição NPC sem alterar `data.valid`. A criação executável de NPC continua indisponível. |
| PASS-06 — homologação | **PARTIAL** | Além das amostras anteriores, Test Play real no clone R01 confirmou movimento leste/norte, bloqueio dinâmico de ALEX com variável 100=0, entrada na página 2 com variável 100=1, chegada ao tile adjacente da rota MCP, passagens em `(7,6)→(6,6)` e `(6,6)→(7,6)`, abertura de autotile em `(10,8)→(10,9)`, bloqueios em `(8,4)→(8,3)`, `(5,9)→(4,9)` e `(10,5)→(10,4)`, e o contraste no mesmo ponto `(11,5)`: norte bloqueado e leste permitido; também foi ativado o `Basement` por toque a partir do tile adjacente. No último bloqueio, variável 100=1 permitiu chegar a ALEX em `(10,5)`, mas o jogador permaneceu no mesmo tile ao tentar norte; MCP identificou lower tile 3078/máscara 0. A rota MCP `(10,6)→(12,5)` retornou exatamente o caminho observado no jogo; o evento permaneceu `UNKNOWN` para análise de movimento e não foi simulado. Uma conversa Codex Desktop atualizada chamou `project_inspect`, `map_list`, `map_read` e `map_passability` no projeto original, com snapshot consistente e revisão estável; `(0,0)→(1,0)` retornou `BLOCKED` por `lower_layer_direction_block`, sem comparação visual no editor. A integração Desktop com dados reais está comprovada, mas as regras e a cobertura geral permanecem parciais. |

## Contratos de consulta

`map_passability` mantém o mesmo envelope versionado, identidade/revisão do projeto, timeout e limite MCP de resposta.

- `mode=move`: recebe `from` e `to` adjacentes.
- `mode=route`: recebe `start`, `goal` e, opcionalmente, `max_nodes` e até 32 `hypothetical_blocked_positions`.
- `mode=candidates`: recebe `center`, raio Manhattan de 0–4, limite de 1–20, estado runtime explícito e origem opcional do jogador.
- Coordenadas são zero-based. Switches/variáveis não enviados são desconhecidos; ausência não significa `false` ou zero.
- Candidatos bloqueados são relatados separadamente para expor ocupação ou entrada incompatível. Posições aprovadas como candidatas precisam ter ocupação livre, uma entrada conhecida e, quando solicitada, acesso confirmado a um tile adjacente.
- `PASSABLE` requer evidência de todos os critérios consultados. `BLOCKED` exige uma regra identificada. Dados insuficientes, estados ambíguos, arestas desconhecidas e buscas truncadas permanecem `UNKNOWN`.
- Respostas `route` mantêm `unknown_edges_seen` e incluem no máximo 16 `unknown_edge_examples`; cada exemplo contém origem, destino, direção e motivo resumido. Diagnósticos de evento por exemplo são limitados a quatro, e os campos `unknown_edge_examples_truncated` e `diagnostics_truncated` informam amostras cortadas. Os exemplos descrevem arestas observadas durante o BFS; não provam conectividade nem impossibilidade.
- `proposal_validate.data.passability_diagnostic` roda somente para NPC com identidade/revisão correntes. O diagnóstico é consultivo (`affects_structural_validity=false`); `data.valid` segue dependendo apenas do schema e contexto. A proposta não contém origem do jogador, portanto esse diagnóstico não afirma acesso ao ponto de interação.
- Uma consulta explícita de acesso deve fornecer uma origem real do mesmo mapa. A ferramenta simula a posição proposta como bloqueada e procura caminho até uma casa adjacente; não exige caminhar sobre o NPC.
- Não há acesso por caminho em argumentos, escrita LCF, mudança de projeto, execução de shell, execução de comandos de evento nem transferência de mapa. Veículos, saltos, loops não homologados e rotas entre mapas estão fora do escopo.

## Evidência desta evolução

O MCP release foi testado por cliente JSON-RPC stdio contra o clone operacional R01 existente. O smoke confirmou o catálogo de 15 ferramentas e snapshot consistente, repetiu as quatro amostras já observadas — piso `(10,6)→(10,7)` `PASSABLE`, ALEX com variável 100=0 `BLOCKED`, ALEX com 100=1 `PASSABLE`, parede oeste `BLOCKED` — e consultou candidatos em Brian's House.

A busca sem origem selecionou `(10,6)` como coordenada livre com entrada conhecida; o resultado geral permaneceu `UNKNOWN` porque acesso de interação requer uma origem. Uma rota `(10,6)→(10,7)` com `(10,7)` hipoteticamente ocupado retornou `BLOCKED`; uma consulta de candidato em `(10,7)` com origem `(10,6)` retornou acesso `PASSABLE` até um tile adjacente e manteve o próprio candidato bloqueado durante a rota. `proposal_validate` retornou `valid=true`; `passability_diagnostic.status=UNKNOWN`, `scope=advisory` e `affects_structural_validity=false`. A razão de acesso foi `player_origin_required`; nenhum caminho de interação foi inventado. O preview de diálogo executado pelo mesmo smoke retornou `write_applied=false` e `staging_status=not_staged`.

Inventário completo pré/pós do projeto original (7 arquivos) e do clone (47 arquivos) teve fingerprints idênticos. O smoke também confirmou o hash do LMU de origem inalterado. Nenhum projeto foi salvo nem aplicado.

### Validação gráfica R07 — 2026-12-13

No RPG Maker 2003 da Steam, executado com Wine 10.0 do sistema no Xephyr `:100` (1280×900, Xauthority privada e TCP desabilitado), foi aberto somente o clone operacional R01 existente. O prefixo Proton foi uma cópia temporária; o prefixo Steam original não foi usado. No Test Play, o jogador moveu-se uma casa para leste e uma para norte. O evento ALEX bloqueou a casa `(10,5)` com variável 100=0; pelo menu F9, a variável de runtime foi alterada para 1, e a página condicional seguinte permitiu entrar na casa. O estado de runtime foi descartado ao fechar o jogo; nenhum arquivo do projeto foi salvo.

Uma consulta de rota MCP de `(13,7)` até `(10,6)`, com `(10,5)` hipoteticamente bloqueada para representar ALEX, retornou `PASSABLE` e o jogador percorreu o mesmo caminho até o tile adjacente `(10,6)` no Test Play. Consultas adicionais retornaram `PASSABLE` para `(7,6)→(6,6)` sob a regra de camada superior sem flag de passagem superior e para `(10,8)→(10,9)` pela abertura de autotile inferior. Essas duas regras ainda não foram comparadas visualmente no editor; não contam como homologação de terreno.

O editor e o Test Play foram encerrados. Os manifestos SHA-256 finais coincidiram integralmente: fixture-base 47/47, clone operacional 47/47, clone de transação R03 48/48 e projeto original 7/7, sem symlinks, arquivos adicionais/ausentes ou divergências. As capturas e registros MCP/GUI estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-passability-2026-12-13/`; os arquivos de projeto e assets não foram versionados. Uma varredura ampla de 440 arestas foi interrompida após 1m39s por custo de consultas sequenciais; foram feitas consultas focadas em seu lugar.

Em uma continuação direcionada, o mapa `Brian's House` (ID 2) foi aberto sem salvar no editor e executado no Test Play. Partindo do início conhecido `(10,6)`, quatro passos a oeste alcançaram `(6,6)`, incluindo a aresta `(7,6)→(6,6)` sobre upper tile `10099` sem flag de passagem acima; o jogo permitiu o movimento, em acordo com `PASSABLE` do MCP. A partir de `(6,6)`, um passo à direita chegou a `(7,6)`; a captura mostra deslocamento de um tile e a consulta MCP também retornou `PASSABLE` por `upper_layer_allows_direction_without_above_flag`. Partindo novamente de `(10,6)`, três passos ao sul alcançaram `(10,9)` pela abertura de lower autotile `4533` (ID 33, mask 48); o jogo também permitiu o movimento, em acordo com a regra `lower_wall_autotile_opening`. O Test Play e o editor foram fechados sem salvar. Comparação SHA-256 após o ensaio: fixture-base 47/47, clone operacional 47/47, raiz de transação R03 48/48 e projeto original 7/7, todos iguais ao manifesto imediatamente anterior, sem symlinks ou arquivos extras/ausentes. Capturas e hashes estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-layer-validation-2026-12-13/layer-validation-results.json`.

O reteste direcionado do bloqueio de camada superior em `(8,4)→(8,3)` confirmou `BLOCKED` no MCP release (upper tile `10131`, máscara `0`) e no Test Play. O mapa 2 tem 19 eventos e nenhum evento na coordenada de destino. A sequência controlada desde o início LMT `(10,6)` chegou a `(8,4)`; uma tentativa adicional para cima manteve o personagem no mesmo tile nas capturas `restart-step-up2.png` e `restart-upper-block-attempt.png`. Assim, a diferença inicialmente suspeitada ao rever a imagem foi uma leitura incorreta da captura; não foi encontrada discrepância do algoritmo nesse caso. A consulta MCP foi feita por stdio local somente leitura porque o transporte da conexão MCP QA Desktop estava fechado; ela não substitui a evidência Desktop já registrada para o projeto original. O registro `r07-upper-block-retake.json`, as capturas e a consulta estruturada estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-additional-2026-12-13/`.

Depois de fechar Test Play e editor normalmente e parar o Xephyr gerenciado, os hashes coincidiram com o preflight: clone operacional 47/47 e projeto original 7/7, sem symlinks, inclusões, remoções ou divergências.

## Gates ainda pendentes

1. **Integração Codex Desktop: comprovada.** Após reciclar os processos MCP obsoletos, uma conversa Desktop nova carregou o release atual (15 ferramentas) e consultou o projeto original de modo somente leitura. A consulta usou identidade/revisão consistentes e chamou `map_passability`. O MCP QA com escopo da fixture não apareceu nessa conversa; a evidência Desktop atual é do projeto original, não da fixture.
2. Homologar no RPG Maker direções adicionais, combinações de prioridade entre camadas e outras classes de autotile. O par de lower autotiles 4533/ID 33 (abertura permitida) e 4541/ID 41 (parede sólida bloqueada), ambos com máscara 48, foi confirmado no Test Play; outras formas, máscaras e prioridades continuam pendentes. O contraste de camada inferior `(11,5)→(11,4)` bloqueado / `(11,5)→(12,5)` permitido acrescenta uma amostra; não substitui cobertura de outras máscaras, prioridades e tiles. As amostras de camada superior também não constituem cobertura geral.
3. Ampliar a evidência de rotas e posições com origens reais e eventos representativos. A rota até o tile adjacente ao evento touch `Basement` foi percorrida, e o prompt foi confirmado no Test Play; a análise da aresta de toque continua `UNKNOWN` porque efeitos do evento não são simulados. Buscas de posições e cenários de evento ainda não são exaustivas.
4. Preservar `UNKNOWN` em qualquer discrepância ou limitação. ChangeSet de NPC continua bloqueado até análise e gates próprios de autoria.

R07 permanece **IN_PROGRESS** porque a evidência diferencial de terreno, camadas, prioridades, autotiles, rotas e eventos ainda é parcial. A integração Desktop está comprovada, mas a consulta no projeto original não substitui os casos de referência da fixture. Depois da conclusão dessa fase, a próxima evolução prevista é R07-B01 — criação tipada de NPC do zero; ela não faz parte deste trabalho.

### Validação de evento touch — 2026-12-13

- Baseline `main@46f3423`; somente o clone operacional R01 foi aberto. O evento `Basement` (ID 18, `(12,4)`) tem trigger `touched`, prioridade `same`, uma pergunta e uma escolha que transfere ao Basement se aceita.
- O MCP release identificou o evento na revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`. A rota de `(10,6)` até o tile adjacente `(12,5)` retornou `PASSABLE` com o caminho conhecido; o tile do evento foi `BLOCKED` como posição candidata ocupada. A aresta de entrada e a rota ao tile do evento permaneceram `UNKNOWN` por `event_trigger_effect_unmodeled`.
- No RPG Maker 2003 Steam via Wine 10.0 em Xephyr `:100`, o jogador percorreu `(10,6)→(11,6)→(11,5)→(12,5)`. A tentativa ao norte ativou o prompt “Do you want to go down the basement?”. Foi escolhida a opção “No”, que encerrou o evento sem transferir de mapa.
- Nenhum arquivo foi salvo. O clone (47 arquivos) e o projeto original (7 arquivos) coincidiram com os hashes preflight, sem symlinks. Editor, Test Play, Xephyr e Openbox foram encerrados; as evidências estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-touch-event-2026-12-13/`.


### Validação de autotile de parede sólido — 2026-12-13

- Baseline `main@ac04f40`; foi usado somente o clone operacional R01. O projeto original não foi aberto. No mapa `Brian's House` (ID 2), a tentativa de mover de `(5,9)` para `(4,9)` foi escolhida sem evento em origem ou destino.
- A consulta MCP na revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb` retornou `BLOCKED` por `lower_layer_direction_block`: tile inferior `4541`, autotile ID 41, máscara 48; a origem usa o autotile `4533`, ID 33, cuja abertura correspondente retorna `PASSABLE` por `lower_wall_autotile_opening`.
- No RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 em Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado), o caminho MCP `PASSABLE` levou o jogador de `(10,6)` até `(5,9)`. A tentativa para oeste em direção a `(4,9)` manteve o personagem em `(5,9)`, em acordo com `BLOCKED`. O projeto não foi salvo.
- Preflight/postflight: clone 47/47 e projeto original 7/7 iguais, sem symlinks. Editor, Test Play, Xephyr e Openbox foram encerrados. `gui-results.json`, capturas e consultas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-autotile-wallblock-2026-12-13/`.
- Foi acrescentado teste unitário que fixa o contraste esperado entre os autotiles 33 e 41. Essa amostra não cobre as demais formas, direções, prioridades nem os casos desconhecidos; PASS-02/PASS-06 e R07 permanecem parciais/`IN_PROGRESS`.


### Diagnóstico de arestas desconhecidas em rotas — 2026-12-13

- Baseline `main@e2f3d8b`; consulta somente leitura ao clone R01, projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`, snapshot consistente.
- A rota do início `(10,6)` até `(5,1)` com variável 100=1 permaneceu `UNKNOWN`. A reconstrução por consultas de movimento encontrou exatamente duas arestas não resolvidas, ambas de entrada no evento touch `Basement` (ID 18, `(12,4)`): `(12,5)→(12,4)` para cima e `(13,4)→(12,4)` para a esquerda. Ambas indicam `event_trigger_effect_unmodeled`; a ferramenta não executa o evento nem infere uma rota através dele.
- Um movimento local `(5,1)→(4,1)` foi `PASSABLE` sobre o lower autotile ID 35, mas não foi confirmado um caminho conhecido até essa origem. Esse resultado local não é tratado como prova de acessibilidade nem substitui Test Play.
- A resposta route agora expõe até 16 `unknown_edge_examples` com coordenadas, direção, causa de terreno/evento e limites explícitos de amostragem. O status e a semântica de `UNKNOWN` permanecem inalterados. Evidência MCP em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-route-unknown-diagnostics-2026-12-13/route-query.json`; os hashes de entrada do clone coincidiram antes/depois.

### Bloqueio por lower mask zero — 2026-12-13

- Baseline `main@0c3a0e0`; foi reutilizado somente o clone operacional R01 no mapa `Brian's House` (ID 2). Projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb` e `snapshot_consistent=true`.
- Com variável de runtime 100=1, MCP release respondeu `PASSABLE` para `(10,6)→(10,5)` e `BLOCKED` para `(10,5)→(10,4)`. A segunda aresta aponta para cima, sem colisão de evento necessária; destino lower tile 3078, `lower_mask=0`, regra `lower_layer_direction_block`.
- No Test Play do RPG Maker 2003 Steam 1.1.2.1, via Wine 10.0 no Xephyr `:100`, F9 confirmou `100:EVENT_TRIGGER=1`; o jogador entrou no tile de ALEX `(10,5)` e permaneceu nele ao tentar avançar para `(10,4)`. As posições visuais antes/depois são `step-up-into-alex.png` e `step-up-blocked-target.png`; `gui-results.json` registra a comparação do sprite. O MCP smoke release também repetiu as quatro amostras R01 esperadas com `write_applied=false`.
- Depois de fechar editor e Test Play e encerrar o display gerenciado, o inventário completo coincidiu com o preflight: clone 47/47 e projeto original 7/7, sem alterações, symlinks, inclusões ou remoções. Consultas, capturas e manifestos ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-lower-mask-zero-2026-12-13/`.
- Este é mais um caso diferencial, não cobertura geral: PASS-02/PASS-06 seguem `PARTIAL` e R07 permanece `IN_PROGRESS`.
