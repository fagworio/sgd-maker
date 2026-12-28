# Auditoria e progresso de tileset — PAL.02

- **Follow-up menu e batalha (`abe5cf1c…`):** `main.c` oculta sprites do mapa com `menu_page != MENU_NONE` (menu sem sobreposição em `blastem-abe5cf1c-save.png` `1123b6c9…`); batalha ao vivo capturada (`blastem-abe5cf1c-battle-live.png` `dced3a47…`); 2 builds limpas determinísticas `abe5cf1cbf9f398050ec072b205e45c679b0b3a8386a141ba436f28c68bd1a62`. Gates abertos: `26` opcodes em `OP_NOP` diagnóstico, SRAM cold boot (`SLOT 1 IS EMPTY!`), MP4 áudio XGM2 e cota `403` do Google Drive.

## Atualização 2026-12-28 — PAL.02.07-F: Map0002/Map0003, opcodes estritos e BlastEm — IN_PROGRESS

- **Copas das árvores:** `ChipSet/Interior.png` confirma pixels opacos em `idx=2, 4, 5` (94–105 pixels `0` e 151–162 opacos), validando a renderização de `ev 3..10, 12..15` (`AbovePlayer`).
- **Opcodes estritos:** comentários (`12410`/`22410`), `Label`/`JumpToLabel` (`12110`/`12120` → `OP_JUMP`) e `EraseEvent` (`12320` → `OP_ERASE_EVENT`) implementados sem `OP_NOP` diagnóstico; ocorrências em `Map0002` caíram `86→26` (`6` em `Map0003`).
- **Comparação PAL.01 vs PAL.02:** `Map0002` (`v2_dist` `34.829` vs `112.555`, ΔOKLab `27→22`, `coherence_ppm = 982_436`, `vram = 19.008 B`); `Map0003` (`v2_dist` `44.050` vs `1.003.916`, ΔOKLab `34→24`, `coherence_ppm = 943_485`, `vram = 16.096 B`).
- **ROM e Test Play:** 2 builds limpas determinísticas `b4cb58de7b12277944586878c5e955263971ef4c40b2834fbf6a189cf8051def`; prancha `8e13bffb084d19b2a7c08ceb85d81e5514e8015589d53cebf51a1650a14ad04d`. BlastEm confirmou movimento D-pad, menu e `SAVE SRAM` na sessão (`SAVED SLOT 1 (SEQ #1)`).
- **Gates abertos:** `26` opcodes em `OP_NOP` diagnóstico; persistência SRAM após cold boot falhou (`SLOT 1 IS EMPTY!`, `rom_head.c` sem `RA`); sprites `AbovePlayer` sobrepõem `WINDOW` no menu; áudio XGM2 audível e batalha ao vivo sem captura MP4 nesta revisão.

## Atualização 2026-12-28 — PAL.02.07-A..E (tile-events, OKLab e continuidade) — IN_PROGRESS

- **Tile-events e direção inicial (`PAL.02.07-A`):** `md-event::compile_events_with_options` e `md06_compile` agora indexam eventos baseados em tile opaco do ChipSet (`character_name == ""` e `character_index > 0`), cobrindo `ev 18` (`Basement`, `idx=46`, escada), `ev 1` (`DIARY`, `idx=79`, livro) e `ev 3..10, 12..15` (`idx=2,4,5`, copas de árvore `AbovePlayer`). `main.c` corrige `facing_dir = 2` (Down) e renderiza `SPRITE_SIZE(2,2)` com a paleta `PAL0`/`PAL1` do ChipSet via `event_tile_sprite_resolve`.
- **Agrupamento, registro OKLab e seleção (`PAL.02.07-B/C/D`):** `md-gfx::scene_palette` adicionou `SceneGraphicGroupId` + `evaluate_group_continuity`, `SharedColorRegistry` + `bgr9_to_oklab`/`oklab_distance_sq`, e `plan_scene_palettes_v3_candidates`. Em Map0002, `oklab_group_continuity` venceu `baseline_protected` e `free_bgr9_frequency` (`mean_oklab_delta_x1000` `27→22`, `p95` `124→95`, `max` `262→204`, `coherence_ppm = 982_436`, 71 grupos).
- **Orçamento físico (`PAL.02.07-E`):** `map_storage_budget.sprite_vram_bytes = 1792` (56 tiles), `total_vram_bytes = 19008 <= 65536` (`vram_fits = true`).
- **ROM e evidências:** duas builds limpas idênticas `6574de3219e6d56a19a08140beece67dd71c8b3d79fcf149ab9ba5499e86b52e` (262.144 bytes); header `c5ce6f25ce3364916cc8853509011ad89e0095b7104edcd3aec5eb0a5e738caf`; relatório `644c8e67e2d12a4dab7679c7db3aeffeabd0c6c3bc131cff0ef31a51d7491366`. Captura BlastEm `cdec2118702fc93ada744e41ed0925ee5dd600e91fcbe94a5f7c5eb3cbc0c2d5`; prancha 5 estágios `b559a031a590f3dc3b2cdcca002ffa3a72636e47e59edd9aeda04287aa463ce`.
- **Limites:** PAL.02 segue opt-in; 86 opcodes continuam no-op diagnóstico em `--event-skip-unsupported`; homologação completa `PAL.02.07-F` e `PAL.02.08` seguem pendentes.

## Estado mais recente — 2026-12-22 — IN_PROGRESS

