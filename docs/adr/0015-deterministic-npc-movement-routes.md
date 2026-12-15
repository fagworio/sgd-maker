# ADR 0015 — Rotas cardinais tipadas para NPCs

- **Status:** PASS limitado em cópia QA descartável (2026-12-15)
- **Data:** 2026-12-15
- **Escopo:** R07-B04D, rota cardinal personalizada em NPC criado do zero

## Contexto

Os perfis estacionários B04A–B04C não demonstravam movimento autônomo de um
evento recém-criado. O primeiro perfil móvel precisa reutilizar o Project Core,
o serializador LCF lossless, o ChangeSet e o Transaction Store existentes, sem
clonar eventos, aceitar parâmetros LCF livres ou transformar o RPG Maker em
uma API controlada pelo núcleo Rust.

## Decisão

- Manter `stationary` como movimento padrão e acrescentar o perfil tipado
  `custom_route`, com 1–64 comandos de movimento cardinal ou mudança de direção,
  velocidade 1–6, frequência 1–8 e flags explícitas `repeat`/`skippable`.
- Mapear os comandos RM2K3 confirmados por liblcf e pelo evento serializado:
  mover cima/direita/baixo/esquerda usa códigos `0..3`; virar cima/direita/
  baixo/esquerda usa `12..15`; tipo de movimento personalizado é `6`. O evento
  contém a lista nativa de comandos da rota e seus parâmetros de velocidade,
  frequência e repetição. Não se aceitam IDs ou parâmetros arbitrários.
- Para rotas repetitivas, exigir retorno à posição inicial. O planner verifica
  limites, ocupação, acesso, direção e cada segmento com `map_passability` no
  mesmo ID/revisão. Somente arestas `PASSABLE` completas são aceitas.
- Classificar o resultado como viabilidade **estática**. O Project Core não
  simula a agenda de movimento, outras páginas, eventos que se movem, espera,
  colisões temporizadas ou a política do interpretador ao ignorar bloqueios.
  Estados não modelados continuam conservadores; esta mudança não enfraquece
  os guards `UNKNOWN` de passabilidade.
- Preservar o perfil estacionário e a allowlist existente. Proposal, ChangeSet e
  schemas carregam o mesmo movimento/rota; o MCP padrão continua read-only. A
  escrita da homologação permanece no processo QA dedicado, na cópia marcada e
  pelo Transaction Store oficial.

## Evidência e limites

No RPG Maker 2003 Steam 1.1.2.1, em Wine 10.0 no Xephyr `:100`, o NPC `Guardiao`
do evento 20 em `Brian's House` (mapa 2, `(8,6)`) executou a rota horizontal
`face_right, move_right ×3, face_left, move_left ×3`, speed/frequency `3`,
`repeat=true`, `skippable=false`. A sequência temporal mostrou pelo menos dois
ciclos completos, retorno ao início, orientação nos extremos e a saudação
`Estou patrulhando esta area.` ao interagir. Quando o jogador ocupou o caminho,
o NPC esperou; depois que o jogador saiu, a patrulha retomou. Isto comprova
somente a resposta desse perfil nativo a esse obstáculo dinâmico.

A transação `tx-aed130fdd4f79a7c0e2b0f72` foi staged, autorizada com
`QA_AUTOMATIC` na raiz QA autorizada, aplicada e desfeita pelo MCP oficial.
`Map0002.lmu` passou de
`b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` para
`aaa8ebbb997297509627bdb4d0bd86af8baa38a2e299e7c6c768f1567812d5d3` e voltou
ao hash inicial; o readback final confirmou os 19 eventos anteriores e a
ausência do evento 20. liblcf 0.8.1 releu os códigos e os parâmetros do evento.
O projeto original permaneceu igual nos 7/7 arquivos inventariados. A cópia
independente de Test Play permaneceu igual ao manifesto em 48/48 arquivos.
Vídeos e capturas permanecem fora do Git, na pasta de evidências QA registrada
no [DEVLOG](../DEVLOG.md).

Este é **PASS limitado** para esse mapa, rota, personagem e versão do editor.
Somente speed/frequency `3`, `repeat=true`, `skippable=false` foram exercitados
no Test Play. Rotas aleatórias ou condicionais, pausas, rotas abertas, outros
tipos de bloqueio e a semântica de `skippable=true` seguem sem homologação.
Nenhuma escrita em projeto real é liberada. As etapas B04D seguintes permanecem
separadas e não são antecipadas por este ADR.
