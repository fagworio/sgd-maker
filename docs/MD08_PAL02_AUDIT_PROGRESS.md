# Auditoria e progresso de tileset — PAL.02

## Estado mais recente — 2026-12-22 — IN_PROGRESS

- O modo v3 já planeja e aplica as paletas às imagens de asset em cópias de saída: Map0002 exploração 759/759 tiles `[241,93,288,137]`; batalha 1.283/1.283 `[800,144,202,137]`; diagnósticos vazios. O contrato v3 preserva proveniência e identidade; PAL.01 continua sendo a saída padrão e baseline.
- Revisão `2fd2ce47fc1f259b28b5fe2818b79ee79fe6bace`; duas builds limpas com assets reais e `QA_AUTODEMO=0` deram ROM idêntica, 262.144 bytes, SHA-256 `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`. Header SHA `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório SHA `d99ba60381f4f8547b34d61f88019828493fbeee37f646c293180f0ddd596c30`.
- Por asset, a métrica BGR9 ponderada não tem regressões: exploração Interior −45.997, Actor1 −3.361.155, System 0, System2A 0; batalha Man2 A 0, Man2 B 0, Horse −105.820, Mantis −325.600, Grassland −1.159.200, System 0, System2A 0. Não é ΔOKLab; ainda há tiles lossy e isso não certifica qualidade visual.
- Captura BlastEm final: `/home/joaofagner/.cache/sgd-maker/md08-pal02-qa-20261222/pal02-candidate-blastem.png`, SHA `8af6718652e2bf8f6d5c6ad613d568a0d4436b797a7d5ed1ee5a1b4701dba371`; referência RPG_RT: `rpg-rt-testplay.png`, SHA `79d7db01c6b270ed9c722c6d5ece7bdd76e73f74fb723d622b7357ffed174b7f`; prancha `map0002-equivalent-viewport-comparison.png`, 1300×486, SHA `8a33baadcc90d705642161bd8c7a67c44962b2eadf0c868d54b5ca67984519a4`. Mesmo mapa QA; escala, personagens e HUD diferem, portanto não prova paridade.
- Testes/Clippy: md-assets 47 testes e Clippy all-targets passaram; md-gfx 14 testes e Clippy passaram; md-map 23 testes passaram; testes C `make ... test` passaram. `cargo fmt --manifest-path integrations/md-assets/Cargo.toml -- --check` e `cargo fmt --manifest-path integrations/md-map/Cargo.toml -- --check` falharam por formatação preexistente em múltiplos arquivos; `git diff --check` passou.
- Integração candidata em worktree isolado de `main@fcc2a371` com `feat/md08-real-rtp-graphics@1d9121d` preservou a versão mais nova da API Project Core. Root `cargo fmt --all -- --check`, Clippy e testes passaram; testes/Clippy de `md-ir` 17, `md-assets` 47, `md-gfx` 14, `md-map` 23, `md-event` 13, `md-battle` 10 e `md-audio` 4 passaram; `make assets` e `make test` passaram. Duas builds limpas integradas repetiram ROM SHA-256 `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`; header SHA `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório integrado SHA `3e53bb9239a6e205c56a8a7b5f289b6772fae970f74d624ba514dbed7f0843fe`. Merge `f6d535b2e9c759a528f889ced4cf07b7b947fdc1` e follow-up documental `48a21f3c45842cc6fd51e65edc7a1094c3c3c98f` foram enviados a `main` e confirmados por readback; checkout local foi fast-forwardado. Os locks `megadrive`/`shared-architecture` foram liberados e verificados livres.
- Próximo gate funcional: obter estado/câmera equivalentes, examinar diferenças de renderização e documentar decisão antes de considerar mudança de padrão. PAL.02 e MD08 continuam `IN_PROGRESS`; sem `PASS` de paridade.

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
