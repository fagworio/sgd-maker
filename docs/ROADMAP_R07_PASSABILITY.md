# SGD Maker — R07-PASSABILITY

- **Prioridade:** P0
- **Estado:** MVP finito **CONCLUÍDO**; compatibilidade estendida **IN_PROGRESS**
- **Escopo:** análise de movimento, rota e posicionamento em modo somente leitura
- **Baseline R04-HARDEN:** `main@996e8df`
- **Baseline R07 desta evolução:** `main@dbe7262`
- **Baseline da validação gráfica:** `main@50e062c`
- **Baseline da comparação de camada/autotile:** `main@0685463`
- **Baseline da amostra autotile ID 37:** `main@1cc2394`
- **Baseline da amostra autotile ID 39:** `main@1db80bb`

## Ordem e dependências

R04-HARDEN foi implementada antes desta trilha (`9640aef`, `996e8df`) e recebeu testes adicionais de interrupção real de subprocessos: approval/journal, apply e undo são encerrados em oito pontos e recovery é exercitado pelo dispatcher MCP. A reconciliação transacional continua obrigatória antes de qualquer expansão futura de escrita. No modo manual, approval/apply/undo/recovery requerem confirmação humana; a exceção `QA_AUTOMATIC` é limitada à conexão e às cópias descartáveis do ADR 0011. R04 não é dependência do analisador read-only. R01-QA-FINAL está concluída no escopo registrado em `docs/QA_FIXTURE_R01.md`; os casos funcionais já observados são reutilizados sem repetir Test Play.

R07 reutiliza o snapshot e o parser do Project Core. Não cria outro parser nem executa eventos. O preview de NPC é somente em memória. A extensão transacional experimental para `event.npc.create` é acompanhada por gates próprios; ela não habilita a conexão MCP normal nem projetos reais.

## Estado atual e gates do MVP — 2026-12-14

- **MVP analítico finito:** concluído para as regras, cenários e evidências explicitamente inventariados neste roadmap. O registro histórico de QA Runner examinou 3.390 arestas: 2.258 comparações conclusivas, zero divergências e 1.132 `UNKNOWN`. A única alteração de regra após essa medição foi a classificação neutra do comando visual 11110 do evento paralelo no mapa `Basement`; não houve retotalização nem varredura repetida. Esses totais não alegam cobertura integral.
- **Basement:** evento `MgicCircle` (mapa 1, evento 3), página incondicional, trigger `parallel`, movimento estacionário e camada `below`. O conjunto comprovado não altera movimento, posição, switches/variáveis, seleção de página nem colisão same-layer; a regra neutra aceita somente o comando adicional 11110. Eventos com efeitos não modelados continuam `UNKNOWN`.
- **QA Runner:** execução do helper, comparação parcial/conclusiva e homologação no RPG Maker são estados distintos. Destinos protegidos são recusados; EasyRPG continua opcional e não substitui Test Play do motor original.
- **R07-B01:** o candidato tipado em memória está implementado no Project Core e na ferramenta read-only `npc_candidate_plan`. Na fixture existente, mapa 2, `(8,6)` desde `(10,6)` teve ocupação, entrada e acesso adjacente conhecidos; os 19 eventos preexistentes e hashes dos arquivos permaneceram iguais. O candidato sem comandos não persiste NPC nem habilita staging/apply/undo.
- **Preview binário R07-B01:** o ChangeSet tipado `event.npc.create` liga `append_npc_event` ao candidato recalculado para o mesmo projeto/revisão. O contrato exige ID/nome/posição/layer/origem/runtime state/charset/fala iguais entre proposta e operação; os critérios de passabilidade e hashes de eventos também precisam continuar válidos. `change_set_preview` devolve apenas hashes e diff limitado; buffers LCF ficam na memória. Testes sintéticos cobrem vínculo de campos e rejeições; o parser de runtime state aceita IDs positivos JSON e rejeita chaves inválidas/duplicadas.
- **Integração Codex Desktop:** após reiniciar o app e atualizar o plugin local para 0.3.5, uma conversa nova anunciou `npc_candidate_plan` no catálogo de 16 ferramentas. `project_inspect`/`map_list` e uma chamada real da ferramenta usaram a conexão escopada ao projeto original `SegaMegaDriveMaker` (mapa 1, 100×100). A chamada de prova em `(0,0)` foi rejeitada com `npc_position_not_verified` / “A posição candidata está bloqueada”; nenhum arquivo foi alterado. Isso verifica chamada e recusa conservadora no Desktop, mas não homologa candidato positivo nele. O smoke release positivo continua sendo na fixture QA e confirma 19 eventos/hashes preservados.
- **Pendências reais:** a conexão MCP do Desktop nesta conversa segue `Transport closed` e o catálogo publicado ao cliente é antigo; ainda não há chamada positiva do preview por uma conversa atualizada. O ciclo stage/approval/apply/undo do NPC ainda não foi executado no MCP. A página gerada precisa de readback pelo RPG Maker e Test Play em cópia descartável; o usuário deve revisar a fala e fornecer confirmação MCP individual para cada operação mutável. A homologação visual de interação permanece em R07-B03. Cobertura integral de terreno, runtime, eventos e mapas pertence a **R07-PASSABILITY-EXTENDED** e não bloqueia o fechamento do MVP analítico.

### Atualização R07-B01/B02 — 2026-12-14

