# Checkpoint MD08 — composição de batalha e formação dinâmica

## Iteração PAL.02.07-A parcial — seleção de gráfico do ator líder (2026-12-22)

- Baseline/branch/worktree: `main@02b623b76268c749639ba06f8de2bfb05361433f`; `feat/md08-pal02-actor-graphics-selection`, `/home/joaofagner/workfolder/sgd-maker-md08-pal02-actor-selection`. Locks `megadrive` e `shared-architecture` desta sessão mantidos durante implementação; nenhum outro worktree foi editado.
- Mudança: `IrActor.character_index` preservado em IR 1.4 e `md06_compile` usa o ID do primeiro ator da party para resolver seu charset/slot. `Actor1` slot 4 continua sendo o perfil NPC legado; gráficos de páginas de evento não foram corrigidos neste incremento.
- RED/GREEN: teste do IR falhou antes de preservar `character_index`; testes de seleção cobrem ator solicitado, id ausente, campo/slot inválido e nome path-like. O path-like foi observado falhando sem validação e passando depois do filtro.
- QA real, fonte em cópia isolada (47 arquivos, 0 symlinks): Map0002 `Brian's House` 20×15, início (10,6), ator 1 → `Actor4`/slot 0. Planejamento v3 exploração 5 assets/759 tiles e batalha 7 assets/1.283 tiles, sem diagnósticos tipados.
- Builds limpas, duas por modo: PAL.01 `13428148fed892546d14ef346a64e0d32c763fc0e36792e5ece6cbfce9052a8d`; PAL.02 opt-in `842f7fa387fa0707cdd243f46315697e35d107bd08e5af9dae4cd5730c0a2d82`, ambas 262.144 bytes e repetíveis. Headers `46dc53452372572341a40a1c7e0f43f892404267130e21d380e07f863a22b4fe` / `c53f077a8e7bc3077d22a7476bd4f6f5f48a0d0f8bf218a53f44a7ff8a26ee0e`; relatórios `9eb3b0c7512db3fc5c5c2665d08e2e72a11988dd9b7c313a1678604fd584d792` / `1ea174df4c28b4197b21acd3f6c09bdf856086ce35c42c8dc1fee5da8d6b3c2a`.
- Capturas sem cursor e prancha comparativa estão em `/home/joaofagner/.cache/sgd-maker/pal02-actor-selection-02b623b/`; prancha SHA `5819479bcd3b9dc1e741c0f3b188da3e65b736f619c4546c93d9554ee90489cd`. Falta paridade: porta inferior ausente, dois sprites no runtime contra três na referência e HUD adicional. `md-event` guarda `graphic_name` em `CompiledPage`, mas o codegen C o omite e o runtime usa sprite fixo; porta pode ser tile ou evento, ainda sem atribuição comprovada.
- Verificação: workspace raiz fmt/Clippy/test passou; Clippy/testes nos 7 manifests MD passaram; `make test` C passou. `cargo fmt --manifest-path` segue falhando em arquivos preexistentes de md-assets/md-map/md-gfx; módulo novo passa `rustfmt --edition 2024 --check`. Nenhum PASS de paridade ou allocator físico integrado.
- Commit de código criado: `46f008a0a15af60b5738976b3acea87f10d91323` (`feat(pal02): select project party leader charset`). Fast-forward/push de `main` e readback remoto ainda pendentes; manter PAL.02 opt-in e `IN_PROGRESS`. O checkout principal e `md08-Map0002.emu` não foram alterados.

## Histórico — estado após merge f6d535b (2026-12-22)

## Snapshot histórico — PAL.02 aplicada em QA isolada (2026-12-22)

- Branch `feat/md08-real-rtp-graphics`, worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, revisão de conteúdo `1d9121deffc2ff4e6766358e7b2884e454c7e332` (inclui `2fd2ce47`). No início da integração, `main`/`origin/main` eram `fcc2a371f25bbb38a3548ae7d23a2641129ed148`; merge `f6d535b2e9c759a528f889ced4cf07b7b947fdc1` (pais `fcc2a371` + `1d9121d`) e follow-up documental `48a21f3c45842cc6fd51e65edc7a1094c3c3c98f` foram enviados, lidos de volta e fast-forwardados no checkout local. O feature ref remoto permanece em `7b8575f88acc74b4357e34beee5124e7654e8ade`; o arquivo não rastreado `md08-Map0002.emu` permaneceu intacto.
- As atribuições v3 são aplicadas em cópias de imagens de exploração e batalha, sem alterar a saída padrão: Map0002 planeja/aplica 759/759 tiles `[241,93,288,137]`; batalha planeja/aplica 1.283/1.283 `[800,144,202,137]`; ambas sem diagnósticos tipados.
- Duas builds limpas independentes da revisão `2fd2ce4`, com assets reais obrigatórios, `QA_AUTODEMO=0` e `MD08_SCENE_PALETTE_V2=1`, produziram ROMs de 262.144 bytes com SHA-256 idêntico `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`. Header `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`; relatório `d99ba60381f4f8547b34d61f88019828493fbeee37f646c293180f0ddd596c30`.
- Métricas por asset, baseline→plano (delta): exploração Interior `111124→65127` (−45997), Actor1 `4491825→1130670` (−3361155), System `7905→7905` (0), System2A `1038000→1038000` (0); batalha Man2 A `486540→486540` (0), Man2 B `202215→202215` (0), Horse `310200→204380` (−105820), Mantis `610060→284460` (−325600), Grassland `2735600→1576400` (−1159200), System `7905→7905` (0), System2A `1038000→1038000` (0). Não houve regressão nesta proxy BGR9 ponderada; ainda há tiles lossy e a métrica não é ΔOKLab.
- Captura atual de BlastEm (800×600), SHA `8af6718652e2bf8f6d5c6ad613d568a0d4436b797a7d5ed1ee5a1b4701dba371`, RPG_RT TestPlay, SHA `79d7db01c6b270ed9c722c6d5ece7bdd76e73f74fb723d622b7357ffed174b7f`, e prancha comparativa Map0002 (1300×486), SHA `8a33baadcc90d705642161bd8c7a67c44962b2eadf0c868d54b5ca67984519a4`, estão em `/home/joaofagner/.cache/sgd-maker/md08-pal02-qa-20261222/`. A prancha é diagnóstica: escala, composição de personagens e HUD diferem; paridade não está aprovada.
- Testes e Clippy no tree integrado: workspace raiz `cargo fmt --all -- --check`, Clippy e testes passaram (7 ignored); workspaces MD passaram em `md-ir` (17), `md-assets` (47), `md-gfx` (14), `md-map` (23), `md-event` (13), `md-battle` (10) e `md-audio` (4), com Clippy all-targets. `make assets` e `make test` passaram. Os fmt separados de `md-assets` e `md-map` ainda acusam divergências preexistentes; `git diff --check` passou após as atualizações documentais finais e antes deste commit de checkpoint.
- Locks antigos do mesmo goal/worktree (`hermes-pal02-loop-20261222b`) não tinham processo ativo. Os locks reacquiridos por `hermes-pal02-finalize-20261222b` (PIDs 255002, 255354) foram liberados após publicação; os metadados sumiram e os testes de lock exclusivo não bloqueante confirmaram `megadrive` e `shared-architecture` livres. Xvfb próprio `:178` foi encerrado; o container BlastEm final não aparece ativo.
- A integração foi resolvida em worktree descartável baseado em `main@fcc2a371` + `feat/md08-real-rtp-graphics@1d9121d`, preservando o Project Core mais recente e mantendo os históricos das duas trilhas. Build integrado: ROM SHA `466b09c5abf5aed41ad3c5ead7811399180d13b5da2a6650455e1edd8c39dcf8`, header SHA `97adb54a51dff9c09a9012dfa69055fed6f497c11731ef08d5fd8bb7a8c640a8`, relatório SHA `3e53bb9239a6e205c56a8a7b5f289b6772fae970f74d624ba514dbed7f0843fe`. O merge está publicado; este checkpoint será levado em commit documental de seguimento.
- PAL.02/MD08 continuam `IN_PROGRESS`. O runtime foi capturado, mas a comparação ainda é diagnóstica: diferença de escala, personagens e HUD, sem paridade aprovada. Não ativar por padrão nem declarar `PASS` amplo.

## PAL.02 — quantização de tiles de cena, estado 2026-12-21

- Analisado o anexo de perda de rampas: a primeira diferença de cor é atribuída à quantização/remapeamento quando cores-fonte são substituídas; erro de reconstrução de índices é um sinal separado. As imagens são conceituais e não homologam a ROM corrente.
- Implementado pedido V2 por tile 8×8 com histograma, máscara de bancos, prioridade e transparência; refinamento determinístico de duas paletas do mapa com baseline PAL.01 fixa e regra de não aumento de erro por tile. `md-assets` aplica plano completo em cópia e compila a candidata em memória pelas atribuições existentes de banco no `md-map`.
- Map0002 QA/RTP: 334 tiles atribuídos, PAL0/PAL1 241/93; baseline ponderada 111124, candidata 65127 (−41,3924%); 212 tiles lossy e 243 cores-fonte remapeadas. Candidata `compile_maps` passou com 282 padrões e 2027/373 células nos bancos 0/1. D1 0→0, D2 13266→13266, D5 616→616, D11 19716→0.
- Relatório `experiments/md08-real-rtp-graphics/build/md06_budget_report.json`, SHA `f40661930daca38a0ddecd5990af7401d92ae4b6f53a75e67dc08d2147c5d20b`; header/ROM de produção não mudou. Métrica é RGB3 + luminância BGR9 ponderada; não é OKLab e não prova fidelidade visual. Não ativar a candidata sem conferir saída reconstruída e runtime.
- Gates após as alterações: `git diff --check`, fmt, Clippy workspace e testes workspace passaram (365 aprovados, 0 falhas, 7 ignorados). Em seguida PAL.02 precisa produzir prancha dos cinco estágios a partir do plano candidato e homologar a mesma cena/ROM no BlastEm e RPG_RT. Sem paridade visual nesta revisão. Estado PAL.02 e MD08 `IN_PROGRESS`.
- Preview real do compilador adicionado: baseline PAL.01 nos pixels não usados, planos PAL.02 nos tiles referenciados, reconstrução CRAM BGR9→RGB→BGR9 fail-closed. `make assets` QA estrito passou; prancha diagnóstica D11 `pal02-d11-comparison.png` SHA `abea163208e045bf627e916c2b84c61d1349457c34ac54a3deb0ab273340b025`, ChipSet original SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. Crop inclui pixels D11 não usados, que permanecem baseline; distância 19716→0 é apenas para os pedidos efetivos. Não é evidência BlastEm, nem prancha final de cinco estágios.
- Aplicação PAL.02 também rejeita atribuições conflitantes caso fontes sobrepostas escrevam banco/índice diferente no mesmo pixel; teste cobre não sobreposição geométrica dos 12 blocos autotile e compilação QA real passou com o gate.
- Gates repetidos depois do preview passaram: fmt, Clippy workspace, workspace 365 aprovados/7 ignorados, teste focado de paleta 4/4, build QA/RTP `--require-real-assets` e `git diff --check`.
- Código em commits locais `ab6b4ef` (planejador V2) e `99b738d` (preview/reconstrução e comparação D11). Push não concluído: `git push origin feat/md08-real-rtp-graphics` falhou por falta de usuário/credencial HTTPS; GitHub connector também recusou criação de blob com HTTP 403 `Resource not accessible by integration`. Ref remoto observado continua em `ec9f3746e8ff393a9b64bab0891f7003af01876d`; ambos os commits locais seguem não publicados.
- Correção após inspeção integral: `main.c` já carrega PAL0, PAL1, PAL2 e PAL3 na exploração e conserva os bits PAL nos words BG_A/B. A saída V2 pode avançar com flag opt-in do compilador sem editar `main`. Restringir tiles de C-animation a PAL0 porque o overlay usa esse banco explicitamente. A hipótese anterior de PAL1 não carregado era falsa; substituída neste checkpoint.
- Modo opt-in `--scene-palette-v2` e variável Make `MD08_SCENE_PALETTE_V2=1` compilam o mapa V2 e emitem as paletas candidatas PAL0/1. C-animation é fixada em PAL0 e teste 5/5 do módulo `scene_palette` passou. Candidate header QA 334 tiles, banks 241/93, 282 patterns; SHA `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`. Report SHA `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`. Ainda não há ROM candidata executada.

## Identidade de origem por tile e bancos VDP — 2026-12-21

- Refinado o contrato iniciado em `8eac185`: atribuições agora usam `PaletteTileSource` (tile estático lower/upper, subtile de autotile por bloco, ou subtile de água por frame), não bytes 4bpp. Assim, um padrão de índices idêntico em duas regiões pode selecionar paletas diferentes.
- Teste controlado Map0002-like 1×1 aplica bancos 0,1,2,3 nos quatro quadrantes que têm os mesmos bytes e comprova os bits PAL `0x0000/0x2000/0x4000/0x6000`; caso inválido banco 4 é rejeitado. Nenhuma atribuição está ativa no build real (lookup `None`).
- Verificação atual: formato, Clippy workspace, `cargo test --workspace`, 13 unitários + 10 integração `md-map`; `make assets` estrito sobre Map0002 passou, header SHA continua `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`. Sem ROM/captura nova nem alegação de ganho visual.
- Próximo gate: integrar um planejador que gere em conjunto paletas, índices remapeados e mapa `PaletteTileSource -> palette_id`; medir materiais por tiles na cena pequena antes de ativar o lookup.

## Retomada MD08.01-A — atribuição opcional de paleta por tile — 2026-12-21

- HEAD inicial: `2215a320dbc2d458e699342a432266d7631c2a16`; branch/worktree: `feat/md08-real-rtp-graphics` / `/home/joaofagner/workfolder/sgd-maker-md08-gfx`. Lock exclusivo `megadrive` adquirido pela sessão `md08-pal02-tile-contract-20261221`.
- `integrations/md-map::TilesetInput` agora aceita `palette_ids_by_tile: Option<&BTreeMap<PaletteTileSource,u8>>`, com identidade por tile lower/upper, autotile ou água/frame. O compilador aplica os IDs 0–3 ao registrar tiles, e `deduplicate_tiles_with_flips` mantém referências separadas quando os bancos diferem, inclusive para bytes 4bpp idênticos. A compilação atual configura `None`, preservando comportamento e ROM até a quantização conjunta por tile estar pronta.
- Teste controlado 1×1 verifica quatro referências BG_B com bancos 0–3, codificação PAL `0x0000/0x2000/0x4000/0x6000` na palavra VDP e rejeição de banco inválido 4; `md-map`: 13 unitários + 10 integração passaram. `cargo fmt --all -- --check`, Clippy workspace e `cargo test --workspace` passaram; testes dependentes de fixture local ficaram ignorados.
- `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou com `--require-real-assets`; Map0002 continua 20×15, header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`. Nenhuma ROM, captura ou mapa foi editado nesta fatia.
- Estado `IN_PROGRESS`: o contrato por banco chegou à nametable, mas ainda falta planejar as paletas, remapear os pixels por tile, medir paredes/piso, gerar ROM/capturas atualizadas e homologar composição no BlastEm/RPG_RT. Nenhuma paridade é declarada.

## Atualização PAL.01 — desempate conservador de rampas — 2026-12-21

