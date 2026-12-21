# Roadmap consolidado — SGD Maker

**Atualização arquitetural:** 2026-12-20
**Baseline da trilha AI Studio:** `main@fcc2a37` (P0 arquitetural integrada)
**Baseline da trilha Mega Drive:** `feat/md08-real-rtp-graphics@3b47d3b` (confirmada contra origin em 2026-12-20; lock exclusivo ativo nesta continuação).

## Prioridades e estado verificável

| Prioridade | Etapa | Estado auditado | Objetivo e gate de saída |
| --- | --- | --- | --- |
| P0 | Auditoria arquitetural | `DONE` — inventário, ADR 0029 e verificações passaram | Mapa de módulos, contratos, dependências, ADRs, divergências e evidência publicados. |
| P0 | Continuidade multiagente | `DONE` — AGENTS, padrão, checkpoint e CI publicados | `AGENTS.md`, padrão, checkpoint e CI permitem retomar por checkout/contratos/evidência sem histórico de modelo. |
| P0 | MD08.00-A / MD08.02 | `IN_PROGRESS` — layout e contratos semânticos têm testes; alterações locais de Project Core/IR expõem membros e `battler_index`, e `md06_compile` consome a IR (checagem do binário passou). O delta compartilhado ainda não está integrado/revisado, e exportação de projeto completo/runtime multi-entidade com a ROM candidata atual não foi comprovada. | Coordenar/revisar o delta Project Core/IR; executar exportação reproduzível de projeto fonte completo e validar assets por entidade no runtime; vincular gates de gráficos, funcionalidade, áudio e builds à mesma candidata. |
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

## Retomada do contrato de formação — 2026-12-20

- `project_battle.rs` local foi corrigido e seus dois testes unitários passam; o módulo ainda não alimenta `md06_compile`.
- Clippy do crate `md-assets --all-targets` continua bloqueado por 14 warnings em `md06_compile.rs`; o `cargo fmt --check` do crate aponta formatação anterior nesses arquivos. A validação focada da lib passou. Nenhuma ROM ou sessão BlastEm nova foi produzida.
- O parsing complementar de XML dentro de `md-assets` não está de acordo com a fronteira do Engineering Standard. Dependência de saída: a Trilha A concluir/confirmar a API semântica do Project Core para membros de tropa e vínculos de animação. Estado e evidências: [checkpoint MD08](../latest-checkpoint-md08-gfx.md).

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