- **R07-B02 no código:** MCP e Transaction Store agora permitem `event.npc.create` em staging, approval, apply, undo e recovery direcionado, além da substituição de diálogo existente. Operações desconhecidas e clonagem de template continuam rejeitadas. Testes sintéticos cobrem o contexto de aprovação staged, o ciclo apply/undo por hashes e a rejeição antes de criar artefatos de staging. Nenhuma transação QA real foi iniciada.
- **Smoke local read-only:** processo MCP release iniciado apenas com `--project` para a cópia QA R03; `project_inspect` e `project_validate` retornaram snapshot consistente e sem diagnósticos. Mapa 1 `Basement` tem 20×15 e eventos até ID 11; evento 11 `Guardião QA` usa `People2` índice 7. `npc_candidate_plan` para ID 12 em `(12,4)`, origem explícita `(11,4)`, retornou ocupação/entrada/acesso adjacente `PASSABLE`, alcançável a partir de `(12,5)`, preservando os 11 eventos. `proposal_validate` retornou draft válido; seu diagnóstico sem origem permaneceu `UNKNOWN`. `change_set_preview` para `Ola, viajante! Quer ver minhas mercadorias?` retornou `write_applied=false`, `staging_status=not_staged`, preservação verificada e hashes before `sha256:e7c5fe03…750caf04` / after `sha256:b52ca8ae…c19a29`. A variante com acentos foi bloqueada porque o MCP não comprovou encoding declarado. Nenhum bundle foi staged e nenhum arquivo do projeto foi alterado.
- **Origem verificada:** o evento 18 de Brian’s House usa o comando `10810` com parâmetros `1 11 4 3`; o catálogo de comandos do DynRPG identifica `10810` como `EVCMD_TELEPORT` ([referência](https://rpg-maker.cherrytree.at/dynrpg/namespace_r_p_g.html)). O destino confirma mapa 1 e origem `(11,4)` adotada na análise.
- **Limite:** a adequação visual de `People2` índice 7, a fala final, a leitura pelo editor, interação por ação, approval humana, apply, undo e Test Play posterior permanecem gates separados. O change set em memória não equivale a NPC persistido nem a PASS funcional.

## Estado das fases

| Fase | Estado | Implementação e limite |
|---|---|---|
| PASS-01 — dados LMU/ChipSet | **IMPLEMENTED** | O snapshot compartilhado contém dimensões, `chipset_id`, `scroll_type`, camadas LMU e máscaras LDB (162 inferiores/144 superiores). Limites, comprimentos, IDs duplicados e bits fora do schema falham fechados. Os dados permanecem internos aos contratos antigos. |
| PASS-02 — terreno direcional | **PARTIAL** | Movimento combina origem/destino, direções e regra de camada superior/inferior, com blocos e exceções de autotile conhecidos. No Test Play foram confirmados passos leste/norte, bloqueio de evento same-layer, a passagem nos dois sentidos `(7,6)→(6,6)` e `(6,6)→(7,6)` em tile superior sem flag de passagem acima, passagem e retorno pela abertura do autotile inferior 4533 (ID 33, máscara 48) em `(10,8)↔(10,9)`, e bloqueio do autotile inferior 4541 (ID 41, máscara 48). Nesta evolução, o Test Play também confirmou `(5,1)→(4,1)→(5,1)` sobre os autotiles inferiores ID 35/33, ambos com máscara 48, além de bloqueios por camada superior em `(8,4)→(8,3)` e, a partir de `(11,5)`, inferior norte para `(11,4)` pelo tile 5092/máscara 0. A partir de `(10,5)`, uma tentativa norte para `(10,4)` também foi bloqueada pelo lower tile 3078/máscara 0; o caminho leste de `(11,5)` para `(12,5)` foi permitido. As amostras especiais concordaram com consultas MCP. Em 2026-12-14, Test Play confirmou ambos os eixos numa cópia com `scroll_type=3`; MCP também retornou `PASSABLE` nas quatro travessias. Na mesma data, `(18,9)→(17,9)` foi bloqueado no RPG Maker e no MCP pelo lower autotile ID 39, tile 4539, máscara 48; os controles `(18,9)→(18,8)→(18,9)` passaram. Em outra cópia, Test Play e MCP confirmaram `(6,1)→(5,1)` sobre lower autotile ID 43/tile 4143 e `(5,1)→(6,1)` sobre ID 45/tile 4145, ambos com máscara 15. Em 2026-12-14, outra cópia confirmou `(10,4)→(9,4)→(10,4)` no mapa 3: o tile 4120/autotile ID 20/máscara 15 permitiu entrada e saída, em concordância com o Test Play. Em nova cópia descartável, Test Play iniciou no mapa 3 em `(5,8)`, bloqueou Down para `(5,9)` sobre lower autotile ID 22/tile 4172/máscara 0 e permitiu Right até `(6,8)` sobre ID 39/tile 4139/máscara 15; o MCP read-only concordou em snapshot consistente. O teste `lower_autotile_22_with_zero_mask_blocks_entry` fixa essa regra genérica por máscara no Project Core. O teste `move_from_zero_mask_autotile_is_blocked_when_destination_allows_direction` cobre a aresta de saída: origem ID 22/máscara 0 bloqueia, com destino ID 43/máscara 15 permitindo Up. A cobertura permanece amostral; dados e semânticas fora da tabela suportada retornam `UNKNOWN`. |
| PASS-03 — eventos dinâmicos | **PARTIAL** | Páginas são selecionadas por prioridade usando switches, variáveis, posse de itens e presença de atores somente quando esses estados são explicitamente fornecidos. No Test Play, ALEX bloqueou entrada com variável 100=0 e permitiu entrada com 100=1; com 100=2 voltou a bloquear, em acordo com a página 2, cuja condição é variável 100 igual a 1, e com as consultas MCP. Sem variável 100 informada, o resultado continua `UNKNOWN`. Testes sintéticos cobrem os seis comparadores, itens/atores presentes e ausentes, conjunção de switches, prioridade e referências incompletas; código de operador desconhecido, estado omitido e condições `timer`/`timer2` sem suporte continuam `UNKNOWN`. As regressões de timer também garantem que uma página superior indeterminada não caia para uma página inferior incondicional. Em 2026-12-14, uma cópia descartável condicionou a página 1 de ALEX à presença do ator Brian (ID 1): MCP classificou a aresta `(10,6)→(10,5)` como `PASSABLE` com o ator ausente e `BLOCKED` com o ator presente; no Test Play, a condição ativa bloqueou a entrada e a interação adjacente abriu o diálogo de ALEX. Outra cópia condicionou essa página à Potion (item ID 1): o MCP retornou `PASSABLE` sem o item, `BLOCKED` com o item e `UNKNOWN` com o estado omitido; no Test Play, o jogador avançou de `(10,6)` para `(10,5)`, confirmando somente o ramo sem Potion. Em 2026-12-14, no mesmo clone experimental, um evento auxiliar concedeu Potion e a interação subsequente abriu o diálogo da página 1 de ALEX; o readback confirma que a página exige item ID 1 e que a página 2 preserva variável 100=1. Isso comprova a seleção da página positiva no motor; o inventário não foi lido diretamente na UI. A amostra de ator não generaliza para outras condições nem para o RPG Maker em todos os contextos. O evento `Basement` (mapa 2, `(12,4)`) foi lido como `touched`/`same`; testes descartáveis em `(12,5)` exibiram a pergunta e validaram os dois ramos: “No” encerrou sem transferência e “Yes” transferiu para o mapa 1 `Basement`. Na amostra do ramo Yes, a consulta MCP manteve `UNKNOWN` (`event_trigger_effect_unmodeled`) ao entrar no tile e `PASSABLE` ao sair. Em outra cópia, o ramo “No” terminou sem transferência e um passo para sul confirmou visualmente a saída de `(12,4)` para `(12,5)`; a resposta MCP read-only classificou as mesmas arestas como `UNKNOWN` ao entrar e `PASSABLE` ao sair. Eventos touch não são simulados; estados ausentes, coordenadas desconhecidas, movimento e Auto Start/Parallel não neutros mantêm `UNKNOWN`. Para eventos em outra camada, gráficos upper ChipSet codificados por `character_name` vazio e `character_index` não zero também mantêm `UNKNOWN` até a colisão ser modelada. Se um registro de evento não puder ser indexado (por ID inválido ou erro de leitura/parse do LMU), o mapa agora marca o inventário de eventos incompleto e movimento/ocupação de candidatos deixam de presumir que a célula está livre. Não há VM de eventos. |
| PASS-04 — rota e posições | **PARTIAL** | BFS intramapa é limitado a 10.000 nós. Busca Manhattan tem raio máximo 4 e até 20 resultados. Cada posição informa ocupação conforme a página ativa: evento ativo bloqueia; páginas conhecidas inativas não ocupam, mesmo sem coordenadas; atividade ou localização indeterminada mantém `UNKNOWN`. Entrada exige uma aresta conhecida e acesso de interação chega a um tile adjacente. A adjacência para entrada e interação atravessa os eixos configurados em `scroll_type=1`, `2` ou `3` quando a dimensão do eixo é maior que um, mantendo as direções distintas em eixos de dois tiles; dimensões cíclicas unitárias continuam inconclusivas. Além da rota até tile adjacente a ALEX, uma consulta MCP com origem real `(10,6)` retornou o caminho `(10,6)→(11,6)→(11,5)→(12,5)` e `PASSABLE`; o jogador percorreu esse mesmo caminho no Test Play, após confirmar que o passo norte alternativo `(11,5)→(11,4)` era bloqueado. Essa posição adjacente também permitiu acionar o evento touch `Basement`; a busca candidata identificou o tile ocupado `(12,4)` como `BLOCKED`. Nesta evolução, movimento, rota e acesso de candidato também concordaram em ambas as bordas do loop duplo da cópia descartável. A busca de candidatos agora atravessa as bordas cíclicas configuradas e deduplica coordenadas pela menor distância Manhattan; a cobertura geral de rotas, posições e eventos ainda requer validação adicional. Quando a rota fica inconclusiva, a resposta traz até 16 exemplos das arestas desconhecidas observadas, com direção, regra de terreno e diagnósticos de evento limitados; isso explica a incerteza, mas não elimina o gate de cobertura. |
| PASS-05 — MCP e proposta | **IMPLEMENTED (read-only)** | `map_passability` aceita movimento, rota e candidatos com schema e validação Rust. `proposal_validate` acrescenta diagnóstico consultivo para posição NPC sem alterar `data.valid`. A criação executável de NPC continua indisponível. |
| PASS-06 — homologação | **PARTIAL** | Além das amostras anteriores, Test Play real no clone R01 confirmou movimento leste/norte, bloqueio dinâmico de ALEX com variável 100=0, entrada na página 2 com variável 100=1 e novo bloqueio com variável 100=2, chegada ao tile adjacente da rota MCP, passagens em `(7,6)→(6,6)` e `(6,6)→(7,6)`, passagem e retorno pela abertura de autotile em `(10,8)↔(10,9)` e `(5,1)→(4,1)→(5,1)` sobre autotiles inferiores ID 35/33, máscara 48, bloqueios em `(8,4)→(8,3)`, `(5,9)→(4,9)` e `(10,5)→(10,4)`, e o contraste no mesmo ponto `(11,5)`: norte bloqueado e leste permitido; também foi ativado o `Basement` por toque a partir do tile adjacente. Em 2026-12-14, uma cópia descartável iniciou em `(12,5)`, ativou o prompt de `Basement` e confirmou a transferência pelo ramo “Yes”; o MCP retornou `UNKNOWN` para entrar em `(12,4)` e `PASSABLE` para sair. Em outra cópia descartável, o ramo “No” não transferiu o jogador e o Test Play confirmou um passo para sul de `(12,4)` a `(12,5)`, concordando com a saída `PASSABLE` do MCP. No último bloqueio, variável 100=1 permitiu chegar a ALEX em `(10,5)`, mas o jogador permaneceu no mesmo tile ao tentar norte; MCP identificou lower tile 3078/máscara 0. Uma cópia descartável com `scroll_type=3` confirmou no Test Play o wrap horizontal em `(0,4)↔(19,4)` e o vertical em `(11,0)↔(11,14)`, com retorno visual à cena inicial nos dois eixos; as quatro consultas de movimento, as duas rotas e o acesso candidato do MCP retornaram `PASSABLE` no mesmo snapshot consistente. Em uma cópia independente, o RPG Maker bloqueou a tentativa oeste de `(18,9)` para `(17,9)` e permitiu subir para `(18,8)` e retornar a `(18,9)`; as três respostas MCP concordaram no snapshot consistente. Em uma cópia independente, o Test Play também confirmou `(10,4)→(9,4)→(10,4)` sobre lower autotile ID 20/tile 4120/máscara 15; as duas arestas MCP foram `PASSABLE` no snapshot consistente com variável 100=0. Em uma cópia descartável independente, o Test Play também confirmou `(5,8)→(6,8)` e retorno a `(5,8)`, seguido de bloqueio Down para `(5,9)`; o MCP classificou o controle ID 39/tile 4139/máscara 15 como `PASSABLE` e o destino ID 22/tile 4172/máscara 0 como `BLOCKED`. Em 2026-12-14, um clone descartável também confirmou a página 1 de ALEX condicionada à Potion ID 1 em Test Play após evento auxiliar de concessão; o readback do Project Core confirmou as duas condições da página e a captura do diálogo está fora do Git. Essa amostra não substitui leitura de inventário nem generaliza a outras condições. Essas amostras nos mapas 2 e 3 não cobrem de forma geral eventos, terreno, mapas ou estados de runtime. Na contraprova de saída ID 22/máscara 0, Test Play e MCP também concordaram em `(5,9)→(5,8)`: a origem bloqueou Up embora o destino ID 43/máscara 15 permitisse; a regressão `move_from_zero_mask_autotile_is_blocked_when_destination_allows_direction` fixa os dois lados. Uma conversa Codex Desktop atualizada chamou `project_inspect`, `map_list`, `map_read` e `map_passability` no projeto original, com snapshot consistente e revisão estável; `(0,0)→(1,0)` retornou `BLOCKED` por `lower_layer_direction_block`, sem comparação visual no editor. Uma cópia descartável também confrontou o bloqueio de entrada em EV0016, gráfico upper ChipSet índice 2: o RPG Maker bloqueou o passo e o MCP atualizado retornou `UNKNOWN` (a implementação anterior retornava `PASSABLE`). A integração Desktop com dados reais está comprovada, mas as regras e a cobertura geral permanecem parciais. |

### Atualização de condição de item — 2026-12-14

Em uma cópia descartável do clone R01, a página 1 de ALEX (mapa 2, evento 11, `(10,5)`) foi condicionada à Potion (item ID 1), preservando a página 2 que exige variável 100 igual a 1. O MCP read-only anunciou 15 ferramentas e nenhum endpoint de escrita; no primeiro Test Play, o jogador avançou de `(10,6)` para `(10,5)`, confirmando apenas o ramo sem Potion. Depois, no mesmo clone, um evento auxiliar 20 em `(8,5)` com comando de alteração de itens (`10320`) foi acionado; interagir com ALEX abriu o diálogo da página 1. O readback do Project Core confirmou a condição item ID 1 e a condição preservada da página 2, e a captura confirma a seleção positiva pelo motor. O inventário não foi lido diretamente na UI. A cópia manteve 47 arquivos sem symlinks; somente `Map0002.lmu` difere do preflight (`b24ea023…ac810e4f` → `d80b09d3…e2ca31`). A fixture-base e o projeto original permaneceram fora da edição. JSON e capturas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-item-condition-testplay-2026-12-14/evidence/`.
## Matriz de suporte por recurso

Esta matriz delimita o que o analisador pode concluir hoje. Amostras do RPG Maker validam apenas os tiles e estados listados; demais combinações continuam parciais ou `UNKNOWN`.

### Upper mask 0 sobre lower autotile ID 28 — 2026-12-14

Em uma cópia descartável independente do clone R01, defini e reli o início temporário em mapa 2 `(2,12)`. O MCP read-only, em snapshot consistente e revisão `sha256:c7d7826b3ecd07fd8dca9bf1b442cb62181c4b1dc24e930ed7cd73cc99542bf0`, classificou `(2,12)→(2,11)` como `BLOCKED` por upper tile 10010/máscara 0 (`upper_layer_direction_block`), sobre lower tile 4078/autotile ID 28; evento `NOT_NEEDED`. No Test Play real, Up apenas virou o personagem e ele permaneceu no início. A cópia terminou com 47 arquivos e sem symlinks; o LMT contém o início temporário, e o único conteúdo alterado no LMU foi `Map.save_count_2k3e` durante Test Play. O clone-fonte permaneceu 47/47 e o projeto original 7/7 iguais aos manifestos. Evidência visual e inventários externos: `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile28-2026-12-14/evidence/`.

Esta observação cobre somente essa aresta e combinação de camadas; não generaliza a máscara 0 nem ao autotile 28. PASS-02/PASS-06 continuam `PARTIAL`; R07 segue `IN_PROGRESS` e somente leitura.

### Comparação de algoritmo com EasyRPG Player — 2026-12-14

Comparei `crates/project-core/src/passability.rs` com [`src/game_map.cpp` do EasyRPG Player](https://github.com/EasyRPG/Player/blob/546b1bb690e9eafc0da8bd6e987bff517703e01b/src/game_map.cpp#L960-L1065), commit `546b1bb690e9eafc0da8bd6e987bff517703e01b` (referência de leitura; nenhum código foi copiado). A conversão de lower autotile, a abertura pelo bit de parede para os IDs 20–23, 33–37, 42, 43, 45 e 46, a checagem direcional da camada superior e a delegação à camada inferior quando `PASS_ABOVE` está ativo correspondem às regras implementadas em `lower_passability_index` e `check_cell`.

Essa correspondência não demonstra compatibilidade integral com o RPG Maker: o Player também considera veículos, eventos ativos e eventos abaixo com gráfico de tile. O Project Core mantém esses casos fora do escopo ou como `UNKNOWN` quando não consegue provar a colisão. A comparação de fonte não substitui os casos diferenciais de Test Play registrados nesta roadmap; PASS-02, PASS-03, PASS-04 e PASS-06 continuam `PARTIAL`, sem liberação de escrita.

**Evidência diferencial de `PASS_ABOVE`:** os Test Plays já registrados exercitam ambos os ramos em tiles com a camada superior presente. Em `(6,8)→(6,9)`, o tile de origem upper 10100/máscara 15 não tem `PASS_ABOVE`; no tile de destino, upper 10000/máscara 31 tem a flag, e a abertura lower 4533/ID 33 permite a passagem. A amostra negativa `(18,2)→(17,2)` usa o mesmo upper 10000/máscara 31, mas o lower 4532/ID 32 bloqueia a entrada. As regressões agora verificam explicitamente essas máscaras upper além dos tiles lower; o smoke MCP mantém a revisão e os hashes consistentes. A validação desta revisão reutiliza os Test Plays documentados; não é um novo ensaio gráfico.

**Consulta de posição na rota observada:** no smoke read-only, o candidato `(6,8)` foi consultado com origem `(10,6)`. Ocupação, entrada e acesso de interação retornaram `PASSABLE`; o resultado também confirmou `candidate_blocked_during_route=true` para que a rota chegue a um tile adjacente. A revisão e os hashes da fixture permaneceram estáveis. É uma consulta estática de candidato sobre um tile alcançado no Test Play já documentado; nenhum NPC foi criado ou executado, portanto a homologação de autoria e interação real permanece pendente.

**Conflito de ocupação em evento real:** o smoke também consulta `(12,4)`, que `map_read` associa ao evento touch `Basement`. O mapa mantém a posição em `blocked_candidates` (a lista de posições elegíveis fica vazia), com status geral `BLOCKED` e motivo `event_occupies_candidate_position`. O Test Play anterior confirma o evento real nesse local; nenhuma alteração foi feita.

| Recurso | Resultado implementado | Evidência e limite |
|---|---|---|
| Camadas LMU e máscaras LDB | Reutiliza um snapshot e valida dimensões, tamanhos, IDs e referências antes de analisar. | Três mapas da fixture, máscaras de 162/144 entradas, validações negativas e leitura repetida com hashes estáveis. |
| Passagem direcional inferior/superior | Compara origem e destino; usa os bits direcionais e a flag superior `PASS_ABOVE`. | Test Play confirmou movimento em ambas as direções sobre camada superior em `(7,6)↔(6,6)` e `(6,8)↔(6,9)`, além de bloqueios por lower e upper layer. Em `(6,8)↔(6,9)`, upper tile 10100/máscara 15 não tem `PASS_ABOVE`; o destino inferior é autotile ID 33/tile 4533/máscara 48. MCP e Test Play concordaram; smoke e teste de fixture fixam as duas arestas. A matriz não esgota máscaras/direções. |
| Autotiles de parede suportados | Aplica abertura somente aos IDs enumerados pelo motor quando o bit `PASS_WALL` está presente. | RPG Maker confirmou a abertura nos dois sentidos entre tiles ID 35/4535 e ID 33/4533, máscara 48, e o bloqueio ID 41/tile 4541. Aresta `(16,1)→(17,1)` usa IDs 33→37 e máscara 48; um reteste visual confirmou o jogador avançando uma célula para leste. Em 2026-12-14, lower autotile ID 42, máscara 15, foi percorrido nos dois sentidos entre `(10,13)↔(10,12)`, e ID 39/tile 4539 com máscara 48 bloqueou `(18,9)→(17,9)`; o controle de piso `(18,9)↔(18,8)` passou. Em outra cópia, os IDs 43/tile 4143 e 45/tile 4145, máscara 15, permitiram `(6,1)→(5,1)→(6,1)` no mapa 3. Uma amostra adicional percorreu `(9,13)→(9,14)→(10,14)→(9,14)→(9,13)` no Test Play: o tile inferior ID 34/tile 4234/máscara 15 foi alcançado e deixado, e as quatro arestas concordaram com MCP. Outras formas suportadas, máscaras e prioridades continuam sem homologação individual. |
| Tiles, máscaras ou ChipSets incompletos | Retorna `UNKNOWN` quando o ID/index não é reconhecido ou o dado não está disponível. | Testes negativos unitários e diagnóstico do parser; não converte ausência de dados em passagem. |
| Limite e looping do mapa | Rota BFS, movimento direto com `direction` e adjacência de candidatos atravessam cada eixo configurado em `scroll_type=1`, `2` ou `3`, se a dimensão for maior que um. A rota registra `step_directions`; movimento sem direção em eixo de dois tiles com possível loop é `UNKNOWN`. Dimensão cíclica unitária e tipo ausente ou fora do schema permanecem conservadores. O raio Manhattan de busca de candidatos atravessa os eixos cíclicos configurados em `scroll_type=1`, `2` ou `3`, para dimensões maiores que um, deduplicando coordenadas pela menor distância. | O RPG Maker e o MCP coincidiram em `(0,4)↔(19,4)`, bloqueio na linha 6, `(11,0)↔(11,14)` e, na cópia `scroll_type=3`, nos dois eixos. Testes sintéticos cobrem direções distintas em eixo de dois tiles e entrada/acesso de candidatos sobre as bordas suportadas. O MCP read-only avaliou um candidato em cada eixo do loop duplo como `PASSABLE`; numa cópia horizontal em loop, uma busca centrada em `(19,4)` com raio 1 incluiu `(0,4)` e confirmou entrada e acesso `PASSABLE`, sem alterar os 47 arquivos. Não houve NPC novo nem Test Play de interação para essa nova consulta. O evento Action Button em `(19,4)` permanece evidência separada, sem generalizar terreno ou eventos. Valores conforme [LCF MapUnit](https://wiki.easyrpg.org/development/data-structure-reference/lcfmapunit). |
| Páginas e condições de evento | Resolve páginas pela ordem e por switches, variáveis, itens e atores fornecidos; dados de runtime ausentes ou condições não suportadas ficam desconhecidos. | ALEX: variável 100=0/2 bloqueia, 1 permite e valor ausente retorna `UNKNOWN`; uma cópia com switch 0001 na página 1 confirmou entrada com switch OFF, bloqueio com ON e `UNKNOWN` quando omitido. Condição de item ID 1 foi observada nos dois ramos no Test Play por diálogo de ALEX após evento auxiliar; a posse não foi lida diretamente na UI. Condição de ator foi testada com ator presente. Cobertura geral permanece parcial; smoke cobre Auto Process ausente/0/1/2 sem executar eventos. |
| Colisão por camada e trigger de evento | Trigger suportado em evento same-layer ativo bloqueia; touch/collision permanece `UNKNOWN`. Um evento abaixo com gráfico de tile, página indeterminada ou localização ausente torna inconclusivo o terreno da célula afetada, na origem ou destino; um bloqueio independente na outra célula permanece conclusivo. Movimento de evento e Auto Start/Parallel não neutro resultam em `UNKNOWN`. | Test Play de ALEX e `Basement`; cópia experimental com evento upper ChipSet confirmou bloqueio ao entrar. No evento `Basement`, o Test Play confirmou prompt e transferência pelo ramo “Yes”; isso não muda o resultado MCP `UNKNOWN` para entrar, pois o analisador não executa efeitos touch. O MCP retornou `UNKNOWN` ao entrar `(12,5)→(12,4)` e `PASSABLE` ao sair `(12,4)→(12,5)`. O Test Play posterior escolheu “No” e confirmou a saída ao sul, conforme a evidência detalhada de 2026-12-14 abaixo. A entrada permanece `UNKNOWN`, e a cobertura geral de prioridade/máscaras/eventos segue parcial. |
| Rotas intramapa | BFS limitado; só usa arestas conhecidas. Caminho comprovado pode retornar `PASSABLE`; arestas `UNKNOWN` impedem concluir que não existe rota. Exemplos preservam `tile_id` quando o motivo é gráfico de evento não modelado. | Rota `(10,6)→(11,6)→(11,5)→(12,5)` coincidiu com Test Play; rota `(10,6)→(5,1)` conserva `UNKNOWN` por duas entradas no `Basement`. Teste sintético assegura propagação do `tile_id`; não é homologação do RPG Maker. Limite de busca continua explícito. |
| Candidatos e acesso de interação | Verifica limites, ocupação, entrada e tile adjacente com origem explícita; posição do NPC pode ficar bloqueada ao jogador após criação. A entrada usa a direção inversa correta quando o vizinho está do outro lado de um loop suportado. | Smoke MCP, testes de rota hipotética, candidato sem origem (`UNKNOWN`) e regressões sintéticas de loops horizontal/vertical com máscaras direcionais distintas. Em snapshot real do mapa 2 em loop horizontal, o MCP avaliou o candidato hipotético `(0,4)` desde `(19,4)` como `PASSABLE`, com acesso de interação também `PASSABLE` no tile `(19,4)`; evidência em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-loop-2026-12-13/candidate-wrapping-mcp-2026-12-14.json`. O Test Play iniciado pelo editor não incluiu um NPC nesse candidato e não confirma a interação; o gate visual específico permanece pendente. |
| Transporte MCP | `map_passability` é read-only e retorna projeto/revisão/snapshot, diagnóstico e limites. | Smoke stdio release com catálogo de 15 ferramentas, hash estável e `write_applied=false`; Codex Desktop já consultou o projeto autorizado. |

**Estado do gate:** R07 permanece `IN_PROGRESS`. A matriz registra evidência de regras específicas e as fronteiras conservadoras; não declara compatibilidade integral com todas as máscaras, prioridades, condições, mapas ou combinações de runtime.

### Amostra adicional — saída bloqueada pelo lower autotile ID 22/máscara 0 — 2026-12-14

- Em cópia descartável independente, o RPG Maker 2003 Steam 1.1.2.1 foi aberto via Wine 10.0 no Xephyr `:100`. O editor salvou o início em `World Map` (mapa 3, `(5,9)`), tile inferior 4172/autotile ID 22/máscara 0. Test Play iniciou nessa posição; pressionar Up mudou a direção visual do personagem, mas ele permaneceu em `(5,9)`, sem sair do tile.
- O MCP release foi iniciado read-only, sem `--write-root` ou `--staging-root`. Para `(5,9)→(5,8)` com variável 100=0, retornou `BLOCKED`, snapshot consistente e revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`; a origem ID 22/máscara 0 bloqueou, enquanto o destino ID 43/tile 4143/máscara 15 permitia Up. A captura antes/depois e o JSON estruturado ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile22-exit-2026-12-14/evidence/`.
- O teste `move_from_zero_mask_autotile_is_blocked_when_destination_allows_direction` reproduz essa origem/destino no Project Core e verifica os dois diagnósticos sem introduzir regra especial por ID.
- A fixture-fonte e a cópia primária permaneceram com os 47 hashes do preflight. O editor normalizou somente a cópia de inicialização do prefixo descartável (`Map0003.lmu`, `RPG_RT.lmt` e nome do descriptor). O resultado confirma apenas a saída nessa aresta e concorda com o MCP; PASS-02/PASS-06 permanecem `PARTIAL` e R07 `IN_PROGRESS`.

### Amostra adicional — lower autotile ID 39 — 2026-12-14

- **Baseline e isolamento:** `main@1db80bb5f3eaeadd93406ad2813037340df50c58`. O RPG Maker 2003 Steam 1.1.2.1 foi aberto via Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado, Openbox). Usei uma cópia independente do clone QA com 47 arquivos e nenhum symlink; o editor e o Test Play apontaram para a cópia, não para o clone operacional nem para o projeto protegido.
- **MCP read-only:** `sgd-maker-mcp --project <cópia>` sem `--write-root`/`--staging-root` anunciou 15 ferramentas, sem operações de escrita. `project_inspect` e `project_validate` retornaram `ok`, sem diagnósticos, com snapshot consistente. O ID do projeto foi `sha256:35a14ac65e1ed136832770ff3fc0f8fe6754f480487a96902e9101a18cae8dd3`; a revisão passou de `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb` antes da preparação no editor para `sha256:e0537a2fa5eb89f62891e3b59797ef695e33fa78ca3ab306466669836a9b15c2` após salvar a cópia.
- **Movimento diferencial:** `map_passability` retornou `BLOCKED` completo para `(18,9)→(17,9)`, direção esquerda, destino lower tile 4539/autotile ID 39/máscara 48, regra `lower_layer_direction_block`, sem colisão de evento necessária. Retornou `PASSABLE` para `(18,9)→(18,8)` e `(18,8)→(18,9)`. No Test Play, o jogador permaneceu em `(18,9)` ao tentar oeste, avançou para `(18,8)` ao subir e voltou ao ponto inicial ao descer.
- **Preparação e integridade:** o editor confirmou `Brian's House (018,009) Player`; `lcf2xml` releu `party_map_id=2`, `party_x=18`, `party_y=9`. A comparação estrutural mostrou somente `Map.save_count_2k3e` de 169 para 171 no LMU e as coordenadas iniciais de `(10,6)` para `(18,9)` no LMT. O Test Play não alterou nenhum dos 47 arquivos da cópia. O clone operacional permaneceu 47/47, a fixture-base 47/47 e o projeto original 7/7 iguais aos manifestos de preflight, sem arquivos adicionais, ausentes ou symlinks.
- **Evidências e limite:** consultas, manifestos, XML e capturas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile39-2026-12-14/evidence/`. A amostra confirma uma forma sólida e o piso de controle; não homologa todas as formas, máscaras, prioridades ou mapas. PASS-02 e PASS-06 permanecem **PARTIAL** e R07 continua **IN_PROGRESS**.

### Varredura diferencial programática — mapa 3 — 2026-12-14

- O QA Runner EasyRPG foi ampliado para varrer mapas 1, 2 e 3 do clone R01-final, mantendo execução opcional e read-only. Em `World Map` (mapa 3, 20×15), foram comparadas todas as 1.130 arestas internas: 224 `PASSABLE`, 906 `BLOCKED`, nenhuma `UNKNOWN` e nenhuma divergência entre Project Core/MCP e a posição efetiva do jogador no EasyRPG.
- O MCP read-only anunciou 15 ferramentas e manteve snapshot consistente. Os sete hashes centrais da cópia foram iguais antes/depois. Relatório fora do Git em `/tmp/sgd-r07-map3-sweep.json`; duração total 333,710 ms.
- A varredura integral do mapa 1 (`Basement`) retornou `UNKNOWN` nas 1.130/1.130 arestas por `autonomous_event_unmodeled` (Auto Start/Parallel não neutro); portanto, 0 arestas foram comparáveis e o resultado foi `NO_COMPARABLE_EDGES`, não `PASS`. O snapshot ficou consistente, o MCP expôs 15 ferramentas read-only e os sete hashes centrais não mudaram. Relatório externo: `/tmp/sgd-r07-map1-sweep.json` (305,941 ms). Não houve escrita na fixture nem execução de Test Play nesta evolução.
- A varredura continua sendo evidência diferencial, sem substituir o RPG Maker original. PASS-02/03/04/06 permanecem **PARTIAL**; R07 permanece **IN_PROGRESS**.

### Evidência complementar — 2026-12-13

No clone R01, o editor salvou temporariamente o início do grupo em Brian's House (mapa 2, `(5,1)`). A barra de status do editor confirmou `Brian's House (005,001) Player`, e a releitura do `RPG_RT.lmt` por `lcf2xml` confirmou `party_map_id=2`, `party_x=5`, `party_y=1`. No Test Play, o RPG_RT iniciou nessa posição: uma entrada oeste moveu o jogador até `(4,1)` e uma segunda não avançou para `(3,1)`. O MCP concordou: `(5,1)→(4,1)` é `PASSABLE` sobre o autotile inferior ID 35 (tile 4535, máscara 48); `(4,1)→(3,1)` é `BLOCKED` pela camada superior (tile 10011, máscara 0). O smoke e o teste local da fixture protegem essas duas arestas e o movimento oeste já homologado; também garantem que a rota desde o início original `(10,6)` até `(5,1)` continue `UNKNOWN` por duas arestas não modeladas associadas ao evento `Basement`, portanto a passagem local não prova acessibilidade da rota. Após o experimento, `Map0002.lmu` e `RPG_RT.lmt` foram restaurados e o clone voltou aos 47/47 hashes do preflight; os 7/7 arquivos do original também coincidem. PASS-02/03/04/06 continuam **PARTIAL**.

### Amostra adicional — autotile inferior ID 37 — 2026-12-13

No clone operacional R01, o início do grupo foi salvo temporariamente em `Brian's House` (mapa 2, `(16,1)`). O status do editor e a releitura de `RPG_RT.lmt` confirmaram a coordenada. O MCP release, com snapshot consistente na revisão temporária `sha256:5a9efe950a56407bdc13aabf5302ae121fb225ccf373c61cffcdc0ad043de0c5`, classificou `(16,1)→(17,1)` como `PASSABLE`, direção `right`, sem colisão de evento: lower tile 4533/autotile 33 na origem e 4537/autotile 37 no destino, ambos com máscara 48 e regra `lower_wall_autotile_opening`. Após a restauração, o MCP voltou à revisão base `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb` e manteve a mesma conclusão.

Na revisão das capturas originais, a observação de que o mapa não aparecia estava incorreta: o Test Play renderiza o mapa; o pequeno sprite azul no alto à direita é o jogador, enquanto a figura de fogo no centro é um evento. Para confirmar a aresta sem depender da captura inicial, foi usado um segundo projeto descartável independente, com cópias do app Steam e do prefixo, RPG Maker 2003 1.1.2.1/Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O marcador foi salvo em Brian's House (mapa 2, `(16,1)`) e relido do LMT. No Test Play, o par `retest/retest-before-right.png` / `retest/retest-after-right.png` mostra o mapa renderizado e o jogador azul avançando uma célula para leste; o evento central permanece no lugar. O MCP read-only foi iniciado separadamente com `--project` apontando ao reteste: 15 ferramentas, nenhuma ferramenta de escrita, snapshot consistente na revisão `sha256:5a9efe950a56407bdc13aabf5302ae121fb225ccf373c61cffcdc0ad043de0c5`, e `(16,1)→(17,1)` retornou `PASSABLE`, `direction=right`, lower autotiles 33→37, máscaras 48, sem bloqueio de evento. O resultado completo e hashes das capturas estão em `retest/target-mcp-query.json` e `retest-results.json`, fora do Git. A gravação do marcador alterou somente `Map0002.lmu` e `RPG_RT.lmt` dessa cópia descartável; o clone operacional (47/47) e o projeto original protegido (7/7) continuam idênticos aos manifestos. O Test Play, o editor e o Xephyr foram encerrados. Este resultado fecha apenas a amostra visual ID 33→37; não amplia a cobertura de outras máscaras/direções, prioridades, eventos ou rotas.

O teste local ignorado da fixture agora fixa essa amostra: percorre 3.390 arestas internas num único snapshot, exige `PASSABLE` para a aresta ID 33→37 e verifica direção, tiles, máscaras, regra e colisão. O inventário ainda encontrou 1.130 arestas `UNKNOWN` no mapa 1 por evento autônomo não modelado, 5 `UNKNOWN` no mapa 2 e 1.130 `UNKNOWN` no mapa 3 por estado de evento desconhecido; esses resultados permanecem inconclusivos por desenho. A confirmação visual de uma aresta não generaliza outras máscaras/direções nem elimina os limites de prioridade, eventos e rota. PASS-02/03/04/06 permanecem **PARTIAL**, e R07 continua **IN_PROGRESS**.

### Comparação diferencial completa do mapa 2 — 2026-12-14

O QA Runner agora permite repetir uma varredura de todas as arestas cardinais
internas de `Brian's House` (mapa 2, 20×15) na fixture R01 descartável. Com
variável 100 explicitamente definida como 0, foram consultadas 1.130 arestas:
235 `PASSABLE`, 893 `BLOCKED` e 2 `UNKNOWN`. As 1.128 arestas conclusivas
coincidiram entre o estado do jogador EasyRPG e a previsão Rust, sem divergências.
As duas desconhecidas entram no tile do evento `Basement` de `(13,4)` e `(12,5)`;
permanecem inconclusivas e não foram comparadas.

O MCP anunciou somente 15 ferramentas read-only; cada resposta manteve o mesmo
project ID, revisão e snapshot consistente. Os sete hashes dos arquivos centrais
da fixture foram idênticos antes/depois. Execução completa: 331,8 s, incluindo
verificações de integridade MCP e criação do processo auxiliar por aresta. O
relatório e o comando reprodutível estão em [QA Runner POC](QA_RUNNER_POC.md) e
`integrations/easyrpg-qa/README.md`.

Essa cobertura programática não prova comportamento equivalente ao RPG Maker
original e não amplia a homologação gráfica. A matriz visual existente continua
amostral; prioridade de páginas, condições/efeitos não modelados, rotas e mapas
1/3 permanecem gates parciais. PASS-02/03/04/06 continuam **PARTIAL** e R07
continua **IN_PROGRESS**.

### Estados de item e ator no QA Runner

O helper EasyRPG agora aceita `items` e `actors` como mapas explícitos de ID
para booleano, configura a party em memória e rejeita IDs ausentes do banco.
O orquestrador diferencial encaminha os quatro tipos de estado (`switches`,
`variables`, `items`, `actors`) tanto ao Rust quanto ao helper. Build CMake,
smoke positivo e rejeições de IDs inválidos passaram; o lote existente de 23
arestas também repetiu sem divergências e preservou os hashes da fixture.

Usei as duas cópias descartáveis já existentes, com páginas de ALEX configuradas
para exigir Brian (ator 1) ou Potion (item 1). Em seguida,
`scripts/qa_runner_easyrpg_event_conditions.py` reutilizou também cópias com
conjunção de switches 1/2 e prioridade entre duas páginas de ALEX. Foram 10
comparações conclusivas Rust/EasyRPG: ausência/presença de ator e item, as
quatro combinações dos switches e variável 100 igual a 0/1 para a página
prioritária. Todas concordaram. Dois estados incompletos (switch 2 e variável
100 omitidos) retornaram `UNKNOWN` no Rust com diagnósticos `switch_2_state_unknown`
e `variable_100_state_unknown` no evento 11, e não foram comparados ao helper.
Snapshots MCP consistentes e sete hashes por cópia idênticos antes/depois.
Essa ampliação não executou GUI e não generaliza as demais condições ou efeitos
de evento; PASS-03/PASS-06 continuam **PARTIAL**.

## Contratos de consulta

`map_passability` mantém o mesmo envelope versionado, identidade/revisão do projeto, timeout e limite MCP de resposta.

- `mode=move`: recebe `from` e `to` adjacentes.
- `mode=route`: recebe `start`, `goal` e, opcionalmente, `max_nodes` e até 32 `hypothetical_blocked_positions`.
- `mode=candidates`: recebe `center`, raio Manhattan de 0–4, limite de 1–20, estado runtime explícito e origem opcional do jogador.
- Coordenadas são zero-based. Switches, variáveis, itens e atores não enviados são desconhecidos; ausência não significa `false`, zero, item inexistente ou personagem ausente. Timers permanecem sem suporte.
- Candidatos bloqueados são relatados separadamente para expor ocupação ou entrada incompatível. Posições aprovadas como candidatas precisam ter ocupação livre, uma entrada conhecida e, quando solicitada, acesso confirmado a um tile adjacente.
- `PASSABLE` requer evidência de todos os critérios consultados. `BLOCKED` exige uma regra identificada. Dados insuficientes, estados ambíguos, arestas desconhecidas e buscas truncadas permanecem `UNKNOWN`.
- Respostas `route` mantêm `unknown_edges_seen` e incluem no máximo 16 `unknown_edge_examples`; cada exemplo contém origem, destino, direção e motivo resumido. Diagnósticos de evento por exemplo são limitados a quatro e preservam `tile_index` quando o gráfico é upper ChipSet; os campos `unknown_edge_examples_truncated` e `diagnostics_truncated` informam amostras cortadas. Os exemplos descrevem arestas observadas durante o BFS; não provam conectividade nem impossibilidade.
- `proposal_validate.data.passability_diagnostic` roda somente para NPC com identidade/revisão correntes. O diagnóstico é consultivo (`affects_structural_validity=false`); `data.valid` segue dependendo apenas do schema e contexto. A proposta não contém origem do jogador, portanto esse diagnóstico não afirma acesso ao ponto de interação.
- Uma consulta explícita de acesso deve fornecer uma origem real do mesmo mapa. A ferramenta simula a posição proposta como bloqueada e procura caminho até uma casa adjacente; não exige caminhar sobre o NPC.
- Não há acesso por caminho em argumentos, escrita LCF, mudança de projeto, execução de shell, execução de comandos de evento nem transferência de mapa. Veículos, saltos, formas de loop não modeladas e rotas entre mapas estão fora do escopo.

## Evidência desta evolução

### Loop vertical — 2026-12-13

Em uma cópia descartável do clone R01, o RPG Maker Steam 1.1.2.1 via Wine 10.0 e Xephyr configurou o mapa 2 com loop exclusivamente vertical e início `(11,0)`; liblcf releu `scroll_type=1` e as coordenadas iniciais. No Test Play, uma pressão curta para cima deslocou o cenário uma casa, atravessando para `(11,14)`; uma pressão para baixo retornou ao ponto inicial. Uma primeira pressão mais longa moveu duas casas e foi descartada como amostra de um passo. Capturas `before-up.png`, `short-up.png` e `return-down.png` estão em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-vertical-loop-2026-12-13/`.

O MCP release read-only retornou `PASSABLE` para movimento direto e rota em ambas as direções; as rotas têm um passo `up` ou `down`, com snapshot consistente e hashes dos inputs estáveis. Respostas em `mcp-vertical.json`. Regressões sintéticas cobrem direção em altura dois e preservam `UNKNOWN` em altura um. O clone operacional e o projeto original coincidiram com 47/47 e 7/7 hashes de preflight; apenas LMU e LMT da cópia de experimento foram alterados pelo editor. Loop nos dois eixos, adjacência de candidatos e cobertura geral continuam pendentes.

### Movimento direto com direção explícita — 2026-12-13

`map_passability` em `mode=move` aceita opcionalmente `direction`: `up`, `right`, `down` ou `left`. Em `scroll_type=2` com largura maior que um, `from`, `to` e direção podem descrever a travessia horizontal; a direção precisa levar ao destino solicitado. A chamada incompatível é recusada. Sem direção, um movimento entre as extremidades de um eixo de dois tiles que pode ter loop fica `UNKNOWN/direction_required_for_ambiguous_loop`, pois ambas as direções chegam ao mesmo tile e podem ter máscaras distintas. Isso inclui scroll desconhecido, loop vertical e loop nos dois eixos; as chamadas sem direção para movimentos comuns continuam disponíveis.

No MCP release read-only, `(0,4)→(19,4)` com `left` e a volta com `right` retornaram `PASSABLE`; `(0,6)→(19,6)` com `left` retornou `BLOCKED`. Esses três resultados correspondem às amostras de Test Play já registradas. Direção incompatível foi rejeitada, o snapshot foi consistente e os hashes dos inputs permaneceram iguais. Respostas: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-loop-2026-12-13/mcp-horizontal-direct.json`. Os testes de largura dois, loop vertical, dois eixos e largura um são sintéticos; as formas ainda não modeladas retornam `UNKNOWN` na borda. PASS-02/04/06 e R07 continuam parciais.

### Rotas com loop horizontal — 2026-12-13

A busca BFS agora cruza bordas horizontais para `scroll_type=2` quando a largura é maior que um. A checagem usa os bits da direção efetiva, inclusive se a largura é dois e esquerda e direita levam à mesma coordenada. A resposta `PASSABLE` inclui `step_directions`, com uma direção por aresta do `path`; caminho de comprimento zero tem lista vazia. Bloqueios hipotéticos e diagnósticos de eventos são aplicados também na borda. A evolução posterior de `mode=move` com direção explícita está descrita acima.

Na cópia experimental já homologada no Test Play, o MCP read-only retornou as rotas `(0,4)→(19,4)` com `left` e `(19,4)→(0,4)` com `right`, ambas `PASSABLE` e com um único passo. Snapshot e hashes dos inputs permaneceram estáveis. Resposta completa: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-loop-2026-12-13/mcp-horizontal-route.json`. Testes sintéticos cobrem largura dois, máscaras distintas por direção e evento de tile desconhecido no destino; não equivalem a Test Play de mapas estreitos.

Naquela evolução, loop vertical, `scroll_type=3`, largura um e adjacências de candidatos continuavam não modelados; a evolução vertical posterior está descrita acima. Candidatos na borda permanecem conservadores quando não há conclusão por vizinhos internos. A implementação não declara suporte geral a loop. PASS-02/04/06 e R07 permanecem parciais.

### Evento gráfico na origem e destino — 2026-12-13

O [EasyRPG Player](https://github.com/EasyRPG/Player/blob/master/src/game_map.cpp) indica que um evento abaixo com gráfico de tile pode substituir a passagem do ChipSet. Essa referência não substitui a homologação no RPG Maker. Antes, o analisador aplicava a passagem do terreno antes de considerar eventos no destino e não considerava o evento na origem: podia concluir incorretamente tanto passagem quanto bloqueio. Agora as duas células ficam `UNKNOWN` se houver possível substituição; se a outra célula bloquear independentemente, o movimento continua `BLOCKED`. Páginas desconhecidas e posições de evento ausentes também são tratadas conservadoramente.

O MCP read-only foi consultado contra a cópia experimental já usada para EV0016 (`tile_index=2`): `(10,8)→(10,9)` e `(10,9)→(10,8)` retornaram `UNKNOWN` com diagnóstico na extremidade correspondente. A entrada foi bloqueada no Test Play anterior; a saída não foi observada no RPG Maker. O snapshot foi consistente e os hashes dos inputs não mudaram. A resposta está fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-event-tile-graphic-2026-12-13/runtime/event-override-both-ends.json`. O wrapping continua pendente e R07 permanece `IN_PROGRESS`.

### Limites de mapa por eixo — 2026-12-13

- A revisão do comportamento de referência confirmou que `scroll_type` representa loop vertical, horizontal ou em ambos os eixos. A classificação antes tratava qualquer código não zero como loop nos dois eixos, embora somente o eixo configurado possa retornar ao outro lado do mapa.
- `map_passability` agora retorna `BLOCKED/map_edge_no_loop` para bordas do eixo sem loop, `UNKNOWN/map_loop_semantics_unavailable` para o eixo configurado em loop e `UNKNOWN` para valor de scroll ausente ou fora do schema. O caminho de rota aplica a mesma distinção e só registra como desconhecidas as arestas dos eixos que realmente têm loop. O wrapping permanece não implementado.
- Testes cobrem os quatro códigos documentados, códigos inválidos/ausentes, consulta direta de movimento e propagação em BFS. O teste de rota usa um mapa sintético de 2×2: com loop vertical, apenas as três arestas verticais alcançadas são listadas como desconhecidas, sem marcar as laterais não cíclicas como `UNKNOWN`.
- Esta correção não altera leitura LCF, runtime ou arquivos de projeto. A regra é baseada no campo documentado e permanece conservadora para o eixo em loop; requer comparação no RPG Maker antes de modelar wrap. PASS-02/PASS-04/PASS-06 permanecem parciais.

### Test Play de loop horizontal — 2026-12-13

No RPG Maker Steam 1.1.2.1 com Wine 10.0, uma cópia de experimento do clone R01 foi configurada pelo editor para loop horizontal no mapa 2 e início do grupo em `(0,4)`. Releitura por liblcf confirmou `scroll_type=2`, mapa inicial 2 e coordenadas `(0,4)`. No Test Play, uma entrada oeste deslocou o cenário uma casa para a direita, cruzando a borda até `(19,4)`; uma entrada leste retornou o cenário à posição original. As capturas `before-west.png`, `after-west.png` e `after-return-east.png` estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-loop-2026-12-13/`. Uma tentativa anterior na linha 6 ficou bloqueada; nessa linha as máscaras de passagem da camada superior são zero. A evidência confirma estas amostras, sem generalizar outras bordas, eventos ou mapas.

O MCP read-only, no mesmo snapshot, retornou `UNKNOWN` para a rota de `(0,4)` até `(19,4)`, identificando a borda oeste ainda não modelada. A consulta de movimento entre as coordenadas opostas também retornou `UNKNOWN`, pois o contrato atual exige coordenadas cardinalmente adjacentes antes do wrapping. A resposta de rota anterior informava equivocadamente `analysis_complete=true` apesar da aresta desconhecida; agora retorna `false`. A busca por loop e a representação inequívoca de direção em mapas estreitos seguem pendentes. O clone operacional e o projeto original mantiveram 47/47 e 7/7 hashes, respectivamente. Apenas o LMU e o LMT da cópia experimental foram alterados pelo editor; evidência MCP e hashes estão em `mcp-loop.json` e `preflight.json`. R07 permanece `IN_PROGRESS`.

Em 2026-12-13, o release MCP foi reconstruído sem a feature de checkpoints de testes e smokeado novamente no clone QA por stdio JSON-RPC. O catálogo anunciou 15 ferramentas; o snapshot manteve o projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`, e `snapshot_consistent=true`. As quatro amostras conhecidas repetiram os resultados esperados. A resposta de preview permaneceu `write_applied=false`, `staging_status=not_staged`; `project_input_hashes_unchanged=true` e o LMU conservou SHA-256 `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`. A checagem de candidato ainda retorna `UNKNOWN` sem origem explícita e acesso `PASSABLE` quando a origem é informada. A fronteira do Auto Start no World Map também foi exercitada read-only para variável 100 ausente/0/1/2, retornando `UNKNOWN`/`PASSABLE`/`UNKNOWN`/`UNKNOWN` com causas específicas preservadas. É smoke de protocolo/dados read-only, não novo Test Play nem homologação de terreno.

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

### Reteste complementar — autotile ID 35/33 — 2026-12-13

No clone descartável, o editor salvou temporariamente o início em Brian's House (mapa 2, `(5,1)`). Test Play confirmou um passo a oeste para `(4,1)` e o retorno a leste para `(5,1)`. A chamada MCP `(4,1)→(5,1)` retornou `PASSABLE`, direção `right`, com lower autotile 35/tile 4535/máscara 48 na origem e ID 33/tile 4533/máscara 48 no destino; snapshot consistente na revisão temporária `sha256:88324473194465ac7f67593177a20416191253998a60e5efb7e1decde6a9462d`. O teste local da fixture agora afirma esse resultado e os dados dos dois tiles; o smoke MCP inclui `autotile_35_reverse_east`. `Map0002.lmu` e `RPG_RT.lmt` foram restaurados byte a byte: clone 47/47 e original 7/7 hashes iguais ao preflight, sem symlinks. Capturas e manifestos SHA-256 permanecem fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-autotile-35-reverse-2026-12-13/`. Esta amostra confirma somente a abertura específica 35/33 nos dois sentidos; PASS-02/03/04/06 continuam parciais. Consulte também [DEVLOG](DEVLOG.md).

### Validação de evento upper ChipSet — 2026-12-13

- **Baseline e isolamento:** `main@a5d08aa`; usei uma cópia de experimento independente do clone operacional R01 em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-event-tile-graphic-2026-12-13/project/SGD Maker QA Fixture`. O RPG Maker 2003 Steam 1.1.2.1 foi executado com Wine 10.0 no Xephyr `:100`; projeto original e clone operacional não foram abertos para edição.
- **Reprodução:** no mapa 2 (`Brian's House`), EV0016 em `(10,9)` recebeu pelo editor um gráfico upper ChipSet de índice 2, mantendo camada `below` e trigger `action`. O Test Play partiu de `(10,8)`; a tentativa de entrar em `(10,9)` permaneceu bloqueada. As capturas `runtime/testplay-approach2.png` e `runtime/testplay-target-attempt.png` e `runtime/test-results.json` estão fora do Git na pasta de evidências acima.
- **Discrepância e correção:** `event_read` representou esse gráfico como `tile_id=null`, `character_name=null`, `character_index=2`. A implementação anterior só verificava `tile_id` e retornava `PASSABLE`, contrariando o Test Play. O Project Core agora também reconhece índice não zero com nome de personagem vazio e retorna `UNKNOWN/event_tile_graphic_collision_unmodeled`; sprites com nome continuam fora desse ramo e índice 0 permanece tratado como gráfico vazio. A colisão não é simulada nem promovida a `BLOCKED`. Os exemplos de rota mantêm `tile_index` no diagnóstico.
- **Verificação:** testes unitários cobrem o formato upper ChipSet, sprite nomeado, gráfico vazio e propagação de `tile_index` por rota. MCP release read-only com 15 ferramentas consultou EV0016 e `(10,8)→(10,9)`: snapshot consistente, status `UNKNOWN`, diagnóstico `tile_index=2`, mesma revisão antes/depois e hashes dos 47 arquivos do experimento inalterados durante as chamadas. O registro MCP completo está em `runtime/post-fix-mcp.json`; o smoke padrão da fixture R01 está em `runtime/fixture-smoke.json`.
- **Integridade:** a edição afetou somente `Map0002.lmu` da cópia descartável (SHA-256 `b24ea023…ac810e4f` → `282b6234…40eba3e`). Não houve arquivos extras/ausentes nem symlinks. O clone operacional permaneceu 47/47 e o projeto original 7/7 idênticos aos respectivos preflight; nenhum projeto protegido mudou.
- **Limite:** o Test Play comprova um único caso de bloqueio neste projeto e versão. A análise permanece conservadora para gráficos upper ChipSet e não modela interação, prioridade e máscara desse tipo. PASS-02/03/06 continuam **PARTIAL** e R07 permanece **IN_PROGRESS**.

## Registro histórico — gates e status antes da consolidação finita (2026-12-13)

1. **Integração Codex Desktop: comprovada.** Após reciclar os processos MCP obsoletos, uma conversa Desktop nova carregou o release atual (15 ferramentas) e consultou o projeto original de modo somente leitura. A consulta usou identidade/revisão consistentes e chamou `map_passability`. O MCP QA com escopo da fixture não apareceu nessa conversa; a evidência Desktop atual é do projeto original, não da fixture.
2. Homologar no RPG Maker direções adicionais, combinações de prioridade entre camadas e outras classes de autotile. O par de lower autotiles 4533/ID 33 (abertura permitida) e 4541/ID 41 (parede sólida bloqueada), ambos com máscara 48, foi confirmado no Test Play; a abertura 4533 foi percorrida em `(10,8)↔(10,9)`, e a abertura entre ID 35/4535 e ID 33/4533 foi percorrida em `(5,1)↔(4,1)`. Cópias descartáveis também confirmaram: ID 39/tile 4539/máscara 48 bloqueado em `(18,9)→(17,9)` com piso de controle; ID 42 transitável nos dois sentidos entre `(10,13)` e `(10,12)`; IDs 43 e 45 transitáveis em `(6,1)→(5,1)→(6,1)` no mapa 3; ID 34/tile 4234/máscara 15 transitável em `(9,13)↔(9,14)` com controle adjacente `(9,14)↔(10,14)`; e ID 32/tile 4532/máscara 48 bloqueado em `(18,2)→(17,2)`, com o controle de piso ID 16 para `(18,2)→(18,3)`. O contraste inferior `(11,5)→(11,4)` bloqueado / `(11,5)→(12,5)` permitido e as amostras superiores acrescentam evidência. Outras formas, máscaras e prioridades continuam pendentes; as amostras não constituem cobertura geral.
3. Ampliar a evidência de rotas e posições com origens reais e eventos representativos. A rota até o tile adjacente ao evento touch `Basement` foi percorrida; em cópias descartáveis, os ramos “No” e “Yes” foram testados, e o ramo “Yes” transferiu para o mapa `Basement`. A aresta de entrada continua `UNKNOWN` porque efeitos de evento não são simulados. Buscas de posições e cenários de evento ainda não são exaustivas.
4. Preservar `UNKNOWN` em qualquer discrepância ou limitação. ChangeSet de NPC continua bloqueado até análise e gates próprios de autoria.

O inventário read-only de 2026-12-13 contou 11 páginas em `Basement`, 20 em `Brian's House` e 7 em `World Map`, sem `graphic.tile_id` não zero. Essa busca inicial não inspecionou a codificação upper ChipSet (`character_name` vazio e índice), portanto não demonstrava ausência de gráficos de tile. A descoberta e a validação na cópia experimental estão registradas abaixo; a amostra não transforma uma inspeção sintética em homologação geral.

**Avanço PASS-04 — rota observada ao tile superior, 2026-12-14:** no Test Play de uma cópia descartável, o percurso `(10,6)→(10,7)→(10,8)→(9,8)→(8,8)→(7,8)→(6,8)` foi realizado antes do movimento vertical sobre a borda de camada superior. O MCP retornou `PASSABLE` para a rota entre os mesmos extremos, com sequência de direções `down, down, left, left, left, left`; as arestas desconhecidas do evento Basement não afetaram esse caminho conhecido. O teste de fixture e o smoke MCP agora fixam o status, a revisão consistente e o caminho exato. O smoke também verifica limite de um nó: a mesma rota incompleta retorna `UNKNOWN/node_limit_reached`, sem alegar que seja inalcançável. A evidência da sessão gráfica e os resultados JSON ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-upper-priority-layer-2026-12-14/evidence/`. Isso avança uma rota conhecida e sua fronteira de custo; buscas de candidatos, outros eventos e cobertura geral de acessibilidade seguem parciais.

Naquele estado, R07 permanecia **IN_PROGRESS** porque a evidência diferencial de terreno, camadas, prioridades, autotiles, rotas e eventos era parcial, e B01 ainda era a próxima etapa. A decisão posterior fechou o escopo finito do MVP sem declarar cobertura geral e implementou R07-B01 somente em memória; o estado atual está resumido no início deste documento.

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

### Validação cardinal oeste no clone — 2026-12-13

- Baseline `main@eee2afc`; foi reutilizado somente o clone R01 no mapa `Brian's House` (ID 2), projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`, `snapshot_consistent=true`.
- O MCP release retornou `PASSABLE` para `(10,6)→(9,6)` e `(9,6)→(8,6)` e para a rota oeste `[(10,6),(9,6),(8,6)]`. No Test Play do RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 no Xephyr autenticado `:100`, o jogador partiu do início LMT `(10,6)` e avançou duas casas para oeste; a posição final visível concordou com a rota MCP.
- Editor e Test Play foram fechados sem salvar e o display dedicado foi parado. Preflight/postflight: clone 47/47 e projeto original 7/7 idênticos, sem symlinks, inclusões ou remoções. Evidências fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-cardinal-directions-2026-12-13/` (`mcp-cardinal-route.json`, `testplay-start.png`, `west-step.png`, `postflight-manifests.json`).
- A amostra confirma uma rota curta adicional e amplia a evidência de direção oeste, mas não cobre todas as direções, tiles, prioridades ou eventos. PASS-02/PASS-04/PASS-06 seguem `PARTIAL`; R07 permanece `IN_PROGRESS`.

### Limites de estado dinâmico e busca candidata — 2026-12-13

- No mesmo snapshot consistente do clone R01, `project_validate` retornou `ok` sem diagnósticos. No mapa 1 `Basement`, uma consulta de movimento sem estado de runtime retornou `UNKNOWN` por `autonomous_event_unmodeled`. No mapa 3 `World Map`, sem variável 100 a consulta retornou `UNKNOWN` por `event_runtime_state_unknown`; com variável 100=0 retornou `PASSABLE`, com 100=1 `UNKNOWN` por `event_movement_unmodeled`, e com 100=2 `UNKNOWN` por `autonomous_event_unmodeled`. O MCP não executa esses eventos.
- A busca de candidatos no mapa 2, centro `(8,6)`, origem `(10,6)`, raio 0 e limite 1, retornou `PASSABLE` para `(8,6)`, sem evento existente, com acesso adjacente `(8,5)` `PASSABLE` e `candidate_blocked_during_route=true` (18 nós). Isso verifica somente o cálculo read-only; não houve criação de NPC nem Test Play desse acesso.
- Evidência MCP e hashes inalterados em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-cardinal-directions-2026-12-13/mcp-event-candidate-limits.json`. Esses casos confirmam limites conservadores e uma amostra de candidato, mas não completam a cobertura de mapas/eventos. PASS-03/PASS-04/PASS-06 permanecem `PARTIAL`; R07 continua `IN_PROGRESS`.

### Limite da página condicional de ALEX — 2026-12-13

- **Baseline/alvo:** `main@87002e3`; somente o clone operacional R01, mapa 2 `Brian's House`. Projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`, `snapshot_consistent=true`. `event_read` mostra ALEX (evento 11) com página 1 sem condição e página 2 condicionada a variável 100 igual a 1.
- **MCP read-only:** para o movimento `(10,6)→(10,5)`, o estado de runtime omitido deu `UNKNOWN` por `variable_100_state_unknown`; variável 100=0 e 100=2 deram `BLOCKED` por `active_same_layer_event` (evento 11); 100=1 deu `PASSABLE`. O input hash permaneceu inalterado.
- **Test Play real:** RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 em Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado), com prefixo Proton temporário. No F9, foi definido apenas o estado de runtime 100=2. Partindo de `(10,6)`, uma tentativa para cima em direção a ALEX `(10,5)` deixou o jogador no tile de origem, concordando com `BLOCKED`. O valor foi descartado ao fechar Test Play; nenhum projeto foi salvo.
- **Integridade/limpeza:** clone 47/47 e projeto original 7/7 coincidiram integralmente com o preflight, sem symlinks, arquivos extras/ausentes ou hashes divergentes. Editor, Test Play, Openbox e Xephyr foram fechados normalmente; o prefixo temporário foi removido.
- **Evidências fora do Git:** `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-alex-page-boundary-2026-12-13/` contém `mcp-alex-page-unknown.json`, `testplay-var100-2-debug.png`, `testplay-var100-2-up.png` e manifestos preflight/postflight.
- **Estado:** o caso confirma a fronteira `=1` nesta página específica; não generaliza outras condições ou páginas. PASS-03/PASS-06 continuam **PARTIAL** e R07 permanece **IN_PROGRESS**.

### Smoke de fronteira Auto Start — 2026-12-13

- A validação `scripts/smoke_mcp_qa_fixture.py --passability-check` passou a sondar também o mapa 3 `World Map`, aresta `(10,6)→(10,7)`, na mesma sessão MCP read-only e revisão consistente do clone QA.
- Com variável 100 ausente, o resultado foi `UNKNOWN/event_runtime_state_unknown`; com 0, `PASSABLE`; com 1, `UNKNOWN/event_movement_unmodeled`; com 2, `UNKNOWN/autonomous_event_unmodeled`. O teste falha se identidade/revisão divergir, se o estado conhecido mudar ou se uma causa `UNKNOWN` desaparecer.
- A execução repetiu as quatro amostras já homologadas, o preview read-only, a busca consultiva e os checks de origem/ocupação. `write_applied=false`, `staging_status=not_staged`, `project_input_hashes_unchanged=true`; `Map0001.lmu` permaneceu em `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`. Nenhum Test Play novo foi realizado no World Map; os limites de PASS-03/PASS-06 permanecem e R07 continua `IN_PROGRESS`.

### Loop nos dois eixos — 2026-12-14

- **Sequência:** a auditoria da `main@01d0761` confirmou que R04-HARDEN já está aprovada na fronteira transacional; nenhuma rota de escrita foi chamada. R07 continuou em modo read-only.
- **Implementação:** `scroll_type=3` agora permite que movimento direto, BFS de rota e adjacência de entrada/interação de candidatos usem ambos os eixos quando a dimensão correspondente é maior que um. Dimensões unitárias, codificações desconhecidas e demais causas sem modelo seguem conservadoras. Testes Rust exercitam as quatro direções de movimento e rota, além de candidatos na borda.
- **Editor e runtime:** em uma cópia descartável do clone operacional, o RPG Maker 2003 Steam 1.1.2.1, via Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado), salvou `scroll_type=3` para `Brian's House` (mapa 2, 20×15). `lcf2xml --2k3 --encoding windows-1252` releu `scroll_type=3`; `RPG_RT.lmt` apontou o início alternadamente para `(0,4)` e `(11,0)`. No Test Play, `Left` partindo de `(0,4)` cruzou a borda e `Right` retornou à cena inicial; `Up` partindo de `(11,0)` cruzou para `(11,14)` e `Down` retornou à cena inicial. As capturas de runtime foram obtidas depois de restaurar a janela para contornar um redesenho incompleto do Wine/Xephyr; a orientação do personagem e o cenário visível confirmam cada travessia.
- **MCP versus Test Play:** uma sessão MCP stdio separada iniciou sem `--staging-root` e `--write-root`, anunciou 15 ferramentas e não incluiu recovery, approval, apply ou undo. `project_inspect` e `map_read` identificaram o mapa; a revisão `sha256:55d142e01eb3b9e3f6818ea2bc62bce451e7365812c737a47826044aea621363` permaneceu consistente. Os quatro movimentos das bordas retornaram `PASSABLE`; as rotas indicaram `left` e `up`; um candidato em cada eixo teve entrada e acesso adjacente `PASSABLE`. Isso concorda com o Test Play para movimento, sem alegar que um NPC foi criado ou que sua interação foi testada no RPG Maker.
- **Integridade:** o clone operacional (47/47) e o projeto original protegido (7/7) coincidiram com os hashes de preflight. Na cópia que o editor abriu, somente `Map0002.lmu` e `RPG_RT.lmt` diferem do preflight, correspondendo às configurações de loop e início do grupo; contagem 47/47, sem arquivos adicionados/removidos nem symlinks. O Test Play não deixou alterações adicionais. Capturas, respostas MCP, readbacks liblcf e hashes ficaram fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-double-loop-2026-12-14/runtime/`.
- **Estado:** PASS para essa amostra de loop duplo e para as respostas correspondentes do MCP. PASS-02/PASS-04/PASS-06 seguem parciais e R07 permanece `IN_PROGRESS`; outras bordas, máscaras, eventos, condições, mapas e estados de runtime ainda não estão homologados. R04-HARDEN não foi alterada e continua conforme o gate descrito no roadmap geral e no ADR 0006.


### Busca de candidatos através de loop — 2026-12-14

- **Implementação:** `mode=candidates` agora calcula raio Manhattan considerando o caminho cíclico nos eixos habilitados por `scroll_type=1`, `2` ou `3`, desde que cada eixo tenha mais de um tile. Coordenadas que podem ser alcançadas por offsets distintos são deduplicadas e mantêm a menor distância; a ordenação determinística continua por distância, linha e coluna.
- **Regressões:** casos com loop horizontal, vertical, duplo e sem loop conferem coordenadas na borda; mapas de dois tiles confirmam deduplicação/menor distância, e um eixo de um tile continua sem wrap.
- **MCP real:** o binário release, em processo stdio dedicado sem staging/write root, foi consultado na cópia R01 existente com `scroll_type=2`. A busca `center=(19,4)`, `origin=(19,4)`, `radius=1` incluiu `(0,4)` e retornou candidato, entrada e acesso de interação `PASSABLE`; a travessia `(0,4)→(19,4)` também retornou `PASSABLE`. O catálogo anunciou 15 ferramentas sem recovery/approval/apply/undo. Snapshot `sha256:196cc7f51ef423dcc7b7ac6b5352de39d20035e5dd8f1144e86db22955df3122`, consistente, e os 47 hashes de entrada permaneceram iguais. Evidência local fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-candidate-search-wrap-2026-12-14/mcp-candidate-radius-horizontal-loop.json`.
- **Loop duplo:** na cópia descartável do editor já homologada com `scroll_type=3`, o MCP release confirmou movimento vertical `(11,0)→(11,14)` e busca com raio 1 incluindo `(19,4)` desde `(0,4)` e `(11,0)` desde `(11,14)`. Ambos os candidatos tiveram ocupação, entrada e acesso `PASSABLE`; a busca não truncou. Snapshot `sha256:55d142e01eb3b9e3f6818ea2bc62bce451e7365812c737a47826044aea621363`, consistente, catálogo com 15 ferramentas somente leitura e 47/47 arquivos da cópia idênticos antes/depois. Evidência fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-double-loop-2026-12-14/runtime/candidate-radius-double-loop-2026-12-14.json`.
- **Gate:** o raio consultivo foi confirmado em loops horizontal e duplo e reaproveita homologação existente de movimento/interação na borda. Não houve Test Play de um NPC hipotético nos novos pontos; a cobertura geral de terreno, eventos e mapas continua limitada. R07 permanece `IN_PROGRESS`, e PASS-02/PASS-03/PASS-04/PASS-06 seguem parciais.

### Inventário de causas UNKNOWN — 2026-12-14

- O teste local percorreu 3.390 arestas internas no snapshot consistente `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`; os 47 arquivos do clone permaneceram inalterados. Mapa 1: 1.130 `UNKNOWN` por `autonomous_event_unmodeled`. Mapa 2: 890 `BLOCKED`, 232 `PASSABLE` e 8 `UNKNOWN`. Mapa 3: 1.130 `UNKNOWN` por `event_runtime_state_unknown`.
- O inventário de teste agora inclui causas aninhadas de terreno e evento e exige que cada análise incompleta tenha ao menos uma causa explícita. No mapa 2, as causas cobrem overrides gráficos/eventos em ALEX `(10,5)`, estado ausente de variável 100 e efeito não modelado do evento touch `Basement` em `(12,4)`; os contadores podem se sobrepor quando uma aresta tem múltiplas causas.
- O número anterior de 5 arestas inconclusivas no mapa 2 era de uma execução anterior, antes do tratamento de colisão na origem do evento; a revisão do projeto e seus arquivos continuam iguais. O inventário atual não deixa causas incompletas sem classificação. Isso melhora a auditoria, mas não reduz o escopo de `UNKNOWN` nem fecha PASS-03/06.

### Regressão da tabela de autotiles de parede — 2026-12-14

- O teste Rust percorre todas as 600 combinações das 12 faixas de IDs lower autotile `4000–4599` e IDs de forma `0–49`, usando `PASS_WALL` e camada superior com `PASS_ABOVE`. Para cada combinação, verifica as quatro direções cardeais (2.400 pares tile-direção). As 13 formas previstas pela referência do [EasyRPG Player](https://github.com/EasyRPG/Player/blob/master/src/game_map.cpp#L960-L984) (20–23, 33–37, 42, 43, 45 e 46) retornam `PASSABLE`; as 37 demais retornam `BLOCKED`. O teste também verifica o índice de máscara decodificado para cada faixa.
- `cargo test -p sgd-maker-project-core wall_autotile_openings_cover_all_supported_shapes_and_chipset_blocks` passou. Isso é evidência de regressão sintética e consistência do algoritmo de referência; não é homologação no RPG Maker. As amostras visuais confirmam somente os IDs explicitamente listados acima; outras formas, máscaras e prioridades permanecem pendentes. PASS-02/PASS-06 seguem `PARTIAL` e R07 continua `IN_PROGRESS`.

### Test Play de lower autotile ID 42 — 2026-12-14

- **Baseline e isolamento:** `main@45d3358248791a329f488fd566af94b3c820641e`. Reutilizei o clone operacional R01 como fonte de uma cópia descartável independente no prefixo Wine temporário, em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile42-2026-12-14/wineprefix/drive_c/users/joaofagner/Documents/RPG Maker 2003/SGD Maker R07 Autotile42`. Para impedir que `Documents` herdasse projetos do host, removi somente o symlink dentro desse prefixo e criei uma pasta isolada. O RPG Maker 2003 Steam 1.1.2.1 e Wine 10.0 foram executados no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O Test Play foi conferido pelo caminho exato do `RPG_RT.exe` nessa cópia antes de enviar entrada.
- **MCP sem capacidade de escrita:** o processo `target/debug/sgd-maker-mcp --project <cópia>` foi iniciado sem `--write-root` ou `--staging-root`, anunciou 15 ferramentas e não expôs recovery, approval, apply ou undo. `project_inspect` retornou `SGD Maker QA Fixture`, ID `sha256:14c713e063869a7c055957d111643c1ca0d7cee055d1159e1a53c711f9c79781`, revisão consistente `sha256:0a2dd70b21aec0ad552e268dc62f2b726bd28892654410727b6963bccc83d8cd`, sem diagnósticos. `map_read` identificou `Brian's House` (mapa 2, 20×15). `map_passability` retornou `PASSABLE` para `(10,13)→(10,12)` e o retorno `(10,12)→(10,13)`; o destino do primeiro movimento é lower autotile ID 42, máscara 15, sem colisão de evento.
- **Regressão Rust da fixture:** `r01_fixture_passability_matches_the_recorded_movement_samples` agora valida ambas as direções, o ID bruto `4242`, a forma 42 e a máscara 15. `env SGD_MAKER_R07_QA_FIXTURE='/home/joaofagner/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture' cargo test -p sgd-maker-project-core r01_fixture_passability_matches_the_recorded_movement_samples -- --ignored --nocapture` passou (1 teste); a fixture permaneceu inalterada.
- **Test Play real:** no editor, defini o início do jogador em `(10,13)` na cópia e salvei. O jogo iniciou nessa posição; uma entrada `Up` levou o jogador ao tile `(10,12)` e `Down` o trouxe de volta a `(10,13)`. As imagens de início e retorno têm o mesmo SHA-256; a captura intermediária mostra o jogador no destino. Nenhuma tecla foi enviada ao projeto anterior encontrado no `Documents` do host. O Test Play e o editor foram fechados normalmente.
- **Integridade:** os manifestos registrados confirmam o clone operacional sem alterações (47/47) e o projeto original sem alterações (7/7), comparados ao postflight mais recente. A cópia experimental permaneceu em 47 arquivos e não mudou durante o Test Play. O salvamento de preparação nessa cópia alterou apenas o payload `Map.save_count_2k3e` de `Map0002.lmu` e `TreeMap.start.Start.party_y` de `RPG_RT.lmt`; a auditoria estrutural dos dois arquivos terminou sem diagnósticos. Não inferi preservação geral de payloads desconhecidos.
- **Evidências locais (fora do Git):** `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile42-2026-12-14/evidence/editor-r07-autotile42/` contém `summary.json`, respostas MCP, caminho do processo, hashes de pre/post-save e capturas `start-position-editor.png`, `testplay-start.png`, `testplay-after-up.png` e `testplay-return-down.png`.
- **Limite:** esta é uma confirmação visual de uma forma e um par de tiles, além do teste sintético de 600 combinações de tile verificadas em quatro direções (2.400 pares tile-direção). Não comprova os demais autotiles, máscaras, prioridades, mapas ou estados de eventos. PASS-02/PASS-06 continuam `PARTIAL`; R07 permanece `IN_PROGRESS`, sem mudança na fronteira de escrita.


### Ocupação candidata por página ativa — 2026-12-14

- `event_collision_index` marcava a coordenada como ocupada antes de resolver a página ativa. Isso podia rejeitar como `BLOCKED` um evento cuja condição conhecida desativava todas as páginas, e classificar como ocupado um evento cuja página permanecia indeterminada.
- A indexação agora só marca como ocupante uma página ativa. Páginas conhecidas inativas não ocupam e não deixam uma localização ausente contaminar a busca. Evento ativo confirmado na coordenada candidata mantém `BLOCKED`, mesmo se outro evento tiver localização desconhecida; página indeterminada no candidato ou evento potencialmente ativo sem coordenadas mantém `UNKNOWN`. A regressão atravessa a resposta completa de candidatos para os estados de runtime inativo, ativo e ausente, incluindo os casos com coordenadas ausentes.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passaram: 173 testes aprovados, 0 falhas, 2 ignorados (fixtures locais). Nenhum projeto ou arquivo LCF foi alterado; este caso é sintético e não substitui o Test Play.
- A correção melhora PASS-04, mas PASS-02/03/04/06 continuam parciais; R07 permanece `IN_PROGRESS` até ampliar a evidência de terreno, prioridades, eventos, rotas e interação.

### Reteste read-only do clone R01 — 2026-12-14

- Na `main@3f112c8`, os dois testes locais ignorados passaram usando o clone R01 existente: `r01_fixture_passability_matches_the_recorded_movement_samples` e `r01_fixture_in_bounds_edge_inventory_is_consistent`. O snapshot permaneceu consistente (`sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`) e os 47 hashes da fixture foram iguais antes/depois.
- O inventário read-only percorreu 3.390 arestas: mapa 1, 1.130 `UNKNOWN` por evento autônomo; mapa 2, 890 bloqueadas, 232 passáveis e 8 desconhecidas; mapa 3, 1.130 desconhecidas por estado de runtime. Todas as arestas incompletas tiveram causa registrada. As amostras de movimento R01 e autotiles 33/35/42 foram repetidas; a rota que atravessaria Basement continuou `UNKNOWN`.
- Esta execução não abriu o RPG Maker nem substitui Test Play. Reconfirma os dados e o analisador somente leitura após a correção; a cobertura funcional continua parcial e R07 `IN_PROGRESS`.

### Amostras adicionais — lower autotiles ID 43 e 45 — 2026-12-14

- **Baseline e isolamento:** `main@c3ddad52d99fe5540c727b2be23628a0325d285f`. Usei uma cópia descartável independente do clone operacional R01, sem symlinks, aberta no RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O Test Play foi verificado pelo caminho do executável e pelo `DISPLAY`; o projeto protegido não foi aberto nem escrito.
- **MCP e movimento:** uma sessão read-only sem `--write-root` nem `--staging-root` anunciou 15 ferramentas, sem ferramentas de escrita; `project_validate` retornou `ok` sem diagnósticos e o snapshot permaneceu consistente. No mapa 3 `World Map`, `(6,1)→(5,1)` foi `PASSABLE` sobre lower tile 4143/autotile ID 43/máscara 15; `(5,1)→(6,1)` foi `PASSABLE` sobre lower tile 4145/autotile ID 45/máscara 15. O Test Play real mostrou o jogador avançando uma casa para oeste e retornando para leste.
- **Integridade:** a cópia tinha 47 arquivos antes/depois e não possuía symlinks. Os hashes do clone operacional (47 arquivos) e do projeto protegido (7 arquivos) coincidiram integralmente com seus manifestos. Os arquivos da cópia permaneceram estáveis durante o Test Play; a preparação do ponto inicial ocorreu apenas nela e alterou estruturalmente `RPG_RT.lmt` e o contador `Map0003.lmu`. Nenhum asset ou cópia de projeto foi versionado.
- **Regressão:** o teste local ignorado `r01_fixture_passability_matches_the_recorded_movement_samples` foi executado explicitamente com a fixture e passou (1 aprovado, 0 falhas); as novas asserções cobrem as duas arestas no mapa 3 e `ensure_unchanged` confirmou os 47 hashes estáveis.
- **Evidências locais:** o resumo JSON, respostas MCP, hashes, readbacks XML/LCF e capturas `editor-saved.png`, `testplay-start.png`, `testplay-after-left-held.png` e `testplay-return-right.png` estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile39-2026-12-14/evidence/autotile43-45/`.
- **CI:** Rust CI #137 passou para `bd8acac` ([execução](https://github.com/fagworio/sgd-maker/actions/runs/49233226796)).
- **Limite:** a amostra valida apenas duas transições numa cópia e não generaliza para todas as formas/máscaras, prioridades, eventos ou mapas. PASS-02/PASS-06 continuam **PARTIAL**, R07 continua **IN_PROGRESS** e nenhuma capacidade de escrita foi habilitada.

### Amostra adicional — lower autotile ID 32 — 2026-12-14

- **Baseline e isolamento:** `main@1e82ae0`. Usei uma cópia descartável da fixture R01 em prefixo Wine dedicado, aberta no RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). Janela, diretório do processo e comando Test Play apontaram à cópia; o projeto protegido não foi aberto.
- **MCP e Test Play:** no mapa 2 `Brian's House`, o início foi salvo em `(18,2)` somente na cópia e relido via `lcf2xml`. MCP read-only, com 15 ferramentas e snapshot consistente, classificou `(18,2)→(17,2)` como `BLOCKED` pelo lower tile 4532/autotile ID 32/máscara 48; colisão de evento não era necessária. O Test Play manteve o personagem em `(18,2)` ao pressionar Left. O controle `(18,2)→(18,3)` foi `PASSABLE` pelo lower tile 4066/autotile ID 16/máscara 15, e Down avançou uma casa. O movimento e o MCP concordaram.
- **Regressões e integridade:** o teste diferencial da fixture fixa ambos os resultados e detalhes do destino; `scripts/smoke_mcp_qa_fixture.py --passability-check` consulta as mesmas arestas. O teste Rust ignorado passou com a fixture-base, que permaneceu 47/47 hashes iguais. A cópia experimental tinha 47 arquivos; alterações de preparação ficaram limitadas à posição/estado de interface no LMT e ao contador de salvamento do mapa 2. Nenhum arquivo de jogo foi alterado pelo Test Play.
- **Evidências e limite:** capturas, JSON MCP, readbacks e manifestos estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile32-2026-12-14/evidence/`; os hashes das capturas estão no DEVLOG. A amostra cobre um bloqueio e um controle em um mapa, sem generalizar para demais formas, máscaras, prioridades, eventos ou mapas. PASS-02/PASS-06 permanecem **PARTIAL**, R07 continua **IN_PROGRESS** e o MCP permanece read-only.

### Amostra adicional — lower autotile ID 46 — 2026-12-14

- **Baseline e isolamento:** `main@dd395e6`. A partir do clone R01, usei somente a cópia descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile46-2026-12-14/project/SGD Maker QA Fixture`, sem symlinks. O RPG Maker 2003 Steam 1.1.2.1 e o runtime rodaram via Wine 10.0 no Xephyr `:100` (1280×900, Openbox, Xauthority privada, TCP desabilitado). O LMT confirmou o início no mapa 3 `World Map`, posição `(10,8)`.
- **MCP e Test Play:** o MCP release read-only, sem roots de escrita/staging, anunciou 15 ferramentas e manteve `snapshot_consistent=true` na revisão `sha256:0adae4f908e362923d7f65f15e27256ab285363cf1287323f574e82290906ea7`. `map_passability` retornou `PASSABLE` em `(10,8)→(9,8)` (esquerda) e `(9,8)→(10,8)` (direita). A entrada em `(9,8)` usa lower tile 4096/autotile ID 46/máscara 15; não há colisão de evento. O ponto inicial foi salvo pelo editor; o Test Play foi iniciado pelo `RPG_RT.exe TestPlay ShowTitle FullScreen` da cópia descartável. Left avançou o jogador uma casa e Right retornou à posição inicial, em acordo com o MCP.
- **Integridade e limites:** a cópia tinha nove arquivos e nenhum symlink; somente `Map0003.lmu` e `RPG_RT.lmt` diferem do preflight por causa do ponto inicial temporário e do contador de salvamento do editor. O readback estrutural manteve as camadas e os eventos do mapa 3. Capturas, respostas MCP, XMLs e manifestos ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile46-2026-12-14/evidence/`; `autotile46-postflight-20261214.json` inclui os hashes das capturas. Esta amostra confirma apenas o par de arestas testado; PASS-02/PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP segue read-only.

### Amostra adicional — lower autotile ID 46 com máscara 0 — 2026-12-14

- **Baseline e isolamento:** `main@69c5658`. Usei uma segunda cópia descartável independente do clone R01 em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-upper-priority-2026-12-14/project/SGD Maker QA Fixture`; os 47 arquivos foram copiados com hashes idênticos à fonte e sem symlinks. O RPG Maker 2003 Steam 1.1.2.1 rodou via Wine 10.0 no Xephyr `:100` (1280×900, Openbox, Xauthority privada, TCP desabilitado).
- **Preparação no editor:** o editor salvou o início no mapa 3 `World Map`, `(4,3)`. `lcf2xml` releu `party_map_id=3`, `party_x=4`, `party_y=3`. O Test Play foi iniciado pela barra de ferramentas do editor; o processo `RPG_RT.exe TestPlay ShowTitle FullScreen` apontava para essa cópia.
- **MCP e Test Play:** o MCP release read-only, sem roots de escrita/staging, anunciou 15 ferramentas e manteve snapshot consistente na revisão `sha256:f91dce3036904fa9f7ce44f0c5efa58109b8c6974a6666ac1c02df6a2a584cc9`. `map_passability` retornou `PASSABLE` para `(4,3)→(4,2)` e `(4,2)→(4,3)`, usando lower ID 42/tile 4142/máscara 15 como acesso. Para `(4,2)→(3,2)`, retornou `BLOCKED` pelo destino lower ID 46/tile 4196/máscara 0 (`lower_layer_direction_block`); a colisão de evento foi `NOT_NEEDED`. No Test Play, Up moveu `(4,3)→(4,2)`, Left não moveu o jogador para `(3,2)`, e Down o devolveu a `(4,3)`.
- **Integridade e regressão:** o clone experimental manteve 47 arquivos e zero symlinks. Somente `Map0003.lmu` e `RPG_RT.lmt` diferem do preflight por causa do ponto inicial e do contador de salvamento do editor; os hashes da cópia ficaram idênticos durante o Test Play e seu encerramento. O teste local ignorado `r01_fixture_passability_matches_the_recorded_movement_samples` passou, e o smoke release `scripts/smoke_mcp_qa_fixture.py --passability-check` passou 15 movimentos e uma rota, manteve `write_applied=false` e hashes de entrada inalterados. O teste agora fixa também a aproximação/retorno ID 42 e o bloqueio ID 46/máscara 0.
- **Evidências e limite:** capturas, respostas MCP, conversões LCF e manifestos ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-upper-priority-2026-12-14/evidence/`; `r07-id46-mask0-postflight.json` registra os hashes das capturas e o resultado. A amostra valida uma orientação/máscara do ID 46 e um acesso ID 42; não generaliza para demais direções, máscaras, prioridades, classes, mapas ou eventos. PASS-02/PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP continua read-only.

### Contraprova de saída — lower autotile ID 46/máscara 0 — 2026-12-14

- Em cópia descartável independente do clone R01, o Test Play no RPG Maker 2003 Steam 1.1.2.1, via Wine 10.0 no Xephyr `:100`, manteve o jogador em `(3,2)` ao pressionar Right para `(4,2)`. A origem era o lower tile 4196/autotile ID 46/máscara 0; o destino era o piso ID 42/tile 4142/máscara 15.
- MCP release stdio, iniciado somente com `--project`, anunciou 15 ferramentas sem escrita. Na revisão consistente `sha256:26fa500288fb0dcc0bd7fc19d477d102837f0337c8f6d1bc913b355f1958c1b6`, `(3,2)→(4,2)` retornou `BLOCKED`, `lower_layer_direction_block`, `event_collision=NOT_NEEDED`. A resposta tinha `snapshot_consistent=true` e hashes de entrada inalterados.
- A cópia foi criada dos 47 arquivos da fixture com hashes iguais e sem symlinks. O editor alterou somente `Map0003.lmu` e `RPG_RT.lmt` para preparar o início temporário; os hashes dos 47 arquivos após o Test Play coincidem com o estado salvo pelo editor. Capturas, respostas MCP e manifestos ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-id46-reverse-exit-2026-12-14/evidence/`.
- O teste R01 de fixture e `scripts/smoke_mcp_qa_fixture.py --passability-check` verificam essa saída bloqueada, incluindo origem, destino, tiles, máscara, regra e ausência de colisão de evento. Esta é uma única contraprova direcional: PASS-02/PASS-06 permanecem **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP segue somente leitura.

### Saída do Basement após o ramo “No” — 2026-12-14

- **Baseline e isolamento:** `main@981d93a`. Usei a cópia descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-basement-exit-on-start-2026-12-14/project/SGD Maker QA Fixture`, criada a partir do clone operacional R01. O preflight registrou 47 arquivos com hashes iguais à fonte e nenhum symlink. O projeto original não foi aberto; seus 7 arquivos continuaram iguais ao manifesto protegido de 2026-12-12.
- **MCP read-only:** `target/release/sgd-maker-mcp --project <cópia>` foi iniciado sem `--write-root` e sem `--staging-root`; `tools/list` anunciou 15 ferramentas e nenhuma de recovery, approval, apply ou undo. O snapshot permaneceu consistente: projeto `sha256:78b129ab9b1ca8460d98b0b381a9ed431e5e2101405abb50a1bebf35f030371`, revisão `sha256:6e77590ed3cc9a3708e10be759babbb617af7953c4c1277ec8b9733831b6e7aa`. `event_read` identificou o evento 18 `Basement`, mapa 2 `(12,4)`, trigger `touched`, layer `same`, com pergunta e opções Yes/No. `map_passability` classificou `(12,5)→(12,4)` como `UNKNOWN` por `event_trigger_effect_unmodeled` e `(12,4)→(12,5)` como `PASSABLE`.
- **Test Play real:** RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 no Xephyr autenticado `:100`, resolução 1280×900 e TCP desabilitado. A partir de `(12,5)`, mantive Up por 100 ms e o prompt “Do you want to go down the basement?” apareceu. Selecionei “No”; não houve transferência. Depois, mantive Down por 100 ms e o personagem avançou um tile para sul, saindo do evento. As capturas de prompt, seleção No, fim do ramo e movimento de saída estão em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-basement-exit-on-start-2026-12-14/evidence/basement-no-exit-2026-12-14/`; `evidence.json` registra os SHA-256.
- **Integridade e limite:** a cópia terminou com 47 arquivos, sem symlinks, inclusões ou remoções; somente `Map0002.lmu` e `RPG_RT.lmt` diferem do preflight pela preparação do ponto inicial no editor. O projeto original coincide com o manifesto prévio de 7 arquivos. A evidência fecha somente a saída visual deste evento após o ramo No; não modela seus efeitos na entrada, não prova outros eventos, rotas, máscaras ou prioridades. PASS-02/03/04/06 seguem **PARTIAL** e R07 permanece **IN_PROGRESS**; MCP continua read-only.

### Lower autotile ID 20, máscara 15 — 2026-12-14

- Em uma cópia descartável independente do clone R01, o RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0/Xephyr `:100` iniciou no mapa 3 `World Map`, `(10,4)`, conforme a barra do editor e o readback LMT.
- O MCP read-only anunciou 15 ferramentas e manteve `snapshot_consistent=true` na revisão `sha256:7670525be8df4f6cbbb58d974428c14120c9d7e7e46bf65c908c2797f728b50e`. Com variável 100=0, `(10,4)→(9,4)` e `(9,4)→(10,4)` foram `PASSABLE`; a entrada chega ao lower tile 4120/autotile ID 20/máscara 15. O Test Play moveu Left uma casa e Right de volta.
- O postflight da cópia manteve 47 arquivos e nenhum symlink. Apenas `Map0003.lmu` e `RPG_RT.lmt` mudaram em relação ao preflight, respectivamente pelo contador de salvamento e pelo início temporário/nó ativo do editor. Capturas, JSON MCP, readback e manifestos estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile20-2026-12-14/evidence/autotile20-testplay-2026-12-14/`.
- Esta é uma amostra positiva adicional; não fecha as demais formas/máscaras, regras de prioridade, eventos ou cobertura dos mapas. PASS-02/03/04/06 continuam **PARTIAL** e R07 permanece **IN_PROGRESS**.

### Condição de presença de ator — ALEX — 2026-12-14

- **Cópia e revisão:** RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 em Xephyr `:100` (1280×900). A cópia usada foi `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-item-actor-conditions-2026-12-14/SGD Maker QA Fixture Item Actor`. O Project Core identificou ALEX (mapa 2, evento 11, `(10,5)`), página 1 condicionada a `actor_id=1` e página 2 preservada com variável 100 igual a 1.
- **MCP read-only:** 15 ferramentas anunciadas, sem stage/approval/apply/undo. Snapshot consistente, projeto `sha256:4c34f04da7daff4f007babd664968d060b856310783cd34ece580c55036fcda8`, revisão `sha256:b9826dbb57ccc6b5ee0d55b16169ddbb389b7e94c2b6c66332be5be3d34df7b3`. Para `(10,6)→(10,5)` com variável 100=0, a presença de Brian ausente retornou `PASSABLE`; presente retornou `BLOCKED`. Os hashes de entrada permaneceram estáveis durante as chamadas.
- **Test Play:** o runtime iniciado pelo editor na cópia bloqueou a entrada em ALEX com a condição ativa; a interação do tile adjacente abriu a fala “RPG Maker 2003 ver 1.12a Update has been released!”. Não foi executado um Test Play com o ator ausente, nem um caso de condição por item.
- **Integridade:** a fixture-base coincidiu com o manifesto R01 (47/47) e o projeto original protegido também (7/7); nenhum tinha symlink ou divergência. A cópia experimental contém 47 arquivos e nenhum symlink. Só `Map0002.lmu` e `RPG_RT.lmt` diferem do preflight, devido à edição de ALEX e à preparação/salvamento do ponto inicial no editor; os hashes estão no JSON de evidência.
- **Evidências locais:** `evidence/mcp-actor-condition-query.json`, `evidence/project-inspect.json` e `evidence/item-actor-testplay-evidence.json`, junto às capturas `sgd-maker-r07-actor-testplay-start.png`, `sgd-maker-r07-actor-testplay-after-up.png` e `sgd-maker-r07-actor-interact.png`, ficam fora do Git no diretório da experiência acima. Os SHA-256 das capturas estão no manifesto JSON.
- **Gate:** a amostra confirma um ator, uma página e uma aresta; não fecha a cobertura de condições dinâmicas. Itens ainda têm apenas cobertura sintética. PASS-03/PASS-06 permanecem **PARTIAL**, R07 permanece **IN_PROGRESS**, e o MCP continua read-only.

### Condição de switch de evento — 2026-12-14

- **Cópia e editor:** usei `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-switch-condition-2026-12-14/SGD Maker QA Fixture`, cópia descartável independente do clone R01. RPG Maker 2003 Steam 1.1.2.1, Wine 10.0 do sistema, Xephyr `:100` em 1280×900 com Xauthority privada e TCP desabilitado. A janela e o processo apontaram à cópia. A fixture de referência permaneceu 47/47 hashes iguais ao manifesto inicial.
- **Mudança isolada:** a página 1 de ALEX (mapa 2, evento 11, `(10,5)`) passou a exigir switch 0001 ON; a página 2 continuou exigindo variável 100=1. O readback `inspect` confirmou as duas condições; apenas `Map0002.lmu` mudou no clone de teste (`b24ea023…ac810e4f` → `50795788…a03d30`). `audit-lcf` retornou `ok` sem diagnósticos, mas registrou 324 payloads opacos.
- **MCP:** sessão estritamente read-only, revisão consistente `sha256:f3e7a6112fd5b0fa6e91077dc9df767846fd972c91f0f44b79fb9c4506d9f0c8`. Para `(10,6)→(10,5)`, OFF com variável 100=0 deu `PASSABLE`; ON deu `BLOCKED` por `active_same_layer_event`; switch desconhecido deu `UNKNOWN` (`switch_1_state_unknown`).
- **Test Play:** com switch OFF, Up entrou em ALEX. Em uma segunda execução, F9 mostrou o switch inicialmente OFF; ativei 0001 antes de mover, ALEX ficou visível e Up deixou o jogador em `(10,6)`. Assim, os dois estados concordaram com o MCP para esta aresta. Capturas e respostas completas estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-switch-condition-2026-12-14/evidence/`.
- **Prioridade e conjunção fail-closed:** `unknown_higher_priority_page_does_not_fall_through_to_unconditional_page` fixa `UNKNOWN` para página superior sem estado de switch, sem cair numa inferior incondicional; ON seleciona a superior, OFF a inferior. `multiple_switch_conditions_require_both_known_switches_to_be_on` fixa condições A+B: ambos ON ativam; um OFF desativa; os dois ausentes retornam `UNKNOWN`; e B OFF com A ausente torna a página superior inativa, permitindo selecionar a inferior incondicional.
- **Estado/gate:** evidência diferencial adicional para uma página/switch; não generaliza a eventos paralelos, condições combinadas ou execução de comandos. PASS-03/PASS-06 continuam `PARTIAL`; R07 segue `IN_PROGRESS` e o MCP permanece read-only.

### Condição de presença de item — ALEX — 2026-12-14

- **Clone e MCP:** na cópia descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-item-condition-testplay-2026-12-14/project/SGD Maker QA Fixture`, um processo stdio foi iniciado somente com `--project` para essa raiz. `project_inspect` retornou snapshot consistente, project ID `sha256:fac5d4b17e5242bb52576320c18c3c66c057f715d9116356f845ed9aa7f92e63` e revisão `sha256:97a8ca594fa91c785d5fdb2ba0991f63c8720ff7eec2cf8afebddc7b03c98390`. `event_read` confirmou a página 1 de ALEX exigindo item ID 1 e a página 2 preservando variável 100 igual a 1. O evento auxiliar 20 em `(8,5)` foi lido com comando de alteração de itens `10320`; o processo MCP não tinha ferramentas de escrita.
- **Test Play:** RPG Maker 2003 Steam 1.1.2.1/Wine 10.0 no Xephyr `:100` exibiu o diálogo da página 1 de ALEX após a interação auxiliar. Como essa página requer a Potion ID 1, o motor selecionou a condição positiva. A UI de inventário não foi aberta; não afirmamos uma leitura direta da posse.
- **Integridade/evidência:** o clone permaneceu com 47 arquivos e sem symlinks; somente `Map0002.lmu` difere do preflight (`b24ea023…ac810e4f` → `d80b09d3…e2ca31`), devido à condição experimental e ao evento auxiliar. JSON e captura com hash ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-item-condition-testplay-2026-12-14/evidence/` (`item-condition-testplay-2026-12-14.json`, `item-condition-with-potion-alex-page1-testplay.png`, SHA-256 `fe58c31c…64715546`).
- **Limite:** fecha somente esta amostra de página condicionada por item. PASS-03/PASS-06 continuam **PARTIAL**, R07 fica **IN_PROGRESS** e o MCP padrão continua read-only.

### Passagem sob upper tile sem `PASS_ABOVE` — 2026-12-14

- **Cópia e ambiente:** usei `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile34-2026-12-14/wineprefix/drive_c/users/joaofagner/Documents/RPG Maker 2003/SGD Maker R07 UpperPriority`, cópia descartável do clone R01. RPG Maker 2003 Steam 1.1.2.1 executado com Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, Openbox). A raiz do projeto e a cópia foram confirmadas pelo caminho aberto pelo processo.
- **Movimento real:** partindo de `(10,6)`, percorri dois passos Down e quatro Left até `(6,8)`. No Test Play, Down avançou para `(6,9)` e Up retornou a `(6,8)`. O destino fica parcialmente encoberto pela borda inferior do cenário; os quadros antes, durante e após o retorno mostram o passo e a posição restaurada. O editor e Test Play foram fechados normalmente, sem salvar.
- **MCP read-only:** um processo dedicado iniciado somente com `--project <cópia>` anunciou 15 ferramentas, sem staging ou permissões de escrita. `snapshot_consistent=true`, projeto `sha256:a91bf4dc7f55aa9d8eaf68c71aa1e82c3dcbabeaed8252cf85f5bceafee4f437`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`. `(6,8)→(6,9)` e o retorno foram `PASSABLE`, sem colisão de evento: a origem tem upper tile 10100/máscara 15, sem flag `PASS_ABOVE`; o destino tem lower tile 4533/autotile ID 33/máscara 48. As respostas completas e hashes das capturas estão em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-upper-priority-layer-2026-12-14/evidence/mcp-results.json`.
- **Integridade e regressão:** após o Test Play, a cópia e o clone-fonte tinham o mesmo conjunto e hash dos 47 arquivos, sem symlinks (`integrity-postflight.json`). Capturas: `testplay-origin-6-8.png`, `testplay-down-to-6-9.png` e `testplay-up-return-6-8.png`. O teste `r01_fixture_passability_matches_the_recorded_movement_samples` e o smoke MCP agora verificam essas duas direções e os tiles/máscaras correspondentes; o smoke passa a cobrir 22 movimentos.
- **Limite:** esta é uma combinação adicional de direção/camada e uma amostra da abertura ID 33; não generaliza para todas as flags de prioridade ou formas de autotile. PASS-02 e PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS**, e o MCP normal continua somente leitura.