- Anexo avaliado contra a implementação real. A seleção continua global por ChipSet e já pondera frequência, exposição a bordas e suporte de tiles; a reconstrução de tiles/CRAM estava exata.
- Implementado um desempate final para pares suaves adjacentes (ΔY BGR9 1–2, Δ máximo por canal ≤2), após score principal e frequência. Teste sintético cobre preservação conjunta da rampa quando a competição é equivalente.
- A auditoria da fixture real Map0002 conservou exatamente a paleta e as métricas anteriores: Header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`, JSON `db52077d7ef9880dc3ee69f6c5fe49e7f445793f3d06433affaf0e062101fa4c`, prancha `24fb926458cae0cbcf856191bb117cf97bf350af1faed40aabee7d6a5e339707`; D1/D2/D5/D11 sem alteração e zero divergências em 47.872 pixels. Portanto, não houve ganho visual mensurável no mapa atual.
- Uma variante agressiva alterou a seleção e foi descartada por fazer D1 cair de 3 para 2 cores e D2 para 2. Não entrou no código.
- Passaram `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace`, auditoria real PAL.01 e 4 testes focados `local_contrast_quantizer`. MD08 permanece `IN_PROGRESS`; PAL.02 segue como próxima evolução mínima para planejamento por cena/tile.

## Atualização PAL.01 — suporte por tile-fonte — 2026-12-21

- O ranking de cores agora combina frequência, exposição de borda e número de tiles-fonte 8×8 distintos (`freq + 2×borda + 24×suporte`). As 15 cores melhores são selecionadas primeiro; níveis BGR9 de luminância ausentes só entram por substituição de nível duplicado. A política é genérica, não reconhece nomes de material.
- O teste sintético de suporte recorrente passou. A auditoria `--require-real-assets` da Map0002 processou 32 padrões e 47.872 pixels com zero divergências de reconstrução. ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header SHA `513efd92feecbf7095fe439d1ccbaf78bb0f633ab2d48b135a64b341352d6108`; relatório JSON SHA `c472fabf9e77f71fb87e9de8f394864e8812478f10a940c62c17e7421a1db412`; prancha SHA `f37bd68e90524d4250517f230a4f4bb81a170cadad5270ce12566a306fcac4e5`.
- D1 mantém 3/3 cores (a tentativa anterior havia colapsado para 1); D5 mantém 8/9 (antes 7/9). D2 ainda perde cores e D11 mantém 4/6 com perda visível de rampa na parede. Isso melhora suporte espacial e evita a regressão observada, mas não fecha fidelidade dos materiais.
- Validação executada: três testes Rust focados, `cargo fmt --all -- --check`, Clippy workspace, `cargo test --workspace` (passou; dois testes ignorados por depender de fixture local), `py_compile` das duas ferramentas e `make palette-audit` com asset real. Duas builds limpas `QA_AUTODEMO=0` foram byte-idênticas: ROM 262144 B, SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`, `EXTRA_FLAGS` vazio. BlastEm/Xvfb capturou a ROM atual em 800×600, SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`. Prancha atual 5 estágios + RPG_RT/BlastEm, 2000×1670, SHA `17cb99a142d853283ca1f7481282943f10b7074b3d8c06455de2bb0dabd243ae`; atlas 1584×1360, 8192/8192 pixels reconstruídos, SHA `c893bf5afe6c8218fdea12e8924db75ede7a2684a0b2b72eb8feab07edd03756`. A comparação mostra diferença de composição/UI e não atesta paridade. Estado MD08 `IN_PROGRESS`.
- Código, auditorias e documentos desta revisão foram commitados em `8b3a5de4e43b49c98edf923615c98ae0dbb58fba` e enviados via SSH para `origin/feat/md08-real-rtp-graphics`; `git ls-remote` retornou o mesmo SHA.
- Os IDs Drive existentes do checkpoint, build-info, demo ROM, relatório/prancha PAL.01, captura de exploração, prancha comparativa e atlas autotile foram atualizados in-place e tiveram size/SHA-256 lidos de volta sob a pasta plana `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`. A tentativa de atualizar o `roadmap-consolidado.md` canônico foi negada com `403 appNotAuthorizedToFile`; ID e conteúdo remoto foram preservados, enquanto a versão local do roadmap está atualizada.

## Atualização PAL.01 — rampa tonal e contraste local — 2026-12-21

- Anexo analisado: a hipótese de rampa suave é compatível com a auditoria, mas o pipeline confirmado era global por frequência com distância RGB quadrática; não se atribuiu a perda a CRAM/reconstrução.
- O novo quantizador determinístico mantém transparência, representa os níveis de luminância BGR9 observados e dá peso a cores de bordas locais. Em `ChipSet/Interior.png` (SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`), MSE por canal caiu 0,413→0,347 e erro médio de contraste local 0,247→0,092; tile 3 do tapete regrediu 0,734→0,906. A evidência não esconde essa troca.
- Estágios 3/4 da prancha agora são gerados da saída de quantização que alimenta o compilador; imagem 96×64 reconstruída dos tiles 8×8 é pixel-idêntica ao estágio 3. Isso comprova consistência do encoder/preview, não fidelidade total visual da cena.
- Passaram `cargo fmt --all -- --check`, Clippy workspace, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml`, testes FSM/layout C e `git diff --check`. Duas builds limpas `QA_AUTODEMO=0` geraram ROMs byte-idênticas, 262144 bytes, SHA-256 `73efd482b3f02eb2cfb00a7937c1e94eeefbcb5fe249977113103fe6cfcba28a`, sem `-DQA_AUTODEMO` e com `EXTRA_FLAGS` vazio.
- Captura nova tentada em Xvfb/BlastEm ficou preta por falha do renderer isolado e foi descartada. Não conta como prova visual; comparação de cena e captura BlastEm associada ao novo ROM seguem pendentes. O estado MD08 permanece `IN_PROGRESS`.
- Limites: permanece uma paleta global por imagem, sem agrupamento de cores por tile, alocação por cena, OKLab de seleção ou dithering. Próximo passo proposto: contrato PAL.02 de pedidos por cena/tile 8×8. Homologação geral MD08 continua `IN_PROGRESS`.

## Retomada MD08.01 — mapa real da posição inicial — 2026-12-21

- Estado de entrada: branch `feat/md08-real-rtp-graphics`, HEAD `76c55a8b8a41eb54a4c5ba3b1858a48da587b987`; lock `megadrive` adquirido pela sessão `md08-map-engine-20261221` (holder PID 2756479). O holder antigo desta própria tarefa foi autorizado pelo usuário a ser encerrado; a tentativa descartável `RPG_RT.exe` PID 2775721 foi encerrada após screenshot preto.
- No projeto QA, o LMT seleciona Map 2 “Brian's House”, 20×15, início lógico (10,6), ChipSet 3 “Interior”. `md06_compile` passou em modo estrito com RTP instalado e reportou 241 tiles únicos, 11 tiles superiores prioritários e 680 células superiores transparentes. O ChipSet selecionado é o recurso real de projeto; resolução mantém precedência projeto > RTP.
- Causa do mapa geométrico: o parser procurava LDB chunk `0x1b`, enquanto a tabela ChipSets real é `0x14`; então o mapa compilado não recebia a tabela correta e a ROM selecionava dados demonstrativos. Corrigido em `integrations/md-map/src/audit.rs`, junto dos defaults de máscaras liblcf; `md06_compile.rs` passa a selecionar mapa LMT e gerar camadas do mapa real. `main.c` lê `bg_a`/`bg_b` e macros de início.
- ROM manual `QA_AUTODEMO=0` construída, sem `-DQA_AUTODEMO`: 262144 bytes, SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`. Captura BlastEm 640×480 em `experiments/md08-real-rtp-graphics/out/captures/md08-map-blastem-20261221.png`, SHA-256 `416445d3533e51574628293feb10ef7db81e8c21e2d14a180ad7dee9ad01c920`. Test Play RPG_RT resultou preto e foi descartado; comparação equivalente pendente.
- `cargo fmt --all -- --check`, Clippy workspace, `make -C experiments/md08-real-rtp-graphics test` e `git diff --check` passaram. Execuções de testes com `/tmp` padrão receberam `EDQUOT`; repetindo com `TMPDIR=/dev/shm`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-map/Cargo.toml` (14 testes) e `cargo test --manifest-path integrations/md-assets/Cargo.toml` (21 testes) passaram. O erro de inspeção do teste md-map também desapareceu com o `TMPDIR`, confirmando falha de criação dos dados temporários.
- Limites: mapa real renderizado em BlastEm, mas navegação, comparação com RPG_RT, cobertura de autotiles/IDs por cena e dissolução do overlay demo de eventos não estão homologadas. Não se altera o escopo de Event VM/FSM/menu/XGM2/SRAM nesta fatia. `crates/`, `plugins/`, `scripts/`, `main` e RTP versionado seguem intactos; `RPG_RT.edb` ficou fora do staging. Status geral `IN_PROGRESS`.

### Atualização após builds limpas independentes

- Duas execuções `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics clean` + `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics all QA_AUTODEMO=0` produziram a mesma ROM: 262144 bytes, SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`. `EXTRA_FLAGS` ficou vazio e nenhum `-DQA_AUTODEMO` foi passado.
- Capturas foram preservadas fora do diretório limpo e restauradas. `sgd-maker-md08-graphics-fix-demo.bin` contém esse ROM; a captura atual de exploração também está vinculada ao hash pelo build-info. Ainda não há gameplay nem prancha renovados com esta ROM, e a comparação RPG_RT equivalente do mapa segue sem prova.
- A reprodução completou o bloqueio temporário `EDQUOT`; usar o `TMPDIR` alternativo é necessário nesta quota de `/tmp`. A publicação Drive da revisão atual continua pendente até haver gameplay e comparação visual atualizados.

**Atualizado:** 2026-12-21
**Estado:** `IN_PROGRESS`
**Branch/worktree:** `feat/md08-real-rtp-graphics` — `/home/joaofagner/workfolder/sgd-maker-md08-gfx`
**HEAD no início desta retomada 4×3:** `b8a09a3bfa879289c8b9d501f9c0cae885c23cc5`.

## Retomada da formação autorada — 2026-12-21

- Commit de regressão: `57bb4ee` (`test(md08): preserve authored four-member formation`). O teste C do renderer e o teste Rust do exporter verificam que quatro centros autorados válidos, com sprites 48×48 em arranjo 2×2, são preservados em retângulos sem sobreposição. O fallback dinâmico continua reservado a âncoras inválidas ou sobrepostas.
- Validações refeitas após a alteração: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` (20 testes), `make -C experiments/md08-real-rtp-graphics test` e `git diff --check`; todas passaram.
- O teste real 4×3 em BlastEm e a ROM reproduzível documentados abaixo não mudaram. Uma tentativa isolada de `RPG_RT.exe BattleTest` na cópia QA exibiu somente um ator porque a party do Test Battle vem do LDB; a CLI não oferece override observado para a party. A cópia de projeto inspecionada também não continha eventos de mapa, então não formou uma cena equivalente 4×3. Isso não é contado como comparação homologada.
- Permanecem abertos: comparação equivalente 4×3 no RPG_RT.exe, formações especiais e semântica autorada em outros tamanhos, ações/efeitos simultâneos, medição física do VDP por scanline e SRAM cold boot correlacionado à ROM 4×3. O estado geral segue `IN_PROGRESS`.

## Evidência mais recente — party real 4×3 — 2026-12-21

- Fixture QA descartável: `System.party=[1,2,3,4]` (Zack, Albert, Vance e Craise), tropa 0002 com Horse + dois Mantis. `RPG_RT.ldb`: 388574 bytes, SHA-256 `764d04d7f6ff16b2d9db8473cdd667271b5ef12160c464206d75e371493288fa`. O teste ficou read-only para a fixture.
- ROM manual após duas builds limpas reproduzíveis, `--require-real-assets`, `QA_AUTODEMO=0`, `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`: 262144 bytes; SHA-256 `2116bcf685692abc9ebad95bd5622b2996656b9054db6f8ed7325f9b05e7abcc`.
- Commit da formação 4×3 e do layout/testes: `421d2e17c4b3aa85e32e2892ab0922e2975d8c48` (`fix(md08): fit four-member party against real troop`).
- Captura ao vivo de BlastEm: `experiments/md08-real-rtp-graphics/out/captures/md08-party4-3enemy-battle-menu.png`, 640×480, 37282 bytes, SHA-256 `b593ede4368f245a73c39f9fb5b85d5699d09c3991be729abac768624a97e459`. Mostra os quatro heróis no lado direito e seus indicadores HP/MP/ATB, os três inimigos no lado esquerdo, janela de comandos e ausência de sobreposição visível.
- Relatório estático do exporter para a batalha: 47 sprites ativos, máximo estimado de 11 sprites/280 px por scanline, 58176 bytes de VRAM e 7040 bytes de DMA; o teste de layout inclui o cursor no cálculo. O budget passa o modelo, mas não substitui medição física de scanline.
- Passaram: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo test --manifest-path integrations/md-assets/Cargo.toml` (20 testes, incluindo preservação da formação autorada 4 membros); `make -C experiments/md08-real-rtp-graphics test`; `git diff --check`.
- O relatório também marca `unsupported_troop_event_ids=[2]`; o evento da tropa não foi validado. A captura prova composição real 4×3 nessa fixture e ROM. Formações especiais, ataques/efeitos simultâneos, variações de dimensões, comparação equivalente 4×3 no RPG_RT.exe, medição física do VDP e SRAM cold boot desta ROM permanecem gates. MD08 segue `IN_PROGRESS`; a ROM canônica 1×3 e seu gameplay anterior não foram misturados com esta captura suplementar.

## Snapshot de fixture descartável 2×3 — histórico — 2026-12-21

