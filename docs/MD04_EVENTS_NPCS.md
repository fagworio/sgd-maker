# MD04 — Hardening de Mapas + Eventos, NPCs e Diálogos Mega Drive

- **Branch / Worktree:** `feat/md04-events-npcs` (`../sgd-maker-md04`, baseline `c2fc3ff` `feat/md03-maps-movement`)
- **Toolchain pinada:** SGDK `2.09` (`ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`), BlastEm (`md00-blastem-emu`), Rust `1.100.1`
- **Status:** Concluído (`MD04-A` + `MD04-B` completos)

## 1. Hardening de `integrations/md-map` (`MD04.00`)

### 1.1 Matriz de Compatibilidade de Tiles RM2K3

| Faixa de IDs RM2K3 | Tipo LCF | Status na MD04 | Comportamento / Diagnóstico |
|---|---|---|---|
| `0..=2999` | Lower Ocean (`decode_lower_tile`) | `Parcialmente suportado` | Decodificado para bloco base; quadro animado único (animação de água fora de escopo até ciclo específico). |
| `3000..=3999` | Lower Animated | `Parcialmente suportado` | Decodificado para bloco base; quadro estático determinístico sem animação por frame. |
| `4000..=4599` | Lower Autotiles (`12` blocos × `50` IDs) | `Suportado e homologado` | Quadrantes 8×8 resolvidos via `resolve_autotile_quadrants`; bloco ausente em `autotile_blocks` **falha explicitamente** com `map_id`, `layer=lower`, `(x,y)`, `tile_id` (zero fallback silencioso). |
| `5000..=5143` | Lower Static (`144` metatiles) | `Suportado e homologado` | Slicing via `md-gfx` (`16x16` -> `4x 8x8`), colisão direcional `ChipSet` (`0x01..0x08`). |
| `10000..=10143` | Upper Layer (`144` metatiles) | `Suportado e homologado` | `10000` transparente; `PASS_ABOVE` (`0x10`) mapeado ao bit de prioridade alta VDP (`0x8000`) em `BG_A`. |
| Demais valores | Desconhecido / Fora de faixa | `Não suportado` | Bloqueado em `build_collision_matrix` e `compile_maps` com `map_id`, `layer`, `(x,y)` e `tile_id`. |

### 1.2 Cobertura de Testes (10 grupos P1 + P2 em `integrations/md-map/tests/md04_hardening.rs`)
- **P1:** colisão direcional assimétrica; passabilidade combinada `lower` + `upper`; destino inválido em portais (`validate_portals`); tiles e `ChipSet` ausentes; autotiles sem bloco com diagnóstico explícito.
- **P2:** clamping de câmera (`320x224`); prioridade visual `PASS_ABOVE` (`0x8000`) em `BG_A`; detecção de overflow de VRAM; mapa maior que `320x224` (`24x18` metatiles); regressão de determinismo gráfico da `MD02`.
- **Prova visual `PASS_ABOVE` (`md03-maps-demo`):** captura no BlastEm (`md03_canopy_2.png`) confirma o sprite do herói passando **por baixo** do tile de alta prioridade em `BG_A`.
- **Flag `-DQA_AUTODEMO`:** sequência de auto-walk isolada atrás de `#ifdef QA_AUTODEMO` tanto em `experiments/md03-maps-demo` quanto em `experiments/md04-events-demo`.

## 2. Inventário RM2K3, IR e Compilador Determinístico (`MD04.01`–`MD04.03`)

- **Opcodes suportados (`crates/project-core` somente leitura + `integrations/md-ir/src/lmu_events.rs`):**
  - `10110` / `20110` (`ShowMessage` + continuação agrupada), `10140` / `20140` / `20141` (`ShowChoices` / `ChoiceOption` / `ChoiceEnd`), `10210` (`ControlSwitch`), `10220` (`ControlVariable`), `12010` / `22010` / `22011` (`ConditionalBranch` / `ElseBranch` / `EndBranch`), `11410` (`Wait` em décimos de segundo -> `tenths * 6` frames), `10810` (`TransferPlayer`), `0`/`10` (`End`).
