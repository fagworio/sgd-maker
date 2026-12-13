# SGD Maker — R07-PASSABILITY

**Prioridade:** P0

**Estado:** IN_PROGRESS

**Escopo:** análise de movimento e rota somente leitura

**Dependências:** R05 Project Core e MCP read-only. R04-HARDEN precede qualquer expansão de escrita, mas não é dependência da análise read-only.
**Baseline do trabalho:** `origin/main@0d6725b`; a trilha foi desenvolvida em sequência, aplicando primeiro R04-HARDEN e depois R07-PASSABILITY.

## Resultado desta etapa

O Project Core lê os dados de camadas e máscaras a partir do mesmo snapshot semântico usado pelo restante do sistema. O MCP adiciona `map_passability`, que aceita apenas consultas de movimento cardinal ou rota intramapa. A resposta é vinculada ao ID e à revisão do projeto pelo envelope MCP; a ferramenta não grava, não recebe caminhos e não executa comandos de eventos.

| Fase | Estado | Evidência e limite |
|---|---|---|
| PASS-01 — dados LMU/ChipSet | **IMPLEMENTED** | Parser único lê dimensões, `chipset_id`, `scroll_type`, camadas e máscaras LDB (162 inferiores e 144 superiores). Comprimentos, dimensões, duplicatas e bits fora do schema falham fechados. Os arrays são internos e não alteram os contratos de inspeção existentes. |
| PASS-02 — terreno direcional | **PARTIAL** | Consulta verifica origem/destino, máscaras por direção, prioridade da camada superior, blocos inferiores conhecidos e exceções de autotile referenciadas do EasyRPG Player. IDs e semântica que não reconhece retornam `UNKNOWN`. Testes unitários cobrem máscaras, limites, dados desconhecidos e o mapeamento de tiles; a maioria das classes de autotile/prioridade ainda não foi comparada ao RPG Maker original. |
| PASS-03 — eventos dinâmicos | **PARTIAL** | Seleciona páginas em ordem de prioridade e avalia somente switches/variáveis explicitamente informados. Eventos same-layer bloqueiam; triggers touch, condições incompletas, coordenadas ausentes e estados/runtime não modelados retornam `UNKNOWN`. Não executa VM, movimento de eventos, itens, atores, timers ou loops. |
| PASS-04 — rotas/posicionamento | **PARTIAL** | BFS intramapa limitado a 10.000 nós retorna caminho, `BLOCKED` ou `UNKNOWN` quando uma aresta é desconhecida ou o limite é atingido. Busca de posições candidatas, interação adjacente e simulação de ocupação por NPC ainda não estão implementadas. |
| PASS-05 — MCP/propostas | **PARTIAL** | `map_passability` é anunciada como read-only, valida argumentos por schema e Rust e respeita o limite atual de resposta/timeout. `proposal_validate` ainda não consome o resultado; por isso nenhuma proposta recebe certificado de posição ou acessibilidade. |
| PASS-06 — homologação | **PARTIAL** | Em clone R01, quatro movimentos históricos observados no RPG Maker foram reproduzidos por cliente MCP stdio: piso (10,6)→(10,7), colisão de ALEX com variável 100=0/1 e parede oeste. Isso não valida regras novas, rotas nem uma chamada pelo Codex Desktop. O catálogo ativo do Codex ainda não anuncia `map_passability`. |

## Contrato e segurança

- `mode=move` recebe `from` e `to` adjacentes; `mode=route` recebe `start`, `goal` e `max_nodes` opcional. Coordenadas são zero-based.
- Switches e variáveis só são considerados conhecidos quando fornecidos na consulta; ausência não significa zero/falso.
- `PASSABLE` significa que o caminho consultado foi estabelecido pelas regras suportadas. `BLOCKED` requer uma regra identificada. Falta de dados, condição não resolvida, limite de busca ou semântica não implementada resulta em `UNKNOWN`.
- Auto Start/Parallel não neutro, evento em movimento, condição de item/ator/timer, chipset padrão não resolvido, camadas/máscaras inválidas e looping não comprovado impedem alegações de passabilidade.
- O snapshot interno é cacheado junto à inspeção. Antes de responder, o Project Core confere que a revisão autorizada não mudou. Não há escrita LCF, troca de projeto ou execução de shell.
- As rotas não atravessam mapas, transferências, veículos, saltos ou eventos interpretados. A ferramenta não é usada por `proposal_validate` nem autoriza ChangeSet.

## Evidência local

Clone usado: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`. Nenhum arquivo foi editado pelo analisador. Os hashes verificados do clone e do projeto original `SegaMegaDriveMaker` permaneceram iguais antes/depois; evidências da R01 permanecem fora do Git.

O processo MCP atual do Codex Desktop foi iniciado antes desta compilação. A lista de ferramentas da conexão visível nesta sessão contém 14 ferramentas e não inclui `map_passability`; portanto, o teste PASS-06 pelo Codex Desktop é **NOT_RUN** até uma reconexão suportada carregar o catálogo novo e chamar a ferramenta. O smoke via stdio não substitui esse gate.

## Próximos gates desta trilha

1. Homologar no RPG Maker original regras adicionais de direção, camada superior, autotile e página prioritária usando a fixture e evidências existentes; não repetir os Test Plays já registrados.
2. Implementar consultas de posição/candidatos que simulem a ocupação de NPC e encontrem um tile adjacente alcançável sem tratar desconhecido como bloqueio.
3. Integrar diagnóstico de passabilidade a `proposal_validate` sem rejeitar drafts conceituais por falta de dados; ChangeSet futuro de NPC deve exigir posição e rota comprovadas.
4. Reiniciar somente a conexão MCP `sgd-maker` pelo controle oficial do Codex e executar a consulta pela ferramenta real, depois confirmar hashes.
5. Manter R07 em `IN_PROGRESS` até testes de rota e posição, integração, desktop MCP e matriz funcional adicional passarem. Não iniciar autoria executável de NPC neste gate.
