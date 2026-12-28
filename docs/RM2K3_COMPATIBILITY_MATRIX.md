# Matriz de Compatibilidade RM2K3 × Mega Drive (`v1`)

Fonte estruturada: [RM2K3_COMPATIBILITY_MATRIX.json](RM2K3_COMPATIBILITY_MATRIX.json) (`sgd.rm2k3_compatibility_matrix.v1`, ROM pós-P2 Runtime `dc9c57e2…`, baseline anterior `ba2973a5…`).

> [!NOTE]
> Compilar zero comandos não suportados nos mapas da fixture QA (`Map0002`, `Map0003`) **não** equivale à cobertura integral do RPG Maker 2003. Cada linha abaixo separa implementação, testes, evidência `RPG_RT` e evidência Mega Drive.

| Recurso RM2K3 | Categoria | Parser / IR | Backend / Runtime MD | Evidência RPG_RT | Evidência Mega Drive | Status |
| --- | --- | --- | --- | --- | --- | --- |
| LDB, LMT e LMU | `project_data` | Parser canônico + `md-ir` v1.5 (`try_from_rm2k3`; 765 valores / 0 div. estruturais, 3 `Terms` Shift-JIS rastreados) | Compilador modular P2 (`compiler_contract`, `hardware_budget`, `sgdk_emitter`, `pipeline`) | QA fixture boots (`Map0002`) | ROM `ba2973a5…` byte-idêntica (2 builds limpas) | `PARTIAL` |
| ChipSet e TileMap | `graphics` | Completo (lower/upper) | `md-map` + `PAL.02` OKLab (padrão) | `rpg-rt-testplay.png` | `exploration.png`, `comparison.png`, `diff_board_4panel.png` (MAE 44.47) | `VERIFIED_QA_FIXTURE` |
| Autotiles (D0..D49) | `graphics` | IDs raw → `md-map::autotile` | 48 variantes, bancos PAL0/PAL1 | `rpg-rt-testplay.png` (D1/D2/D5/D11) | `comparison.png` (0 trace diags) | `VERIFIED_QA_FIXTURE` |
| Água e C-animation | `graphics` | Lower tile IDs | Overlay 4 frames C + 3 frames água | `NOT_RUN` (temporal) | Lareira Map0002 (333 px @ 120 ms) | `PARTIAL` |
| CharSet (24×32) | `graphics` | `IrActor` + `IrNpcGraphic` | 3×4 column-major (12 frames), `PAL2` | `rpg-rt-testplay.png` | `0` px opacos perdidos (7.276 px), teste sintético 3×4 | `VERIFIED_QA_FIXTURE` |
| Tile-events (16×16) | `graphics` | `IrNpcGraphic` tile | 2×2 banco único OKLab (`PAL0`/`PAL1`) | `rpg-rt-testplay.png` | Livro vermelho `PAL0`, escada/copas `PAL1` | `VERIFIED_QA_FIXTURE` |
| Prioridade de camadas | `graphics` | `Below`/`Same`/`AbovePlayer` | `vdp_priority` + Y-sort | `rpg-rt-testplay.png` | `exploration.png` + `menu.png` | `PARTIAL` |
| System / System2 | `ui` | Parser canônico + `IrSystemConfig` + `IrTerms` (v1.5, validado vs `lcf2xml`) | 9-slice, barras, cursor `→` em `PAL3` | `NOT_RUN` | `menu.png` `0957888c…`, `battle.png` `7c5a64ec…` | `PARTIAL` |
| Diálogos e escolhas | `events` | `ShowMessage`/`ShowChoices` | `OP_SHOW_MSG`/`OP_SHOW_CHOICES` (5) | `NOT_RUN` | Testes Rust/C (ASCII-only fail-closed) | `PARTIAL` |
| Faces e Pictures | `events` | Subconjunto IR | `OP_SET_FACE` (texto), `OP_PICTURE_OP` (estado+wait) | `NOT_RUN` | Testes C/Rust (sem PNG VDP) | `PARTIAL` |
| CommonEvents / MoveEvent | `events` | Parser canônico + `IrCommonEvent`/`IrMoveRoute` em `md-ir` | `OP_CALL_COMMON_EVENT`, `OP_MOVE_EVENT` (estado) | `NOT_RUN` | Parser/IR verificados na QA fixture (`CommonEvent id=20`); execução MD segue parcial | `PARTIAL` |
| Switches / Vars / Fluxo | `events` | Completo no subconjunto | 256 sw / 128 vars + Tint CRAM + InputNumber + MenuLock | `NOT_RUN` | Testes Rust/C (`event_vm_menu_test.c`) | `VERIFIED_UNIT` |
| TransferPlayer | `events` | `10810` | `OP_TRANSFER` validado multi-mapa | `NOT_RUN` | Compilação estrita `Map0002`/`Map0003` | `PARTIAL` |
| Menu principal | `ui` | Database IR | `ITEM/EQUIP/SKILL/SAVE/LOAD/BATTLE` | `NOT_RUN` | `menu.png` `0957888c…` | `PARTIAL` |
| Inventário / Equipamentos | `database` | 5 slots + consumíveis | Weapon/shield + medicine | `NOT_RUN` | Testes C + runtime | `PARTIAL` |
| Batalha ATB | `battle` | `IrTroop`/`Enemy`/`Skill` | `battle_fsm.c` + `battle_scene.c` + UI in-place | `NOT_RUN` | `battle.png`, 110/110 frames 0 flicker (`min_border=1315`, `min_white=1528`), herói ← | `VERIFIED_MD_ONLY` |
| Habilidades e estados | `database` | `IrSkill`/`IrState` | Dano/cura + poison/defend/dead | `NOT_RUN` | `battle_fsm_test.c` + `runtime_modules_test.c` | `PARTIAL` |
| Áudio BGM / SFX | `audio` | Inventário `md-audio` | `audio_mgr.c` + XGM2 FM + 9 PCM SFX | `NOT_RUN` | YM2612 `-23.21 dBFS` (6 canais WAV) + `p2_runtime_gameplay.mp4` | `PARTIAL` |
| Save / Load SRAM | `system` | `Md07SaveData` (2 slots) | `persistence_mgr.c` + `save_sram.c` (`0x200001`, `"SGD7"` v1) | `NOT_RUN` | Cold boot 2 containers (`LOADED SLOT 1 (LV1 50G)`, `save.sram` 32 KiB) | `VERIFIED_MD_ONLY` |
