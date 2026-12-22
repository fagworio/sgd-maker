# MD02 — Compilador de Recursos Gráficos Mega Drive (Trilha B)

## 1. Contexto e Isolamento

- **Branch integradora:** `feat/md02-gfx-compiler` (a partir da baseline `main` `47126c7`), reunindo `MD00` (`bee82e9`) e `MD01` (`30f1e43`) sem perda de histórico.
- **Worktree:** `/home/joaofagner/workfolder/sgd-maker-md02` (`../sgd-maker-md02`).
- **Isolamento:** zero alterações em `crates/project-core/`, `crates/transaction-store/`, `crates/mcp-server/`, `plugins/sgd-maker-ai-studio/`, `scripts/qa_helper.py` ou `main`. Consumo de `project-core` estritamente somente leitura.

## 2. Toolchain SGDK Pinada por Digest Imutável (`MD02.02`)

- **Imagem SGDK 2.09:** `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`
- **Emulador:** `md00-blastem-emu` (`blastem` `0.6.3.4-1build1` sob `Xvfb :99`).

## 3. Pipeline do Compilador Gráfico (`integrations/md-gfx`)

1. **`inventory.rs` (`MD02.04`):** inventário e resolução read-only de recursos gráficos via `project-core::inspect_value` + `IrDocument`, além de decodificação RGBA8 de PNGs sintéticos sem alterar os originais.
2. **`palette.rs` (`MD02.05`):** conversão determinística RGB8 → Mega Drive BGR9 (`0x0BGR`, 4 paletas × 16 cores com índice `0` transparente), emitindo `gfx_palette_color_overflow` / `gfx_palette_slot_overflow` para excedentes.
3. **`tiles.rs` (`MD02.06`–`MD02.07`):** fatiamento de metatiles RM2K3 `16×16` em sub-tiles `8×8` 4 bpp (`32 bytes`/tile) e deduplicação exata + por flip (`H`, `V`, `HV`).
4. **`budget.rs` (`MD02.08`):** diagnóstico de orçamento de VRAM (`64 KiB` = `65.536 bytes`) e paletas (`4`) em pass separado.
5. **`codegen.rs` (`MD02.09`):** emissão determinística de header C SGDK (`build/md02_gfx_assets.h`) e relatório JSON (`build/md02_gfx_report.json`) em diretório de build separado.

## 4. Reprodução e Evidências (`MD02.10`)

```bash
# Testes Rust isolados
cargo test --manifest-path integrations/md-ir/Cargo.toml --quiet
cargo test --manifest-path integrations/md-gfx/Cargo.toml --quiet

# Build limpo reproduzível + captura no BlastEm
make -C experiments/md02-gfx-demo clean
make -C experiments/md02-gfx-demo emu-screenshot
```

- **Conversão do tileset sintético (`64×32`, `assets/synthetic_tileset.png`):**
  - `32` sub-tiles `8×8` deduplicados para **`3` tiles únicos** (`reused_exact: 5`, `reused_h_flip: 8`, `reused_v_flip: 8`, `reused_hv_flip: 8`).
  - **VRAM:** `96 bytes` usados (`928 bytes` economizados, `within_budget: true`, `1` paleta BGR9).
- **ROM demonstrativa (`experiments/md02-gfx-demo/out/rom.bin`, 131072 bytes):**
  - Build 1 SHA-256: `82c41bc390aff0f2ccdec730703ed4db6ee727c70505e683a573b4473c6984b6`
  - Build 2 (`make clean && make`) SHA-256: `82c41bc390aff0f2ccdec730703ed4db6ee727c70505e683a573b4473c6984b6` (**idêntico**).
- **Captura no BlastEm (`experiments/md02-gfx-demo/out/screenshot.png`):**
  - SHA-256: `315ebad40fa523cc6551b8f911504897f3856ea3c9f4d612c3f56bd214d62854`
  - Exibe os 8 metatiles `16×16` convertidos e o texto `"SGD MAKER - MD02 GFX OK"` / `"8X8 4BPP + BGR9 + FLIP DEDUP"`.
