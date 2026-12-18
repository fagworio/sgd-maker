# ADR 0023: Criação tipada de itens no LDB (`database.item.create`)

- Status: accepted
- Data: 2026-12-17
- Escopo: R10.08 (`R10.08-A` para `Common` e `Medicine`; base para `R10.08-B/C/D`)

## Contexto

A tabela `Database.items` (`0x0d`) do `RPG_RT.ldb` armazena 11 tipos distintos de itens (`0..=10`), cada um com subconjuntos específicos de campos ativos, defaults e invariantes semânticas no RPG Maker 2003. A criação ad-hoc de um único struct plano com dezenas de campos opcionais mistura regras de consumíveis, equipamentos, livros e itens especiais, dificultando a validação e a evolução segura.

Além disso, a auditoria da fase `R10.07.5` identificou que a validação de `skill` acabou duplicada entre `mcp-server` e `project-core`, e o parsing duplicado em `transaction-store`. Para `R10.08+`, essa duplicação é proibida.

## Decisão

### 1. Modelagem polimórfica discriminada por `item_type`

Modelar o payload específico de tipo de item como um enum Rust discriminado internamente por `item_type` (`#[serde(tag = "item_type", rename_all = "snake_case")]`) via `ItemKindPayload` em `crates/project-core/src/change_set/database/item.rs`:

- **Estratégia fatiada da R10.08:**
  - **R10.08-A:** `Common` (`type = 0`, Normal Goods / item chave) e `Medicine` (`type = 6`, consumível de recuperação).
  - **R10.08-B:** Equipamentos — `Weapon` (`type = 1`, B1), `Shield` (`type = 2`), `Armor` (`type = 3`), `Helmet` (`type = 4`) e `Accessory` (`type = 5`, B2).
  - **R10.08-C:** `Book` e `Material` (`Seed`).
  - **R10.08-D:** `Special` e `Switch`.

### 2. Fonte única de validação multi-erro no `project-core`

- Toda validação de domínio, referências, limites nativos e encoding reside **exclusivamente** em `crates/project-core/src/change_set/database/item.rs` (`validate_item_creation`), retornando diagnósticos multi-erro tipados compatíveis com `proposal_validate`.
- `crates/mcp-server/src/handlers/database/item.rs` atua apenas como adaptador fino delegando ao `project-core`.
- `crates/transaction-store/src/recompute.rs` delega o parsing (`parse_item_create_operation_value`) e a execução ao `project-core`.
- `crates/project-core` permanece puro, sem dependências para `transaction-store`, `narrative-memory`, `mcp-server`, `cli` ou `bridge`.

### 3. Preservação binária e estrutura LCF auditada (`liblcf 0.8.1` + `SGD Maker QA Fixture`)

A inspeção via `sgd-maker audit-lcf`, `lcf2xml` (`liblcf 0.8.1`) e documentação oficial instalada (`ditems.htm` em `rpg2003.chm`) comprovou os seguintes chunks, defaults e convenções para `Item` (`Common` e `Medicine`):