### Condição combinada de switches A+B — ALEX — 2026-12-14

- **Cópia e condição:** RPG Maker 2003 Steam 1.1.2.1, Wine 10.0 e Xephyr `:100` (1280×900). Na cópia descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-switch-ab-condition-2026-12-14/SGD Maker QA Fixture`, a página 1 de ALEX (mapa 2, evento 11, `(10,5)`) exige os switches 0001 e 0002; a página 2 preserva variável 100 igual a 1. Editor e Test Play apontaram para essa cópia. A fixture-fonte não foi modificada.
- **MCP e comparação real:** a sessão stdio read-only confirmou snapshot consistente, projeto `sha256:69aa16240f7ed909e857912769ffc809574936938081735b5c7cef4b7bc62ff9` e revisão `sha256:2045924d0698cc0a7527988d039d3b26bde4bd8a33edf32f6ad277a1044ec9ac`. Para `(10,6)→(10,5)` com variável 100=0, ambos ON retornaram `BLOCKED`; A ON/B OFF, A OFF/B ON e ambos OFF retornaram `PASSABLE`. Em Test Play iniciado do zero, F9 confirmou variável 100=0 e os quatro movimentos visuais concordaram com a matriz MCP.
- **Integridade e artefatos:** baseline e cópia têm 47 arquivos e nenhum symlink; somente `Map0002.lmu` mudou (`5079578848c875cd033ae4a8c3cac97bf4553c33714fbc42b6c4df1c85a03d30` → `80e1ce883d49eaa4e5b1a6e8b6b620be94efdb33c6200d5a78ba1753df00b217`). Capturas com SHA-256, readback MCP e diff de inventário estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-switch-ab-condition-2026-12-14/evidence/` (`switch-a-b-condition-evidence.json`).
- **Limite/gate:** confirma uma página, um evento e uma aresta sob quatro combinações de dois switches; não cobre efeitos de evento, outras páginas/mapas nem todas as interações com terreno. PASS-03 e PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP continua read-only.

