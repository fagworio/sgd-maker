# ADR 0009 — Transação experimental para criação de NPC do zero

- **Status:** Implementada no código; homologação MCP/editor/Test Play pendente
- **Data:** 2026-12-14
- **Escopo:** R07-B02, `event.npc.create` em uma cópia descartável

## Contexto

O R04-HARDEN já vincula confirmação a conexão, raiz canônica, identidade e
revisão do projeto, transação, operação e hashes. O Project Core passou a gerar
um buffer de NPC em memória, sem clonar eventos. O transaction-store e a
fronteira MCP, porém, ainda recusavam qualquer operação fora da substituição de
diálogo. A solicitação de produto exige avançar essa operação até um fluxo
reversível, mantendo o servidor normal read-only.

## Decisão

- Permitir somente a operação tipada `event.npc.create`, em conjunto com a
  substituição de diálogo já permitida. Clonagem por template e operações
  desconhecidas continuam rejeitadas antes de criar staging.
- Reutilizar a revisão, candidato, validação de passabilidade, serializer,
  staging externo, recibos, journal, approval, apply, undo e recovery existentes.
  Não criar outro servidor, parser, store ou caminho de escrita.
- Manter a criação em uma única cópia descartável autorizada. O processo
  dedicado continua exigindo `--staging-root`, `--write-root` igual à raiz
  autorizada e o marcador de cópia. A conexão normal continua sem ferramentas
  mutáveis.
- Vincular o preview exato e a confirmação humana existente a todos os campos
  revisados do NPC, incluindo mapa, ID novo, posição, camada, origem, estado,
  gráfico, diálogo, revisão e hashes. Cada chamada de approval, apply, undo ou
  recovery continua a exigir uma confirmação humana nova no cliente Codex.
- Recusar texto não ASCII quando a codificação efetiva do projeto não puder ser
  confirmada pelo Project Core. Não inferir encoding para liberar acentos.
- Não declarar homologação funcional pelo fato de o teste sintético transacional
  passar. A operação continua experimental até o ciclo MCP real, readback no
  RPG Maker, interação por botão de ação, Test Play, Undo e Test Play restaurado
  serem comprovados na cópia QA.

## Consequências

- O staging e as transações passam a aceitar NPCs novos sem remover os gates de
  R04-HARDEN. O teste da transação pode operar sobre fixtures sintéticas sem
  tocar em nenhum projeto de usuário.
- O MCP read-only permanece sem escrita. Ferramentas mutáveis só aparecem no
  processo dedicado opt-in e não são autorizadas por annotations ou por um draft.
- Codificação não confirmada limita temporariamente o diálogo a texto ASCII.
- O evento ainda precisa de validação pelo editor original; o preview estrutural
  e o resultado de passabilidade não provam a renderização ou a interação real.

## Evidência inicial

Em 2026-12-14, o MCP stdio release em processo read-only consultou a cópia QA
R03: `project_inspect`/`project_validate` encontraram snapshot consistente e
sem diagnósticos; `npc_candidate_plan` confirmou ocupação, entrada e acesso
adjacente `PASSABLE` para o evento 12 em `(12,4)`, com origem `(11,4)`. O
`proposal_validate` aceitou o draft e `change_set_preview` retornou hashes,
diff limitado, `write_applied=false`, `staging_status=not_staged` e preservação
dos 11 eventos existentes. A tentativa com acentos foi recusada pela codificação
não verificada. Nenhum bundle foi staged nesta consulta.

Testes sintéticos verificaram a passagem do tipo `event.npc.create` pelo
staging, contexto de approval, apply e undo com hashes exatos, além da rejeição
de operações desconhecidas antes de gravar artefatos. Isso não substitui a
transação MCP/Desktop e a homologação no RPG Maker ainda pendentes.
