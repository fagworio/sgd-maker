# MD09.02 — Reconciliação de Baseline e Lacunas (`sgd-maker26.md` R0)

## Estado corrente — 2026-12-30

- Worktree atual: `feat/md09-vdp-resume@b9c6440852e33fea5fe1e44d73e02720b341c867`; veja o addendum do handoff para as mudanças WIP e os comandos executados.
- LAB-D tem adapter tipado estático `database.animation.frame.sequence.replace`, com CAS, preservação opaca dos frames, proposal binding, schema MCP e recomputação independente. Continua `NOT_RUN`/`ADAPTER_IMPLEMENTED_STATIC_NOT_HOMOLOGATED`; sem transação de editor/runtime.
- Poison Breath agora falha no orçamento global de scanline em y=80 com 21 sprites/336 px (limites 20/320). O packing retangular reduziu tiles de 2.077 para 1.401 mas não corrigiu o orçamento. Não promover A2.
- Novo empacotamento vertical com uma linha vazia transparente reduziu os chunks 277→259 (+64 tiles); Pollen registra `B45 E8 T53`/`E0`, enquanto Poison continua `E5`, 21 sprites/336 px. Duas builds de produção ficaram idênticas (`137450a4805b7a2592c4365004372e5c36b046d1795c3a507ae1048bab38d5db`).
- Uma tentativa de compositor esparso em BG_A para Pollen/Animation 26 produziu quadro totalmente preto no BlastEm; foi removida. A ROM reconstruída pelo caminho de sprites voltou a mostrar a batalha (`VDP B47 E8 T55`, `F5 R1 E0`). Evidência e hashes estão em `MD09_02_RECONCILIATION.json`; esse teste não resolve Poison nem valida paridade RM2K3.
- `cargo fmt --all -- --check`, `cargo test --workspace` e `cargo clippy --workspace --all-targets -- -D warnings` passaram nesta revisão. Host QA repetido: `process_count=0`, `HOST_APPROVAL_UNVERIFIED`; sem apply/readback/undo.
- Pontos anotados pelo usuário continuam como verificações pendentes: confirmar se a animação de magia invade a HUD, se as faixas pretas da HUD deveriam revelar o backdrop como no RPG Maker 2003 e terminar o menu de batalha. Não há comparação pareada que confirme ou descarte essas diferenças. `MENU.09=PARTIAL` permanece.

## Interrupção e estado do experimento VDP (2026-12-30)

- Worktree `feat/md09-vdp-resume` contém experimento não homologado de empacotamento de tiles 4×4 e testes unitários. O build passou, mas a captura BlastEm/Xvfb ficou preta ou não utilizável; não há evidência de correção em runtime. A seleção de skill QA foi restaurada para Pollen.
- O histórico abaixo registrava Poison como bug SAT e LAB-D sem adapter. O diagnóstico mais recente é scanline y=80 (21 sprites/336 px); LAB-D já tem adapter estático, mas segue sem homologação. Consulte o estado corrente acima e `MD09_LAB_RESULTS.json`.
- Detalhes, resultados exatos e sequência de retomada: `docs/MD09_02_HANDOFF_ANTIGRAVITY.md`, seção “Interrupção solicitada — experimento de agrupamento VDP”.

## Retomada atual — orçamento de variante e build (2026-12-30)

- A2 avançou: a fixture atual compila 13.859 tiles de transform; `Deep Freeze`/Animation 140 usa o tile 13.858. BlastEm QA com overlay mostrou os frames 0, 4, 9, 15 e 19 com `E0`. Manifest SHA `e85ee2c13b6fe662bf9fe038fc1822b815c52619404eb873135130901682ece5`.
- Build limpo SGDK de produção repetido, byte-idêntico, ROM 3.407.872 B SHA `408e068cbf5116171f7127ae786403747a0ea151645e9222b5795fea91323d46`; não declara capacidade do mapper nem substitui validação física. C harness temporário foi restaurado antes do build limpo.
- A2 ainda `IN_PROGRESS`: Poison Breath/Animation 24 foi reproduzido na ROM QA atual (`665efcbc122e8d75d15d76ddad2fa1f63cdbf38f9a4e116cacaf2a4267d53291`). BlastEm mostra `AN24 F2 R0 E4 M2 N3`; `E4=MD09_ERR_SAT_BUDGET`. O quadro tem 1 célula 96×96 (12×12 tiles) em 3 alvos; o renderer para ao ultrapassar o limite de 80 entradas SAT antes de compor a animação. O PNG posterior mostra `AN:NONE`, confirmando falha fail-closed. Capturas/hash e runner estão em `MD09_TRANSFORM_BUDGET_EVIDENCE.json`. Ainda falta reduzir as entradas por sprite sem quebrar mapeamento/flip/transparência/paleta, validar orçamento composto, usar fixture Battle2 real e comparar `RPG_RT`×BlastEm/Test Play. LAB-A–I continuam bloqueados para apply/readback pelo host QA `process_count=0`, `HOST_APPROVAL_UNVERIFIED`; não tentar contornar a política.
- Relatório reproduzível: `docs/MD09_TRANSFORM_BUDGET_EVIDENCE.json`; manifest/sidecars locais ignorados estão em `experiments/md08-real-rtp-graphics/build/md09-budget-current/` e as capturas em `experiments/md08-real-rtp-graphics/out/captures/md09-budget-timeline-t*.png`.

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
| `MD09.02-A1` | `IN_PROGRESS` | Ligar/verificar o orçamento global no conjunto composto (heróis + monstros + cursor + efeitos) e emitir `MD09_COMPOSITION_BUDGET_REPORT.json` |
| `MD09.02-A2` | `IN_PROGRESS` | Poison Breath/Animation 24 falha reproduzivelmente em F2 com E4=`MD09_ERR_SAT_BUDGET` para três alvos; corrigir agrupamento de tiles preservando semântica e validar composição global. Ainda validar Battle2 com asset real e executar comparação `RPG_RT` × BlastEm/Test Play. O high-index transform e os probes estão evidenciados em `MD09_TRANSFORM_BUDGET_EVIDENCE.json`. |
| `MD09.02-LAB` | `PARTIAL` (`E/F/G/J PASS`, `K COMPILER_NEGATIVE_PASS`, `L PASS`, `A/B/C/D/H/I NOT_RUN`) | A/B/C/D/H/I têm adapters, mas falta live apply/readback/undo. D só tem evidência estática. Host QA de escrita está indisponível; não reclassificar recibos históricos. |
| `MD09.02-GATE` | `IN_PROGRESS` | Rust/C/Python, builds determinísticos e Drive foram executados nesta retomada; ainda falta auditoria funcional completa, paridade RPG_RT, Poison Breath, host QA e os laboratórios pendentes. |
