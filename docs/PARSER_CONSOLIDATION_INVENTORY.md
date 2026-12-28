# Inventário de Parsers e Preparação — Consolidação do Parser Canônico RM2K3

- **Data:** 2026-12-28
- **Baseline:** `main@1bcf497` (após encerramento técnico do MD08)
- **Objetivo:** mapear duplicações, fronteiras e lacunas dos parsers LCF atuais para orientar a próxima etapa arquitetural (**Consolidação do Parser Canônico**) sem iniciar refatoração ampla nesta rodada.

## 1. Mapa atual dos módulos de leitura LCF

| Crate / Módulo | Responsabilidade atual | Dependências diretas | Observação arquitetural |
| --- | --- | --- | --- |
| `crates/project-core/src/lcf_binary.rs` + `inspect.rs` + `lcf_audit.rs` + `lcf_lossless/` | Leitura binária LDB/LMT/LMU, schema audit `liblcf`, escrita lossless tipada | Independente de Mega Drive | **Fonte canônica recomendada** para parsing LCF |
| `integrations/md-ir/src/reader.rs` + `lmu_events.rs` + `model.rs` | Constrói `IrProject` (v1.4) neutro a partir de `project-core` | `sgd-maker-project-core` | `lmu_events.rs` interpreta opcodes RM2K3 sobre comandos brutos vindos de `project-core` |
| `integrations/md-map/src/audit.rs` + `compiler.rs` + `autotile.rs` | Compilação de mapas, autotiles e colisão Mega Drive | `md-gfx`, `md-ir` **e `project-core`** | **Acoplamento indevido:** depende direto de `project-core` em vez de consumir exclusivamente `md-ir` |
| `integrations/md-assets/src/bin/md06_compile.rs` | Orquestrador de build de assets + `md-map`/`md-event`/`md-battle`/`md-gfx` | `project-core`, `md-ir`, `md-map`, `md-event`, `md-battle`, `md-gfx` | Mistura resolução de assets do projeto/RTP com orquestração do backend MD |

## 2. Duplicações e divergências identificadas

1. **Fronteira `project-core` ↔ `md-ir` ↔ `md-map`:** `integrations/md-map/Cargo.toml` importa `sgd-maker-project-core` diretamente para ler metadados/mapas em `audit.rs` em vez de consumir exclusivamente `IrProject`/`IrMap` de `md-ir`.
2. **Interpretação de eventos fragmentada:** `project-core` expõe comandos brutos (`code`, `indent`, `string`, `parameters`) em `inspect.rs`, enquanto `md-ir::lmu_events.rs` traduz um subconjunto de ~29 opcodes para `IrEventCommand`; comandos fora desse subconjunto caem em `IrEventCommand::Unsupported`.
3. **Campos RM2K3 ainda não representados na IR neutra (`md-ir` v1.4):**
   - `CommonEvent` (tabela completa de eventos comuns e gatilhos `Autorun`/`Parallel`).
   - `MoveRoute` completo (lista tipada de subcomandos de movimento, frequência, `repeat`, `skippable`).
   - `Terrain` completo (dano, transparência, footstep, fundo de batalha por terreno).
   - `BattleAnimation` (frames/células além do subconjunto atual) e `Vehicle` (barco/navio/dirigível).
   - `System` completo (nomes de BGM/SFX padrão, janela/fonte, vocabulário de menus/batalha).
4. **Diagnósticos e cobertura diferencial:**
   - `lcf_audit.rs` valida chunks contra `lcf_audit_schema.tsv` (derivado de `liblcf`), mas não executa ainda suíte diferencial automatizada comparando o snapshot JSON de `project-core` contra `lcf2xml` / `EasyRPG` em múltiplas fixtures (corpus mínimo + projetos reais).

## 3. Próxima tarefa executável do roadmap (Fatia P1 — Consolidação do Parser Canônico)

- **Escopo incremental (sem reescrever backend MD):**
  1. **Desacoplar `md-map` de `project-core`:** mover qualquer campo de mapa/chipset que `md-map` ainda lê de `project-core` para `md-ir::IrMap` / `IrChipset` e remover `sgd-maker-project-core` de `integrations/md-map/Cargo.toml`.
  2. **Unificar validação de LDB/LMT/LMU em `project-core`:** expor tabela de `CommonEvent`, `System` (BGMs/SFX/vocabulário) e `MoveRoute` estruturado em `project-core` com leitura somente-leitura determinística e testes negativos (arquivo truncado, chunk inválido, encoding inválido).
  3. **Testes diferenciais de parser:** adicionar fixture sintética multi-mapa (incluindo `CommonEvent`, `MoveRoute`, `Terrain`, caracteres não-ASCII) validando round-trip de leitura `project-core → md-ir` com diagnósticos tipados e zero dependência de hardware Mega Drive em `md-ir`.
- **Critérios de aceite da próxima fatia:**
  - `integrations/md-map/Cargo.toml` sem dependência direta de `sgd-maker-project-core`.
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e testes dos 7 crates MD verdes.
  - Zero regressão na ROM MD08 (`make clean && make QA_AUTODEMO=0` determinística).