- Root cause de seleção corrigida: Project Core já expõe `character_index`, mas `IrActor` o descartava e `md06_compile` fixava `Actor1`/slot 0. IR 1.4 preserva o campo opcional; o compilador resolve o primeiro ator da party pelo ID, charset e índice reais. Build QA selecionou ator 1 → `Actor4`, índice 0. Ausências, nomes path-like e índices fora de `0..8` falham fechados.
- A candidata v3 atual aplica o plano a cópias de assets: exploração 5 assets, 759/759 tiles `[241,93,288,137]`; batalha 7 assets, 1.283/1.283 `[800,144,202,137]`; sem diagnósticos. Exploração inclui `Interior`, `Actor1` (perfil NPC legado), `Actor4` (líder selecionado), `System` e `System2A`; métrica BGR9 ainda registra tiles lossy e não é ΔOKLab.
- Duas builds limpas independentes por modo, com `--require-real-assets`, RTP real e `QA_AUTODEMO=0`: PAL.01 comparativa SHA `13428148fed892546d14ef346a64e0d32c763fc0e36792e5ece6cbfce9052a8d`; PAL.02 opt-in SHA `842f7fa387fa0707cdd243f46315697e35d107bd08e5af9dae4cd5730c0a2d82`; ambas 262.144 bytes e repetíveis. Headers `46dc53452372572341a40a1c7e0f43f892404267130e21d380e07f863a22b4fe` / `c53f077a8e7bc3077d22a7476bd4f6f5f48a0d0f8bf218a53f44a7ff8a26ee0e`; relatórios `9eb3b0c7512db3fc5c5c2665d08e2e72a11988dd9b7c313a1678604fd584d792` / `1ea174df4c28b4197b21acd3f6c09bdf856086ce35c42c8dc1fee5da8d6b3c2a`.
- Capturas sem cursor e prancha `2400×636` estão em `/home/joaofagner/.cache/sgd-maker/pal02-actor-selection-02b623b/`; prancha SHA `5819479bcd3b9dc1e741c0f3b188da3e65b736f619c4546c93d9554ee90489cd`. O ator líder agora usa Actor4, mas a ROM ainda mostra dois sprites contra três na referência RPG_RT, não mostra a porta inferior e desenha HUD adicional. A porta pode ser layer ou evento; a origem exata não está resolvida.
- O pipeline de eventos confirma outro gate estrutural: `CompiledPage` contém `graphic_name`, mas o codegen C não o emite; `main.c` usa um único `Actor1` slot-4 para todas as páginas gráficas. `map_storage_budget.sprite_vram_bytes=0` também não comprova o orçamento total de hardware. Vários candidatos, OKLab/continuidade temporal, allocator completo e paridade continuam pendentes.
- Em modo real, `md06_compile` agora seleciona o `IrMap` pelo ID do mapa escolhido e envia seus eventos ao MD04; o mapa sintético continua restrito à demonstração. Build diagnóstico opt-in de Map0002 compilou 19 eventos/20 páginas, 2 com gráfico, e registrou 86 no-ops explícitos para comandos sem suporte/alvos fora do mapa compilado. Header SHA `558fe13ed23110c1aeb49eddcd0a2fb3135e35aeea978f8c7ea29a43f0560fd2`; relatório SHA `79be1509fec638740b53269d18352585e30a00fde35cb93122cfb252a85164f6`; ROM diagnóstica SHA `a7ff90121be1d83ab64e89f2495451f29d94a89f3aca76dec050faaeba27e1aa`. A execução não prova renderização de gráfico de evento nem equivalência de script.
- Verificação: workspace raiz format/clippy/test passou; Clippy e testes passaram nos sete manifests MD. `cargo fmt --manifest-path` passa em md-ir/md-battle/md-event/md-audio e continua acusando divergências preexistentes em md-assets/md-map/md-gfx; sem formatação ampla. `make assets`, duas builds limpas por modo e `make test` passaram. PAL.02 permanece opt-in e `IN_PROGRESS`.
- Commits `46f008a0a15af60b5738976b3acea87f10d91323` e `4f112deae09e06ddde489c4605b99396a41d9901` foram publicados; `git ls-remote` confirmou o segundo como `refs/heads/main`, e o checkout local foi fast-forwardado. O push HTTPS falhou sem credenciais; a rota SSH publicada foi verificada. Os locks continuam ativos para as próximas tarefas.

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

## Atualização PAL.02 — quantização V2 e compilação candidata em memória

Esta seção substitui o estado operacional anterior acima. A coleta evoluiu para pedidos com histogramas de cores por tile e o plano já pode ser aplicado a uma cópia da imagem ChipSet e compilado através de `md-map`; a rota de saída ROM ainda não foi ativada.

- Em `md-gfx`, `ScenePaletteRequestV2`/`TilePaletteRequestV2` carregam histogramas BGR9, transparência, bancos permitidos e prioridade. O planejador determinístico refina paletas, calcula erro quadrático RGB3 com peso de luminância BGR9 e pode manter uma paleta baseline fixa; tiles só migram para outro banco quando o erro individual não aumenta.
- Em `md-assets`, o coletor abrange tiles realmente referenciados nas folhas inferiores/superiores, autotiles, água e C-animation; os IDs preservam origem espacial. A aplicação do plano valida cobertura única, índices opacos 1–15 e presença das cores de origem, preservando índice 0 para transparência.
- Comandos executados: `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets`; compilação de candidata via o mesmo `compile_maps` e atribuições por tile, somente em memória. Resultado: 334 pedidos atribuídos, PAL0/PAL1 = 241/93 tiles, 212 tiles com perda cromática, 243 cores-fonte remapeadas, erro ponderado total 111124→65127 (redução 41,3924%). Candidata: compilada, 282 padrões únicos e 2027/373 células nos bancos 0/1. Relatório SHA-256 `f40661930daca38a0ddecd5990af7401d92ae4b6f53a75e67dc08d2147c5d20b`.
- Grupos D1/D2/D5/D11 (blocos autotile 00/01/04/10): erro respectivamente 0→0, 13266→13266, 616→616 e 19716→0. Nenhum regrediu sob a métrica reportada; ela não mede OKLab nem certifica preservação visual.
- Estado de artefato: header/ROM real não foi substituído. Não foi feita reconstrução visual do candidato compilado nem comparação atual RPG_RT/BlastEm nesta fatia. Os anexos analisados contêm ilustrações e diagnóstico, não evidência visual da ROM gerada por esta revisão.
- Estado de verificação: `git diff --check`, `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings` e `TMPDIR=/dev/shm cargo test --workspace --quiet` passaram após as alterações: 365 aprovados, 0 falhas, 7 ignorados. Estado permanece `IN_PROGRESS` pelo gate visual/runtime.

### Reconstrução visual dos tiles compilados

O preview agora usa PAL.01 BGR9 como fundo do atlas e substitui somente os pixels dos tiles usados pelo mapa com índices 4bpp e CRAM PAL.02. Isso evita misturar pixels-fonte 8-bit em regiões não usadas com cores reconstruídas. Para cada pixel atribuído, a rotina converte CRAM→RGB8→BGR9 e falha se o valor BGR9 reconstruído divergir do banco selecionado. A aplicação também falha se duas identidades-fonte sobrepostas tentarem escrever bancos/índices diferentes; a build QA estrita passou com ambos os gates ligados.

A prancha D11 comparativa foi gerada por `python3 experiments/md08-real-rtp-graphics/tools/pal02_scene_palette_comparison.py`. Fonte ChipSet `Interior.png` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; saída `experiments/md08-real-rtp-graphics/build/comparison/pal02-d11-comparison.png` SHA-256 `abea163208e045bf627e916c2b84c61d1349457c34ac54a3deb0ab273340b025`. O crop contém todas as 48×64 posições físicas do bloco D11, mas pixels não referenciados na cena ficam na baseline PAL.01. A métrica D11 19716→0 cobre os tiles usados reportados, não cada pixel do crop inteiro.

