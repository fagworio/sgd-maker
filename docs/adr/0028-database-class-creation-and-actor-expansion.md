# ADR 0028 — Criação de classes e expansão de atores

- **Status:** Em validação (R10.12, 2026-12-20)
- **Escopo:** `Database.classes` (`RPG_RT.ldb`, chunk `0x1e`), registro `Class` e vínculo opcional de `Actor` a classe/equipamentos/aprendizados.
- **Decisão:** manter toda validação e serialização no Project Core Rust; usar Proposal/ChangeSet tipados e o Transaction Store existente. O MCP normal permanece somente leitura. Escrita permanece restrita ao allowlist QA em cópias marcadas.

## Evidência de formato disponível

O schema versionado do Project Core identifica `Database.classes` como array de objetos `Class` em `0x1e`. O schema de auditoria lista os campos nativos abaixo. A definição instalada de liblcf 0.8.1 confirma os tipos semânticos e os defaults da estrutura C++; isso não demonstra, por si só, os defaults produzidos pelo Editor RM2K3 nem compatibilidade do runtime. A comparação de escrita com uma classe criada no Editor e o Test Play ainda são gates obrigatórios.

| Chunk `Class` | Campo liblcf | Codificação usada no codec | Estado da evidência |
|---|---|---|---|
| `0x01` | `name` | bytes conforme encoding validado do projeto | contrato e teste sintético |
| `0x15`–`0x18` | `two_weapon`, `lock_equipment`, `auto_battle`, `super_guard` | flag BER `1`, omissão para falso | leitura tipada; omissão ainda precisa de amostra do Editor |
| `0x1f` | `parameters` | seis curvas de nível 1–99 | round-trip sintético; limites do Editor pendentes |
| `0x29`–`0x2b` | `exp_base`, `exp_inflation`, `exp_correction` | BER inteiro; correção signed serializada em int32 | codec sintético; defaults/limites do Editor pendentes |
| `0x3e` | `battler_animation` | ID BER opcional | referência validada; comportamento visual pendente |
| `0x3f` | `skills[]` (`Learning`) | array de objetos com nível e ID da skill | codec e referência tipados; aprendizado em runtime pendente |
| `0x47`/`0x48` | tamanho e `state_ranks` | BER + bytes de ranks | round-trip sintético; semântica de runtime pendente |
| `0x49`/`0x4a` | tamanho e `attribute_ranks` | BER + bytes de ranks | round-trip sintético; semântica de runtime pendente |
| `0x50` | `battle_commands` | sequência de inteiros little-endian | round-trip sintético; defaults do Editor pendentes |

Nenhuma omissão de campo acima deve ser promovida como default comprovado sem uma fixture criada/salva pelo Editor RM2K3 e readback independente por liblcf. Valores oferecidos pelo perfil do Proposal são valores explícitos do perfil de autoria, não alegações de default nativo.

## Expansão retrocompatível de ator

`database.actor.create` conserva os payloads anteriores. Os campos novos são opcionais: `class_id`, `initial_equipment` e `skill_learnings` (expostos como `learnings[]` na linguagem de autoria). Quando fornecidos, as referências devem existir e ser citadas. A elegibilidade de equipamento considera os bitsets `actor_set` e `class_set`; uma arma `two_handed` não pode coexistir com escudo inicial. A validação do MCP é antecipatória; o Project Core revalida o ChangeSet antes de gerar bytes.

## Prova de preservação e limites

- O codec anexa o novo registro sem reserializar registros prévios e preserva chunks opacos no LDB de entrada. Se um banco sintético omite a coleção `Classes` vazia, insere somente esse chunk no lugar ordenado pelo ID e faz readback estrutural.
- A fixture CI `minimal-lcf` contém agora uma `Class` sintética gerada pelo codec; seus campos coincidem com `lcf2xml` na comparação semântica. Isso não é uma amostra criada pelo Editor.
- Testes sintéticos verificam curvas, ranks, aprendizados, flags e readback estrutural.
- O Transaction Store recompõe o LDB do original, rejeita diferença entre bytes planejados e recomputados, e tem teste de ciclo QA com aplicação, recovery sem replay e undo com hash exato.
- Ainda não há amostra de classe criada no Editor RM2K3 nem Test Play desta classe. R10.12.05/06 permanecem bloqueadas para homologação funcional até esses registros visuais/runtime.
- A matriz de cobertura de seis camadas não está completa: Project Core/Codec, MCP, Transaction Store, schemas e fixture/comparador CI têm testes direcionados; runtime real ainda está pendente.

## Consequências

O contrato pode ser desenvolvido e ensaiado em memória e fixtures sintéticas, mas a existência do caminho transacional não libera escrita em projetos reais nem permite marcar `database.class.create` como homologado no Editor/RPG_RT. A confirmação dos defaults e a homologação da classe e do ator precisam ocorrer em cópia QA canônica, com apply/undo oficiais e restauração de hash.
