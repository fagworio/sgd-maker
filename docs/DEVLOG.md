## 2026-12-29 — MD09.01 Inventário Canônico de Animações e Recursos de Combate, Extração de `AnimationTiming`, Diferencial LCF×IR (`18.550/0`) e Referência `RPG_RT` (`sgd-maker24.md`) — DONE

- **Baseline de entrada:** `main@cfaf806` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-md09-01-20261229`).
- **Auditoria e fechamento canônico no `project-core` e `md-ir`:**
  - `crates/project-core/src/inspect.rs` e `project/mod.rs`: adicionada decodificação completa de `<AnimationTiming>` (`AnimationTimingInfo`: `id`, `frame`, `se_name/volume/tempo/balance`, `flash_scope/red/green/blue/power`, `screen_shake`), armazenada em `animation_timings` e exposta em `database_record_read("animations", id)`.
  - `integrations/md-ir/src/model.rs`, `reader.rs`, `lib.rs`: adicionados `IrAnimationTiming` + `IrAnimation.timings` com validação fail-closed (`timing_count == timings.len()`) e propagados `IrClass.battler_animation_id`, `IrState.battler_animation_id`, `IrEnemy.battler_hue` e `IrEnemy.transparent`.
  - Novos testes positivos e negativos fail-closed em `integrations/md-ir/src/reader.rs` (`animation_ir_preserves_timings_sfx_flash_shake_and_fails_closed`).
- **Inventário estruturado, manifesto de recursos e diferencial LCF × IR (`scripts/md09_animation_inventory.py`):**
  - Diferencial campo a campo (`lcf2xml` × `md01_dump_ir`) sobre `SGD Maker QA Fixture` (`RPG_RT.ldb` SHA-256 `f5a4d9cc…`): **18.550 comparações, 0 divergências (`PASS`)** em `docs/MD09_LCF_IR_DIFFERENTIAL.json`.
  - Quantitativo catalogado em `docs/MD09_ANIMATION_INVENTORY.json/.md`: `140` `Animation`, `3.901` `AnimationFrame`, `1.479` `AnimationTiming`, `32` `BattlerAnimation`, `1.024` poses, `1.024` armas, `115` inimigos, `88` tropas.
  - Manifesto de assets gráficos (`docs/MD09_ASSET_MANIFEST.json`): **206/206 recursos resolvidos (`0 missing`)** entre `BattleCharSet`, `BattleWeapon`, `Battle`, `Battle2` e `Monster`, com origem, dimensões, formato, transparência e SHA-256.
  - Matriz semântica inicial em `docs/MD09_ANIMATION_COMPATIBILITY_MATRIX.json` (`ANIM.01..07` com parser e IR `VERIFIED`).
- **Referência nativa `RPG_RT.exe` e regressões (100% PASS):**
  - Gravado `MD09_RM2K3_REFERENCE_VIDEO.mp4` (`SHA-256: 83cbdcf8…`) e montada prancha `MD09_RM2K3_REFERENCE_BOARD.png` (`1504×794`, `SHA-256: 5a0f5d70…`) combinando capturas reais do `RPG_RT.exe BattleTest` e as 4 famílias gráficas do RTP.
  - Workspace raiz (`fmt`, `clippy -D warnings`, `test`), todos os 7 crates MD (`fmt`, `clippy -D warnings`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`), `make palette-audit` e `git diff --check`: **100% PASS**.
  - Regressão binária da ROM `SGD Maker QA Fixture`: `cd2f614108f276e55b3ada31a21769ac2a46514cc3f77fce65d8aa550d171ee3` (**byte-idêntica à `P2.27.1`**, zero regressão). **`MD09.02` liberada como `READY`.**

## 2026-12-29 — P2.27.1 Fechamento Diferencial da Paridade Visual (Miniaturas CharSet 24×32 Reais na Loja, Termos LDB `0x2B..0x5D`, Regra Primária de Equipamentos + `two_weapon`, `ui_draw_kv_clipped` e Liberação de `MD09`) (`sgd-maker23.md`) — DONE

- **Baseline de entrada:** `main@8734799` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p227-1-20261229`).
- **Miniaturas gráficas reais dos personagens na Loja (`UI-04`, `sgd-maker23.md §2.2`):**
  - `integrations/md-assets/src/ui_compiler.rs`: adicionados `extract_charset_front_24x32_rgba` (frame frontal parado `dir=2, pat=1`, preservando transparência índice `0`) e `encode_sprite_3x4_tiles` (12 tiles column-major para `SPRITE_SIZE(3, 4)`), quantizados na `face_palette` (`PAL2`) e emitidos em `md08_shop_thumb_tiles[N][12][8]` (`char_thumb_slot` em `Md08ActorDbEntry`).
  - `experiments/md08-real-rtp-graphics/src/ui_renderer.c` / `explore_scene.c`: renderiza as 1–4 miniaturas `CharSet 24×32` reais dos membros ativos do grupo como sprites hardware (`PAL2`, `priority=1`) sobre `shop_party_box`, reutilizando o buffer `face_vram_tile` (**0 bytes extras de VRAM**), com indicadores `OK`/`--`/`UP`/`DN`/`EQ` alinhados logo abaixo de cada personagem.
- **Termos reais de Loja no parser LCF e layout 100% declarativo (`sgd-maker23.md §3.3`):**
  - `crates/project-core/src/lcf_parser.rs`: corrigidos os tags LCF de `Terms` (`0x2b => shop_buy`, `0x2c => shop_sell`, `0x2d => shop_leave`) e adicionados `0x2e => shop_buy_select` (`"What will you be buying?"`), `0x31 => shop_sell_select` (`"What will you be selling?"`), `0x5c => possessed_items` (`"Owned"`) e `0x5d => equipped_items` (`"Equipped"`).
  - Propagados em `integrations/md-ir` (`IrTerms`, `reader.rs`) e `md08_terms`; adicionados `shop_desc_box`, `shop_party_box` e `shop_msg_box` em `Md08UiLayoutConfig` (todos os 6 painéis da Loja consumidos via `ui_draw_layout_box`).
- **Semântica real de comparação de equipamentos na Loja (`sgd-maker23.md §3.2`):**
  - `experiments/md08-real-rtp-graphics/src/runtime_state.c`: `runtime_member_shop_equip_compare` agora aplica a regra primária por categoria RM2K3 (`Weapon` → `ATK`, `Shield`/`Armor`/`Helmet` → `DEF`, `Accessory` → soma) e respeita `two_weapon` (comparando contra 2º slot vazio ou de menor ATK).
  - Novo teste unitário C em `tests/runtime_modules_test.c` valida o contraexemplo exato da auditoria (`CursedBlade +10 ATK / -10 DEF` → `+1` UP, não `0`).
- **Eliminação de cortes de texto (`sgd-maker23.md §3.4`):**
  - `ui_renderer.c`: criado helper reutilizável `ui_draw_kv_clipped` medindo a largura útil do painel; aplicado em `MENU_STATUS` e `MENU_EQUIP` (`Bodygear Leather Armor` exibido integralmente sem corte `Leather Armo`).
- **Evidência visual, determinismo e gates completos (100% PASS):**
  - Prancha visual inspecionada ao vivo no BlastEm: `P227_1_SHOP_EQUIP_PARITY_BOARD.png` (`1984×1060`, SHA-256 `3514b1658d4371e28db96ce910ee24c6e8d1f41160728d0570c39dc594bcbff0`) sobre `Menu Lab P2.15` (ROM `f4171be2f89fe40265f9a253dc1a70b004da86fc8b9e5971b498ae84ecf87583`), comparando `Hi-Potion` no mesmo estado da referência `RM2K3_SHOP_REFERENCE_BOARD.png` (`Recovers 250 HP`, 4 miniaturas CharSet reais, `Owned 2`, `Equipped 0`, `500 G`, `What will you be buying?`).
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (modo estrito, 0 skips): `BUILD1 == BUILD2 == cd2f614108f276e55b3ada31a21769ac2a46514cc3f77fce65d8aa550d171ee3`.
  - Workspace raiz (`fmt`, `clippy -D warnings`, `test`), todos os 7 crates MD (`fmt`, `clippy -D warnings`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`), `make palette-audit` e `git diff --check`: **100% PASS**. **`MD09` liberada como `READY`.**

## 2026-12-29 — P2.27 v2 Paridade Visual Limpa (Fonte 4bpp Opaca SystemSet-Adaptativa, Fim das Listras `UI-01` e Vazamento em Diálogos `UI-10`, `CallBattle 10710`, `UI_GAP_REGISTER` e Detalhamento `MD09–MD13`) (`sgd-maker22.md`) — DONE

- **Baseline de entrada:** `main@ff145d0` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p227-full-20261229`).
- **Fonte 4bpp 100% opaca SystemSet-adaptativa e eliminação total de listras (`UI-01`, `UI-02`):**
  - Criado `integrations/md-assets/src/ui_font.rs`: glifos limpos 5–6px em células 8×8 (`96 ASCII + 24 PT-BR 0x80..0x97`) com `pick_ui_font_colors(&MdPalette)` selecionando dinamicamente `(bg_idx, shadow_idx, fg_idx)` para qualquer `SystemSet` (sem índice hardcoded).
  - `experiments/md08-real-rtp-graphics/src/resource_mgr.c`: carrega `md08_font_ascii_tiles` diretamente em `TILE_FONT_INDEX` (**0 bytes extras de VRAM**).
  - `experiments/md08-real-rtp-graphics/src/ui_renderer.c`: preenchimento sólido uniforme em `ui_draw_box_plane` quando `!md08_ui_layout.bg_tiled` + `PAL_setColor(0, 0x0000)`.
- **Eliminação 100% do vazamento de árvores/tiles em diálogos (`UI-10`):**
  - `integrations/md-assets/src/ui_compiler.rs`: `encode_linear_48x48_tiles` força `.max(1)` em todos os pixels dos FaceSets `48×48` (eliminando transparência espúria atrás de retratos).
  - `experiments/md08-real-rtp-graphics/src/explore_scene.c`: clip hardware VDP em `append_event_sprites` reduzindo `vdp_priority = 0` para sprites de mapa/evento com `screen_y + h > 152` enquanto `rt->explore.dialog_open == 1`, garantindo recorte pixel-perfect atrás da janela `WINDOW (priority = 1)`.
- **`CallBattle (10710)` → `OP_CALL_BATTLE (0x7F)` ponta a ponta (`UI-11`, `UI-12`):**
  - `integrations/md-ir` (`model.rs`, `lmu_events.rs`), `integrations/md-event` (`bytecode.rs`, `lib.rs`, `codegen.rs`, `compiler.rs`) e runtime C (`event_vm.h/.c`, `explore_scene.c`): `IrEventCommand::CallBattle { troop_id }` compilado estritamente em `OP_CALL_BATTLE = 0x7F` e despachado para `SCENE_BATTLE`.
- **Documentação e roadmap formal `MD09–MD13` (`P2.27.12`):**
  - Criados `docs/UI_GAP_REGISTER.json` e `docs/UI_GAP_REGISTER.md` rastreando `UI-01` a `UI-15`.
  - Detalhadas as subtabelas `MD09.01–08`, `MD10.01–08`, `MD11.01–08`, `MD12.01–07`, `MD13.01–07` e `P3` em `docs/ROADMAP_CONSOLIDADO.md`, com `MD09` promovida para `READY` e `MD10–MD13`/`P3` mantidas como `PLANNED`.
- **Evidências, orçamentos reais, determinismo e gates completos (100% PASS):**
  - Prancha visual inspecionada ao vivo no BlastEm: `P227_V2_CLEAN_UI_BOARD.png` (`1984×1060`, SHA-256 `81f158abf89e81f5c19f3e8944e0ceb9a254dc87a34f610c738929683f4a049b`) cobrindo `MENU.01`, `MENU.02`, `MENU.03`, `MENU.09` (6 painéis completos), `MENU.14` (diálogo com FaceSet e 0 vazamento de árvores) e `MENU.11` (batalha 4×3) sobre `Menu Lab P2.15` (ROM `40fc891fdb462726b44fd73d0db2c15cfba5db207b3070f6b9521ce5cfb0d170`).
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (modo estrito, 0 skips, `make clean && make QA_AUTODEMO=0`): `BUILD1 == BUILD2 == 1ab10b66ba5a462517b569789bb58aca281052debb07aec3096ebaa3e4953e58`.
  - Orçamentos reais medidos (`p227_v2_qa_budget_report.json`): exploração `32.992 B VRAM / 1.920 B DMA`, batalha `54.944 B VRAM / 7.040 B DMA` (margem preservada de `640 B/frame`), `11 sprites / 280 px` scanline (`vram_fits=true`, `dma_fits=true`, `scanline_fits=true`).
  - Workspace raiz (`fmt`, `clippy -D warnings`, `test`), todos os 7 crates MD (`fmt`, `clippy -D warnings`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`), `make palette-audit` e `git diff --check`: **100% PASS**.

## 2026-12-29 — P2.27 Paridade Visual dos Menus, Loja Completa RM2K3, Fundo Sem Faixas, Descrição de Skills, `Row` no Status e Registro Formal `MD09–MD13` (`sgd-maker21.md`) — DONE

- **Baseline de entrada:** `main@a963768` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p227-visual-parity-20261229`).
- **Correções visuais dos menus (`experiments/md08-real-rtp-graphics/src/ui_renderer.c`, `integrations/md-assets/src/ui_compiler.rs`):**
  - Fundo das janelas sem faixas escuras atrás do texto: `ui_set_face_palette` configura a cor de backdrop `PAL_setColor(0, md08_menu_system_pal[2])` (restaurando `md08_explore_pal0[0]` ao fechar) e `ui_draw_box_plane` usa preenchimento suave contínuo casado com o tema `System` do projeto.
  - Texto monetário corrigido (`"%5lu %-4.4s"`) sem corte na borda mesmo para unidades de 4 caracteres como `"Ouro"`.
- **Loja RM2K3 completa (`MENU.07`, `runtime_state.h/.c`, `ui_renderer.c`):**
  - Adicionados `runtime_party_count_equipped_item` e `runtime_member_shop_equip_compare` (comparação de compatibilidade e delta por membro respeitando `actor_set`, `class_set` e `two_weapon`).
  - Layout completo de 6 painéis em `MENU_SHOP_BUY`/`MENU_SHOP_SELL`: descrição no topo (`0,0,40,3`), lista de mercadorias + preços à esquerda (`0,3,24,17`), componente reutilizável de compatibilidade dos 1–4 personagens (`Brian/Elena/Clara/Lucas` com `OK`/`--`/`UP`/`DN`/`EQ`) à direita topo (`24,3,16,7`), contadores **`Owned` + `Equip`** à direita meio (`24,10,16,6`), ouro à direita base (`24,16,16,4`) e **painel inferior com mensagem do vendedor** (`0,20,40,8`).
- **Reconciliação de Skills, Status, Equipamentos e Save:**
  - `ui_compiler.rs`: exporta `md08_skill_descs[]` a partir de `IrSkill.description`; restaurado painel superior de descrição da habilidade em `MENU_SKILL` (`Damages and poisons an enemy` comprovado no BlastEm).
  - `MENU_STATUS`: adicionada exibição de fileira (`Row: Front` / `Row: Back`) usando `md08_terms.row_label` e ampliados nomes de slots (`%-10.10s`).
  - `MENU_EQUIP`: adicionados indicadores explícitos `+`/`-`/`=` na pré-visualização de delta de atributos (`ATK/DEF/SPI/AGI`).
  - `MENU_SAVE`/`MENU_LOAD`: cabeçalho migrado para `UI_DRAW_TEXT` (suporte PT-BR acentuado completo).
- **Roadmap formal atualizado (`docs/ROADMAP_CONSOLIDADO.md`):**
  - Registrada oficialmente a sequência pós-`P2.27` recomendada por `sgd-maker21.md`: `MD09 (Engine de animações de combate) → MD10 (Engine de eventos e cutscenes) → MD11 (Múltiplos mapas e mapa mundial) → MD12 (Sistemas avançados do RPG) → MD13 (Projeto QA de integração completa) → P3 (Validação multiplataforma)` (todas `PLANNED`).
- **Evidência visual, determinismo e gates completos (100% PASS):**
  - Prancha visual inspecionada e publicada: `P227_VISUAL_PARITY_BOARD.png` (`SHA-256: 1a46433f16338713764b89a92ea7b255d1504954cae90a4ac631044ec8b4027f`, cobrindo `MENU.01`, `MENU.03`, `MENU.05` e `MENU.07` no BlastEm com ROM `b5755cc7…`).
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (`make clean && make QA_AUTODEMO=0`): `BUILD1 == BUILD2 == 2d37e7946e01dae764d5e0725c6b309d2234dbeb40b2b3e197d9c81129a4d353`.
  - Workspace raiz (`fmt`, `clippy -D warnings`, `test` 399 PASS), 7 crates MD (`clippy -D warnings`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture` (`765/765`, `0` divergências), 4 testes C host (`make test`), `make palette-audit` e `git diff --check`: **100% PASS**.

## 2026-12-29 — P2.26 v2 Homologação Integral `sgd-maker20.md` (CP1252 + 24 Glifos PT-BR Reais, Menus por Eventos com Pictures/KeyInput `H1/H2`, `Wait ON/OFF` ATB Real, Invalidação de Cache `A→B→A`/`A→D2→A` e Laboratório Diferencial `A..K`) — DONE

- **Baseline de entrada:** `main@7f7a2cf` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p226-full-20261229`).
- **Fonte PT-BR real e paridade CP1252 1:1 com `lcf2xml` (`P2.26.06`, Caso `I`):**
  - `crates/project-core/src/lcf_parser.rs`: `decode_string_lossy` agora tenta UTF-8 e faz fallback para tabela exata Windows-1252 (`0x80..0x9F` + Latin-1 `0xA0..0xFF`), eliminando inclusive as 3 divergências históricas de encoding no `verify_ir_differential.py` (`765/765` valores, `0` divergências, `encoding_non_utf8_fields: []`).
  - `integrations/md-assets/src/ui_compiler.rs`, `integrations/md-event/src/compiler.rs`, `experiments/md08-real-rtp-graphics/src/resource_mgr.c`, `ui_renderer.c`: adicionados **24 glifos acentuados PT-BR 8×8** (`0x80..0x97`: `á à â ã é ê í ó ô õ ú ç Á À Â Ã É Ê Í Ó Ô Õ Ú Ç`, `24` tiles = `768 B` VRAM), preservados em escapes octais C e desenhados por `ui_draw_text_ext` em menus, diálogos e escolhas (`Poção`, `Mágica`, `Armação`, `Gravação`, `Formação`, `Título` validados visualmente no BlastEm). Controle negativo em `md-event` mantém rejeição explícita para caracteres fora de ASCII/PT-BR (ex: kanji `"勇者"`).
- **`Wait ON / Wait OFF` influenciando ATB em batalha (`P2.26.09`, Caso `G`):**
  - `battle_fsm.h/.c`, `battle_scene.c`: `BattleContext.wait_mode` sincronizado com `rt->party.wait_mode`; com `Wait ON (1)` o ATB dos demais combatentes congela nos menus, e com `Wait OFF (0)` continua avançando; coberto por `test_wait_mode_atb_behavior` em `tests/battle_fsm_test.c`.
- **Menus personalizados por eventos sem código C dedicado (`P2.26.10`, Casos `H1`/`H2`, `MENU.20 = VERIFIED`):**
  - `integrations/md-ir/src/model.rs`, `lmu_events.rs`, `integrations/md-event/`: adicionados `use_vars` em `ShowPicture (11110)`/`MovePicture (11120)` (bit `0x10` retrocompatível em `OP_PICTURE_OP`) e `KeyInputProcessing (11610)` → `OP_KEY_INPUT (0x7E)`.
  - `integrations/md-assets/src/resolver.rs`, `ui_compiler.rs`: `AssetCategory::Picture` + compilador de até 16 `Picture/*.png` em chunks de sprites (`md08_picture_assets[]`, `md08_picture_chunks[]`, `md08_picture_tiles[][8]`).
  - `experiments/md08-real-rtp-graphics/src/event_vm.h/.c`, `resource_mgr.h/.c`, `explore_scene.c`: suporte a 4 slots simultâneos `Md04PictureSlot pictures[4]`, pool VRAM sob demanda de `112` tiles (`resource_ensure_picture_vram`), ordenação RM2K3 (`pic_id` maior na frente) e estado `VM_STATE_WAIT_KEY_INPUT`.
  - Validado visualmente no BlastEm em duas disposições (`H1` à esquerda `x=80`, `H2` à direita `x=240`) usando exclusivamente eventos e `Picture/MenuPanel.png` + `Picture/MenuCursor.png`.
- **Laboratório diferencial reproduzível versionado (`scripts/p226_differential_lab.py`, `P2.26.12`):**
  - 13 variantes independentes compiladas com o mesmo conversor e runtime C (`A, B, C, D, D2, E, F, G, H1, H2, I, J, K`) — todas com SHA-256 de ROM distinto e capturadas no BlastEm (`P226_ALL_CASES_A_TO_K_BOARD.png`, `SHA-256: 1c9d78e7df38258a...`).
  - Invalidação de cache sem `make clean`: `A → B → A` (`3793b89b… == 3793b89b…`) e `A → D2 → A` (`3793b89b… == 3793b89b…`), com `D2` alterando pixels de `SystemB.png` sob o mesmo nome (`122c56ed…`, tema vermelho rubi comprovado).
  - Bases originais intactas antes e depois (`QA Fixture: e330e9aa…`, `Lab P2.15: 2b61b2d1…`).
- **Determinismo e gates completos (100% PASS):**
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (`make clean && make QA_AUTODEMO=0`): `BUILD1 == BUILD2 == 1f850761d5d9e5c0f01ec3935c10064f60c054b332bd931bba75f61f444ae35b`.
  - Workspace raiz (`fmt`, `clippy -D warnings`, `test` 399 PASS), 7 crates MD (`clippy -D warnings`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture` (`765/765`, `0` divergências), 4 testes C host (`make test`), `make palette-audit` e `git diff --check`: **100% PASS**.

## 2026-12-29 — P2.26 Interfaces Dinâmicas, Layout Compilado, Vocabulário Completo, `ShowInn (10730)` e Validação Multi-Fixture `LAB-A..E` (`sgd-maker19.md`) — DONE

- **Baseline de entrada:** `main@1737b88` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p226-dynamic-ui-20261229`).
- **Expansão do parser canônico, IR e `md-event` (`P2.26.02`, `P2.26.06`, `P2.26.08`):**
  - `crates/project-core/src/lcf_parser.rs`: `ParsedTerms` e `parse_ldb_terms` expandidos para importar todos os termos de loja, pousada e comandos estendidos do `RPG_RT.ldb` (`shop_greeting` `0x29`, `shop_buy` `0x2c`, `shop_sell` `0x2d`, `shop_leave` `0x2e`, `inn_greeting_1` `0x50`, `inn_greeting_2` `0x51`, `inn_accept` `0x53`, `inn_cancel` `0x54`, `row` `0x77`, `order` `0x78`, `wait_on` `0x79`, `wait_off` `0x7a`).
  - `integrations/md-ir/src/model.rs`, `reader.rs`, `lmu_events.rs`: `IrTerms` expandido (retrocompatível via `#[serde(default)]`) e adicionado `IrEventCommand::ShowInn { price: u32 }` mapeado ao opcode RM2K3 `10730`.
  - `integrations/md-event/src/bytecode.rs`, `compiler.rs`, `codegen.rs`, `lib.rs`: adicionado `OP_SHOW_INN = 0x7D` e `10730` em `SUPPORTED_RM2K3_OPCODES`.
- **Layout compilado em Rust, eliminação de rótulos fixos e diagnósticos explícitos (`P2.26.01`, `P2.26.03`, `P2.26.07`, `P2.26.11`):**
  - `integrations/md-assets/src/ui_compiler.rs`: adicionados `CompiledUiBox`, `CompiledUiLayout` (`bg_tiled` derivado de `system.message_stretch == 1`, `root_cmd_box.h` adaptado dinamicamente a `menu_commands.len()`, e geometria das caixas de Menu Principal, Inventário, Habilidades, Equipamentos, Status, Save, Loja, Pousada, Título e Diálogo resolvida em tempo de compilação) e `UiCompileDiagnostic` (`empty_menu_commands`, `menu_commands_truncated`, `unknown_menu_command`, `item_catalog_truncated`).
  - Removidos rótulos hardcoded `"Row"`, `"Formation"`, `"Wait ON"`, `"Wait OFF"`, `"Shop"` e `"Inn"`; o compilador agora diferencia `system == None` (fallback canônico) de `system.menu_commands.is_empty()` (lista vazia respeitada com diagnóstico explícito).
  - Emissão em `md06_assets.h` de `static const Md08UiLayoutConfig md08_ui_layout` e todos os novos campos de `md08_terms`.
- **Runtime Mega Drive C consumindo layout compilado e `OP_SHOW_INN` (`P2.26.03`, `P2.26.08`):**
  - `experiments/md08-real-rtp-graphics/src/event_vm.h/.c`, `explore_scene.c`: suporte ponta a ponta a `OP_SHOW_INN` (`pending_inn_active`, `pending_inn_price` disparando `MENU_INN`).
  - `experiments/md08-real-rtp-graphics/src/ui_renderer.c`: helper `ui_draw_layout_box`, preenchimento configurável via `md08_ui_layout.bg_tiled`, consumo integral de `md08_ui_layout.*` e `md08_terms.*` (zero strings fixas para `Wait ON/OFF`, `Shop` e `Inn`).
  - `experiments/md08-real-rtp-graphics/tests/stubs/md06_assets_test.h`: sincronizado com `md08_ui_layout` e os novos campos de `md08_terms`.
- **Validação visual multi-fixture `LAB-A..E` (ZERO alterações no código C):**
  - Compiladas 5 variações descartáveis do `SGD Maker QA Menu Laboratory P2.15` com exatamente o mesmo código Rust + C e capturadas no BlastEm:
    - `LAB-A` (Original `SystemB` azul, 9 cmds, 4 atores): ROM `4e55600b2be493b07b6ee608725b09e375aaee8568ea1ecccc11b9b9b70e6c3f`
    - `LAB-B` (Ordem `[5, 3, 1, 2, 4]` → `Status, Equipment, Items, Skills, Save, To Title`, janela encolhida automaticamente): ROM `717ba681ed4ae1776283792bb07bed6fd253e696381debee1b964c20f113f6ee`
    - `LAB-C` (Vocabulário PT `Mochila, Magias, Salvar, Titulo` + 3 cmds, janela compacta): ROM `ce20411fa7c598b2aceea2841bd94e75b2118a659778f5dec35e43b091e0eed8`
    - `LAB-D` (`SystemC` + `System2A`, tema azul-celeste claro + bordas grossas diferente do `SystemB`): ROM `9d8839c1ec790abf05dc10d768a975b30930435ce696b9bae0ca8d6bf85466a5`
    - `LAB-E` (`<party>3 4</party>` → apenas 2 atores `Clara + Lucas`): ROM `cc2843ad18ab5981960cfcc328dab61165aed52fe60d5588a5612ca551446753`
  - Prancha visual inspecionada e publicada: `RM2K3_MD_P226_DYNAMIC_LABS_BOARD.png` (`SHA-256: 7dd4ad08e202af693ceaa08e9093798d7ecc12cad08418d0b361ff830a3a18a8`).
- **Auditoria explícita da matriz de menus (`MENU.11`, `MENU.17–19`):**
  - `docs/RM2K3_MENU_COMPATIBILITY_MATRIX.md` e `.json` atualizados para `P2.26`, registrando explicitamente `MENU.11` (Load independente), `MENU.17` (`EnterHeroName 10740` → `PENDING/P3`), `MENU.18` (`Teleport/Escape` → `PENDING/P3`) e `MENU.19` (`Debug F9` → `OUT_OF_SCOPE` no runtime de console).
- **Determinismo e gates completos (100% PASS):**
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica `07e2895a9adedf78e359071f1e1e20e9b6541bbaab878f08cd8078409b6e7904` (`BUILD1 == BUILD2`).
  - Workspace raiz (`fmt`, `clippy`, `test`), 7 crates MD (`clippy`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`) e `git diff --check` 100% aprovados.

## 2026-12-28 — P2.16–P2.25 v2 Correção Integral da Auditoria `sgd-maker18.md` (Paridade Semântica Exata LDB, Curvas de Atributos/EXP, `two_weapon`, `SystemB` Azul Degradê, `Title1` Real, 4 Retratos no Save e Opcodes Reais de Inventário/Ouro/Loja) — DONE

- **Baseline de entrada:** `main@f0aaf5a` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-p216-p225-reopen-20261228`).
- **Correções semânticas (100% paridade numérica com `RPG_RT.exe` — zero valores hardcoded):**
  - `crates/project-core/src/inspect.rs`, `integrations/md-ir/src/model.rs`, `reader.rs`: adicionados `IrStatCurves`, `two_weapon`, `exp_base`, `exp_inflation`, `exp_correction` e `rm2k3_exp_to_next_level` em `IrActor` e `IrClass`.
  - `integrations/md-battle/src/compiler.rs`: eliminados os atributos fixos `120/30/18/14/16/22`; atributos agora vêm das curvas reais `actor.parameters` (fallback `class.parameters`) somando apenas equipamentos iniciais válidos segundo `two_weapon`, `actor_set` e `class_set`.
  - `integrations/md-assets/src/ui_compiler.rs`: catálogo completo `md08_actors_db[]` desacoplado da ordem inicial da party (preservando `title` como `"Survivor"`, `class_name`, `two_weapon`, curvas base e parâmetros EXP), bitsets sem limite artificial de 16/32 bits (`actor_mask[MD08_ACTOR_MASK_BYTES]`, `class_mask[MD08_CLASS_MASK_BYTES]`, corrigindo o bug que transformava `all-false` em `0xFFFF`), catálogo global de `FaceSet` sem limite de 8 retratos resolvido por `(face_name, face_index)` em `md08_face_lookup[]`, paleta dedicada `md08_menu_system_pal[16]` e compilação do gráfico real `Title/*.png` (`MD08_HAS_TITLE_GFX = 1`, `976` tiles).
  - `integrations/md-ir/src/lmu_events.rs`, `integrations/md-event/`, `src/event_vm.h/.c`, `src/explore_scene.c`: implementados `OP_CHANGE_GOLD (10310)`, `OP_CHANGE_ITEMS (10320)`, `OP_FULL_HEAL (10490)`, `OP_CALL_SHOP (10720)`, `OP_OPEN_MAIN_MENU (11950)`, disparo de eventos `AutoStart (trigger == 3)`, persistência de `OP_ERASE_EVENT` por mapa (`erased_npc_mask`) e bloqueio RM2K3 de eventos `Same as Hero (layer == 1)`.
  - `src/runtime_state.c`: eliminados `party->gold = 500` e seeding artificial de inventário (`gold = 0` e inventário vazio na inicialização; `Event 0020 LabInit` popula `500 G` e os 11 itens exatos). Fórmula oficial de EXP RM2K3 (`Brian Lv 1 -> Next 718`). Suporte completo a `two_weapon` no 2º slot (`Weapon` no lugar de `Shield`).
  - Paridade verificada em `Brian` (`RPG_RT.exe == BlastEm`): `HP 514/514`, `MP 43/43`, `ATK 69`, `DEF 59`, `INT 45`, `AGI 43`, `Next 718`, `Club` + `Weapon (vazio)` + `Leather Armor` + `Headgear (vazio)` + `Accessory (vazio)`.
- **Correções gráficas (`integrations/md-assets/src/pipeline.rs`, `src/resource_mgr.c`, `src/ui_renderer.c`, `src/main.c`):**
  - `pipeline.rs`: eliminados `"System"` e `"System2A"` hardcoded; carrega `ir_document.system.system_name` (`"SystemB"`, azul degradê vertical) e `system2_name` (`"System2C"`).
  - `resource_mgr.c`: carregamento sob demanda de retratos em 4 slots VRAM (`resource_ensure_face_vram_slot`) + `resource_load_title_vram` para `Title1`.
  - `ui_renderer.c`: reorganização dinâmica CRAM em menu/diálogo (`PAL3 = md08_menu_system_pal` azul degradê contínuo + `PAL2 = md08_face_pal`, com restauração limpa ao fechar); Menu Principal fiel (apelido `Survivor`, `EXP 0/718`, sem barras artificiais); Inventário em 2 colunas sem rodapé artificial; Equipamentos respeitando `two_weapon`; Status usando `md08_actors_db` pela identidade do ator; Save exibindo **todos os 4 retratos `48×48`** (`m < 4u`); Tela de Título renderizando `Title1.png` real no `BG_B` sem branding `SGD MAKER`; Diálogos resolvendo `FaceSet` exato por `(face_name, face_index)` (`People1[3]` no Inn).
- **Evidências visuais (2 pranchas lado a lado `RPG_RT.exe × BlastEm` com estados 100% equivalentes):**
  - `RM2K3_MD_PARITY_V2_CORE.png` (`SHA-256: c2f01682449bef017014d4f46803812a3b61bf422fe0ad31418cbef0ecdaeeb8`): `MENU.01` Main Menu, `MENU.02` Inventory 2-Col, `MENU.04` Equipment (`two_weapon`), `MENU.05` Status (`514/43/69/59/45/43/718`), `MENU.12` Save (4 retratos) e `MENU.10` Title Screen (`Title1` real em ambos).
  - `RM2K3_MD_PARITY_V2_EXTENDED.png` (`SHA-256: 6b846cb8825cdab0ab5a43fa78ae129983fa1fba551b5901b727cb48b3b1bc5a`): `MENU.03` Skills, `MENU.06` Formation/Order, `MENU.07` Shop Buy (preços reais LDB), `MENU.08/14` Inn Dialog (`FaceSet People1[3]`), `MENU.15` Event Choices e `MENU.09` Batalha 4 atores.
- **Determinismo e gates completos (100% PASS):**
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica `30fbc947a39c51db66c3b7f253c1a57906132d42f22bf48159ffb926c01fe65d` (`BUILD1 == BUILD2`).
  - ROM 4-atores (`SGD Maker QA Menu Laboratory P2.15`, sem alterar 1 linha de C): `c3a4820a83117b983cd9db6b5544302755d1511fbe49d16405a20b660766cac1`.
  - Workspace raiz (`fmt`, `clippy`, `test`), 7 crates MD (`clippy`, `test`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`) e `git diff --check` 100% aprovados.

## 2026-12-28 — P2.16–P2.25 Paridade Integral de Menus RM2K3 no Mega Drive (Parser/IR Real, 4 Atores, FaceSets 48×48, SRAM v3, Submenus, Loja/Pousada, Batalha, Título/Game Over e Regressão Integral) (`sgd-maker17.md`) — DONE

- **Baseline de entrada:** `main@99a7cb7` (`feat/md08-pal02-actor-graphics-selection`), ROM anterior `812866bb1b602eede485b029de93ceeda2490cf98ecc7680fcc1f7cc6a59eaf8`, locks `megadrive` e `shared-architecture` (`agy-p216-p225-20261228`).
- **P2.16 — Parser, IR e Emissor Real de Menus, Itens, Party e FaceSets (`crates/project-core/src/inspect.rs`, `integrations/md-ir/src/model.rs`, `reader.rs`, `integrations/md-assets/src/ui_compiler.rs`, `pipeline.rs`):**
  - Expandida a inspeção e IR v1.5 com `face_index` (`IrActor`), `occasion_field`/`occasion_battle` (`IrSkill`) e `recover_hp`, `recover_hp_rate`, `recover_sp`, `recover_sp_rate`, `actor_set`, `class_set`, `state_set` (`IrItem`).
  - Criado `md-assets::ui_compiler` integrado ao `pipeline.rs` emitindo em `md06_assets.h` diretamente a partir dos dados reais do LDB/RTP (zero dados fixos): `md08_menu_commands[]` (`system.menu_commands` + `To Title`), `md08_starting_party[]` (até 4 atores com classe, nível, `face_slot` e 5 equipamentos iniciais), `md08_ldb_items[]` (todos os 84 itens do LDB com preço, descrição, efeitos e máscaras de restrição por ator/classe), `md08_terms`, `md08_face_pal[16]` e `md08_face_tiles[][36][8]` (retratos `48×48` reais recortados de `FaceSet/*.png` e quantizados em 15 cores BGR9).
- **P2.17 — Grupo de até 4 atores ativos, inventário real e SRAM v3 (`save_sram.h/.c`, `runtime_state.h/.c`, `persistence_mgr.c`):**
  - `MD07_SAVE_VERSION = 3`, `MD08_SRAM_SLOTS = 3` (`File 1..3`), `MD08_SRAM_SLOT_BYTES = 320` (`960 B` totais de `32 KiB` SRAM = `2,9%`), persistindo até 4 membros (`Md08SaveMember` com `actor_id`, `face_slot`, `row_back`, `lv/exp/hp/mp/stats`, 5 slots de equipamento) + inventário de 96 itens + `gold` + posição/mapa/switches/variáveis.
  - Operações puras multi-ator (`runtime_party_init_from_ldb`, `runtime_member_can_equip_item`, `runtime_party_use_item_on`, `runtime_party_cast_field_skill_on`, `runtime_party_equip_member_slot`, `runtime_party_preview_member_equip_delta`, `runtime_party_toggle_row`, `runtime_party_swap_order`, `runtime_shop_buy`, `runtime_shop_sell`, `runtime_inn_rest`) cobertas em `tests/runtime_modules_test.c`.
- **P2.18–P2.24 — Framework UI, FaceSets 48×48 e Telas Completas RM2K3 (`resource_mgr.c`, `ui_renderer.h/.c`, `explore_scene.c`, `battle_scene.c`, `main.c`):**
  - `resource_mgr.c` carrega `md08_face_tiles` em VRAM após `system2_vram_tile` respeitando o gate fail-closed `vram_limit`.
  - `ui_renderer.c` ativa `md08_face_pal` em `PAL2` durante menus e diálogos (restaurando `md08_explore_pal2` ao fechar, custo zero de CRAM adicional), renderizando `ui_draw_face()` (`6×6` tiles = `48×48`) no Menu Principal (1–4 membros com `[FR]`/`[BK]`, LV, status e barras HP/MP), no `STATUS`, nos 3 cartões de `SAVE`/`LOAD` e na janela de diálogo (`ui_render_dialog_window`).
  - Implementados `MENU_ROOT` (guiado por `md08_menu_commands[]` + `GOLD`), `MENU_PICK_ACTOR`, `MENU_ORDER`, `MENU_ITEM`/`MENU_ITEM_TARGET`, `MENU_SKILL`/`MENU_SKILL_TARGET`, `MENU_EQUIP`/`MENU_EQUIP_PICK` (espelhando RM2K3: stats à esquerda, 5 slots à direita e preview de delta), `MENU_STATUS` (troca L/R entre membros), `MENU_SAVE`/`MENU_LOAD` (3 slots com retratos da party salva), `MENU_SHOP`/`BUY`/`SELL`, `MENU_INN`, sincronização dos 4 membros com `BattleContext` em `battle_scene.c`, e cenas `SCENE_TITLE` (`New Game`/`Continue`) + `SCENE_GAMEOVER`.
- **P2.25 — Regressão Integral, Prova Multi-Projeto (1 e 4 atores sem alterar 1 linha de C) e Determinismo:**
  - Compilada ROM 4-atores sobre `SGD Maker QA Menu Laboratory P2.15` (`p225_4party_lab.bin`, SHA-256 `5daf151b6ae65b54f0ce54c786159da4c07098bb020f0fc97677d35e5472de6d`) e homologada visualmente no BlastEm lado a lado com o `RPG_RT.exe` original (`RM2K3_MD_FULL_PARITY_BOARD.png`): Menu Principal com 4 atores + 4 retratos 48×48 + 9 comandos reais + `500G`, Itens reais do LDB, Equip 5 slots, Status com FaceSet 48×48, Save 3 slots com retratos e Title Screen com `Continue`.
  - 2 builds limpas determinísticas da `SGD Maker QA Fixture` (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica `1bcbcf6c6b4dba53aa47a6a2c28aa1d3df117537869b84156fe509a2716b6b78` (`BUILD1 == BUILD2`).
  - Gates 100% PASS: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` nos 7 crates MD (`md-ir`, `md-gfx`, `md-map`, `md-event`, `md-battle`, `md-audio`, `md-assets`), `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, 4 testes C host (`make test`) e `git diff --check`.

## 2026-12-28 — P2.15 RM2K3 Menu Reference Laboratory, Menus Jogáveis em Tela Cheia no Mega Drive e Persistência SRAM v2 dos 5 Slots (`sgd-maker15.md` / `sgd-maker16.md`) — DONE

- **Baseline de entrada:** `main@1bb204a` (`feat/md08-pal02-actor-graphics-selection`), ROM anterior `825c34141c9e82e099d280d6ce2b91fe7fd9aaab0eae1cf3260abdc341c4a856`, locks `megadrive` e `shared-architecture` (`agy-p215-menu-lab-20261228`).
- **Correção urgente de persistência SRAM (`save_sram.h`, `persistence_mgr.c`, `tests/runtime_modules_test.c`):**
  - Expandido `Md07SaveData` (`MD07_SAVE_VERSION = 2`, mantendo `sizeof(Md07SaveData) <= 96` bytes dentro do slot SRAM) com `equipped_armor_idx`, `equipped_helmet_idx` e `equipped_accessory_idx`, garantindo persistência integral dos **5 slots de equipamento** (`Weapon`, `Shield`, `Armor`, `Helmet`, `Accessory`) e restauração consistente dos bônus `ATK/DEF/SPI/AGI`, validada por teste unitário C de round-trip.
- **Menus jogáveis em tela cheia no Mega Drive (`runtime_state.h`, `explore_scene.c`, `ui_renderer.c`):**
  - `MENU_WINDOW_TOP_TILE = 0` (tela cheia 40×28 tiles = 320×224 no plano `WINDOW`, ocultando sprites do mapa durante o menu e restaurando mapa/sprites limpos ao fechar com `B` ou `START`).
  - Layout RPG clássico em 3 painéis para `MENU_ROOT` (todos os 8 comandos visíveis com espaçamento de 2 linhas para o cursor `System2` 16×16 sem sobreposição, painel `GOLD` + controles, e cartão completo do herói com barras `HP`/`MP`, `EXP/NEXT`, `ATK/DEF/SPI/AGI` e os 5 equipamentos).
  - Submenus jogáveis em tela cheia: `ITEM` (tags `[HP]`/`[MP]`/`[CR]`/`[WP]`/`[SH]`/`[AR]`/`[HL]`/`[AC]`, descrição dinâmica no topo e barras `HP`/`MP` ao vivo no rodapé), `SKILL` (`[FLD]`/`[BTL]` + custo `MP`), `EQUIP` + `EQUIP_PICK` (5 slots à esquerda, preview ao vivo `atual > novo` à direita, lista compatível + `[UNEQUIP SLOT]` na base), `STATUS` (ficha completa) e `SAVE`/`LOAD` (cartões `FILE 1..2` SRAM v2).
  - Memória de cursor ao retornar dos submenus para `MENU_ROOT` e atalho `START` para fechamento rápido.
  - Validado visualmente no BlastEm (`p2_menus_data_driven_board.png` e `RM2K3_MD_UI_GAPS_BOARD.png`).
- **Laboratório jogável de referência no `RPG_RT.exe` original (`~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Menu Laboratory P2.15`):**
  - Cópia descartável autorizada da `SGD Maker QA Fixture` (hashes SHA-256 da fixture-base verificados antes e depois, `0` bytes alterados na origem) com **4 personagens** (`Brian`, `Elena`, `Clara`, `Lucas`, `FaceSet Actor1[0..3]`), `500G`, inventário completo e 6 estações jogáveis em `Map0002` (`LabMenu`, `LabShop`, `LabInn`, `LabBattle`, `LabEventUI`, `LabSave`).
  - Capturadas **22 telas nativas originais** no `RPG_RT.exe` (Wine/Xvfb) + **2 telas no editor oficial `rpg2003.exe`** (`Brian's House` com 6 estações + aba `Database -> Actors` exibindo `0001:Brian`, `0002:Elena`, `0003:Clara`, `0004:Lucas`), com `Map0002.lmu` reconstruído com **0 warnings `Corrupted Chunk`** no `lcf2xml`.
  - Cold Boot `Save/Load` (`MENU.12`) homologado no `RPG_RT.exe`: `Save01.lsd` gravado em disco (`SHA-256: e51107116928b20d30f3af881b04a34dbae910ef510ecce641779a2280c05cbb`, `lcf2xml` confirmando `party="1 2 3 4"` e `gold=500`) e lido em sessão isolada subsequente exibindo `File 1` com os 4 retratos 48×48 (`Brian L 1 H 514`).
  - **8 pranchas oficiais verificadas visualmente:** `RM2K3_EDITOR_REFERENCE_BOARD.png`, `RM2K3_MENU_REFERENCE_BOARD.png`, `RM2K3_BATTLE_MENU_REFERENCE_BOARD.png`, `RM2K3_SHOP_REFERENCE_BOARD.png` (Loja + Pousada), `RM2K3_SAVE_REFERENCE_BOARD.png` (Save + Cold Boot `File 1`), `RM2K3_EVENT_UI_REFERENCE_BOARD.png` (`MENU.14–18`, `MENU.20`), `p2_menus_data_driven_board.png` e `RM2K3_MD_UI_GAPS_BOARD.png`.
- **Artefatos documentais e estruturados publicados em `docs/`:**
  - `docs/RM2K3_MENU_CATALOG.md`, `docs/RM2K3_MENU_COMPATIBILITY_MATRIX.json`/`.md`, `docs/RM2K3_UI_ARCHITECTURE.md`, `docs/RM2K3_MENU_NAVIGATION.json`, `docs/RM2K3_MENU_CAPTURE_MANIFEST.json` e `docs/RM2K3_MENU_LAB_README.md`.
  - Roadmap atualizado com a sequência `P2.15 (DONE) → P2.16 (READY) → P2.17..P2.25 (PLANNED) → P3 (PLANNED)`.
- **Determinismo e gates completos (100% PASS):**
  - 2 builds limpas determinísticas (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica `812866bb1b602eede485b029de93ceeda2490cf98ecc7680fcc1f7cc6a59eaf8` (`262.144 B`).
  - Workspace raiz (`fmt` + `clippy` + `test`), 7 crates MD (`clippy` + `test`), `verify_architecture_contracts.py` (`PASS`), `verify_ir_differential.py --include-qa-fixture --require-qa-fixture` (`765` valores, `0` divergências), 4 testes host C (`PASS`) e `git diff --check` (`PASS`).

## 2026-12-28 — P2 Fidelidade RM2K3: Passabilidade Bidirecional, Auditoria NPC 7 Estágios e Menus/5 Slots/Skills/Status Orientados a Dados (`sgd-maker14.md`) — DONE

- **Baseline de entrada:** `main@4a07cb1` (`feat/md08-pal02-actor-graphics-selection`), ROM `b65fb0f100b5cf771887d9e08851cd7aab176aecaf8162063724b185413d81e6`, locks `megadrive` e `shared-architecture` (`agy-menus-collision-npc-p2-20261228`).
- **Passabilidade bidirecional RM2K3 (zero hardcode de mapa/tile):**
  - Corrigido `explore_can_move()` em `experiments/md08-real-rtp-graphics/src/explore_scene.c` via `explore_opposite_dir_bit()` + `explore_can_step_collision()`: agora exige saída permitida na origem (`src & out_bit`) **e** entrada permitida pela direção oposta no destino (`dst & opp(out_bit)`), eliminando a verificação unilateral anterior.
  - Adicionado `CollisionMatrix::can_step` + teste unitário em `integrations/md-map/src/collision.rs` e bateria de testes C em `tests/runtime_modules_test.c`.
- **Auditoria de fidelidade do NPC em 7 estágios (`p2_npc_7stage_fidelity_board.png`, ampliação 6× *nearest neighbor*):**
  - Confirmado que a página ativa do NPC `Actor1[0]` em `Map0002.lmu` possui `translucent = true` (não é erro de importação).
  - Estágios `01 CharSet → 03 BGR9 → 04 PAL2` mantêm nitidez, contorno e matiz mesmo no banco `PAL2` compartilhado; a fragmentação percebida surge em `04 → 05` (stipple quadriculado 50% substituindo alpha 50% do RM2K3 por limitação física do VDP).
- **Menus, navegação, inventário, 5 slots de equipamento, habilidades e estatísticas 100% orientados a dados:**
  - `integrations/md-audio/src/inventory.rs`: adicionados `ITEM_KIND_ARMOR`, `ITEM_KIND_HELMET`, `ITEM_KIND_ACCESSORY`, `MD07_EQUIP_SLOT_COUNT = 5`, `spi_bonus`, `agi_bonus` e `description` em `Md07ItemDef` (9 itens cobrindo todos os 5 slots + 3 consumíveis).
  - `runtime_state.h/.c`: eliminados todos os hardcodes (`item_idx == 3 || item_idx == 4`, `5 MP / +50 HP`); `PartyRuntime.equipped_slots[5]` (preservando espelhos `equipped_weapon_idx`/`equipped_shield_idx` para ABI SRAM `"SGD7"` v1), `runtime_item_kind_to_equip_slot`, `runtime_party_collect_inventory_items`, `runtime_party_collect_slot_items`, `runtime_party_preview_equip_delta` (`dA/dD/dS/dG`), `runtime_party_equip_in_slot` e `runtime_party_cast_field_skill`.
  - `ui_renderer.c` e `explore_scene.c`: menu principal limpo (`ITEM`, `SKILL`, `EQUIP`, `STATUS`, `SAVE`, `LOAD`, `BATTLE`, `CLOSE`) com scroll; inventário genérico com descrições; habilidades derivadas de `md05_actors[0].skill_indices[]`; sub-tela `EQUIP` dos 5 slots + `EQUIP_PICK` com preview em tempo real de deltas de atributos; tela `STATUS` completa (`ATK/DEF/SPI/AGI`, `EXP/NEXT` e os 5 equipamentos).
  - Homologado visualmente no BlastEm (`p2_menus_data_driven_board.png`), 2 builds limpas determinísticas e todos os gates Rust/Python/C verdes.

## 2026-12-28 — P2 Consolidação da Matriz de Compatibilidade RM2K3 e correções pontuais de VRAM/DMA (`sgd-maker12.md`) — DONE

- **Baseline de entrada:** `main@eb15c0e` (`feat/md08-pal02-actor-graphics-selection`), ROM `dc9c57e2a20ade0be0086e0bfc37d7e95213f472305a13e5d36d48a3d00889da`, locks `megadrive` e `shared-architecture` (`agy-rm2k3-matrix-p2-20261228`).
- **Correções pontuais de segurança de recursos (`experiments/md08-real-rtp-graphics/src/`):**
  - **VRAM fail-closed (`resource_mgr.c`, `explore_scene.c`, `battle_scene.c`):** `resource_load_explore_vram()` e `resource_load_battle_vram()` agora verificam `resource_gate_vram_layout()` contra `TILE_USER_MAX_INDEX + 1` (respeitando tabelas VDP `0xC000..0xFFFF` e fonte `FONT_LEN = 96`, limite host `1.440` tiles), abortando com `0` escritas no VDP e incrementando `vram_load_aborted_count` em caso de overflow.
  - **Telemetria DMA completa (`runtime_state.h`, `resource_mgr.c`, `explore_scene.c`, `battle_scene.c`):** separação explícita entre `dma_bytes_this_frame`/`dma_bytes_peak_frame` (display ativo/VBlank: tiles de herói, sprites de eventos, C-anim, poses de batalha, tint CRAM `3×32 B` e SAT `spr_idx × 8 B`) e `dma_bytes_load_scene`/`dma_bytes_load_peak_chunk` (carregamento de cena com display desligado + paletas `4×32 B`).
  - **Testes negativos C (`tests/runtime_modules_test.c`):** adicionados testes comprovando abort fail-closed na invasão da região de tabelas VDP (`>= 1.440` tiles) com `0` transferências e separação de telemetria ativa vs. carregamento.
- **Comparação diferencial permanente `RPG_RT.exe` original × `BlastEm` (`p2_rpgrt_capture.py` + `p2_matrix_blastem_and_boards.py`):**
  - **Referência `RPG_RT.exe` (Wine/Xvfb em cópia descartável da QA fixture):** capturados `rpgrt_00_title.png`, `rpgrt_01_explore_start.png` (`Map0002 (10,6)`), `rpgrt_01b_explore_anim.png` (animação temporal da lareira: `192` px @ 250 ms) e `rpgrt_02_explore_moved.png` (`1.740` px).
  - **Prancha diferencial Exploração (`p2_matrix_explore_diff_board.png`):** MAE RGB normalizado (`320×224`) melhorou para **`42.73 / 255`** (vs. `44.47` anterior), confirmando preservação da parede lilás `D11` (`0` pixels amarelos `0x8aa`) e animação temporal da lareira em ambos os runtimes (`192` px RPG_RT vs `327` px BlastEm).
  - **Prancha diferencial Movimento/Prioridade (`p2_matrix_movement_priority_board.png`):** detectado e classificado gap real de prioridade (`gfx.layer_priority`: `partial_runtime_gap`) — no `RPG_RT.exe`, a borda superior da parede inferior oclui os pés do herói ao descer; no Mega Drive atual o herói permanece integralmente à frente.
  - **Análise temporal multi-região da Batalha (`5` regiões × `110` frames):** `0` drops em bordas (`min_log_border=1.190`, `min_lower_border=463`), `0` drops no campo (`min_field=40.340`), `0` drops nos painéis `ENEMY` (`min=377`), `GROUP` (`min=366`) e `LOG` (`min=686`), e `0` flickers isolados no painel `COMMAND` (`17` frames populados após `Brian ready!`).
  - **Áudio YM2612/XGM2 (`-y`) e SRAM cold boot:** pico `-23.21 dBFS` (`ym_channel_0.wav`), `save.sram` (`32.768 B`, magic `"SGD7"`) recarregado em sessão 2 (`LOADED SLOT 1 (LV1 50G)`).
- **Auditoria de encoding legado Shift-JIS (CP932) em `RPG_RT.ldb` (Chunk `0x15 Terms`):**
  - Documentados bytes brutos hex, decodificação CP932, `project-core` (UTF-8 lossy) e `lcf2xml` (CP1252) para `attacking` (`0x0b`, `82cc8d558c828149` = `の攻撃！`), `command_attack` (`0x68`, `8d558c82` = `攻撃`) e `command_defend` (`0x69`, `96688ce4` = `防御`), além de 24 campos legados adicionais em Shift-JIS, sem mascarar como equivalência.
- **Determinismo e gates completos (100% PASS):**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM **byte-idêntica** `b65fb0f100b5cf771887d9e08851cd7aab176aecaf8162063724b185413d81e6` (`262.144 B`); `md06_assets.h` e `md07_inventory.h` 100% preservados.
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` nos 7 crates MD, `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture`, `make palette-audit`, `make test` (4 testes C) e `git diff --check` aprovados.
- **Matriz e transição P2 → P3:** `docs/RM2K3_COMPATIBILITY_MATRIX.json` e `.md` expandidos com `semantic_parity`/`visual_parity`/`temporal_parity`, `difference_classification`, `legacy_encoding_audit` e `p3_preconditions_and_gaps`, mantendo `P3 — Validação multiplataforma` como `PLANNED`.

## 2026-12-28 — P2 Refatoração do Runtime Mega Drive (arquitetura modular, recursos físicos, manifesto unificado e homologação BlastEm) (`sgd-maker11.md`) — DONE

- **Baseline de entrada:** `main@db91f70` (`feat/md08-pal02-actor-graphics-selection`), ROM baseline `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49`, locks `megadrive` e `shared-architecture` (`agy-runtime-refactor-p2-20261228`).
- **Modularização do runtime em `experiments/md08-real-rtp-graphics/src/`:**
  - `main.c` reduzido de **1.492 para 49 linhas (`-96,7%`)**, mantendo apenas inicialização VDP, instância estática única `RuntimeState g_runtime` (zero heap) e ciclo principal de execução.
  - Extraídos 7 módulos com interfaces explícitas, estado com proprietário definido e funções puras testáveis no host (`-DMD08_RUNTIME_HOST_TEST`): `runtime_state.h/.c`, `resource_mgr.h/.c`, `audio_mgr.h/.c`, `persistence_mgr.h/.c`, `ui_renderer.h/.c`, `explore_scene.h/.c` e `battle_scene.h/.c`.
  - Preservados integralmente `event_vm.c`, `event_sprite.c`, `battle_fsm.c`, `battle_layout.c`, `save_sram.c` (ABI SRAM `"SGD7"` v1 intacta) e todos os algoritmos gráficos (`PAL.02` `oklab_chromatic_ramps`, `PAL.01` fallback, correção `D11`, C-anim/água, UI de batalha sem flicker).
- **Vínculo de manifesto `md06` + `md07` e integração na CI:**
  - Criado `scripts/link_build_manifest.py` e integrado ao alvo `assets` do `Makefile`, emitindo `build/md08_build_manifest.json` (`sgd.md_unified_build_manifest.v1`) com hashes SHA-256 e orçamentos unificados de `md06_compile` e `md07_compile`.
  - Criada suíte de testes C `experiments/md08-real-rtp-graphics/tests/runtime_modules_test.c` (integrada em `make test`: 4 binários C com `-Wall -Wextra -Werror`).
  - Atualizado `.github/workflows/ci.yml` com `clippy`+`test` dos 7 crates MD, `verify_ir_differential.py` e `make -C experiments/md08-real-rtp-graphics test`.
  - Documentação de arquitetura e contratos publicada em `docs/MD_RUNTIME_ARCHITECTURE.md`.
- **Determinismo e preservação dos artefatos do compilador (2 builds limpas `make clean && make QA_AUTODEMO=0`):**
  - **ROM Build 1 == Build 2 (262.144 B):** `dc9c57e2a20ade0be0086e0bfc37d7e95213f472305a13e5d36d48a3d00889da` (alteração legítima em relação a `ba2973a5…` devida exclusivamente à organização modular do código m68k em C).
  - `build/md06_assets.h`: `4d3f381ddef9969c86d35c6ec34d3005ee9eebe1e9ea27fe38ce927d8718b920` (idêntico entre Build 1 e Build 2; `PAL.02` `oklab_chromatic_ramps`, VRAM mapa `19.008 B`, exploração `32.992 B`, batalha `54.944 B`, DMA exploração `1.920 B/f`, batalha `7.040 / 7.680 B/f`).
  - `build/md07_inventory.h`: `e0da3588fb74188ffe5f067c7ff98e297813063a7c4060a2f2d692cc2578a1d5` (100% inalterado).
  - `build/md08_build_manifest.json`: `dfd3545d1d31f731eb8c6e74f20a23273795b40fd58c52a12b4f92a40a886e19` (idêntico entre Build 1 e Build 2).
- **Homologação funcional no BlastEm (`p2_runtime_blastem_qa.py`):**
  - Exploração `Map0002` + parede lilás `D11` sem pixels amarelos + movimentação (`210.046` px diff) + menu + save (`SAVED SLOT 1 (SEQ #1)`).
  - **Estabilidade UI de batalha (`110/110` frames, `0` flicker):** `min_ui_white=1.528`, `min_ui_nonblack=12.558`, `min_border_nonblack=1.315`, `min_field_nonblack=40.359`, transições reais `BATTLE_ATB_TICK → BATTLE_PLAYER_MENU → BATTLE_TARGET_SELECT → BATTLE_EXECUTE_ACTION`.
  - **Áudio XGM2 / YM2612 (`-y`):** 6 canais WAV gravados, pico `-23.21 dBFS` (`ym_channel_0.wav`), `-29.07 dBFS` (`ch1`), `-29.10 dBFS` (`ch2`), `-35.60 dBFS` (`ch5`).
  - **SRAM em cold boot (2 containers independentes):** `save.sram` (`32.768 B`, magic `"SGD7"` confirmado) recarregado visualmente em sessão 2 (`LOADED SLOT 1 (LV1 50G)`).
- **Gates executados (100% PASS):** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` nos 7 crates MD, `verify_architecture_contracts.py`, `verify_ir_differential.py --include-qa-fixture --require-qa-fixture` (765 valores / 0 div. estruturais), `make palette-audit` (`PAL.01` 0 mismatches), `make test` (4 testes C), 2 builds limpas determinísticas, homologação BlastEm e `git diff --check`.
- **Próxima etapa do roadmap:** `P2 — Refatoração do runtime` marcada como `DONE`; **`P2 — Matriz de compatibilidade RM2K3`** segue como próxima etapa ativa (`IN_PROGRESS`), sem antecipar P3.

## 2026-12-28 — P2 Refatoração do Compilador (contratos versionados, modularização de `md06_compile.rs`, orçamento explícito e emissor SGDK) (`sgd-maker10.md`) — DONE

- **Baseline de entrada:** `main@316e069` (`feat/md08-pal02-actor-graphics-selection`), ROM `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49`, locks `megadrive` e `shared-architecture` (`agy-compiler-refactor-p2-20261228`).
- **Fechamento dos gates de entrada P2:**
  - Adicionados `IrEventTrigger::try_from_rm2k3`, `IrEventLayer::try_from_rm2k3` e `IrCompareOp::try_from_rm2k3` em `integrations/md-ir/src/model.rs`, com registro explícito em `unknown_chunks` em `integrations/md-ir/src/lmu_events.rs` para códigos fora da faixa RM2K3 (sem fallback silencioso).
  - Expandido `scripts/verify_ir_differential.py` com `--require-qa-fixture`, comparação de todos os 50 campos de `Terms`, `MoveRoute` (`repeat`, `skippable`, `commands.count`), `overlap_forbidden`, verificação obrigatória dos 3 veículos (`boat`, `ship`, `airship`) e separação explícita de `encoding_non_utf8_fields`: **765 valores comparados, 0 divergências estruturais**, e **3 campos Shift-JIS legados** (`ldb.terms.attacking`, `command_attack`, `command_defend`) auditados explicitamente.
- **Contratos versionados e modularização do compilador em `integrations/md-assets/src/`:**
  - Criado `compiler_contract.rs`: `BACKEND_ID = "megadrive-sgdk"`, `BACKEND_CONTRACT_VERSION = "1.0"`, `BACKEND_MANIFEST_SCHEMA = "sgd.md_backend_manifest.v1"`, `SUPPORTED_IR_VERSIONS = &["1.4", "1.5"]`, `BackendCompileConfig`, `BackendCapabilities`, `BackendHardwareBudget` (validando VRAM 64 KiB e DMA 7.680 B/frame fail-closed), `BackendBuildManifest` (com hashes SHA-256 de inputs e outputs) e `validate_ir_for_backend` + 4 testes unitários isolados.
  - Extraídos `hardware_budget.rs` (layout e orçamento VDP de batalha/exploração), `sgdk_emitter.rs` (emissão C determinística + 2 testes unitários isolados) e `pipeline.rs` (`run_compile` retornando `BackendBuildManifest`, `run_cli`).
  - Reduzido `integrations/md-assets/src/bin/md06_compile.rs` de **4.416 linhas para 8 linhas** (ponto de entrada fino).
- **Regressão obrigatória MD08 e gates completos:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM **100% byte-idêntica** `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49` (`MD08_REGRESSION_IDENTICAL=PASS`), preservando integralmente `PAL.02` (`oklab_chromatic_ramps`).
  - Fallback `PAL.01` (`make palette-audit`): `patterns=32 source_pixels=47872 reconstruction_mismatches=0`.
  - Workspace raiz (`fmt`, `clippy`, `test`), 7 crates MD (`clippy` + `test`, sendo `md-assets` com 73 testes), `verify_architecture_contracts.py` (`PASS`), `verify_ir_differential.py --include-qa-fixture --require-qa-fixture` (`PASS`), `make test` C e `git diff --check` passaram.
- **Próxima etapa do roadmap:** `P2 — Refatoração do compilador` marcada como `DONE`; **`P2 — Refatoração do runtime`** promovida para `READY` em `docs/ROADMAP_CONSOLIDADO.md` e `docs/PARSER_CONSOLIDATION_INVENTORY.md`.

## 2026-12-28 — P1b Consolidação da IR Neutra RM2K3 v1.5, desacoplamento total dos backends e validação diferencial (`sgd-maker09.md`) — DONE

- **Baseline de entrada:** `main@a81ab38` (`feat/md08-pal02-actor-graphics-selection`), ROM `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49`, locks `megadrive` e `shared-architecture` (`agy-ir-consolidation-p1b-20261228`).
- **Consolidação do parser binário em `crates/project-core/src/lcf_parser.rs`:**
  - Migrado o parsing binário de eventos LMU (`parse_lmu_events_raw`, `parse_event_commands_bytes`), `Terrain` (`parse_ldb_terrains`), `Terms` / vocabulário de `System` (`parse_ldb_terms`), `Start` / posições iniciais de veículos em `RPG_RT.lmt` (`parse_lmt_starts`) e campos de veículos/músicas em `ParsedSystem`, todos conferidos contra `crates/project-core/src/lcf_audit_schema.tsv`.
  - Eliminado 100% do parsing binário residual (`read_varint`, `read_chunks`, `skip_lcf_header`, `decode_u32_scalar`, `decode_bool_scalar`, `-238` linhas) de `integrations/md-ir/src/lmu_events.rs`.
- **IR Neutra versionada `v1.5` (`integrations/md-ir`, retrocompatível via `#[serde(default)]`):**
  - Expostos `IrTerrain`, `IrVehicle`/`IrVehicleKind`, `IrTerms`, `IrUnknownChunk` (proveniência estruturada de chunks desconhecidos) e diagnósticos de compatibilidade (`compat_unknown_lcf_chunk`, `compat_vehicle_configured`, `compat_terrain_damage_or_bush`, `compat_unresolved_chipset_ref`, `compat_unresolved_common_event_ref`).
  - Adicionado binário read-only `integrations/md-ir/src/bin/md01_dump_ir.rs` para exportação determinística da IR JSON.
- **Desacoplamento completo dos backends:**
  - Removida `sgd-maker-project-core` de `integrations/md-gfx/Cargo.toml` (`inventory.rs` migrado de `inspect_value` para `IrDocument`). Confirmado que `md-assets`, `md-gfx`, `md-map`, `md-event`, `md-battle` e `md-audio` (**100% dos 6 crates de backend**) não dependem mais de `project-core`; somente `integrations/md-ir` traduz `project-core → IR v1.5`.
- **Validação diferencial automatizada (`scripts/verify_ir_differential.py` vs `lcf2xml`):**
  - Executada sobre `fixtures/ci/minimal-lcf` (70 valores, 0 divergências) e `SGD Maker QA Fixture` (469 valores, 0 divergências, 15 `unknown_chunks` rastreados, 57 diagnósticos): **total 539 valores comparados, 0 divergências**, `source_files_touched: false`.
- **Regressão obrigatória MD08 e gates completos:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM **byte-idêntica** `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49` (`MD08_REGRESSION_IDENTICAL=PASS`), preservando integralmente `PAL.02` (`oklab_chromatic_ramps`).
  - Fallback `PAL.01` (`make palette-audit`): `patterns=32 source_pixels=47872 reconstruction_mismatches=0`.
  - Workspace raiz (`fmt`, `clippy`, `test`), 7 crates MD (`clippy` + `test`), `make test` C, `verify_architecture_contracts.py` (`PASS`) e `git diff --check` passaram.
- **Próxima etapa do roadmap:** `Consolidação da IR` marcada como `DONE`; **`P2 — Refatoração do compilador`** promovida para `READY` em `docs/ROADMAP_CONSOLIDADO.md` e `docs/PARSER_CONSOLIDATION_INVENTORY.md`.

## 2026-12-28 — PAL.02 Evolução pontual de coerência cromática contextual (`oklab_chromatic_ramps` em `md-gfx`) — DONE

- **Baseline de entrada:** `main@53de99a` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-pal02-chromatic-ramps-20261228`), sem reabrir MD08 nem adicionar custo em CRAM/RAM/CPU/DMA do Mega Drive.
- **Diagnóstico medido no código e na fixture QA (`Interior.png` `D11`):**
  - O `D11` original possui apenas 6 cores BGR9 únicas (`0x866`, `0x444`, `0x868`, `0xaaa`, `0x646`, `0xa88`). Embora `PAL0` já contivesse `0xcaa` (`rgb(182,182,218)`, lilás claro), `nearest_palette_color_oklab` mapeava o brilho neutro `0xaaa` (`L=0.777, a=0, b=0`) para o amarelo-oliva `0x8aa` (`d_oklab=0.0507`) em vez de `0xcaa` (`d_oklab=0.0528`) por uma diferença de `0.0021`, ignorando o contexto cromático lilás do próprio tile/grupo.
- **Implementação generalista em `integrations/md-gfx/src/scene_palette.rs` (zero hardcode para `D11`):**
  - Adicionada distância cromática com proteção de matiz (`chromatic_hue_penalty_sq`) + alinhamento contextual de neutros à rampa cromática dominante do tile (`tile_chromatic_context_ab` + `contextual_chromatic_distance_sq`), mantendo neutros livremente recicláveis entre materiais.
  - Adicionado 4º candidato determinístico `oklab_chromatic_ramps` em `plan_scene_palettes_v3_candidates` com coesão por `SceneGraphicGroupId` e novas métricas retrocompatíveis em `PaletteCandidateReportV3` (`mean_hue_penalty_x1000`, `worst_group_hue_penalty_x1000`, `worst_group_oklab_delta_x1000`, `chromatic_cost_x1000`).
  - Adicionado teste unitário sintético `pal02_chromatic_ramps_preserves_cool_ramp_and_recycles_neutrals` em `integrations/md-gfx/src/lib.rs`.
- **Experimento controlado em 3 cenários reais (`Map0002`, `Map0003` e Batalha):**
  - **`Map0002`:** `oklab_chromatic_ramps` venceu `oklab_group_continuity`: `worst_group_hue_penalty_x1000` caiu de **`33 → 27` (`-18,2%`)**, `split_bank_groups` caiu de **`10 → 9`**, `coherence_ppm` subiu de **`982.436 → 983.534`**, `mean_oklab` mantido em `22`, `total_weighted_distance` melhorou (`3.214.994 → 3.199.910`, `Object1 -15.300`), com **0 bytes extras de VRAM** (`map_vram = 19.008 B`, `explore_vram = 32.992 B`, `unique_tiles = 282`).
  - **`Map0003`:** `oklab_chromatic_ramps` venceu (`mean_oklab = 24`, `p95 = 113`, `worst_group_oklab = 50`, `dist 4.312.555 → 4.292.155`, `Monster1 -20.400`, `map_vram = 16.096 B`).
  - **Batalha:** zero regressão nos 7 assets (`Man2 A`, `Man2 B`, `Horse`, `Mantis`, `Grassland`, `System`, `System2A`, `battle_vram = 54.944 B`).
- **Determinismo, validação visual e gates:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica SHA-256 `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49`.
  - Captura real no BlastEm (`exploration_chromatic.png` SHA-256 `1bc8cf05a47ce2be72f460e7bf0eb8a0b1d1f381bb2ab24f3d7dffc3dbf76c3f`): confirmou visualmente **zero** pixels amarelos na parede lilás `D11` (`0xaaa → 0xcaa` `rgb(174,174,206)` no BlastEm) e preservação integral de móveis, livro vermelho, porta, herói, NPC e vegetação.
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` em `md-gfx` (16), `md-map` (22), `md-assets` (67), `verify_architecture_contracts.py`, `make test` C e `make palette-audit` (`PAL.01`, `0` mismatches) passaram.

## 2026-12-28 — P1 Consolidação do Parser Canônico RM2K3 e desacoplamento `md-map → md-ir` (`sgd-maker08.md`) — DONE

- **Baseline de entrada:** `main@8004c3a` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-parser-p1-20261228`). Escopo estritamente focado na consolidação do parser LCF e fronteira `project-core → md-ir → md-map`, sem reabrir PAL.02 nem antecipar P2.
- **Parser canônico consolidado em `crates/project-core/src/lcf_parser.rs`:**
  - Centralizada a leitura binária somente-leitura de `ChipSet` (`0x14`), camadas de `Map*.lmu` (`lower_layer`/`upper_layer`/`chipset_id`/`scroll_type`), `CommonEvent` (`0x19`), `MoveRoute` (subcomandos tipados + `repeat`/`skippable`) e `System` (`0x16`, nomes de gráficos, party, BGMs/SEs, `font_id`, `message_stretch`), reutilizando `crate::lcf_binary::read_varint`, com diagnóstico de `unknown_chunks` e fail-closed para arquivos truncados, headers inválidos ou payloads ímpares.
  - 4 testes unitários, negativos e em fixtures reais (`fixtures/ci/minimal-lcf` e `SGD Maker QA Fixture` com `Map0002`, `Map0003`, `ChipSet`, `CommonEvent id=20` e `System`) passando.
- **IR neutra expandida em `integrations/md-ir` (retrocompatível via `#[serde(default)]`):**
  - Expostos `IrChipset`, `IrCommonEvent`, `IrMoveRoute`/`IrMoveCommand`, `IrSystemConfig`/`IrMusic`/`IrSound`, `IrEventPage.move_route` e camadas `lower_layer`/`upper_layer`/`chipset_id`/`scroll_type` em `IrMap`, populados via `project-core::lcf_parser`.
  - Mantidos determinismo JSON (`to_deterministic_json`) e ausência total de termos de hardware Mega Drive (`vram`, `cram`, `palette`, `plane_a`, `m68k`, `sgdk`).
- **Desacoplamento `integrations/md-map` de `sgd-maker-project-core`:**
  - Removida a dependência direta `sgd-maker-project-core` de `integrations/md-map/Cargo.toml` e eliminadas `232` linhas de parser binário LCF duplicado (`parse_ldb_chipsets`, `parse_lmu_map`, `read_varint`, `read_chunks`, `skip_lcf_header`) de `integrations/md-map/src/audit.rs`.
  - `audit_project_maps_readonly` consome exclusivamente `md-ir::load_ir_from_project`.
- **Validação completa e regressão obrigatória MD08:**
  - Workspace raiz: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` → **PASS**.
  - 7 crates MD (`md-ir` 21, `md-gfx` 15, `md-map` 22, `md-event`, `md-battle`, `md-audio`, `md-assets` 67): `clippy --all-targets -- -D warnings` e `cargo test` → **PASS**.
  - `python3 scripts/verify_architecture_contracts.py` → **`PASS (6 root crates, dependency direction, docs, ADR and CI hook)`**.
  - Runtime C: `make -C experiments/md08-real-rtp-graphics test` → **PASS**.
  - **Duas builds limpas independentes** (`make clean && make QA_AUTODEMO=0`): ROM **byte-idêntica** à baseline homologada MD08, SHA-256 `6cf5d37949a463b6f2aa1c4dfa603a027d62969c144ab54c1281887dc9ddaa22` (`MD08_REGRESSION_IDENTICAL=PASS`).
  - Fallback `PAL.01`: `make -C experiments/md08-real-rtp-graphics palette-audit` → `patterns=32 source_pixels=47872 reconstruction_mismatches=0`.
- **Próxima etapa do roadmap:** `Consolidação do parser` marcada como `DONE`; **`Consolidação da IR`** promovida para `READY` em `docs/ROADMAP_CONSOLIDADO.md` e `docs/PARSER_CONSOLIDATION_INVENTORY.md`.

## 2026-12-28 — MD08 Encerramento técnico, matriz RM2K3 v1 e preparação da Consolidação do Parser Canônico (`sgd-maker07.md`) — DONE

- **Baseline de entrada:** `main@1bcf497` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-md08-closure-20261228`). Nenhuma alteração na ROM (`6cf5d379…` preservada byte-idêntica).
- **Correção da prancha e prancha diferencial 4 painéis (`md08_map_evidence_board.py`):**
  - Eliminado o rodapé VRAM/DMA hardcoded (`32.096 B` / `1.152 B/f`); `--report build/md06_budget_report.json` agora injeta os números reais (`mapa 19.008 B`, `exploração 32.992 B / DMA 1.920 B/f`, `batalha 54.944 B / DMA 7.040 / 7.680 B/f`). Prancha atualizada `comparison.png` SHA-256 `e51c238cddb35ee8f4808925da78ad48d7c07fcfdf69bf245764ab39323f6a2f`.
  - Adicionado `--diff-board` gerando a prancha de homologação 4 painéis (`01 Original RPG_RT`, `02 Migrado BlastEm`, `03 Mapa de divergências 2× ΔRGB`, `04 Diagnóstico`), `diff_board_4panel.png` SHA-256 `b6a86641…` (`MAE RGB normalizado 320×240 = 44.47 / 255`).
- **Validação ampliada da FSM de batalha (92 frames consecutivos por região individual):**
  - Capturada sequência real `ATB → BATTLE_PLAYER_MENU → Down/Up → ATK → TARGET_SELECT → EXECUTE_ACTION` no BlastEm: `log` (`3344..3928`, `drops_to_zero=0`), `enemies` (`2236..2236`, `drops_to_zero=0`), `group` (`1520..1520`, `drops_to_zero=0`), `commands` (`256..2328`, `drops_to_zero=0`).
- **Matriz de compatibilidade RM2K3 v1 e inventário de parsers:**
  - Publicados `docs/RM2K3_COMPATIBILITY_MATRIX.json` (`sgd.rm2k3_compatibility_matrix.v1`) e `docs/RM2K3_COMPATIBILITY_MATRIX.md` cobrindo os 19 recursos RM2K3 com separação explícita entre `VERIFIED_QA_FIXTURE`, `VERIFIED_MD_ONLY`, `VERIFIED_UNIT`, `PARTIAL` e lacunas `NOT_RUN` no `RPG_RT`.
  - Publicado `docs/PARSER_CONSOLIDATION_INVENTORY.md` mapeando o acoplamento `md-map → project-core`, a fragmentação de opcodes em `md-ir::lmu_events`, os campos ausentes na IR (`CommonEvent`, `MoveRoute`, `Terrain`, `Vehicle`, `System` completo) e definindo a próxima tarefa executável (**Consolidação do Parser Canônico — Fatia P1**).
- **Reconciliação do roadmap:** `MD08.00-A` atualizada para `DONE` em `docs/ROADMAP_CONSOLIDADO.md`, `Consolidação do parser` marcada como `READY` (próxima etapa) e seção histórica `PAL.02` marcada como `HISTÓRICO` preservando todos os registros anteriores.
- **Verificações:** `py_compile` de `md08_map_evidence_board.py`, validação JSON de `docs/RM2K3_COMPATIBILITY_MATRIX.json` e `git diff --check` passaram. Prancha atualizada e checkpoint publicados no Google Drive.

## 2026-12-28 — MD08 (Fechamento `sgd-maker06.md`: estabilidade 30/30 frames da UI de batalha, `MENU_WINDOW_TOP_TILE` e VRAM/DMA exatos) — DONE

- **Baseline de entrada:** `main@0e3c123` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-md08-hud-gui-rm2k3-20261228`).
- **Estabilidade definitiva da interface de batalha (P0):**
  - Causa raiz: `render_battle_ui()` redesenhava os 4 `draw_ui_box()` (~380 tiles) a cada tick do ATB (`battle.ui_dirty`), sobrescrevendo os textos antes de reescrevê-los.
  - Correção em `experiments/md08-real-rtp-graphics/src/main.c`: molduras e cabeçalhos estáticos movidos para `draw_battle_ui_frame()` (executado 1× em `enter_battle_scene()` com `VDP_setEnable(FALSE)`); `render_battle_ui()` atualiza apenas os textos dinâmicos in-place (`%-36.36s`, `%-7.7s`, etc.) e barras `draw_ui_bar()`.
  - Prova em 30 frames consecutivos extraídos de `gameplay.mp4` (`t=4.2s..5.2s`): `BATTLE_UI_STABILITY_30_FRAMES: count=30 min_white=4454 max_white=4454 zero_frames=0` (**zero flicker**).
- **Geometria do menu e reconciliação exata de VRAM/DMA (`md06_budget_report.json` `20fab1b2…`):**
  - Substituído `96` hardcoded por `MENU_WINDOW_TOP_TILE` (`12`) e `MENU_WINDOW_TOP_PX` (`96`).
  - Números exatos reconciliados com o JSON publicado: `map_storage_budget = 19.008 B` (`29,0%`); `explore_budget = 32.992 B` (`50,3%`, `32.544 B` livres, DMA `1.920 / 7.680 B`); `battle_budget = 54.944 B` (`83,8%`, `10.592 B` livres, DMA `7.040 / 7.680 B` = `91,7%`, margem `640 B/frame`).
- **Determinismo, validação e evidências finais:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica de 262.144 bytes SHA-256 `6cf5d37949a463b6f2aa1c4dfa603a027d62969c144ab54c1281887dc9ddaa22`.
  - Capturas BlastEm: exploração (`08555fa2…`), menu (`0957888c…`), batalha (`7c5a64ec…`), prancha 5 estágios (`ac05c71a…`), gameplay MP4 (`369c2777…`, `5.80 s`, áudio XGM2 `mean_volume=-24.1 dB`, `max_volume=-13.4 dB`).
  - `make test` C, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `git diff --check` passaram. Todos os artefatos atualizados in-place no Google Drive; gates gráficos do MD08 encerrados.

## 2026-12-28 — MD08 (Auditoria `sgd-maker05.md`: herói na batalha, cursor `→`, transição VBlank limpa, menu preservando cenário e exploração fiel ao RM2K3) — DONE

- **Baseline de entrada:** `main@26200e7` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-md08-battle-hud-fix-20261228`).
- **Correções em `experiments/md08-real-rtp-graphics/src/main.c` e `Makefile`:**
  - **Herói invertido na batalha (`append_battle_hero`):** removido `hflip = TRUE` indevido — o `BattleCharSet` do RM2K3 (`Man2 A.png`) já olha para a esquerda (de frente para os inimigos). Captura `battle.png` (`5b5dfcb5…`) confirma `Brian` olhando para a esquerda de frente para `Mantis`/`Horse`.
  - **Ícone de seleção do menu (`draw_system2_menu_cursor`):** `System2A (0,0)` aponta para a esquerda (`←`); aplicado `hflip = TRUE` + troca de colunas para apontar para a direita (`→`) sobre a opção selecionada (`menu.png` `0957888c…`).
  - **Exploração fiel ao RPG Maker 2003 (sem HUD fixo artificial):** removido o HUD permanente superior da exploração por padrão (`VDP_setWindowVPos(FALSE, 0)`), herdando o comportamento nativo do RM2K3 (status exibido no menu e na batalha); HUD de debug mantido apenas como opt-in `QA_SHOW_EXPLORE_HUD=1`.
  - **Transição VDP limpa e UI de batalha sem flicker:** `enter_battle_scene()` e `enter_explore_scene()` agora executam `SYS_doVBlankProcess(); VDP_setEnable(FALSE);` antes da carga de VRAM/planos/paletas e reabilitam o display só após tudo carregado, eliminando a corrupção de transição; removido `VDP_clearTextAreaBG` redundante em `render_battle_ui()`.
  - **Menu preservando objetos do cenário:** sprites cuja faixa Y está acima do menu (`screen_y + h <= 96`, como escada, livro vermelho e NPC) permanecem renderizados quando `menu_page != MENU_NONE`, eliminando o buraco escuro ao lado da lareira (`menu.png` `0957888c…`).
- **Fail-closed no modo estrito e reconciliação de VRAM:**
  - Removidos fallbacks silenciosos (`.unwrap_or([0, 0, 0])` e `.unwrap_or((1, 0))`) na seleção de banco OKLab de `event_tile_graphics` em `integrations/md-assets/src/bin/md06_compile.rs`.
  - Reconciliados os dois escopos de VRAM em `md06_budget_report.json`: `map_storage_budget.total_vram_bytes = 19.008 B` (29,0%, mapa + sprites do mapa) vs `explore_budget.total_vram_bytes = 32.096 B` (49,0%, cena completa incluindo UI/System2/fonte/WINDOW/SAT).
- **Determinismo, validação e evidências finais:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM byte-idêntica de 262.144 bytes SHA-256 `c00be6a9c7b31958f3fb54b31a0da8e2082d4d352cb01e0e544341486920c6f8`; relatório `20fab1b2…`.
  - Capturas BlastEm: exploração (`254fc59a…`), menu (`0957888c…`), batalha (`5b5dfcb5…`), prancha 5 estágios (`2e426e4a…`), gameplay MP4 com 4 direções + áudio XGM2 (`ec6a4030…`, `mean_volume=-24.1 dB`, `max_volume=-12.6 dB`).
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` em `md-assets`, `make test` C e `git diff --check` passaram. Todos os 8 artefatos canônicos (incluindo `budget-report.json`) atualizados no Google Drive.

## 2026-12-28 — MD08 / PAL.02 (Auditoria visual `sgd-maker04.md`: sprites 3×4, banco único 2×2 em OKLab, captura sem HUD `QA_HIDE_HUD=1`) — DONE

- **Baseline de entrada:** `main@a50166c` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-pal02-07af-fix-20261228`).
- **Auditoria estrutural de sprites 3×4 (`Actor4`, `Actor1`, `Object1`):**
  - Confirmado em `integrations/md-assets/src/sheets.rs` que `encode_sprite_rect_column_major` já emite tiles em ordem **column-major do VDP** (`for tx in 0..3 { for ty in 0..4 }`) e `extract_charset_frames_24x32` preserva as 4 direções (`0=Up, 1=Right, 2=Down, 3=Left`) × 3 padrões.
  - Teste sintético adicionado (`synthetic_3x4_sprite_orders_12_distinct_tiles_column_major_for_all_12_frames`) validando 12 tiles visualmente distintos em todos os 12 frames.
  - Auditoria pixel-a-pixel dos 3 CharSets compilados contra os PNGs originais do RTP: `Hero Actor4[0]` (`2970` px opacos, `lost_opaque=0`, `gained_opaque=0`), `Event0 Actor1[0]` (`translucent=true`, `1471` px esperados, `lost_opaque=0`, `gained_opaque=0`), `Event1 Object1[0]` (`2835` px opacos, `lost_opaque=0`, `gained_opaque=0`). O aspecto pontilhado do NPC próximo à lareira (`ev 11` em `(10,5)`) decorre do flag `translucent=true` do projeto RM2K3 (50% alpha no `rpg-rt-testplay.png`), aproximado por checkerboard 50% no VDP.
- **Bug real corrigido — banco único de paleta nos tile-events 2×2 (`md06_compile.rs`):**
  - `diary79` (livro vermelho em `(15,4)`) exibia cor verde porque `SPRITE_SIZE(2,2)` herdava quadrantes misturados sob `PAL1`. Corrigido para pontuar `PAL0` vs `PAL1` em OKLab sobre todos os pixels opacos do tile 16×16 original e remapear todos os 4 quadrantes coerentemente no banco vencedor: `md08_event_tile_palettes` passou de `1,1,1,1,1` para `1,1,1,1,0`, restaurando o livro em **vermelho** (`PAL0` `0x022C`) mantendo copas e escada em `PAL1`.
- **Auditoria cromática da parede lilás (`D11`):**
  - Originais RGB de `D11` em `Interior.png` incluem `rgb(187,173,200) → bgr9 0xaaa`; sob orçamento de 15 cores em `PAL0`, a competição entre lilases (`0x866`, `0xa88`, `0xcaa`) e tons claros do piso/tijolos (`0x8aa`, `0x8cc`) constitui perda inevitável do espaço BGR9 de 3 bits/canal (documentada sem criar algoritmo paralelo).
- **Captura equivalente sem HUD (`QA_HIDE_HUD=1`) e prioridade de texto:**
  - Adicionado `QA_HIDE_HUD ?= 0` no `Makefile` / `main.c` (`-DQA_HIDE_HUD`) para captura 100% sem HUD sobreposto (`exploration_nohud.png` `08555fa2…`), usada na prancha de 5 estágios (`comparison.png` `d272dfe4…`) contra `rpg-rt-testplay.png`.
  - Corrigido `VDP_setTextPriority(TRUE)` na exploração em `main.c` (no VDP do Mega Drive, sprites `priority=1` seguem acima de `WINDOW` por ordem fixa do hardware).
- **Determinismo e evidências finais:**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`): ROM padrão byte-idêntica de 262.144 bytes SHA-256 `d93c0f6883154417b06ef1d8c19b725005280ef2c54c46e1dd31d7769a7dce45`; ROM QA sem HUD (`QA_HIDE_HUD=1`) SHA-256 `50d9f054105d145cc635d11ec4308f9861e50327e0434298f367bff54e1125b0`.
  - Capturas BlastEm: exploração sem HUD (`08555fa2…`), exploração com HUD (`daa19458…`), menu (`16f62024…`), batalha (`12f83b0e…`), prancha 5 estágios (`d272dfe4…`), gameplay MP4 com movimento nas 4 direções + áudio XGM2 (`ae957b2b…`, `mean_volume=-24.1 dB`, `max_volume=-12.9 dB`).
- **Verificações:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` em `md-assets` (67 testes, incluindo teste sintético 3×4), `make test` C e `git diff --check` passaram. Evidências atualizadas no Google Drive.

## 2026-12-28 — PAL.02.08 (Consolidação da conciliação gráfica, reconciliação dos consumidores da VM e ativação padrão PAL.02) — DONE

- **Baseline de entrada:** `main@bf0aad9` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-pal02-08-20261228`), após auditoria `sgd-maker03.md`.
- **Reconciliação técnica dos 7 opcodes estendidos (consumidores reais vs escopo parcial explícito):**
  - **Consumidores reais conectados em `main.c` / VDP:**
    - `OP_SET_MENU_ACCESS` (`0x76`): `BUTTON_B` em `SCENE_EXPLORE` agora respeita `vm.menu_allowed` e toca `BSFX_ERROR` quando bloqueado.
    - `OP_INPUT_NUMBER` (`0x72`): `render_dialog_window()` renderiza prompt interativo `INPUT NUMBER (N DIGITS)` / `VALUE: ...` no plano `WINDOW` enquanto `vm.state == VM_STATE_WAIT_INPUT_NUMBER`.
    - `OP_SET_FACE` (`0x71`): `render_dialog_window()` exibe cabeçalho `[FaceName #idx]` na janela de diálogo quando configurado (portraits 48×48 gráficos seguem fora do orçamento VRAM desta etapa).
    - `OP_TINT_SCREEN` (`0x73`): `apply_explore_screen_tint()` aplica escala BGR9 real via `vm_apply_bgr9_tint()` sobre `PAL0..PAL2` em CRAM quando `vm.tint_dirty == 1`, restaurando as paletas base em `(100,100,100)` (coberto por teste unitário em `event_vm_menu_test.c`).
  - **Escopo parcial explicitamente documentado (sem declarar paridade total RM2K3):**
    - `OP_PICTURE_OP` (`0x74`): mantém estado `active_picture_id`/`x`/`y` e executa espera cooperativa de frames em `MovePicture`, sem renderização de Picture PNG em VDP.
    - `OP_MOVE_EVENT` (`0x75`): registra alvo e `step_count`, sem execução do MoveRoute completo do RM2K3.
    - `OP_CALL_COMMON_EVENT` (`0x77`): registra `common_event_id`, sem tabela de CommonEvents compilada em MD04.
- **Reconciliação documental e ativação padrão da PAL.02:**
  - `PAL.02.07-A` atualizada para `DONE` em `docs/ROADMAP_CONSOLIDADO.md`.
  - Regressão `PAL.01` vs `PAL.02` confirmada em `Map0002` (`unsupported=0`, `trace_diags=0`, `vram=19008`, `vram_fits=true`) e `Map0003` (`unsupported=0`, `trace_diags=0`, `vram=16096`, `vram_fits=true`).
  - **`MD08_SCENE_PALETTE_V2 ?= 1` ativado por padrão** em `experiments/md08-real-rtp-graphics/Makefile`; fallback `PAL.01` preservado em `MD08_SCENE_PALETTE_V2=0` e verificado via `make palette-audit` (`patterns=32`, `source_pixels=47872`, `reconstruction_mismatches=0`).
- **Determinismo e evidências da ROM consolidada (`PAL.02` padrão, modo estrito):**
  - Duas builds limpas independentes (`make clean && make QA_AUTODEMO=0`) produziram ROM byte-idêntica de 262.144 bytes SHA-256 `a2a73191a34b017ca49294bfcbf076f8ec12332f03850462581253527e4f57b1`; header `3cefa743c4052e26fcfffaf2dec6d8fa6480feea559359752d1235f2f0e03e58`; relatório `20fab1b2ab334e4a5c6a695502902bdc905ecbca732f9b96f5694e2374fd1e94`.
  - Capturas BlastEm da ROM consolidada: exploração (`7bd01ce7…`), menu limpo (`5e1a8a3a…`), batalha (`817b7034…`), prancha 5 estágios 2000×1670 (`6db5fda7…`).
- **Verificações:** `make palette-audit`, `make test` C (com teste BGR9 tint), `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `git diff --check` passaram. Evidências atualizadas in-place no Google Drive; **`PAL.02.08` concluída (`DONE`)**, encerrando a fase de conciliação gráfica para retorno ao roadmap MD08.

## 2026-12-28 — PAL.02.07-F (fechamento dos 4 gates técnicos e homologação estrita) — PASS

- **Baseline de entrada:** `main@162ccbe` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-pal02-07f-close-20261228`). PAL.02 permanece opt-in (`MD08_SCENE_PALETTE_V2=1`) até `PAL.02.08`.
- **Gate 1 — Compilação estrita sem `OP_NOP` diagnóstico (`MD08_EVENT_SKIP_UNSUPPORTED=0`):**
  - Implementados os 7 opcodes restantes em `md-ir`, `md-event` e VM C (`event_vm.h`/`event_vm.c`): `OP_SET_FACE` (`0x71`, `10130`), `OP_INPUT_NUMBER` (`0x72`, `10150` + `VM_STATE_WAIT_INPUT_NUMBER`), `OP_TINT_SCREEN` (`0x73`, `11030`), `OP_PICTURE_OP` (`0x74`, `11110/11120/11130`), `OP_MOVE_EVENT` (`0x75`, `11330`), `OP_SET_MENU_ACCESS` (`0x76`, `11960`) e `OP_CALL_COMMON_EVENT` (`0x77`, `12330`).
  - Adicionado `compile_events_with_transfer_targets` em `md-event` e conectado em `md06_compile.rs` para validar destinos `TransferPlayer` (`10810`) contra todos os mapas do projeto (`Map0001`/`Map0002`/`Map0003`) mantendo fail-closed para coordenadas fora dos limites.
  - Compilação **100% estrita** (sem `--event-skip-unsupported`): `Map0002` `unsupported_event_command_count = 0` (86 → 26 → 0); `Map0003` `unsupported_event_command_count = 0` (6 → 0).
- **Gate 2 — Persistência de SRAM após cold boot no BlastEm:**
  - Sessão 1 (container 1): `SAVE SRAM` gravou Slot 1 (`SAVED SLOT 1 (SEQ #1)`, `sram-session1-saved.png` `96e44938...`); encerramento limpo via `xdotool windowclose` gravou `save.sram` em disco (`32.768` bytes, SHA-256 `4a7864e0536f950f9e90532ed7ba366d56ee7362cf036a2eb1dcc745b1f09331`).
  - Sessão 2 (novo container — cold boot completo): BlastEm reportou `Loaded SRAM from .../save.sram` e `LOAD SRAM` exibiu **`LOADED SLOT 1 (LV1 50G)`** (`sram-session2-loaded.png` `6fe7320f...`).
- **Gate 3 — Captura de áudio XGM2 audível no BlastEm:**
  - Causa do `-91.0 dB` anterior identificada: isolamento do monitor PipeWire no container Docker (sink padrão Bluetooth). Captura PCM direta via `SDL_AUDIODRIVER=disk` (48 kHz stereo `s16le`) + canais YM-2612 via `blastem -y` comprovou áudio real ativo: `mean_volume = -24.1 dB`, `max_volume = -13.5 dB` (FM canais 0–2 `-23.7/-29.4/-29.6 dB`; DAC/SFX canal 5 `-36.1 dB`, pico `-19.1 dB`).
  - Vídeo MP4 final (`blastem-strict-gameplay.mp4`, 640×480 30 fps H.264 + AAC 48 kHz stereo, `5.93 s`, SHA-256 `ed201b6e...`): `mean_volume = -24.1 dB`, `max_volume = -13.4 dB`.
- **Determinismo e evidências da ROM estrita:**
  - Duas builds limpas independentes (`QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=0`) geraram ROM byte-idêntica de 262.144 bytes SHA-256 `2b252765772954c52a09ca2e86bd90e9f6aeebf5edbd20cec82e91afab8f800e`; header `3cefa743c4052e26fcfffaf2dec6d8fa6480feea559359752d1235f2f0e03e58`; relatório `20fab1b2ab334e4a5c6a695502902bdc905ecbca732f9b96f5694e2374fd1e94`.
  - Capturas BlastEm da ROM estrita: exploração (`04127fd4...`), menu limpo sem sobreposição (`7f0b61f0...`), batalha `Grassland 2` (`46d9ce6c...`), prancha 5 estágios 2000×1670 (`436ab44a...`).
- **Verificações:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `clippy`+`test` nos 7 crates MD, `make -C experiments/md08-real-rtp-graphics test` (C: layout, battle FSM, event VM com testes para os 7 opcodes novos) e `git diff --check` passaram.
- **Gate 4 — Google Drive:** os 8 artefatos canônicos na pasta `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF` atualizados in-place. `PAL.02.07-F` encerrado como `PASS`, liberando `PAL.02.08`.

- **Follow-up menu, batalha e ROM final (`abe5cf1c…`):** `main.c` agora oculta os sprites do mapa enquanto `menu_page != MENU_NONE`, eliminando a sobreposição de copas `AbovePlayer` sobre o plano `WINDOW`. Duas builds limpas independentes geraram ROM idêntica SHA-256 `abe5cf1cbf9f398050ec072b205e45c679b0b3a8386a141ba436f28c68bd1a62` (header `6a146f8a…`, relatório `f72a0802…`). Capturas no BlastEm confirmaram menu limpo (`blastem-abe5cf1c-save.png` `1123b6c9…`), batalha ao vivo (`blastem-abe5cf1c-battle-live.png` `dced3a47…`, Horse + 2 Mantis, Brian, Grassland, 60.3 fps) e `make test` C aprovado. Gates ainda abertos: `26` opcodes em `OP_NOP` diagnóstico, persistência SRAM cold boot no BlastEm (`SLOT 1 IS EMPTY!`), MP4 de áudio XGM2 audível e cota `403 RATE_LIMIT_EXCEEDED` no Google Drive.

## 2026-12-28 — PAL.02.07-F (auditoria e gates funcionais): Map0002/Map0003, opcodes estritos e Test Play — IN_PROGRESS

- **Baseline de entrada:** `main@668276f` (`feat/md08-pal02-actor-graphics-selection`), locks `megadrive` e `shared-architecture` (`agy-pal02-07f-20261228`).
- **Esclarecimento sobre copas das árvores (`PAL.02.07-A/F`):** inspeção direta em `ChipSet/Interior.png` confirma que `idx=2` `(320,128)`, `idx=4` `(352,128)` e `idx=5` `(368,128)` não são 100% transparentes (possuem 94–105 pixels índice `0` e 151–162 pixels opacos das copas). Portanto, `ev 3..10, 12..15` (`AbovePlayer`) são corretamente renderizados.
- **Auditoria dos 86 opcodes não suportados:** reduzidos para **26** em `Map0002` com implementação real (sem `OP_NOP` diagnóstico): `44` `Comment` (`12410`/`22410`) ignorados no compilador, `15` `Label`/`JumpToLabel` (`12110`/`12120` → `OP_JUMP`), e `1` `EraseEvent` (`12320` → `OP_ERASE_EVENT` em `md-ir`, `md-event` e `event_vm.c`). Restam **26** ocorrências (`10130`, `10150`, `11030`, `11110/11120/11130`, `11960`, `12330` e `10810` para `map_id=1,3`), que seguem rejeitadas no modo estrito.
- **Comparação PAL.01 vs PAL.02 em Map0002 e Map0003:**
  - `Map0002` (`Interior`): `v2_dist` `34.829` vs `baseline_dist` `112.555` (−69,1%); ΔOKLab `27→22` (médio), `124→95` (p95), `262→204` (máx); `coherence_ppm = 982_436` (71 grupos); `trace_diags = 0`; `total_vram_bytes = 19.008` (`vram_fits = true`).
  - `Map0003` (`World`): `v2_dist` `44.050` vs `baseline_dist` `1.003.916` (−95,6%); ΔOKLab `34→24` (médio), `178→113` (p95), `240→204` (máx); `coherence_ppm = 943_485` (11 grupos); `trace_diags = 0`; `total_vram_bytes = 16.096` (`vram_fits = true`); `unsupported_event_commands = 6`.
- **Determinismo e evidências:** duas builds limpas independentes (`QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=1`) geraram ROMs idênticas SHA-256 `b4cb58de7b12277944586878c5e955263971ef4c40b2834fbf6a189cf8051def`, header `6a146f8a3c8cc2ae6be51950fa0332e6e044e3c5b7e9f1154f8d546bd9df3b24`, relatório `f72a08022fc62c0790d2102e70937d3e2c2ffdc03953a4eb527a268789df21b1`. Prancha 5 estágios `8e13bffb084d19b2a7c08ceb85d81e5514e8015589d53cebf51a1650a14ad04d`.
- **Test Play ao vivo no BlastEm (Xvfb + openbox, 60.2–61.2 fps):** movimento D-pad (`blastem-b4cb58de-02-move.png` `9a9bf7b3...`), abertura de menu e `SAVE SRAM` na mesma sessão (`03-save.png` `8b73a9c3...`, `SAVED SLOT 1 (SEQ #1)`) validados.
- **Gates abertos (impedem `PASS` de `PAL.02.07-F` e mantêm PAL.02 opt-in):**
  1. `26` comandos em `Map0002` (`6` em `Map0003`) seguem dependendo de `--event-skip-unsupported` (`OP_NOP` diagnóstico);
  2. Persistência SRAM após cold boot em disco falhou no BlastEm (`07-coldload-sram.png` `dda7f1e1...`: `SLOT 1 IS EMPTY!`) porque `src/boot/rom_head.c` não declara SRAM (`RA` em `0x1B0`);
  3. Sprites `AbovePlayer` (`vdp_priority=1`) sobrepõem o plano `WINDOW` quando o menu está aberto;
  4. Áudio XGM2 audível (rodado com `SDL_AUDIODRIVER=dummy`) e batalha ao vivo desta revisão não têm captura MP4 nova; HUD superior diferencia a captura BlastEm da `rpg-rt-testplay.png`.
- **Verificações:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (391 aprovados, 7 ignorados), `make test` C e `clippy`+`test` nos 7 crates MD (`md-ir` 21, `md-assets` 66, `md-gfx` 15, `md-map` 23, `md-event` 25, `md-battle` 10, `md-audio` 4) passaram.

## 2026-12-28 — PAL.02.07-A..E: tile-events, direção inicial, continuidade de grupos, registro OKLab e orçamento VRAM — IN_PROGRESS

- **Baseline de entrada:** `main@6e862bc` (`feat/md08-pal02-actor-graphics-selection`, worktree `/home/joaofagner/workfolder/sgd-maker-md08-pal02-actor-selection`), locks `megadrive` e `shared-architecture` adquiridos (`agy-pal02-seq-20261228`).
- **PAL.02.07-A (conciliação estrutural):**
  - Captura inicial da ROM `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d` no BlastEm (`c0b62a6d1bbe4f8fa245b71546458558ad545e93c7831e135861042d35c67a2a`) confirmou a porta (`Object1`) e o NPC (`Actor1`), mas expôs duas divergências estruturais contra `rpg-rt-testplay.png`: eventos baseados em tile do ChipSet (`character_name == ""` e `character_index > 0`, como `ev 18` `Basement` `idx=46` escada em `(12,4)`, `ev 1` `DIARY` `idx=79` livro em `(15,4)` e `ev 3..10, 12..15` copas de árvore `AbovePlayer`) eram ignorados por `md-event`, e `main.c` inicializava `facing_dir = 1` (Right) em vez de `2` (Down).
  - Implementado `compile_events_with_options` e `Md04EventTileGraphicSpec` em `md-event`, coleta de `extra_upper_tile_indices` em `md-assets::scene_palette` + `md06_compile`, `event_tile_sprite_resolve` em `event_sprite.c/h`, renderização `SPRITE_SIZE(2, 2)` com paleta `PAL0`/`PAL1` e `facing_dir = 2` em `main.c`. Captura intermediária (`511238f7…`, PNG `83f4cf8a…`) confirmou escada, livro, copas de árvore e herói olhando para baixo.
- **PAL.02.07-B/C/D/E (agrupamento, registro OKLab, seleção de candidatas e orçamento físico):**
  - `md-gfx::scene_palette` recebeu `SceneGraphicGroupId` + `evaluate_group_continuity` (B), `bgr9_to_oklab` / `oklab_distance_sq` + `SharedColorRegistry` + `evaluate_oklab_error` (C), e `plan_scene_palettes_v3_candidates` avaliando `baseline_protected`, `free_bgr9_frequency` e `oklab_group_continuity` (D).
  - Na cena real de exploração (`Map0002`, 71 grupos, 131 cores BGR9 únicas, 20 pares equivalentes, 104 detalhes minoritários), `oklab_group_continuity` venceu deterministicamente: `mean_oklab_delta_x1000` caiu de `27` (`baseline_protected`) para `22` (−18,5%), `p95` de `124` para `95` (−23,4%), `max` de `262` para `204` (−22,1%), com `coherence_ppm = 982_436`.
  - `md06_compile` corrigiu `map_storage_budget.sprite_vram_bytes` (antes `0`, depois erro de escala bytes×32 detectado e corrigido para tiles): `sprite_vram_bytes = 1792` (56 tiles), `total_vram_bytes = 19008 <= 65536` (`vram_fits = true`).
- **Determinismo e evidências:** duas builds limpas independentes (`QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=1`) em cópia QA descartável geraram ROMs idênticas de 262.144 bytes SHA-256 `6574de3219e6d56a19a08140beece67dd71c8b3d79fcf149ab9ba5499e86b52e`; header `c5ce6f25ce3364916cc8853509011ad89e0095b7104edcd3aec5eb0a5e738caf`; relatório `644c8e67e2d12a4dab7679c7db3aeffeabd0c6c3bc131cff0ef31a51d7491366`. Captura BlastEm `blastem-6574de32.png` SHA-256 `cdec2118702fc93ada744e41ed0925ee5dd600e91fcbe94a5f7c5eb3cbc0c2d5`; prancha 5 estágios `md08-map-five-stage-pal02-07e.png` SHA-256 `b559a031a590f3dc3b2cdcca002ffa3a72636e47e59edd9aeda04287aa463ce`.
- **Verificações:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (391 aprovados, 7 ignorados), `make -C experiments/md08-real-rtp-graphics test`, `git diff --check`, e `clippy` + `test` nos 7 crates MD (`md-ir` 21, `md-assets` 66, `md-gfx` 15, `md-map` 23, `md-event` 25, `md-battle` 10, `md-audio` 4) passaram.
- **Limites/pendências:** PAL.02 permanece opt-in (`MD08_SCENE_PALETTE_V2=1`) e `IN_PROGRESS`; 86 comandos de evento sem implementação estrita seguem `OP_NOP` diagnóstico em `--event-skip-unsupported`; falta fechamento formal de `PAL.02.07-F` (homologação de gameplay/áudio/batalha/SRAM completa) e `PAL.02.08` antes de ativar PAL.02 por padrão.

## 2026-12-22 — PAL.02.07-A (parcial): importação/seleção do sprite líder — IN_PROGRESS

- Root cause verificada: Project Core já expõe `character_index`, mas `IrActor` o descartava; `md06_compile` fixava `Actor1` slot 0 como herói. `integrations/md-ir` agora preserva o campo opcional em IR 1.4 (compatível com JSON antigo), e o compilador resolve o primeiro ator da party pelo seu ID/charset/slot reais, sem fallback silencioso. A seleção recusa ID ausente, nome inválido/path-like, índice ausente e slot fora de `0..8`.
- RED→GREEN: `actor_record_preserves_map_charset_index` falhou antes do campo; os testes `project_exploration::*` verificam charset/slot, metadata ausente, índice inválido e nome com componente de caminho. O teste path-like foi observado falhando sem validação e passando após a correção.
- Build estrito (`--require-real-assets`) na cópia QA leu Map0002 “Brian's House”, 20×15, início (10,6), ator 1 → `Actor4`, slot 0. V3 reportou 5 assets de exploração, 759/759 atribuições `[241,93,288,137]`, sem diagnósticos; batalha 7 assets, 1.283/1.283 `[800,144,202,137]`, sem diagnósticos. BGR9 é proxy; há tiles lossy.
- Duas builds limpas por modo: PAL.01 comparativa, ROM 262.144 bytes SHA `13428148fed892546d14ef346a64e0d32c763fc0e36792e5ece6cbfce9052a8d` (repetida); PAL.02 opt-in, ROM 262.144 bytes SHA `842f7fa387fa0707cdd243f46315697e35d107bd08e5af9dae4cd5730c0a2d82` (repetida). Headers: PAL.01 `46dc53452372572341a40a1c7e0f43f892404267130e21d380e07f863a22b4fe`, PAL.02 `c53f077a8e7bc3077d22a7476bd4f6f5f48a0d0f8bf218a53f44a7ff8a26ee0e`; relatórios: `9eb3b0c7512db3fc5c5c2665d08e2e72a11988dd9b7c313a1678604fd584d792` e `1ea174df4c28b4197b21acd3f6c09bdf856086ce35c42c8dc1fee5da8d6b3c2a`.
- `make -C experiments/md08-real-rtp-graphics test` passou (layout de batalha e FSM). Capturas limpas BlastEm PAL.01/PAL.02: `b1bb04145a04940bfbf99add7bf2a2204fd5b1fc29419f9ddbb046da724302aa` e `2f8949653421399607fff1dbb55862e7be46cd42662b75907d2ea2c659c51043`; prancha PAL.01/PAL.02/RPG_RT `5819479bcd3b9dc1e741c0f3b188da3e65b736f619c4546c93d9554ee90489cd`. A seleção do ator foi corrigida, mas a comparação ainda mostra dois sprites no runtime contra três na referência, porta inferior ausente e HUD adicional. O codegen de eventos descarta `graphic_name` e o runtime usa um sprite NPC fixo; a porta pode ser tile ou evento e sua origem exata segue não resolvida.
- Validação: `cargo fmt --all -- --check`, Clippy e testes do workspace raiz passaram; Clippy/testes passaram nos sete manifests MD (`md-ir` 18, `md-assets` 50, `md-battle` 10, `md-event` 13, `md-map` 23, `md-gfx` 14, `md-audio` 4). `cargo fmt --manifest-path` passa em md-ir/md-battle/md-event/md-audio e acusa diferenças preexistentes em md-assets/md-map/md-gfx; a nova `project_exploration.rs` passa `rustfmt --edition 2024 --check`. PAL.02 e a comparação RPG_RT continuam `IN_PROGRESS`.
- Publicação: commit `46f008a0a15af60b5738976b3acea87f10d91323` e follow-up documental `4f112deae09e06ddde489c4605b99396a41d9901` chegaram a `main`; `git ls-remote` confirmou o SHA do follow-up. O push HTTPS inicial não tinha credencial disponível; o push SSH foi bem-sucedido. O `md08-Map0002.emu` do checkout principal permaneceu intacto; locks mantidos para as próximas tarefas.

O anexo foi reconciliado no roadmap como subetapas A–F e PAL.02.08 dentro de PAL.02; esta alteração fecha apenas a seleção do sprite líder, não a auditoria estrutural inteira nem a homologação visual.

## 2026-12-21 — PAL.01 desempate conservador de rampas — IN_PROGRESS

- Analisado o anexo sobre paredes e rampas. O pipeline já ponderava luminância no remapeamento e frequência, bordas e tiles-fonte 8×8 na seleção; a paleta continua global por ChipSet, então materiais com cores minoritárias ainda podem competir entre si.
- Adicionado suporte de pares cromáticos suaves como último desempate, depois do score primário e da frequência. O teste sintético garante que uma rampa de dois níveis permanece selecionável quando as cores concorrentes têm frequência, contraste e suporte espacial equivalentes.
- Tentativa mais agressiva foi avaliada e descartada: somar todas as ocorrências da rampa ao score fez D1 cair de 3 para 2 cores e D2 para 2. A versão conservadora passou na auditoria real do Map0002 (ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`): D1/D2/D5/D11 preservaram contagens e métricas da baseline; paleta/Header, JSON e prancha mantiveram hashes `0e80af45…fad32`, `db52077d…01fa4c` e `24fb9264…39707`. Reconstrução: 0 divergências em 47.872 pixels. O desempate não alterou os pixels desta cena.
- Verificações: `cargo test --manifest-path integrations/md-assets/Cargo.toml optimizer::tests::local_contrast_quantizer` passou (4 testes); `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings` e `TMPDIR=/dev/shm cargo test --workspace` passaram. `py_compile` e a auditoria real da Map0002 também passaram.
- Limite: melhoria do critério de desempate, sem ganho visual mensurável no mapa homologado. PAL.02 continua sendo o próximo passo para contexto real de cena/tile; a parede permanece sem homologação visual completa.

## 2026-12-21 — PAL.01 remapeamento de rampa ponderado — IN_PROGRESS

- Analisado o novo anexo e mantida Map0002 Brian's House como amostra controlada. Uma seleção gulosa global foi testada e descartada por reduzir D1 de 3 cores efetivas para 2; a seleção de paleta validada ficou intacta.
- O remapeamento BGR9 agora inclui 2× o quadrado da diferença de luminância, além da distância RGB de 3 bits. Isso favorece continuidade das rampas sem identificar materiais por nome nem alterar paletas de assets originais.
- `make palette-audit` com `--require-real-assets`: 32 padrões/47.872 pixels, zero divergências. D1 continua 3/3 e D5 8/9. D2: perda média de contraste adjacente 27,8%→10,4%; D11: tons efetivos 4→5, perda média de contraste −35,2%→−4,7% e alteração de amplitude −48,3%→−11,4%. São médias por padrão, não prova de paridade visual.
- Header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`; ChipSet original SHA permanece `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. A reconstrução dos tiles/atributos manteve 0 divergências.
- O relatório identifica melhorias cromáticas e limitações composicionais independentes: árvores, porta e HUD não são atribuídas à quantização sem evidência. A seleção continua global por ChipSet, com alocação por tile/cena pendente para PAL.02.
- Alteração Rust e evidência commitadas em `b7fb16e9f0913a96d8fb3f7b5d3b96b782cf77e1`; push via SSH concluído e `git ls-remote` confirmou o mesmo SHA. A ROM/captura da revisão ainda não foi regenerada.

## 2026-12-21 — PAL.01 suporte espacial por tile-fonte — IN_PROGRESS

- A reserva de luminância antes do ranking foi removida após a auditoria mostrar colapso de D1 para uma cor. O ranking atual é `freq + 2×exposição a borda + 24×número de tiles-fonte 8×8 distintos`; depois, níveis BGR9 ausentes só entram por substituição de nível duplicado.
- Teste sintético de cor minoritária repetida em oito tiles passou. `cargo fmt --all -- --check`, Clippy workspace, `cargo test --workspace` (passou, dois testes ignorados por depender de fixture local) e `py_compile` das ferramentas passaram.
- `make palette-audit` com fixture real e `--require-real-assets`: 32 padrões, 47.872 pixels, zero divergências. ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header SHA `513efd92feecbf7095fe439d1ccbaf78bb0f633ab2d48b135a64b341352d6108`. D1 3/3 cores, D5 8/9; D2 e D11 ainda perdem cores.
- Duas builds limpas independentes, `QA_AUTODEMO=0`, produziram ROM idêntica de 262.144 bytes, SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`, `EXTRA_FLAGS` vazio. BlastEm/Xvfb abriu essa ROM e capturou Map0002 em 800×600, SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`. A prancha atual de cinco estágios e comparação RPG_RT/BlastEm (2000×1670) tem SHA `17cb99a142d853283ca1f7481282943f10b7074b3d8c06455de2bb0dabd243ae`; atlas autotile 1584×1360 SHA `c893bf5afe6c8218fdea12e8924db75ede7a2684a0b2b72eb8feab07edd03756`, 8192/8192 pixels iguais. A cena continua com diferenças visíveis de composição/UI; não declarar paridade nem PASS global.

## 2026-12-21 — PAL.01 refinamento de rampas e contraste local — IN_PROGRESS

- Após auditar o fluxo e medir o ChipSet `Interior` real (SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`), confirmado que a seleção anterior era global por frequência e o remapeamento usava distância RGB quadrática. A saída de `md06_compile` quantiza o ChipSet antes de formar os tiles da cena.
- `quantize_to_md_palette15_local_contrast` mantém índice zero transparente, representa cada nível de luminância BGR9 presente (0–7), acrescenta peso determinístico à frequência de cores em bordas locais e inclui luminância na distância de remapeamento. Continua com uma paleta global por imagem; sem OKLab como objetivo de seleção, agrupamento por tile/cena, allocator dinâmico ou dithering.
- Medição em 96×64 pixels opacos usados pela folha inferior: erro quadrático médio BGR9 por canal caiu de 0,413 para 0,347; erro absoluto médio da diferença de luminância entre vizinhos caiu de 0,247 para 0,092. Tiles de parede e piso medidos não regrediram; um tile do tapete (índice 3) aumentou MSE de 0,734 para 0,906, custo local documentado. Estes números medem quantização, separados da reconstrução.
- A prancha do compilador agora deriva estágios 3 e 4 da mesma paleta e imagem de ChipSet quantizados usados pela produção. Para a folha 96×64, estágio 3 e preview de tiles 8×8 (estágio 4) são pixel-idênticos; esse teste valida reconstrução, não equivalência ao RPG_RT.
- Testes adicionados para rampas, transparência, determinismo, dimensões e seleção dos níveis. Passaram `cargo fmt --all -- --check`, Clippy do workspace, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml`, testes layout/FSM C e `git diff --check`. Duas builds limpas independentes `clean` + `all QA_AUTODEMO=0`, com `--require-real-assets`, emitiram ROMs idênticas de 262144 bytes, SHA-256 `73efd482b3f02eb2cfb00a7937c1e94eeefbcb5fe249977113103fe6cfcba28a`; `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`.
- A tentativa adicional de captura isolada do BlastEm em Xvfb produziu tela preta (SDL/OpenGL sem render visível nesta sessão), portanto foi descartada e não é evidência de runtime. O build comprova integração no header/ROM e determinismo, não visualização real do quantizador em BlastEm. A comparação visual equivalente e a captura ligada à nova ROM continuam pendentes.
- A próxima alteração arquitetural mínima permanece PAL.02: contrato versionado de pedidos por cena/tile 8×8, sem codificar categorias em bancos. A seleção global atual ainda pode sacrificar cores específicas de um tile e o ganho agregado não garante que toda família material melhore.

## 2026-12-21 — PAL.01 auditoria do Palette Compiler — BASELINE HOMOLOGADO

- Adicionada a integração `make -C experiments/md08-real-rtp-graphics palette-audit`, que gera JSON e prancha a partir dos assets reais compilados em Map0002; valida SHA-256 do ChipSet e do header. Relatório: 32 padrões D1/D2/D5/D11, 187 células, 47.872 pixels opacos, 748 quadrantes 8×8 e zero divergências de reconstrução nos dados compilados.
- Confirmado no consumidor real: quantização do ChipSet inteiro antes da composição da cena, seleção global dos 15 códigos BGR9 mais frequentes, desempate pelo código e vizinho euclidiano quadrático sem peso em R/G/B de 3 bits. O compilador genérico `md-gfx::compile_palettes` opera por imagem, sem agrupamento por tile/cena. `md-map::TilesetInput` fornece um só `palette_id`; os quadrantes do mapa ficam no banco 0. `TileRef` genérico preserva seleção por tile através da deduplicação, comprovado por teste.
- O ChipSet indexado tem 256 entradas, sem `tRNS`; a importação RM2K3 reserva índice 0 para transparência. Roundtrip BGR9→RGB8→BGR9 exato para 512 códigos CRAM e a paleta exportada coincide com `md08_explore_pal0`. A perda medida ocorre na quantização/seleção anterior, não na reconstrução dos valores de CRAM. Métricas, frequências e perdas detalhadas estão em `docs/PAL01_PALETTE_AUDIT.md` e no JSON.
- Para D1: 3 cores BGR9 observadas, média ΔOKLab×100 3,08, nenhuma cor descartada, amplitude Y +3,0%. D2: 5 cores, 4,98, 2 cores/11.993 pixels afetados, Y +18,9%…+33,5%. D5: 9 cores, 5,54, 2/367, Y +9,3%…+17,1%. D11: 6 cores, 6,57, 4/5.466, Y −134,0%…+47,9%. OKLab é métrica de auditoria, não algoritmo de quantização.
- Testes focais passaram: `python3 -m py_compile .../pal01_palette_audit.py`; `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-gfx/Cargo.toml` (6); `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` (11). `make palette-audit` integrado com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm` passou e regenerou a auditoria com os mesmos hashes/contagens. `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings` e `TMPDIR=/dev/shm cargo test --workspace` passaram (83 testes, 1 ignorado em QA MCP; outros pacotes passaram).
- PAL.01 não implementa allocator dinâmico, OKLab quantizer, dithering, ciclos de cor, Shadow & Highlight ou agendamento H-Blank. Próxima alteração mínima proposta para PAL.02: contrato versionado de pedidos de paleta por cena e tile 8×8, com transparência, prioridade, banco atribuído e diagnóstico. Estado global de MD08.01 segue `IN_PROGRESS`; água e paridade completa continuam pendentes.

# Diário de desenvolvimento


---
## 2026-12-20 — P0 Auditoria arquitetural e continuidade multiagente — DONE
## 2026-12-17 — R10.08-B2: Fechamento de `Weapon` + `Shield`, `Armor`, `Helmet`, `Accessory` — PASS

---
## 2026-12-22 — PAL.02 multiasset, QA e comparação da ROM candidata — IN_PROGRESS

- Revisão de código: `2fd2ce47fc1f259b28b5fe2818b79ee79fe6bace` (`fix(md-assets): preserve shared scene palette baselines`). O modo PAL.02 continua opt-in; o caminho padrão PAL.01 não foi alterado.
- A execução estrita `md06_compile --require-real-assets --scene-palette-v2` usou Map0002 `Brian's House` (20×15, início 10,6) e RTP instalado. O request de exploração planejou/aplicou 759/759 tiles nos bancos `[241,93,288,137]`; batalha, 1.283/1.283 nos bancos `[800,144,202,137]`; diagnósticos v3 vazios.
- Duas builds limpas independentes de `2fd2ce4`, com `QA_AUTODEMO=0` e `MD08_SCENE_PALETTE_V2=1`, produziram ROMs de 262.144 bytes com SHA-256 idêntico `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`. Header SHA-256 `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório SHA-256 `d99ba60381f4f8547b34d61f88019828493fbeee37f646c293180f0ddd596c30`.
- Métricas BGR9 ponderadas por grupo (baseline → plano; delta plano−baseline): exploração `Interior` 111.124→65.127 (−45.997), `Actor1` 4.491.825→1.130.670 (−3.361.155), `System` 7.905→7.905 (0), `System2A` 1.038.000→1.038.000 (0); batalha `Man2 A` 486.540→486.540 (0), `Man2 B` 202.215→202.215 (0), `Horse` 310.200→204.380 (−105.820), `Mantis` 610.060→284.460 (−325.600), `Grassland` 2.735.600→1.576.400 (−1.159.200), `System` 7.905→7.905 (0) e `System2A` 1.038.000→1.038.000 (0). Nenhum grupo regrediu nesta métrica; permanecem tiles lossy e a distância não é OKLab nem prova perceptual.
- O screenshot BlastEm da ROM `466b09c5…39dcf8c`, 800×600, está em `/home/joaofagner/.cache/sgd-maker/md08-pal02-qa-20261222/pal02-candidate-blastem.png` (SHA-256 `8af6718652e2bf8f6d5c6ad613d568a0d4436b797a7d5ed1ee5a1b4701dba371`). A captura RPG_RT do mesmo fixture/Map0002 está em `rpg-rt-testplay.png` (SHA-256 `79d7db01c6b270ed9c722c6d5ece7bdd76e73f74fb723d622b7357ffed174b7f`); a prancha `map0002-equivalent-viewport-comparison.png` (1300×486, SHA-256 `8a33baadcc90d705642161bd8c7a67c44962b2eadf0c868d54b5ca67984519a4`) é diagnóstica. Escala, composição de personagens e HUD diferem; não há paridade homologada.
- Verificações no worktree isolado de integração (base `main@fcc2a371`, feature `1d9121d`): `cargo fmt --all -- --check`, Clippy e `cargo test --workspace` passaram. Workspaces MD também passaram: `md-ir` 17, `md-assets` 47, `md-gfx` 14, `md-map` 23, `md-event` 13, `md-battle` 10, `md-audio` 4; Clippy all-targets passou em todos. `make assets` com fixture QA isolada/RTP e `make test` C passaram. O check de formatação separado dos crates `md-assets` e `md-map` segue falhando em trechos preexistentes; não apliquei formatação ampla. `git diff --check` e `git diff --cached --check` passaram após a atualização documental final, antes do commit.
- Conciliação de integração: foram preservadas as APIs mais recentes do Project Core em `main`; `TroopMemberInfo` manteve o ID numérico e recebeu apenas visibilidade/traits necessários ao snapshot. O teste da IR deixou de supor que a fixture LDB inteira contém só cinco itens; os cinco slots continuam verificados individualmente. Os builders de evento/batalha passaram `water_sheet_indices: &[]` para a API atual; os avisos Clippy de `md-map` foram corrigidos sem alterar os resultados dos autotiles.
- Duas builds limpas no worktree de integração, com assets reais da cópia QA, `QA_AUTODEMO=0` e PAL.02 opt-in, deram ROMs idênticas de 262.144 bytes, SHA `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`; header `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório `3e53bb9239a6e205c56a8a7b5f289b6772fae970f74d624ba514dbed7f0843fe`. ROM igual à captura BlastEm existente por SHA, portanto a captura continua vinculada ao binário. O comparativo RPG_RT/BlastEm continua diagnóstico, sem paridade.
- Integração: merge `f6d535b2e9c759a528f889ced4cf07b7b947fdc1` (pais `fcc2a371` + `1d9121d`) publicado em `origin/main`; `git ls-remote` confirmou o SHA. O checkout local `main` e `origin/main` foram fast-forwardados ao merge; `md08-Map0002.emu` permaneceu não rastreado e intacto. O remote feature ref permanece em `7b8575f` (não foi atualizado separadamente).
- Locks: após a publicação, os holders desta sessão para `megadrive` e `shared-architecture` receberam SIGTERM e saíram graciosamente; os metadados foram removidos e as duas verificações `flock(LOCK_EX|LOCK_NB)` retornaram livres.
- Estado: QA real, planejamento/aplicação multiasset e repetibilidade concluídos. A comparação foi executada, mas a paridade RPG_RT/BlastEm não está aprovada: viewport, personagens e HUD não equivalem. PAL.02 permanece opt-in; não marcar PAL.02/MD08 como `PASS`.

## 2026-12-21 — PAL.01 ponderação por suporte de tiles — IN_PROGRESS

- Revisão da evidência anterior encontrou uma regressão que a métrica agregada escondia: a reserva prévia de níveis de luminância fazia as três cores BGR9 do D1 colapsarem em uma cor. Substituída pela seleção top-15 por `frequência + 2×bordas locais + 24×tiles-fonte 8×8 distintos`, seguida de preenchimento dos níveis de luminância ausentes apenas pela troca de níveis duplicados.
- Teste sintético comprova que uma cor minoritária recorrente em oito tiles é preferida a cores de frequência igual limitadas a um tile. `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml local_contrast_quantizer -- --nocapture` passou (3 testes); `cargo fmt --all -- --check` e `py_compile` das duas ferramentas de auditoria passaram.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics palette-audit` passou com `--require-real-assets`: Map0002, ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, 32 padrões, 47.872 pixels, zero divergências de reconstrução; header SHA `513efd92feecbf7095fe439d1ccbaf78bb0f633ab2d48b135a64b341352d6108`. D1 preserva 3/3 cores; D5, 8/9 (iteração anterior 7/9); D2 continua em 2–3 de 4–5 e D11 em 4/6. A parede não está visualmente resolvida.
- `docs/PAL01_PALETTE_AUDIT.md` e roadmap registram a troca e os limites. Não se implementou OKLab como objetivo, alocação dinâmica, dithering, Color Cycling, Shadow & Highlight nem H-Blank. Builds/ROM e captura BlastEm ainda precisam corresponder ao novo header antes de qualquer gate visual.

## 2026-12-21 — MD08.01-C cobertura de padrões D — IN_PROGRESS

- Acrescentado teste de faixa para os padrões 0–49, além dos casos semânticos já cobertos: D46 usa as quatro bordas exteriores, D47/48 equivalem ao centro e D49 ao preview. O teste valida todos os quatro índices dentro da folha 6×8; não afirma equivalência visual dos 50 padrões sem uma referência de imagem por variante.
- `cargo fmt --all -- --check` passou. A primeira execução do pacote `md-map` falhou no teste read-only por erro de inspeção provocado por temporários em `/tmp`; `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou (11 unitários + 10 integração). `git diff --check` passou.
- Diagnóstico do lock: PID 2842142 é o `session_lock.py hold` da própria meta `01a29323-7aa7-7a63-b446-6e48ce070a94`, sessão `md08-map-c-animation-20261221`, branch/worktree corretos. `flock` exclusivo fica aberto intencionalmente durante a sessão e não expira por idade; checkpoint revision é metadado antigo, não causa do bloqueio. Mantido ativo.
- Nenhuma ROM/captura foi regenerada: a alteração é apenas teste. MD08.01 segue `IN_PROGRESS`; água no mapa homologado, comparação visual equivalente e cobertura visual completa ainda estão abertas.

## 2026-12-21 — inventário real de autotiles da Map0002 — IN_PROGRESS

- `md06_compile --require-real-assets` agora registra no JSON `map_autotile_usage`, agrupando as células por bloco D e padrão do LMU. A consulta é read-only sobre os IDs da camada inferior; não muda o conteúdo compilado.
- Na Map0002 real (20×15), há 187 células D em 32 combinações: bloco 0=37, bloco 1=103, bloco 4=6, bloco 10=41. Blocos 2,3,5–9,11 e padrões não listados não aparecem nesta cena. Água continua em zero; portanto não se promove evidência de água animada para esta cena.
- Teste `map_autotile_usage_counts_each_real_block_and_pattern_deterministically` passou; `cargo fmt --all -- --check` e `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passaram (10 testes). ROM e capturas não foram reconstruídas.
- O dado reduz a ambiguidade do próximo diferencial visual: padrões fora das 32 combinações precisam de vetor sintético/teste de tile ou fixture QA pequena; não devem ser inferidos como visualmente homologados por contagem ou compilação.
- O relatório inclui as coordenadas LMU de cada célula. `tools/md08_autotile_evidence.py` usou esses pontos para montar atlas original × tiles compilados: 32 variantes, 187 usos, ChipSet fonte SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, header SHA `d64eeb371adee900bdbedbac068d089f013f35831c549f0314a08d1c12913809`. A reconstituição do tilemap comparou 8.192 pixels após a paleta BGR9, com zero divergências.
- Artefato `sgd-maker-md08-graphics-fix-autotiles.png`: 1584×1360, 117873 bytes, SHA-256 `7c48aec852a7a1fb8084e7a452255ce73cd3e23feb43d9f5639d738188db9e33`. O resultado valida a saída de dados compilados nas coordenadas reais; não substitui inspeção do runtime no BlastEm. MD08.01 continua `IN_PROGRESS`.
- Upload Drive plano confirmado: ID `1Y0PKOPCseo6d2RykcfvKWRGt5Z8tQSqL`, parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; tamanho e `sha256Checksum` conferem com o arquivo local.

## 2026-12-21 — MD08.01 água A1/A2/B — IN_PROGRESS

- O compilador de mapa agora decodifica os IDs de água (tipo, máscara de profundidade e padrão), extrai a região A1/A2/B do ChipSet original e compõe quadrantes 8×8. As células guardam três quadros VDP; o runtime avança quadro a cada 6 VBlanks junto da animação C, mantendo a troca de mapa existente.
- A tabela foi conferida com a implementação documentada de referência em [`tile_rules.h`](https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h): faixa dos IDs, padrões 0–46, colunas A1/A2 e ordem de linhas B profunda. Essa fonte serviu para checar o formato; a validação visual no RPG_RT/BlastEm ainda está pendente.
- Corrigida a indexação de água profunda B para as linhas invertidas do formato. `cargo test --manifest-path integrations/md-map/Cargo.toml` passou (10 unitários + 10 de integração); `cargo test --manifest-path integrations/md-assets/Cargo.toml` passou (11 unitários + 9 do binário + 6 integração). Os testes anti-placeholder negativos imprimem seus erros esperados e passam.
- Limite de evidência: o mapa homologado Map0002 (20×15, ChipSet Interior) não contém tiles A1/A2/B. Portanto não há captura da cena canônica que demonstre água animada. A cobertura atual demonstra decode, extração, montagem e frames em testes; a validação visual temporal da água fica aberta até uma cena pequena homologada com água ou uma fixture QA marcada, mantendo os assets/projeto originais intactos.
- ROM final reconstruída: 262144 bytes, SHA-256 `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`; o relatório selecionou 266 tiles e zero células de água. Captura BlastEm atual (640×480) SHA `ef6a698b51104454a5708b1aba58383ddefd1618487c3b8f99202156c585fd12`; prancha 2000×1670 SHA `bf40e893ea151264e073114e8df249b2bda649e9a5a53ceb44019edab16e5324`. A prancha exibe a captura atual ao lado da referência RPG_RT, registra diferenças visíveis e não atesta paridade.
- Gameplay atual gravado por 6 s no BlastEm: H.264 800×600, SHA-256 `5d317c919af1f83ee625133c1ac97950fd143b9c1a05a8410ab26eb43ee9e781`; não contém faixa de áudio. XGM2 permanece não homologado auditivamente.

## 2026-12-21 — MD08.01 autotile D46, relatório de orçamento e scrolling — IN_PROGRESS

- Revisão do contrato RM2K3 corrigiu D46 para bordas exteriores completas (`[12,17,42,47]`); D47/48 permanecem centro e D49 preview. O teste antes esperava centro para 46. Map0002 contém padrões D até 44, sem ID 46; portanto a ROM visual atual não exercita essa correção.
- `md06_compile` agora serializa o `MapBudgetReport` existente em `map_storage_budget`. Para Map0002: 266 tiles únicos, 1.721 tiles brutos; VRAM map-only 16.704 B (8.512 tiles + 8.192 nametables, sem sprites), dados de mapa ROM 13.612 B, RAM 556 B (colisão 300 + estado 256), faixa de scroll 256 B por passo; todos os gates do modelo passam. No budget da cena exploração: VRAM 32.096 B (`vram_fits=true`), DMA estimado 1.152 B/frame (`dma_fits=true`), 278 tiles BG.
- Map0002 tem 11 tiles superiores prioritários, 680 células superiores transparentes, 187 células de autotile D, uma C2 e zero de água. Testes de camadas e prioridades já cobrem o contrato; não houve mudança na movimentação.
- Controle `Down` no BlastEm avançou até o limite sul da Map0002 e mostrou o clamp da câmera; a prancha comparativa `sgd-maker-md08-graphics-fix-scrolling.png` tem 1320×620, SHA `506dec0c047438cb61ae4106eab3a4d37f66007f18352beea6bcd28f843686b5`. ROM SHA `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`.
- Primeiro `make assets` falhou por `lcf2xml` não achar `liblcf.so.0`; repetir com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib` resolveu. O build subsequente passou e gerou a mesma ROM pois o mapa não usa D46; o ambiente também exige `TMPDIR=/dev/shm` em compiladores/testes que gravam `/tmp` por `EDQUOT`.
- Passaram `cargo fmt --all -- --check`, `cargo test --manifest-path integrations/md-map/Cargo.toml` (20), `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml` (26), Clippy workspace, `TMPDIR=/dev/shm cargo test --workspace` e `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics test`.
- Próximo: revisar formato exato dos padrões de água em todos os tipos e bordas, concluir builds limpas reproduzíveis e atualizar evidência/ROM. MD08.01 segue `IN_PROGRESS`; nenhuma declaração de paridade ou homologação visual de água.

## 2026-12-21 — MD08.01 mapa LMT real — IN_PROGRESS

- A fonte selecionada foi `Map0002.lmu` (20×15, ChipSet 3 “Interior”), definida como início do jogador em `RPG_RT.lmt` nas coordenadas (10,6). A origem continua sendo a fixture QA descartável; o arquivo do projeto e o RTP instalado não foram adicionados ao Git.
- A auditoria encontrou uma leitura incorreta do chunk superior de ChipSets: o parser usava `0x1b`, vazio nesta LDB, quando liblcf identifica `0x14` como tabela de ChipSets. O parser agora lê `0x14` e usa os defaults de máscaras de passabilidade de liblcf quando os campos opcionais faltam. Dois testes sintéticos cobrem chunk correto e defaults.
- `md06_compile` agora resolve o ChipSet real pelo nome declarado no mapa (precedência projeto > RTP), compila as camadas e colisões via `md03_maps`, e emite o início LMT. A seleção anterior de mapas geométricos Village/Shrine foi removida. O runtime lê `bg_a`/`bg_b` gerados e inicializa pela posição do LMT; conteúdo antigo de eventos/demo ainda não foi conciliado nesta fatia.
- Build de assets com `--require-real-assets` e RTP instalado passou. O relatório selecionou Map 2, 241 tiles únicos, 11 tiles de prioridade superior e 680 células superiores transparentes; budget calculado indicou VRAM 30912/fit e DMA 1024/fit. ROM manual `QA_AUTODEMO=0`, sem `-DQA_AUTODEMO`, compilou; SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`.
- Captura BlastEm `experiments/md08-real-rtp-graphics/out/captures/md08-map-blastem-20261221.png` (640×480), SHA-256 `416445d3533e51574628293feb10ef7db81e8c21e2d14a180ad7dee9ad01c920`, mostra o interior derivado do ChipSet real. Uma tentativa de `RPG_RT.exe TestPlay Window` em cópia descartável resultou em quadro preto; foi encerrada e não conta como comparação. RPG_RT/BlastEm equivalente do mapa continua pendente.
- `cargo fmt --all -- --check`, Clippy do workspace, `make -C experiments/md08-real-rtp-graphics test` e `git diff --check` passaram. Execuções padrão de `cargo test --workspace` e dos testes `md-map`/`md-assets` falharam ao criar temporários (`EDQUOT`); repetindo com `TMPDIR=/dev/shm`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-map/Cargo.toml` (14 testes) e `cargo test --manifest-path integrations/md-assets/Cargo.toml` (21 testes) passaram. Um teste MCP de memória QA e um teste de Project Core foram ignorados conforme marcação local dos próprios testes.
- Lock `megadrive` permanece mantido por esta sessão. `RPG_RT.edb` não rastreado foi preservado e excluído do staging; `crates/`, `plugins/`, `scripts/` e o checkout principal não foram alterados. MD08 permanece `IN_PROGRESS`.
- Fechamento da reproducibilidade: duas rodadas `clean` + `all QA_AUTODEMO=0`, separadas por limpeza integral, executadas com `TMPDIR=/dev/shm`, produziram 262144 bytes idênticos, SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`. O binário local `sgd-maker-md08-graphics-fix-demo.bin` foi atualizado ao hash; a captura BlastEm atual foi copiada a `sgd-maker-md08-graphics-fix-exploration.png` (640×480; SHA-256 `416445d3533e51574628293feb10ef7db81e8c21e2d14a180ad7dee9ad01c920`). O vídeo e a prancha ainda precisam ser regravados/regenerados com essa ROM antes da publicação da rodada.

## 2026-12-21 — MD08 formação real 4×3 em BlastEm — IN_PROGRESS

- Auditoria do runtime/exporter e uma fixture QA descartável confirmaram `System.party=[1,2,3,4]` (Zack, Albert, Vance e Craise) contra a tropa 0002 (Horse + dois Mantis; três membros, dois assets Monster). O `RPG_RT.ldb` da fixture tem SHA-256 `764d04d7f6ff16b2d9db8473cdd667271b5ef12160c464206d75e371493288fa`; nenhum arquivo da fixture foi alterado.
- O layout coloca três heróis na faixa superior direita e o quarto na faixa inferior direita quando as âncoras autoradas colidem; o lado esquerdo conserva os inimigos. O renderer mantém o flip horizontal dos battlers, e a geometria usa as dimensões exportadas. A captura ao vivo `experiments/md08-real-rtp-graphics/out/captures/md08-party4-3enemy-battle-menu.png` (640×480, 37282 bytes, SHA-256 `b593ede4368f245a73c39f9fb5b85d5699d09c3991be729abac768624a97e459`) mostra os quatro nomes/barras do grupo, três inimigos e o comando ATK sem sobreposição.
- Duas builds limpas da ROM 4×3, com `--require-real-assets`, `QA_AUTODEMO=0`, `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`, foram byte-idênticas: 262144 bytes, SHA-256 `2116bcf685692abc9ebad95bd5622b2996656b9054db6f8ed7325f9b05e7abcc`. O relatório estimou 11 sprites e 280 px por scanline, com 58176 bytes de VRAM e 7040 bytes de DMA dentro do modelo. Isso não é leitura física do VDP.
- Passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` (19 testes), `make -C experiments/md08-real-rtp-graphics test` (layout 1×1, 2×3, 3×2, 4×3/4×4 e FSM ATB) e `git diff --check`.
- O relatório também marca `unsupported_troop_event_ids=[2]`; esse evento da tropa não foi validado. A ROM reproduzível e a captura demonstram composição 4×3 com assets reais, mas não fecham `MD08.00-A`, `MD08.02`, `MD08.05` ou `MD08.07`: faltam formações especiais, a matriz de dimensões/formações, poses/armas/efeitos simultâneos, amostragem física de scanline, comparação RPG_RT.exe equivalente para 4×3 e cold boot SRAM correlacionado a esta ROM. Status segue `IN_PROGRESS`.

## 2026-12-21 — MD08: Project Core, viewport e comparação RPG_RT/BlastEm — IN_PROGRESS

- A inspeção Project Core agora serializa, em modo read-only, cada `TroopMember` (`enemy_id`, X/Y e `invisible`) e cada pose com `battler_index`; `md-ir` transporta os campos tipados e o exportador consome a IR. A build real selecionou a tropa 0002 com três membros e dois assets Monster.
- O campo de batalha foi limitado a 144 px para terminar antes da janela que começa na linha 18; o backdrop preserva 320×160 px. A captura atual do BlastEm mostra Horse e dois Mantis à esquerda, Brian à direita, o cursor sobre Mantis e nenhuma entidade invadindo as janelas.
- Duas execuções limpas `make clean` + `make all QA_AUTODEMO=0`, com `--require-real-assets`, QA Fixture e RTP instalado, geraram ROMs idênticas de 262144 bytes; SHA-256 `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b`. `EXTRA_FLAGS` ficou vazio e não houve `-DQA_AUTODEMO`.
- Passaram `cargo fmt --all -- --check`, Clippy e testes do workspace, `cargo test --manifest-path integrations/md-ir/Cargo.toml` (13), `cargo test --manifest-path integrations/md-assets/Cargo.toml` (17), o teste Project Core focado, `make test` e `git diff --check`. O budget sintético com cursor mede 1v1 (5 sprites/136 px), 3v2 (12/304) e 4v4 (7/176); não substitui amostragem física de scanline.
- O teste de seleção da party cobre quatro atores em ordem autorada `[4,2,1,3]`, preservando os índices correspondentes na tabela por ID (`[3,1,0,2]`). `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` e `cargo test --workspace` passaram após essa ampliação. O ensaio é IR sintética; a fixture RM2K3 real continua com `System.party=[1]` e não prova 4×N ao vivo.
- A prancha de cinco estágios usa `BattleCharSet/Man2 B.png` do RTP instalado, SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`, e termina na captura da ROM `af1b8abc…` no BlastEm. A seção suplementar compara a batalha RPG_RT equivalente. SHA-256 atual da prancha: `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec`.
- Capturas atuais: exploração `34eb5dc6…`, batalha/seleção `76b837db…` e menu `05a796fd…`. O MP4 de 15 s H.264/AAC 800×600, capturado do monitor PipeWire/Pulse ativo enquanto BlastEm reproduzia, tem SHA-256 `841477b3bd231f972f60eaf82a94eb0598edc2c61739c54d7dba7b7a5f1596e7`, RMS −23,6 dBFS e pico −12,7 dBFS. Isso comprova sinal de saída capturado; não é avaliação subjetiva da música inteira.
- A falha de BattleTest veio da chamada incompleta `BattleTest HideTitle Window 2`. Com o prefixo QA apontando ao RTP instalado e os parâmetros RM2K3 completos, `RPG_RT.exe BattleTest HideTitle Window 2 0 1 1` abriu a tropa 0002, Brian nível 1 e terreno Grassland. A captura `md08-rpg-rt-battle-test-group2.png` (800×600, SHA-256 `7afe99f2dea1bcf7d1e2844261e5809e961ed4bcff186aa9451b94c817907c3a`) mostra Horse e dois Mantis à esquerda e Brian à direita. `diff -qr` confirmou que o clone QA ficou igual à origem após o BattleTest; ambos os LDBs mantiveram SHA-256 `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- A prancha mantém os cinco estágios obrigatórios e acrescenta um painel de comparação visual entre RPG_RT e BlastEm para os mesmos dados de batalha. Estados de UI diferem (comandos nativos vs. seleção de alvo) e os fundos não são pixel a pixel iguais; isso está rotulado na prancha. Novo SHA-256 da prancha: `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec`.
- O runtime real ainda comprova só 1×3. 3×2/4×4 foram cobertos por testes sintéticos; não há prova de party real maior, formações especiais, armas/efeitos e poses simultâneas, scanline físico, diálogo/NPC ou SRAM cold boot. `MD08.00-A`, `MD08.02`, `MD08.05` e `MD08.07` ficam `IN_PROGRESS`.

## 2026-12-20 — MD08 evidência consolidada após autorização da API Project Core — IN_PROGRESS

- A retomada partiu de `129620d` em `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`, derivada de MD07 `b604809`. A autorização direta do proprietário cobriu membros de tropa e `battler_index` read-only em `crates/project-core` e `shared-architecture`; `plugins/`, `scripts/` e checkout principal ficaram intactos.
- `md-ir` carrega a projeção semântica tipada e `md-assets::project_battle` alimenta o exporter a partir dela; foi removida a tentativa anterior de interpretar XML/LCF em `md-assets`. O modo estrito exige asset/roots reais e erros são explícitos. Ver [RCA](MD08_GRAPHICS_RCA.md) e [inventário](MD08_ASSET_INVENTORY.md).
- Fixture QA + RTP instalado: 12 categorias inventariadas; `Battle2` ausente; decodificação de XYZ1/zlib, PNG e BMP; precedência projeto > RTP. Exportação estrita da tropa 0002 selecionou um ator, três membros e dois assets Monster reais. Runtime de batalha usa dimensões por entidade, inimigos à esquerda/heróis à direita e transformação horizontal via VDP, com janelas System/System2 e sem LIMIT.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `make test` e `git diff --check` passaram. Duas builds independentes `make clean` + `make all QA_AUTODEMO=0`, sem `-DQA_AUTODEMO`, produziram ROMs idênticas (262144 bytes, SHA-256 `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`). O relatório estimado de batalha fica dentro dos budgets, mas não é amostragem física por scanline.
- Test Play verificado em BlastEm: exploração, battle/menu e menu; comparação RPG_RT/BlastEm na mesma configuração Brian nível 1, troop 0002, Grassland; prancha com cinco estágios ligada ao hash do asset de origem. O MP4 mais recente tem captura de batalha com PipeWire/Pulse real (RMS −23.5571 dB, peak −12.6089 dB), sem driver dummy. A alegação de cold boot SRAM foi corrigida após readback inconclusivo: não há PASS de persistência para a candidata atual.
- Limites: runtime real comprovado é 1×3. Formações 3×2/4×4 cobertas por teste sintético; faltam matriz real de party/tropas, formações especiais, armas/efeitos e animações simultâneas, medição direta de scanline e evidência de diálogo/NPC. Portanto MD08.00-A, MD08.02, MD08.05 e MD08.07 permanecem `IN_PROGRESS`.
- Saídas binárias/visuais, tamanhos, hashes e comandos estão em [sgd-maker-md08-graphics-fix-build-info.md](../sgd-maker-md08-graphics-fix-build-info.md); o status canônico está em [latest-checkpoint-md08-gfx.md](../latest-checkpoint-md08-gfx.md). Implementação `30dadc4` e documentação `690001a` estão commitadas localmente. `git push origin feat/md08-real-rtp-graphics` falhou (exit 128): `fatal: could not read Username for 'https://github.com': No such device or address`; remoto observado `3b47d3b`. O primeiro readback Drive conferiu os oito IDs/bytes; os dois documentos receberam atualização depois, então o readback documental será repetido após o commit final.

## Snapshot anterior — MD08 dados de formação (supersedido em 2026-12-20)

- Retomada após o checkpoint `129620d` na worktree MD08. A branch continuava dois commits à frente de `origin/feat/md08-real-rtp-graphics` (`3b47d3b`); a trilha `megadrive` foi adquirida para esta revisão e a Trilha A não foi alterada.
- Revisado o trabalho local ainda não commitado em `integrations/md-assets`: `project_battle.rs` usa `load_ir_from_project` para carregar a base semântica e tenta complementar poses e membros de tropa lendo XML produzido por `lcf2xml` em diretório temporário. Corrigi erros de compilação no iterador de membros e no empréstimo da tropa. `cargo clippy --manifest-path integrations/md-assets/Cargo.toml --lib -- -D warnings` e `cargo test --manifest-path integrations/md-assets/Cargo.toml --lib` passaram (2 testes); `git diff --check` passou.
- Esse módulo ainda não está ligado ao exportador. A inspeção mostrou que ele volta a interpretar XML LCF em `md-assets`, enquanto o Engineering Standard atribui a interpretação canônica ao Project Core. Portanto, os testes do parser local não liberam integração funcional nem homologam esse desenho. O próximo gate é coordenar com a Trilha A a API read-only do Core para expor membros de tropa e referências de animação; manter `md06_compile` sem consumir dados incompletos até esse contrato existir.
- Gates amplos do crate não passaram: `cargo fmt --manifest-path integrations/md-assets/Cargo.toml -- --check` aponta trechos não formatados preexistentes em `md06_compile.rs`/`resolver.rs`, além do arquivo novo; `cargo clippy --manifest-path integrations/md-assets/Cargo.toml --all-targets -- -D warnings` aponta 14 warnings em `md06_compile.rs`. Não reformatei nem alterei esses trechos alheios. `cargo test` do crate completo não foi executado após o Clippy interromper o comando encadeado.
- Não houve build SGDK, ROM, BlastEm, homologação de ativos por entidade ou CI remota. O push continua pendente por falta de credenciais Git CLI, ausência do `gh` e 403 no conector GitHub, conforme registrado acima; não declarar CI ou publicação.

### Retomada de composição dinâmica — 2026-12-20, estado experimental

- Aquisição do lock `megadrive` pela sessão `md08-multiformation-parity-20261220`, base `129620dad25643f936c9b30cb00beb58410a6302`. As áreas protegidas (`crates/`, `plugins/`, `scripts/` e checkout `main`) permaneceram sem alterações.
- Ajustei o layout MD08 para preservar coordenadas autoradas de atores/tropas quando cabem com as dimensões reais, espelhar o lado de inimigos por composição de chunks e manter a grade dinâmica como contingência para colisões. `make test` passou: 1v1, 3v2, 4v4, dimensões mistas, coordenadas autoradas, geometria inválida e regressão FSM ATB/skills/itens/alvos mortos.
- Um experimento local ligou `md06_compile` a `project_battle.rs`, que chama `lcf2xml` e analisa XML LCF em `md-assets`. A fixture local selecionou a tropa 0002 com 3 membros, 2 assets Monster (Mantis 66×70 e Horse 85×82), actor em (264,96), e gerou 202 tiles de sprites. `cargo test --manifest-path integrations/md-assets/Cargo.toml project_battle` passou (2 testes); a compilação do exportador passou.
- **Limite de arquitetura:** o experimento acima não satisfaz o Engineering Standard/ADR 0029, pois interpreta semântica LDB fora de Project Core. O contrato `md-ir` atual não carrega `TroopMember` nem `battler_index`. A conexão MCP consultada identificou outro `project_id` e não foi usada como entrada para a ROM. O código experimental está local e sem commit; não é homologação nem liberação para publicar.
- Uma execução `make build` não limpa terminou com ROM de 262144 bytes, SHA-256 `7a3e4823623f38b97fc1cf178277eea37668856fe67eb9e20feb01fab6665e6b`. Não houve duas builds limpas, nova sessão BlastEm, screenshot, comparação RPG_RT.exe, medição scanline, SRAM/cold boot ou áudio real; esse hash não fecha os gates.
- Pergunta de escopo enviada ao proprietário: manter `crates/` intacto e esperar o contrato read-only da Trilha A, ou autorizar uma alteração limitada em `crates/project-core` sob `shared-architecture`. Até resposta, manter MD08 `IN_PROGRESS`, sem commit/push/publicação deste experimento.

- Revalidada a branch `feat/md08-real-rtp-graphics`: `HEAD` e `origin/feat/md08-real-rtp-graphics` coincidem em `3b47d3b236328f44c7a44b154a3bb81d19deb82d`; `origin/main` consultada remotamente está em `fcc2a371f25bbb38a3548ae7d23a2641129ed148`. A árvore estava limpa antes desta alteração. Checkout principal e `RPG_RT.edb` não foram tocados.
- Releidos `AGENTS.md`, `docs/ENGINEERING_STANDARD.md`, ADR 0029 e roadmap. Aplicação efetiva: preservei a worktree da Trilha A e seus arquivos modificados, mantive diagnóstico explícito, usei `md-ir` como fonte existente sem criar parser LCF novo, adquiri os locks `megadrive` e `shared-architecture`, e mantive o gate como `IN_PROGRESS` sem alegar suporte que não foi executado.
- Encontrada uma lacuna no contrato atual: `md-ir::parse_troops` preserva `member_count`, mas retorna `members: []`; `md-battle::compile_battle_database` ignorava a divergência e podia compilar uma tropa sem inimigos. `md-battle` agora rejeita explicitamente `member_count != members.len()` depois de preservar o erro específico para limites acima de quatro.
- Adicionado teste negativo `rejects_troop_when_member_records_are_not_decoded`. Verificações: `cargo fmt --manifest-path integrations/md-battle/Cargo.toml -- --check`, `cargo clippy --manifest-path integrations/md-battle/Cargo.toml --all-targets -- -D warnings` e `cargo test --manifest-path integrations/md-battle/Cargo.toml` passaram; 7 testes de integração, 0 falhas. `git diff --check` passou.
- A compilação de batalha real não foi ligada ao runtime porque o Core/IR ainda não entrega registros de `TroopMember`; ligá-la antes geraria formações vazias. A Trilha A tem alterações locais em `crates/project-core/src/inspect.rs`, então esse componente compartilhado foi preservado. Próximo gate coordenado: expor no contrato read-only do Project Core IDs de inimigo e coordenadas de cada membro, mapear para `IrTroop.members` e então conectar `md06_compile`/runtime sem dados sintéticos. Gráficos/assets, SRAM, áudio e segunda build ainda não foram re-homologados.
- Commit local `80f2c28` (`fix(md-battle): reject incomplete troop formation IR`). O push não foi concluído: `git push` não encontrou Username/credenciais no ambiente sem TTY, `gh` não está instalado e o conector GitHub retornou 403 `Resource not accessible by integration` ao criar blob. O remoto permanece em `3b47d3b`; nenhuma CI remota foi iniciada.

## 2026-12-20 — MD08.00-A — Gráficos RTP reais na ROM Mega Drive — baseline anterior; reauditoria MD08.02 em andamento

- **Base e isolamento:** worktree `../sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`, base `b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`. O lock exclusivo `fcntl.flock` da trilha `megadrive` foi adquirido para a execução e liberado após a publicação e o readback final. `crates/`, `plugins/`, `scripts/` e `main` não têm mudanças no diff da branch; não há RTP proprietário entre arquivos Git rastreados.
- **A.01 — RCA e modo estrito:** commits `21e88c5` e `b604809` auditados em [MD08_GRAPHICS_RCA.md](MD08_GRAPHICS_RCA.md). MD06 não passava raízes de projeto/RTP nem `--require-real-assets`; os geradores sintéticos de ChipSet/CharSet/BattleCharSet/Backdrop e Goblin hardcoded mascaravam a falta de assets. O modo estrito agora falha para raiz/asset ausente, formato não suportado e recorte inválido.
- **A.02 — fontes e formatos:** [MD08_ASSET_INVENTORY.md](MD08_ASSET_INVENTORY.md) registra as 12 categorias com realpath, origem, dimensões, formato, SHA-256, transparência e cores. A amostra instalada é PNG; testes do resolver cobrem PNG, BMP e `.xyz` XYZ1/zlib, com precedência projeto > RTP. `Battle2` está ausente no projeto QA e no RTP.
- **A.03–A.05 — conversão/VDP/UI:** assets reais convertidos para ChipSet `16×16 → 8×8`, CharSet `24×32` em sprites `3×4` column-major, BattleCharSet `48×48`, Monster, Backdrop `320×160`, System e System2. Há quatro paletas BGR9 e carregamento de VRAM por cena; System fornece 9-slice/barras e System2 o cursor. A prancha comprobatória dos cinco estágios, ligada aos SHA-256 de sete assets, está em `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-comparison.png`; capturas reais de exploração, batalha e menu acompanham o pacote.
- **A.04 — negativos:** casos negativos recusam asset ausente, extração inválida e dimensões excessivas; os testes cobrem PNG RGB/RGBA, BMP indexed/24-bit e XYZ1/zlib. Execução CLI com raízes inexistentes retornou erro “missing RM2K3 asset”, exit `1`, sem header, relatório ou prancha sintética.
- **A.06 — build:** duas execuções independentes de `make clean && make all QA_AUTODEMO=0`, sem `-DQA_AUTODEMO`; os logs foram preservados em `~/.local/share/sgd-maker/qa-fixtures/experiments/md08-real-rtp-graphics/evidence/`. Ambas produziram ROM de `262144` bytes, SHA-256 `db8a90c96d2c44012bca735c783e3234d864be6708aa1fa2e06e76fe8e9a6a46`, byte-a-byte idêntica.
- **A.06 — runtime:** capturas BlastEm mostram o chipset/charset real na exploração, BattleCharSet/Monster/Backdrop reais na batalha e janelas/cursor derivados de System/System2 no menu. Test Play passou por NPC, diálogo, escolha de batalha, FSM ATB, dano, vitória e menu. SRAM gravada no slot 1 e relida depois de cold boot; arquivo de `32768` bytes, SHA-256 `773eb76cd2c3e1231b2b811fb433657b2de737d5732e203c565a54afcd292e18`, com telas de gravação/leitura preservadas em `evidence/`. Vídeo de `60 s`, H.264 + AAC 48 kHz estéreo capturado do monitor PipeWire do BlastEm: média `−23.6 dB`, pico `−12.4 dB`; áudio não silencioso e sem driver dummy.
- **Verificações:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `unshare --user --map-root-user --pid --fork --mount-proc cargo test --workspace --quiet` aprovados (`363 passed`, `7 ignored`); `git diff --check` limpo. O teste isolado de assets cobre os negativos anti-placeholder.
- **Drive:** conta `fagworio@gmail.com` verificada; pasta `Meu Drive / antigravity / sgdmaker` contém `goal-MD08-graphics-fix.md` (12.632 bytes, Pós-Auditoria 09) e `roadmap-consolidado.md` (10.048 bytes). Os oito artefatos foram atualizados in-place nos itens existentes, sem subpastas; readback confirmou IDs, tamanhos e SHA-256 remotos iguais aos arquivos locais.
- **Limites:** `Battle2` está ausente nas duas raízes; contadores de sprites/scanlines não foram amostrados. A comparação `RPG_RT.exe` × BlastEm é visual, mas as capturas mostram cenas/câmeras diferentes e não comprovam paridade pixel a pixel.

### Reauditoria incremental MD08.02 — layout da batalha

- **Achado visual:** a captura de batalha da baseline anterior sobrepunha o status do ator, barras HP/MP/ATB e as quatro opções de comando nas linhas 20–24. Ela não comprova a homologação visual do layout atual.
- **Correção:** `experiments/md08-real-rtp-graphics/src/main.c` agora separa log, status do inimigo, barras do inimigo, status do ator, barras do ator e comandos. Os comandos ocupam um grid 2×2; `battle_fsm.c` preserva a sequência das quatro ações e permite navegar por esquerda/direita/cima/baixo.
- **Build de validação:** executado em cópia temporária derivada do commit `0a2b0e26`, com os dois arquivos C alterados copiados para a cópia; `make all QA_AUTODEMO=0` terminou com sucesso, sem `-DQA_AUTODEMO`. ROM de `262144` bytes, SHA-256 `0ec7ede4054b59298985c70ea0d7c3f7fed7e27a5112a806e9caf4343347169c`. Esta foi uma build única, não uma prova de reprodutibilidade entre duas builds limpas.
- **Test Play BlastEm:** no `md00-blastem-emu`, a captura `experiments/md08-real-rtp-graphics/out/captures/md08-battle-ui-layout-check-20261220.png` mostra as quatro opções e barras sem sobreposição. D-pad moveu o foco de Attack para Skill, Defend e Item; Attack abriu seleção de alvo e executou dano (`Alex hits Goblin 16`). SHA-256 da captura: `20c72d1131e4b4e89901374005e9b0225ae3a392ebf5a751a4a973df115ebe76`.
- **Estado do gate:** correção visual local verificada; `MD08.02` permanece `IN_PROGRESS`. Não foram repetidos o ciclo completo de exploração/diálogo/vitória/SRAM/áudio, duas builds limpas, comparação `RPG_RT.exe` × BlastEm nem publicação. A auditoria de `md06_compile` também mantém abertos os itens de seleção de assets e mapas dirigidos pelos dados reais do projeto.

### Complemento MD08.02.01 / MD08.05 / MD08.07 — composição lateral, UI e formação

- **Runtime:** foi extraído `battle_layout.c/.h` para posicionar até quatro slots vivos por lado usando dimensões em pixels. Membros da tropa mantêm X/Y do projeto quando a formação espelhada cabe sem colisão; colisões/posições inválidas usam uma grade determinística na metade esquerda. Heróis ficam na metade direita, inimigos na esquerda; os tiles de origem são reordenados e espelhados por `HFLIP` do VDP. Os deslocamentos de ataque seguem o lado da entidade. O cursor de alvo usa os tiles System2.
- **Interface:** as janelas de mensagem, inimigos, grupo e comandos mantêm System/System2; status individuais mostram HP, MP/ATB, HP/ATB e códigos de estado. Habilidade e item ganharam submenus com navegação/cancelamento no FSM ATB. O menu de itens mostra rótulos curtos com quantidades; não foi adicionada barra LIMIT.
- **Testes C:** `make test` passou; os casos cobrem 1×1, 3×2, 4×4 sintético com dimensões variadas, rejeição de geometrias inválidas, disparo ATB, entrada/saída de habilidade/item e salto de alvo morto.
- **Build reproduzível:** duas cópias temporárias independentes executaram `make clean` e `make all QA_AUTODEMO=0` com assets reais regenerados e SGDK `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`. Cada ROM tem `262144` bytes; ambas têm SHA-256 `8a4c3269af706911633325fefc87f1ff6238c249964a517af7b5724b4d503af1`.
- **BlastEm:** uma sessão real 1×1 confirmou inimigo à esquerda, herói à direita, cursor individual, painéis separados, menu de habilidade e inventário. Capturas finais e um vídeo visual H.264 de 15 s estão em `experiments/md08-real-rtp-graphics/out/captures/`; hashes, assets origem e comandos estão em [sgd-maker-md08-graphics-fix-build-info.md](../sgd-maker-md08-graphics-fix-build-info.md). O driver SDL foi dummy nesta captura, portanto o vídeo não comprova áudio.
- **Proveniência:** a prancha de cinco estágios foi atualizada para que as linhas `BattleCharSet` e `Monster` terminem na captura BlastEm da composição atual. As fontes são `Male Hero A.png` (`dc7dc80f79a708c55fe6661e94c6b437386c285aeee6b6ab9aa7418492266433`) e `Goblin.png` (`3b3454e2fa40476bfc0760d0d4709c62d6cef67857207509855a17362273861d`). A prancha ainda informa que a captura histórica de `RPG_RT.exe` mostra outra cena/câmera; não comprova paridade.
- **Gates no corte desta reauditoria de batalha:** `MD08.02`, `MD08.05` e `MD08.07` continuam `IN_PROGRESS`. O runtime presente só carrega um ator e um membro de tropa, com superfícies únicas `48×48`/`48×80`; 3×2, 4×4 e tamanhos mistos foram exercitados no layout sintético, não por assets de múltiplos battlers vindos do projeto. Efeitos/armas não têm uma camada visual própria e poses simultâneas não foram provadas. Não foram medidos limites de sprites por scanline nem feita comparação equivalente no RPG_RT.exe. SRAM/cold boot e áudio real não foram repetidos nesta etapa.
- **Origem dos dados de formação:** a auditoria de continuação confirmou que `integrations/md-assets/src/bin/md06_compile.rs` ainda constrói o `IrDocument` de batalha como fixture literal (`Alex`, `Goblin`, `GoblinScout`, um membro), sem importar a party/tropa e as referências gráficas do LDB do projeto. O layout usa bounds por slot, mas esse caminho não demonstra formações reais com assets variados. O próximo gate é substituir a fixture pelo conteúdo extraído do projeto e então repetir as cenas equivalentes em `RPG_RT.exe`/BlastEm.
- **Publicação Git desta etapa:** a implementação/documentação foi commitada como `033d4f1e9c0cb9eb2e5c30fe730ab79d3222d89e` e o branch `feat/md08-real-rtp-graphics` foi enviado e lido de volta do GitHub. Naquele ponto o Drive ainda estava pendente; a sincronização final aparece no item seguinte.
- **Drive:** os oito artefatos (`demo.bin`, `gameplay.mp4`, exploração, batalha, menu, comparação, build-info e latest-checkpoint) foram atualizados in-place na pasta plana `Meu Drive / antigravity / sgdmaker`. O readback confirmou os mesmos IDs, MIME/tamanho esperados e SHA-256 de cada payload igual ao arquivo local; histórico de revisões preservado, sem subpastas nem duplicatas.

### MD08.01 — contrato de continuidade P0

- Foram trazidos para esta branch os documentos canônicos de `origin/main`: [Engineering Standard](ENGINEERING_STANDARD.md), [ADR 0029](adr/0029-architecture-boundaries-and-multiagent-continuity.md) e [roadmap consolidado](ROADMAP_CONSOLIDADO.md). A incorporação foi por arquivos de documentação; não houve cherry-pick da trilha R10.12 nem alteração de CI, `scripts/`, `crates/`, `plugins/` ou do worktree `main`.
- O contrato registra a separação entre origem/IR, compilador/backend e runtime; pede testes diferenciais antes de remover leitores LCF duplicados e mantém workspaces MD independentes da CI raiz. MD08 continua divergente de `main`; qualquer integração de código exige revisão própria.

## 2026-12-17 — R10.08-B2: Fechamento de `Weapon` + `Shield`, `Armor`, `Helmet`, `Accessory` — PASS

- Auditoria executada em worktree limpa `codex/p0-architecture-continuity`, baseline `644ca10`. As alterações locais R10.12/QA do checkout principal foram preservadas; a worktree MD08 permaneceu sem edição enquanto o lock `megadrive` estava ocupado.
- O workspace raiz tem seis crates e dependências direcionais, com `project-core` sem dependências locais. Os crates `md-ir`, `md-gfx`, `md-map`, `md-event`, `md-battle`, `md-assets` e `md-audio` continuam em workspaces isolados e fora da CI raiz. A auditoria encontrou leitores de eventos LCF em `md-ir` e `md-map`, APIs MD que retornam `Result<_, String>` ao lado de erros tipados e ausência de um contrato integrado comum de backend/runtime. Esses pontos foram registrados como gates incrementais, sem refatoração ampla.
- O Git não associa commits a agentes: os commits observados usam a mesma identidade. O branch MD08 avançou remotamente a `0a2b0e2`; suas alterações locais de documentação e lock ativo foram preservados. A pesquisa GitHub não encontrou PRs.
- Publicados `docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md` e ADR 0029; `AGENTS.md` referencia as regras e o CI chama `scripts/verify_architecture_contracts.py`.
- Verificações executadas: `cargo fmt --all -- --check` (passou); `cargo clippy --workspace --all-targets -- -D warnings` (passou); `CARGO_TARGET_DIR=/tmp/sgd-maker-p0-target python3 scripts/cargo_test_summary.py` (392 aprovados, 0 falhas, 7 ignorados); `python3 -m unittest discover -s scripts -p 'test_*.py' -v` (47 aprovados); `python3 scripts/verify_architecture_contracts.py` (passou); auditoria `minimal-lcf` (568 valores, 0 divergências, hashes inalterados); `verify_lcf_unknown_roundtrip.py` (fixture técnica passou, mas liblcf descartou os dois chunks unknown ao converter, como o teste documenta); `git diff --check` (passou).
- Não executados nesta P0: testes dos workspaces MD, Editor, `RPG_RT.exe`, emuladores ou hardware. A trilha MD08 conservou lock e gates próprios; P1–P3 continuam condicionadas à matriz do roadmap.

## 2026-12-18 — R10.09.5 (`database.attribute.create` — Atributos `0x11`, ADR 0025, plugin `0.3.48`) — PASS

- **R10.09.5.01 (`ADR 0025` — Auditoria LCF `0x11`):**
  - Schema `Attributes` (`0x11`) auditado via `lcf_audit_schema.tsv`, `lcf2xml` (17 atributos na fixture QA) e hex dump real (`Sword` `#1`, `Fire` `#5`), documentado em `docs/adr/0025-database-attribute-creation.md` (`0x01` `name`, `0x02` `type` `0=physical/1=magical`, `0x0b..0x0f` `a_rate..e_rate` com defaults omitidos comprovados `300/200/100/50/0` e faixa `0..=1000`).
- **R10.09.5.02–R10.09.5.04 (Core, Codec, Inspect, Transaction Store, MCP, Schemas e Plugin `0.3.48`):**
  - Implementados `crates/project-core/src/lcf_lossless/database/attribute.rs` (`NewDatabaseAttribute`, `append_database_attribute`, `database_attribute_record_count`), `crates/project-core/src/change_set/database/attribute.rs` (`CreateAttributeOperation` com desserialização `"physical"`/`"magical"` e `0`/`1`, validação multi-erro centralizada), `AttributeInfo` em `crates/project-core/src/inspect.rs`, extensão opcional `attribute_effects` (`0x2b`/`0x2c`) em `database.skill.create`, `crates/transaction-store/src/recompute.rs` e `crates/mcp-server/src/handlers/database/attribute.rs`.
  - Atualizados `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`, `plugin.json` (`0.3.48`), `crates/mcp-server/src/main.rs` (`0.3.48`) e allowlist de `AGENTS.md` (`database.attribute.create`).
- **R10.09.5.05–R10.09.5.07 (Homologação Transacional e Runtime `RPG_RT.exe`):**
  - Atributo físico (`PiercingQA #18`, `tx-085cf8bce6be48c49ba424ad`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:2b93463d...1988d5a`, `restored = before`.
  - Atributo mágico (`ArcaneQA #18`, `tx-45d15192173de8e0e22c2dfa`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:492cf48c...c317efa`, `restored = before`.
  - Integração cruzada (`CROSS_ATTR_TXS`: `tx-5185379f30d6c454e7e13917`, `tx-db1cd070e608f7b2c793b814`, `tx-e13137de7da0997d8f65c6c8`, `tx-850f2b39157f4e78dc2fbeae`, `tx-117d1cec8663d2f5295bc3b0`): `PiercingQA #18` + `ArcaneQA #19` + `Skill #135 ArcaneBolt` (`attribute_effects: [19]`) + `Weapon #85 PiercingLance` (`attribute_ids: [18]`) + `Accessory #86 ArcaneWard` (`attribute_ids: [19]`, `applied = sha256:557d5191...eeffc81`), com `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`. No `RPG_RT.exe`, `PiercingLance` eliminou `2` Slimes (`3 -> 1`) em combate (`03_piercing_weapon.png`).
- **R10.09.5.08 (CI Fixture, Auditor Semântico e Matriz de Testes):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com chunk sintético `0x11` (`Slash #1`, `Arcane #2`); `scripts/qa_lcf_semantics.py` (`xml_attribute`, `expected_attributes`) e `scripts/test_qa_lcf_semantics.py` (`test_attribute_semantics_and_negative_mismatches`) atualizados; cobertura ampliada em `lcf_lossless/mod.rs`, `transaction-store/src/lib.rs` e `scripts/test_state_schemas.py` (`AttributeSchemaTests`).

## 2026-12-18 — R10.09.5.00 (Fechamento Definitivo de R10.08-C/D e R10.09) — PASS

- **Fechamento da Homologação Funcional de `State` (`R10.09.07`):**
  - **`Skill -> Bleed #11` em combate real (`RPG_RT.exe`):** extensão opcional `state_effects` em `database.skill.create` (`NewDatabaseSkill`, `CreateSkill`, `recompute.rs`, schemas). Cadeia transacional (`tx-5f70218d11025a587e357dcc`, `tx-4aa064d40e73b78d2e64a932`, `tx-f7ec8b5da1c4f006a75b623d`): `State #11 Bleed` + `Skill #135 Bleed Slash` (`state_effects: [11]`, `lcf2xml` `'F F F F F F F F F F T'`) + `Accessory #85 Bleed Ward` (`applied = sha256:59a4b4e7...c456208`), `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`.
  - **Resistência efetiva de `Bleed Ward #85` (controle sem vs. com em combate real):** controle sem `Bleed Ward` (`02_ctrl_bleed_active.png`) aplicando `Bleed Slash` em `Brian` resultou em estado `Bleed` ativo (sprite ajoelhado com partículas); tratamento com `Bleed Ward #85` (`04_ward_resisted.png`) bloqueou integralmente a aplicação de `Bleed` (`Brian` permaneceu em posição normal).
  - **Decomposição matemática de HP (`Bleed #11` e `Focus #12`):** `Troop #1` possui `3x Slime (ATK=26)` + `2x Sylph (ATK=33)`. Em `Bleed #11` (`DEF 59 -> 29` por `affect_defense`), os inimigos causaram `-34 HP` combinado na rodada + `-15 HP` fixo (`hp_change_type=0, hp_change_val=15`) = `-49 HP` (`514 -> 465`). Em `Focus #12` (`DEF=59` intacta, dano recebido `~6 HP`), dois ticks de regeneração (`+20 HP x 2 = +40 HP`) menos `~6 HP` de dano = `+34 HP` (`414 -> 448`).
- **Encerramento das 4 Pendências Anteriores (`R10.08-C/D`):**
  - **`Book -> Shock` / `FieldSpark` MP delta:** `Shock` (`Skill #7`) possui `sp_cost=0` (`43 -> 43`, delta `0` eliminando Slime `3 -> 2` em `06_book_after_shock.png`); `TomeField #85 -> FieldSpark #135` (`sp_cost=6`) consumiu `MP 43 -> 37 (-6)` em `07_book_after_spark_mp.png`.
  - **`Material` nos limites nativos (`LimitTonic #85` x20, `+500 HP / +50 ATK`):** `Save01.lsd` persistiu `hp_mod=9999` e `attack_mod=999` e a tela `Status` (`08_material_limits_status.png`) exibiu `HP 514/9999` e `ATK 999` clampados nos tetos nativos.
  - **`Prevent Critical` (`CritGuard #85`):** amostragem em 20 frames de `Auto-Battle` (`Slime ATK=50, critical_hit_chance=1`): controle sem item (`3` ataques, `1` crítico observado do Slime com `-11 HP` `508 -> 497`) vs. com `CritGuard` (`2` ataques observados, `0` críticos).
  - **`Raise Evasion` (`EvasionRing #86`):** amostragem em 20 frames de `Auto-Battle`: controle sem item (`3` ataques sofridos, `3` acertos, `0` erros, `-21 HP` `514 -> 493`) vs. com `EvasionRing` (`2` acertos observados, `-12 HP` `514 -> 502`, mantendo `502` nos frames finais).
- **Matriz de Cobertura de `State` (6 camadas):** testes ampliados em `change_set/database/state.rs` (encoding estrito em nome e 5 mensagens), `lcf_lossless/mod.rs` (roundtrip 42 campos + chunks desconhecidos), `mcp-server/src/main.rs` (payload inválido, `project_id` divergente, refs), `transaction-store/src/lib.rs` (recompute, staging desatualizado, recovery, undo), `scripts/test_state_schemas.py` (`jsonschema` positivo/negativo) e `scripts/test_qa_helper.py` (preflight de disco e limpeza segura). Rust `374 passed; 0 failed; 7 ignored`; Python `30 passed`.

## 2026-12-18 — R10.09 (`database.state.create` — Estados/Condições `0x12`, Etapa 0 `R10.09.00`, plugin `0.3.47`) — PASS (Definitivo pós-`R10.09.5.00`)

- **Etapa 0 (`R10.09.00` — Reconciliação de CI, auditoria semântica e preflight de disco):**
  - Reconciliação nominal do CI `50320892040` no baseline `b65a589` (6 crates do workspace): `sgd-maker` (`10 passed`), `sgd-maker-bridge` (`3 passed`), `sgd-maker-mcp` (`83 passed, 1 ignored`), `sgd-maker-narrative-memory` (`30 passed, 1 ignored`), `sgd-maker-project-core` (`179 passed, 5 ignored`), `sgd-maker-transaction-store` (`63 passed`) — total `368 passed; 0 failed; 7 ignored`. Adicionado `scripts/cargo_test_summary.py` para sumarização estruturada por crate.
  - Diagnóstico de saída dos scripts Python no encerramento da `R10.08-D`: `unittest` retornou `0` (`Ran 25 tests`); o código de saída distinto ocorreu em execução ad-hoc de inspeção durante a sessão anterior e não nos gates oficiais.
  - Auditoria de diff `git show b65a589 -- scripts/qa_lcf_semantics.py`: confirmou adição restrita aos campos `switch_id`, `occasion_field` e `occasion_battle` em `xml_item`, sem enfraquecimento de verificações anteriores.
  - Esclarecimento técnico `R10.08-D.04`: `Element Guard` validou redução de dano elemental por `attribute_set` (`-19` -> `-9`), não constituindo flag booleana isolada de equipamento.
  - Preflight de disco e limpeza segura em `scripts/qa_helper.py` (`DiskSpaceError`, `estimate_qa_workspace_bytes`, `ensure_sufficient_disk_space`, `has_pending_or_active_transactions`, `cleanup_completed_disposable_qa_dirs` preservando evidências) + `2` testes negativos em `scripts/test_qa_helper.py`.
- **R10.09.01–R10.09.04 (`ADR 0024`, núcleo `State` `0x12`, transacionalidade, MCP e plugin `0.3.47`):**
  - Auditoria do schema `States` (`0x12`) via `dstates.htm` (`rpg2003.chm`), `lcf_audit_schema.tsv`, `lcf2xml` e dumps hexadecimais -> `docs/adr/0024-database-state-creation.md`.
  - Implementação vertical em `crates/project-core/src/lcf_lossless/database/state.rs` (`NewDatabaseState`, `append_database_state`, `database_state_record_count`), `crates/project-core/src/change_set/database/state.rs` (`CreateStateOperation`, `validate_state_creation`, `validate_state_creation_linkage`), `crates/project-core/src/inspect.rs` (`StateInfo` com 42 campos), `crates/transaction-store/src/recompute.rs` e `crates/mcp-server` (`handlers/database/state.rs`, `tools/proposal.rs`, `tools/changeset.rs`).
  - Atualização de `plugins/sgd-maker-ai-studio/` (`proposal-v1.schema.json` com `"required": ["kind"]`, `changeset-v1.schema.json`, `SKILL.md`, `plugin.json` `0.3.47`), `crates/mcp-server/src/main.rs` (`0.3.47`) e allowlist de `AGENTS.md` (`database.state.create`).
- **R10.09.05–R10.09.07 (Ciclos transacionais QA, runtime `RPG_RT.exe` e integração cruzada):**
  - Estado prejudicial (`Bleed #11`, `tx-e1ab8694c9d6dad1106d8620`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:35af663a...80f3...`, `restored = before`. No `RPG_RT.exe`: Status exibe `State: Bleed` em vermelho (`color: 5`) com `DEF 59 -> 29 (-30)`; no Turn 1 de batalha reduz HP/MP (`514 -> 465`, `45 -> 43`) com animação de estado.
  - Estado benéfico (`Focus #12`, `tx-18828e507b6a9acc8c4a434f`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:2905e495...24a59`, `restored = before`. No `RPG_RT.exe`: Status exibe `State: Focus` com `ATK 69 -> 138 (+69, 2x)`; no Turn 1 de batalha regenera HP (`414 -> 448`).
  - Integração cruzada (`CROSS_TXS`: `tx-dfb8981e3506fe693d51fb5e`, `tx-b948f8ed97d2c4d639c0cad4`, `tx-c8a1e83e3760a15d508f1887`, `tx-e77546a1df46ddcfda87d128`): criação combinada de `Bleed #11` + `Focus #12` + `Medicine #85 Bandage` (cura `Bleed -> Normal`, `DEF 29 -> 59` validado em `RPG_RT.exe`) + `Accessory #86 Bleed Ward` (`applied = sha256:4ccc2261...f207e`) com `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`.
- **R10.09.08 (CI fixture, auditoria semântica de `States` e testes negativos):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com chunk sintético `0x12` (`State #1 Death`, `State #2 Bleed`, `State #3 Focus`).
  - `scripts/qa_lcf_semantics.py` (`xml_state` + `expected_states`) e `scripts/test_qa_lcf_semantics.py` (`test_state_semantics_and_negative_mismatches`) validados com `0` divergências em `fixtures/ci/minimal-lcf` (`inspected_states: 3`, `475` valores comparados) e na fixture QA local (`inspected_states: 10`, `5017` valores comparados).

## 2026-12-18 — R10.08-D (`Special` `type = 9`, `Switch` `type = 10`, fechamento de 12 gates runtime e coexistência `0..=10`) — PASS

- **R10.08-D.00 & D.01 (lock `fcntl.flock`, allowlist e auditoria LCF):**
  - `scripts/session_lock.py` endurecido contra TOCTOU com `fcntl.flock` + gravação atômica (`mkstemp` + `fsync` + `os.replace`) e `3` testes multiprocesso/SIGKILL em `scripts/test_session_lock.py`.
  - Allowlist de `AGENTS.md` atualizada com `database.item.create` e `Adendo R10.08-D.01` registrado em `docs/adr/0023-database-item-creation.md` (`Special` `type = 9`, `Switch` `type = 10`).
- **R10.08-D.02 (`Special`, `item_type: "special"`, `type = 9`):**
  - Implementação vertical (`lcf_lossless/database/item.rs`, `change_set/database/item.rs`, `change_set/mod.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`) + testes positivos/negativos/borda.
  - Ciclo transacional QA (`tx-a467e5e28dfa3607837eff00`): `Scroll of Shock` (`ID 85`, `skill_id: 7`, `uses: 1`, `using_message: 1`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="9"`, `skill_id="7"`.
  - Homologação runtime `RPG_RT.exe`: executou `Shock` em combate (eliminando 3 Slimes) e consumiu estoque `2 -> 1 (-1)` em `Save01.lsd`.
- **R10.08-D.03 (`Switch`, `item_type: "switch"`, `type = 10`):**
  - Implementação vertical (`lcf_lossless/database/item.rs`, `project/refs.rs` com `"switches"`, `change_set/database/item.rs`, `change_set/mod.rs`, schemas e `SKILL.md`) + testes positivos/negativos/borda.
  - Ciclo transacional QA (`tx-b6924a07ffcbbfc04365b3ed`): `Signal Flare` (`ID 85`, `switch_id: 1`, `occasion_field: true`, `occasion_battle: false`), `before_sha256` = `restored_sha256`, `lcf2xml` `type="10"`, `switch_id="1"`.
  - Homologação runtime `RPG_RT.exe`: `Signal Flare` acionou `Switch #1` (`None/F -> T`) e consumiu `2 -> 1 (-1)` em `Save01.lsd`.
- **R10.08-D.04 (12 gates funcionais acumulados em runtime real `RPG_RT.exe`):**
  1. `Medicine` (`Antidote QA`) curando `Poison`: `states ['0','1',...] -> ['0','0',...]`, estoque `2 -> 1`.
  2. `Book -> Shock` em combate (`Tome of Shock`, `inv: None`, `skills: ['7', '37']`, eliminando Slime em combate) + consumo de MP de `Heal II` (`sp_cost: 6`) validado em `RPG_RT.exe`.
  3. Load real de `Save01.lsd` → `Save02.lsd` via `OpenLoadMenu` (`5001`) em `RPG_RT.exe`: `Book` manteve `skills: ['7']`; `Material` manteve `hp_mod=30, sp_mod=10, attack_mod=5, defense_mod=4, spirit_mod=3, agility_mod=2`.
  4. `Material` próximo aos limites nativos: teto `hp_mod 9400 -> 9900`, `attack_mod 920 -> 970`; piso `0 -> -500 / -50`.
  5. `Cursed` (`Cursed Ring`): `equipped ['17','0','55','0','85']` mantido após tentativa de desequipar no menu `Equip`.
  6. `Half SP Cost` (`Half MP Charm`): `Heal II` consumiu `SP 43 -> 37 (-6)` sem item vs `43 -> 40 (-3)` com item equipado.
  7. `Prevent Critical` (`Crit Guard`, Slime `critical_hit=T, crit_chance=1`): `HP 514 -> 486 (-28)` sem item vs `514 -> 512 (-2)` com item equipado.
  8. `Raise Evasion` (`Evasion Cloak`, 5 turnos): `HP 514 -> 496 (-18)` sem item vs `514 -> 502 (-12)` com item equipado.
  9. `No Terrain Damage` (`Float Boots`, `Damage Floor`): `HP 514 -> 510 (-4)` sem item vs `514 -> 514 (0)` com item equipado.
  10. `Element Guard` (`Fire Ward`, `attribute_ids: [5]` contra `Fire Breath`): `HP 514 -> 495 (-19)` sem item vs `514 -> 505 (-9)` com item equipado.
  11. `Special` (`Scroll of Shock`): execução de `Shock` + consumo `2 -> 1`.
  12. `Switch` (`Signal Flare`): `Switch #1 F -> T` + consumo `2 -> 1`.
- **R10.08-D.05 (coexistência integrada `0..=10`):**
  - 11 transações sequenciais (`IDs 85..=95`, tipos `0..=10`) verificadas via `lcf2xml` (`95` itens) e `11` `recover` + `undo` reversos restaurando `sha256:f5a4d9cc...30885cde`; `GateReport` `PASS`, `ZERO_RESIDUAL_PROCESSES`.
- **R10.08-D.06 (CI, plugin `0.3.46` e gates locais):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido para `710` bytes (`9` itens, incluindo `Special #8` e `Switch #9`), testes negativos em `scripts/test_qa_lcf_semantics.py`, plugin `0.3.46`, `qa_lcf_semantics.py` `pass` (`348` valores em `minimal-lcf` e `4596` valores na fixture QA local), `25` testes Python OK, `cargo fmt/clippy/test/build --release` OK.

## 2026-12-18 — Etapa 0 + R10.08-C (`Book` `type = 7` e `Material` `type = 8`) — PASS

- **Etapa 0 (reconciliação, lock de sessão e arquivo consolidado):**
  - Reconciliação das duas execuções da `R10.08-B2` (`47126c7`) registrada abaixo com notação `antes -> depois (delta esperado)` e publicação de `consolidated-checkpoint.md` em `archive/R10.08-B2` no Drive.
  - Lock exclusivo por trilha implementado em `scripts/session_lock.py` e `scripts/test_session_lock.py` (`2` testes OK), prevenindo sessões concorrentes na mesma trilha.
- **R10.08-C.01 (auditoria LCF de `Book` e `Material`):**
  - Auditoria em `ditems.htm` (`rpg2003.chm`), `lcf2xml` (`liblcf 0.8.1`) e `audit-lcf` nos itens `10..15` (`HP Up`..`Speed Up`) da `SGD Maker QA Fixture` registrada em `docs/adr/0023-database-item-creation.md` (`Adendo R10.08-C.01`).
- **R10.08-C.02 (`Book`, `item_type: "book"`, `type = 7`):**
  - Implementação em `lcf_lossless/database/item.rs`, validação multi-erro em `change_set/database/item.rs`, `summary` em `change_set/mod.rs` e `oneOf` em `proposal-v1.schema.json` / `changeset-v1.schema.json`.
  - Ciclo transacional QA (`tx-11ccd200faa72a9230add27b`): `Book` `ID 85` (`Tome of Shock`, `skill_id: 7`, `uses: 1`, `price: 250`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="7"`, `skill_id="7"`, `actor_set="T"`.
  - Homologação runtime `RPG_RT.exe` (Xephyr `:100`, cópia descartável `probe`): `Tome of Shock` `2 -> 1 (-1)` ensinou `Shock` ao `Brian` no menu `Skills`; segundo uso duplicado manteve `Owned 1 -> 1 (0, sem consumo)`; persistência comprovada em `Save01.lsd` via `lcf2xml --2k3` (`SaveActor #1 skills="7"`, `SaveInventory item_ids="85" item_counts="1"`), independente do `change_set_undo` do LDB.
- **R10.08-C.03 (`Material`, `item_type: "material"`, `type = 8`):**
  - Implementação em `lcf_lossless/database/item.rs`, `change_set/database/item.rs`, `change_set/mod.rs`, `inspect.rs` (`max_hp_points`, `max_sp_points`, `atk_points2..agi_points2`), `scripts/qa_lcf_semantics.py` e schemas `proposal-v1` / `changeset-v1`.
  - Ciclo transacional QA (`tx-bfef018192b8ea06c624b77d`): `Material` `ID 85` (`Vitality Tonic`, `max_hp_points: 30`, `max_sp_points: 10`, `atk_points2: 5`, `def_points2: 4`, `spi_points2: 3`, `agi_points2: 2`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="8"`.
  - Homologação runtime `RPG_RT.exe` (Xephyr `:100`, cópia descartável `probe`): consumo `1 -> 0 (-1)` e aumento permanente observado em `Status`: `MaxHP 514 -> 544 (+30)`, `MaxMP 43 -> 53 (+10)`, `ATK 69 -> 74 (+5)`, `DEF 59 -> 63 (+4)`, `INT 45 -> 48 (+3)`, `AGI 43 -> 45 (+2)` com equipamentos intactos (`Club`, `Leather Armor`); persistência comprovada em `Save01.lsd` (`hp_mod=30`, `sp_mod=10`, `attack_mod=5`, `defense_mod=4`, `spirit_mod=3`, `agility_mod=2`, `item_ids=""`).
- **R10.08-C.04 (testes, fixture CI, plugin `0.3.45` e gates locais):**
  - Testes unitários positivos, negativos e de borda (`-501..501` e `-51..51`) para `Book` e `Material`; expansão de `fixtures/ci/minimal-lcf/RPG_RT.ldb` (`605` bytes, `Skill #1` + `Book #6` + `Material #7`) e testes negativos em `scripts/test_qa_lcf_semantics.py`.
  - Plugin atualizado para `0.3.45` (`plugin.json`, `crates/mcp-server/src/main.rs` e `SKILL.md`).
  - Gates locais: `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets -- -D warnings` OK; `cargo test --workspace --quiet` (`10`, `3`, `83`, `30`, `175`, `63` passed, 0 failed); `cargo build --workspace --release` OK; `unittest discover -s scripts -p 'test_*.py' -v` (`23` passed); `verify_lcf_unknown_roundtrip.py` `pass`; `qa_lcf_semantics.py fixtures/ci/minimal-lcf` `pass` (`259` valores, `inspected_items: 7`, `mismatch_counts: {}`); `qa_lcf_semantics.py` fixture QA local `pass` (`4344` valores, `inspected_items: 84`, `mismatch_counts: {}`); `git diff --check` OK; `ZERO_RESIDUAL_PROCESSES`.

## 2026-12-17 — R10.08-B2: Fechamento de `Weapon` + `Shield`, `Armor`, `Helmet`, `Accessory` — PASS limitado às capacidades comprovadas

- **Reconciliação das duas execuções em `47126c7` (`checkpoint-session-01.md` e `checkpoint-session-02.md`):**
  - **B2.01 — Fechamento de `Weapon` (`R10.08-B1` -> `PASS` limitado):**
    - Execução 01 (`Runeblade` 1H, `tx-2cb77d100b0272b8286851b1`, `after_sha256: sha256:d478319319d3394f5b577450b9220372bb9576d5387b5fbe8ea085cf9abb0a2c`, `undo_verified: true`): Battle Test eliminando Slime de `3 -> 2 (-1)` inimigos; `Greatsword` 2H (`tx-deff9af96d356fc712351428`: `two_handed: true`, `ATK 64 -> 104 (+40)`, `AGI 43 -> 38 (-5)`, slot secundário bloqueado).
    - Execução 02 (`Runeblade` 1H, `tx-cafd35773c6b54c8c947b6e9`, `undo_verified: true`): tela `Equip` do `RPG_RT.exe` com `ATK 64 -> 88 (+24)`, `DEF 59 -> 56 (-3)`, `INT 45 -> 50 (+5)`, `AGI 43 -> 45 (+2)`; em combate real (`b201_battle_v3_7.png`), `Brian` executa ataque com `Runeblade` (animação padrão `animation_id: 1`) e consumo `MP 43 -> 39 (-4, sp_cost: 4)`.
  - **B2.02–B2.05 — Proteções (`Shield`, `Armor`, `Helmet`, `Accessory`):**
    - `ProtectiveSlot::{Shield, Armor, Helmet, Accessory}` em `crates/project-core/src/lcf_lossless/database/item.rs`, `ProtectiveEquipmentFields` + `ItemKindPayload` em `crates/project-core/src/change_set/database/item.rs`, flags defensivas em `inspect.rs` e plugin **`0.3.44`** (`proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`).
    - **B2.02 (`Shield`):** `Aegis Buckler` (`tx-55133f4dcd866b0f4a764525`: `DEF 59 -> 77 (+18)`, `INT 45 -> 49 (+4)`, `AGI 43 -> 41 (-2)` no Editor RM2K3) e `Iron Buckler` (`tx-5dd4d9469a69dde7cf8aaed7`: `DEF 59 -> 73 (+14)`, `AGI 43 -> 41 (-2)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.03 (`Armor`):** `Astral Plate` (`tx-369a76a048e70e8b9d24a0f6`: `DEF 59 -> 81 (+22)`, `INT 45 -> 55 (+10)`, `AGI 43 -> 39 (-4)`, `Element Guard` Sword/Spear no Editor RM2K3) e `Steel Plate` (`tx-ce155b0b4b7171a55f7e00e1`: `DEF 53 -> 75 (+22)`, `INT 45 -> 49 (+4)`, `AGI 43 -> 39 (-4)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.04 (`Helmet`):** `Sage Circlet` (`tx-96693b9c4d5c5d54f98fd6ac`: `DEF 59 -> 71 (+12)`, `INT 45 -> 60 (+15)`, `AGI 43 -> 46 (+3)` no Editor RM2K3) e `Iron Helm` (`tx-04fefb07368deb2b505261f8`: `DEF 59 -> 69 (+10)`, `INT 45 -> 51 (+6)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.05 (`Accessory`):** `Cursed Ring` (`tx-0fc4680464c074b95d21fadf`: `ATK 69 -> 77 (+8)`, `DEF 59 -> 54 (-5)`, `INT 45 -> 57 (+12)`, `AGI 43 -> 57 (+14)` no Editor RM2K3) e `Swift Ring` (`tx-3aee530fbb826b9c1691ac50`: `ATK 69 -> 67 (-2)`, `AGI 43 -> 58 (+15)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
  - **B2.06–B2.09 — Integração, limites e CI:**
    - **B2.06:** criação sequencial de `85..89` via MCP com `undo` reverso restaurando `before_sha256` (`sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`), equipamento simultâneo dos 5 slots em `Brian` no Editor RM2K3 (`ATK 64 -> 96 (+32)`, `DEF 53 -> 103 (+50)`, `INT 45 -> 91 (+46)`, `AGI 43 -> 56 (+13)`) e no `RPG_RT.exe` (`ATK 64 -> 86 (+22)`, `DEF 53 -> 96 (+43)`, `INT 45 -> 60 (+15)`, `AGI 43 -> 54 (+11)`).
    - **B2.07:** `append_protective_equipment_roundtrips_all_slots_and_flags` e `validate_item_creation_protective_boundaries_and_invalid_references` cobrindo `-501, -500, -1, 0, 1, 500, 501`, flags e IDs inválidos (`363 passed / 0 failed / 7 ignored` em Rust).
    - **B2.08:** `fixtures/ci/minimal-lcf/RPG_RT.ldb` (`420` bytes) expandida com `5` equipamentos (`157` valores comparados, `mismatch_counts: {}`, `status: "pass"`); fixture QA local com `3672` valores comparados e `0` divergências; `20` testes Python OK em `scripts/`.
    - **B2.09:** `ZERO_RESIDUAL_PROCESSES` (`RESIDUAL_PROCS=0`) confirmado após `QaDisplaySession.close_managed_processes()`, `GateReport` (`database_equipment`) `PASS` e `Rust CI` run `50219189119` (`completed / success`).
  - **Limites transferidos para `R10.08-D`:** comprovação em runtime de flags passivas especiais (`cursed`, `half_sp_cost`, `prevent_critical`, `raise_evasion`, `no_terrain_damage`, `reverse_state_effect`) e remoção de `Poison` em campo/combate (`R10.08-A`).

## 2026-12-17 — R10.08-B1: Auditoria de Equipamentos + `database.item.create` para `Weapon` — PASS

- **Auditoria binária e documental (`ditems.htm`, `liblcf 0.8.1`, `RPG_RT.ldb`):**
  - Auditados os 5 tipos de equipamento (`Weapon` = `1`, `Shield` = `2`, `Armor` = `3`, `Helmet` = `4`, `Accessory` = `5`) no `rpg2003.chm` (`ditems.htm`), `lcf2xml` (`liblcf 0.8.1`) e hex dumps dos itens `17`, `44`, `55`, `67`, `76`, `19`, `60`, `77` e `78` do `RPG_RT.ldb` de QA.
  - Comprovado que `atk_points1..agi_points1` (`0x0b..0x0e`) aceitam `-500..=500` (omitidos se `0`, negativos em BER varint de `i32 as u32`, ex.: `-15` → `8fffffff71`), `two_handed` (`0x0f`), `sp_cost` (`0x10`, `0..=999`), `hit` (`0x11`, `0..=100`, default `90`), `critical_hit` (`0x12`, `0..=100`), `animation_id` (`0x14`), `actor_set`/`state_set`/`attribute_set`/`class_set` (`0x3d..0x42`, `0x48..0x49` como arrays `0x00`/`0x01`), `state_chance` (`0x43`, `0..=100`), `weapon_animation` (`0x45`), `animation_data` (`0x46`, `[0x01, 0x01, 0x00]`) e `ranged_trajectory`/`ranged_target` (`0x4b`/`0x4c`).
  - Atualizado [ADR 0023](adr/0023-database-item-creation.md) com o adendo completo dos 5 equipamentos e limites de `Weapon`.
- **Implementação vertical (`Weapon`, `item_type: "weapon"`, `type = 1`):**
  - `crates/project-core`: `EquipmentStats`, `NewDatabaseItemKind::Weapon` e `push_equipment_stats_chunks` em `lcf_lossless/database/item.rs`; `ItemKindPayload::Weapon` e validação multi-erro única em `change_set/database/item.rs` (incluindo checagem de `actor_ids` no contexto); exposição de campos de equipamento em `inspect.rs`.
  - `crates/transaction-store` e `crates/mcp-server`: delegam parsing/validação/aplicação ao `project-core` sem duplicação de regras.
  - `plugins/sgd-maker-ai-studio`: versão **`0.3.43`**, variantes `weapon` (`additionalProperties: false`) e categorias `animations`/`skills` em `proposal-v1.schema.json` e `changeset-v1.schema.json`, e documentação em `skills/rm2k3-authoring/SKILL.md`.
- **Expansão semântica e fixture sintética CI:**
  - `scripts/qa_lcf_semantics.py`: adicionada comparação semântica de `items` (`xml_item` + `atk_points1`, `def_points1`, `spi_points1`, `agi_points1`, `two_handed`, `sp_cost`, `hit`, `critical_hit`, `animation_id`, `state_chance`, `actor_set`, `class_set`, `state_set`).
  - `scripts/test_qa_lcf_semantics.py`: adicionado `test_weapon_semantics_pass_and_negative_mismatches_are_detected` (`19` testes Python OK).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb`: expandida com `1` `Weapon` sintética (`Iron Sword`, `ID 1`, `atk=12`, `def=-2`, `two_handed=T`) — `qa_lcf_semantics.py fixtures/ci/minimal-lcf` retornou `status: "pass"` (`58` valores comparados, `inspected_items: 1`, `mismatch_counts: {}`); na fixture QA local: `3084` valores comparados, `inspected_items: 84`, `mismatch_counts: {}`, `source_hashes_unchanged: true`.
- **Homologação funcional QA (`database_equipment`) e isolamento Wine/Xephyr:**
  - **QA-W01 (`Runeblade`, 1H, `ID 85`, `tx-4e5946191681ae4a3f8c8720`):** `atk=24`, `def=-3`, `spi=5`, `agi=2`, `two_handed=false`, `sp_cost=4`, `hit=92`, `critical_hit=15`, `animation_id=1`, `usable_actor_ids=[1]`, `usable_class_ids=[1]`. `after_sha256: sha256:eb681dd02176d8ecd1020274e65eab43c1f384c141fc79ddd8b717d82c69ec82`, `applied_revision: sha256:eef55f073c26d6beca2958bfa2ee5a1cd4638a2d0b3e84955f0d3586a3be25e3`.
  - **QA-W02 (`Greatsword`, 2H, `ID 85`, `tx-119a3e18e8af07225e0e24ab`):** `atk=40`, `agi=-5`, `two_handed=true`, `hit=85`, `critical_hit=20`, `animation_id=1`, `usable_actor_ids=[1]`. `after_sha256: sha256:6a7885e68ec5e6e4cd62a1ced514542efa77573c46852f42da10132f1303fe5c`, `applied_revision: sha256:b11dc2ba1ae422df76795bb8a64d4f09fd446f68ad3c488430f9a10253df356a`.
  - Ambos passaram em `lcf2xml --2k3`, `rpg2003.exe` (Editor RM2K3 no Xephyr `:100`), `RPG_RT.exe TestPlay`, `change_set_recover` (`project_files_modified: false`) e `change_set_undo` (`undo_verified: true`, `restored_sha256 == before_sha256` `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`), com **zero processos residuais** (`rpg2003.exe` / `RPG_RT.exe`) após `QaDisplaySession.close_managed_processes()`.

## 2026-12-17 — R10.08-A.2: Endurecimento de Segurança e Gates Determinísticos do QA Helper — PASS

- **Filesystem e identidade da fixture (`A.2.01`, `A.2.04`):**
  - Adicionados `validate_slug`, `assert_no_symlinks_in_path`, `assert_contained_within`, `safe_remove_qa_dir` e `compute_fixture_manifest` em `scripts/qa_helper.py`, removendo o hash padrão fixo e validando manifesto SHA-256 real + contenção canônica dentro de `experiments_root` sem symlinks.
- **Isolamento de processos QA/Wine (`A.2.02`):**
  - Removido `killall -9` global; `QaDisplaySession` agora rastreia processos com `start_new_session=True`, `DISPLAY`/`WINEPREFIX` dedicados e encerra apenas os grupos da sessão via `os.killpg` (`SIGTERM` com timeout antes de `SIGKILL`).
- **Gates determinísticos (`A.2.03`):**
  - `GateReport` refatorado com estados `PASS`, `FAIL`, `BLOCKED`, `NOT_RUN`, `INCOMPLETE` e gates obrigatórios por perfil (`database_item`, `database_equipment`, `database_skill`).
- **Robustez MCP, recovery e undo (`A.2.05`, `A.2.06`):**
  - `QaMcpClient` recebeu timeout explícito por chamada (`DEFAULT_MCP_TIMEOUT_SEC = 55s`) e dreno contínuo de `stderr` em thread dedicada sem deadlock.
  - `run_qa_transaction_cycle` exige `authorization_mode == "qa_automatic"`, `recovery_status == "complete"`, `project_files_modified == False`, `undo_verified == True`, `restored_sha256 == before_sha256`, preservação de arquivos não envolvidos e executa `change_set_recover` antes de decidir por `undo` em falhas pós-`apply`.
- **Testes negativos e integridade (`A.2.07`, `A.2.08`):**
  - `scripts/test_qa_helper.py` expandido para `7` testes (suíte Python total: `18` testes OK).
  - `crates/` e `plugins/sgd-maker-ai-studio/` (`0.3.42`) inalterados byte-a-byte em relação a `0e555b6`.

## 2026-12-17 — R10.08-A.1: Gate Semântico LCF + QA Helper Reutilizável — PASS

- **Causa raiz das 76 divergências (`pages.condition: 38`, `pages.graphic: 38`):**
  - `crates/project-core/src/inspect.rs` passou a expor `flags_present`, `switch_a`, `switch_b`, `variable`, `item`, `actor`, `timer`, `timer2` em `pages.condition` e `tile_id` em `pages.graphic`, enquanto `xml_page()` em `scripts/qa_lcf_semantics.py` lia as flags apenas para filtrar IDs sem incluir essas 8 chaves booleanas nem `tile_id` no dicionário esperado.
  - Corrigido `xml_page()` em `scripts/qa_lcf_semantics.py` para extrair os 8 campos de flags de `<EventPageCondition_Flags>` e `<tile_id>` do XML `lcf2xml`, e extraída `compare_report_semantics`.
  - Expandido `scripts/test_qa_lcf_semantics.py` com **testes negativos explícitos** (`test_negative_condition_mismatch_is_detected`, `test_negative_graphic_tile_id_mismatch_is_detected`, `test_negative_database_actor_name_mismatch_is_detected` — `7` testes OK).
  - Reexecutado `python3 scripts/qa_lcf_semantics.py "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"`: `status: "pass"`, `compared_values: 1739`, `mismatch_counts: {}`, `source_hashes_unchanged: true`.
- **Fechamento da brecha no Rust CI (`.github/workflows/ci.yml`):**
  - Adicionada fixture sintética mínima versionada em `fixtures/ci/minimal-lcf/` (`RPG_RT.ini`, `RPG_RT.ldb`, `RPG_RT.lmt`, `Map0001.lmu` com páginas contendo `condition` e `graphic`/`tile_id`), validada com `status: "pass"` (`41` valores comparados, `mismatch_counts: {}`, `source_hashes_unchanged: true`).
  - `.github/workflows/ci.yml` agora instala/cacheia `liblcf 0.8.1` e executa `unittest discover`, `scripts/verify_lcf_unknown_roundtrip.py` e `scripts/qa_lcf_semantics.py fixtures/ci/minimal-lcf`.
- **QA Helper reutilizável (`scripts/qa_helper.py` + `scripts/test_qa_helper.py`):**
  - Consolidado fluxo modular para `R10.08-B+` (cópia descartável `.sgd-maker-disposable.json`, cliente MCP `QA_AUTOMATIC`, `lcf2xml_read_ldb_record`, helpers X11 `QaDisplaySession` e relatório `build_gate_report`), documentado em `docs/QA_RUNNER_POC.md` (`14` testes Python OK).
- **Integridade de contratos:** `plugins/sgd-maker-ai-studio/` inalterado byte-a-byte em relação a `1b4461a` (`0.3.42`); `crates/project-core/Cargo.toml` mantém direção única de dependências.

## 2026-12-17 — R10.08-A: `ADR 0023` + `database.item.create` para `Common` e `Medicine` — PASS

- **Baseline e auditoria LCF:**
  - `python3 scripts/qa_lcf_semantics.py "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"` na baseline `2edd23b`: `compared_values: 1739`, `source_hashes_unchanged: true`, `status: fail` (`mismatch_counts: {"pages.condition": 38, "pages.graphic": 38}` — mesmo comportamento baseline). `python3 scripts/test_qa_lcf_semantics.py`: `3 passed`.
  - Auditoria binária via `sgd-maker audit-lcf` + `lcf2xml` (`liblcf 0.8.1`) + `ditems.htm` (`rpg2003.chm`) comprovou que `state_set` (`0x3f`/`0x40`), `actor_set` (`0x3d`/`0x3e`), `class_set` (`0x48`/`0x49`) e `attribute_set` (`0x41`/`0x42`) são arrays de bytes booleanos (`0x00`/`0x01`, 1-based), `animation_data` (`0x46`) usa `01 01 00` para itens não-arma, e os limites nativos são `price: 0..=999999`, `uses: 0..=5`, `recover_hp/sp: 0..=999`, `recover_hp_rate/sp_rate: 0..=100`, `name: 1..=20` bytes, `description: 0..=50` bytes.
- **Governança e arquitetura:**
  - Criado [ADR 0023](adr/0023-database-item-creation.md) definindo modelagem discriminada por `item_type` (`ItemKindPayload`), fatiamento `R10.08-A..D` e **fonte única de validação multi-erro** no `project-core`.
  - `crates/project-core`: `src/lcf_lossless/database/item.rs`, `src/change_set/database/item.rs` (`ExecutableOperation::CreateItem`, `validate_item_creation`, `parse_item_create_operation_value`), `src/project/apply_database.rs` e `src/project/mod.rs`. Sem dependências para crates superiores.
  - `crates/transaction-store/src/recompute.rs`: delegação direta ao `project-core` para parsing e recomputação determinística de `database.item.create`.
  - `crates/mcp-server`: `src/handlers/database/item.rs` como adaptador fino para `validate_item_creation`, habilitação em `tools/proposal.rs` (`kind: "item"`) e `tools/changeset.rs` (staging + `qa_automatic` em cópia QA descartável).
  - `plugins/sgd-maker-ai-studio`: versão **`0.3.42`**, `schemas/proposal-v1.schema.json` e `schemas/changeset-v1.schema.json` com `oneOf` discriminado por `item_type` (`common`, `medicine`) e `additionalProperties: false`, e `skills/rm2k3-authoring/SKILL.md`.
- **Homologação QA — Ciclo QA-01 (`Common`, `Rusty Gate Key`, ID `85`):**
  - Transação `tx-67635246badb3d1b54685103` (`qa_automatic`, `authorization_sha256: sha256:4b37620728aa07f86e834f28031bcad6af4ec2172564107da78f15fcc47c7f94`) na raiz `r10-08a-common-qa-20261217`.
  - `before_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256` = `sha256:4027cbd9749ba70e765cac86a655a44f337653d25f98fa13f149945ff69f274c`, `applied_revision` = `sha256:ba19e05e1262e6cc9d70dba992b8b9e5f5229afcc2e0084311507e4e07e0d0f8`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `85` itens, `name: Rusty Gate Key`, `type: 0`, `price: 0`, `description: Opens the old iron gate`.
  - Editor RM2K3 (`r10-08a-common-editor-20261217`): `01-common-item-85.png` (SHA-256 `b778ec220b77f30bbb5a16cf6c914d970dc92fb8ba5a1fea93b0a6633f291429`) exibindo `0085:Rusty Gate Key` (`Normal Goods`, `Cost: 0`).
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`) + `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Homologação QA — Ciclo QA-02 (`Medicine`, `Sunleaf Tonic`, ID `85`):**
  - Transação `tx-be652fa3000d1f3c0f84df13` (`qa_automatic`, `authorization_sha256: sha256:5ebc29c441a081087966ff0800ec7985a75919a0365df147035d5e2b8732f2c3`) na raiz `r10-08a-medicine-qa-20261217` (`price: 120`, `uses: 1`, `recover_hp: 80`, `occasion_field: true`, `cured_state_ids: [2]` `Poison`).
  - `before_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256` = `sha256:40627d43914ccef2fc5482504d2edd6bd4e6545dccbde3a5f3dcc37bc55fb282`, `applied_revision` = `sha256:d9ebe484a4f53d2f83b8820c3db4d0d3e4e7d15cc3ecbb8ef55547fba399d5ca`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `85` itens, `name: Sunleaf Tonic`, `type: 6`, `price: 120`, `recover_hp: 80`, `occasion_field1: T`, `state_set: F T`.
  - Editor RM2K3 + Test Play em clone isolado (`r10-08a-medicine-editor-20261217`):
    - `01-medicine-item-85.png` (SHA-256 `e16b53f11228479d353609dd39ed58b1437e9ae1327d39c249ebc017`): aba Items exibindo `0085:Sunleaf Tonic` (`Medicine`, `Cost: 120`, `Poison` marcado, `HP Recovery +80`, `Only usable in menu`).
    - `02-menu-hp414.png` (SHA-256 `9779d5056b643796c0e5e31fb443433469870331910313691f3aa6a22cbc292e`): Menu inicial em `TestPlay` com `Brian` em `H 414/ 514`.
    - `03-items-list.png` (SHA-256 `4be744ddf8753ac227d5522b7529d734d45ed795a3db04ea1b8d71a2216469ef`): lista de itens exibindo `Sunleaf Tonic : 1` (`Heals 80 HP and cures Poison`).
    - `04-after-heal-consumed.png` (SHA-256 `0ce232e22fd127cf2368f2da3bd578403c6df9b511ad18e320aef4d23fc2d29b`): após uso em `Brian`, exibe `Owned 0` e `H 494/ 514` (`+80 HP`).
    - `05-menu-hp494.png` (SHA-256 `bfe88844b1bb71acc08b9ebd6ccd2dc409801e60ccc480f3ae25a2cffa194ec6`): lista de itens vazia após consumo completo.
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`) + `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.

## 2026-12-17 — R10.07.5-F: higiene documental, inventário e homologação integrada

- Registros históricos **R01–R09** arquivados em [`docs/devlog/R01-R09.md`](devlog/R01-R09.md), mantendo `docs/DEVLOG.md` focado no ciclo R10+.
- Tabela completa dos `7` testes ignorados (`#[ignore]`) registrada em [`docs/QA_RUNNER_POC.md`](QA_RUNNER_POC.md), classificando amostras GUI proprietárias vs. candidatos a `easyrpg-qa`/headless.
- [`docs/ROADMAP_RM2K3_AI_STUDIO.md`](ROADMAP_RM2K3_AI_STUDIO.md) atualizado com R10.08 dividido em A–D e R10.12 como Classes e Expansão de Atores (preservando R11–R14 e MD00–MD10).
- Verificação integrada executada: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --quiet` (`354 passed / 0 failed / 7 ignored`), `cargo build --workspace --release`, `scripts/verify_lcf_unknown_roundtrip.py` (`status: "pass"`, `canonical_xml_equal: true`), `git diff 5ec3792..HEAD -- plugins/sgd-maker-ai-studio/` vazio e `git diff --check`.

## 2026-12-17 — R10.07.5-E: modularização de `mcp-server` (`tools` e `handlers`)

- `crates/mcp-server/src/main.rs` (`9827` linhas no baseline) modularizado em `crates/mcp-server/src/{main.rs, tools/{mod.rs, inspect.rs, proposal.rs, changeset.rs, narrative.rs}, handlers/{mod.rs, database/{mod.rs, skill.rs}}}`.
- Catálogo MCP (`20` ferramentas read-only, `21` staging, `25` write/QA) e snapshot de schemas preservados sem alteração; gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-D: modularização do `transaction-store`

- `crates/transaction-store/src/lib.rs` (`7284` linhas no baseline) modularizado em `crates/transaction-store/src/{lib.rs, journal.rs, recompute.rs, recovery.rs}`, mantendo `lib.rs` como fachada pública.
- `recompute.rs` passou a delegar o parsing canônico de `database.skill.create` para `sgd_maker_project_core::change_set::database::skill::parse_skill_create_operation_value`, eliminando a duplicação local em `transaction-store`.
- Gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored` incluindo `r10_07_5a_backward_compatible_journal_5ec3792_recovers_and_undoes`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-C: modularização de `change_set` e `project` (`project-core`)

- `crates/project-core/src/change_set.rs` (`2412` linhas no baseline) modularizado em `change_set/{mod.rs, preview.rs, database/{mod.rs, skill.rs}}`, expondo o helper canônico `parse_skill_create_operation`.
- `crates/project-core/src/project.rs` (`5076` linhas no baseline) modularizado em `project/{mod.rs, encoding.rs, refs.rs, apply_database.rs}`, expondo `validate_skill_creation_context` como helper canônico público para os crates superiores.
- Gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-B: modularização do codec `lcf_lossless` (`project-core`)

- `crates/project-core/src/lcf_lossless.rs` (`5906` linhas no baseline) convertido para o módulo diretório `crates/project-core/src/lcf_lossless/{mod.rs, codec.rs, ldb.rs, lmu.rs, lmt.rs, database/{mod.rs, skill.rs}}` preservando todos os re-exports públicos em `lcf_lossless/mod.rs`.
- Todos os `354 passed / 0 failed / 7 ignored` testes (incluindo golden SHA-256 e propriedades de borda BER/truncamento), `cargo fmt`, `cargo clippy -- -D warnings` e `cargo build --release` passaram sem alteração de schemas ou plugin.

## 2026-12-17 — R10.07.5-A: inventário baseline e testes de caracterização

- **Baseline pós-`5ec3792`:** `350 passed / 0 failed / 7 ignored` (`357` testes nominais inventariados). Tamanhos antes da modularização: `crates/mcp-server/src/main.rs` (`9827` linhas), `crates/transaction-store/src/lib.rs` (`7284` linhas), `crates/project-core/src/lcf_lossless.rs` (`5906` linhas), `crates/project-core/src/project.rs` (`5076` linhas) e `crates/project-core/src/change_set.rs` (`2412` linhas).
- **Duplicação de regras de `skill` mapeada:**
  - `validate_skill_creation_candidate` (`mcp-server/src/main.rs`) e `validate_skill_creation_context` (`project-core/src/project.rs`) duplicam validação de ID sequencial (`next_skill_id`), disponibilidade de `skills`, `animations` e `battler_animations`, além da sobreposição de `database_references` com `validate_skill_creation_linkage` (`project-core/src/change_set.rs`).
  - `parse_skill_create_operation` (`transaction-store/src/lib.rs`) duplica a desserialização e os defaults dos campos de `NewDatabaseSkill` em vez de delegar a `ExecutableOperation::CreateSkill` no `project-core`.
- **Testes de caracterização adicionados:** `r10_07_5a_mcp_tool_catalog_and_plugin_schemas_match_baseline_snapshot`, `r10_07_5a_lcf_ber_and_truncation_edge_properties`, `r10_07_5a_lcf_skill_and_actor_golden_sha256_stability` e `r10_07_5a_backward_compatible_journal_5ec3792_recovers_and_undoes` (`354 passed / 0 failed / 7 ignored`).

## 2026-12-17 — R10.07: criação de habilidades nativas (`database.skill.create`) — PASS

- **Baseline e escopo:** implementado a partir do commit `024358b`, habilitando `Proposal` (`kind: "skill"`), `ChangeSet` (`database.skill.create`), validação de referências/encoding/limites nativos, serialização binária lossless de `Skill` em `RPG_RT.ldb` (`crates/project-core/src/lcf_lossless.rs`), preview, recomputação transacional no `Transaction Store` (`crates/transaction-store/src/lib.rs`), exposição no `MCP Server` (`crates/mcp-server/src/main.rs`), schemas (`proposal-v1.schema.json`, `changeset-v1.schema.json`) e plugin `sgd-maker-ai-studio` (`0.3.41`).
- **Ciclo 1 — Habilidade ofensiva (`Flame Strike`, ID `135`, cópia QA `r10-07-offensive-qa-20261217`):**
  - Transação `tx-f24a87b6c6e98cf2a07b74e2` (`qa_automatic`, `sp_cost: 4`, `power: 45`, `animation_id: 56`, `scope: 0`).
  - `after_sha256` = `sha256:a760a0100d8f374d34e853377e489864072645a6e13a2f17ac4c002d2012d5e4`, `applied_revision` = `sha256:814e5fa85fb58389d7e340fc7990e738ab38fbea399f79510e862af07a63cceb`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`) e MCP `database_record_read(skills, 135)` validado.
  - Validação no RPG Maker 2003 Steam 1.1.2.1 e Battle Test em clone isolado (`r10-07-offensive-editor-20261217`):
    - `01-skills-tab-135.png` (SHA-256 `a91cb2c30dc2c1aaeee7d6b360edbbe577a49f83799cb0bb3abc8638d7cdbc98`): aba Skills exibindo `0135:Flame Strike`.
    - `02a-learning-dialog.png` (SHA-256 `51b2076725d0622a1fa2dda6c0befd8f7a3e455b7533799e3e66d9ef04638a7a`): aprendizado da skill atribuído a Brian.
    - `02-battle-skill-menu.png` (SHA-256 `aba82b4271ae2503a78a908793a43a60e98564ab96225950dd19dc957f819fa3`): menu de batalha exibindo `Flame Strike - 4`.
    - `03-battle-skill-anim.png` (SHA-256 `9960ffb94435d4501476e9c8f2b60be54e0463f49bb1ea7560018fbdf3fb2c22`): execução com dano `41` em Sylph e MP `43 -> 39`.
    - `04-battle-after-mp.png` (SHA-256 `0cc443cc33217a28d61543eb41e6c6a0e0ca6954f5b7f7a7ef7b0c2089d1def4`): MP mantido em `39`.
  - `change_set_recover` e `change_set_undo` restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Ciclo 2 — Habilidade de recuperação (`Field Mend`, ID `135`, cópia QA `r10-07-recovery-qa-20261217`):**
  - Após desfazer a tentativa inicial `tx-007471d10f449081f5bfea07` (que possuía `occasion_battle: false`), foi aplicada a transação `tx-67f1843c3d2fd948583e1e22` (`qa_automatic`, `occasion_field: true`, `occasion_battle: true`, `sp_cost: 3`, `power: 40`, `scope: 3`, `animation_id: 45`, `affect_hp: true`).
  - `after_sha256` = `sha256:a3874b2bbe42092e62eed768823d91fa5e1d9bc043d4f1e8bcb340d436a4fa28`, `applied_revision` = `sha256:47033fae38e50d4ff3e64a6ac86c564021144807d8c34e6058349b6b47c8d1d0`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `135` skills, `0135 name: Field Mend sp_cost: 3 power: 40 occasion_battle: T occasion_field: T`.
  - Validação no RPG Maker 2003 Steam 1.1.2.1 e Battle Test em clone isolado (`r10-07-recovery-editor-20261217`):
    - `01-skills-tab-135-recovery.png` (SHA-256 `5152db69e1e8faebfe81ca2e0205c1522b4547ebcab8aa387543183a1af3ad64`): aba Skills exibindo `0135:Field Mend`.
    - `02a-cmd-menu.png` (SHA-256 `3d2cab0a10b37ad1b46d4862f5863394d01ae218cc87ec014a04e8f867980256`): comando `Holy Magic` habilitado e selecionado.
    - `02-recovery-skill-menu.png` (SHA-256 `018dc630d0f614affc82708c40f609aa81c0a27ce5a068681055ecbd37d096e8`): lista exibindo `Field Mend - 3` (`Restores 40 HP to one ally`).
    - `03-recovery-anim.png` (SHA-256 `b430dfcd8b1b6f9dc9a61451cb686208c9be0306e00d91fce4e6d46f092bb90a`): conjuração em Brian exibindo número verde `90` e consumo de MP `43 -> 40`.
    - `04-recovery-after.png` (SHA-256 `012ec796945078d1e8a9f2e4f26034c026e4070ffc97de18692e1c5720da711c`): MP mantido em `40` após a animação.
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`, `retained_staged: ["tx-67f1843c3d2fd948583e1e22"]`) e `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, confirmado por `project_inspect` (`skills: 134`, revisão `sha256:66768e1fb80ec10a550d9f05949a60e3d911e7a2289a12c80a75b02ea41f00b6`).
- **Observações e limites:** nenhum projeto real foi modificado e transações humanas legadas não foram alteradas. A próxima evolução recomendada da R10 é **R10.08 (`database.item.create`)** para criação de itens nativos do zero reutilizando a mesma infraestrutura transacional.

## 2026-12-17 — R10.06: equipamento em runtime e Battle Test da Exploradora

- **Clone isolado (`r10-06-battle-test-20261217`):** derivado de
  `r10-06-profile-compatible-editor-20261217` para validar os dois gates
  restantes em runtime sem alterar os clones anteriores, a raiz transacional
  ou a fixture-base.
- **Equipamento da Exploradora em Test Play:** `RPG_RT.exe TestPlay Window`
  abriu o menu (`02a-menu-equip-selected.png`) e exibiu a tela **Equipment**
  da própria `Exploradora` (`02b-exploradora-equipment.png`, SHA-256
  `cd491bc17ab4676cf3ae071d43b5eea485ba1a2fcdda5de558028e0384a6e38c`), com
  `Weapon: Club`, `Bodygear: Leather Armor`, demais slots vazios e atributos
  `ATK 66`, `DEF 56`, `INT 50`, `AGI 49`.
- **Battle Test (`Grassland 1`, `Party Size: 2`):** no `rpg2003.exe`, a aba
  **Troops** → **Battle Test** iniciou o combate lateral com `Brian` (HP 514,
  MP 43) e `Exploradora` (HP 514, MP 52, battler animation ID 22 `Female 1`)
  em `03d-battle-active.png` (SHA-256
  `95296ad47bbe24ab194aa8eef6bf726376d895ae7ea9cb5b50577fd9d9e6b662`). A barra
  ATB da `Exploradora` carregou primeiro (Agilidade 49 > 43), exibindo seu
  menu de comando de combate ativo em `03e-battle-action.png` (SHA-256
  `0bde5af563656cfdb56a55c2e39536f4eb9f36d604c1c15494055fd07b5ed79e`). O
  processo `RPG_RT.exe` foi encerrado ao término do ensaio.
- **Escopo R10.06:** com o ciclo `tx-d6b1d3953934422c9e2e9bf4` (`qa_automatic`,
  apply/recover/undo/pós-Undo), leitura no editor, menu/skills, equipamento da
  `Exploradora` em runtime e `Battle Test` validados, o gate funcional de
  **R10.06** fica **PASS** para a criação tipada de ator no perfil compatível
  em cópia QA descartável (mantendo os limites de `tx-9014176ff7f1709e3e067543`
  na raiz `r03-dialogue` e de projetos reais bloqueados).

## 2026-12-17 — R10.06: ciclo QA compatível `tx-d6b1d3953934422c9e2e9bf4` (`qa_automatic`)

- **Raiz QA limpa (`r10-06-profile-compatible-qa-20261217`):** a transação
  `tx-d6b1d3953934422c9e2e9bf4` criou `Exploradora` ID 2 (`Ruinas`, classe 17
  `Ninja A`, níveis 1–99, curvas explícitas, `Actor4` índice 0, `Actor2` índice 8,
  animação de batalha 22, habilidades `Heal I` 36 e `Escape` 72 no nível 1, e
  apenas equipamentos compatíveis `Club` 17 e `Leather Armor` 55).
- **Fluxo `qa_automatic`:** `change_set_preview` → `change_set_stage` →
  `liblcf 0.8.1` readback (`f5a4d9cc…30885cde` → `fdef4689…9da0a8ee`, demais
  registros semanticamente iguais) → `change_set_approve` (`authorization_mode=qa_automatic`,
  `authorization_sha256=sha256:cef539a4…ffd02f2`) → `change_set_apply`
  (`atomic_replace=true`, `backup_verified=true`, revisão `35eb6bfe…179af33`) →
  `project-core-readback` → `change_set_recover` → `change_set_undo`
  (`undo_verified=true`, `restored_sha256=sha256:f5a4d9cc…30885cde`).
  `actors-after-undo.json` confirmou apenas `Brian` ID 1 na revisão
  `0a691095…17f48fa5`.
- **Editor e Test Play (`r10-06-profile-compatible-editor-20261217`):** o RPG Maker
  2003 exibiu `0002:Exploradora` (`exploradora-database.png`) com `Club`,
  `Leather Armor`, `(None)` nos demais slots, `Heal I` e `Escape`. Em Test Play,
  com o menu habilitado no clone, o menu abriu exibindo `Exploradora` / `Ruinas`
  (L1, HP 514/514, MP 52/52) e `Heal I` com custo 3 MP (`test-play-skills.png`,
  `test-play-equipment.png`). A captura `exploradora-equipment.png` ainda mostra
  a tela de equipamento de `Brian`, e não houve `Battle Test` / combate para
  `Exploradora` nesta bateria.
- **Pós-Undo (`r10-06-post-undo-qa-20261217`):** o editor e o Test Play abriram no
  clone pós-Undo (`editor-post-undo-open.png`, `test-play-post-undo.png`) com
  50 arquivos no manifesto e `RPG_RT.ldb` restaurado em `f5a4d9cc…30885cde`.
- **Verificações do workspace (commit `6657da1`):** `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `LD_LIBRARY_PATH=/home/joaofagner/.local/lib SGD_MAKER_LCF2XML=/home/joaofagner/.local/bin/lcf2xml cargo test --workspace --quiet`
  (347 aprovados, 7 ignorados, 0 falhas), `cargo build --workspace --release` e
  `git diff --check` passaram. Plugin `0.3.40` instalado no cache do Codex;
  `sgd-maker doctor mcp-qa` ainda acusa `MCP_STALE_BINARY` nos processos antigos
  do Codex Desktop, e `tx-9014176ff7f1709e3e067543` permanece `applied` em modo
  humano na raiz `r03-dialogue`.

## 2026-12-17 — R10.06: preflight release read-only após restart do MCP

- **Desktop ativo:** após o restart reportado, a conexão `sgd-maker-r03-qa`
  continua sem `database_catalog_list`, `database_record_read` ou
  `narrative_memory_search` no catálogo exposto a esta conversa. Não foi usada
  para staging, approval, apply, recovery ou undo.
- **Processo independente:** iniciei `target/release/sgd-maker-mcp` somente com
  `--project` apontando à raiz QA R10 e `--memory-store` existente, sem
  `--staging-root` nem `--write-root`. O catálogo expôs 26 ferramentas,
  incluindo leitura do banco e busca narrativa. `project_inspect` confirmou o
  projeto `sha256:0b136ce…fa3fdab`, revisão
  `sha256:0a691095…17f48fa5`, snapshot consistente e nenhum diagnóstico;
  `actor_list` retornou somente Brian ID 1. O LDB segue no hash original
  `f5a4d9cc…30885cde`; `tx-cd5090bf08ee1bf34ac171ed` continua `undone`.
- **Referências:** a revisão contém 18 classes, 63 equipamentos e 134
  habilidades. Leituras seletivas confirmaram `Hero A` ID 1, `Heal I` ID 36,
  `Club` ID 17, `Wood Shield` ID 44, `Leather Armor` ID 55 e `Leather Hat`
  ID 67. São referências existentes, não uma seleção ou autorização de perfil.
- **Memória narrativa:** consultas read-only pelo ID 16 e pelos termos
  `Exploradora`, `Ruinas` e `ruínas` retornaram zero resultados na memória
  disponibilizada ao processo. O conceito QA continua não canônico; nenhuma
  Proposal foi vinculada a memória aprovada nesta checagem. O processo reportou
  encoding `unverified` nesta revisão, sem base para texto não ASCII.
- **Limite:** o release independente comprova catálogo e leitura local, não
  autoria pelo Codex Desktop. Nenhum draft novo, staging ou bundle foi criado.
  Ensaiar um perfil de classe/equipamento além do registro em branco requer
  transação QA específica e autorização própria antes de approval/apply.

## 2026-12-17 — R10.06: tentativa de abrir o menu no Test Play

- **Ensaio read-only:** reiniciei `RPG_RT.exe TestPlay Window` no clone
  independente `r10-06-playability-20261217`, com Xephyr `:100`, prefixo Wine
  isolado e `LIBGL_ALWAYS_SOFTWARE=1`. A janela identificou a fixture QA e
  exibiu o mapa e a party configurados anteriormente no editor.
- **Resultado:** `Escape`, `X` e clique direito não abriram o menu. A captura final
  `r10-runtime-menu-noop-20261217.png` tem SHA-256
  `f1cd846b9518c3d6dd99d70e50312144fb0f004aed18f29e4bb1063f78aea869`; o
  relatório `r10-menu-probe-report-20261217.json` registra os limites. Não
  interpreto a tentativa como validação de classe, equipamento ou status.
- **Integridade:** após encerrar o runtime normalmente, os hashes do clone
  coincidem com os valores imediatamente anteriores ao ensaio: LDB
  `a8048a2e…a3ba08e`, LMT `bb67f735…b84636e4`, `Map0001.lmu`
  `e7c5fe03…750caf04` e `Map0002.lmu` `b24ea023…ac810e4f`. A raiz transacional
  permanece `undone`, LDB `f5a4d9cc…30885cde`; projeto Steam e fixture-base não
  foram usados pelo runtime.
- **Leitura MCP pelo Desktop:** a conexão QA respondeu no mesmo projeto e
  revisão da fixture-base, `snapshot_consistent=true`, sem diagnósticos;
  `actor_list` retornou somente Brian ID 1. A própria conexão informa que
  narrative-memory tools não foram habilitadas ao iniciar o processo. Portanto,
  essa chamada read-only confirma acesso contextual a dados QA, mas não o fluxo
  de memória narrativa aprovado da meta.
- **Verificações locais (2026-12-17):** `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `LD_LIBRARY_PATH=/home/joaofagner/.local/lib SGD_MAKER_LCF2XML=/home/joaofagner/.local/bin/lcf2xml cargo test --workspace --quiet`,
  `cargo build --workspace --release` e `git diff --check` passaram. Resultado
  da suíte: 346 testes passaram, 7 foram ignorados, nenhum falhou. O commit
  `628f22a` foi enviado à `main`; CI #292 passou.
- **Estado:** gate de menu/status não verificado; movimento em campo permanece
  comprovado apenas para o clone configurado manualmente. R10.06 segue parcial.

## 2026-12-17 — R10.06: compatibilidade de equipamento do ator

- **Lacuna corrigida:** a validação de `initial_equipment` conferia a categoria
  e o slot, mas ignorava as listas de atores/classes autorizados pelo item.
  Project Core agora lê os bitsets `actor_set` e `class_set` do XML produzido
  pelo liblcf e os vincula ao snapshot; valores malformados geram diagnóstico.
- **Regra:** quando `class_set` contém bits, a classe proposta precisa estar
  marcada. Se não há lista de classe, uma lista `actor_set` não vazia restringe
  pelo próximo ID do ator. Bitsets ausentes/vazios não declaram uma allowlist.
  A leitura usa ID LCF 1 no primeiro bit. A Proposal rejeita item/categoria
  ausente, classe incompatível e ator incompatível; nenhuma validação converte
  incerteza em permissão.
- **Evidência de leitura:** uma cópia temporária da fixture-base
  (`RPG_RT.ldb` original `sha256:f5a4d9cc…30885cde`) foi convertida com liblcf
  0.8.1. O registro `Club` contém conjuntos por ator e classe; `Wood Shield`
  tem `actor_set` não marcado e `class_set` preenchido. Esses dados justificam
  preservar e consultar os dois campos sem alterar o LDB da fixture.
- **Testes direcionados:** o Project Core confirma parsing e transferência dos
  bitsets ao contexto; o MCP confirma que classe permitida supera o conjunto
  legado de ator, classe não permitida é rejeitada e restrição por ator também
  é aplicada. A suíte completa será registrada após a execução final.
  `cargo test --workspace --quiet` passou (346 aprovados, 7 ignorados,
  0 falhas).
- **Limite:** isto valida referências estruturais dos bitsets, não a tela de
  configuração de equipamento nem equipar/usar no Test Play do RPG Maker. O
  perfil Exploradora da transação `tx-cd5090bf08ee1bf34ac171ed` não tinha
  equipamento inicial e permanece `undone`; não houve nova escrita LDB. R10.06
  continua parcial.

## 2026-12-16 — R10.06: detalhe seletivo das poses de batalha

- **Implementação:** `database_record_read(battler_animations, id)` agora
  inclui poses do registro selecionado com ID, nome e `battler_name` tal como
  referenciado no LDB. `database_catalog_list` permanece resumida para manter
  paginação compacta.
- **Limite:** esses nomes são referências semânticas do LDB; não comprovam
  existência do arquivo no projeto/RTP nem compatibilidade no editor/runtime.
  A alteração é read-only e não habilita staging de `database.actor.create`.
- **Testes:** `cargo test -p sgd-maker-project-core` passou (158 aprovados,
  5 ignorados). `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (339 aprovados, 7 ignorados),
  `cargo build --workspace --release` e `git diff --check` passaram.
- **Cobertura direcionada:** parsing de poses com e sem battler associado e
  leitura seletiva verificam campos e ausência de poses no catálogo resumido.
- **Leitura real:** processo MCP release iniciado com `--project` somente
  (sem flags de escrita) anunciou 20 ferramentas. Na fixture QA, retornou
  snapshot consistente, projeto `SGD Maker QA Fixture`, ID
  `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`,
  revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
  `database_record_read(battler_animations, 22)` listou 12 poses preenchidas,
  com referências `Woman1 A` e `Woman1 B`; `asset_list` contém ambas como
  `battler_name` provenientes do LDB. Isso não prova existência de arquivos
  gráficos no projeto/RTP.
- **Desktop:** os processos configurados para `sgd-maker-r03-qa` ainda apontam
  para executável removido (SHA-256 `3c11264a…c3c57202`), enquanto o release
  atual tem SHA-256 `15dbfd23…f4414dcc`. `codex plugin add sgd-maker-ai-studio
  --marketplace sgd-maker-local --json` atualizou o cache local de 0.3.21 para
  0.3.35, confirmado por `codex plugin list` e hash da skill instalada igual ao
  repositório. O processo ativo ainda não recarregou o novo binário; a evidência
  desta seção continua sendo do processo independente, não do catálogo ativo do
  Codex Desktop.
- **Verificação após restart:** o usuário reiniciou a conexão QA por Settings →
  MCP servers → Restart. A chamada read-only `project_inspect` respondeu com a
  identidade e revisão esperadas da fixture QA e `snapshot_consistent=true`, mas
  os processos continuaram apontando para o inode removido. O catálogo desta
  conversa ainda não anuncia `database_catalog_list` nem
  `database_record_read`; portanto a leitura de pose descrita acima permanece
  evidência exclusiva do processo release independente. Nenhuma ferramenta de
  staging, approval, apply, recovery ou Undo foi chamada.
- **Gate:** R10.06 continua preview-only no MCP; staging, apply, editor e Test
  Play do ator criado continuam pendentes. Nenhuma homologação funcional foi
  inferida dos testes automatizados.

---

- **Arquivo histórico (R01–R09):** ver [docs/devlog/R01-R09.md](devlog/R01-R09.md).

---

---

## R10.10.00 — Fechamento de R10.09.5 (ArcaneMend sem vs. com ArcaneWard + Matriz 6 Camadas) (2026-12-18)

- **Evidência runtime (`RPG_RT.exe`, `:100`, `ArcaneQA #18` `c_rate=300%`, `d_rate=50%`, `ArcaneMend #135` `power=22`, `attribute_effects=[18]`, ensinado via `ArcaneBook #86`):**
  - **Controle (sem `ArcaneWard #85`):** `Brian` HP `414/514 -> 480/514` (`+66 HP`).
  - **Tratamento (com `ArcaneWard #85` equipado, `attribute_set=[18]`):** `Brian` HP `414/514 -> 424/514` (`+10 HP`), redução de `+66` para `+10` (`-56 HP` no ganho, ~6,6x menor).
  - Processo QA encerrado sem residuais (`:100` parado).
- **Matriz de contratos `Attribute` nas 6 camadas:**
  - Adicionado `attribute_create_mcp_rejects_invalid_payload_and_wrong_project` em `crates/mcp-server/src/main.rs` cobrindo rejeição MCP para payload inválido e projeto errado.
  - `python3 scripts/cargo_test_summary.py`: `379 passed, 0 failed, 7 ignored` (`sgd-maker`: 10, `sgd-maker-bridge`: 3, `sgd-maker-mcp`: 85, `sgd-maker-narrative-memory`: 30, `sgd-maker-project-core`: 186, `sgd-maker-transaction-store`: 65).
  - `python3 -m unittest discover -s scripts -p 'test_*.py' -v`: `33 tests OK` (incluindo `test_state_schemas.py`, `test_qa_lcf_semantics.py`, `test_qa_helper.py`, `test_qa_runner_reporting.py`, `test_session_lock.py`).

---

## R10.10 — Criação Tipada de Inimigos (`database.enemy.create`) — PASS (2026-12-18)

- **Escopo implementado (`R10.10.01`–`R10.10.04`):**
  - `docs/adr/0026-database-enemy-creation.md` documentando chunks LCF `0x0e` (`Enemy`) e `0x2a` (`EnemyAction`), defaults omitidos e política de `battler_name`.
  - Codec lossless em `crates/project-core/src/lcf_lossless/database/enemy.rs`, expansão de `inspect::EnemyInfo` + `EnemyActionInfo`, validação centralizada em `crates/project-core/src/change_set/database/enemy.rs`, integração em `change_set/mod.rs`, `project/mod.rs`, `project/apply_database.rs`, `transaction-store/src/recompute.rs`, `mcp-server/src/handlers/database/enemy.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `rm2k3-authoring/SKILL.md`, `AGENTS.md` allowlist e plugin `0.3.49`.
- **Ciclos QA e Runtime (`R10.10.05`–`R10.10.07`):**
  - **R10.10.05 (`IronSlimeQA #116`):** `tx-2ae609efb5b5ebdd51f3f8e4`, `before_sha256: sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256: sha256:c13157fe5bfd46854dc79c4ffa4e3e6bc1f7e28301a5bacbbb461f7ef29edfde`, `lcf2xml` + `recover` + `undo` restaurando exatamente `before_sha256`. Em cópia runtime separada (`RPG_RT.exe` `:100`), combate real contra `IronSlimeQA #116` (sprite `Slime`, ação física causando dano em `Brian` `514 -> 512 HP`).
  - **R10.10.06 (`ArcaneDrakeQA #116`):** `tx-0b0c64bd790dd569d15b0359`, `after_sha256: sha256:1f093a567753c84ffbbd487789d230428a89557d698a47c7fceb5c183b6359fa` (`levitate=true`, `critical_hit=true`, `critical_hit_chance=15`, `drop_id=1`, `drop_prob=75`, `state_ranks=[1,3,2]`, `attribute_ranks=[0,2,4,2]`, `actions[0] kind=1 skill_id=15`), `lcf2xml` + `recover` + `undo` restaurando `before_sha256`.
  - **R10.10.07 (Cadeia cruzada `Attribute #18 ShadowQA` -> `State #11 HexQA` -> `Item #85 HexShardQA` -> `Skill #135 ShadowHexQA` -> `Enemy #116 HexWraithQA`):** `tx-b6c5a392d7e91aed6830a7b0` -> `tx-9e0e182de1a671cfc721611e` -> `tx-7ba6d39e8d662c3bdaf16339` -> `tx-e914a405ebae0d2b19e38bc7` -> `tx-340e8eb297fe443791b192e1`, `lcf2xml` confirmado e **undo reverso** integral restaurando exatamente `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Cobertura (`R10.10.08`):**
  - Testes adicionados nas 6 camadas (`project-core` codec + validation, `mcp-server`, `transaction-store`, `test_state_schemas.py`, `qa_lcf_semantics.py`, `test_qa_lcf_semantics.py`).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com 2 inimigos sintéticos (`SynthSlime #1` e `SynthCaster #2`); `qa_lcf_semantics.py` com `535` valores comparados em `minimal-lcf` e `7668` valores na fixture QA completa (`0` mismatches).

---

## R10.11.00 — Fechamento Definitivo Runtime da R10.10 (PASS) (2026-12-19)

- **3.1 `IronSlimeQA #116` (`tx-eef30babfe79256a2502b7b3`) — Derrota, EXP, Gold e Drop:**
  - Combate real no `RPG_RT.exe` (`:100`) até derrota completa e gravação em `Save01.lsd` (`lcf2xml` readback): `EXP 0 -> 40 (+40)`, `Gold 0 -> 25 (+25)`, `Item #1: 0 -> 1` (`drop_id=1`, `drop_prob=100`). `recover` e `undo` restauraram `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **3.2 `ArcaneDrakeQA #116` (`tx-0344979db41f8aca91bb64fe` / `tx-1027aa0109135ff6c7c5c1df`) — IA, `attribute_ranks` e `state_ranks`:**
  - IA executou `skill_id=15` (`Pollen (Provoke)`) em combate real no `RPG_RT.exe`.
  - Controle ofensivo com `FireHexTest` (`Attr #5 Fire` + `State #2 Poison`, `power=50, variance=0, hit=100%`): contra `ArcaneDrakeVuln` (`Fire Rank A=200%`, `Poison Rank A=90%`) causou **`46`** de dano; contra `ArcaneDrakeRes` (`Fire Rank E=0%`, `Poison Rank E=0%`) resultou em **`Miss`** (`0` dano e `0` estado).
- **3.3 Cadeia de 5 Entidades (`ShadowQA #18 -> HexQA #11 -> HexShardQA #85 -> ShadowHexQA #135 -> HexWraithQA #116`):**
  - TXs `tx-07bf36f68bce6c5856f891a1`, `tx-a23694138d9d412fc5d22763`, `tx-5bb306084d4e85034ad378cb`, `tx-4b230cf653142f74f2edca20`, `tx-4af739596186da1d960e09b5`.
  - Em `RPG_RT.exe`, `HexWraithQA #116` executou `ShadowHexQA #135`, foi derrotado (`You won!`), e `Save01.lsd` comprovou `EXP 0 -> 85 (+85)`, `Gold 0 -> 60 (+60)` e drop `Item #85 (HexShardQA): 1`.
  - `change_set_recover` (`recovery_status: "complete"`) e `change_set_undo` reverso restauraram `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Status final `R10.10`:** promovida a **PASS definitivo**.

---

## R10.11 — Criação Tipada de Grupos de Monstros (`database.troop.create`) — PASS (2026-12-19)

- **Escopo implementado (`R10.11.01`–`R10.11.08`):**
  - `docs/adr/0027-database-troop-creation.md` documentando chunks LCF `0x0f` (`Troop`), `TroopMember` (`0x02`), `terrain_set` (`0x04`/`0x05`), `appear_randomly` (`0x06`), `TroopPage` (`0x0b`), `TroopPageCondition` (flags 16-bit LE) e escopo homologado de `EventCommand` de batalha (`show_message`, `control_switches`, `control_variables`, `enemy_appear`).
  - Codec lossless em `crates/project-core/src/lcf_lossless/database/troop.rs`, expansão de `inspect::TroopInfo` + `terrains` em `inspect.rs` e `refs.rs`, validação multi-erro centralizada em `crates/project-core/src/change_set/database/troop.rs`, integração em `change_set/mod.rs`, `project/mod.rs`, `apply_database.rs`, `transaction-store/src/recompute.rs`, `mcp-server/src/handlers/database/troop.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`, `AGENTS.md` allowlist e plugin `0.3.50`.
- **Homologação transacional e runtime (`R10.11.09`):**
  - **Multi-membro (`MultiSlimesQA #89`, `tx-9f76172d4ba23c3227fc7399`):** `before_sha256: sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256: sha256:e5bade70672709ddb0eda5fe2f53686a3a6541b0b9ecfe49518641e756ebf553`, `lcf2xml` + `recover` + `undo` restaurando `before_sha256`.
  - **Página condicionada (`AmbushEventQA #89`, `tx-34108910501446f6944429f9`):** `after_sha256: sha256:30b62af1da5ab283633ea6b24fa6040c929420797f0ff70a60726e5dd78f57e1`, `lcf2xml` + `recover` + `undo` restaurando `before_sha256`. Em `RPG_RT.exe` (`:100`), evento de Turno 0 disparou `"TroopQA Ambush!"`, ativou `Switch #1 = T` e revelou o membro 2 (`invisible: true`).
- **Cobertura e CI (`R10.11.10`):**
  - Matriz 6 camadas completa (`project-core`, `lcf_lossless`, `mcp-server`, `transaction-store`, `test_state_schemas.py` `TroopSchemaTests`, `qa_lcf_semantics.py` + `test_qa_lcf_semantics.py` e runtime `RPG_RT.exe`).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com 2 tropas sintéticas (`SynthTroop1` e `SynthAmbush`); `qa_lcf_semantics.py` com `552` valores em `minimal-lcf` e `8373` valores na fixture QA completa (`0` mismatches).

---

## R10.12 — Implementação inicial de Classes e expansão de Atores (2026-12-20)

- **Diretriz QA reafirmada (2026-12-20):** o mandato permanente de autonomia em QA foi alinhado em `AGENTS.md`, README, ADR 0011 e skill `rm2k3-authoring`. Não haverá pedidos conversacionais repetidos para ciclos autorizados de cópias descartáveis e operações já implementadas. A diretriz não amplia allowlists, não gera recibo humano, não configura o host e não substitui os recibos técnicos nem as validações de cada transação.
- Atualizada a diretriz QA em `AGENTS.md`: autonomia permanente se limita a raízes descartáveis marcadas; não equivale a aprovação humana/recibo; `QA_AUTOMATIC` depende de processo dedicado, escopo e allowlist tipado. `database.class.create` foi adicionado ao allowlist.
- Implementados `database.class.create` no Project Core (modelo/validação multi-erro e codec lossless), leitura ampliada de `ClassInfo`, vínculo da proposta, schemas, handler MCP, recomputação no Transaction Store e plugin 0.3.51. A expansão opcional de ator preserva o contrato anterior e valida referências de classe/equipamento, os bitsets `actor_set` e `class_set`, arma de duas mãos com escudo e aprendizados.
- Evidência sintética nesta revisão: `cargo test -p sgd-maker-project-core` passou com 193 aprovados e 5 ignorados; `cargo test -p sgd-maker-mcp` passou com 87 aprovados e 1 ignorado; `cargo test -p sgd-maker-transaction-store class_create_qa_transaction_stages_applies_recovers_and_undoes_exact_ldb` passou, exercitando stage, QA authorization, apply, recovery sem escrita e undo com igualdade binária. `python3 -m unittest scripts.test_state_schemas` passou com 10 testes.
- Verificação final após fechar o Test Play da Trilha B: `python3 scripts/cargo_test_summary.py` passou com 392 aprovados, 0 falhas e 7 ignorados; `cargo fmt --all -- --check`, Clippy (`-D warnings`) e `cargo build --workspace --release` passaram; Python passou com 43 testes. Round-trip desconhecido passou; `qa_lcf_semantics.py` passou com 568 valores em `minimal-lcf` e 8644 na fixture QA, ambos com 0 divergências e hashes de origem inalterados.
- `R10.12.00`: a evidência existente de `MultiSlimesQA #89` tem screenshot de combate real (hash `sha256:1b49a016e691ab03f82e5291279802380b528f3e64d4e1f5e5c9a8176f73b633`) e summary transacional (hash `sha256:31d39bfffcf5a227eaf4fb0feff182c23a6273c26d48c09c139fbd7d741f416b`). O screenshot mostra dois inimigos no combate; os membros em (85,95)/(205,115) e `terrain_set=[true,true,false,false]` são comprovados pelo summary/readback, não pela imagem. O relatório de `ArcaneDrakeQA` registra dano `46` para `FireHexTest` em rank A e `Miss` em rank E, mas não registra a aplicação efetiva de Poison no vulnerável; esse gate segue pendente.
- **Continuação da auditoria Poison (2026-12-20, somente leitura):** `lcf2xml 0.8.1` leu cópia da LDB da QA `r10-11-00-drake-vuln-rt-v3` (entrada `sha256:5a7971f181090d293e613090ef2caefd2274faeac46b5aec24af80f300f45794`). O `Troop 0001` contém `ArcaneDrakeVuln #116`; `State #2` é Poison; `FireHexTest #1` tem `state_effects=F T`, mas `occasion_battle=F`. O único ator lido é Brian (`Actor #1`, `class_id=0`, sem habilidades explícitas), e a ação registrada para o inimigo é `skill_id=15 Pollen (Provoke)`, não Poison. As habilidades com “Poison” no nome observadas nesta LDB também têm `occasion_battle=F`. Portanto ainda não existe, nesse snapshot, uma rota de seleção do jogador que comprove aplicar Poison ao alvo em batalha. Dano e `Miss` continuam sendo evidência de atributo, não da aplicação do estado; R10.12.00 Poison não está homologado.
- **Ensaio QA de classe + ator (2026-12-20, cópias descartáveis):** na raiz transacional `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-readonly-20261220b/SGD Maker QA Fixture`, a classe 19 `Ranger QA` (`tx-9ed3ed1f055d4e2c9ba297ef`) e o ator 2 `RangerQA` (`tx-e86d8e7d5e9242defe36c9cd`) foram criados por `database.class.create` e `database.actor.create`. Apply de ambos foi `qa_automatic`, atômico, com backup/readback verificados. MCP e liblcf leram a classe/ator e as referências cruzadas; uma cópia independente recebeu o ator na party pelo Editor. A tela Database mostrou classe 19 (curvas, Heal I no nível 2, `super_guard`, rank Poison B) e ator 2 (classe 19, Club 17, Leather Armor 55, gráficos Actor4/0 e Actor2/8). Test Play do `RPG_RT.exe` abriu Brian's House e mostrou dois membros no grupo (captura `evidence/test-play-party.png`, SHA-256 `35c192d7fa3df569b7553cc5bb045d7d66883ab992bef7a6ebc8c00cafd90cd8`); as telas do editor estão em `evidence/class19-editor.png` (`fab335f4cc855144bd02ad45f1cf2a276cca282e4e49c1808e72eb92eeb6fbcc`) e `evidence/actor2-editor.png` (`e70b5a9421def2c91a847575cbe6fc9ae13c043dd19dd249da926541ae57fdd3`). O Test Play não demonstrou o menu de status, combate, valores derivados, equipamento em combate nem aprendizado de Heal I; esses comportamentos não são declarados PASS.
- **Recovery/Undo e integridade:** com editor e runtime fechados, `change_set_recover` reconciliou cada journal sem replay (`project_files_modified=false`). `change_set_undo` reverteu primeiro o ator para `sha256:547ef2d7dfd6776a4b8766a916f9321d01fa04f7a74559cc7ac310a8ae310771`, depois a classe para o hash-base `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`; ambos retornaram `undo_verified=true`. Os sete hashes da raiz transacional coincidem com o manifesto da fixture-base. O clone do Editor/Test Play é independente e não compõe esse manifesto de restauração.
- **Gates restantes:** R10.12 continua parcial. Faltam amostra de classe criada/salva pelo Editor para comparação de defaults/serialização, validação efetiva no runtime de curvas/atributos, resistência e aprendizado por nível, e o gate curto de Poison em `ArcaneDrakeQA` vulnerável. `R10.12.05/06` e a cobertura funcional integral da matriz de seis camadas não são PASS. A fixture `minimal-lcf` e os 568 valores sem divergência permanecem evidência sintética apenas. `docs/adr/0028-database-class-creation-and-actor-expansion.md` delimita os gates.
- **Retomada de validação QA (2026-12-20):** o perfil isolado `Ranger Magic QA` (classe 19, `battle_commands=[1,6,3,4,5,0,0]`) foi aplicado em uma cópia descartável, lido pelo Project Core e exibido no Database do Editor RM2K3; a tela mostrou `Magic` e `Heal I` aprendido no nível 2. Isso corrige o perfil da amostra anterior, mas ainda não prova uso de Heal I em batalha nem os demais atributos no runtime. A transação `tx-1a3210da2258d336526ab178` foi reconciliada pelo `change_set_recover` sem replay e desfeita oficialmente; `undo_verified=true`, hash restaurado `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. Uma tentativa sequencial de validar ator falhou na validação da proposta antes de staging e, portanto, não produziu escrita de ator.
- **Test Play em clone independente com party de dois atores (2026-12-20):** a cópia em `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-class-runtime-menu-20261220-112758-1567920/SGD Maker QA Fixture` foi executada com `RPG_RT.exe TestPlay Window`, `DISPLAY=:100` e prefixo Wine QA dedicado. O runtime exibiu dois membros em Brian's House; a entrada Left moveu o líder e a captura posterior mostra a posição alterada. Escape e clique direito não abriram o menu na posição inicial; por isso esta amostra **não** comprova acesso, uso de Heal I, curvas ou atributos derivados. O LDB permaneceu em `sha256:6b8e3454b81e9c46bedcbcef132db2ed7571b96acd1cc9888f8b33d5a6dc5c91` e `Map0002.lmu` em `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` ao fim do teste. Evidências e hashes estão no artefato QA local `experiments/r10-12-class-runtime-menu-20261220-112758-1567920/evidence/runtime-menu-check.json`, fora do Git; não houve escrita por ChangeSet nesta tentativa.
- **Menu e status no Test Play, continuação (2026-12-20):** a leitura do `Map0002.lmu` mostrou que o evento `Return Tint` #19 executa `ChangeMainMenuAccess=Disable`; isso explica o menu fechado observado acima. Em uma cópia experimental independente, o Editor original alterou esse comando para `Enable`; `Map0002.lmu` passou de `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` a `sha256:9fd7df168821b5d18c7c8123dea12646a62f26c3df715283da05649ec4b4213d`. O Test Play abriu então a tela de status do ator 2 `RangerQA`: classe `Ranger QA`, nível 2, HP `281/281`, MP `33/33`, ATK 36, DEF 30, INT 26, AGI 34, Club e Leather Armor. O readback do ator e da classe mostra curvas iguais no nível 2: HP 231, SP 33, ATK 31, DEF 24, espírito 26 e agilidade 34. Club (+5 ATK) e Leather Armor (+6 DEF) correspondem aos atributos de ataque/defesa exibidos; o HP excede a curva em 50 e sua causa não foi determinada. O LDB ficou em `sha256:6b8e3454b81e9c46bedcbcef132db2ed7571b96acd1cc9888f8b33d5a6dc5c91`. A captura `testplay-actor2-status-equipment.png` tem SHA-256 `d47ddb7e83c23a3ef56192331b63eadc3f2859bb2419c38ab81fcc04b24ad7d1`; os relatórios atuais estão no diretório QA local, fora do Git. Não se declara PASS para HP derivado, Heal I, battle command, resistência ou aprendizado em runtime. O ajuste de menu foi feito pelo Editor somente nesse clone e não é parte de uma transação do SGD Maker.
- **Correção da CI #340:** o teste `apply_process_interruptions_recover_through_mcp_without_replay` observou o marcador de failpoint pela existência do arquivo, antes de `fs::write` concluir seu conteúdo, e leu string vazia. O helper agora aguarda a string exata do failpoint, mantendo o timeout e a falha se o subprocesso terminar ou o marcador estiver ilegível. A reprodução local isolada passou 20/20; a CI da correção ainda precisa concluir.
- **Comparação semântica independente do clone (2026-12-20):** `python3 scripts/qa_lcf_semantics.py <clone descartável>` usou `lcf2xml 0.8.1` e Project Core, comparou `8.671` valores em 7 arquivos LCF, leu 2 atores e 19 classes, sem divergências, diagnósticos ou mudança de hashes. `fixtures/ci/minimal-lcf` também passou com 568 valores e zero divergências. Os relatórios locais completos, inclusive hashes de entrada, estão em `experiments/r10-12-class-runtime-menu-20261220-112758-1567920/evidence/lcf-semantic-readback.json`; isso reforça readback estrutural e não substitui a homologação funcional das curvas/habilidades.
- **Correção de canonicalização QA:** `scripts/qa_helper.py` agora serializa Unicode UTF-8 sem escapes ASCII antes de calcular o hash canônico de proposta, alinhando a representação ao `serde_json::to_vec` do Project Core. A regressão usa `"ação"` e hash esperado `sha256:90446013c3f20a202c769246f2310ba2001a01cf5625f895b86fabd33cbd94f5`; `python3 -m unittest discover -s scripts -p 'test_qa_helper.py' -v` passou (10 testes).
- **Divergência Editor/liblcf em ator recém-criado:** em outra raiz marcada, `tx-f6ee0c69524beced4dffa789` criou a classe 19 com Magic e `tx-c715c2866abbcc6e5c7d5ae2` criou `RangerQA` ator 2 com classe 19, Heal I e Actor4/0 + Actor2/8. MCP `actor_read` retornou o registro e `lcf2xml --2k3` mostrou `<Actor id="0002">`; a cópia abriu pelo caminho explícito no Editor original, mas a aba Actors mostrou somente `0001:Brian` (captura em `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-magic-actor-runtime-20261220-101755-1494594/evidence/editor-actor-list-missing-id2.png`, SHA-256 `33ea9dca98a84ae57b2d764eb83c1c8d7e26a23f4330243a7a277785e0f4093e`). A causa não foi determinada; não salvamos o clone e não alegamos compatibilidade funcional. Por isso, Test Play de actor 2/Magic/Heal I não foi executado. Recovery e Undo oficiais em ordem inversa retornaram os dois journals a `undone`; a raiz voltou integralmente aos sete hashes do manifesto-base, incluindo LDB `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. Não repetir a escrita até esclarecer a divergência com uma amostra criada/salva pelo Editor ou corrigir a estrutura tipada.
- **Nova checagem do clone e controle de renderização Database (2026-12-20):** prefixo Proton descartável, com `ProjectBasePath` apontado ao clone `r10-12-magic-actor-runtime-20261220-101755-1494594-editor`, abriu o mapa Basement. A janela Database ficou totalmente preta, sem controles ou lista legíveis; captura `evidence/editor-database-black-20261220.png` SHA-256 `e8913f67a6a71497be35c3351cb72cb7709a0f687fd5582d2cfabe9a1d260749`. O mesmo resultado ocorreu com o LDB baseline `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, no mesmo prefixo/display; essa cópia baseline também permaneceu inalterada. Portanto, a tela preta é um bloqueio ambiental desta sessão Proton, não evidência de defeito no LDB alterado. Isso ainda não explica retroativamente a captura anterior legível que omitia actor 2; a causa dessa divergência segue indeterminada e não há runtime PASS.
- **Verificação após atualizar este registro:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (392 aprovados, 0 falhas, 7 ignorados), `cargo build --workspace --release`, 43 testes Python e `git diff --check` passaram. `qa_lcf_semantics.py` reportou 568 valores em `minimal-lcf` e 8644 na fixture-base, ambos com 0 divergências e hashes de origem inalterados. `LD_LIBRARY_PATH="$HOME/.local/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" python3 scripts/verify_lcf_unknown_roundtrip.py` passou; a primeira tentativa sem esse ambiente falhou ao carregar `liblcf.so.0`, sem modificar arquivos.

- **Tentativa independente de renderização (2026-12-20):** o prefixo QA Wine 10.0 conhecido da R10.06 foi copiado para `/tmp`; apenas a cópia recebeu `T:` apontando ao diretório-pai `r10-12-editor-runtime-20261220b`. O clone carregou no Xephyr `:100` e exibiu Basement; a janela Database permaneceu preta após 10 segundos; reabri o editor e ativei/elevei explicitamente a janela, com o mesmo resultado. Capturas fora do Git: `evidence/wine10-project-loaded-20261220.png` (`sha256:19f27b91dbc0dd52508d83173c3e0352a69db6e15330e5dc6237e0e782ff6a1b`) e `evidence/wine10-database-black-20261220.png` (`sha256:b77eaa221c59f53f09f9534728342ce02c008d11f967125206324ad3fe23cf04`) e `evidence/wine10-database-focused-black-20261220.png` (`sha256:ca16e5c1481f3c12ea87b07fd24b54630765f27dad9dcae1241c685f5bfc4f71`). O Editor regravou `RPG_RT.lmt` ao fechar; o LMT foi restaurado byte a byte do manifesto da fixture-base (`sha256:de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`). O LDB da cópia de validação permaneceu em `sha256:118721eb1caa01471c0d91eb3c68bfe1144f289a57823fac17a7a0ac35192727`, seu estado aplicado anterior ao ensaio. Nenhuma transação foi criada/aplicada; a causa da omissão anterior do ator ID 2 permanece desconhecida.
- **Diretrizes permanentes de QA:** o ADR 0011 foi alinhado a `AGENTS.md` e README: autonomia conversacional não repetitiva dentro de QA marcado e validado, recibo `qa_automatic` separado por transação e allowlist tipado; operações permitidas continuam sem equivaler a homologação de Editor/runtime. `git diff --check` passou nesta atualização documental.

---

### Adoção e contrato defensivo da IR — 2026-12-20

- Retomada em `feat/md08-real-rtp-graphics` após consulta a `origin/main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`; Engineering Standard, ADR 0029 e roadmap foram relidos. As mudanças MD08 já existentes foram preservadas sem reset/staging/commit. `RPG_RT.edb`, R10.12 e BlastEm PID `1550811` foram preservados.
- Em `integrations/md-ir/src/reader.rs`, `battler_index` explicitamente malformado agora gera erro contextual em vez de virar `None`. Adicionados casos negativos para contagem divergente de membros. Verificações: `cargo fmt --manifest-path integrations/md-ir/Cargo.toml`; `cargo test --manifest-path integrations/md-ir/Cargo.toml` (12 testes, 0 falhas); `cargo clippy --manifest-path integrations/md-ir/Cargo.toml --all-targets -- -D warnings`; `git diff --check` — todos passaram.
- O Project Core usado pela branch ainda não serializa `battler_index`; portanto, a implementação não afirma vínculo de pose funcional. Sem build SGDK, captura, cold boot, áudio ou homologação BlastEm nesta retomada. Gates MD08 permanecem `IN_PROGRESS`; Drive permanece pendente por escrita in-place não efetiva no conector, sem permissão ampla nem duplicatas.


### Adoção e contrato defensivo da IR — 2026-12-20

- Retomada em `feat/md08-real-rtp-graphics` após consulta a `origin/main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`; Engineering Standard, ADR 0029 e roadmap foram relidos. As mudanças MD08 existentes foram preservadas sem reset/staging/commit. `RPG_RT.edb`, R10.12 e BlastEm PID `1550811` foram preservados.
- Em `integrations/md-ir/src/reader.rs`, `battler_index` explicitamente malformado agora gera erro contextual em vez de virar `None`. Adicionados casos negativos para contagem divergente de membros. Verificações: fmt do crate, `cargo test --manifest-path integrations/md-ir/Cargo.toml` (12 testes, 0 falhas), Clippy do crate e `git diff --check` passaram.
- Project Core ainda não serializa `battler_index`; vínculo real de pose não foi comprovado. Sem build SGDK, captura, cold boot, áudio ou homologação BlastEm nesta retomada. MD08 segue `IN_PROGRESS`; Drive segue pendente por escrita in-place não efetiva, sem permissões alteradas ou duplicatas.

- Verificação adicional dos contratos já alterados: `cargo test --manifest-path integrations/md-assets/Cargo.toml --lib` (3 aprovados) e `cargo test --manifest-path integrations/md-battle/Cargo.toml` (8 aprovados). Esses testes não executam `md06_compile`, SGDK ou BlastEm; não fecham MD08.00-A.


### Revalidação incremental do exporter e evidência de build — 2026-12-20

- `cargo check --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passou; teste do binário `md06_compile` passou (4), `md-assets --lib` passou (3), `md-battle` passou (8) e teste focal do Project Core passou (1). Esses checks não exercitam o exporter contra um projeto RM2K3 completo nem homologam a ROM.
- Readback de artefatos temporários encontrou duas ROMs de build limpo iguais (`262144` bytes, SHA-256 `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380`) e iguais ao `out/rom.bin` da worktree. Os builds são anteriores à última alteração do leitor IR; não declarar candidato final ou homologação.
- As sessões `md08-coldboot-readback` (PID 1550811) e `md08-sram-check` foram observadas ativas. A segunda usava ROM em `/tmp`; não se apropriou nem antecipou seu resultado. Nenhum processo BlastEm foi interrompido. MD08 segue `IN_PROGRESS`.


### Correção do registro do caminho semântico MD08 — 2026-12-21

- Inspeção dos arquivos atuais verificou que `md-assets/src/project_battle.rs` não chama `lcf2xml`: `md06_compile` usa `load_ir_from_project` e seleciona uma tropa/ativos a partir da IR. A referência em entradas anteriores ao parser XML descreve tentativa histórica e foi substituída no status atual do checkpoint/roadmap.
- Delta local de Project Core/IR expõe membros de tropa e índices de pose. `cargo check --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passou; integração contra projeto RM2K3 completo ainda não foi executada. As alterações Project Core seguem locais à branch MD08 e requerem revisão coordenada antes de integração.
- Locks `shared-architecture` e `megadrive` foram adquiridos nesta ordem para a atualização documental e liberados em ordem inversa após gravar o checkpoint. Nenhuma sessão BlastEm externa foi interrompida.

- Readback final: o container `md08-sram-check` já não existia; sem log/código de saída preservado, o resultado não foi contado como PASS. O BlastEm antigo PID `1550811` permaneceu ativo.


### Readback SRAM temporário — resultado inconclusivo

- `/tmp/md08-sram-saved.png` mostra `SAVED SLOT 1 (SEQ #1)`, mas em uma sessão BlastEm posterior sobre o binário temporário a tela `/tmp/md08-sram-load-screen.png` mostra ambos slots `EMPTY`. O arquivo de 32768 bytes no volume observado mantém o hash `773eb76cd2c3e1231b2b811fb433657b2de737d5732e203c565a54afcd292e18` e mtime anterior às capturas.
- A sequência não correlaciona shutdown limpo, flush e readback do mesmo arquivo/ROM; `MD08.00-A` SRAM permanece sem PASS. Repetir em janela controlada e sem conflito com a sessão BlastEm ligada à worktree.


### Qualidade Rust do pipeline MD08 — 2026-12-21

- Removidos 14 diagnósticos Clippy no `md06_compile.rs` com transformações equivalentes: iteração explícita sobre paleta, `RangeInclusive::contains`, alias `RealMapLayouts` e `push(',')`; sem reestruturação ampla. Clippy `md-assets --all-targets -D warnings` passou após os ajustes. `cargo fmt` do crate e `cargo test --manifest-path integrations/md-assets/Cargo.toml` passaram (13 testes: 3 lib, 4 bin, 6 integração).
- Na raiz desta worktree, passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` (363 aprovados, 0 falhas, 7 ignorados). `md-battle` fmt/Clippy all-targets também passou; seus 8 testes passaram na execução anterior.
- Esses gates validam código Rust e testes unitários/integração definidos nos crates, sem comprovar export completo, runtime real, áudio ou SRAM cold boot.

- Acrescentei teste ao `md06_compile` para tabelas C de dois atores, dois assets Monster e mapeamento multi-inimigo `[0, 1, 0]`. `cargo test` integral de `md-assets` passou com 14 testes (3 lib, 5 bin, 6 integração); fmt/Clippy passaram. A cobertura não executa a ROM no emulador.

- Commit local criado: `62fe40a2f556bc44b51475d7f33c79173d4a63c8` (`feat(md08): compile project-selected battle assets`), com 27 arquivos. É incremento de desenvolvimento com testes locais aprovados; runtime/cold boot e gates MD08.00-A continuam abertos. Push e CI remotos pendentes.


### Push local do incremento MD08 — 2026-12-21

- Implementação e testes foram commitados localmente em `30dadc4319ea32bb46c9f7cc1d8e6450a745226f` (`feat(md08): compile project-selected battle assets`). A branch local estava três commits à frente de `origin/feat/md08-real-rtp-graphics`.
- `git push origin feat/md08-real-rtp-graphics` falhou com exit 128: `fatal: could not read Username for 'https://github.com': No such device or address`. `gh` não está instalado; o conector de GitHub teve 403 em tentativa anterior. `git ls-remote` continua acessível para leitura e confirmou o remoto em `3b47d3b236328f44c7a44b154a3bb81d19deb82d`. Nenhum push, PR ou CI remota foi realizado. Não houve alteração de configuração persistente.

## 2026-12-21 — MD08 retomada de push e evidência visual — IN_PROGRESS

- A causa do push bloqueado foi o transporte HTTPS sem credencial interativa. Um push direto para `git@github.com:fagworio/sgd-maker.git` usando a chave SSH já carregada teve sucesso e avançou `feat/md08-real-rtp-graphics` de `3b47d3b236328f44c7a44b154a3bb81d19deb82d` para `23fedc4f92b9ff2f2f8129ada4cac573853b8275`; o remote persistente segue HTTPS.
- A ROM `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380` abriu no BlastEm. Após movimento direcional, o mapa permanece renderizado; após o botão de ação, a captura fica parcialmente preta e não mostra diálogo. Essa tentativa não valida NPC/diálogo.
- Os seis artefatos publicados foram restaurados em `experiments/md08-real-rtp-graphics/out/captures/` e seus SHA-256 continuam idênticos ao build-info. Nenhum asset RTP foi copiado para o Git e nenhuma fonte protegida foi alterada nesta retomada.
- O checkpoint e o build-info recebem a correção do estado Git e serão atualizados nos IDs existentes do Drive com readback de bytes/SHA-256. Depois disso, liberar o lock `megadrive` da sessão.
- MD08 permanece `IN_PROGRESS`: a captura de diálogo, o conjunto de formações reais, animações/efeitos simultâneos e amostragem física por scanline ainda não foram comprovados. Não declarar PASS.


## MD08.02.01 — fidelidade da composição no runtime — 2026-12-21

A inspeção identificou a causa do deslocamento: coordenadas de ator/membro de tropa são centros, mas o layout anterior as usava como cantos superiores esquerdos. O renderer agora converte centro para retângulos conforme dimensões exportadas, mantém ordem/âncoras dos inimigos e não troca a formação por grade genérica quando há interseção de retângulos. Na captura atual do BlastEm, a tropa 0002 mantém Horse alto e dois Mantis abaixo à esquerda, Brian fica à direita e o flip horizontal é aplicado em runtime. A prancha de cinco estágios liga a imagem original do Horse (SHA-256 `08b5b47d555e01b0d80394e8dae2ba1fb727128192fabbe309daaa12b53cba8f`) à conversão BGR9/tile e à ROM. A cena equivalente de `RPG_RT.exe` foi usada como referência de composição.

Duas builds limpas (`make clean && make all QA_AUTODEMO=0`) produziram ROMs byte idênticas, 262144 bytes, SHA-256 `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`; `make test` passou para layouts sintéticos 1v1/3v2/4v4 e FSM ATB. O MP4 novo de 15 s usa H.264/AAC 48 kHz do monitor PipeWire/Pulse; RMS −23.5571 dB, pico −12.6089 dB. O budget de scanline (11 sprites/280 pixels, estimado) não é amostragem física.

A ROM ainda executa apenas um herói contra a tropa real de três inimigos; 3v2/4vN não foi validado com conteúdo real no BlastEm. Formação especial, animações/efeitos simultâneos, scanline de hardware, cold boot SRAM e NPC/diálogo continuam sem evidência correlacionada. Os rótulos de entidade ainda são abreviados. Portanto MD08.00-A, MD08.02, MD08.05 e MD08.07 continuam `IN_PROGRESS`; não houve declaração de PASS amplo.


### Fechamento do incremento de composição — 2026-12-21

- Commit `533fb16137da014af7a0936e9f97a816beeede8c` (`fix(md08): honor authored battle center anchors`) foi enviado via SSH; `git ls-remote` confirmou o mesmo commit na branch.
- `make test` repetido após a correção passou para layouts 1v1, 3v2, 4v4, geometria inválida e regressão FSM ATB. `git diff --check` passou.
- Os oito artefatos foram atualizados in-place no Drive; metadata readback confirmou SHA-256 e tamanho locais para cada arquivo e a listagem confirmou os nomes canônicos na pasta plana. Os dois documentos serão relidos depois desta atualização de estado. A meta MD08 continua `IN_PROGRESS`.


- Fechamento desta retomada: `feat/md08-real-rtp-graphics` foi confirmado por `git ls-remote` em `d518e7d06de05a9d3c9c73c6ae43ed6cdb44638b`; os oito IDs do Drive permanecem na pasta plana e o readback SHA-256/tamanho conferiu, inclusive após a última atualização do checkpoint e build-info.


## Retomada de party e artefatos MD08 — 2026-12-21

- Sob os locks `megadrive` e `shared-architecture` desta sessão, foi implementada a passagem read-only de `System.party` por Project Core → IR 1.2 → exporter/runtime. O runtime usa `asset_index` para poses/âncoras e conserva `spec_index` para dados de combate/Event VM; `md-battle` não trunca o banco de atores.
- A fixture QA real declara `System.party=[1]`; a exportação contém dois atores no banco, uma pose de party e a tropa 0002 com três membros. A captura mostra Horse + dois Mantis à esquerda e Brian à direita. 3×2/4×N continuam só em teste sintético e não comprovam formações reais maiores.
- Validações repetidas: root e `md-assets` fmt check; Clippy all-targets root e `md-assets` sem warnings; `cargo test --workspace` (365 aprovados, 7 ignorados); `cargo test --manifest-path integrations/md-assets/Cargo.toml` (16 aprovados); `make test` (layout 1v1/3v2/4v4 e FSM ATB); `git diff --check`. Testes negativos de assets sem projeto/raízes continuam falhando como esperado e foram contabilizados como sucesso dos testes.
- Duas builds limpas independentes com `QA_AUTODEMO=0`, assets reais e RTP instalado geraram ROMs de 262144 bytes, byte-idênticas, SHA-256 `178022a753d0d2920e91360e48009956a38f9ee5535b40c02f2750472b079d48`; `EXTRA_FLAGS` vazio e nenhum `-DQA_AUTODEMO`.
- A prancha atual é 2000×1431, SHA-256 `b63b48f28673110051561c1bc705bd7a95eca3a8b4b5fc35370c77cedc7f4764`, com os cinco estágios de BattleCharSet/Man2 B e Monster/Horse e um par RPG_RT.exe/BlastEm da cena Brian Lv1, tropa 0002, Grassland. O par confirma posição/orientação e deixa visíveis diferenças de fundo/UI; não prova paridade pixel a pixel.
- O MP4 atual (602791 bytes, SHA-256 `7e4412b01c12a3e24b736bcc9b1492947479c15ffaf76fa27ef7c1149a79d1dd`) foi gravado por 15 s da ROM `178022…` com X11 e monitor de saída PipeWire/Pulse, H.264/AAC 48 kHz stereo. O áudio medido ficou RMS −23,7 dB/pico −13,2 dB. A cena mostra exploração e menu; não registra batalha, então não prova o ciclo de batalha nem a qualidade integral do XGM2.
- Commit `f3b5050eed299fffba7132b73270441ffb9fbfb8` (`feat(md08): honor project starting party`) foi enviado via SSH; `git ls-remote` confirmou esse SHA como HEAD remoto. Apenas `crates/project-core/src/inspect.rs` mudou em `crates/`, conforme autorização limitada read-only. Nenhum RTP/asset proprietário foi versionado; `plugins/`, `scripts/` e o checkout principal ficaram sem alterações.
- MD08 permanece `IN_PROGRESS`: cold boot SRAM, NPC/diálogo, formações reais 3×2/4+ heróis, formações especiais, efeitos/animações simultâneos e medição direta por scanline seguem sem prova. O par atual 1×3 com `RPG_RT.exe` confirma orientação, mas não paridade integral de UI/fundo/pixels.
- Publicação autorizada concluída nos oito IDs existentes da pasta `Meu Drive / antigravity / sgdmaker`. O readback de metadados conferiu tamanhos e SHA-256 com os arquivos locais; a listagem confirmou os oito nomes diretamente na pasta plana, sem duplicatas/subpastas.


## 2026-12-21 — MD08.05 seleção de alvo e captura atual — IN_PROGRESS

- A FSM atualiza a mensagem ao entrar em seleção de alvo (`Choose enemy target`/`Choose ally target`) e restaura a mensagem de comando ao cancelar. O renderer escreve o nome do alvo no painel e põe o marcador na linha selecionada do inimigo ou aliado. A orientação e os assets continuam controlados pelo renderer.
- Commit de implementação: `304263ae85a18bd4be1357bd10fc63ed427c74ba` (`fix(md08): show selected battle targets`). Só foram alterados `experiments/md08-real-rtp-graphics/src/battle_fsm.c`, `src/main.c` e `tests/battle_fsm_test.c` neste incremento.
- `make test` repetido passou: layouts 1×1/3×2/4×4, dimensões mistas, geometria inválida e regressão FSM ATB/skills/items/alvos. Duas cópias limpas independentes compiladas com `QA_AUTODEMO=0`, `--require-real-assets`, fixture QA R03 e RTP instalado produziram ROMs de 262144 bytes byte idênticas, SHA-256 `94e8b403b2c08127d4f9b0e3e65842474dc25c1e97fa82a8668944263a9f548f`; `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`.
- A captura foi refeita ao vivo na ROM `94e8b403…` em BlastEm/Xvfb: `DISPLAY=:104 xdotool windowfocus 2097158`, depois `DISPLAY=:104 xdotool keydown a`/`keyup a`; a imagem foi capturada com `ffmpeg -f x11grab -draw_mouse 0 -video_size 800x600 -i :104.0 -frames:v 1`. A FSM entrou em `Choose enemy target`; o painel mostra Mantis/ENEMY, a lista marca a linha de Mantis e o cursor de alvo fica sobre ele. O PNG final tem 800×600, 99408 bytes, SHA-256 `60c68c4577c2d8236734550d5263cebd867106ef8852e8bb8943d9de68870ab4`.
- A prancha 2000×1431 (1316897 bytes, SHA-256 `0ce110282528dae7faee11b8bfeba79da0b52a58dd42a5cd3ba27b862a2293a3`) mantém os cinco estágios de Man2 B/Horse e usa a captura atual com Mantis selecionado nos estágios BlastEm. O par Battle Test RPG_RT.exe/BlastEm na parte inferior continua no estado de comandos. Lados/orientação conferem; UI/fundo ainda diferem.
- O MP4 de 15 s (416751 bytes, SHA-256 `e34c8ddfc9e48f2ea3465e037c7bc2f0d023a66c8f7b686bdc9c66526ddc7ff5`) usa H.264 640×448 e AAC 48 kHz stereo, gravado do monitor PipeWire/Pulse real. RMS −23,6 dB, pico −13,8 dB. O trecho mostra a seleção de alvo e o turno inimigo `Mantis hits Brian 19`; não contém uma ação manual do herói.
- `System.party=[1]` continua sendo a única party real da fixture e a execução real permanece 1×3. Party real 3×2/4+, formações especiais, efeitos/poses simultâneos, medição física de sprites por scanline, diálogo/NPC e SRAM cold boot continuam sem prova. Sem PASS amplo.
- Os oito artefatos autorizados foram atualizados in-place nos IDs existentes da pasta `Meu Drive / antigravity / sgdmaker`. Metadata readback confirmou tamanho e SHA-256 locais, e a listagem confirmou os oito nomes canônicos diretamente na pasta, sem duplicatas.


## Battle layout QA 2×3 — 2026-12-21

- A fixture descartável com `System.party=[1,2]` e troop 0002 (Horse 88×88 + dois Mantis 72×72) reproduziu falha estática de 328 px/linha com dois heróis organizados lado a lado. O fallback agora põe a party de dois em uma coluna vertical, y=20/76; o teste real de dimensões estima 280 px/linha. O runtime continua orientado pelo renderer e não modifica os assets originais.
- Testes C cobrem 2×3 com dimensões reais; o teste do compilador replica os tamanhos e verifica orçamento estimado, layout à direita e 280 px máximo. `make -C experiments/md08-real-rtp-graphics test`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` e `git diff --check` passaram. Workspace foi repetido após fechar `RPG_RT.exe`, que inicialmente deixou os testes de staging/recovery com `editor_open`.
- Duas builds limpas independentes com assets reais, `--require-real-assets`, RTP instalado e `QA_AUTODEMO=0` geraram ROMs 262144 bytes byte idênticas: SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`. Nenhuma recebeu `-DQA_AUTODEMO`.
- RPG_RT.exe e BlastEm executaram a mesma fixture/party/tropa 0002; os dois heróis aparecem à direita, os três inimigos à esquerda e os alvos Mantis são navegáveis. O comparativo atualizado preserva a trilha visual de cinco estágios e acrescenta o par 2×3. Escala, fundo e UI divergem. O MP4 de 20,022 s usa captura real da saída Pulse do BlastEm e AAC stereo 48 kHz; sinal não silencioso medido em −23,6 dBFS médio e −13,5 dBFS pico.
- Commit `bcf729fb7b9dea98ed81f59500cbbfc6d3cbcc6c` foi enviado via SSH e confirmado por `git ls-remote`. Os seis arquivos binários/visuais e os dois documentos canônicos foram atualizados nos IDs existentes do Drive; o readback final confirmou nome, tamanho, SHA-256 e parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF` nos oito IDs e listagem plana sem duplicatas.
- O registro documental intermediário `28936219ed0b1c21959ef9970a8e80ee4ce8b138` também foi enviado e confirmado como HEAD remoto antes desta anotação final. A implementação permanece em `bcf729fb7b9dea98ed81f59500cbbfc6d3cbcc6c`.
- MD08 continua `IN_PROGRESS`. Party real 3×2/4×N, formações especiais, ataques/efeitos simultâneos, medição física por scanline, NPC/diálogo na candidata e cold boot SRAM seguem sem prova correlacionada.
- Um probe read-only na fixture `r10-08b2-b201-w01-battle4` foi recusado pelo Project Core com `Map0002.lmu: unexpected EOF reading LCF varint`. A tentativa não escreveu na fixture; não foi contada como validação runtime de party maior.


### Regressão SRAM após reinício limpo do BlastEm — 2026-12-21

- Na ROM final `sgd-maker-md08-graphics-fix-demo.bin` (262144 bytes; SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`), abri SAVE e gravei `Slot 1 (SEQ #1)`. Saí pelo menu do BlastEm; o processo terminou e criou `/tmp/md08-sram-coldboot-2299bc7/.local/share/blastem/rom/save.sram`, 32768 bytes, SHA-256 `0494b18b2ede37320ce7b86e75afd4d98ad3f3f9c6224d1804d67d79eff5a261`.
- Um processo BlastEm novo abriu a mesma ROM e o mesmo diretório persistente. LOAD exibiu `Slot 1: LV1 HP:120 #1`; A mostrou `LOADED SLOT 1 (LV1 50G)`. O arquivo manteve o mesmo SHA-256 após a leitura. Logs do BlastEm registraram `Loaded SRAM from .../save.sram`.
- Evidências: `experiments/md08-real-rtp-graphics/out/captures/md08-sram-coldboot-load-page.png` (34509 bytes, SHA-256 `90d752ecaf12125b6139f844b4f65c725a5d7b15d2cf5e0f523ef453719f8fa4`) e `md08-sram-coldboot-loaded.png` (35377 bytes, SHA-256 `9483be2f549c4d506e0c6cda53cbb87ab1ddd5240f5492d89dcf313ab823a6b8`). Isto valida persistência entre processos BlastEm, sem alegar teste em console físico.
- A primeira rota de NPC/diálogo não alcançou o evento: a captura `experiments/md08-real-rtp-graphics/out/captures/md08-npc-dialogue-attempt-no-dialog.png` (64720 bytes, SHA-256 `4a3586c5ddfb5c1fe865542d7b8e7dae12af15c5e13fa1adea319501b3e94ca2`) mostra a tela de exploração. A rota corrigida e a captura de mensagem/escolhas estão registradas abaixo. Formação real 3×2/4+, formação especial, efeitos simultâneos e amostragem física por scanline continuam pendentes. MD08 permanece `IN_PROGRESS`.


### NPC, mensagem e escolhas no BlastEm — 2026-12-21

- Na ROM de 262144 bytes, SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`, a rota aberta da fixture passou por Left×2, Down×3, Right×3, Up×2 e tentou Right para ficar voltado ao evento em `(5,6)`. A ação A abriu a janela System; a tela mostrou `ELDER: Real RM2K3 graphics!` e `[A: NEXT]`.
- A pressionada seguinte abriu a página real de escolhas `Enter Battle` / `Keep Exploring`. A captura comprova exibição da mensagem e da lista de opções no Event VM. Não foi escolhida uma opção nesta sessão, portanto a execução dos dois ramos segue sem prova visual.
- `experiments/md08-real-rtp-graphics/out/captures/md08-npc-dialogue-elder-message.png`: 59324 bytes, SHA-256 `6ada3fb30c95aa9ef9569e86e1b636a21690451725188645c5ff4b38ed44e0f6`. `md08-npc-choice-options.png`: 58267 bytes, SHA-256 `e4d3d2fce215c3d80b74c34217e9f17971e996eb5868b19aacccfbdf67c64ac2`.
- A captura foi feita ao vivo no BlastEm com a ROM final e o mapa real compilado; não foi uma imagem composta. Com isso, há prova de um evento NPC, mensagem e UI de escolhas; 3×2/4+ reais, formações especiais, efeitos simultâneos, scanline física e paridade integral continuam `IN_PROGRESS`.


## 2026-12-21 — Transição Event VM → batalha e evidência da candidata atual — IN_PROGRESS

- Na candidata atual, a fixture QA montada tem `System.party=[1]` e LDB SHA-256 `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. A prova 2×3 anterior veio de outra fixture QA descartável e não deve ser lida como conteúdo da montagem atual.
- A escolha `Enter Battle` do Event VM levava à batalha com a janela de diálogo antiga ainda posicionada na plane WINDOW. `enter_battle_scene()` agora fecha diálogo e menu, limpa a plane e redefine a posição horizontal/vertical antes de montar a UI. `make -C experiments/md08-real-rtp-graphics test` passou após essa alteração; a FSM ATB permaneceu coberta pelo teste de regressão.
- Duas builds limpas independentes, com `QA_AUTODEMO=0`, `--require-real-assets`, QA Fixture e RTP instalado, produziram ROMs de 262144 bytes byte-idênticas: SHA-256 `0864cf3bd5cc584f9719056cc6fadeb19c764c0041f0774de16fe2b6ddd96fce`; `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`.
- O fluxo NPC → mensagem → opções → `Enter Battle` foi executado ao vivo em BlastEm. Evidência atual: mensagem (7885 bytes, `f28f7607dc0ace5336902b331725a1978785639e428640bdc722c3cff873b32e`), página de opções (7747 bytes, `0f878a6f116d98a934bd5a91586bd6480a9b3493190540b5175d1bae2d5d3b00`) e batalha com inimigos à esquerda, Brian à direita e comando ativo (40574 bytes, `fb7543cf57a996a2d08bd84e78acdcd31a5d4f04b6d472941fdc0575f6eb0a4d`). Exploração e menu foram recapturados da mesma ROM e têm SHA-256 `ade5ab2656eba2d677f8a5bc89db9fab9877d0e6b7f1a79aa6ee5e10721ddfed` e `014789b204d71bbdae11aa8cfa11f479d25b7e81e03044c66029498cbc20cb4d`.
- O MP4 atual tem 25 s, H.264/AAC stereo 48 kHz, 1271395 bytes e SHA-256 `33648c3eee76e256b64fecc85caa39729490f0a4f10c04125f72ecc78b9b2b14`. O vídeo contém exploração, menu, início de batalha ATB e uma ação inimiga. O áudio foi capturado do monitor Pulse real durante o BlastEm e mede −23,59 dBFS RMS / −13,24 dBFS pico.
- A prancha atual 2400×1536 (909914 bytes, SHA-256 `f8facf837911a4068c330e6e2e8740d3849eea3ed0e0621e7a5c937f3f0be339`) vincula a fonte original `BattleCharSet/Man2 B.png` (`580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`) aos quatro intermediários reais do exporter e à captura atual do BlastEm. O painel de comparação usa a mesma LDB QA e tropa 0002 no RPG_RT.exe e no BlastEm.
- MD08 permanece `IN_PROGRESS`: party real 3×2/4+, formações especiais, animações/efeitos simultâneos, scanline física, SRAM cold boot da candidata atual e paridade integral de UI/fundo continuam pendentes. Não há PASS amplo.
- Commit `30980fcd0428cd271f5270a0ec66d0d7fb1fdd64` (`fix(md08): clear event window on battle transition`) registrado e enviado por SSH. O readback `git ls-remote` confirmou esse SHA como HEAD de `feat/md08-real-rtp-graphics`.
- Os seis arquivos de build/captura e os dois documentos canônicos foram atualizados in-place nos IDs Drive existentes. O readback metadata confirmou SHA-256, tamanho e parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF` para os oito; a listagem direta confirmou os nomes na raiz plana, sem cópias/subpastas novas.


## 2026-12-21 — MD08.07 preservação da formação autorada — IN_PROGRESS

- O commit `57bb4ee` acrescenta regressão C no layout do renderer e regressão Rust no exporter: quatro centros autorados válidos para sprites 48×48 permanecem no arranjo 2×2, sem sobreposição. O rearranjo dinâmico segue condicionado a âncoras inválidas ou colidentes.
- Revalidação após os testes: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` (20 aprovados), `make -C experiments/md08-real-rtp-graphics test` (layout até 4×4 e FSM ATB) e `git diff --check`; todos passaram.
- O probe `RPG_RT.exe BattleTest` na cópia QA carregou só o membro de party salvo no LDB; não foi observado argumento de CLI para trocar a party. A cópia temporária inspecionada não tinha evento de mapa. Portanto não há comparativo equivalente 4×3. Esta tentativa não altera o LDB original e não fecha o gate visual.
- MD08 permanece `IN_PROGRESS`: faltam comparação equivalente 4×3 no RPG_RT.exe, semântica de formações especiais, ações/efeitos simultâneos, medida física de sprites/scanline e cold boot SRAM correlacionado à ROM 4×3.

## 2026-12-21 — MD08.02.01 deslocamento de ataque baseado em retângulos — IN_PROGRESS

- A auditoria do runtime encontrou avanços fixos de −16 px (herói), +16 px (inimigo) e −8 px (skill), sem considerar a geometria do alvo. `md08_battle_attack_lunge_x` agora usa as bordas dos retângulos reais, respeita a direção, limita o movimento pelo espaço entre sprites e pelo máximo configurado, e não avança para skills de cura.
- Testes cobrem avanço nos dois sentidos, gaps inferiores ao máximo, contato, máximo zero e entrada nula. `make -C experiments/md08-real-rtp-graphics test` passou (layouts 1×1, 2×3, 3×2, 4×3, 4×4; FSM ATB, skills, itens e seleção de alvos); `git diff --check` passou.
- Duas builds limpas sequenciais com `QA_AUTODEMO=0`, `--require-real-assets`, fixture QA `SGD Maker QA Fixture` e RTP instalado produziram ROMs byte-idênticas: 262144 bytes, SHA-256 `f148e0388437cad5695889eba3db26beb0999a95128592fe39489ba43bd934d1`. `EXTRA_FLAGS` vazio; sem `-DQA_AUTODEMO`.
- Test Play manual no BlastEm executou Attack de Brian contra Mantis. O frame de avanço mostra Brian movido para a esquerda em direção ao alvo real; captura 640×480 `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-battle.png`, 17702 bytes, SHA-256 `76469d841dd87a2002f4106c8f8875ebd79aa748236a97e78d8e0fa58b7061a9`. A prancha de 5 estágios, vinculada à fonte `BattleCharSet/Man2 B.png` (SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`), tem 2400×1536, 821586 bytes, SHA-256 `c8fab0deb98b5bc7e3499091c706e63d1a7d6d9db88640f12bebb824c127e7be`.
- Gameplay atualizado: 28 s, H.264 640×480 + AAC stereo 48 kHz, 823740 bytes, SHA-256 `8094d689f38cc98dc3066a3e2125f02bd35f0baa073a4988afb98bd186f53934`. BlastEm usou SDL PulseAudio ligado ao sink PipeWire real; o único sink input observado era BlastEm. A gravação do monitor teve RMS −23,6 dB e pico −13,4 dB, sinal não mudo. A captura local `md08-enemy-attack-lunge.png` também registra Horse avançando à direita contra Brian; assim há frames de avanço manual do herói e automático do inimigo. Efeitos/armas simultâneos, formações reais 3×2/4+, formações especiais, scanline física e paridade integral de fundo/UI com RPG_RT.exe seguem sem prova. MD08 permanece `IN_PROGRESS`.

### MD08 — contrato de batalha, poses e autoformação — 2026-12-21

- Com autorização explícita para ampliar somente a superfície de inspeção read-only de `crates/project-core`, o snapshot/JSON agora expõe `BattlerAnimationPose.animation_type` e `battle_animation_id`, as entradas `BattlerAnimationWeapon` (`name`, `weapon_name`, `weapon_index`), `Item.weapon_animation`, `Troop.auto_alignment`, `terrain_set` e `appear_randomly`. Nenhum caminho de escrita do LDB foi alterado.
- `integrations/md-ir` preserva esses campos, a ordem/âncoras/visibilidade de cada `TroopMember` e valida contagens e valores malformados. `integrations/md-battle` exige a flag `auto_alignment` e a emite no `Md05TroopSpec`; não infere a formação quando o dado está ausente.
- `integrations/md-assets` usa pose de `BattleCharSet` somente quando `animation_type=0`. Pose que referencia animação comum de batalha (`animation_type=1`) falha explicitamente enquanto a extração de células/quadros não existir; nenhuma pose substituta é escolhida. A referência de animação de arma está preservada no IR, mas a composição/renderização dessa camada ainda é um gate.
- O runtime de formação existente recebeu uma rota de autoalinhamento em duas colunas no lado dos inimigos. Empilha cada inimigo pela sua altura efetiva e usa a largura máxima de cada coluna; posição autorada continua sendo seguida quando `auto_alignment=0`. Os testes cobrem 1, 3 e 4 inimigos, tamanhos mistos, limites e ausência de colisão. Isto ainda é prova sintética, pois a tropa QA real 0002 declara `auto_alignment=0`.
- Probe executado sem escrita: `cargo run --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile -- --project-dir "/home/joaofagner/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture" --rtp-dir "/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP" --require-real-assets --out-h /tmp/md08-project-probe/assets-current.h --out-report /tmp/md08-project-probe/report-current.json`. O relatório seleciona a tropa 0002 com 3 membros e 2 assets inimigos; o cabeçalho emite o flag original `0` e as coordenadas dos três membros. A Fixture continua com 1 ator na party inicial; isso não comprova 3×2/4+.
- `make -C experiments/md08-real-rtp-graphics test` passou: formação autorada e automática, geometrias mistas e FSM ATB com party de quatro, skills, itens e salto de alvo morto. `cargo test -p sgd-maker-project-core` passou (176; 5 ignorados); `cargo test --manifest-path integrations/md-ir/Cargo.toml`, `.../md-assets/Cargo.toml`, `.../md-battle/Cargo.toml` passaram; `cargo test --workspace`, Clippy de raiz e dos três crates de integração, `cargo fmt --all -- --check` e `git diff --check` passaram.
- O lock exclusivo `megadrive` continua retido pelo PID 2583527 (`flock -n -x ... sleep 86400`); a instrução do proprietário foi aguardar sua liberação. Portanto, ainda não foi feita build de ROM com este incremento, nova comparação visual, commit/push nem sincronização Drive. A etapa fica `IN_PROGRESS` e não há PASS para formação real, camada de arma/efeitos, poses comuns, paridade completa de batalha ou MD08.
# 2026-12-21 — MD08.01: ordem D e tiles de animação C — IN_PROGRESS

- Na fixture QA homologada, a origem foi Map0002 `Brian's House`, 20×15, início (10,6), ChipSet 3 `Interior`. Auditoria do extrator encontrou que os IDs do mapa 4000–4599 eram associados fisicamente às regiões D5–D12 antes de D1–D4; a imagem padrão põe D1–D4 nas duas linhas inferiores do bloco esquerdo e D5–D12 no bloco direito. Corrigimos a extração para mapear a ordem semântica D1–D12 preservando os PNGs originais.
- O tile 3078 do mapa é C2 (`3050..3099`), mas antes caía no índice 1 da folha E de tiles inferiores. O extrator agora põe os primeiros frames C1–C3 depois dos 144 tiles E, e o compilador usa esses índices sem alias. O runtime ainda não faz animação temporal das quatro células; a cena usa o primeiro frame real, sem fingir que animação está homologada.
- Testes de regressão sintetizam e distinguem todos os doze blocos D e as três colunas C. Passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace` (um teste ignorado preexistente), `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml`, `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml`, `make -C experiments/md08-real-rtp-graphics test` e `git diff --check`. `TMPDIR=/dev/shm` evita a quota de `/tmp` observada nos testes anteriores.
- Duas builds limpas (`make clean all QA_AUTODEMO=0`, `--require-real-assets`, fixture QA e RTP local) geraram ROMs de 262144 bytes idênticas: SHA-256 `b30d0cfed1189456e69e2c1fc3f1650f9a731613e00b6dc38e585ddf8c0f7ad1`; `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`. A captura BlastEm correspondente é `experiments/md08-real-rtp-graphics/out/captures/md08-map-corrected-d1-d12-c1-c3.png`, SHA-256 `71bb83eaed514fe792bc90d86c121a48d01042b3a5584917514a0a6117e45789`. Ela mostra o ChipSet real; não comprova paridade com RPG_RT.
- A prancha de cinco estágios `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-interior.png` mede 1800×2030, 302815 bytes, SHA-256 `644119cb0a0745ae511faaa5922fd3752e5894a9d0fd24c525aa22cc5d3b2745`; o cabeçalho vincula-a ao SHA-256 original `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. O quinto estágio é BlastEm; RPG_RT segue indisponível.
- Limites: tentativa de Test Play RPG_RT.exe nesta sessão ficou preta e foi descartada como evidência. Ainda faltam composição de camadas/autotile completa e comparação de cena equivalente, animação temporal C/water e prancha de cinco estágios renovada para o hash atual. MD08.01 permanece `IN_PROGRESS`; sem PASS amplo.

## 2026-12-21 — referência RPG_RT válida para MD08.01 — IN_PROGRESS

- A tentativa inicial com `RPG_RT.exe TestPlay Window` ficou preta; uma execução posterior no clone QA isolado com a linha padrão `RPG_RT.exe TestPlay` abriu corretamente Map0002 e gerou `experiments/md08-real-rtp-graphics/out/captures/md08-map-rpg-rt-qa-standard-testplay.png` (644×484, SHA-256 `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`).
- A comparação visual válida agora põe a captura RPG_RT ao lado da candidata BlastEm na prancha `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-interior.png` (1800×1780, 672340 bytes, SHA-256 `6eb7a48c51f2d44bbfd22f20c2fc0a03c1d44be57162dba6c255b09fa0c50a89`). A prancha continua vinculada ao ChipSet original SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` e inclui os cinco estágios de transformação mais as duas saídas runtime.
- As cenas vêm da mesma fixture/mapa, mas tile rendering/composição ainda divergem fortemente. A comparação é diagnóstico e prova a origem gráfica; não prova fidelidade nem PASS. Conteúdo/câmera/actors de runtime continuam sem conciliação.

## 2026-12-21 — MD08.01 correção de índices E/F e célula C — IN_PROGRESS

- A comparação válida RPG_RT/BlastEm do mesmo Map0002 revelou tiles de objeto e piso em posições erradas. A auditoria do código `TilemapLayer` confirma que os IDs E percorrem linha a linha: índices 0–95 em cols 12–17, depois 96–143 em cols 18–23; F percorre 0–47 em cols 18–23 linhas 8–15, depois 48–143 em cols 24–29. C1–C3 usam colunas 3–5, frames nas linhas 4–7.
- Corrigimos a extração com a ordem e origem de frame acima. Três testes anti-regressão identificam D1–D12, C1–C3 (incluindo escolha do frame inicial) e todos os índices E/F. A captura atual mostra o piso de madeira e a mobília no arranjo correspondente à referência RPG_RT.
- Duas builds limpas `QA_AUTODEMO=0` idênticas: ROM 262144 bytes, SHA-256 `3bb02ce5c88226b30e64985367ff737941e05659d0f1023ad8a3f7f9123fac33`, `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`. `cargo fmt`, Clippy, workspace (um ignorado preexistente), md-map, md-assets, C layout/FSM ATB e diff check passaram via `TMPDIR=/dev/shm`.
- Captura BlastEm: `md08-map-corrected-e-f-c.png`, SHA-256 `74edc06eafabbeea5e58b91c21ccda563f5570358d270a245e28fb786a7f44ce`. RPG_RT TestPlay no clone QA: `md08-map-rpg-rt-qa-standard-testplay.png`, SHA-256 `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`. Prancha cinco estágios + par runtime, vinculada ao ChipSet original SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`: `md08-map-five-stage-interior.png`, 1800×1780, 685697 bytes, SHA-256 `0d612b2de00bb3149eeef7795471f46fdcf5f81c90494e11ecaf350e3e02f0cb`.
- A estrutura principal de tiles agora está próxima do RPG_RT, mas a composição ainda difere em sprites, HUD e detalhes. C/water temporal permanece não implementado. Evidência comprova progresso de composição, não paridade completa; MD08.01 permanece `IN_PROGRESS`.
# 2026-12-21 — MD08.01-C: animação C do mapa homologado — IN_PROGRESS

- No Map0002 `Brian's House` (20×15), a célula `lower_layer` 3078 é C2/bloco 1. O exportador mantinha só a linha de frame 0. `extract_chipset_sheets` agora também empacota os quatro quadros C1–C3 como tiles 8×8 (ordem bloco, quadro, quadrante); o runtime reserva 12 tiles de VRAM, liga cada célula C aos quatro tiles dedicados e troca o bloco ativo a cada 6 VBlanks, conforme o contador de animação RM2K3. O asset original não é alterado.
- Teste focal `chipset_c_animation_tiles_preserve_all_four_frames_and_quadrants` passou e verifica 48 tiles e cada um dos quatro quadros. `cargo fmt --all -- --check`, Clippy workspace, `cargo test --workspace` (83 pass, 1 ignored no MCP; demais crates passam, com 5 ignorados locais em Project Core), `cargo test` de md-assets/md-map, testes C de layout/FSM e `git diff --check` passaram.
- Duas builds limpas `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics clean all QA_AUTODEMO=0`, com `--require-real-assets`, geraram ROMs byte-idênticas de 262144 bytes: SHA-256 `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d`. `EXTRA_FLAGS` ficou vazio, sem `-DQA_AUTODEMO`.
- BlastEm foi reiniciado com a ROM final. Capturas de Map0002 a 120 ms de intervalo mudaram 333 pixels, apenas na caixa C2 da chama (bbox 408,182–430,213): `md08-map-c-frame-a.png` SHA `3aa7a1c8ead226bba631ece63f6435ac5f32c96b3d43ea448f9cbe1a79a13a62`; `md08-map-c-frame-b.png` SHA `8f107313c945faad772a684c13bd1b26115f168f9326bd43673290900b0777ba`. RPG_RT Test Play refeito no clone QA: captura 644×484, SHA `ca5a1a844808990dbfa5acbd014e36eb709d5ff10e5229c73e73dbc700557576`.
- A prancha atualizada `md08-map-five-stage-interior.png` (2000×1670, SHA `554a6d08bd943fe617fbb6684b28fa0c196c85161aead192c0c8bd7398d607ac`) mostra os cinco estágios do ChipSet original SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` e a comparação equivalente RPG_RT/BlastEm. O script reprodutível é `experiments/md08-real-rtp-graphics/tools/md08_map_evidence_board.py`.
- Orçamento atualizado: 278 tiles BG reservados (12 para animação C), VRAM 32.096 B, DMA por VBlank até 1.152 B estimados, abaixo do limite de 7.680 B. O mapa tem 11 tiles superiores prioritários e 680 células 8×8 transparentes na camada superior.
- O clipe atual local `sgd-maker-md08-graphics-fix-gameplay.mp4` é visual, 6 s H.264 800×600 (105577 B, SHA `78df6ff9a4ca1056dd492d038d8fafb2df078ec4e33f1fc735aeaba55479812d`), sem faixa de áudio. PulseAudio não observou saída audível do BlastEm nesta captura; não comprova XGM2.
- Ainda há diferenças relevantes de sprite, HUD, câmera/escala e detalhes entre BlastEm e RPG_RT. Cobertura representativa de autotiles D em cena real, substituições de tiles em runtime, scrolling e regressão completa de NPC/dialogue ainda precisam de homologação. Não declarar paridade; MD08.01 e MD08 permanecem `IN_PROGRESS`.

## Auditoria de autotiles D — padrões especiais 46–49 (2026-12-21)

- Esta análise foi corrigida em 2026-12-21: `46` representa as quatro bordas exteriores; `47` e `48` usam o padrão central 0; `49` é preview. A tabela anterior agrupava incorretamente 46–48 como centro. O teste agora exige quadrantes distintos para 46 e mantém 47/48 no centro. Map0002 tem autotiles D, mas não usa padrão 46, portanto a correção não muda a ROM/captura homologada atual.
- O teste `rm2k3_special_ground_variants_keep_full_border_center_and_preview_distinct` distingue 46 de 47/48 e 49. Após esta correção, `cargo fmt --all -- --check` e `cargo test --manifest-path integrations/md-map/Cargo.toml` passaram (10 unitários + 10 de integração, zero falhas).
- Referências: [Makerpendium AutoTile](https://www.makerpendium.de/wiki/AutoTile) e [mapa de padrões de tile_rules.h](https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h). A saída do padrão 46 foi corrigida por teste; a ROM Map0002 atual não contém ID 46, portanto seu screenshot não prova este caso. A1/A2/B tem montagem de bordas/profundidade e três quadros compilados; a cena Map0002 não tem água e a validação temporal visual continua parcial.

## 2026-12-21 — MD08.01-C semântica independente dos autotiles D — IN_PROGRESS

- Reauditoria detectou que a tabela anterior estava internamente consistente, mas atribuía regiões 8×8 erradas a várias variantes. Exemplo: D16 usava `[24,27,30,33]`; a regra de lados/cantos do RM2K3 exige `[24,25,30,31]`. A implementação agora calcula os quadrantes dos padrões 0–46 por geometria semântica compartilhada com água; 47/48 são centro e 49 preview. A referência independente `godot-lcf-editor/extension/src/tile_rules.h` define a mesma montagem em `detail::ground()`.
- `md06_compile --require-real-assets` anota os quadrantes efetivamente emitidos em `map_autotile_usage`; a prancha não lê mais a tabela Rust para comparar a si mesma. Novo atlas 1584×1360, ChipSet original SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, header compilado SHA `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`, 32 combinações/187 células, 8192 de 8192 pixels iguais após BGR9. Map0002 agora reporta 284 tiles; continua sem água.
- Validação: `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace`, testes focados de `md-map` (21 no total) e `md-assets --bin md06_compile` (10) passaram. `TMPDIR=/dev/shm make test` passou para layout/formações sintéticas e FSM ATB. A primeira tentativa C sem `TMPDIR` falhou por quota de `/tmp`; repetir com `/dev/shm` passou.
- Duas sequências `make clean assets build` com `QA_AUTODEMO=0` (saída `EXTRA_FLAGS=`) produziram ROMs idênticas de 262144 bytes, SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`. `--require-real-assets` selecionou Map0002 Brian's House, 20×15, ChipSet 3 Interior; não houve RTP no Git.
- BlastEm reiniciado na ROM nova. Captura de exploração 800×600 SHA-256 `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`; prancha cinco estágios + RPG_RT pareado 2000×1670 SHA-256 `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`. Ela confirma proveniência e execução, e ainda mostra diferenças de camadas/UI/escala: não comprova paridade.
- Limites pendentes: água A1/A2/B não ocorre na Map0002; não há aqui comparação visual da água nem garantia de todas as variantes D fora das 32 usadas. Captura não mede diretamente VRAM/DMA/scanline; gameplay MP4 foi atualizado depois desta nota, veja a captura de movimento/scroll documentada no checkpoint seguinte. MD08.01 permanece `IN_PROGRESS`.
- Lock verificado: PID 2842142 é `session_lock.py hold` da própria meta/sessão; FD 3 mantém `track-megadrive.flock` exclusivo aberto enquanto o processo dorme no loop. Isso é o funcionamento intencional do lock, não deadlock. Continua ativo durante o trabalho.
- Vídeo atualizado da ROM `ff579300…40089`: H.264 800×600, 10 fps, 6 s, sem faixa de áudio, SHA-256 `469c59c73deb78b94806ad6f760b6bcc3d20cd02e1318b908e027459256b3de5`. Input direcional observado inclui deslocamento da câmera; o cursor foi removido da captura.
- Registro operacional PAL.01: aproximadamente 17 min entre o início observado desta execução (15:38 UTC) e a finalização (15:55 UTC), incluindo análise, compilação/auditoria, gates e Drive. Contagem de tokens não exposta pelo ambiente desta sessão.

## 2026-12-21 — MD08.01 retomada em contexto controlado

- Releitura da especificação de continuidade: escopo exclusivo do Map Engine; não mexer em movimento, Event VM, batalha, animações de personagem ou GUI. As duas imagens anexas foram tratadas como referência visual. O trabalho de produção continua em Map0002 `Brian's House` (20×15), sem criar ou modificar mapa grande/canônico.
- O alvo `make assets` com `--require-real-assets`, fixture QA e RTP instalados recompilou a entrada real: Map ID 2, 284 tiles, 11 quadrantes/tile superior de alta prioridade, 680 quadrantes superiores transparentes e 0 células de água. Budget reportado: 17.280 B VRAM map-only, 14.188 B dados do mapa na ROM, 556 B RAM (300 colisão + 256 estado), faixa de scroll estimada 256 B; ajuste de cenário anterior reporta 32.096 B VRAM e 1.152 B/frame de DMA estimados. ROM presente permaneceu SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089` (262.144 B); prancha atual SHA `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`; referência RPG_RT SHA `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`.
- O compilador de água já tinha cobertura A1/A2/B de regiões e quadrantes, mas o teste de integração de frames verificava apenas o tipo A1. Expandido o caso unitário de 1×1 (apenas em memória, não é mapa da fixture) para compilar A1, A2 e B, validar três frames VDP distintos e conferir o frame inicial nas quatro células BG_B. Isso melhora cobertura sem alterar dados/fixtures de projeto ou código runtime.
- `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou: 11 unitários e 10 integração. `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace` e `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics test` passaram (1 teste QA local ignorado no workspace). O alvo `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou e confirmou Map0002.
- A ROM e as imagens não foram reconstruídas nesta microalteração, pois mudou somente um teste Rust de compilador; os hashes lidos acima permanecem os artefatos atuais de código/runtime. O teste unitário sintético não serve como evidência visual de água em RPG_RT/BlastEm. A Map0002 não possui água, logo a homologação temporal visual de A1/A2/B permanece pendente. A diferença visual já registrada entre RPG_RT e BlastEm também permanece; não alegar paridade. MD08.01 continua `IN_PROGRESS`.
## 2026-12-21 — evidência explícita de prioridade por quadrante BG_A

- O relatório AOT mantinha `map_upper_priority_tiles=11`, que conta tiles lógicos RM2K3 de 16×16, mas não explicitava os atributos priority no VDP por quadrante. Foi acrescentado `map_upper_priority_quadrants`; contagem real dos `CompiledMap.bg_a_cells` resulta em 44, quatro quadrantes de 8×8 para cada um dos 11 tiles lógicos.
- O teste `md03_04_05_autotiles_collision_and_vdp_priorities_follow_chipset` agora exige que o tile de alta prioridade marque os quatro quadrantes BG_A; o total sintético esperado é exatamente 4. O tile bridge sem prioridade continua testado como low priority. Sem mudança do runtime.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou com `--require-real-assets` e Map0002. Relatório: 11 tiles 16×16 / 44 quadrantes 8×8 prioritários; 680 quadrantes transparentes; 0 água. ROM continua sem alteração: SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`.
- Testes focais: priority/map e `md06_compile` (11) passaram. Passaram também `cargo fmt --all -- --check`, Clippy workspace, `cargo test --workspace` (1 ignored QA local), `cargo test --manifest-path integrations/md-map/Cargo.toml` (11 + 10) e `make ... test` (FSM/layout C).
- Estado continua `IN_PROGRESS`: isso confirma compilação de atributos, não comprova composição visual/oclusão em runtime. RPG_RT/BlastEm ainda diferem e a Map0002 não exercita água.
- Relatório actualizado foi publicado na pasta plana Drive pelo ID `176_Qt1lm-DdhkkEbp5Dm4VXAs_kp9SjH`; readback confirmou 22.456 bytes e SHA-256 `3b6078916c954b841efee408089d456f30b401fbddeabf297767dbb3c703ec04`.
# 2026-12-21 — MD08.01: relatório de composição da camada superior — IN_PROGRESS

- No mapa QA homologado `Brian's House` (Map0002, 20×15), `md06_compile --require-real-assets` agora emite `map_upper_layer_usage`: coordenada/código LCF de cada célula superior não vazia mais as quatro células VDP 8×8 efetivamente compiladas, com índice, banco, flips e prioridade.
- A execução real encontrou 130 células superiores não vazias; 11 têm prioridade superior e correspondem exatamente a 44 quadrantes VDP marcados como prioritários. As 680 células transparentes continuam omitidas do inventário; água=0. O teste `map_upper_layer_usage_records_source_coords_and_four_vdp_quadrants` verifica coordenadas, omissão de vazio, quatro referências e atributos.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou com fixture QA e RTP local. Relatório local `sgd-maker-md08-graphics-fix-budget-report.json`: 121440 bytes, SHA-256 `61ff21faf2fbb19fda14ec64030c9e0f0b23ff37432b96129b7ac38c31fa1ad2`.
- Esta é evidência de rastreabilidade da composição AOT, não de prioridade física observada nem de paridade RPG_RT/BlastEm. Runtime/ROM não foram alterados. Water visual continua sem prova por não existir célula animada neste mapa; MD08.01 permanece `IN_PROGRESS`.
- Verificações deste incremento: teste focal passou e `git diff --check` passou. Gates amplos de Rust, nova homologação visual, sincronização Drive, commit e push ainda pendentes nesta atualização.

## 2026-12-21 — MD08.01: correção da prancha comparativa — IN_PROGRESS

- A ferramenta `md08_map_evidence_board.py` apontava por padrão para uma captura BlastEm inexistente e fixava o subtítulo RPG_RT em 644×484. Agora usa a captura presente `md08-map-blastem-new.png` e lê as dimensões dos dois arquivos em tempo de geração.
- Prancha regenerada a partir do ChipSet Interior (SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`), ROM `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`, captura RPG_RT 960×672 (SHA-256 `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`) e BlastEm 800×600 (SHA-256 `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`). Resultado 2000×1670, 919378 bytes, SHA-256 `1f3dc21f4e5649b17af27716586afed0920e390ad5fb994b089a0748913b1c64`.
- A prancha foi aberta e inspecionada; continua sendo evidência diagnóstica, não de paridade. Nenhuma ROM ou lógica runtime mudou.

## 2026-12-21 — MD08.01 água A1/A2/B em contexto existente — IN_PROGRESS

- Para cobrir o gate de água sem inventar um mapa, foi usado o Map0003 `World Map` já presente na fixture QA homologada, com 20×15 células e ChipSet World. O mapa não foi alterado; a produção continua tomando `Brian's House` (Map0002, 20×15) como cenário principal controlado.
- `md06_compile --require-real-assets` identificou 175 células de água animada. Relatório estático: 5.600 B de tiles de mapa, 8.192 B de planos, 13.792 B VRAM total, 10.700 B ROM do mapa, 556 B RAM e 256 B de DMA estimado por scroll; todos dentro dos limites documentados do VDP.
- Build experimental de ROM com início em Map0003 (9,6), sem `-DQA_AUTODEMO`: duas builds limpas produziram 262.144 B idênticos, SHA-256 `40ab0732ae618e3e785c23e4c80e0b4a2941162ca2dd1731c7b565d18f50b052`. BlastEm exibiu a cena real do mapa. Quinze capturas sucessivas tiveram três assinaturas visuais distintas nas regiões de água amostradas; a prancha `sgd-maker-md08-map3-water-cycle.png` agrupa três estados do screenshot 640×480 e tem SHA-256 `1da346e852ff560df72fa15663f20420fcc86e1ba225bd57fc968d105a072d61`.
- Tentativa de abrir RPG_RT.exe TestPlay numa cópia QA descartável não criou janela visível no Xvfb. Portanto não houve captura equivalente da água no editor nem comparação temporal RPG_RT/BlastEm. Não declarar paridade ou homologação deste gate. A cópia QA base e os arquivos LCF não foram modificados.
- O cabeçalho de assets gerado para Map0003 foi restaurado ao alvo padrão Map0002 com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets`; a ROM Map0003 permanece somente como evidência ignorada em `experiments/.../out`, fora do Git. `docs/ROADMAP_CONSOLIDADO.md` mantém MD08.01 `IN_PROGRESS`.
- Próxima alteração mínima: habilitar captura RPG_RT no display/runner QA suportado e reproduzir a transição já existente Map0002→Map0003 sem alterar eventos; então alinhar câmera/spawn e comparar a mesma água. Depois retomar composição de camadas/oclusão dentro do mesmo Map Engine.

## 2026-12-21 — MD08.01 orçamento real de água animada — IN_PROGRESS

- Auditoria de `integrations/md-map/src/budget.rs` comparada com o contrato C de `Md03WaterAnimCell` e com `apply_map_water_animation_frame()` encontrou dois itens omitidos do relatório: as tabelas de frames de água na ROM e as quatro palavras do nametable reescritas por célula a cada troca de quadro. O runtime faz essa troca a cada seis frames; são bytes escritos no tilemap, separados da estimativa de DMA de scroll.
- `MapBudgetReport` agora informa `water_animation_rom_bytes` e `water_animation_tilemap_bytes_per_update`. Cada célula C serializada tem 28 B (x/y + 12 palavras u16); cada atualização troca 8 B de nametable por célula. No mapa QA Map0003 `World Map`, 175 células significam 4.900 B de tabela e 1.400 B reescritos por atualização. `md06_compile --require-real-assets`, com spawn (9,6), confirmou 13.792 B VRAM total, 15.600 B de payload de mapa na ROM, 556 B RAM e 256 B por faixa de scroll. Não é um cálculo completo de ciclos CPU/VDP nem soma toda atividade de sprites/UI.
- O mapa QA principal Map0002 segue sem água. O relatório recompilado agora mostra 282 tiles únicos, 17.216 B VRAM map-only, 14.152 B payload ROM e 28 B de stub da tabela vazia que o gerador C emite. A contagem anterior de 284 tiles/17.280 B/14.188 B estava desatualizada em relação ao `md06_compile` atual.
- `cargo fmt --all -- --check`; `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` (11 unitários + 10 integração); Clippy workspace (`-D warnings`) e `cargo test --workspace` passaram; workspace teve 1 teste ignorado local de fixture. `make assets` com `--require-real-assets` regenerou Map0002. O relatório Map0002 local `sgd-maker-md08-graphics-fix-budget-report.json` foi atualizado para os campos novos.
- Escopo de alteração: orçamento/diagnóstico e teste unitário do compiler para água A1/A2/B; não mudou runtime C, dados do projeto nem ROM. MD08.01 continua `IN_PROGRESS`; comparação de água no RPG_RT ainda está pendente.

## 2026-12-21 — comparação equivalente de exploração Map0002 — IN_PROGRESS

- RPG_RT TestPlay foi iniciado na cópia QA descartável com o CWD da fixture e RTP registrado somente no prefixo Wine desta experiência. A primeira janela informou “RPG Maker 2003 RTP is not found”; a entrada `HKCU\\Software\\KADOKAWA\\RPG2003\\RuntimePackagePath` foi configurada para o RTP instalado. Nenhuma chave do prefixo de usuário principal, instalação do editor ou LCF foi modificada.
- Captura RPG_RT no início LMT (Map0002, 10,6): 644×484, SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`. Comparação lado a lado com a captura BlastEm Map0002 (ROM SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`, screenshot SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`) está em `sgd-maker-md08-map-engine-comparison.png`, 1680×820, SHA-256 `3589293bc9c82d78133e7022474cb583b9df480d983f6f5c213149ab0859d8ba`.
- A comparação usa os mesmos dados: LMT `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`, LDB `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, Map0002 LMU `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`. Os quatro hashes da cópia antes/depois continuam iguais aos da fixture-base. A prancha mostra diferenças de party, escala e composição; não afirma paridade.
- A navegação para Map0003 ainda não foi obtida. Essa cena de água mantém a pendência de comparação temporal com RPG_RT; não confundir com a comparação equivalente de Map0002.
# 2026-12-21 — PAL.01 regressão de rampa lilás — IN_PROGRESS

- Complemento visual do anexo analisado: o teste de voto por borda cromática (distância BGR9 ponderada ≥ 8), além do voto atual por diferença de luminância, foi executado contra Map0002. A saída de D1/D2/D5 ficou igual; D11 regrediu de 30 para 24 cores efetivas, erro OKLab médio 0,067→0,072 e perda média de contraste −4,71%→−2,05%. Alteração revertida; sem ganho visual alegado.
- O quantizador atual já preserva zero transparente, pontua exposição a bordas locais, suporte espacial 8×8, desempate de rampas e reconstrói os índices compilados sem divergências. O teste mostra que adicionar contornos cromáticos ao peso global pode favorecer cores de alguns padrões à custa de outros; um único escore do ChipSet não é suficiente para conservar simultaneamente parede e piso.
- Próxima melhoria mínima: avaliação Pareto por tile 8×8 com paletas candidatas e métrica de erro/contraste por grupo, sob o contrato PAL.02; manter a saída atual até provar não regressão de piso e ganho em parede. Copas, porta e HUD continuam sendo hipóteses de composição/seleção/renderer, não efeitos atribuídos à quantização.

## 2026-12-21 — MD08.01 rota QA existente para água — IN_PROGRESS

- Revalidação do HEAD `90ebdbd`: `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou (13 unitários + 10 integração); `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou em `--require-real-assets`, selecionando Map0002 Brian's House 20×15; header SHA-256 `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`.
- Corrigida a hipótese operacional do checkpoint: leitura read-only dos LCFs mostra que EV0002 de Map0002 (10,11) transfere para Map0003 (9,6), e EV0004 de Map0001 transfere para Map0002 (12,5). Map0003 não está isolado; a cena de água é alcançável pelo caminho de Test Play existente, sem editar mapa/LMT.
- As fontes QA ficaram intactas e os hashes atuais conferem: `RPG_RT.lmt` `de8783a1…b8d9bc`, Map0001 `e7c5fe03…0caf04`, Map0002 `b24ea023…810e4f`, Map0003 `70de19e4…948ddc2`. Foi criada cópia QA descartável marcada com `scripts/qa_helper.py` e a validação de manifesto passou; nenhum LCF foi alterado.
- Limite desta execução: o inventário CUA não expôs RPG Maker Editor/RPG_RT como janela nativa, apenas abas de browser alheias. Portanto a navegação/captura equivalente em RPG_RT não foi executada. O BlastEm anterior prova três estados de água, mas não paridade temporal. MD08.01 continua `IN_PROGRESS`; o próximo passo é abrir Test Play pela interface do editor disponível e seguir o evento existente até Map0003, sem alterar dados de projeto.

## 2026-12-21 — MD08.01 builds limpas e gates completos — IN_PROGRESS

- Duas builds limpas foram executadas numa cópia isolada em `/dev/shm` gerada do commit `48ffd40`, com assets da fixture QA/RTP, `QA_AUTODEMO=0` e `EXTRA_FLAGS` vazio. Ambas produziram 262.144 bytes idênticos, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`. ROM candidata local: `experiments/md08-real-rtp-graphics/out/rom-md08-map2-repro-48ffd40.bin`. O `md06_assets.h` gerado tem SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`.
- Relatório da compilação estrita confirma Map0002 Brian's House 20×15, início (10,6), 282 tiles, 11 tiles superiores de alta prioridade/44 quadrantes VDP, 680 quadrantes superiores transparentes e zero células de água. Budget estático: exploração 32.608 B VRAM/1.152 B por frame; batalha 54.720 B/7.040 B por frame. Esses números não substituem medição física nem prova visual.
- Passaram `TMPDIR=/dev/shm cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace` (83 passaram, 1 ignorado no alvo com 84 testes; 30 passaram/1 ignorado; 176 passaram/5 ignorados; demais alvos listados no log) e `TMPDIR=/dev/shm make ... test` (layout e FSM ATB). A suíte focada `md-map` passou 13+10.
- A tentativa de `make clean` na worktree parou ao encontrar `out/captures/md08-water-cycle-temp` root-owned; os 23 arquivos que tinham sido removidos foram restaurados do snapshot. `diff -qr` confirmou que `experiments/.../out` voltou exatamente ao estado anterior. Não foram alteradas permissões nem removidos processos/capturas de terceiros.
- Não atualizei o ROM demo publicado: a nova candidata ainda não tem captura BlastEm/RPG_RT correspondente. O CUA continuou sem janela nativa (`apps=[]`) mesmo após autorização do usuário para habilitar o acesso; não há API de lançamento de aplicativos disponível nesta sessão. Não declarar homologação visual nem paridade. MD08.01 permanece `IN_PROGRESS`.

## 2026-12-21 — Test Play isolado Map0002, navegação pendente — IN_PROGRESS

- A ferramenta CUA continua sem apps nativos. Como alternativa, RPG_RT foi iniciado com Wine em Xvfb `:130`, usando a cópia descartável marcada `md08-map3-rpg-rt-testplay-20261221-162048-3155822` e o prefixo RTP `/tmp/md08-wineprefix`. A janela 644×484 de Map0002 abriu; não houve edição de LCF nem da fixture-base.
- `xdotool` enviou foco, clique e teclas direcionais/Enter, mas o personagem não mudou de posição. A transição Map0002→Map0003 não foi atingida; portanto ainda não existe a captura equivalente da água. Os hashes de LMT/LDB/Map0001/2/3 permanecem idênticos aos do marcador da cópia QA.
- O display e o processo RPG_RT iniciados nesta tentativa foram encerrados e o lock megadrive liberado. Próxima ação: diagnosticar entrada do Wine/Xvfb ou usar um runner que encaminhe input para o Test Play; não declarar paridade com capturas somente do BlastEm.

## 2026-12-21 — diagnóstico de input no Xvfb — IN_PROGRESS

- A primeira tentativa de novo Xvfb falhou ao gravar `/tmp/server-131.xkm` por quota (`Cannot close ... not enough space?`); a documentação já registra `EDQUOT` em `/tmp`. Removi exclusivamente cinco dumps XWD/PNG desta sessão e o Xvfb inicializou corretamente. `xev` confirmou KeyPress/KeyRelease e Wine Notepad recebeu texto sintético.
- RPG_RT foi repetido na cópia QA marcada com Xvfb/Openbox, normal e `-test`. Down, KP_Down, Right, Up, Z e Escape foram enviados com a janela focada; a tela permaneceu em Map0002, sem diálogo nem menu. WINEDEBUG mostrou inicialização de teclado e conversão do Z, mas não prova que o jogo consumiu os comandos.
- `lcf2xml --encoding 1252 --2k3`, operando numa cópia de Map0002 em `/dev/shm`, confirma EV0002 em (10,11), trigger de ação, diálogo da foto e transferência para Map0003 (9,6). Hashes dos LCFs QA continuam iguais ao marcador.
- A hipótese “Xvfb sem teclado” explica a primeira sessão, porém não explica a falta de reação na sessão corrigida; permanece pendente verificar ativação/capture DirectInput ou abrir Test Play pelo editor. Nenhuma alteração do jogo/projeto e nenhuma paridade visual nova foram comprovadas.

- Análise do anexo: a perda de tons intermediários é compatível com a seleção global de até 15 cores opacas depois da conversão BGR9. A reconstrução dos tiles auditados continua exata; diferença de copas, porta e HUD não foi atribuída à quantização sem evidência.
- O algoritmo existente já combina frequência, contraste local, suporte espacial por tile-fonte e desempate conservador de rampas. Acrescentei um caso sintético de rampa lilás fria para proteger a classe cromática observada, sem regras específicas do jogo. `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml local_contrast_quantizer -- --nocapture` passou (5 testes); `cargo fmt --all -- --check` e `git diff --check` passaram.
- Foram comparadas duas variações de ranking na cena real: rampa antes da frequência e bônus de rampa limitado a 24 pontos. Ambas mantiveram header `0e80af45…fad32`, JSON `db52077d…01fa4c`, prancha `24fb9264…39707` e 0 divergências; sem ganho observado, foram revertidas. O audit real `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics palette-audit` passou para Map0002 (32 padrões, 47.872 pixels).
- A paleta global continua a causa arquitetural da competição entre materiais. PAL.02 segue como contrato tipado de pedidos por cena/tile 8×8; não implementar allocator ou efeitos avançados antecipadamente.
## 2026-12-21 — PAL.01 experimentos de pesos e amostragem por cena — IN_PROGRESS

- Analisado o anexo de paredes lilases, piso, vegetação e contraste local. A inspeção confirmou: o caminho real usa quantização do ChipSet inteiro, um `palette_id` escalar em `TilesetInput` e deduplicação que já preserva `palette_index` por tile 8×8. A reconstrução BGR9/tiles segue exata; a perda medida ocorre na seleção/remapeamento cromático.
- Experimento de amostragem repetida dos quadrantes usados pela Map0002: D2 melhorou (11.993→0 pixels descartados; ΔOKLab 3,773→2,366), mas D5 regrediu (308→951 descartados; Δ 4,757→6,992) e D11 perdeu detalhe (5→3 cores efetivas; Δ 6,767→5,704). Revertido.
- Experimento de peso aditivo de rampa: D11 teve menor Δ médio (6,767→4,567), porém caiu de 5→3 cores efetivas e a perda de contraste subiu de −3,81%→17,41%; D5 caiu de 8→7 cores efetivas. Revertido por regressão nos critérios por material.
- Mantido o comportamento de quantização homologado. Adicionado `remap_indices_to_palette15` para aplicar uma paleta já escolhida com decisão determinística e índice 0 transparente; teste `remap_uses_the_scene_palette_and_keeps_zero_transparent`. O helper ainda não participa do caminho da ROM.
- `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics palette-audit`: passou, 32 padrões, 47.872 pixels, zero divergências; ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`.
- Conclusão/gate: uma pontuação global não preserva simultaneamente materiais distintos. Próximo passo mínimo é contrato de paleta/atribuição por tile 8×8 e experimento de Pareto por grupo antes de integrar; não declarar melhoria visual desta revisão. ROM, captura BlastEm, playlist ou Drive não foram atualizados nesta fatia.
## 2026-12-21 — MD08.01-A contrato de banco por tile 8×8 — IN_PROGRESS

- Adicionado a `TilesetInput` um mapa opcional de atribuições por identidade estável da folha fonte (tile lower/upper, bloco de autotile ou frame/quadrante de água). O compilador aplica o banco ao criar as referências da nametable; a deduplicação continua considerando o par tile+banco. Isso permite bancos distintos mesmo quando dois tiles têm bytes 4bpp idênticos. O fallback escalar permanece como default, então a ROM/mapa real mantém os bytes atuais até um planejador validar paletas e remapeamento juntos.
- O teste `map_compiler_preserves_optional_per_tile_palette_assignments` atribui bancos 0–3 a quadrantes com bytes 4bpp iguais e verifica os bits PAL no word VDP; o teste negativo rejeita banco 4. `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml`: 13 unitários e 10 de integração passaram. Gates `cargo fmt --all -- --check`, Clippy workspace e `cargo test --workspace` passaram; testes dependentes de fixture local ficaram ignorados.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou sobre Map0002 com assets reais; header SHA permaneceu `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`. A opção por tile ficou `None`, portanto não houve mudança de paleta, composição, ROM ou capturas.
- Gate seguinte: produzir plano e índices remapeados por tile para a cena Map0002, comprovar reconstrução sem divergências e comparar paredes/piso por grupo antes de habilitar o plano no runtime. Água, prioridades/oclusão física, e paridade geral continuam pendentes. MD08.01 permanece `IN_PROGRESS`.

### Reforço de validação dos bancos por tile

- O teste por tile verifica bancos distintos 0–3 para quadrantes com bytes 4bpp iguais e codificação PAL no word VDP (`0x0000/0x2000/0x4000/0x6000`); outro teste exige rejeição de banco inválido 4. `cargo fmt --all -- --check` e testes focados `md-map` passaram. Sem plano real, a saída de Map0002 permanece idêntica.


### MD08.01 — retomada de captura nativa (2026-12-21)

- O escopo vigente continua no Map Engine, com Map0002 `Brian's House` (20×15) como mapa controlado e Map0003 existente apenas para a cena de água pela transferência já presente. Nenhum mapa foi criado ou alterado.
- Nesta sessão CUA observou `apps=[]`. A tentativa de abrir o Editor via CUA não pôde executar porque `computer.launch_app` não está exposto; também não havia Xvfb `:136`, `rpg2003.exe`, `RPG_RT.exe` ou Openbox ativo. Não houve captura nova nem confirmação de navegação/água. O relato de Test Play em Xvfb permanece histórico e não substitui evidência visual nesta retomada.
- Os cinco hashes LCF da cópia QA descartável marcada conferem com o manifesto: LMT `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`, LDB `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, Map0001 `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`, Map0002 `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`, Map0003 `70de19e40f49c04ee6be85b44aba83bbdcc2d95f8077bc4a518b0e432948ddc2`. Nenhum LCF foi escrito.
- MD08.01 permanece `IN_PROGRESS`: captura RPG_RT equivalente de Map0003, água temporal e homologação visual continuam pendentes. O lock `megadrive` foi adquirido antes desta atualização documental.

### MD08.01 — builds reproduzíveis e compilação de água no HEAD 28871fa (2026-12-21)

- Duas extrações limpas independentes de `git archive HEAD` foram compiladas com `make all QA_AUTODEMO=0`, fixture QA descartável marcada, RTP instalado e `--require-real-assets`. `EXTRA_FLAGS` ficou vazio. Ambas produziram ROM de 262.144 B, byte-idêntica, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`.
- Ambos os relatórios AOT Map0002 também foram byte-idênticos, SHA-256 `b06a107187f46e415f6dd75b85d9c9d6edd38d1917b522e8719c46da1f0ca8aa`. Map0002 `Brian's House`: 20×15, início (10,6), ChipSet Interior, 282 tiles, 11 tiles superiores prioritários/44 quadrantes VDP, 680 quadrantes transparentes e zero água. `real_assets_required=true`.
- O compilador estrito da mesma revisão compilou Map0003 `World Map` 20×15 em (9,6): 175 células de água, 1.196 quadrantes superiores transparentes e zero quadrantes prioritários; relatório SHA-256 `9b0c2ca08e60bfb2420e787f3482783d6a9586709b270e9e7244c39e7dd18276`.
- Gates: `cargo fmt --all -- --check` passou; Clippy workspace com `-D warnings` passou; `cargo test --workspace` passou (365 aprovados, 0 falhas, 7 ignorados); `cargo test --manifest-path integrations/md-map/Cargo.toml` passou (13 unitários + 10 integração); `make test` passou para layout e FSM ATB.
- Candidata persistida fora do repositório em `/home/joaofagner/.cache/sgd-maker/md08-repro-28871fa-20261221/` com manifest/SHA-256SUMS. Não substitui o demo publicado: esta ROM não foi executada no BlastEm nesta sessão, nem comparada visualmente ao RPG_RT. MD08.01 continua `IN_PROGRESS`.
## 2026-12-21 — PAL.02 contrato inicial de paletas por cena/tile — IN_PROGRESS

- Analisados o relatório e as duas imagens anexadas. O relatório atribui a perda principal à paleta global e à consideração de cores do ChipSet antes de restringir aos tiles usados; reconstrução íntegra não equivale a fidelidade cromática nem a paridade visual.
- Adicionado `ScenePaletteRequestV1` com pedidos por tile 8×8, cores BGR9, transparência, bancos permitidos e prioridade, mais planejador determinístico que compartilha cores exatas e escolhe o banco que exige menos cores novas. Não reserva bancos por categoria e mantém índice zero transparente.
- Pedidos acima de 15 cores e conflitos de máscara são diagnosticados sem remapeamento silencioso. OKLab como quantizador, dithering e coleta real de cena não foram implementados; o caminho ainda não está conectado ao `md-map`/ROM.
- Três testes focados passaram: atribuição/reuso determinístico, overflow/conflitos e schema desconhecido fail-closed. `cargo fmt --all -- --check`, Clippy do crate e `TMPDIR=/dev/shm cargo test --workspace --quiet` passaram (366 aprovados, 0 falhas, 7 ignorados). A homologação da ROM atual continua pendente; esta API ainda não alimenta o build da ROM.
- `md-map` já aceita atribuições opcionais de bancos por tile 8×8; o build atual ainda usa o fallback escalar. Relatório: `docs/MD08_PAL02_AUDIT_PROGRESS.md`. Próxima alteração mínima: integrar o coletor/quantizador `md-assets`, formar pedidos só dos tiles usados, produzir índices locais e preencher esse contrato existente, com comparação PAL.01.
## 2026-12-21 — PAL.02 coleta de tiles da cena real — IN_PROGRESS

- Confirmado o caminho ativo `md06_compile`: quantiza ChipSet inteiro, passa `palette_ids_by_tile: None` e usa PAL0/PAL1 para mapa, PAL2 para atores e PAL3 para System/HUD. O contrato por tile de `md-map` já existia, mas não recebia um plano.
- Adicionado coletor PAL.02 em `integrations/md-assets/src/scene_palette.rs`. Ele percorre as camadas reais e reúne fontes estáticas, autotiles, água nos 3 frames e quadros da C-animation, preservando as identidades `PaletteTileSource` e coletando cores BGR9 diretamente dos pixels usados. O planejador foi ligado ao relatório `md06_budget_report.json`; o caminho de pixels/nametable permanece inalterado.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou com fixture QA/RTP reais. Após excluir corretamente a folha superior vazia 10000, Map0002 gerou 334 pedidos únicos; com PAL0/PAL1 disponíveis, 129 atribuições exatas cabem (88/41), 202 conflitam com a união das cores e 3 tiles excedem 15 cores (16–18). Relatório `md06_budget_report.json` SHA `33ed037437999f3abc06b532b0a7d03c849196cb919139092243db266dd74a48`; header permaneceu SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`. Isso mede a necessidade de quantização/otimização; não prova melhoria de cor.
- Testes focados passaram para coleta das referências e coordenadas de origem; `cargo fmt`, Clippy workspace e testes workspace passaram (366 aprovados, 7 ignorados, 0 falhas). Próximo passo: estender o pedido com histogramas por cor, testar quantização por tile contra PAL.01 e otimizar a alocação de duas paletas sem regressão por material. Não ligar um plano parcial à ROM.

## 2026-12-21 — PAL.02 quantização por tile com baseline — IN_PROGRESS

- A análise do novo anexo reforça que o primeiro desvio mensurável está no estágio de escolha/remapeamento BGR9: reconstrução de índices pode ser exata mesmo quando tons intermediários já foram descartados. A ilustração de D11 é conceitual, não evidência de pixels capturados; o pipeline deve conservar métricas separadas para perda de quantização e divergência de reconstrução.
- `integrations/md-gfx/src/scene_palette.rs` agora define pedidos V2 com histogramas de cor por tile-fonte 8×8, máscara de bancos, transparência e prioridade; o planejador determinístico escolhe paletas de cena e atribui cada tile ao banco permitido de menor erro ponderado RGB3/luminância BGR9. A variante com baseline mantém PAL.01 fixa e só move tile se seu erro não aumentar.
- `integrations/md-assets/src/scene_palette.rs` produz os pedidos da cena e aplica planos completos a uma cópia do ChipSet, mantendo índice 0 transparente e falhando fechado para atribuições inválidas/incompletas. `md06_compile` gera uma compilação candidata em memória através do contrato existente `palette_ids_by_tile`; a ROM de produção continua usando o baseline global.
- Build QA/RTP `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou. Map0002: 334/334 tiles atribuídos, PAL0/PAL1 usados por 241/93 tiles; 212 tiles têm alguma substituição cromática, 243 cores-fonte distintas foram remapeadas, e erro ponderado agregado caiu de 111124 para 65127 (−45997; redução 41,3924%). Candidata em memória compilou: 282 padrões únicos e 2027/373 células nos bancos 0/1. JSON: `experiments/md08-real-rtp-graphics/build/md06_budget_report.json`, SHA-256 `f40661930daca38a0ddecd5990af7401d92ae4b6f53a75e67dc08d2147c5d20b`.
- Grupos autotile semanticamente ordenados: D1 0→0, D2 13266→13266, D5 616→616 e D11 19716→0 no erro ponderado; nenhum destes grupos piorou nesta métrica. Isso não demonstra que a composição do VDP/renderer ou o material visual ficou correto. O relatório usa erro BGR9 ponderado, não ΔOKLab nem prova de preservação perceptual.
- Testes novos cobrem determinismo, divisão de famílias por dois bancos, proteção da baseline, coleta/histogramas/transparência e aplicação fail-closed. `git diff --check`, fmt, Clippy workspace e testes workspace passaram: 365 aprovados, 0 falhas, 7 ignorados. ROM e header de produção não mudaram; comparação equivalente RPG_RT/BlastEm, captura atual e validação visual do resultado PAL.02 seguem pendentes. Próximo passo: revisar o diff e publicar apenas o código/documentação autorizados; ativação na ROM depende de inspeção visual e regressão real.
- Adicionado preview do ChipSet em que a baseline BGR9 cobre pixels não referenciados e tiles planejados são reconstruídos pelo índice 4bpp + CRAM do banco atribuído. A reconstrução RGB→BGR9 é verificada pixel a pixel e o build estrito falha se houver divergência. A prancha complementar D11 foi gerada pelo script `tools/pal02_scene_palette_comparison.py` com SHA de origem `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` e PNG SHA `abea163208e045bf627e916c2b84c61d1349457c34ac54a3deb0ab273340b025`. É diagnóstico de tiles compilados, sem captura BlastEm da candidata.
- Geração repetida de assets estritos, teste focado de `scene_palette` (4/4) e gates completos posteriores ao preview passaram: fmt, Clippy workspace e testes workspace (365 aprovados, 7 ignorados, 0 falhas), mais `git diff --check`.
- O aplicador PAL.02 agora falha em conflitos de pixel causados por identidades-fonte sobrepostas; geometria dos 12 autotiles foi testada sem interseções e a coleta real de Map0002 passou pelo gate.
- Commits locais da fatia: `ab6b4ef`, `99b738d`. Push foi tentado e bloqueado por credencial HTTPS indisponível; GitHub connector confirmou 403 `Resource not accessible by integration`. Remote branch permaneceu no commit anterior `ec9f3746`.
- Correção da auditoria do consumidor runtime: `main.c` carrega explicitamente PAL0–PAL3 na exploração, e words BG_A/B preservam os bits de banco. A observação anterior de PAL1 ausente foi errada. O overlay de C-animation ainda usa PAL0 fixo; restringir seus tiles a esse banco no pedido de cena. `main.c` segue intacto.
- Atualização do gate PAL.02: a ROM candidata foi construída em worktree isolada após `make clean`, com `QA_AUTODEMO=0` e `MD08_SCENE_PALETTE_V2=1`. ROM (262144 bytes) SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; header SHA `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório SHA `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. A segunda build limpa reproduziu os três hashes da candidata anterior. O relatório confirmou 334 requests/assignments, 241 tiles PAL0, 93 PAL1, zero PAL2/PAL3; 282 padrões únicos. O modo é `scene_palette_v2_baseline_protected`.
- Foi testada execução via BlastEm em Xvfb isolado. A captura `out/captures/pal02-blastem-first-boot.png` contém o diálogo `Failed to set vsync to off: That operation is not supported`; após dispensá-lo, a captura ficou preta. Isso não comprova renderização da ROM nem serve como evidência visual PAL.02. Homologação BlastEm e comparação RPG_RT equivalente continuam BLOCKED por incompatibilidade do backend gráfico/vsync nesta sessão; não reutilizar essas capturas para aprovar a ROM.
- Addendum do gate visual PAL.02: corrigida a execução isolada de BlastEm com renderer SDL2 (`video.gl off`, `vsync off`) e HOME temporário; `SDL_AUDIODRIVER=dummy` foi usado apenas no emulador headless sem placa de áudio. Capturas correspondentes a PAL.02 ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5` e PAL.01 baseline SHA `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`; prancha side-by-side disponível no worktree QA candidato. O runtime visual BlastEm agora está observado; a comparação RPG_RT equivalente, áudio real XGM2 e regressões das cenas continuam pendentes. Sem PASS global.
- RPG_RT reference gate: the QA fixture now runs under Wine with `RuntimePackagePath` set only in a task-specific prefix. Captured original interior/vegetation scene; comparison montage exists next to the BlastEm PAL.02 capture. This is useful for tileset inspection, but not an equivalent full-frame comparison because party/HUD composition and viewport differ. Need align camera/state and compare tiles separately before visual parity can pass.
# 2026-12-21 — PAL.02 candidate reconciliation and managed visual gate

- Reconciled `28871fa..954aaed`: the requested diff contains 41 documentation insertions across four files and no build inputs. The local PAL.02 delta after `954aaed` does change the Rust compiler/planner and optional experimental build path; it does not alter `crates/`, `plugins/`, root `scripts/`, or `main.c`.
- Candidate source is code revision `3f8edc5`; documentation-only commits after it do not change build inputs. Two clean builds produced the same 262144-byte ROM SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. Header SHA-256 is `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report SHA-256 is `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. Full manifest: [`MD08_PAL02_CANDIDATE_MANIFEST.json`](MD08_PAL02_CANDIDATE_MANIFEST.json).
- Reused `scripts/qa_helper.py` `QaDisplaySession` with the existing BlastEm image/Xvfb pattern. Host `start-qa-desktop.sh` was blocked by `/tmp` per-user quota (`EDQUOT`); the QA X server ran with container tmpfs. No new graphical automation framework was added. Stable BlastEm PAL.01 and PAL.02 frames are in the isolated candidate worktree; both show the same scene/geometry and visibly different wall/floor palette. This is a candidate comparison, not RPG_RT parity.
- The available managed RPG_RT frame is captured during fade-in and is not a valid parity reference. SDL dummy audio was required by the no-audio container, so it is visual-only and provides no XGM2 evidence. Keep PAL.02 opt-in and status IN_PROGRESS: the current objective is weighted RGB3/luminance rather than OKLab, 212 tiles remain lossy, and only PAL0/PAL1 are assigned to map tiles while runtime actor/UI palette ownership remains unchanged.
- `origin/feat/md08-real-rtp-graphics` currently resolves to `ec9f3746e8ff393a9b64bab0891f7003af01876d`; push is not confirmed because HTTPS credentials are unavailable. No new PASS claim is made.
# 2026-12-21 — PAL.02 plan integrity at the compiler boundary

- Audited the PAL.02 request→plan→tile compiler boundary. Before this change the consumer did not compare plan scene identity, assigned banks against each tile's allowed-bank mask, transparency semantics, or exact source-color mapping coverage.
- Hardened `apply_scene_palette_plan`: schema/scene/four-bank shape, allowed banks, transparency, unique and exact source color keys, and output index bounds against selected bank entries now fail closed. The PAL.01 route and quantizer were not altered.
- Added negative coverage for wrong scene, forbidden bank, changed transparency, and unexpected source color. Passed focused `md-assets` scene palette tests (6), `cargo fmt --all -- --check`, workspace Clippy with warnings denied, and `TMPDIR=/dev/shm cargo test --workspace --quiet` (365 passed, 7 ignored).
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passed with the real QA fixture/RTP and `--require-real-assets`; repeated with `MD08_SCENE_PALETTE_V2=1` and passed the stricter plan checks. The V2 report remains 334 assigned tiles (241 PAL0, 93 PAL1), 212 lossy, weighted distance 65127.
- This only hardens contract integrity. Provenance-rich versioned tile identities, typed diagnostics, full simultaneous scene resources, perceptual objective and matched RPG_RT parity remain open; PAL.02 stays IN_PROGRESS.
- Rebuilt commit `9c9ac6d2a645547cd596e54db1be963f3331ccb2` twice from clean state in an isolated Git worktree after the original output tree's `make clean` correctly stopped at a pre-existing root-owned QA capture directory. Both ROMs: 262144 bytes, SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; header `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. The ROM is byte-identical to the previously captured candidate; existing BlastEm frame remains tied to the same binary hash. `QA_AUTODEMO=0`, strict real assets, PAL.02 opt-in.
- Updated canonical Drive checkpoint in place (ID `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff`) and uploaded the PAL.02 manifest to the flat `sgdmaker` folder (ID `1OasnfkTWIRnmD6MwzmbBeSOwMqNqzkf2`). Raw readback SHA-256 of the manifest matched local: `9d47d4ea218b0552db67895c9057c8260674714aef38060d395de1f377f9f154`.
# 2026-12-21 — PAL.02 provenance-rich v3 contract in the compile path

- Added versioned v3 request/plan contracts in `md-gfx`: asset category/name/SHA/origin, stable tile region/index identity, explicit allowed-bank and transparency constraints, priority, and typed diagnostics. The planner delegates fitting to the existing deterministic baseline-protected BGR9 quantizer; it does not introduce bank/category reservations or perceptual claims.
- `md-assets` now emits the provenance-rich request alongside compatibility requests, and `md06_compile` plans through v3 then adapts by source identity at the existing `md-map` boundary. The JSON report carries schema, asset provenance and identity count; no machine-local path is serialized.
- Strict fixture/RTP run with `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm MD08_SCENE_PALETTE_V2=1 make -C experiments/md08-real-rtp-graphics assets` passed. Report: v3, ChipSet `Interior`, SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, source project, 334 identities, zero typed diagnostics. Palette output stays PAL0/PAL1 241/93, lossy 212, weighted distance 65127; header SHA `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; final report SHA `660d68e32bc723b14f19bfef58a9695881760a7e0a6e3bea3fff81b22c0e1443`.
- Gates: `md-gfx` tests 14/14 + Clippy all targets; `md-assets` tests 42/42 + Clippy all targets; root fmt/Clippy/tests passed (365 passed, 7 ignored). The integration adapter currently represents one ChipSet; actors, HUD, fonts and battle resources are still missing from scene planning. PAL2/PAL3 remain unavailable to map tiles; no RPG_RT parity/PAL.02 PASS.
- Clean ROM build repeated twice from v3 code revision `50f9611edeb377394edebed32b9e6c1a7510cbd3` with `QA_AUTODEMO=0`, `--require-real-assets` and PAL.02 enabled. Both outputs are 262144 bytes and SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; header `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; v3 report `660d68e32bc723b14f19bfef58a9695881760a7e0a6e3bea3fff81b22c0e1443`. The binary hash matches the current PAL.02 BlastEm capture. No new ROM runtime parity claim; RPG_RT fade-in reference is still unsuitable.

### Captura BlastEm atual da candidata v3 — 2026-12-21

- Confirmei antes da execução que `experiments/md08-real-rtp-graphics/out/rom.bin` na worktree isolada tem 262144 bytes e SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, igual às duas builds limpas da revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3`.
- Executei esse binário com o container QA já existente `md08-blastem-xdo:local`, em Xvfb isolado `:170`; a captura foi feita por FFmpeg do host a 800×600. PNG `experiments/md08-real-rtp-graphics/out/captures/pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. A inspeção visual mostra o interior, personagens e HUD renderizados.
- Um frame diagnóstico separado, SHA-256 `8e86e4c1669fe97e48aa0cf4a8223f7f490be32c7f6d7340ec1cd7a07c6404c4`, registra o primeiro erro do runner: HOME temporário parcial impediu criar os diretórios de cache/save. A nova execução montou o HOME temporário completo e abriu a cena. Os dois containers/Xvfb da tarefa foram encerrados; processos preexistentes ficaram intactos.
- A ROM avulsa já presente na raiz da worktree tem SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331` e é de outra candidata; não foi usada como evidência. Os caminhos antigos de captura PAL.01/PAL.02 citados em registros anteriores não foram encontrados neste checkout e não foram reutilizados.
- O resultado comprova renderização da candidata em BlastEm, não paridade equivalente com RPG_RT, áudio XGM2, batalha, SRAM, cobertura de todos os assets nem a prancha obrigatória de cinco estágios. PAL.02 e MD08 continuam `IN_PROGRESS`.

### Prancha PAL.02 de cinco estágios — 2026-12-21

O script existente `experiments/md08-real-rtp-graphics/tools/md08_map_evidence_board.py` foi reutilizado com `--scene-preview` e `--autotile-block 10` (D11, usado em seis padrões do Map0002). A prancha `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-pal02-v3.png` (2000×1670) tem SHA-256 `0324b401ad2d8e24797ec0feb1627dca84b07f2bd9e19aac1860029270e297ca`. Ela compara a mesma região D11 nas etapas original, baseline BGR9 e preview dos tiles 8×8 remapeados pela cena PAL.02, e termina na captura BlastEm. O estágio 4 usa `chipset_4_tiles_scene_palette_v2.png` recortado pelas coordenadas RM2K3 originais, não o preview PAL.01. O cabeçalho associa a fonte `Interior` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` à ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`.

O painel inferior inclui o RPG_RT estável existente da mesma fixture/Map0002 (PNG SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`) e a captura PAL.02 recém-gerada. A composição não é temporalmente equivalente: posição/quantidade de personagens, HUD e escala diferem. A prancha é rastreio do asset e diagnóstico visual; não comprova paridade estrita. O screenshot BlastEm atual é evidência visual válida da ROM identificada, mas não valida áudio XGM2 nem batalha/SRAM.

## 2026-12-21 — reconciliação da auditoria anexada PAL.02

- O texto anexado descreve a perda PAL.01, mas a afirmação de que a PAL.02 atual quantiza todo o ChipSet está desatualizada: o coletor percorre as camadas do mapa e suas referências estáticas, autotiles, água e C-animation; o request v3 contém somente as regiões usadas. A cobertura real reportada em Map0002 é 334 identidades do ChipSet Interior.
- Confirmei que o contrato v3 já carrega identidade/proveniência, histograma, transparência, prioridade e máscara de bancos com diagnósticos tipados. O algoritmo continua usando a métrica ponderada RGB3/luminância BGR9 do V2, não OKLab. PAL0/PAL1 são permitidos no mapa pela composição atual do runtime; não há reserva arquitetural permanente por categoria. Assets de personagens, fontes e UI ainda não entram no mesmo request.
- Preservei a baseline: 32 padrões, 187 células, 748 quadrantes, 47.872 pixels opacos, zero divergências, PAL0 em 100% da amostra original e 17.767 pixels com códigos BGR9 descartados. O último desempate de rampas sem mudança da paleta continua sem ganho adicional.
- Reforcei scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity com uma cor em (0,0), fora das regiões pedidas pela cena. TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity -- --nocapture passou (1 teste).
- Reconciliei git diff --stat 28871fa..954aaed e inspecionei o diff completo: 4 arquivos de documentação, 41 inserções e nenhum input de build. A ROM PAL.02 ligada ao código 50f9611 segue com duas builds iguais, SHA-256 666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5. O teste novo é cfg(test), por isso não altera o binário. Não há comparação RPG_RT equivalente, nem evidência de áudio XGM2/batalha/SRAM; manter IN_PROGRESS.
- Próximo incremento planejado: completar o fechamento de recursos por cena com a proveniência v3 e derivar permissões de banco da composição observada do runtime. Depois medir erro médio/p95, perda cromática, contraste/rampas, transparência e orçamento por grupo antes de alterar o objetivo perceptual. Sem efeitos VDP avançados nesta fatia.
- Validação do crate de integração: `cargo clippy --manifest-path integrations/md-assets/Cargo.toml --all-targets -- -D warnings` passou; `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --quiet` passou (42 testes). `cargo fmt --manifest-path integrations/md-assets/Cargo.toml -- --check` ainda retorna diferenças de formatação preexistentes em arquivos/código não alterados desta fatia; o comando `cargo fmt --all -- --check` da raiz passou. Não apliquei formatação ampla para evitar churn fora do escopo.

## 2026-12-21 — commit e push da reconciliação PAL.02

- Commit local `6ea6a3d7f4b996cfd80a8e5400e9715c29c09523` registra a regressão negativa, auditoria, roadmap e checkpoint. Somente os cinco arquivos relacionados foram staged; os artefatos QA não rastreados continuam preservados.
- `git push origin feat/md08-real-rtp-graphics` falhou antes de autenticar: `fatal: could not read Username for 'https://github.com': No such device or address`. O remoto permanece em `ec9f3746e8ff393a9b64bab0891f7003af01876d`; a branch local está 17 commits à frente. Nenhuma alteração remota ocorreu.
- O checkpoint canônico foi atualizado no Drive, ID `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff`, com readback SHA-256 conferindo ao arquivo local. A tentativa de atualizar `goal-MD08-graphics-fix.md` (ID `1Xz_n9WNx0S6q3xgIgfZVR_Ncd9o7Tkio`) foi negada pelo Drive com 403 `appNotAuthorizedToFile`; o texto do goal permanece inalterado no Drive. A evolução está registrada no roadmap, auditoria, DEVLOG e checkpoint local.

## 2026-12-21 — PAL.02 multiasset scene requests — IN_PROGRESS

- Adicionado coletor v3 reutilizável para regiões 8×8 de vários assets indexados. O pedido preserva categoria/nome/hash/origem, identidade do tile, histograma BGR9, frequência, transparência em índice zero, prioridade e máscara de banco por região. Tiles parciais de borda contam apenas pixels internos; identidades repetidas, máscaras inválidas, dimensões inconsistentes e regiões fora do asset falham.
- Exploração Map0002: 334 tiles ChipSet `Interior`, 288 tiles dos 24 frames Actor1 usados pelo herói/NPC, 17 tiles de UI derivados do System e 120 tiles System2A: 759 solicitados e planejados, bancos `[241, 93, 288, 137]`, zero diagnósticos.
- Batalha da tropa selecionada: backdrop 320×160 (800 tiles), poses selecionadas de BattleCharSet (144), Monsters Horse/Mantis (202), UI System (17) e System2A (120): 1.283 solicitados e planejados, bancos `[800, 144, 202, 137]`, zero diagnósticos. As máscaras descrevem o uso atual; bancos não são propriedade universal de categorias.
- O adaptador v3→`md-map` agora limita diagnóstico e custo ponderado aos tiles do mapa. Antes, a projeção copiava distância de cena inteira; após a correção, distância do mapa é 65.127, distância total da exploração 1.705.727 e da batalha 3.119.340. São custos da heurística RGB3/luminância BGR9, não ΔOKLab.
- Os planos de atores, UI, backdrop e monstros continuam diagnósticos. O modo `--scene-palette-v2` ainda só aplica atribuições v3 aos pixels do mapa; demais assets usam quantizadores anteriores. A fonte de texto embutida pelo SGDK não é um asset RM2K3 resolvido e ainda precisa de requisito de cor/proveniência. Nenhum ganho visual foi inferido desta coleta.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm MD08_SCENE_PALETTE_V2=1 make -C experiments/md08-real-rtp-graphics assets` passou. Header SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório SHA-256 `ccaa41543b09b7074ab1226a10e73f61fda15b6993fbf982b69d0b6672d18d12`. `QA_AUTODEMO=0 make -C experiments/md08-real-rtp-graphics build` gerou ROM de 262.144 bytes, SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, com `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`. A captura BlastEm existente para essa ROM tem SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`.
- Ambiente: Xvfb, Xephyr, Wine, xwd, FFmpeg e xdotool estão instalados; existem as imagens `md08-blastem-xdo:local` e `md00-blastem-emu:latest`, mas não BlastEm host no PATH. Helpers `start-qa-desktop.sh`, `stop-qa-desktop.sh` e `qa_helper.py` foram localizados na worktree adjacente MD07 e inspecionados: controlam Xephyr, entradas xdotool, captura FFmpeg e encerramento gradual dos processos da sessão. Uma tentativa de captura nova sob Xvfb/container expirou com Docker sem responder; não produziu frame. Instâncias BlastEm/Xvfb preexistentes sem ownership desta QA ficaram intactas. Captura RPG_RT equivalente não foi gerada.
- Validação do incremento: `cargo fmt --all -- --check`, Clippy e suíte completa de `md-assets` (43 testes) passaram. Clippy e testes do workspace raiz passaram (365 aprovados, 7 ignorados). `git diff --check` passou.
- Próximo: aplicar os planos co-residentes aos pixels não-map, modelar cor/proveniência da fonte SGDK, então medir perda/contraste/rampas e budgets por grupo contra PAL.01. Paridade RPG_RT, XGM2 audível, batalha/menu/SRAM cold boot e aceitação MD08 continuam gates abertos; sem PASS global.

## 2026-12-21 — PAL.02 build reproduzível da coleta multiasset

- Commit de código `a900c46844656383ae7e522ad457869c440daaa3`. Duas extrações limpas via `git archive HEAD` executaram `make clean` e `make all QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1` com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm`, QA Fixture marcada, RTP instalado e `--require-real-assets`. Ambas geraram 262.144 bytes, SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; `EXTRA_FLAGS` vazio.
- Header e relatório atuais: `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955` e `ccaa41543b09b7074ab1226a10e73f61fda15b6993fbf982b69d0b6672d18d12`. Os requests completos registram exploração 759/759 tiles e batalha 1.283/1.283 tiles, zero diagnósticos; distribuições `[241,93,288,137]` e `[800,144,202,137]`.
- A ROM reproduzida é byte-idêntica à que já está ligada à captura BlastEm (`18e254...804c0c`) e à prancha cinco estágios (`0324b4...e297ca`). Isso mantém rastreabilidade do binário; não fecha equivalência RPG_RT. O custo é RGB3/luminância BGR9, e sprites/UI/battle ainda não aplicam esses planos.
- A tentativa de cópia inicial em `/tmp` falhou por quota, sem alterar o checkout; a cópia temporária criada pela tarefa foi removida. A execução em `/dev/shm` passou e preservou os arquivos QA não rastreados da worktree. ROM, `build/` e cópia temporária continuam fora do Git.
- Evidência/manifesto commitados em `a51c9b0896b744d17e15f3eb3ae7c50599187353`; push SSH para `feat/md08-real-rtp-graphics` passou e `git ls-remote` leu exatamente esse HEAD.
- Reutilizei o runner BlastEm existente em container `md08-blastem-xdo:local`, agora com Xvfb isolado `:177` criado só para esta QA, `xdotool` para dispensar o modal VSync e FFmpeg `x11grab`. `out/captures/pal02-v3-a900-xvfb.png` (800×600), SHA `e6c49aab575e66f5f40989442e39b202bc8ab1dfe427f61ed9b7be951bcd9b77`, mostra a exploração da ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. Container e Xvfb próprios foram encerrados e verificados ausentes. RPG_RT equivalente estável e áudio XGM2 seguem pendentes.
- O PNG foi atualizado no ID canônico do Drive `1R8JK4BUIDcE8DNOelbRk4ukm428bKi6H`, mantendo o nome e a pasta plana; readback do Drive confirmou 104.723 bytes e o SHA local.

## 2026-12-22 — PAL.02.07-A: importação de eventos reais em modo diagnóstico — IN_PROGRESS

- Em modo `--require-real-assets`, `md06_compile` agora resolve o `IrMap` pelo ID do `MapSource` selecionado e entrega os eventos desse mapa ao MD04. O mapa sintético fica restrito ao modo de demonstração. Testes cobrem seleção por ID e falha fechada se o IR não contiver o mapa selecionado.
- O parser LCF reconcilia `ShowChoices` com os rótulos/índices das ramificações `ChoiceOption`, incluindo cinco opções observadas no Map0002. `Open Save Menu` (11910) e `Open Load Menu` (5001) passam por IR, bytecode e VM. A VM reserva 128 variáveis (512 B) para suportar o ID 100 encontrado no mapa, mantém máximo de cinco opções e pausa/retoma o evento ao abrir/fechar os menus.
- O comando `--event-skip-unsupported` é opt-in; sem ele, a compilação continua estrita. No modo diagnóstico, comandos não suportados e transferências para mapas fora do conjunto compilado viram `OP_NOP` somente com diagnóstico explícito. O relatório registra origem do mapa, eventos/páginas, páginas gráficas e diagnósticos.
- `make all` passou numa cópia descartável do experimento, com `QA_AUTODEMO=0`, `MD08_SCENE_PALETTE_V2=1` e `MD08_EVENT_SKIP_UNSUPPORTED=1`, usando a cópia QA do projeto e o RTP real. Comando: `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm CARGO_TARGET_DIR=/home/joaofagner/.hermes/cache/scratch/md08-event-full-build-20261222/target RM2K3_PROJECT_DIR=/home/joaofagner/.hermes/cache/scratch/pal02-qa-20261222/rpg-rt-fixture RM2K3_RTP_DIR="/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP" make QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=1 all`, no diretório scratch `experiments/md08-real-rtp-graphics`. Map0002 `Brian's House`: 19 eventos, 20 páginas, 2 páginas com gráfico; 86 comandos foram substituídos por no-op diagnóstico. Contagens por opcode: 10130=3, 10150=4, 10810=2, 11030=2, 11110=5, 11120=3, 11130=4, 11960=1, 12110=6, 12120=9, 12320=1, 12330=2, 12410=17, 22410=27.
- Artefatos diagnósticos temporários em `/home/joaofagner/.hermes/cache/scratch/md08-event-full-build-20261222/experiments/md08-real-rtp-graphics/`: ROM 262144 B SHA-256 `a7ff90121be1d83ab64e89f2495451f29d94a89f3aca76dec050faaeba27e1aa`; header SHA-256 `558fe13ed23110c1aeb49eddcd0a2fb3135e35aeea978f8c7ea29a43f0560fd2`; relatório SHA-256 `79be1509fec638740b53269d18352585e30a00fde35cb93122cfb252a85164f6`. A ROM de diagnóstico não é candidata homologada.
- Verificações: `cargo fmt --all -- --check`, Clippy/testes do workspace passaram (394 aprovados, 7 ignorados); `md-ir` fmt/Clippy/testes passaram (21), `md-event` fmt/Clippy/testes passaram (18), `md-assets` Clippy/testes passaram (55). O `cargo fmt --manifest-path integrations/md-assets/Cargo.toml -- --check` segue apontando diferenças de formatação preexistentes em outras seções; sem reformat amplo. `make -C experiments/md08-real-rtp-graphics TEST_OUT_DIR=/home/joaofagner/.hermes/cache/scratch/md08-event-test-final3 test` passou para layout, FSM de batalha e VM de eventos/menus/opções, incluindo cinco opções.
- Limites ainda abertos: o codegen C não emite nomes/IDs dos gráficos por página e o runtime continua desenhando o sprite genérico; não há renderização dos gráficos de evento, orçamento VRAM/DMA por asset, nem teste visual de transparência/prioridade. A porta ausente ainda não foi atribuída a tile ou evento. Os 86 no-ops são lacunas funcionais explícitas; o modo estrito continua rejeitando-as. PAL.02 segue opt-in e `IN_PROGRESS`; nenhuma paridade visual foi alegada.

## 2026-12-28 — PAL.02.07-A: IDs de gráficos de evento e rastreio de quadrantes — IN_PROGRESS

- Correção desta entrada histórica: a descrição acima é válida para a ROM diagnóstica `a7ff9012…27e1aa`, mas está superada pelo código local atual. O compilador MD04 agora emite `graphic_asset_id`, `sprite_vram_slot`, direção/padrão/transparência e tabela C de frames; o runtime C resolve o gráfico pela página ativa. Ainda falta captura de runtime desta revisão.
- `md-map` preserva a identidade de origem de cada célula BG_A/BG_B e expõe `trace_map_cells`. `md-assets::build_map_tile_trace` produz origem por quadrante, palavra VDP, banco, flips, região original do ChipSet, contagem de pixels transparentes e endereço VRAM. O relatório real de Map0002 contém 300 células e zero diagnósticos estruturais. Isso verifica a consistência do pipeline rastreado, não equivalência com RPG_RT nem a interpretação semântica correta de cada desenho.
- `make check-repo-deps` passou em checkout Git completo. Build de diagnóstico completo, em worktree descartável completa com assets QA/RTP reais, `QA_AUTODEMO=0`, `MD08_SCENE_PALETTE_V2=1` e `MD08_EVENT_SKIP_UNSUPPORTED=1`: ROM 262.144 bytes, SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`; `md06_assets.h` SHA-256 `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`; relatório SHA-256 `9e5f6e9d32de445be8305da46f3f3112ff846ec420e10895e14fce4825feec23`.
- O relatório real registra 19 eventos, 20 páginas, 2 eventos/páginas gráficas, assets `Actor1` e `Object1`, 2 slots de sprite/24 tiles/768 bytes reservados, 86 comandos ainda no-op diagnóstico. Orçamentos estimados: mapa 17.216 B, exploração 32.992 B/1.920 B DMA por frame, batalha 54.944 B/7.040 B DMA por frame; os três relatam `fits=true`. Esses são estimadores do compilador, não medição de hardware.
- Verificação Rust: workspace raiz 394 aprovados/7 ignorados; workspaces MD 155 aprovados; `md-assets` Clippy all-targets passou após correção dos lint findings. Os testes host C de layout/FSM/VM passaram. O root fmt/Clippy passou; fmt independente ainda reporta diferenças em `md-gfx`, `md-map`, `md-event` e `md-assets`. `git diff --check` passou.
- O build diagnóstico compila o runtime C/SGDK, mas não remove os 86 no-ops. Nenhuma captura BlastEm/RPG_RT foi gerada para o SHA `277de…`; porta, mobiliário, prioridades, SRAM, áudio XGM2 e paridade seguem sem homologação. Manter PAL.02 opt-in/`IN_PROGRESS`; não declarar `PASS`.

## 2026-12-28 — revisão pré-publicação: máscaras de transparência e limites por mapa

- A revisão independente identificou que o trace comparava apenas contagens de pixels transparentes. Agora compara a máscara completa 8×8 (64 bits), transforma a máscara compilada conforme os flips H/V do VDP e registra a quantidade de pixels divergentes. O teste equal-count/displaced falhou antes da correção; o teste de H+V flip e os dois testes de mismatch passaram depois.
- A compilação MD04 agora reseta slots de sprite por mapa e rejeita mais de 32 eventos em qualquer mapa, capacidade do runtime. `md06_compile` calcula o número de slots residentes como maior slot + 1, pois o runtime carrega um mapa por vez. Testes cobrem reuso entre mapas e rejeição da capacidade.
- JSON compilado legado sem páginas gráficas continua deserializável com `NO_EVENT_GRAPHIC` e tabela vazia. JSON legado com página gráfica é rejeitado explicitamente (`recompile this event set`): o snapshot não contém a tabela densa de assets/frames exigida pelo runtime e não é migrado silenciosamente. No repositório, `md06_compile` compila eventos de IR em cada build; não há consumidor de produção que leia um `CompiledEventSet` persistido. MD06 valida IDs densos para indexar a tabela paralela de frames; o nome do CharSet fica em provenance/relatório.
- `translucent` já é aplicado no encoder como checkerboard determinístico de 50% (teste de frames existente); sprites do VDP não têm alpha. A seleção C valida que page/asset concordam e carrega pixels já stippled, sem depender de um atributo de translucidez do hardware.
- Limite observado na revisão: ainda não há culling/orçamento por scanline para o máximo de 20 sprites do Mega Drive; layouts dinâmicos densos podem perder sprites. O budget atual cobre o layout inicial de Map0002 (estimativa, não medida de hardware). Manter como gate pendente junto dos 86 comandos `OP_NOP`, comparação equivalente RPG_RT/BlastEm, identificação visual da porta, SRAM e áudio.
- Testes após as correções daquela revisão: root fmt/Clippy/testes passaram; workspaces MD compilaram e passaram os testes então executados; `make check-repo-deps` e `git diff --check` passaram. Rebuild de então: ROM SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`; header `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`; relatório `456882c0e36a518835f7bc1221ef77292cf8d7e18b00faf9028cb633709e90d5`. O trace daquele relatório tinha 300 células e 1.720 máscaras da primeira região; essa evidência precede a correção de C-animation abaixo. Map0002 é Brian's House 20×15, 19 eventos/20 páginas, dois assets gráficos; o diagnóstico mantém 86 comandos no-op. Budget inicial: `scanline_fits=true`, pico estimado 2 sprites/48 px por scanline; não cobre mudanças dinâmicas de página/rota. Sem captura BlastEm/RPG_RT; não é paridade homologada.

## 2026-12-28 — C-animation: trace alinhado ao overlay e aos quatro frames — IN_PROGRESS

- A revisão independente encontrou que o trace endereçava células C-animation como tiles normais da tabela de mapa. `md06_compile` agora passa ao trace a mesma tabela C-animation escolhida para o header/runtime; mapas animados exigem exatamente 48 tiles. O trace deriva o slot overlay real (`tile_user_index + compiled_map_tile_count + block*4 + quadrant`), marca a origem do endereço VRAM e compara todas as quatro máscaras por quadrante após os flips H/V do VDP.
- O teste sintético `c_animation_trace_uses_runtime_vram_slots_and_checks_all_frames` valida a tabela faltante como erro, o slot do overlay, endereço válido, quatro regiões e zero pixels de transparência divergentes.
- Rebuild `make QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=1 all` passou em worktree Git descartável e completa, com fixture QA marcada criada por `scripts/qa_helper.py` (workspace `md08-pal02-main-push-final-20261228-102036-104040`, source manifest `sha256:3b7bf938aaa496b595b2a278bc99b69f0da0b165d6ada78ba6018d9925163bbf`), RTP real e `--require-real-assets`. ROM: 262.144 bytes, SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`; `md06_assets.h`: `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`; relatório atualizado: `a2bc8345d071725c45f4245af615ef587a395cafb25f17501bc85830c7373bee`.
- Map0002 contém 300 células/1.720 registros de quadrante, incluindo uma célula C-animation com quatro quadrantes de overlay. O trace comparou 1.732 máscaras de origem e 1.732 máscaras compiladas de frame; os quatro quadrantes do overlay têm mismatch `[0,0,0,0]`, `runtime_vram_tile_index=302` na amostra `(10,4)/top_left`, byte `9664`, e `map_tile_trace.diagnostics=[]`. Isso comprova consistência do trace com a tabela compilada, não paridade visual de RPG_RT.
- Relatório: 19 eventos, 20 páginas, 2 assets/eventos/páginas gráficas, 2 slots/24 tiles/768 bytes VRAM e 9.216 bytes ROM para frames gráficos. O modo diagnóstico ainda converte 86 comandos não suportados em `OP_NOP`. `explore_budget` estima pico inicial de 2 sprites/48 px por scanline; não cobre rotas/páginas dinâmicas. Nenhum comportamento novo foi homologado.
- Verificações atuais: root `cargo fmt --all -- --check`, Clippy e testes passaram (394 aprovados/7 ignorados); testes/Clippy all-targets passaram nos workspaces MD (`md-ir` 21, `md-gfx` 14, `md-map` 23, `md-event` 24, `md-assets` 66, `md-battle` 10, `md-audio` 4). `cargo fmt` standalone passou em `md-ir`, `md-map`, `md-event`, `md-battle` e `md-audio`; `md-assets`/`md-gfx` ainda têm divergências de formatação também presentes no baseline `c00a035`, sem reformat amplo. Host C `make test` passou após gerar os headers; `make check-repo-deps` passou.
- PAL.02 permanece opt-in/`IN_PROGRESS`. Porta/composição visual, captura comparável BlastEm/RPG_RT, execução funcional dos 86 comandos, culling dinâmico por scanline, SRAM e áudio XGM2 continuam pendentes.

## 2026-12-28 — publicação do código PAL.02.07-A em `main`

- Commit de código/documentação `e3e26de6bcf331d5c182b7bc5cb17db3ab88cb97` (`feat(md08): compile event graphics and trace map tiles`), derivado de `main@c00a035f68eadf8eb7a0c9559a6e4bbd88933471`; checkout `main` avançado com `git merge --ff-only`.
- `git push origin main` tentou HTTPS e falhou antes de autenticar (`could not read Username for 'https://github.com': Endereço ou dispositivo inexistente`). Sem alterar credenciais, o mesmo destino foi enviado pela URL SSH já autenticada: `git push git@github.com:fagworio/sgd-maker.git main` passou. `git ls-remote git@github.com:fagworio/sgd-maker.git refs/heads/main` e o checkout local de `main` retornaram exatamente `e3e26de6bcf331d5c182b7bc5cb17db3ab88cb97`.
- `md08-Map0002.emu` permaneceu não rastreado e fora do commit; SHA-256 antes/depois do fast-forward: `b9ae5c24d694fb562f4c7cd96ead53249f9b46bffde1e0411110e50f29f85600`. Nenhuma credencial, projeto privado, RTP ou artefato de build foi adicionado ao Git.
- `megadrive` e `shared-architecture` seguem retidos pelos holders desta mesma meta/worktree durante o checkpoint documental; serão encerrados em ordem inversa após o readback da atualização documental. PAL.02 continua opt-in/`IN_PROGRESS`; este commit não é homologação visual/funcional.
