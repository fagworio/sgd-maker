# SGD Maker — R07-PASSABILITY

- **Prioridade:** P0
- **Estado:** IN_PROGRESS
- **Escopo:** análise de movimento, rota e posicionamento em modo somente leitura
- **Baseline R04-HARDEN:** `main@996e8df`
- **Baseline R07 desta evolução:** `main@dbe7262`

## Ordem e dependências

R04-HARDEN foi implementada antes desta trilha (`9640aef`, `996e8df`). Sua reconciliação transacional e confirmações humanas continuam obrigatórias antes de qualquer expansão futura de escrita. R04 não é dependência do analisador read-only. R01-QA-FINAL está concluída no escopo registrado em `docs/QA_FIXTURE_R01.md`; os casos funcionais já observados são reutilizados sem repetir Test Play.

R07 reutiliza o snapshot e o parser do Project Core. Não cria outro parser, não grava LCF, não executa eventos e não habilita ChangeSet de NPC.

## Estado das fases

| Fase | Estado | Implementação e limite |
|---|---|---|
| PASS-01 — dados LMU/ChipSet | **IMPLEMENTED** | O snapshot compartilhado contém dimensões, `chipset_id`, `scroll_type`, camadas LMU e máscaras LDB (162 inferiores/144 superiores). Limites, comprimentos, IDs duplicados e bits fora do schema falham fechados. Os dados permanecem internos aos contratos antigos. |
| PASS-02 — terreno direcional | **PARTIAL** | Movimento combina origem/destino, direções e regra de camada superior/inferior, com blocos e exceções de autotile conhecidos. Dados e semânticas fora da tabela suportada retornam `UNKNOWN`. Ainda falta comparar classes de autotile/prioridade com o RPG Maker original. |
| PASS-03 — eventos dinâmicos | **PARTIAL** | Páginas são selecionadas por prioridade usando apenas switches e variáveis explicitamente fornecidos. Eventos same-layer bloqueiam; eventos touch, estados ausentes, coordenadas desconhecidas, movimento e Auto Start/Parallel não neutros mantêm o resultado `UNKNOWN`. Não há VM de eventos. |
| PASS-04 — rota e posições | **PARTIAL** | BFS intramapa é limitado a 10.000 nós. Busca Manhattan tem raio máximo 4 e até 20 resultados. Cada posição informa ocupação, entrada por uma aresta conhecida e acesso de interação até um tile adjacente. A rota hipotética mantém a posição do NPC bloqueada. Limites, eventos e terreno sem semântica conhecida retornam `UNKNOWN`; falta homologar regras adicionais no editor. |
| PASS-05 — MCP e proposta | **IMPLEMENTED (read-only)** | `map_passability` aceita movimento, rota e candidatos com schema e validação Rust. `proposal_validate` acrescenta diagnóstico consultivo para posição NPC sem alterar `data.valid`. A criação executável de NPC continua indisponível. |
| PASS-06 — homologação | **PARTIAL** | Quatro movimentos já observados na R01 foram reproduzidos por stdio. Smoke também verificou rota hipoteticamente bloqueada, candidato com origem explícita alcançável por tile adjacente e proposta NPC `valid=true` com diagnóstico `UNKNOWN` sem origem. Isso não substitui chamada real pelo Codex Desktop nem valida regras novas no RPG Maker. |

## Contratos de consulta

`map_passability` mantém o mesmo envelope versionado, identidade/revisão do projeto, timeout e limite MCP de resposta.

