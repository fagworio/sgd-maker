
---
# Roadmap consolidado — SGD Maker

**Atualização arquitetural:** 2026-12-20
**Baseline da trilha AI Studio:** `main@644ca10`
**Baseline da trilha Mega Drive:** `feat/md08-real-rtp-graphics@0a2b0e2` (worktree ativa, lock `megadrive` ocupado durante a auditoria).

### MD09.02 — revalidação do checkout e do host QA (2026-12-31)

- A revalidação foi feita em `feat/md09-vdp-resume@5e70418df4de65f7b5a743afb462fe15fb1e277f`; o checkpoint documental foi publicado após trocar do HTTPS sem credencial para a sessão SSH já autenticada. `main` e `origin/main` apontam para `efcee38b44ae5418990d7d0b09560bbbd379b4ce`.
- Testes C/Python da experimentação e `verify_matrix_coherence.py` passaram; isso mantém os gates estruturais, sem provar VDP físico, replay integral ou paridade RPG_RT.
- Nova leitura `doctor mcp-qa`: zero processos, `HOST_APPROVAL_UNVERIFIED` e catálogo/configuração/transporte `UNVERIFIED`. A sessão não montou o servidor dedicado MD09.02 e não expõe ferramentas de transação para a fixture; nenhuma escrita LCF foi tentada. A1/A2, LAB-A/B/C/D/H/I e MENU.09 permanecem sem fechamento.
- O experimento de escrita direta no empacotador SAT foi rejeitado: perfil da função-frame não isolou o helper e as capturas t11/t26 não foram sincronizadas. Retomar A1 com instrumentação determinística antes de aceitar qualquer ganho.
- Reavaliação posterior: helper de escrita direta, contrato `restrict` documentado, teste BlastEm de 100 frames medidos com queda total de 5.636% e captura Pollen indexada em passo 20 pixel a pixel idêntica. É evidência de um workload QA (`QA_PIXEL_PLANE=1`), não homologação de VDP físico; ROMs/hashes e capturas estão no DEVLOG e no `MD09_TEST_GATE_REPORT.json`.

### MD09.02 — fast path de flips em célula vazia (2026-12-31)

- O compositor agora insere tiles alinhados e sem sobreposição como um bloco, materializando flips H/V/ambos antes de gravar. Testes cobrem bytes, contadores e tile transparente.
- No replay Pollen/slot 10 do BlastEm, dez amostras integradas caíram 3,10% em média; captura sincronizada no passo 20 é pixel a pixel idêntica ao baseline. O perfil específico do helper também reduz o custo das chamadas flip em célula vazia. Hashes, comandos e limites constam no DEVLOG.
- A evidência é restrita ao workload Pollen/QA; não fecha Poison, Battle2, VDP físico, VBlank/DMA, RPG_RT ou homologação transacional dos adapters/LABs. MD09.02 continua `IN_PROGRESS`.

### MD09 — observações de HUD/menu para tarefa de paridade (2026-12-30)

- **HUD/animação:** observação do usuário na captura BlastEm: magia parece desenhar/afetar a HUD. Comparação equivalente com RPG Maker 2003 ainda não foi feita; verificar alvo, frame, prioridade e recorte antes de classificar como bug.
- **HUD/background:** áreas pretas parecem cobrir o cenário. Conferir composição e transparência da janela contra RPG Maker 2003 no mesmo estado de batalha; a captura isolada não prova divergência.
- **Menu de batalha:** `MENU.09=PARTIAL` permanece como registrado no handoff; auditar requisitos pendentes e planejar fechamento em item próprio.
- Manter os três pontos como gates/tarefa de paridade visual; não promover estados sem captura reproduzível. Detalhes em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`.

#### Incidente de setup do Test Play (2026-12-31)

- Uma cópia descartável nova validou marcador/manifesto, mas Battle Test do editor apontou para `T:\r10-12-poison-curves4-editor\SGD Maker QA Fixture\RPG_RT.exe`, não para a cópia nova. O processo foi encerrado antes da magia; sem referência RPG_RT válida ainda.
- Bug aberto: confirmar vínculo entre projeto aberto no editor e runtime iniciado. No próximo ensaio, conferir a linha de comando/caminho completo de `RPG_RT.exe` antes de executar a batalha. Detalhes, hashes e incertezas no handoff.
- Preservar a origem com manifesto inválido e o novo arquivo não versionado `md09-poison-qa.edb` até esclarecer procedência. Não usar o LMT divergente como evidência de alteração causada pelo ensaio.

### MD09.02 — eliminar limpeza redundante do plano PAL2 (2026-12-31)

- `battle_scene_md09_clear_composite_plane()` continua apagando no BG_A as células ativas e zerando os contadores. Removi dela a limpeza integral de `cell_tiles`, pois `battle_scene_md09_composite_plane_begin()` zera a tabela logo em seguida antes de reutilizá-la. O caminho reduz duas escritas completas de 2.880 bytes para uma por frame composto; as células inativas não são consultadas antes do próximo `begin`.
- `make test TEST_OUT_DIR=/tmp/md09-resume-sparse-clear-tests` passou (C runtime/layout/FSM/event VM; Python 7+4+3). Build SGDK com Poison, overlay e `QA_PIXEL_PLANE=1` passou; ROM candidata SHA-256 `a76147cab3dea8134d16d474a61ea8c55ed2e49abb8a6a041532def14ce54f5e`. A ROM ignorada anterior foi restaurada a `504cdc36d06892d084828e189b5b1ddba15fc5d4e21e3194e7d802b3e10ce738`.
- É redução de escrita na rotina, sem medição de ciclos 68000/VBlank e sem replay visual após esta linha. Não altera gate de A1/A2; manter `QA_PIXEL_PLANE` opt-in e MD09.02 `IN_PROGRESS`.

### MD09.02 — replay smoke após o reset PAL2 esparso (2026-12-31)

- Rebuilds da alteração geraram Poison (`a76147cab3dea8134d16d474a61ea8c55ed2e49abb8a6a041532def14ce54f5e`) e Pollen (`c34229efdc64b11cfb2d034265d4fccbdc6cef8a0792ab130286cd8cfe3b40d4`). No BlastEm/Xvfb, Poison mostrou `AN24 F16 R1 E0` em t≈8s e `AN:NONE R0 E0` em t≈26s; Pollen mostrou `AN26 F7 R1 E0` e depois `AN:NONE R0 E0`. Os quatro PNGs e hashes estão em `MD09_TEST_GATE_REPORT.json`.
- O novo smoke cobre só pontos ativo/final. Não demonstra todos os ticks, lunge/morte, igualdade pixel a pixel nem ciclos 68000/VBlank; A1/A2 e MD09.02 continuam `IN_PROGRESS`.

### MD09.02 — retomada VDP e scanline (2026-12-30)

- Scratch temporário foi reduzido por união entre bitmap de tiles vistos e tabela de blocos (80 entradas; máximo geométrico atual 72). A captura Pollen voltou a renderizar; a pegada de memória é a regressão reproduzida, sem mecanismo interno confirmado.
- Poison Breath agora identifica o limite: y=104, 11 sprites-base + 3 do efeito, 328 px/320 permitidos (`E5=MD09_ERR_SCANLINE`). Captura da área acima da HUD; não serve de prova para a hipótese de sobreposição da HUD.
- Correção visual/física do scanline, replay integral das animações e comparação pareada RPG_RT × BlastEm continuam gates. MD09.02 permanece `IN_PROGRESS`.
- Packing retangular exato reduziu padrões de 2.077 para 1.401, mas o snapshot Poison ainda viola o orçamento em y=80 (21 sprites / 336 px). É tentativa reprovada, não avanço de status; manter próximo passo em compositor híbrido com prova de transparência/prioridade e replay integral.
- LAB-D agora tem adapter tipado `database.animation.frame.sequence.replace`, com testes estáticos em LCF, Project Core, Transaction Store e MCP. Mantém `LAB-D=NOT_RUN` até apply/readback/undo autorizado e teste RPG_RT/BlastEm; o QA host continua `process_count=0`/`HOST_APPROVAL_UNVERIFIED`.

### MD09.02 — retomada de instrumentação (2026-12-31)

- `QA_AUTODEMO_SKILL_SLOT` agora é parâmetro do `make`, permitindo reconstruir a sonda Poison (slot 8) sem alterar `main.c`. Build QA reproduziu o ROM conhecido `7d5de0ddca12347c1e0c3905d89c48f7e9492a7e2a8c98b9e98d9b02050e96ee`; captura válida anterior continua mostrando `FAIL Y104 B10/176 E9/160`, total 336 px contra teto 320.
- Uma sonda temporária para expor x/largura por placement foi compilada, mas não produziu captura útil: o runner host abriu o BlastEm sob Xvfb e gravou tela preta. A sonda foi removida; causa do quadro preto não está isolada. Não usar essa tentativa como evidência de runtime nem atribuir causalidade ao compositor.
- `make test` passa, mas compositor, replay completo, adapters/LABs e paridade com RPG_RT seguem sem gate de fechamento; MD09.02 continua `IN_PROGRESS`.
- Leitura atual da conexão `sgd-maker-r10-human-qa` encontrou a fixture consistente, mas o canal exige prompt transacional e o preview não declara os adapters MD09. Ele não satisfaz o gate `mcp-qa --qa-automatic`; LAB-A/B/C/D/H/I seguem sem homologação.
- Replay isolado repetiu ROM Poison `7d5de0dd…50e96ee` e captura `c31ff3d2…774df5` byte a byte; y=104 continua `B10/176 + E9/160 = 336 px`, `E5`. Os testes C/Python passam, mas não validam a correção. Uma sonda x foi descartada por múltiplas instâncias no mesmo display; nenhum código de runtime ficou alterado.

## Prioridades e estado verificável

| Prioridade | Etapa | Estado auditado | Objetivo e gate de saída |
| --- | --- | --- | --- |
| P0 | Auditoria arquitetural | `DONE` — inventário, ADR 0029 e verificações passaram | Mapa de módulos, contratos, dependências, ADRs, divergências e evidência publicados. |
| P0 | Continuidade multiagente | `DONE` — AGENTS, padrão, checkpoint e CI publicados | `AGENTS.md`, padrão, checkpoint e CI permitem retomar por checkout/contratos/evidência sem histórico de modelo. |
| P0 | MD08.00-A | `DONE` (`PASS` fixture QA) | Encerrado com PAL.02 padrão (`6cf5d379…`, evoluída pontualmente em `md-gfx` com `oklab_chromatic_ramps` → ROM `ba2973a5…` eliminando pixels amarelos no `D11` sem custo de VRAM/DMA), 5 estágios + prancha diferencial 4 painéis, 92/92 frames sem flicker na FSM de batalha, áudio XGM2, SRAM cold boot, VRAM/DMA reconciliados e matriz `docs/RM2K3_COMPATIBILITY_MATRIX.json`. Paridade integral RM2K3 segue rastreada na matriz (não presumida). |
| P1 | R10.12 — AI Studio | `IN_PROGRESS` | Fechar `database.class.create` e expansão retrocompatível de Actor em todas as camadas, inclusive Editor e runtime; manter os gates pendentes em DEVLOG. |
| P1 | Consolidação do parser | `DONE` | Parser canônico `crates/project-core/src/lcf_parser.rs` (`ChipSet`, camadas `Map`, `CommonEvent`, `MoveRoute`, `System`), `md-map` desacoplado de `project-core` (consome exclusivamente `md-ir`), testes diferenciais/negativos verdes e ROM MD08 byte-idêntica `6cf5d379…` em 2 builds limpas (`docs/PARSER_CONSOLIDATION_INVENTORY.md`). |
| P1 | Consolidação da IR | `DONE` | IR neutra versionada `v1.5` (retrocompatível com v1.4) com `Terrain`, `Vehicle`, `Terms`, `unknown_chunks` e diagnósticos estruturados; parsing binário residual removido de `lmu_events.rs`; 100% dos 6 crates de backend (`md-gfx`, `md-map`, `md-event`, `md-battle`, `md-audio`, `md-assets`) desacoplados de `project-core`; validação diferencial `verify_ir_differential.py` contra `lcf2xml` com 539 valores e 0 divergências; ROM MD08 byte-idêntica `ba2973a5…` em 2 builds limpas. |
| P2 | Refatoração do compilador | `DONE` | Contratos versionados (`compiler_contract.rs`: `BACKEND_ID`, `SUPPORTED_IR_VERSIONS`, `BackendCompileConfig`, `BackendHardwareBudget`, `BackendBuildManifest`), emissor SGDK isolado (`sgdk_emitter.rs`), orçamento explícito (`hardware_budget.rs`), orquestrador reutilizável (`pipeline.rs`), CLI fino (`md06_compile.rs` 8 linhas), gates P2 fechados (`try_from_rm2k3` estrito + `verify_ir_differential.py --require-qa-fixture` 765 valores / 0 div. estruturais) e ROM MD08 byte-idêntica `ba2973a5…` em 2 builds limpas. |
| P2 | Refatoração do runtime | `DONE` | Runtime Mega Drive modularizado (`main.c` 1.492 → 49 LOC + `runtime_state`, `resource_mgr`, `audio_mgr`, `persistence_mgr`, `ui_renderer`, `explore_scene`, `battle_scene`, preservando `event_vm`, `event_sprite`, `battle_fsm`, `battle_layout`, `save_sram`), telemetria/orçamento físico explícito (`docs/MD_RUNTIME_ARCHITECTURE.md`), manifesto unificado `md06`+`md07` (`sgd.md_unified_build_manifest.v1`), CI integrada (`md-*` + diferencial IR + 4 testes C host), 2 builds limpas determinísticas (`dc9c57e2…`) e homologação BlastEm (`110/110` frames batalha sem flicker, YM2612 `-23.21 dBFS`, SRAM cold boot `LOADED SLOT 1`). |
| P2 | Matriz de compatibilidade RM2K3 | `DONE` (consolidada v1 — lacunas P3 rastreadas) | Gates VRAM fail-closed (`TILE_USER_MAX_INDEX + 1`) e telemetria DMA (display ativo vs. carregamento) corrigidos com testes negativos C; referência `RPG_RT.exe` executada via Wine/Xvfb em cópia descartável (exploração MAE `42.73/255`, animação lareira `192 vs 327 px`, detecção de gap de prioridade na borda inferior da parede); batalha validada em 5 regiões × 110 frames (`0` drops); auditoria hex dos 3 campos `Terms` Shift-JIS registrada; ROM determinística `b65fb0f1…`; matriz atualizada sem inflar `VERIFIED` e lacunas pré-P3 explicitadas. |
| P2.15 | Laboratório de Referência de Menus RM2K3 | `DONE` | Cópia descartável da QA fixture configurada com 4 personagens (`Brian`, `Elena`, `Clara`, `Lucas`), `500G`, inventário, habilidades, `Shop`, `Battle` e `OpenMenu`; capturas nativas reais no `RPG_RT.exe` (4 pranchas oficiais + 13 frames); persistência SRAM dos 5 slots de equipamento corrigida (`MD07_SAVE_VERSION = 2` + teste round-trip C); publicados `RM2K3_MENU_CATALOG.md`, `RM2K3_MENU_COMPATIBILITY_MATRIX.json/.md`, `RM2K3_UI_ARCHITECTURE.md`, `RM2K3_MENU_NAVIGATION.json` e `RM2K3_MENU_CAPTURE_MANIFEST.json`. |
| P2.16 | Auditoria e expansão do parser/IR de menus | `DONE` | Expandidos `project-core` (`inspect.rs`), `md-ir` (`face_index`, `occasion_field`/`battle`, `recover_hp`/`sp`/`rate`, `actor_set`/`class_set`/`state_set`) e novo `md-assets::ui_compiler` exportando comandos reais `system.menu_commands`, party inicial até 4 atores, todos os 84 itens do LDB com descrições/restrições, `terms` e retratos `FaceSet 48×48` reais. |
| P2.17–P2.25 | Grupo 4 atores, UI/FaceSets, Menus completos, Shop/Inn, Batalha e Regressão | `DONE` | Sequência concluída e re-homologada após auditoria `sgd-maker18.md`: curvas reais de atributos/EXP do LDB (`Brian 514/43/69/59/45/43`, `Next 718`), `two_weapon` no 2º slot, bitsets sem limite 16/32 bits, `gold=0`/inventário inicial reais alimentados por `AutoStart` (`OP_CHANGE_GOLD`/`OP_CHANGE_ITEMS`/`OP_FULL_HEAL`/`OP_CALL_SHOP`), `SystemB` azul degradê vertical dinâmico em `PAL3`, `FaceSet` resolvido por `(face_name, face_index)` com carga VRAM sob demanda, 4 retratos no Save SRAM v3 (`3×320 B`), `Title1` real no `BG_B` sem branding, 2 pranchas comparativas (`RM2K3_MD_PARITY_V2_CORE.png` e `EXTENDED.png`), ROM QA Fixture determinística `30fbc947…` (`BUILD1 == BUILD2`) e ROM 4-Party Lab `c3a4820a…`. |
| P2.26 | Interfaces dinâmicas e paridade configurável RM2K3 | `DONE` | Homologação integral (`sgd-maker19.md` + `sgd-maker20.md`): layout compilado `Md08UiLayoutConfig` (`bg_tiled`, altura adaptativa); vocabulário completo `Terms` + CP1252 1:1 com `lcf2xml` (`765/765`, `0` div.) + 24 glifos PT-BR acentuados 8×8 (`Poção`, `Mágica`, `Formação`, `Título`); `ShowInn (10730)` (`OP_SHOW_INN`) e `Wait ON/OFF` ATB real em batalha; menus personalizados por eventos (`ShowPicture`/`MovePicture` com `use_vars`, `ErasePicture`, `KeyInputProcessing 11610`, pool VRAM sob demanda de 112 tiles, `H1/H2` validados sem código C específico → `MENU.20 = VERIFIED`); laboratório diferencial versionado (`scripts/p226_differential_lab.py`) cobrindo casos `A..K`, `D2` mesmo nome e reversão sem limpeza `A→B→A`/`A→D2→A` (`P226_ALL_CASES_A_TO_K_BOARD.png`); ROM QA Fixture determinística `1f850761…` (`BUILD1 == BUILD2`). |
| P2.27 | Paridade visual dos menus, componentes gráficos e roadmap MD09–MD13 (`P2.27.1` fechada) | `DONE` | Fonte 4bpp opaca SystemSet-adaptativa (`ui_font.rs`, `0` listras `UI-01`, métricas 6×8 `UI-02`), `0` vazamento de árvores em diálogos (`UI-10`), `CallBattle (10710)` → `OP_CALL_BATTLE (0x7F)`, **Loja RM2K3 de 6 painéis declarativos com miniaturas gráficas reais `CharSet 24×32` dos 1–4 atores (`0 B` extras de VRAM)**, termos LDB reais (`0x2b..0x31`, `0x5c..0x5d`: `Buy/Sell/Cancel`, `What will you be buying?`, `Owned/Equipped`), regra primária de comparação de equipamentos + `two_weapon` (`CursedBlade +10 ATK/-10 DEF -> UP`), `ui_draw_kv_clipped` eliminando corte `Leather Armor`, `docs/UI_GAP_REGISTER.json/.md`, prancha `P227_1_SHOP_EQUIP_PARITY_BOARD.png` (`3514b165…`) e ROM QA Fixture determinística `cd2f6141…` (`BUILD1 == BUILD2`). **`MD09` liberada (`READY`).** |
| MD09 | Engine de animações de combate | `IN_PROGRESS` (`MD09.01 DONE`, `MD09.02 IN_PROGRESS`) | Compilação e player genérico de `IrAnimation` / `IrBattlerAnimation` (frames, células, `AnimationTiming` SFX/flash/shake, armas independentes, magias multi-frame e sincronização) para batalha e mapa. MD09.02 carrega o working set do frame 0 e resolve tiles para slots VRAM. Bug novo VDP-05: com manifesto idêntico, `a2cbf3d` renderiza Pollen e o baseline `b9c6440` fica preto; `resource_mgr.c` de b9 é suficiente para reproduzir a tela preta com a cena de a2. Poison Breath/Animation 24 também falha no orçamento global (`E5`, `S13/344`) apesar do efeito reduzido a 9 sprites (`E9`). Composição total, timeline/efeitos, validação visual, adapters/LAB-A..L e gates RPG_RT/Test Play bloqueiam o fechamento; ver `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`. |
| MD10 | Engine de eventos e cutscenes | `PLANNED` | Execução completa de `CommonEvent`, `MoveRoute`, interpolação progressiva de `MovePicture`, gerenciador dinâmico de VRAM para Pictures, `EnemyEncounter (10710)`, fade/flash/shake/pan de câmera e cutscenes. |
| MD11 | Múltiplos mapas e mapa mundial | `PLANNED` | Catálogo completo de mapas LMU carregados sob demanda, transferência efetiva entre mapas com troca de ChipSet/paleta/BGM, streaming de mapas maiores que a tela, terrenos, encontros aleatórios e veículos (`IrTerrain`/`IrVehicle`). |
| MD12 | Sistemas avançados do RPG | `PLANNED` | Entrada de nome (`EnterHeroName 10740`), Teleport/Escape (`MENU.17–18`), alterações de grupo por evento e cobertura estendida de condições/variáveis. |
| MD13 | Projeto QA de integração completa | `PLANNED` | Laboratório RPG Maker 2003 multi-mapa jogável integrando menus, animações, cutscenes, loja/pousada, batalha e mapa mundial convertidos integralmente para Mega Drive. |
| P3 | Validação multiplataforma | `PLANNED` | Adaptadores e evidências separados para EasyRPG, BlastEm, RetroArch/Genesis Plus GX, MiSTer e hardware físico. |


## Evidência de fechamento P0 — 2026-12-20

- Auditoria em worktree isolada `codex/p0-architecture-continuity`, baseline `main@644ca10`; o checkout original com alterações locais R10.12/QA permaneceu intocado.
- Dependências do workspace, `cargo fmt`, Clippy, testes Rust/Python e gates semânticos foram executados. `cargo_test_summary.py`: 392 aprovados, 0 falhas, 7 ignorados; Python: 47 aprovados.
- `verify_architecture_contracts.py` passou para os seis crates raiz, grafo permitido, documentos obrigatórios, ADR 0029 e hook de CI.
- A fixture técnica de round-trip retornou `status=pass`, `canonical_xml_equal=true`, `source_files_touched=false`, com 2 chunks unknown antes e 0 depois da conversão `liblcf`. Isso confirma o limite de preservação já documentado; não é prova de round-trip unknown nem homologação no Editor.
- A fixture `minimal-lcf` comparou 568 valores, 0 divergências e hashes de entrada inalterados. O resultado é estrutural e sintético.
- A worktree MD08 e seu lock `megadrive` foram preservados; os gates visuais/auditivos da trilha continuam próprios.

`P0` de arquitetura/continuidade está concluída sem alterar as trilhas de implementação. `MD08.00-A` e `R10.12` seguem independentes. A ordem P1–P3 continua sujeita aos gates de R10.12, MD08, parser e IR acima.

## Baseline auditada e limites

- `main` e `origin/main` estavam em `644ca10`. O checkout original tem mudanças locais de R10.12/QA; a worktree P0 é isolada e não as inclui.
- A worktree MD08 está em `0a2b0e2`, com alterações locais em documentação e lock `megadrive` ocupado. Esta auditoria não alterou essa worktree.
- As branches remotas existentes incluem MD02–MD08. MD00/MD01 estão no histórico local, integrados nos estágios posteriores do desenvolvimento. A consulta do GitHub não encontrou PRs neste repositório.
- Atribuição de commits por agente não está disponível: commits examinados usam a mesma identidade Git. Diferenças são registradas por trilha e componente.
- A pasta Google Drive `Meu Drive / antigravity / sgdmaker` é plana. O roadmap consolidado está no arquivo canônico `roadmap-consolidado.md`; os goals/checkpoints das trilhas mantêm seus IDs próprios.

## Contratos de transição

### P0 → P1

- Usar `docs/ENGINEERING_STANDARD.md` e ADR 0029 como contrato de revisão.
- Completar R10.12 e registrar os resultados do Editor/runtime sem incorporar mudanças locais de outro checkout por cópia informal.
- Definir corpus e paridade de importação antes de mover leitura de eventos de `md-ir`/`md-map` para o parser canônico.
- Manter a IR neutra e versionada; diagnóstico de compatibilidade não altera dados de origem.

### P1 → P2

- Fixar contratos da IR e a matriz de dados/comandos suportados.
- Documentar orçamento e inputs por destino.
- Aprovar interface do backend com compilação determinística e teste de round-trip/semântica apropriado.
- Separar runtime/ABI de estruturas da IR.

### P2 → P3

- Reproduzir build e resultados em ferramenta/host identificados.
- Diferenciar execução de emulador da confirmação de hardware físico.
- Registrar divergências por plataforma e deixar capacidades não comprovadas como `NOT_RUN` ou `BLOCKED`.

## Gates comuns

Os gates de engenharia da raiz são `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, unittest Python, auditorias semânticas e `git diff --check`. Workspaces MD isolados precisam de comandos próprios registrados e integrados à CI antes de uma futura integração de workspace. Os gates funcionais de Editor, `RPG_RT.exe`, EasyRPG, BlastEm, RetroArch, MiSTer e hardware não são substituídos por esses checks.

