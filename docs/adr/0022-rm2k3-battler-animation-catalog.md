# ADR 0022: Catálogo de battler animations RM2K3

- Status: accepted
- Data: 2026-12-16
- Escopo: R10.01, consultas read-only do LDB

## Contexto

A tabela `Animation` não representa as poses de batalha dos atores. O schema
LCF de RPG Maker 2003 contém `Database.battleranimations`, registros
`BattlerAnimation` com poses/armas, e cada ator possui um inteiro
`battler_animation`. O schema do ator não contém um nome de arquivo
dedicado `BattleCharSet`.

## Decisão

- Expor `actor.battle_x`, `actor.battle_y` e `actor.battler_animation` como
  `battle_x`, `battle_y` e `battler_animation_id` em `actor_read` e, de forma
  compacta, em `actor_list`.
- Expor `battler_animations` como categoria própria de `database_catalog_list`
  e `database_record_read`, com paginação, ID, nome, velocidade e contagens
  de poses/armas. A leitura seletiva de um registro também retorna poses com
  ID, nome e o `battler_name` referenciado no LDB; a listagem resumida continua
  compacta.
- Permitir `battler_animations:id` em referências contextuais revision-bound.
- Manter os dados como vista semântica seletiva. Não inferir compatibilidade
  de gráficos, poses, RTP ou Test Play e não habilitar escrita LDB.
- Tratar `BattleCharSet` como recurso gráfico de poses/R11, não como campo
  direto do registro de ator.

## Evidência e validação

O [actor.h do liblcf 0.8.1](https://raw.githubusercontent.com/EasyRPG/liblcf/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/generated/lcf/rpg/actor.h)
declara `battle_x`, `battle_y` e `battler_animation`, com `skills` como tabela
distinta. O [schema de chunks LDB da mesma revisão](https://raw.githubusercontent.com/EasyRPG/liblcf/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/generated/lcf/ldb/chunks.h)
mapeia `Database.battleranimations` ao chunk 0x20 e os campos `Actor.battle_x`,
`Actor.battle_y` e `Actor.battler_animation` aos chunks 0x3B, 0x3C e 0x3E.
Testes sintéticos validam leitura dos valores, resumo de atores, parsing de
BattlerAnimation e suas contagens, paginação/readback do catálogo e rejeição de
referências ausentes.

## Consequências e limites

- A consulta não comprova que a pose selecionada existe em todos os builds
  do runtime nem que seus recursos visuais estejam disponíveis. `battler_name`
  registra apenas uma referência textual LDB e não confirma arquivo no projeto,
  RTP ou compatibilidade visual.
- O preview de criação de atores aceita `battler_animation_id` revision-bound,
  mas isso ainda não permite staging. O campo seleciona um registro de pose;
  arquivos e comportamento visual precisam de homologação própria no editor e
  runtime.
- Nenhum projeto ou fixture foi gravado; `database.actor.create` permanece
  fora da allowlist de staging MCP.
