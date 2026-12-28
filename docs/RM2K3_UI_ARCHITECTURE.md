# Arquitetura de Interface Reutilizável — Mega Drive (P2.15 → P2.18)

Este documento define a arquitetura alvo para evoluir os menus do Mega Drive de uma janela parcial sobre a exploração para **cenas de menu em tela cheia 100% orientadas pelos dados do RM2K3**, preservando os limites físicos de VRAM (64 KiB), CRAM (4×16 cores) e DMA (`7.680 B/frame`).

---

## 1. Gerenciamento de Memória por Cena (Menu em Tela Cheia)

Ao abrir um menu opaco de tela cheia (`MENU_MAIN`, `MENU_ITEM`, `MENU_SKILL`, `MENU_EQUIP`, `MENU_STATUS`, `SHOP`, `SAVE`), o runtime desliga o display (`VDP_setEnable(FALSE)`), substitui os tiles/paletas exclusivos do mapa pelos recursos da cena de menu via `resource_mgr`, e restaura a exploração ao fechar.

### Orçamento estimado para Menu Principal com 4 Retratos (`48×48` 4bpp)

| Recurso | Tiles (8×8) | Bytes VRAM | Banco CRAM |
| --- | ---: | ---: | --- |
| 4 retratos `FaceSet` (`48×48` = 36 tiles cada) | 144 | 4.608 B | `PAL1` / `PAL2` (agrupados via `PAL.02`) |
| Fonte 96 caracteres (`8×8`) | 96 | 3.072 B | `PAL0` / `PAL3` |
| Molduras `System` 9-slice + barras + fundo | 32 | 1.024 B | `PAL0` |
| Cursores `System2` + indicadores | 24 | 768 B | `PAL3` |
| Tabelas VDP (`BG_A`, `BG_B`, `WINDOW`, SAT, HScroll) | 512 | 16.384 B | — |
| **Total estimado** | **808 / 2.048** | **25.856 / 65.536 B (39,5%)** | **4 / 4 bancos** |

- **Folga de VRAM:** `39.680 B` livres (`60,5%`) — viável com ampla margem dentro do limite `TILE_USER_MAX_INDEX + 1`!
- **Transferência DMA:** `9.472 B` de tiles totais → carregados em **2 frames staggered** (`<= 7.040 B/frame`, respeitando a margem de `640 B/frame` durante display apagado).

### Layout alvo `320×224` (40×28 tiles) para Menu Principal (`MENU.01`)
- **Comandos (esquerda superior):** `11×23` tiles (`88×184 px`) — derivados de `system.menu_commands`.
- **Dinheiro (esquerda inferior):** `11×5` tiles (`88×40 px`).
- **Painel do grupo (direita):** `29×28` tiles (`232×224 px`), dividido em 4 faixas de `29×7` tiles (`232×56 px`), cada uma com retrato `6×6` tiles (`48×48 px`) + 5 linhas de texto (`Nome/Título`, `LV/Estado`, `HP`, `MP`, `EXP`).

---

## 2. Componentes Reutilizáveis do Runtime (sem criar módulos vazios antecipadamente)

A extração seguirá o plano incremental **P2.16 → P2.24**, criando cada módulo apenas quando tiver código real e testes host:
- **Camada de UI (`ui_renderer.c` → futura divisão em `ui_window`, `ui_list`, `ui_portrait`, `ui_gauge`, `ui_navigation`):** caixas 9-slice, cursores `System2`, listas paginadas com scroll, barras HP/MP/ATB e retratos `48×48`.
- **Camada de Party/Database (extração gradual de `md-audio::inventory` → `md-party` e `md-ui`):** eliminar `default_md07_items()`, compilando itens, descrições, restrições de classe/ator, skills e `menu_commands` diretamente da IR v1.5.
- **Estado individual × compartilhado (`PartyRuntime` em P2.17):** migrar de 1 ator (`party.hp` + `md05_actors[0]`) para `ActorRuntime actors[4]` + `PartyShared shared` (ouro, inventário, ordem de formação, posição `Front/Back`, `ATB Active/Wait`), preservando versionamento explícito de SRAM.

---

## 3. Pontos de Acoplamento Auditados no Commit `1bb204a` (Alvos de P2.16–P2.17)

1. `integrations/md-audio/src/inventory.rs`: ainda usa `default_md07_items()` em vez de importar os 84 itens reais da IR v1.5.
2. `experiments/md08-real-rtp-graphics/src/ui_renderer.c`: comandos do menu principal ainda listados em `static const char *opts[8]` em vez de ler `system.menu_commands` + `terms`.
3. `experiments/md08-real-rtp-graphics/src/ui_renderer.c` / `explore_scene.c`: referências diretas a `md05_actors[0]` em `MENU_SKILL` e `MENU_STATUS`.
4. `experiments/md08-real-rtp-graphics/src/battle_scene.c`: comandos `ATK / SKILL / ITEM / DEFEND` ainda fixos em C.
5. **Corrigido nesta rodada (`P2.15`):** `save_sram.h` (`MD07_SAVE_VERSION = 2`) e `persistence_mgr.c` agora persistem todos os **5 slots de equipamento** (`Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`) com teste de round-trip em `runtime_modules_test.c`.