### Lower autotile ID 36, máscara 15 — movimento e retorno — 2026-12-14

- **Isolamento:** usei uma cópia descartável independente do clone R01 em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile36-wall-2026-12-14/SGD Maker QA Fixture`. RPG Maker 2003 Steam 1.1.2.1 rodou via Wine 10.0 do sistema no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O servidor MCP dedicado recebeu somente `--project <cópia>` e expôs 15 ferramentas, sem roots de escrita. A fixture-fonte manteve os mesmos 47 hashes do preflight, sem symlinks.
- **MCP e Test Play:** o snapshot consistente identificou o projeto `sha256:079581485e80f5bca368aa4709f713235e8f81bafeeb704bb352e44d8e463b40`, revisão `sha256:fdf6086ab4e2a2c8ba77bd874fc256073e93e5db64911a087abddbd95c94568e`, mapa 2 com chipset `Interior`. Para `(10,13)→(11,13)`, o MCP retornou `PASSABLE`; o destino tem lower tile 4236/autotile ID 36/máscara 15, upper tile 10000/máscara 31 e nenhuma colisão de evento. A volta `(11,13)→(10,13)` também foi `PASSABLE`. No Test Play real, Right moveu o personagem à célula-alvo e Left o trouxe de volta; as capturas têm seus SHA-256 nos arquivos externos de evidência.
- **Readback/integridade:** `lcf2xml` 0.8.1 com `windows-1252` confirmou início temporário no mapa 2 `(10,13)`. A cópia terminou com 47 arquivos, sem symlinks; somente `RPG_RT.lmt` mudou o início de `y=6` para `y=13` e `Map0002.lmu` incrementou `save_count_2k3e` de 169 para 172, sem outras diferenças semânticas XML. A fixture-fonte correspondeu integralmente ao manifesto inicial. MCP, readback, inventários e imagens ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile36-wall-2026-12-14/evidence/`.
- **Limite/gate:** esta amostra comprova uma passagem e o retorno sobre ID 36/máscara 15 neste mapa; não cobre as outras direções, máscaras, camadas ou formas. PASS-02/PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP de projeto segue read-only.

