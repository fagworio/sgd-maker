# ADR 0026 — Criação Tipada de Inimigos no Database (`database.enemy.create`)

- **Status:** Aceito (`R10.10`)
- **Data:** 2026-12-18
- **Escopo:** `Database.enemies` (`chunk 0x0e` em `RPG_RT.ldb`) e `EnemyAction` (`chunk 0x2a`)

## 1. Auditoria Binária LCF e `liblcf 0.8.1`

A coleção `Database.enemies` reside no chunk top-level `0x0e` de `RPG_RT.ldb` (`array_object` de `Enemy`, conforme `crates/project-core/src/lcf_audit_schema.tsv`).

Cada registro `Enemy` é precedido pelo seu `id` (`1..=5000`, BER varint) e encerrado pelo terminador `0x00`, contendo os seguintes sub-chunks:

| Chunk | Campo (`liblcf` / `lcf2xml`) | Tipo LCF | Default omitido comprovado | Descrição |
|---|---|---|---|---|
| `0x01` | `name` | `string` | — (sempre escrito) | Nome do inimigo (`1..=20` bytes, ASCII/Windows-1252 sem controles) |
| `0x02` | `battler_name` | `string` | `""` (vazio permitido) | Nome do gráfico em `Monster/` (projeto ou RTP), `0..=64` bytes sem `/`, `\`, `..` |
| `0x03` | `battler_hue` | `varint` | `0` (omitido em `#1`, `#9`) | Deslocamento de matiz (`0..=360`) |
| `0x04` | `max_hp` | `varint` | `10` (escrito em `#1`, `#9`) | HP máximo (`1..=999999`) |
| `0x05` | `max_sp` | `varint` | `10` (escrito inclusive quando `0` em `#1`: `05 01 00`) | MP/SP máximo (`0..=9999`) |
| `0x06` | `attack` | `varint` | `10` | Ataque (`1..=9999`) |
| `0x07` | `defense` | `varint` | `10` | Defesa (`1..=9999`) |
| `0x08` | `spirit` | `varint` | `10` | Espírito/Inteligência (`1..=9999`) |
| `0x09` | `agility` | `varint` | `10` | Agilidade (`1..=9999`) |
| `0x0a` | `transparent` | `bool` (`varint 0/1`) | `false` (omitido em `#1`, `#9`) | Gráfico translúcido em batalha |
| `0x0b` | `exp` | `varint` | `0` | Experiência concedida (`0..=999999`) |
| `0x0c` | `gold` | `varint` | `0` | Ouro concedido (`0..=999999`) |
| `0x0d` | `drop_id` | `varint` | `0` (omitido em `#1`, `#9`) | ID do item dropado (`0` = nenhum, ou `1..=5000` existente em `Database.items`) |
| `0x0e` | `drop_prob` | `varint` | `100` (omitido em `#1`, `#9`) | Probabilidade de drop em `%` (`0..=100`) |
| `0x15` | `critical_hit` | `bool` | `false` (omitido em `#1`, `#9`) | Permite acerto crítico |
| `0x16` | `critical_hit_chance` | `varint` | `30` (omitido em `#1`, `#9`) | Chance `1 em N` (`1..=100`, default RM2K3 `30`) |
| `0x1a` | `miss` | `bool` | `false` (omitido em `#1`, `#9`) | Ataques normais erram frequentemente |
| `0x1c` | `levitate` | `bool` | `false` (omitido em `#1`; `#9` = `1c 01 01`) | Flutua no ar (imunidade a terreno/efeito aéreo) |
| `0x1f` | `state_ranks_size` | `varint` | `0` (omitido quando vazio) | Quantidade de entradas em `state_ranks` |
| `0x20` | `state_ranks` | `u8[]` (`bytes`) | `[]` (`20 00` quando vazio em `#1`, `#9`) | Vetor de ranks por estado (`0=A, 1=B, 2=C, 3=D, 4=E`) |
| `0x21` | `attribute_ranks_size` | `varint` | `0` (escrito quando não vazio) | Quantidade de entradas em `attribute_ranks` |
| `0x22` | `attribute_ranks` | `u8[]` (`bytes`) | `[]` | Vetor de ranks por atributo (`0=A, 1=B, 2=C, 3=D, 4=E`) |
| `0x2a` | `actions` | `array_object<EnemyAction>` | `[]` | Padrões de ação de IA em batalha (mínimo 1 recomendado para combate funcional) |

### Sub-chunks de `EnemyAction` (`0x2a`)

Cada elemento dentro de `0x2a` possui `id` (`1..=N` sequencial 1-based, BER varint) e terminador `0x00`:

| Chunk | Campo (`liblcf` / `lcf2xml`) | Tipo LCF | Default omitido comprovado | Descrição |
|---|---|---|---|---|
| `0x01` | `kind` | `varint` | `0` (escrito explicitamente em `#1` e `#9`) | `0 = basic`, `1 = skill`, `2 = transform` |
| `0x02` | `basic` | `varint` | `0` (escrito explicitamente em `#1` e `#9`) | Ação básica quando `kind = 0`: `0=Attack, 1=DoubleAttack, 2=Defend, 3=Observe, 4=Charge, 5=SelfDestruct, 6=Escape, 7=Nothing` |
| `0x03` | `skill_id` | `varint` | `1` (omitido quando `kind != 1` ou `skill_id = 1`) | ID da skill (`1..=5000` existente em `Database.skills`) quando `kind = 1` |
| `0x04` | `enemy_id` | `varint` | `1` (omitido quando `kind != 2` ou `enemy_id = 1`) | ID do inimigo alvo de transformação (`1..=5000`) quando `kind = 2` |
| `0x05` | `condition_type` | `varint` | `0` (escrito explicitamente em `#1` e `#9`) | `0=Always, 1=Switch, 2=TurnRange, 3=PartySize, 4=HpPercent, 5=SpPercent, 6=PartyLevel, 7=PartyExhaustion` |
| `0x06` | `condition_param1` | `varint` | `0` (omitido quando `0`) | Parâmetro 1 da condição (mínimo / múltiplo `A`) |
| `0x07` | `condition_param2` | `varint` | `0` (omitido quando `0`) | Parâmetro 2 da condição (máximo / constante `B`) |
| `0x08` | `switch_id` | `varint` | `1` (omitido quando `1`) | ID da switch quando `condition_type = 1` (`Switch`) |
| `0x09` | `switch_on` | `bool` | `false` | Ativa uma switch ao executar esta ação |
| `0x0a` | `switch_on_id` | `varint` | `1` | ID da switch ligada quando `switch_on = true` |
| `0x0b` | `switch_off` | `bool` | `false` | Desliga uma switch ao executar esta ação |
| `0x0c` | `switch_off_id` | `varint` | `1` | ID da switch desligada quando `switch_off = true` |
| `0x0d` | `rating` | `varint` | `50` (omitido quando `50`) | Prioridade relativa da ação (`1..=100`) |

### Evidências de Hex Real (`SGD Maker QA Fixture/RPG_RT.ldb`)
- `Enemy #1 (Slime)`: `battler_name="Slime"`, `max_hp=26`, `max_sp=0` (`05 01 00` explícito), `attack=26`, `defense=23`, `spirit=8`, `agility=15`, `exp=28`, `gold=5`, `state_ranks=[]` (`20 00`), `attribute_ranks=[2,2,2,2,1,1,2,3,1,1]` (`21 01 0a 22 0a 02020202010102030101`), 1 `EnemyAction` (`kind=0, basic=0, condition_type=0`).
- `Enemy #9 (Sylph)`: `levitate=true` (`1c 01 01`), `state_ranks=[]` (`20 00`), `attribute_ranks` tamanho 10, 2 `EnemyAction` (ação #2: `kind=1, basic=4, skill_id=15, condition_type=0`).

## 2. Política de `battler_name`, Ranks e Referências Cruzadas

1. **`battler_name`:** Aceita string opcional (`0..=64` bytes ASCII/Windows-1252 sem path traversal `/` ou `\`). Como projetos RM2K3 frequentemente referenciam gráficos padrão do RTP (`Slime`, `Bat`, etc.) que não ficam copiados na pasta `Monster/` do workspace nem no CI (`minimal-lcf`), a validação em `project-core` garante segurança sintática e de encoding sem exigir cópia de assets proprietários do RTP no repositório.
2. **`state_ranks` e `attribute_ranks`:** Vetores de inteiros `0..=4` (`0=A, 1=B, 2=C, 3=D, 4=E`). Quando omitidos, permanecem vazios (`[]`, semântico de `C=2` no `RPG_RT.exe`). Quando fornecidos, seu comprimento não pode exceder a quantidade de estados/atributos existentes no database (ou aceita prefixo até `max_id` existente).
3. **Integridade referencial:**
   - `drop_id > 0`: exige existência em `Database.items`.
   - `EnemyAction` com `kind == 1` (`skill`): exige `skill_id` existente em `Database.skills`.
   - `EnemyAction` com `kind == 2` (`transform`): exige `enemy_id` existente em `Database.enemies` ou igual a `new_enemy_id`.
   - `condition_type == 1` (`switch`), `switch_on == true`, `switch_off == true`: exige `switch_id` / `switch_on_id` / `switch_off_id` existente em `Database.switches`.

## 3. Contrato `database.enemy.create`

- `new_enemy_id`: inteiro sequencial (`existing_count + 1`, `1..=5000`).
- `default_profile`: `"rpgmaker2003-steam-1.1.2.1-enemy-v1"`.
- `encoding`: `"ascii"` ou `"windows-1252"` (com evidência de editor).
- `actions`: lista de `EnemyAction` (validada quanto a `kind`, `basic`, `rating`, condições e referências).
