# Arquitetura Modular do Runtime Mega Drive (P2)

- **Baseline de entrada:** `db91f708a40720856471ed2f2f4dbb546bd71311` (P2 Compilador)
- **ABI Compilador ↔ Runtime:** obtida de `MD08_RUNTIME_ABI_VERSION` em `src/runtime_state.h` durante a ligação do manifesto.
- **Manifesto unificado de build:** `sgd.md_unified_build_manifest.v1` (`scripts/link_build_manifest.py`)
- **Fonte de verdade semântica e visual:** RPG Maker 2003 (`RPG_RT.exe`)

---

## 1. Inventário: Antes vs. Depois

| Métrica / Arquivo | Antes (`db91f70`) | Depois (P2 Runtime) | Responsabilidade |
| --- | ---: | ---: | --- |
| `src/main.c` | 1.492 LOC | **49 LOC** (`-96,7%`) | Inicialização de hardware VDP e loop principal de cena |
| `src/runtime_state.h/.c` | *(em `main.c`)* | 150 + 131 LOC | Estado central `RuntimeState` (alocação estática, zero heap) e regras puras de party |
| `src/resource_mgr.h/.c` | *(em `main.c`)* | 66 + 189 LOC | Planejamento determinístico VRAM/CRAM/DMA, transferências staggered e telemetria |
| `src/audio_mgr.h/.c` | *(em `main.c`)* | 22 + 73 LOC | Controle de estado BGM (`SCENE_EXPLORE`/`SCENE_BATTLE`/`VICTORY`) e SFX XGM2/PCM |
| `src/persistence_mgr.h/.c` | *(em `main.c`)* | 17 + 84 LOC | Empacotamento/desempacotamento `RuntimeState ↔ Md07SaveData` v1 (`"SGD7"`) |
| `src/ui_renderer.h/.c` | *(em `main.c`)* | 33 + 231 LOC | Molduras 9-slice, barras HP/MP/ATB, cursor System2A, diálogo, menu e HUD opcional |
| `src/explore_scene.h/.c` | *(em `main.c`)* | 28 + 382 LOC | Câmera, movimentação, colisão, sprites de eventos/herói, tint, menu e animações |
| `src/battle_scene.h/.c` | *(em `main.c`)* | 16 + 333 LOC | Orquestração VDP de batalha ATB, poses de herói, layout de monstros e UI sem flicker |
| `src/event_vm.h/.c` | 99 + 477 LOC | **Preservado** | VM cooperativa não-bloqueante RM2K3 (256 switches, 128 vars, opcodes estritos) |
| `src/event_sprite.h/.c` | 34 + 52 LOC | **Preservado** | Resolução de sprites de eventos (CharSet 24×32 e ChipSet tile-events 16×16) |
| `src/battle_fsm.h/.c` | 109 + 554 LOC | **Preservado** | FSM de batalha ATB (4 heróis, inimigos, skills, itens, status, RNG) |
| `src/battle_layout.h/.c` | 63 + 223 LOC | **Preservado** | Layout determinístico de heróis/monstros e cálculo de lunge de ataque |
| `src/save_sram.h/.c` | 57 + 83 LOC | **Preservado** | Driver SRAM m68k odd-byte (`0x200001`, stride 2, CRC16, 2 slots × 96 B) |

---

## 2. Grafo de Dependências

```mermaid
flowchart TD
    MAIN["main.c (49 LOC)"] --> STATE["runtime_state.h/.c"]
    MAIN --> AUDIO["audio_mgr.h/.c"]
    MAIN --> RES["resource_mgr.h/.c"]
    MAIN --> EXP["explore_scene.h/.c"]
    MAIN --> BAT["battle_scene.h/.c"]

    EXP --> STATE
    EXP --> AUDIO
    EXP --> RES
    EXP --> UI["ui_renderer.h/.c"]
    EXP --> PERS["persistence_mgr.h/.c"]
    EXP --> EVM["event_vm.h/.c"]
    EXP --> ESPR["event_sprite.h/.c"]

    BAT --> STATE
    BAT --> AUDIO
    BAT --> RES
    BAT --> UI
    BAT --> BFSM["battle_fsm.h/.c"]
    BAT --> BLAY["battle_layout.h/.c"]

    PERS --> STATE
    PERS --> AUDIO
    PERS --> SRAM["save_sram.h/.c"]

    UI --> STATE
    UI --> SRAM
    RES --> STATE
    AUDIO --> STATE
```