### Lower autotile ID 38, máscara 15 — movimento e retorno — 2026-12-14

- **Isolamento:** em uma nova cópia independente do clone R01 (`~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile38-2026-12-14/SGD Maker QA Fixture`), usei RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O editor abriu a cópia, salvou apenas o início temporário no mapa 3 e foi fechado normalmente. O Test Play apontou ao `RPG_RT.exe` da cópia, iniciou com `ShowTitle FullScreen` e também foi fechado normalmente.
- **MCP e Test Play:** sessão stdio read-only com `--project <cópia>`, 15 ferramentas e sem roots de escrita. O snapshot consistente foi projeto `sha256:36fdf562ce06b67111a6166749f43ecdc774384928fb3bed2036c009c49b33ff`, revisão `sha256:c4223059d5fe0b3ce9fdaa28f074b718f46f065114b09afba642956fd3fea63b`. No mapa 3 `World Map`, MCP retornou `PASSABLE` para `(11,7)→(12,7)` e a volta; o destino da entrada é lower tile 4138/autotile ID 38/máscara 15, sem colisão de evento. No Test Play, Right avançou de `(11,7)` para `(12,7)` e Left retornou ao início.
- **Readback/integridade:** `lcf2xml` 0.8.1 (`windows-1252`) confirmou início no mapa 3 `(11,7)`. A cópia terminou com 47 arquivos, sem symlinks. Apenas o início/nó ativo em `RPG_RT.lmt` e o contador `save_count_2k3e` de `Map0003.lmu` mudaram semanticamente; o Test Play não salvou jogo. A fixture-fonte permaneceu igual ao manifesto inicial, 47/47. JSON, hashes e capturas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile38-2026-12-14/evidence/`.
- **Limite/gate:** confirma somente estas duas arestas do autotile ID 38/máscara 15. PASS-02/PASS-06 permanecem **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP continua read-only.

### Lower autotile ID 44, máscara 15 — movimento e retorno — 2026-12-14

- **Isolamento:** usei a cópia descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile44-2026-12-14/SGD Maker QA Fixture`, feita do clone R01 com 47 arquivos e sem symlinks. RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 executou em Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O editor abriu essa cópia, salvou o início temporário e foi fechado normalmente; Test Play também usou o runtime da cópia.
- **MCP e Test Play:** MCP stdio estritamente read-only (`--project <cópia>`, sem roots de escrita), 15 ferramentas, snapshot consistente: projeto `sha256:5527ea7944a0de346da506a96438aea5058b18de8f72e00de3f61012316ad81a`, revisão `sha256:21dcbefa7d1910fb322864bb051cd721a83da08688ad9b38c2b88d137fe9a935`. No mapa 3 `World Map`, `(12,10)→(11,10)` e retorno foram `PASSABLE`, sem colisão. A célula de entrada é lower tile 4244/autotile ID 44/máscara 15; a volta chega ao lower tile 4140/ID 40/máscara 15. O Test Play moveu Left para `(11,10)` e Right de volta a `(12,10)`.
- **Readback/integridade:** `lcf2xml` 0.8.1 (`windows-1252`) confirmou o início temporário em mapa 3 `(12,10)`. A cópia terminou com 47 arquivos, sem symlinks; só `RPG_RT.lmt` alterou nó ativo/início e `Map0003.lmu` incrementou `save_count_2k3e` de 139 para 141. Não foi salvo jogo no runtime. A fixture-fonte permaneceu igual ao manifesto (47/47). Respostas MCP, XML lido, hashes e capturas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile44-2026-12-14/evidence/`.
- **Limite/gate:** valida apenas as duas arestas e máscaras desta amostra. PASS-02/PASS-06 permanecem **PARTIAL**, R07 permanece **IN_PROGRESS**, e o MCP segue read-only.

### Lower autotile ID 24, máscara 15 — movimento na borda — 2026-12-14

- **Isolamento:** usei nova cópia do clone R01 em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile24-2026-12-14/SGD Maker QA Fixture`. RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 rodou em Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). Editor e Test Play apontaram à cópia e foram fechados normalmente.
- **MCP e Test Play:** MCP stdio read-only recebeu somente `--project <cópia>`, anunciou 15 ferramentas e manteve snapshot consistente: projeto `sha256:08e3ded1dfebb7acf6e0db303007bdb562ab3108c888d600ca3f98a9a133cdf5`, revisão `sha256:83554ab996e29ab474cf86bd94d756fa93aec67a4c37302008d3acaa0f2cf9ae`. No mapa 3 `World Map`, `(0,1)→(0,0)` e retorno foram `PASSABLE`, sem colisão; destino lower tile 4124/autotile ID 24/máscara 15, retorno lower tile 4138/ID 38/máscara 15. No Test Play, Up moveu o jogador para o tile do canto e Down o retornou a `(0,1)`. O sprite ficou parcialmente recortado pela borda superior durante o passo; por isso esta captura é evidência complementar, não validação visual isolada.
- **Readback/integridade:** `lcf2xml` 0.8.1 (`windows-1252`) confirmou o início temporário no mapa 3 `(0,1)`. A cópia terminou com 47 arquivos, sem symlinks; somente `RPG_RT.lmt` alterou início/nó ativo e `Map0003.lmu` incrementou `save_count_2k3e` de 139 para 141. O Test Play não salvou jogo e a fixture-fonte permaneceu igual ao manifesto (47/47). Capturas, hashes, JSON MCP e readback ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile24-2026-12-14/evidence/`.
- **Limite/gate:** comprova só a aresta vertical na borda e o retorno, com limite de visibilidade descrito. PASS-02/PASS-06 seguem **PARTIAL**, R07 segue **IN_PROGRESS**, e MCP continua read-only.

### Lower autotile ID 17, máscara 15 — movimento e retorno — 2026-12-14

- **Isolamento:** nova cópia independente do clone R01 em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile17-2026-12-14/SGD Maker QA Fixture`, com 47 arquivos e sem symlinks. RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 executou em Xephyr `:100`, 1280×900, Xauthority privada e TCP desabilitado. Editor e Test Play apontaram à cópia e foram fechados normalmente.
- **MCP e Test Play:** sessão stdio read-only, iniciada somente com `--project <cópia>`, 15 ferramentas, snapshot consistente; projeto `sha256:f393a0f8f6351890162c0693af572b04d50f6101b73e0673f98715a66bf2d97c`, revisão `sha256:06426b113e73ec8168f729aa74c3ceff2a375fddd5b47673d4c7369000a51eec`. No mapa 2 `Brian's House`, `(9,13)→(10,13)` e retorno foram `PASSABLE`, sem colisão; destino lower tile 4217/autotile ID 17/máscara 15. O Test Play moveu Right para `(10,13)` e Left de volta a `(9,13)`.
- **Readback/integridade:** `lcf2xml` 0.8.1 (`windows-1252`) confirmou o início temporário em mapa 2 `(9,13)`. A cópia terminou com 47 arquivos e sem symlinks; somente `RPG_RT.lmt` alterou coordenadas iniciais e `Map0002.lmu` incrementou `save_count_2k3e` de 169 a 171. O runtime não salvou o jogo e a fixture-fonte permaneceu 47/47 idêntica ao manifesto. MCP, readback, hashes e capturas ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile17-2026-12-14/evidence/`.
- **Limite/gate:** confirma somente essas duas arestas, ID 17 e máscara 15. PASS-02/PASS-06 continuam **PARTIAL**, R07 segue **IN_PROGRESS** e MCP permanece read-only.

### Lower autotile ID 18, máscara 15 — movimento e retorno — 2026-12-14

- **Isolamento:** usei uma cópia descartável independente em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile18-2026-12-14/SGD Maker QA Fixture`, com 47 arquivos e sem symlinks. RPG Maker 2003 Steam 1.1.2.1 foi executado por Proton/Wine em Xephyr `:100`, 1280×900, com Xauthority privada e TCP desabilitado. O processo editor e o Test Play apontaram à cópia e foram fechados normalmente.
- **MCP e Test Play:** MCP stdio recebeu somente `--project <cópia>`, anunciou 15 ferramentas read-only e retornou `snapshot_consistent=true` (projeto `sha256:dfdfc2e6bbada696a8f77da4f18999d137af21e2d1932950f0cdaf5a570f794a`, revisão `sha256:0aa6e4520325a178735b94568b44c65b46774bf36a430853a067c4a74e82f862`). Em Brian's House/mapa 2, `(18,8)→(18,9)` e o retorno foram `PASSABLE`, sem diagnósticos: lower tile 4068/autotile ID 18/máscara 15; a origem usa tile 4066/ID 16/máscara 15. O Test Play iniciou em `(18,8)`, desceu para `(18,9)` e retornou com Up para `(18,8)`.
- **Readback/integridade:** liblcf `lcf2xml` 0.8.1 com `windows-1252` confirmou o início temporário em mapa 2 `(18,8)`. A cópia terminou com os mesmos 47 arquivos; somente `RPG_RT.lmt` mudou a posição inicial e `Map0002.lmu` incrementou `save_count_2k3e` de 169 para 171. A fixture-fonte coincidiu com o inventário de preflight desta amostra (47/47), e o projeto original coincidiu com o manifesto protegido R01 (7/7). O Test Play não salvou arquivos. Capturas, hashes, respostas MCP, readback e diffs semânticos estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile18-2026-12-14/evidence/`; `integrity-postflight.json` agrega os hashes.
- **Ambiente e limite:** a primeira tentativa de Test Play não abriu por falta de `System2C` no mapeamento RTP `S:` do prefixo copiado. Corrigi o mapeamento somente no prefixo descartável, apontando-o à cópia do app, e repeti o Test Play com sucesso. A amostra confirma somente estas duas arestas e máscara; PASS-02/PASS-06 permanecem **PARTIAL**, R07 permanece **IN_PROGRESS** e o MCP continua read-only.

### Lower autotile ID 21, máscara 0 — bloqueio e controles — 2026-12-14

- **Isolamento:** usei cópia independente em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile21-2026-12-14/SGD Maker QA Fixture`, 47 arquivos, sem symlinks. RPG Maker 2003 Steam 1.1.2.1 rodou pelo Proton/Wine em Xephyr `:100`, resolução 1280×900, Xauthority privada e TCP desabilitado; editor e Test Play usaram a cópia e foram fechados normalmente.
- **MCP e Test Play:** MCP stdio, somente `--project <cópia>`, 15 ferramentas read-only e snapshot consistente; projeto `sha256:c7ad40a9cdec425736a7df2418a3d1e6b97ef28d68a16fc3a4eb220c9dab88a8`, revisão `sha256:816918134788a4ab1cbaa8607b047471264c79ed4e9b94086c4c035fce2cd66b`. No mapa 3 `World Map`, `(6,8)→(6,9)` e retorno foram `BLOCKED` pelo lower tile 4171/autotile ID 21/máscara 0, sem precisar avaliar colisão de evento. Controles MCP `(6,8)→(5,8)` e `(6,8)→(6,7)` foram `PASSABLE`. No Test Play iniciado em `(6,8)`, Down não entrou em `(6,9)`; o jogador subiu até `(6,7)`, voltou a `(6,8)`, caminhou para `(5,8)` e retornou a `(6,8)`. A primeira captura após Down não mostrou o sprite, então a confirmação visual do bloqueio usa a repetição após o caminho de controle, em que a posição permaneceu igual.
- **Readback/integridade:** `lcf2xml` 0.8.1 (`windows-1252`) confirmou início em mapa 3 `(6,8)`. A cópia conservou 47 arquivos, sem inclusões, remoções ou symlinks; somente `RPG_RT.lmt` mudou nó ativo/início e `Map0003.lmu` incrementou `save_count_2k3e` de 139 para 141. A fixture-fonte coincidiu com o preflight em 47/47 hashes e o projeto original com o manifesto R01 em 7/7; as consultas MCP não alteraram entradas. Evidências e hashes estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile21-2026-12-14/evidence/`.
- **Ambiente e limite:** Proton removeu o mapeamento `S:` do prefixo copiado ao iniciar, causando erro `System2C`; restaurei o mapeamento somente no prefixo descartável e repeti o Test Play. Esta amostra inicial confirma entrada bloqueada e movimentos de controle; a saída do tile ID 21 foi verificada em outra cópia no complemento abaixo. PASS-02/PASS-06 continuam **PARTIAL**, R07 permanece **IN_PROGRESS** e MCP read-only.

### Complemento — saídas do autotile inferior ID 21/máscara zero — 2026-12-14

- Em uma nova cópia descartável independente, o RPG Maker 2003 Steam 1.1.2.1 executou no Xephyr `:100` (1280×900, Xauthority privada, TCP desabilitado). O editor salvou o início temporário em `World Map` (mapa 3), `(6,9)`; `lcf2xml` 0.8.1 confirmou `party_map_id=3`, `party_x=6`, `party_y=9`.
- O MCP stdio recebeu apenas `--project <cópia>`, anunciou 15 ferramentas read-only e manteve snapshot consistente (`project_id=sha256:e9eaea7b85f8cb19826a31edc7aa4caf04f961cdc28e888a28b2f0ba727fd248`, revisão `sha256:3d08e594453bea7c081266093fc74b6a8046f35c933b7024357f4edb8e6db5aa`). Com variável 100=0 explícita, `map_passability` retornou `BLOCKED` para Up, Right, Down e Left desde `(6,9)`, cujo lower tile é 4171/autotile ID 21/máscara 0. Em todos, terreno bloqueou antes da colisão de evento (`NOT_NEEDED`).
- O Test Play real confirmou visualmente o início e que as quatro entradas direcionais mantiveram o personagem no mesmo tile. Na cópia, `RPG_RT.lmt` só mudou nó ativo/início (mapa 2 `(10,6)`→mapa 3 `(6,9)`), `Map0003.lmu` só incrementou `save_count_2k3e` 139→141 e o arquivo `.r3proj` foi renomeado com conteúdo idêntico. Os hashes dos inputs MCP ficaram iguais durante as consultas; fixture-fonte e clone R01 permaneceram 47/47 iguais aos manifestos, e o projeto original protegido 7/7.
- As capturas com SHA-256 e os detalhes ficam em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-autotile21-exit-2026-12-14/evidence/`. A janela do Test Play foi fechada; o processo Wine permaneceu esperando um pipe e só foi encerrado ao parar o wineserver do prefixo descartável. A amostra completa a contraprova de saída desse ID/máscara, mas não generaliza a regra para outras células. PASS-02/PASS-06 continuam **PARTIAL**; R07 permanece **IN_PROGRESS** e o MCP segue read-only.
- A regressão `move_from_zero_mask_autotile_21_blocks_all_four_exit_directions` fixa no Project Core as quatro direções para a máscara zero do autotile 21, ainda que o vizinho use uma máscara passável. `cargo fmt`, Clippy, build release e os testes completos do workspace passaram (182 aprovados, 2 ignorados). Isso é complemento sintético; não substitui a cobertura gráfica ainda parcial de autotiles e camadas.

