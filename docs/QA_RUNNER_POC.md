# QA Runner POC — EasyRPG differential movement

**State: optional differential QA tool; outcomes distinguish execution, partial comparison, and RPG Maker evidence.**

## Why this approach

At upstream Player commit `546b1bb690e9eafc0da8bd6e987bff517703e01b`, the existing
`MockGame` fixture initializes the engine globals used by Player tests. The
`Game_Player::Move` path can be called with a cardinal direction and its
post-move coordinates read directly. `Game_Map::Setup` and `Refresh` load the
selected map and evaluate event pages against explicit game switches and
variables. Upstream tests in `tests/game_player_input.cpp` and
`tests/game_character_move.cpp` demonstrate these state/movement patterns;
`test_runner_player` is excluded from the default build but is available as an
explicit CMake target.

The POC is a separate C++ process, not a Rust or MCP dependency. It uses
liblcf to read `RPG_RT.ldb`, `RPG_RT.lmt`, and one LMU, applies only explicit
runtime switch/variable values in memory, calls `Game_Player::Move`, and returns
the resulting position in versioned JSON. The Python orchestrator compares the
helper to the existing Rust `map_passability` MCP tool. It accepts only the
existing R01-final disposable clone and starts MCP with `--project` only; the
baseline catalog had 15 read-only tools and no staging, recovery, approval,
apply, or undo tools.

The catalog grew to 16 read-only tools when R07-B01 added
`npc_candidate_plan`. The QA Runner still requires a read-only process and the
same denial of staging/recovery/approval/apply/undo; earlier reports below
retain the 15-tool count observed at their execution time.

This is a differential reference implementation, not proof that EasyRPG and the
original RPG Maker have identical behavior generally. No documented public API
was identified for controlling internal movement state inside the proprietary
RPG Maker executable. Existing RPG Maker Test Play observations remain the
third reference. Direct `RPG_RT.exe` Test Play can be evaluated as a separate
complementary path; it does not replace editor/Test Play homologation.

## R01 differential batch

Run on 2026-12-14 against the existing clone at
`~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`.
MCP project identity was `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`,
revision `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3f3a3a72983b5dab10804cb`,
with a consistent snapshot and the expected read-only 15-tool catalog.

| Case | Rust Project Core/MCP | EasyRPG state | Original RPG Maker evidence |
| --- | --- | --- | --- |
| Open floor `(10,6)→(10,7)`, variable 100=0 | PASSABLE | PASSABLE, `(10,7)` | PASSABLE in R01 Test Play |
| West wall `(5,6)→(4,6)`, variable 100=0 | BLOCKED | BLOCKED, remains `(5,6)` | BLOCKED in R01 Test Play |
| ALEX page 1 `(10,6)→(10,5)`, variable 100=0 | BLOCKED | BLOCKED, remains `(10,6)` | BLOCKED in R01 Test Play |
| ALEX page 2 `(10,6)→(10,5)`, variable 100=1 | PASSABLE | PASSABLE, `(10,5)` | PASSABLE in R01 Test Play |

The four first-gate original-engine entries are prior observations in
[`QA_FIXTURE_R01.md`](QA_FIXTURE_R01.md), not new GUI work in this POC. Rust's
`map_passability` response uses `to` for the requested destination even when
blocked; the EasyRPG helper reports the actual actor position. The comparison
therefore compares status and normalizes Rust's blocked result to the origin.
An initial harness draft compared these unlike coordinate fields directly and
reported false mismatches on the two blocked cases; that comparison was fixed,
and the final run reports all four cases matching.

After that first gate passed, the same controlled batch also ran 19 additional
existing R01 movement samples: autotiles 16, 32, 34, 35, 42 and 46; the recorded
upper-mask-0 edge; upper-layer edges with and without `PASS_ABOVE`; and the
directional reverse edges already present in the MCP smoke matrix. All 23
Rust/EasyRPG statuses and effective positions matched. For these 19 additions,
the report intentionally leaves the original-RPG-Maker comparison unset; the
batch does not claim another graphical observation.

## Build and verification evidence