Consulte [ADR 0029](adr/0029-architecture-boundaries-and-multiagent-continuity.md), [Engineering Standard](ENGINEERING_STANDARD.md), [AI Studio R10](ROADMAP_RM2K3_AI_STUDIO.md) e as evidências por trilha no DEVLOG/checkpoints.

---
## Trilha Mega Drive — contexto histórico e evidência PAL.02

**Atualização desta seção:** 2026-12-28

### PAL.02 — planejamento multiasset, aplicação opt-in e gates atuais — HISTÓRICO (reconciliado em 2026-12-28: ver tabela `PAL.02.07-A..F / PAL.02.08` abaixo como fonte única de verdade)

O commit `2fd2ce47fc1f259b28b5fe2818b79ee79fe6bace` aplica as atribuições v3 em cópias de assets de exploração e batalha, mantendo a saída PAL.01 como padrão. Build estrito com assets reais planejou/aplicou 759/759 tiles de exploração `[241,93,288,137]` e 1.283/1.283 tiles de batalha `[800,144,202,137]`, sem diagnósticos. Duas builds limpas da revisão geraram ROMs idênticas de 262.144 bytes, SHA-256 `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`; header `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório `d99ba60381f4f8547b34d61f88019828493fbeee37f646c293180f0ddd596c30`.

Métricas BGR9 ponderadas por asset não mostram delta positivo: `Interior` −45.997, `Actor1` −3.361.155, `System` 0, `System2A` 0; batalha `Man2 A` 0, `Man2 B` 0, `Horse` −105.820, `Mantis` −325.600, `Grassland` −1.159.200, `System` 0 e `System2A` 0. Essas distâncias não são OKLab; tiles continuam lossy. BlastEm e RPG_RT foram capturados na mesma Map0002 QA, mas a diferença de escala, composição de personagens e HUD deixa a prancha diagnóstica, não equivalente nem homologatória.

**Limite e próximo gate:** manter PAL.02 opt-in e `IN_PROGRESS`. A execução/runtime foi observada, mas não prova paridade visual, áudio XGM2, SRAM, ou todos os estados de gameplay. Não alterar a saída padrão até uma comparação de câmera/estado equivalente e revisão das diferenças. `cargo fmt --all -- --check` da raiz e os checks standalone de `md-map`, `md-event`, `md-ir`, `md-battle` e `md-audio` passaram nesta revisão. `md-assets` e `md-gfx` continuam falhando em formatação; o baseline `main@c00a035` já apresentava essas divergências (105 hunks em `md-assets`, 32 em `md-gfx`). Trace/map adapter e serialização/evento estão formatados; resta uma sugestão de baixo risco no clamp de câmera do budget em `md06_compile.rs:2742`. Não apliquei formatação ampla aos módulos restantes.

**Integração candidata em `main` (worktree isolado):** o merge foi ensaiado sobre `main@fcc2a371` e `feat/md08-real-rtp-graphics@1d9121d`. Conflitos em `inspect.rs`, `DEVLOG.md` e `ROADMAP_CONSOLIDADO.md` foram resolvidos preservando a API mais nova de Project Core e os históricos das duas trilhas. Ajustes de compatibilidade mantêm a identidade numérica de membro de tropa, retiram uma asserção de contagem de itens agora ampliada no fixture, passam `water_sheet_indices` vazio nos exemplos sem água e corrigem cinco avisos Clippy do `md-map` sem alterar regras de autotile.

Validação no tree integrado: `cargo fmt --all -- --check`, Clippy e testes do workspace raiz passaram (sete testes ignorados); Clippy/testes passaram nos crates MD (`md-ir` 17, `md-assets` 47, `md-gfx` 14, `md-map` 23, `md-event` 13, `md-battle` 10, `md-audio` 4). `make assets` estrito e `make test` passaram. Duas builds limpas em modo PAL.02 opt-in geraram ROMs byte-idênticas SHA-256 `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`; header SHA `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório integrado SHA `3e53bb9239a6e205c56a8a7b5f289b6772fae970f74d624ba514dbed7f0843fe`. Merge `f6d535b2e9c759a528f889ced4cf07b7b947fdc1` (pais `fcc2a371` e `1d9121d`) foi publicado e lido de volta; o follow-up documental `48a21f3c45842cc6fd51e65edc7a1094c3c3c98f` também foi publicado e verificado. Os locks de trilha foram liberados. O feature ref remoto segue em `7b8575f`; o merge o inclui sem atualizar esse ref.

**Evidência de reconstrução:** `md06_compile` emite preview PAL.01 full-sheet e preview dos tiles usados com bancos PAL.02. Preview e build real agora verificam que cada cor reconstruída dos índices compilados converte de volta ao mesmo BGR9. A prancha localizada D11 (script `experiments/md08-real-rtp-graphics/tools/pal02_scene_palette_comparison.py`, source SHA `48ce422b…9ce2901b`, PNG SHA `abea1632…3340b025`) mostra original, baseline e plano; regiões não referenciadas retêm baseline. É evidência do compilador/reconstrução, não de runtime.

**Gate de runtime:** auditoria corrigida: `main.c` já carrega PAL0–PAL3 e conserva bits de banco nas células BG_A/B. Adicionado modo opt-in `--scene-palette-v2`/`MD08_SCENE_PALETTE_V2=1`, sem editar `main`; C-animation permanece em PAL0 e usa seus frames remapeados. Cabeçalho candidato QA/RTP gerado e hash registrado no relatório. Próximo gate: build ROM isolada e execução em BlastEm.

### MD08.01-A — preservar banco atribuído por tile no compilador (2026-12-21)

`TilesetInput` agora aceita opcionalmente atribuições por identidade da folha fonte (tile lower/upper, subtile de autotile ou tile de água/frame), e a nametable preserva bancos 0–3 na deduplicação mesmo para padrões 4bpp iguais. O fallback anterior continua em uso na ROM de Map0002: auditoria real passou sem mudança no header SHA `0e80af45…31fad32`; o teste controlado 1×1 verifica todos os quatro bancos e seus bits no word VDP. Esta alteração abre o contrato do compilador, mas ainda não quantiza/remapeia pixels por tile e não demonstra ganho visual.

**Próxima fatia:** terminar PAL.02.07-A: rastrear a origem da porta e preservar a importação/seleção dos gráficos de evento, composição, transparência e prioridade. A antiga sequência map-only fica supersedida por essa auditoria estrutural; manter PAL.02 opt-in.

### PAL.02.07-A..F e PAL.02.08 — subetapas reconciliadas (2026-12-22)

Os identificadores propostos no anexo foram reconciliados como subetapas da trilha PAL.02 existente, não como trilha paralela. Eles não alteram o status global (`IN_PROGRESS`) nem autorizam ativação padrão. O quadro de divergências do anexo é esquemático; os resultados abaixo vêm de testes, relatórios e capturas executados.

| Subetapa | Estado | Escopo e gate |
| --- | --- | --- |
| PAL.02.07-A — integridade estrutural/importação | `DONE` | `md06_compile` seleciona mapa/IR por ID; MD04 suporta CharSets, tile-events opacos do ChipSet, `Comment`, `Label`/`JumpToLabel`, `EraseEvent`, 7 opcodes estendidos e `TransferPlayer` multi-mapa (`0` comandos não suportados em Map0002 e Map0003 no modo estrito). `main.c` usa `facing_dir = 2`, oculta sprites durante `menu_page != MENU_NONE` e `map_tile_trace.diagnostics=[]`. |
| PAL.02.07-B — agrupamento gráfico/continuidade | `DONE` (métrica e seleção) | `md-gfx::scene_palette` agrupa por `SceneGraphicGroupId` e mede `evaluate_group_continuity` (`Map0002`: 71 grupos, `coherence_ppm = 982_436`; `Map0003`: 11 grupos, `coherence_ppm = 943_485`). |
| PAL.02.07-C — registro/reciclagem de cores | `DONE` (métrica e seleção) | `SharedColorRegistry` + `bgr9_to_oklab` / `oklab_distance_sq` em `md-gfx::scene_palette` (`131` cores BGR9 únicas, `20` pares equivalentes, `104` detalhes minoritários em Map0002). |
| PAL.02.07-D — candidatos e seleção determinística | `DONE` (padrão em `PAL.02.08`) | `plan_scene_palettes_v3_candidates` selecionou `oklab_group_continuity` em Map0002 (`mean_oklab 27→22`, `p95 124→95`) e Map0003 (`mean_oklab 34→24`, `p95 178→113`). |
| PAL.02.07-E — recursos físicos integrados | `DONE` (estático) | `map_storage_budget.sprite_vram_bytes = 1792`, `total_vram_bytes = 19008 <= 65536` (`Map0002`) e `16096 <= 65536` (`Map0003`). |
| PAL.02.07-F — homologação visual/funcional/desempenho | `PASS` | ROM estrita reproduzida em 2 builds limpas (`MD08_EVENT_SKIP_UNSUPPORTED=0`, `0` opcodes não suportados em `Map0002` e `Map0003`); SRAM persistida em disco (`save.sram` `4a7864e0…`) e recarregada após cold boot (`LOADED SLOT 1 (LV1 50G)`); áudio XGM2 real comprovado (`-24.1 dB` médio / `-13.4 dB` pico em `blastem-strict-gameplay.mp4` e canais YM-2612/DAC); consumidores reais da VM reconciliados em `PAL.02.08`. |
| PAL.02.08 — consolidação | `DONE` (`PASS`) | Reconciliação dos 7 opcodes estendidos; auditorias `sgd-maker04.md`, `sgd-maker05.md` e `sgd-maker06.md` fechadas (0 pixels opacos perdidos nos 3×4 + teste sintético 12 tiles; livro `diary79` em `PAL0` vermelho fail-closed; herói olhando à esquerda na batalha; cursor `→` no menu com `MENU_WINDOW_TOP_TILE`; transição VBlank limpa; **UI de batalha 30/30 frames sem flicker** `min_white=max_white=4454`; exploração sem HUD artificial herdando RM2K3; VRAM/DMA reconciliados exatamente com JSON: mapa `19.008 B`, exploração `32.992 B`, batalha `54.944 B` / DMA `7.040 B`); **`MD08_SCENE_PALETTE_V2 ?= 1` padrão**; ROM determinística `6cf5d379…` e artefatos atualizados no Google Drive. |

Registro histórico de 2026-12-22: a ROM `a7ff9012…27e1aa` ainda usava sprites genéricos e não emitia asset IDs. Isso foi supersedido pelo build e contrato descritos acima. Os 86 comandos continuam sem execução real, o modo estrito os rejeita e a porta/composição ainda não tem evidência visual comparável.

Atualização de build 2026-12-28: o rebuild diagnóstico usou a cópia marcada `md08-pal02-main-push-final-20261228-102036-104040` (source manifest `sha256:3b7bf938aaa496b595b2a278bc99b69f0da0b165d6ada78ba6018d9925163bbf`) e RTP real. ROM `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`, header `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`, relatório `a2bc8345d071725c45f4245af615ef587a395cafb25f17501bc85830c7373bee`. O trace inclui uma célula C-animation: 1.732 comparações de máscaras de frame, quatro quadrantes no overlay VRAM, zero pixels divergentes e `diagnostics=[]`. Continua diagnóstico, não homologação visual.

Publicação do código 2026-12-28: commit `e3e26de6bcf331d5c182b7bc5cb17db3ab88cb97` foi fast-forwardado a partir do baseline e enviado a `main` por SSH após a tentativa HTTPS falhar por ausência de Username em terminal não interativo. O readback por `git ls-remote` confirmou esse commit; este parágrafo é o follow-up documental. `md08-Map0002.emu` permaneceu não rastreado e inalterado.

Mapeamento dos nomes conceituais para módulos existentes: Asset Group Analyzer → coletor `md-assets::scene_palette` + seleção tipada do ator; Shared Color Registry e Palette Candidate Optimizer → contratos/planejador v3 em `md-gfx::scene_palette`; Hardware Resource Allocator → integrar budgets já existentes; Visual Quality Evaluator → ampliar métricas de `md06_compile`; Runtime Resource Manager → evoluir o runtime já existente em `experiments/md08-real-rtp-graphics/src/main.c`. As máscaras de banco atuais representam as restrições do consumidor desta ROM, não uma regra universal por categoria; a próxima otimização não deve torná-las permanentes. Nenhum módulo vazio ou implementação paralela foi criado.

### PAL.01 — hipótese de pesos por rampa e amostragem da cena (2026-12-21)

### PAL.01 — avaliação de bordas cromáticas do anexo (2026-12-21)

Foi testada a inclusão de bordas BGR9 cromáticas (limiar de distância ponderada 8) no voto de contraste local, para contornos com luminância semelhante. Em Map0002, D1/D2/D5 não mudaram; D11 caiu de 30 para 24 cores efetivas, com erro OKLab médio 0,067→0,072 e perda média de contraste −4,71%→−2,05%. Regra global rejeitada e revertida. Próximo passo continua PAL.02: comparar paletas candidatas por tile 8×8 e impedir regressões por grupo; não alterar a saída da ROM antes de provar ganho em parede sem perda no piso.

Foram avaliadas e rejeitadas duas alterações ao plano global: a amostragem ponderada pelos usos de Map0002 melhorou D2, mas regrediu D5 e achatou D11; um peso aditivo de rampas reduziu erro médio em D11, mas perdeu cores efetivas e contraste e também regrediu D5. O código da ROM foi restaurado ao baseline quantizador homologado. Um helper determinístico para remapear índices usando uma paleta já planejada foi adicionado e testado, ainda sem consumidor no compilador.

**Próxima alteração mínima:** PAL.02 deve definir pedido/resultado versionado por tile 8×8 e cena, para que cada referência possa carregar seu banco; medir Pareto de materiais (cores efetivas, ΔOKLab, contraste e reconstrução) antes de aplicar. Não fixar bancos por material e não antecipar dithering/efeitos. Não declarar ganho visual nesta revisão.

### PAL.01 — regressão sintética de rampa lilás (2026-12-21)

Incluída cobertura para dois tons frios de uma rampa lilás competindo com cores de outros grupos de tiles. A seleção mantém ambos sob suporte primário equivalente; os cinco testes focados de contraste/rampa passaram. A auditoria real Map0002 não foi alterada nesta fatia. A parede continua limitada pela paleta global anterior à composição, então a próxima alteração mínima permanece PAL.02: contrato de pedidos por cena e tile 8×8, sem fixar bancos a materiais.

Uma ordem alternativa de desempate e um bônus de rampa limitado a 24 pontos não mudaram header, métricas ou prancha do ChipSet homologado; ambas foram descartadas. Não atribuir ganho de imagem a essas tentativas.

### PAL.01 — desempate conservador de rampas (2026-12-21)

O seletor usa pares cromáticos suaves como desempate final, somente depois da pontuação anterior e da frequência. Teste sintético confirma seleção conjunta dos níveis de uma rampa sob condições equivalentes. No ChipSet Interior homologado, D1/D2/D5/D11, a paleta e a reconstrução permaneceram iguais à baseline (47.872 pixels, 0 divergências); portanto este incremento não muda a imagem observada. Uma proposta de peso aditivo foi descartada porque regrediu D1 e D2. A paleta continua global; PAL.02 ainda precisa introduzir contexto de cena/tile para resolver a competição entre materiais.

### PAL.01 — remapeamento com peso de luminância (2026-12-21)

No mapa controlado Map0002, foi descartada uma seleção gulosa global porque regredia D1 de 3 cores para 2. A seleção de paleta anterior permanece; o remapeamento agora soma 2× a distância quadrática de luminância à distância RGB BGR9. A auditoria real manteve D1 3/3 e D5 8/9, reduziu a perda média de contraste de vizinhos em D2 de 27,8% para 10,4% e aumentou D11 de 4 para 5 cores efetivas, com menor excesso de contraste. 47.872 pixels reconstruídos sem divergência; ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`. A seleção é ainda global; não se declara fidelidade visual completa. Próximo passo mínimo segue PAL.02: contrato versionado de pedidos por cena/tile.

### PAL.01 — seleção cromática com suporte espacial (2026-12-21)

A análise visual da Map0002 confirmou a regressão da iteração anterior: reservar níveis de luminância antes do ranking podia reduzir D1 de três cores efetivas para uma. O quantizador agora ranqueia por frequência, exposição a bordas locais e suporte em tiles-fonte 8×8, escolhendo primeiro as 15 cores mais bem pontuadas e preenchendo níveis de luminância ausentes por troca com níveis duplicados. Na auditoria real, D1 preserva 3/3 cores e D5 8/9 (antes 7/9); D2 e D11 ainda perdem cores, e a parede lilás continua alterada. Não é prova de fidelidade visual geral. `make palette-audit` reconstruiu 47.872 pixels opacos sem divergências; header SHA-256 `513efd92feecbf7095fe439d1ccbaf78bb0f633ab2d48b135a64b341352d6108`. Duas builds limpas geraram ROM SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`; a captura BlastEm atual SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002` e a prancha de cinco estágios + RPG_RT/BlastEm SHA `17cb99a142d853283ca1f7481282943f10b7074b3d8c06455de2bb0dabd243ae` estão disponíveis. O board revela diferenças de composição e não atesta paridade. O detalhe por padrão está em [`PAL01_PALETTE_AUDIT.md`](PAL01_PALETTE_AUDIT.md). PAL.02 continua sendo a menor evolução arquitetural seguinte: contrato versionado por cena e tile 8×8, sem allocator ou efeitos avançados nesta etapa.

### MD08.01 — primeira integração do mapa de início real (2026-12-21)

`md06_compile` consome agora o mapa indicado pelo `player_start` do LMT, resolve o ChipSet do projeto/RTP e entrega as camadas compiladas ao runtime existente. A seleção geométrica antiga foi removida. A auditoria corrigiu o chunk LDB de ChipSets para `0x14` e alinhou defaults de passabilidade com liblcf. O primeiro build real da fixture escolheu Map 2 “Brian's House” (20×15), início (10,6), ChipSet 3 “Interior”; o relatório mediu 241 tiles únicos e budgets estimados dentro do limite. Duas builds limpas independentes (`TMPDIR=/dev/shm`, `QA_AUTODEMO=0`) produziram ROM byte-idêntica, SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`. BlastEm mostra a cena real; a comparação RPG_RT equivalente falhou com captura preta e permanece pendente. Formatação, Clippy, testes C, testes de workspace, md-map e md-assets passaram. O vídeo e a prancha precisam ser renovados para o hash atual. A fatia e MD08 seguem `IN_PROGRESS`; não declarar paridade nem PASS.
**Baseline da trilha AI Studio:** `main@fcc2a37` (P0 arquitetural integrada)
**Estado de trabalho da trilha Mega Drive:** `feat/md08-real-rtp-graphics`; correção visual de âncoras centro aplicada, ROM e capturas refeitas em 2026-12-21. Push e sincronização Drive desta revisão ficam registrados no checkpoint mais recente.

### PAL.01 — auditoria e baseline do Palette Compiler (2026-12-21)

Implementado o baseline/auditor PAL.01 e refinado o quantizador de `md06_compile` com frequência, bordas locais e suporte por tile 8×8. A primeira versão de reserva de níveis foi substituída após a auditoria detectar regressão em D1. A paleta ainda é global por ChipSet, não há associação fixa PAL0–PAL3 e as perdas remanescentes de D2/D11 estão documentadas em [`PAL01_PALETTE_AUDIT.md`](PAL01_PALETTE_AUDIT.md).

O próximo passo mínimo, PAL.02, é um contrato versionado de pedidos/alocação por cena e tile 8×8 (transparência, prioridade semântica, bancos possíveis e diagnóstico), ainda sem impor algoritmo perceptual, dithering ou efeitos. OKLab, alocação dinâmica, color cycling, Shadow & Highlight e agendamento H-Blank continuam futuros. O refinamento atual tem testes de unitários e gates Rust/C aprovados; build ROM reproduzível, atualização de evidência e sincronização desta revisão ficam registrados no checkpoint.

## Prioridades e estado verificável