### QA-RUNNER-POC — diferencial programático via EasyRPG — 2026-12-14

- **Gate inicial e ampliação em lote: PASS.** Um helper C++ separado usa `MockGame` do EasyRPG Player, liblcf, `Game_Map::Setup/Refresh` e `Game_Player::Move` para executar movimentos sem automação gráfica e retornar as coordenadas internas do ator. O primeiro gate comparou piso livre, parede, página 1 de ALEX bloqueando e página 2 permitindo. Após esse gate, a mesma execução ampliou o conjunto a 19 amostras R01 já registradas para autotiles, máscaras direcionais e camadas superiores. As 23 respostas EasyRPG coincidiram com Rust em status e posição efetiva; os quatro casos base também coincidiram com as observações históricas do RPG Maker. Não se reivindica novo resultado gráfico para as 19 amostras adicionais.
- **Build e revisões:** EasyRPG Player `546b1bb690e9eafc0da8bd6e987bff517703e01b`; liblcf `eb478d9ab643fe5f4ee2009fc09cd8a4cf237287`. O upstream `test_runner_player` foi construído e 3 testes selecionados `Move`/`MoveFail` passaram com 186.464 assertions. O helper também foi compilado separadamente. O MCP recebeu somente `--project`, manteve snapshot consistente e anunciou 15 ferramentas read-only.
- **Integridade e tempo:** sete entradas centrais do clone (LDB/LMT/INI, três LMUs e RPG_RT.exe) mantiveram hashes idênticos. Na execução final de 23 casos após endurecer o CMake, cada processo levou 14,944–16,806 ms, média 15,705 ms (361,218 ms somados), incluindo processo e leitura LCF. Os registros gráficos antigos não têm tempos comparáveis; nenhum ganho contra Test Play é declarado e nenhuma nova amostra gráfica foi criada.
- **Decisão:** manter como ferramenta opcional de QA, sem substituir o Project Core Rust, o MCP padrão ou a homologação final no RPG Maker original. Não ampliar além destas 23 amostras até revisar e integrar a POC como comando de QA controlado. A condição dinâmica de evento testada na matriz é somente ALEX, variável 100 nas quatro amostras base; os demais 19 casos não testam novas condições de evento. O helper liga código GPLv3 do EasyRPG; seu subdiretório inclui atribuição e `COPYING`. Uma distribuição futura do executável deve cumprir as obrigações GPLv3 aplicáveis, incluindo avisos e código-fonte correspondente. Isso não altera a licença do core Rust.
- O comando, evidências e limites estão em [`QA_RUNNER_POC.md`](QA_RUNNER_POC.md) e [`integrations/easyrpg-qa/README.md`](../integrations/easyrpg-qa/README.md). R07 permanece `IN_PROGRESS`; PASS-02/PASS-06 e a comparação gráfica abrangente continuam parciais.