- `mode=move`: recebe `from` e `to` adjacentes.
- `mode=route`: recebe `start`, `goal` e, opcionalmente, `max_nodes` e até 32 `hypothetical_blocked_positions`.
- `mode=candidates`: recebe `center`, raio Manhattan de 0–4, limite de 1–20, estado runtime explícito e origem opcional do jogador.
- Coordenadas são zero-based. Switches/variáveis não enviados são desconhecidos; ausência não significa `false` ou zero.
- Candidatos bloqueados são relatados separadamente para expor ocupação ou entrada incompatível. Posições aprovadas como candidatas precisam ter ocupação livre, uma entrada conhecida e, quando solicitada, acesso confirmado a um tile adjacente.
- `PASSABLE` requer evidência de todos os critérios consultados. `BLOCKED` exige uma regra identificada. Dados insuficientes, estados ambíguos, arestas desconhecidas e buscas truncadas permanecem `UNKNOWN`.
- `proposal_validate.data.passability_diagnostic` roda somente para NPC com identidade/revisão correntes. O diagnóstico é consultivo (`affects_structural_validity=false`); `data.valid` segue dependendo apenas do schema e contexto. A proposta não contém origem do jogador, portanto esse diagnóstico não afirma acesso ao ponto de interação.
- Uma consulta explícita de acesso deve fornecer uma origem real do mesmo mapa. A ferramenta simula a posição proposta como bloqueada e procura caminho até uma casa adjacente; não exige caminhar sobre o NPC.
- Não há acesso por caminho em argumentos, escrita LCF, mudança de projeto, execução de shell, execução de comandos de evento nem transferência de mapa. Veículos, saltos, loops não homologados e rotas entre mapas estão fora do escopo.

## Evidência desta evolução

O MCP release foi testado por cliente JSON-RPC stdio contra o clone operacional R01 existente. O smoke confirmou o catálogo de 15 ferramentas e snapshot consistente, repetiu as quatro amostras já observadas — piso `(10,6)→(10,7)` `PASSABLE`, ALEX com variável 100=0 `BLOCKED`, ALEX com 100=1 `PASSABLE`, parede oeste `BLOCKED` — e consultou candidatos em Brian's House.

A busca sem origem selecionou `(10,6)` como coordenada livre com entrada conhecida; o resultado geral permaneceu `UNKNOWN` porque acesso de interação requer uma origem. Uma rota `(10,6)→(10,7)` com `(10,7)` hipoteticamente ocupado retornou `BLOCKED`; uma consulta de candidato em `(10,7)` com origem `(10,6)` retornou acesso `PASSABLE` até um tile adjacente e manteve o próprio candidato bloqueado durante a rota. `proposal_validate` retornou `valid=true`; `passability_diagnostic.status=UNKNOWN`, `scope=advisory` e `affects_structural_validity=false`. A razão de acesso foi `player_origin_required`; nenhum caminho de interação foi inventado. O preview de diálogo executado pelo mesmo smoke retornou `write_applied=false` e `staging_status=not_staged`.

Inventário completo pré/pós do projeto original (7 arquivos) e do clone (47 arquivos) teve fingerprints idênticos. O smoke também confirmou o hash do LMU de origem inalterado. Nenhum projeto foi salvo nem aplicado.

## Gates ainda pendentes

1. A conexão Codex Desktop desta sessão ainda anuncia 14 ferramentas antigas e não oferece `map_passability`. O cliente stdio não substitui a chamada real pelo Desktop. Reiniciar a conexão `sgd-maker` no controle oficial e confirmar que o catálogo de 15 ferramentas está ativo é necessário para executar o teste Desktop.
2. Homologar no RPG Maker, sem repetir casos R01 já observados, regras ainda não comparadas: direções adicionais, camada superior/prioridade, classes de autotile e interações com páginas condicionais representativas.
3. Comparar no RPG Maker a rota de acesso até tile adjacente e o bloqueio hipotético do candidato, além de consultar posições adicionais com origem registrada.
4. Preservar `UNKNOWN` em qualquer discrepância ou limitação. ChangeSet de NPC continua bloqueado até análise e gates próprios de autoria.

R07 permanece **IN_PROGRESS** até o cliente Codex Desktop consultar a ferramenta nova e as regras anunciadas terem evidência diferencial suficiente. Depois da conclusão dessa fase, a próxima evolução prevista é R07-B01 — criação tipada de NPC do zero; ela não faz parte deste trabalho.