| Prioridade | Etapa | Estado auditado | Objetivo e gate de saída |
| --- | --- | --- | --- |
| P0 | Auditoria arquitetural | `DONE` — inventário, ADR 0029 e verificações passaram | Mapa de módulos, contratos, dependências, ADRs, divergências e evidência publicados. |
| P0 | Continuidade multiagente | `DONE` — AGENTS, padrão, checkpoint e CI publicados | `AGENTS.md`, padrão, checkpoint e CI permitem retomar por checkout/contratos/evidência sem histórico de modelo. |
| P0 | MD08.00-A / MD08.02 / MD08.05 / MD08.07 | `IN_PROGRESS` — além da candidata canônica 1×3, uma fixture QA descartável real com `System.party=[1,2,3,4]` foi compilada duas vezes de forma reproduzível (ROM SHA-256 `2116bcf685692abc9ebad95bd5622b2996656b9054db6f8ed7325f9b05e7abcc`). BlastEm mostra quatro membros do grupo à direita, três inimigos à esquerda e os quatro painéis de status sem sobreposição. O budget de scanline é estimado (11 sprites/280 px), não amostrado no VDP. Continuam sem prova as formações especiais, efeitos/poses simultâneos, variações reais e paridade RPG_RT.exe equivalente de 4×3. | Cobrir a matriz de formações reais e formações especiais, provar ataque/efeitos simultâneos, medir scanlines e comparar cenas equivalentes no RPG_RT.exe. |
| P1 | R10.12 — AI Studio | `IN_PROGRESS` | Fechar `database.class.create` e expansão retrocompatível de Actor em todas as camadas, inclusive Editor e runtime; manter os gates pendentes em DEVLOG. |
| P1 | Consolidação do parser | `PLANNED` | Centralizar interpretação semântica e diagnósticos; migrar parsers duplicados somente com testes diferenciais. |
| P1 | Consolidação da IR | `PLANNED` | Versionar a IR neutra, completar campos/diagnósticos e separar origem de destino. |
| P2 | Refatoração do compilador | `PLANNED` | Backends com contratos versionados e artefatos reproduzíveis; SGDK continua sendo um backend explícito. |
| P2 | Refatoração do runtime | `PLANNED` | Isolar o runtime Mega Drive e definir interfaces de evento, batalha, assets, memória e áudio sem presumir outro destino. |
| P2 | Matriz de compatibilidade RM2K3 | `PLANNED` | Cobertura rastreável por comando, dado, parser, IR, backend e runtime, com diagnóstico para suporte parcial/ausente. |
| P3 | Validação multiplataforma | `PLANNED` | Adaptadores e evidências separados para EasyRPG, BlastEm, RetroArch/Genesis Plus GX, MiSTer e hardware físico. |


## Evidência de fechamento P0 — 2026-12-20

- Auditoria em worktree isolada `codex/p0-architecture-continuity`, baseline `main@644ca10`; o checkout original com alterações locais R10.12/QA permaneceu intocado.
- Dependências do workspace, `cargo fmt`, Clippy, testes Rust/Python e gates semânticos foram executados. `cargo_test_summary.py`: 392 aprovados, 0 falhas, 7 ignorados; Python: 47 aprovados.
- `verify_architecture_contracts.py` passou para os seis crates raiz, grafo permitido, documentos obrigatórios, ADR 0029 e hook de CI.
- A fixture técnica de round-trip retornou `status=pass`, `canonical_xml_equal=true`, `source_files_touched=false`, com 2 chunks unknown antes e 0 depois da conversão `liblcf`. Isso confirma o limite de preservação já documentado; não é prova de round-trip unknown nem homologação no Editor.
- A fixture `minimal-lcf` comparou 568 valores, 0 divergências e hashes de entrada inalterados. O resultado é estrutural e sintético.
- A worktree MD08 e seu lock `megadrive` foram preservados; os gates visuais/auditivos da trilha continuam próprios.

`P0` de arquitetura/continuidade está concluída sem alterar as trilhas de implementação. `MD08.00-A` e `R10.12` seguem independentes. A ordem P1–P3 continua sujeita aos gates de R10.12, MD08, parser e IR acima.

## Retomada de implementação MD08 — 2026-12-20

- Causa raiz dos placeholders identificada nos commits MD06 `21e88c5` e MD07 `b604809`; `--require-real-assets` agora falha sem roots/assets reais. A auditoria e testes anti-placeholder estão em [MD08_GRAPHICS_RCA.md](MD08_GRAPHICS_RCA.md).
- Membros de tropa e vínculos `battler_index` atravessam a projeção read-only de Project Core e a IR versionada. O exporter `md06_compile` consome essa IR; não há parser semântico XML/LDB paralelo em `md-assets`. A mudança limitada de API read-only em `crates/project-core` foi autorizada explicitamente pelo proprietário e ficou sob lock compartilhado.
- O resolver usou a fixture descartável e o RTP instalado para inventariar 12 categorias e decodificar PNG, BMP e XYZ1/zlib com precedência projeto > RTP. `Battle2` está ausente das duas raízes. Detalhes, origens, transparência, dimensões, cores e hashes estão em [MD08_ASSET_INVENTORY.md](MD08_ASSET_INVENTORY.md).
- A candidata mais recente foi refeita em duas builds limpas idênticas (`262144` bytes; SHA-256 `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`, sem `-DQA_AUTODEMO`). `cargo fmt`, Clippy, testes do workspace e `make test` passaram; o monitor PipeWire/Pulse da saída BlastEm registrou sinal. A alegação histórica de SRAM cold boot foi corrigida: o readback subsequente mostrou slots vazios e não comprova persistência. Consulte [build-info MD08](../sgd-maker-md08-graphics-fix-build-info.md) para hashes e gates.
- Os dados reais da tropa 0002 executaram como uma party contra três inimigos; o par de capturas RPG_RT/BlastEm usa mesmo ator, tropa e terreno. A prancha tem cinco estágios reais ligados ao SHA de origem. Os testes sintéticos de 3×2/4×4 não comprovam runtime completo: múltiplos heróis, efeitos/armas simultâneos, formações especiais, scanlines e diálogos/NPC permanecem pendentes. MD08 continua `IN_PROGRESS`.

## Baseline auditada e limites

- `main` e `origin/main` estavam em `644ca10`. O checkout original tem mudanças locais de R10.12/QA; a worktree P0 é isolada e não as inclui.
- A worktree MD08 está em `0a2b0e2`, com alterações locais em documentação e lock `megadrive` ocupado. Esta auditoria não alterou essa worktree.
- As branches remotas existentes incluem MD02–MD08. MD00/MD01 estão no histórico local, integrados nos estágios posteriores do desenvolvimento. A consulta do GitHub não encontrou PRs neste repositório.
- Atribuição de commits por agente não está disponível: commits examinados usam a mesma identidade Git. Diferenças são registradas por trilha e componente.
- A pasta Google Drive `Meu Drive / antigravity / sgdmaker` é plana. O roadmap consolidado está no arquivo canônico `roadmap-consolidado.md`; os goals/checkpoints das trilhas mantêm seus IDs próprios.

## Contratos de transição

### P0 → P1

- Usar `docs/ENGINEERING_STANDARD.md` e ADR 0029 como contrato de revisão.
- Completar R10.12 e registrar os resultados do Editor/runtime sem incorporar mudanças locais de outro checkout por cópia informal.
- Definir corpus e paridade de importação antes de mover leitura de eventos de `md-ir`/`md-map` para o parser canônico.
- Manter a IR neutra e versionada; diagnóstico de compatibilidade não altera dados de origem.

### P1 → P2

- Fixar contratos da IR e a matriz de dados/comandos suportados.
- Documentar orçamento e inputs por destino.
- Aprovar interface do backend com compilação determinística e teste de round-trip/semântica apropriado.
- Separar runtime/ABI de estruturas da IR.

### P2 → P3

- Reproduzir build e resultados em ferramenta/host identificados.
- Diferenciar execução de emulador da confirmação de hardware físico.
- Registrar divergências por plataforma e deixar capacidades não comprovadas como `NOT_RUN` ou `BLOCKED`.

## Gates comuns

Os gates de engenharia da raiz são `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, unittest Python, auditorias semânticas e `git diff --check`. Workspaces MD isolados precisam de comandos próprios registrados e integrados à CI antes de uma futura integração de workspace. Os gates funcionais de Editor, `RPG_RT.exe`, EasyRPG, BlastEm, RetroArch, MiSTer e hardware não são substituídos por esses checks.

Consulte [ADR 0029](adr/0029-architecture-boundaries-and-multiagent-continuity.md), [Engineering Standard](ENGINEERING_STANDARD.md), [AI Studio R10](ROADMAP_RM2K3_AI_STUDIO.md) e as evidências por trilha no DEVLOG/checkpoints.

## Continuidade IR MD08 — 2026-12-20

- Engineering Standard/ADR 0029 adotados nesta retomada; branch/worktree, alterações existentes e lock de emulação preservados.
- `md-ir` agora falha fechado em `battler_index` malformado e em divergência de contagem de membros; testes do crate (12), Clippy, fmt e `git diff --check` passaram.
- A leitura canônica do Project Core ainda omite `battler_index`, e o exporter permanece com mudanças locais experimentais. A conclusão do contrato, integração de runtime e validação visual/auditiva ainda não ocorreu. Manter MD08.00-A `IN_PROGRESS`.


## Continuidade IR MD08 — 2026-12-20

- Engineering Standard/ADR 0029 adotados nesta retomada; branch/worktree, alterações existentes e lock de emulação preservados.
- `md-ir` falha fechado em `battler_index` malformado e divergência de contagem de membros; testes do crate (12), Clippy, fmt e `git diff --check` passaram.
- Project Core ainda omite `battler_index` e o exporter contém alterações locais experimentais. Integração do runtime e validação visual/auditiva ainda não ocorreram. Manter MD08.00-A `IN_PROGRESS`.


## Correção do caminho semântico MD08 — 2026-12-21

A inspeção atual de `md-assets/src/project_battle.rs` e `md06_compile.rs` confirma consumo da IR carregada pelo Project Core; não há execução de `lcf2xml` nesses caminhos. Registros anteriores sobre o parser XML são históricos de uma tentativa anterior e não descrevem o delta atual. As mudanças em `crates/project-core` permanecem locais na worktree MD08 e requerem revisão coordenada. `cargo check` do binário passou, mas não foi executado export de projeto RM2K3 completo nem runtime multi-entidade da candidata atual.


## Gate SRAM — readback observado em 2026-12-21

A tela temporária reportou gravação do slot 1, mas a sessão BlastEm posterior mostrou slots vazios e o `.sram` observado não mudou. Sem correlação de encerramento, flush, ROM e arquivo entre sessões, persistência após cold boot permanece não comprovada.


## Qualidade de código MD08 — 2026-12-21

`cargo fmt --all -- --check`, Clippy e `cargo test --workspace` passaram na worktree (363 aprovados, 7 ignorados). O workspace `md-assets` passou formato, Clippy all-targets e 13 testes; `md-battle` passou formato/Clippy e seus 8 testes. Isso fecha somente gates de código/Rust. Exportação completa, runtime/visuais, áudio e persistência SRAM da candidata atual permanecem em aberto.

- O gerador de tabelas C do exporter tem agora teste de ordem/mapeamento para 2 atores e 2 assets Monster; 14 testes de `md-assets`, fmt e Clippy passam. A formação multi-entidade em runtime ainda não foi homologada.

- Implementação local registrada em `62fe40a2f556bc44b51475d7f33c79173d4a63c8`; testes Rust passam, mas integração/CI remota e homologação da ROM candidata não foram concluídas.


Push MD08 no snapshot anterior: commit local `30dadc4319ea32bb46c9f7cc1d8e6450a745226f`; transporte HTTPS sem credencial interativa. Esse estado foi supersedido em 2026-12-21 pelo push SSH documentado abaixo.

## Retomada MD08 — publicação Git e captura atual — 2026-12-21

- Push autorizado por SSH avançou `feat/md08-real-rtp-graphics` de `3b47d3b236328f44c7a44b154a3bb81d19deb82d` para `23fedc4f92b9ff2f2f8129ada4cac573853b8275`; a configuração persistente do remote permaneceu HTTPS. Este registro e o checkpoint/build-info serão enviados em commit subsequente e sincronizados no Drive.
- Os seis artefatos foram restaurados após `make clean`; tamanhos e SHA-256 correspondem ao build-info. No BlastEm, movimento direcional preservou a renderização do mapa. A captura pós-ação ficou parcialmente preta, sem diálogo legível, e não satisfaz evidência de NPC/diálogo.
- O estado de MD08 segue `IN_PROGRESS`. A matriz completa de formações reais, efeitos/animações simultâneos, formações especiais, medição física por scanline e diálogo/NPC utilizável permanecem gates abertos. Nenhum PASS foi acrescentado.


## MD08.02.01 — fidelidade da composição no runtime — 2026-12-21

A inspeção identificou a causa do deslocamento: coordenadas de ator/membro de tropa são centros, mas o layout anterior as usava como cantos superiores esquerdos. O renderer converte centro para retângulos conforme dimensões exportadas e espelha por hardware; a entrada da janela agora limita os sprites a 144 px, sem sobrepor os painéis. BlastEm mostra Horse e dois Mantis à esquerda, Brian à direita e Mantis selecionado. O BattleTest nativo carregou a tropa 0002 usando `RPG_RT.exe BattleTest HideTitle Window 2 0 1 1`; a captura pareada usa o mesmo LDB QA, party, grupo e terreno. A prancha mantém os cinco estágios de asset e acrescenta uma seção comparativa para as duas capturas.

Duas builds limpas (`make clean` e `make all QA_AUTODEMO=0`) produziram ROMs byte idênticas, 262144 bytes, SHA-256 `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b`; `make test` passou para layouts sintéticos 1v1/3v2/4v4 e FSM ATB com party de quatro. O teste do extrator também cobre uma party IR de quatro atores em ordem autorada `[4,2,1,3]`, mantendo índices de banco `[3,1,0,2]`; isso não altera a fixture real `System.party=[1]` nem comprova 4×N no BlastEm. A UI foi capturada ao vivo sem sprite sobre painel. O MP4 de 15 s usa H.264/AAC 48 kHz do monitor PipeWire/Pulse; RMS −23,6 dBFS, pico −12,7 dBFS. O budget report estima 11 sprites/280 pixels na cena real; não é amostragem física.

A ROM ainda executa apenas um herói contra a tropa real de três inimigos; 3v2/4vN não foi validado com conteúdo real no BlastEm. A cena equivalente de RPG_RT foi capturada depois de passar os argumentos completos de tropa/formação/condição/terreno; a cópia QA permaneceu byte a byte igual após o ensaio. Formação especial, animações/efeitos simultâneos, scanline de hardware, cold boot SRAM e NPC/diálogo continuam sem evidência correlacionada. Portanto MD08.00-A, MD08.02, MD08.05 e MD08.07 continuam `IN_PROGRESS`; não houve declaração de PASS amplo.


## Publicação MD08 — readback — 2026-12-21

Os oito artefatos autorizados foram atualizados in-place na pasta `Meu Drive / antigravity / sgdmaker`. Readback por metadata retornou tamanho e SHA-256 correspondentes aos arquivos locais; a listagem da pasta confirmou os nomes canônicos diretamente nela. Os IDs e a estrutura plana foram preservados. A branch foi enviada por SSH; o readback final confirmou `feat/md08-real-rtp-graphics` em `d518e7d06de05a9d3c9c73c6ae43ed6cdb44638b`. A homologação ampla continua `IN_PROGRESS`, com matriz de formações reais, efeitos/animações simultâneos, amostragem física de scanline, cold boot SRAM e NPC/diálogo ainda em aberto.

## MD08.07 — regressão de formação autorada — 2026-12-21

- O commit `57bb4ee` acrescenta testes no renderer C e no exporter Rust para quatro atores com âncoras autoradas válidas. A formação 2×2 com sprites 48×48 é mantida após conversão de centros em retângulos e não apresenta interseção. O rearranjo dinâmico permanece fallback para coordenadas inválidas ou retângulos sobrepostos.
- Passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` (20 testes), `make -C experiments/md08-real-rtp-graphics test` e `git diff --check`.
- A tentativa de `RPG_RT.exe BattleTest` na cópia QA carregou a party gravada no LDB (um ator); não expôs troca de party pela CLI. Uma inspeção da cópia temporária mostrou zero eventos de mapa. Logo, a comparação RPG_RT/BlastEm equivalente 4×3 continua pendente junto às formações especiais, efeitos simultâneos e leitura física de scanline. MD08 continua `IN_PROGRESS`.

## MD08.02.01 — deslocamento de ataque por dimensões reais — 2026-12-21

- O renderer calcula o avanço entre as bordas dos retângulos de atacante e alvo, respeitando direção, espaço livre e limite máximo. O herói mira o inimigo selecionado; o inimigo mira o slot de herói selecionado; skills de cura não avançam. Testes cobrem ambos os sentidos, distâncias curtas, contato, limite zero e ponteiro nulo.
- `make -C experiments/md08-real-rtp-graphics test` passou para layouts 1×1/2×3/3×2/4×3/4×4 e FSM ATB, skills, itens e seleção de alvo. Duas builds limpas com `QA_AUTODEMO=0`, `--require-real-assets`, RTP instalado e `EXTRA_FLAGS` vazio geraram ROMs idênticas de 262144 bytes, SHA-256 `f148e0388437cad5695889eba3db26beb0999a95128592fe39489ba43bd934d1`.
- BlastEm executou Attack manual no encontro real 1×3. A captura durante o avanço mostra o herói indo para a esquerda, em direção ao Mantis; a prancha de 5 estágios liga a saída a `BattleCharSet/Man2 B.png` e à ROM atual. Captura: `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-battle.png`; prancha: `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-comparison.png`.
- O MP4 atualizado tem 28 s (H.264 640×480 + AAC stereo 48 kHz), 823740 bytes e SHA-256 `8094d689f38cc98dc3066a3e2125f02bd35f0baa073a4988afb98bd186f53934`. Foi gravado da tela BlastEm/X11 e do monitor do sink PipeWire real, sem driver mudo; um único sink input era BlastEm. RMS −23,6 dB e pico −13,4 dB.
- A captura `experiments/md08-real-rtp-graphics/out/captures/md08-enemy-attack-lunge.png` registra Horse avançando à direita contra Brian no gameplay gravado do mesmo build. Os dois lados do deslocamento agora têm evidência visual. Efeitos/armas simultâneos, party real 3×2/4+, formações especiais, leitura física de sprites por scanline e paridade integral da interface/fundo permanecem gates. MD08 continua `IN_PROGRESS`.

### Complemento MD08 — contrato de formação RPG Maker 2003

- A inspeção Project Core read-only agora exporta o tipo e referência de animação de cada pose, mapeamento de armas, `weapon_animation` de itens, `Troop.auto_alignment`, `terrain_set` e `appear_randomly`. A IR e o compilador preservam as âncoras/ordem de membros e exigem a flag original de alinhamento.
- O runtime existente atende `auto_alignment=1` com duas colunas calculadas pelas dimensões reais; `auto_alignment=0` conserva coordenadas autoradas. Testes de tamanhos mistos aprovados são sintéticos. A Fixture QA selecionada usa `auto_alignment=0`, 3 membros e 2 assets inimigos, logo não homologa o comportamento habilitado.
- Tipos de pose de animação comum e camada de arma já são preservados no contrato, mas ainda não são renderizados. A compilação recusa pose de animação comum sem suporte de células; não há fallback de pose. Ficam abertos o Test Play equivalente ao RPG_RT.exe, assets de 3×2/4+, efeitos/armas simultâneos, variação de formação e leitura física de sprites por scanline.
- O lock `megadrive` estava ocupado pelo PID 2583527 durante esta retomada e a instrução foi aguardar. O incremento atual ainda aguarda build ROM, captures reproduzíveis, commit/push e publicação atualizada. Não declarar PASS; manter `IN_PROGRESS`.

## MD08.01 — correção de indexação do ChipSet no mapa homologado — 2026-12-21

- Escopo controlado: Map0002 `Brian's House` (20×15), ChipSet 3 `Interior`, início (10,6), da fixture QA homologada; os anexos gráficos permanecem apenas referência. Nenhum mapa novo/grande foi criado.
- Corrigida a ordem semântica de extração D1–D12 usada pelos IDs `4000..=4599`. Corrigido também o alias de IDs C1–C3 (`3000..=3149`) para os primeiros frames reais, colocados fora da faixa dos 144 tiles E. D1–D12 e C1–C3 têm testes de mapeamento por conteúdo.
- Testes: formatação, Clippy, workspace (sem falhas, um ignorado preexistente), md-map, md-assets, testes C layout/FSM ATB e diff check passaram. `TMPDIR=/dev/shm` contorna quota de `/tmp` no workspace.
- Duas builds limpas `QA_AUTODEMO=0` produziram ROMs de 262144 bytes idênticas, SHA-256 `b30d0cfed1189456e69e2c1fc3f1650f9a731613e00b6dc38e585ddf8c0f7ad1`. BlastEm executou a ROM e a captura da cena corrigida está em `experiments/md08-real-rtp-graphics/out/captures/md08-map-corrected-d1-d12-c1-c3.png` (SHA-256 `71bb83eaed514fe792bc90d86c121a48d01042b3a5584917514a0a6117e45789`). A tentativa comparável RPG_RT.exe ficou preta e não é evidência.
- A prancha de cinco estágios está em `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-interior.png` (1800×2030, SHA-256 `644119cb0a0745ae511faaa5922fd3752e5894a9d0fd24c525aa22cc5d3b2745`), vinculada ao ChipSet fonte SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.
- Gates restantes: composição/renderização diferencial de camadas e tiles em cena equivalente, animação temporal C/water, prancha atualizada de cinco estágios vinculada ao hash atual e comparação válida RPG_RT.exe x BlastEm. MD08.01 permanece `IN_PROGRESS`; esta ROM compilada não recebe PASS.

## MD08.01 — comparação RPG_RT recuperada — 2026-12-21

- O quadro preto da primeira tentativa usava `RPG_RT.exe TestPlay Window`. No clone QA, `RPG_RT.exe TestPlay` abriu Map0002 Brian's House e produziu captura válida 644×484, SHA-256 `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`.
- A prancha `md08-map-five-stage-interior.png` (1800×1780, SHA-256 `6eb7a48c51f2d44bbfd22f20c2fc0a03c1d44be57162dba6c255b09fa0c50a89`) agora mostra as saídas BlastEm e RPG_RT lado a lado, vinculadas ao ChipSet fonte por SHA-256. As diferenças visuais confirmam que o renderer segue aquém do original; a captura RPG_RT abre o gate de referência, mas não a paridade. MD08.01 continua `IN_PROGRESS`.

## MD08.01 — remapeamento row-major E/F e origem correta C — 2026-12-21

- A comparação equivalente no Test Play identificou deslocamento de tiles E/F. A referência do renderer RM2K3 confirma ordem de linhas dentro das duas regiões físicas de cada camada e C1–C3 na coluna 3–5, linhas 4–7. A extração agora segue essa indexação; os testes verificam os 144 tiles E, 144 F, doze blocos D e três animações C.
- ROM reproduzível em duas builds limpas: 262144 bytes, SHA-256 `3bb02ce5c88226b30e64985367ff737941e05659d0f1023ad8a3f7f9123fac33`. Testes format, Clippy, workspace (um ignored), md-map/md-assets e C layout/FSM passaram com `TMPDIR=/dev/shm`.
- BlastEm `md08-map-corrected-e-f-c.png` SHA `74edc06eafabbeea5e58b91c21ccda563f5570358d270a245e28fb786a7f44ce`; RPG_RT reference `md08-map-rpg-rt-qa-standard-testplay.png` SHA `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`. A prancha vinculada ao ChipSet fonte está em `md08-map-five-stage-interior.png` (1800×1780; SHA `0d612b2de00bb3149eeef7795471f46fdcf5f81c90494e11ecaf350e3e02f0cb`). O arranjo principal de piso/mobília agora acompanha melhor a referência. Diferenças de sprite/HUD/detalhes e animação C/water continuam gates; sem PASS de paridade.
# MD08.01-C — animação C da cena homologada (2026-12-21)