**Regras de fronteira:**
- Nenhuma variável global solta fora de `static RuntimeState g_runtime` em `main.c`.
- Zero alocação dinâmica (`malloc`/`free` ausentes); todo o estado reside em Mega Drive Work RAM estática.
- Lógica pura de domínio (câmera, prioridade de camada, passo de movimento, party/itens/equip/cura/recompensas, planejamento VRAM/telemetria, transições de áudio, pack/unpack SRAM, cálculo de barras, seleção de pose de batalha) compila no host via `-DMD08_RUNTIME_HOST_TEST` sem dependência de SGDK/VDP.

---

## 3. Gerenciamento de Recursos Físicos (Orçamento Compilador vs. Runtime)

### Categorias de recursos
- **Permanentes (ROM / Work RAM / SRAM):** tabelas compiladas `md06_assets.h` e `md07_inventory.h`, áudio XGM2/WAV (`res/resources.res`, 24.064 B), instância estática `RuntimeState`, SRAM (2 slots × 96 B = 192 B em `0x200001`, stride ímpar 2).
- **Específicos de cena (VRAM + CRAM, trocados com `VDP_setEnable(FALSE)`):**
  - *Exploração:* mapa (`TILE_USER_INDEX`), C-animation (12 tiles), herói (12 tiles), slots de sprites de eventos (`MD08_EVENT_SPRITE_VRAM_TILES`), tile-events (`MD04_EVENT_TILE_GRAPHIC_COUNT * 4`), UI (`MD08_UI_TILE_COUNT`), System2A (`MD08_SYSTEM2_TILE_COUNT`).
  - *Batalha:* fundo (`TILE_USER_INDEX`), poses de heróis (`MD05_MAX_PARTY * 36`), inimigos (`MD08_ENEMY_TILE_COUNT`), UI (`MD08_UI_TILE_COUNT`), System2A (`MD08_SYSTEM2_TILE_COUNT`).
- **Temporários por frame (DMA VBlank + SAT):** frame de herói (384 B), slot de sprite de evento (384 B), C-animation (até 384 B), pose de batalha (1.152 B), atualização SAT (`<= 80` sprites).

### Baseline física verificada (`Map0002` + Batalha `Grassland 2`)

> [!IMPORTANT]
> **Gates fail-closed e telemetria DMA (corrigidos na auditoria P2 Matriz):**
> - `resource_load_explore_vram()` e `resource_load_battle_vram()` verificam explicitamente `resource_gate_vram_layout()` contra `TILE_USER_MAX_INDEX + 1` (respeitando os 16 KiB de tabelas VDP `0xC000..0xFFFF` e os 96 tiles da fonte `FONT_LEN`, limite seguro de `1.440` tiles de usuário no host), abortando com `0` transferências e incrementando `vram_load_aborted_count` se o layout exceder o limite.
> - `ResourceTelemetry` separa explicitamente transferências durante display ativo/VBlank (`dma_bytes_this_frame` / `dma_bytes_peak_frame`: tiles de herói, sprites de eventos, C-anim, pose de batalha, tint CRAM `3×32 B` e SAT `spr_idx × 8 B`) de transferências de carregamento de cena com display desligado (`dma_bytes_load_scene` / `dma_bytes_load_peak_chunk`: mapa, fundo, inimigos, UI, System2A e paletas `4×32 B`).

