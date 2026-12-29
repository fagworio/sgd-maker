# Registro de Lacunas de Interface (`UI-01` a `UI-15`) — P2.27

**Atualização:** 2026-12-29
**Fonte estruturada:** [`UI_GAP_REGISTER.json`](UI_GAP_REGISTER.json)

| ID | Achado | Causa raiz | Correção / Estado P2.27 | Status | Pendência residual |
| --- | --- | --- | --- | --- | --- |
| `UI-01` | Faixas horizontais e blocos escuros no fundo das janelas | Fonte transparente + padrão 4-row `UI_TILE_BG0..3` em modo não-tiled | Fonte 4bpp 100% opaca SystemSet-adaptativa (`ui_font.rs::pick_ui_font_colors`) em `TILE_FONT_INDEX` + preenchimento sólido uniforme quando `!bg_tiled` + `PAL_setColor(0, 0x0000)` | `VERIFIED` | — |
| `UI-02` | Fonte larga, recortes de textos e Gold/Ouro junto à borda | Glifos largos 8px sem sombra própria e formatação monetária justa | Glifos 5–6px nítidos em 8×8 com drop-shadow e fundo opaco (`96 ASCII + 24 PT-BR`) + formato `"%5lu %-4.4s"` | `VERIFIED` | — |
| `UI-03` | Cursor e retratos próximos das bordas | Alinhamento manual no painel da party 320×224 | Descritor compilado `Md08UiLayoutConfig` com `root_face_x`, `root_face_back_x` e `root_text_x` | `VERIFIED` | — |
| `UI-04` | Loja sem miniaturas/indicadores, `Equipped` e mensagem inferior | Layout de 4 painéis incompleto e nomes no lugar dos sprites | **P2.27.1:** Loja RM2K3 de 6 painéis declarativos (`Md08UiLayoutConfig`) com **miniaturas gráficas reais `CharSet 24×32` dos 1–4 atores** (`SPRITE_SIZE(3, 4)`, 0 B VRAM extra), termos LDB `0x2b..0x31`/`0x5c..0x5d`, regra primária de comparação + `two_weapon` | `VERIFIED` | — |
| `UI-05` | Skill sem descrição completa | `skill.description` não exportado para o runtime | `md08_skill_descs[]` compilado do LDB e exibido no painel superior de `MENU_SKILL` | `VERIFIED` | — |
| `UI-06` | Status/Equip com campos e indicadores divergentes | Ausência de `Row` em Status e delta `+`/`-`/`=` em Equip | `Row: Front/Back` em `MENU_STATUS` e indicadores `+`/`-`/`=` em `MENU_EQUIP` com `two_weapon` | `VERIFIED` | — |
| `UI-07` | Inventário com contagem divergente em capturas antigas | Estados anteriores ao `AutoStart` de inventário | Inventário 100% dirigido por LDB + `OP_CHANGE_ITEMS`, 2 colunas e descrições reais | `VERIFIED` | — |
| `UI-08` | Save/Load com composição diferente | Limite físico de 3 slots × 320 B (SRAM v3) vs 15 slots no PC | 4 retratos `48×48` + resumo da party + cold boot verificados; limite declarado | `VERIFIED` | Expansão de slots/mundo em `MD12.06` |
| `UI-09` | Título com quantização severa em nuvens | `Title1` em banco único de 15 cores BGR9 | Estrutura original preservada sem branding; multi-banco opcional futuro | `PARTIAL` | `MD13` (polish multi-banco) |
| `UI-10` | Diálogos com vegetação/tiles interferindo na janela | Pixels `0` transparentes em FaceSets + sprites de copa com VDP `priority=1` acima de `WINDOW (y>=152)` | FaceSets forçados opacos (`.max(1)`) + clip VDP hardware em `explore_scene.c` (`priority=0` para sprites com `y + h > 152` quando `dialog_open`) | `VERIFIED` | — |
| `UI-11` | Batalha com formação/HUD diferentes + `CallBattle (10710)` | Opcode `10710` ausente; animações completas são escopo de `MD09` | `IrEventCommand::CallBattle (10710)` → `OP_CALL_BATTLE (0x7F)` → `SCENE_BATTLE` implementado ponta a ponta | `PARTIAL` | `MD09` (engine de animações e HUD completo) |
| `UI-12` | Laboratório com skip de comandos | `Menu Lab P2.15` usa `EnterHeroName (10740)` no evento 25; `QA Fixture` principal já compila 100% estrita | `CallBattle (10710)` compilado estritamente; apenas `10740` permanece pendente em `Menu Lab` | `PARTIAL` | `MD12.04` (`EnterHeroName 10740`) |
| `UI-13` | Pictures com 2 slots físicos e movimento instantâneo | Limite explícito do subconjunto UI P2.26 (pool 112 tiles) | Fail-closed preservado para menus por evento (`H1/H2`) | `PARTIAL` | `MD10.04` (interpolação `MovePicture` e pool dinâmico) |
| `UI-14` | Offsets internos residuais no renderer | Parte dos sub-painéis ainda usa coordenadas relativas em `ui_renderer.c` | `Md08UiLayoutConfig` consolidado nas janelas principais e Loja | `PARTIAL` | `MD12` (unificação de offsets internos) |
| `UI-15` | `MENU.17` (`EnterHeroName`) e `MENU.18` (`Teleport/Escape`) | Dependem de multi-mapa (`MD11`) e entrada avançada (`MD12`) | Mantidos `PENDING` na matriz de menus e formalmente planejados | `PENDING` | `MD11` / `MD12.04` |