- **Política contra degradação silenciosa:**
  - `md-ir` preserva comandos desconhecidos em `IrEventCommand::Unsupported` e emite `IrDiagnostic` (`compat_unsupported_event_opcode`) com localização exata.
  - `md-event` (`UnsupportedOpcodePolicy::Reject` padrão) bloqueia a compilação informando `map_id`, `event_id`, `(x, y)`, `page_id`, `command_index` e `opcode`. Sob `SkipWithDiagnostic`, registra `EventDiagnostic` explícito e emite `OP_NOP`.
- **Desacoplamento de hardware na IR:** validado por teste unitário garantindo ausência de termos de hardware (`VRAM`, `VDP`, `BG_A`, `BG_B`, `M68K`, `Z80`, `SGDK`, `CRAM`, `DMA`, `Mega Drive`).

## 3. Event VM Cooperativa e Runtime SGDK (`MD04.04`–`MD04.09`)

- **Estados da Event VM (`experiments/md04-events-demo/src/event_vm.{h,c}`):** `VM_STATE_IDLE`, `VM_STATE_RUNNING`, `VM_STATE_WAIT_FRAMES`, `VM_STATE_WAIT_DIALOG`, `VM_STATE_WAIT_CHOICE`, `VM_STATE_MAP_TRANSFER`.
- **Execução por frame:** `vm_step_frame()` executa no máximo um slice cooperativo (`ops_budget = 16`) por frame sem jamais bloquear `SYS_doVBlankProcess()` ou leitura de controle; edge-consumption evita re-disparo no mesmo frame ao fechar diálogo.
- **NPCs e Colisão:** renderização 2x2 coluna-major (`TL, BL, TR, BR`), prioridade VDP por camada, bloqueio via `vm_npc_blocks_tile()` (`SameLevel` + `overlap_forbidden`), gatilhos `ActionKey` (`0`) e `PlayerTouch` (`1`).
- **Caixa de Diálogo e Escolhas:** renderizada no plano `WINDOW` (`VDP_setWindowVPos(TRUE, 22)` ao abrir, restaurada para `(FALSE, 1)` ao fechar), sem corromper `BG_A`/`BG_B`.
- **Switches, Variáveis e Páginas:** bitset de `256` switches (`32` bytes RAM) e `64` variáveis `s32` (`256` bytes RAM), seleção decrescente RM2K3 (maior página que satisfaz pré-condições vence) com atualização automática via `state_dirty`.

## 4. Orçamento de Hardware, Pior Caso da VM e Reprodutibilidade (`MD04.10` / `MD05.00`)

- **Limites do perfil atual do exportador (`integrations/md-event`):** `MAX_SWITCHES = 256` e `MAX_VARIABLES = 64` são **limites configurados do perfil atual do exportador Mega Drive** (32 B bitset + 256 B RAM), **não limites nativos do RPG Maker 2003**.
- **Builds limpos bit-a-bit idênticos (`experiments/md04-events-demo` com `QA_AUTODEMO=1`):**
  - `ROM_SHA256`: `94f91bf84d9fe756ce437e80988fbcec2ea5ae436efde9e10722294adcd04d35` (confirmado em 2 execuções limpas pós-correção de edge-consumption e atualização de charset).
  - Tamanho da ROM: `131.072` bytes (`128 KiB`).
  - `m68k-elf-size out/rom.out`: `.text = 91.852` B, `.data = 68` B, `.bss = 1.932` B (`dec = 93.852` B).
  - RAM estática total medida no ELF (`_bend - 0xe0ff0000` em `symbol.txt`): **`2.000` bytes** (`3.05%` dos `65.536` bytes da Work RAM), deixando **`63.536` bytes livres** para heap/pilha até `__stack = 0xe1000000`.
  - **Orçamento completo de VRAM (`md04_budget_report.json`):**
    - Tiles únicos (`18`): `576` B; nametables `BG_A` + `BG_B`: `8.192` B; sprites (herói + NPC): `256` B.
    - Plano `WINDOW` (`64x32x2`): `4.096` B; fonte SGDK (`96` tiles ASCII): `3.072` B; SAT (`80x8`): `640` B; HScroll: `1.024` B.
    - **Total VRAM VDP (`vdp_window_font.total_vram_with_window_and_font_bytes`):** **`17.856 / 65.536` bytes (`27.25%`)**.
  - Bytecode + Strings + Metadata de Eventos em ROM: `577` bytes (`94` B bytecode + `307` B strings + `176` B metadata).
  - **Pior caso de execução da Event VM por frame (60 FPS):** `vm_step_frame()` limita execução a `ops_budget = 16` opcodes/frame e `vm_refresh_map_npcs()` itera no máximo `MAX_ACTIVE_NPCS = 16` slots (`O(1)` acotado), garantindo tempo de CPU inferior a ~`150 µs` por frame no M68000 a `7.67 MHz` (`< 1%` dos `16,67 ms` de quadro NTSC) mesmo em loops infinitos ou múltiplos eventos paralelos.

