# Inventário de Parsers e Preparação — Consolidação do Parser Canônico RM2K3

- **Data:** 2026-12-28 (atualizado após conclusão da etapa P1 — Consolidação do Parser Canônico)
- **Baseline:** `main@8004c3a` → conclusão P1 (`feat/md08-pal02-actor-graphics-selection`)
- **Objetivo:** mapear duplicações, fronteiras e lacunas dos parsers LCF e registrar a consolidação executada na etapa P1, preparando a etapa seguinte (**Consolidação da IR Neutra**).

## 1. Mapa atual dos módulos de leitura LCF (pós-P1)

| Crate / Módulo | Responsabilidade atual | Dependências diretas | Observação arquitetural |
| --- | --- | --- | --- |
| `crates/project-core/src/lcf_parser.rs` + `lcf_binary.rs` + `inspect.rs` + `lcf_audit.rs` + `lcf_lossless/` | Leitura binária canônica LDB/LMT/LMU (`ChipSet`, camadas de `Map`, `CommonEvent`, `MoveRoute`, `System`), diagnósticos de chunks desconhecidos, fail-closed em entradas truncadas/inválidas | Independente de Mega Drive | **Fonte canônica única** para parsing LCF |
| `integrations/md-ir/src/reader.rs` + `lmu_events.rs` + `model.rs` | Constrói `IrDocument` (v1.4 retrocompatível via `#[serde(default)]`) com `IrChipset`, `IrCommonEvent`, `IrMoveRoute`, `IrSystemConfig` e camadas `lower_layer`/`upper_layer` consumindo `project-core::lcf_parser` | `sgd-maker-project-core` | Fronteira única entre origem RM2K3 e backend |
| `integrations/md-map/src/audit.rs` + `compiler.rs` + `autotile.rs` | Compilação de mapas, autotiles e colisão Mega Drive consumindo exclusivamente `md-ir` | `md-gfx`, `md-ir` (**sem `project-core`**) | **Desacoplado em P1:** parser binário LCF duplicado removido (`-232` linhas) |
| `integrations/md-assets/src/bin/md06_compile.rs` | Orquestrador de build de assets + `md-map`/`md-event`/`md-battle`/`md-gfx` | `project-core`, `md-ir`, `md-map`, `md-event`, `md-battle`, `md-gfx` | Redução de acoplamento residual planejada para Consolidação da IR / P2 |

## 2. Estado após P1 — Consolidação do Parser Canônico (`DONE`)

1. **Desacoplamento `md-map` ↔ `project-core` concluído:** `sgd-maker-project-core` removido de `integrations/md-map/Cargo.toml` e o parser LCF duplicado (`parse_ldb_chipsets`, `parse_lmu_map`, `read_varint`, `read_chunks`, `skip_lcf_header`) eliminado de `integrations/md-map/src/audit.rs`. `audit_project_maps_readonly` consome exclusivamente `md-ir`.
2. **Parser canônico consolidado em `crates/project-core/src/lcf_parser.rs`:** decodificação somente-leitura de `ChipSet`, `Map` (`lower_layer`/`upper_layer`/`chipset_id`/`scroll_type`), `CommonEvent`, `MoveRoute` e `System`, com registro de `unknown_chunks` e fail-closed para arquivos truncados, headers inválidos ou payloads ímpares.
3. **IR neutra enriquecida retrocompatível (`md-ir`):** expostos `IrChipset`, `IrCommonEvent`, `IrMoveRoute`/`IrMoveCommand`, `IrSystemConfig`/`IrMusic`/`IrSound` e camadas de mapa via `#[serde(default)]`, validados contra `minimal-lcf` e `SGD Maker QA Fixture` (`Map0002`, `Map0003`, `CommonEvent id=20`, `System`), mantendo determinismo JSON e zero termos de hardware Mega Drive.
4. **Regressão MD08:** duas builds limpas (`make clean && make QA_AUTODEMO=0`) geraram a mesma ROM homologada byte-idêntica `6cf5d37949a463b6f2aa1c4dfa603a027d62969c144ab54c1281887dc9ddaa22`; `make palette-audit` (`PAL.01`) manteve `0` mismatches.

## 3. Próxima tarefa executável do roadmap (Fatia P1b — Consolidação da IR Neutra)

- **Escopo incremental:**
  1. Migrar o leitor de eventos LMU de `integrations/md-ir/src/lmu_events.rs` para usar exclusivamente o leitor binário canônico de `project-core` (eliminando as últimas funções `read_varint`/`read_chunks` locais em `md-ir`).
  2. Completar na IR neutra versionada `Terrain`, `Vehicle`, vocabulário de `System` e diagnósticos estruturados de compatibilidade/chunks desconhecidos.
  3. Desacoplar `integrations/md-assets` de consultas diretas a `project-core`, centralizando todas as leituras de metadados RM2K3 na IR neutra.
  4. Adicionar suíte diferencial automatizada comparando o snapshot JSON `project-core → md-ir` contra referência `liblcf`/`EasyRPG` em corpus multi-fixture.
