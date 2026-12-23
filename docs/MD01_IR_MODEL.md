# MD01 — Modelo Intermediário IR Desacoplado (`integrations/md-ir`)

**Status:** `PASS` (`Trilha B — P2 Paralela`, branch `feat/md01-ir-model`)

## 1. Princípios Arquiteturais
1. **Separação estrita entre fonte, IR e hardware alvo:**
   - **Fonte (RM2K3):** lida exclusivamente via `sgd-maker-project-core` (`ProjectSession::open` e `inspect::inspect_value`) em modo **somente leitura**.
   - **Modelo IR (`IrDocument`):** representação intermediária independente de chunks binários LCF (`0x0b`, `0x0d`, BER varint) e independente de hardware Mega Drive (sem VRAM, CRAM, paletas 15 cores, plane A/B, Z80 ou SGDK).
   - **Diagnósticos de compatibilidade (`evaluate_compatibility`):** emitidos em pass separado (`IrBundle.compatibility_diagnostics`) como `Info` / `Warning` não-bloqueantes para futuros compiladores `MD02+`.
2. **Isolamento absoluto da Trilha B:**
   - Nenhum arquivo de `crates/project-core/`, `crates/transaction-store/`, `crates/mcp-server/`, `plugins/sgd-maker-ai-studio/` ou `scripts/qa_helper.py` é modificado.
   - `integrations/md-ir` possui `[workspace]` próprio em `integrations/md-ir/Cargo.toml` e depende apenas de `sgd-maker-project-core`, `serde` e `serde_json`.

## 2. Estrutura do `IrDocument` (`ir_version: "1.4"`)
- `source` (`IrProjectMetadata`): `project_id`, `project_revision`, `project_name`, `source_engine` (`"rpg_maker_2003"`), `player_start` (`map_id`, `map_name`, `x`, `y`).
- `maps` (`Vec<IrMap>`): ordenados por `id` (`id`, `name`, `parent_id`, `kind`: `root | map | area | unknown`, `width`, `height`).
- `actors` (`Vec<IrActor>`): ordenados por `id` (`id`, `name`, `title`, `class_id`, `initial_level`, `final_level`, `character`, `character_index`, `face`, `initial_equipment`, `learned_skills` ordenados por `(level, skill_id)`).

`character_index: Option<i32>` é preservado do registro de ator do Project Core; o IR não converte ausência em slot zero. O campo foi adicionado em 1.4 com desserialização retrocompatível (`None` para JSON antigo). Consumidores de assets estritos validam `0..8` e falham fechados se nome/índice não estiverem disponíveis.
- `skills` (`Vec<IrSkill>`): ordenados por `id` (`id`, `name`, `description`, `kind`, `scope`, `sp_cost`, `power`, `hit`, `animation_id`, `switch_id`).
- `items` (`Vec<IrItem>`): ordenados por `id` (`id`, `name`, `description`, `kind`: `common | weapon | shield | armor | helmet | accessory | medicine | book | material | special | switch | unknown`, `price`, `uses`, `equipment_stats`, `occasion_field`, `occasion_battle`).

## 3. Determinismo e Garantia Read-Only
- `IrDocument::to_deterministic_json()` normaliza a ordenação por `id` antes de serializar com `serde_json::to_string_pretty`.
- Os testes unitários em `integrations/md-ir/src/lib.rs` comprovam:
  1. Serialização JSON idêntica byte-a-byte em leituras repetidas sobre `fixtures/ci/minimal-lcf`;
  2. Hash/conteúdo inalterado de todos os arquivos RM2K3 da fixture antes e depois da leitura;
  3. Ausência de termos acoplados a hardware Mega Drive (`vram`, `cram`, `palette`, `plane_a`, `tileplane`, `m68k`, `sgdk`) no IR serializado;
  4. Emissão de diagnósticos de compatibilidade sem bloquear a geração do `IrDocument`.