### Cobertura dos padrões de autotile D

- O teste exercita todos os IDs 0–49 e assegura índices dentro da folha 6×8; as afirmações semânticas explícitas cobrem D46 (quatro bordas), D47/48 (centro) e D49 (preview). Isso é validação de índice/contrato, não substitui evidência visual por variante. `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml`: 11 unitários e 10 integração aprovados.
- O lock exclusivo pertence ao holder desta meta (`md08-map-c-animation-20261221`, PID 2842142). O `flock` persiste até a sessão fechar, independentemente do tempo; a revisão de checkpoint no metadata não altera o kernel lock. Mantido ativo durante a fatia.
- O relatório do mapa real agora serializa `map_autotile_usage`. Map0002 contém 187 células D em blocos 0 (37), 1 (103), 4 (6) e 10 (41), com 32 combinações bloco/padrão; não contém água. Esse inventário é cobertura de entrada, não prova visual de variantes.
- As entradas do relatório incluem coordenadas. A prancha `sgd-maker-md08-graphics-fix-autotiles.png` compara as 32 combinações realmente presentes com os quatro tiles 8×8 referenciados em cada célula; 8.192 pixels BGR9 foram reconstruídos sem divergência. SHA `7c48aec852a7a1fb8084e7a452255ce73cd3e23feb43d9f5639d738188db9e33`, fonte original ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. Isso valida compiler/nametable, não display final em BlastEm.
- O artefato está publicado na pasta plana Drive, ID `1Y0PKOPCseo6d2RykcfvKWRGt5Z8tQSqL`; readback SHA/tamanho conferiu (117873 B).

## MD08.01 — compilação da água A1/A2/B (2026-12-21)

- `md-map` agora decodifica e monta tiles de água A1/A2/B a partir do ChipSet original, incluindo padrão de borda/profundidade e três quadros de animação. `md-assets` exporta a região de água; codegen armazena quadrantes por quadro; runtime os repõe no BG_B a cada 6 VBlanks, integrado ao ciclo já usado por C.
- Testes focais passaram: `cargo test --manifest-path integrations/md-map/Cargo.toml` (20 testes), `cargo test --manifest-path integrations/md-assets/Cargo.toml` (26 testes). A seleção invertida das linhas de água profunda B tem caso de regressão.
- ROM reconstruída com a cena homologada: 262144 bytes, SHA-256 `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`. Captura BlastEm atual e prancha de cinco estágios atualizadas e hash-registradas em `latest-checkpoint-md08-gfx.md`. O relatório mede 0 tiles de água na Map0002.
- O relatório `md06_compile` agora inclui `map_storage_budget` usando `evaluate_map_budget`: Map0002 ocupa 16.704 B de VRAM map-only, estima 13.612 B de dados ROM e 556 B de RAM de colisão/estado; faixa de scroll estimada em 256 B por passo. A cena completa segue com 32.096 B de VRAM e 1.152 B/frame estimados de DMA, ambos dentro do modelo.
- Captura inicial × sul da mesma Map0002 após input real de `Down` documenta scrolling e clamp da câmera: `sgd-maker-md08-graphics-fix-scrolling.png`, 1320×620, SHA-256 `506dec0c047438cb61ae4106eab3a4d37f66007f18352beea6bcd28f843686b5`. Map0002 tem 11 células/tile superior prioritário e 680 células superiores transparentes; ainda faltam cenas equivalentes para todos os padrões especiais.
- Auditoria corrigiu D46 para bordas exteriores completas, com D47/48 centro e D49 preview. A correção não muda a cena Map0002 (não contém 46), portanto ela precisa continuar amparada por teste; não há comprovação visual desse variante no mapa homologado.
- Gate visual ainda aberto: Map0002 homologado não possui célula de água. Não se afirma que o comportamento temporal esteja comprovado em BlastEm até haver uma cena/fixture QA pequena e autorizada com água. MD08.01 permanece `IN_PROGRESS`.

- Map0002 tem uma célula C2 e usa quadro do ChipSet Interior em tempo de execução. A compilação guarda C1–C3, quatro quadros cada, empacotados em 48 tiles 8×8. O runtime reponta somente a célula C compilada para 12 slots dedicados e carrega o quadro seguinte a cada 6 VBlanks; Battle e retorno continuam passando pelo fluxo existente.
- Teste do extrator confirma todos os quadros e quadrantes. Build limpo repetida duas vezes, sem `-DQA_AUTODEMO`, gerou ROMs iguais (262144 bytes; SHA-256 `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d`). BlastEm confirmou diferença temporal localizada no fogo C2; as duas capturas, RPG_RT e prancha de cinco estágios têm hashes no DEVLOG/checkpoint.
- Orçamento de exploração recalculado: +12 tiles (384 B) de VRAM, 32.096 B totais; a cena usa um bloco C, +128 B DMA por mudança, 1.152 B/frame estimados totais. `vram_fits` e `dma_fits` seguem verdadeiros.
- Gameplay visual local tem 6 s, H.264 800×600, sem faixa de áudio; PulseAudio não observou áudio audível do BlastEm. Portanto XGM2 real segue sem homologação.
- Ainda não estão homologados em uma cena real do projeto todos os D autotiles, substituição de tiles, scroll e a matriz de composição/prioridade. A comparação RPG_RT/BlastEm permanece diagnóstica e mostra diferenças. MD08.01 segue `IN_PROGRESS`.
- Correção de auditoria MD08.01-C: D `46` é borda exterior completa, `47–48` centro, `49` preview. A afirmação anterior de que `46` era centro estava incorreta; Map0002 não contém ID 46. Teste específico agora separa estes casos; ver [`tile_rules.h`](https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h). A cobertura visual no mapa homologado não exercita ID 46.

### MD08.01-C — correção semântica independente dos autotiles D (2026-12-21)

A tabela anterior de quadrantes não correspondia exatamente às regras dos lados e cantos RM2K3, apesar de seus testes de faixa passarem. O compilador agora calcula os quatro quadrantes dos padrões 0–46 com regras explícitas de geometria; D47/48 continuam centro e D49 preview. `md06_compile` inclui os quadrantes realmente emitidos no inventário e a prancha os compara ao ChipSet original, evitando que a evidência derive de uma segunda leitura da tabela de implementação. Em Map0002 (20×15), 32 combinações D/187 células foram reconstruídas, com 8192/8192 pixels iguais após quantização BGR9. O ChipSet fonte é `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; ROM reproduzível (duas builds limpas sem `QA_AUTODEMO`) SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`. BlastEm e RPG_RT foram comparados para a mesma Map0002; diferenças visuais continuam. Como a cena não usa água e não cobre todos os padrões D, nem a paridade nem a homologação completa de MD08.01 foram aprovadas. Estado: `IN_PROGRESS`.
- Evidência audiovisual atualizada: gameplay H.264 800×600/10 fps/6 s, SHA-256 `469c59c73deb78b94806ad6f760b6bcc3d20cd02e1318b908e027459256b3de5`, registra input e scroll da Map0002; foi gravado sem áudio. Isso não fecha validação temporal de água nem paridade visual.

### MD08.01 — validação controlada de frames A1/A2/B (2026-12-21)

- Releitura da especificação de continuidade: escopo exclusivo do Map Engine; não mexer em movimento, Event VM, batalha, animações de personagem ou GUI. As duas imagens anexas foram tratadas como referência visual. O trabalho de produção continua em Map0002 `Brian's House` (20×15), sem criar ou modificar mapa grande/canônico.
- O alvo `make assets` com `--require-real-assets`, fixture QA e RTP instalados recompilou a entrada real: Map ID 2, 284 tiles, 11 quadrantes/tile superior de alta prioridade, 680 quadrantes superiores transparentes e 0 células de água. Budget reportado: 17.280 B VRAM map-only, 14.188 B dados do mapa na ROM, 556 B RAM (300 colisão + 256 estado), faixa de scroll estimada 256 B; ajuste de cenário anterior reporta 32.096 B VRAM e 1.152 B/frame de DMA estimados. ROM presente permaneceu SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089` (262.144 B); prancha atual SHA `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`; referência RPG_RT SHA `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`.
- O compilador de água já tinha cobertura A1/A2/B de regiões e quadrantes, mas o teste de integração de frames verificava apenas o tipo A1. Expandido o caso unitário de 1×1 (apenas em memória, não é mapa da fixture) para compilar A1, A2 e B, validar três frames VDP distintos e conferir o frame inicial nas quatro células BG_B. Isso melhora cobertura sem alterar dados/fixtures de projeto ou código runtime.
- `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou: 11 unitários e 10 integração. `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace` e `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics test` passaram (1 teste QA local ignorado no workspace). O alvo `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou e confirmou Map0002.
- A ROM e as imagens não foram reconstruídas nesta microalteração, pois mudou somente um teste Rust de compilador; os hashes lidos acima permanecem os artefatos atuais de código/runtime. O teste unitário sintético não serve como evidência visual de água em RPG_RT/BlastEm. A Map0002 não possui água, logo a homologação temporal visual de A1/A2/B permanece pendente. A diferença visual já registrada entre RPG_RT e BlastEm também permanece; não alegar paridade. MD08.01 continua `IN_PROGRESS`.
## 2026-12-21 — evidência explícita de prioridade por quadrante BG_A

- O relatório AOT mantinha `map_upper_priority_tiles=11`, que conta tiles lógicos RM2K3 de 16×16, mas não explicitava os atributos priority no VDP por quadrante. Foi acrescentado `map_upper_priority_quadrants`; contagem real dos `CompiledMap.bg_a_cells` resulta em 44, quatro quadrantes de 8×8 para cada um dos 11 tiles lógicos.
- O teste `md03_04_05_autotiles_collision_and_vdp_priorities_follow_chipset` agora exige que o tile de alta prioridade marque os quatro quadrantes BG_A; o total sintético esperado é exatamente 4. O tile bridge sem prioridade continua testado como low priority. Sem mudança do runtime.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou com `--require-real-assets` e Map0002. Relatório: 11 tiles 16×16 / 44 quadrantes 8×8 prioritários; 680 quadrantes transparentes; 0 água. ROM continua sem alteração: SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`.
- Testes focais atuais: map priority e `md06_compile` (11) passaram. Gates do workspace ainda serão repetidos antes do commit.
- Estado continua `IN_PROGRESS`: isso confirma compilação de atributos, não comprova composição visual/oclusão em runtime. RPG_RT/BlastEm ainda diferem e a Map0002 não exercita água.
- Relatório gráfico actualizado publicado em `sgd-maker-md08-graphics-fix-budget-report.json` (ID `176_Qt1lm-DdhkkEbp5Dm4VXAs_kp9SjH`), com readback de tamanho/checksum na pasta plana. Isso registra hardware/orçamento; não substitui prova visual de oclusão.
# MD08.01 — rastreabilidade da camada superior (incremental)

- [x] Registrar para cada célula superior real do mapa QA suas quatro referências 8×8 compiladas e atributos VDP no relatório AOT; preservar coordenadas e ID de origem.
- [x] Confirmar no Map0002 que 11 tiles de prioridade alta produzem 44 quadrantes prioritários e que os 680 quadrantes vazios seguem transparentes.
- [ ] Validar a oclusão numa captura runtime equivalente a RPG_RT. A contagem compilada não prova o resultado do VDP.
- [ ] Validar água animada numa cena homologada com células de água; Map0002 contém zero.
- [ ] Manter comparação visual de cena equivalente e demais gates MD08.01 abertos até evidência real.

### Evidência comparativa MD08.01 — atualização

- [x] Corrigir o gerador da prancha para selecionar uma captura BlastEm que existe e registrar dimensões reais de RPG_RT/BlastEm. Prancha 2000×1670, SHA-256 `1f3dc21f4e5649b17af27716586afed0920e390ad5fb994b089a0748913b1c64`.
- [ ] Manter aberta a homologação de paridade de composição, prioridade e transparência; a prancha atual continua diagnóstica.

### MD08.01 — evidência temporal de água em mapa QA existente (2026-12-21)

### MD08.01 — confirmar transição existente até Map0003 (2026-12-21)

### MD08.01 — builds reproduzíveis Map0002 e gates (2026-12-21)

Em cópia isolada do commit `48ffd40`, duas builds limpas com `QA_AUTODEMO=0` e `EXTRA_FLAGS` vazio geraram ROMs byte-idênticas de 262.144 B, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`; candidata local `rom-md08-map2-repro-48ffd40.bin`. A entrada compilada é Map0002 20×15 (10,6), 282 tiles, 11 metatiles/44 quadrantes superiores prioritários, 680 quadrantes transparentes, zero células de água. VRAM estimada: 32.608 B exploração e 54.720 B batalha; DMA estimado: 1.152 B e 7.040 B/frame. Formato, Clippy, testes Rust workspace, testes C layout/FSM e 13+10 testes md-map passaram. A prova Runtime/BlastEm desta nova ROM e água equivalente RPG_RT ainda faltam; por isso a candidata não substitui o demo canônico e MD08.01 segue `IN_PROGRESS`.

Leitura read-only de `Map0002.lmu` confirmou que o evento EV0002 em (10,11) já transfere para Map0003 (9,6). Não é necessário editar o LMT ou criar mapa para comparar água em RPG_RT. Os hashes de `RPG_RT.lmt` e Map0001/2/3 conferem com a cópia QA-base; uma cópia QA descartável marcada foi criada e seu manifesto validado. O build real Map0002 continua determinístico no header; `md-map` passou 13 unitários + 10 integração. A execução visual RPG_RT continua pendente porque o inventário de computador não expôs uma janela nativa do editor/runtime. Próximo passo: usar Test Play visual pelo caminho de evento já existente e comparar Map0003; manter a trilha `IN_PROGRESS`.

- Map0003 `World Map` já existe na fixture QA, mede 20×15 e contém 175 células de água; não foi criado ou editado. Map0002 `Brian's House` permanece o cenário-base controlado de produção.
- `md06_compile --require-real-assets` reportou 13.792 B VRAM, 10.700 B ROM, 556 B RAM e 256 B de DMA estimado por scroll. Build manual experimental `QA_AUTODEMO=0`, spawn Map0003 (9,6), repetida duas vezes: ROM 262.144 B, SHA-256 `40ab0732ae618e3e785c23e4c80e0b4a2941162ca2dd1731c7b565d18f50b052`.
- BlastEm exibiu a água animada e três estados distintos foram capturados entre 15 frames. A prancha de evidência local `sgd-maker-md08-map3-water-cycle.png` (1920×524) tem SHA-256 `1da346e852ff560df72fa15663f20420fcc86e1ba225bd57fc968d105a072d61`.
- RPG_RT TestPlay não criou janela visível no Xvfb usado nesta execução; comparação temporal equivalente segue bloqueada. Não tratar as capturas do BlastEm isoladamente como paridade ou PASS.
- [x] Exercitar água real do Map0003 no BlastEm.
- [ ] Capturar RPG_RT e BlastEm na mesma posição da mesma água.
- [ ] Validar em runtime as prioridades/oclusão das camadas superiores e completar os gates de MD08.01.

### MD08.01 — custo de água incluído no orçamento (2026-12-21)

- O orçamento anterior omitira `Md03WaterAnimCell` e reescritas do nametable por troca de frame. A revisão tipada conta 28 B de ROM por entrada (x/y e 12 palavras u16) e 8 B de tilemap por entrada em cada atualização, separadamente do DMA de scroll.
- Map0003 `World Map`: 175 células → 4.900 B de tabela ROM + 1.400 B escritos no tilemap por atualização (runtime a cada seis frames), 13.792 B VRAM, 15.600 B payload ROM e 556 B RAM. Map0002: 282 tiles únicos, 17.216 B VRAM map-only, 14.152 B payload ROM e 0 B de atualização de água. O array vazio do codegen mantém um elemento nulo de 28 B.
- `md-map` focado passou (11 unitários, 10 integração); formato, Clippy e testes do workspace passaram, com 1 teste ignorado por fixture local. Alteração não muda runtime/ROM. Medidas não incluem todo o custo de CPU/VDP de sprites e UI.
- [x] Contabilizar água compilada e expor custo de atualização de nametable.
- [ ] RPG_RT equivalente da água, prioridades/oclusão em runtime e homologação integral permanecem pendentes.

### MD08.01 — captura equivalente de exploração no RPG_RT (2026-12-21)

- RPG_RT TestPlay abriu a cópia QA Map0002 após configurar `RuntimePackagePath` no prefixo Wine isolado. O prefixo principal, editor e arquivos LCF ficaram intactos.
- Capturas dos dois runtimes correspondem ao começo LMT (10,6), mesma LMT/LDB/Map0002. RPG_RT 644×484 SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`; BlastEm permanece ROM `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331` e screenshot `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`. Prancha `sgd-maker-md08-map-engine-comparison.png` (1680×820) SHA-256 `3589293bc9c82d78133e7022474cb583b9df480d983f6f5c213149ab0859d8ba` mostra diferenças reais de composição/escala.
- As diferenças não estão resolvidas e a água Map0003 ainda não tem captura equivalente. MD08.01 permanece `IN_PROGRESS`.

### MD08.01 — tentativa adicional de Test Play isolado (2026-12-21)

- RPG_RT abriu em Xvfb `:130` a cópia QA descartável marcada; Map0002 foi renderizado em 644×484 com o RTP do prefixo Wine isolado. LMT/LDB/Map0001/2/3 mantiveram os hashes do marcador.
- Eventos de teclado enviados por `xdotool` não moveram o personagem, então não se alcançou a transferência existente para Map0003. A evidência temporal equivalente da água permanece pendente; a tarefa continua `IN_PROGRESS`.

### MD08.01 — causa do bloqueio de navegação no Test Play (2026-12-21)

- A primeira sessão Xvfb falhou ao criar a keymap em `/tmp` por quota; depois da remoção de dumps temporários próprios, um Xvfb novo recebeu teclas em `xev` e Wine Notepad. RPG_RT, normal e com `-test`, ainda não reagiu às setas, Z ou Escape.
- LCFs permanecem intactos. `lcf2xml` confirmou o caminho real EV0002 (10,11) → Map0003 (9,6), portanto a pendência é de controle/ativação do runtime. Comparação equivalente da água segue não comprovada e MD08.01 continua `IN_PROGRESS`.


### MD08.01 — retomada de captura nativa (2026-12-21)

- O CUA desta sessão retornou `apps=[]`; não foi possível abrir ou observar uma janela nativa de RPG Maker/RPG_RT porque `computer.launch_app` não está exposto. Não havia processo Xvfb `:136`, Editor ou RPG_RT ativo.
- Os hashes LCF da fixture QA descartável continuam correspondentes ao manifesto. Nenhum mapa ou dado LCF foi alterado nesta retomada.
- [ ] Capturar pelo RPG_RT a rota existente Map0002→Map0003 e comparar água, composição e prioridades contra a ROM. Manter `IN_PROGRESS` até a evidência visual equivalente.

### MD08.01 — build reproduzível e mapa controlado (HEAD 28871fa)

- [x] Duas builds limpas do Map0002 homologado com assets reais obrigatórios e `QA_AUTODEMO=0`; ROMs byte-idênticas, 262.144 B, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`.
- [x] Relatório Map0002 idêntico nos dois builds: 20×15, 282 tiles, 11 tiles prioritários/44 quadrantes, 680 transparentes e zero água; `real_assets_required=true`.
- [x] Compilação estrita de Map0003 existente confirma 175 células de água animada; não foi criado ou alterado mapa.
- [x] Gates Rust/MD-map/C passaram: fmt, Clippy, 365 workspace tests (7 ignored), 13+10 md-map, layout/FSM C.
- [ ] Executar esta ROM no BlastEm e obter captura atual; compará-la com RPG_RT na cena equivalente e manter os gates de composição/água abertos até evidência.
### PAL.02 — contrato inicial de pedidos por tile (2026-12-21)

O material de auditoria reporta 748/748 quadrantes no PAL0, quantização anterior à seleção dos tiles usados e perdas cromáticas concentradas em D2/D11. A ROM `006d9142…b825de455` foi reproduzida, mas as capturas disponíveis pertencem à ROM `c2179c6c…948331`; por isso não constituem homologação da candidata.

Foi iniciado um contrato versionado de pedidos de paleta por tile 8×8 e um planejador determinístico de cores BGR9 exatas com máscara de bancos, prioridade, transparência explícita e diagnóstico de conflito. O `md-map` já possuía atribuição opcional por tile, mas o build atual continua no fallback escalar. Três testes focados passaram. A nova API ainda não integra a coleta de cena, não altera a ROM e não prova melhoria visual. Próximo passo: integrar `md-assets`, selecionar tiles realmente referenciados, gerar índices locais e alimentar a atribuição existente, comparando com a baseline PAL.01. Estado PAL.02: `IN_PROGRESS`.
### PAL.02 — coleta real de tiles da cena (2026-12-21)

`md06_compile` agora coleta no relatório versionado os tiles 8×8 referenciados pelas camadas reais, incluindo estáticos, autotiles, água (3 frames) e C-animation, ignorando corretamente upper tile vazio 10000. `md-map` já tinha atribuições opcionais por `PaletteTileSource`; a ROM ainda não as recebe. `make assets` estrito com fixture QA/RTP passou: Map0002 produziu 334 requests; no perfil atual apenas PAL0/PAL1 estão disponíveis ao mapa, e o planejador exato atribuiu 129 (88/41), reportou 202 conflitos de união e 3 tiles acima de 15 cores. Header SHA ficou idêntico a `0e80af45…31fad32`; logo, runtime sem alteração. Relatório QA SHA `33ed037437999f3abc06b532b0a7d03c849196cb919139092243db266dd74a48`.

Gate seguinte: incluir histogramas/frequências por cor e remapeamento por tile, avaliar agrupamento/quantização com métricas por material e comparar com PAL.01. Não aplicar saídas incompletas (205/338 tiles não atribuídos). PAL.02 permanece `IN_PROGRESS`.
### MD08.01 / PAL.02 — consolidação arquitetural e desbloqueio da homologação (2026-12-21)

O passo atual reutiliza `scripts/qa_helper.py`/`QaDisplaySession` e o padrão BlastEm em Xvfb isolado. O Xephyr/Xvfb de host não conseguiu criar locks em `/tmp` por quota individual (`EDQUOT`); para executar o mesmo fluxo, o Xvfb existente no container usa tmpfs. Não foi criada infraestrutura gráfica paralela. PAL.02 permanece opt-in.