## Consolidação finita R07-PASSABILITY-MVP — 2026-12-14

**Status do escopo:** MVP analítico delimitado e evidenciado; compatibilidade
integral segue `R07-PASSABILITY-EXTENDED`. A classificação não converte os
estados `PARTIAL` das linhas PASS-02/03/04/06 em homologação geral.

### Critérios de encerramento do MVP

O MVP considera encerrada a implementação e comparação da superfície finita
abaixo, mantendo `UNKNOWN` quando a entrada sai dela:

1. Movimento cardinal dentro do mesmo mapa com máscaras e camadas reconhecidas
   pelo schema carregado; as amostras Test Play enumeradas neste roadmap são
   evidência localizada, não uma prova de todas as formas de autotile.
2. Colisão de eventos estacionários nos estados avaliáveis, seleção da página
   de maior prioridade quando switches/variáveis/itens/atores necessários são
   fornecidos explicitamente e diagnóstico `UNKNOWN` quando o estado falta.
3. Rotas, posição candidata, entrada caminhável e acesso a posição adjacente,
   com origem explícita; busca truncada e arestas desconhecidas não viram
   inacessibilidade nem passagem.
4. Comparação programática existente: 3.390 arestas históricas, 2.258
   conclusivas concordantes, zero divergências e 1.132 `UNKNOWN`. Nenhuma
   varredura completa foi refeita nesta consolidação. A varredura de Brian's
   House é `PARTIAL` (1.128 conclusivas/2 `UNKNOWN`); o mapa 3 tem 1.130
   comparações; a leitura anterior de Basement teve 1.130 `UNKNOWN` pela
   proteção global do evento paralelo, corrigida abaixo sem retalhar o mapa.
5. Separação explícita entre comparação do QA Runner e homologação no RPG
   Maker original. Históricos de Test Play só apoiam as amostras documentadas;
   execução EasyRPG não equivale a homologação completa.

### Basement: causa confirmada e regra pontual

