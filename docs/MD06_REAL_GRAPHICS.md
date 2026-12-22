# MD06 — Integração Real de Gráficos RM2K3 no Mega Drive

## 1. Escopo e Isolamento
- **Worktree / Branch:** `/home/joaofagner/workfolder/sgd-maker-md06` (`feat/md06-real-graphics-integration`)
- **Isolamento:** Zero alterações em `crates/`, `plugins/`, `scripts/` e `main` (validado via `git diff --name-only $(git merge-base main HEAD)..HEAD | grep -E '^(crates/|plugins/|scripts/)'` sem correspondências).
- **RTP:** Zero arquivos proprietários de RTP versionados no Git (`git status` limpo de assets RTP).

## 2. Arquitetura `integrations/md-assets` (MD06.01–MD06.09)
- **`ResourceResolver` (`src/resolver.rs`):** Contrato independente de hardware (reaproveitável pela futura `R11`) que resolve `ChipSet`, `CharSet`, `BattleCharSet`, `Monster`, `Backdrop`, `Battle` e `System` com precedência `projeto > RTP`, busca case-insensitive de `.png`/`.bmp`, decodificação RGBA (`png` / `bmp` 24-bit e 8-bit) e diagnósticos explícitos (`AssetMissing`, `UnsupportedFormat`, `InvalidDimensions`, etc.).
- **Extração de Folhas RM2K3 (`src/sheets.rs`):**
  - `ChipSet` (`480x256`): suporte a tiles estáticos (`16x16`), animação e `PASS_ABOVE`.
  - `CharSet` (`288x256`): extração de bloco `3x4` direcional (`Up`, `Right`, `Down`, `Left`, 3 frames de caminhada `24x32`).
  - `BattleCharSet` (`144x384`): poses (`Idle`, `Attack`, `Cast`, etc.).
  - `Monster` / `Backdrop` / `SystemSet`: adaptação de cores e transparência para o VDP.
- **Otimizador Mega Drive (`src/optimizer.rs`):**
  - Conversão BGR9 (`3` bits por canal) e quantização em 4 paletas (`4x16` = 64 cores por cena).
  - Deduplicação de tiles `8x8` e orçamento por cena (`Explore` vs `Battle`) verificando VRAM total (`<= 65536 B`), transferência DMA por VBlank (`<= 7680 B/frame`), sprites ativos (`<= 80`) e cobertura por scanline (`<= 20` sprites e `<= 320 px`).

## 3. Aventura Real (`experiments/md06-real-adventure`)
- **Cena `SCENE_EXPLORE`:** `ChipSet` real em `BG_A`/`BG_B`, `CharSet` animado 3x4 para herói e NPC Elder (12 frames/passo), diálogos com escolha (`Enter Battle` -> Switch 1 -> transição para `SCENE_BATTLE` ou botão `Start`).
- **Cena `SCENE_BATTLE`:** `Backdrop` deduplicado em `BG_B` (`PAL2`), `BattleCharSet` com troca de pose (`Idle`, `Attack`, `Cast`), `Goblin` `32x32` em `PAL1`, HUD em `WINDOW` (`PAL3`), FSM ATB a 60 FPS com `ATTACK`, `SKILL:PoisonStrike` (aplica estado `Poison`) e `DEFEND`, além de retorno limpo para `SCENE_EXPLORE` na vitória.

## 4. Evidências de Build, Orçamento e Testes
- **Crates Rust (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`):**
  - `integrations/md-ir`: 9 testes PASS (5 unit + 2 `md04_events_ir` + 2 `md05_database_ir`)
  - `integrations/md-gfx`: 5 testes PASS
  - `integrations/md-map`: 12 testes PASS (2 unit + 10 `md04_hardening`)
  - `integrations/md-event`: 13 testes PASS (3 `md04_event_compiler` + 10 `md05_00_coverage`)
  - `integrations/md-battle`: 6 testes PASS (3 `md05_battle_compiler` + 3 `md06_00_battle_matrix`)
  - `integrations/md-assets`: 3 testes PASS (`md06_assets_tests`)
- **Build Reproduzível (`experiments/md06-real-adventure`, modo manual sem `-DQA_AUTODEMO`):**
  - `MD06_BUILD1 = MD06_BUILD2 = 00b2a049cb85ceaed0cdd0c02a2ae12079e93f0a43de7392be3fcace4e2c2f93` (`131,072` bytes)
  - `m68k-elf-size out/rom.out`: `text=102048`, `data=80`, `bss=2258`, `dec=104386`
  - Símbolos ELF: `_bend=0xe0ff0922`, `__stack=0xe1000000` -> RAM estática `2,338 B` (`3.57%` de `65,536 B`), `63,198 B` livres para heap/stack.
- **Orçamento VDP (`build/md06_budget_report.json`):**
  - `explore`: `total_vram_bytes=20448` (`vram_fits=true`), `max_sprites_on_scanline=2`, `max_sprite_px_on_scanline=32` (`scanline_fits=true`), `per_frame_dma_bytes=256` (`dma_fits=true`), `event_rom_bytes=161`.
  - `battle`: `total_vram_bytes=19872` (`vram_fits=true`), `max_sprites_on_scanline=2`, `max_sprite_px_on_scanline=64` (`scanline_fits=true`), `per_frame_dma_bytes=1280` (`dma_fits=true`), `battle_rom_bytes=200`.

## 5. Comparação Visual RM2K3 x BlastEm
- **Exploração (`md06_explore.png`, SHA-256 `35f25d9841ec411a9346a02f0963a70643014a341922959dc58e933c1f42d9dd`):** Renderização em BlastEm exibe `ChipSet` (grama, caminho, ponte e água), herói e NPC Elder com `CharSet` direcional e HUD sem popups SDL (`gl off`).
- **Batalha (`sgd-maker-md06-screenshot.png`, SHA-256 `de1c79d04d8ccd27dac30a00e6ac96bda8a389283a138a1f4ab9458b55671b71`):** Renderização em BlastEm exibe `Backdrop` em `BG_B`, `BattleCharSet` do herói (`Alex`), sprite `Goblin` `32x32`, barras ATB completas `[=========]` e prompt `[A: CONFIRM TARGET] [B: CANCEL]`.
- **Paridade Funcional:** O fluxo RM2K3 de exploração -> diálogo -> transição de cena -> batalha ATB (ataque, skill `PoisonStrike` com estado `Poison`, vitória e retorno à exploração) executa de forma determinística no Mega Drive dentro do orçamento de 60 FPS.