Reconciliação: `git diff --stat 28871fa..954aaed` resulta em quatro documentos e 41 inserções sem impacto na build. A mudança de `954aaed` até a implementação PAL.02 inclui código de compilador/planejador e rota experimental opcional, por isso foi compilada em duas execuções limpas. Ambas geraram a ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5` a partir do código `3f8edc5`; manifesto vincula ROM, header, relatório e flags em [`MD08_PAL02_CANDIDATE_MANIFEST.json`](MD08_PAL02_CANDIDATE_MANIFEST.json).

Frames gerenciados de BlastEm PAL.01/PAL.02 mostram a mesma cena e geometria, com diferença visível na rampa da parede/piso. Isso localiza efeito da candidata em runtime, mas não prova equivalência com RPG_RT. A captura RPG_RT atual é um frame de fade-in; refazer em estado estável e com mapa/câmera equivalentes segue pendente. A métrica é proxy ponderada RGB3/luminância, não OKLab, 212 tiles permanecem lossy e a alocação do mapa se limita a PAL0/PAL1 para respeitar a posse atual de PAL2/PAL3 no runtime. Manter IN_PROGRESS; nenhum gate de paridade ou PAL.02 global foi aprovado.
### PAL.02 — validação do plano no compilador (2026-12-21)

A fronteira plano→compilador agora rejeita `scene_id` divergente, banco fora da máscara permitida, alteração de transparência, mapeamento de cores duplicado/incompleto/extra e índice fora das entradas usadas pelo banco. Teste negativo exercita cada caso. Gates executados: foco `scene_palette` (6), fmt, Clippy workspace e testes workspace (365 aprovados, 7 ignorados); `make assets` com assets reais e com a opção PAL.02 também passou. A saída PAL.02 observada permanece 334 tiles em PAL0/PAL1 (241/93), 212 lossy, distância 65127.

Esse incremento protege o contrato existente sem alegar que a arquitetura está consolidada. Próxima etapa executável: versionar proveniência de asset e identidade espacial do tile diretamente no pedido, tipar diagnósticos e incluir recursos simultâneos de atores/UI/ fontes/ animações no planejamento antes de ampliar os bancos disponíveis. Manter PAL.02 opt-in e `IN_PROGRESS`; OKLab, regressões por grupos ampliados e paridade RPG_RT não estão concluídos.

A revisão `9c9ac6d2a645547cd596e54db1be963f3331ccb2` foi reconstruída duas vezes, limpa, em worktree isolada. As duas ROMs de 262144 bytes têm SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, idêntico ao candidato que gerou os frames BlastEm já registrados; cabeçalho e relatório também conferidos no manifesto. Isso vincula os frames PAL.02 a esta revisão pelo hash binário, mas não fecha comparação equivalente com RPG_RT.

### PAL.02 — contrato de proveniência v3 usado pelo coletor e planejador (2026-12-21)

O request/plan v3 leva proveniência sem caminhos locais (categoria, nome lógico, SHA e origem), identidade de tile por região/índice, banco permitido, transparência explícita, prioridade e diagnósticos tipados. O coletor real preenche o contrato; `md06_compile` usa o planner v3 com a baseline PAL.01 protegida e adapta as identidades para `md-map` apenas no limite existente. No Map0002 real, o relatório lista 334 identidades de tiles do ChipSet Interior, SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.

Suites completas: `md-gfx` 14 testes, `md-assets` 42; ambos Clippy all-targets passaram; fmt, Clippy e testes do workspace raiz passaram (365/7 ignorados). O relatório agora inclui diagnósticos v3 tipados (zero no Map0002), além da proveniência. Header SHA `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report SHA `660d68e32bc723b14f19bfef58a9695881760a7e0a6e3bea3fff81b22c0e1443`. O plano ainda considera apenas o ChipSet Map0002 e deixa PAL2/PAL3 aos consumidores já existentes; incluir atores/UI/fontes/animações simultâneos e comparar RPG_RT são gates abertos. Não declarar PAL.02 concluída.

A revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3` foi compilada duas vezes de forma limpa com PAL.02 opt-in, assets reais obrigatórios e `QA_AUTODEMO=0`. ROM SHA nas duas execuções `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, igual ao binário já capturado no BlastEm; manifesto atualizado para associar a captura, header e relatório v3 a essa revisão. Ainda falta comparação equivalente RPG_RT, então o gate de paridade segue aberto.

### Captura BlastEm atual da candidata v3 — 2026-12-21

- Confirmei antes da execução que `experiments/md08-real-rtp-graphics/out/rom.bin` na worktree isolada tem 262144 bytes e SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, igual às duas builds limpas da revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3`.
- Executei esse binário com o container QA já existente `md08-blastem-xdo:local`, em Xvfb isolado `:170`; a captura foi feita por FFmpeg do host a 800×600. PNG `experiments/md08-real-rtp-graphics/out/captures/pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. A inspeção visual mostra o interior, personagens e HUD renderizados.
- Um frame diagnóstico separado, SHA-256 `8e86e4c1669fe97e48aa0cf4a8223f7f490be32c7f6d7340ec1cd7a07c6404c4`, registra o primeiro erro do runner: HOME temporário parcial impediu criar os diretórios de cache/save. A nova execução montou o HOME temporário completo e abriu a cena. Os dois containers/Xvfb da tarefa foram encerrados; processos preexistentes ficaram intactos.
- A ROM avulsa já presente na raiz da worktree tem SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331` e é de outra candidata; não foi usada como evidência. Os caminhos antigos de captura PAL.01/PAL.02 citados em registros anteriores não foram encontrados neste checkout e não foram reutilizados.
- O resultado comprova renderização da candidata em BlastEm, não paridade equivalente com RPG_RT, áudio XGM2, batalha, SRAM, cobertura de todos os assets nem a prancha obrigatória de cinco estágios. PAL.02 e MD08 continuam `IN_PROGRESS`.

### Prancha PAL.02 de cinco estágios — 2026-12-21

O script existente `experiments/md08-real-rtp-graphics/tools/md08_map_evidence_board.py` foi reutilizado com `--scene-preview` e `--autotile-block 10` (D11, usado em seis padrões do Map0002). A prancha `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-pal02-v3.png` (2000×1670) tem SHA-256 `0324b401ad2d8e24797ec0feb1627dca84b07f2bd9e19aac1860029270e297ca`. Ela compara a mesma região D11 nas etapas original, baseline BGR9 e preview dos tiles 8×8 remapeados pela cena PAL.02, e termina na captura BlastEm. O estágio 4 usa `chipset_4_tiles_scene_palette_v2.png` recortado pelas coordenadas RM2K3 originais, não o preview PAL.01. O cabeçalho associa a fonte `Interior` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` à ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`.

O painel inferior inclui o RPG_RT estável existente da mesma fixture/Map0002 (PNG SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`) e a captura PAL.02 recém-gerada. A composição não é temporalmente equivalente: posição/quantidade de personagens, HUD e escala diferem. A prancha é rastreio do asset e diagnóstico visual; não comprova paridade estrita. O screenshot BlastEm atual é evidência visual válida da ROM identificada, mas não valida áudio XGM2 nem batalha/SRAM.

### MD08.01 / PAL.02 — conciliação da auditoria anexada — IN_PROGRESS (2026-12-21)

- [x] Reconciliar a auditoria antiga com a implementação atual: PAL.01 quantizava a imagem como um todo; o coletor PAL.02 atual limita pedidos aos tiles 8×8 efetivamente referenciados pelo mapa e suas animações.
- [x] Preservar a baseline PAL.01: 32 padrões, 187 células, 748 quadrantes, 47.872 pixels opacos, zero divergências, 100% PAL0 na medição original e 17.767 pixels com códigos BGR9 descartados.
- [x] Manter o contrato v3 existente: proveniência de assets, identidade de tile, histograma/frequência, transparência, prioridade, máscara de banco e diagnóstico tipado; não criar v4 sem lacuna demonstrada.
- [x] Acrescentar regressão negativa: cor em região não referenciada do ChipSet não pode entrar em nenhum pedido de paleta.
- [x] Coletar em pedidos separados os assets simultâneos que o runtime atual carrega em exploração e batalha, com proveniência e tiles 8×8: ChipSet do mapa e animações, frames de Actor1 realmente usados, UI derivada de System, System2A, backdrop adaptado, poses de BattleCharSet e Monsters selecionados.
- [x] Derivar máscaras por região a partir da composição observada no runtime atual. As máscaras atuais refletem os quatro bancos usados pelo renderer; não são associação permanente entre banco e categoria.
- [ ] Representar o texto do SGDK como requisito de cor de fonte com proveniência do runtime; ele não é um asset RM2K3 atualmente resolvido pelo collector.
- [ ] Aplicar as atribuições v3 e paletas planejadas aos pixels de atores, UI, backdrop e monstros no caminho ativo de compilação. Por enquanto esses planos são diagnósticos; o modo opt-in só aplica a projeção do mapa.
- [ ] Avaliar depois quantização perceptual OKLab→BGR9 e agrupamento de tiles com regressões por grupo, p95, rampas/contraste, transparência e budgets CRAM/VRAM/RAM/DMA. Não antecipar dithering, Color Cycling, Shadow & Highlight ou H-Blank.
- [ ] Refazer cenas RPG_RT/BlastEm em estado equivalente e manter toda evidência vinculada ao SHA da ROM executada. XGM2, batalha e paridade visual permanecem gates separados.

`git diff --stat 28871fa..954aaed` continua sendo a reconciliação histórica de quatro arquivos de documentação/41 inserções; o incremento atual muda Rust no coletor/adapter e o relatório de build. Com assets reais, as requests exploração/batalha retornam 759/1.283 tiles, com zero diagnósticos. O header atual conserva SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; o build SGDK mantém ROM SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. A imagem anterior continua ligada a esse SHA, mas a tentativa de captura nova expirou sem frame devido ao Docker sem resposta. PAL.02 permanece `IN_PROGRESS`; o plano ainda não alimenta sprites/UI/battle no runtime e o frame RPG_RT não é equivalente.

No commit `a900c46844656383ae7e522ad457869c440daaa3`, duas builds limpas independentes em cópia isolada `/dev/shm` repetiram a ROM `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. A captura BlastEm armazenada e a prancha de cinco estágios têm esse mesmo hash de ROM; a captura continua vinculada ao binário byte-idêntico, enquanto a paridade RPG_RT e aplicação das paletas aos assets não-map continuam gates abertos.

## 2026-12-28 — PAL.02.07-A: identidade dos gráficos de evento e rastreio de tiles — IN_PROGRESS

- O caminho local MD04/MD06 emite IDs determinísticos de gráficos de evento, slots VRAM reutilizados por mapa e metadata da página; o runtime C resolve asset/frame pela página ativa. `asset_id` é validado como índice da tabela paralela de frames. `md-map` preserva origem por quadrante; o trace de Map0002 compara 1.720 máscaras 8×8 da primeira região após flips H/V, sem divergências de transparência nem diagnósticos estruturais.
- Rebuild SGDK diagnóstico completo em worktree Git descartável, com fixture QA/RTP real, `QA_AUTODEMO=0`, PAL.02 opt-in e `--event-skip-unsupported`, passou. ROM SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d` (262144 bytes), header SHA-256 `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`, relatório SHA-256 `456882c0e36a518835f7bc1221ef77292cf8d7e18b00faf9028cb633709e90d5`. Map0002: 20×15, 19 eventos/20 páginas, 2 assets gráficos; reporta 86 comandos sem suporte.
- Isso não é PASS de compatibilidade: 86 comandos ainda viram no-op somente no modo diagnóstico; não foi capturada comparação BlastEm/RPG_RT desta ROM; falta cap/culling por scanline para estados dinâmicos e a identidade visual da porta/composição continua sem confirmação. O orçamento inicial estima 2 sprites/48 px por scanline, mas não cobre mudanças de página/rota. PAL.02 permanece opt-in/`IN_PROGRESS`; não alegar paridade.

---

## Planejamento detalhado — MD09 a MD13 e P3 (P2.27.12 — 2026-12-29)

Sequência oficial após o fechamento da `P2.27`. `MD09` passa para `READY` (pré-requisitos de IR, compilador, runtime modular e UI cumpridos); `MD10–MD13` e `P3` permanecem `PLANNED` até sua execução real com evidência verificável.

### Visão geral da sequência

| Etapa | Estado | Objetivo | Dependência principal | Gate de saída |
| --- | --- | --- | --- | --- |
| P2.27 | `DONE` | UI dinâmica, componentes e paridade visual/funcional no escopo | P2.26 e auditoria UI-01..15 | Laboratório diferencial, regressões e evidências publicados |
| MD09 | `READY` | Engine de combate e animações | P2.27, IR, compilador, runtime de batalha | Animações e efeitos orientados pelo LDB em cenários reais |
| MD10 | `PLANNED` | Eventos, Pictures, rotas e cutscenes | MD09 para serviços de animação; VM existente | Cutscene e eventos gerais executados fielmente |
| MD11 | `PLANNED` | Múltiplos mapas e mapa mundial | MD10, compilador de mapas e resource manager | Mundo conectado com streaming, transferências, terrenos e veículos |
| MD12 | `PLANNED` | Sistemas avançados de RPG | MD09–11 | Fluxos de RPG completos e dados persistidos |
| MD13 | `PLANNED` | Laboratório integrado de compatibilidade | MD09–12 | RPG original QA end-to-end e corpus reproduzível |
| P3 | `PLANNED` | Validação multiplataforma | MD13 e lacunas pertinentes auditadas | Evidência separada de execução por plataforma |

### MD09 — Motor de animações e combate orientado ao banco de dados (`IN_PROGRESS` — `MD09.01 DONE`, `MD09.02 IN_PROGRESS`)

**Propósito:** transformar poses básicas atuais em uma engine de animações genérica orientada a dados, consumindo `IrBattlerAnimation`, `IrBattlerAnimationPose`, `IrBattlerAnimationWeapon`, `IrAnimation`, `IrAnimationFrame`, `IrAnimationCellData` e `IrAnimationTiming`.

| Subetapa | O que implementar | Gate e evidência |
| --- | --- | --- |
| MD09.01 (`DONE`) | Inventário de BattleCharSet, armas, Animation, Animation2, monstros, poses, frames/células, timings e referências | `docs/MD09_ANIMATION_INVENTORY.json/.md`, `MD09_ASSET_MANIFEST.json` (`206/206`), `MD09_LCF_IR_DIFFERENTIAL.json` (`18.550` comp., `0` div.), `MD09_RM2K3_REFERENCE_BOARD.png` (`5a0f5d70…`) |
| MD09.02 (`IN_PROGRESS`) | Compilador de sequências, recursos por identidade, atlas, deduplicação, duração e offsets | Diferencial LCF×IR: 143.855 campos, zero divergências; compiler v3 integrado em `make assets`; 140 animações/26 atlas/384 poses/256 armas/115 monstros. PAL.02 reutiliza os quatro bancos BGR9 do relatório Battle com validação de identidade/revisão; manifesto atual `03f89029…`, SAT estimada 72/80. O working set MD09 reserva 253 tiles para esta fixture (pool 1169..1421, limite efetivo 1441), pois o planner usa o número de atores realmente carregados em vez de reservar quatro poses quando só há um. Pollen/Animation 26 executou no BlastEm: 6 células, 2 tiles, frame offset 1 renderizado, erro 0; captura `out/captures/md09-blastem-pollen-working-set-qa.png` SHA-256 `1c04651e90b818753733c1993bef68a92c2df4c69610207f8955f5eb1cd64b93`, ROM QA `ffbbe15c…5e741e`. Addendum 2026-12-29: no build QA `de8482dee248eeb95f3134ad344ce9f5de1fef79c40e9217794551a83b869bab`, BlastEm observou a sequência Pollen inteira (`M22`, `N23`, sem erro); captura `out/captures/md09-blastem-pollen-full-timeline-qa.png`, SHA-256 `8e7271c980fb487119b199b002027b8dbf635ecdf97a88df8cbf8feeddb8b199`. `make test`, fmt, Clippy e `cargo test --workspace` passaram; build normal sem QA passou, ROM `802180a0672489aea3bd22e57e1dd3f80171da50b1765cf5749e89e7fcbbce3f`. Isso fecha só o playback temporal Pollen; os gates listados abaixo seguem abertos. O contrato C preserva `scope`/`position`; o runtime desenha cells neutros e avança frames por tick, segurando o último frame e pausando o tick enquanto o DMA do working set está pendente. Timings RM2K3 são 1-based: frame 1 dispara no tick 0; a duração cobre até o número do último frame (12/140 animações passam 45 ticks; máximo 99). O runtime despacha SE uma vez por tick, aplica flash de tela por paletas BGR9 e screen shake de 32 ticks em BG_A/B e sprites; 120 variantes XGM2 cobrem 215 eventos (1.761.280 B após rescomp). A FSM interpreta escopos de skill 0..4 e reúne instâncias por alvo; testes host cobrem seleção, distribuição dos cinco escopos e capacidade. `make test` e builds SGDK passaram; ROM QA `ffbbe15c…5e741e`, ROM normal sem `QA_AUTODEMO` `dd772be0…d377bf4c`. Testes host também cobrem stride, anchors, timeline, despacho de timing, flash e shake; 26/26 atlas têm PAL0–PAL3 idênticas às quatro paletas carregadas. Os ChangeSets `database.animation.cell.scalar.replace` e `database.animation.timing.scalar.replace` ligam campo/valor à proposta, planejam em memória e são recalculados byte a byte; schemas limitam escalares de célula e timing/SE numérico. Ainda não houve transação real: a conexão QA informa `write_capability=unavailable` e o processo não tem `--qa-automatic`; LAB-A..K com escrita/readback aguardam esse servidor. Limites: balance diferente de 50 falha fechado; composição sobreposta, transforms, flash em alvo, prioridade visual e paridade completa seguem pendentes. A captura antiga de Fire Breath prova somente batalha/mensagem `affects 3`, não playback. Backend SDL/Xvfb validou boot/render da cena de exploração a 60 fps, não animação. Captura `out/captures/md09-blastem-runtime-exploration.png` SHA-256 `74dbeeed08da7b88cfffc918e476091b5f27dcc1629e65a8c617d5a90c5a0378`. LAB-L compile cruzado passou em duas fixtures com hashes LDB distintos, sem mutação/readback do editor.
| MD09.03 | Player de animação de atores e monstros, orientação, camadas e deslocamento | Capturas temporais de idle, ataque, defesa, recebimento de dano, vitória e derrota |
| MD09.04 | Armas, efeitos de habilidades e magias, posição por alvo, expansão para múltiplos alvos, opacidade/zoom/tom | Mesma ação na origem e ROM, diferenças físicas explicitadas |
| MD09.05 | Sincronização de eventos de golpe, dano/efeito, áudio autorizado, flash e conclusão de ação | Traço temporal com estado, tempo de efeito e ação |
| MD09.06 | Estados especiais, KO, reações, animações de vitória e retorno | Casos unitários e jogáveis; nenhuma perda de estado |
| MD09.07 | Tropas, formação, seleção de alvo, invocações/efeitos aplicáveis e eventos de batalha | Cenários por recurso, IDs e variantes reais; listar suporte parcial |
| MD09.08 | Planejamento VRAM/DMA/SAT e integração com HUD, mapa e serviço reutilizável de animação | Orçamento por cena, testes de limites, sequências RPG_RT × BlastEm |

### MD09.02 — handoff Antigravity (2026-12-29)

