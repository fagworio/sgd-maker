# ADR 0009 — Transação experimental para criação de NPC do zero

- **Status:** Primeiro ciclo homologado em cópia descartável; uso em projetos reais continua bloqueado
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

> **Atualização de política — ADR 0011:** a afirmação histórica de confirmação humana nova para cada ferramenta refere-se ao fluxo manual. `QA_AUTOMATIC` pode executar transações somente na conexão QA dedicada, sob as restrições e recibos separados de [ADR 0011](0011-qa-automatic-disposable-mode.md); projetos reais continuam bloqueados.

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

## Homologação do primeiro NPC — 2026-12-14

A conexão MCP `sgd-maker-r03-qa` executou o ciclo real na cópia descartável
autorizada. A transação `tx-38e14dd17c8091541b43a852` staged e aprovou a criação
do evento 12 `Mercador` no mapa 1, Basement, em `(12,4)`, origem `(11,4)`,
People2 índice 7, camada `same`, movimento estacionário, trigger de botão de
ação e a fala `Ola, viajante! Quer ver minhas mercadorias?`. A saudação ficou
ASCII; a codificação efetiva do projeto continua sem confirmação.

O apply retornou `atomic_replace=true`, `backup_verified=true` e
`readback_verified=true`. `Map0001.lmu` mudou de
`sha256:e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04` para
`sha256:b52ca8ae2fb9425c91a68795719e3bfa6232f3ef63d03144f3a6dab519c19a29`.
No RPG Maker 2003 1.1.2.1 sob Wine 10.0/Xephyr `:100`, a página mostrou nome,
gráfico, trigger, camada e fala. O Test Play acessou Basement pela transferência
existente; o diálogo apareceu completo e uma tentativa de caminhar para o
Mercador não alterou a posição do jogador. O helper EasyRPG e uma instância
MCP read-only compararam a entrada para o tile ocupado como `BLOCKED`, sem
ferramentas mutáveis no catálogo dessa instância.

Após confirmação humana separada, o Undo oficial retornou `state=undone` e
`undo_verified=true`, restaurando o hash original e a revisão
`sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
`map_read` confirmou 11 eventos e ausência do evento 12. Uma cópia restaurada
foi aberta no editor e também não mostrou o Mercador. O RPG Maker normalizou
`RPG_RT.lmt` e renomeou o `.r3proj` somente nas cópias de validação abertas;
a raiz transacional não foi aberta pelo editor. Capturas e inventários ficam
fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b03-merchant-2026-12-14/evidence/`.

**Cobertura posterior ao Undo:** editor reaberto e ausência do evento confirmada;
não há evidência de um segundo Test Play depois da restauração. A codificação
efetiva do projeto também não foi confirmada, então essa homologação permanece
limitada ao texto ASCII usado.

Esta evidência fecha o primeiro ciclo B02/B03 na fixture autorizada. Não
homologa NPCs arbitrários, outras codificações, outros gráficos/comandos,
criação em projetos reais ou o escopo estendido de passabilidade. O modo manual
continua exigindo confirmações humanas individuais; a exceção QA_AUTOMATIC para
cópias descartáveis está definida em ADR 0011.

## Escopo posterior — R07-B04A

O perfil de duas páginas é acompanhado separadamente no
[ADR 0010](0010-two-page-npc-profile.md). Sua primeira transação foi desfeita
depois que o Test Play mostrou que o switch permanecia OFF; isso não altera a
evidência B02/B03 acima. B04A segue sem homologação funcional até uma nova
transação corrigida passar pelo fluxo de confirmação e pelo Test Play das duas
páginas.