- A QA Fixture descartável usa `System.party=[1,2]` contra tropa 0002 (Horse 88×88 e dois Mantis 72×72); os dois atores usam poses 48×48. Antes da correção, a geometria real excedia o modelo de largura de scanline em 328 px. A party de dois agora usa uma coluna vertical no lado direito (y=20 e y=76); a composição mede no máximo 280 px estimados por scanline e passa o limite de 320 px. Esse valor é cálculo estático, não leitura física do VDP.
- A mesma fixture/LDB QA foi executada no RPG_RT.exe e no BlastEm. As capturas mostram os dois heróis à direita e os três inimigos à esquerda; a prancha comparativa atual inclui essa cena adicional depois da comparação de cinco estágios. Escala, fundo e organização da UI ainda diferem, portanto isto comprova lados e composição da party, sem paridade pixel a pixel.
- O Test Play do BlastEm também verificou navegação individual entre alvos Mantis, estado de comando e retorno visual após ação inimiga. A captura final de batalha mantém os dois heróis visíveis. O vídeo H.264/AAC de 20,022 s foi gravado pela saída Pulse real do BlastEm; a faixa não é muda, mas a verificação não julga qualidade musical.
- Duas builds limpas independentes, com `--require-real-assets`, RTP instalado, `QA_AUTODEMO=0` e `EXTRA_FLAGS` vazio, geraram ROMs de 262144 bytes com SHA-256 idêntico `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`. Nenhum `-DQA_AUTODEMO` foi usado.
- Verificações desta alteração: `make -C experiments/md08-real-rtp-graphics test`; `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo test --manifest-path integrations/md-assets/Cargo.toml` (18 testes); `git diff --check`. A primeira execução de workspace encontrou `editor_open` porque RPG_RT.exe permanecia aberto; após encerrar esse processo, a repetição passou.
- Artefatos atualizados: ROM `262144` bytes / SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`; gameplay `909300` bytes / `f9f25123068b7a3aa3a7da2e54c622c51ffbcde8cd5da400ec5ce378afe0aff4`; exploração `58350` bytes / `a53322016f36974d9e5c91c4d538303f7bb6e4d7dc5163083e9ea9491994b4a2`; batalha `91696` bytes / `98e1310c478113d6c9fd0baed5dcf86c3de6c3dfeac1c7a603c62cb99cc7154a`; menu `33711` bytes / `f7fa9e2e1afbc55105a74fe19022886747fca695bfd09084cd24dd9cdb5ea9ba`; prancha `1661701` bytes / `5150c5893d9ade3e8fe324c23870a9a17e7fbac0865aa2543ca18bcc5d532a74`.
- O commit `bcf729fb7b9dea98ed81f59500cbbfc6d3cbcc6c` e o commit documental `28936219ed0b1c21959ef9970a8e80ee4ce8b138` foram enviados via SSH; o readback confirmou `28936219ed0b1c21959ef9970a8e80ee4ce8b138` em `feat/md08-real-rtp-graphics`. Todos os oito artefatos autorizados foram atualizados in-place e lidos de volta nos IDs existentes. `get_file_metadata` confirmou nomes, tamanhos, SHA-256 dos oito arquivos e parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; a listagem confirma que estão diretamente na pasta plana, sem cópias/subpastas.
- Gates ainda abertos: party real 3×2 e 4×N, formações especiais do projeto, animações/efeitos simultâneos e posições completas de ataque, amostragem física por scanline, NPC/diálogo na candidata, cold boot SRAM correlacionado e comparação integral de UI/fundo. Uma tentativa read-only de compilar `experiments/r10-08b2-b201-w01-battle4` foi recusada pelo Project Core: `Map0002.lmu: unexpected EOF reading LCF varint`; nenhum arquivo foi alterado. MD08 continua `IN_PROGRESS`; não declarar `PASS` amplo.

## Snapshot anterior 1×3 — histórico supersedido

- Project Core expõe, por inspeção read-only, os registros `TroopMember` (`enemy_id`, X/Y, `invisible`) e poses com `battler_index`; `md-ir` e `md-assets` recebem os campos tipados. A compilação real selecionou a tropa 0002 com 3 membros e 2 assets Monster.
- O viewport de sprites usa 144 px, alinhado ao início da janela na linha 18; o backdrop permanece 320×160. Test Play mostra Horse e dois Mantis à esquerda, Brian à direita e Mantis selecionado; os sprites não invadem os painéis.
- Duas execuções `make clean` + `make all QA_AUTODEMO=0`, com `--require-real-assets`, QA Fixture e RTP instalado, produziram ROMs byte idênticas: 262144 bytes, SHA-256 `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b`; `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`.
- Passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `md-ir` (13 testes), `md-assets` (17 testes), teste Project Core focado, `make test` e `git diff --check`. A seleção de party IR sintética cobre quatro IDs na ordem `[4,2,1,3]` e preserva os índices de banco `[3,1,0,2]`; a fixture RM2K3 real permanece com `System.party=[1]`. Budget sintético com cursor: 1v1 (5/136 px), 3v2 (12/304 px), 4v4 (7/176 px). O relatório real estima 11 sprites/280 px por scanline; nenhum desses números é amostragem física do VDP.
- PNGs atuais: exploração `34eb5dc6be41396e686fd2295eee8657a81f3f40e7b3aca0527dfea72da70535`, batalha/alvo `76b837db17cb37a34db28a686d06e0cdcc95271a677f219cee864b37b0f69568`, menu `05a796fd099039535735de12e713ed2d54ab57dc7ef988785f2b6d243c03bb00`, prancha `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec` (2360×1874; 414152 bytes). A prancha liga `BattleCharSet/Man2 B.png` (`580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`) aos cinco estágios e inclui um painel de comparação RPG_RT/BlastEm.
- O MP4 de 15 s H.264/AAC 800×600/48 kHz tem SHA-256 `841477b3bd231f972f60eaf82a94eb0598edc2c61739c54d7dba7b7a5f1596e7`; veio do monitor PipeWire/Pulse ativo, com RMS −23,6 dBFS e pico −12,7 dBFS. O sinal capturado comprova saída não silenciosa, sem avaliação subjetiva da música inteira.
- A comparação RPG_RT/BlastEm foi capturada em cópias descartáveis da mesma fixture e da tropa 0002. A chamada incompleta `BattleTest HideTitle Window 2` falhou porque não passou formação, condição e terreno; `RPG_RT.exe BattleTest HideTitle Window 2 0 1 1` abriu o grupo. A captura RPG_RT, 800×600, `md08-rpg-rt-battle-test-group2.png`, SHA-256 `7afe99f2dea1bcf7d1e2844261e5809e961ed4bcff186aa9451b94c817907c3a`, mostra Horse + dois Mantis à esquerda e Brian à direita. A prancha mantém os cinco estágios e inclui a comparação lateral; seu novo SHA-256 é `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec`. O UI state e fundo diferem. O clone QA permaneceu idêntico ao LDB de origem `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde` após fechar o BattleTest.
- Só há prova runtime real de party 1×3. Formações runtime 3×2/4+, formações especiais, efeitos/poses simultâneos, scanline física, NPC/diálogo e SRAM cold boot continuam sem homologação; MD08 segue `IN_PROGRESS`.
- Os commits `0fc8d76a6f61ce657949b1bd485cadad783bceeb` (implementação), `06f0d95448c96986404a8d604d69d1e61ab82e41` (registro), `73801ee73ea6d26020f0a7bb346ac7aa30072f06` (readback), `52003e90e6905102b6d8094d4e4e6401a1160144` (comparação RPG_RT) e `49e62436f6bfacd530d2aa990f463e2f9ddcd90e` (party IR sintética de quatro atores) foram enviados; `git ls-remote` confirmou `49e62436f6bfacd530d2aa990f463e2f9ddcd90e` na branch. Os oito artefatos canônicos foram atualizados nos IDs existentes em `Meu Drive / antigravity / sgdmaker`; a leitura de metadados confirmou nomes, tamanhos e SHA-256 contra os arquivos locais, sem novas cópias ou subpastas.

## Retomada da seleção de alvo e build atual — 2026-12-21

- A FSM agora troca a mensagem ao entrar em seleção de alvo e restaura a mensagem do comando ao cancelar. O renderer mostra o nome do alvo e destaca a linha do inimigo/aliado correspondente; os assets System/System2 seguem transformados pelo renderer.
- Regressão `make test` passou após a mudança: layouts 1×1, 3×2, 4×4, dimensões mistas/geometria inválida e FSM ATB/skills/items/skip de alvo morto; testes novos cobrem mensagens de alvo de ataque, skill, item e cancelamento.
- Duas cópias de build limpas independentes, `QA_AUTODEMO=0`, `--require-real-assets`, fixture QA R03 e RTP instalado, geraram ROMs byte idênticas de 262144 bytes; SHA-256 `94e8b403b2c08127d4f9b0e3e65842474dc25c1e97fa82a8668944263a9f548f`. `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`.
- Test Play ao vivo na ROM atual: `xdotool` enviou A no BlastEm e a FSM entrou em seleção de alvo; a mensagem mostra `Choose enemy target`, o painel mostra `Mantis`/`ENEMY` e o marcador fica acima do Mantis. `sgd-maker-md08-graphics-fix-battle.png` mede 800×600, 99408 bytes, SHA-256 `60c68c4577c2d8236734550d5263cebd867106ef8852e8bb8943d9de68870ab4`.
- A prancha (`2000×1431`, 1316897 bytes, SHA-256 `0ce110282528dae7faee11b8bfeba79da0b52a58dd42a5cd3ba27b862a2293a3`) mantém os cinco estágios Man2 B/Horse e agora usa a captura de seleção de Mantis nos estágios BlastEm; a comparação inferior permanece em estado de comandos de RPG_RT.exe e BlastEm. Ela confirma lado/orientação e registra a divergência de UI/fundo, sem alegar paridade pixel a pixel.
- O MP4 atual (15 s, 416751 bytes, SHA-256 `e34c8ddfc9e48f2ea3465e037c7bc2f0d023a66c8f7b686bdc9c66526ddc7ff5`) usa esta ROM, H.264 640×448, AAC 48 kHz stereo, captura do monitor PipeWire/Pulse real, RMS −23,6 dB/pico −13,8 dB. O trecho contém a seleção e um turno de inimigo; não mostra ação manual do herói.
- MD08 continua `IN_PROGRESS`: a fixture real tem `System.party=[1]` e encontro 1×3; party real 3×2/4+, formações especiais, efeitos/poses simultâneos, scanline física, NPC/diálogo e SRAM cold boot permanecem sem homologação. Não marcar `PASS`.
- Os oito artefatos desta revisão foram atualizados in-place nos IDs existentes da pasta `Meu Drive / antigravity / sgdmaker`; o readback de metadados confirmou tamanhos e SHA-256 iguais aos arquivos locais, e a listagem confirmou os nomes canônicos diretamente na pasta. IDs e histórico foram preservados, sem duplicatas.

## Retomada da party e captura atual — 2026-12-21

- A alteração `f3b5050` transporta `System.party` por Project Core read-only → IR 1.2 → exporter/runtime; a party ativa usa os IDs e ordem do projeto sem truncar o banco de atores referenciado pelo Event VM.
- A fixture real tem `System.party=[1]`, dois registros de ator no banco e batalha QA 1×3 com Horse + dois Mantis. A captura atual mostra o herói à direita e os inimigos à esquerda. As formações com mais heróis seguem sintéticas.
- Duas builds limpas idênticas: ROM de 262144 bytes, SHA-256 `178022a753d0d2920e91360e48009956a38f9ee5535b40c02f2750472b079d48`, sem `-DQA_AUTODEMO`. Formato/Clippy passaram; workspace Rust 365 passou/7 ignorados; md-assets 16 passou; `make test` passou.
- A prancha atual de 2000×1431 registra Man2 B e Horse nos estágios original, região extraída, BGR9, preview de tiles 8×8 e captura BlastEm; a seção inferior compara RPG_RT.exe e a ROM atual para Brian nível 1, tropa 0002 e Grassland. Ela confirma inimigos à esquerda/herói à direita, mas mostra diferenças de UI/fundo e não comprova paridade pixel a pixel.
- O MP4 atual de 15 s usa esta ROM, H.264/AAC 48 kHz stereo e monitor real PipeWire/Pulse (RMS −23,7 dB, pico −13,2 dB); o trecho mostra exploração e menu, sem batalha. A captura está atualizada, mas o critério de gameplay de batalha e áudio XGM2 completo continua aberto.
- O readback Git confirmou `f3b5050` na branch remota. Os oito IDs canônicos do Drive foram atualizados in-place; metadata readback confirmou tamanho e SHA-256 locais, e a listagem confirmou os oito nomes diretamente na pasta `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`. Não foram criadas subpastas nem duplicatas.
- Permanecem sem prova: runtime 3×2/4+ heróis, formações especiais, animações/efeitos simultâneos, diálogo/NPC, SRAM cold boot e contagem física por scanline. A comparação visual pareada 1×3 existe, mas não fecha paridade integral de UI/fundo/pixels. Estado global `IN_PROGRESS`; sem PASS amplo.

## Histórico da retomada após adoção do Engineering Standard — 2026-12-20

- A main remota foi consultada: `origin/main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`. Foram relidos `AGENTS.md`, `docs/ENGINEERING_STANDARD.md`, ADR 0029 e `docs/ROADMAP_CONSOLIDADO.md`. MD08 permanece em progresso e os gates de homologação não foram promovidos a PASS.
- Naquela retomada, a worktree continha 25 caminhos modificados e dois caminhos não rastreados. `RPG_RT.edb`, R10.12 e o processo BlastEm PID `1550811` foram preservados; os commits MD08 posteriores estão no histórico local da branch.
- Os locks `megadrive` e `shared-architecture` foram adquiridos por esta sessão. A mudança nova ficou limitada a `integrations/md-ir/src/reader.rs`; nenhum arquivo Project Core foi editado nesta retomada.
- A IR agora rejeita `battler_index` presente com formato inválido, em vez de descartá-lo silenciosamente como `None`. Testes negativos também cobrem divergência entre contagem declarada e membros da tropa.
- Validação: `cargo fmt --manifest-path integrations/md-ir/Cargo.toml -- --check`; `cargo test --manifest-path integrations/md-ir/Cargo.toml` (8 unitários, 2 eventos e 2 database, sem falhas); `cargo clippy --manifest-path integrations/md-ir/Cargo.toml --all-targets -- -D warnings`; `cargo test --manifest-path integrations/md-assets/Cargo.toml --lib` (3 testes); `cargo test --manifest-path integrations/md-battle/Cargo.toml` (8 testes); `git diff --check` — passaram.
- Limite: a saída Project Core consumida por esta branch ainda traz `battler_index: null`, então associação real de poses não está demonstrada. O exporter tem alterações locais experimentais e ainda requer revisão arquitetural antes de integrar XML/seleção no runtime.
- Drive: a autorização cobre os três IDs canônicos, mas a escrita não se efetivou; o roadmap manteve `modifiedTime` `2026-12-19T13:12:36.528Z`. Foi encontrada uma ocorrência de cada nome na pasta plana. Nenhuma permissão foi alterada e nenhuma duplicata criada.
- A revisão desta retomada também confirmou que `md-assets` lib passou (3 testes) e `md-battle` passou (8 testes), incluindo falhas explícitas para IR incompleta e páginas/eventos de tropa não modelados.
- Próximo passo: consolidar party, membros de tropa e poses pela IR; remover dependência semântica XML paralela; então validar runtime, assets por entidade, builds reproduzíveis e gates gráficos/auditivos.

## Estado atual desta retomada — evidência consolidada

- A autorização direta do proprietário cobriu mudanças read-only limitadas em `crates/project-core` e lock `shared-architecture`. Os contratos tipados de membros de tropa e `battler_index` agora passam pela Project Core → IR → `md-assets`; o exportador usa essa IR e falha explicitamente quando os dados ou assets reais necessários não existem. Não há parser LCF/XML paralelo em `md-assets`.
- Auditoria de causa raiz e inventário estão em [docs/MD08_GRAPHICS_RCA.md](docs/MD08_GRAPHICS_RCA.md) e [docs/MD08_ASSET_INVENTORY.md](docs/MD08_ASSET_INVENTORY.md). A fixture QA e o RTP instalado foram usados como fontes. As 12 categorias foram inventariadas; `Battle2` está ausente em ambas as origens. PNG, BMP e `.xyz` XYZ1/zlib têm caminhos de decodificação cobertos, e a resolução mantém precedência projeto > RTP.
- A exportação estrita da tropa 0002 encontrou 1 ator e 3 membros de tropa, usando superfícies de dois monstros reais. A ROM mostra inimigos à esquerda, herói à direita e flip por hardware conforme a orientação; formação por dimensões, reflow em colisão, alvos individuais e painéis separados foram implementados no runtime existente. O Battle Test do `RPG_RT.exe` e BlastEm usa Brian nível 1, tropa 0002 e Grassland; a prancha rotula os mesmos dados e mantém os cinco estágios asset original → recorte → BGR9 → tiles 8×8 reconstruídos → captura BlastEm.
- Validação concluída: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `make test` passaram. Testes de formação 1×1, 3×2, 4×4, dimensões mistas e geometria inválida são sintéticos; o encontro executado com dados do projeto é 1×3. Não há ainda homologação runtime de 3×2 ou quatro heróis, efeitos/armas individuais simultâneos, mudanças de formação do projeto nem contagem por scanline.
- Registro histórico, supersedido na retomada de 2026-12-21: a ROM corrente é `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`; o MP4 atual é `35cafdf4e65dc15d501068a403b8255fe18d01bcf174f590aad6a5969f6abdf5`, RMS −23.5571 dB e pico −12.6089 dB. A afirmação anterior de cold boot SRAM não passou no readback posterior; estado inconclusivo registrado abaixo.
- As oito saídas solicitadas estão localmente em `experiments/md08-real-rtp-graphics/out/captures/`, e os metadados/hash estão em [sgd-maker-md08-graphics-fix-build-info.md](sgd-maker-md08-graphics-fix-build-info.md). Os oito IDs do Drive foram atualizados in-place; o primeiro readback de bytes/tamanhos/SHA-256 coincidiu. Os dois documentos foram editados novamente depois do readback e precisam de sync final. `git push` retornou exit 128: não há Username/credencial Git HTTPS disponível no ambiente; o remoto ainda está em `3b47d3b`.
- Locks exclusivos `megadrive` (`md08-multiformation-parity-20261220`) e `shared-architecture` (`md08-project-core-formation-api-20261220`) permanecem retidos até o commit documental final e readback Drive; depois serão liberados. As alterações de `crates/` limitam-se à API read-only autorizada em `project-core`; `plugins/`, `scripts/` e checkout principal permanecem sem alterações.
- Estado geral permanece `IN_PROGRESS`: composição e leitura de dados reais têm evidência, mas a matriz completa de formações/animações/efeitos e os limites por scanline ainda não foram homologados. Não promover `MD08.02`, `MD08.05` ou `MD08.07` a `PASS`.

## Registro anterior preservado

**Data:** 2026-12-20
**Estado:** `IN_PROGRESS`
**Trilha:** Mega Drive / MD08.02.01, MD08.05, MD08.07
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`

## Baseline e isolamento

- Base MD07: `b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`.
- Revisão no início deste complemento: `0a2b0e26d9c111a75bc43a868e9b57a139031ad4`.
- Commit de implementação e documentação desta etapa: `033d4f1e9c0cb9eb2e5c30fe730ab79d3222d89e`, já enviado a `origin/feat/md08-real-rtp-graphics` e confirmado no readback GitHub.
- Commit de registro Git subsequente: `50459169d166027ecdfed618dd8dc72056b01350`, confirmado como HEAD remoto antes do readback final do Drive.
- Branch/worktree permanecem dedicadas a MD08. Nenhum arquivo de `crates/`, `plugins/`, `scripts/` ou do checkout `main` foi editado.
- O lock da sessão `md08-battle-continuation-20261220` foi liberado e uma tentativa exclusiva não bloqueante confirmou a trilha livre. A sessão `md08-drive-readback-20261220` readquiriu o lock para fechar o primeiro sync do Drive e também foi liberada. Esta verificação final readquiriu o lock como `md08-multiformation-parity-20261220`; nenhuma fonte foi alterada nesta inspeção e a liberação ocorrerá após o checkpoint ser enviado e lido de volta.
- `docs/DEVLOG.md` e `docs/ROADMAP_RM2K3_AI_STUDIO.md` já tinham alterações locais e foram mantidos. `docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md` e `docs/adr/0029-architecture-boundaries-and-multiagent-continuity.md` já estavam sem rastreamento nesta branch; foram preservados sem staging.

## Alterações

- `battle_layout.c/.h`: layout geométrico de até quatro slots por lado. Usa dimensões pixel informadas, mantém posições da tropa quando o espelhamento cabe sem sobreposição e aplica grade determinística na metade esquerda em caso de colisão/posição inválida.
- `main.c`: inimigos à esquerda e heróis à direita; espelhamento horizontal no hardware VDP com reordenação das colunas de origem; deslocamentos de ataque para dentro; cursor individual baseado nos tiles System2. A UI tem painéis separados para mensagem, inimigos, grupo e comandos, usando recursos System/System2, com barras HP/MP/ATB e estados.
- `battle_fsm.c/.h`: seleção e navegação de habilidades/itens e salto de alvos mortos/inativos, mantendo a FSM ATB existente.
- `Makefile` + testes C: targets de layout e FSM.
- Não foi adicionada barra LIMIT. Event VM, menus, SRAM e XGM2 existentes foram preservados.

## Validação executada

- `make test`: passou. Cobre layout 1×1, 3×2, 4×4 sintético com dimensões inimigas variadas, geometria inválida, transição ATB, habilidade/item e salto de alvo morto.
- Duas cópias temporárias limpas e independentes regeneraram assets instalados e executaram `make clean` + `make all QA_AUTODEMO=0`. SGDK: `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`.
- Ambas as ROMs: `262144` bytes; SHA-256 idêntico `8a4c3269af706911633325fefc87f1ff6238c249964a517af7b5724b4d503af1`. Sem `-DQA_AUTODEMO`.
- BlastEm/Xvfb executou a ROM da build final. Capturas reais mostram exploração, menu, composição 1×1, alvo, habilidades e itens. O MP4 é uma captura visual real de 15 s, sem faixa de áudio. `SDL_AUDIODRIVER=dummy` foi usado nessa captura visual e não valida audibilidade XGM2.
- A prancha `sgd-maker-md08-graphics-fix-comparison.png` mantém os cinco estágios e atualiza as amostras finais BattleCharSet/Monster para a nova orientação. RTP original: `Male Hero A.png` SHA-256 `dc7dc80f79a708c55fe6661e94c6b437386c285aeee6b6ab9aa7418492266433`; `Goblin.png` SHA-256 `3b3454e2fa40476bfc0760d0d4709c62d6cef67857207509855a17362273861d`.
- Hashes e tamanhos dos artefatos estão em [sgd-maker-md08-graphics-fix-build-info.md](sgd-maker-md08-graphics-fix-build-info.md). `git diff --check` passou.

## Gating e pendências

