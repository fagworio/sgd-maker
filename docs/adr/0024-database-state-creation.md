# ADR 0024: Criação de Estados Nativos (`database.state.create`)

- **Status:** Aceito (`R10.09`)
- **Data:** 2026-12-18
- **Escopo:** `RPG_RT.ldb` tabela `States` (chunk raiz `0x12`), validação em `crates/project-core/src/change_set/database/state.rs`, codec lossless em `crates/project-core/src/lcf_lossless/database/state.rs`, exposição em `inspect.rs`, recomputação no `transaction-store`, adaptador MCP e schemas `proposal-v1` / `changeset-v1`.

## 1. Auditoria LCF e Documentação Oficial (`R10.09.01`)

A inspeção cruzada de `dstates.htm` (`rpg2003.chm`), `lcf2xml` (`liblcf 0.8.1`), `crates/project-core/src/lcf_audit_schema.tsv` e dump hexadecimal dos registros `State #1..#4` de `SGD Maker QA Fixture/RPG_RT.ldb` comprovou os seguintes chunks, tipos, defaults omitidos e limites nativos:

| Chunk | Campo | Tipo LCF | Faixa / Valores | Default omitido |
|---|---|---|---|---|
| `0x01` | `name` | String (encoding do projeto) | `1..=20` bytes (não vazio) | Obrigatório |
| `0x02` | `type` | BER u32 | `0` (`ends_after_battle`), `1` (`persists`) | `0` |
| `0x03` | `color` | BER u32 | `0..=19` | `6` |
| `0x04` | `priority` | BER u32 | `1..=100` (`Rating` em `dstates.htm`) | `50` |
| `0x05` | `restriction` | BER u32 | `0` (`none`), `1` (`no_action`), `2` (`attack_enemy`), `3` (`attack_ally`) | `0` |
| `0x0b` | `a_rate` | BER u32 | `0..=100` | `100` |
| `0x0c` | `b_rate` | BER u32 | `0..=100` | `80` |
| `0x0d` | `c_rate` | BER u32 | `0..=100` | `60` |
| `0x0e` | `d_rate` | BER u32 | `0..=100` | `30` |
| `0x0f` | `e_rate` | BER u32 | `0..=100` | `0` |
| `0x15` | `hold_turn` | BER u32 | `0..=999` | `0` |
| `0x16` | `auto_release_prob` | BER u32 | `0..=100` | `0` |
| `0x17` | `release_by_damage` | BER u32 | `0..=100` | `0` |
| `0x1e` | `affect_type` | BER u32 | `0` (`half`), `1` (`double`), `2` (`normal`) | `0` |
| `0x1f..0x22` | `affect_attack`, `affect_defense`, `affect_spirit`, `affect_agility` | Bool (`0x00`/`0x01`) | `false` / `true` | `false` |
| `0x23` | `reduce_hit_ratio` | BER u32 | `0..=100` | `100` |
| `0x24..0x26` | `avoid_attacks`, `reflect_magic`, `cursed` | Bool (`0x00`/`0x01`) | `false` / `true` | `false` |
| `0x27` | `battler_animation_id` | BER u32 | `0..=100` (ou ID em `battler_animations`; `100` = padrão `Status`) | `100` |
| `0x29`, `0x2b` | `restrict_skill`, `restrict_magic` | Bool (`0x00`/`0x01`) | `false` / `true` | `false` |
| `0x2a`, `0x2c` | `restrict_skill_level`, `restrict_magic_level` | BER u32 | `0..=10` | `0` |
| `0x2d`, `0x2e` | `hp_change_type`, `sp_change_type` | BER u32 | `0` (`lose`), `1` (`gain`), `2` (`none`) | `0` |
| `0x33..0x37` | `message_actor`, `message_enemy`, `message_already`, `message_affected`, `message_recovery` | String (encoding do projeto) | `0..=50` bytes | `""` (omitido) |
| `0x3d`, `0x41` | `hp_change_max`, `sp_change_max` | BER u32 | `0..=100` | `0` |
| `0x3e`, `0x42` | `hp_change_val`, `sp_change_val` | BER u32 | `0..=999` | `0` |
| `0x3f`, `0x43` | `hp_change_map_steps`, `sp_change_map_steps` | BER u32 | `0..=100` | `0` |
| `0x40`, `0x44` | `hp_change_map_val`, `sp_change_map_val` | BER u32 | `0..=999` | `0` |

## 2. Invariantes de Domínio e Segurança

1. **ID sequencial:** `new_state_id` deve ser igual a `existing_state_count + 1` (máximo `5000`, nunca sobrescrever `State #1 Death`).
2. **Encoding:** `name` e todas as 5 mensagens (`message_actor`, `message_enemy`, `message_already`, `message_affected`, `message_recovery`) seguem as regras estritas de ADR 0016/0017 (`ascii` por padrão, `windows-1252` apenas com evidência verificada).
3. **Referências cruzadas:** se `battler_animation_id != 100` e `< 100`, exige referência válida na categoria `battler_animations` (quando presente em `database_references`). `Skills`, `Items`, `Equipments` e `Enemies` já referenciam estados via `states`.
4. **Preservação binária:** registros existentes na tabela `States` (`0x12`) e todos os demais blocos/chunks desconhecidos do `RPG_RT.ldb` permanecem intactos byte a byte.
