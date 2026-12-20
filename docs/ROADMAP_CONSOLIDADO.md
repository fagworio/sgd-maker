# Roadmap consolidado — SGD Maker

**Atualização arquitetural:** 2026-12-20
**Baseline da trilha AI Studio:** `main@fcc2a37` (P0 arquitetural integrada)
**Baseline da trilha Mega Drive:** `feat/md08-real-rtp-graphics@3b47d3b` (confirmada contra origin em 2026-12-20; lock exclusivo ativo nesta continuação).

## Prioridades e estado verificável

| Prioridade | Etapa | Estado auditado | Objetivo e gate de saída |
| --- | --- | --- | --- |
| P0 | Auditoria arquitetural | `DONE` — inventário, ADR 0029 e verificações passaram | Mapa de módulos, contratos, dependências, ADRs, divergências e evidência publicados. |
| P0 | Continuidade multiagente | `DONE` — AGENTS, padrão, checkpoint e CI publicados | `AGENTS.md`, padrão, checkpoint e CI permitem retomar por checkout/contratos/evidência sem histórico de modelo. |
| P0 | MD08.00-A / MD08.02 | `IN_PROGRESS` — layout 1×1 validado e testes sintéticos de formação aprovados; 2026-12-20 foi adicionada rejeição explícita de `IrTroop.member_count` sem registros de membros decodificados. Formação real e demais gates seguem pendentes. | Manter o checkpoint MD08 sob lock da trilha: cinco estágios gráficos, assets reais e hashes, testes anti-placeholder, runtime completo, áudio XGM2 e builds reproduzíveis; completar dados de formação no contrato Project Core/IR antes de ligar o exporter. |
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

## Reauditoria MD08.02 — 2026-12-20

- A captura de batalha da baseline anterior sobrepunha status, barras HP/MP/ATB e comandos. O ajuste local separa essas linhas e organiza os comandos em grid 2×2 com navegação D-pad.
- Uma build temporária `make all QA_AUTODEMO=0` (sem `-DQA_AUTODEMO`) e um Test Play no BlastEm/Xvfb confirmaram o menu sem sobreposição, navegação e transição Attack → seleção de alvo → dano. ROM temporária: 262144 bytes, SHA-256 `0ec7ede4054b59298985c70ea0d7c3f7fed7e27a5112a806e9caf4343347169c`.
- Captura ligada a essa build: [md08-battle-ui-layout-check-20261220.png](../experiments/md08-real-rtp-graphics/out/captures/md08-battle-ui-layout-check-20261220.png), SHA-256 `20c72d1131e4b4e89901374005e9b0225ae3a392ebf5a751a4a973df115ebe76`.
- A branch MD08 segue divergente de `main`; nenhum merge geral foi feito. O seletor de assets e mapas fixos, segunda build limpa, gameplay integral, SRAM/audio e publicação seguem pendentes. Consulte [checkpoint MD08](../latest-checkpoint-md08-gfx.md); não declarar `PASS` da etapa.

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
