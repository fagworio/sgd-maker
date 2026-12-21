# Auditoria e progresso de tileset — PAL.02

Data: 2026-12-21
Escopo desta fatia: análise do material anexado e contrato inicial versionado de pedidos por tile.

## Materiais analisados

- `pasted-text-1.txt`: auditoria PAL.01/MD08.01, diagnósticos, medidas e proposta de evolução PAL.02.
- `image-1.png`: fluxo proposto Importador → Scene Asset Collector → Palette Request Builder → Scene Palette Planner → Tile Compiler → SGDK/VDP.
- `image-2.png`: exemplo ilustrativo da identidade visual lilás desejada para D11 e da perda observada; não é uma captura comparável da ROM.

## Estado confirmado na auditoria anexada

- Importação real, extração de 32 padrões, conversão BGR9 e reconstrução foram reportadas aprovadas. São 187 células, 748 quadrantes e 47.872 pixels opacos, com zero divergências de reconstrução.
- A seleção/remapeamento é o ponto da perda: D2 reporta 11.993 pixels descartados; D11, 5.466; D5, 308; D1, zero. D11 tem o maior erro médio reportado (ΔOKLab ×100 = 6,70). A melhoria da rampa reduziu a perda média de amplitude de luminância D11 de 48,3% para 11,4%, mas a última heurística de preservação não mudou a paleta final nem comprovou ganho visual adicional.
- A distribuição reportada usa PAL0 em 748/748 quadrantes. A paleta é calculada antes de restringir o ChipSet aos tiles efetivamente usados na cena. Isso deixa materiais não usados competirem e impede exploração dos quatro bancos.
- Reconstrução sem divergências prova integridade dos índices compilados, não fidelidade das cores descartadas nem paridade no VDP.
- A ROM candidata `006d9142…b825de455` é reproduzível, porém a evidência visual anexada usa outra ROM (`c2179c6c…948331`). Portanto, não homologa a candidata. A captura/execução visual atual e comparação equivalente RPG_RT continuam pendentes segundo o anexo.

## Contratos e estado do conversor

Antes desta fatia, `md-map` já aceitava atribuição opcional de banco por identidade de tile 8×8, preservava o banco na deduplicação e codificava os bits PAL no word VDP. A ROM real ainda usa o fallback escalar porque o plano por tile não é produzido no caminho ativo.

## Contrato implementado nesta fatia

Em `integrations/md-gfx/src/scene_palette.rs` foram adicionados `ScenePaletteRequestV1` e `TilePaletteRequestV1`, com identificador estável de tile 8×8, cores BGR9 opacas, transparência explícita, máscara de bancos permitidos e prioridade. `plan_scene_palettes` produz quatro slots, atribuições por tile e mapeamentos de cor para índices 1–15. A escolha é determinística e minimiza a quantidade de cores novas introduzidas em cada banco, sem associação fixa entre banco e categoria.

Pedidos com mais de 15 cores ou sem banco compatível geram diagnóstico e ficam sem atribuição. O índice zero fica reservado para transparência; preto BGR9 pode ser uma cor opaca no índice positivo. O coletor real de `md-assets` já alimenta o relatório de plano, mas esse plano ainda não remapeia os pixels nem participa da compilação do mapa.

O avanço seguinte adicionou `collect_scene_palette_request` em `integrations/md-assets/src/scene_palette.rs` e ligou a coleta/planejamento ao relatório real do `md06_compile`. A coleta parte das camadas do mapa e cobre tiles estáticos, autotiles, água nos três frames e C-animation; preserva as identidades `PaletteTileSource` e ignora upper tile vazio (10000). No Map0002 QA, o relatório contou 334 tiles-fonte; o runtime atual deixa PAL0/PAL1 para o mapa, com PAL2 usado por atores e PAL3 pela UI. Planejamento de cores exatas atribuiu 129 tiles (88 PAL0, 41 PAL1), registrou 202 conflitos de união e 3 tiles com 16–18 cores. O header continuou idêntico ao baseline (`0e80af45…31fad32`): nenhum índice/paleta do jogo foi alterado. Relatório QA SHA-256 `33ed037437999f3abc06b532b0a7d03c849196cb919139092243db266dd74a48`.

## Gates e próximo passo

- Implementação inicial do contrato PAL.02: feita; aguardando os gates completos desta revisão.
- Regressão cromática/runtime: não executada nesta fatia; este planejador não foi conectado à ROM.
- Homologação visual atual: pendente. As capturas anexadas não correspondem à ROM candidata mais recente.
- Próximo incremento mínimo: integrar o coletor/quantizador real de `md-assets` para construir pedidos somente dos tiles 8×8 referenciados pela cena, gerar índices locais compatíveis com a paleta e preencher as atribuições opcionais já existentes em `TilesetInput`/`md-map`. Preservar uma baseline PAL.01 e medir cada grupo antes de ativar a saída na ROM.

## Verificações executadas

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `TMPDIR=/dev/shm cargo test --workspace --quiet`: 366 aprovados, 0 falhas, 7 ignorados.
- `cargo test --manifest-path integrations/md-gfx/Cargo.toml pal02_scene_planner -- --nocapture`: 3 testes passaram (atribuição determinística/reuso, conflitos/overflow e schema desconhecido fail-closed).
- `cargo test --manifest-path integrations/md-assets/Cargo.toml scene_palette -- --nocapture`: 2 testes passaram (coleta por tile usado e coordenadas de tiles estáticos, autotiles, água e C-animation).
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets`: passou com fixture QA/RTP real e `--require-real-assets`.

Os gates de código e testes do workspace passaram. O coletor está integrado ao relatório do build real, mas o plano não alimenta os pixels nem as atribuições de `TilesetInput`. A homologação visual e a regressão cromática da ROM ainda não ocorreram. O bloqueio concreto para ativar o plano é que a alocação de cores exatas deixa 205 dos 338 pedidos sem atribuição; é necessário quantizar/remapear por tile e otimizar a distribuição pelos bancos da cena antes de alterar o runtime.