| Recurso | Estimativa Compilador (`md06_budget_report.json`) | Limite Hardware | Margem | Validação Runtime (`resource_mgr.c`) |
| --- | ---: | ---: | ---: | --- |
| VRAM — armazenamento mapa | 19.008 B (29,0%) | 65.536 B | 46.528 B | `resource_plan_explore_vram` fail-closed (`<= TILE_USER_MAX_INDEX + 1`) |
| VRAM — exploração | 32.992 B (50,3%) | 65.536 B | 32.544 B | `resource_gate_vram_layout` + `vram_load_aborted_count` |
| VRAM — batalha | 54.944 B (83,8%) | 65.536 B | 10.592 B | `resource_plan_battle_vram` fail-closed (`<= TILE_USER_MAX_INDEX + 1`) |
| DMA — exploração / frame | 1.920 B/frame (25,0%) | 7.680 B/frame | 5.760 B/frame | `dma_bytes_peak_frame` (tiles + CRAM tint + SAT) |
| DMA — batalha / frame | 7.040 B/frame (91,7%) | 7.680 B/frame | **640 B/frame** | `resource_load_tiles_staggered` (cap 220 tiles = 7.040 B/frame) |
| CRAM | 4 bancos × 16 cores | 4 bancos | 0 | `PAL0..PAL3` (`PAL.02` `oklab_chromatic_ramps`, fallback `PAL.01`) |
| SRAM | 192 B (2 slots × 96 B) | 64 KiB cart | 65.344 B | `sizeof(Md07SaveData) <= 96` verificado em teste C |

---

## 4. Contrato Compilador ↔ Runtime (ABI v3)

- **Identidade unificada de build:** `scripts/link_build_manifest.py` gera `build/md08_build_manifest.json` (`sgd.md_unified_build_manifest.v1`) vinculando `md06_compile` (`build/md06_assets.h`, `build/md06_budget_report.json`) e `md07_compile` (`build/md07_inventory.h`, `build/md07_budget_report.json`, `res/*.vgm`, `res/*.wav`, `res/resources.res`) ao mesmo `project_id`, `project_revision` e à versão declarada em `src/runtime_state.h`. O linker falha se a declaração estiver ausente ou inválida.
- **Artefato MD09.02:** o alvo `make assets` também exporta a IR, gera `build/md09_animation_manifest.json` e atlas/refs/PAL.02 em sidecars gzip. O linker vincula seu schema v2, versão do compilador, budget e SHA-256 de cada sidecar ao mesmo projeto/revisão; divergência de identidade ou hash falha o build. Este pacote ainda não é consumido pelo renderer/runtime, portanto não altera o conteúdo da ROM até existir a integração de execução MD09.
- **Endianness:** m68k big-endian na ROM/SRAM; dados em `md06_assets.h` e `md07_inventory.h` são emitidos como arrays C tipados (`u8`/`u16`/`s16`/`u32`), compilados nativamente pelo `m68k-elf-gcc`.
- **Formato SRAM preservado:** magic `"SGD7"`, versão `1`, 2 slots × 96 bytes, stride ímpar 2, CRC-16/CCITT — **0 alterações na ABI SRAM**.
- **IR neutra preservada:** nenhuma informação de hardware Mega Drive foi adicionada em `integrations/md-ir`.

---

## 5. Pendências Registradas Fora do Escopo desta Etapa

Mantidas explicitamente fora de P2 Runtime (sem implementação antecipada):
1. Modularização residual de `run_compile()` em `integrations/md-assets/src/pipeline.rs`.
2. Decodificação de encoding legado Shift-JIS e demais codepages.
3. Execução completa de `CommonEvent` e `MoveRoute` no runtime.
4. Suporte de runtime para `Terrain` e `Vehicle`.
5. Renderização gráfica completa de `Pictures` e `Faces` no VDP.
6. Fontes bitmap RM2K3.
7. Comparações `RPG_RT` ainda ausentes na matriz de compatibilidade.
8. Validação multiplataforma em RetroArch/Genesis Plus GX, MiSTer e hardware físico (escopo P3).