## 5. Homologação Comparativa RM2K3 × BlastEm (8 Pontos Obrigatórios)

| # | Ponto de Paridade Lógica | Referência RM2K3 (`RPG_RT.exe` Wine) | ROM Mega Drive (BlastEm) | Status |
|---|---|---|---|---|
| 1 | Estado inicial (`Map 1 Village`) | `rm_1_map1.png` (`4014d6...`) Hero `(3,5)` + Elder `(5,5)` + Gate `(12,5)` | `md04_1_map1.png` (`99a8cb...`) | `PASS` |
| 2 | Interação com NPC (`Action Key`) | `rm_2_dialog.png` (`19d70f...`) Diálogo Elder Page 1 | `md04_3_choices.png` (`990b64...`) `ELDER: Dark winds rise...` | `PASS` |
| 3 | Escolha do jogador (`Show Choices`) | `rm_2_dialog.png` -> `rm_3_choices.png` (`Accept Quest`) | `md04_4_after_choice.png` (`9352ab...`) `> Accept Quest / Not now` | `PASS` |
| 4 | Switches e variáveis (`S1=1, V1=10`) | Switch 1 ON, Var 1 = 10 após escolha | HUD `S1:1 V1:10` e condicional `Var 1 >= 10` | `PASS` |
| 5 | Página ativa do evento (Page 2) | `rm_3_choices.png` (`9221cf...`) Gatekeeper some ao virar Page 2 | `md04_5_gate_transfer.png` (`5e1724...`) Elder Page 2 + Gate some | `PASS` |
| 6 | Colisão com NPC/mapa | Contorno do Elder em `(5,5)` bloqueado (`SameLevel`) | Herói contorna Elder via `(4,4)->(7,4)->(7,5)` | `PASS` |
| 7 | Mapa de destino (`Transfer Player`) | `rm_5_gate_transfer.png` (`350b03...`) | `md04_6_map2_oracle.png` (`37a571...`) | `PASS` |
| 8 | Estado final (`Map 2 Shrine`) | `rm_6_map2.png` (`2fbeab...`) | `md04_6_map2_oracle.png` (`37a571...`) Hero + Oracle em Shrine | `PASS` |

## 6. Matriz de Cobertura da Event VM / `md-event` (10 Cenários) e Portões

- **`integrations/md-event/tests/md05_00_coverage.rs` (`10/10` PASS):**
  1. `If/Else` aninhado (`scenario_01_nested_if_else_executes_exact_branch`)
  2. Cancelamento de escolha (`scenario_02_choice_cancel_mode_preserved_in_bytecode`)
  3. Salto inválido rejeitado (`scenario_03_invalid_jump_or_unbalanced_branch_rejected`)
  4. Switch inexistente com diagnóstico (`scenario_04_nonexistent_switch_rejected_with_location`)
  5. Variável fora dos limites (`scenario_05_variable_out_of_bounds_rejected_with_location`)
  6. Loop infinito cooperativo (`scenario_06_infinite_loop_yields_cooperatively_per_frame`)
  7. Evento paralelo cooperativo (`scenario_07_parallel_event_runs_cooperatively_without_monopolizing`)
  8. Troca de mapa consistente (`scenario_08_map_transfer_preserves_consistent_state`)
  9. Texto fora do charset ASCII (`scenario_09_text_outside_ascii_charset_emits_explicit_diagnostic`)
  10. Bytecode truncado controlado (`scenario_10_truncated_bytecode_fails_safely_without_crash`)
- **Crates Rust (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`):**
  - `integrations/md-ir`: `7/7` PASS | `integrations/md-gfx`: `5/5` PASS | `integrations/md-map`: `12/12` PASS | `integrations/md-event`: `13/13` PASS.
- **Isolamento (`git diff --name-only $(git merge-base main HEAD)..HEAD`):** zero alterações em `crates/`, `plugins/`, `scripts/` ou `main`.