- O compositor atual voltou ao caminho por sprites depois que a camada de animação BG_A cobriu a cena com tiles vazios e gerou tela preta. A ROM de produção (`0a8845da…e4c605`) e a sonda Pollen (`671b619b…9828d0`) foram observadas no BlastEm. O snapshot QA registra Animation 26, três inimigos, `R1 E0`; não é timeline completa do hash atual.
- Registro histórico: Poison Breath/Animation 24 havia terminado com `E1` em um ROM antigo. No hash QA atual, o gate exato foi reproduzido como `E4=MD09_ERR_SAT_BUDGET`, Animation 24/F2, três alvos; ver checkpoint de 2026-12-30 ao final. A tentativa antiga de agrupamento 4×4 tornou QA e produção pretos e foi retirada; agrupamento novo precisa preservar ordem VRAM, paleta, flip e transparência.
- Mantêm-se pendentes SAT/scanline e composição física, zoom/tom/transparência, flash em alvo, prioridade/paridade, Battle2 no editor/runtime e LAB-A–K com mutação/readback. LAB-J/K só têm testes negativos do compilador; LAB-L é compilação cruzada read-only. Gate de escrita QA precisa estar efetivamente disponível; não contornar.
- O handoff com checklist 01–17, comandos, hashes e passos para retomar está em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`. MD09.02 continua `IN_PROGRESS`.
- Gates do handoff: `make test`, builds SGDK normal e QA, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `git diff --check` passaram.

### MD09.02 — adapters tipados H/I e handoff atualizado (2026-12-30)

- A evidência anterior de host QA indisponível foi superada: `docs/MD09_LAB_RESULTS.json` registra servidor `sgd-maker-r03-qa --qa-automatic` verificado, transação mínima com undo exato e `LAB-E/F/G/J=PASS`. `LAB-L=PASS` cobre compilação cruzada sem edição C; `LAB-K=COMPILER_NEGATIVE_PASS` cobre somente gate negativo do compilador.
- **Estado atualizado dos adapters:** LAB-H (`database.enemy.battler_hue.replace`) e LAB-I (`database.battler_animation.speed.replace`) estão implementados e com testes; ambos usam `status=NOT_RUN`, `adapter_status=IMPLEMENTED`. LAB-A/B/C/D ainda não têm adapter tipado. Para I, o speed do editor usa os enums `8=fast`, `14=medium`, `20=slow` conforme liblcf. Nenhum adapter equivale a prova do editor/runtime antes de executar transação QA completa.
- **Gates desta revisão:** fmt, Clippy e testes Rust workspace passaram; o workspace `md-assets` (86 lib + 4 CLI + 6 integração), `make test` C/runtime (7 linker + 4 emitter MD09 + 3 emitter SFX), verificador de coerência e JSON também passaram. Isso não substitui execução QA transacional nem homologação visual.
- **Host QA desta sessão:** `cargo run -p sgd-maker -- doctor mcp-qa` retornou `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; conexão dedicada `sgd-maker-r03-qa --qa-automatic` não está montada. Preservar recibos E/F/G/J como históricos, sem inferir disponibilidade atual; não usar human-qa para escrita.
- O runtime de animação continua sem homologação completa: Poison Breath/Animation 24 tem falha SAT reproduzida; composição/orçamento físico e transforms/paridade visual permanecem abertos. Faltam comparação RPG_RT × BlastEm, reprodução integral após correção, `LAB-L` jogável com quatro atores e busca/fixture Battle2. MD09.02 continua `IN_PROGRESS`.
- O ponto de parada, evidências, bugs e sequência segura de retomada estão em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md` (seções de retomada 2026-12-30). MD09.02 segue `IN_PROGRESS`.

### MD09.02 — revalidação QA e correção LAB-A–D (2026-12-30)

- `cargo run -p sgd-maker -- doctor mcp-qa` foi reexecutado após o push `461553e`: `process_count=0`, `HOST_APPROVAL_UNVERIFIED`, catálogo/configuração/transporte `UNVERIFIED`. A configuração declarada não confirma que o host ativo foi conectado ou recarregado.
- Corrigidos os status LAB-A/B/C/D para `NOT_RUN` + `adapter_status=NOT_IMPLEMENTED`; adapters de BattleCharSet, pose, animação de arma e sequência de frames ainda faltam. Não houve mutação QA nesta fatia.
- Não aplicar escrita sem conexão QA dedicada e política efetiva confirmadas, nem ampliar implicitamente o allowlist. H/I continuam `NOT_RUN`; MD09.02 permanece `IN_PROGRESS`.

### MD09.02 — adapter tipado LAB-A BattleCharSet (2026-12-30)

- Implementada a troca CAS de `Actor.character_name` e `character_index`, com validação da referência no snapshot, binding de proposal, preview lossless, readback e recomputação independente do Transaction Store.
- Schemas/MCP permitem staging apenas em raiz descartável. A operação foi deliberadamente excluída do allowlist de auto-approval; sem execução de apply/readback/undo e sem homologação do RPG Maker/runtime, LAB-A segue `NOT_RUN` (`adapter_status=IMPLEMENTED`). LAB-B/C/D seguem sem adapter.
- Testes focados de Project Core (2), Transaction Store (1) e MCP (1) passaram. Também passaram fmt, Clippy/test workspace raiz, `md-assets` (86 lib + 4 CLI + 6 integração), 68 testes Python, parse JSON, verificador de matriz e `git diff --check`. MD09.02 segue `IN_PROGRESS`.

- **Handoff LAB-B (2026-12-30):** adapter `database.battler_animation.pose.graphic.replace` está implementado e coberto por testes Project Core/Transaction Store/MCP; um mismatch entre enum Rust e schemas foi corrigido e ganhou regressão. LAB-B segue `NOT_RUN` porque não houve apply/readback/undo e `doctor mcp-qa` confirmou `process_count=0`/`HOST_APPROVAL_UNVERIFIED`; a operação permanece fora do allowlist `QA_AUTOMATIC`. O adapter anterior chamado `database.actor.battler_graphic.replace` toca `Actor.character_name/index` (gráfico de mapa), não BattleCharSet; LAB-A passa a usar `database.actor.battler_animation.replace`, também coberto por testes e ainda sem QA apply/readback/undo.

### MD10 — Motor de eventos, Pictures, câmera e cutscenes (`PLANNED`)

**Propósito:** executar a narrativa autorada no RPG Maker por meio da VM genérica, fechando pilha de `CommonEvent`, `MoveRoute` completo, interpolação de `MovePicture`, pool dinâmico de Pictures e efeitos de câmera/tela.

| Subetapa | O que implementar | Gate e evidência |
| --- | --- | --- |
| MD10.01 | Inventariar todos os comandos do evento e variantes por versão, classificar suporte | Tabela código LCF → IR → bytecode → VM → evidência |
| MD10.02 | Pilha de chamadas e retorno de CommonEvent, eventos automáticos/paralelos e scheduler cooperativo | Traços de VM, chamadas aninhadas, condição, retorno, limites |
| MD10.03 | MoveRoute completo: direção, padrão, passos, espera, velocidade, repetição, colisão, pages | NPC e jogador executando a mesma rota com timing e prioridade |
| MD10.04 | Pictures: show/move/erase, coordenadas por variável, anchors, múltiplas imagens, interpolação, duração, camada, zoom/tom/transparência nos limites físicos | Sequência visual comparada e alocação dinâmica; casos negativos de capacidade |
| MD10.05 | Câmera, scroll, fade, tonalidade, flash, shake, controle de input e transições | Vídeos/sequências e invariantes de estado |
| MD10.06 | Diálogo, escolhas, animações de mapa, troca de recursos, mudança de BGM/SFX autorizados | Cena narrativa com eventos encadeados; sincronização |
| MD10.07 | Cutscene completa original: NPC entra/caminha, diálogo, câmera, imagens, escolha, bifurcação, batalha e retorno onde suportado | Capturas temporais nativas e MD, todos os ramos e restauração de controle |
| MD10.08 | Persistência, cancelamento, concorrência de eventos e validação estrita | Sem skip silencioso, deadlocks, execução ilimitada por frame ou inconsistência |

### MD11 — Múltiplos mapas, mundo, streaming, terrenos e veículos (`PLANNED`)

**Propósito:** converter o projeto como um conjunto completo de mapas conectados (removendo o limite de mapa único em `pipeline.rs`), com carregamento sob demanda em ROM, streaming, terrenos e veículos.

| Subetapa | O que implementar | Gate e evidência |
| --- | --- | --- |
| MD11.01 | Catálogo de LMU/LMT, árvore, identidade, metadados e referências | Inventário de todos os mapas e auditoria de referências |
| MD11.02 | Compilação de todos os mapas alcançáveis/selecionáveis, ChipSets, autotiles, paletas e recursos por mapa | Dois mapas diferentes e independentes no mesmo build; manifesto |
| MD11.03 | Map loader, transferência de mapa, direção/posição inicial, camadas, eventos e retorno | Teste de ida, volta e mudança de ChipSet sem ROM distinta |
| MD11.04 | Mapas grandes, câmera, scroll, streaming de tiles/chunks, looping quando previsto | Percurso contínuo em todas as direções, orçamento e prioridade/colisão |
| MD11.05 | Terrenos: passabilidade, propriedades, dano, bush, encontros/áudio e efeitos conforme o LDB | Casos de terreno distintos; tabela de efeitos e comparação |
| MD11.06 | Mapa mundial e encontros por região: tabela, condições, transições, retorno | Vila, interior, cidade, masmorra e mundo conectados em projeto QA original |
| MD11.07 | Barco/navio/aeronave, posição inicial, embarque/desembarque, passabilidade e rotas válidas | Percursos e negativas por veículo; restauração e save |
| MD11.08 | Persistência de switches, variáveis, páginas, eventos apagados, posição, mapa, áudio e cenas | Salvar, sair do processo, retornar e continuar no estado correto |

### MD12 — Sistemas avançados e conclusão dos fluxos de RPG (`PLANNED`)

**Propósito:** consolidar os sistemas de RPG completos interagindo entre si, incluindo `EnterHeroName (10740)` (`MENU.17`), `Teleport/Escape` (`MENU.18`), alterações dinâmicas de grupo, cobertura de condições/atributos e reconciliação de LCF/codificações (inclusive CP932).

| Subetapa | O que implementar | Gate e evidência |
| --- | --- | --- |
| MD12.01 | Consolidar atores, classes, níveis, curvas, EXP, parâmetros, máscaras, condições, transformação de grupo por eventos | Múltiplos atores/níveis/classes, deltas semânticos comparados |
| MD12.02 | Habilidades em campo e batalha, itens, recuperação percentual e fixa, estados, atributos, resistência, custo, escopo, alvos e duração | Casos positivos/negativos por tipo; estado final real |
| MD12.03 | Inventário e equipamentos avançados, economia, compras/vendas, eventos de recompensa e restrições | Fluxos de aquisição, uso, troca, descarte e persistência |
| MD12.04 | EnterHeroName e Teleport/Escape restantes, destinos condicionais, acesso a menu e eventos associados | Menu, efeito no estado e mapa real, bloqueios e retorno |
| MD12.05 | Progressão narrativa, quests por switches/vars/itens, ramificações e consequências de batalha | Sequência com múltiplos ramos e retornos |
| MD12.06 | Save/Load completo do mundo, party, eventos, inventário, progresso, posições, configurações e versão | Cold boot em processo independente, múltiplos slots, recuperação/rejeição segura |
| MD12.07 | Revisar cobertura de LCF, codificações (incluindo CP932), recursos e regras residuais; decomposição residual de `run_compile` | Matriz geral reconciliada, corpus de casos e diagnóstico para recurso incompatível |

### MD13 — Laboratório integrado de compatibilidade (`PLANNED`)

**Propósito:** criar um RPG QA original e descartável integrando todos os subsistemas (`MD09–MD12`) com variantes reproduzíveis e roteiro jogável ponta a ponta.

| Subetapa | O que implementar | Gate e evidência |
| --- | --- | --- |
| MD13.01 | Projeto QA integrado: vila, interiores, cidade, masmorra, mapa mundial, NPCs, comércio, pousada e eventos | Test Play/RPG_RT completo com walkthrough e receitas |
| MD13.02 | Grupo, classes, equipamentos, skills, monstros, animações, encontros, boss QA, vitória e derrota | Todos os estados de batalha e recuperação |
| MD13.03 | Cutscenes, ações/rotas, Pictures, escolhas, progressão, teleport e veículos | Capturas de todos os ramos previstos e navegação |
| MD13.04 | Recompilação com variações de mapa, tema, grupo, itens, eventos e animações | Mesma revisão de conversor/runtime para variantes |
| MD13.05 | Jogabilidade completa do título ao encerramento narrativo QA, inclusive save/cold boot e retorno | Roteiro jogado, traces, snapshots, vídeos e ROMs |
| MD13.06 | Suíte de testes de compatibilidade e limites, builds determinísticas, memória, performance e regressão | Relatório e matriz por recurso, sem skip silencioso |
| MD13.07 | Publicação, documentação de uso, lacunas físicas autorizadas e preparo da P3 | Todo o pacote de evidências verificado no Drive e Git |

### P3 — Validação multiplataforma (`PLANNED`)

Após `MD13`, validar separadamente `RPG_RT.exe` (referência), `EasyRPG` (apoio), `BlastEm`, `RetroArch / Genesis Plus GX`, `MiSTer` e hardware físico real, registrando versão, vídeo/telemetria, input, áudio e persistência sem equiparar emulação a hardware físico.


### MD09.02 — adapter LAB-C e handoff (2026-12-30)

- Adapter tipado `database.item.weapon_animation.replace` implementado para CAS lossless do campo LCF `Item.weapon_animation` em item Weapon, com proposal binding, validação de snapshot, recomputação transacional e schemas/MCP. Testes automatizados focados passaram; `LAB-C` permanece `NOT_RUN`/`adapter_status=IMPLEMENTED`.
- **Bug/gate semântico:** o checklist “animação associada à arma” precisa confirmar que significa `Item.weapon_animation`; `Item.animation_id` e `Item.animation_data` são campos distintos e não foram alterados. Confirmar no RPG Maker/Test Play.
- Nenhum apply/readback/undo foi executado e o adapter não está no allowlist QA_AUTOMATIC. `doctor mcp-qa` reporta `process_count=0`/`HOST_APPROVAL_UNVERIFIED`. LAB-D..L e o restante da checklist 01–17 continuam pendentes; handoff e evidências estão em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md` e `docs/MD09_LAB_RESULTS.json`.

### MD09.02 — correção do orçamento de transform variants (2026-12-30)

- Corrigido descarte silencioso quando o orçamento fixo 12.288 tiles era excedido: agora o compilador falha fechado; o CLI usa o teto representável de índice `0x7FFF`. Fixture QA recompilada em `/tmp`: 390 variantes, 14.622 tiles únicos e 259.020 bytes de referências; o planner soma tiles e referências transformadas ao uso bruto de ROM. Esse número não comprova que a ROM física cabe.
- Regressão Battle2 640×640/stride 5×5, transform neutro/invisível/não neutro e overflow de orçamento coberta. md-assets passou 88 testes de lib + 4 CLI + 6 integração; root workspace gates estão sendo reexecutados neste checkpoint.
- Atualizado inventário/diferencial LCF × IR: SHA `00eeb8fd368aef253dc955ccfe5efbb5b070ae6a1048ff2710812e0f3a5029c6`, 143.857 comparações, zero divergências, 206/206 assets. Falta build ROM limpo e validação BlastEm/Test Play do hash novo; host QA segue `process_count=0`/`HOST_APPROVAL_UNVERIFIED`. MD09.02 continua `IN_PROGRESS`.
### MD09.02 — build limpo e transform bank de índice alto (2026-12-30)

- Pipeline de assets da fixture QA recompilado em worktree isolada: manifest `e85ee2c13b6fe662bf9fe038fc1822b815c52619404eb873135130901682ece5`, 390 variantes e 13.859 tiles únicos. A animação 140 usa o tile 13.858; QA Overlay/BlastEm avançou F0, F4, F9, F15 e F19 com `E0`.
- Build de produção SGDK passou e repetiu byte-idêntico: 3.407.872 B, SHA `408e068cbf5116171f7127ae786403747a0ea151645e9222b5795fea91323d46`; sem marcadores QA. Isso mede esta ROM, sem homologar um limite físico/mapper.
- Poison Breath/Animation 24 foi reproduzido no hash atual: no frame 2, com três alvos, o overlay é `AN24 F2 R0 E4 M2 N3` (`E4=MD09_ERR_SAT_BUDGET`) e o renderer falha fechado. A evidência comprova violação do orçamento SAT, mas ainda não distingue contagem da lista do efeito da composição global com sprites base. Não afirmar qual lista ultrapassa 80 até instrumentar ambas. Ver `docs/MD09_TRANSFORM_BUDGET_EVIDENCE.json` e o handoff atual. A2 segue `IN_PROGRESS` até corrigir sem perda, validar SAT/scanlines globais, Battle2 real e RPG_RT×BlastEm/Test Play. LAB-A..I permanecem sem homologação QA atual.

### MD09.02 — compositor e auditoria de interface (2026-12-30)

- A tentativa de compositor esparso BG_A para Pollen/Animation 26 foi rejeitada: captura BlastEm preta. A ROM reconstruída pelo caminho de sprites voltou a renderizar (`F5 R1 E0`, `VDP B47 E8 T55`). Detalhes e hashes estão em `docs/MD09_02_RECONCILIATION.json` e no handoff Antigravity.
- A2 continua sem correção para Poison Breath (21 sprites/336 px em y=80; limites 20/320). `MENU.09=PARTIAL`.
- Registrar como verificações de paridade: animação de magia sobre a HUD; faixas pretas da HUD e visibilidade do backdrop; acabamento do menu de batalha. Exigem captura equivalente RPG Maker 2003 × BlastEm, sem status de bug confirmado nesta etapa.
- MD09.02 continua `IN_PROGRESS`; LAB-A..K aguardam host QA dedicado efetivamente autorizado.
- Empacotamento de inimigos com uma linha vertical transparente reduziu 18 chunks (277→259) usando mais 64 tiles (1.401→1.465). Pollen mantém `E0`, porém Poison ainda viola y=80: 21 sprites/336 px. A2 não avança para PASS.
- Duas builds de produção sem flags QA foram idênticas (`137450a4805b7a2592c4365004372e5c36b046d1795c3a507ae1048bab38d5db`, 3.407.872 B); `make test` passou. Sem paridade RM2K3 e sem homologação dos LABs.

### MD09.02 — diagnóstico geométrico de Poison (2026-12-30)

- Animation 24 frame 2–3 tem 20 tiles opacos, empacotados como retângulos 1×2, 4×4 e 1×2 por alvo (nove sprites para três alvos). Build QA/BlastEm confirma y=80: base 18 sprites/272 px, efeito 3/64 px. Use o trace de larguras que já existe para mapear chunks e reduzir pelo menos 16 px e uma entry na composição global, preservando a imagem. Evidência em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`.
- O diagrama 144→9 sprites por célula é um limite teórico de tesselação cheia; este frame Poison usa três blocos por célula e nove entries para três alvos. Não tomar 27 como medida real nem como prova de correção.
- Estado continua `IN_PROGRESS`; HUD e menu aguardam comparação pareada RPG Maker 2003 × BlastEm, e LABs aguardam host QA e readback reais.
- A verificação read-only atual do host (`doctor mcp-qa`) encontrou `process_count=0` e aprovação efetiva não verificada; homologação transacional segue bloqueada até o MCP QA dedicado voltar e ser confirmado pelo host.

### MD09.02 — compositor de banda PAL2 em prova (2026-12-30)

- O emitter tem uma primitiva/teste que prova composição de pixels em ordem e preserva transparência em banda de 8 px. No grupo QA `Grassland 2`, y=80..87, a união dos inimigos é 160 px frente a 224 px de largura somada; estimativa com ator e Poison passa de 336 para 272 px.
- O relatório estático `docs/MD09_COMPOSITION_BUDGET_REPORT.json` mede 13 bandas ocupadas, 48 chunks, 163 ocorrências, 136 padrões únicos e 79 padrões novos contra o bank ativo da tropa. Oito bandas passam o gate inimigo-only de substituição integral; cinco ampliam a largura mínima. Isso não prova orçamento global, upload ou ROM; o helper não está integrado no runtime. A1/A2 seguem `IN_PROGRESS`.
- Próxima ação: emitir/usar bandas por troop, provar troca em situações de lunge e morte, calcular e validar working set/VRAM e SAT global, depois replay integral Pollen/Poison. LABs continuam sem homologação devido à ausência da sessão QA aprovada.

### MD09.02 — packer reduz entries SAT, pixel budget ainda excede (2026-12-30)

- A heurística de retângulos do emitter reduz os chunks inimigos 259→196 (+81 tiles: 1.465→1.546). No quadro Poison em y=80, base passa de 18/272 px para 12/272; mais 3 efeitos/64 px resulta em 15 sprites/336 px. SAT cabe no limite 20, scanline ainda excede 320 px em 16. Status A1/A2 continua `IN_PROGRESS`.
- Próxima tarefa do compositor: medir a composição PAL2 dos spans inimigos sobrepostos por pixels e em ordem de desenho, provar preservação de alpha/paleta/flip/bordas e calcular custo de tiles/VRAM e todos os orçamentos. Manter o packer apenas como candidato parcial até replay Pollen/Poison e validação global.
- LAB-A/B/C/D/H/I seguem sem homologação transacional; `doctor mcp-qa` encontrou processo ausente e política efetiva não verificada. HUD (animação sobre a interface e barras pretas/backdrop) continua pedido de comparação RPG Maker 2003 × BlastEm; menu segue `MENU.09=PARTIAL`. Nenhum desses pontos está confirmado como bug.

### MD09.02 — compositor 2D integrado, Poison ainda excede pixel budget (2026-12-30)

- A1 avançou de estimate estático para runtime: composição PAL2 da tropa selecionada, 32 chunks/161 tiles, captura Pollen visível sem erro naquele quadro (`E0`). VRAM medida/modelada cabe (`57.856 B`, `FIT1`).
- Poison falha em y=104 com 19 sprites/336 px (`B10/176 + E9/160`, `E5`): precisa reduzir 16 px preservando pixels e limite de 20 sprites. A1/A2 continuam `IN_PROGRESS`.
- LAB-A..K aguardam host QA efetivo (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`); não houve novo apply/readback/undo. Auditoria HUD × RPG Maker 2003 e menu `MENU.09=PARTIAL` seguem abertas. MD09.02 continua `IN_PROGRESS`.

### MD09.02 — próxima fatia: união PAL2 de inimigos e magia (2026-12-31)

- Poison Breath/Animation 24 falha no runtime em `y=104`: `B10/176 + E9/160 = S19/336`; o teto é 320 px e o renderer rejeita a composição (`E5`).
- O compositor integrado cobre a camada dos inimigos; a animação ainda é inserida por sprites independentes. A otimização seguinte precisa compor pixels PAL2 das duas camadas em ordem e emitir bandas com igualdade exata, incluindo opacidade/transparência, flips, priority e transform variants. Atores PAL1, cursor e HUD permanecem separados. Não avançar A1/A2 sem orçamento global e replay integral de Poison/Pollen, incluindo lunge e morte.
- `doctor mcp-qa` em 2026-12-31 retornou `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; LAB-A/B/C/D/H/I continuam sem apply/readback/undo. Auditoria HUD × RPG Maker 2003 (animação sobre a HUD, barras pretas e backdrop) e acabamento de `MENU.09` permanecem abertos, sem bugs visuais confirmados.

### MD09.02 — anotação de geometria Poison e auditoria HUD/menu (2026-12-31)

- Trace QA isolado em `y=104` mediu placements base `(8,2),(104,4),(24,3),(56,1),(48,1),(96,1),(80,2),(136,2),(232,4),(264,2)` e efeito `(156,1),(164,4),(196,1),(68,1),(76,4),(108,1),(84,2),(100,4),(132,2)` (x em pixels, largura em tiles). União geométrica PAL2 estimada: 188 px/192 px tile-rounded; com ator PAL1 separado, hipótese 240 px totais. Requer comprovação de pixels/paleta/ordem/custos; não é implementação nem PASS. Detalhes e hash da captura temporária em `docs/DEVLOG.md`.
- Criar/retomar como auditoria própria: comparar magia sobre HUD e barras pretas/backdrop no RPG Maker 2003 versus BlastEm em estado equivalente; terminar o menu de batalha (`MENU.09=PARTIAL`). Sem referência pareada, nenhum dos dois é bug confirmado. LABs aguardam host QA efetivo; MD09.02 segue `IN_PROGRESS`.

### MD09.02 — divergência trace/modelo Poison (2026-12-31)

- A reconstrução dos anchors do troop 2 prevê 7 placements/144 px de efeito em `y=104`; o trace BlastEm isolado anterior observou 9/160 px. O modelo de união PAL2 prevê 176 px, mas ainda não corresponde a placements reais. Não otimizar nem promover A1/A2 até correlacionar cada placement a target, frame/cell, tile e paleta efetiva.
- Captura diagnóstica adicional não foi válida; causa pendente. A referência continua falhando fechado em 336 px (`E5`). Próxima prova: telemetria de uma instância BlastEm, identidade por placement, comparação de pixels, depois orçamento SAT/VRAM/DMA e replay completo. Detalhes em `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`.
- Adapters/LABs seguem sem gate transacional efetivo (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`). HUD/magia/backdrop e `MENU.09=PARTIAL` seguem auditorias abertas aguardando captura pareada RPG Maker 2003/Test Play. MD09.02 continua `IN_PROGRESS`.
- Releitura do frame da Animation 24: cell 2 tem PAL2 nas tiles fonte opacas das linhas 4–7 e PAL1 nas linhas 8–9; o y/altura dos placements na linha crítica não foi medido. Não tratar a compatibilidade PAL2 da faixa y=104 como provada até cruzar os y superiores reais com o mapa de refs. Gates locais de Rust, `md-assets` e runtime C/Python passaram; `doctor mcp-qa` continua em `process_count=0`/`HOST_APPROVAL_UNVERIFIED`.

### MD09.02 — anchors do Poison reconciliados e PAL2 medida (2026-12-31)

