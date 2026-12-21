# Roadmap consolidado — SGD Maker

**Atualização arquitetural:** 2026-12-20
**Baseline da trilha AI Studio:** `main@fcc2a37` (P0 arquitetural integrada)
**Estado de trabalho da trilha Mega Drive:** `feat/md08-real-rtp-graphics@690001a` + registro documental local pendente (2026-12-20); implementação em `30dadc4`, base MD07 `b604809`, remoto observado em `3b47d3b`. Push foi bloqueado por ausência de Username/credencial Git HTTPS. Locks `megadrive` e `shared-architecture` mantidos até a publicação documental e o readback finais.

## Prioridades e estado verificável

| Prioridade | Etapa | Estado auditado | Objetivo e gate de saída |
| --- | --- | --- | --- |
| P0 | Auditoria arquitetural | `DONE` — inventário, ADR 0029 e verificações passaram | Mapa de módulos, contratos, dependências, ADRs, divergências e evidência publicados. |
| P0 | Continuidade multiagente | `DONE` — AGENTS, padrão, checkpoint e CI publicados | `AGENTS.md`, padrão, checkpoint e CI permitem retomar por checkout/contratos/evidência sem histórico de modelo. |
| P0 | MD08.00-A / MD08.02 / MD08.05 / MD08.07 | `IN_PROGRESS` — Project Core/IR tipada e consumida pelo exporter; assets reais e batalha QA 1×3 executados. Testes Rust/C, duas builds limpas idênticas, áudio real e SRAM cold boot passaram. A matriz real de formações, efeitos/animações simultâneas e medição direta de scanline continua aberta. | Fechar matriz de formações/autoria/efeitos em runtime, validar limites por scanline e diálogos/NPCs; manter as capturas e builds ligadas à mesma ROM candidata e só então reavaliar o gate global. |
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
- A ROM final foi refeita em duas builds limpas idênticas (`262144` bytes; SHA-256 `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380`, sem `-DQA_AUTODEMO`). `cargo fmt`, Clippy, testes do workspace, `make test`, captura Pulse real e teste SRAM cold boot passaram. Consulte [build-info MD08](../sgd-maker-md08-graphics-fix-build-info.md) para hashes e comandos.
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


Push MD08: commit local `30dadc4319ea32bb46c9f7cc1d8e6450a745226f`; push recusado por ausência de credencial GitHub não interativa, `gh` indisponível e conector anteriormente 403. Remoto permaneceu em `3b47d3b236328f44c7a44b154a3bb81d19deb82d`; sem PR/CI remota.
