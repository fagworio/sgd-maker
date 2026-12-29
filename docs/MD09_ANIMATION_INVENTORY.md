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

O alvo `make assets` exporta o bundle da IR e compila o pacote MD09 automaticamente; o manifesto unificado valida schema, identidade/revisão e SHA-256 dos 53 sidecars. Duas execuções completas foram byte-determinísticas: MD09 manifesto `4d438ee84679736fd81a50d4a28c347751212d1cdeb39b1049632b4e9decb60a`, build manifest `879dcefe9185bd684f08628638761fa623191807b72fff2d7373d2ee8c521914`. Uma coordenada temporária na IR propagou de x=24 para x=41 no pacote compilado. Isso ainda não prova uso pelo renderer C nem mudança visual no ROM.