- Só foi executado um encontro real com um ator e um inimigo. A fixture gera uma superfície única de ator `48×48` e uma de monstro `48×80`. Múltiplos battlers com assets/dimensões reais, mudanças de formação e animações simultâneas não estão demonstrados; 3×2/4×4/mistos são testes sintéticos do layout.
- `integrations/md-assets/src/bin/md06_compile.rs` ainda constrói em código um `IrDocument` de batalha com `Alex`, `Goblin` e `GoblinScout` contendo um único membro. Não há ligação entre party/tropas e referências BattleCharSet/Monster extraídas do LDB; por isso a captura runtime continua 1×1 e não comprova formações do projeto.
- Efeitos/armas não têm camada de renderização própria neste incremento; somente o avanço do battler e as poses de herói existentes foram ajustados. O posicionamento de efeitos, armas e animações simultâneas segue pendente.
- Não foi medido limite de sprites por scanline.
- Não foi capturada cena equivalente no `RPG_RT.exe`; a prancha avisa que a captura existente usa outra cena/câmera e não prova paridade.
- SRAM/cold boot e XGM2 audível não foram repetidos neste complemento.
- `MD08.02`, `MD08.05` e `MD08.07` seguem `IN_PROGRESS`; não declarar `PASS`.
- Próximo gate: substituir a fixture literal pela party/tropa e associação de assets extraídas do projeto, carregar superfícies por entidade e dimensões do arquivo original, depois capturar a mesma formação no `RPG_RT.exe` e BlastEm, incluindo 1×1, 3×2 e 4×N.
- Oito artefatos foram atualizados in-place na pasta plana [Meu Drive / antigravity / sgdmaker](https://drive.google.com/drive/folders/1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF), sem criar subpastas/cópias. Readback de metadados confirmou título, MIME, tamanho e SHA-256 de cada arquivo contra a cópia local; os mesmos oito IDs foram preservados. O build-info local registra os hashes. O checkpoint técnico mantém os gates abertos descritos acima.

---

# Checkpoint anterior — reauditoria e layout de batalha (histórico supersedido)

**Data:** 2026-12-20
**Estado:** `IN_PROGRESS`
**Trilha:** Mega Drive / MD08.02
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`

## Baseline

- Base MD07: `b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`.
- HEAD de entrada e `origin/feat/md08-real-rtp-graphics`: `0a2b0e26d9c111a75bc43a868e9b57a139031ad4`.
- A branch diverge da `origin/main` (`26` commits só em `main`, `16` só em MD08); não integrar `main` inteira sem revisão de limites.
- Ao iniciar este incremento, `docs/DEVLOG.md` e `docs/ROADMAP_RM2K3_AI_STUDIO.md` já tinham alterações locais. Foram preservadas e complementadas; não houve `reset`, `clean` ou descarte.

## Trabalho desta etapa

- Auditoria do compilador confirmou que os assets são resolvidos por nome fixo (`Exterior`, `Actor1`, `Male Hero A`, `Goblin`, `Grassland`, `System`, `System2A`) em `integrations/md-assets/src/bin/md06_compile.rs` e que a cena `Village` e suas camadas são construídas manualmente. A flag de assets reais exige recursos válidos, mas não torna a seleção orientada pelas referências reais do projeto.
- `integrations/md-audio/src/bin/md07_compile.rs` ainda gera faixas e inventário padrão (`default_*`); música, itens e recursos de áudio não vêm do projeto compilado.
- MD08.01 incorporou os documentos P0 de `origin/main` (`docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md`, ADR 0029) a esta branch por arquivo. Não houve cherry-pick de código, CI ou scripts; o checkout `main` e os caminhos `scripts/`, `crates/` e `plugins/` ficaram intactos.
- A captura de batalha anterior tinha sobreposição de texto, barras e comandos. Em `experiments/md08-real-rtp-graphics/src/main.c`, as linhas foram separadas para log, status, barras e opções de comando. `battle_fsm.c` mantém a sequência de ações e usa navegação D-pad 2×2.
- O runtime continua com Event VM, FSM ATB, menu, áudio XGM2 e SRAM existentes. Este patch não extrai esses subsistemas nem resolve a dependência de demonstração.

## Verificação

- Build executado em cópia temporária de `HEAD` com os dois arquivos C modificados copiados por cima: `make all QA_AUTODEMO=0` em `/tmp/sgd-maker-md08-ui-check-20261220/experiments/md08-real-rtp-graphics`.
- Build terminou com sucesso no SGDK pinned `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`; não foi usado `-DQA_AUTODEMO`. É uma build única, não duas builds limpas reproduzíveis.
- ROM temporária: `262144` bytes; SHA-256 `0ec7ede4054b59298985c70ea0d7c3f7fed7e27a5112a806e9caf4343347169c`.
- Test Play em BlastEm/Xvfb: D-pad moveu foco entre Attack, Skill, Item e Defend; Attack abriu seleção de alvo e executou `Alex hits Goblin 16`.
- Captura visual local ignorada pelo Git: `experiments/md08-real-rtp-graphics/out/captures/md08-battle-ui-layout-check-20261220.png`, 800×600; SHA-256 `20c72d1131e4b4e89901374005e9b0225ae3a392ebf5a751a4a973df115ebe76`.
- `git diff --check` passou. Formatação/Clippy/testes Rust não foram repetidos porque não houve alteração Rust nesta etapa.

## Gates e pendências

- **MD08.02:** `IN_PROGRESS`; o layout do menu de batalha foi verificado em BlastEm. Faltam as demais telas, margem e clipping em exploração/diálogo, comparação com RPG_RT.exe e repetição dos ciclos completos.
- **MD08.03/04/07/09:** pendentes: resolver assets a partir das referências do projeto, importar mapas/IR em vez de dados `Village` fixos, consumir dados reais de batalha e conectar entrada única de compilação.
- **MD08.06/08/10/11:** pendentes: generalização de atores/animações, runtime reutilizável, segunda fixture independente, medidas reais de hardware e gates de qualidade.
- Duas builds limpas, gameplay integral, SRAM em cold boot, áudio real e publicação no Google Drive não foram repetidos nesta etapa. Não declarar `PASS` para MD08.02 nem para a evolução MD08.
- Nenhum commit, push ou upload Drive foi feito nesta continuação.

## Lock

- O PID anterior `1552984` (com filho `1553048`) mantinha `flock` sem metadados de sessão. Ambos foram encerrados após autorização direta do usuário.
- O lock oficial foi adquirido e liberado após o checkpoint da correção gráfica pela sessão `md08-analysis-dev-20261220`, PID `1848884`.
- Para a continuação MD08.01, o lock foi readquirido pelo `scripts/session_lock.py`, sessão `md08-p0-audit-20261220`, PID `1867800`; será liberado depois de salvar este checkpoint atualizado.

## Próxima ação

Reconciliar o contrato MD08 com o Engineering Standard/P0 sem merge indiscriminado de `main`; depois substituir seletores e cenas fixos por referências fornecidas por `md-ir`/`md-map`, mantendo os módulos existentes e o runtime de Trilha A.

# Continuação — validação de formação incompleta (IN_PROGRESS)

**Data:** 2026-12-20
**Branch/HEAD remoto confirmado:** `feat/md08-real-rtp-graphics@3b47d3b236328f44c7a44b154a3bb81d19deb82d`. A consulta `git fetch origin feat/md08-real-rtp-graphics` confirmou o mesmo HEAD remoto. `origin/main` foi consultada e está em `fcc2a371f25bbb38a3548ae7d23a2641129ed148`.

- `AGENTS.md`, `docs/ENGINEERING_STANDARD.md`, ADR 0029 e roadmap foram relidos nesta retomada. Os gates P0 aplicados foram lock exclusivo, testes direcionados, preservação de worktrees, diagnóstico explícito e não declarar PASS amplo.
- Estado observado em `md-ir/src/reader.rs`: a conversão de `TroopInfo` só copia `member_count` e `page_count`; `IrTroop.members` fica vazio. `md-battle` anteriormente ignorava a divergência, portanto uma futura ligação do IR real ao `md06_compile` produziria tropa sem membros sem erro.
- `integrations/md-battle/src/compiler.rs` agora retorna erro explícito quando `members.len() != member_count`, após checar primeiro o limite existente de quatro para preservar o diagnóstico anterior. Teste negativo em `integrations/md-battle/tests/md05_battle_compiler.rs` confirma o caso não decodificado.
- Validação executada: `cargo fmt --manifest-path integrations/md-battle/Cargo.toml -- --check`; `cargo clippy --manifest-path integrations/md-battle/Cargo.toml --all-targets -- -D warnings`; `cargo test --manifest-path integrations/md-battle/Cargo.toml` (7 testes de integração passaram, 0 falhas); `git diff --check` passou.
- A Trilha A tem alterações locais em `crates/project-core/src/inspect.rs` e outros arquivos; não foram lidos/escritos bytes do checkout dela nem alterados arquivos `crates/` nesta worktree MD08. O contrato read-only de `TroopMember` precisa ser coordenado com o trabalho ativo da Trilha A antes de compilar formações reais.
- Lock oficial da sessão atual: `megadrive` (`codex-md08-formation-compile-20261220`) e `shared-architecture` (`codex-md08-troop-contract-20261220`) ativos até registrar este checkpoint; liberação em ordem inversa após validar o registro.
- Commit local: `80f2c28` (`fix(md-battle): reject incomplete troop formation IR`). Push pendente: `git push` falhou sem Username/credenciais no ambiente sem TTY; `gh` não está instalado; o conector GitHub retornou 403 `Resource not accessible by integration` ao criar blob. O remoto permanece em `3b47d3b`, portanto nenhuma CI remota foi iniciada.
- Estado continua `IN_PROGRESS`. Nenhuma ROM nova, BlastEm, comparação com RPG_RT.exe, medida de sprites por scanline, cold boot SRAM ou homologação auditiva foi executada nesta continuação.

## Retomada após adoção do Engineering Standard — 2026-12-20

- A main remota foi consultada: `origin/main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`. Foram relidos `AGENTS.md`, `docs/ENGINEERING_STANDARD.md`, ADR 0029 e `docs/ROADMAP_CONSOLIDADO.md`. O objetivo MD08 permanece em progresso e os gates de homologação não foram alterados para PASS.
- Estado preservado: branch `feat/md08-real-rtp-graphics`, worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, baseline/HEAD inicial `129620dad25643f936c9b30cb00beb58410a6302`; 25 caminhos já estavam alterados e `integrations/md-assets/src/project_battle.rs`/fixture C estavam não rastreados. Não houve reset, clean, staging, commit ou push. O checkout principal preserva `RPG_RT.edb` não rastreado e a worktree R10.12 não foi tocada.
- Os locks `megadrive` e `shared-architecture` foram adquiridos por esta sessão para a inspeção da fronteira. Os edits executados ficaram limitados a `integrations/md-ir/src/reader.rs`; nenhum arquivo Project Core foi alterado nesta continuação. O processo BlastEm PID 1550811 continuou ativo e não foi interrompido.
- A fonte IR agora rejeita `battler_index` presente com tipo/formato inválido, em vez de descartá-lo silenciosamente como `None`. Testes negativos também cobrem divergência entre contagem declarada e registros de membros de tropa. Membros incompletos continuam falhando de forma explícita.
- Validação executada: `cargo fmt --manifest-path integrations/md-ir/Cargo.toml`; `cargo test --manifest-path integrations/md-ir/Cargo.toml` (8 unitários + 2 eventos + 2 database passaram; 0 falhas); `cargo clippy --manifest-path integrations/md-ir/Cargo.toml --all-targets -- -D warnings` passou; `git diff --check` passou.
- Limite atual: o relatório Project Core usado pelo contrato local serializa `battler_index` como `null` porque o campo ainda não é exposto em `BattlerAnimationPoseInfo`. A IR agora falha se esse campo vier com dado malformado, mas a associação de poses reais não está demonstrada. O contrato canônico continua dependendo de coordenação/validação dos campos existentes no checkout compartilhado, cujo estado local não foi alterado.
- Drive: autorização para os três IDs canônicos foi concedida, mas o conector não aplicou a tentativa anterior: `roadmap-consolidado.md` conservou `modifiedTime` de 2026-12-19T13:12:36.528Z e hash antigo; todos os três arquivos foram encontrados uma vez na pasta plana. Nenhuma permissão foi alterada ou duplicata criada. Atualização administrativa permanece bloqueada pela escrita não efetiva.
- Próximo passo: após a sessão BlastEm liberar a janela de validação, concluir a associação de party, `TroopMember` e poses pela IR; integrar sem XML semântico paralelo; validar exporter/runtime e as evidências gráficas/auditivas conforme os gates de MD08.00-A. Não usar hashes de builds anteriores como evidência do binário novo.


## Auditoria incremental de builds e workspaces — 2026-12-20

- Revisão de estado: `HEAD=129620dad25643f936c9b30cb00beb58410a6302`; `origin/feat/md08-real-rtp-graphics=3b47d3b236328f44c7a44b154a3bb81d19deb82d`; `origin/main=fcc2a371f25bbb38a3548ae7d23a2641129ed148`. Alterações locais mantidas.
- `cargo check --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passou. `cargo test --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passou (4); `md-assets --lib` passou (3); `md-battle` passou (8); teste Project Core `database_catalogs_are_typed_paginated_and_equipment_is_a_filtered_item_view` passou (1). Os resultados são unitários/compile checks e não comprovam exportação de um projeto RM2K3 real.
- Foram encontrados dois artefatos temporários de build limpa em `/tmp/md08-clean-build-{1,2}.bin`, cada um com 262144 bytes e SHA-256 `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380`; `cmp` confirmou igualdade entre ambos e o `experiments/md08-real-rtp-graphics/out/rom.bin` presente. Eles precedem a última mudança em `md-ir/src/reader.rs` e não são declarados versão candidata homologada.
- Um processo BlastEm preexistente (PID `1550811`, container `md08-coldboot-readback`) continuou ativo. Outro processo/container `md08-sram-check` estava vivo e executava uma ROM temporária de `/tmp`; seus resultados não foram assumidos como concluídos nem atribuídos ao binário da worktree. Nenhuma sessão foi encerrada por esta revisão.
- Permanecem sem demonstração nesta retomada: exporter com projeto fonte completo, duas builds limpas da versão candidata atual, gameplay integrado, leitura SRAM após cold boot para essa candidata, captura de áudio real e comparação equivalente com RPG_RT.exe. MD08 continua `IN_PROGRESS`.


## Correção de status do caminho semântico e gate de integração — 2026-12-21

- Inspeção direta do código atual corrigiu dois registros anteriores: `md-assets/src/project_battle.rs` não chama `lcf2xml`; o `md06_compile` consome `load_ir_from_project` e seleciona dados em `ProjectBattleData`. As referências antigas a parsing XML descreviam uma tentativa anterior e não representam os arquivos atuais.
- O delta local de Project Core/IR agora inclui membros ordenados de tropa e `battler_index`; a IR valida contagem e tipos. `cargo check --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` passou. Essa alteração compartilhada ainda precisa de revisão coordenada antes de integração.
- `MD08.00-A` não está bloqueada pela ausência de API no código local. O gate atual é validar exportação com projeto fonte completo, confirmar o código C/runtime com assets da formação selecionada e vincular builds/evidências à candidata final. O BlastEm antigo PID `1550811` permaneceu fora desta sessão e não foi interrompido. O container temporário `md08-sram-check` desapareceu antes do readback final; não foi possível obter seu código de saída/log final e nenhum resultado SRAM foi contado como aprovado.


## Readback SRAM temporário — 2026-12-21 (sem PASS)

- A captura `/tmp/md08-sram-saved.png` exibe a mensagem `SAVED SLOT 1 (SEQ #1)` na ROM temporária `/tmp/md08-sram-test-20261220.bin`. Uma sessão BlastEm posterior, também iniciada sobre esse binário temporário, exibiu os dois slots como `EMPTY` em `/tmp/md08-sram-load-screen.png`.
- O único arquivo SRAM no volume de dados observado foi `/tmp/md08-blastem-userdata/blastem/rom/save.sram` (32768 bytes), SHA-256 `773eb76cd2c3e1231b2b811fb433657b2de737d5732e203c565a54afcd292e18`, com mtime anterior às capturas de gravação.
- Não há sequência correlacionada de hashes/código de saída que prove que a primeira sessão encerrou normalmente, que a gravação foi descarregada para esse arquivo e que a segunda sessão leu o mesmo estado. Portanto o teste é inconclusivo e não prova cold boot; investigar flush/identidade do arquivo SRAM em uma execução controlada sem concorrer com BlastEm da worktree. As sessões externas não foram interrompidas.


## Gates de qualidade Rust — 2026-12-21

- `cargo fmt --all -- --check` na raiz: passou. `cargo clippy --workspace --all-targets -- -D warnings`: passou. `cargo test --workspace`: 363 aprovados, 0 falhas, 7 ignorados. O teste focal de Project Core para `database_record_read` de membros de tropa/poses foi incluído no workspace.
- No workspace isolado `md-assets`, corrigi 14 diagnósticos Clippy de `md06_compile.rs` em loops de paleta, faixas explícitas, um alias para o tipo de layout e escrita de caractere; comportamento geométrico/dados ficou equivalente. `cargo fmt --manifest-path integrations/md-assets/Cargo.toml -- --check`, Clippy all-targets sem warnings e `cargo test --manifest-path integrations/md-assets/Cargo.toml` passaram (3 lib + 5 bin + 6 integração; 14 aprovados, 0 falhas). Testes negativos imprimem diagnósticos esperados para entrada ausente/inválida.
- `cargo fmt --manifest-path integrations/md-battle/Cargo.toml -- --check` e Clippy all-targets sem warnings passaram; os 8 testes de `md-battle` tinham passado na verificação anterior.
- Os gates confirmam qualidade/contratos Rust, não exportação de projeto RM2K3 completo nem gameplay/runtime. O readback SRAM temporário permanece inconclusivo conforme a seção acima.


- Novo teste `md08_emits_project_ordered_multi_actor_and_enemy_asset_tables` valida o C gerado para 2 atores, 2 assets Monster com dimensões/chunks diferentes e mapeamento de três registros de inimigo `[0, 1, 0]`. `cargo test --manifest-path integrations/md-assets/Cargo.toml` passou agora com 14 testes no total; fmt e Clippy all-targets também passaram. Isso verifica tabelas geradas, não a execução dessas formações em SGDK/BlastEm.


- Commit local desta integração: `62fe40a2f556bc44b51475d7f33c79173d4a63c8` (`feat(md08): compile project-selected battle assets`), 27 arquivos. Inclui o delta Project Core/IR, seleção e geração de tabelas C, runtime de formação, testes e atualização dos registros. É um commit incremental de branch de desenvolvimento; não declara gates de release aprovados.
- No momento do checkpoint, branch sem alterações locais após o commit; `origin/feat/md08-real-rtp-graphics` está três commits atrás. Push/CI remotos ainda não foram executados nesta retomada.


### Push local do incremento MD08 — 2026-12-21

- Implementação e testes foram commitados localmente em `30dadc4319ea32bb46c9f7cc1d8e6450a745226f` (`feat(md08): compile project-selected battle assets`). A branch local estava três commits à frente de `origin/feat/md08-real-rtp-graphics`.
- `git push origin feat/md08-real-rtp-graphics` falhou com exit 128: `fatal: could not read Username for 'https://github.com': No such device or address`. `gh` não está instalado; o conector de GitHub teve 403 em tentativa anterior. `git ls-remote` continua acessível para leitura e confirmou o remoto em `3b47d3b236328f44c7a44b154a3bb81d19deb82d`. Nenhum push, PR ou CI remota foi realizado. Não houve alteração de configuração persistente.

## Atualização de retomada — push e captura pós-movimento — 2026-12-21

- O bloqueio anterior era específico ao transporte HTTPS. Com a chave SSH já carregada, `git push git@github.com:fagworio/sgd-maker.git refs/heads/feat/md08-real-rtp-graphics:refs/heads/feat/md08-real-rtp-graphics` avançou a branch remota de `3b47d3b236328f44c7a44b154a3bb81d19deb82d` para `23fedc4f92b9ff2f2f8129ada4cac573853b8275`. A configuração persistente do remote não foi alterada. O registro desta retomada será commitado e enviado também.
- `git status` confirmou a worktree limpa em `23fedc4` antes desta edição documental. Os seis artefatos de mídia existentes foram restaurados na pasta `out/captures/` após um `make clean` e os SHA-256 conferem com a tabela acima; não houve alteração binária nem regeneração de mídia.
- A ROM `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380` foi aberta no BlastEm. Uma captura depois de movimento direcional mantém o mapa renderizado. A captura após o botão de ação deixa a área inferior preta e não mostra diálogo, portanto não conta como validação de NPC/diálogo.
- `MD08.00-A`, `MD08.02`, `MD08.05` e `MD08.07` continuam `IN_PROGRESS`. Permanecem pendentes a matriz real 3×2/4+ heróis, efeitos e animações simultâneas, formações especiais, medição física por scanline e evidência utilizável de diálogo. A nova tentativa de captura não altera esses gates.
- Os oito arquivos do Drive continuam com os IDs existentes e sem subpastas; somente checkpoint e build-info precisam receber esta atualização e ter seus bytes/SHA-256 lidos de volta. Liberar o lock `megadrive` da sessão atual após esse readback.


## Correção de composição MD08.02.01 — 2026-12-21

- Causa raiz visual auditada: a implementação tratava coordenadas de centro do projeto como origem do retângulo. Ao subtrair metade das dimensões corretas, Horse e Mantis retomam a composição da tropa 0002; inimigos ficam à esquerda, Brian à direita e o renderer aplica flip horizontal ao ator. Nenhum asset RTP foi alterado permanentemente.
- A ROM candidata foi aberta e controlada no BlastEm. Capturas atuais mostram batalha 1×3, seleção de comando/alvo, exploração e menu. A comparação com `RPG_RT.exe` usa Brian Lv1, tropa 0002 (Horse + 2 Mantis) e Grassland. A prancha de cinco estágios, incluindo captura atual, está em `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-comparison.png`; Monster/Horse original SHA-256 `08b5b47d555e01b0d80394e8dae2ba1fb727128192fabbe309daaa12b53cba8f`.
- ROM de duas builds limpas reproduzíveis, sem `-DQA_AUTODEMO`: 262144 bytes, SHA-256 `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`. `make test` passou; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passaram na candidata antes da captura final. Build budget estima 35 sprites ativos, 11 por scanline/280 pixels, VRAM 54720 bytes; não é medição física.
- Gameplay de 15 s recapturado do monitor PipeWire/Pulse com driver de áudio real do BlastEm. MP4 H.264/AAC 48 kHz stereo, RMS −23.5571 dB e pico −12.6089 dB.
- Artefatos: ROM `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`; vídeo `35cafdf4e65dc15d501068a403b8255fe18d01bcf174f590aad6a5969f6abdf5`; exploração `a20ad8d0623918a11a2015abfb64488711ffdbe83d67265664677e5d9fc77270`; batalha `9128674aa530d4801159a946cc38a15680dc6e1437c893c97be9aff2dc327ed6`; menu `c7d3d17b614c1c5bfeaf3acbbe6ff252ff5bc689287de4d3aefdb6313d017569`; comparação `3576c60b7ec5f9e486c84a181d5a4ca831a0bfabe6e57e5018db3b376d72c83d`. Tamanhos estão na tabela atual do build-info.
- Matriz de runtime permanece parcial: a ROM usa um herói e a tropa real de três; 3v2/4vN só foram exercitados no layout sintético. Efeitos/poses simultâneos, formações especiais, scanline físico, NPC/diálogo e cold boot SRAM da candidata atual continuam sem prova. Nomes de batalha ainda aparecem abreviados. MD08 permanece `IN_PROGRESS`; nenhum gate amplo está em `PASS`.
- Publicação no Drive foi autorizada para os oito artefatos canônicos, mantendo IDs e pasta plana. O trabalho Git está na branch `feat/md08-real-rtp-graphics`; commit e readback Drive devem ser registrados antes de liberar o lock exclusivo `megadrive`.


## Retomada Git — 2026-12-21

- A correção de âncoras foi commitada como `533fb16137da014af7a0936e9f97a816beeede8c` (`fix(md08): honor authored battle center anchors`) e enviada por SSH para `feat/md08-real-rtp-graphics`. `git ls-remote` confirmou o mesmo SHA no remoto.
- `make test` foi repetido após a correção: layout 1v1, 3v2, 4v4 e geometria inválida passaram; FSM ATB, habilidades, itens e salto de alvo morto passaram. `git diff --check` passou.
- Publicação in-place concluída nos oito IDs existentes. Metadata readback confirmou `sha256Checksum` e tamanho iguais aos arquivos locais; listagem confirmou os oito nomes canônicos diretamente na pasta `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`. Nenhuma cópia ou subpasta foi criada.
- `crates/`, `plugins/`, `scripts/` e o checkout principal permanecem fora do diff desta revisão; nenhum RTP/asset proprietário foi adicionado ao Git.
- O readback final da branch confirmou `d518e7d06de05a9d3c9c73c6ae43ed6cdb44638b` como HEAD remoto de `feat/md08-real-rtp-graphics`; esse commit registra o readback Drive e o status do checkpoint.
- Os gates amplos seguem `IN_PROGRESS`: formação real 1×3 apenas, matriz 3×2/4×N com assets reais, formação especial, animações/efeitos simultâneos, amostragem física de scanline, SRAM cold boot, NPC/diálogo e rótulos completos ainda pendentes.


## Readback SRAM entre processos BlastEm — 2026-12-21

- Na ROM final `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`, o primeiro processo exibiu `SAVED SLOT 1 (SEQ #1)` e foi encerrado pelo menu Exit do BlastEm. O volume persistente continha `save.sram` com 32768 bytes e SHA-256 `0494b18b2ede37320ce7b86e75afd4d98ad3f3f9c6224d1804d67d79eff5a261`.
- Num processo BlastEm novo, usando a mesma ROM e pasta de dados, LOAD exibiu `Slot 1: LV1 HP:120 #1`; a confirmação mostrou `LOADED SLOT 1 (LV1 50G)`. O hash do arquivo ficou inalterado depois da leitura, e o log do emulador registrou `Loaded SRAM from .../save.sram`.
- Capturas: `experiments/md08-real-rtp-graphics/out/captures/md08-sram-coldboot-load-page.png` (34509 bytes, SHA-256 `90d752ecaf12125b6139f844b4f65c725a5d7b15d2cf5e0f523ef453719f8fa4`) e `md08-sram-coldboot-loaded.png` (35377 bytes, SHA-256 `9483be2f549c4d506e0c6cda53cbb87ab1ddd5240f5492d89dcf313ab823a6b8`). A evidência cobre cold start de processo BlastEm com persistência externa, não hardware físico.
- A primeira tentativa não encontrou a rota do evento e a captura `md08-npc-dialogue-attempt-no-dialog.png` mostra somente exploração. A rota corrigida e o resultado positivo estão registrados na seção mais recente abaixo; 3×2/4+, formações especiais, efeitos simultâneos, scanline física e paridade total de UI/fundo continuam pendentes. MD08 permanece `IN_PROGRESS`.


## Mensagem e escolhas de NPC ao vivo — 2026-12-21

- Na ROM `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`, a fixture real foi percorrida pela rota acessível até o evento `(5,6)`. A ação A mostrou a mensagem `ELDER: Real RM2K3 graphics!` e a moldura `[A: NEXT]`; A novamente mostrou `Enter Battle` e `Keep Exploring` na tela de escolha.
- Capturas locais: `experiments/md08-real-rtp-graphics/out/captures/md08-npc-dialogue-elder-message.png` (59324 bytes, SHA-256 `6ada3fb30c95aa9ef9569e86e1b636a21690451725188645c5ff4b38ed44e0f6`) e `md08-npc-choice-options.png` (58267 bytes, SHA-256 `e4d3d2fce215c3d80b74c34217e9f17971e996eb5868b19aacccfbdf67c64ac2`). A imagem é captura ao vivo, não composição.
- Está comprovada uma mensagem e a renderização de escolhas do Event VM; os ramos não foram escolhidos nesta sessão. 3×2/4+ reais, formação especial, efeitos simultâneos, scanline física e paridade total UI/fundo permanecem pendentes. MD08 segue `IN_PROGRESS`.


## Retomada mais recente — candidata atual 1×3 — 2026-12-21

- A fonte QA montada contém `System.party=[1]`, e `RPG_RT.ldb` permanece em 374229 bytes, SHA-256 `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. A rodada 2×3 descrita acima usou uma fixture descartável diferente; sua captura é histórica e não representa a fonte montada nesta revalidação.
- Duas builds limpas independentes com `QA_AUTODEMO=0`, `--require-real-assets`, QA Fixture e RTP instalado produziram a ROM atual de 262144 bytes, byte-idêntica, SHA-256 `0864cf3bd5cc584f9719056cc6fadeb19c764c0041f0774de16fe2b6ddd96fce`; `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`. `make -C experiments/md08-real-rtp-graphics test` passou depois do ajuste local de entrada de batalha.
- O ramo `Enter Battle` do Event VM agora limpa a janela de diálogo anterior antes de desenhar a batalha. O fluxo NPC → mensagem → escolhas → batalha foi executado ao vivo no BlastEm. Capturas atuais: mensagem `md08-event-real-npc-message-current.png` (7885 bytes, SHA-256 `f28f7607dc0ace5336902b331725a1978785639e428640bdc722c3cff873b32e`); opções `md08-event-real-choice-current.png` (7747 bytes, `0f878a6f116d98a934bd5a91586bd6480a9b3493190540b5175d1bae2d5d3b00`); batalha com Brian pronto `sgd-maker-md08-graphics-fix-battle.png` (40574 bytes, `fb7543cf57a996a2d08bd84e78acdcd31a5d4f04b6d472941fdc0575f6eb0a4d`).
- Exploração e menu foram recapturados da mesma ROM atual, respectivamente 30449 bytes / SHA-256 `ade5ab2656eba2d677f8a5bc89db9fab9877d0e6b7f1a79aa6ee5e10721ddfed` e 17912 bytes / `014789b204d71bbdae11aa8cfa11f479d25b7e81e03044c66029498cbc20cb4d`.
- Gameplay: 25 s H.264/AAC stereo 48 kHz, 1271395 bytes, SHA-256 `33648c3eee76e256b64fecc85caa39729490f0a4f10c04125f72ecc78b9b2b14`, gravado por x11grab e pelo monitor Pulse real `alsa_output.pci-0000_00_1f.3.analog-stereo.monitor`. O vídeo mostra exploração, menu, início de batalha ATB e uma ação inimiga; AAC medido em RMS −23,59 dBFS e pico −13,24 dBFS.
- A prancha atual de cinco estágios foi regenerada com os artefatos `battlechar_1_orig.png` a `battlechar_4_tiles.png` do exporter atual e a captura atual de batalha. Tem 2400×1536, 909914 bytes, SHA-256 `f8facf837911a4068c330e6e2e8740d3849eea3ed0e0621e7a5c937f3f0be339`; vincula `BattleCharSet/Man2 B.png` original (`580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`) à captura BlastEm e compara a mesma LDB/tropa no RPG_RT.exe. Fundo, escala e UI ainda diferem.
- MD08 continua `IN_PROGRESS`. Party real 3×2/4+, formações especiais, ataques/efeitos/poses simultâneos, amostragem física de sprites por scanline, cold boot SRAM desta candidata e paridade integral de UI/fundo permanecem sem prova.
- A correção do reset de WINDOW e os registros acima foram commitados em `30980fcd0428cd271f5270a0ec66d0d7fb1fdd64` (`fix(md08): clear event window on battle transition`), enviados por SSH e confirmados por `git ls-remote` como HEAD de `feat/md08-real-rtp-graphics`.
- Readback da pasta `Meu Drive / antigravity / sgdmaker`: os seis artefatos e os dois documentos foram atualizados nos oito IDs existentes. Metadata confirmou bytes, SHA-256 e parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF` de cada ID; listagem direta confirmou os oito nomes na raiz plana, sem duplicatas/subpastas novas.

## Retomada do deslocamento de ataque — 2026-12-21

- Worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`; o lock exclusivo `megadrive` permaneceu adquirido por esta sessão.
- O lunge deixou de usar deslocamentos fixos e é calculado pela distância entre limites dos retângulos reais de atacante e alvo. Herói usa o inimigo selecionado, inimigo usa o slot de herói selecionado e skill de cura não avança. Código em `experiments/md08-real-rtp-graphics/src/{battle_layout.c,battle_layout.h,main.c}`; testes em `tests/battle_layout_test.c`.
- `make -C experiments/md08-real-rtp-graphics test` passou. Duas builds limpas com assets reais (`--require-real-assets`), `QA_AUTODEMO=0` e RTP instalado foram byte-idênticas: ROM de 262144 bytes, SHA-256 `f148e0388437cad5695889eba3db26beb0999a95128592fe39489ba43bd934d1`; `EXTRA_FLAGS` vazio.
- BlastEm executou Attack de Brian contra Mantis. A captura no avanço tem 640×480, 17702 bytes, SHA-256 `76469d841dd87a2002f4106c8f8875ebd79aa748236a97e78d8e0fa58b7061a9`. A prancha de 5 estágios é 2400×1536, 821586 bytes, SHA-256 `c8fab0deb98b5bc7e3499091c706e63d1a7d6d9db88640f12bebb824c127e7be`; ela vincula a fonte `BattleCharSet/Man2 B.png` (SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`) à ROM atual.
- Gameplay atualizado: 28 s, H.264 640×480 + AAC stereo 48 kHz, 823740 bytes, SHA-256 `8094d689f38cc98dc3066a3e2125f02bd35f0baa073a4988afb98bd186f53934`. BlastEm usou SDL PulseAudio e o monitor do sink PipeWire real; foi o único sink input, com RMS −23,6 dB e pico −13,4 dB. `md08-enemy-attack-lunge.png` registra Horse avançando à direita contra Brian, complementando a captura do herói atacando à esquerda. Party real 3×2/4+, formação especial, efeitos simultâneos, scanline física e paridade integral de fundo/UI seguem abertos; MD08 permanece `IN_PROGRESS`. `RPG_RT.edb` não rastreado foi preservado sem alterações.
- Publicação: os oito artefatos canônicos MD08 foram atualizados in-place nos IDs existentes da pasta plana; readback confirmou tamanhos e SHA-256 locais. A atualização do ID `1vceJG6GqnqVuL1pw3SF-SEGFjZk1_zJm` (`roadmap-consolidado.md`) retornou 403 `appNotAuthorizedToFile`; seu `modifiedTime` permanece `2026-12-19T13:12:36.528Z`. Não foi criada cópia. O roadmap local `docs/ROADMAP_CONSOLIDADO.md` contém o registro atual.

### Retomada — contrato de autoformação e poses — 2026-12-21

- Snapshot Project Core read-only inclui tipo/ID de animação da pose, tabela de armas, animação de arma do item e campos de formação/terreno/randomização da tropa. `md-ir` mantém os dados de cada membro e rejeita registros incompletos; `md-battle` carrega `auto_alignment` no spec C.
- A rota autoalinhada do renderer distribui inimigos em duas colunas, empilhando alturas individuais reais. Coordenadas de TroopMember continuam preservadas no modo manual. Testes C sintéticos cobrem 1, 3 e 4 inimigos, dimensões mistas e limites.
- Comando read-only `cargo run --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile -- --project-dir "/home/joaofagner/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture" --rtp-dir "/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP" --require-real-assets --out-h /tmp/md08-project-probe/assets-current.h --out-report /tmp/md08-project-probe/report-current.json`: sucesso, tropa 0002, 3 membros, 2 assets inimigos, auto-alignment `0`, 1 membro na party inicial.
- Testes já passaram: C `make ... test`; `cargo test -p sgd-maker-project-core` (176 pass, 5 ignored); testes e Clippy all-targets dos crates `md-ir`, `md-assets`, `md-battle`; `cargo test --workspace`; Clippy da raiz; `cargo fmt --all -- --check`; `git diff --check`.
- O lock exclusivo `megadrive` permanece no PID 2583527. O proprietário disse para aguardar. Não reconstruir ROM, capturar, publicar, commitar ou enviar até a liberação e posterior validação visual. Animações comuns de batalha e sprites/armas continuam sem renderização e a camada de arma ainda é preservada somente no IR. MD08 segue `IN_PROGRESS`.

## Checkpoint atual — correção MD08.01 D/C — 2026-12-21

- Branch `feat/md08-real-rtp-graphics`, commit `75c4642ef557d5fe193dea8047b2493d37e2cde2`, push SSH confirmado no mesmo SHA. HTTPS recusou credenciais não interativas; remoto SSH enviou com sucesso.
- Map0002 `Brian's House` (20×15), ChipSet 3 `Interior`, início (10,6), continua sendo a cena pequena homologada. Corrigida ordem de extração D1–D12 e fonte C1–C3 para os IDs 3000–3149; primeiro frame C é estático até suporte temporal. Dois novos testes verificam todos os blocos/colunas.
- ROM reproduzível: 262144 bytes, SHA-256 `b30d0cfed1189456e69e2c1fc3f1650f9a731613e00b6dc38e585ddf8c0f7ad1`. Captura local de exploração hash `71bb83eaed514fe792bc90d86c121a48d01042b3a5584917514a0a6117e45789`. Prancha de cinco estágios hash `644119cb0a0745ae511faaa5922fd3752e5894a9d0fd24c525aa22cc5d3b2745`, origem ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.
- `cargo fmt`, Clippy, workspace tests (um ignored preexistente), md-map/md-assets, testes C layout/FSM ATB e diff check passaram. Builds sempre sem `-DQA_AUTODEMO`, usando `TMPDIR=/dev/shm` por quota.
- Gate ainda aberto: tentativa RPG_RT Test Play preta; comparação equivalente sem evidência. Falta animação C/water, homologação de composição/camadas mais ampla e gameplay atual vinculado ao ROM. MD08.01 segue `IN_PROGRESS`.

### Comparação RPG_RT reexecutada — 2026-12-21

A primeira tentativa com argumento extra `Window` ficou preta. No clone QA, a linha padrão `RPG_RT.exe TestPlay` abriu Map0002 e a captura válida mede 644×484, SHA-256 `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`. A prancha atualizada `md08-map-five-stage-interior.png` mede 1800×1780 e tem SHA-256 `6eb7a48c51f2d44bbfd22f20c2fc0a03c1d44be57162dba6c255b09fa0c50a89`; exibe BlastEm e RPG_RT lado a lado. A diferença é grande e continua sendo gate, sem paridade nem PASS.

### Correção de tiles E/F/C — build e comparação atuais — 2026-12-21

A captura RPG_RT real do clone QA permitiu isolar outra causa: ordem row-major dentro das regiões E/F e origem física dos frames C. Código atualizado, testes cobrem todos os IDs E/F, D1–D12 e C1–C3. O piso/mobília no BlastEm agora acompanham o original com muito mais precisão.

ROM atual: 262144 bytes; duas builds limpas `QA_AUTODEMO=0` idênticas, SHA-256 `3bb02ce5c88226b30e64985367ff737941e05659d0f1023ad8a3f7f9123fac33`. BlastEm capture `74edc06eafabbeea5e58b91c21ccda563f5570358d270a245e28fb786a7f44ce`; RPG_RT `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`; five-stage/runtime board `0d612b2de00bb3149eeef7795471f46fdcf5f81c90494e11ecaf350e3e02f0cb`. Ainda diferem sprites/HUD e detalhes; C/water temporal não está implementado. MD08.01 permanece `IN_PROGRESS`.
# Checkpoint retomável — MD08.01-C animação de tiles C — 2026-12-21

## Continuação MD08.01 — água A1/A2/B — 2026-12-21

- Estado do checkout: worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`; o lock `megadrive` desta tarefa segue mantido pelo PID 2842142 (`session_lock.py hold`, sessão `md08-map-c-animation-20261221`). O holder é processo explícito de lock, não deadlock; o probe não bloqueante no caminho correto falha como esperado enquanto está adquirido.
- Código local pendente: `md-map` decodifica tipos, padrões e profundidade da água; extrator puxa a folha A1/A2/B; compiler/codegen emite três conjuntos de quadrantes VDP por célula; runtime troca esses tiles em conjunto com o relógio C. Ajustado também o índice invertido da água B profunda e adicionada regressão.
- Testes focais atuais: `cargo test --manifest-path integrations/md-map/Cargo.toml` — 20 passaram; `cargo test --manifest-path integrations/md-assets/Cargo.toml` — 26 passaram, incluindo os casos negativos anti-placeholder.
- Bloqueio de evidência: Map0002 homologado não tem água. Código e testes ainda não demonstram frames de água no BlastEm em uma cena real. Não alterar a fixture canônica para fabricar prova; preparar apenas uma cópia descartável marcada se a validação visual for necessária. A build reproduzível/ROM e novas capturas ainda precisam ser refeitas depois deste patch.
- Sem mudanças em `crates/`, `plugins/`, `scripts/` ou `main`; `RPG_RT.edb` e mídias geradas na raiz continuam fora do staging. Estado MD08.01 `IN_PROGRESS`.
- Build reexecutado depois do patch: 262144 bytes, SHA-256 `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`; `md06_budget_report.json` selecionou Map0002, 266 tiles e zero células de água animada. O conteúdo da ROM não muda ao corrigir o resolvedor de água pois a cena de origem não usa água. `cargo fmt --all -- --check`, Clippy workspace e `TMPDIR=/dev/shm cargo test --workspace` passaram; o primeiro test run sem TMPDIR encontrou `EDQUOT`. Nenhuma captura da água foi feita; gate visual continua aberto.
- Captura BlastEm foi reaberta na ROM atual dentro do container em display isolado: `sgd-maker-md08-graphics-fix-exploration.png` 640×480 SHA-256 `ef6a698b51104454a5708b1aba58383ddefd1618487c3b8f99202156c585fd12`. Prancha atualizada para a ROM atual, com as cinco etapas e a captura RPG_RT da mesma Map0002: `sgd-maker-md08-graphics-fix-comparison.png` 2000×1670 SHA-256 `bf40e893ea151264e073114e8df249b2bda649e9a5a53ceb44019edab16e5324`. A comparação confirma o pipeline visual real, mas mostra diferenças de HUD, sprites e escala.
- Gameplay foi regravado da ROM `5943ec…b995`: 6 s H.264 800×600, 12608 bytes, SHA-256 `5d317c919af1f83ee625133c1ac97950fd143b9c1a05a8410ab26eb43ee9e781`, sem áudio. XGM2 segue sem homologação auditiva.
- Correção autotile: D46 agora é composição das quatro bordas exteriores `[12,17,42,47]`, D47/48 centro, D49 preview. `cargo test --manifest-path integrations/md-map/Cargo.toml` passou (10 unitários + 10 integração). Map0002 não possui ID 46, então o screenshot atual não cobre visualmente esse caso.
- Relatório AOT ampliado via `evaluate_map_budget`: Map0002 266 tiles únicos/1721 brutos; 16.704 B VRAM map-only, 13.612 B de dados de mapa na ROM, 556 B RAM de colisão/estado, 256 B DMA/step de scroll (estimado). Cena exploração total do report: 32.096 B VRAM e 1.152 B/frame de DMA estimados, ambos fit. Layer report: 11 quadrants superiores prioritários, 680 transparentes; zero água.
- Teste visual do limite sul com `Down` no BlastEm; a câmera desloca o Map0002 e limita no edge do mapa. Evidência local `sgd-maker-md08-graphics-fix-scrolling.png` (1320×620; SHA-256 `506dec0c047438cb61ae4106eab3a4d37f66007f18352beea6bcd28f843686b5`). Sem alteração de movimento.
- Rebuild assets precisou `LD_LIBRARY_PATH=/home/joaofagner/.local/lib` para `lcf2xml` encontrar `liblcf.so.0`; com esse env `--require-real-assets` passou. ROM seguiu 262144 B, SHA `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`, pois Map0002 não usa D46. Clippy e workspace test passaram; make C passou com `TMPDIR=/dev/shm`. Estado permanece `IN_PROGRESS`.

- Worktree `/home/joaofagner/workfolder/sgd-maker-md08-gfx`, branch `feat/md08-real-rtp-graphics`; base de trabalho após `6d9a471`. O holder antigo PID 2807806 encerrou e liberou o lock. Ele seguia o loop persistente de `session_lock.py hold`, com fd 3 aberto no `track-megadrive.flock`; era o dono explícito normal do lock, não mutex interno preso nem deadlock. O lock foi readquirido por PID 2842142, sessão `md08-map-c-animation-20261221`. O usuário autorizou parar/subir processos desta própria tarefa.
- Alterações locais pendentes de commit: `integrations/md-assets/src/sheets.rs` exporta 48 tiles dos 4 frames de C1–C3; `integrations/md-assets/src/bin/md06_compile.rs` emite os tiles e as células animadas de Map0002 e atualiza orçamento; `experiments/md08-real-rtp-graphics/src/main.c` atualiza o bloco C usado em VRAM a cada 6 VBlanks; teste de extração cobre os quatro frames; novo gerador `tools/md08_map_evidence_board.py`. Sem mudanças em `crates/`, `plugins/`, `scripts/` ou no checkout main; `RPG_RT.edb` segue fora do staging.
- Testes concluídos sem falha: fmt check, Clippy workspace, cargo test workspace, `md-assets` e `md-map`, testes C layout/FSM ATB, diff check. Há testes locais ignorados por dependerem de fixtures, sem novas falhas.
- Duas builds limpas `QA_AUTODEMO=0`, real-assets, ROM 262144 bytes idêntica, SHA-256 `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d`. Orçamento exploração: 278 tiles BG (12 reservados C), 32.096 B VRAM, 1.152 B/frame estimados DMA, limites atendidos.
- Evidência runtime: frame A `md08-map-c-frame-a.png` SHA `3aa7a1c8ead226bba631ece63f6435ac5f32c96b3d43ea448f9cbe1a79a13a62`; frame B `md08-map-c-frame-b.png` SHA `8f107313c945faad772a684c13bd1b26115f168f9326bd43673290900b0777ba`; amostras a 120 ms diferem em 333 pixels só no fogo C2. RPG_RT clone QA 644×484 SHA `ca5a1a844808990dbfa5acbd014e36eb709d5ff10e5229c73e73dbc700557576`. Prancha de cinco estágios 2000×1670 SHA `554a6d08bd943fe617fbb6684b28fa0c196c85161aead192c0c8bd7398d607ac`, fonte ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.
- Gameplay atual local `sgd-maker-md08-graphics-fix-gameplay.mp4`: 6 s H.264 800×600, 105577 B, SHA `78df6ff9a4ca1056dd492d038d8fafb2df078ec4e33f1fc735aeaba55479812d`, sem faixa de áudio. A captura de áudio não observou saída audible do BlastEm; homologação XGM2 segue pendente e este clipe visual não prova áudio.
- Próximo: conferir `git diff`, revisar e commitar apenas as alterações MD08.01; enviar branch por SSH e confirmar `ls-remote`; atualizar artefatos canônicos Drive na pasta plana; então continuar composição/autotiles/scroll do mesmo Map0002. Não iniciar MD08.02. Não marcar paridade ou PASS geral: sprites/HUD, composição detalhada, autotiles D em cena real, substitutions e scroll ainda precisam de evidência.

## Registro de publicação — animação C do Map0002 (2026-12-21)

- O avanço MD08.01-C está no commit `8974855494c2d81727c4a7b3e7adebd7b44bca59` (`feat(md08): animate RM2K3 map C tiles`). `git ls-remote` confirmou o mesmo SHA em `refs/heads/feat/md08-real-rtp-graphics`.
- O lock `megadrive` permanece adquirido pelo processo desta tarefa, PID `2842142`, sessão `md08-map-c-animation-20261221`; é o holder intencional do `fcntl.flock`, não um bloqueio órfão. Ele será liberado ao fechar a fatia ativa.
- Binário e capturas locais refletem a ROM SHA-256 `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d`. O gameplay publicado nesta rodada tem imagem, mas não faixa de áudio; XGM2 audível continua sem homologação.
- Publicação Drive e readback de checksum/tamanho ainda serão registrados depois da confirmação do conector. A estrutura permanece plana, sem duplicatas.
- Estado: `IN_PROGRESS`; a chama C2 animada está comprovada, mas cobertura integral do mapa, paridade visual com RPG_RT e gates globais de MD08 não estão fechados.
- Readback Drive concluído nos seis IDs atualizados: tamanhos e `sha256Checksum` conferem com ROM, exploração, prancha, build-info, checkpoint e MP4 locais; todos retornam parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`. Ex.: ROM 262144 B/SHA `db902f…3549d`; comparação 482665 B/SHA `554a6d…607ac`; gameplay 105577 B/SHA `78df6f…79812d`.

## Autotile D — padrões especiais corrigidos (2026-12-21)

- Correção de auditoria posterior: D ID 46 deve compor as quatro bordas exteriores (`[12,17,42,47]` no bloco 6×8); 47–48 usam centro e 49 preview. O relato anterior que agrupou 46–48 como centro estava errado. Map0002 atual não usa ID 46; portanto a comparação visual homologada não é evidência desse caso. O teste dedicado cobre a distinção.
- Contrato RM2K/2003 consultado em [Makerpendium AutoTile](https://www.makerpendium.de/wiki/AutoTile) e [tile_rules.h](https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h). Água A1/A2/B ainda cai no caminho estático; não foi corrigida nem homologada nesta fatia.
- Sem build ou captura da ROM após esse patch. Pendências: água/bordas e frames, renderização de variantes especiais, autotiles D em cena real, substituição de tiles e scroll. MD08.01 e MD08 continuam `IN_PROGRESS`.

## Retomada de teste MD08.01-C — 2026-12-21

- O teste novo agora percorre D0–D49 e verifica que os quatro quadrantes permanecem nos 48 subtiles do bloco; as expectativas explícitas continuam distinguindo D46 `[12,17,42,47]`, D47/48 centro e D49 preview. A tentativa de algoritmo geométrico genérico foi descartada porque a hipótese independente divergiu do layout RM2K3 em D16; não era evidência de defeito no conversor.
- `cargo fmt --all -- --check` passou. `cargo test --manifest-path integrations/md-map/Cargo.toml` sob `/tmp` falhou no teste de inspeção por quota `EDQUOT`; repetido com `TMPDIR=/dev/shm`, passou: 11 unitários + 10 integração. `git diff --check` passou. Nenhum build ROM/captura nesta mudança de teste.
- O lock continua no PID 2842142, sessão `md08-map-c-animation-20261221`, com goal ID desta tarefa, branch e worktree corretos. Ele é um `fcntl.flock` exclusivo intencional mantido aberto; não há TTL. O checkpoint revision do metadata está defasado e não libera nem cria o lock. Mantido ativo.
- Estado `IN_PROGRESS`; validação visual de variantes/autotiles e água no mapa homologado continua pendente.

## Inventário LMU read-only de autotiles — 2026-12-21

- `md06_compile` em modo `--require-real-assets` produz `map_autotile_usage`, contagens ordenadas por bloco/padrão obtidas da camada inferior real. Teste focal verifica agregação, ordem determinística e exclusão de tiles estáticos/água.
- Leitura da fixture QA homologada confirmou Map0002 Brian's House 20×15, ChipSet Interior, 266 tiles compilados e 187 células D. Distribuição: bloco 0: `0×24,1×1,2×1,20×11`; bloco 1: `0×39,1×2,2×4,4×1,8×2,16×11,18×1,20×4,24×10,28×17,32×1,34×3,36×5,38×1,40×1,44×1`; bloco 4: `1,17,24,34,36,42` (uma célula cada); bloco 10: `32×14,33×23,35×1,37×1,39×1,41×1`. Água: zero.
- Passaram `cargo fmt --all -- --check` e `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` (10 testes); o compilador real foi executado via `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets`. A ROM/capturas não foram geradas novamente.
- Implicação: há entrada real para 32 combinações bloco/padrão, mas não cobertura visual de todas as 12 folhas e 50 IDs. Variantes ausentes continuam não comprovadas. MD08.01 permanece `IN_PROGRESS`.
- O inventário agora inclui todas as coordenadas por combinação. `tools/md08_autotile_evidence.py` compara cada padrão presente no ChipSet original com os quatro índices que a nametable compilada realmente referencia naquele ponto. Requantização independente na paleta BGR9 da ROM encontrou zero divergências em 8.192 pixels (32×16×16). ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header gerado SHA `d64eeb371adee900bdbedbac068d089f013f35831c549f0314a08d1c12913809`.
- Prancha suplementar `sgd-maker-md08-graphics-fix-autotiles.png`: 1584×1360, 117873 B, SHA-256 `7c48aec852a7a1fb8084e7a452255ce73cd3e23feb43d9f5639d738188db9e33`. É evidência visual dos dados de tile e seus pontos de uso no mapa, não uma captura do VDP/runtime. Falta validar variantes ausentes, água e composição final no BlastEm.
- Publicação Drive confirmada no ID `1Y0PKOPCseo6d2RykcfvKWRGt5Z8tQSqL`, pasta pai `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; readback size `117873` e SHA-256 `7c48aec852a7a1fb8084e7a452255ce73cd3e23feb43d9f5639d738188db9e33` iguais ao local.

## 2026-12-21 — MD08.01-C autotiles D com regra RM2K3 independente

- Lock `megadrive` ativo por esta sessão: PID 2842142 (`session_lock.py hold`), sessão `md08-map-c-animation-20261221`. O processo está em espera intencional mantendo FD 3 aberto no `track-megadrive.flock`; não foi encerrado.
- Alterações ainda pendentes de commit neste checkpoint: `integrations/md-map/src/autotile.rs`, `integrations/md-assets/src/bin/md06_compile.rs` e `experiments/md08-real-rtp-graphics/tools/md08_autotile_evidence.py`. A regra anterior associava regiões erradas a alguns IDs; D16 é um exemplo que agora gera `[24,25,30,31]`. Regra independente: `https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h`, função `detail::ground()`.
- Relatório real `--require-real-assets`: Map0002 Brian's House 20×15, ChipSet 3 Interior, 284 tiles, 32 combinações de autotile D/187 células, 0 água. A prancha lê `quadrants` do JSON emitido pelo compilador, não reinterpreta a tabela Rust. Resultado: 8192/8192 pixels reconstruídos após BGR9. ChipSet SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header SHA-256 `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`.
- Duas builds `make clean assets build`, com `QA_AUTODEMO=0` e `EXTRA_FLAGS=` vazio, deram a mesma ROM 262144 B, SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`. Captura BlastEm 800×600 SHA `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`; prancha 5 estágios + RPG_RT 2000×1670 SHA `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`.
- Gates: fmt, workspace Clippy/test, md-map focal, md-assets compiler e `TMPDIR=/dev/shm make test` passaram. A primeira compilação de teste C sem TMPDIR falhou em quota `/tmp`, rerun em `/dev/shm` passou. RTP/projeto LCF não entraram no Git. Nenhuma alteração fora dos três paths acima e docs; `RPG_RT.edb` permanece não rastreado e não deve ser staged.
- Evidência demonstra correção de mapeamento para as 32 combinações usadas e execução da ROM, não paridade: BlastEm ainda diverge em composição/UI/escala. Água não existe na Map0002 e permanece sem homologação visual; variantes D ausentes, medição física VDP e vídeo atualizado também pendem. MD08.01 segue `IN_PROGRESS`, sem PASS.
- Continuação após a publicação de artefatos: gameplay foi regravado do BlastEm com movimento direcional, mostrando o scroll da cena controlada. H.264 800×600, 10 fps, 6 s, sem áudio, SHA-256 `469c59c73deb78b94806ad6f760b6bcc3d20cd02e1318b908e027459256b3de5`. Foi gravado com `ffmpeg`/x11grab em `/dev/shm` devido à quota de `/tmp`; arquivo canônico `sgd-maker-md08-graphics-fix-gameplay.mp4`.

## PAL.01 — auditoria/baseline de paletas — 2026-12-21

- Branch `feat/md08-real-rtp-graphics`; base funcional do checkpoint `387d4099a906cd830a1e4dbf38bb637fcf9149a2`. Lock `megadrive` foi adquirido nesta sessão (`md08-pal01-20261221`) para a implementação e validação.
- Ferramenta `experiments/md08-real-rtp-graphics/tools/pal01_palette_audit.py`, integrada no alvo `make palette-audit`; reporta proveniência do ChipSet original, paletas e frequências por D/padrão, cores descartadas, erro OKLab apenas como métrica, amplitude de luminância, banco por quadrante e reconstrução dos tiles/atributos da nametable. O relatório foi executado: ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, header SHA `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`, 32 padrões/187 células/47.872 pixels, 748 referências a banco 0, 0 divergências de reconstrução. 512 códigos BGR9→RGB8→BGR9 foram cobertos por teste.
- Descoberta: `md-gfx::compile_palettes` opera por imagem; o consumidor `md06_compile` quantiza o ChipSet inteiro antes de extrair tiles e conserva os 15 BGR9 mais frequentes, com distância euclidiana quadrática sem peso; o `md-map::TilesetInput` oferece banco escalar. O `TileRef` genérico suporta banco por tile 8×8. Ver detalhes e dados D1/D2/D5/D11 em `docs/PAL01_PALETTE_AUDIT.md`.
- Focal passaram: `python3 -m py_compile experiments/md08-real-rtp-graphics/tools/pal01_palette_audit.py`; `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-gfx/Cargo.toml` (6); `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --bin md06_compile` (11). Alvo Make completo, `cargo fmt --all -- --check`, Clippy workspace e `cargo test --workspace` passaram; revisar diff e publicar artefatos, commit/push ainda pendentes.
- Escopo encerrado após homologação PAL.01: não implementar PAL.02 nem efeitos avançados. Próxima alteração proposta é contrato versionado de pedido de paleta por cena/tile 8×8. A trilha maior MD08.01 continua `IN_PROGRESS` e mantém suas pendências de água/paridade.
- Publicação plana Drive concluída: prancha PAL.01 ID `1A37xz6iqjVp9J1rwk9EP9qgeKrnc-eZi` (144.097 B, SHA `07138b33f086100610c8ba49b95bce3f50fb203dbaed3ed4314eb347b022842b`); JSON ID `17NW028fYCUaUDxLM4k0_gOO5QnALznDU` (350.145 B, SHA `46a62f2ec74b6eed5d2e0cd10fb85fa20c9746840f9cfa5e06c6c312c7df22b9`); relatório ID `1ygPvXehhsIdJ3mfBX_Venkx6mTuSuLEL` (6.309 B, SHA `d828d4cb9702faabd79cffe7d2004047d92f232111224c2cad9d81eedc7cc54c`). Os três ficam em `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; readback de metadata confirmou tamanho e checksum. Build-info e checkpoint foram atualizados nos IDs preexistentes, preservando histórico.

## Checkpoint MD08.01 — retomada controlada após PAL.01

- Teste compilador A1/A2/B publicado no commit `ae13e4ec9c67be8ae2919dca5f66e93a3e9a3908` em `feat/md08-real-rtp-graphics`; `git ls-remote` confirmou o mesmo head remoto.
- Branch `feat/md08-real-rtp-graphics`; início desta continuação em `ff5e91de0d388d514e154b7272f138a361cf6d8b`. Lock `megadrive` desta sessão foi adquirido por `md08-map-water-types-20261221` e será liberado ao encerrar o checkpoint.
- Releitura da especificação de continuidade: escopo exclusivo do Map Engine; não mexer em movimento, Event VM, batalha, animações de personagem ou GUI. As duas imagens anexas foram tratadas como referência visual. O trabalho de produção continua em Map0002 `Brian's House` (20×15), sem criar ou modificar mapa grande/canônico.
- O alvo `make assets` com `--require-real-assets`, fixture QA e RTP instalados recompilou a entrada real: Map ID 2, 284 tiles, 11 tiles lógicos de layer superior prioritários (44 quadrantes BG_A 8×8), 680 quadrantes superiores transparentes e 0 células de água. Budget reportado: 17.280 B VRAM map-only, 14.188 B dados do mapa na ROM, 556 B RAM (300 colisão + 256 estado), faixa de scroll estimada 256 B; ajuste de cenário anterior reporta 32.096 B VRAM e 1.152 B/frame de DMA estimados. ROM presente permaneceu SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089` (262.144 B); prancha atual SHA `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`; referência RPG_RT SHA `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`.
- O compilador de água já tinha cobertura A1/A2/B de regiões e quadrantes, mas o teste de integração de frames verificava apenas o tipo A1. Expandido o caso unitário de 1×1 (apenas em memória, não é mapa da fixture) para compilar A1, A2 e B, validar três frames VDP distintos e conferir o frame inicial nas quatro células BG_B. Isso melhora cobertura sem alterar dados/fixtures de projeto ou código runtime.
- `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou: 11 unitários e 10 integração. `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`, `TMPDIR=/dev/shm cargo test --workspace` e `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics test` passaram (1 teste QA local ignorado no workspace). O alvo `LD_LIBRARY_PATH=/home/joaofagner/.local/lib TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics assets` passou e confirmou Map0002.
- A ROM e as imagens não foram reconstruídas nesta microalteração, pois mudou somente um teste Rust de compilador; os hashes lidos acima permanecem os artefatos atuais de código/runtime. O teste unitário sintético não serve como evidência visual de água em RPG_RT/BlastEm. A Map0002 não possui água, logo a homologação temporal visual de A1/A2/B permanece pendente. A diferença visual já registrada entre RPG_RT e BlastEm também permanece; não alegar paridade. MD08.01 continua `IN_PROGRESS`.

## Checkpoint MD08.01 — prioridade por quadrante

- Implementação/relatório commit `bd85948bfd3aa0dbd39eec5c0a2d82ca1470ae9c` publicado e confirmado no head da branch.
- Compilador estrito da fixture real segue selecionando Map0002 `Brian's House` 20×15 / ChipSet Interior. Relatório agora distingue 11 tiles RM2K3 16×16 de alta prioridade (`map_upper_priority_tiles`) e 44 células VDP 8×8 com o bit high priority (`map_upper_priority_quadrants`). As 680 células superiores transparentes são quadrantes de 8×8.
- Teste sintético confirma os quatro quadrantes de BG_A recebem prioridade para um tile superior de alta prioridade; ponte sem prioridade segue em prioridade baixa. O runtime não mudou. Assets compilados reexecutados em `--require-real-assets`; 0 células de água no mapa.
- ROM segue hash anterior `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`; não foi reconstruída. Não há captura nova. Limites de composição visual, água em cena e paridade continuam abertos.
- Relatório atualizado de orçamento publicado na pasta canônica Drive: `sgd-maker-md08-graphics-fix-budget-report.json`, ID `176_Qt1lm-DdhkkEbp5Dm4VXAs_kp9SjH`, 22.456 B, SHA-256 `3b6078916c954b841efee408089d456f30b401fbddeabf297767dbb3c703ec04`; metadata readback confirmou pai, tamanho e hash.
# Checkpoint — 2026-12-21 — MD08.01 camada superior

- Branch `feat/md08-real-rtp-graphics`, baseline MD07 `b604809`; alteração focada em `md06_compile`.
- O relatório AOT agora relaciona os 130 tiles superiores não vazios de Map0002 às suas coordenadas/IDs fonte e quatro células VDP compiladas. Resultado real: 11 tiles prioritários → 44 quadrantes prioritários; 680 quadrantes transparentes; zero água.
- Teste focal de mapeamento passou. `make assets` real passou com `--require-real-assets`, fixture `SGD Maker QA Fixture` e RTP instalado. JSON: 121440 bytes, SHA-256 `61ff21faf2fbb19fda14ec64030c9e0f0b23ff37432b96129b7ac38c31fa1ad2`.
- ROM/runtime/capturas não foram reconstruídos neste incremento. A rastreabilidade AOT não homologa visualmente a oclusão; comparação de paridade e água permanecem pendentes. Estado MD08.01: `IN_PROGRESS`.
- Pendentes desta sessão: executar gates completos, atualizar artefatos nos IDs canônicos Drive, commit/push e liberar lock exclusivo.

## Checkpoint — 2026-12-21 — evidência comparativa MD08.01

- Corrigido `tools/md08_map_evidence_board.py`: default de BlastEm agora aponta para o arquivo existente `md08-map-blastem-new.png`; dimensões dos dois runtimes são lidas dos arquivos.
- Prancha regenerada e inspecionada: 2000×1670, 919378 bytes, SHA-256 `1f3dc21f4e5649b17af27716586afed0920e390ad5fb994b089a0748913b1c64`; fonte ChipSet SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. RPG_RT 960×672/SHA `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`; BlastEm 800×600/SHA `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`. ROM SHA permanece `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`.
- A prancha só atualiza proveniência/rotulagem e não prova paridade de tiles, prioridades, transparência ou water. MD08.01 continua `IN_PROGRESS`.
## PAL.01 — remapeamento de rampas por luminância — 2026-12-21

- Anexo de quantização analisado sobre Map0002 Brian's House, 20×15. A seleção gulosa global foi revertida por regredir D1; somente o remapeamento mudou para `d² RGB BGR9 + 2×d² luminância`.
- `make -C experiments/md08-real-rtp-graphics palette-audit` com QA Fixture/RTP reais passou: 32 padrões, 47.872 pixels e zero divergências de reconstrução. D1 mantém 3/3 e D5 8/9; perda média de contraste adjacente D2 27,8%→10,4%; tons efetivos D11 4→5; perda média de contraste D11 −35,2%→−4,7%.
- ChipSet fonte SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header atual SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`; JSON SHA `94cd78368cb3329c8e379a416dc77121cf1e823f5edd6441c993b6fc9808aadb`; prancha SHA `24fb926458cae0cbcf856191bb117cf97bf350af1faed40aabee7d6a5e339707`.
- Árvores, porta e HUD seguem problemas de composição/seleção que não foram atribuídos à quantização. A paleta continua global por ChipSet. PAL.02 segue pendente; MD08.01 continua `IN_PROGRESS`, sem alegação de paridade.
- Não foi criada ROM nem captura BlastEm nesta microalteração: o artefato de auditoria prova a quantização e a reconstrução dos índices, não os pixels exibidos pelo runtime. A homologação visual do remapeamento ainda precisa de ROM nova e cena equivalente.
- Atualização Drive in-place concluída e lida de volta na pasta plana `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`: checkpoint ID `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff` (updated and verified in place), build-info ID `18m8FJOYMBXGEj_jv9kmjTqKO_h-evz6k` (59.079 B, SHA `ac74e66ff6f570b8c52fae48a5782a1df1c20d711591ec0bd5c973089ef9845a`), relatório PAL.01 ID `1ygPvXehhsIdJ3mfBX_Venkx6mTuSuLEL` (7.597 B, SHA `1b0016a47080297213e8acb38831d37631098d2f31fee8aab0aa98feb21da1e7`), prancha ID `1A37xz6iqjVp9J1rwk9EP9qgeKrnc-eZi` (143.196 B, SHA `24fb926458cae0cbcf856191bb117cf97bf350af1faed40aabee7d6a5e339707`) e JSON ID `17NW028fYCUaUDxLM4k0_gOO5QnALznDU` (349.820 B, SHA `94cd78368cb3329c8e379a416dc77121cf1e823f5edd6441c993b6fc9808aadb`). O update do roadmap no ID `1vceJG6GqnqVuL1pw3SF-SEGFjZk1_zJm` foi negado por `403 appNotAuthorizedToFile`; o remoto ficou intacto e a versão local está atualizada.
- Gates finais passaram: `cargo fmt --all -- --check`, `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml --lib` (15), `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings` e `TMPDIR=/dev/shm cargo test --workspace` (1 ignorado por fixture QA local). `py_compile` + `make palette-audit` com assets reais passaram. JSON e prancha atuais também foram copiados para os artefatos locais da raiz; nenhum asset/RTP foi versionado.
- Commit de código e evidência `b7fb16e9f0913a96d8fb3f7b5d3b96b782cf77e1` foi enviado via SSH; `git ls-remote` confirmou `refs/heads/feat/md08-real-rtp-graphics` no mesmo SHA. O push HTTPS inicial falhou por falta de prompt de credencial; SSH já configurado concluiu o envio.

## Retomada MD08.01 — água em mapa existente — 2026-12-21

Map0003 `World Map` da fixture QA foi selecionado para cobrir água que não ocorre na Map0002 homologada. Continua pequeno (20×15); nenhum mapa ou LCF foi modificado. O compilador real detectou 175 células animadas e orçou 13.792 B VRAM total, 10.700 B ROM, 556 B RAM e 256 B de DMA estimado por scroll.

A ROM experimental Map0003 foi construída duas vezes com `QA_AUTODEMO=0`; SHA-256 `40ab0732ae618e3e785c23e4c80e0b4a2941162ca2dd1731c7b565d18f50b052`. BlastEm exibiu três estados visuais distintos da água em capturas 640×480; prancha local `sgd-maker-md08-map3-water-cycle.png`, SHA-256 `1da346e852ff560df72fa15663f20420fcc86e1ba225bd57fc968d105a072d61`.

RPG_RT TestPlay não criou uma janela no Xvfb desta execução. Comparação equivalente da água permanece pendente; não há PASS de MD08.01. O cabeçalho de assets foi regenerado para o mapa padrão Map0002 ao final. Próximo passo: abrir TestPlay pelo runner/display QA conhecido, percorrer a saída Map0002→Map0003 já existente e comparar o mesmo ponto sem editar o projeto.

Publicação plana no Drive `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`: prancha `sgd-maker-md08-map3-water-cycle.png`, ID `1c-gZCXoL-l2dhzFXn6-6XBtaBd9aI-cF`, 58.966 B, SHA-256 `1da346e852ff560df72fa15663f20420fcc86e1ba225bd57fc968d105a072d61`. Checkpoint existente ID `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff` e build-info ID `18m8FJOYMBXGEj_jv9kmjTqKO_h-evz6k` foram atualizados in-place; metadados Drive confirmaram os tamanhos novos e SHA-256 antes desta última referência.

## Correção do orçamento de água — 2026-12-21

A revisão do relatório anterior encontrou a omissão da tabela C `Md03WaterAnimCell` e das reescritas de quatro palavras por célula animada. O orçamento agora separa `water_animation_rom_bytes` (28 B/célula) e `water_animation_tilemap_bytes_per_update` (8 B/célula). Map0003 QA (`World Map`, 20×15): 175 células, 4.900 B de tabela ROM, 1.400 B de tilemap por troca de frame, 13.792 B VRAM, 15.600 B payload ROM, 556 B RAM e 256 B na estimativa de faixa de scroll. A troca ocorre a cada seis frames no runtime. Esses bytes de tilemap não são rotulados como DMA.

Recompilação estrita da Map0002: 282 tiles únicos, 17.216 B VRAM map-only, 14.152 B payload ROM, 28 B para o stub de tabela sem água. Os números anteriores de 284/17.280/14.188 foram substituídos pelo relatório gerado no HEAD atual. Testes focados (11 + 10), formato, Clippy e `cargo test --workspace` passaram; 1 teste workspace foi ignorado por depender de fixture local. A alteração é só diagnóstico/teste e não muda a ROM. A comparação equivalente RPG_RT/BlastEm permanece pendente.

O relatório de orçamento corrigido foi publicado em-place no Drive mantendo o ID `176_Qt1lm-DdhkkEbp5Dm4VXAs_kp9SjH`; tamanho no readback: 121.528 B. O build-info existente ID `18m8FJOYMBXGEj_jv9kmjTqKO_h-evz6k` também foi atualizado. Ambos estão sob o pai plano canônico `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; o roadmap canônico segue bloqueado pelo 403 de autorização já registrado.

Revisão desta fatia: `813cefa` (`fix(md-map): account for animated water map data`), branch `feat/md08-real-rtp-graphics`. Implementação e teste de orçamento estão no commit; fonte/runtime C permanece igual. O commit foi enviado ao remoto por SSH.

## Comparação Map0002 em RPG_RT — 2026-12-21

A causa da janela anterior ausente foi a falta de RTP no prefixo Wine isolado. O prefixo exclusivo desta cópia QA agora tem `HKCU\\Software\\KADOKAWA\\RPG2003\\RuntimePackagePath` apontando para o RTP Steam instalado; Test Play abriu com o CWD da fixture. A configuração não toca no prefixo principal, editor ou fixture-base.

Capturei o Map0002 de início LMT (10,6) no RPG_RT (644×484, SHA `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`) e comparei com BlastEm (ROM SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`; captura SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`). Prancha `sgd-maker-md08-map-engine-comparison.png` (1680×820) SHA `3589293bc9c82d78133e7022474cb583b9df480d983f6f5c213149ab0859d8ba`. Mesmo LMT/LDB/Map0002: os hashes da cópia pós-TestPlay conferem com a fixture-base. Composição e escala divergem; não declarar paridade. Navegação até a água em Map0003 não foi concluída, então a prova equivalente de animação de água continua aberta.

Publicação da comparação Map0002 na pasta plana: captura RPG_RT ID `1aLvq_ldtcTDiZOZFJM_wjJTqZZEyoZMK`; prancha equivalente ID `1yr8bP9BswONbfaZCwNcRK9gQGosJ_1VI`. Ambos foram enviados ao pai canônico `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`; readback confirmou a captura com 53.570 B e SHA `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`, e a prancha com 213.787 B e SHA `3589293bc9c82d78133e7022474cb583b9df480d983f6f5c213149ab0859d8ba`.
# Checkpoint PAL.01 — rampa lilás e análise do anexo — 2026-12-21

## MD08.01 — builds limpas reproduzíveis — 2026-12-21

- Em cópia limpa de arquivos rastreados do commit `48ffd40`, duas execuções `make clean all QA_AUTODEMO=0` com `--require-real-assets` (fixture QA + RTP) produziram ROM de 262.144 B, ambas SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`; `EXTRA_FLAGS` ficou vazio e não houve `-DQA_AUTODEMO`. Candidata persistente local: `experiments/md08-real-rtp-graphics/out/rom-md08-map2-repro-48ffd40.bin`. Não substituí o demo publicado porque a candidata ainda não foi capturada em runtime.
- Relatório compilado: Map0002 Brian's House, 20×15, origem LMT (10,6), 282 tiles, 11 tiles upper prioritários (44 quadrantes), 680 quadrantes transparentes e zero água. Header SHA-256 `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a2f31fad32`. Estimativas VDP: exploração 32.608 B VRAM/1.152 B DMA; batalha 54.720 B VRAM/7.040 B DMA. São estimativas estáticas.
- Passaram formato Rust, Clippy workspace, `cargo test --workspace`, `make test` (battle layout/FSM) e `md-map` (13 unitários + 10 integração). Workspace teve testes ignorados por dependência de fixture QA local, sem falhas.
- `make clean` na worktree foi interrompido numa pasta root-owned de capturas; todos os 23 arquivos removidos parcialmente foram restaurados do snapshot e `diff -qr` confirmou igualdade integral de `out` ao snapshot. Sem chmod ou remoção de captura/processo alheio.
- Visual ainda pendente. O desktop CUA retorna `apps=[]`; para avançar, RPG_RT foi aberto por Wine em Xvfb `:130` usando a cópia QA descartável marcada `md08-map3-rpg-rt-testplay-20261221-162048-3155822` e o prefixo RTP isolado `/tmp/md08-wineprefix`. A tela inicial de Map0002 apareceu (644×484); `xdotool` não moveu o personagem apesar de foco e teclas enviados. Não houve captura de Map0003. Os hashes de LMT/LDB/Map0001/2/3 da cópia continuam iguais ao marcador. A rota existente é Map0002 EV0002 (10,11) → Map0003 (9,6). Manter `IN_PROGRESS` até obter essa cena equivalente e vinculá-la ao SHA da ROM.

## MD08.01 — rota existente até a água (2026-12-21)

- Confirmado por leitura LCF read-only: Map0002 EV0002 em (10,11) transfere para Map0003 em (9,6); Map0001 EV0004 retorna a Map0002 (12,5). A água já é alcançável sem alterar dados ou criar mapas.
- Fontes da fixture-base não mudaram: LMT SHA `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`; Map0001 `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`; Map0002 `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`; Map0003 `70de19e40f49c04ee6be85b44aba83bbdcc2d95f8077bc4a518b0e432948ddc2`. A cópia QA descartável foi criada sob `qa-fixtures/experiments`, com marcador/manifesto validados; não houve edição LCF.
- Revalidados os mapas no HEAD `90ebdbd`: `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` (13 unitários + 10 integração) e compilação estrita `make assets` passaram. Map0002 20×15, header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`.
- Pendente: navegar pelo evento existente e capturar a mesma água no RPG_RT. O desktop CUA não apresentou janela nativa de Editor/Test Play; capturas BlastEm anteriores não provam paridade temporal. MD08.01 segue `IN_PROGRESS`.

## Complemento de quantização — teste de contraste cromático (2026-12-21)

- A proposta de preservar contrastes cromáticos locais foi testada na Map0002 homologada. Ao contar bordas com distância BGR9 ponderada ≥ 8, além das bordas de luminância, D1/D2/D5 permaneceram iguais, mas D11 caiu de 30 para 24 cores efetivas; erro OKLab médio 0,067→0,072; perda média de contraste −4,71%→−2,05%. O código experimental foi revertido.

## MD08.01 — diagnóstico de input RPG_RT no Xvfb (2026-12-21)

- A tentativa anterior do Xvfb falhava ao gravar `/tmp/server-131.xkm` (`Cannot close ... not enough space?`); o DEVLOG já registra `EDQUOT` em `/tmp`. Removi somente dumps XWD/PNG temporários criados por mim. Com quota liberada, Xvfb inicializou a keymap e `xev` confirmou KeyPress/KeyRelease; Wine Notepad também recebeu texto sintético.
- Repeti RPG_RT na cópia QA marcada em Xvfb com Openbox, primeiro normal e depois `RPG_RT.exe -test`. Setas, KP_Down, Z e Escape não alteraram a cena nem abriram diálogo/menu. O Test Play continua em Map0002; a transferência de EV0002 para Map0003 não foi acionada.
- `lcf2xml --encoding 1252 --2k3` em cópia sob `/dev/shm` confirmou EV0002 em (10,11), trigger 0, diálogo da foto e transferência para Map0003 (9,6). Hashes dos LCFs da cópia QA conferem com o marcador. Sem alterações de projeto.
- Evidência distingue duas camadas: Xvfb e Wine recebem input sintético em apps de controle, mas RPG_RT ainda não reage. Próxima investigação deve verificar ativação/capture DirectInput da janela Win32 ou iniciar pelo RPG Maker Editor; não afirmar que a keymap do Xvfb seja a causa única. MD08.01 permanece `IN_PROGRESS`.
- Decisão: não incorporar esta regra global ao quantizador de produção. O peso por borda cromática não é suficiente para evitar regressão de um material ao tentar preservar outro. O piso segue sem regressão nesta hipótese; ainda não foi demonstrado ganho nas paredes.
- Estado final continua sendo o baseline anterior: quantizador determinístico com transparência, suporte por tile-fonte, exposição a contraste local e desempate de rampas; paleta global ChipSet; 32 padrões e reconstrução exata das referências compiladas. Não confundir reconstrução exata com fidelidade cromática à origem.
- Próxima mudança mínima em PAL.02: comparar paletas candidatas por tile 8×8 usando erro cromático e retenção de contraste por grupo, com critérios Pareto que rejeitem regressão no piso. Só ativar a saída se houver melhoria na parede e não regressão dos tiles de referência positiva. Não classificar materiais por nomes ou coordenadas de Brian's House.

- O anexo identifica perda de rampa/contraste na seleção de paleta, mas também mistura sintomas que podem vir de composição, seleção de tiles, eventos e GUI. A evidência real já disponível localiza a perda antes da reconstrução: BGR9 é a quantização da origem; seleção/remapeamento para a paleta efetiva perde tons; tiles/índices reconstruídos tiveram 0 divergências.
- Adicionado teste sintético genérico para preservar um par lilás de baixo contraste sob suporte primário equivalente. Comando focado passou: 5/5 testes `local_contrast_quantizer`. Formatação Rust e `git diff --check` passaram.
- Duas variações experimentais (desempate de rampa antes da frequência; bônus limitado a 24 pontos) não mudaram a saída real e foram descartadas. `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics palette-audit` passou: header `0e80af45…fad32`, JSON `db52077d…01fa4c`, prancha `24fb9264…39707`, 32 padrões, 47.872 pixels e 0 divergências.
- Não há melhoria visual real alegada nesta revisão. A paleta segue global para o ChipSet, com banco 0 nos quatro quadrantes auditados. A próxima mudança mínima segue PAL.02: contrato versionado por cena/tile 8×8, com transparência, prioridade, banco e diagnóstico; sem associação permanente entre PAL0–PAL3 e categorias.
- Pendentes: confirmar paleta por tile/cena em PAL.02+, comparar parede e piso por agrupamento real e medir resultado em assets homologados antes de declarar ganho. Nenhum mapa ou LCF foi editado.


## MD08.01 — retomada de captura nativa (2026-12-21)

- O escopo segue exclusivamente no Map Engine: Map0002 `Brian's House` (20×15) é o contexto controlado e Map0003 existente é usado para validação visual da água. Não criar mapas grandes nem avançar para batalha, Event VM, animações de personagens ou GUI.
- CUA observou `apps=[]`; `computer.launch_app` não está exposto e não havia Xvfb `:136`, Editor ou RPG_RT ativo. Nenhuma captura nova foi produzida, e não foi possível confirmar navegação pelo EV0002 ou água em Map0003.
- Os cinco hashes LCF da fixture QA descartável conferem com o manifesto: LMT `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`, LDB `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, Map0001 `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`, Map0002 `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`, Map0003 `70de19e40f49c04ee6be85b44aba83bbdcc2d95f8077bc4a518b0e432948ddc2`. Nenhum arquivo LCF foi escrito.
- Estado `IN_PROGRESS`; água temporal e paridade visual continuam sem comprovação. Lock exclusivo `megadrive` adquirido para esta atualização documental; liberar após commit/push.

## MD08.01 — build reproduzível da revisão 28871fa (2026-12-21)

- Duas extrações limpas do HEAD `28871fa6dd05df0ea08dd003c5785cbbb36ba2c9` e builds `make all QA_AUTODEMO=0`, `--require-real-assets`, fixture QA marcada e RTP instalado: ROM de 262.144 B idêntica nos dois casos, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`. `EXTRA_FLAGS` vazio.
- Map0002 `Brian's House` 20×15, start (10,6): 282 tiles, 11 superiores prioritários/44 quadrantes BG_A, 680 quadrantes transparentes, 0 água. AOT report idêntico, SHA-256 `b06a107187f46e415f6dd75b85d9c9d6edd38d1917b522e8719c46da1f0ca8aa`.
- Compilação estrita separada de Map0003 `World Map` (20×15, start 9,6) na mesma revisão confirma 175 células de água animada; relatório SHA-256 `9b0c2ca08e60bfb2420e787f3482783d6a9586709b270e9e7244c39e7dd18276`.
- Gates passaram: fmt; Clippy `-D warnings`; workspace 365 passed/0 failed/7 ignored; md-map 13 unit + 10 integration; C layout/FSM. Manifesto e candidata estão em `/home/joaofagner/.cache/sgd-maker/md08-repro-28871fa-20261221/`.
- Esta candidata ainda não foi executada no BlastEm nem comparada visualmente com RPG_RT. Nenhum demo canônico ou captura foi substituído. Estado `IN_PROGRESS`; falta disponibilizar Test Play/desktop nativo e fechar comparação visual equivalente.

## Publicação do build-info MD08.01 (2026-12-21)

- O arquivo canônico `sgd-maker-md08-graphics-fix-build-info.md` foi atualizado in-place na pasta plana do Drive (ID `18m8FJOYMBXGEj_jv9kmjTqKO_h-evz6k`, pai `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`). Readback confirmou 64.463 bytes. O conteúdo mantém a evidência histórica e acrescenta builds reproduzíveis da revisão `28871fa` e pendência de validação visual.
- SHA-256 local do markdown publicado: `f2c4f53ac56024011d359321ffa8102cc891046eba5d86b4e9efb86fe8babd39`. O candidato ROM continua local e não substituiu o demo canônico.
## 2026-12-21 — PAL.02 coleta real da cena QA — IN_PROGRESS

- O coletor `md-assets` percorre os tiles realmente referenciados em Map0002 e preserva `PaletteTileSource` para static, autotile, água 3 frames e C-animation; tile superior vazio 10000 é ignorado. `md06_compile` registra request/plan no relatório, mas ainda compila a paleta global e passa `palette_ids_by_tile: None`.
- Build QA/RTP estrito: 334 requests; máscara permitida PAL0/PAL1 (PAL2 ator, PAL3 System/HUD no runtime atual); atribuições exatas 129 (88/41), 202 conflitos e 3 tiles com 16–18 cores. Header manteve SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`; relatório SHA `33ed037437999f3abc06b532b0a7d03c849196cb919139092243db266dd74a48`.
- Formato, Clippy workspace e testes workspace passaram (366 aprovados, 7 ignorados); testes focados de coleção/coordenadas passaram. Próximo gate: histogramas por tile, quantização/remapeamento e alocação das duas paletas com regressões por material; não ativar plano parcial. Sem alteração de ROM, runtime, LCF ou assets originais. PAL.02 permanece `IN_PROGRESS`.

## Atualização PAL.02 — 2026-12-21

- Build limpa repetida em checkout isolado com V2 opt-in (`QA_AUTODEMO=0`): ROM 262144 bytes, SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; header `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório `e44b3ef0b4e8f0d4def5291c1351fb3559ab0ca1b4f7fd06f28c31b703541bea`.
- Planejador V2: 334 requests/assignments, 241 tiles PAL0, 93 PAL1, PAL2/3 zero, 282 padrões únicos. Mantém PAL.01 baseline protegida e opt-in; há conflitos e perda quantizada remanescente.
- Tentativa BlastEm via Xvfb abriu diálogo de backend (`Failed to set vsync to off: That operation is not supported`); após dismiss, captura preta. Sem prova de execução gráfica. Gate BlastEm visual e comparação RPG_RT equivalentes permanecem BLOCKED. Capturas de erro estão em `out/captures/` do worktree candidato.
- Próximo gate: resolver backend isolado e obter frames visíveis correspondentes ao SHA candidato; então comparar visualmente e rodar regressões cromáticas. V2 não é PASS de homologação e não está ativado por padrão.

## Addendum PAL.02 — BlastEm visual recuperado

O backend não está mais bloqueando a visualização: BlastEm foi iniciado com renderer SDL2 (`video.gl off`, `video.vsync off`) em HOME descartável e `SDL_AUDIODRIVER=dummy` no container sem dispositivo de som. A ROM PAL.02 SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5` exibiu exploração; a baseline PAL.01 SHA `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455` foi capturada com o mesmo caminho/configuração. Evidências: `out/captures/pal02-blastem-sdl-fallback-dummy-audio.png`, `pal01-baseline-blastem-exploration.png`, `pal01-pal02-side-by-side.png` no worktree candidato. A comparação mostra alteração de paleta na cena, mas não é RPG_RT vs Mega Drive; não valida áudio/XGM2, batalha, regressões cromáticas ou a experiência em todas as cenas. Gate BlastEm visual resolvido; paridade RPG_RT e homologação completa permanecem pendentes.

RPG_RT QA fixture reference was captured under Wine with the RTP path in a disposable Wine prefix: `out/captures/rpg-rt-pal02-fixture-kadokawa-138.png` (SHA `73d846166ec8f84edb796a8af1ed4c1055068a815a06815b3380944a946098c4`). Montage with BlastEm PAL.02: `out/captures/rpg-rt-vs-blastem-pal02-tiles.png` (SHA `2f2b38c29fc519c3f02ef67b98d378db5edadc521fa0abd46a157d6b9b430904`). It shows the matching interior/vegetation asset scene, but full frames are not equivalent: party/HUD and viewport differ. Capture gate is available; strict visual parity remains open.
## MD08.01 / PAL.02 — atualização de reconciliação (2026-12-21)

- Reutilizado o helper QA existente (`QaDisplaySession`) com BlastEm e Xvfb isolado; limite de quota em `/tmp` exigiu o Xvfb do container com tmpfs, sem introduzir automação nova.
- Confirmado: `git diff --stat 28871fa..954aaed` = 4 arquivos de documentação / 41 inserções; a implementação posterior ao `954aaed` altera Rust e a rota de build opcional, então a ROM candidata foi reconstruída duas vezes a partir do código `3f8edc5`. SHA da ROM repetido: `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`.
- Frames estáveis PAL.01/PAL.02 em BlastEm apresentam a mesma exploração e geometria com mudança visível de paleta. A captura RPG_RT gerenciada está no fade-in; a comparação equivalente permanece pendente. Áudio dummy não homologa XGM2.
- Preservar status `IN_PROGRESS`: PAL.02 segue opt-in, usa métrica ponderada RGB3/luminância (não OKLab), 212 tiles são lossy e mapa usa PAL0/PAL1 devido à posse atual das outras paletas pelo runtime. Manifesto de correspondência: [`docs/MD08_PAL02_CANDIDATE_MANIFEST.json`](docs/MD08_PAL02_CANDIDATE_MANIFEST.json).
- HEAD local `60a39ba70757eb083ddf523c775a83f866937d83`; remoto observado `ec9f3746e8ff393a9b64bab0891f7003af01876d`. Push continua sem confirmação por indisponibilidade de credenciais HTTPS.
## PAL.02 — hardening do contrato request/plan (2026-12-21)

- Mudança em `integrations/md-assets/src/scene_palette.rs`: o consumidor do plano verifica schema e cena, formato de quatro bancos, permissão do banco por tile, transparência, mapeamento fonte exato e intervalo de índices. Planos incompatíveis agora falham antes de remapear pixels.
- Novo teste negativo cobre cena incorreta, banco não permitido, transparência divergente e cor-fonte extra. Focais scene_palette 6 passaram; fmt, Clippy workspace e testes workspace passaram (365 aprovados, 7 ignorados). Builds `make assets` estritas com assets reais passaram com PAL.01 e PAL.02 opt-in.
- PAL.02 ainda atribui os 334 pedidos do Map0002 a PAL0/PAL1 (241/93); 212 tiles têm perda e o objetivo continua sendo proxy ponderada, não OKLab. Proveniência rica, cena completa (mapa+atores+HUD+fontes+animações) e paridade RPG_RT seguem pendentes.
- Não declarar PASS global. Registrar esta alteração no commit, reconstruir ROM da revisão final e manter o checkpoint/manifesto alinhados ao SHA resultante.
- Build da revisão `9c9ac6d2a645547cd596e54db1be963f3331ccb2` repetida duas vezes após `make clean` em worktree isolada: ROM SHA igual nas duas execuções, `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`. O valor é idêntico ao binário das capturas BlastEm PAL.02 existentes; manifesto atualizado com code revision, nomes e hashes dos frames. A captura RPG_RT fade-in continua inadequada para paridade.
- Checkpoint canônico atualizado no mesmo ID do Drive `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff`; manifesto da ROM publicado na pasta plana, ID `1OasnfkTWIRnmD6MwzmbBeSOwMqNqzkf2`. Readback bruto do manifesto confere SHA-256 local `9d47d4ea218b0552db67895c9057c8260674714aef38060d395de1f377f9f154`.
- PAL.02 v3 agora é usado no coletor/planejador: contrato versionado sem path local, com asset category/name/SHA/origin, identidade do tile, máscara de bancos, transparência explícita e prioridade; plano mantém identidades e diagnósticos tipados. Real report de Map0002 registra 334 identidades, ChipSet `Interior`, origem projeto e SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`, zero diagnósticos. Header SHA `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; report SHA `660d68e32bc723b14f19bfef58a9695881760a7e0a6e3bea3fff81b22c0e1443`. Métricas permanecem PAL0/PAL1 241/93, 212 tiles lossy, distância 65127. `md-gfx` 14/14, `md-assets` 42/42, ambos Clippy all-targets, workspace fmt/Clippy/test aprovados (365/7 ignorados). Planejamento simultâneo de atores/UI/fontes e paridade RPG_RT seguem pendentes.
- Revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3`: duas builds limpas repetidas, ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5` em ambas. Captura PAL.02 existente usa o mesmo hash. Manifesto agora declara request v3 e source revision correta. Não usar o frame RPG_RT em fade-in como paridade.

### Captura BlastEm atual da candidata v3 — 2026-12-21

- Confirmei antes da execução que `experiments/md08-real-rtp-graphics/out/rom.bin` na worktree isolada tem 262144 bytes e SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`, igual às duas builds limpas da revisão de código `50f9611edeb377394edebed32b9e6c1a7510cbd3`.
- Executei esse binário com o container QA já existente `md08-blastem-xdo:local`, em Xvfb isolado `:170`; a captura foi feita por FFmpeg do host a 800×600. PNG `experiments/md08-real-rtp-graphics/out/captures/pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. A inspeção visual mostra o interior, personagens e HUD renderizados.
- Um frame diagnóstico separado, SHA-256 `8e86e4c1669fe97e48aa0cf4a8223f7f490be32c7f6d7340ec1cd7a07c6404c4`, registra o primeiro erro do runner: HOME temporário parcial impediu criar os diretórios de cache/save. A nova execução montou o HOME temporário completo e abriu a cena. Os dois containers/Xvfb da tarefa foram encerrados; processos preexistentes ficaram intactos.
- A ROM avulsa já presente na raiz da worktree tem SHA `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331` e é de outra candidata; não foi usada como evidência. Os caminhos antigos de captura PAL.01/PAL.02 citados em registros anteriores não foram encontrados neste checkout e não foram reutilizados.
- O resultado comprova renderização da candidata em BlastEm, não paridade equivalente com RPG_RT, áudio XGM2, batalha, SRAM, cobertura de todos os assets nem a prancha obrigatória de cinco estágios. PAL.02 e MD08 continuam `IN_PROGRESS`.

### Prancha PAL.02 de cinco estágios — 2026-12-21

O script existente `experiments/md08-real-rtp-graphics/tools/md08_map_evidence_board.py` foi reutilizado com `--scene-preview` e `--autotile-block 10` (D11, usado em seis padrões do Map0002). A prancha `experiments/md08-real-rtp-graphics/out/captures/md08-map-five-stage-pal02-v3.png` (2000×1670) tem SHA-256 `0324b401ad2d8e24797ec0feb1627dca84b07f2bd9e19aac1860029270e297ca`. Ela compara a mesma região D11 nas etapas original, baseline BGR9 e preview dos tiles 8×8 remapeados pela cena PAL.02, e termina na captura BlastEm. O estágio 4 usa `chipset_4_tiles_scene_palette_v2.png` recortado pelas coordenadas RM2K3 originais, não o preview PAL.01. O cabeçalho associa a fonte `Interior` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` à ROM SHA `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`.

O painel inferior inclui o RPG_RT estável existente da mesma fixture/Map0002 (PNG SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`) e a captura PAL.02 recém-gerada. A composição não é temporalmente equivalente: posição/quantidade de personagens, HUD e escala diferem. A prancha é rastreio do asset e diagnóstico visual; não comprova paridade estrita. O screenshot BlastEm atual é evidência visual válida da ROM identificada, mas não valida áudio XGM2 nem batalha/SRAM.

## Reconciliação da auditoria e próxima fatia PAL.02 — 2026-12-21

O diagnóstico anexado é válido para a PAL.01 histórica. No checkout atual, md-assets::collect_scene_palette_request percorre as camadas reais e pede somente tiles-fonte 8×8 referenciados; não quantiza o ChipSet inteiro. Map0002 gera 334 identidades do ChipSet Interior. O planner V3 usa histogramas e proveniência, mas ainda delega ao objetivo ponderado RGB3/luminância BGR9; OKLab continua somente métrica de auditoria. A chamada de Map0002 permite PAL0/PAL1 pela composição atual do runtime, não por mapeamento permanente de categoria. Personagens, HUD/fontes e recursos simultâneos ainda não fazem parte do request.

A baseline PAL.01 continua preservada: 32 padrões, 187 células, 748 quadrantes, 47.872 pixels opacos, zero divergências, 100% PAL0 no resultado original e 17.767 pixels com cores BGR9 descartadas. Métricas por padrão continuam no relatório dedicado.

Foi adicionada cor sintética fora das regiões utilizadas no teste scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity; o teste passou e confirma que essa cor não entra em nenhum histograma. A mudança é somente cfg(test), sem impacto na build ROM. A candidata PAL.02 continua ligada à ROM SHA-256 666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5, construída duas vezes e usada na captura BlastEm; o frame RPG_RT disponível não é estado equivalente. Sem PASS de paridade.

Próximo passo mínimo: estender a coleta v3 aos assets realmente coexistentes na cena e derivar máscaras de banco a partir das restrições de carregamento/uso; manter exploração e batalha como cenas separadas. Medir por grupo e comparar com PAL.01 antes de trocar o objetivo para OKLab ou habilitar quatro bancos ao mapa. Capturas correspondentes, áudio XGM2, batalha e SRAM continuam gates próprios.

Validação: fmt/Clippy/teste do workspace raiz passaram; Clippy all-targets e 42 testes do crate md-assets passaram. O fmt específico do crate md-assets ainda aponta diferenças preexistentes de formatação em arquivos fora desta alteração; não fiz formatação ampla para evitar mudanças não relacionadas.

Commit local: 6ea6a3d7f4b996cfd80a8e5400e9715c29c09523. O push de feat/md08-real-rtp-graphics ainda não foi aceito: Git não conseguiu obter usuário para HTTPS (`could not read Username`). HEAD remoto observado: ec9f3746e8ff393a9b64bab0891f7003af01876d; branch local 17 commits à frente. Nenhuma alteração remota ocorreu.

Pendência Drive: o checkpoint canônico (ID `1-JGia_u6VuPjMvX9mUL1Cgc0V1btQDff`) foi atualizado e o SHA local foi confirmado no readback. O Drive recusou a alteração in-place do goal `goal-MD08-graphics-fix.md` (ID `1Xz_n9WNx0S6q3xgIgfZVR_Ncd9o7Tkio`) com 403 `appNotAuthorizedToFile`; o goal remoto não foi modificado. O conteúdo evolutivo permanece no roadmap/auditoria/DEVLOG locais e neste checkpoint.
