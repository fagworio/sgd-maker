# ADR 0027 — Criação Tipada de Grupos de Monstros (`database.troop.create`)

- **Status:** Aceito (`R10.11`)
- **Data:** 2026-12-19
- **Escopo:** `Database.troops` (`chunk 0x0f` em `RPG_RT.ldb`), `TroopMember` (`0x02`), `TroopPage` (`0x0b`), `TroopPageCondition` e `EventCommand` de batalha.

## 1. Auditoria Binária LCF e `liblcf 0.8.1`

A coleção `Database.troops` reside no chunk top-level `0x0f` de `RPG_RT.ldb` (`array_object` de `Troop`, conforme `crates/project-core/src/lcf_audit_schema.tsv`).

Cada registro `Troop` é precedido pelo seu `id` (`1..=5000`, BER varint) e encerrado pelo terminador `0x00`:

| Chunk | Campo (`liblcf` / `lcf2xml`) | Tipo LCF | Default omitido comprovado | Descrição |
|---|---|---|---|---|
| `0x01` | `name` | `string` | — (sempre escrito) | Nome da tropa (`1..=20` bytes, ASCII/Windows-1252 sem controles) |
| `0x02` | `members` | `array_object<TroopMember>` | `[]` | Membros da tropa (`1..=8` membros) |
| `0x03` | `auto_alignment` | `bool` (`varint 0/1`) | `false` (omitido em `#1..#3`) | Alinhamento automático dos membros |
| `0x04` | `terrain_set_size` | `varint` | `0` (omitido quando vazio) | Quantidade de flags em `terrain_set` |
| `0x05` | `terrain_set` | `u8[]` (`bytes` 0/1) | `[]` (`05 00` em `#1`) | Bitset de terrenos onde a tropa pode aparecer |
| `0x06` | `appear_randomly` | `bool` | `false` (omitido em `#1..#3`) | Aparição aleatória dos membros |
| `0x0b` | `pages` | `array_object<TroopPage>` | `[]` | Páginas de evento de batalha |

### Sub-chunks de `TroopMember` (`0x02`)
| Chunk | Campo | Tipo LCF | Default omitido comprovado | Descrição |
|---|---|---|---|---|
| `0x01` | `enemy_id` | `varint` | `1` (omitido em `#1` quando `enemy_id=1`) | ID do inimigo em `Database.enemies` (`1..=5000`) |
| `0x02` | `x` | `varint` | `0` | Posição X no viewport de batalha (`0..=320`) |
| `0x03` | `y` | `varint` | `0` | Posição Y no viewport de batalha (`0..=240`) |
| `0x04` | `invisible` | `bool` | `false` (omitido quando `false`) | Oculto no início da batalha (mid-battle appearance) |

### Sub-chunks de `TroopPage` (`0x0b`) e `TroopPageCondition` (`0x02`)
- `TroopPage`:
  - `0x02` `condition`: objeto `TroopPageCondition`
  - `0x0b` `event_commands_size`: `varint` com tamanho em bytes de `event_commands`
  - `0x0c` `event_commands`: stream binário de `EventCommand` terminado em `00 00 00 00`
- `TroopPageCondition`:
  - `0x01` `flags`: `2` bytes little-endian (`u16`) com os 10 bits:
    - bit 0 (`0x0001`): `switch_a`
    - bit 1 (`0x0002`): `switch_b`
    - bit 2 (`0x0004`): `variable`
    - bit 3 (`0x0008`): `turn`
    - bit 4 (`0x0010`): `fatigue`
    - bit 5 (`0x0020`): `enemy_hp`
    - bit 6 (`0x0040`): `actor_hp`
    - bit 7 (`0x0080`): `turn_enemy`
    - bit 8 (`0x0100`): `turn_actor`
    - bit 9 (`0x0200`): `command_actor`
  - Sub-chunks `0x02..0x17` (omitidos quando iguais ao default RM2K3):
    - `0x02` `switch_a_id` (`1`), `0x03` `switch_b_id` (`1`)
    - `0x04` `variable_id` (`1`), `0x05` `variable_value` (`0`)
    - `0x06` `turn_a` (`0`), `0x07` `turn_b` (`0`)
    - `0x08` `fatigue_min` (`0`), `0x09` `fatigue_max` (`100`)
    - `0x0a` `enemy_id` (`0`, índice 0-based na tropa `0..=7`), `0x0b` `enemy_hp_min` (`0`), `0x0c` `enemy_hp_max` (`100`)
    - `0x0d` `actor_id` (`1`), `0x0e` `actor_hp_min` (`0`), `0x0f` `actor_hp_max` (`100`)
    - `0x10` `turn_enemy_id` (`0`, índice 0-based `0..=7`), `0x11` `turn_enemy_a` (`0`), `0x12` `turn_enemy_b` (`0`)
    - `0x13` `turn_actor_id` (`1`), `0x14` `turn_actor_a` (`0`), `0x15` `turn_actor_b` (`0`)
    - `0x16` `command_actor_id` (`1`), `0x17` `command_id` (`1`)

## 2. Escopo Homologado de Comandos de Evento de Batalha (`TroopPage.commands`)

Para garantir segurança determinística e zero opcodes não auditados, `database.troop.create` aceita apenas comandos tipados no enum discriminado `TroopBattleCommand`:
1. `show_message` (`lines: Vec<String>`, `1..=4` linhas de `1..=50` bytes): codifica `10110` (`ShowMessage`) + `20110` (`MessageLine`).
2. `control_switches` (`switch_id`, `value: bool`): codifica `10210` (`[0, switch_id, switch_id, value ? 0 : 1]`).
3. `control_variables` (`variable_id`, `operation: 0..=4`, `value: i32`): codifica `10220` (`[0, variable_id, variable_id, operation, 0, value, 0]`).
4. `enemy_appear` (`member_index: 0..members.len()`): codifica `13210` (`[member_index]`) para aparição em meio de batalha de membro com `invisible: true`.

Qualquer comando fora dessa lista é rejeitado em `proposal_validate` e `change_set_preview`/`stage`/`recompute`.

## 3. Limites Nativos e Integridade Referencial

- `members`: `1..=8` membros; `enemy_id` deve existir em `Database.enemies`; `x` em `0..=320`; `y` em `0..=240`.
- `terrain_set`: quando informado, tamanho máximo igual ao maior ID em `Database.terrains`.
- `pages`: `condition` valida `switch_a_id`/`switch_b_id` em `Database.switches`, `variable_id` em `Database.variables`, `actor_id`/`turn_actor_id`/`command_actor_id` em `Database.actors`, `enemy_id`/`turn_enemy_id` `< members.len()`, e percentuais `0..=100` (`min <= max`).
- `default_profile`: `"rpgmaker2003-steam-1.1.2.1-troop-v1"`.
