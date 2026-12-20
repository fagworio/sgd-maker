# MD08.00-A.01 — Auditoria de Causa Raiz (RCA) dos Gráficos Placeholder

## 1. Resumo Executivo

A auditoria sobre os commits `21e88c5` (`feat/md06-assets-pipeline`) e `b604809` (`feat/md07-audio-menus-sram`) comprovou por que a ROM gerada até a MD07 exibia gráficos geométricos sintéticos, silhuetas hardcoded e interface em ASCII puro em vez dos assets reais do RPG Maker 2003 / RTP.

## 2. Causas Raiz Comprovadas

### 2.1. `Makefile` omite diretórios de projeto/RTP e flag de obrigatoriedade
Em `experiments/md07-rpg-full-loop/Makefile:11-12`:
```makefile
cargo run --quiet --manifest-path ../../integrations/md-assets/Cargo.toml --bin md06_compile -- \
	build/md06_assets.h build/md06_budget_report.json
```
O comando não passa `--project-dir`, `--rtp-dir` nem `--require-real-assets`.

### 2.2. `md06_compile.rs` cai em geradores sintéticos por padrão
Em `integrations/md-assets/src/bin/md06_compile.rs`:
- `build_synth_chipset_img()` cria `synthetic/ChipSet/RealField.png` (quadrados/linhas geométricas).
- `build_synth_charset_img()` cria `synthetic/CharSet/Char.png` (bonecos geométricos).
- `build_synth_battlecharset_img()` cria `synthetic/BattleCharSet/AlexBattle.png`.
- `build_synth_backdrop_img()` cria `synthetic/Backdrop/Plains.png` (degradê diagonal).
- O inimigo `gob` (32×32) é construído por um array hardcoded de strings ASCII em `md06_compile.rs:780-799`.
- Sem `--project-dir` e `--rtp-dir`, `ResourceResolver` nunca é chamado, e o compilador produz um `md06_assets.h` 100% sintético sem emitir erro ou aviso bloqueante.

### 2.3. `ResourceResolver` incompleto para formatos e categorias RM2K3
Em `integrations/md-assets/src/resolver.rs`:
- `AssetCategory` cobria apenas 7 categorias (`ChipSet`, `CharSet`, `BattleCharSet`, `Monster`, `Backdrop`, `Battle`, `System`), omitindo `System2`, `Battle2`, `FaceSet`, `Weapon`, `Panorama`.
- `resolve()` e `load_indexed_image()` aceitavam apenas `.png` e `.bmp`, rejeitando `.xyz` (formato nativo comprimido `XYZ1` + zlib do RM2K3/RTP).

### 2.4. Recorte e conversão VDP inadequados em `sheets.rs`
Em `integrations/md-assets/src/sheets.rs`:
- `extract_charset_frames_16x16` reduzia células `24×32` do RM2K3 para `16×16` descartando colunas laterais e linhas ímpares, em vez de converter em sprites `24×32` (`3×4` tiles `8×8` em ordem column-major do Mega Drive).
- `extract_battlecharset_pose_32x32` fazia recorte fixo `32×32` no centro de células `48×48`, podendo cortar extremidades (armas, chapéus, capas).

### 2.5. `main.c` usa paletas antigas, `solid_blue_tile` e HUD ASCII
Em `experiments/md07-rpg-full-loop/src/main.c`:
- `enter_explore_scene()` carrega `md03_map_palette` (`PAL0`) e `md03_sprite_palette` (`PAL1`) legadas.
- `menu_bg_tile` usa `solid_blue_tile` (`0x11111111`), e todas as janelas de diálogo, menu e batalha são desenhadas com `VDP_drawTextBG(WINDOW, "+---...+", ...)` em ASCII, sem 9-slice do `System`, sem cursor gráfico e sem barras gráficas de HP/MP/ATB.
- Textos no topo (`Y=0`) e margens (`X=2..37`) ficam fora ou no limite da área segura NTSC (`1 <= X <= 38`, `1 <= Y <= 26`).

## 3. Plano de Correção (`MD08.00-A.02` a `A.06`)

1. Implementar decoder `.xyz` (`XYZ1` + zlib) e suporte às 12 categorias RM2K3 em `integrations/md-assets`, com precedência `projeto > RTP` e modo estrito `--require-real-assets` sem fallback para placeholders.
2. Gerar inventário auditável com SHA-256, dimensões, formato e origem a partir da `SGD Maker QA Fixture` e do RM2K3/RTP local.
3. Converter `ChipSet`, `CharSet` (`24×32`), `BattleCharSet` (`48×48`), `Monster`, `Backdrop` e `System`/`System2` para VRAM/paletas BGR9 do Mega Drive com troca limpa de cena.
4. Gerar prancha comparativa em 5 estágios vinculada ao SHA-256 original + testes negativos anti-placeholder.
5. Implementar janelas 9-slice, barras HP/MP/ATB, cursor gráfico, margem segura NTSC e poses ATB na ROM manual (`QA_AUTODEMO=0`).