Isso localiza melhor quantização e reconstrução, mas não prova composição BlastEm: a candidata ainda é compilada em memória e a ROM de produção usa PAL.01. A prancha não é a prancha obrigatória de cinco estágios com captura da candidata; runtime e RPG_RT equivalente continuam pendentes.

Após essa alteração passaram `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace --quiet` (365 aprovados, 7 ignorados, 0 falhas), `git diff --check`, o teste focado de paleta (4/4) e nova build QA/RTP estrita.

Commits locais: `ab6b4ef` e `99b738d`. Push permaneceu pendente: Git retornou `could not read Username for 'https://github.com'`; o conector de GitHub, usando o mesmo repositório, retornou 403 `Resource not accessible by integration` ao criar blob. A referência remota permaneceu em `ec9f3746e8ff393a9b64bab0891f7003af01876d`; nenhum push foi confirmado.

## Correção de auditoria do consumidor runtime e compilação opt-in

Inspecionei novamente `experiments/md08-real-rtp-graphics/src/main.c`: a exploração carrega PAL0, PAL1, PAL2 e PAL3 nas linhas 325–328, e o desenho preserva os bits de paleta nas células BG_A/B nas linhas 351–357. A hipótese anterior de ausência de carga PAL1 estava errada e foi retirada.

Implementado `--scene-palette-v2` no compilador e `MD08_SCENE_PALETTE_V2=1` no Makefile experimental. O modo continua opt-in; o fluxo padrão permanece PAL.01. Ao ativar, o compilador coloca as paletas V2 em `md08_explore_pal0/pal1` e usa `compile_maps` com os índices/bancos remapeados. C-animation é restrita a PAL0 porque o overlay de animação do runtime escreve seus tiles com PAL0 explicitamente; o compilador emite os frames remapeados do candidato. Teste focado confirma que os quatro frames permanecem nesse banco.

Executado contra a fixture QA e RTP com `--require-real-assets --scene-palette-v2`, usando saídas isoladas `build/md06_assets_scene_v2.h` e `build/md06_budget_report_scene_v2.json`: modo `scene_palette_v2_baseline_protected`, 334 requests, bancos [241,93,0,0], cells [2027,373,0,0], 282 padrões. Header SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report SHA-256 `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. Ainda é uma saída de cabeçalho; falta compilar e executar uma ROM candidata.

### Relatório dos anexos e ponto atual do conversor

O relatório textual anexado diagnostica uma rampa lilás que perde tons intermediários no estágio de quantização BGR9 e recomenda preservação de rampa/contraste por material. A imagem de fluxo de PAL.02 propõe parser da paleta original, planejamento simultâneo da cena, quantização em tiles 8×8 e allocator; a imagem da parede D11 é um exemplo explicativo esquemático, não uma captura de origem verificável. A primeira prancha do histórico (cinco estágios) ajudou a atribuir a primeira diferença ao estágio de paleta, mas não elimina diferenças posteriores do renderer.

Neste checkout, paramos após implementar e medir a primeira versão quantizada de PAL.02 sem ligá-la à ROM. O gargalo anterior (205 requests exatos sem banco) foi removido através de remapeamento, com redução agregada de erro e ganho mensurável para o grupo D11, mas 212 tiles continuam lossy e a função de custo é uma proxy BGR9. Pendem gates Rust, prancha baseada nos pixels compilados e visualização runtime da mesma ROM comparada ao RPG_RT. Nenhuma alegação de PASS visual ou de conversão fiel de todo o ChipSet é feita.

## Atualização 2026-12-21 — build reproduzida e gate BlastEm isolado

- Build repetida após `make clean` em worktree isolada com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make all QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1`: concluída. ROM de 262144 bytes SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, idêntica à build candidata anterior.
- Header candidato SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório SHA-256 `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. Modo `scene_palette_v2_baseline_protected`; 334 pedidos atribuídos, PAL0/PAL1 241/93 tiles, PAL2/PAL3 0, 282 padrões únicos.
- Teste de runtime por BlastEm via Xvfb `:136` chegou à janela, mas o backend mostrou `Failed to set vsync to off: That operation is not supported`. Depois de dispensar a mensagem, a captura ficou preta. Arquivos `out/captures/pal02-blastem-first-boot.png` e `pal02-blastem-after-dismiss.png` são evidência do bloqueio técnico, não da ROM executada corretamente. Runtime visual e comparação equivalente RPG_RT permanecem BLOCKED.
- A API/planejador já escolhe atribuições por tile 8×8 com bancos permitidos; nesta fixture a restrição está em PAL0/PAL1 para o mapa, mantendo paletas de ator/UI separadas no runtime. O modo V2 continua opt-in e baseline protegida. O resultado ainda traz conflitos diagnósticos e tiles lossy, então não há alegação de qualidade sem perdas ou de melhoria visual homologada.
- Próxima tarefa executável: ajustar a configuração/backend de sincronização de BlastEm dentro de Xvfb QA, produzir frame visível da ROM com SHA acima e a captura equivalente do RPG_RT; então avaliar diferenças, aplicar regressões por grupo e revisar conflitos de alocação. Não ativar V2 por padrão nem marcar PAL.02 como PASS antes desses gates.

## Addendum 2026-12-21 — runtime visual PAL.01/PAL.02

A configuração isolada do BlastEm resolveu o gate do backend: `video.gl off`, `video.vsync off` em `$HOME/.config/blastem/blastem.cfg` temporário, mais `SDL_AUDIODRIVER=dummy` para que o container sem dispositivo de som pudesse abrir. Não foi usado HOME global. O renderer SDL2 apresentou a ROM na sessão Xvfb `:136`.

Foram capturadas cenas de exploração da mesma revisão/build do projeto em dois modos:

- PAL.02 candidata, ROM SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`: `out/captures/pal02-blastem-sdl-fallback-dummy-audio.png`.
- Baseline PAL.01, ROM SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`: `out/captures/pal01-baseline-blastem-exploration.png`.
- Prancha lado a lado baseline → candidata: `out/captures/pal01-pal02-side-by-side.png`.

Hashes das capturas: PAL.01 `7d4d3835cb3c4e03f1f88028d3489c03fa84ba24bc57fd804bd41d20b96d3931`; PAL.02 `ae5ebbb17c47a2443608b9aa82541d7eb501ac19218186564d2b3f869044ab08`; lado a lado `5016307cc9aa0bf02cbe8e15cb8140e31dbbbed85215d4efbdbf6d0e168f0b18`.

As capturas mostram que ambas as ROMs carregam a cena; a paleta da candidata altera visivelmente tons de parede/piso, mantendo geometria e composição geral. A comparação é BlastEm baseline vs candidata e não RPG_RT vs Mega Drive. O screenshot V2 foi feito com áudio SDL dummy, então nada aqui verifica saída audível, XGM2 ou batalha. Paridade RPG_RT, avaliação cromática D1/D2/D5/D11 em cenas equivalentes e PASS global permanecem pendentes.

## RPG_RT fixture reference capture

RPG_RT.exe was launched under Wine from the disposable QA fixture after setting `RuntimePackagePath` in a task-specific Wine prefix to the installed RTP. The captured frame `out/captures/rpg-rt-pal02-fixture-kadokawa-138.png` SHA-256 `73d846166ec8f84edb796a8af1ed4c1055068a815a06815b3380944a946098c4` shows the corresponding interior/vegetation scene. A diagnostic montage against PAL.02 is `out/captures/rpg-rt-vs-blastem-pal02-tiles.png`, SHA-256 `2f2b38c29fc519c3f02ef67b98d378db5edadc521fa0abd46a157d6b9b430904`.

This closes the capture-availability issue, but not the strict visual-equivalence gate: RPG_RT shows the original party sprites and no Mega Drive HUD, while the BlastEm runtime uses its current two-character scene/status overlay, and the viewport scales differ. The montage can guide tileset color/structure review but cannot establish runtime parity. Follow-up needs a matched camera/map/event state, a cropped tiles-only comparison, and then separate HUD/entity comparison. No audio claim is made.

## PAL.02 contract validation hardening — 2026-12-21

The audit's architecture diagram separates scene requests, planning, tile compilation, and runtime. Inspection of the current consumer found a gap at the boundary between planning and tile compilation: it checked plan schema, assignment count, tile IDs, index range and overlapping pixels, but did not verify scene identity, whether the assigned bank was allowed by that tile's request, whether transparency metadata was preserved, or whether mappings contained exactly the requested source colors. A complete-looking plan from another scene or a forged plan could therefore reach compilation.

`apply_scene_palette_plan` now fails closed on those mismatches, checks the v2 request schema and four-bank shape, requires each assigned bank to be in that tile's allowed mask, preserves transparency, rejects duplicate/extra/missing source-color mappings, and ensures indices refer to used 4bpp entries in the selected bank. This is a contract integrity fix; it does not change palette fitting, bank allocation, source images, or the default PAL.01 output.

Negative test `scene_palette_application_rejects_plan_scene_bank_and_transparency_mismatches` covers wrong scene, forbidden bank, changed transparency and an unexpected source color. Passed focal scene-palette tests (6), `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `TMPDIR=/dev/shm cargo test --workspace --quiet` (365 passed, 7 ignored, 0 failed). Real-asset `make assets` passed with `--require-real-assets` both in baseline mode and with `MD08_SCENE_PALETTE_V2=1`; the latter still reported 334 assignments (PAL0/PAL1 241/93), 212 lossy tiles and distance 65127.

