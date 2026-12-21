# Diário de desenvolvimento

## 2026-12-21 — compilador declarativo de UI host — IN_PROGRESS

- Implementado `integrations/md-package/src/ui_compiler.rs` e CLI `sgdp_ui_compile`: o frontend host lê um documento JSON com versão, identidade/revisão, cenas, estilos, bindings, strings e componentes; emite Manifest + `STYL`/`BIND`/`STRS` + múltiplas seções `PRES` v1/v2. JSON é entrada de compilação no host; não é incorporado ao SGDP nem analisado pelo runtime.
- A entrada rejeita versões de documento futuras, enums desconhecidos, IDs/campos inválidos, campos extras e referências dangling. A CLI usa `create_new` para não substituir um artefato existente. O mesmo fixture de duas cenas foi aberto pelo consumidor C host e validou referências e versão.
- `cargo fmt --manifest-path integrations/md-package/Cargo.toml -- --check` — passou; `CARGO_TARGET_DIR=/tmp/sgd-maker-md08-ui-target-20261221 cargo test --manifest-path integrations/md-package/Cargo.toml` — 15/15; `CARGO_TARGET_DIR=/tmp/sgd-maker-md08-ui-target-20261221 cargo clippy --manifest-path integrations/md-package/Cargo.toml --all-targets -- -D warnings` — passou; `CARGO_TARGET_DIR=/tmp/sgd-maker-md08-ui-target-20261221 integrations/md-package/scripts/check-rust-c.sh` — passou, incluindo Rust, C11 estrito, golden original, duas compilações UI de 394 bytes idênticas ao golden SHA-256 `4bdc08a64f171a65e1c02ecf07ed88e71997a84796cd3db85bbf39dcfdbbd301`, validação pelo C, proteção contra overwrite, máximas seções e exportações Project Core repetidas.
- `python3 scripts/verify_architecture_contracts.py` e `git diff --check` passaram. Commit `14fa5ab940f00d025cdf432d7de8de864938fb08` publicado e confirmado em `origin/codex/md08-aot-runtime-audit`. CI remota `Mega Drive Package CI`, run `50708668894` (evento push), terminou `success`; job `package` aprovou formatação, provisionamento liblcf via cache e validação Rust/C. Não é CI de SGDK/runtime.
- Golden UI adicionado em `integrations/md-package/testdata/ui-presentation-v1.sgp` (394 bytes, SHA-256 `4bdc08a64f171a65e1c02ecf07ed88e71997a84796cd3db85bbf39dcfdbbd301`); o script compara o compile com o golden e com uma segunda saída. Commit `ff2cdf1dce78e7b3bfc58c6e03c5724bb10fce1b` publicado. CI `Mega Drive Package CI` run `50709199070` concluiu `success`; job `package` aprovou `Check package formatting` e `Validate Rust and C package contract`.
- A tentativa de abrir PR draft para `codex/md08-aot-runtime-audit` retornou 403 `Resource not accessible by integration`. A branch permanece publicada e as duas CI de pacote passaram, mas não há PR; `gh` CLI não está instalado neste host. Nenhuma configuração persistente foi alterada nem credencial local consultada.
- **Limite:** esse frontend compila uma descrição declarativa independente; não é derivado da Semantic IR ou dos dados do projeto RPG Maker, não está conectado a `md06_compile` e não executa no runtime SGDK. Não declara a UI final nem homologa layout/renderização.
- `CARGO_TARGET_DIR` foi direcionado a `/tmp/sgd-maker-md08-ui-target-20261221`; o `integrations/md-package/target/` não rastreado preexistente ficou intocado. `megadrive` permaneceu com seu titular; os locks desta sessão são `aot-runtime` + `shared-architecture`.

## 2026-12-21 — AOT MD08 por fatias DAG — IN_PROGRESS

- O scheduler `docs/task-graph.json` na branch isolada `codex/dag-scheduling` mostra MD08 e parser em `WAITING_LOCK` por holder ativo de `megadrive`; R10.12 segue `REVIEW_REQUIRED` por worktree dirty preexistente; dependentes ficam `WAITING_DEPENDENCY`. Isso não bloqueia o goal MD08.12 inteiro: auditoria e contratos host podem avançar sem alterar recursos da faixa ativa.
- Adquirido bundle `aot-runtime` + `shared-architecture` para atualizar a auditoria/checkpoint nesta worktree `codex/md08-aot-runtime-audit`. `megadrive` permaneceu com o holder existente. Como esta branch ainda tem cliente antigo de locks, a aquisição foi feita com o `hold-bundle` atualizado da worktree DAG.
- A auditoria agora explicita fatias independentes, limites de arquivo/contrato, dependências e gates para host package, Semantic IR, prova vertical com duas fixtures e matriz multiplataforma. `Presentation IR`, `Target IR` completa, UI gerada da IR e consumo SGDK permanecem gaps; pacote host existente continua protótipo.
- `RPG_RT.edb`, `integrations/md-package/target/`, worktrees MD08, R10.12 e Trilha A preservados. Não houve edição de runtime ou implementação compartilhada nesta retomada.
- `git diff --check`: passou; diff dos três arquivos revisado. Nenhum teste Rust/C nem build SGDK foi executado porque não houve alteração de código neste incremento.
- Uma tentativa de adicionar esta fatia ao DAG da branch de política foi revertida: `IN_PROGRESS` requer metadata de holder que corresponda ao `goal_id` da tarefa. O scheduler corretamente rejeitou a combinação atual; não foi forjado estado de lock. A auditoria permanece rastreada no checkpoint próprio.
- Commit local e liberação dos locks adquiridos são o próximo gate operacional; integração remota não foi tentada nesta etapa.

## 2026-12-20 — Auditoria MD08 AOT orientada por dados — IN_PROGRESS

- **CI dedicada do pacote:** `.github/workflows/md-package.yml` executa em push/PR quando mudam `md-package`, Project Core ou a fixture mínima; roda fmt do manifest independente, instala/cacheia liblcf 0.8.1 e chama `check-rust-c.sh` (Rust tests, Clippy, C11 e exports determinísticos), com os paths do converter/loader. `verify_architecture_contracts.py` exige esse workflow e as três watch paths. A primeira execução remota `50700852263` falhou no export porque o job não tinha `lcf2xml` e o Project Core omitiu `initial_party.source`; o log confirmou que a falha ocorreu após fmt e após 12 testes Rust/Clippy/C básicos passarem. A correção adiciona a mesma instalação/cache de liblcf da CI raiz. Sintaxe local YAML, verificador e check local passaram antes desta correção; é necessário executar novamente e aguardar a nova CI.
- **Revalidação da correção CI:** após provisionar `liblcf-0.8.1` e exportar `PATH`/`LD_LIBRARY_PATH`, o fmt do pacote, parser YAML, verificador arquitetural (agora checa o provisionamento de liblcf) e `check-rust-c.sh` passaram localmente; a exportação da fixture real produziu dois SGDP idênticos de 18.860 bytes e o leitor C validou `PTY1`. Novo resultado remoto ainda pendente do próximo push.
- **CI remota corrigida:** run GitHub Actions `50701145123` (`Mega Drive Package CI`, evento `push` no commit `52f1e8204a9d7b6f3ff5e0c5ad6737df16257fcc`) terminou `success`. O run anterior `50700852263` ficou `failure` por ausência de `lcf2xml`; a instalação/cache liblcf corrigiu o ambiente. O resultado cobre apenas o contrato host Rust/C, não runtime SGDK/ROM.

- **Continuidade Trilha B — semântica de party inicial e pacote `PTY1`:** Project Core interpreta `<System><party>` e distingue campo ausente (`default_actor_one`, ID 1) de lista presente vazia (`database_system`, lista vazia); IDs inválidos e referências a atores inexistentes geram diagnósticos de erro. `project_inspect` publica este valor sem expor a tabela completa de atores. SGDP adiciona `PTY1` schema 1 com source, reserved byte e lista de IDs `u32` BE; Rust e C validam tamanho, source, IDs e regra do default. Exportador consome o resultado sem reimplementar parsing e recusa diagnósticos semânticos de party.
- **Verificações deste incremento:** `cargo test -p sgd-maker-project-core` — 196 passed, 0 failed, 5 ignored; `integrations/md-package/scripts/check-rust-c.sh` — 12 testes Rust, clippy do pacote, C11 estrito, consumidor lendo snapshot Project Core, duas exportações byte a byte idênticas (18.860 bytes na fixture CI); passou. O script agora usa `fixtures/ci/minimal-lcf`, pois a antiga fixture sintética `RPG_RT.ldb` de dois bytes não poderia fornecer semântica de party. Teste isolado da crate `md-package` também havia passado (12/12). Ainda pendentes gates do workspace raiz após a alteração compartilhada, fmt/clippy/workspace, build SGDK, integração `md-ir`, execução ROM e homologação gráfica/funcional da MD08.
- **Limites/gates:** `PTY1` é payload host side e não foi consumido pelo runtime SGDK; `Presentation IR`, `Target IR` completa e Semantic IR serializada continuam não comprovadas. Não atualizei a worktree MD08 dirty nem a Trilha A; semântica de party ainda precisa ser integrada ao `IrDocument` em mudança coordenada. Nenhuma evidência antiga de ROM foi reutilizada.
- **Gate raiz:** `cargo clippy --workspace --all-targets -- -D warnings` passou; `cargo fmt --all -- --check`, `python3 scripts/verify_architecture_contracts.py` e `git diff --check` passaram. `cargo test --workspace` falhou em 3 testes do MCP com `editor_open` (`apply_process_interruptions_recover_through_mcp_without_replay`, `undo_worker_rejects_external_project_edit_without_touching_applied_transaction`, `undo_process_interruptions_recover_through_mcp_without_replay`); 84 testes MCP passaram e 1 foi ignorado antes da falha do binário. Inspeção read-only de processos encontrou `./RPG_RT.exe` PID `2069991`, compatível com o guard de Test Play. Não foi encerrado para preservar a sessão em andamento. Gate global fica `BLOCKED` por runtime externo ativo; não foi feita repetição dos testes.
- Commit `09854a85d98a970045c484bd26fe6bcb09bd1ab3` foi publicado em `origin/codex/md08-aot-runtime-audit` e confirmado com `git ls-remote`; nenhuma CI remota ou PR foi iniciada nesta continuação.
- **Revalidação do gate raiz:** após a sessão `RPG_RT.exe` terminar, `cargo test --workspace` foi executado novamente e passou: 394 passed, 0 failed, 7 ignored (CLI 10, Bridge 3, MCP 87+1 ignored, Narrative 30+1 ignored, Project Core 196+5 ignored, Transaction Store 68). As três falhas `editor_open` anteriores foram ambientais e não reproduziram sem o processo. A worktree MD08 segue dirty e uma sessão BlastEm está ativa; ela foi preservada. Commit `3c5f33990acf4fa7835b71d64d4900efaba6a21f` contém esta resolução do checkpoint e está confirmado no remoto.
- **Negativos C de `PTY1`:** o consumidor SGDP agora testa source desconhecida, byte reservado não zero, ID zero, default Actor 1 incompatível e acesso fora do count, além de aceitar party explícita vazia. `integrations/md-package/scripts/check-rust-c.sh` voltou a passar com 12 testes Rust, Clippy, compilação C11 estrita, exportações repetidas idênticas e os negativos C.
- Commit `24bb91c32d3e03d6625f237206d3f1047ef46908` foi publicado e confirmado em `origin/codex/md08-aot-runtime-audit` por `git ls-remote`.

- `PRES` agora distingue schemas v1 (`Window`, `Text`, `Sprite`, `Gauge`, `List`) e v2 (`Cursor`, `Portrait`, `Menu`, `Dialogue`, `Indicator`, `Animation`), evitando ampliar silenciosamente o enum fechado v1. Rust e C validam versões e tipos; o fixture usa uma cena de cada versão e exercita 11 tipos v2. Fmt/Clippy, 10 testes Rust e C11 producer→consumer passaram; golden de 707 bytes SHA-256 `9b6b494ab21096ba71819cea4b233ad43052a0c7db38d73b3cd75931816188b3`. A evidência é host-side e não homologa renderer SGDK.
- Estendido o payload host `PRES` v1 com tabelas `STYL`, `BIND` e `STRS`. Rust e C validam ordem/IDs, UTF-8, combinações de source/field e referências de estilo/binding/conteúdo entre seções. Fixture Rust traz duas cenas e bindings válidos; o consumidor C compartilha o decoder e rejeita referências dangling, campo de binding inválido e UTF-8 inválido. Isso não é geração da Semantic IR nem desenho/execução SGDK.
- Verificações do incremento: `cargo fmt --manifest-path integrations/md-package/Cargo.toml`; `cargo clippy --manifest-path integrations/md-package/Cargo.toml --all-targets -- -D warnings`; `cargo test --manifest-path integrations/md-package/Cargo.toml` (7 testes Rust); `integrations/md-package/scripts/check-rust-c.sh` (Rust, C11 estrito, fixture golden, dois descriptors lidos pelo C, negativos de envelope e exportações repetidas); todas passaram. O fixture binário `package-v1.sgp` foi regenerado pelo produtor Rust.