- Player pinned to `546b1bb690e9eafc0da8bd6e987bff517703e01b`; liblcf pinned to
  `eb478d9ab643fe5f4ee2009fc09cd8a4cf237287`. CMake checks both revisions.
- Built the upstream `test_runner_player` target. The generated executable is
  named `test_runner`; selected upstream `Move` and `MoveFail` tests passed:
  3 test cases, 186,464 assertions, 0 failures. The remaining 407 tests were
  skipped by the selection filter.
- Built `sgd-maker-easyrpg-qa-runner` as a separate executable and ran the
  differential batch command documented in
  [`integrations/easyrpg-qa/README.md`](../integrations/easyrpg-qa/README.md).
- All 23 EasyRPG outcomes matched Rust, including the four primary cases which
  also match the historical RPG Maker observations. On the final batch run after
  hardening CMake, measured per-case helper process times ranged from 14.944 to
  16.806 ms (mean 15.705 ms, 361.218 ms summed). Each includes process
  startup and LCF load, not just the move.
- Seven core project-input hashes (three maps, LDB, LMT, INI, and RPG_RT.exe)
  matched before and after. This run did not write any project file. The
  orchestrator ran read-only MCP; no transaction, apply, or undo tools were
  exposed.

The historical graphical evidence has no comparable wall-clock measurements,
so no GUI speedup is claimed. No new graphical samples were created. The JSON
run report is outside Git at `/tmp/easyrpg-r01-batch-result.json`.

## License and scope

