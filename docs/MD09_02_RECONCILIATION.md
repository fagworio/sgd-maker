# MD09.02 — Reconciliação de Baseline e Lacunas (`sgd-maker26.md` R0)

- **Data:** 2026-12-30
- **Baseline de entrada:** `008b3a2d2b90dc273f748022e405077bad3090e6` (`feat/md09-animation-compiler`)
- **Worktree isolada:** `/home/joaofagner/workfolder/sgd-maker-md09-animation-compiler`
- **Host QA `--qa-automatic`:** `unavailable` (processos `sgd-maker-mcp` ativos operam com `--connection-name sgd-maker-r10-human-qa` sem `--qa-automatic`). Casos `LAB-A..K` ficam explicitamente marcados como `BLOCKED` sem contorno de política.
- **Fixtures read-only verificadas:** `SGD Maker QA Fixture` e `SGD Maker QA Menu Laboratory P2.15`.

## Mapa de Execução (`sgd-maker26.md`)
| Bloco | Status | Próxima Ação |
| --- | --- | --- |
| `MD09.02-R0` | `DONE` | Baseline, inventário de ferramentas e reconciliação registrados |
| `MD09.02-UI1..UI4` | `IN_PROGRESS` | Implementar `BATTLE_GLOBAL_MENU` (`Fight/Auto/Escape` via `IrTerms`), propagação real de `troop_id`/party, inventário unificado e capturas limpas `RPG_RT` × `BlastEm` |
| `MD09.02-A1..A2` | `IN_PROGRESS` | Ligar `battle_scene_md09_global_scanline_budget_fits` sobre o conjunto composto completo (heróis + monstros + cursor + efeitos), testar `Battle2` e emitir `MD09_COMPOSITION_BUDGET_REPORT.json` |
| `MD09.02-LAB` | `PARTIAL` (`A..K BLOCKED`, `L IN_PROGRESS`) | Validar `LAB-L` na segunda fixture sem editar C; registrar bloqueio exato do host QA para `A..K` |
| `MD09.02-GATE` | `PENDING` | Bateria completa Rust/C/Python, 2 builds determinísticas, pranchas/vídeos, Drive com readback SHA-256 e push `main` |