Remaining PAL.02 architecture work is substantial: expose source asset provenance and stable tile identity in the versioned request, replace free-form diagnostics with typed diagnostics, plan all simultaneously visible resources (map, actors, HUD, fonts and animation), and evaluate OKLab/BGR9 and group regressions. Current runtime constraints still permit only PAL0/PAL1 for map assignment. No visual parity, complete four-bank allocation, or PAL.02 PASS is claimed.

## PAL.02 v3 provenance contract in the real collector — 2026-12-21

Implemented `sgd.scene_palette_request.v3` and `sgd.scene_palette_plan.v3` in `md-gfx`. The request carries explicit RM2K3 asset category, logical name, SHA-256 and origin (project or indexed RTP root), plus tile region/index, color histogram, allowed bank mask, explicit transparent index and semantic priority. The plan preserves the complete tile identity and returns typed diagnostic codes. Machine-local absolute paths are excluded from the wire contract.

`md-assets::collect_scene_palette_request` now emits v1/v2 compatibility views and a provenance-rich v3 request. `md06_compile` uses the v3 planner with the existing protected PAL.01 baseline and adapts assignments back to `PaletteTileSource` only at the `md-map` boundary. The real Map0002 QA report records schema v3, the original ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, project origin, 334 stable source-tile identities, and an empty typed diagnostic list. Header SHA remains `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report SHA is `660d68e32bc723b14f19bfef58a9695881760a7e0a6e3bea3fff81b22c0e1443`. Existing quantization results remain 241/93 tiles in PAL0/PAL1, 212 lossy tiles, weighted distance 65127.

Validation: `md-gfx` tests 14/14 and Clippy all targets passed; `md-assets` tests 42/42 and Clippy all targets passed; root workspace fmt/Clippy/tests passed (365 passed, 7 ignored). Strict `make assets` with `--require-real-assets --scene-palette-v2` passed. The legacy adapter and current request only include the Map0002 ChipSet: simultaneous actor/UI/font assets are not yet in the scene request, and PAL2/PAL3 are still not assignable to map tiles. PAL.02 stays IN_PROGRESS and visual RPG_RT parity remains open.

### Captura BlastEm atual da candidata v3 — 2026-12-21

- Confirmei antes da execução que `experiments/md08-real-rtp-graphics/out/rom.bin` na worktree isolada tem 262144 bytes e SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, igual às duas builds limpas da revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3`.
- Executei esse binário com o container QA já existente `md08-blastem-xdo:local`, em Xvfb isolado `:170`; a captura foi feita por FFmpeg do host a 800×600. PNG `experiments/md08-real-rtp-graphics/out/captures/pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. A inspeção visual mostra o interior, personagens e HUD renderizados.
- Um frame diagnóstico separado, SHA-256 `8e86e4c1669fe97e48aa0cf4a8223f7f490be32c7f6d7340ec1cd7a07c6404c4`, registra o primeiro erro do runner: HOME temporário parcial impediu criar os diretórios de cache/save. A nova execução montou o HOME temporário completo e abriu a cena. Os dois containers/Xvfb da tarefa foram encerrados; processos preexistentes ficaram intactos.
- A ROM avulsa já presente na raiz da worktree tem SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331` e é de outra candidata; não foi usada como evidência. Os caminhos antigos de captura PAL.01/PAL.02 citados em registros anteriores não foram encontrados neste checkout e não foram reutilizados.
- O resultado comprova renderização da candidata em BlastEm, não paridade equivalente com RPG_RT, áudio XGM2, batalha, SRAM, cobertura de todos os assets nem a prancha obrigatória de cinco estágios. PAL.02 e MD08 continuam `IN_PROGRESS`.

### Prancha PAL.02 de cinco estágios — 2026-12-21

