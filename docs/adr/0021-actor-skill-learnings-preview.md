# ADR 0021: Preview de habilidades aprendidas por ator

- Status: accepted
- Data: 2026-12-16
- Escopo: R10.06, buffer-only de criação de ator

## Contexto

O protótipo de ator em branco já aceita referências a habilidades para análise,
mas ainda não podia codificar aprendizados no registro de um ator novo. A
criação de ator permanece fora da allowlist MCP de staging; esta decisão não
autoriza escrita nem altera a política QA.

## Decisão

- Representar cada aprendizado por `level` e `skill_id`, usando somente IDs
  existentes no catálogo `skills` da mesma revisão.
- Ordenar entradas por `(level, skill_id)` e exigir níveis entre 1 e 99 e IDs
  positivos representáveis como int32. Limitar a tabela a 256 entradas para
  manter buffers de preview e contratos limitados.
- Referenciar cada ID distinto de habilidade exatamente uma vez em
  `database_references`; permitir que a mesma habilidade apareça em níveis
  diferentes.
- Acrescentar somente o chunk `Actor.skills` ao novo registro e preservar todos
  os registros de ator anteriores byte a byte. Recomputar os bytes do staging
  a partir da operação tipada no Transaction Store.
- Continuar com `change_set_preview` buffer-only; não expor bytes ao agente,
  não habilitar staging MCP e não declarar compatibilidade editorial/runtime
  sem Test Play no RPG Maker original.

## Evidência e validação

A estrutura é consistente com a revisão pinned de liblcf 0.8.1: `Actor.skills`
é um vetor de `Learning` e `Learning` contém `level` e `skill_id` ([actor.h](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/generated/lcf/rpg/actor.h),
[learning.h](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/generated/lcf/rpg/learning.h)). O buffer de teste foi lido com
`lcf2xml`/liblcf 0.8.1 para dois registros `(1, 7)` e `(5, 36)`. Testes
negativos cobrem lista vazia, limites, IDs, ordenação, duplicatas e referências
ausentes/divergentes. Testes do Transaction Store usam apenas diretórios
temporários sintéticos.

## Consequências e limites

- O preview confirma o formato binário lido pelo liblcf, mas não confirma
  comportamento ou valores aceitos pelo RPG Maker original.
- Nenhum LDB de projeto ou fixture foi alterado neste incremento.
- `database.actor.create` segue bloqueado no MCP. A abertura no editor e o
  Test Play de ator/habilidade continuam gates obrigatórios antes de discutir
  uma allowlist transacional específica.
- Nenhuma habilidade é adicionada à personagem canônica nem a uma memória
  narrativa `user_approved` por esta operação.

### Atualização posterior — QA_AUTONOMOUS_MODE (2026-12-17)

A afirmação acima registra o estado no momento deste ADR e foi superada pela
autorização persistente do proprietário para ciclos técnicos em cópias QA
descartáveis. A conexão `sgd-maker-r03-qa`, quando iniciada explicitamente com
`--qa-automatic`, agora aceita staging e recibo técnico bundle-bound para
`database.actor.create`; o MCP normal permanece read-only. Nenhum recibo humano
ou decisão narrativa é criado por esse modo. A autorização QA não transforma
este ADR em evidência de compatibilidade funcional: editor, Test Play, recovery
e Undo continuam gates separados. A política de equipamento requer tipo de slot
e permissões explícitas para ator e classe; valores incompatíveis são rejeitados.
