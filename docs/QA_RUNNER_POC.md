# QA Runner POC — EasyRPG differential movement

**State: four-case gate, 23-case batch, and map-2/map-3 directed-edge sweeps passed; R07 remains IN_PROGRESS.**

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
existing R01-final disposable clone and starts MCP with `--project` only; its
catalog must contain 15 read-only tools and no staging, recovery, approval,
apply, or undo tools.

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
