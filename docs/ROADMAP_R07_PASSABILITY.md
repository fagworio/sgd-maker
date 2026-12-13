# SGD Maker — R07-PASSABILITY

- **Prioridade:** P0
- **Estado:** IN_PROGRESS
- **Escopo:** análise de movimento, rota e posicionamento em modo somente leitura
- **Baseline R04-HARDEN:** `main@996e8df`
- **Baseline R07 desta evolução:** `main@dbe7262`
- **Baseline da validação gráfica:** `main@50e062c`

## Ordem e dependências

R04-HARDEN foi implementada antes desta trilha (`9640aef`, `996e8df`). Sua reconciliação transacional e confirmações humanas continuam obrigatórias antes de qualquer expansão futura de escrita. R04 não é dependência do analisador read-only. R01-QA-FINAL está concluída no escopo registrado em `docs/QA_FIXTURE_R01.md`; os casos funcionais já observados são reutilizados sem repetir Test Play.

R07 reutiliza o snapshot e o parser do Project Core. Não cria outro parser, não grava LCF, não executa eventos e não habilita ChangeSet de NPC.

## Estado das fases

| Fase | Estado | Implementação e limite |
|---|---|---|
| PASS-01 — dados LMU/ChipSet | **IMPLEMENTED** | O snapshot compartilhado contém dimensões, `chipset_id`, `scroll_type`, camadas LMU e máscaras LDB (162 inferiores/144 superiores). Limites, comprimentos, IDs duplicados e bits fora do schema falham fechados. Os dados permanecem internos aos contratos antigos. |
| PASS-02 — terreno direcional | **PARTIAL** | Movimento combina origem/destino, direções e regra de camada superior/inferior, com blocos e exceções de autotile conhecidos. No Test Play foram confirmados passos leste/norte e bloqueio de evento same-layer. Camada superior e abertura de autotile de parede foram consultadas no MCP, mas ainda não comparadas no editor. Dados e semânticas fora da tabela suportada retornam `UNKNOWN`. |
| PASS-03 — eventos dinâmicos | **PARTIAL** | Páginas são selecionadas por prioridade usando apenas switches e variáveis explicitamente fornecidos. No Test Play, ALEX bloqueou entrada com variável 100=0 e permitiu entrada com 100=1, em acordo com as consultas MCP. Eventos touch, estados ausentes, coordenadas desconhecidas, movimento e Auto Start/Parallel não neutros mantêm o resultado `UNKNOWN`. Não há VM de eventos. |
| PASS-04 — rota e posições | **PARTIAL** | BFS intramapa é limitado a 10.000 nós. Busca Manhattan tem raio máximo 4 e até 20 resultados. Cada posição informa ocupação, entrada por uma aresta conhecida e acesso de interação até um tile adjacente. A consulta MCP retornou rota até tile adjacente a ALEX mantendo o evento bloqueado; o jogador alcançou esse tile no Test Play. Busca ampla de rotas e regras de terreno ainda requer cobertura adicional. |
| PASS-05 — MCP e proposta | **IMPLEMENTED (read-only)** | `map_passability` aceita movimento, rota e candidatos com schema e validação Rust. `proposal_validate` acrescenta diagnóstico consultivo para posição NPC sem alterar `data.valid`. A criação executável de NPC continua indisponível. |
| PASS-06 — homologação | **PARTIAL** | Além das quatro amostras anteriores, Test Play real no clone R01 confirmou movimento leste/norte, bloqueio dinâmico de ALEX com variável 100=0, entrada na página 2 com variável 100=1 e chegada ao tile adjacente da rota MCP. Camada superior e autotile permanecem apenas consultas MCP. A chamada real pelo Codex Desktop segue pendente. |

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

### Validação gráfica R07 — 2026-12-13

No RPG Maker 2003 da Steam, executado com Wine 10.0 do sistema no Xephyr `:100` (1280×900, Xauthority privada e TCP desabilitado), foi aberto somente o clone operacional R01 existente. O prefixo Proton foi uma cópia temporária; o prefixo Steam original não foi usado. No Test Play, o jogador moveu-se uma casa para leste e uma para norte. O evento ALEX bloqueou a casa `(10,5)` com variável 100=0; pelo menu F9, a variável de runtime foi alterada para 1, e a página condicional seguinte permitiu entrar na casa. O estado de runtime foi descartado ao fechar o jogo; nenhum arquivo do projeto foi salvo.

Uma consulta de rota MCP de `(13,7)` até `(10,6)`, com `(10,5)` hipoteticamente bloqueada para representar ALEX, retornou `PASSABLE` e o jogador percorreu o mesmo caminho até o tile adjacente `(10,6)` no Test Play. Consultas adicionais retornaram `PASSABLE` para `(7,6)→(6,6)` sob a regra de camada superior sem flag de passagem superior e para `(10,8)→(10,9)` pela abertura de autotile inferior. Essas duas regras ainda não foram comparadas visualmente no editor; não contam como homologação de terreno.

O editor e o Test Play foram encerrados. Os manifestos SHA-256 finais coincidiram integralmente: fixture-base 47/47, clone operacional 47/47, clone de transação R03 48/48 e projeto original 7/7, sem symlinks, arquivos adicionais/ausentes ou divergências. As capturas e registros MCP/GUI estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-passability-2026-12-13/`; os arquivos de projeto e assets não foram versionados. Uma varredura ampla de 440 arestas foi interrompida após 1m39s por custo de consultas sequenciais; foram feitas consultas focadas em seu lugar.

## Gates ainda pendentes

1. A conexão Codex Desktop desta sessão ainda anuncia 14 ferramentas antigas e não oferece `map_passability`. `codex mcp list` aponta `sgd-maker` para o binário release atual, mas os processos MCP já conectados continuam com inodes antigos desvinculados do arquivo atual; o cliente stdio não substitui a chamada Desktop. Reiniciar somente a conexão `sgd-maker` pelo controle oficial e confirmar catálogo de 15 ferramentas em uma sessão atualizada é necessário para executar o teste Desktop.
2. Homologar no RPG Maker, sem repetir casos R01 já observados, regras ainda não comparadas: direções adicionais, camada superior/prioridade e classes de autotile. As páginas condicionais de ALEX foram comparadas com variável 100=0/1.
3. Ampliar a evidência de rotas e posições com origens reais e eventos representativos; a rota até tile adjacente de ALEX já foi observada no Test Play, mas a busca de casos não foi exaustiva.
4. Preservar `UNKNOWN` em qualquer discrepância ou limitação. ChangeSet de NPC continua bloqueado até análise e gates próprios de autoria.

R07 permanece **IN_PROGRESS** até o cliente Codex Desktop consultar a ferramenta nova e as regras anunciadas terem evidência diferencial suficiente. Depois da conclusão dessa fase, a próxima evolução prevista é R07-B01 — criação tipada de NPC do zero; ela não faz parte deste trabalho.
