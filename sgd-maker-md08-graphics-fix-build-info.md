# MD08 battle graphics — build and verification

**Date:** 2026-12-20
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`
**Input revision:** `0a2b0e26d9c111a75bc43a868e9b57a139031ad4`
**State:** `IN_PROGRESS`

**Implementation commit pushed:** `033d4f1e9c0cb9eb2e5c30fe730ab79d3222d89e`
**Docs branch HEAD before final Drive readback:** `50459169d166027ecdfed618dd8dc72056b01350`

## Implementation

- `battle_layout.c/.h` positions up to four live slots per side using each slot's pixel bounds. Valid RPG Maker troop coordinates are mirrored around the field; colliding or out-of-range positions are packed on an 8-pixel grid in the left half. Party slots are packed into the right half.
- Battle sprites use hardware horizontal flip and swap the unequal source columns before setting sprite attributes. Attack lunges move toward the opposing side. Target selection draws the System2 marker over the selected live slot.
- The battle screen uses separate message, enemy, party and command panels. System-derived 9-slice/bar tiles and System2 target cursor remain in use. The FSM has skill/item submenus and cycles through live targets. There is no LIMIT gauge.
- `tests/battle_layout_test.c` covers synthetic 1v1, 3v2, 4v4 with mixed enemy dimensions and invalid geometry. `tests/battle_fsm_test.c` covers ATB readiness, skill/item paths and skipping a dead target.

## Build evidence

Two independent temporary copies regenerated MD06 assets from the installed RPG Maker 2003 project/RTP and rebuilt the ROM:

```text
make clean
make all QA_AUTODEMO=0
```

Both used SGDK image `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`.

- ROM size: `262144` bytes in both copies.
- SHA-256 for both: `8a4c3269af706911633325fefc87f1ff6238c249964a517af7b5724b4d503af1`.
- No `-DQA_AUTODEMO` was passed; `QA_AUTODEMO=0` left `EXTRA_FLAGS` empty.
- Host test command: `make test` — passed (layout positive/negative cases and battle FSM cases).
- `git diff --check` — passed.

## Asset provenance and runtime captures

The current battle screenshot was captured in BlastEm at `960×672`. Its visible hero source is RTP `Male Hero A.png`, SHA-256 `dc7dc80f79a708c55fe6661e94c6b437386c285aeee6b6ab9aa7418492266433`; the enemy is RTP `Goblin.png`, SHA-256 `3b3454e2fa40476bfc0760d0d4709c62d6cef67857207509855a17362273861d`. The updated five-stage board binds those asset rows to the current BlastEm composition. Its RPG_RT side still depicts a different scene/camera and is not a parity comparison.

Current local artifacts in the ignored `experiments/md08-real-rtp-graphics/out/captures/` directory:

| Artifact | SHA-256 |
| --- | --- |
| `sgd-maker-md08-graphics-fix-demo.bin` | `8a4c3269af706911633325fefc87f1ff6238c249964a517af7b5724b4d503af1` |
| `sgd-maker-md08-graphics-fix-exploration.png` | `c40b45b8eb3f1cb39d92749cf159d3e08faafe000864044fa4bf07d8cf1927cb` |
| `sgd-maker-md08-graphics-fix-battle.png` | `93ae1b8c8e2503e11890e4cecaadd473cd5f87ff6685d0289afe56f646cfe402` |
| `sgd-maker-md08-graphics-fix-menu.png` | `4b99e8b56a3c917abcfcc1693d07c9c68fd28eb4431a53a13c2f915fb72ad78b` |
| `sgd-maker-md08-graphics-fix-comparison.png` | `d7e31ecf2fb3de653bb8c43f6df88c84f4d73cd3d85e08e938e07d810183cae9` |
| `sgd-maker-md08-graphics-fix-gameplay.mp4` | `7117880b7391ead4995fcb8836fdb0443753d4a6436dcf1b8b24148e4f5ab435` |

The MP4 is a 15-second visual capture with no audio stream. BlastEm used `SDL_AUDIODRIVER=dummy` for these visual captures; this does not verify XGM2 audibility.

## Open gates

- The installed fixture compiles one actor and a one-enemy troop. Real runtime rendering of 3v2, 4vM, per-entity mixed asset dimensions, simultaneous poses and formation changes is not demonstrated; only synthetic layout geometry and 1v1 runtime are verified.
- Dedicated weapon/effect layers and simultaneous per-entity animation timelines are not implemented or verified in this increment; only the existing hero pose selection and inward attack lunge are covered.
- No VDP scanline occupancy measurement was taken.
- No equivalent-scene capture from `RPG_RT.exe` was made. The existing comparison board labels its non-equivalent RPG_RT/exterior BlastEm scenes.
- SRAM cold-boot and real-audio checks were not repeated in this incremental battle session.
- The eight root-level artifacts are named for in-place update under `Meu Drive / antigravity / sgdmaker`; the hashes above identify the local bytes.
- Google Drive readback confirmed all eight existing file IDs in the flat folder, with remote SHA-256 and sizes matching the local table. Files were updated in place; no subfolders or duplicate Drive files were created.

`MD08.02`, `MD08.05` and `MD08.07` remain `IN_PROGRESS`; the ROM build alone does not close them.
