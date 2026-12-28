# Matriz de Compatibilidade RM2K3 × Mega Drive (`v1` — Consolidada P2)

Fonte estruturada: [RM2K3_COMPATIBILITY_MATRIX.json](RM2K3_COMPATIBILITY_MATRIX.json) (`sgd.rm2k3_compatibility_matrix.v1`, ROM homologada `b65fb0f1…`, baseline anterior `dc9c57e2…`).

> [!NOTE]
> Compilar zero comandos não suportados nos mapas da fixture QA (`Map0002`, `Map0003`) **não** equivale à compatibilidade integral com o RPG Maker 2003. Nenhum recurso foi promovido para `VERIFIED` sem evidência real de `RPG_RT.exe`, e nenhuma porcentagem global artificial é declarada.

## 1. Matriz de Recursos (19 grupos rastreados)

| Recurso RM2K3 | Categoria | Parser / IR | Compilador / Runtime MD | Evidência RPG_RT | Evidência Mega Drive | Paridade (Sem / Vis / Temp) | Classificação | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LDB, LMT e LMU | `project_data` | Parser canônico + `md-ir` v1.5 (`try_from_rm2k3`; 765 valores / 0 div. estruturais) | Compilador modular P2 + manifesto unificado `md06`+`md07` | QA fixture boots (`Map0002`) | ROM `b65fb0f1…` (2 builds limpas determinísticas) | `PARTIAL` / `N/A` / `N/A` | `legacy_encoding_and_runtime_subset` | `PARTIAL` |
| ChipSet e TileMap | `graphics` | Completo (lower/upper) | `md-map` + `PAL.02` `oklab_chromatic_ramps` | `rpgrt_01_explore_start.png` | `p2_matrix_explore_diff_board.png` (**MAE 42.73/255**, D11 lilás) | `VERIFIED_QA` / `ACCEPTED_LIMIT` / `N/A` | `accepted_physical_limitation` | `VERIFIED_QA_FIXTURE` |
| Autotiles (D0..D49) | `graphics` | IDs raw → `md-map::autotile` | 48 variantes, bancos `PAL0`/`PAL1` | `rpgrt_01_explore_start.png` (D1/D2/D5/D11) | `comparison.png` (0 trace diags) | `VERIFIED_QA` / `VERIFIED_QA` / `N/A` | `accepted_physical_limitation` | `VERIFIED_QA_FIXTURE` |
| Água e C-animation | `graphics` | Lower tile IDs | Overlay 4 frames C + 3 frames água | `rpgrt_01b_explore_anim.png` (**192 px @ 250 ms**) | `01b_explore_anim.png` (**327 px @ 250 ms**) | `VERIFIED_QA` / `PARTIAL` / `VERIFIED_QA` | `documented_adaptation` | `PARTIAL` |
| CharSet (24×32) | `graphics` | `IrActor` + `IrNpcGraphic` | 3×4 column-major (12 frames), `PAL2` | `rpgrt_01_explore_start.png` | `0` px opacos perdidos (7.276 px), stipple 50% | `VERIFIED_QA` / `ACCEPTED_LIMIT` / `VERIFIED_QA` | `accepted_physical_limitation` | `VERIFIED_QA_FIXTURE` |
| Tile-events (16×16) | `graphics` | `IrNpcGraphic` tile | 2×2 banco único OKLab (`PAL0`/`PAL1`) | `rpgrt_01_explore_start.png` | Livro vermelho `PAL0`, escada/copas `PAL1` | `VERIFIED_QA` / `VERIFIED_QA` / `N/A` | `accepted_physical_limitation` | `VERIFIED_QA_FIXTURE` |
| Prioridade de camadas | `graphics` | `Below`/`Same`/`AbovePlayer` | `vdp_priority` + Y-sort (`explore_scene.c`) | `rpgrt_02_explore_moved.png` (borda parede oclui pés) | `p2_matrix_movement_priority_board.png` (**gap detectado**) | `PARTIAL` / `PARTIAL` / `N/A` | `partial_runtime_gap` | `PARTIAL` |
| System / System2 | `ui` | Parser canônico + `IrSystemConfig` + `IrTerms` (50 campos) | 9-slice, barras, cursor `→` em `PAL3` | `NOT_RUN` (menu bloqueado em Map0002) | `04_menu_save_slot1.png`, `05_battle_active.png` | `PARTIAL` / `DOC_ADAPT` / `N/A` | `documented_adaptation` | `PARTIAL` |
| Diálogos e escolhas | `events` | `ShowMessage`/`ShowChoices` | `OP_SHOW_MSG`/`OP_SHOW_CHOICES` (5) | `NOT_RUN` | Testes Rust/C (ASCII-only fail-closed) | `PARTIAL` / `NOT_RUN` / `NOT_RUN` | `insufficient_evidence` | `PARTIAL` |
| Faces e Pictures | `events` | Subconjunto IR | `OP_SET_FACE` (texto), `OP_PICTURE_OP` (estado+wait) | `NOT_RUN` | Testes C/Rust (sem PNG VDP) | `PARTIAL` / `UNSUPPORTED` / `PARTIAL` | `unsupported_feature` | `PARTIAL` |
| CommonEvents / MoveEvent | `events` | Parser canônico + `IrCommonEvent`/`IrMoveRoute` | `OP_CALL_COMMON_EVENT`, `OP_MOVE_EVENT` (estado) | `NOT_RUN` | Parser/IR verificados (`CommonEvent id=20`); runtime parcial | `PARTIAL` / `NOT_RUN` / `NOT_RUN` | `unsupported_feature` | `PARTIAL` |
| Switches / Vars / Fluxo | `events` | Completo no subconjunto | 256 sw / 128 vars + Tint CRAM + InputNumber + MenuLock | `NOT_RUN` | Testes Rust/C (`event_vm_menu_test.c`) | `VERIFIED_UNIT` / `N/A` / `NOT_RUN` | `insufficient_evidence` | `VERIFIED_UNIT` |
| TransferPlayer | `events` | `10810` | `OP_TRANSFER` validado multi-mapa | `NOT_RUN` | Compilação estrita `Map0002`/`Map0003` | `PARTIAL` / `NOT_RUN` / `NOT_RUN` | `unsupported_feature` | `PARTIAL` |
| Menu principal | `ui` | Database IR | `ITEM/SKILL/EQUIP/STATUS/SAVE/LOAD/BATTLE/CLOSE` orientados a dados + scroll | `NOT_RUN` (menu bloqueado em Map0002) | `p2_menus_data_driven_board.png` (sem rótulos de demo) | `PARTIAL` / `DOC_ADAPT` / `N/A` | `documented_adaptation` | `PARTIAL` |
| Inventário / Equipamentos | `database` | 5 slots + consumíveis | Inventário genérico + todos os 5 slots (`WPN/SHD/ARM/HLM/ACC`) por `kind` + preview `dA/dD/dS/dG` + `STATUS` | `NOT_RUN` | `runtime_modules_test.c` + `p2_menus_data_driven_board.png` | `VERIFIED_MD` / `DOC_ADAPT` / `N/A` | `documented_adaptation` | `PARTIAL` |
| Batalha ATB | `battle` | `IrTroop`/`Enemy`/`Skill` | `battle_fsm.c` + `battle_scene.c` + UI in-place | `NOT_RUN` (Map0002 sem encontro) | **110/110 frames análise 5 regiões** (0 drops borda/painéis/campo, 0 flicker isolado) | `VERIFIED_MD` / `VERIFIED_MD` / `VERIFIED_MD` | `insufficient_evidence` | `VERIFIED_MD_ONLY` |
| Habilidades e estados | `database` | `IrSkill`/`IrState` | Lista derivada de `md05_actors[0].skill_indices[]` + `mp_cost`/`power` reais + batalha | `NOT_RUN` | `battle_fsm_test.c` + `runtime_modules_test.c` + `p2_menus_data_driven_board.png` | `PARTIAL` / `NOT_RUN` / `N/A` | `partial_runtime_gap` | `PARTIAL` |
| Áudio BGM / SFX | `audio` | Inventário `md-audio` | `audio_mgr.c` + XGM2 FM + 9 PCM SFX | `NOT_RUN` | YM2612 `-23.21 dBFS` (6 canais WAV) | `PARTIAL` / `N/A` / `PARTIAL` | `documented_adaptation` | `PARTIAL` |
| Save / Load SRAM | `system` | `Md07SaveData` (2 slots) | `persistence_mgr.c` + `save_sram.c` (`"SGD7"` v1) | `NOT_RUN` | Cold boot 2 containers (`save.sram` 32 KiB, `LOADED SLOT 1`) | `VERIFIED_MD` / `N/A` / `VERIFIED_MD` | `documented_adaptation` | `VERIFIED_MD_ONLY` |

