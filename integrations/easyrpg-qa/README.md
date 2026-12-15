# EasyRPG QA helper (experimental POC)

This directory contains a separate C++ executable that uses EasyRPG Player's
`MockGame` to execute one cardinal movement against RPG Maker 2003 data loaded
through liblcf. It reports the actor's actual resulting coordinates as JSON.
It is not linked into the SGD Maker Rust core or MCP server and is not an MCP
dependency.

## Revisions and license

- EasyRPG Player: `546b1bb690e9eafc0da8bd6e987bff517703e01b`.
- liblcf: `eb478d9ab643fe5f4ee2009fc09cd8a4cf237287`.
- Upstream projects: [EasyRPG Player](https://github.com/EasyRPG/Player) and
  [liblcf](https://github.com/EasyRPG/liblcf).
- This helper links against EasyRPG Player and uses its `MockGame`; it is
  licensed GPL-3.0-only. The upstream license text is preserved in
  [`COPYING`](COPYING). This does not change the license of the Rust core.
  Before distributing a binary that combines this helper and EasyRPG, comply
  with GPLv3 notices and corresponding-source requirements for the distributed
  work. This POC is not currently bundled into a product.

## Build

The build requires CMake 3.22+, a C++17 compiler, SDL2 development files, fmt,
inih, liblcf's build dependencies, and the nlohmann JSON headers. Clone the two
upstream repositories and check out the exact revisions above. The CMake
configuration refuses different Player or liblcf commits.

```sh
cmake -S integrations/easyrpg-qa -B /tmp/sgd-easyrpg-qa-build \
  -DEASYRPG_PLAYER_SOURCE=/path/to/Player \
  -DEASYRPG_QA_JSON_INCLUDE=/path/to/include \
  -DCMAKE_PREFIX_PATH=/path/to/dependency-prefix
cmake --build /tmp/sgd-easyrpg-qa-build --target sgd-maker-easyrpg-qa-runner
```

The executable reads one JSON object from stdin and prints one JSON result to
stdout. It loads only `RPG_RT.ldb`, `RPG_RT.lmt`, and the selected `MapNNNN.lmu`;
it does not write into the project. Request schema version 1 defaults to
`operation: "move"`, requiring `case_id`, `project`, `map_id`, `from`,
`direction`, and explicit `switches` / `variables`. Optional `items` and
`actors` objects map positive database IDs to booleans; true adds one copy of an
item or the actor to the fresh in-memory party, while false leaves it absent.
The helper validates IDs against the loaded database and reports the effective
state in its JSON result. MockGame starts with an empty party, so callers must
pass every state relevant to a differential case. Missing runtime values remain
`UNKNOWN` in Rust and must not be compared with an EasyRPG result that assumes
defaults.

`operation: "event_page"` is a second read-only query in the same helper. It
requires `event_id` and 1–16 explicit objects in `states`. For every page
condition on that event, each state must supply its referenced switch,
variable, item, or actor; timer conditions are rejected because the helper does
not model them. Before each state the runner resets the synthetic switches,
variables, and party, applies only that state's values, calls
`Game_Map::Refresh()`, and returns `Game_Event::GetActivePage()->ID`. It reports
the active page selection only. It does not execute the event interpreter,
show dialogs, or simulate a command that changes a switch.

For example, on the existing QA fixture `ALEX` event 11 has an unconditional
page 1 and a page 2 conditioned on variable 100 being 1. This query checks the
Player's active-page selection for both explicit states and rejects an omitted
condition value:

```json
{"schema_version":1,"operation":"event_page","case_id":"alex-page-priority","project":"$QA_FIXTURE","map_id":2,"event_id":11,"states":[{"variables":{"100":0}},{"variables":{"100":1}}]}
```

The helper returned active page IDs 1 and 2 at EasyRPG Player revision
`546b1bb690e9eafc0da8bd6e987bff517703e01`; omission of variable 100 was rejected
instead of silently treating it as zero. This exercises an existing fixture
event and does not prove the newly authored NPC's switch command or replace the
RPG Maker original's Test Play.

The R01 source clone has no item/actor-conditioned pages. Existing disposable
experiment copies also cover a two-switch conjunction and page selection where
a higher-priority conditioned page falls through to a lower-priority page.

Repeat the read-only differential checks (ALEX pages conditioned on Brian
(actor 1), Potion (item 1), switches 1 AND 2, and variable 100 page priority)
with:

```sh
python3 scripts/qa_runner_easyrpg_event_conditions.py \
  --mcp target/release/sgd-maker-mcp \
  --runner /tmp/sgd-easyrpg-qa-build/sgd-maker-easyrpg-qa-runner \
  --output /tmp/sgd-r07-event-conditions.json
```

The script is restricted to four existing experiment-copy paths, verifies the
page-condition flags and IDs, passes explicit states to Rust MCP and EasyRPG,
and checks seven core project-input hashes before and after. It compares 10
conclusive states; two omitted-state probes are required to stay `UNKNOWN` in
Rust and are not sent to EasyRPG. This is not a new RPG Maker Test Play; any
prior visual evidence remains recorded in the R07 DEVLOG.

## R01 differential batch

Run against the existing disposable R01-final clone. The orchestrator rejects
other project paths, starts the standard MCP with only `--project`, checks the
15-tool read-only catalog and consistent revision, compares Rust MCP and
EasyRPG status/coordinates, records the previously documented RPG Maker
observations, and hashes project inputs before and after.

```sh
python3 scripts/qa_runner_easyrpg.py \
  --project "$HOME/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture" \
  --mcp target/release/sgd-maker-mcp \
  --runner /tmp/sgd-easyrpg-qa-build/sgd-maker-easyrpg-qa-runner \
  --output /tmp/easyrpg-r01-batch-result.json
```

The batch contains the four first-gate cases and 19 already-recorded movement
samples for autotiles, directional masks and upper layers.
Only the first four entries carry the original RPG Maker historical result as a
third reference; the other 19 compare Rust MCP with EasyRPG and do not create or
claim new RPG Maker observations. The runner process is started once per case,
so each duration includes process startup, LCF parsing and the move. It is not a
comparable GUI timing; historical Test Play records have no wall-clock timings.

For a complete directed-edge comparison of map 2 (`Brian's House`, 20×15), run
the bounded map-sweep orchestrator:

```sh
python3 scripts/qa_runner_easyrpg_map_sweep.py \
  --project "$HOME/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture" \
  --mcp target/release/sgd-maker-mcp \
  --runner /tmp/sgd-easyrpg-qa-build/sgd-maker-easyrpg-qa-runner \
  --output /tmp/sgd-r07-map2-sweep.json
```

This takes several minutes because every edge is queried through the standard
MCP and every conclusive result starts an isolated helper process. The runner
rejects any project except the existing R01-final clone, uses explicit variable
100 = 0, checks the read-only 15-tool catalog and revision on every response,
and compares all 1,130 internal directed edges. `UNKNOWN` edges are reported
without being treated as matches. The sweep is a Rust/EasyRPG differential
check, not additional RPG Maker evidence; do not generalize it to other maps,
runtime states or engine compatibility.

Doctest's upstream `test_runner_player` target was also built; the selected
`Move` and `MoveFail` cases passed. See [`docs/QA_RUNNER_POC.md`](../../docs/QA_RUNNER_POC.md)
for this run's result and limits.
