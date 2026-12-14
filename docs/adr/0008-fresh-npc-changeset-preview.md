# ADR 0008 — Preview tipado de NPC novo em memória

- **Status:** Preview implementado; a decisão de staging/apply NPC foi supersedida pelo ADR 0009
- **Data:** 2026-12-14
- **Escopo:** integração R07-B01 do candidato e serializer LCF ao ChangeSet existente

## Contexto

O Project Core já tinha um candidato semântico e um encoder experimental que
constrói um evento novo sem clonar condições, comandos ou controle de fluxo de
outro NPC. Isolados, esses componentes não impediam que uma proposta usasse
bytes planejados para uma posição, origem, estado ou fala diferentes do que a
pessoa revisou. O transaction-store existente foi homologado somente para
substituição de diálogo.

## Decisão

- Adicionar `event.npc.create` ao contrato ChangeSet v1 como operação de
  preview em memória, sem criar outro parser, servidor MCP ou módulo de escrita.
- Vincular projeto, revisão, ID novo, nome, mapa, posição, camada, origem,
  estado de runtime, referência existente de charset e fala exata entre draft e
  operação executável. Recalcular o candidato do mesmo snapshot antes de
  construir o buffer.
- Preservar os hashes dos registros existentes, retornar apenas hashes/diff
  limitado e descartar os bytes planejados ao fim da chamada. Não devolver os
  bytes ao cliente MCP.
- Aceitar no runtime JSON somente mapas de chaves decimais positivas, únicas e
  convertíveis a IDs `u32`; rejeitar zero, chaves inválidas e aliases como
  `"01"`/`"1"`.
- Bloquear a operação antes do staging. Approval/apply/recovery/undo continuam
  limitados a `event.message_line.replace` pelo transaction-store. Não ampliar
  esses gates até a nova operação passar revisão de formato, liblcf, editor,
  Test Play e testes transacionais específicos. **Esta decisão foi substituída
  pelo ADR 0009 em 2026-12-14:** a allowlist agora inclui a criação tipada em
  cópia descartável, sem habilitar a conexão normal ou declarar homologação.

## Consequências e limites

- A operação pode produzir um preview nativo que respeita a posição analisada
  e não herda comportamento implícito.
- Uma resposta de preview não é autorização, staging ou homologação funcional.
  A página ainda é uma operação experimental e a interação precisa ser
  comprovada no RPG Maker original numa cópia descartável.
- O MCP Desktop em execução pode anunciar schema antigo até reconectar ao
  binário atualizado. A existência do schema no checkout não comprova que a
  conversa ativa o carregou.

## Evidência

Testes unitários cobrem vínculo de cada campo de NPC, mismatch de candidato,
preservação de eventos preexistentes, schema da operação e rejeições do
runtime state. Testes focais passaram localmente em 2026-12-14. O MCP read-only
local validou draft e preview positivo na cópia QA. A transação NPC em MCP
Desktop, readback no editor original, Test Play da fala e ciclo real de undo
continuam pendentes; portanto o estado é experimental, não homologado.
