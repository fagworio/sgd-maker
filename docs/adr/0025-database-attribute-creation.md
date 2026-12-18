# ADR 0025 — Criação Tipada de Atributos no Database (`database.attribute.create`)

- **Status:** Aceito (`R10.09.5`)
- **Data:** 2026-12-18
- **Escopo:** `Database.attributes` (`chunk 0x11` em `RPG_RT.ldb`)

## 1. Auditoria Binária LCF e `liblcf 0.8.1`

A coleção `Database.attributes` reside no chunk top-level `0x11` de `RPG_RT.ldb` (`array_object` de `Attribute`, conforme `crates/project-core/src/lcf_audit_schema.tsv`).

Cada registro `Attribute` é precedido pelo seu `id` (`1..=5000`, BER varint) e encerrado pelo terminador `0x00`, contendo os seguintes sub-chunks:

| Chunk | Campo (`liblcf` / `lcf2xml`) | Tipo LCF | Default omitido comprovado | Descrição |
|---|---|---|---|---|
| `0x01` | `name` | `string` | — (sempre escrito) | Nome do atributo (`1..=20` bytes, ASCII/Windows-1252 sem controles) |
| `0x02` | `type` | `varint` | `0` (escrito explicitamente em hex real: `02 01 00` e `02 01 01`) | `0 = physical` (Físico), `1 = magical` (Mágico) |
| `0x0b` | `a_rate` | `varint` | `300` | Multiplicador (%) para Rank A (`0..=1000`) |
| `0x0c` | `b_rate` | `varint` | `200` | Multiplicador (%) para Rank B (`0..=1000`) |
| `0x0d` | `c_rate` | `varint` | `100` (omitido em `Sword` e `Fire` na fixture QA) | Multiplicador (%) para Rank C (`0..=1000`) |
| `0x0e` | `d_rate` | `varint` | `50` (omitido em `Fire`, escrito `4b`=`75` em `Sword`) | Multiplicador (%) para Rank D (`0..=1000`) |
| `0x0f` | `e_rate` | `varint` | `0` (omitido em `Fire`, escrito `32`=`50` em `Sword`) | Multiplicador (%) para Rank E (`0..=1000`) |

### Evidências de Hex Real (`SGD Maker QA Fixture/RPG_RT.ldb`)
- `Attr #1 Sword` (`type=0`): `01 05 53776f7264 02 01 00 0b 02 8116 0c 01 7d 0e 01 4b 0f 01 32 00` (`a=150, b=125, c=100 [omitido], d=75, e=50`).
- `Attr #5 Fire` (`type=1`): `01 04 46697265 02 01 01 0b 02 8148 0c 02 8116 00` (`a=200, b=150, c=100 [omitido], d=50 [omitido], e=0 [omitido]`).

## 2. Semântica em Combate no RPG Maker 2003

1. **Tipo (`physical` vs. `magical`):**
   - `0` (`physical`): atributos físicos (ex.: armas, golpes físicos); interagem com redução física/defesa e `attribute_set` de `Weapon`/`Skill`.
   - `1` (`magical`): atributos mágicos (ex.: elementos); interagem com `Skill`/`Equipment` e resistências elementais.
2. **Ranks de Inimigo (`Enemy.attribute_ranks`):**
   - Valores `0=A, 1=B, 2=C, 3=D, 4=E`. Atributos além do comprimento de `attribute_ranks` assumem Rank `C` (`2`, multiplicador `c_rate`) por padrão no `RPG_RT.exe`.
3. **Referências Cruzadas:**
   - `Skills`: `attribute_effects` (`0x2b`/`0x2c`, bitset de IDs de atributos — suportado opcionalmente em `database.skill.create` para validação/combate).
   - `Items` (`Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`): `attribute_set` (`0x41`/`0x42`, bitset de IDs de atributos). Em equipamentos de proteção (`Shield..Accessory`), marcar um atributo reduz em 1 nível o rank de dano sofrido (ex.: `Rank C -> Rank D`, aplicando `d_rate` em vez de `c_rate`).

## 3. Contrato `database.attribute.create`

- `new_attribute_id`: inteiro sequencial (`existing_count + 1`, `1..=5000`).
- `name`: string não vazia, `1..=20` bytes, `encoding` (`ascii` ou `windows-1252` com evidência de editor).
- `attribute_type`: `"physical"` (`0`) ou `"magical"` (`1`) (ou inteiro `0..=1`).
- `a_rate`, `b_rate`, `c_rate`, `d_rate`, `e_rate`: inteiros `0..=1000` (defaults: `300, 200, 100, 50, 0`).
- `default_profile`: `"rpgmaker2003-steam-1.1.2.1-attribute-v1"`.
