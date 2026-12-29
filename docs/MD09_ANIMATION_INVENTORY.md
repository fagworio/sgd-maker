# MD09.01 — Inventário Canônico de Animações e Recursos de Combate

- **Projeto QA auditado:** `SGD Maker QA Fixture` (`RPG_RT.ldb` SHA-256: `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`)
- **Versão da IR:** `1.5`
- **Diferencial LCF (`lcf2xml`) × IR (`md01_dump_ir`):** **143855 comparações, 0 divergências (`PASS`)**

## 1. Resumo Quantitativo do Banco de Dados

| Categoria | Quantidade |
| --- | ---: |
| `Animation` (efeitos/magias) | 140 |
| `AnimationFrame` (quadros totais) | 3901 |
| `AnimationTiming` (eventos SFX/Flash/Shake) | 1479 |
| `BattlerAnimation` (conjuntos de poses/armas) | 32 |
| `BattlerAnimationPose` (poses totais) | 1024 |
| `BattlerAnimationWeapon` (armas totais) | 1024 |
| Atores / Classes / Estados | 1 / 18 / 10 |
| Armas (Item) / Habilidades com animação | 26 / 134 |
| Inimigos / Tropas | 115 / 88 |
| Recursos gráficos referenciados (`resolved` / `missing`) | 206 (206 / 0) |

## 2. Cobertura Semântica (MD09.01)

| ID | Capacidade | Parser | IR | Compilador | Runtime |
| --- | --- | --- | --- | --- | --- |
| `ANIM.01` | BattleCharSet poses (idle, attack, defend, damage, skill, victory, KO) | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PARTIAL_MD08` |
| `ANIM.02` | BattleWeapon independent weapon sprites and indices | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PLANNED_MD09.04` |
| `ANIM.03` | Animation frames & cells (cell_id, x, y, zoom, tone, transparency) | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PLANNED_MD09.04` |
| `ANIM.04` | AnimationTiming (frame, SE sound, flash_scope/RGB/power, screen_shake) | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PLANNED_MD09.05` |
| `ANIM.05` | Actor/Class/Weapon/Skill/State/Enemy/Troop animation references | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PLANNED_MD09.06` |
| `ANIM.06` | Enemy battler_hue & transparent flags | `VERIFIED` | `VERIFIED` | `VERIFIED_MD09.02` | `PLANNED_MD09.03` |
| `ANIM.07` | Battle2 large animations (128x128 cells in a 5x5, 640x640 sheet) | `VERIFIED` | `VERIFIED` | `PARTIAL_MD09.02_BATTLE2_FIXTURE_GAP` | `PLANNED_MD09.04` |

## 3. Artefatos Gerados

- [`MD09_ANIMATION_INVENTORY.json`](MD09_ANIMATION_INVENTORY.json)
- [`MD09_ANIMATION_COMPATIBILITY_MATRIX.json`](MD09_ANIMATION_COMPATIBILITY_MATRIX.json)
- [`MD09_LCF_IR_DIFFERENTIAL.json`](MD09_LCF_IR_DIFFERENTIAL.json)
- [`MD09_ASSET_MANIFEST.json`](MD09_ASSET_MANIFEST.json)


## Integração no build

O alvo `make assets` exporta o bundle da IR e compila o pacote MD09 automaticamente; o manifesto unificado valida schema, identidade/revisão e SHA-256 dos 53 sidecars. Duas execuções `make all` v3 foram byte-determinísticas: MD09 `6f9aac5e49cf22e6eafc5c57801f4acad36cf441498f8e3f57d4e5bd628b4d5f`, manifesto unificado `0d24da28d5b90f62fa209fddf8765f1511bc83a1e2a05310e6037622fd980355`; ABI `3`. Uma coordenada temporária na IR propagou de x=24 para x=41 no pacote compilado. O renderer C ainda não consome esse pacote nem altera a ROM.

O compilador `md09.02.v3` distingue `tile_columns` do recorte de `sheet_tile_columns`, o stride completo da folha (Battle 60, Battle2 80). Testes verificam origem 720 para a segunda linha Battle e 5184 para `cell_id=24` Battle2. O budget SAT lê bancos por tile: na fixture, a estimativa de recomposição em peças 32×32 separadas por banco é 72 entries; um sprite por cada tile opaco seria 560. A primeira estimativa exige recomposição por banco, ainda não implementada/testada no renderer; por isso não é uma aprovação de fit runtime.
