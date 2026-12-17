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
  - **R10.08-B:** Equipamentos (`Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`).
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
- `Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`, `Book`, `Material`, `Special` e `Switch` ficam explicitamente fora deste escopo até as subfases `R10.08-B/C/D`.
