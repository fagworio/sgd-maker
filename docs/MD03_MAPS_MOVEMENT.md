# MD03 — Mapas, Autotiles, Colisão, Câmera e Movimentação Mega Drive

- **Trilha:** Trilha B (P2 paralela e isolada)
- **Branch / Worktree:** `feat/md03-maps-movement` em `../sgd-maker-md03` (baseline `feat/md02-gfx-compiler` @ `b6473f6`)
- **Toolchain:** SGDK 2.09 (`ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`), `m68k-elf-gcc 13.2.0`, BlastEm 0.6.3.4-1build1 (`md00-blastem-emu`)
- **Isolamento:** `crates/project-core/` consumido estritamente em modo somente leitura via `integrations/md-ir` e `integrations/md-map`; zero alterações em `crates/`, `plugins/`, `scripts/` ou `main`; zero recursos proprietários (RTP) versionados.

---

## 1. Auditoria LCF de ChipSet e `Map*.lmu` (MD03.02)

- **`lower_layer` (`Map*.lmu` tag `0x47`, `u16` LE):**
  - `0..=2999`: blocos de água/oceano (índices de passabilidade `0..=2`).
  - `3000..=3149`: tiles animados de 50 variantes (índices `3..=5`).
  - `4000..=4599`: 12 blocos de autotiles de 50 variantes (índices `6..=17`, `autotile_id = (raw - 4000) % 50`).
  - `5000..=5143`: 144 tiles estáticos da camada inferior (índices `18..=161`).
- **`upper_layer` (`Map*.lmu` tag `0x48`, `u16` LE):**
  - `10000..=10143`: 144 tiles estáticos da camada superior (índices `0..=143`); `10000` (`index = 0`) corresponde ao tile transparente vazio.
- **Bits de passabilidade (`passable_data_lower` [162] / `passable_data_upper` [144]):**
  - `0x01` (`PASS_DOWN`), `0x02` (`PASS_LEFT`), `0x04` (`PASS_RIGHT`), `0x08` (`PASS_UP`), `0x10` (`PASS_ABOVE` — prioridade acima do jogador / delegação para `lower_layer`), `0x20` (`PASS_WALL` — abertura em autotiles de parede `20..=23`, `33..=37`, `42,43,45,46`).

---

## 2. Arquitetura `integrations/md-map` (MD03.03 – MD03.05)

- [audit.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/audit.rs): leitura pura de `ChipSet` (`0x1b` em `RPG_RT.ldb`) e `Map*.lmu`, validada contra `fixtures/ci/minimal-lcf` via `load_ir_from_project` (`sgd-maker-md-ir`).
- [autotile.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/autotile.rs): resolução explícita das 50 variantes de autotiles em 4 sub-quadrantes `8x8` (`resolve_autotile_quadrants`).
- [collision.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/collision.rs): matriz de colisão gerada exclusivamente a partir das máscaras do `ChipSet` (`build_collision_matrix`), aplicando a precedência exata entre `upper_layer`, `PASS_ABOVE` e `lower_layer` (incluindo `PASS_WALL`).
- [compiler.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/compiler.rs): compilação de metatiles `16x16` para grid físico `8x8` 4bpp reutilizando `sgd-maker-md-gfx` (`slice_16x16_to_8x8`, `deduplicate_tiles_with_flips`), gerando `BG_B` (`lower_layer`) e `BG_A` (`upper_layer` com índice `0` transparente e `high_priority = true` quando `PASS_ABOVE` está ativo).
- [budget.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/budget.rs) e [codegen.rs](file:///home/joaofagner/workfolder/sgd-maker-md03/integrations/md-map/src/codegen.rs): avaliação de orçamento VRAM/RAM/VBlank DMA e geração do header C `build/md03_maps_assets.h`.

---

## 3. Runtime SGDK e Orçamento Medido (MD03.06 – MD03.09)

- **Runtime (`experiments/md03-maps-demo/src/main.c`):**
  - Separação explícita de `logical_x / logical_y` (grid `16x16`), `pixel_x / pixel_y` (posição no mapa), `cam_x / cam_y` (viewport `320x224` clamped), scroll de `BG_B`/`BG_A` via `VDP_setHorizontalScroll` / `VDP_setVerticalScroll`, sprite 16x16 em ordem `column-major` (`TL, BL, TR, BR`) com `priority = 0` (renderizando abaixo de tiles `BG_A` com `PASS_ABOVE` e acima de `BG_B`/ponte) e transição limpa entre `Mapa 1` (`24x16`) e `Mapa 2` (`20x15`).
- **Orçamento real (`build/md03_maps_report.json`):**
  - Tiles `8x8` brutos vs deduplicados: `2777 -> 25` tiles únicos (`800` bytes em VRAM).
  - Planos `BG_A` + `BG_B` (`64x32`): `8192` bytes em VRAM.
  - Sprite do herói (`4` tiles `8x8`): `128` bytes em VRAM.
  - **Total VRAM:** `9120 / 65536` bytes (`13.9%`, `vram_fits: true`).
  - **Total RAM:** `640 / 65536` bytes (`0.98%` — `384` bytes de matriz de colisão + `256` bytes de estado, `ram_fits: true`).
  - **Orçamento DMA VBlank por passo:** `256 / 7680` bytes (`vblank_dma_fits: true`).

---

## 4. Reprodutibilidade e Homologação BlastEm (MD03.10)

- **Build reproduzível bit-a-bit (2 compilações limpas):**
  - `1ª make clean && make build`: `out/rom.bin` (`131072` bytes) SHA-256 `3b2248cdf6271076ed438d1d192fdcdedb6f4377031054953bc2a11316394c94`
  - `2ª make clean && make build`: `out/rom.bin` (`131072` bytes) SHA-256 `3b2248cdf6271076ed438d1d192fdcdedb6f4377031054953bc2a11316394c94`
- **Evidências visuais no BlastEm (`md00-blastem-emu`):**
  - `01_map1_initial.png` (`f17a86204fed593fd103bd854b977ce5bf15b34d61959db34004ef8cc44c9496`): Mapa 1 inicial (`M1 X:03 Y:05 C:000,000 OK`).
  - `02_collision_blocked.png` (`2d69980ba053bceca9bade90fc1cbd8bc3e9333fb39168173cea760ffe64da21`): bloqueio real contra água `(4, 5)` (`M1 X:03 Y:05 C:000,000 BLK`).
  - `03_scroll_and_canopy.png` (`71978086989fc2f04f0b076d265c7a7af03855c0cf1b4e7ea9e76fc2f7d8a64e`): scrolling horizontal da câmera (`M1 X:17 Y:05 C:064,000 OK`).
  - `04_map2_transition.png` (`6c7230e846664e3023780ea1e44dc695d9f96432b381c751e7fadde9378a641e`): transição limpa via portal para Mapa 2 (`M2 X:04 Y:07 C:000,008 OK`).
