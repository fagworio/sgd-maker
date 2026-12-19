# MD07 — Áudio FM/PSG (XGM2), Inventário, Menus e Saves SRAM

## 1. Escopo e Isolamento
- **Worktree / Branch:** `/home/joaofagner/workfolder/sgd-maker-md07` (`feat/md07-audio-menus-sram`, baseline `21e88c5`)
- **Isolamento:** Zero alterações em `crates/`, `plugins/`, `scripts/` ou `main` (`ISOLATION_OK`); zero RTP proprietário versionado no Git.

## 2. Arquitetura `integrations/md-audio`
- **Compilador Musical FM/PSG (`src/vgm.rs`):**
  - Geração determinística de `.vgm` (VGM 1.50, YM2612 `7.670454 MHz` + SN76489 `3.579545 MHz`, rate `60 Hz`) com patches FM de 4 operadores (`rpg_lead`, `fm_bass`, `rpg_pad`), loop exato via `0x1C` e suporte a `bgm_explore` (`1,242 B` VGM -> `768 B` XGC), `bgm_battle` (`1,132 B` VGM -> `768 B` XGC) e `bgm_victory` (`756 B` VGM -> `768 B` XGC, sem loop).
  - Inclui parser minimalista SMF (`parse_smf_note_preview`) com diagnósticos explícitos (`INVALID_SMF_HEADER`, `SMF_NO_NOTES`).
- **Efeitos Sonoros PCM (`src/sfx.rs`):**
  - Geração determinística de `.wav` mono 16-bit 22,050 Hz compilados pelo `rescomp` (`WAV ... XGM2 13300`) em 9 canais de evento (`sfx_cursor`, `sfx_confirm`, `sfx_cancel`, `sfx_attack`, `sfx_skill`, `sfx_heal`, `sfx_save`, `sfx_load`, `sfx_error`), totalizando `24,064 B` (`24 KiB`) empacotados em `res/resources.res`.
- **Inventário & Layout SRAM (`src/inventory.rs`):**
  - Reutiliza `IrItemKind` de `md-ir` (`Potion`, `Ether`, `Antidote`, `BronzeSword`, `SteelBlade`, `OakShield`), valida limites ASCII e gera `build/md07_inventory.h` + `build/md07_budget_report.json`.

## 3. Runtime RPG Completo (`experiments/md07-rpg-full-loop`)
- **Áudio em Tempo Real:** `XGM2_loadDriver(TRUE)` no Z80 executando música FM+PSG em paralelo com até 3 canais PCM SFX (`SOUND_PCM_CH1..CH3`), trocando de faixa entre `SCENE_EXPLORE` (`bgm_explore`), `SCENE_BATTLE` (`bgm_battle`) e vitória (`bgm_victory`).
- **Menus RM2K3 (`Botão B`):** janela opaca azul sobre `BG_B`/`WINDOW` com `ITEM` (consumíveis no campo e em batalha), `EQUIP` (`BronzeSword +4`, `SteelBlade +10`, `OakShield +5`), `SKILL` (`Heal` em campo / `PoisonStrike` em batalha), `SAVE` e `LOAD` (2 slots).
- **Persistência SRAM (`src/save_sram.{h,c}`):** usa `<sram.h>` em `0x200001` (`odd_byte_stride = 2`, `96 B/slot`, `192 B` totais de `64 KiB`), cabeçalho `magic = "SGD7"`, `version = 1`, `save_seq`, estado completo do herói/posição/equipamento/inventário/`switches`/`vars` e checksum `CRC-16 CCITT`.

## 4. Evidências de Build, Testes e Persistência
- **Crates Rust (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`):**
  - `md-ir`: 9 | `md-gfx`: 5 | `md-map`: 12 | `md-event`: 13 | `md-battle`: 6 | `md-assets`: 3 | `md-audio`: 4 (**52/52 testes PASS**).
- **ROM Reproduzível (`experiments/md07-rpg-full-loop`, modo manual sem `-DQA_AUTODEMO`):**
  - `MD07_BUILD1 = MD07_BUILD2 = a7d15bdff168ccec48f50b7f7da28851a8054c6cb35a1270f82272f79b3808a3` -> evoluído com backdrop `BG_B` opaco em `MD07_BUILD1 = MD07_BUILD2 = a72d964fa127701cfb441595e44ea3150f423a2538893e8ec10745abb1602e9a` (`262,144` bytes / `256 KiB`).
  - `m68k-elf-size out/rom.out`: `text=135168`, `data=88`, `bss=2354`, `dec=137610`; `_bend=0xe0ff098a`, `__stack=0xe1000000` (RAM estática `2,442 B` / `3.73%` de `64 KiB`, `63,094 B` livres).
- **BlastEm Gameplay & Cold-Boot SRAM Persistence:**
  - `sgd-maker-md07-gameplay.mp4` (`1,767,517` bytes, SHA-256 `babfd1278e4723b6f329992b6f7a1deacc07e1293e042cd908d41b85c70d69ab`).
  - `sgd-maker-md07-screenshot.png` (`135,808` bytes, SHA-256 `d36fa512726b0d9d5b340969d5e70084e6c7342eb4df13a4fbf82a7c0e0d8c4f`).
  - **Persistência física `save.sram` (`32,768` bytes):** Sessão A salvou Slots 1 e 2 e gravou `save.sram` (`SGD7` nos offsets `0` e `96`); Sessão B (cold boot do BlastEm sem estado prévio) leu `Slot 1: LV1 HP:120 #1`, `Slot 2: LV1 HP:120 #2` e executou `LOADED SLOT 1 (LV1 50G)` restaurando `ATK:42` (`SteelBlade`).