- O modelo anterior de sete placements esqueceu o clamp do `md08_layout_enemies`: o membro do troop 2 em y=120, sprite de 72 px, campo de 144 px, vira anchor runtime y=108. Anchors medidos `(132,108),(44,108),(68,80)` fazem a reconstrução dos nove placements em y=104 coincidir com o trace BlastEm. Os nove placements de efeito e oito de inimigo na faixa são PAL2; dois placements do ator são PAL1. Capturas/hashes e as tuples estão em DEVLOG, handoff e `MD09_02_RECONCILIATION.json`.
- A união PAL2 geométrica segue 188 px (192 tile-rounded), 240 px incluindo o ator, com candidato de 9 entries na linha. Não é compositor nem `PASS`: implementar pixel-a-pixel, verificar opacidade/ordem/flip, SAT/VRAM/DMA e replay Poison/Pollen/lunge/morte.
- Adicionado teste de layout para os anchors `[108,108,80]`. Runtime C/Python passou; rebuild QA sem sonda voltou ao ROM conhecido. Host QA continua sem processo (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`), sem transação LCF; LAB-A/B/C/D/H/I permanecem sem homologação. HUD/backdrop e `MENU.09=PARTIAL` aguardam referência pareada. MD09.02 segue `IN_PROGRESS`.

### MD09.02 — núcleo pixel PAL2 atrás de flag QA (2026-12-31)

- Implementado núcleo `Md09CompositePlane` com clipping, transparência, flips, prioridade da primeira entrada SAT, rejeição de paleta mista e limite explícito de saída; testes host passaram. Integração BG_A e scratch do atlas só entram com `QA_PIXEL_PLANE=1`.
- As builds padrão/QA e experimental compilaram (`25d1596f722307e0db87cd0bb925d93356949479990600f5a9a85849203fb118`, `eb115172650aa9ba35d77cf5f7bdda652c4fde296bcf86d7845be45a09d6d7bb`). A captura do runner isolado não é utilizável: também deixou preta uma ROM de controle conhecida; portanto nenhum hash representa prova de pixels, ganho de SAT ou orçamento. Causa do runner pendente.
- A1/A2 seguem `IN_PROGRESS`; Poison continua fail-closed. Bloqueiam homologação: runner/captura válida, igualdade pixel a pixel, ordem e paleta com fontes efetivas, SAT/scanline/VRAM/DMA e replay Poison/Pollen/lunge/morte. LABs e adapters sem nova homologação/transação LCF. HUD e `MENU.09=PARTIAL` seguem auditorias próprias.
- Consulta ao manual RM2k3: há animação de batalha com alvo único/grupo e opção `Screen`; layout A mantém as janelas opacas. O texto consultado não esclarece a ordem da animação de skill interna contra a HUD. A comparação no editor/Test Play permanece gate; ver registro e referência no DEVLOG.
- Auditoria de prioridade: a flag `QA_PIXEL_PLANE` pode retirar as células de animação da SAT, deixando na linha Poison só os sprites base; não é necessário misturar os pixels da base para aliviar o teto SAT. O código atual usa priority=1 para animação e BG_A e priority=0 para inimigos/atores; o manual VDP dá precedência a BG_A high sobre sprites low. Isso torna a hipótese plausível, mas não prova equivalência, interação com high-priority sprites/HUD, conflitos de paleta nem VRAM/DMA. Não avançar A1/A2 sem captura válida e replay.
- Gate relido: fixture `r10-human-qa` está íntegra, mas sua ferramenta de preview não anuncia as operações MD09; `doctor mcp-qa` reporta `process_count=0` e `HOST_APPROVAL_UNVERIFIED`. Nenhum adapter/LAB foi promovido nesta rodada.

### MD09.02 — captura de runner e diagnóstico PAL (2026-12-31)

- Correção de status: o runner isolado foi recuperado. Controle conhecida e candidata geram quadros visíveis; não usar a nota anterior de captura preta como estado atual. Controle SHA `442ff0245ee2fda64cff5ab38f510b41e935ef01dc2b213c1408f889dc5c114f`; captura `/tmp/md09-vdp-control.png` SHA `d4ada4a2485cbad246b3a2ccb56030c701ec8cd5f687eeaa8d5b22713d1314fd`.
- Candidata QA build SHA `bb986848b19321a393f2d933e3a71194ff0a6514022dde2ab977731c16054f92`, captura `/tmp/md09-vdp-candidate3.png` SHA `1aac7f06f7e4834837f808e6c3166bdfe33a6b095a352b5e7c6875cf22cff20f`. O compositor falhou fechado por conflito de paleta no tile 0, PAL0→PAL1 (`X2C0>1`), e o renderer de sprites antigo continuou; sem PASS de otimização.
- Registrar a auditoria HUD/menu como escopo separado: comparar animação de skill sobre HUD, barras pretas/backdrop e conclusão do menu de batalha com o mesmo estado no RPG Maker 2003/Test Play. `MENU.09=PARTIAL`; sem comparação pareada, a imagem não confirma bug.
- Continuação técnica: resolver representação mista de paletas com ordem e transparência exatas ou manter fallback; pixels contra controle, SAT/scanline, VRAM/DMA/VBlank, custo no 68000, replay completo. Gate de adapters/QA e estados LABs não muda.

### MD09.02 — composição de duas paletas em runtime QA (2026-12-31)

- O WIP agora preserva ownership de pixels de duas paletas por tile/célula, grava a paleta mais frequente em BG_A e desenha pixels disjuntos da segunda paleta como sprites; terceira paleta na mesma célula falha fechado. Tile patterns iguais são deduplicados antes do orçamento DMA/VRAM.
- Testes C e Python 7+4+3 passaram (`/tmp/md09-multipalette-compositor-tests-final`). Build experimental SHA `504cdc36d06892d084828e189b5b1ddba15fc5d4e21e3194e7d802b3e10ce738`; baseline QA sem plano SHA `e51db392037057623e68ed40c9c12f5e9379b7db8966e54a356338d4c3608584`.
- Evidência overlay: no F4, baseline tinha `B36 E27 T36 P0`, falha na linha y=104 (`B10/176 E9/160`) e rejeitou efeitos; candidato teve `B36 E17 T53 P82` sem erro. Em F17 candidato `B36 E1 T37 P12` e tela voltou à paleta normal. Capturas/hashes em DEVLOG e handoff.
- F4 candidata mostra o flash/animação em cores muito claras/verde. Sem RPG_RT/Test Play pareado não declarar parity; o baseline estava fail-closed, portanto não é referência visual do efeito. Medir frames e ciclo 68000/VBlank com replay real.
- Stack do linker nesta build: 10.702 bytes do fim BSS ao topo; baseline: 15.212 bytes. Monitorar o delta em target.
- Workspace: fmt check, Clippy com warnings fatais e cargo tests passaram (436 passed, 7 ignored, 0 failed); `make test` C/runtime e Python 7+4+3 passou. Sem gate de editor, não homologar.
- `make build` sem flags QA passou, SHA `91bfb61464f3a7800295bcb18cb45eff1eea46a53458d46b3c6731077d7625da`; a saída local ao fim da rodada foi restaurada para a ROM QA experimental do candidato.
- Sem alteração de status LAB: adapters A/B/C/D/H/I sem apply/readback/undo; `doctor mcp-qa` segue sem processo e sem host policy/config/catalog/transport verificados. Não registrar PASS. HUD/backdrop e menu de batalha permanecem tarefa de comparação pareada.

### MD09.02 — cobertura raster host do compositor (2026-12-31)

- Teste de referência pixel a pixel ligado à suíte runtime: clipping, paletas, transparência, flip H/V, overlap e reconstrução dos refs compactados. `make test TEST_OUT_DIR=/tmp/md09-multipalette-reference-tests` passou, incluindo C e Python 7+4+3.
- Gate permanece `IN_PROGRESS`: teste host não prova saída visual em RPG_RT/BlastEm nem orçamento temporal/VRAM/DMA. Adapters e LABs sem homologação transacional; comparação HUD/backdrop e conclusão do menu continuam abertas.

### MD09.02 — controle temporal e estado do host QA (2026-12-31)

- Par de capturas BlastEm a 8 s confirma baseline fail-closed (`B36 E27 T36 P0`, `S19/336`, `AN:NONE`) e execução da candidata (`AN24 F6`, `E0`, flash claro/esverdeado). Como não são o mesmo frame, não certifica paridade; falta referência RPG_RT/Test Play e medição integrada de CPU/VDP.
- `doctor mcp-qa` read-only atual: `process_count=0` / `NO_MATCHING_PROCESS`, `HOST_APPROVAL_UNVERIFIED`, catálogo/configuração/transporte `UNVERIFIED`. Nenhuma transação LCF; LAB-A/B/C/D/H/I sem homologação. MD09.02 continua `IN_PROGRESS`.

### MD09.02 — Poison flash sequence e fixture Battle2 (2026-12-31)

- Animation 24 contém flash global branco no frame 1 seguido por flash verde/azulado de alvo no frame 5. A imagem candidata F6 pode refletir a troca de mask durante a janela anterior de 11 frames; sem referência RPG_RT, isso continua hipótese de prioridade/duração de flash. A paridade de composição permanece aberta.
- As pastas Battle2 da fixture e do RTP estão vazias. O teste sintético valida a geometria/stride 640×640, mas nenhum Battle2 real passou por runtime. Manter `ANIM.07=PARTIAL` e MD09.02 `IN_PROGRESS`.
### MD09.02 — correção candidata de flash screen→target (2026-12-31)

- Runtime C recompõe as quatro paletas da base em cada tick e aplica somente o palette mask ativo. Evita paletas fora do escopo alvo manterem o flash global anterior. `make test` e build QA passaram. BlastEm, ROM `ec84ca5ca810c0586fe420ded6211c11eae80993f2108929eb7cb8914f7d1bb0`, captura `md09-flash-fixed-t8.png` SHA-256 `fe0332961399e9de0cb0e8245bd8407209a1e00696a9451b901019e711f16903`: no frame `AN24 F6`, fundo normal, flash de alvo verde nos inimigos. A candidata anterior no mesmo frame tinha fundo lavado.
- Evidência restringe a correção ao vazamento de paleta no BlastEm; falta comparar temporização/concorrência com RPG Maker 2003 Test Play e aferir VBlank/DMA. Doctor QA continua sem processo/aprovação; não houve transação LCF. Manter A1/A2 e MD09.02 `IN_PROGRESS`; HUD/backdrop e `MENU.09=PARTIAL` seguem em aberto. `cargo fmt --all -- --check`, Clippy e testes do workspace passaram, com dois testes opcionais que requerem LDB externa ignorados.

### MD09.02 — replay Poison candidato observado até AN:NONE (2026-12-31)

- No QA BlastEm da ROM `ec84ca5ca810c0586fe420ded6211c11eae80993f2108929eb7cb8914f7d1bb0`, amostras chegam a `AN24 F27`; captura t=26 s encerra em `AN:NONE R0 E0 M29 N30 P2`, sem erro de orçamento, com battlefield/battlers visíveis. A HUD ficou sem pixels de animação nas amostras inspecionadas.
- Isso fecha apenas o replay candidato registrado para Poison; `N30/M29` e amostras não comprovam igualdade de pixels, ciclo VDP/68000 ou comportamento idêntico ao RPG Maker 2003. A captura transitória escura se recuperou e continua sem causa comprovada. A1/A2 e MD09.02 ficam `IN_PROGRESS`; comparação RPG_RT, Pollen, Battle2 real, lunge/morte, LABs e `MENU.09=PARTIAL` permanecem abertos.

### MD09.02 — Pollen replay candidato completo (2026-12-31)

- Slot QA 10 (Animation 26): ROM `e66eb6935c4f8b5341eefc62b5b27f3514c354bc069380e2940f1edd8d1b576f`; t=8 s `AN26 F6 R1 E0 M6 N7 P0` durante flash global; t=26 s `AN:NONE R0 E0 M22 N23 P0`, fundo/battlers visíveis, sem falha de orçamento. Capturas: `md09-pollen-full-t8.png` (`ec90fe73a6f7b14d594fc1f0ebc4faec94ce801428d01184ff25c1afa2f301b7`) e `md09-pollen-full-t26.png` (`01bdbfdd6da9041d5d728eff37a40ff2ff265cce665b0bb6607e5fdfc4cc61fa`).
- Com Poison, o replay BlastEm candidato dos dois casos principais do compositor chegou a `AN:NONE` sem erro de orçamento nos overlays observados. A homologação final segue bloqueada por RPG_RT/Test Play pareado, custos físicos/VDP, casos de lunge/morte/Battle2 e transações LAB-A/B/C/D/H/I no host QA.


### Auditoria de HUD e menu de batalha (nova evidência, 2026-12-31)

- A captura do usuário sugere possível sobreposição da animação na HUD e áreas pretas onde se espera ver backdrop; essas observações ainda precisam de referência pareada no RPG Maker 2003. O menu de batalha também permanece `MENU.09=PARTIAL`.
- No perfil Poison baseline/candidata, as duas builds tinham 19 frames compostos e maior offset `0x12` no ponto de captura, mas diferiram em 84 pixels localizados nas partículas. Os contadores não identificam a fase temporal dessas partículas; isso não confirma regressão nem paridade visual.
- A tentativa com o editor oficial abriu sem projeto. O fixture QA disponível é um tutorial por imagens e não ofereceu rota de batalha identificada; não foi executado Test Play de batalha nem escrita LCF.
- Gate de saída: repetir mesmo estado/skill/alvo em RPG_RT/Test Play e BlastEm; comparar pixels/ordem da HUD, backdrop/viewport e menu. Só então classificar/corrigir bugs e atualizar o status do menu.


### MD09.02 — plano PAL2 com deduplicação hash e células ativas (2026-12-31)

- Busca quadrática de padrões únicos substituída por tabela hash aberta com validação integral para colisões. A compactação host cobre 65 tiles de entrada, 64 padrões únicos e referências da mesma tile em paletas distintas.
- Lista esparsa de células ativas evita percorrer o plano 40×18 inteiro durante compactação, limpeza e emissão; adiciona 1.440 bytes ao objeto experimental. `make test` passou; build SGDK QA e build produção passaram sem warnings. Capture BlastEm QA em `AN24 F6` mantém exatamente o hash visual anterior, indicando que esta mudança não alterou os pixels observados.
- Falta perfil real de CPU/VBlank/DMA, comparação pareada RPG_RT e replay integral de lunge/morte. Não retirar a flag `QA_PIXEL_PLANE`, nem promover A1/A2 ou MD09.02; adaptadores e homologação LAB continuam gates separados.

### MD09.02 — reset esparso de referências PAL2 (2026-12-31)

- O runtime passou a zerar apenas as células anteriormente ativas ao reutilizar o plano PAL2; `begin()` mantém a inicialização segura para structs não inicializadas e `begin_sparse()` é usado pela instância estática do runtime. Para 2 células ativas, o reset cobre 8 bytes frente a 2.880 bytes da matriz completa. Build QA e testes host passaram.
- A redução depende da ocupação de cada frame e não mede CPU, VBlank ou DMA. Requer replay em BlastEm e medição física antes de alegar ganho temporal. Manter `QA_PIXEL_PLANE` opt-in e MD09.02 `IN_PROGRESS`.

### MD09.02 — replay Poison no-overlay após reset esparso (2026-12-31)

- ROM QA no-overlay, Poison slot 8, `QA_PIXEL_PLANE=1`, SHA-256 `ddae666dae39d649f5d10c9c68799cee415b18be8544235e82df184fc9e9bf53`. Capturas BlastEm em t≈8s e t≈26s mostram a animação na arena e retorno ao menu de comandos, respectivamente; hashes estão no relatório de gates.
- O enquadramento mostra uma região preta grande à esquerda do painel de status; a animação não cobre visivelmente a janela inferior nos dois quadros. Sem RPG_RT pareado isso não fecha a auditoria HUD/backdrop nem confirma bug. `MENU.09` permanece `PARTIAL`; requerem-se Pollen, lunge/morte, todos os ticks e orçamento VDP físico.
- Pollen slot 10 também foi amostrada sem overlay em t≈8s: flash/orbes aparecem na arena e o status inferior não mostra pixels do efeito. A área preta à esquerda permanece, enquanto a imagem do usuário contém um retrato. A discrepância é registrada para o pareamento RPG_RT, sem inferir bug. O verificador local confirmou 64 artefatos.
- Revalidação dos adapters: `cargo fmt`, Clippy sem warnings e `cargo test --workspace` passaram; o doctor ainda retorna `process_count=0` / `HOST_APPROVAL_UNVERIFIED` e catálogo/configuração/transporte do host `UNVERIFIED`. A/B/C/H/I permanecem `NOT_RUN`; D é `NOT_RUN` e explicitamente fora do allowlist `QA_AUTOMATIC`. Não houve transação LCF; seguir apenas após prova efetiva do App Server e sem ampliar o allowlist.

### MD09.02 — geração esparsa na tabela hash PAL2 (2026-12-31)

- Os 1.024 slots da deduplicação agora usam geração de 6 bits embutida no `u16`; a limpeza completa de 2.048 bytes ocorre apenas a cada 63 compactações válidas, sem novo uso de BSS. Teste host percorreu 130 reutilizações e dois wraps. Builds Poison/Pollen QA passaram e três captures BlastEm mantiveram exatamente os hashes visuais anteriores.
- Isso comprova comportamento idêntico nos pontos capturados e menos bytes zerados em chamadas comuns. O teste não prova melhora líquida de ciclos porque cada probe ganhou checagem de geração. Aferir 68000/VBlank e repetir os estados completos antes de promover; `QA_PIXEL_PLANE` mantém-se opt-in.
- A/B estático vs `6182ee7`: text +768 bytes, BSS sem alteração e função render/compositor +`0x6c` bytes. O ganho líquido de ciclos é desconhecido; exige perfil 68000 reproduzível e medição VBlank/DMA.

### MD09.02 — correção de allowlist QA_AUTOMATIC (2026-12-31)

- Retirados do allowlist automático quatro tipos LDB de animação/battler que não constam na autorização permanente atual; o caminho de apply também revalida o tipo para rejeitar recibos antigos fora da política. O teste MCP verifica as recusas.
- Inventário read-only apontou `tx-010e0ae9f6e42faf25118f20` em `approved`, operação de célula de animação, sem revisão aplicada. Preservado sem alteração. Host permanece `HOST_APPROVAL_UNVERIFIED`; não aplicar, undo/recover ou limpar sem processo QA dedicado efetivamente carregado. LABs e MD09.02 seguem sem promoção.

### MD09.02 — prioridade cross-paleta e otimização segmentada rejeitada (2026-12-31)

- Acrescentei regressão em `runtime_modules_test.c`: depois de PAL2 e PAL3 ocuparem os dois slots de uma célula, um tile posterior de PAL2 não pode sobrescrever o pixel opaco que PAL3 já possui. `make -C experiments/md08-real-rtp-graphics test TEST_OUT_DIR=/tmp/md09-priority-final-tests` passou (C runtime/layout/FSM/event VM e Python 7+4+3).
- A implementação experimental segmentava cada linha por célula de 8 px. A primeira versão falhava nessa prioridade; após proteger o owner do slot oposto, seis pares de render no BlastEm ficaram sem ganho consistente: três chamadas reduziram 17.367/21.161/20.965 ciclos e três aumentaram 13.818/13.699/13.944. Os ROMs QA no-overlay foram baseline `f80ce5d8713e068442976c197ba4b49bdb1682422eda8009e6a53248e812f9d4` e candidata `cf3addffd640c7ef7e720a2077571be0acef7e15359277d6f4b648b7687c52f0`, com Pollen slot 10 e mesmas flags. A primeira chamada da candidata não teve breakpoint de entrada; não foi incluída no cálculo. A candidata foi descartada e o código de produção permaneceu no baseline.
- Tentativas anteriores de cache de owner, sentinel de slot e incremento de célula também pioraram o mesmo workload; não foram mantidas. Isso limita a conclusão a este perfil emulado, sem prova de hardware, VBlank ou DMA.
- O teste foi commitado em `594256e`. A auditoria de magia sobre HUD, barras pretas/backdrop e acabamento de `MENU.09=PARTIAL` já está registrada acima e continua exigindo comparação pareada com RPG Maker 2003/Test Play. Não houve escrita LCF nem promoção de LAB; MD09.02 segue `IN_PROGRESS`.

### MD09.02 — RPG_RT Battle Test direto e limite da referência Pollen (2026-12-31)

- Iniciei `RPG_RT.exe BattleTest HideTitle Window 2 0 1 1` diretamente com CWD na cópia QA marcada `experiments/md09-02-labs/SGD Maker QA Fixture`, usando prefixo Wine separado e RTP configurado nesse prefixo. A captura inicial mostra Fight/Auto/Escape e o HUD padrão; após selecionar Auto, a arena continua desenhada por trás da área inferior de status. As capturas são `/tmp/md09-rpg-rt-battle-initial.png` (`fa150f4a868a7449682f29cacbb468c7ee429d8685d2138cbcee57e0cd227741`) e `/tmp/md09-rpg-rt-battle-auto.png` (`ab1cda3351897a7e523349be220e7176f39c70e1bb6d159d78baef1e905e9383`). O preto de letterbox fora do canvas está separado do backdrop do campo.
- A referência não reproduz a magia do screenshot: no LDB da fixture, skill 13 `Pollen (Poison)` usa Animation 26, `occasion_battle=false`, `occasion_field=true`; o ator 1 não tem skills aprendidas. Não alterei a LDB para forçar a comparação. Hashes antes/depois ficaram iguais: INI `c493f77538df5d3e8b6a1153c52b2bd674425bc1fd217d62ab6b8013558c1b7d`, LMT `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`, LDB `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, marcador `bea0969a98893785f32ac15e1a3f4bffb95315c3132de485fbdf689618838eb4`.
- Conclusão limitada: a cena padrão RM2k3 mostra backdrop contínuo atrás do HUD nessa amostra; isto não prova paridade do layout custom nem se a animação Pollen atravessa a HUD. Próximo gate visual é uma fixture descartável autorizada que permita acionar em batalha uma habilidade ligada à Animation 26, além de comparar o mesmo alvo/frame em BlastEm. `MENU.09=PARTIAL`; LAB-A/B/C/D/H/I e MD09.02 continuam sem homologação definitiva.

### MD09.02 — medição inicial A/B de ciclos do compositor (2026-12-31)

- BlastEm debugger `di cycle`, Pollen QA slot 10, baseline ROM `2e95b4d5977fe609993793c436ac042205e0b02784ff39ad1a4d2ee4aa0c56c3` e candidata `dd6519866b5468afcb77354b4c7cfd4c7ebeeb5ae218c2d3b86dec5bf8ddaa0a`. Três chamadas alinhadas de `battle_scene_render_md09_frame`: reduções de 51.331, 49.539 e 57.519 contagens de ciclo (0,2967%, 0,2902%, 0,3230%).
- Medição cobre render frame inteira no emulador, não hardware, VBlank ou DMA. Redução média 0,304% nesse workload; ampliar cenários e manter flag opt-in até os gates físicos.
- A4 segue aberto: conferir magia sobre HUD, barras pretas/backdrop e terminar menu em comparação RPG_RT pareada. `MENU.09=PARTIAL`; LABs/MD09.02 não promovidos.

### MD09.02 — medição A/B adicional Poison (2026-12-31)

- Baseline `6182ee7` e candidato `cb867a5` usam manifesto byte-idêntico e mesma configuração QA Poison slot 8. Cinco chamadas BlastEm reduzem entre 0,02577% e 0,46208%; redução ponderada `0,19622%` do render frame. Ganho observado é pequeno e variável; ainda faltam workloads/extremos e medição física de VDP/VBlank/DMA.
- O projeto MCP read-only conectado lista só o tutorial de imagens e três mapas sem batalha. Ele não habilita o Test Play pareado da HUD. Não classificar a barra preta como bug confirmado nem liberar o compositor para padrão de produção; manter gate aberto.

### MD09.02 — adapters LAB-A/B/C/D/H/I fora do allowlist QA automático (2026-12-31)

- A função atual de allowlist e testes MCP recusam todos os seis adapters de battler/animação. A autorização QA permanente não os inclui; eles podem continuar implementados e testados estaticamente, mas não recebem `qa_automatic` receipt nem apply automático. LAB-A/B/C/D/H/I permanecem sem homologação live.
- Manter a fronteira do allowlist; fechamento exige fluxo host com aprovação apropriada por operação e apply/readback/undo. A indisponibilidade da conexão dedicada permanece um bloqueio adicional, distinto da autorização por tipo.
- Revalidação em `54be85c`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passaram. A suite MD runtime também passou após gerar os assets da fixture MD09; isso valida contratos estáticos, não substitui o gate host/editor.


### MD09.02 — fixture QA dedicada e preflight MCP stdio (2026-12-31)

- `sgd-maker-r03-qa` foi repontado para a cópia descartável `md09-02-labs` com staging próprio. A configuração anterior usava a cópia R03/R10 compartilhada, com `encoding_lineage_gap`; o argumento de evidência de encoding R07 da fixture anterior foi removido.
- Preflight local sem mutação confirmou `initialize`, 25 tools (incluindo as sete ferramentas transacionais) e `project_inspect` da fixture correta com snapshot consistente. O Codex App Server ainda não carregou/exibiu a conexão; processo ativo, catálogo, transporte e aprovação efetiva seguem sem prova. Nenhum LAB muda de status; não executar write até o host validar.

### MD09.02 — checkpoint local integrado; push remoto pendente (2026-12-31)

- `5c9c12ffbd43fd9ad85a21a1688ab111303aafd1` está commitado na branch e integrado por fast-forward à `main` local. O push HTTPS falhou sem credenciais; o conector GitHub negou gravação de blobs com 403 `Resource not accessible by integration`.
- Manter a homologação como `IN_PROGRESS`. A otimização esparsa e os testes locais passaram, mas QA host, LABs pendentes, RPG_RT/Test Play pareado, VDP físico e menu/HUD ainda não fecharam seus gates. Preservar `md08-Map0002.emu` não rastreado na worktree principal.

### MD09.02 — revalidação dos anexos e reconciliação A1 (2026-12-31)

- A arte de empacotamento 144→9 por alvo (432→27 em três alvos; 93,75%) é um cálculo teórico. Não é medição de runtime; a tabela existente registra 32 chunks/161 tiles. Medir SAT/VRAM e verificar pixels antes de reivindicar essa redução.
- A antiga falha Poison y=104/16 px é evidência de um candidato anterior. O último replay QA (`QA_PIXEL_PLANE=1`) chegou a `AN:NONE` para Poison/Pollen nos quadros finais amostrados; não há prova de todos os frames, casos lunge/morte, comparação RPG_RT ou custo físico. A1/A2 continuam `IN_PROGRESS`.
- `cargo fmt`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` e suíte `make test` passaram na worktree atual. Novo `doctor mcp-qa` continua com `process_count=0`, `HOST_APPROVAL_UNVERIFIED`, catálogo/transporte/configuração ativos `UNVERIFIED`; sem transações LCF. Battle2 real segue sem asset, HUD/menu aguardam Test Play pareado.

### MD09.02 — gate do fallback do packer estático (2026-12-31)

- A seleção da tabela estática foi extraída para um helper puro, agora usado pelo renderer. Testes cobrem identidade e contagem exatas, compositor ausente, inimigos mortos/inativos e a fronteira de investida de inimigo em 30/31 ticks; ataque do jogador e skill continuam na rota estática porque não movem inimigos.
- Suíte C/Python passou. SGDK QA com Poison/QA_PIXEL_PLANE compilou sem warnings (`e97aef75…`); build produção sem flags QA também compilou (`5a479927…`). O ROM ignorado da worktree foi restaurado ao hash conhecido. Nenhum BlastEm replay pós-alteração foi realizado, portanto A1/A2 continuam `IN_PROGRESS`.

### MD09.02 — recorte de pixels antes da composição (2026-12-31)

- Tile inteiro fora do viewport retorna sem rasterização; tiles parcialmente visíveis iteram apenas a área recortada. Teste C verifica `(319,143)` e as bordas fora de tela. `make ... test` e Build SGDK QA Pollen passaram.
- Baseline ROM `dd651986…ddaa0a`; candidata `f80ce5d8…e812f9d4`; manifestação/entrada comum SHA `c25f42dd…29923a`. Captura BlastEm ativa baseline/candidata idêntica, PNG SHA `c7eacb64…a25e765`; captura de fim também igual, `fb2d9197…ce036`. Sem ciclos, VBlank ou DMA medidos; manter opt-in até perfil mais forte.
- A cópia RPG_RT marcada foi aberta pelo caminho T: certo. No LDB, Pollen id 13/Animation 26 está com `occasion_battle=F` e não é aprendida por ator/classe; leitura de 24 bancos QA confirmou ausência de variante habilitada. Não dá para homologar essa mesma magia no Battle Test com a fixture atual. Detalhes no handoff MD09.02.
- Perfil BlastEm 0.6.3.4 baseline/candidata, sete render frames de Pollen slot 10, flags e manifesto idênticos: `17,245,137; 17,019,338; 17,754,352; 17,769,661; 18,092,361; 18,114,110; 18,108,419` → `16,025,128; 15,812,951; 16,758,112; 16,773,484; 17,215,933; 17,236,828; 17,228,190` ciclos. Redução ponderada `5.683%` no frame integrado emulado. Isso não cobre VBlank/DMA, hardware ou outros workloads; manter `QA_PIXEL_PLANE` opt-in.
- Repetição com Poison slot 8, mesmos flags e manifesto: sete frames baseline `10,181,339; 10,126,921; 25,440,891; 25,859,519; 58,821,490; 58,967,881; 60,601,870` → candidata `9,814,672; 9,750,461; 24,253,789; 24,494,799; 55,237,098; 55,383,839; 57,045,807`, redução ponderada `5.608%`. Ambos os perfis são BlastEm render integrado, não medem VBlank/DMA nem hardware; MD09.02 continua `IN_PROGRESS`.
- A regressão do host foi ampliada: 12 posições nas quatro bordas/cantos, quatro combinações de flip, transparência e pixels opacos. `make -C experiments/md08-real-rtp-graphics test TEST_OUT_DIR=/tmp/md09-edge-parity-tests` passou. Isso fecha a cobertura automatizada de recorte solicitada, sem alterar o status dos gates que exigem RPG_RT ou hardware.

### MD09.02 — revalidação do código e preflight de homologação (2026-12-31)

- No commit `46af06e7c703b5838dd066ab4d7b8aa680e66123`, `cargo fmt --all -- --check`, Clippy do workspace com `-D warnings` e `cargo test --workspace` passaram. LAB-D e os contratos tipados de A/B/C/H/I têm testes estáticos; isso não demonstra que o editor aceite as mudanças nem o comportamento no RPG_RT.
- Preflight read-only atual: fixture e staging corretos, `process_count=0`, `HOST_APPROVAL_UNVERIFIED` e catálogo/configuração/transporte ativos `UNVERIFIED`. Preservar os sete bundles existentes, incluindo o aprovado sem `applied_revision` e o staging sem journal/recibo. Não executar recovery, apply, undo ou limpeza via filesystem.
- LAB-A/B/C/D/H/I continuam `NOT_RUN`; E/F/G/J/L e K mantêm os estados existentes. O gate definitivo requer o host QA suportado e conectado, aprovação efetiva por operação fora do allowlist automático, transação verificável e teste funcional do editor/runtime. MD09.02 segue `IN_PROGRESS`.

### Referência adicional do BattleTest RPG_RT — submenu Fight (2026-12-31)

- Captura `/tmp/md09-rpg-rt-battle-fight-menu.png`, SHA-256 `bcb79479f16c1c584368d91ce9a3ee307830e17f355a11f258dfbf8183a04f51`: BattleTest aberto diretamente na cópia QA marcada; Fight revela Attack, Holy Magic, Special e Defend com rolagem para baixo. O backdrop aparece sob status/retrato. Canvas 640×480 com letterbox externo em janela 800×600; a faixa externa não é evidência de faixa preta interna.
- A matriz `MENU.09` agora separa implementação estática (comandos por ator/classe, navegação e caminho FaceSet) de homologação visual end-to-end. Permanece `PARTIAL`: não se verificou o fluxo completo/targets para 1–4 atores nem paridade com o runtime Mega Drive.
- Pollen (skill 13/Animation 26) segue indisponível no BattleTest desta fixture (`occasion_battle=false`, ator sem skill). Não alterei LCF; animação sobre HUD ainda requer skill equivalente autorizada e captura pareada. HUD/backdrop e conclusão do menu ficam como auditoria aberta, sem confirmar bug pela imagem isolada.

### MD09 VDP — fast path para tile opaco/alinhado (2026-12-31)

- Em célula vazia, tile de 8×8 sem flip e totalmente alinhado pode ser copiado em packed 32-byte form depois de confirmar que não é totalmente transparente. A rota pixel a pixel mantém recorte, flip, prioridade, palette split e composição de células já ocupadas.
- `make -C experiments/md08-real-rtp-graphics test TEST_OUT_DIR=/tmp/md09-aligned-copy-tests` passou. O teste preserva o oráculo de bordas/cantos e cobre cópia byte a byte e tile vazio sem alocação.
- Com manifest idêntico `ff4981777544c5e9a0715b7f91ad8eccaccaa65cf25856becf1118255809910b`, ROM baseline `f80ce5d8713e068442976c197ba4b49bdb1682422eda8009e6a53248e812f9d4`, candidata `f1ec1c3079988db6e7fb98247e43b400341ca48865c6591ca0d2f3ce67814773`. BlastEm 0.6.3.4 no-overlay/Pollen slot 10: seis ciclos pareados baseline `[15812951,16758112,16773484,17215933,17236828,17228190]`, candidata `[15913422,16694398,16710358,17151232,17172428,17163734]`; redução total 219,926 (0.218%), cinco últimas amostras inferiores entre 63,126 e 64,701 ciclos. Mede o render integrado do emulador; não mede hardware/VBlank/DMA.
- Capturas t≈8/t≈26 do baseline e candidata dão os mesmos SHA `adddf33a…eb9762` e `6cecd8ca…f382508`, zero pixels diferentes em 800×600. Isso não comprova cada frame/estado nem parity com RPG_RT. `QA_PIXEL_PLANE` continua opt-in.
- Experimento scanline dedupe foi descartado após resultado líquido de 0.020%, sem redução consistente.
- `doctor mcp-qa` segue sem processo efetivo (`HOST_APPROVAL_UNVERIFIED`). A conexão `r10-human-qa` presente está vinculada a outra fixture/staging e não anuncia operações LAB MD09; A/B/C/D/H/I não foram homologados nem alterados.
- Integração: código e evidências do fast path foram publicados na `main` pelo commit `ded3733a8fcc7e8b4c0e37cf26237d1c8a7012b4`, baseado em `c08ea60387ff9eaf9a12cb772af3d5fb1a51d7f0`; push e `origin/main` verificados. Não houve mudança em fixtures LCF nem em status de LAB.

### MD09 VDP — contagem incremental de referências PAL2 (2026-12-31)

- A contagem de ocupação por paleta agora é mantida em cada alocação de slot e lida diretamente na escolha da paleta primária, evitando varrer células ativas no `emit_composite_plane`. Suíte C/Python passou e build QA Pollen/slot 10 com `QA_PIXEL_PLANE=1` passou; ROM candidata `23db2137fb03ca24d3976d0d21e86b484ccbbad4d5980632c0de9b7415a98b47` contra baseline `f1ec1c3079988db6e7fb98247e43b400341ca48865c6591ca0d2f3ce67814773`, manifesto comum `c25f42dde7fdc68c2fed350a569a419469934830dfc738001cedc35fbe29923a`.
- Oito amostras integradas pareadas em BlastEm 1.0.0 reduziram contagens internas em todos os pares; total ponderado `0.4549%`. Capturas t8 e t26 são pixel a pixel iguais. Evidência restrita a esse workload e aos pontos visuais; não representa hardware, VBlank/DMA, todos os estados ou RPG_RT. `QA_PIXEL_PLANE` segue opt-in.
- Continua aberto o pareamento de magia sobre HUD, backdrop/barras pretas e acabamento do menu. `MENU.09=PARTIAL`, adapters/LABs ainda sem homologação completa e MD09.02 permanece `IN_PROGRESS`.

### MD09.02 — revalidação dos adapters e do host QA (2026-12-31)

- No baseline `e2e5319e471b887967598ec25e395a806333839e`, fmt, Clippy (`-D warnings`) e `cargo test --workspace` passaram; os testes incluem LCF/CAS, Project Core, Transaction Store e MCP para os seis adapters A/B/C/D/H/I. Esses testes são estáticos e não homologam editor/runtime.
- `verify_matrix_coherence.py --verify-local-artifacts` passou com 71/71 ROMs/capturas após restaurar quatro PNGs alinhados do checkpoint temporário e confirmar seus hashes. LAB-A/B/C/D/H/I seguem `NOT_RUN`; E/F/G/J/L `PASS`; K `COMPILER_NEGATIVE_PASS`. MD09.02 continua `IN_PROGRESS` e `MENU.09=PARTIAL`.
- A nova leitura `doctor mcp-qa` repetiu `process_count=0`/`NO_MATCHING_PROCESS` e `HOST_APPROVAL_UNVERIFIED`; catálogo ativo, configuração do host e transporte permanecem `UNVERIFIED`. Não houve transação nem escrita LCF. Manter operações fora do allowlist automático até haver fluxo de aprovação suportado e efetivamente conectado para a fixture MD09.02.

### MD09 VDP — perfil PAL2 no workload Poison (2026-12-31)

- Baseline `3853baf` e candidata `e2e5319` foram compilados com Poison/Animation 24 slot 8 e manifesto comum `c25f42dde7fdc68c2fed350a569a419469934830dfc738001cedc35fbe29923a`. ROMs: `e3390e07ac91a15ef9e21ebaa6b72c88dd859bb917487ffc9adc9cfb57ce17f7` → `38864c468a6d17ae3d14be62152f4203a68cd608b3f935a9d215ffd003ad6877`.
- Oito chamadas integradas no BlastEm reduziram `0.448%` no total ponderado, com delta menor na candidata em todos os pares. Capturas t8/t26 são pixel a pixel iguais. Evidência apenas de emulador/workload; VDP físico, CPU, VBlank/DMA e RPG_RT continuam sem prova. `QA_PIXEL_PLANE` permanece opt-in.
- Este resultado fortalece o perfil em dois workloads (Pollen e Poison), sem fechar orçamento físico nem outros estados; MD09.02 segue `IN_PROGRESS`.

### MD09 VDP — limite demonstrável do empacotador SAT (2026-12-31)

- Adicionado teste sintético de uma célula 12×12 opaca, PAL2 e sem flips: nove blocos 4×4 são aceitos pelo packer e representam os 144 tiles de origem. Isso prova capacidade do helper em cenário ideal; não demonstra que Poison/Pollen atinjam 9 entradas SAT por alvo nem que três alvos resultem em 27 entradas no runtime.
- O overlay QA `VDP E` e `AN P` não devem ser lidos como a mesma métrica: no caminho `QA_PIXEL_PLANE`, `E` recebe `md09_animation_sprite_count` e `P` vem do contador de blocos packáveis. Uma captura com `P8` indica oito blocos empacotáveis naquele estado, sem provar a contagem SAT final. A captura candidata produzida nesta continuação ficou preta e foi descartada como evidência.
- As observações de HUD continuam registradas como uma tarefa de paridade: animação sobre/atrás da HUD, barras pretas versus backdrop e checklist do menu. A comparação precisa usar a mesma skill, alvo e frame em RPG_RT e BlastEm; `MENU.09=PARTIAL`, sem classificar ainda as barras como bug confirmado.

### MD09 VDP — elegibilidade por frame no manifesto QA correto (2026-12-31)

- Recompilação da fixture descartável `md09-02-labs` validou project ID `80cff767…`, revisão `0a691095…` e manifesto `5b4bcfe5…`. O auditor `scripts/audit_md09_sprite_block_packing.py` valida os hashes dos blobs e espelha as regras do packer C; regressão de três casos passou.
- Poison Breath A24: 128 de 342 blocos 4×4 são empacotáveis ao longo dos 30 frames; um frame atinge 9 e offset 6 atinge 8 (coerente com `AN24 F6 P8` histórico). Pollen A26: 0 de 1.188; as 132 rejeições não vazias decorrem de flips variados nos tiles, enquanto 1.056 blocos são vazios. A saída detalhada fica em `docs/MD09_SPRITE_BLOCK_AUDIT.json`.
- Implementação experimental já materializa flips individuais por tile no buffer 4bpp antes do upload. O teste C compara pixels nos quatro estados H/V; `make test` completo passou. Projeção estática: Poison 130 blocos normalizados no total (máximo 9/frame, 720 slots); Pollen 132 (máximo 6/frame, 528 slots). Isto ainda não prova entradas SAT, paridade visual integrada ou custo de VBlank/DMA. A build QA Pollen slot 10 sem plano (ROM `3125d14e…`) compilou, mas ainda não foi capturada. Os builds anteriores de slot 8 ficaram pretos no runner; diagnóstico de boot/render e replay funcional continuam pendentes.
- LAB-A/B/C/D/H/I continuam sem transação live: `doctor mcp-qa` ainda mostra `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; não ampliar allowlist. HUD sobre/atrás da HUD, backdrop/barras pretas e menu continuam aguardando pareamento RPG_RT. MD09.02 permanece `IN_PROGRESS`.

### MD09.02 — scratch dos flips e replay visível (2026-12-31)

- Flips por tile e registros SAT compartilham scratch de 808 bytes após a varredura: 253 flags + 55 registros de 10 bytes. O auditor estático encontra pico de 47 blocos/frame nas 131 animações com atlas. Isso confirma capacidade do manifesto, não entradas SAT efetivas nem performance em hardware.
- Build QA Pollen slot 10 sem overlay/plano compilou para ROM `8137e0998acce89cddd2d9b82222719e6c7de54ee303caeceffd7ce6dc12ef24`; captura BlastEm visível SHA `49a5c9afef1be7302278e9fe2ef68820fd692ac836b01fd8c2c4e35fd6ad23fe`, guardada apenas localmente em `experiments/md08-real-rtp-graphics/out/captures/md09-pollen-scratch-packed-runtime.png` porque `out/` é ignorado. Há 962 diferenças em 286720 pixels contra a captura baseline, concentradas no orbe móvel; tempo aproximado, sem alegar paridade exata.
- A candidata com overlay continua preta, causa não isolada. Mantêm-se abertos o replay de estados variados, medição 68000/VBlank/DMA, paridade RPG_RT, adapters/LABs e `MENU.09=PARTIAL`. HUD/animação e barras/backdrop são observações pendentes, não bugs confirmados. MD09.02 segue `IN_PROGRESS`.

### MD09.02 — overlay QA reduzido e defeito de formatação aberto (2026-12-31)

- Runner validado: janela BlastEm do container `md08-blastem-xdo:local` em Xvfb 800×600. O overlay anterior gerou janela inteira preta; SHA de captura `cd975fd11dc7339db705135800c5bdf20578a0502673041ff7a07afaa51742b0`.
- Experimentos de isolamento: texto constante e uma ou duas métricas dinâmicas aparecem; algumas combinações com vários campos terminam em Address Error. Adicionar mais duas linhas separadas também deixa o quadro preto. As duas linhas QA foram mudadas para append limitado, e a linha VDP atual expõe apenas contagens base/efeito. QA ROM `d6cd6e5c32bd60290f3d2d71fa76b4bb3968070e67a633a0082c7f75ef100b02`; t11 e t26 visíveis, PNGs `3bc69208b9058c843b1b22b616996b3b79eaaa8455b1dfa346993e782e308de8` e `1e4e5e2dfb54930b71c2cf436ffa22d2dc03e9174c1df26192a593eb19cb8378`. A combinação/limite que causa a falha não está isolada e o overlay se sobrepõe ao texto de batalha/menu.
- Suíte `make test TEST_OUT_DIR=/tmp/md09-overlay-minimal-test` e build QA passaram. Não é um gate SAT ou performance. Manter como bug técnico do overlay de diagnóstico, completar isolamento e evitar ler seus campos removidos como dados do compositor.
- Pendências do proprietário: comparar magia atravessando/atrás da HUD e backdrop/barras no mesmo skill/alvo/frame em RPG_RT; finalizar e parear o menu de batalha. Sem equivalência visual, essas observações não são classificadas como bugs confirmados. `MENU.09=PARTIAL`.
- LAB-A/B/C/D/H/I não executados; aguardam processo e aprovação host efetivos no contexto MD09 QA, adapters autorizados, transação fixture/readback/undo. Nenhum LCF mudou. MD09.02 segue `IN_PROGRESS`.

### MD09 VDP — flip 4bpp sem ganho em BlastEm (2026-12-31)

- Duas variantes que substituem o espelhamento por pixel passaram o teste C de pixels, mas não reduziram o render Pollen integrado: médias em dez chamadas subiram `0.018%` e `0.022%` frente ao baseline. A primeira variante preservou o PNG step 20 byte a byte; ambas foram descartadas e `resource_mgr.c` voltou ao commit anterior. Manter a otimização publicada do packer direto; não inferir custo físico/VBlank/DMA a partir deste perfil.

### Atualização 2026-12-31 — fast path de tile alinhado, Poison

- Pollen/slot 10 manteve o perfil integrado BlastEm de −3,10% em dez amostras e igualdade byte a byte no step 20, sob animation manifest `b352fc21…` e build-manifest comum `ff498177…`. Para Poison/slot 8, uma medição diagnóstica `-fno-inline` de 100 corpos do helper caiu só 0,00739%, com candidata menor em 49 e maior em 51 pares: não há ganho repetível demonstrado nesse perfil.
- O build normal de Poison baseline/candidata teve igualdade PNG no step lógico 20 (SHA `4d4f4be2…`); é apenas um estado e não fecha a timeline, paridade RPG_RT ou comportamento do hardware. Consultar `MD09_TEST_GATE_REPORT.json` para hashes/configuração completos.
- Permanecem abertos a comparação pareada de magia/HUD/backdrop, barras pretas e acabamento do menu (`MENU.09=PARTIAL`), Battle2, orçamento físico VDP/68000/VBlank/DMA, conexão host QA e homologação dos adapters/LABs. MD09.02 continua `IN_PROGRESS`.

### MD09.02 — revisão final antes de pausa para seleção de bugs (2026-12-31)

- Pollen fast path: −3,10% em dez amostras integradas do BlastEm e igualdade byte a byte no step lógico 20. Poison: igualdade no step 20; diagnóstico `-fno-inline` não demonstrou ganho repetível. Nenhuma dessas métricas é prova de 68000, SAT/VRAM final, VBlank ou DMA físico.
- A lista priorizada e o estado de cada gate estão em `docs/MD09_FINAL_REVIEW.md`. Confirmados: defeito/limitação no overlay QA de diagnóstico (casos de Address Error/tela preta e telemetria incompleta) e falhas históricas de orçamento de Poison; a timeline final ainda não fecha todos os estados. HUD/animação e barras pretas/backdrop seguem observações sem comparação pareada RPG_RT. `MENU.09=PARTIAL`.
- Estado atual: LAB-A/B/C/D/H/I `NOT_RUN`; E/F/G/J/L `PASS`; K `COMPILER_NEGATIVE_PASS`. Preflight `doctor mcp-qa` desta sessão: `process_count=0`, `NO_MATCHING_PROCESS`, `HOST_APPROVAL_UNVERIFIED`; nenhum LCF alterado. Evolução pausada para o proprietário escolher a próxima correção; MD09.02 permanece `IN_PROGRESS`.