---

## 2. Auditoria de Encoding Legado (`Shift-JIS / CP932` em `RPG_RT.ldb`, Chunk `0x15 Terms`)

A validação diferencial identificou exatamente 3 campos em Shift-JIS no conjunto de 50 campos comparados (além de 24 outros campos legados em Shift-JIS nos IDs `0x0c..0x23` do `RPG_RT.ldb` da QA fixture). Esses campos **não** são mascarados como equivalência semântica:

| Campo | ID | Bytes brutos (hex) | Shift-JIS (CP932) esperado | `project-core` (UTF-8 lossy) | `lcf2xml` (CP1252 sem `iconv`) |
| --- | --- | --- | --- | --- | --- |
| `ldb.terms.attacking` | `0x0b` (11) | `82cc8d558c828149` | `の攻撃！` | `̍UI` | `‚ÌUŒ‚I` |
| `ldb.terms.command_attack` | `0x68` (104) | `8d558c82` | `攻撃` | `U` | `UŒ‚` |
| `ldb.terms.command_defend` | `0x69` (105) | `96688ce4` | `防御` | `h` | `–hŒä` |

---

## 3. Lacunas a Resolver Antes de Liberar P3 (Validação Multiplataforma)

1. **Prioridade de camadas (`gfx.layer_priority` — Grupo A):** corrigir a oclusão da borda superior da parede inferior (`star` priority) sobre a metade inferior do sprite do herói durante movimentação ao sul, detectada na comparação direta `RPG_RT.exe × BlastEm`.
2. **Referências `RPG_RT.exe` faltantes (Grupos C, D, E):** capturar referências originais reais de batalha, diálogos, escolhas e menu principal em uma fixture QA com menu e encontros habilitados.
3. **Encoding legado Shift-JIS (CP932):** decidir e implementar decodificação configurável de codepages legadas em `project-core` antes de declarar paridade textual completa de `LDB`.
4. **Dívida técnica residual:** concluir a decomposição residual de `run_compile()` em `pipeline.rs` e manter a margem de DMA de `640 B/frame` na batalha sob todas as transições.