| Chunk | Campo | Tipo / Codificação | Default / Comportamento observado |
| :--- | :--- | :--- | :--- |
| `0x01` | `name` | String ASCII / Windows-1252 (com evidência) | Obrigatório, não vazio, até 20 bytes |
| `0x02` | `description` | String ASCII / Windows-1252 (com evidência) | Omitido se vazio; até 50 bytes |
| `0x03` | `type` | BER int | `0` (`Common`), `6` (`Medicine`) |
| `0x05` | `price` | BER int | Omitido se `0`; faixa `0..=999999` |
| `0x06` | `uses` | BER int | Omitido se `1` (default); `0` = infinito, `1..=5` |
| `0x0f` | `two_handed` | Bool (`0x00`/`0x01`) | `0x00` nos registros nativos observados |
| `0x1f` | `entire_party` | Bool (`0x00`/`0x01`) | `0x00` (`false`) ou `0x01` (`true`) |
| `0x20` | `recover_hp_rate` | BER int | Omitido se `0`; faixa `0..=100` |
| `0x21` | `recover_hp` | BER int | Omitido se `0`; faixa `0..=999` |
| `0x22` | `recover_sp_rate` | BER int | Omitido se `0`; faixa `0..=100` |
| `0x23` | `recover_sp` | BER int | Omitido se `0`; faixa `0..=999` |
| `0x25` | `occasion_field1` | Bool (`0x01`) | Omitido se `false`; `0x01` se somente menu/campo |
| `0x26` | `ko_only` | Bool (`0x01`) | Omitido se `false`; `0x01` se apenas nocauteados |
| `0x33` | `using_message` | BER int | `0x00` nos registros nativos observados |
| `0x3d` / `0x3e` | `actor_set_size` / `actor_set` | BER count + array de bytes `0x00`/`0x01` | Quando vazio: `0x3e` com `size=0` e `0x3d` omitido |
| `0x3f` / `0x40` | `state_set_size` / `state_set` | BER count + array de bytes `0x00`/`0x01` | Quando vazio: `0x40` com `size=0` e `0x3f` omitido; quando preenchido: `state_set_size = max_id` e `state_set[id-1] = 0x01` |
| `0x41` / `0x42` | `attribute_set_size` / `attribute_set` | BER count + array de bytes `0x00`/`0x01` | Quando vazio: `0x42` com `size=0` e `0x41` omitido |
| `0x46` | `animation_data` | Bloco binário `BattlerAnimationItemSkill` | `01 01 00` (1 registro default ID 1) para itens não-arma |
| `0x48` / `0x49` | `class_set_size` / `class_set` | BER count + array de bytes `0x00`/`0x01` | Quando vazio: `0x49` com `size=0` e `0x48` omitido |

#### Convenção real de bitsets (`state_set`, `actor_set`, `class_set`, `attribute_set`)

Apesar do nome histórico "bitset", o formato binário LCF armazena um **array de bytes booleanos** (`0x00` = `F`, `0x01` = `T`), indexado por `id - 1`. Por exemplo, em `Antidote` (cura estado ID `2`, `Poison`), `0x3f = 02` e `0x40 = 00 01`; em `Pocket Shelter` (estados `1..=8`), `0x3f = 08` e `0x40 = 01 01 01 01 01 01 01 01`.

#### Limites nativos e invariantes de `Medicine`

- **IDs:** alocação sequencial (`max_existing_id + 1`) ou `id` explícito sem colisão, respeitando o teto `5000`.
- **Invariante de `Medicine`:** deve possuir ao menos um efeito ativo (`recover_hp > 0 || recover_hp_rate > 0 || recover_sp > 0 || recover_sp_rate > 0 || !cured_state_ids.is_empty()`).
- **Referências:** todo ID em `cured_state_ids` deve existir no catálogo `states` da revisão atual e aparecer em `database_references` com categoria `states` (mesma regra para `usable_actor_ids` → `actors` e `usable_class_ids` → `classes` quando informados).

## Consequências e limites

- A criação de itens em produção ou fora de cópias QA descartáveis marcadas permanece bloqueada.
- O `MCP Server` normal permanece read-only; mutação via `qa_automatic` é restrita ao processo QA dedicado e aos tipos homologados (`Common` e `Medicine` na `R10.08-A`).
- `Shield`, `Armor`, `Helmet`, `Accessory`, `Book`, `Material`, `Special` e `Switch` ficam explicitamente fora do escopo até as subfases `R10.08-B2/C/D`.

## Adendo R10.08-B1: Auditoria dos 5 Equipamentos (`Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`)

A auditoria na documentação oficial (`ditems.htm` do `rpg2003.chm`), `liblcf 0.8.1` (`lcf2xml`) e dump hex do `RPG_RT.ldb` da fixture QA (`ID 17 Club`, `ID 19 Long Spear`, `ID 44 Wood Shield`, `ID 55 Leather Armor`, `ID 60 Mysticloth`, `ID 67 Leather Hat`, `ID 76 Amulet`, `ID 77 Magic Pendant`, `ID 78 Safety Boots`) comprovou:

### 1. Chunks e Limites Nativos Comprovados (Equipamentos `type = 1..=5`)