EasyRPG Player is GPLv3. The separate helper links Player code and uses its
`MockGame`; the helper subtree carries GPL-3.0-only attribution and the upstream
`COPYING` text. This does not relicense the Rust core or make EasyRPG a runtime
dependency of the standard MCP. Any future binary distribution containing this
helper and Player must satisfy GPLv3 obligations, including license notices and
corresponding source; review packaging before such distribution. See the
[pinned upstream license](https://github.com/EasyRPG/Player/blob/546b1bb690e9eafc0da8bd6e987bff517703e01b/COPYING)
and [upstream license summary](https://github.com/EasyRPG/Player/tree/546b1bb690e9eafc0da8bd6e987bff517703e01b).

## Decision and remaining limits

Keep the helper as an optional QA-only differential oracle. The first four R01
cases and the map-2/map-3 sweeps establish that the approach works; they do not
prove broad compatibility, every map, all runtime states, every event trigger,
or all EasyRPG/RPG Maker differences. The original RPG Maker remains authoritative
for final compatibility. R07 passability coverage, direct runtime testing, and
graphical isolation requirements remain governed by their existing gates.

## Full internal edge sweep — 2026-12-14

Added `scripts/qa_runner_easyrpg_map_sweep.py`, a repeatable read-only batch
limited to the existing R01-final clone and maps 1, 2, or 3 (`--map-id`, default
2). It enumerates every internal cardinal edge, supplies variable 100 = 0 explicitly to both engines, verifies
the 15-tool read-only MCP catalog and project identity/revision on each response,
and hashes the seven core inputs before and after. It cannot select another
project or enable transaction tools. `--edge-limit` supports a bounded harness
smoke; omitting it runs the full map. Unknown-edge samples retain the top-level
causal reason, details, and diagnostics. A complete scan with no comparable
edges reports `NO_COMPARABLE_EDGES`, never `PASS`.

The full run queried all 1,130 directed edges: Rust returned 235 `PASSABLE`,
893 `BLOCKED`, and 2 `UNKNOWN`. The 1,128 conclusive outcomes matched EasyRPG's
actual player coordinates with zero divergences. The two unknown edges enter
the `Basement` event tile from `(13,4)` and `(12,5)`; they were excluded from
comparison. Snapshot was consistent at project ID
`sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55` and
revision `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`.
The run took 331.8 seconds end-to-end; this includes repeated MCP source-integrity
checks and isolated helper launches, and is not directly comparable to GUI
Test Play. All seven hashes matched before and after. The JSON report is outside
Git at `/tmp/sgd-r07-map2-sweep.json`.

The same sweep was extended to map 3 (`World Map`, 20×15) with `--map-id 3`.
All 1,130 directed edges were comparable: 224 `PASSABLE`, 906 `BLOCKED`, 0
`UNKNOWN`, and 0 divergences against the EasyRPG actor's actual coordinates.
The snapshot had the same project ID and revision as the map-2 run, remained
consistent, and the 15-tool catalog was read-only. All seven input hashes
matched before and after. End-to-end time was 333.710 seconds; report:
`/tmp/sgd-r07-map3-sweep.json`. This is a differential result, not a new
original-engine observation.

The full map-1 sweep (`Basement`) returned 1,130 `UNKNOWN`, 0 comparisons, and
0 divergences. The retained 64 causal samples all report
`autonomous_event_unmodeled`: an active Auto Start/Parallel event has commands
outside the analyzer's neutral set. Snapshot and input hashes stayed
consistent. The status is `NO_COMPARABLE_EDGES`, not a pass; report outside Git
at `/tmp/sgd-r07-map1-sweep.json` (305.941 seconds).

The 23-case differential command was also rerun: all 23 matched Rust, EasyRPG,
and the expected result; only the original four cases have historical RPG Maker
observations. The helper's measured per-case time was 17.25–74.928 ms, mean
28.007 ms, without a comparable graphical timing. R07 remains `IN_PROGRESS`;
PASS-02/03/04/06 remain partial, and the map-2 sweep is not original-engine
homologation.

## Event conditions and page priority — 2026-12-14

`scripts/qa_runner_easyrpg_event_conditions.py` is restricted to four already
existing disposable experiment copies and checks the expected event-page flags
and IDs before running. The differential batch covers actor presence (Brian,
ID 1), item possession (Potion, ID 1), a page requiring switches 1 AND 2, and
page priority where variable 100 selects between a higher blocked page and a
lower passable page.

The 10 conclusive Rust/EasyRPG comparisons agreed: actor/item absent versus
present; all four switch combinations; and variable 100 equal to 0 versus 1.
Two additional omitted-state checks returned `UNKNOWN` in Rust with the exact
event diagnostics `switch_2_state_unknown` and `variable_100_state_unknown`,
and were deliberately not compared to EasyRPG, whose test input represents
explicit runtime values. Every MCP snapshot was
consistent and the seven core input hashes for each copy were unchanged. This
turn ran no GUI test; prior RPG Maker evidence remains as individually scoped in
DEVLOG and does not establish general condition semantics or close
PASS-03/PASS-06.

## Final R07-PASSABILITY-MVP consolidation — 2026-12-14

The existing three-map measurements are retained as a finite baseline; no full
sweep was repeated for this consolidation. Across 3,390 directed edges, 2,258
were conclusive and agreed between Rust and EasyRPG, with zero divergences;
1,132 were `UNKNOWN` and excluded from differential comparison. The counts
reconcile to the recorded map results: Basement 1,130 `UNKNOWN` before the
targeted neutral-command correction; Brian's House 1,128 comparisons and two
`UNKNOWN` entries at the touch event; World Map 1,130 comparisons and no
`UNKNOWN`. Those figures describe the prior sweeps, not a post-correction
retally. The two Brian's House entries remain conservative because the event
trigger can change map/position. EasyRPG results are not RPG Maker
homologation.

The Basement cause was read through a release MCP process scoped only to the
existing R01-final clone. Event 3 `MgicCircle` on map 1 has one active page:
all condition flags are false, trigger code 4 (`parallel`), movement code 0
(`stationary`), layer code 0 (`below`), no character graphic. Its commands are
12410 (comment marker), three 22410 comment lines, 11110 (`Show Picture`,
picture `magiccircle` and display parameters), 11030 (`Tint Screen`, parameters
`50 80 110 50 0 0`), and 12320 (`Erase Event`). They do not set switches or
variables, move the player/event, change page conditions, or create a
same-layer collision. Erasing this below-layer display event also cannot
change a player collision. Only 11110 was missing from the passability-neutral
allowlist; it is now accepted as a presentation command. Positive coverage
includes the complete ShowPicture/tint/comments/erase sequence. Negative
coverage keeps switch control and move-route commands outside the allowlist.
The guard in `unsupported_map_runtime()` remains enabled. A targeted release
MCP read of `(0,0)→(1,0)` after rebuild completed with a terrain `BLOCKED`
result rather than the former map-wide `autonomous_event_unmodeled`; no sweep
was rerun. The RPG Maker command reference identifies 11110 as Show Picture
and 11030 as Tint Screen ([EasyRPG Editor command mapping](https://github.com/EasyRPG/Editor/issues/161)); runtime handling is in the
pinned [EasyRPG Player interpreter](https://github.com/EasyRPG/Player/blob/546b1bb690e9eafc0da8bd6e987bff517703e01b/src/game_interpreter.cpp).

QA Runner JSON now separates `execution_status`, `comparison_status`, and
`original_engine_homologation`. A completed run with some unknown edges is
`PARTIAL`, no comparable edges is `NO_COMPARABLE_EDGES`, and the prior map-2
result is therefore partial rather than pass. Report writes reject existing
files, symlinks, paths inside the workspace or input projects, and locations
inside RPG Maker roots; creation is exclusive. Helper input/output contracts
have positive and negative tests. EasyRPG remains optional and outside the Rust
Project Core and default MCP.

### Finite MVP boundary

The MVP is the static, same-map cardinal analyzer for schema-supported tile
masks/layers, stationary event occupancy, explicitly supplied page-condition
state, routes and candidate-entry/adjacent-access queries. Unknown runtime
state, unsupported event effects, unsupported terrain encodings, incomplete
records, and truncated search remain `UNKNOWN`. The accumulated sample matrix
and the 3,390-edge baseline close this bounded analyzer milestone; they do not
claim all RM2K3 autotiles, map semantics, event VM behavior, or full equivalence
with the original editor/runtime. Full compatibility is tracked as
`R07-PASSABILITY-EXTENDED`.

### R07-B01 preparation, not implementation

On Brian's House (map 2), a read-only MCP query at the consistent R01-final
revision returned candidate `(8,6)` as `PASSABLE`: no active event occupied it,
entry from `(8,5)` was `PASSABLE`, and a player starting at `(10,6)` had
`PASSABLE` interaction access from `(8,5)` with the candidate blocked during
that route. This is a planning candidate only; it is not a new NPC or editor
homologation.

Proposed memory-only contract for B01: accept a current project ID/revision,
map ID, unused event ID, zero-based position, stationary movement, explicit
layer and trigger, and an optional visual reference. Construct a new event
record and one deliberately minimal page from typed fields; do not clone or
inherit commands, conditions, movement routes, or page data. Validate unique
identity, map bounds, vacancy, known `PASSABLE` terrain and (when provided)
explicit-origin access. Return a typed in-memory candidate plus preservation
checks showing the preexisting semantic records are unchanged. No LCF buffer,
staging, approval, apply, or undo is part of this first step. Visual NPC
interaction remains R07-B03.

## Inventário dos Testes Ignorados (`#[ignore]`) — R10.07.5-F

| Teste | Crate / Local | Motivo | Classificação | Comando de Execução |
|---|---|---|---|---|
| `narrative_memory_mcp_sync_search_and_revision_scope_on_qa_fixture` | `sgd-maker-mcp` (`crates/mcp-server/src/main.rs`) | Requer fixture QA local (`SGD_MAKER_R09_QA_PROJECT`) | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R09_QA_PROJECT="<qa_root>" cargo test -p sgd-maker-mcp -- --ignored narrative_memory_mcp_sync` |
| `r10_03_buffer_only_actor_name_edit_accepts_real_qa_ldb` | `sgd-maker-project-core` (`crates/project-core/src/lcf_lossless/mod.rs`) | Requer `RPG_RT.ldb` descartável via `SGD_MAKER_R10_QA_LDB` | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R10_QA_LDB="<qa_ldb>" cargo test -p sgd-maker-project-core -- --ignored r10_03_buffer_only` |
| `r10_03_windows_1252_actor_name_edit_accepts_real_editor_sample_in_memory` | `sgd-maker-project-core` (`crates/project-core/src/lcf_lossless/mod.rs`) | Requer amostra `RPG_RT.ldb` salva pelo editor original via `SGD_MAKER_R10_QA_LDB` | Requer amostra gerada pela GUI proprietária (validação em memória é headless) | `SGD_MAKER_R10_QA_LDB="<editor_ldb>" cargo test -p sgd-maker-project-core -- --ignored r10_03_windows_1252` |
| `r01_fixture_plans_a_new_npc_in_memory_and_preserves_existing_event_records` | `sgd-maker-project-core` (`crates/project-core/src/project/mod.rs`) | Requer clone descartável R01 (`SGD_MAKER_R07_QA_FIXTURE`) | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R07_QA_FIXTURE="<qa_root>" cargo test -p sgd-maker-project-core -- --ignored r01_fixture_plans` |
| `r01_fixture_passability_matches_the_recorded_movement_samples` | `sgd-maker-project-core` (`crates/project-core/src/project/mod.rs`) | Requer clone descartável R01 (`SGD_MAKER_R07_QA_FIXTURE`) | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R07_QA_FIXTURE="<qa_root>" cargo test -p sgd-maker-project-core -- --ignored r01_fixture_passability` |
| `r01_fixture_in_bounds_edge_inventory_is_consistent` | `sgd-maker-project-core` (`crates/project-core/src/project/mod.rs`) | Requer clone descartável R01 (`SGD_MAKER_R07_QA_FIXTURE`) | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R07_QA_FIXTURE="<qa_root>" cargo test -p sgd-maker-project-core -- --ignored r01_fixture_in_bounds` |
| `derives_revision_bound_facts_from_local_qa_project` | `sgd-maker-narrative-memory` (`crates/narrative-memory/src/project_index.rs`) | Requer fixture QA local (`SGD_MAKER_R09_QA_PROJECT`) | Candidato a `easyrpg-qa` / headless (sem GUI proprietária) | `SGD_MAKER_R09_QA_PROJECT="<qa_root>" cargo test -p sgd-maker-narrative-memory -- --ignored derives_revision` |

## QA Helper Reutilizável (`scripts/qa_helper.py`) — R10.08-A.1 / R10.08-A.2

- **`scripts/qa_helper.py`** consolida o ciclo reutilizável e endurecido de QA para cópias descartáveis (`R10.08+`):
  - `validate_slug`, `assert_contained_within`, `safe_remove_qa_dir`, `prepare_disposable_qa_workspace` e `validate_disposable_marker`: validam `slug` seguro, contenção canônica dentro de `experiments_root`, rejeitam symlinks, exigem marcador QA antes de qualquer remoção, calculam/verificam o manifesto SHA-256 real dos arquivos da fixture (`compute_fixture_manifest`) e preservam execuções anteriores por padrão.
  - `QaMcpClient` e `run_qa_transaction_cycle`: usam timeout explícito por chamada MCP (`DEFAULT_MCP_TIMEOUT_SEC = 55s`), dreno contínuo de `stderr` em thread dedicada (sem deadlock), encerramento controlado, exigência de `authorization_mode == "qa_automatic"`, `recovery_status == "complete"`, `project_files_modified == False`, `undo_verified == True`, `restored_sha256 == before_sha256`, preservação de arquivos não envolvidos e diagnóstico via `change_set_recover` antes de decidir por `undo` em exceções pós-`apply`.
  - `QaDisplaySession`: isola processos lançados pela sessão QA com `start_new_session=True`, `DISPLAY` e `WINEPREFIX` dedicados, e encerra apenas os grupos da sessão (`SIGTERM` com timeout antes de `SIGKILL`), sem `killall` global.
  - `GateReport` / `build_gate_report`: exigem lista de gates obrigatórios por perfil (`database_item`, `database_equipment`, `database_skill`) e distinguem `PASS`, `FAIL`, `BLOCKED`, `NOT_RUN` e `INCOMPLETE`.
- **Suíte de testes (`scripts/test_qa_helper.py`):** 7 testes positivos e negativos cobrindo filesystem/symlinks, manifesto adulterado, ausência de `killall`, estados de `GateReport`, timeout MCP com dreno de `stderr` e reconciliação pós-`apply`.
- **Execução real `R10.08-B1` (`database_equipment`, 2026-12-17):** `QA-W01` (`Runeblade`, `tx-4e5946191681ae4a3f8c8720`) e `QA-W02` (`Greatsword`, `tx-119a3e18e8af07225e0e24ab`) concluíram com `GateReport` `PASS` nos 7 gates obrigatórios (`preview`, `apply`, `liblcf_readback`, `editor_rm2k3`, `runtime_test`, `recover`, `undo_hashes`) e zero processos residuais (`rpg2003.exe` / `RPG_RT.exe`) no display `:100`.
- **Execução real `R10.08-B2` (`database_equipment`, 2026-12-17):** fechamento funcional de `Weapon` (`tx-2cb77d100b0272b8286851b1` / `tx-deff9af96d356fc712351428`), homologação individual de `Shield` (`tx-55133f4dcd866b0f4a764525`), `Armor` (`tx-369a76a048e70e8b9d24a0f6`), `Helmet` (`tx-96693b9c4d5c5d54f98fd6ac`), `Accessory` (`tx-0fc4680464c074b95d21fadf`) e integração dos 5 slots simultâneos (`Attack 96`, `Defense 103`, `Mind 91`, `Agility 56`) com `GateReport` `PASS` e zero processos residuais no display `:100`.
- **Execução real `R10.08-C` (`Book` e `Material`, 2026-12-18):** `Book` (`Tome of Shock`, `tx-11ccd200faa72a9230add27b`) ensinando `Shock` (`2 -> 1`, uso duplicado `1 -> 1`, persistência `Save01.lsd` `skills="7"`) e `Material` (`Vitality Tonic`, `tx-bfef018192b8ea06c624b77d`) aplicando `MaxHP 514 -> 544 (+30)`, `MaxMP 43 -> 53 (+10)`, `ATK 69 -> 74 (+5)`, `DEF 59 -> 63 (+4)`, `INT 45 -> 48 (+3)`, `AGI 43 -> 45 (+2)` com persistência `Save01.lsd` (`hp_mod=30..agility_mod=2`) e `ZERO_RESIDUAL_PROCESSES`. Lock exclusivo por trilha (`scripts/session_lock.py`) validado com `2` testes OK.
- **Execução real `R10.08-D` (`Special`, `Switch`, 12 gates runtime e coexistência `0..=10`, 2026-12-18):** `Special` (`Scroll of Shock`, `tx-a467e5e28dfa3607837eff00`, `Shock` em batalha + consumo `2 -> 1`), `Switch` (`Signal Flare`, `tx-b6924a07ffcbbfc04365b3ed`, `Switch #1 F -> T` + consumo `2 -> 1`), fechamento dos 12 gates acumulados em `RPG_RT.exe` (`Medicine` Poison, `Book` combate, `Continue`/`OpenLoadMenu` `Save01 -> Save02`, `Material` limites, `Cursed`, `Half SP Cost` `43 -> 37` vs `43 -> 40`, `Prevent Critical` `-28` vs `-2`, `Raise Evasion` `-18` vs `-12`, `No Terrain Damage` `-4` vs `0`, `Element Guard` `-19` vs `-9`, `Special`, `Switch`), coexistência integrada dos 11 tipos (`85..=95`, `0..=10`, `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`) e `GateReport` `PASS` com `ZERO_RESIDUAL_PROCESSES`. Lock `fcntl.flock` validado com `3` testes em `scripts/test_session_lock.py`.
- **Execução real `R10.09` (`database.state.create`, `Bleed` e `Focus`, 2026-12-18):** preflight de disco e limpeza segura adicionados em `scripts/qa_helper.py` (`+2` testes em `scripts/test_qa_helper.py`); ciclos transacionais validados para `Bleed #11` (`tx-e1ab8694c9d6dad1106d8620`), `Focus #12` (`tx-18828e507b6a9acc8c4a434f`) e integração cruzada (`Bleed` + `Focus` + `Medicine #85 Bandage` + `Accessory #86 Bleed Ward`, `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`); homologação runtime no `RPG_RT.exe` (`Bleed`: Status vermelho `DEF 59 -> 29`, batalha Turn 1 `514 -> 465` HP / `45 -> 43` MP; `Bandage`: `Bleed -> Normal`, `DEF 29 -> 59`; `Focus`: Status `ATK 69 -> 138`, batalha Turn 1 `414 -> 448` HP); `scripts/cargo_test_summary.py` adicionado para relatório nominal das 6 crates.
- **Execução real `R10.09.5` (`R10.09.5.00` + `database.attribute.create`, 2026-12-18):** fechamento de `Skill #135 -> Bleed #11` (`tx-5f70218d11025a587e357dcc`/`tx-4aa064d40e73b78d2e64a932`/`tx-f7ec8b5da1c4f006a75b623d`), resistência efetiva de `Bleed Ward #85`, `Book -> FieldSpark` (`43 -> 37` MP), `Material` (`hp_mod=9999`, `attack_mod=999` em `Save01.lsd` e `Status`), `Prevent Critical` e `Raise Evasion` (amostragem 20 frames); homologação de `Attribute` físico (`PiercingQA`, `tx-085cf8bce6be48c49ba424ad`), mágico (`ArcaneQA`, `tx-45d15192173de8e0e22c2dfa`) e cadeia cruzada (`PiercingLance` eliminando `2` Slimes em `RPG_RT.exe`, `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`) com `ZERO_RESIDUAL_PROCESSES`.
- **Execução real `R10.10` (`R10.10.00` + `database.enemy.create`, 2026-12-18):** fechamento de `R10.09.5` com delta numérico de `ArcaneMend #135` sem vs. com `ArcaneWard #85` (`414/514 -> 480/514 (+66 HP)` vs. `414/514 -> 424/514 (+10 HP)`); homologação de `Enemy` (`IronSlimeQA #116`, `tx-2ae609efb5b5ebdd51f3f8e4`, combate real em `RPG_RT.exe` `514 -> 512 HP`), `ArcaneDrakeQA #116` (`tx-0b0c64bd790dd569d15b0359`) e cadeia cruzada 5 passos (`Attribute #18 -> State #11 -> Item #85 -> Skill #135 -> Enemy #116`, `tx-b6c5a392d7e91aed6830a7b0..tx-340e8eb297fe443791b192e1` com `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`), `fixtures/ci/minimal-lcf` (`535` valores), fixture QA (`7668` valores, `0` mismatches) e `ZERO_RESIDUAL_PROCESSES`.
- **Execução real `R10.11` (`R10.11.00` + `database.troop.create`, 2026-12-19):** fechamento runtime completo da `R10.10` em `RPG_RT.exe` (`IronSlimeQA` derrota + `Save01.lsd` `EXP 40, Gold 25, Item #1: 1`; `ArcaneDrakeQA` IA `skill_id=15 Pollen`, dano `FireHexTest` `46` em Rank A vs `Miss` em Rank E; cadeia de 5 entidades com `Save01.lsd` `EXP 85, Gold 60, Item #85: 1` e `undo` reverso); homologação de `Troop` (`MultiSlimesQA #89` `tx-9f76172d4ba23c3227fc7399` e `AmbushEventQA #89` `tx-34108910501446f6944429f9` disparando `"TroopQA Ambush!"`, `Switch #1 = T` e `enemy_appear` em `RPG_RT.exe`), `fixtures/ci/minimal-lcf` (`552` valores), fixture QA (`8373` valores, `0` mismatches) e `ZERO_RESIDUAL_PROCESSES`.
- **R10.12 — cobertura de Class no QA Runner, runtime pendente:** `fixtures/ci/minimal-lcf/RPG_RT.ldb` contém a classe sintética `SynthClass` ID 1, criada pelo codec Project Core. `qa_lcf_semantics.py` compara seus campos lidos pelo Project Core com a conversão independente de liblcf; a saída inclui `inspected_classes`. Os testes Python cobrem parâmetros, flags e aprendizados e detectam adulteração semântica. Isso não substitui uma classe criada/salva pelo Editor nem o Test Play real, ainda pendentes para R10.12.05/06.
