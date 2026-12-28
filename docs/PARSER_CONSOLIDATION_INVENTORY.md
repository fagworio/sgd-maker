# Inventário de Parsers e Preparação — Consolidação do Parser Canônico RM2K3

- **Data:** 2026-12-28 (atualizado após conclusão da etapa P1b — Consolidação da IR Neutra RM2K3)
- **Baseline:** `main@a81ab38` → conclusão P1b (`feat/md08-pal02-actor-graphics-selection`)
- **Objetivo:** registrar a consolidação completa da fronteira `project-core → md-ir (IR v1.5) → backend MD` e preparar a próxima etapa oficial (**P2 — Refatoração do Compilador**).

## 1. Mapa atual dos módulos de leitura LCF e IR (pós-P1b)

| Crate / Módulo | Responsabilidade atual | Dependências diretas | Observação arquitetural |
| --- | --- | --- | --- |
| `crates/project-core/src/lcf_parser.rs` + `lcf_binary.rs` + `inspect.rs` + `lcf_audit.rs` + `lcf_lossless/` | Leitura binária canônica LDB/LMT/LMU (`ChipSet`, camadas e eventos de `Map`, `CommonEvent`, `MoveRoute`, `Terrain`, `Terms`, `System`, `LMT Start`), diagnósticos de chunks desconhecidos, fail-closed | Independente de Mega Drive | **Fonte canônica única** para parsing LCF |
| `integrations/md-ir/src/model.rs` + `reader.rs` + `lmu_events.rs` + `compatibility.rs` + `bin/md01_dump_ir.rs` | Constrói `IrDocument` (**v1.5** retrocompatível com v1.4) com `IrChipset`, `IrCommonEvent`, `IrMoveRoute`, `IrSystemConfig`, `IrTerrain`, `IrVehicle`, `IrTerms`, `IrUnknownChunk` e diagnósticos estruturados | `sgd-maker-project-core` (**único crate em `integrations/`**) | **Parsing binário residual 100% removido de `lmu_events.rs`** (`-238` linhas) |
| `integrations/md-gfx` (`inventory.rs`, `scene_palette.rs`) | Inventário gráfico, quantização BGR9 e `PAL.02` (`oklab_chromatic_ramps`) consumindo exclusivamente `md-ir` | `md-ir` (**sem `project-core`**) | **Desacoplado em P1b** (`inventory.rs` migrado de `inspect_value` para `IrDocument`) |
| `integrations/md-map`, `md-event`, `md-battle`, `md-audio`, `md-assets` | Compiladores de mapas, eventos, batalha, áudio e assets para Mega Drive | Apenas `md-ir` + crates MD (**sem `project-core`**) | **100% dos 6 crates de backend desacoplados de `project-core`** |

## 2. Estado após P1 — Consolidação do Parser Canônico (`DONE`)

1. **Desacoplamento `md-map` ↔ `project-core` concluído:** `sgd-maker-project-core` removido de `integrations/md-map/Cargo.toml` e o parser LCF duplicado (`parse_ldb_chipsets`, `parse_lmu_map`, `read_varint`, `read_chunks`, `skip_lcf_header`) eliminado de `integrations/md-map/src/audit.rs`. `audit_project_maps_readonly` consome exclusivamente `md-ir`.
2. **Parser canônico consolidado em `crates/project-core/src/lcf_parser.rs`:** decodificação somente-leitura de `ChipSet`, `Map` (`lower_layer`/`upper_layer`/`chipset_id`/`scroll_type`), `CommonEvent`, `MoveRoute` e `System`, com registro de `unknown_chunks` e fail-closed para arquivos truncados, headers inválidos ou payloads ímpares.
3. **IR neutra enriquecida retrocompatível (`md-ir`):** expostos `IrChipset`, `IrCommonEvent`, `IrMoveRoute`/`IrMoveCommand`, `IrSystemConfig`/`IrMusic`/`IrSound` e camadas de mapa via `#[serde(default)]`, validados contra `minimal-lcf` e `SGD Maker QA Fixture` (`Map0002`, `Map0003`, `CommonEvent id=20`, `System`), mantendo determinismo JSON e zero termos de hardware Mega Drive.
4. **Regressão MD08:** duas builds limpas (`make clean && make QA_AUTODEMO=0`) geraram a mesma ROM homologada byte-idêntica `6cf5d37949a463b6f2aa1c4dfa603a027d62969c144ab54c1281887dc9ddaa22`; `make palette-audit` (`PAL.01`) manteve `0` mismatches.

## 3. Estado após P1b — Consolidação da IR Neutra (`DONE`)

1. **Parsing binário residual eliminado de `integrations/md-ir/src/lmu_events.rs`:** removidas todas as funções locais `read_varint`, `read_chunks`, `skip_lcf_header`, `decode_u32_scalar`, `decode_bool_scalar` (`-238` linhas); `lmu_events.rs` agora realiza apenas lowering semântico neutro sobre `project_core::lcf_parser::parse_lmu_events_raw`.
2. **IR neutra versionada `v1.5` (retrocompatível via `#[serde(default)]`):** adicionados `IrTerrain`, `IrVehicle`/`IrVehicleKind`, `IrTerms` (vocabulário de `System`), `IrUnknownChunk` (proveniência estruturada de chunks desconhecidos) e diagnósticos de compatibilidade (`compat_unknown_lcf_chunk`, `compat_vehicle_configured`, `compat_terrain_damage_or_bush`, `compat_unresolved_chipset_ref`, `compat_unresolved_common_event_ref`).
3. **Desacoplamento completo dos backends:** `integrations/md-gfx` também foi desacoplado de `sgd-maker-project-core` (`inventory.rs` consome exclusivamente `IrDocument`). Nenhum dos 6 crates de backend (`md-gfx`, `md-map`, `md-event`, `md-battle`, `md-audio`, `md-assets`) depende de `project-core`.
4. **Validação diferencial automatizada (`scripts/verify_ir_differential.py` + `md01_dump_ir`):** **539 valores comparados e 0 divergências** contra `lcf2xml` (`liblcf`) em `minimal-lcf` (70 valores) e `SGD Maker QA Fixture` (469 valores), `source_files_touched: false`.
5. **Regressão MD08:** duas builds limpas (`make clean && make QA_AUTODEMO=0`) geraram a ROM homologada **byte-idêntica** `ba2973a5470cdd07e180a353a3b3a8f2c2c0baeb02260b902d26f622a99a5f49`; `make palette-audit` (`PAL.01`) manteve `0` mismatches.

## 4. Próxima tarefa executável do roadmap (**P2 — Refatoração do Compilador**)

- **Escopo incremental (próxima etapa, não iniciada aqui):**
  1. Definir contratos versionados de entrada/saída do backend de compilação (`IR v1.5 → BackendPlan → Artefatos SGDK reproduzíveis`).
  2. Separar a orquestração monolítica de `integrations/md-assets/src/bin/md06_compile.rs` em passes componíveis e testáveis (assets, mapas, eventos, batalha, paletas, orçamento, emissão de headers).
  3. Formalizar o orçamento de hardware (VRAM, CRAM, DMA por frame, ROM, RAM) como estágio explícito e reutilizável do compilador.