| Chunk | Campo | Tipo / Codificação | Faixa / Default comprovado | Aplicabilidade |
| :--- | :--- | :--- | :--- | :--- |
| `0x03` | `type` | BER int | `1` Weapon, `2` Shield, `3` Armor, `4` Helmet, `5` Accessory | Todos (`1..=5`) |
| `0x0b`..`0x0e` | `atk_points1`, `def_points1`, `spi_points1`, `agi_points1` | BER int assinado (`i32 as u32`, ex.: `-15` = `8f ff ff ff 71`) | `-500..=500`; omitido se `0` | Todos (`1..=5`) |
| `0x0f` | `two_handed` | Bool (`0x00`/`0x01`) | `false` (`0x00`) ou `true` (`0x01`); bloqueia escudo/segunda arma | `Weapon` (`0x00` nos demais) |
| `0x10` | `sp_cost` | BER int | `0..=999`; omitido se `0` | `Weapon` |
| `0x11` | `hit` | BER int | `0..=100`; default `90` (omitido se `90`) | `Weapon` |
| `0x12` | `critical_hit` | BER int | `0..=100`; omitido se `0` | `Weapon` |
| `0x14` | `animation_id` | BER int | ID positivo de `Database.animations`; default `1` | `Weapon` |
| `0x15`..`0x18` | `preemptive`, `dual_attack`, `attack_all`, `ignore_evasion` | Bool (`0x01`) | Omitidos se `false` | `Weapon` |
| `0x19`..`0x1c` | `prevent_critical`, `raise_evasion`, `half_sp_cost`, `no_terrain_damage` | Bool (`0x01`) | Omitidos se `false` | `Shield`..`Accessory` |
| `0x1d` | `cursed` | Bool (`0x01`) | Omitido se `false` (`Player can't unequip`) | Todos (`1..=5`) |
| `0x35` / `0x47` | `skill_id` / `use_skill` | BER int / Bool (`0x01`) | Omitidos se `use_skill == false`; quando ativo, `skill_id` existe em `Database.skills` | Todos (`1..=5`) |
| `0x3d`..`0x42`, `0x48`..`0x49` | `actor_set`, `state_set`, `attribute_set`, `class_set` | Arrays de bytes `0x00`/`0x01` + `*_size` | Quando vazio: `size = 0` e `*_size` omitido; quando preenchido: `0x01` em `[id - 1]` | Todos (`1..=5`) |
| `0x43` | `state_chance` | BER int | `0..=100`; omitido se `0` | Todos (`1..=5`) |
| `0x44` | `reverse_state_effect` | Bool (`0x01`) | Omitido se `false` | `Shield`..`Accessory` |
| `0x45` | `weapon_animation` | BER int | ID da animação de arma (`-1` se omitido; `>= 0` em `Weapon`) | `Weapon` |
| `0x46` | `animation_data` | Bloco binário `BattlerAnimationItemSkill` | `01 01 00` mínimo (ou tabela por ator) para `Weapon` e `01 01 00` nos demais | Todos |
| `0x4b` / `0x4c` | `ranged_trajectory` / `ranged_target` | BER int | `0..=1` (`trajectory`), `0..=3` (`target`); omitidos se `0` | `Weapon` |

### 2. Convenção de `actor_set` e `class_set` nos Equipamentos

Nos registros reais auditados (`Club`, `Wood Shield`, `Leather Armor`, `Leather Hat`, `Amulet`):
- Quando há restrição por ator ou classe, `actor_set` (`0x3d`/`0x3e`) e `class_set` (`0x48`/`0x49`) são arrays de bytes `0x00`/`0x01` (1-based).
- Quando um conjunto está vazio (`size = 0`, `*_size` omitido) no `Item` recém-criado, o RPG Maker 2003 exibe apenas os IDs explicitamente marcados como `0x01` na lista de equipáveis (`actor_set` com `0x01` nos atores permitidos; se `actor_set` for todos `0x00`, nenhum ator aparece marcado em `Usable by -> Actors`). Por isso, em `Weapon`, `usable_actor_ids` e `usable_class_ids` devem ser explícitos e validados contra `Database.actors` / `Database.classes`.

## Adendo R10.08-C.01: Auditoria de `Book` (`type = 7`) e `Material` / `Seed` (`type = 8`)

A auditoria em `ditems.htm` (`rpg2003.chm`), `lcf2xml` (`liblcf 0.8.1`) e `sgd-maker audit-lcf` sobre os itens `ID 10..15` (`HP Up`, `MP Up`, `Power Up`, `Guard Up`, `Mind Up`, `Speed Up`) do `RPG_RT.ldb` da fixture QA comprovou:

| Chunk | Campo | Tipo / Codificação | Faixa / Default comprovado | Aplicabilidade |
| :--- | :--- | :--- | :--- | :--- |
| `0x03` | `type` | BER int | `7` (`Book`), `8` (`Material` / `Seed`) | `Book` / `Material` |
| `0x05` | `price` | BER int | `0..=999999`; omitido se `0` | Ambos |
| `0x06` | `uses` | BER int | `0..=5` (`0` = infinito, `1..=5` = usos); omitido se `1` | Ambos |
| `0x29` | `max_hp_points` | BER int assinado (`i32 as u32`) | `-500..=500`; omitido se `0` | `Material` |
| `0x2a` | `max_sp_points` | BER int assinado (`i32 as u32`) | `-500..=500`; omitido se `0` | `Material` |
| `0x2b`..`0x2e` | `atk_points2`, `def_points2`, `spi_points2`, `agi_points2` | BER int assinado (`i32 as u32`) | `-50..=50` (conforme `ditems.htm`); omitido se `0` | `Material` |
| `0x35` | `skill_id` | BER int | ID positivo existente em `Database.skills` (obrigatório) | `Book` |
| `0x3d`..`0x3e`, `0x48`..`0x49` | `actor_set`, `class_set` | Arrays `0x00`/`0x01` + `*_size` | Elegibilidade por ator/classe (`usable_actor_ids`, `usable_class_ids`) | Ambos |
| `0x46` | `animation_data` | Bloco binário | `[0x01, 0x01, 0x00]` mínimo | Ambos |

- **Invariante de `Book` (`type = 7`):** `skill_id` é obrigatório (`>= 1`) e deve existir em `Database.skills` e em `database_references` (`category: "skills"`).
- **Invariante de `Material` (`type = 8`):** deve possuir ao menos um modificador permanente diferente de zero (`max_hp_points != 0 || max_sp_points != 0 || atk_points2 != 0 || def_points2 != 0 || spi_points2 != 0 || agi_points2 != 0`).
- **Limites mantidos para `R10.08-D`:** `Special` (`type = 9`) e `Switch` (`type = 10`) permanecem fora de escopo até a `R10.08-D`.

## Adendo R10.08-D.01: Auditoria de `Special` (`type = 9`) e `Switch` (`type = 10`)

A auditoria em `ditems.htm` (`rpg2003.chm`) e no schema `liblcf 0.8.1` (`lcf_audit_schema.tsv`) comprovou:

| Chunk | Campo | Tipo / Codificação | Faixa / Default comprovado | Aplicabilidade |
| :--- | :--- | :--- | :--- | :--- |
| `0x03` | `type` | BER int | `9` (`Special`), `10` (`Switch`) | `Special` / `Switch` |
| `0x05` | `price` | BER int | `0..=999999`; omitido se `0` | Ambos |
| `0x06` | `uses` | BER int | `0..=5` (`0` = infinito, `1..=5` = usos); omitido se `1` | Ambos |
| `0x33` | `using_message` | BER int | `0` (mensagem normal do item) ou `1` (mensagem da skill ativada); omitido se `0` | `Special` |
| `0x35` | `skill_id` | BER int | ID positivo existente em `Database.skills` (obrigatório) | `Special` |
| `0x37` | `switch_id` | BER int | ID positivo existente em `Database.switches` (obrigatório) | `Switch` |
| `0x39` | `occasion_field2` | Bool (`0x00`/`0x01`) | Default `true` (`0x01`); habilita uso no menu/campo | `Switch` |
| `0x3a` | `occasion_battle` | Bool (`0x00`/`0x01`) | Default `false` (`0x00`); habilita uso em batalha | `Switch` |
| `0x3d`..`0x3e`, `0x48`..`0x49` | `actor_set`, `class_set` | Arrays `0x00`/`0x01` + `*_size` | Elegibilidade por ator/classe (`usable_actor_ids`, `usable_class_ids`) | `Special` |
| `0x46` | `animation_data` | Bloco binário | `[0x01, 0x01, 0x00]` mínimo | Ambos |

- **Invariante de `Special` (`type = 9`):** `skill_id` é obrigatório (`>= 1`) e deve existir em `Database.skills` e `database_references` (`category: "skills"`), com `using_message` em `0..=1`.
- **Invariante de `Switch` (`type = 10`):** `switch_id` é obrigatório (`>= 1`) e deve existir em `Database.switches` e `database_references` (`category: "switches"`), com ao menos uma ocasião habilitada (`occasion_field || occasion_battle`).