MCP release read-only, scoped ao clone R01-final, retornou map 1/event 3
`MgicCircle`, página ativa 1, condição incondicional (`flags_present=true`,
todas as condições false), trigger 4 `parallel`, movimento 0 `stationary`,
layer 0 `below`, sem gráfico de personagem. A lista exata é 12410 (comment
marker), três 22410 (comentários), 11110 (`Show Picture`, texto `magiccircle`,
parâmetros `1 0 145 115 0 100 0 1 100 100 100 100 0 536870912 0 150700928 0 0 0 0 0 0 6 1 2 15 0 2 0 113`), 11030 (`Tint Screen`,
`50 80 110 50 0 0`) e 12320 (`Erase Event`). O conjunto controla somente
apresentação e encerra a própria entidade abaixo do jogador: não move jogador
ou evento, não altera switches/variáveis/condições de página e não introduz
colisão same-layer. A classificação de comandos segue o [mapeamento do editor
EasyRPG](https://github.com/EasyRPG/Editor/issues/161) e o despacho/handlers da
revisão [Player 546b1bb](https://github.com/EasyRPG/Player/blob/546b1bb690e9eafc0da8bd6e987bff517703e01b/src/game_interpreter.cpp).

`autonomous_page_is_passability_neutral()` agora aceita o comando 11110 como
visual, junto da lista existente. O teste positivo mantém a sequência do
Basement neutra; os negativos com código 10210 (switch) e 11330 (move route)
continuam `autonomous_event_unmodeled`. A proteção em
`unsupported_map_runtime()` não foi removida. Após rebuild, uma consulta MCP
focada em `(0,0)→(1,0)` concluiu como `BLOCKED` por máscara do terreno, sem o
diagnóstico global do evento; o snapshot e os sete hashes de entrada ficaram
estáveis. Não houve nova varredura completa. O tile `(0,14)` em si tem o evento
e continua inelegível como posição de NPC; isso não invalida a neutralidade
para as demais arestas.

### R07-B01: candidato tipado somente em memória

A consulta read-only no mapa 2 selecionou `(8,6)` na revisão consistente
`sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`:
ocupação livre, entrada de `(8,5)` `PASSABLE` e interação alcançável desde a
origem `(10,6)` por `(8,5)`, também `PASSABLE` quando `(8,6)` fica bloqueada
como tile do NPC. É um candidato para planejamento, não permissão de escrita
nem prova visual.

O contrato está implementado como `ProjectSession::plan_npc_candidate` em
`crates/project-core/src/npc_authoring.rs`. Recebe identidade/revisão, `map_id`,
ID novo, nome, posição, camada, origem, estado de runtime e referência visual
opcional. Cria uma estrutura semântica nova com página incondicional,
estacionária, trigger `action` e nenhum comando; não clona evento nem herda
condições, rotas ou comandos. A ausência de interação é explícita e não prova
que o NPC funcione no jogo.

A função rejeita identidade ou revisão obsoleta, IDs inválidos/duplicados,
eventos sem ID verificável, dimensões desconhecidas, coordenadas fora do mapa,
ocupação existente, referências gráficas que não sejam `character_name`, nomes
de arquivo acima de 255 bytes, índices de charset acima de 7, runtime state com
mais de 1024 entradas, resposta de passabilidade de outro snapshot e qualquer
resultado não `PASSABLE`. Exige
origem explícita e acesso alcançável a uma posição adjacente. Retorna a contagem
e os hashes dos eventos antes/depois da construção; o snapshot é imutável e
nenhum registro semântico existente muda. Não retorna inventários potencialmente
grandes nem cria bytes LCF. O mesmo plano é exposto pela ferramenta MCP read-only
`npc_candidate_plan`; staging, approval, apply e undo não fazem parte desta
ferramenta.

Em nova sessão MCP release read-only, aberta somente para a fixture R01 local,
o snapshot consistente foi projeto `sha256:412d45d8f5c15456e6984c68d5b2c88c52d55ded261585fbec42f0fd1b03f152`, revisão
`sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
`Brian's House` (mapa 2, 20×15) contém 19 eventos; `(8,6)` permaneceu livre e
`PASSABLE`, com entrada/acesso adjacente por `(8,5)` desde `(10,6)`. O evento
20 foi planejado sem gráfico e sem comandos; os 19 registros preexistentes e a
revisão permaneceram iguais. O hash manifest dos arquivos de entrada também
coincidiu antes/depois.

**Validação:** cinco testes unitários cobrem construção, preservação, estados
`BLOCKED`/`UNKNOWN`, revisão/identidade incorretas, conflito de ID, limites,
nome inválido, referência visual insegura ou inexistente, índice de charset 8
e resposta de passabilidade de outro snapshot/consulta. Um teste focal adicional executado na
fixture R01 confirmou a posição e a revisão sem gravar.
O gate R07-B03 continua necessário para validar imagem/interação no RPG Maker.
Persistência permanece bloqueada por escrita LCF/autoria NPC e pelos gates
transacionais próprios.

### R07-B01: preview binário experimental, somente em memória

`crates/project-core/src/lcf_lossless.rs` contém agora `append_npc_event`, que
serializa um evento novo de botão de ação com uma página estacionária e uma fala
de abertura. A implementação gera o evento a partir de campos tipados, sem
clonar outro evento, reconstrói apenas `Map.events` e confere que os registros
preexistentes e chunks fora desse array conservam seus hashes. O resultado é um
`Vec<u8>`; a função não abre caminhos, grava arquivos, conversa com MCP nem
autoriza staging, approval, apply ou undo. Ela exige que seu chamador valide a
posição, ID e referência visual contra o mesmo snapshot.

**Evidência:** testes sintéticos cobrem o novo registro, acentos em
Windows-1252, preservação de chunks desconhecidos, edição subsequente da fala e
rejeições de ID não sequencial, camada/charset inválidos, nome excessivo,
caractere não representável, quebra de linha e caminho de asset inseguro. Na
fixture existente `experiments/r03-dialogue/editor-validation`, o teste
`real_disposable_fixture_npc_preview_preserves_existing_events_when_configured`
leu `Map0002.lmu`, gerou apenas o buffer de evento 20 em `(8,6)`, confirmou a
preservação dos demais registros/chunks e verificou que o arquivo de entrada
permaneceu idêntico. `lcf2xml --2k3 --encoding windows-1252` converteu o buffer
em um diretório temporário; a saída XML continha o nome e a fala do evento.

**Gate:** isto demonstra aceitação estrutural pela liblcf 0.8.1 e não é um
round-trip de gravação do editor. A fixture não foi aberta nem alterada nesta
prova; não foram verificadas no editor a imagem do charset, a seleção da página,
a interação ou a fala em Test Play. O preview tampouco consulta o arquivo do
charset ou repete a análise de passabilidade; portanto não é consumível como
operação de autoria até estar ligado ao plano validado e aos gates próprios.
R07-B03 continua necessário para homologar um NPC persistido em cópia
descartável, e nenhum gate de escrita foi relaxado.

### R07-B01: ChangeSet tipado de NPC — integração de preview

O preview experimental de bytes agora está ligado ao contrato executável
`event.npc.create` dentro do Project Core. `ProjectSession::change_set_plan`
primeiro vincula todos os campos de criação do ChangeSet à proposta e então
recalcula o candidato no snapshot atual, incluindo passabilidade, origem,
charset e preservação dos registros existentes. A operação produz o mesmo
buffer temporário com `append_npc_event`; MCP retorna hashes e diff limitado,
nunca o buffer.

O schema MCP/plugin agora admite diálogo ou NPC criado do zero. A escrita
continua limitada: `change_set_stage` recusa `event.npc.create` antes de tocar
no staging, e o transaction-store continua aceitando aprovação/apply/undo
somente para troca de diálogo. Não foi chamado nenhum método transacional para
NPC. A identidade e o mapa ainda precisam ser selecionados explicitamente em
uma conexão QA autorizada; a conexão Desktop desta conversa conserva catálogo
antigo e não é evidência de execução da nova operação.

Testes focais passaram para o vínculo de evento, posição, layer, origem,
runtime state, gráfico e fala; rejeição de candidato não `PASSABLE`; schema
MCP; e chaves numéricas JSON válidas/inválidas no runtime state. Isso ainda é
evidência de código e parser, não leitura/preview MCP conectado, editor, Test
Play ou NPC funcional. R07-B03 permanece pendente; não ampliar escrita antes
da revisão, liblcf, editor e gates de aprovação/transação específicos.

### R07-B02/B03 — primeiro ciclo transacional e visual de NPC — 2026-12-14

Este registro supersede as pendências acima para o primeiro NPC e para esta
transação somente. Não altera o estado `IN_PROGRESS` da compatibilidade
estendida de R07 nem libera a conexão MCP read-only para escrita.

- **MCP/revisão:** `sgd-maker-r03-qa` confirmou projeto
  `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`,
  snapshot consistente e revisão aplicada
  `sha256:7c6edb4526a4d15218e974fcac6851d29af7707e81312021a63593dca3de2c29`.
  `project_inspect`/`map_read` localizaram o evento após apply e os 11 eventos
  originais depois do Undo.
- **Staging/approval/apply:** transação
  `tx-38e14dd17c8091541b43a852`, evento novo 12 `Mercador` em Basement, mapa 1,
  `(12,4)`, origem `(11,4)`, ponto de interação `(12,5)`, People2 índice 7,
  layer `same`, estacionário, botão de ação. A proposta continha exatamente
  `Ola, viajante! Quer ver minhas mercadorias?`; a variante não ASCII continuou
  bloqueada porque o encoding efetivo não foi comprovado. O staging verificou
  preservação dos 11 eventos e não escreveu na raiz. Approval e apply tiveram
  confirmações humanas separadas. Apply foi atômico, com backup e readback
  verificados; `Map0001.lmu` passou de
  `sha256:e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04` para
  `sha256:b52ca8ae2fb9425c91a68795719e3bfa6232f3ef63d03144f3a6dab519c19a29`.
- **RPG Maker/Test Play:** RPG Maker 2003 1.1.2.1 rodou via Wine 10.0 em Xephyr
  `:100` (1280×900, Xauthority privada). Editor e Test Play apontaram para uma
  cópia de validação no prefixo descartável, nunca para a raiz transacional.
  O evento mostrou nome, gráfico, página incondicional, camada `same`, trigger
  de ação e a saudação completa. O jogador alcançou Basement pela transferência
  existente; a saudação apareceu em Test Play e caminhar contra o NPC não mudou
  a posição, confirmando colisão para esta configuração. Não se infere suporte
  geral a eventos ou tiles.
- **QA Runner diferencial:** uma única aresta de entrada para o tile ocupado
  `(11,4)→(12,4)` foi `BLOCKED` no EasyRPG `MockGame` (`move_accepted=false`,
  coordenada mantida) e no Project Core (`active_same_layer_event`, evento 12).
  A instância MCP usada na comparação iniciou somente com `--project`, anunciou
  16 ferramentas e não expôs operações mutáveis. Relatório/capturas externos
  estão em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b03-merchant-2026-12-14/evidence/`.
- **Undo/restauração:** após confirmação humana independente, o MCP retornou
  `state=undone`, `undo_verified=true` e o hash original
  `sha256:e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`;
  a revisão voltou a
  `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
  O readback mostrou 11 eventos sem Mercador. A cópia restaurada abriu no
  editor sem o evento 12. Como comportamento já observado do editor, somente
  as cópias de validação tiveram o título de `RPG_RT.lmt` normalizado e o nome
  do `.r3proj` ajustado; na raiz transacional, o hash de `Map0001.lmu` ficou
  restaurado e a revisão voltou à inicial.

**Resultado do gate:** primeiro NPC aprovado e revertido em cópia descartável.
Permanecem fora do escopo NPCs adicionais, semântica/encoding não verificados,
interação com outros estados e qualquer aplicação em projeto real. A etapa
seguinte do roadmap continua sendo R07-B01/B02/B03 generalização controlada
somente após definir outra operação e suas confirmações; não expandir a matriz
de passabilidade como condição para este ciclo.

### R07-B04A — NPC tipado com retorno por switch

O preview do perfil de duas páginas foi validado pela conexão Codex `sgd-maker-r03-qa` na revisão QA `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`. A transação `tx-d13a4cf97cc9bc53ad2f45ec` está staged e verificada na pasta externa de staging. O evento planejado é `Mercador`, ID 20, em Brian's House (mapa 2), `(8,6)`, People2 índice 7; página 1 cumprimenta e ativa switch QA 1, página 2 condiciona o retorno a esse switch ON. `Map0002.lmu` tem hash original `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` e planejado `sha256:ad628a42cb13359230d84469ae0d9ae1198f71682117726d4f4236b7e307854e`. Os hashes de eventos antes/depois são iguais; `project_source_modified=false` e a revisão do projeto permaneceu inalterada depois do stage.

**Estado deste registro histórico:** `staged`; supersedido pela conclusão de R07-B04A em 2026-12-15, registrada no adendo ao final deste roadmap.

### R07-B04A — ciclo QA_AUTOMATIC concluído — 2026-12-15

- **Política:** a conexão local `sgd-maker-r03-qa` usa `--qa-automatic`; somente suas quatro ferramentas mutáveis declaram `approval_mode="approve"`. A conexão normal permaneceu sem flag e sem overrides. O plugin 0.3.8 está instalado/habilitado. O `doctor` continua informando `HOST_APPROVAL_UNVERIFIED` para o estado efetivamente carregado pelo host, sem confundir configuração declarada com confirmação do Desktop.
- **Transação preservada:** `tx-2fe7763f59d0acafa7f96c43` permaneceu intacta. O hash do `after.lmu` nela registrado (`cd7bf495…`) não correspondia ao preview recalculado pelo código atual (`db114347…`), então não foi aprovada nem aplicada.
- **Transação executada:** `tx-910e0eab21cd2a770dd8dd8f`, projeto `SGD Maker QA Fixture`, identidade `sha256:0b136ce9…fa3fdab`, revisão inicial `sha256:0a691095…17f48fa5`. O Transaction Store criou `qa_authorization.json`; approval, apply e undo registraram `authorization_mode=qa_automatic`, sem `approval.json` ou alegação de aprovação humana. Apply confirmou backup, substituição atômica, readback e revisão aplicada `sha256:1eadcd9f…1944de1`.
- **Test Play:** uma cópia independente de 48 arquivos, sem symlinks, tinha o hash aplicado `sha256:db114347…`. O RPG Maker 2003 exibiu “Ola, viajante! Esta e sua primeira visita?” na página 1; após fechar, nova interação exibiu “Bem-vindo de volta, viajante!”, provando a ativação do switch QA 5 e a condição da página 2. As duas falas foram capturadas. O prefixo Wine descartável recebeu apenas o mapeamento RTP `S:` e o registro `RuntimePackagePath`; instalação Steam e projetos reais não foram modificados. A cópia continuou igual ao preflight em 48/48 arquivos, sem adições, remoções, mudanças ou links simbólicos.
- **Undo e readback:** `change_set_undo` do MCP oficial retornou `state=undone`, `undo_verified=true`, `authorization_mode=qa_automatic` e hash restaurado `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`. Nova sessão MCP read-only confirmou projeto consistente na revisão inicial, 36 eventos e ausência do evento 20. Nenhum processo RPG Maker ou display QA permaneceu ativo.
- **Evidências:** `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/qa-auto-b04a-20261215T131955/evidence/` contém o preflight, capturas com hashes e relatório JSON. O Test Play não escreveu no clone.
- **Resultado:** R07-B04A **PASS** para este perfil de NPC de duas páginas e esta cópia QA. Isto não libera escrita em projetos reais, não homologa outros perfis/estados e não confirma a codificação de texto acentuado. Recovery continua coberto pelos testes de interrupção sem replay; não foi necessário executar recovery nesta transação.

### R07-B04B — escolhas e ramificações tipadas — PASS na cópia QA — 2026-12-15

- **Auditoria histórica da divergência B04A:** o bundle antigo `tx-2fe7763f59d0acafa7f96c43` (`after.lmu` SHA-256 `cd7bf495499e3792d16f97290eaabdd6086fec479a78cb1eef95cf5c74465ca0`) e o bundle substituto `tx-910e0eab21cd2a770dd8dd8f` (`after.lmu` SHA-256 `db1143473735fe2fe3507becd15fc393fa3e8e6ef968dcd13867baaa9c6c0180`) têm 7.793 bytes e diferem em um único byte, offset zero-based 7641 (`01` versus `00`). A leitura independente por liblcf 0.8.1 (`lcf2xml`) isolou a diferença semântica no comando `10210` do evento 20, página 1: `0 5 0 1` (switch 5 OFF) no bundle antigo e `0 5 0 0` (switch 5 ON) no substituto. Isso explica a falha/correção da ativação da segunda página observada no Test Play B04A. As transações históricas não foram modificadas nem reabertas. Relatório de hashes e comparação em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b04b-choices-20261215/evidence/b04a-stale-bundle-liblcf-comparison.json`, fora do Git.
- **Contrato implementado:** `NpcCommand::ShowChoices` permite somente duas alternativas e cancelamento `disallow` ou `select_choice` (índice zero-based); cada alternativa permite exatamente uma mensagem de uma a quatro linhas. O perfil é uma página incondicional com saudação e bloco de escolhas. Não há aninhamento, switches, variáveis, comandos arbitrários nem outro comportamento executável nas ramificações. O NPC já homologado de duas páginas B04A continua coberto sem alteração do formato.
- **Referência de formato:** o evento ALEX (mapa 2, evento 11) consultado na conexão QA mostra `10140` com parâmetro de cancelamento, `20140` com índices zero-based e `20141` como terminador, incluindo ramificações indentadas. O LMU sintético foi relido por liblcf 0.8.1 (`lcf2xml`), confirmando códigos, parâmetros, rótulos, conteúdo e estrutura. O RPG Maker 2003 confirmou no Test Play que o parâmetro nativo `2` encaminha Esc para a segunda ramificação.
- **Limite de rótulo:** o manual RM2K3 limita cada opção a 16 caracteres. A solicitação “Quero conhecer a cidade.” excedia esse limite; o usuário escolheu “Conhecer cidade”. A segunda opção é “Agora nao.”. A saudação e as duas mensagens de ramificação permanecem ASCII até confirmar a codificação do projeto.
- **Integridade do draft:** ChangeSet exige que os comandos e a saudação coincidam exatamente com o conteúdo revisado da proposta; o planner valida a codificação de todos os textos da página, das opções e das respostas. As ferramentas continuam usando os gates transacionais existentes, sem novo servidor ou store.
- **Transação:** `tx-1d5280951a5245a1057834e9`, raiz descartável `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/SGD Maker QA Fixture`, revisão inicial `sha256:0a691095…817f48fa`, hash LMU anterior `b24ea023…6ac810e4f` e aplicado `ca20ec5c…c2045861`. O preview marcou staging inexistente e `write_applied=false`; após validação independente por liblcf, QA_AUTOMATIC autorizou e o apply confirmou backup, substituição atômica e readback. O Test Play ocorreu numa cópia independente; nunca abriu a raiz transacional no editor.
- **Test Play:** RPG Maker 2003 Steam 1.1.2.1 em Wine 10.0 no Xephyr `:100` (1280×900, TCP desabilitado, Xauthority privada). As capturas confirmam a saudação e as opções, a primeira resposta, a segunda resposta e Esc direcionando à segunda resposta. Os processos do editor e runtime usaram o prefixo Wine e a cópia QA; ambos foram fechados normalmente. Evidências fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b04b-choices-20261215/evidence/`, relatório `r07-b04b-result.json` SHA-256 `59dcae2e…6812e49b`.
- **Undo e integridade:** `change_set_undo` oficial retornou `state=undone`, `undo_verified=true` e `authorization_mode=qa_automatic`. `project_inspect` confirmou a revisão inicial e snapshot consistente; `map_read` confirmou 19 eventos existentes e ausência do evento 20; `Map0002.lmu` voltou exatamente ao hash `b24ea023…6ac810e4f`. O editor renomeou o `.r3proj` e regravou `RPG_RT.lmt` somente no clone de validação; `Map0002.lmu` do clone permaneceu idêntico ao aplicado. A raiz transacional não recebeu mudanças após o Undo.
- **Limites:** a chamada transacional usou o processo MCP release independente com `--qa-automatic`; isso não comprova que o processo MCP/plugin antigo do Codex Desktop foi recarregado. A codificação efetiva para acentos permanece não confirmada, e o ensaio não libera projetos reais. B04B está **PASS** para este contrato, esta fixture e esta versão do editor; não prova comandos aninhados, mais de duas opções, mensagens complexas, outras semânticas de cancelamento ou comportamentos gerais do runtime.

### R07-B04C — variáveis e condições compostas — em desenvolvimento

- **Escopo de código:** o Project Core tipa atribuição, incremento e decremento positivo com referências a IDs existentes; páginas podem comparar uma variável com `equal`, `greater_or_equal`, `less_or_equal`, `greater`, `less` ou `not_equal`, ou combinar a condição com um switch ON. A primeira fatia aceita dois perfis: mensagem + alteração de variável na página 1 com condição variável na página 2; ou mensagem + alteração de variável + ativação de switch com condição composta correspondente. O perfil B04A de switch sem variável continua aceito.
- **Limites:** constantes/limiares são não negativos e limitados a 9.999.999; operandos negativos, operações nativas além de assign/add/subtract, variáveis calculadas, condições arbitrárias e mais de duas páginas não são suportados. As condições precisam referenciar a variável modificada; a condição composta também precisa usar o switch ativado na página 1.
- **Consulta de referências implementada:** a ferramenta read-only `variable_usage` percorre condições de página, todos os parâmetros numéricos dos comandos e escapes `\V[n]` em LDB/LMU convertidos. Coincidências numéricas contam como referência possível; resultados sem referências só são conclusivos quando todas as fontes foram convertidas, não há diagnósticos semânticos, as auditorias LCF passam sem chunks desconhecidos e o snapshot permanece estável. Esse escopo não cobre extensões externas ao LCF nem seleciona automaticamente uma variável.
- **Validação desta fatia:** testes Rust exercitam comparadores, comando `10220`, condições e localizadores de referências, parâmetros opacos, ID inválido, limites MCP e auditoria incompleta. `lcf2xml`/liblcf 0.8.1 relê a estrutura dos perfis, mas esse readback estrutural não homologa prioridade/refresh do editor. O smoke read-only em processo MCP novo identificou 200 variáveis, examinou quatro fontes LDB/LMU com `scan.complete=true` e `project_validate.status=ok`; encontrou 34 possíveis referências e 166 IDs sem referência nos dados convertidos. O catálogo normal anunciou 17 ferramentas e nenhuma capacidade de escrita.
- **Gate funcional ainda não executado:** matriz (switch/variável) `OFF/0`, `ON/1`, `OFF/2`, `ON/2`, três interações no RPG Maker original, preservação dos registros, staging/apply/Undo QA e hashes restaurados. Nenhuma transação B04C foi preparada ou escrita. B04C não é PASS até esses gates e o Test Play passarem.
