# MD05 — Banco de Dados e Batalha ATB Mega Drive

- **Branch / Worktree:** `feat/md05-database-atb-battle` (`../sgd-maker-md05`, baseline `7e6d8d3` `feat/md04-events-npcs`)
- **Toolchain pinada:** SGDK `2.09` (`ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`), BlastEm (`md00-blastem-emu`), Rust `1.100.1`
- **Auditoria RM2K3:** [docs/MD05_BATTLE_AUDIT.md](file:///home/joaofagner/workfolder/sgd-maker-md05/docs/MD05_BATTLE_AUDIT.md)
- **Status:** Concluído (`MD05.00` + `MD05-A` + `MD05-B`)

## 1. IR de Banco de Dados e Compilador (`MD05.02`–`MD05.03`)

- **`integrations/md-ir`:** estendida consumindo estritamente o contrato read-only de `crates/project-core` (`actors`, `classes`, `skills`, `items`, `states`, `attributes`, `enemies`, `troops`), mantendo desacoplamento de hardware Mega Drive (`9/9` testes PASS).
- **`integrations/md-battle`:** compilador determinístico para tabelas compactas ROM-ready (`md05_battle_assets.h`), com soma de atributos de equipamentos (`SteelBlade` + `OakShield`), rejeição de referências órfãs/limites (`UnsupportedBattlePolicy::Reject`) e diagnósticos explícitos (`3/3` testes PASS).

## 2. Runtime de Batalha Cooperativo e ATB (`MD05.04`–`MD05.09`)

- **Máquina de estados não-bloqueante (`experiments/md05-battle-demo/src/battle_fsm.{h,c}`):**
  `BATTLE_INIT`, `BATTLE_ATB_TICK`, `BATTLE_PLAYER_MENU`, `BATTLE_TARGET_SELECT`, `BATTLE_EXECUTE_ACTION`, `BATTLE_TURN_TICK`, `BATTLE_VICTORY`, `BATTLE_DEFEAT`, `BATTLE_EXIT`.
- **ATB:** gauge inteiro `0..=30000`, incremento `(AGI_efetiva + 20) * 4` por frame (60 Hz), desempate determinístico por slot.
- **Combate, Habilidades e Estados:**
  - Ataque físico `(ATK/2) - (DEF/4)` com crítico `x3`, postura `DEFEND` (`/2` ou `/4` com `super_guard`) e variância determinística (`xorshift32` semente `0x20260501`).
  - `PoisonStrike` consome `4 MP`, aplica dano mágico+físico e estado `Poison` (`3` turnos, reduz `DEF` pela metade com `affect_type=0` e causa dano por turno em `BATTLE_TURN_TICK`).
  - Vitória concede `EXP` (`25`) e `Gold` (`18`) do `Troop` e executa retorno limpo ao mapa (`SCENE_FIELD`).

## 3. Validação Comparativa RM2K3 × BlastEm (`MD05.10`)

| Estágio | Estado Numérico (`antes -> depois`) | Evidência BlastEm |
|---|---|---|
| Início da cena (`SCENE_FIELD` -> `BATTLE_INIT`) | `Alex HP:120/120 MP:30`, `Goblin HP:045/045` | `md05_1_field.png` (`99a8cb...`), `md05_2_atb_menu.png` (`9aef15...`) |
| Preenchimento ATB + Menu | `Alex AGI:25` enche antes de `Goblin AGI:16`; menu `ATTACK / SKILL / DEFEND` | `md05_2_atb_menu.png` |
| Uso de Skill (`PoisonStrike`) + Estado `Poison` | `Alex MP: 30 -> 26`; `Goblin HP: 045 -> 023` (`-22`) + `PSN`; tick Poison `023 -> 019`; `Goblin hits Alex 120 -> 116` | `md05_3_poison_skill.png` (`265bd3...`), `md05_4_victory.png` |
| Ataque final + Vitória + Retorno ao mapa | `Goblin HP -> 0` (`Death`), `+25 EXP`, `+18 GOLD`, `BATTLE_EXIT` -> `SCENE_FIELD` | `md05_4_victory.png`, `md05_5_return_field.png` |

## 4. Orçamento de Hardware e Reprodutibilidade

- **Builds limpos bit-a-bit idênticos (`experiments/md05-battle-demo`):**
  - **ROM jogável manual (SEM `-DQA_AUTODEMO`):** `ROM_SHA256 = eab79ef48bb1b21412b078a5ca6664d6f5d7386159e9f995466179aa385e5248` (`131.072` bytes, confirmada em 2 builds limpos).
  - **ROM QA (`-DQA_AUTODEMO`):** `ROM_SHA256 = 79d24e77548ef6c96df0fd44598bade6e44e044e96ae4c09d498a2f5d2587c66` (`131.072` bytes).
  - `m68k-elf-size out/rom.out`: `.text = 82.772` B, `.data = 68` B, `.bss = 1.840` B (`dec = 84.680` B).
  - RAM estática total medida no ELF (`_bend - 0xe0ff0000`): **`1.908` bytes** (`2.91%` dos `65.536` bytes), deixando **`63.628` bytes livres** para heap/pilha até `__stack = 0xe1000000`.
  - VRAM total VDP (`vdp_full_vram.total_vram_bytes` em `md05_battle_report.json`): **`17.792 / 65.536` bytes (`27.15%`)** incluindo `BG_A`/`BG_B` (`8.192` B), `WINDOW` (`4.096` B), fonte SGDK (`3.072` B), tiles (`128` B), sprites (`640` B), SAT (`640` B) e HScroll (`1.024` B).
  - Pior caso por frame da FSM de batalha: `O(1)` (`<= 8` slots em `BATTLE_ATB_TICK` ou 1 resolução aritmética em `BATTLE_EXECUTE_ACTION`, `< 100 µs` a `7.67 MHz`, estável a `60 FPS`).

## 5. Portões de Qualidade e Isolamento

- `integrations/md-ir`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (`9/9` PASS).
- `integrations/md-gfx`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (`5/5` PASS).
- `integrations/md-map`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (`12/12` PASS).
- `integrations/md-event`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (`13/13` PASS).
- `integrations/md-battle`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (`6/6` PASS, incluindo `md06_00_battle_matrix.rs`: limites numéricos, cancelamento de menu/alvo, vitória, derrota e paridade de fórmula RM2K3).
- Isolamento (`git diff --name-only $(git merge-base main HEAD)..HEAD`): zero alterações em `crates/`, `plugins/`, `scripts/` ou `main`.