- Criada a worktree isolada `codex/md08-aot-runtime-audit` em `main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`; o checkout principal e `RPG_RT.edb` foram preservados. A sessão MD08 continuava com lock `megadrive` ativo; seus arquivos foram lidos sem alteração.
- Registrada a auditoria em `docs/MD08_AOT_DATA_DRIVEN_AUDIT.md`: Project Core/IR já existem; `md06_compile` agrega assets/mapas/eventos/batalha num header C e relatório, enquanto `md07_compile` continua separado. O branch `codex/md08-aot-runtime-audit` acrescenta protótipo de pacote versionado em `integrations/md-package` (encoder Rust, reader C host e CLI `sgdp_export` conectado ao Project Core). O CLI exporta `project_inspect` em `PINF`, listas paginadas de mapas/atores/catálogos em `CATL` e proveniência em `MANF`; JSON do Core ainda não é Semantic IR binária estável/versionada e não integra `md06_compile` ou SGDK. O `md06_compile` ainda contém seleção fixa de assets e constrói mapa/evento/batalha de demo; Presentation/Target IR seguem não implementadas. Também há leitores LCF em `md-ir` e `md-map`.
- Na primeira versão do pacote, `integrations/md-package/scripts/check-rust-c.sh` passou com 5 testes Rust e consumidores C11 lendo Manifest/PINF/CATL. Naquele ponto da evolução, o golden de 387 bytes representava apenas `PRES` v1 (`f1d41954402c276de926784fe43e4abb00cfaf2bf8a828bc53b12f206d48c5c6`); foi substituído pelos incrementos versionados v1/v2 e tabelas de referências descritos acima. O CLI também recusa destino dentro da origem, symlink e caminhos de saída equivalentes. Nenhuma dessas provas executa SGDK, BlastEm ou hardware.
- Gates do crate: `cargo fmt --manifest-path integrations/md-package/Cargo.toml -- --check`; `cargo clippy --manifest-path integrations/md-package/Cargo.toml --all-targets -- -D warnings`; `integrations/md-package/scripts/check-rust-c.sh`; `python3 scripts/verify_architecture_contracts.py`; `git diff --check` — passaram. O C foi compilado com host `cc -std=c11 -Wall -Wextra -Werror -pedantic`, não com toolchain SGDK.
- Reconciliado o roadmap: iniciativa proposta como `MD08.12`, após os IDs MD08.01–MD08.11 registrados no checkpoint da Trilha B. Gate de saída exige duas fixtures distintas, mesmo compilador/runtime sem edição manual de C, pacote validado por produtor Rust/consumidor C e alteração de dado visível na execução.
- Continuação: `sgdp_export` foi ligado ao Project Core; pacote contém MANF com identidade/revisão reais, PINF com `project_inspect` e CATL com listas paginadas do Core. A fixture LCF descartável foi exportada duas vezes com bytes idênticos e validada pelo leitor C. Esse snapshot ainda não compila Semantic IR de gameplay e não foi lido pelo runtime SGDK. Nenhum build SGDK, Test Play, medidas de hardware ou gates de áudio foram executados; prova vertical permanece pendente.
- Revalidação do gate de integração: nesta base `main@fcc2a37`, `integrations/md-ir/Cargo.toml` não existe; a crate fica na worktree MD08 independente. Uma tentativa local de dependency `path` falhou no `cargo metadata` antes de alterar comportamento, e foi desfeita. A substituição de PINF/CATL pela Semantic IR depende de integração deliberada dos workspaces e CI conjunta; nenhum arquivo preexistente do pacote foi removido. Lock compartilhado `shared-architecture` adquirido para a revisão.
- Incremento persistido em `90ec214` (protótipo Rust/C) e `63b6055` (checkpoint). Push do branch `codex/md08-aot-runtime-audit` tentou `git push -u origin codex/md08-aot-runtime-audit` e falhou: `could not read Username for 'https://github.com': No such device or address`; `gh` não está instalado. A tentativa HTTPS não publicou; a publicação foi concluída depois por SSH e os commits seguintes foram confirmados em `origin` por `git ls-remote`. Nenhuma PR ou CI remota foi observada para esta branch.

## 2026-12-20 — P0 Auditoria arquitetural e continuidade multiagente — DONE

- Auditoria executada em worktree limpa `codex/p0-architecture-continuity`, baseline `644ca10`. As alterações locais R10.12/QA do checkout principal foram preservadas; a worktree MD08 permaneceu sem edição enquanto o lock `megadrive` estava ocupado.
- O workspace raiz tem seis crates e dependências direcionais, com `project-core` sem dependências locais. Os crates `md-ir`, `md-gfx`, `md-map`, `md-event`, `md-battle`, `md-assets` e `md-audio` continuam em workspaces isolados e fora da CI raiz. A auditoria encontrou leitores de eventos LCF em `md-ir` e `md-map`, APIs MD que retornam `Result<_, String>` ao lado de erros tipados e ausência de um contrato integrado comum de backend/runtime. Esses pontos foram registrados como gates incrementais, sem refatoração ampla.
- O Git não associa commits a agentes: os commits observados usam a mesma identidade. O branch MD08 avançou remotamente a `0a2b0e2`; suas alterações locais de documentação e lock ativo foram preservados. A pesquisa GitHub não encontrou PRs.
- Publicados `docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md` e ADR 0029; `AGENTS.md` referencia as regras e o CI chama `scripts/verify_architecture_contracts.py`.
- Verificações executadas: `cargo fmt --all -- --check` (passou); `cargo clippy --workspace --all-targets -- -D warnings` (passou); `CARGO_TARGET_DIR=/tmp/sgd-maker-p0-target python3 scripts/cargo_test_summary.py` (392 aprovados, 0 falhas, 7 ignorados); `python3 -m unittest discover -s scripts -p 'test_*.py' -v` (47 aprovados); `python3 scripts/verify_architecture_contracts.py` (passou); auditoria `minimal-lcf` (568 valores, 0 divergências, hashes inalterados); `verify_lcf_unknown_roundtrip.py` (fixture técnica passou, mas liblcf descartou os dois chunks unknown ao converter, como o teste documenta); `git diff --check` (passou).
- Não executados nesta P0: testes dos workspaces MD, Editor, `RPG_RT.exe`, emuladores ou hardware. A trilha MD08 conservou lock e gates próprios; P1–P3 continuam condicionadas à matriz do roadmap.

## 2026-12-18 — R10.09.5 (`database.attribute.create` — Atributos `0x11`, ADR 0025, plugin `0.3.48`) — PASS

- **R10.09.5.01 (`ADR 0025` — Auditoria LCF `0x11`):**
  - Schema `Attributes` (`0x11`) auditado via `lcf_audit_schema.tsv`, `lcf2xml` (17 atributos na fixture QA) e hex dump real (`Sword` `#1`, `Fire` `#5`), documentado em `docs/adr/0025-database-attribute-creation.md` (`0x01` `name`, `0x02` `type` `0=physical/1=magical`, `0x0b..0x0f` `a_rate..e_rate` com defaults omitidos comprovados `300/200/100/50/0` e faixa `0..=1000`).
- **R10.09.5.02–R10.09.5.04 (Core, Codec, Inspect, Transaction Store, MCP, Schemas e Plugin `0.3.48`):**
  - Implementados `crates/project-core/src/lcf_lossless/database/attribute.rs` (`NewDatabaseAttribute`, `append_database_attribute`, `database_attribute_record_count`), `crates/project-core/src/change_set/database/attribute.rs` (`CreateAttributeOperation` com desserialização `"physical"`/`"magical"` e `0`/`1`, validação multi-erro centralizada), `AttributeInfo` em `crates/project-core/src/inspect.rs`, extensão opcional `attribute_effects` (`0x2b`/`0x2c`) em `database.skill.create`, `crates/transaction-store/src/recompute.rs` e `crates/mcp-server/src/handlers/database/attribute.rs`.
  - Atualizados `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`, `plugin.json` (`0.3.48`), `crates/mcp-server/src/main.rs` (`0.3.48`) e allowlist de `AGENTS.md` (`database.attribute.create`).