O script existente `experiments/md08-real-rtp-graphics/tools/md08_map_evidence_board.py` foi reutilizado com `--scene-preview` e `--autotile-block 10` (D11, usado em seis padrões do Map0002). A prancha `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-pal02-v3.png` (2000×1670) tem SHA-256 `0324b401ad2d8e24797ec0feb1627dca84b07f2bd9e19aac1860029270e297ca`. Ela compara a mesma região D11 nas etapas original, baseline BGR9 e preview dos tiles 8×8 remapeados pela cena PAL.02, e termina na captura BlastEm. O estágio 4 usa `chipset_4_tiles_scene_palette_v2.png` recortado pelas coordenadas RM2K3 originais, não o preview PAL.01. O cabeçalho associa a fonte `Interior` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` à ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`.

O painel inferior inclui o RPG_RT estável existente da mesma fixture/Map0002 (PNG SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`) e a captura PAL.02 recém-gerada. A composição não é temporalmente equivalente: posição/quantidade de personagens, HUD e escala diferem. A prancha é rastreio do asset e diagnóstico visual; não comprova paridade estrita. O screenshot BlastEm atual é evidência visual válida da ROM identificada, mas não valida áudio XGM2 nem batalha/SRAM.

## MD08.01 / PAL.02 — reconciliação da auditoria e evolução de arquitetura — 2026-12-21

As duas imagens e o texto anexado descrevem corretamente a limitação histórica da PAL.01 e propõem um fluxo adequado para PAL.02. Ao comparar com o checkout atual, algumas frases precisam ser atualizadas para não atribuir ao código atual um problema já parcialmente corrigido:

- A PAL.01 continua sendo a baseline preservada: 32 padrões, 187 células, 748 quadrantes, 47.872 pixels opacos, zero divergências de reconstrução, 100% dos quadrantes da amostra no PAL0 e 17.767 pixels usando códigos BGR9 descartados. As métricas de contraste, luminância e ΔOKLab por padrão permanecem no relatório PAL.01 original.
- O coletor PAL.02 atual não quantiza o ChipSet inteiro. `collect_scene_palette_request` percorre as camadas do mapa e coleta somente tiles 8×8 referenciados, incluindo variantes de autotile e frames de água/C-animation. Em Map0002 QA isso resulta em 334 identidades estáveis do ChipSet `Interior`; uma cor presente apenas fora desses tiles não pode influenciar o pedido. O teste `scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity` agora cobre esse caso negativo.
- A execução PAL.02 opt-in já planeja atribuições por tile em PAL0/PAL1 (241/93). PAL2/PAL3 não estão livres para os tiles do mapa no arranjo atual do runtime. A máscara `0b0011` é uma restrição da composição atual passada pelo compilador; não define posse permanente de bancos por categoria nem deve virar regra universal.
- O contrato v3 de `md-gfx` já representa categoria/nome/hash/origem do asset, região e índice estáveis do tile, histograma e frequência, transparência, máscara permitida, prioridade e diagnósticos tipados. Porém o coletor integrado ainda declara somente o ChipSet do mapa: sprites ativos, HUD, fontes e recursos de batalha não entram juntos no mesmo pedido. O planner v3 ainda adapta para o quantizador V2 ponderado em RGB3/luminância BGR9; não otimiza em OKLab.
- A reconstrução exata dos índices e dos dados CRAM confirma integridade depois da quantização. Ela não recupera cores descartadas nem comprova composição visual equivalente a RPG_RT. O ganho de rampas medido na PAL.01 permanece registrado, e a última heurística de desempate sem mudança de paleta não deve ser descrita como melhoria adicional.

### Contratos e ordem da próxima fatia

Manter `ScenePaletteRequestV3`/`PaletteAssignmentPlanV3` como contratos atuais. Antes de acrescentar uma versão nova, estender o `Scene Asset Collector` para fechar os recursos simultâneos de cada cena a partir das seleções reais do projeto e das cargas do runtime: ChipSet/tilemap e animações; CharSet e fontes visíveis; System/System2 e HUD; e, em uma cena de batalha separada, BattleCharSet, Monster, Backdrop, Battle/Battle2, Weapon e demais recursos realmente ativos. Cada tile continua 8×8 e identificado pela origem. Restrições de bancos devem descrever coexistência e vida útil no runtime, sem fixar PAL0–PAL3 a materiais.

O próximo planejador deverá continuar determinístico e manter baseline PAL.01 como comparador. Antes de ativar qualquer alocação maior, registrar por grupo: frequência e cores de origem, cores descartadas, erro médio e p95, contraste adjacente, amplitude de luminância/rampa, transparência, integridade da reconstrução e custos CRAM/VRAM/RAM/DMA. Quantização perceptual OKLab diretamente para BGR9, agrupamento, alocação completa dos quatro bancos e dithering ficam como etapas graduais; Color Cycling, Shadow & Highlight e atualizações H-Blank continuam fora desta fatia.

### Gate de revisão e homologação

`git diff --stat 28871fa..954aaed` foi executado: quatro arquivos, todos documentação, 41 inserções e nenhum input de build. As mudanças posteriores a `954aaed` que introduziram PAL.02 v2/v3 alteraram o planner Rust e o caminho de build opt-in; a candidata correspondente foi compilada duas vezes a partir da revisão de código `50f9611`, com SHA ROM repetido `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, ligado à captura BlastEm e ao manifesto. O HEAD `afad886` depois dessa revisão alterou documentação/gerador da prancha, não o binário; este incremento acrescenta apenas uma regressão sob `#[cfg(test)]`, sem mudança de produto ROM. As capturas atuais são válidas para esse SHA, mas a comparação equivalente RPG_RT, a cena completa, áudio XGM2 e paridade visual permanecem gates abertos. Status PAL.02/MD08: `IN_PROGRESS`.

## Atualização PAL.02 — coleta conjunta por cena — 2026-12-21

A leitura e implementação agora cobrem os recursos que o compilador/runtime atual efetivamente seleciona em duas cenas separadas, sem adicionar novo schema:

- Exploração Map0002: 334 tiles do ChipSet `Interior`, 288 tiles dos 24 frames de Actor1 usados pelo herói e NPC, 17 tiles de UI derivados de System e 120 tiles do System2A carregado pelo runtime. Total: 759 pedidos e 759 atribuições, distribuídos `[241, 93, 288, 137]` em PAL0–PAL3, com zero diagnósticos tipados.
- Batalha da tropa selecionada: 800 tiles do backdrop já adaptado a 320×160, 144 tiles das poses carregadas do grupo, 202 tiles dos Monsters Horse/Mantis e os mesmos 17 tiles System + 120 System2A. Total: 1.283 pedidos e 1.283 atribuições, distribuição `[800, 144, 202, 137]`, zero diagnósticos.
- Identidade e proveniência vieram do projeto/RTP real. Os bancos permitidos refletem o uso simultâneo nesta implementação e não uma reserva universal por categoria. O texto continua usando a fonte embutida do SGDK; esse requisito gerado não foi falsamente atribuído a um PNG do projeto/RTP.
- O adaptador para `md-map` agora filtra identidade, diagnósticos e distância ponderada para o subconjunto de tiles do mapa. No Map0002, o resultado continua em 334 tiles, PAL0/PAL1 241/93, 212 tiles lossy e distância ponderada do mapa 65.127. A distância agregada da cena exploração é 1.705.727; a da batalha é 3.119.340. Esses valores medem a heurística atual, não ΔOKLab.

O modo `--scene-palette-v2` continua aplicando a paleta conjunta somente aos tiles do mapa. Os planos v3 de atores, UI, backdrop e monstros ainda são diagnósticos e não alimentam os pixels compilados; nenhuma melhoria visual dos demais assets é alegada. A baseline PAL.01 permanece intacta: 32 padrões, 187 células, 748 quadrantes, 47.872 pixels opacos, zero divergências, 748 quadrantes PAL0 e 17.767 pixels com cores BGR9 descartadas.

Verificação real executada com `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm MD08_SCENE_PALETTE_V2=1 make -C experiments/md08-real-rtp-graphics assets`; o alvo passou `--require-real-assets` ao `md06_compile`. Header SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório atualizado SHA-256 `ccaa41543b09b7074ab1226a10e73f61fda15b6993fbf982b69d0b6672d18d12`. `QA_AUTODEMO=0 make -C experiments/md08-real-rtp-graphics build` gerou ROM de 262.144 bytes, SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; o header após a atualização posterior do relatório continuou byte-idêntico. Captura BlastEm existente com esse mesmo SHA: `out/captures/pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. O novo runner Docker não capturou outro frame porque o daemon ficou sem responder; o wrapper temporal da tentativa encerrou e não deixou container nem Xvfb próprios ativos.

Foram localizados e inspecionados os helpers QA reutilizáveis na worktree MD07: `scripts/start-qa-desktop.sh`, `scripts/stop-qa-desktop.sh` e `scripts/qa_helper.py` (Xephyr gerenciado, xdotool, FFmpeg x11grab, timeouts e encerramento gradual dos processos lançados pela sessão). No ambiente existem Xvfb, Xephyr, Wine, xwd, FFmpeg e xdotool, além das imagens Docker `md08-blastem-xdo:local` e `md00-blastem-emu:latest`; não existe executável BlastEm no PATH do host. A sessão tem BlastEm/Xvfb preexistentes sem ownership desta QA; nenhum foi encerrado. Não foi obtida captura RPG_RT equivalente.

Validação desta alteração: `cargo fmt --all -- --check`, `cargo clippy --manifest-path integrations/md-assets/Cargo.toml --all-targets -- -D warnings`, suíte `md-assets` (43 aprovados), `cargo clippy --workspace --all-targets -- -D warnings` e `TMPDIR=/dev/shm cargo test --workspace --quiet` (365 aprovados, 7 ignorados) passaram. PAL.02 e MD08 continuam `IN_PROGRESS`; próximo gate é aplicar os planos não-map ao compilador de sprites/UI sem perder a fonte SGDK e gerar métricas/regressões por grupo antes de declarar qualquer ganho visual.

### Rebuild limpo da revisão multiasset commitada

O commit `a900c46844656383ae7e522ad457869c440daaa3` foi exportado por `git archive HEAD` a `/dev/shm` e compilado duas vezes, limpando `out/` e `build/` da cópia antes de cada execução. `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make all QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1` passou com assets reais obrigatórios e RTP. As ROMs têm 262.144 bytes e SHA-256 idêntico `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; `EXTRA_FLAGS` ficou vazio. Header `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; JSON `ccaa41543b09b7074ab1226a10e73f61fda15b6993fbf982b69d0b6672d18d12`.

A captura BlastEm existente tem SHA `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c` e metadata de ROM idêntico; continua válida para o binário reproduzido. A primeira tentativa de frame novo falhou quando o daemon Docker parou de responder; a execução posterior em Xvfb `:177` gerou a captura abaixo. A comparação RPG_RT/BlastEm equivalente segue pendente. A coleta conjunta ainda não é consumida pelos renderers não-map; PAL.02 permanece `IN_PROGRESS`.

### Captura renovada sob Xvfb sem CUA

O runner `md08-blastem-xdo:local` foi iniciado em container próprio contra Xvfb host `:177`, usando a ROM reproduzida no diretório temporário e sem montar o projeto/RTP. BlastEm apresentou um modal de VSync não suportado; após dispensá-lo via xdotool, o frame de exploração foi capturado por FFmpeg x11grab. `out/captures/pal02-v3-a900-xvfb.png` mede 800×600, SHA-256 `e6c49aab575e66f5f40989442e39b202bc8ab1dfe427f61ed9b7be951bcd9b77`; a ROM associada mede `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. Inspeção visual mostra interior, personagens e HUD. O container com nome exclusivo e o Xvfb desta tarefa foram encerrados graciosamente e não aparecem na verificação de processos posterior. A captura comprova renderização de exploração, não paridade com RPG_RT, áudio, batalha ou consumo das paletas planejadas por sprites/UI. PAL.02 segue `IN_PROGRESS`.

### Atualização PAL.02.07-A — build diagnóstico com gráficos de evento e rastreio de tiles

- O worktree local adiciona IDs determinísticos de CharSet por evento, slots VRAM por evento gráfico, metadados de página e resolução C por `graphic_asset_id`/direção/padrão. Também preserva os atributos VDP por quadrante na tabela de C-animation.
- `trace_map_cells` e `build_map_tile_trace` foram exercitados no build real Map0002: 300 células, zero diagnósticos de índice/transparência/endereço. O relatório aponta 19 eventos, 20 páginas, dois eventos gráficos e assets `Actor1`/`Object1`; reserva 2 slots, 24 tiles/768 bytes para gráficos de evento.
- Build SGDK de diagnóstico em worktree Git completa, com fixture QA/RTP real, `QA_AUTODEMO=0`, PAL.02 opt-in e `--event-skip-unsupported`: ROM 262144 bytes SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`, header `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`, relatório `9e5f6e9d32de445be8305da46f3f3112ff846ec420e10895e14fce4825feec23`. Orçamentos computados ficam dentro dos limites declarados pelo modelo; não são medições de hardware.
- O build continua diagnóstico: 86 comandos ainda viram `OP_NOP`. Nenhuma captura BlastEm ou RPG_RT equivalente foi feita para essa ROM; não há prova visual de que a porta foi corrigida nem de paridade dos móveis/vegetação/HUD. Manter `IN_PROGRESS`.

### Revisão pré-publicação 2026-12-28 — máscaras completas e slots por mapa

- O trace agora compara os 64 bits da máscara de transparência da região original com a máscara do tile compilado após H/V flip do VDP; divergências de pixels são contadas mesmo quando origem e destino têm o mesmo total transparente. Testes cobrem contagens iguais com posições deslocadas e máscara equivalente após flips H+V.
- MD04 reinicia slots VRAM por mapa e rejeita mapa com mais de 32 eventos ativos; MD06 reserva `max(slot)+1` slots porque apenas um mapa está residente. JSON compilado legado sem páginas gráficas recebe defaults seguros; conjuntos antigos com gráficos falham explicitamente e pedem recompilação, pois não trazem a tabela runtime de assets/frames.
- A ausência de `name` na tabela runtime não impede resolução: `asset_id` é validado como índice denso, `event_graphic_frames` mantém a ordem de assets e `md08_event_graphic_tiles[asset_id]` é a tabela de recurso. O nome do CharSet continua no relatório de provenance. A transparência RM2K3 é aproximada no encoder por stipple determinístico; o VDP não tem alpha.
- Pendente: não há cap/culling por scanline para as 20 sprites de hardware; 86 comandos seguem `OP_NOP` só no modo diagnóstico. O build/trace não homologa porta, móveis, prioridade, paridade visual, SRAM ou áudio. PAL.02 continua opt-in/`IN_PROGRESS`.
- Rebuild completo em worktree Git descartável: ROM 262144 bytes SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`, header `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`, relatório `456882c0e36a518835f7bc1221ef77292cf8d7e18b00faf9028cb633709e90d5`. Map0002 tem 300 células; as 1.720 máscaras de primeira região apresentam zero divergências e `map_tile_trace.diagnostics=[]`. Assets e eventos mantêm as contagens anteriores; 86 comandos seguem explicitamente no-op diagnóstico.

### Follow-up 2026-12-28 — C-animation trace usa o overlay de runtime

- O trace agora recebe a mesma tabela C-animation que `md06_compile` seleciona para o header (`scene_palette_v2` ou tabela de baseline). Para mapas com animação, valida 48 tiles; calcula a VRAM do overlay por bloco/quadrante e compara todas as quatro máscaras de frame após flips H/V. Teste sintético `c_animation_trace_uses_runtime_vram_slots_and_checks_all_frames` passou.
- Rebuild estrito de diagnóstico com cópia QA marcada criada por `scripts/qa_helper.py` (workspace `md08-pal02-main-push-final-20261228-102036-104040`, source manifest `sha256:3b7bf938aaa496b595b2a278bc99b69f0da0b165d6ada78ba6018d9925163bbf`), RTP real, `QA_AUTODEMO=0`, PAL.02 opt-in e `--event-skip-unsupported`: ROM 262144 bytes SHA-256 `277deaa91c5855848116e36307fdcdfa561bd96d7826a7ea6eb2f06c33594b1d`; header `21239bea513d219bb0479f5433de670e7f56c4ccbe805759d3d935e77545d000`; relatório atualizado `a2bc8345d071725c45f4245af615ef587a395cafb25f17501bc85830c7373bee`.
- Map0002 contém uma célula C-animation: 300 células no total, 1.720 registros/quadrantes, 1.732 máscaras-fonte e 1.732 máscaras de frame compilado; quatro quadrantes usam `c_animation_overlay`. As 1.732 comparações têm zero divergências e `map_tile_trace.diagnostics=[]`. Exemplo observado: célula `(10,4)`, quadrante `top_left`, tile VRAM 302, byte 9664. Esses dados comprovam o trace contra a tabela compilada, não equivalência visual com RPG_RT.
- O relatório mantém 19 eventos/20 páginas, dois assets/eventos/páginas gráficas, dois slots, 24 tiles/768 bytes VRAM e 86 comandos como `OP_NOP` somente no modo diagnóstico. Sem captura BlastEm/RPG_RT para essa revisão; PAL.02 continua opt-in e `IN_PROGRESS`.

### Fechamento 2026-12-28 — PAL.02.07-F (modo estrito, SRAM cold boot, áudio XGM2 e Drive) — PASS

- **Modo estrito (`MD08_EVENT_SKIP_UNSUPPORTED=0`):** implementados `OP_SET_FACE`, `OP_INPUT_NUMBER`, `OP_TINT_SCREEN`, `OP_PICTURE_OP`, `OP_MOVE_EVENT`, `OP_SET_MENU_ACCESS`, `OP_CALL_COMMON_EVENT` e `compile_events_with_transfer_targets` em `md-ir`/`md-event`/`md-assets`/`event_vm.c`. `Map0002` e `Map0003` compilaram em modo estrito com `unsupported_event_command_count = 0` (sem `OP_NOP` diagnóstico).
- **Determinismo:** duas builds limpas independentes (`QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1 MD08_EVENT_SKIP_UNSUPPORTED=0`) produziram ROM byte-idêntica de 262.144 bytes SHA-256 `2b252765772954c52a09ca2e86bd90e9f6aeebf5edbd20cec82e91afab8f800e`; header `3cefa743c4052e26fcfffaf2dec6d8fa6480feea559359752d1235f2f0e03e58`; relatório `20fab1b2ab334e4a5c6a695502902bdc905ecbca732f9b96f5694e2374fd1e94`.
- **SRAM cold boot no BlastEm:** `SAVE SRAM` + encerramento limpo (`xdotool windowclose`) gravou `save.sram` (`32.768` bytes, SHA-256 `4a7864e0536f950f9e90532ed7ba366d56ee7362cf036a2eb1dcc745b1f09331`); novo container (cold boot) carregou `save.sram` e exibiu `LOADED SLOT 1 (LV1 50G)` (`6fe7320f...`).
- **Áudio XGM2 audível no BlastEm:** captura PCM direta (`SDL_AUDIODRIVER=disk`) + canais YM-2612 (`blastem -y`) e MP4 final (`blastem-strict-gameplay.mp4` SHA-256 `ed201b6e...`) medidos em `mean_volume = -24.1 dB`, `max_volume = -13.4 dB` (FM 0–2 e DAC/SFX canal 5 ativos).
- **Prancha 5 estágios e capturas estritas:** prancha `md08-map-five-stage-pal02-07f-strict.png` (`436ab44a...`), exploração (`04127fd4...`), menu limpo (`7f0b61f0...`), batalha (`46d9ce6c...`). PAL.02 permanece opt-in (`MD08_SCENE_PALETTE_V2=1`), com `PAL.02.07-F` fechado em `PASS` para iniciar `PAL.02.08`.

### Consolidação 2026-12-28 — PAL.02.08 (reconciliação de consumidores VM e ativação padrão PAL.02) — DONE

- **Matriz transparente dos 7 opcodes estendidos (auditoria `sgd-maker03.md`):**
  - **Consumidores reais em `main.c`/VDP:** `OP_SET_MENU_ACCESS` (bloqueia `BUTTON_B` com `BSFX_ERROR`), `OP_INPUT_NUMBER` (prompt numérico interativo em `WINDOW`), `OP_SET_FACE` (cabeçalho `[FaceName #idx]` na caixa de diálogo; portrait 48×48 fora do escopo VRAM) e `OP_TINT_SCREEN` (escala BGR9 real em `PAL0..PAL2` via `vm_apply_bgr9_tint`, testada em `event_vm_menu_test.c`).
  - **Estado/espera parcial (sem alegar paridade completa RM2K3):** `OP_PICTURE_OP` (estado + espera cooperativa em `MovePicture`, sem layer de Picture PNG), `OP_MOVE_EVENT` (alvo/passos registrados, sem MoveRoute completo) e `OP_CALL_COMMON_EVENT` (ID registrado, sem compilação de CommonEvents em MD04).
- **Ativação padrão PAL.02:** `MD08_SCENE_PALETTE_V2 ?= 1` promovido a padrão no `Makefile` após regressão limpa em `Map0002` e `Map0003` (`unsupported=0`, `trace_diags=0`, `vram_fits=true`); fallback `PAL.01` preservado em `MD08_SCENE_PALETTE_V2=0` e validado em `make palette-audit` (`47.872` pixels, `0` divergências).
- **ROM consolidada determinística (2 builds limpas `make clean && make QA_AUTODEMO=0`):** SHA-256 `a2a73191a34b017ca49294bfcbf076f8ec12332f03850462581253527e4f57b1`; capturas BlastEm exploração (`7bd01ce7…`), menu (`5e1a8a3a…`), batalha (`817b7034…`) e prancha 5 estágios (`6db5fda7…`). `PAL.02.07-A` e `PAL.02.08` fechadas como `DONE`.

### Auditoria visual `sgd-maker04.md` (2026-12-28) — fechamento definitivo de sprites 3×4, banco único 2×2 e captura sem HUD

- **Sprites 3×4 e transparência:** auditoria pixel-a-pixel dos 3 CharSets (`Actor4[0]` 2970 px, `Actor1[0]` translúcido 1471 px, `Object1[0]` 2835 px) confirmou `lost_opaque = 0` e `gained_opaque = 0` em todos os 12 frames (4 direções × 3 padrões, ordem column-major do VDP verificada pelo novo teste sintético `synthetic_3x4_sprite_orders_12_distinct_tiles_column_major_for_all_12_frames`). O pontilhado em `ev 11` (`Actor1`) decorre do flag `translucent = true` do projeto RM2K3.
- **Banco único OKLab nos sprites 2×2:** `md06_compile.rs` agora pontua `PAL0` vs `PAL1` em OKLab sobre todos os pixels opacos do tile 16×16 original e remapeia os 4 quadrantes no banco vencedor (`md08_event_tile_palettes = [1, 1, 1, 1, 0]`), restaurando o livro `diary79` em vermelho (`PAL0` `0x022C`).
- **Captura equivalente sem HUD (`QA_HIDE_HUD=1`):** ROM padrão determinística `d93c0f6883154417b06ef1d8c19b725005280ef2c54c46e1dd31d7769a7dce45` (2 builds limpas), ROM QA sem HUD `50d9f054…`, captura sem HUD `08555fa2…`, prancha 5 estágios `d272dfe4…`, MP4 com movimento nas 4 direções + áudio XGM2 `ae957b2b…` (`-24.1 dB` médio / `-12.9 dB` pico).

### Rodada final MD08 (`sgd-maker05.md`, 2026-12-28) — batalha, cursor, transição VDP, menu e exploração fiel ao RM2K3

- **Herói na batalha e cursor:** removido `hflip = TRUE` indevido em `append_battle_hero` (Brian olha para a esquerda de frente para os inimigos, fiel a `BattleCharSet/Man2 A.png`); adicionado `hflip = TRUE` + troca de colunas em `draw_system2_menu_cursor` (mão de `System2A` aponta `→` para a opção selecionada).
- **Exploração fiel ao RM2K3, transição limpa e menu:** exploração agora inicia sem HUD artificial no topo (`VDP_setWindowVPos(FALSE, 0)`); `enter_battle_scene`/`enter_explore_scene` usam `VDP_setEnable(FALSE)` durante carga de VRAM/planos/paletas e reabilitam no VBlank; `render_battle_ui` removeu `VDP_clearTextAreaBG` redundante; menu preserva sprites na metade superior visível (`screen_y + h <= 96`, mantendo escada, livro vermelho e NPC).
- **Fail-closed e VRAM reconciliada:** removidos `.unwrap_or(...)` silenciosos em `md06_compile.rs`; reconciliados `map_storage_budget.total_vram_bytes = 19.008 B` (29,0%) vs `explore_budget.total_vram_bytes = 32.096 B` (49,0%). ROM determinística final `c00be6a9c7b31958f3fb54b31a0da8e2082d4d352cb01e0e544341486920c6f8`, capturas `254fc59a…` (exploração), `0957888c…` (menu), `5b5dfcb5…` (batalha), `2e426e4a…` (prancha) e `ec6a4030…` (MP4 `-24.1 dB` / `-12.6 dB`).

### Fechamento final MD08 (`sgd-maker06.md`, 2026-12-28) — UI de batalha 0 flicker e VRAM/DMA exatos

- **UI de batalha estável:** `draw_battle_ui_frame()` desenha as 4 caixas e cabeçalhos estáticos 1× com `VDP_setEnable(FALSE)` em `enter_battle_scene()`; `render_battle_ui()` atualiza apenas campos dinâmicos in-place. Verificação em 30 frames consecutivos da batalha: `min_white = 4454`, `max_white = 4454`, `zero_frames = 0`.
- **Reconciliação exata com `md06_budget_report.json` (`20fab1b2…`):** `map_storage_budget = 19.008 B` (29,0%), `explore_budget = 32.992 B` (50,3%, DMA `1.920 / 7.680 B`), `battle_budget = 54.944 B` (83,8%, DMA `7.040 / 7.680 B` = 91,7%). Substituído `96` hardcoded por `MENU_WINDOW_TOP_TILE`/`MENU_WINDOW_TOP_PX`. ROM determinística final `6cf5d37949a463b6f2aa1c4dfa603a027d62969c144ab54c1281887dc9ddaa22`, prancha `ac05c71a…`, batalha `7c5a64ec…`, MP4 `369c2777…` (`-24.1 dB` / `-13.4 dB`).