- **R10.09.5.05–R10.09.5.07 (Homologação Transacional e Runtime `RPG_RT.exe`):**
  - Atributo físico (`PiercingQA #18`, `tx-085cf8bce6be48c49ba424ad`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:2b93463d...1988d5a`, `restored = before`.
  - Atributo mágico (`ArcaneQA #18`, `tx-45d15192173de8e0e22c2dfa`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:492cf48c...c317efa`, `restored = before`.
  - Integração cruzada (`CROSS_ATTR_TXS`: `tx-5185379f30d6c454e7e13917`, `tx-db1cd070e608f7b2c793b814`, `tx-e13137de7da0997d8f65c6c8`, `tx-850f2b39157f4e78dc2fbeae`, `tx-117d1cec8663d2f5295bc3b0`): `PiercingQA #18` + `ArcaneQA #19` + `Skill #135 ArcaneBolt` (`attribute_effects: [19]`) + `Weapon #85 PiercingLance` (`attribute_ids: [18]`) + `Accessory #86 ArcaneWard` (`attribute_ids: [19]`, `applied = sha256:557d5191...eeffc81`), com `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`. No `RPG_RT.exe`, `PiercingLance` eliminou `2` Slimes (`3 -> 1`) em combate (`03_piercing_weapon.png`).
- **R10.09.5.08 (CI Fixture, Auditor Semântico e Matriz de Testes):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com chunk sintético `0x11` (`Slash #1`, `Arcane #2`); `scripts/qa_lcf_semantics.py` (`xml_attribute`, `expected_attributes`) e `scripts/test_qa_lcf_semantics.py` (`test_attribute_semantics_and_negative_mismatches`) atualizados; cobertura ampliada em `lcf_lossless/mod.rs`, `transaction-store/src/lib.rs` e `scripts/test_state_schemas.py` (`AttributeSchemaTests`).

## 2026-12-18 — R10.09.5.00 (Fechamento Definitivo de R10.08-C/D e R10.09) — PASS

- **Fechamento da Homologação Funcional de `State` (`R10.09.07`):**
  - **`Skill -> Bleed #11` em combate real (`RPG_RT.exe`):** extensão opcional `state_effects` em `database.skill.create` (`NewDatabaseSkill`, `CreateSkill`, `recompute.rs`, schemas). Cadeia transacional (`tx-5f70218d11025a587e357dcc`, `tx-4aa064d40e73b78d2e64a932`, `tx-f7ec8b5da1c4f006a75b623d`): `State #11 Bleed` + `Skill #135 Bleed Slash` (`state_effects: [11]`, `lcf2xml` `'F F F F F F F F F F T'`) + `Accessory #85 Bleed Ward` (`applied = sha256:59a4b4e7...c456208`), `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`.
  - **Resistência efetiva de `Bleed Ward #85` (controle sem vs. com em combate real):** controle sem `Bleed Ward` (`02_ctrl_bleed_active.png`) aplicando `Bleed Slash` em `Brian` resultou em estado `Bleed` ativo (sprite ajoelhado com partículas); tratamento com `Bleed Ward #85` (`04_ward_resisted.png`) bloqueou integralmente a aplicação de `Bleed` (`Brian` permaneceu em posição normal).
  - **Decomposição matemática de HP (`Bleed #11` e `Focus #12`):** `Troop #1` possui `3x Slime (ATK=26)` + `2x Sylph (ATK=33)`. Em `Bleed #11` (`DEF 59 -> 29` por `affect_defense`), os inimigos causaram `-34 HP` combinado na rodada + `-15 HP` fixo (`hp_change_type=0, hp_change_val=15`) = `-49 HP` (`514 -> 465`). Em `Focus #12` (`DEF=59` intacta, dano recebido `~6 HP`), dois ticks de regeneração (`+20 HP x 2 = +40 HP`) menos `~6 HP` de dano = `+34 HP` (`414 -> 448`).
- **Encerramento das 4 Pendências Anteriores (`R10.08-C/D`):**
  - **`Book -> Shock` / `FieldSpark` MP delta:** `Shock` (`Skill #7`) possui `sp_cost=0` (`43 -> 43`, delta `0` eliminando Slime `3 -> 2` em `06_book_after_shock.png`); `TomeField #85 -> FieldSpark #135` (`sp_cost=6`) consumiu `MP 43 -> 37 (-6)` em `07_book_after_spark_mp.png`.
  - **`Material` nos limites nativos (`LimitTonic #85` x20, `+500 HP / +50 ATK`):** `Save01.lsd` persistiu `hp_mod=9999` e `attack_mod=999` e a tela `Status` (`08_material_limits_status.png`) exibiu `HP 514/9999` e `ATK 999` clampados nos tetos nativos.
  - **`Prevent Critical` (`CritGuard #85`):** amostragem em 20 frames de `Auto-Battle` (`Slime ATK=50, critical_hit_chance=1`): controle sem item (`3` ataques, `1` crítico observado do Slime com `-11 HP` `508 -> 497`) vs. com `CritGuard` (`2` ataques observados, `0` críticos).
  - **`Raise Evasion` (`EvasionRing #86`):** amostragem em 20 frames de `Auto-Battle`: controle sem item (`3` ataques sofridos, `3` acertos, `0` erros, `-21 HP` `514 -> 493`) vs. com `EvasionRing` (`2` acertos observados, `-12 HP` `514 -> 502`, mantendo `502` nos frames finais).
- **Matriz de Cobertura de `State` (6 camadas):** testes ampliados em `change_set/database/state.rs` (encoding estrito em nome e 5 mensagens), `lcf_lossless/mod.rs` (roundtrip 42 campos + chunks desconhecidos), `mcp-server/src/main.rs` (payload inválido, `project_id` divergente, refs), `transaction-store/src/lib.rs` (recompute, staging desatualizado, recovery, undo), `scripts/test_state_schemas.py` (`jsonschema` positivo/negativo) e `scripts/test_qa_helper.py` (preflight de disco e limpeza segura). Rust `374 passed; 0 failed; 7 ignored`; Python `30 passed`.

## 2026-12-18 — R10.09 (`database.state.create` — Estados/Condições `0x12`, Etapa 0 `R10.09.00`, plugin `0.3.47`) — PASS (Definitivo pós-`R10.09.5.00`)

- **Etapa 0 (`R10.09.00` — Reconciliação de CI, auditoria semântica e preflight de disco):**
  - Reconciliação nominal do CI `50320892040` no baseline `b65a589` (6 crates do workspace): `sgd-maker` (`10 passed`), `sgd-maker-bridge` (`3 passed`), `sgd-maker-mcp` (`83 passed, 1 ignored`), `sgd-maker-narrative-memory` (`30 passed, 1 ignored`), `sgd-maker-project-core` (`179 passed, 5 ignored`), `sgd-maker-transaction-store` (`63 passed`) — total `368 passed; 0 failed; 7 ignored`. Adicionado `scripts/cargo_test_summary.py` para sumarização estruturada por crate.
  - Diagnóstico de saída dos scripts Python no encerramento da `R10.08-D`: `unittest` retornou `0` (`Ran 25 tests`); o código de saída distinto ocorreu em execução ad-hoc de inspeção durante a sessão anterior e não nos gates oficiais.
  - Auditoria de diff `git show b65a589 -- scripts/qa_lcf_semantics.py`: confirmou adição restrita aos campos `switch_id`, `occasion_field` e `occasion_battle` em `xml_item`, sem enfraquecimento de verificações anteriores.
  - Esclarecimento técnico `R10.08-D.04`: `Element Guard` validou redução de dano elemental por `attribute_set` (`-19` -> `-9`), não constituindo flag booleana isolada de equipamento.
  - Preflight de disco e limpeza segura em `scripts/qa_helper.py` (`DiskSpaceError`, `estimate_qa_workspace_bytes`, `ensure_sufficient_disk_space`, `has_pending_or_active_transactions`, `cleanup_completed_disposable_qa_dirs` preservando evidências) + `2` testes negativos em `scripts/test_qa_helper.py`.
- **R10.09.01–R10.09.04 (`ADR 0024`, núcleo `State` `0x12`, transacionalidade, MCP e plugin `0.3.47`):**
  - Auditoria do schema `States` (`0x12`) via `dstates.htm` (`rpg2003.chm`), `lcf_audit_schema.tsv`, `lcf2xml` e dumps hexadecimais -> `docs/adr/0024-database-state-creation.md`.
  - Implementação vertical em `crates/project-core/src/lcf_lossless/database/state.rs` (`NewDatabaseState`, `append_database_state`, `database_state_record_count`), `crates/project-core/src/change_set/database/state.rs` (`CreateStateOperation`, `validate_state_creation`, `validate_state_creation_linkage`), `crates/project-core/src/inspect.rs` (`StateInfo` com 42 campos), `crates/transaction-store/src/recompute.rs` e `crates/mcp-server` (`handlers/database/state.rs`, `tools/proposal.rs`, `tools/changeset.rs`).
  - Atualização de `plugins/sgd-maker-ai-studio/` (`proposal-v1.schema.json` com `"required": ["kind"]`, `changeset-v1.schema.json`, `SKILL.md`, `plugin.json` `0.3.47`), `crates/mcp-server/src/main.rs` (`0.3.47`) e allowlist de `AGENTS.md` (`database.state.create`).
- **R10.09.05–R10.09.07 (Ciclos transacionais QA, runtime `RPG_RT.exe` e integração cruzada):**
  - Estado prejudicial (`Bleed #11`, `tx-e1ab8694c9d6dad1106d8620`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:35af663a...80f3...`, `restored = before`. No `RPG_RT.exe`: Status exibe `State: Bleed` em vermelho (`color: 5`) com `DEF 59 -> 29 (-30)`; no Turn 1 de batalha reduz HP/MP (`514 -> 465`, `45 -> 43`) com animação de estado.
  - Estado benéfico (`Focus #12`, `tx-18828e507b6a9acc8c4a434f`): `before = sha256:f5a4d9cc...30885cde`, `after = sha256:2905e495...24a59`, `restored = before`. No `RPG_RT.exe`: Status exibe `State: Focus` com `ATK 69 -> 138 (+69, 2x)`; no Turn 1 de batalha regenera HP (`414 -> 448`).
  - Integração cruzada (`CROSS_TXS`: `tx-dfb8981e3506fe693d51fb5e`, `tx-b948f8ed97d2c4d639c0cad4`, `tx-c8a1e83e3760a15d508f1887`, `tx-e77546a1df46ddcfda87d128`): criação combinada de `Bleed #11` + `Focus #12` + `Medicine #85 Bandage` (cura `Bleed -> Normal`, `DEF 29 -> 59` validado em `RPG_RT.exe`) + `Accessory #86 Bleed Ward` (`applied = sha256:4ccc2261...f207e`) com `recover` + `undo` reverso restaurando `sha256:f5a4d9cc...30885cde`.
- **R10.09.08 (CI fixture, auditoria semântica de `States` e testes negativos):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com chunk sintético `0x12` (`State #1 Death`, `State #2 Bleed`, `State #3 Focus`).
  - `scripts/qa_lcf_semantics.py` (`xml_state` + `expected_states`) e `scripts/test_qa_lcf_semantics.py` (`test_state_semantics_and_negative_mismatches`) validados com `0` divergências em `fixtures/ci/minimal-lcf` (`inspected_states: 3`, `475` valores comparados) e na fixture QA local (`inspected_states: 10`, `5017` valores comparados).

## 2026-12-18 — R10.08-D (`Special` `type = 9`, `Switch` `type = 10`, fechamento de 12 gates runtime e coexistência `0..=10`) — PASS

- **R10.08-D.00 & D.01 (lock `fcntl.flock`, allowlist e auditoria LCF):**
  - `scripts/session_lock.py` endurecido contra TOCTOU com `fcntl.flock` + gravação atômica (`mkstemp` + `fsync` + `os.replace`) e `3` testes multiprocesso/SIGKILL em `scripts/test_session_lock.py`.
  - Allowlist de `AGENTS.md` atualizada com `database.item.create` e `Adendo R10.08-D.01` registrado em `docs/adr/0023-database-item-creation.md` (`Special` `type = 9`, `Switch` `type = 10`).
- **R10.08-D.02 (`Special`, `item_type: "special"`, `type = 9`):**
  - Implementação vertical (`lcf_lossless/database/item.rs`, `change_set/database/item.rs`, `change_set/mod.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`) + testes positivos/negativos/borda.
  - Ciclo transacional QA (`tx-a467e5e28dfa3607837eff00`): `Scroll of Shock` (`ID 85`, `skill_id: 7`, `uses: 1`, `using_message: 1`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="9"`, `skill_id="7"`.
  - Homologação runtime `RPG_RT.exe`: executou `Shock` em combate (eliminando 3 Slimes) e consumiu estoque `2 -> 1 (-1)` em `Save01.lsd`.
- **R10.08-D.03 (`Switch`, `item_type: "switch"`, `type = 10`):**
  - Implementação vertical (`lcf_lossless/database/item.rs`, `project/refs.rs` com `"switches"`, `change_set/database/item.rs`, `change_set/mod.rs`, schemas e `SKILL.md`) + testes positivos/negativos/borda.
  - Ciclo transacional QA (`tx-b6924a07ffcbbfc04365b3ed`): `Signal Flare` (`ID 85`, `switch_id: 1`, `occasion_field: true`, `occasion_battle: false`), `before_sha256` = `restored_sha256`, `lcf2xml` `type="10"`, `switch_id="1"`.
  - Homologação runtime `RPG_RT.exe`: `Signal Flare` acionou `Switch #1` (`None/F -> T`) e consumiu `2 -> 1 (-1)` em `Save01.lsd`.
- **R10.08-D.04 (12 gates funcionais acumulados em runtime real `RPG_RT.exe`):**
  1. `Medicine` (`Antidote QA`) curando `Poison`: `states ['0','1',...] -> ['0','0',...]`, estoque `2 -> 1`.
  2. `Book -> Shock` em combate (`Tome of Shock`, `inv: None`, `skills: ['7', '37']`, eliminando Slime em combate) + consumo de MP de `Heal II` (`sp_cost: 6`) validado em `RPG_RT.exe`.
  3. Load real de `Save01.lsd` → `Save02.lsd` via `OpenLoadMenu` (`5001`) em `RPG_RT.exe`: `Book` manteve `skills: ['7']`; `Material` manteve `hp_mod=30, sp_mod=10, attack_mod=5, defense_mod=4, spirit_mod=3, agility_mod=2`.
  4. `Material` próximo aos limites nativos: teto `hp_mod 9400 -> 9900`, `attack_mod 920 -> 970`; piso `0 -> -500 / -50`.
  5. `Cursed` (`Cursed Ring`): `equipped ['17','0','55','0','85']` mantido após tentativa de desequipar no menu `Equip`.
  6. `Half SP Cost` (`Half MP Charm`): `Heal II` consumiu `SP 43 -> 37 (-6)` sem item vs `43 -> 40 (-3)` com item equipado.
  7. `Prevent Critical` (`Crit Guard`, Slime `critical_hit=T, crit_chance=1`): `HP 514 -> 486 (-28)` sem item vs `514 -> 512 (-2)` com item equipado.
  8. `Raise Evasion` (`Evasion Cloak`, 5 turnos): `HP 514 -> 496 (-18)` sem item vs `514 -> 502 (-12)` com item equipado.
  9. `No Terrain Damage` (`Float Boots`, `Damage Floor`): `HP 514 -> 510 (-4)` sem item vs `514 -> 514 (0)` com item equipado.
  10. `Element Guard` (`Fire Ward`, `attribute_ids: [5]` contra `Fire Breath`): `HP 514 -> 495 (-19)` sem item vs `514 -> 505 (-9)` com item equipado.
  11. `Special` (`Scroll of Shock`): execução de `Shock` + consumo `2 -> 1`.
  12. `Switch` (`Signal Flare`): `Switch #1 F -> T` + consumo `2 -> 1`.
- **R10.08-D.05 (coexistência integrada `0..=10`):**
  - 11 transações sequenciais (`IDs 85..=95`, tipos `0..=10`) verificadas via `lcf2xml` (`95` itens) e `11` `recover` + `undo` reversos restaurando `sha256:f5a4d9cc...30885cde`; `GateReport` `PASS`, `ZERO_RESIDUAL_PROCESSES`.
- **R10.08-D.06 (CI, plugin `0.3.46` e gates locais):**
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido para `710` bytes (`9` itens, incluindo `Special #8` e `Switch #9`), testes negativos em `scripts/test_qa_lcf_semantics.py`, plugin `0.3.46`, `qa_lcf_semantics.py` `pass` (`348` valores em `minimal-lcf` e `4596` valores na fixture QA local), `25` testes Python OK, `cargo fmt/clippy/test/build --release` OK.

## 2026-12-18 — Etapa 0 + R10.08-C (`Book` `type = 7` e `Material` `type = 8`) — PASS

- **Etapa 0 (reconciliação, lock de sessão e arquivo consolidado):**
  - Reconciliação das duas execuções da `R10.08-B2` (`47126c7`) registrada abaixo com notação `antes -> depois (delta esperado)` e publicação de `consolidated-checkpoint.md` em `archive/R10.08-B2` no Drive.
  - Lock exclusivo por trilha implementado em `scripts/session_lock.py` e `scripts/test_session_lock.py` (`2` testes OK), prevenindo sessões concorrentes na mesma trilha.
- **R10.08-C.01 (auditoria LCF de `Book` e `Material`):**
  - Auditoria em `ditems.htm` (`rpg2003.chm`), `lcf2xml` (`liblcf 0.8.1`) e `audit-lcf` nos itens `10..15` (`HP Up`..`Speed Up`) da `SGD Maker QA Fixture` registrada em `docs/adr/0023-database-item-creation.md` (`Adendo R10.08-C.01`).
- **R10.08-C.02 (`Book`, `item_type: "book"`, `type = 7`):**
  - Implementação em `lcf_lossless/database/item.rs`, validação multi-erro em `change_set/database/item.rs`, `summary` em `change_set/mod.rs` e `oneOf` em `proposal-v1.schema.json` / `changeset-v1.schema.json`.
  - Ciclo transacional QA (`tx-11ccd200faa72a9230add27b`): `Book` `ID 85` (`Tome of Shock`, `skill_id: 7`, `uses: 1`, `price: 250`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="7"`, `skill_id="7"`, `actor_set="T"`.
  - Homologação runtime `RPG_RT.exe` (Xephyr `:100`, cópia descartável `probe`): `Tome of Shock` `2 -> 1 (-1)` ensinou `Shock` ao `Brian` no menu `Skills`; segundo uso duplicado manteve `Owned 1 -> 1 (0, sem consumo)`; persistência comprovada em `Save01.lsd` via `lcf2xml --2k3` (`SaveActor #1 skills="7"`, `SaveInventory item_ids="85" item_counts="1"`), independente do `change_set_undo` do LDB.
- **R10.08-C.03 (`Material`, `item_type: "material"`, `type = 8`):**
  - Implementação em `lcf_lossless/database/item.rs`, `change_set/database/item.rs`, `change_set/mod.rs`, `inspect.rs` (`max_hp_points`, `max_sp_points`, `atk_points2..agi_points2`), `scripts/qa_lcf_semantics.py` e schemas `proposal-v1` / `changeset-v1`.
  - Ciclo transacional QA (`tx-bfef018192b8ea06c624b77d`): `Material` `ID 85` (`Vitality Tonic`, `max_hp_points: 30`, `max_sp_points: 10`, `atk_points2: 5`, `def_points2: 4`, `spi_points2: 3`, `agi_points2: 2`, `usable_actor_ids: [1]`), `before_sha256` = `restored_sha256` (`sha256:f5a4d9cc...30885cde`), `lcf2xml` `type="8"`.
  - Homologação runtime `RPG_RT.exe` (Xephyr `:100`, cópia descartável `probe`): consumo `1 -> 0 (-1)` e aumento permanente observado em `Status`: `MaxHP 514 -> 544 (+30)`, `MaxMP 43 -> 53 (+10)`, `ATK 69 -> 74 (+5)`, `DEF 59 -> 63 (+4)`, `INT 45 -> 48 (+3)`, `AGI 43 -> 45 (+2)` com equipamentos intactos (`Club`, `Leather Armor`); persistência comprovada em `Save01.lsd` (`hp_mod=30`, `sp_mod=10`, `attack_mod=5`, `defense_mod=4`, `spirit_mod=3`, `agility_mod=2`, `item_ids=""`).
- **R10.08-C.04 (testes, fixture CI, plugin `0.3.45` e gates locais):**
  - Testes unitários positivos, negativos e de borda (`-501..501` e `-51..51`) para `Book` e `Material`; expansão de `fixtures/ci/minimal-lcf/RPG_RT.ldb` (`605` bytes, `Skill #1` + `Book #6` + `Material #7`) e testes negativos em `scripts/test_qa_lcf_semantics.py`.
  - Plugin atualizado para `0.3.45` (`plugin.json`, `crates/mcp-server/src/main.rs` e `SKILL.md`).
  - Gates locais: `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets -- -D warnings` OK; `cargo test --workspace --quiet` (`10`, `3`, `83`, `30`, `175`, `63` passed, 0 failed); `cargo build --workspace --release` OK; `unittest discover -s scripts -p 'test_*.py' -v` (`23` passed); `verify_lcf_unknown_roundtrip.py` `pass`; `qa_lcf_semantics.py fixtures/ci/minimal-lcf` `pass` (`259` valores, `inspected_items: 7`, `mismatch_counts: {}`); `qa_lcf_semantics.py` fixture QA local `pass` (`4344` valores, `inspected_items: 84`, `mismatch_counts: {}`); `git diff --check` OK; `ZERO_RESIDUAL_PROCESSES`.

## 2026-12-17 — R10.08-B2: Fechamento de `Weapon` + `Shield`, `Armor`, `Helmet`, `Accessory` — PASS limitado às capacidades comprovadas

- **Reconciliação das duas execuções em `47126c7` (`checkpoint-session-01.md` e `checkpoint-session-02.md`):**
  - **B2.01 — Fechamento de `Weapon` (`R10.08-B1` -> `PASS` limitado):**
    - Execução 01 (`Runeblade` 1H, `tx-2cb77d100b0272b8286851b1`, `after_sha256: sha256:d478319319d3394f5b577450b9220372bb9576d5387b5fbe8ea085cf9abb0a2c`, `undo_verified: true`): Battle Test eliminando Slime de `3 -> 2 (-1)` inimigos; `Greatsword` 2H (`tx-deff9af96d356fc712351428`: `two_handed: true`, `ATK 64 -> 104 (+40)`, `AGI 43 -> 38 (-5)`, slot secundário bloqueado).
    - Execução 02 (`Runeblade` 1H, `tx-cafd35773c6b54c8c947b6e9`, `undo_verified: true`): tela `Equip` do `RPG_RT.exe` com `ATK 64 -> 88 (+24)`, `DEF 59 -> 56 (-3)`, `INT 45 -> 50 (+5)`, `AGI 43 -> 45 (+2)`; em combate real (`b201_battle_v3_7.png`), `Brian` executa ataque com `Runeblade` (animação padrão `animation_id: 1`) e consumo `MP 43 -> 39 (-4, sp_cost: 4)`.
  - **B2.02–B2.05 — Proteções (`Shield`, `Armor`, `Helmet`, `Accessory`):**
    - `ProtectiveSlot::{Shield, Armor, Helmet, Accessory}` em `crates/project-core/src/lcf_lossless/database/item.rs`, `ProtectiveEquipmentFields` + `ItemKindPayload` em `crates/project-core/src/change_set/database/item.rs`, flags defensivas em `inspect.rs` e plugin **`0.3.44`** (`proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`).
    - **B2.02 (`Shield`):** `Aegis Buckler` (`tx-55133f4dcd866b0f4a764525`: `DEF 59 -> 77 (+18)`, `INT 45 -> 49 (+4)`, `AGI 43 -> 41 (-2)` no Editor RM2K3) e `Iron Buckler` (`tx-5dd4d9469a69dde7cf8aaed7`: `DEF 59 -> 73 (+14)`, `AGI 43 -> 41 (-2)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.03 (`Armor`):** `Astral Plate` (`tx-369a76a048e70e8b9d24a0f6`: `DEF 59 -> 81 (+22)`, `INT 45 -> 55 (+10)`, `AGI 43 -> 39 (-4)`, `Element Guard` Sword/Spear no Editor RM2K3) e `Steel Plate` (`tx-ce155b0b4b7171a55f7e00e1`: `DEF 53 -> 75 (+22)`, `INT 45 -> 49 (+4)`, `AGI 43 -> 39 (-4)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.04 (`Helmet`):** `Sage Circlet` (`tx-96693b9c4d5c5d54f98fd6ac`: `DEF 59 -> 71 (+12)`, `INT 45 -> 60 (+15)`, `AGI 43 -> 46 (+3)` no Editor RM2K3) e `Iron Helm` (`tx-04fefb07368deb2b505261f8`: `DEF 59 -> 69 (+10)`, `INT 45 -> 51 (+6)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
    - **B2.05 (`Accessory`):** `Cursed Ring` (`tx-0fc4680464c074b95d21fadf`: `ATK 69 -> 77 (+8)`, `DEF 59 -> 54 (-5)`, `INT 45 -> 57 (+12)`, `AGI 43 -> 57 (+14)` no Editor RM2K3) e `Swift Ring` (`tx-3aee530fbb826b9c1691ac50`: `ATK 69 -> 67 (-2)`, `AGI 43 -> 58 (+15)` no `RPG_RT.exe`), ambos com `lcf2xml` e `recover`/`undo` OK (`undo_verified: true`).
  - **B2.06–B2.09 — Integração, limites e CI:**
    - **B2.06:** criação sequencial de `85..89` via MCP com `undo` reverso restaurando `before_sha256` (`sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`), equipamento simultâneo dos 5 slots em `Brian` no Editor RM2K3 (`ATK 64 -> 96 (+32)`, `DEF 53 -> 103 (+50)`, `INT 45 -> 91 (+46)`, `AGI 43 -> 56 (+13)`) e no `RPG_RT.exe` (`ATK 64 -> 86 (+22)`, `DEF 53 -> 96 (+43)`, `INT 45 -> 60 (+15)`, `AGI 43 -> 54 (+11)`).
    - **B2.07:** `append_protective_equipment_roundtrips_all_slots_and_flags` e `validate_item_creation_protective_boundaries_and_invalid_references` cobrindo `-501, -500, -1, 0, 1, 500, 501`, flags e IDs inválidos (`363 passed / 0 failed / 7 ignored` em Rust).
    - **B2.08:** `fixtures/ci/minimal-lcf/RPG_RT.ldb` (`420` bytes) expandida com `5` equipamentos (`157` valores comparados, `mismatch_counts: {}`, `status: "pass"`); fixture QA local com `3672` valores comparados e `0` divergências; `20` testes Python OK em `scripts/`.
    - **B2.09:** `ZERO_RESIDUAL_PROCESSES` (`RESIDUAL_PROCS=0`) confirmado após `QaDisplaySession.close_managed_processes()`, `GateReport` (`database_equipment`) `PASS` e `Rust CI` run `50219189119` (`completed / success`).
  - **Limites transferidos para `R10.08-D`:** comprovação em runtime de flags passivas especiais (`cursed`, `half_sp_cost`, `prevent_critical`, `raise_evasion`, `no_terrain_damage`, `reverse_state_effect`) e remoção de `Poison` em campo/combate (`R10.08-A`).

## 2026-12-17 — R10.08-B1: Auditoria de Equipamentos + `database.item.create` para `Weapon` — PASS

- **Auditoria binária e documental (`ditems.htm`, `liblcf 0.8.1`, `RPG_RT.ldb`):**
  - Auditados os 5 tipos de equipamento (`Weapon` = `1`, `Shield` = `2`, `Armor` = `3`, `Helmet` = `4`, `Accessory` = `5`) no `rpg2003.chm` (`ditems.htm`), `lcf2xml` (`liblcf 0.8.1`) e hex dumps dos itens `17`, `44`, `55`, `67`, `76`, `19`, `60`, `77` e `78` do `RPG_RT.ldb` de QA.
  - Comprovado que `atk_points1..agi_points1` (`0x0b..0x0e`) aceitam `-500..=500` (omitidos se `0`, negativos em BER varint de `i32 as u32`, ex.: `-15` → `8fffffff71`), `two_handed` (`0x0f`), `sp_cost` (`0x10`, `0..=999`), `hit` (`0x11`, `0..=100`, default `90`), `critical_hit` (`0x12`, `0..=100`), `animation_id` (`0x14`), `actor_set`/`state_set`/`attribute_set`/`class_set` (`0x3d..0x42`, `0x48..0x49` como arrays `0x00`/`0x01`), `state_chance` (`0x43`, `0..=100`), `weapon_animation` (`0x45`), `animation_data` (`0x46`, `[0x01, 0x01, 0x00]`) e `ranged_trajectory`/`ranged_target` (`0x4b`/`0x4c`).
  - Atualizado [ADR 0023](adr/0023-database-item-creation.md) com o adendo completo dos 5 equipamentos e limites de `Weapon`.
- **Implementação vertical (`Weapon`, `item_type: "weapon"`, `type = 1`):**
  - `crates/project-core`: `EquipmentStats`, `NewDatabaseItemKind::Weapon` e `push_equipment_stats_chunks` em `lcf_lossless/database/item.rs`; `ItemKindPayload::Weapon` e validação multi-erro única em `change_set/database/item.rs` (incluindo checagem de `actor_ids` no contexto); exposição de campos de equipamento em `inspect.rs`.
  - `crates/transaction-store` e `crates/mcp-server`: delegam parsing/validação/aplicação ao `project-core` sem duplicação de regras.
  - `plugins/sgd-maker-ai-studio`: versão **`0.3.43`**, variantes `weapon` (`additionalProperties: false`) e categorias `animations`/`skills` em `proposal-v1.schema.json` e `changeset-v1.schema.json`, e documentação em `skills/rm2k3-authoring/SKILL.md`.
- **Expansão semântica e fixture sintética CI:**
  - `scripts/qa_lcf_semantics.py`: adicionada comparação semântica de `items` (`xml_item` + `atk_points1`, `def_points1`, `spi_points1`, `agi_points1`, `two_handed`, `sp_cost`, `hit`, `critical_hit`, `animation_id`, `state_chance`, `actor_set`, `class_set`, `state_set`).
  - `scripts/test_qa_lcf_semantics.py`: adicionado `test_weapon_semantics_pass_and_negative_mismatches_are_detected` (`19` testes Python OK).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb`: expandida com `1` `Weapon` sintética (`Iron Sword`, `ID 1`, `atk=12`, `def=-2`, `two_handed=T`) — `qa_lcf_semantics.py fixtures/ci/minimal-lcf` retornou `status: "pass"` (`58` valores comparados, `inspected_items: 1`, `mismatch_counts: {}`); na fixture QA local: `3084` valores comparados, `inspected_items: 84`, `mismatch_counts: {}`, `source_hashes_unchanged: true`.
- **Homologação funcional QA (`database_equipment`) e isolamento Wine/Xephyr:**
  - **QA-W01 (`Runeblade`, 1H, `ID 85`, `tx-4e5946191681ae4a3f8c8720`):** `atk=24`, `def=-3`, `spi=5`, `agi=2`, `two_handed=false`, `sp_cost=4`, `hit=92`, `critical_hit=15`, `animation_id=1`, `usable_actor_ids=[1]`, `usable_class_ids=[1]`. `after_sha256: sha256:eb681dd02176d8ecd1020274e65eab43c1f384c141fc79ddd8b717d82c69ec82`, `applied_revision: sha256:eef55f073c26d6beca2958bfa2ee5a1cd4638a2d0b3e84955f0d3586a3be25e3`.
  - **QA-W02 (`Greatsword`, 2H, `ID 85`, `tx-119a3e18e8af07225e0e24ab`):** `atk=40`, `agi=-5`, `two_handed=true`, `hit=85`, `critical_hit=20`, `animation_id=1`, `usable_actor_ids=[1]`. `after_sha256: sha256:6a7885e68ec5e6e4cd62a1ced514542efa77573c46852f42da10132f1303fe5c`, `applied_revision: sha256:b11dc2ba1ae422df76795bb8a64d4f09fd446f68ad3c488430f9a10253df356a`.
  - Ambos passaram em `lcf2xml --2k3`, `rpg2003.exe` (Editor RM2K3 no Xephyr `:100`), `RPG_RT.exe TestPlay`, `change_set_recover` (`project_files_modified: false`) e `change_set_undo` (`undo_verified: true`, `restored_sha256 == before_sha256` `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`), com **zero processos residuais** (`rpg2003.exe` / `RPG_RT.exe`) após `QaDisplaySession.close_managed_processes()`.

## 2026-12-17 — R10.08-A.2: Endurecimento de Segurança e Gates Determinísticos do QA Helper — PASS

- **Filesystem e identidade da fixture (`A.2.01`, `A.2.04`):**
  - Adicionados `validate_slug`, `assert_no_symlinks_in_path`, `assert_contained_within`, `safe_remove_qa_dir` e `compute_fixture_manifest` em `scripts/qa_helper.py`, removendo o hash padrão fixo e validando manifesto SHA-256 real + contenção canônica dentro de `experiments_root` sem symlinks.
- **Isolamento de processos QA/Wine (`A.2.02`):**
  - Removido `killall -9` global; `QaDisplaySession` agora rastreia processos com `start_new_session=True`, `DISPLAY`/`WINEPREFIX` dedicados e encerra apenas os grupos da sessão via `os.killpg` (`SIGTERM` com timeout antes de `SIGKILL`).
- **Gates determinísticos (`A.2.03`):**
  - `GateReport` refatorado com estados `PASS`, `FAIL`, `BLOCKED`, `NOT_RUN`, `INCOMPLETE` e gates obrigatórios por perfil (`database_item`, `database_equipment`, `database_skill`).
- **Robustez MCP, recovery e undo (`A.2.05`, `A.2.06`):**
  - `QaMcpClient` recebeu timeout explícito por chamada (`DEFAULT_MCP_TIMEOUT_SEC = 55s`) e dreno contínuo de `stderr` em thread dedicada sem deadlock.
  - `run_qa_transaction_cycle` exige `authorization_mode == "qa_automatic"`, `recovery_status == "complete"`, `project_files_modified == False`, `undo_verified == True`, `restored_sha256 == before_sha256`, preservação de arquivos não envolvidos e executa `change_set_recover` antes de decidir por `undo` em falhas pós-`apply`.
- **Testes negativos e integridade (`A.2.07`, `A.2.08`):**
  - `scripts/test_qa_helper.py` expandido para `7` testes (suíte Python total: `18` testes OK).
  - `crates/` e `plugins/sgd-maker-ai-studio/` (`0.3.42`) inalterados byte-a-byte em relação a `0e555b6`.

## 2026-12-17 — R10.08-A.1: Gate Semântico LCF + QA Helper Reutilizável — PASS

- **Causa raiz das 76 divergências (`pages.condition: 38`, `pages.graphic: 38`):**
  - `crates/project-core/src/inspect.rs` passou a expor `flags_present`, `switch_a`, `switch_b`, `variable`, `item`, `actor`, `timer`, `timer2` em `pages.condition` e `tile_id` em `pages.graphic`, enquanto `xml_page()` em `scripts/qa_lcf_semantics.py` lia as flags apenas para filtrar IDs sem incluir essas 8 chaves booleanas nem `tile_id` no dicionário esperado.
  - Corrigido `xml_page()` em `scripts/qa_lcf_semantics.py` para extrair os 8 campos de flags de `<EventPageCondition_Flags>` e `<tile_id>` do XML `lcf2xml`, e extraída `compare_report_semantics`.
  - Expandido `scripts/test_qa_lcf_semantics.py` com **testes negativos explícitos** (`test_negative_condition_mismatch_is_detected`, `test_negative_graphic_tile_id_mismatch_is_detected`, `test_negative_database_actor_name_mismatch_is_detected` — `7` testes OK).
  - Reexecutado `python3 scripts/qa_lcf_semantics.py "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"`: `status: "pass"`, `compared_values: 1739`, `mismatch_counts: {}`, `source_hashes_unchanged: true`.
- **Fechamento da brecha no Rust CI (`.github/workflows/ci.yml`):**
  - Adicionada fixture sintética mínima versionada em `fixtures/ci/minimal-lcf/` (`RPG_RT.ini`, `RPG_RT.ldb`, `RPG_RT.lmt`, `Map0001.lmu` com páginas contendo `condition` e `graphic`/`tile_id`), validada com `status: "pass"` (`41` valores comparados, `mismatch_counts: {}`, `source_hashes_unchanged: true`).
  - `.github/workflows/ci.yml` agora instala/cacheia `liblcf 0.8.1` e executa `unittest discover`, `scripts/verify_lcf_unknown_roundtrip.py` e `scripts/qa_lcf_semantics.py fixtures/ci/minimal-lcf`.
- **QA Helper reutilizável (`scripts/qa_helper.py` + `scripts/test_qa_helper.py`):**
  - Consolidado fluxo modular para `R10.08-B+` (cópia descartável `.sgd-maker-disposable.json`, cliente MCP `QA_AUTOMATIC`, `lcf2xml_read_ldb_record`, helpers X11 `QaDisplaySession` e relatório `build_gate_report`), documentado em `docs/QA_RUNNER_POC.md` (`14` testes Python OK).
- **Integridade de contratos:** `plugins/sgd-maker-ai-studio/` inalterado byte-a-byte em relação a `1b4461a` (`0.3.42`); `crates/project-core/Cargo.toml` mantém direção única de dependências.

## 2026-12-17 — R10.08-A: `ADR 0023` + `database.item.create` para `Common` e `Medicine` — PASS

- **Baseline e auditoria LCF:**
  - `python3 scripts/qa_lcf_semantics.py "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"` na baseline `2edd23b`: `compared_values: 1739`, `source_hashes_unchanged: true`, `status: fail` (`mismatch_counts: {"pages.condition": 38, "pages.graphic": 38}` — mesmo comportamento baseline). `python3 scripts/test_qa_lcf_semantics.py`: `3 passed`.
  - Auditoria binária via `sgd-maker audit-lcf` + `lcf2xml` (`liblcf 0.8.1`) + `ditems.htm` (`rpg2003.chm`) comprovou que `state_set` (`0x3f`/`0x40`), `actor_set` (`0x3d`/`0x3e`), `class_set` (`0x48`/`0x49`) e `attribute_set` (`0x41`/`0x42`) são arrays de bytes booleanos (`0x00`/`0x01`, 1-based), `animation_data` (`0x46`) usa `01 01 00` para itens não-arma, e os limites nativos são `price: 0..=999999`, `uses: 0..=5`, `recover_hp/sp: 0..=999`, `recover_hp_rate/sp_rate: 0..=100`, `name: 1..=20` bytes, `description: 0..=50` bytes.
- **Governança e arquitetura:**
  - Criado [ADR 0023](adr/0023-database-item-creation.md) definindo modelagem discriminada por `item_type` (`ItemKindPayload`), fatiamento `R10.08-A..D` e **fonte única de validação multi-erro** no `project-core`.
  - `crates/project-core`: `src/lcf_lossless/database/item.rs`, `src/change_set/database/item.rs` (`ExecutableOperation::CreateItem`, `validate_item_creation`, `parse_item_create_operation_value`), `src/project/apply_database.rs` e `src/project/mod.rs`. Sem dependências para crates superiores.
  - `crates/transaction-store/src/recompute.rs`: delegação direta ao `project-core` para parsing e recomputação determinística de `database.item.create`.
  - `crates/mcp-server`: `src/handlers/database/item.rs` como adaptador fino para `validate_item_creation`, habilitação em `tools/proposal.rs` (`kind: "item"`) e `tools/changeset.rs` (staging + `qa_automatic` em cópia QA descartável).
  - `plugins/sgd-maker-ai-studio`: versão **`0.3.42`**, `schemas/proposal-v1.schema.json` e `schemas/changeset-v1.schema.json` com `oneOf` discriminado por `item_type` (`common`, `medicine`) e `additionalProperties: false`, e `skills/rm2k3-authoring/SKILL.md`.
- **Homologação QA — Ciclo QA-01 (`Common`, `Rusty Gate Key`, ID `85`):**
  - Transação `tx-67635246badb3d1b54685103` (`qa_automatic`, `authorization_sha256: sha256:4b37620728aa07f86e834f28031bcad6af4ec2172564107da78f15fcc47c7f94`) na raiz `r10-08a-common-qa-20261217`.
  - `before_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256` = `sha256:4027cbd9749ba70e765cac86a655a44f337653d25f98fa13f149945ff69f274c`, `applied_revision` = `sha256:ba19e05e1262e6cc9d70dba992b8b9e5f5229afcc2e0084311507e4e07e0d0f8`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `85` itens, `name: Rusty Gate Key`, `type: 0`, `price: 0`, `description: Opens the old iron gate`.
  - Editor RM2K3 (`r10-08a-common-editor-20261217`): `01-common-item-85.png` (SHA-256 `b778ec220b77f30bbb5a16cf6c914d970dc92fb8ba5a1fea93b0a6633f291429`) exibindo `0085:Rusty Gate Key` (`Normal Goods`, `Cost: 0`).
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`) + `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Homologação QA — Ciclo QA-02 (`Medicine`, `Sunleaf Tonic`, ID `85`):**
  - Transação `tx-be652fa3000d1f3c0f84df13` (`qa_automatic`, `authorization_sha256: sha256:5ebc29c441a081087966ff0800ec7985a75919a0365df147035d5e2b8732f2c3`) na raiz `r10-08a-medicine-qa-20261217` (`price: 120`, `uses: 1`, `recover_hp: 80`, `occasion_field: true`, `cured_state_ids: [2]` `Poison`).
  - `before_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256` = `sha256:40627d43914ccef2fc5482504d2edd6bd4e6545dccbde3a5f3dcc37bc55fb282`, `applied_revision` = `sha256:d9ebe484a4f53d2f83b8820c3db4d0d3e4e7d15cc3ecbb8ef55547fba399d5ca`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `85` itens, `name: Sunleaf Tonic`, `type: 6`, `price: 120`, `recover_hp: 80`, `occasion_field1: T`, `state_set: F T`.
  - Editor RM2K3 + Test Play em clone isolado (`r10-08a-medicine-editor-20261217`):
    - `01-medicine-item-85.png` (SHA-256 `e16b53f11228479d353609dd39ed58b1437e9ae1327d39c249ebc017`): aba Items exibindo `0085:Sunleaf Tonic` (`Medicine`, `Cost: 120`, `Poison` marcado, `HP Recovery +80`, `Only usable in menu`).
    - `02-menu-hp414.png` (SHA-256 `9779d5056b643796c0e5e31fb443433469870331910313691f3aa6a22cbc292e`): Menu inicial em `TestPlay` com `Brian` em `H 414/ 514`.
    - `03-items-list.png` (SHA-256 `4be744ddf8753ac227d5522b7529d734d45ed795a3db04ea1b8d71a2216469ef`): lista de itens exibindo `Sunleaf Tonic : 1` (`Heals 80 HP and cures Poison`).
    - `04-after-heal-consumed.png` (SHA-256 `0ce232e22fd127cf2368f2da3bd578403c6df9b511ad18e320aef4d23fc2d29b`): após uso em `Brian`, exibe `Owned 0` e `H 494/ 514` (`+80 HP`).
    - `05-menu-hp494.png` (SHA-256 `bfe88844b1bb71acc08b9ebd6ccd2dc409801e60ccc480f3ae25a2cffa194ec6`): lista de itens vazia após consumo completo.
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`) + `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.

## 2026-12-17 — R10.07.5-F: higiene documental, inventário e homologação integrada

- Registros históricos **R01–R09** arquivados em [`docs/devlog/R01-R09.md`](devlog/R01-R09.md), mantendo `docs/DEVLOG.md` focado no ciclo R10+.
- Tabela completa dos `7` testes ignorados (`#[ignore]`) registrada em [`docs/QA_RUNNER_POC.md`](QA_RUNNER_POC.md), classificando amostras GUI proprietárias vs. candidatos a `easyrpg-qa`/headless.
- [`docs/ROADMAP_RM2K3_AI_STUDIO.md`](ROADMAP_RM2K3_AI_STUDIO.md) atualizado com R10.08 dividido em A–D e R10.12 como Classes e Expansão de Atores (preservando R11–R14 e MD00–MD10).
- Verificação integrada executada: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --quiet` (`354 passed / 0 failed / 7 ignored`), `cargo build --workspace --release`, `scripts/verify_lcf_unknown_roundtrip.py` (`status: "pass"`, `canonical_xml_equal: true`), `git diff 5ec3792..HEAD -- plugins/sgd-maker-ai-studio/` vazio e `git diff --check`.

## 2026-12-17 — R10.07.5-E: modularização de `mcp-server` (`tools` e `handlers`)

- `crates/mcp-server/src/main.rs` (`9827` linhas no baseline) modularizado em `crates/mcp-server/src/{main.rs, tools/{mod.rs, inspect.rs, proposal.rs, changeset.rs, narrative.rs}, handlers/{mod.rs, database/{mod.rs, skill.rs}}}`.
- Catálogo MCP (`20` ferramentas read-only, `21` staging, `25` write/QA) e snapshot de schemas preservados sem alteração; gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-D: modularização do `transaction-store`

- `crates/transaction-store/src/lib.rs` (`7284` linhas no baseline) modularizado em `crates/transaction-store/src/{lib.rs, journal.rs, recompute.rs, recovery.rs}`, mantendo `lib.rs` como fachada pública.
- `recompute.rs` passou a delegar o parsing canônico de `database.skill.create` para `sgd_maker_project_core::change_set::database::skill::parse_skill_create_operation_value`, eliminando a duplicação local em `transaction-store`.
- Gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored` incluindo `r10_07_5a_backward_compatible_journal_5ec3792_recovers_and_undoes`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-C: modularização de `change_set` e `project` (`project-core`)

- `crates/project-core/src/change_set.rs` (`2412` linhas no baseline) modularizado em `change_set/{mod.rs, preview.rs, database/{mod.rs, skill.rs}}`, expondo o helper canônico `parse_skill_create_operation`.
- `crates/project-core/src/project.rs` (`5076` linhas no baseline) modularizado em `project/{mod.rs, encoding.rs, refs.rs, apply_database.rs}`, expondo `validate_skill_creation_context` como helper canônico público para os crates superiores.
- Gates (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` `354 passed / 0 failed / 7 ignored`, `cargo build --release`, `plugins/sgd-maker-ai-studio/` intacto) aprovados.

## 2026-12-17 — R10.07.5-B: modularização do codec `lcf_lossless` (`project-core`)

- `crates/project-core/src/lcf_lossless.rs` (`5906` linhas no baseline) convertido para o módulo diretório `crates/project-core/src/lcf_lossless/{mod.rs, codec.rs, ldb.rs, lmu.rs, lmt.rs, database/{mod.rs, skill.rs}}` preservando todos os re-exports públicos em `lcf_lossless/mod.rs`.
- Todos os `354 passed / 0 failed / 7 ignored` testes (incluindo golden SHA-256 e propriedades de borda BER/truncamento), `cargo fmt`, `cargo clippy -- -D warnings` e `cargo build --release` passaram sem alteração de schemas ou plugin.

## 2026-12-17 — R10.07.5-A: inventário baseline e testes de caracterização

- **Baseline pós-`5ec3792`:** `350 passed / 0 failed / 7 ignored` (`357` testes nominais inventariados). Tamanhos antes da modularização: `crates/mcp-server/src/main.rs` (`9827` linhas), `crates/transaction-store/src/lib.rs` (`7284` linhas), `crates/project-core/src/lcf_lossless.rs` (`5906` linhas), `crates/project-core/src/project.rs` (`5076` linhas) e `crates/project-core/src/change_set.rs` (`2412` linhas).
- **Duplicação de regras de `skill` mapeada:**
  - `validate_skill_creation_candidate` (`mcp-server/src/main.rs`) e `validate_skill_creation_context` (`project-core/src/project.rs`) duplicam validação de ID sequencial (`next_skill_id`), disponibilidade de `skills`, `animations` e `battler_animations`, além da sobreposição de `database_references` com `validate_skill_creation_linkage` (`project-core/src/change_set.rs`).
  - `parse_skill_create_operation` (`transaction-store/src/lib.rs`) duplica a desserialização e os defaults dos campos de `NewDatabaseSkill` em vez de delegar a `ExecutableOperation::CreateSkill` no `project-core`.
- **Testes de caracterização adicionados:** `r10_07_5a_mcp_tool_catalog_and_plugin_schemas_match_baseline_snapshot`, `r10_07_5a_lcf_ber_and_truncation_edge_properties`, `r10_07_5a_lcf_skill_and_actor_golden_sha256_stability` e `r10_07_5a_backward_compatible_journal_5ec3792_recovers_and_undoes` (`354 passed / 0 failed / 7 ignored`).

## 2026-12-17 — R10.07: criação de habilidades nativas (`database.skill.create`) — PASS

- **Baseline e escopo:** implementado a partir do commit `024358b`, habilitando `Proposal` (`kind: "skill"`), `ChangeSet` (`database.skill.create`), validação de referências/encoding/limites nativos, serialização binária lossless de `Skill` em `RPG_RT.ldb` (`crates/project-core/src/lcf_lossless.rs`), preview, recomputação transacional no `Transaction Store` (`crates/transaction-store/src/lib.rs`), exposição no `MCP Server` (`crates/mcp-server/src/main.rs`), schemas (`proposal-v1.schema.json`, `changeset-v1.schema.json`) e plugin `sgd-maker-ai-studio` (`0.3.41`).
- **Ciclo 1 — Habilidade ofensiva (`Flame Strike`, ID `135`, cópia QA `r10-07-offensive-qa-20261217`):**
  - Transação `tx-f24a87b6c6e98cf2a07b74e2` (`qa_automatic`, `sp_cost: 4`, `power: 45`, `animation_id: 56`, `scope: 0`).
  - `after_sha256` = `sha256:a760a0100d8f374d34e853377e489864072645a6e13a2f17ac4c002d2012d5e4`, `applied_revision` = `sha256:814e5fa85fb58389d7e340fc7990e738ab38fbea399f79510e862af07a63cceb`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`) e MCP `database_record_read(skills, 135)` validado.
  - Validação no RPG Maker 2003 Steam 1.1.2.1 e Battle Test em clone isolado (`r10-07-offensive-editor-20261217`):
    - `01-skills-tab-135.png` (SHA-256 `a91cb2c30dc2c1aaeee7d6b360edbbe577a49f83799cb0bb3abc8638d7cdbc98`): aba Skills exibindo `0135:Flame Strike`.
    - `02a-learning-dialog.png` (SHA-256 `51b2076725d0622a1fa2dda6c0befd8f7a3e455b7533799e3e66d9ef04638a7a`): aprendizado da skill atribuído a Brian.
    - `02-battle-skill-menu.png` (SHA-256 `aba82b4271ae2503a78a908793a43a60e98564ab96225950dd19dc957f819fa3`): menu de batalha exibindo `Flame Strike - 4`.
    - `03-battle-skill-anim.png` (SHA-256 `9960ffb94435d4501476e9c8f2b60be54e0463f49bb1ea7560018fbdf3fb2c22`): execução com dano `41` em Sylph e MP `43 -> 39`.
    - `04-battle-after-mp.png` (SHA-256 `0cc443cc33217a28d61543eb41e6c6a0e0ca6954f5b7f7a7ef7b0c2089d1def4`): MP mantido em `39`.
  - `change_set_recover` e `change_set_undo` restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Ciclo 2 — Habilidade de recuperação (`Field Mend`, ID `135`, cópia QA `r10-07-recovery-qa-20261217`):**
  - Após desfazer a tentativa inicial `tx-007471d10f449081f5bfea07` (que possuía `occasion_battle: false`), foi aplicada a transação `tx-67f1843c3d2fd948583e1e22` (`qa_automatic`, `occasion_field: true`, `occasion_battle: true`, `sp_cost: 3`, `power: 40`, `scope: 3`, `animation_id: 45`, `affect_hp: true`).
  - `after_sha256` = `sha256:a3874b2bbe42092e62eed768823d91fa5e1d9bc043d4f1e8bcb340d436a4fa28`, `applied_revision` = `sha256:47033fae38e50d4ff3e64a6ac86c564021144807d8c34e6058349b6b47c8d1d0`.
  - Readback via `liblcf 0.8.1` (`lcf2xml`): `135` skills, `0135 name: Field Mend sp_cost: 3 power: 40 occasion_battle: T occasion_field: T`.
  - Validação no RPG Maker 2003 Steam 1.1.2.1 e Battle Test em clone isolado (`r10-07-recovery-editor-20261217`):
    - `01-skills-tab-135-recovery.png` (SHA-256 `5152db69e1e8faebfe81ca2e0205c1522b4547ebcab8aa387543183a1af3ad64`): aba Skills exibindo `0135:Field Mend`.
    - `02a-cmd-menu.png` (SHA-256 `3d2cab0a10b37ad1b46d4862f5863394d01ae218cc87ec014a04e8f867980256`): comando `Holy Magic` habilitado e selecionado.
    - `02-recovery-skill-menu.png` (SHA-256 `018dc630d0f614affc82708c40f609aa81c0a27ce5a068681055ecbd37d096e8`): lista exibindo `Field Mend - 3` (`Restores 40 HP to one ally`).
    - `03-recovery-anim.png` (SHA-256 `b430dfcd8b1b6f9dc9a61451cb686208c9be0306e00d91fce4e6d46f092bb90a`): conjuração em Brian exibindo número verde `90` e consumo de MP `43 -> 40`.
    - `04-recovery-after.png` (SHA-256 `012ec796945078d1e8a9f2e4f26034c026e4070ffc97de18692e1c5720da711c`): MP mantido em `40` após a animação.
  - `change_set_recover` (`recovery_status: "complete"`, `project_files_modified: false`, `retained_staged: ["tx-67f1843c3d2fd948583e1e22"]`) e `change_set_undo` (`state: "undone"`, `undo_verified: true`) restauraram `restored_sha256` = `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, confirmado por `project_inspect` (`skills: 134`, revisão `sha256:66768e1fb80ec10a550d9f05949a60e3d911e7a2289a12c80a75b02ea41f00b6`).
- **Observações e limites:** nenhum projeto real foi modificado e transações humanas legadas não foram alteradas. A próxima evolução recomendada da R10 é **R10.08 (`database.item.create`)** para criação de itens nativos do zero reutilizando a mesma infraestrutura transacional.

## 2026-12-17 — R10.06: equipamento em runtime e Battle Test da Exploradora

- **Clone isolado (`r10-06-battle-test-20261217`):** derivado de
  `r10-06-profile-compatible-editor-20261217` para validar os dois gates
  restantes em runtime sem alterar os clones anteriores, a raiz transacional
  ou a fixture-base.
- **Equipamento da Exploradora em Test Play:** `RPG_RT.exe TestPlay Window`
  abriu o menu (`02a-menu-equip-selected.png`) e exibiu a tela **Equipment**
  da própria `Exploradora` (`02b-exploradora-equipment.png`, SHA-256
  `cd491bc17ab4676cf3ae071d43b5eea485ba1a2fcdda5de558028e0384a6e38c`), com
  `Weapon: Club`, `Bodygear: Leather Armor`, demais slots vazios e atributos
  `ATK 66`, `DEF 56`, `INT 50`, `AGI 49`.
- **Battle Test (`Grassland 1`, `Party Size: 2`):** no `rpg2003.exe`, a aba
  **Troops** → **Battle Test** iniciou o combate lateral com `Brian` (HP 514,
  MP 43) e `Exploradora` (HP 514, MP 52, battler animation ID 22 `Female 1`)
  em `03d-battle-active.png` (SHA-256
  `95296ad47bbe24ab194aa8eef6bf726376d895ae7ea9cb5b50577fd9d9e6b662`). A barra
  ATB da `Exploradora` carregou primeiro (Agilidade 49 > 43), exibindo seu
  menu de comando de combate ativo em `03e-battle-action.png` (SHA-256
  `0bde5af563656cfdb56a55c2e39536f4eb9f36d604c1c15494055fd07b5ed79e`). O
  processo `RPG_RT.exe` foi encerrado ao término do ensaio.
- **Escopo R10.06:** com o ciclo `tx-d6b1d3953934422c9e2e9bf4` (`qa_automatic`,
  apply/recover/undo/pós-Undo), leitura no editor, menu/skills, equipamento da
  `Exploradora` em runtime e `Battle Test` validados, o gate funcional de
  **R10.06** fica **PASS** para a criação tipada de ator no perfil compatível
  em cópia QA descartável (mantendo os limites de `tx-9014176ff7f1709e3e067543`
  na raiz `r03-dialogue` e de projetos reais bloqueados).

## 2026-12-17 — R10.06: ciclo QA compatível `tx-d6b1d3953934422c9e2e9bf4` (`qa_automatic`)

- **Raiz QA limpa (`r10-06-profile-compatible-qa-20261217`):** a transação
  `tx-d6b1d3953934422c9e2e9bf4` criou `Exploradora` ID 2 (`Ruinas`, classe 17
  `Ninja A`, níveis 1–99, curvas explícitas, `Actor4` índice 0, `Actor2` índice 8,
  animação de batalha 22, habilidades `Heal I` 36 e `Escape` 72 no nível 1, e
  apenas equipamentos compatíveis `Club` 17 e `Leather Armor` 55).
- **Fluxo `qa_automatic`:** `change_set_preview` → `change_set_stage` →
  `liblcf 0.8.1` readback (`f5a4d9cc…30885cde` → `fdef4689…9da0a8ee`, demais
  registros semanticamente iguais) → `change_set_approve` (`authorization_mode=qa_automatic`,
  `authorization_sha256=sha256:cef539a4…ffd02f2`) → `change_set_apply`
  (`atomic_replace=true`, `backup_verified=true`, revisão `35eb6bfe…179af33`) →
  `project-core-readback` → `change_set_recover` → `change_set_undo`
  (`undo_verified=true`, `restored_sha256=sha256:f5a4d9cc…30885cde`).
  `actors-after-undo.json` confirmou apenas `Brian` ID 1 na revisão
  `0a691095…17f48fa5`.
- **Editor e Test Play (`r10-06-profile-compatible-editor-20261217`):** o RPG Maker
  2003 exibiu `0002:Exploradora` (`exploradora-database.png`) com `Club`,
  `Leather Armor`, `(None)` nos demais slots, `Heal I` e `Escape`. Em Test Play,
  com o menu habilitado no clone, o menu abriu exibindo `Exploradora` / `Ruinas`
  (L1, HP 514/514, MP 52/52) e `Heal I` com custo 3 MP (`test-play-skills.png`,
  `test-play-equipment.png`). A captura `exploradora-equipment.png` ainda mostra
  a tela de equipamento de `Brian`, e não houve `Battle Test` / combate para
  `Exploradora` nesta bateria.
- **Pós-Undo (`r10-06-post-undo-qa-20261217`):** o editor e o Test Play abriram no
  clone pós-Undo (`editor-post-undo-open.png`, `test-play-post-undo.png`) com
  50 arquivos no manifesto e `RPG_RT.ldb` restaurado em `f5a4d9cc…30885cde`.
- **Verificações do workspace (commit `6657da1`):** `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `LD_LIBRARY_PATH=/home/joaofagner/.local/lib SGD_MAKER_LCF2XML=/home/joaofagner/.local/bin/lcf2xml cargo test --workspace --quiet`
  (347 aprovados, 7 ignorados, 0 falhas), `cargo build --workspace --release` e
  `git diff --check` passaram. Plugin `0.3.40` instalado no cache do Codex;
  `sgd-maker doctor mcp-qa` ainda acusa `MCP_STALE_BINARY` nos processos antigos
  do Codex Desktop, e `tx-9014176ff7f1709e3e067543` permanece `applied` em modo
  humano na raiz `r03-dialogue`.

## 2026-12-17 — R10.06: preflight release read-only após restart do MCP

- **Desktop ativo:** após o restart reportado, a conexão `sgd-maker-r03-qa`
  continua sem `database_catalog_list`, `database_record_read` ou
  `narrative_memory_search` no catálogo exposto a esta conversa. Não foi usada
  para staging, approval, apply, recovery ou undo.
- **Processo independente:** iniciei `target/release/sgd-maker-mcp` somente com
  `--project` apontando à raiz QA R10 e `--memory-store` existente, sem
  `--staging-root` nem `--write-root`. O catálogo expôs 26 ferramentas,
  incluindo leitura do banco e busca narrativa. `project_inspect` confirmou o
  projeto `sha256:0b136ce…fa3fdab`, revisão
  `sha256:0a691095…17f48fa5`, snapshot consistente e nenhum diagnóstico;
  `actor_list` retornou somente Brian ID 1. O LDB segue no hash original
  `f5a4d9cc…30885cde`; `tx-cd5090bf08ee1bf34ac171ed` continua `undone`.
- **Referências:** a revisão contém 18 classes, 63 equipamentos e 134
  habilidades. Leituras seletivas confirmaram `Hero A` ID 1, `Heal I` ID 36,
  `Club` ID 17, `Wood Shield` ID 44, `Leather Armor` ID 55 e `Leather Hat`
  ID 67. São referências existentes, não uma seleção ou autorização de perfil.
- **Memória narrativa:** consultas read-only pelo ID 16 e pelos termos
  `Exploradora`, `Ruinas` e `ruínas` retornaram zero resultados na memória
  disponibilizada ao processo. O conceito QA continua não canônico; nenhuma
  Proposal foi vinculada a memória aprovada nesta checagem. O processo reportou
  encoding `unverified` nesta revisão, sem base para texto não ASCII.
- **Limite:** o release independente comprova catálogo e leitura local, não
  autoria pelo Codex Desktop. Nenhum draft novo, staging ou bundle foi criado.
  Ensaiar um perfil de classe/equipamento além do registro em branco requer
  transação QA específica e autorização própria antes de approval/apply.

## 2026-12-17 — R10.06: tentativa de abrir o menu no Test Play

- **Ensaio read-only:** reiniciei `RPG_RT.exe TestPlay Window` no clone
  independente `r10-06-playability-20261217`, com Xephyr `:100`, prefixo Wine
  isolado e `LIBGL_ALWAYS_SOFTWARE=1`. A janela identificou a fixture QA e
  exibiu o mapa e a party configurados anteriormente no editor.
- **Resultado:** `Escape`, `X` e clique direito não abriram o menu. A captura final
  `r10-runtime-menu-noop-20261217.png` tem SHA-256
  `f1cd846b9518c3d6dd99d70e50312144fb0f004aed18f29e4bb1063f78aea869`; o
  relatório `r10-menu-probe-report-20261217.json` registra os limites. Não
  interpreto a tentativa como validação de classe, equipamento ou status.
- **Integridade:** após encerrar o runtime normalmente, os hashes do clone
  coincidem com os valores imediatamente anteriores ao ensaio: LDB
  `a8048a2e…a3ba08e`, LMT `bb67f735…b84636e4`, `Map0001.lmu`
  `e7c5fe03…750caf04` e `Map0002.lmu` `b24ea023…ac810e4f`. A raiz transacional
  permanece `undone`, LDB `f5a4d9cc…30885cde`; projeto Steam e fixture-base não
  foram usados pelo runtime.
- **Leitura MCP pelo Desktop:** a conexão QA respondeu no mesmo projeto e
  revisão da fixture-base, `snapshot_consistent=true`, sem diagnósticos;
  `actor_list` retornou somente Brian ID 1. A própria conexão informa que
  narrative-memory tools não foram habilitadas ao iniciar o processo. Portanto,
  essa chamada read-only confirma acesso contextual a dados QA, mas não o fluxo
  de memória narrativa aprovado da meta.
- **Verificações locais (2026-12-17):** `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `LD_LIBRARY_PATH=/home/joaofagner/.local/lib SGD_MAKER_LCF2XML=/home/joaofagner/.local/bin/lcf2xml cargo test --workspace --quiet`,
  `cargo build --workspace --release` e `git diff --check` passaram. Resultado
  da suíte: 346 testes passaram, 7 foram ignorados, nenhum falhou. O commit
  `628f22a` foi enviado à `main`; CI #292 passou.
- **Estado:** gate de menu/status não verificado; movimento em campo permanece
  comprovado apenas para o clone configurado manualmente. R10.06 segue parcial.

## 2026-12-17 — R10.06: compatibilidade de equipamento do ator

- **Lacuna corrigida:** a validação de `initial_equipment` conferia a categoria
  e o slot, mas ignorava as listas de atores/classes autorizados pelo item.
  Project Core agora lê os bitsets `actor_set` e `class_set` do XML produzido
  pelo liblcf e os vincula ao snapshot; valores malformados geram diagnóstico.
- **Regra:** quando `class_set` contém bits, a classe proposta precisa estar
  marcada. Se não há lista de classe, uma lista `actor_set` não vazia restringe
  pelo próximo ID do ator. Bitsets ausentes/vazios não declaram uma allowlist.
  A leitura usa ID LCF 1 no primeiro bit. A Proposal rejeita item/categoria
  ausente, classe incompatível e ator incompatível; nenhuma validação converte
  incerteza em permissão.
- **Evidência de leitura:** uma cópia temporária da fixture-base
  (`RPG_RT.ldb` original `sha256:f5a4d9cc…30885cde`) foi convertida com liblcf
  0.8.1. O registro `Club` contém conjuntos por ator e classe; `Wood Shield`
  tem `actor_set` não marcado e `class_set` preenchido. Esses dados justificam
  preservar e consultar os dois campos sem alterar o LDB da fixture.
- **Testes direcionados:** o Project Core confirma parsing e transferência dos
  bitsets ao contexto; o MCP confirma que classe permitida supera o conjunto
  legado de ator, classe não permitida é rejeitada e restrição por ator também
  é aplicada. A suíte completa será registrada após a execução final.
  `cargo test --workspace --quiet` passou (346 aprovados, 7 ignorados,
  0 falhas).
- **Limite:** isto valida referências estruturais dos bitsets, não a tela de
  configuração de equipamento nem equipar/usar no Test Play do RPG Maker. O
  perfil Exploradora da transação `tx-cd5090bf08ee1bf34ac171ed` não tinha
  equipamento inicial e permanece `undone`; não houve nova escrita LDB. R10.06
  continua parcial.

## 2026-12-16 — R10.06: detalhe seletivo das poses de batalha

- **Implementação:** `database_record_read(battler_animations, id)` agora
  inclui poses do registro selecionado com ID, nome e `battler_name` tal como
  referenciado no LDB. `database_catalog_list` permanece resumida para manter
  paginação compacta.
- **Limite:** esses nomes são referências semânticas do LDB; não comprovam
  existência do arquivo no projeto/RTP nem compatibilidade no editor/runtime.
  A alteração é read-only e não habilita staging de `database.actor.create`.
- **Testes:** `cargo test -p sgd-maker-project-core` passou (158 aprovados,
  5 ignorados). `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (339 aprovados, 7 ignorados),
  `cargo build --workspace --release` e `git diff --check` passaram.
- **Cobertura direcionada:** parsing de poses com e sem battler associado e
  leitura seletiva verificam campos e ausência de poses no catálogo resumido.
- **Leitura real:** processo MCP release iniciado com `--project` somente
  (sem flags de escrita) anunciou 20 ferramentas. Na fixture QA, retornou
  snapshot consistente, projeto `SGD Maker QA Fixture`, ID
  `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`,
  revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
  `database_record_read(battler_animations, 22)` listou 12 poses preenchidas,
  com referências `Woman1 A` e `Woman1 B`; `asset_list` contém ambas como
  `battler_name` provenientes do LDB. Isso não prova existência de arquivos
  gráficos no projeto/RTP.
- **Desktop:** os processos configurados para `sgd-maker-r03-qa` ainda apontam
  para executável removido (SHA-256 `3c11264a…c3c57202`), enquanto o release
  atual tem SHA-256 `15dbfd23…f4414dcc`. `codex plugin add sgd-maker-ai-studio
  --marketplace sgd-maker-local --json` atualizou o cache local de 0.3.21 para
  0.3.35, confirmado por `codex plugin list` e hash da skill instalada igual ao
  repositório. O processo ativo ainda não recarregou o novo binário; a evidência
  desta seção continua sendo do processo independente, não do catálogo ativo do
  Codex Desktop.
- **Verificação após restart:** o usuário reiniciou a conexão QA por Settings →
  MCP servers → Restart. A chamada read-only `project_inspect` respondeu com a
  identidade e revisão esperadas da fixture QA e `snapshot_consistent=true`, mas
  os processos continuaram apontando para o inode removido. O catálogo desta
  conversa ainda não anuncia `database_catalog_list` nem
  `database_record_read`; portanto a leitura de pose descrita acima permanece
  evidência exclusiva do processo release independente. Nenhuma ferramenta de
  staging, approval, apply, recovery ou Undo foi chamada.
- **Gate:** R10.06 continua preview-only no MCP; staging, apply, editor e Test
  Play do ator criado continuam pendentes. Nenhuma homologação funcional foi
  inferida dos testes automatizados.

---

- **Arquivo histórico (R01–R09):** ver [docs/devlog/R01-R09.md](devlog/R01-R09.md).

---

## R10.10.00 — Fechamento de R10.09.5 (ArcaneMend sem vs. com ArcaneWard + Matriz 6 Camadas) (2026-12-18)

- **Evidência runtime (`RPG_RT.exe`, `:100`, `ArcaneQA #18` `c_rate=300%`, `d_rate=50%`, `ArcaneMend #135` `power=22`, `attribute_effects=[18]`, ensinado via `ArcaneBook #86`):**
  - **Controle (sem `ArcaneWard #85`):** `Brian` HP `414/514 -> 480/514` (`+66 HP`).
  - **Tratamento (com `ArcaneWard #85` equipado, `attribute_set=[18]`):** `Brian` HP `414/514 -> 424/514` (`+10 HP`), redução de `+66` para `+10` (`-56 HP` no ganho, ~6,6x menor).
  - Processo QA encerrado sem residuais (`:100` parado).
- **Matriz de contratos `Attribute` nas 6 camadas:**
  - Adicionado `attribute_create_mcp_rejects_invalid_payload_and_wrong_project` em `crates/mcp-server/src/main.rs` cobrindo rejeição MCP para payload inválido e projeto errado.
  - `python3 scripts/cargo_test_summary.py`: `379 passed, 0 failed, 7 ignored` (`sgd-maker`: 10, `sgd-maker-bridge`: 3, `sgd-maker-mcp`: 85, `sgd-maker-narrative-memory`: 30, `sgd-maker-project-core`: 186, `sgd-maker-transaction-store`: 65).
  - `python3 -m unittest discover -s scripts -p 'test_*.py' -v`: `33 tests OK` (incluindo `test_state_schemas.py`, `test_qa_lcf_semantics.py`, `test_qa_helper.py`, `test_qa_runner_reporting.py`, `test_session_lock.py`).

---

## R10.10 — Criação Tipada de Inimigos (`database.enemy.create`) — PASS (2026-12-18)

- **Escopo implementado (`R10.10.01`–`R10.10.04`):**
  - `docs/adr/0026-database-enemy-creation.md` documentando chunks LCF `0x0e` (`Enemy`) e `0x2a` (`EnemyAction`), defaults omitidos e política de `battler_name`.
  - Codec lossless em `crates/project-core/src/lcf_lossless/database/enemy.rs`, expansão de `inspect::EnemyInfo` + `EnemyActionInfo`, validação centralizada em `crates/project-core/src/change_set/database/enemy.rs`, integração em `change_set/mod.rs`, `project/mod.rs`, `project/apply_database.rs`, `transaction-store/src/recompute.rs`, `mcp-server/src/handlers/database/enemy.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `rm2k3-authoring/SKILL.md`, `AGENTS.md` allowlist e plugin `0.3.49`.
- **Ciclos QA e Runtime (`R10.10.05`–`R10.10.07`):**
  - **R10.10.05 (`IronSlimeQA #116`):** `tx-2ae609efb5b5ebdd51f3f8e4`, `before_sha256: sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256: sha256:c13157fe5bfd46854dc79c4ffa4e3e6bc1f7e28301a5bacbbb461f7ef29edfde`, `lcf2xml` + `recover` + `undo` restaurando exatamente `before_sha256`. Em cópia runtime separada (`RPG_RT.exe` `:100`), combate real contra `IronSlimeQA #116` (sprite `Slime`, ação física causando dano em `Brian` `514 -> 512 HP`).
  - **R10.10.06 (`ArcaneDrakeQA #116`):** `tx-0b0c64bd790dd569d15b0359`, `after_sha256: sha256:1f093a567753c84ffbbd487789d230428a89557d698a47c7fceb5c183b6359fa` (`levitate=true`, `critical_hit=true`, `critical_hit_chance=15`, `drop_id=1`, `drop_prob=75`, `state_ranks=[1,3,2]`, `attribute_ranks=[0,2,4,2]`, `actions[0] kind=1 skill_id=15`), `lcf2xml` + `recover` + `undo` restaurando `before_sha256`.
  - **R10.10.07 (Cadeia cruzada `Attribute #18 ShadowQA` -> `State #11 HexQA` -> `Item #85 HexShardQA` -> `Skill #135 ShadowHexQA` -> `Enemy #116 HexWraithQA`):** `tx-b6c5a392d7e91aed6830a7b0` -> `tx-9e0e182de1a671cfc721611e` -> `tx-7ba6d39e8d662c3bdaf16339` -> `tx-e914a405ebae0d2b19e38bc7` -> `tx-340e8eb297fe443791b192e1`, `lcf2xml` confirmado e **undo reverso** integral restaurando exatamente `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Cobertura (`R10.10.08`):**
  - Testes adicionados nas 6 camadas (`project-core` codec + validation, `mcp-server`, `transaction-store`, `test_state_schemas.py`, `qa_lcf_semantics.py`, `test_qa_lcf_semantics.py`).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com 2 inimigos sintéticos (`SynthSlime #1` e `SynthCaster #2`); `qa_lcf_semantics.py` com `535` valores comparados em `minimal-lcf` e `7668` valores na fixture QA completa (`0` mismatches).

---

## R10.11.00 — Fechamento Definitivo Runtime da R10.10 (PASS) (2026-12-19)

- **3.1 `IronSlimeQA #116` (`tx-eef30babfe79256a2502b7b3`) — Derrota, EXP, Gold e Drop:**
  - Combate real no `RPG_RT.exe` (`:100`) até derrota completa e gravação em `Save01.lsd` (`lcf2xml` readback): `EXP 0 -> 40 (+40)`, `Gold 0 -> 25 (+25)`, `Item #1: 0 -> 1` (`drop_id=1`, `drop_prob=100`). `recover` e `undo` restauraram `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **3.2 `ArcaneDrakeQA #116` (`tx-0344979db41f8aca91bb64fe` / `tx-1027aa0109135ff6c7c5c1df`) — IA, `attribute_ranks` e `state_ranks`:**
  - IA executou `skill_id=15` (`Pollen (Provoke)`) em combate real no `RPG_RT.exe`.
  - Controle ofensivo com `FireHexTest` (`Attr #5 Fire` + `State #2 Poison`, `power=50, variance=0, hit=100%`): contra `ArcaneDrakeVuln` (`Fire Rank A=200%`, `Poison Rank A=90%`) causou **`46`** de dano; contra `ArcaneDrakeRes` (`Fire Rank E=0%`, `Poison Rank E=0%`) resultou em **`Miss`** (`0` dano e `0` estado).
- **3.3 Cadeia de 5 Entidades (`ShadowQA #18 -> HexQA #11 -> HexShardQA #85 -> ShadowHexQA #135 -> HexWraithQA #116`):**
  - TXs `tx-07bf36f68bce6c5856f891a1`, `tx-a23694138d9d412fc5d22763`, `tx-5bb306084d4e85034ad378cb`, `tx-4b230cf653142f74f2edca20`, `tx-4af739596186da1d960e09b5`.
  - Em `RPG_RT.exe`, `HexWraithQA #116` executou `ShadowHexQA #135`, foi derrotado (`You won!`), e `Save01.lsd` comprovou `EXP 0 -> 85 (+85)`, `Gold 0 -> 60 (+60)` e drop `Item #85 (HexShardQA): 1`.
  - `change_set_recover` (`recovery_status: "complete"`) e `change_set_undo` reverso restauraram `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`.
- **Status final `R10.10`:** promovida a **PASS definitivo**.

---

## R10.11 — Criação Tipada de Grupos de Monstros (`database.troop.create`) — PASS (2026-12-19)

- **Escopo implementado (`R10.11.01`–`R10.11.08`):**
  - `docs/adr/0027-database-troop-creation.md` documentando chunks LCF `0x0f` (`Troop`), `TroopMember` (`0x02`), `terrain_set` (`0x04`/`0x05`), `appear_randomly` (`0x06`), `TroopPage` (`0x0b`), `TroopPageCondition` (flags 16-bit LE) e escopo homologado de `EventCommand` de batalha (`show_message`, `control_switches`, `control_variables`, `enemy_appear`).
  - Codec lossless em `crates/project-core/src/lcf_lossless/database/troop.rs`, expansão de `inspect::TroopInfo` + `terrains` em `inspect.rs` e `refs.rs`, validação multi-erro centralizada em `crates/project-core/src/change_set/database/troop.rs`, integração em `change_set/mod.rs`, `project/mod.rs`, `apply_database.rs`, `transaction-store/src/recompute.rs`, `mcp-server/src/handlers/database/troop.rs`, `proposal-v1.schema.json`, `changeset-v1.schema.json`, `SKILL.md`, `AGENTS.md` allowlist e plugin `0.3.50`.
- **Homologação transacional e runtime (`R10.11.09`):**
  - **Multi-membro (`MultiSlimesQA #89`, `tx-9f76172d4ba23c3227fc7399`):** `before_sha256: sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, `after_sha256: sha256:e5bade70672709ddb0eda5fe2f53686a3a6541b0b9ecfe49518641e756ebf553`, `lcf2xml` + `recover` + `undo` restaurando `before_sha256`.
  - **Página condicionada (`AmbushEventQA #89`, `tx-34108910501446f6944429f9`):** `after_sha256: sha256:30b62af1da5ab283633ea6b24fa6040c929420797f0ff70a60726e5dd78f57e1`, `lcf2xml` + `recover` + `undo` restaurando `before_sha256`. Em `RPG_RT.exe` (`:100`), evento de Turno 0 disparou `"TroopQA Ambush!"`, ativou `Switch #1 = T` e revelou o membro 2 (`invisible: true`).
- **Cobertura e CI (`R10.11.10`):**
  - Matriz 6 camadas completa (`project-core`, `lcf_lossless`, `mcp-server`, `transaction-store`, `test_state_schemas.py` `TroopSchemaTests`, `qa_lcf_semantics.py` + `test_qa_lcf_semantics.py` e runtime `RPG_RT.exe`).
  - `fixtures/ci/minimal-lcf/RPG_RT.ldb` expandido com 2 tropas sintéticas (`SynthTroop1` e `SynthAmbush`); `qa_lcf_semantics.py` com `552` valores em `minimal-lcf` e `8373` valores na fixture QA completa (`0` mismatches).

---

## R10.12 — Implementação inicial de Classes e expansão de Atores (2026-12-20)

- **Diretriz QA reafirmada (2026-12-20):** o mandato permanente de autonomia em QA foi alinhado em `AGENTS.md`, README, ADR 0011 e skill `rm2k3-authoring`. Não haverá pedidos conversacionais repetidos para ciclos autorizados de cópias descartáveis e operações já implementadas. A diretriz não amplia allowlists, não gera recibo humano, não configura o host e não substitui os recibos técnicos nem as validações de cada transação.
- Atualizada a diretriz QA em `AGENTS.md`: autonomia permanente se limita a raízes descartáveis marcadas; não equivale a aprovação humana/recibo; `QA_AUTOMATIC` depende de processo dedicado, escopo e allowlist tipado. `database.class.create` foi adicionado ao allowlist.
- Implementados `database.class.create` no Project Core (modelo/validação multi-erro e codec lossless), leitura ampliada de `ClassInfo`, vínculo da proposta, schemas, handler MCP, recomputação no Transaction Store e plugin 0.3.51. A expansão opcional de ator preserva o contrato anterior e valida referências de classe/equipamento, os bitsets `actor_set` e `class_set`, arma de duas mãos com escudo e aprendizados.
- Evidência sintética nesta revisão: `cargo test -p sgd-maker-project-core` passou com 193 aprovados e 5 ignorados; `cargo test -p sgd-maker-mcp` passou com 87 aprovados e 1 ignorado; `cargo test -p sgd-maker-transaction-store class_create_qa_transaction_stages_applies_recovers_and_undoes_exact_ldb` passou, exercitando stage, QA authorization, apply, recovery sem escrita e undo com igualdade binária. `python3 -m unittest scripts.test_state_schemas` passou com 10 testes.
- Verificação final após fechar o Test Play da Trilha B: `python3 scripts/cargo_test_summary.py` passou com 392 aprovados, 0 falhas e 7 ignorados; `cargo fmt --all -- --check`, Clippy (`-D warnings`) e `cargo build --workspace --release` passaram; Python passou com 43 testes. Round-trip desconhecido passou; `qa_lcf_semantics.py` passou com 568 valores em `minimal-lcf` e 8644 na fixture QA, ambos com 0 divergências e hashes de origem inalterados.
- `R10.12.00`: a evidência existente de `MultiSlimesQA #89` tem screenshot de combate real (hash `sha256:1b49a016e691ab03f82e5291279802380b528f3e64d4e1f5e5c9a8176f73b633`) e summary transacional (hash `sha256:31d39bfffcf5a227eaf4fb0feff182c23a6273c26d48c09c139fbd7d741f416b`). O screenshot mostra dois inimigos no combate; os membros em (85,95)/(205,115) e `terrain_set=[true,true,false,false]` são comprovados pelo summary/readback, não pela imagem. O relatório de `ArcaneDrakeQA` registra dano `46` para `FireHexTest` em rank A e `Miss` em rank E, mas não registra a aplicação efetiva de Poison no vulnerável; esse gate segue pendente.
- **Continuação da auditoria Poison (2026-12-20, somente leitura):** `lcf2xml 0.8.1` leu cópia da LDB da QA `r10-11-00-drake-vuln-rt-v3` (entrada `sha256:5a7971f181090d293e613090ef2caefd2274faeac46b5aec24af80f300f45794`). O `Troop 0001` contém `ArcaneDrakeVuln #116`; `State #2` é Poison; `FireHexTest #1` tem `state_effects=F T`, mas `occasion_battle=F`. O único ator lido é Brian (`Actor #1`, `class_id=0`, sem habilidades explícitas), e a ação registrada para o inimigo é `skill_id=15 Pollen (Provoke)`, não Poison. As habilidades com “Poison” no nome observadas nesta LDB também têm `occasion_battle=F`. Portanto ainda não existe, nesse snapshot, uma rota de seleção do jogador que comprove aplicar Poison ao alvo em batalha. Dano e `Miss` continuam sendo evidência de atributo, não da aplicação do estado; R10.12.00 Poison não está homologado.
- **Ensaio QA de classe + ator (2026-12-20, cópias descartáveis):** na raiz transacional `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-readonly-20261220b/SGD Maker QA Fixture`, a classe 19 `Ranger QA` (`tx-9ed3ed1f055d4e2c9ba297ef`) e o ator 2 `RangerQA` (`tx-e86d8e7d5e9242defe36c9cd`) foram criados por `database.class.create` e `database.actor.create`. Apply de ambos foi `qa_automatic`, atômico, com backup/readback verificados. MCP e liblcf leram a classe/ator e as referências cruzadas; uma cópia independente recebeu o ator na party pelo Editor. A tela Database mostrou classe 19 (curvas, Heal I no nível 2, `super_guard`, rank Poison B) e ator 2 (classe 19, Club 17, Leather Armor 55, gráficos Actor4/0 e Actor2/8). Test Play do `RPG_RT.exe` abriu Brian's House e mostrou dois membros no grupo (captura `evidence/test-play-party.png`, SHA-256 `35c192d7fa3df569b7553cc5bb045d7d66883ab992bef7a6ebc8c00cafd90cd8`); as telas do editor estão em `evidence/class19-editor.png` (`fab335f4cc855144bd02ad45f1cf2a276cca282e4e49c1808e72eb92eeb6fbcc`) e `evidence/actor2-editor.png` (`e70b5a9421def2c91a847575cbe6fc9ae13c043dd19dd249da926541ae57fdd3`). O Test Play não demonstrou o menu de status, combate, valores derivados, equipamento em combate nem aprendizado de Heal I; esses comportamentos não são declarados PASS.
- **Recovery/Undo e integridade:** com editor e runtime fechados, `change_set_recover` reconciliou cada journal sem replay (`project_files_modified=false`). `change_set_undo` reverteu primeiro o ator para `sha256:547ef2d7dfd6776a4b8766a916f9321d01fa04f7a74559cc7ac310a8ae310771`, depois a classe para o hash-base `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`; ambos retornaram `undo_verified=true`. Os sete hashes da raiz transacional coincidem com o manifesto da fixture-base. O clone do Editor/Test Play é independente e não compõe esse manifesto de restauração.
- **Gates restantes:** R10.12 continua parcial. Faltam amostra de classe criada/salva pelo Editor para comparação de defaults/serialização, validação efetiva no runtime de curvas/atributos, resistência e aprendizado por nível, e o gate curto de Poison em `ArcaneDrakeQA` vulnerável. `R10.12.05/06` e a cobertura funcional integral da matriz de seis camadas não são PASS. A fixture `minimal-lcf` e os 568 valores sem divergência permanecem evidência sintética apenas. `docs/adr/0028-database-class-creation-and-actor-expansion.md` delimita os gates.
- **Retomada de validação QA (2026-12-20):** o perfil isolado `Ranger Magic QA` (classe 19, `battle_commands=[1,6,3,4,5,0,0]`) foi aplicado em uma cópia descartável, lido pelo Project Core e exibido no Database do Editor RM2K3; a tela mostrou `Magic` e `Heal I` aprendido no nível 2. Isso corrige o perfil da amostra anterior, mas ainda não prova uso de Heal I em batalha nem os demais atributos no runtime. A transação `tx-1a3210da2258d336526ab178` foi reconciliada pelo `change_set_recover` sem replay e desfeita oficialmente; `undo_verified=true`, hash restaurado `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. Uma tentativa sequencial de validar ator falhou na validação da proposta antes de staging e, portanto, não produziu escrita de ator.
- **Test Play em clone independente com party de dois atores (2026-12-20):** a cópia em `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-class-runtime-menu-20261220-112758-1567920/SGD Maker QA Fixture` foi executada com `RPG_RT.exe TestPlay Window`, `DISPLAY=:100` e prefixo Wine QA dedicado. O runtime exibiu dois membros em Brian's House; a entrada Left moveu o líder e a captura posterior mostra a posição alterada. Escape e clique direito não abriram o menu na posição inicial; por isso esta amostra **não** comprova acesso, uso de Heal I, curvas ou atributos derivados. O LDB permaneceu em `sha256:6b8e3454b81e9c46bedcbcef132db2ed7571b96acd1cc9888f8b33d5a6dc5c91` e `Map0002.lmu` em `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` ao fim do teste. Evidências e hashes estão no artefato QA local `experiments/r10-12-class-runtime-menu-20261220-112758-1567920/evidence/runtime-menu-check.json`, fora do Git; não houve escrita por ChangeSet nesta tentativa.
- **Menu e status no Test Play, continuação (2026-12-20):** a leitura do `Map0002.lmu` mostrou que o evento `Return Tint` #19 executa `ChangeMainMenuAccess=Disable`; isso explica o menu fechado observado acima. Em uma cópia experimental independente, o Editor original alterou esse comando para `Enable`; `Map0002.lmu` passou de `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` a `sha256:9fd7df168821b5d18c7c8123dea12646a62f26c3df715283da05649ec4b4213d`. O Test Play abriu então a tela de status do ator 2 `RangerQA`: classe `Ranger QA`, nível 2, HP `281/281`, MP `33/33`, ATK 36, DEF 30, INT 26, AGI 34, Club e Leather Armor. O readback do ator e da classe mostra curvas iguais no nível 2: HP 231, SP 33, ATK 31, DEF 24, espírito 26 e agilidade 34. Club (+5 ATK) e Leather Armor (+6 DEF) correspondem aos atributos de ataque/defesa exibidos; o HP excede a curva em 50 e sua causa não foi determinada. O LDB ficou em `sha256:6b8e3454b81e9c46bedcbcef132db2ed7571b96acd1cc9888f8b33d5a6dc5c91`. A captura `testplay-actor2-status-equipment.png` tem SHA-256 `d47ddb7e83c23a3ef56192331b63eadc3f2859bb2419c38ab81fcc04b24ad7d1`; os relatórios atuais estão no diretório QA local, fora do Git. Não se declara PASS para HP derivado, Heal I, battle command, resistência ou aprendizado em runtime. O ajuste de menu foi feito pelo Editor somente nesse clone e não é parte de uma transação do SGD Maker.
- **Correção da CI #340:** o teste `apply_process_interruptions_recover_through_mcp_without_replay` observou o marcador de failpoint pela existência do arquivo, antes de `fs::write` concluir seu conteúdo, e leu string vazia. O helper agora aguarda a string exata do failpoint, mantendo o timeout e a falha se o subprocesso terminar ou o marcador estiver ilegível. A reprodução local isolada passou 20/20; a CI da correção ainda precisa concluir.
- **Comparação semântica independente do clone (2026-12-20):** `python3 scripts/qa_lcf_semantics.py <clone descartável>` usou `lcf2xml 0.8.1` e Project Core, comparou `8.671` valores em 7 arquivos LCF, leu 2 atores e 19 classes, sem divergências, diagnósticos ou mudança de hashes. `fixtures/ci/minimal-lcf` também passou com 568 valores e zero divergências. Os relatórios locais completos, inclusive hashes de entrada, estão em `experiments/r10-12-class-runtime-menu-20261220-112758-1567920/evidence/lcf-semantic-readback.json`; isso reforça readback estrutural e não substitui a homologação funcional das curvas/habilidades.
- **Correção de canonicalização QA:** `scripts/qa_helper.py` agora serializa Unicode UTF-8 sem escapes ASCII antes de calcular o hash canônico de proposta, alinhando a representação ao `serde_json::to_vec` do Project Core. A regressão usa `"ação"` e hash esperado `sha256:90446013c3f20a202c769246f2310ba2001a01cf5625f895b86fabd33cbd94f5`; `python3 -m unittest discover -s scripts -p 'test_qa_helper.py' -v` passou (10 testes).
- **Divergência Editor/liblcf em ator recém-criado:** em outra raiz marcada, `tx-f6ee0c69524beced4dffa789` criou a classe 19 com Magic e `tx-c715c2866abbcc6e5c7d5ae2` criou `RangerQA` ator 2 com classe 19, Heal I e Actor4/0 + Actor2/8. MCP `actor_read` retornou o registro e `lcf2xml --2k3` mostrou `<Actor id="0002">`; a cópia abriu pelo caminho explícito no Editor original, mas a aba Actors mostrou somente `0001:Brian` (captura em `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-12-magic-actor-runtime-20261220-101755-1494594/evidence/editor-actor-list-missing-id2.png`, SHA-256 `33ea9dca98a84ae57b2d764eb83c1c8d7e26a23f4330243a7a277785e0f4093e`). A causa não foi determinada; não salvamos o clone e não alegamos compatibilidade funcional. Por isso, Test Play de actor 2/Magic/Heal I não foi executado. Recovery e Undo oficiais em ordem inversa retornaram os dois journals a `undone`; a raiz voltou integralmente aos sete hashes do manifesto-base, incluindo LDB `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. Não repetir a escrita até esclarecer a divergência com uma amostra criada/salva pelo Editor ou corrigir a estrutura tipada.
- **Nova checagem do clone e controle de renderização Database (2026-12-20):** prefixo Proton descartável, com `ProjectBasePath` apontado ao clone `r10-12-magic-actor-runtime-20261220-101755-1494594-editor`, abriu o mapa Basement. A janela Database ficou totalmente preta, sem controles ou lista legíveis; captura `evidence/editor-database-black-20261220.png` SHA-256 `e8913f67a6a71497be35c3351cb72cb7709a0f687fd5582d2cfabe9a1d260749`. O mesmo resultado ocorreu com o LDB baseline `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, no mesmo prefixo/display; essa cópia baseline também permaneceu inalterada. Portanto, a tela preta é um bloqueio ambiental desta sessão Proton, não evidência de defeito no LDB alterado. Isso ainda não explica retroativamente a captura anterior legível que omitia actor 2; a causa dessa divergência segue indeterminada e não há runtime PASS.
- **Verificação após atualizar este registro:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (392 aprovados, 0 falhas, 7 ignorados), `cargo build --workspace --release`, 43 testes Python e `git diff --check` passaram. `qa_lcf_semantics.py` reportou 568 valores em `minimal-lcf` e 8644 na fixture-base, ambos com 0 divergências e hashes de origem inalterados. `LD_LIBRARY_PATH="$HOME/.local/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" python3 scripts/verify_lcf_unknown_roundtrip.py` passou; a primeira tentativa sem esse ambiente falhou ao carregar `liblcf.so.0`, sem modificar arquivos.

- **Tentativa independente de renderização (2026-12-20):** o prefixo QA Wine 10.0 conhecido da R10.06 foi copiado para `/tmp`; apenas a cópia recebeu `T:` apontando ao diretório-pai `r10-12-editor-runtime-20261220b`. O clone carregou no Xephyr `:100` e exibiu Basement; a janela Database permaneceu preta após 10 segundos; reabri o editor e ativei/elevei explicitamente a janela, com o mesmo resultado. Capturas fora do Git: `evidence/wine10-project-loaded-20261220.png` (`sha256:19f27b91dbc0dd52508d83173c3e0352a69db6e15330e5dc6237e0e782ff6a1b`) e `evidence/wine10-database-black-20261220.png` (`sha256:b77eaa221c59f53f09f9534728342ce02c008d11f967125206324ad3fe23cf04`) e `evidence/wine10-database-focused-black-20261220.png` (`sha256:ca16e5c1481f3c12ea87b07fd24b54630765f27dad9dcae1241c685f5bfc4f71`). O Editor regravou `RPG_RT.lmt` ao fechar; o LMT foi restaurado byte a byte do manifesto da fixture-base (`sha256:de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`). O LDB da cópia de validação permaneceu em `sha256:118721eb1caa01471c0d91eb3c68bfe1144f289a57823fac17a7a0ac35192727`, seu estado aplicado anterior ao ensaio. Nenhuma transação foi criada/aplicada; a causa da omissão anterior do ator ID 2 permanece desconhecida.
- **Diretrizes permanentes de QA:** o ADR 0011 foi alinhado a `AGENTS.md` e README: autonomia conversacional não repetitiva dentro de QA marcado e validado, recibo `qa_automatic` separado por transação e allowlist tipado; operações permitidas continuam sem equivaler a homologação de Editor/runtime. `git diff --check` passou nesta atualização documental.
