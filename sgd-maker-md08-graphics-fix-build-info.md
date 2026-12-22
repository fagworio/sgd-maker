# MD08 — dados de build e homologação gráfica

## Atualização PAL.01 — desempate conservador de rampas — 2026-12-21

O seletor de cores agora conta adjacências de uma rampa suave (ΔY BGR9 1–2 e Δ máximo por canal ≤2), usando essa contagem apenas após empates no score primário e na frequência. A versão aditiva foi descartada porque alterava a cena controlada e reduzia as cores efetivas de D1/D2.

No Map0002 real, a versão conservadora não mudou a paleta final, métricas D1/D2/D5/D11 ou reconstrução: 47.872 pixels, 0 divergências; Header SHA `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`, JSON `db52077d7ef9880dc3ee69f6c5fe49e7f445793f3d06433affaf0e062101fa4c`, prancha `24fb926458cae0cbcf856191bb117cf97bf350af1faed40aabee7d6a5e339707`. É melhoria do critério de desempate, sem ganho visual nesta amostra. PAL.02 segue pendente para contexto por cena/tile.

## Atualização PAL.01 — remapeamento ponderado por rampa — 2026-12-21

A seleção global de cores foi mantida após uma alternativa gulosa regredir D1. O custo de remapeamento agora é `distância RGB BGR9² + 2 × distância luminância²`. Na auditoria real de Map0002, D1 permaneceu 3/3 cores e D5 8/9; a perda média de contraste adjacente em D2 caiu de 27,8% para 10,4%; D11 passou de 4 para 5 tons efetivos, com perda média de contraste −35,2%→−4,7%. A reconstrução teve 0 divergências em 47.872 pixels. Header SHA-256: `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`. Essa mudança melhora métricas de quantização, mas não atesta paridade visual da cena nem resolve a alocação global por ChipSet.

Relatório JSON PAL.01: `94cd78368cb3329c8e379a416dc77121cf1e823f5edd6441c993b6fc9808aadb`; prancha PAL.01: `24fb926458cae0cbcf856191bb117cf97bf350af1faed40aabee7d6a5e339707`. A ROM e a captura de runtime não foram reconstruídas nesta microalteração; as comparações anteriores não representam pixels exibidos com este remapeamento.

## Atualização PAL.01 — quantizador com suporte por tile — 2026-12-21

O ranking de até 15 cores BGR9 usa `frequência + 2×exposição a bordas locais + 24×número de tiles-fonte 8×8 distintos`; níveis de luminância ausentes só são preenchidos substituindo um nível duplicado. A auditoria real de Map0002 (ChipSet Interior SHA `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`) mediu 32 padrões, 47.872 pixels opacos e zero divergências na reconstrução. D1 preserva 3/3 cores; D5 8/9. D2 mantém 2–3/4–5 e D11 4/6; a parede ainda tem perda visível.

Duas builds limpas independentes (`make clean` + `make all QA_AUTODEMO=0`, fixture QA e RTP instalado) produziram ROMs byte-idênticas de 262144 bytes, SHA-256 `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`. `EXTRA_FLAGS` vazio; nenhum `-DQA_AUTODEMO`. Header compilado SHA `513efd92feecbf7095fe439d1ccbaf78bb0f633ab2d48b135a64b341352d6108`. Prancha PAL.01 SHA `f37bd68e90524d4250517f230a4f4bb81a170cadad5270ce12566a306fcac4e5`. Captura atual BlastEm 800×600 SHA `3fb961b500a2823bba34baf28fa56227f3df96b233d98270c6d8741bc8e79002`; comparação RPG_RT/BlastEm + 5 estágios, 2000×1670 SHA `17cb99a142d853283ca1f7481282943f10b7074b3d8c06455de2bb0dabd243ae`. A prancha registra diferenças de composição/UI e não atesta paridade; MD08 continua `IN_PROGRESS`.

Revisão de código e evidência associada: `ce2cf638a1e5c5e590008e445b7729ae91dce1ca`, branch `feat/md08-real-rtp-graphics`, enviada via SSH e confirmada com `git ls-remote`. Captura e pranchas foram renovadas em seguida para essa mesma ROM.

## PAL.01 — quantização local de rampa — 2026-12-21

O quantizador de ChipSet mantém uma cor por nível de luminância BGR9 presente, pondera cores frequentes em bordas locais e remapeia com componente de luminância. O algoritmo é global por ChipSet. No recorte real de 96×64 pixels opacos, MSE BGR9 por canal 0,413→0,347 e erro médio de contraste adjacente 0,247→0,092; tile 3 do tapete regrediu 0,734→0,906. Estágio 3 e reconstrução dos tiles 8×8 no estágio 4 são pixel-idênticos. Isso isola erro de quantização de erro de reconstrução.

Dois builds limpos `make clean` + `make all QA_AUTODEMO=0`, fixture real com `--require-real-assets`, `EXTRA_FLAGS` vazio e sem `-DQA_AUTODEMO`, produziram ROMs byte-idênticas: 262144 bytes, SHA-256 `73efd482b3f02eb2cfb00a7937c1e94eeefbcb5fe249977113103fe6cfcba28a`. O teste de captura BlastEm tentado em Xvfb mostrou quadro preto e foi descartado; não há captura visual/runtime nova homologada para esta ROM. MD08 permanece `IN_PROGRESS`.

## Atualização suplementar — MD08.01 mapa real LMT — 2026-12-21

Worktree `feat/md08-real-rtp-graphics`, commits `c71c870` (mapa LMT/ChipSet real) e `47a2512` (registro do workaround de quota). O exporter usou a fixture QA “SGD Maker QA Fixture” e o RTP instalado, com `--require-real-assets`. O LMT selecionou Map 2 “Brian's House” (20×15), início (10,6), ChipSet 3 “Interior”. A imagem do ChipSet veio de `ChipSet/Interior.png` na fixture, SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.

O relatório do exporter registra 241 tiles únicos, 11 tiles superiores prioritários, 680 células superiores transparentes e budget estimado de exploração de 30912 bytes VRAM (fit) e 1024 bytes DMA por frame (fit). Duas execuções independentes `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics clean` + `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics all QA_AUTODEMO=0` produziram ROMs byte-idênticas de 262144 bytes, SHA-256 `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`; `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`. O `/tmp` padrão gera `EDQUOT` ao criar os temporários da auditoria; `TMPDIR=/dev/shm` contorna a quota sem alterar os dados da fixture.

Captura BlastEm da cena atual e cópia do artefato canônico de exploração: 640×480, SHA-256 `416445d3533e51574628293feb10ef7db81e8c21e2d14a180ad7dee9ad01c920`. A ROM foi copiada ao artefato canônico `sgd-maker-md08-graphics-fix-demo.bin`, cujo hash também é `a294fa6c9dded0bd4c151eaace5bb7a4195c9856709f40e0c84ca305f1933ba2`. A captura mostra o ChipSet real da cena de início. O overlay visual atual ainda inclui o HUD e entidades demo; não é evidência de navegação/Event VM reconciliada. Uma tentativa RPG_RT TestPlay em cópia descartável mostrou quadro preto e foi encerrada; nenhuma paridade mapa/RPG_RT foi comprovada.

Verificações: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `git diff --check`, `make -C experiments/md08-real-rtp-graphics test`, `TMPDIR=/dev/shm cargo test --workspace`, `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` (14) e `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-assets/Cargo.toml` (21) passaram. Sem `TMPDIR`, a quota de `/tmp` produz `EDQUOT` durante a inspeção/criação de fixtures.

MD08 permanece `IN_PROGRESS`; falta comparação visual RPG_RT/BlastEm de cena equivalente, gameplay e pranchas atualizados para esse hash, além dos demais gates históricos de batalha, formações e homologação.

## Atualização suplementar — party real 4×3 em BlastEm — 2026-12-21

Esta execução suplementar usa uma fixture QA descartável cuja party RM2K3 é `[1,2,3,4]`, contra a tropa 0002 (Horse + dois Mantis). Não substitui os seis artefatos canônicos de ROM/gameplay 1×3 da tabela abaixo: não há vídeo 4×3 com áudio real nem cena equivalente RPG_RT.exe 4×3 nesta execução.

Commit da correção do layout/exporter e dos testes: `421d2e17c4b3aa85e32e2892ab0922e2975d8c48` (`fix(md08): fit four-member party against real troop`).

A regressão adicional `57bb4ee` verifica no renderer C e no exporter Rust que uma formação autorada válida de quatro atores (48×48, arranjo 2×2) mantém as âncoras convertidas para retângulos sem sobreposição. O fallback dinâmico só é usado quando as âncoras são inválidas ou colidem. Repetiram e passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` (20 testes), `make -C experiments/md08-real-rtp-graphics test` e `git diff --check`.

O probe de comparação 4×3 com `RPG_RT.exe BattleTest` na cópia QA mostrou apenas o ator listado como party de Test Battle no LDB; a CLI usada não expõe override da party. Uma cópia temporária inspecionada também reportou zero eventos de mapa, logo não forneceu uma rota de batalha equivalente. Não há comparação 4×3 homologada; não contar esse probe como PASS.

| Evidência | Bytes/valor | SHA-256 |
| --- | ---: | --- |
| `md08-party4-3enemy-demo.bin` — duas builds limpas idênticas | 262144 | `2116bcf685692abc9ebad95bd5622b2996656b9054db6f8ed7325f9b05e7abcc` |
| `md08-party4-3enemy-battle-menu.png` — captura BlastEm com menu e quatro status | 37282 | `b593ede4368f245a73c39f9fb5b85d5699d09c3991be729abac768624a97e459` |
| `RPG_RT.ldb` da fixture QA | 388574 | `764d04d7f6ff16b2d9db8473cdd667271b5ef12160c464206d75e371493288fa` |

Comando do exporter: `md06_compile --require-real-assets --project-dir <fixture-4x-party> --rtp-dir <RTP-RM2K3> --out-h <temp>/md06_assets.h --out-report <temp>/md08-party4-3enemy-budget.json --comparison-dir <temp>/md08-party4-3enemy-comparison`. Build SGDK manual sem `-DQA_AUTODEMO`; as duas execuções após limpeza independente usaram `make all QA_AUTODEMO=0` e `EXTRA_FLAGS` vazio.

O relatório identifica a tropa 0002 (três membros, dois assets Monster) e estima 47 sprites ativos, máximo de 11 sprites/280 px em uma scanline, 58176 bytes de VRAM e 7040 bytes de DMA. O limite é estático; falta amostragem física do VDP. A captura mostra os quatro atores à direita, três inimigos à esquerda, painel de comandos e barras HP/MP/ATB do grupo sem sobreposição visível. O relatório também registra `unsupported_troop_event_ids=[2]`; o evento da tropa não foi validado. Os gates de formações especiais, ações/efeitos simultâneos, comparação 4×3 equivalente no RPG_RT.exe e SRAM cold boot desta ROM continuam abertos.

**Data:** 2026-12-21
**Estado:** `IN_PROGRESS`
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`
**Base:** `feat/md07-audio-menus-sram@b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`
**HEAD no início da retomada 4×3:** `b8a09a3bfa879289c8b9d501f9c0cae885c23cc5`.

## Candidata atual — party real 1×3 e transição Event VM — 2026-12-21

A fonte QA montada atualmente tem `System.party=[1]`; `RPG_RT.ldb` mede 374229 bytes e SHA-256 `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. A ROM executa Brian contra a tropa 0002 (Horse + dois Mantis). Os registros 2×3 mais abaixo são evidência histórica de outra fixture descartável, não a party desta build.

Duas builds limpas independentes, cada uma após `make -C experiments/md08-real-rtp-graphics clean`, usaram `QA_AUTODEMO=0`, `--require-real-assets`, a QA Fixture e o RTP instalado. Ambas geraram 262144 bytes idênticos, SHA-256 `0864cf3bd5cc584f9719056cc6fadeb19c764c0041f0774de16fe2b6ddd96fce`; `EXTRA_FLAGS` ficou vazio e nenhuma recebeu `-DQA_AUTODEMO`. `make -C experiments/md08-real-rtp-graphics test` passou após a correção local: layouts sintéticos 1×1/2×3/3×2/4×4 e geometria inválida; FSM ATB, habilidades, itens e salto de alvo.

No ramo `Enter Battle` do Event VM, a janela de diálogo antiga era mantida na plane WINDOW durante a montagem da batalha. `enter_battle_scene()` agora fecha o diálogo/menu, limpa a plane WINDOW e reposiciona os limites horizontais/verticais antes de desenhar a UI de batalha. A sequência real NPC → mensagem → escolhas → Enter Battle foi executada no BlastEm; a captura final mostra Horse e dois Mantis à esquerda, Brian à direita e os painéis de inimigos, grupo e comandos.

| Evidência da candidata atual | Bytes | SHA-256 |
| --- | ---: | --- |
| ROM `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `0864cf3bd5cc584f9719056cc6fadeb19c764c0041f0774de16fe2b6ddd96fce` |
| Gameplay H.264/AAC 48 kHz, 25 s, exploração/menu/batalha ao vivo + monitor Pulse real | 1271395 | `33648c3eee76e256b64fecc85caa39729490f0a4f10c04125f72ecc78b9b2b14` |
| Exploração atual | 30449 | `ade5ab2656eba2d677f8a5bc89db9fab9877d0e6b7f1a79aa6ee5e10721ddfed` |
| Batalha atual, comando de Brian pronto | 40574 | `fb7543cf57a996a2d08bd84e78acdcd31a5d4f04b6d472941fdc0575f6eb0a4d` |
| Menu atual | 17912 | `014789b204d71bbdae11aa8cfa11f479d25b7e81e03044c66029498cbc20cb4d` |
| Prancha atual de cinco estágios + comparação 1×3 | 909914 | `f8facf837911a4068c330e6e2e8740d3849eea3ed0e0621e7a5c937f3f0be339` |

As capturas NPC atuais vinculadas à mesma ROM são: mensagem (7885 bytes, `f28f7607dc0ace5336902b331725a1978785639e428640bdc722c3cff873b32e`), página de escolhas (7747 bytes, `0f878a6f116d98a934bd5a91586bd6480a9b3493190540b5175d1bae2d5d3b00`) e entrada em batalha (18158 bytes, `3e228e40eac0f43c832d111471debb80334b4c110806d380fa6cc0dc90c78ed8`). A captura equivalente do RPG_RT.exe conserva o LDB QA acima (800×600, SHA-256 `7afe99f2dea1bcf7d1e2844261e5809e961ed4bcff186aa9451b94c817907c3a`). A prancha usa `battlechar_1_orig.png` a `battlechar_4_tiles.png` produzidos pelo exporter atual; BattleCharSet/Man2 B.png original tem SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`.

O vídeo atual dura 25 s e contém exploração, menu, início de batalha ATB e uma ação inimiga. Foi gravado do monitor `alsa_output.pci-0000_00_1f.3.analog-stereo.monitor` enquanto BlastEm executava a ROM: H.264/AAC stereo 48 kHz, RMS −23,59 dBFS e pico −13,24 dBFS. Isso confirma sinal não silencioso capturado do emulador com driver XGM2 ativo; não é avaliação subjetiva da música. `MD08.00-A`, `MD08.02`, `MD08.05` e `MD08.07` continuam `IN_PROGRESS`: a party real 3×2/4+, formações especiais, ataques/efeitos simultâneos, medição física de scanline, SRAM cold boot nesta candidata e paridade integral de fundo/UI ainda não foram comprovados.

A correção da janela de evento foi commitada como `30980fcd0428cd271f5270a0ec66d0d7fb1fdd64` (`fix(md08): clear event window on battle transition`) e enviada por SSH. `git ls-remote` leu o mesmo SHA em `feat/md08-real-rtp-graphics`.

## Snapshot 2×3 de fixture descartável — histórico

## Atualização canônica — party 2×3 — 2026-12-21

Esta seção registra uma rodada anterior em fixture descartável com `System.party=[1,2]` contra a tropa 0002, composta por Horse 88×88 e dois Mantis 72×72. As duas poses de party são 48×48. O layout anterior colocava os dois heróis lado a lado e o modelo de scanline acusava 328 px; a rodada 2×3 passou a uma coluna vertical no lado direito, em y=20/76, e estimou 280 px. É uma estimativa, sem amostragem física do VDP. Os hashes e capturas desse teste não descrevem a candidata montada atual, que usa `System.party=[1]`.

RPG_RT.exe e BlastEm executaram a mesma fixture QA/LDB, party, tropa 0002 e terreno. A prancha atual conserva os cinco estágios vinculados ao SHA-256 original `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4` de `BattleCharSet/Man2 B.png` e acrescenta a comparação 2×3. Heróis à direita e inimigos à esquerda são observáveis em ambos. Escala, fundo e UI diferem; não há alegação de paridade pixel a pixel. Test Play navegou entre alvos Mantis e mostrou a party após ação de inimigo.

| Artefato | Bytes | SHA-256 |
| --- | ---: | --- |
| `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5` |
| `sgd-maker-md08-graphics-fix-gameplay.mp4` | 909300 | `f9f25123068b7a3aa3a7da2e54c622c51ffbcde8cd5da400ec5ce378afe0aff4` |
| `sgd-maker-md08-graphics-fix-exploration.png` | 58350 | `a53322016f36974d9e5c91c4d538303f7bb6e4d7dc5163083e9ea9491994b4a2` |
| `sgd-maker-md08-graphics-fix-battle.png` | 91696 | `98e1310c478113d6c9fd0baed5dcf86c3de6c3dfeac1c7a603c62cb99cc7154a` |
| `sgd-maker-md08-graphics-fix-menu.png` | 33711 | `f7fa9e2e1afbc55105a74fe19022886747fca695bfd09084cd24dd9cdb5ea9ba` |
| `sgd-maker-md08-graphics-fix-comparison.png` | 1661701 | `5150c5893d9ade3e8fe324c23870a9a17e7fbac0865aa2543ca18bcc5d532a74` |

O vídeo tem 20,022 s, H.264 e AAC stereo 48 kHz, capturado do monitor Pulse do BlastEm com saída de áudio real. A análise encontrou sinal não silencioso (média −23,6 dBFS, pico −13,5 dBFS); isso não é avaliação subjetiva da música completa. Duas builds limpas independentes com `--require-real-assets`, RTP instalado, `QA_AUTODEMO=0` e `EXTRA_FLAGS` vazio geraram ROMs byte idênticas, SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`.

`make -C experiments/md08-real-rtp-graphics test`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-assets/Cargo.toml` e `git diff --check` passaram. A primeira execução do workspace esbarrou em `editor_open` enquanto o RPG_RT.exe de comparação permanecia aberto; a repetição após fechá-lo passou. O commit desta correção é `bcf729fb7b9dea98ed81f59500cbbfc6d3cbcc6c`.

Os seis binários/visuais e os dois documentos canônicos foram atualizados in-place nos IDs existentes do Drive. O readback final de metadata confirmou nome, tamanho, SHA-256 e parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF` para os oito; a listagem verificou os mesmos IDs diretamente na pasta plana e nenhuma cópia/subpasta nova. Um probe read-only da fixture existente `r10-08b2-b201-w01-battle4` falhou no Project Core por `Map0002.lmu: unexpected EOF reading LCF varint`; a fixture foi preservada. Mantêm-se `IN_PROGRESS`: party real 3×2/4×N, formações especiais, animações/efeitos simultâneos, scanline física, NPC/diálogo, SRAM cold boot e paridade completa de UI/fundo.

## Snapshot anterior 1×3 — histórico supersedido

Esta seção e a tabela de hashes de artefatos descrevem a candidata atual e substituem os hashes de ROM/capturas anteriores preservados no histórico abaixo.

- Project Core agora serializa membros de tropa (`enemy_id`, X/Y e `invisible`) e poses com `battler_index`, sem alterar projetos. `md-ir` transporta os dados tipados e o exportador consome a IR. A fixture QA usa `System.party=[1]`; a ROM atual executa um herói contra a tropa 0002 de três membros (Horse + dois Mantis), com dois assets Monster reais.
- A composição mantém inimigos à esquerda e heróis à direita, orienta os battlers via HFLIP do renderer e posiciona pelo tamanho real. O campo de sprites termina em 144 px antes da janela de batalha; a captura mostra menu/alvo sem sobreposição. System/System2 continuam fornecendo janelas, cursor e barras.
- Duas execuções limpas, cada uma após `make clean`, com `make all QA_AUTODEMO=0`, `--require-real-assets`, QA Fixture e RTP instalado produziram ROMs byte idênticas de 262144 bytes: SHA-256 `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b`. `EXTRA_FLAGS` ficou vazio; nenhum `-DQA_AUTODEMO` foi passado.
- Passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --manifest-path integrations/md-ir/Cargo.toml` (13 testes), `cargo test --manifest-path integrations/md-assets/Cargo.toml` (17), o teste Project Core focado, `make test` e `git diff --check`. A seleção de party IR sintética cobre `[4,2,1,3]` e mantém índices de banco `[3,1,0,2]`; isso valida a ordem e o mapeamento do extrator, mas a fixture real tem apenas `System.party=[1]`. Budget sintético com cursor: 1v1 (5/136 px), 3v2 (12/304 px), 4v4 (7/176 px). O relatório real estima 11 sprites/280 px por scanline; nenhum é amostragem física.
- A prancha atual (2360×1874, 414152 bytes, SHA-256 `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec`) mantém os cinco estágios que ligam `BattleCharSet/Man2 B.png`, RTP instalado, SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`, à região extraída, quantização BGR9, preview reconstruído de tiles 8×8 e captura BlastEm. A seção suplementar compara a mesma tropa no RPG_RT.exe.
- O MP4 tem 15 s, H.264 800×600, AAC stereo 48 kHz, 920611 bytes, SHA-256 `841477b3bd231f972f60eaf82a94eb0598edc2c61739c54d7dba7b7a5f1596e7`; grava o monitor PipeWire/Pulse ativo, RMS −23,6 dBFS e pico −12,7 dBFS. Mostra exploração, menu e entrada na batalha; comprova sinal real capturado, não avaliação subjetiva da música inteira.
- Os commits `0fc8d76a6f61ce657949b1bd485cadad783bceeb` (implementação), `06f0d95448c96986404a8d604d69d1e61ab82e41` (registro), `73801ee73ea6d26020f0a7bb346ac7aa30072f06` (readback), `52003e90e6905102b6d8094d4e4e6401a1160144` (comparação RPG_RT) e `49e62436f6bfacd530d2aa990f463e2f9ddcd90e` (party IR sintética de quatro atores) foram enviados; `git ls-remote` confirmou `49e62436f6bfacd530d2aa990f463e2f9ddcd90e` na branch remota. Os oito artefatos foram atualizados in-place nos IDs existentes em `Meu Drive / antigravity / sgdmaker`; a leitura de metadados confirmou os tamanhos e SHA-256 dos oito arquivos locais, e a listagem confirmou os oito nomes na pasta plana.
- A cena equivalente no RPG_RT foi capturada na cópia QA com `RPG_RT.exe BattleTest HideTitle Window 2 0 1 1` (tropa 2, formação 0, condição 1, terreno 1). A chamada anterior sem esses três parâmetros extras retornou grupo inválido. A captura 800×600 `md08-rpg-rt-battle-test-group2.png` tem SHA-256 `7afe99f2dea1bcf7d1e2844261e5809e961ed4bcff186aa9451b94c817907c3a`; o LDB manteve o SHA de origem `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde` após o ensaio. A prancha mantém cinco estágios e acrescenta comparação lado a lado com a captura BlastEm; estados de UI e fundos diferem, sem alegar paridade pixel a pixel.
- A execução real continua 1×3. Formações runtime 3×2/4+, formações especiais, armas/efeitos e poses simultâneos, scanline física, diálogo/NPC e SRAM cold boot não estão homologados. MD08 permanece `IN_PROGRESS`, sem PASS amplo.

## Causa raiz e dados de entrada

A auditoria de `21e88c5` (MD06) e `b604809` (MD07) localizou a causa dos placeholders: o compilador não passava as raízes semânticas do projeto/RTP e continha recursos geométricos/entidades fixos; esse caminho podia ocultar a ausência de imagens reais. O modo `--require-real-assets` agora exige raízes e referências válidas, rejeita recursos faltantes ou inválidos e não substitui erro por placeholder. Detalhes e casos negativos estão em [docs/MD08_GRAPHICS_RCA.md](docs/MD08_GRAPHICS_RCA.md).

O inventário [docs/MD08_ASSET_INVENTORY.md](docs/MD08_ASSET_INVENTORY.md) registra caminho, origem, dimensão, formato, SHA-256, transparência e cores para as 12 categorias solicitadas. As fontes foram a `SGD Maker QA Fixture` descartável e o RTP instalado do RPG Maker 2003. `Battle2` não existe nessas duas raízes. O resolver respeita projeto > RTP; `.xyz` (XYZ1/zlib), PNG e BMP têm decodificação real coberta por testes.

## Implementação entregue nesta revisão

- Project Core expõe projeções tipadas read-only dos membros de tropa (`enemy_id`, X/Y e `invisible`) e `battler_index` de poses; `md-ir` preserva esses campos e rejeita conteúdo malformado. `md-assets` consome essa IR, sem parser LCF/XML paralelo.
- A conversão usa tiles de ChipSet 16×16 em blocos 8×8, sprites CharSet 24×32 (3×4, column-major), BattleCharSet 48×48, Monster, Backdrop 320×160 e System/System2. A cena usa quatro paletas BGR9 e troca recursos de VRAM entre exploração e batalha.
- O runtime existente mantém Event VM, FSM ATB, menus, XGM2 e SRAM. Na batalha, a tropa fica à esquerda e o grupo à direita; o renderer espelha horizontalmente conforme orientação e posiciona sprites pelo tamanho real. O viewport é 144 px para não invadir a UI que começa na linha 18. Há janelas de inimigos, status, comandos e mensagens, barras HP/MP/ATB, estado e cursor System/System2. Não foi introduzida barra LIMIT.
- A exportação estrita da tropa QA 0002 encontrou um ator e três membros, com dois assets Monster reais. BlastEm foi reaberto na ROM final; a captura mostra Horse + dois Mantis à esquerda, Brian à direita e Mantis selecionado. O BattleTest equivalente no `RPG_RT.exe` abriu com `BattleTest HideTitle Window 2 0 1 1`; a captura pareada da mesma tropa está na seção suplementar da prancha.
- A prancha obrigatória tem os cinco estágios asset original → região extraída → quantização BGR9 → preview reconstruído de tiles 8×8 → captura BlastEm. A amostra `BattleCharSet/Man2 B.png` está vinculada ao SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`; a prancha liga essa fonte à ROM e mostra a captura atual.

## Builds e verificações

Na mesma worktree, após duas execuções separadas de `make clean`, usando a mesma QA Fixture e o RTP instalado, foram executados:

```text
make all QA_AUTODEMO=0
```

Ambas usaram o SGDK fixado em `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`. `EXTRA_FLAGS` ficou vazio; nenhum `-DQA_AUTODEMO` foi passado.

| Artefato | Resultado |
| --- | --- |
| ROM nas duas builds limpas atuais | 262144 bytes; SHA-256 `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b` |
| `cargo fmt --all -- --check` | passou |
| `cargo clippy --workspace --all-targets -- -D warnings` | passou |
| `cargo test --workspace` | passou; saída final sem falhas |
| `cargo test --manifest-path integrations/md-ir/Cargo.toml` | passou; 13 testes |
| `cargo test --manifest-path integrations/md-assets/Cargo.toml` | passou; 17 testes |
| teste Project Core focado | passou; membros e índices de pose aparecem no JSON read-only |
| `make test` | passou; layout 1×1, 3×2, 4×4, dimensões variadas/geometria inválida e FSM ATB com party de quatro, skill, item e salto de alvo morto |
| `git diff --check` | passou |

O relatório `experiments/md08-real-rtp-graphics/build/md06_budget_report.json` marca o orçamento estimado de batalha como dentro dos limites: 35 sprites ativos, máximo estimado de 11 por scanline/280 pixels, 54.720 bytes de VRAM e DMA de 7.040 bytes. Isso é uma estimativa do modelo de recursos, não uma amostragem física por scanline.

## Test Play e áudio/SRAM

BlastEm foi usado para exploração, batalha, menus e gameplay. O MP4 atual de 15 segundos captura a entrada em batalha e a janela de comando com o monitor PipeWire/Pulse real: RMS −23,67 dBFS e pico −12,74 dBFS. O sinal capturado não é uma avaliação subjetiva da qualidade musical.

O cold boot da candidata MD08 permanece sem PASS: o readback observado anteriormente exibiu slots vazios e o arquivo SRAM observado não mudou. Os arquivos temporários/capturas antigas não ligam shutdown, flush, ROM e leitura ao mesmo estado. Nenhum artefato SRAM é parte da publicação autorizada.

## Artefatos finais e hashes

Os seis artefatos binários/visuais abaixo ficam em `experiments/md08-real-rtp-graphics/out/captures/`. Tamanhos em bytes e SHA-256 identificam exatamente os arquivos locais.

| Nome | Bytes | SHA-256 |
| --- | ---: | --- |
| `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `af1b8abc7bd59689c40ac08f5a1b910d94a94bdd3ce85aa603e040a11272727b` |
| `sgd-maker-md08-graphics-fix-gameplay.mp4` | 920611 | `841477b3bd231f972f60eaf82a94eb0598edc2c61739c54d7dba7b7a5f1596e7` |
| `sgd-maker-md08-graphics-fix-exploration.png` | 58471 | `34eb5dc6be41396e686fd2295eee8657a81f3f40e7b3aca0527dfea72da70535` |
| `sgd-maker-md08-graphics-fix-battle.png` | 89912 | `76b837db17cb37a34db28a686d06e0cdcc95271a677f219cee864b37b0f69568` |
| `sgd-maker-md08-graphics-fix-menu.png` | 34055 | `05a796fd099039535735de12e713ed2d54ab57dc7ef988785f2b6d243c03bb00` |
| `sgd-maker-md08-graphics-fix-comparison.png` | 414152 | `98a46d15a82cb5550e09452329621db22a341580d60f6603af15aad404d6b4ec` |

## Gates que continuam abertos

- 3×2, quatro heróis contra múltiplos inimigos, mixed assets por entidade, animações simultâneas e mudanças reais de formação estão cobertos apenas parcialmente ou por testes sintéticos. A execução com dados reais é 1×3. O runtime ainda não demonstra a matriz dinâmica completa pedida em MD08.07.
- Camadas de armas/efeitos e deslocamentos completos por animação não foram homologados como execução simultânea por entidade. A posição do cursor e o avanço básico de ataque têm cobertura; a semântica total de formação especial do projeto também não está demonstrada.
- Ainda não há medição de sprites por scanline diretamente capturada no VDP/emulador, nem execução de diálogo/NPC neste ciclo. Uma tentativa de navegação a NPC não gerou evidência utilizável.
- Não declarar `PASS` para MD08.00-A, MD08.02, MD08.05 ou MD08.07. Os resultados acima registram implementações e provas parciais, não fechamento da homologação total.

## Registros anteriores — histórico substituído pela retomada canônica acima

Os registros a seguir documentam revisões anteriores. Seus hashes de ROM e captura, resultados e estado de publicação não descrevem a candidata atual listada no início deste documento.

## Publicação e Git — histórico anterior

As saídas autorizadas são os seis artefatos da tabela, este build-info e `latest-checkpoint-md08-gfx.md`, na pasta plana `Meu Drive / antigravity / sgdmaker`. Os oito IDs existentes foram atualizados in-place; o primeiro readback de bytes/tamanhos/SHA-256 conferiu. Sem subpastas, RTP ou SRAM na publicação. O transporte HTTPS sem credencial interativa falhou; o push autorizado por SSH teve sucesso e avançou o remoto para `23fedc4f92b9ff2f2f8129ada4cac573853b8275`. Não houve CI remota.

### Atualização de retomada — 2026-12-21

- O push por HTTPS falhou por falta de Username interativo; o push autorizado por SSH teve sucesso e avançou `feat/md08-real-rtp-graphics` de `3b47d3b236328f44c7a44b154a3bb81d19deb82d` para `23fedc4f92b9ff2f2f8129ada4cac573853b8275`. O remote local permanece configurado como HTTPS.
- Os seis artefatos existentes foram restaurados após limpeza de build. Tamanhos e SHA-256 continuam idênticos aos listados acima. A ROM continua em `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380`.
- A captura atual após movimento mostra o mapa. A captura após ação fica parcialmente preta e não prova diálogo; não foi publicada nem contabilizada como evidência aprovada.
- Este documento e o checkpoint serão commitados, enviados por SSH e sincronizados nos dois IDs já existentes no Drive; o readback final precisa confirmar os bytes/SHA-256 dos dois documentos. O gate continua `IN_PROGRESS`, sem PASS para MD08.00-A, MD08.02, MD08.05 ou MD08.07.


## Retomada de fidelidade da batalha — 2026-12-21

- A revisão do runtime confirmou que os valores `Actor.battle_x/battle_y` e `TroopMember.x/y` são âncoras centrais; a interpretação anterior como canto superior esquerdo deslocava as dimensões corretas e disparava reflow/fallback, alterando a ordem visual dos membros. `battle_layout.c` agora converte centro para retângulo usando dimensões exportadas, preserva ordem/âncoras dos inimigos e não cai em grade genérica por colisões de bounding boxes.
- Test Play no BlastEm, com a ROM abaixo, mostrou a tropa 0002: Horse acima, dois Mantis abaixo à esquerda, Brian à direita e voltado à esquerda; o hardware horizontal flip fica no renderer. `md08-rpg-rt-battle-test.png` e `sgd-maker-md08-graphics-fix-battle.png` registram cenas equivalentes de `RPG_RT.exe` e BlastEm. A prancha de cinco estágios foi regenerada a partir de `build/comparison/monster_*.png` e liga `RTP/Monster/Horse.png` ao SHA-256 original já informado.
- Duas builds limpas consecutivas com `make clean && make all QA_AUTODEMO=0` resultaram em ROMs idênticas, 262144 bytes, SHA-256 `3e9374ce7e4d3d89a354a92d739a643aeb1af4f28c391f04297306a396b3d40a`; `EXTRA_FLAGS` ficou vazio. `make test` passou com layout sintético 1v1/3v2/4v4, dimensões variadas/geometria inválida e FSM ATB/skills/items/target skipping.
- A ROM atual foi gravada por 15 s no BlastEm com saída PipeWire/Pulse, sem `SDL_AUDIODRIVER=dummy`. O MP4 H.264/AAC stereo 48 kHz tem RMS −23.5571 dB e pico −12.6089 dB medidos no monitor de saída do sistema; o único sink input observado era BlastEm. O vídeo contém a cena e os turnos da batalha; a captura auxiliar `experiments/md08-real-rtp-graphics/out/captures/md08-battle-attack-check.png` registra `Brian hits Mantis 6` imediatamente após o comando. Isso comprova sinal de saída, sem atestar qualidade subjetiva.
- Evidências locais auxiliares não publicadas no Drive: `experiments/md08-real-rtp-graphics/out/captures/md08-battle-target-check.png` (SHA-256 `7729a87c1c35f30268b69e10e9cefc44b19cc916496378cd1a13c808513533b4`) mostra o cursor de alvo e a linha correspondente; `md08-battle-attack-check.png` (SHA-256 `2e410786ade979367c0fdf3874ba1489ea65c154e08086a6774fcad715c412dd`) mostra `Brian hits Mantis 6` e o lunge.
- Orçamento estimado atualizado: 54.720 bytes de VRAM, 35 sprites ativos, máximo estimado de 11 sprites/280 pixels por scanline e 7.040 bytes de DMA; é modelo, não leitura física do VDP.
- Mantêm-se `IN_PROGRESS` MD08.00-A, MD08.02, MD08.05 e MD08.07. A execução com dados reais continua 1 herói contra 3 inimigos; 3v2, 4+ heróis, formações especiais, poses/efeitos simultâneos e variações com assets por entidade não foram validados no runtime. Os testes de layout não substituem esse Test Play; nomes e campos ainda são abreviados no painel. SRAM cold boot e diálogo/NPC continuam sem prova correlacionada nesta candidata.


### Registro de commit e publicação — 2026-12-21

A correção de centros foi commitada em `533fb16137da014af7a0936e9f97a816beeede8c` (`fix(md08): honor authored battle center anchors`) e enviada via SSH. O readback de `git ls-remote` retornou esse mesmo SHA para `feat/md08-real-rtp-graphics`. `make test` e `git diff --check` foram repetidos após essa alteração e passaram.

A atualização in-place dos seis arquivos binários/visuais e dos dois documentos foi concluída nos IDs existentes. Metadata readback confirmou o SHA-256 e o tamanho dos arquivos; a listagem da pasta confirmou os nomes canônicos diretamente no destino plano. Nenhuma cópia ou subpasta foi criada.


### Readback final do Drive — 2026-12-21

- A pasta `Meu Drive / antigravity / sgdmaker` foi listada após o upload. Os seis artefatos e os dois documentos canônicos continuam nos mesmos IDs existentes e diretamente na pasta.
- `get_file_metadata` retornou, para cada ID, tamanho e `sha256Checksum` iguais ao arquivo local desta revisão. Os dois documentos receberam esta atualização de estado e serão relidos novamente para confirmar o checksum final.
- O readback SSH final confirmou `d518e7d06de05a9d3c9c73c6ae43ed6cdb44638b` como HEAD remoto de `feat/md08-real-rtp-graphics`.


### Regressão SRAM após reinício limpo — 2026-12-21

- A ROM usada foi `experiments/md08-real-rtp-graphics/out/captures/sgd-maker-md08-graphics-fix-demo.bin`, SHA-256 `78e681f4a8216040d2a964966c9faff519e1f3ea26eb77c984a1321858d1b8a5`. No primeiro processo BlastEm, a UI confirmou `SAVED SLOT 1 (SEQ #1)` e o menu Exit encerrou o emulador. O arquivo persistente ficou em `/tmp/md08-sram-coldboot-2299bc7/.local/share/blastem/rom/save.sram`, com 32768 bytes e SHA-256 `0494b18b2ede37320ce7b86e75afd4d98ad3f3f9c6224d1804d67d79eff5a261`.
- Um processo BlastEm novo com a mesma ROM e o mesmo diretório persistente exibiu `Slot 1: LV1 HP:120 #1` em LOAD e `LOADED SLOT 1 (LV1 50G)` após leitura. O hash do SRAM permaneceu igual; o log confirmou que BlastEm carregou o arquivo no início do processo.
- Capturas locais: `experiments/md08-real-rtp-graphics/out/captures/md08-sram-coldboot-load-page.png` (34509 bytes, SHA-256 `90d752ecaf12125b6139f844b4f65c725a5d7b15d2cf5e0f523ef453719f8fa4`) e `md08-sram-coldboot-loaded.png` (35377 bytes, SHA-256 `9483be2f549c4d506e0c6cda53cbb87ab1ddd5240f5492d89dcf313ab823a6b8`). Isso fecha somente a persistência entre processos no BlastEm; hardware físico não foi testado.
- A primeira tentativa de NPC não acionou o evento; `md08-npc-dialogue-attempt-no-dialog.png` registra esse resultado. A rota corrigida capturou `ELDER: Real RM2K3 graphics!` e, após A, a página `Enter Battle` / `Keep Exploring`. Evidência: `md08-npc-dialogue-elder-message.png` (59324 bytes; SHA-256 `6ada3fb30c95aa9ef9569e86e1b636a21690451725188645c5ff4b38ed44e0f6`) e `md08-npc-choice-options.png` (58267 bytes; SHA-256 `e4d3d2fce215c3d80b74c34217e9f17971e996eb5868b19aacccfbdf67c64ac2`). Isso prova uma mensagem e renderização da página de escolhas; seleção/execução dos ramos continua sem prova. Permanecem `IN_PROGRESS` a matriz real 3×2/4+, formações especiais, efeitos simultâneos, amostragem física de scanline e paridade integral de UI/fundo.

## Incremento de batalha MD08.02.01 — 2026-12-21

- Fixture QA descartável `SGD Maker QA Fixture`; `RPG_RT.ldb` SHA-256 `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`. RTP: `/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP`.
- Duas sequências `make -C experiments/md08-real-rtp-graphics clean` + `make -C experiments/md08-real-rtp-graphics all QA_AUTODEMO=0 RM2K3_PROJECT_DIR="/home/joaofagner/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture" RM2K3_RTP_DIR="/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP"` produziram ROMs de 262144 bytes byte-idênticas, SHA-256 `f148e0388437cad5695889eba3db26beb0999a95128592fe39489ba43bd934d1`. `EXTRA_FLAGS` ficou vazio, sem `-DQA_AUTODEMO`.
- `make -C experiments/md08-real-rtp-graphics test`: PASS para layout 1×1/2×3/3×2/4×3/4×4, geometrias inválidas, lunge, FSM ATB, skills, itens e seleção de alvos. `git diff --check`: PASS.
- BlastEm/Xvfb executou Attack manual de Brian contra Mantis. PNG do avanço, 640×480, 17702 bytes, SHA-256 `76469d841dd87a2002f4106c8f8875ebd79aa748236a97e78d8e0fa58b7061a9`; mostra o grupo à direita e o herói deslocado para a esquerda na direção do inimigo.
- Prancha de 5 estágios, 2400×1536, 821586 bytes, SHA-256 `c8fab0deb98b5bc7e3499091c706e63d1a7d6d9db88640f12bebb824c127e7be`; fonte `BattleCharSet/Man2 B.png` SHA-256 `580adedab1eddfc93031aa3cdf945cbc5c9666a7ffbfd6569cc43964752cb2c4`; inclui região extraída, quantização BGR9, tiles 8×8 reconstruídos, captura BlastEm e comparação da batalha 1×3.
- Gameplay atualizado desta ROM: 28 s, H.264 640×480 + AAC stereo 48 kHz, 823740 bytes, SHA-256 `8094d689f38cc98dc3066a3e2125f02bd35f0baa073a4988afb98bd186f53934`. A captura usou SDL PulseAudio e o monitor PipeWire real; `pactl` mostrou apenas um sink input, BlastEm. RMS −23,6 dB e pico −13,4 dB.
- `md08-enemy-attack-lunge.png` (640×480, SHA-256 `7d9a3ba523610b002013f9f321b5f8458ce91f65f14d8ed8f96447d7ec5d8508`) foi extraído do gameplay da mesma ROM em frame de ataque de Horse; mostra o inimigo deslocado à direita na direção de Brian. Somado ao PNG de ataque do herói, a correção visual de direção está demonstrada nos dois lados.
- Gates abertos: efeitos/armas simultâneos, party real 3×2/4+, formação especial, medida física por scanline e paridade integral de UI/fundo. Estado `IN_PROGRESS`.

## Publicação do roadmap — pendência de acesso — 2026-12-21

Os oito artefatos MD08 canônicos foram atualizados nos IDs existentes e tiveram size/SHA-256 confirmados via metadata readback na pasta plana. A escrita do `roadmap-consolidado.md` (ID `1vceJG6GqnqVuL1pw3SF-SEGFjZk1_zJm`) retornou 403 `appNotAuthorizedToFile`; o arquivo mantém o modifiedTime de 2026-12-19. Nenhuma cópia ou subpasta foi criada. O conteúdo local de `docs/ROADMAP_CONSOLIDADO.md` está atualizado.

## Incremento de contrato MD08 — 2026-12-21 (sem build de ROM)

- Project Core/IR read-only: exporta `BattlerAnimationPose.animation_type`/`battle_animation_id`, referências de `BattlerAnimationWeapon`, `Item.weapon_animation`, flag e dados adicionais de `Troop`. Ordens, coordenadas, visibilidade e quantidade de membros continuam verificáveis; registros incompletos falham fechados.
- Runtime: `auto_alignment` passa pelo compilador ao spec C; o renderer tem uma rotina em duas colunas baseada em largura/altura real e preserva as coordenadas autoradas quando o flag está desligado. Testes sintéticos para 1/3/4 inimigos, formatos mistos, limites e ausência de colisão passaram.
- Real QA read-only: o comando `md06_compile --require-real-assets` passou sobre `SGD Maker QA Fixture`; exportou tropa 0002, 3 membros e 2 tipos de asset inimigo, com auto-alignment desligado. Não é uma prova de formação real dinâmica.
- `animation_type=1` (animação comum) é recusado explicitamente pelo exportador atual. Metadados de arma são preservados, porém não desenhados. Este incremento ainda não construiu ROM, não gerou capturas nem substituiu os hashes dos artefatos publicados anteriormente.
- Testes: `make ... test`, Project Core, `md-ir`, `md-assets`, `md-battle`, `cargo test --workspace`, Clippy da raiz e dos três crates de integração, `cargo fmt --all -- --check` e `git diff --check` passaram. Lock `megadrive` observado no PID 2583527; aguarda liberação. Não declarar PASS; status `IN_PROGRESS`.

## Atualização MD08.01 — indexação do mapa real — 2026-12-21

Commit `75c4642ef557d5fe193dea8047b2493d37e2cde2` corrige o mapeamento semântico D1–D12 e deixa de aliasar C1–C3 na faixa estática E. A cena usa Map0002 `Brian's House`, 20×15, ChipSet 3 `Interior`, SHA-256 original `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`. Os primeiros frames autênticos C são usados porque o renderer ainda não implementa animação temporal.

Duas builds limpas independentes `QA_AUTODEMO=0` (sem `-DQA_AUTODEMO`) produziram ROMs de 262144 bytes idênticas, SHA-256 `b30d0cfed1189456e69e2c1fc3f1650f9a731613e00b6dc38e585ddf8c0f7ad1`. Verificações: `cargo fmt --all -- --check`, Clippy workspace, workspace tests (1 ignorado preexistente), md-map, md-assets, `make test` e `git diff --check` passaram com `TMPDIR=/dev/shm` para contornar `EDQUOT` em `/tmp`.

A captura em `sgd-maker-md08-graphics-fix-exploration.png` tem SHA-256 `71bb83eaed514fe792bc90d86c121a48d01042b3a5584917514a0a6117e45789`. A prancha de cinco estágios em `sgd-maker-md08-graphics-fix-comparison.png` tem SHA-256 `644119cb0a0745ae511faaa5922fd3752e5894a9d0fd24c525aa22cc5d3b2745`, vinculada ao SHA do ChipSet original. RPG_RT Test Play ficou preto; esta prancha demonstra a pipeline de origem e a captura BlastEm, mas não a comparação RPG_RT equivalente. Gameplay MP4 ainda não foi refeito para este hash. Estado `IN_PROGRESS`, sem PASS amplo.

## Referência RPG_RT recuperada — 2026-12-21

Com o Test Play padrão no clone QA isolado, RPG_RT.exe abriu Map0002; captura 644×484, SHA-256 `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`. A prancha de cinco estágios e comparação lado a lado é 1800×1780, SHA-256 `6eb7a48c51f2d44bbfd22f20c2fc0a03c1d44be57162dba6c255b09fa0c50a89`. O quadro anterior de “captura preta” refere-se à tentativa com o argumento adicional `Window`; a execução padrão funcionou. A diferença entre runtimes é visível e impede alegar paridade.

## Remapeamento E/F confirmado visualmente — 2026-12-21

A referência `RPG_RT.exe TestPlay` agora abriu no clone QA. A comparação mostrou a ordem correta dos índices estáticos: E 0–95 em cols 12–17, depois 96–143 em cols 18–23; F 0–47 em cols 18–23, rows 8–15, depois 48–143 em cols 24–29; tiles C1–C3 nas cols 3–5, com frames nas rows 4–7. Código ajustado e testes cobrem todos os 288 índices estáticos, os 12 D e os 3 C.

ROM de 262144 bytes SHA-256 `3bb02ce5c88226b30e64985367ff737941e05659d0f1023ad8a3f7f9123fac33`, reproduzida em duas builds limpas com `QA_AUTODEMO=0`. Captura BlastEm SHA `74edc06eafabbeea5e58b91c21ccda563f5570358d270a245e28fb786a7f44ce`; captura RPG_RT SHA `0ed95662c3957d3300acc54cb796c58df51e27cf1b4c0d8a005ea220d8ac7988`; prancha SHA `0d612b2de00bb3149eeef7795471f46fdcf5f81c90494e11ecaf350e3e02f0cb`. A composição principal está mais próxima; sprites/HUD, detalhes e animação temporal C/water não estão conciliados. Sem PASS amplo.
# Atualização suplementar — MD08.01-C mapa C animado — 2026-12-21

Map0002 (`Brian's House`, 20×15, ChipSet `Interior`) contém uma célula C2. A saída do exporter agora preserva 4 frames de C1–C3 em 48 tiles 8×8; o runtime usa 12 slots VRAM dedicados e muda o frame do bloco presente após 6 VBlanks. O teste focal verifica todos os quadrantes e os quatro frames de C1–C3.

Duas builds limpas `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics clean all QA_AUTODEMO=0`, com `--require-real-assets` e RTP local, produziram a ROM `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d` (262144 bytes), idêntica byte a byte. `EXTRA_FLAGS` vazio; sem `-DQA_AUTODEMO`. Orçamento de exploração: 278 tiles BG reservados (12 para C), 32.096 B VRAM, 1.152 B/frame de DMA estimados, `vram_fits=true`, `dma_fits=true`.

| Artefato local atual | Bytes | SHA-256 | Observação |
| --- | ---: | --- | --- |
| ROM `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `db902f614b718835e156b054c3fded8e741b6eda7d7cad924a61c0f7b883549d` | Build limpo reproduzível, assets reais |
| Exploração `sgd-maker-md08-graphics-fix-exploration.png` | 91717 | `3aa7a1c8ead226bba631ece63f6435ac5f32c96b3d43ea448f9cbe1a79a13a62` | BlastEm, frame C2 |
| Comparação `sgd-maker-md08-graphics-fix-comparison.png` | 482665 | `554a6d08bd943fe617fbb6684b28fa0c196c85161aead192c0c8bd7398d607ac` | Cinco estágios + RPG_RT vs BlastEm, ChipSet original `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` |
| Gameplay `sgd-maker-md08-graphics-fix-gameplay.mp4` | 105577 | `78df6ff9a4ca1056dd492d038d8fafb2df078ec4e33f1fc735aeaba55479812d` | 6 s H.264 800×600, faixa de áudio ausente; XGM2 não homologado nesta captura |
| Frame C A/B | 91717 / 91732 | `3aa7a1c8ead226bba631ece63f6435ac5f32c96b3d43ea448f9cbe1a79a13a62` / `8f107313c945faad772a684c13bd1b26115f168f9326bd43673290900b0777ba` | 120 ms; 333 pixels alterados na chama C2 |
| RPG_RT Test Play QA | 644×484 | `ca5a1a844808990dbfa5acbd014e36eb709d5ff10e5229c73e73dbc700557576` | Clone descartável, mesma Map0002 |

## Atualização MD08.01 — água A1/A2/B — 2026-12-21

### Teste de cobertura de padrões D e diagnóstico de lock

- O teste de autotile valida faixa para todos os padrões 0–49 e mantém expectativas explícitas para D46 (`[12,17,42,47]`), D47/48 (centro) e D49 (preview). `TMPDIR=/dev/shm cargo test --manifest-path integrations/md-map/Cargo.toml` passou com 11 testes unitários e 10 de integração. Não houve mudança na ROM nem nas capturas nesta revisão.
- PID 2842142 mantém o lock exclusivo `megadrive` para esta mesma meta/sessão (`md08-map-c-animation-20261221`). O holder abre `fcntl.flock(LOCK_EX)` e o segura até sinal de encerramento; não existe expiração automática. A revisão antiga no metadata é informativa e não causa nem perpetua o lock. O holder permanece ativo.

### Inventário de autotiles da Map0002

- O relatório `build/md06_budget_report.json` ganhou `map_autotile_usage`, lista ordenada das combinações de bloco D/padrão e suas células, calculada da LMU homologada. Execução real em `--require-real-assets` selecionou Map 2 Brian's House (20×15), ChipSet Interior: 187 células D, em bloco 0=37, 1=103, 4=6, 10=41; 32 combinações distintas; água=0.
- Nenhum gráfico/runtime/ROM mudou neste passo. A distribuição aponta as variantes reais cobertas e confirma que outros blocos/IDs ainda não têm evidência visual na cena canônica.
- `map_autotile_usage` agora inclui as coordenadas de todas as células. A prancha suplementar `sgd-maker-md08-graphics-fix-autotiles.png` põe o padrão recortado do ChipSet lado a lado com os quatro tiles usados pela nametable compilada na coordenada de exemplo. O script reconstitui o caminho da folha de 48×64 e lê o header gerado; 32 combinações/187 usos deram 8192 pixels coincidentes após BGR9. Header SHA-256 `d64eeb371adee900bdbedbac068d089f013f35831c549f0314a08d1c12913809`; imagem 1584×1360, 117873 B, SHA-256 `7c48aec852a7a1fb8084e7a452255ce73cd3e23feb43d9f5639d738188db9e33`.
- Limite: essa igualdade atesta recorte, quantização, flips e referência do mapa compilado para padrões presentes; não mede output físico do VDP nem cobre padrões ausentes/água.
- Drive: prancha publicada uma vez na pasta plana no ID `1Y0PKOPCseo6d2RykcfvKWRGt5Z8tQSqL`; parent `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`, readback 117873 B e SHA-256 iguais ao local.

- Build manual atualizado com `make -C experiments/md08-real-rtp-graphics assets` e `make -C experiments/md08-real-rtp-graphics build QA_AUTODEMO=0`, usando `--require-real-assets`, fixture QA e RTP local; `EXTRA_FLAGS` vazio, sem `-DQA_AUTODEMO`. ROM: 262144 bytes, SHA-256 `5943ec081db58d54db78db6935dcfcbc6804bfce659502b552ea337f48dbb995`. O SHA permaneceu igual à rodada limpa reproduzível anterior porque Map0002 não contém tiles de água e a nova composição de água não adiciona dados a esta cena.
- `build/md06_budget_report.json`: Map 2 `Brian's House`, `map_tile_count=266`, `map_water_animation_cells=0`. Esse zero é um gate visual explícito: a ROM atual não serve para afirmar água animada observável em BlastEm.
- `map_storage_budget` (abstração reutilizada de `md-map`): 266 tiles únicos, 1.721 tiles brutos; 8.512 B de tiles + 8.192 B das duas nametables = 16.704 B VRAM map-only (sem sprites); 13.612 B de dados de mapa na ROM; 300 B de colisão + 256 B de estado = 556 B RAM; 256 B DMA estimados por passo de scroll. O modelo marca VRAM/RAM/DMA como fit. A cena completa reporta 32.096 B VRAM, 1.152 B/frame de DMA estimados e 278 BG tiles, dentro dos limites modelados.
- Camadas: 11 quadrantes 8×8 superiores de prioridade alta e 680 quadrantes transparentes; a cena canônica usa 187 células de autotile D, uma C2 e zero água. D46 foi corrigido para as quatro bordas exteriores (D47/48 centro, D49 preview); Map0002 não tem ID46, então essa ROM não visualiza a correção.
- Evidência de scroll: captura composta `sgd-maker-md08-graphics-fix-scrolling.png`, 1320×620, SHA-256 `506dec0c047438cb61ae4106eab3a4d37f66007f18352beea6bcd28f843686b5`; comparação do mapa inicial e do limite sul após input Down na ROM atual. O código de movimentação não foi alterado.
- O `md06_compile` lê LCF via `lcf2xml`: use `LD_LIBRARY_PATH=/home/joaofagner/.local/lib` para resolver `liblcf.so.0`; use `TMPDIR=/dev/shm` para evitar `EDQUOT` em temporários de Rust/C.
- `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets -- -D warnings` passaram. `cargo test --workspace` passou com `TMPDIR=/dev/shm`; sem isso, um teste do MCP falhou ao criar fixture temporária por `EDQUOT`. Testes focais: md-map 20 e md-assets 26 passaram.
- Capturas renovadas para o ROM acima: exploração BlastEm 640×480, SHA-256 `ef6a698b51104454a5708b1aba58383ddefd1618487c3b8f99202156c585fd12`; prancha de cinco estágios/comparação 2000×1670, SHA-256 `bf40e893ea151264e073114e8df249b2bda649e9a5a53ceb44019edab16e5324`. O painel RPG_RT vem da cópia QA da mesma Map0002 (SHA da captura `3d7f60d5d0a9cc6819221c037ded6b9d5397c43f1547cbdcead3adad4b2a908a`). A prancha confirma assets reais na captura atual e segue mostrando diferenças de escala/HUD/sprites, sem declarar paridade.
- Gameplay renovado da ROM atual: `sgd-maker-md08-graphics-fix-gameplay.mp4`, 6 s H.264 800×600, 12608 bytes, SHA-256 `5d317c919af1f83ee625133c1ac97950fd143b9c1a05a8410ab26eb43ee9e781`. O clipe não tem faixa de áudio; XGM2 audível segue pendente. Nenhuma imagem contém uma cena com água; o gate A1/A2/B visual continua aberto.
- MD08.01 continua `IN_PROGRESS`. A montagem/frames tem cobertura de código e testes; precisa de cena pequena homologada com água para homologação temporal visual. As imagens atuais continuam registrando a Map0002 canônica e as diferenças já anotadas, sem alegar paridade.

A diferença temporal é localizada no fogo. A prancha comparativa ainda mostra diferenças de escala/câmera, sprites, HUD e detalhes; não se afirma paridade. A captura de áudio não observou saída audível do BlastEm, portanto o requisito XGM2 real continua pendente. Os gates de autotiles D em cena real, substitutions, scroll, NPC/diálogo e camada superior também permanecem abertos; MD08.01/MD08 continuam `IN_PROGRESS`.

## Atualização MD08.01-C — 2026-12-21

### Raiz e correção

A tabela manual anterior atribuía subtiles errados a vários autotiles D. A correção compartilha a codificação de lados/cantos para montar quadrantes, alinhada à referência independente [`tile_rules.h`](https://github.com/depuschm/godot-lcf-editor/blob/main/extension/src/tile_rules.h), função `detail::ground()`. O inventário JSON agora registra `quadrants` da saída real do compilador. A ferramenta da prancha usa esses índices para reconstruir a imagem compilada contra a fonte e deixou de interpretar o código Rust.

### Rebuild e evidências

- Projeto: fixture QA descartável; Map0002 Brian's House, 20×15, ChipSet 3 Interior. 284 tiles compilados; 32 combinações D/187 células; água=0.
- Duas builds limpas (`make clean assets build`, `QA_AUTODEMO=0`, `EXTRA_FLAGS=` vazio): ambas ROM 262144 bytes, SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`.
- ChipSet original SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header compilado SHA-256 `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`.
- Atlas D: 1584×1360, 117916 bytes, SHA-256 `2e13c28acf6f879fe09e8dc8cba49bd0268a492f8a6835bb3aa871a6a7aaee5f`; correspondência BGR9 8192/8192 pixels.
- Captura BlastEm: 800×600, 91401 bytes, SHA-256 `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`.
- Prancha cinco estágios e comparação RPG_RT/BlastEm: 2000×1670, SHA-256 `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`.
- Testes: `cargo fmt --all -- --check`; `TMPDIR=/dev/shm cargo clippy --workspace --all-targets -- -D warnings`; `TMPDIR=/dev/shm cargo test --workspace`; `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics test` — passaram. Sem assets RTP/projeto LCF versionados.

A prancha mostra diferenças de renderização e não representa paridade integral. Map0002 não contém água nem todos os padrões D. Estado MD08.01 `IN_PROGRESS`; gameplay MP4 H.264 800×600, 6 s, SHA-256 `469c59c73deb78b94806ad6f760b6bcc3d20cd02e1318b908e027459256b3de5`, mostra input direcional e scroll da câmera; sem faixa de áudio. Água continua pendente.
- Gameplay atualizado pós-rebuild: H.264 800×600, 10 fps, 6 s, 425964 bytes, SHA-256 `469c59c73deb78b94806ad6f760b6bcc3d20cd02e1318b908e027459256b3de5`. A gravação mostra entrada direcional e scrolling da Map0002; foi capturada sem faixa de áudio e com o cursor oculto. Não serve como validação XGM2.

## PAL.01 baseline (2026-12-21)

- Ferramenta: `make -C experiments/md08-real-rtp-graphics palette-audit`.
- Fonte: Map0002 / ChipSet Interior, SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`; header do baseline SHA-256 `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`.
- D1/D2/D5/D11: 32 padrões, 187 células, 47.872 pixels opacos; 748 quadrantes usam banco 0. Reconstrução por tiles/atributos: 0 divergências. Roundtrip BGR9 cobre 512/512 códigos.
- Limite: evidência da composição compilada em assets/map header, não leitura direta de VRAM nem homologação de paleta dinâmica. PAL.01 não altera o algoritmo de produção.
- Detalhes: `docs/PAL01_PALETTE_AUDIT.md`; JSON e prancha `sgd-maker-md08-pal01-palette-audit.json` / `.png` após publicação.
- Google Drive (pasta `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`): prancha ID `1A37xz6iqjVp9J1rwk9EP9qgeKrnc-eZi`, JSON ID `17NW028fYCUaUDxLM4k0_gOO5QnALznDU`, relatório ID `1ygPvXehhsIdJ3mfBX_Venkx6mTuSuLEL`. Readback confirmou pais, tamanhos e SHA-256 dos três artefatos.

## Continuação MD08.01 — estado validado

- Teste compilador A1/A2/B publicado no commit `ae13e4ec9c67be8ae2919dca5f66e93a3e9a3908` em `feat/md08-real-rtp-graphics`; `git ls-remote` confirmou o mesmo head remoto.
- Map0002 continua a única cena real de produção nesta continuação; 20×15, 284 tiles, 11 tiles superiores prioritários, 680 células superiores transparentes, 0 água.
- A1/A2/B: teste de compilação unitário 1×1 in-memory verifica 3 frames e primeiro frame BG_B nos 4 quadrantes. `cargo test --manifest-path integrations/md-map/Cargo.toml` passou com 11 unitários + 10 integração. É evidência de compilação, não captura de água no runtime.
- ROM unchanged: 262144 bytes / SHA-256 `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`. Prancha atual `763e52361eca0f5c842299ed17d140f17f4cc25bf5510ff384ed5aa45a648eb6`; RPG_RT capture `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`. Nenhum deles foi regenerado nesta alteração focada só em teste.
- Estado: MD08.01 `IN_PROGRESS`. Água temporal e paridade visual permanecem sem comprovação.

## Orçamento / prioridade de camadas — atualização MD08.01

- Map0002, 284 tiles únicos, 11 tiles lógicos de layer superior 16×16 de alta prioridade, correspondentes a 44 quadrantes 8×8 no VDP; 680 quadrantes transparentes. O relatório JSON inclui os dois níveis da contagem.
- Budget: mapa 17.280 B VRAM; cena de exploração registrada anteriormente 32.096 B; 556 B RAM estimada; DMA/scroll estimado conforme relatório. `map_water_animation_cells=0`.
- Esta alteração verifica atributos compilados; não muda runtime nem comprova visualmente oclusão.
- `sgd-maker-md08-graphics-fix-budget-report.json` (Drive ID `176_Qt1lm-DdhkkEbp5Dm4VXAs_kp9SjH`), 22.456 bytes, SHA-256 `3b6078916c954b841efee408089d456f30b401fbddeabf297767dbb3c703ec04`; inclui 11 tiles prioritários 16×16 e 44 quadrantes BG_A prioritários 8×8.
# Incremento MD08.01 — inventário superior por quadrante

- Data: 2026-12-21. Mapa QA Map0002 `Brian's House`, 20×15; compilação de assets real com `--require-real-assets` passou.
- O JSON de orçamento inclui 130 células de layer superior com quatro referências VDP cada. Prioridade alta: 11 células fonte e 44 quadrantes de 8×8; quadrantes transparentes: 680; água: 0.
- Relatório: 121440 bytes; SHA-256 `61ff21faf2fbb19fda14ec64030c9e0f0b23ff37432b96129b7ac38c31fa1ad2`.
- Teste focal `map_upper_layer_usage_records_source_coords_and_four_vdp_quadrants`: passou. Nenhuma ROM foi gerada; runtime e resultado visual permanecem inalterados.
- Status de homologação: `IN_PROGRESS`; prioridade compilada rastreável não comprova prioridade física/paridade visual. Água não é demonstrável no mapa homologado atual.

## Atualização da prancha MD08.01

O gerador agora seleciona o BlastEm disponível por padrão e publica as dimensões reais das capturas. Prancha: 2000×1670, 919378 bytes, SHA-256 `1f3dc21f4e5649b17af27716586afed0920e390ad5fb994b089a0748913b1c64`. RPG_RT: 960×672, SHA `20089e6d5836c6f9154167c6ec7d2b05bc754872dab0e89f428ad23ab53a0209`; BlastEm: 800×600, SHA `2d7b75aa58107efaed49cd256bf4b05ba23b742db95e2293a621ea5dc5e90c03`. ROM: SHA `ff57930061ea860c5dac458c3b0d2d50fdaa95710339c716d108ebba71640089`. O incremento é de evidência e não altera runtime nem comprova paridade visual.

## Evidência complementar MD08.01 — água em Map0003 existente

Map0003 `World Map` (20×15) da fixture QA contém 175 células de água. Uma ROM experimental `QA_AUTODEMO=0`, spawn em (9,6), foi construída duas vezes e resultou em SHA-256 `40ab0732ae618e3e785c23e4c80e0b4a2941162ca2dd1731c7b565d18f50b052` (262144 bytes). BlastEm apresentou três estados de água em quinze capturas. Prancha `sgd-maker-md08-map3-water-cycle.png`: 1920×524, SHA-256 `1da346e852ff560df72fa15663f20420fcc86e1ba225bd57fc968d105a072d61`.

Relatório de orçamento Map0003: 5.600 B tiles + 8.192 B plane tables = 13.792 B VRAM; 15.600 B payload ROM; 556 B RAM; 256 B DMA estimado por scroll. Cabeçalho de compilação restaurado para Map0002 pelo alvo `make assets` padrão. RPG_RT TestPlay não criou uma janela visível no Xvfb desta rodada; comparação equivalente de água permanece pendente. Esta evidência não muda o status `IN_PROGRESS`.

## Correção do orçamento do Map Engine — 2026-12-21

O relatório atual foi regenerado a partir da Map0002 real com `--require-real-assets`: 282 tiles únicos, 17.216 B VRAM map-only, 14.152 B payload ROM, 28 B para o elemento nulo de água emitido pelo codegen e 0 B de atualização de água. SHA-256 do JSON atualizado: `3524ef60b2c1df57feaceb75eec4ff2afcca1f075ccd42262d691d9abfc61d1f`.

A amostra Map0003 registrada acima tem 175 entradas de água (4.900 B serializados), com 1.400 B de escrita no tilemap por atualização, além de 13.792 B VRAM e 15.600 B payload ROM. Essa carga ocorre a cada seis frames e não está misturada com o cálculo de DMA de scroll.

## Captura RPG_RT da Map0002 — 2026-12-21

Início LMT (10,6), mesma fixture QA: `sgd-maker-md08-graphics-fix-rpg-rt-map2-exploration.png` (644×484), SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`. Comparação com BlastEm no mesmo Map0002: `sgd-maker-md08-map-engine-comparison.png` (1680×820), SHA-256 `3589293bc9c82d78133e7022474cb583b9df480d983f6f5c213149ab0859d8ba`. Fontes: RPG_RT.lmt `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`, RPG_RT.ldb `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`, Map0002.lmu `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`. BlastEm ROM `c2179c6cf956cb5ff216f95572c7536c4826b30c2b47725492a268f131948331`. A prancha é diagnóstica: composição e escala ainda divergem.

Publicação na pasta plana `1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF`: captura RPG_RT ID `1aLvq_ldtcTDiZOZFJM_wjJTqZZEyoZMK`; prancha de exploração ID `1yr8bP9BswONbfaZCwNcRK9gQGosJ_1VI`.

## MD08.01 — rebuild reproduzível do HEAD 28871fa (2026-12-21)

A partir do commit `28871fa6dd05df0ea08dd003c5785cbbb36ba2c9`, duas extrações limpas independentes de `git archive HEAD` passaram por `make all QA_AUTODEMO=0`, com `--require-real-assets`, a fixture QA descartável marcada e o RTP instalado. `EXTRA_FLAGS` ficou vazio. As duas ROMs foram byte-idênticas: 262.144 bytes, SHA-256 `006d914239209925cc7dfbb5b60fdeb0160dd8f2505f0db7a805638b825de455`. O relatório Map0002 também foi idêntico nas duas saídas, SHA-256 `b06a107187f46e415f6dd75b85d9c9d6edd38d1917b522e8719c46da1f0ca8aa`.

A cena-base é Map0002 `Brian's House` (20×15, início 10,6, ChipSet Interior). A compilação encontrou 282 tiles, 11 tiles lógicos superiores prioritários (44 quadrantes VDP), 680 quadrantes superiores transparentes e zero células de água. `real_assets_required=true`.

A compilação estrita separada de Map0003 `World Map` (20×15, início 9,6) confirmou 175 células de água animada, 1.196 quadrantes superiores transparentes e zero quadrantes prioritários. Relatório JSON: SHA-256 `9b0c2ca08e60bfb2420e787f3482783d6a9586709b270e9e7244c39e7dd18276`.

Validações na mesma revisão: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (365 pass, 0 fail, 7 ignored); `cargo test --manifest-path integrations/md-map/Cargo.toml` (13 unitários + 10 integração); `make test` (battle layout e FSM ATB). Todas passaram.

A ROM candidata está guardada localmente em `/home/joaofagner/.cache/sgd-maker/md08-repro-28871fa-20261221/rom-map0002.bin`; manifesto e SHA-256SUMS acompanham o arquivo. Esta ROM não foi aberta no BlastEm nesta sessão e não tem captura equivalente atual do RPG_RT. Ela não substitui o demo canônico e não comprova paridade visual. MD08.01 permanece `IN_PROGRESS` até a comparação de runtime, composição e água equivalente.

## Captura PAL.02 v3 sob Xvfb — 2026-12-21

A ROM candidata `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5` (código `50f9611edeb377394edebed32b9e6c1a7510cbd3`, duas builds limpas iguais) foi executada no container QA `md08-blastem-xdo:local` sob Xvfb isolado. Captura 800×600 `pal02-v3-provenance-blastem.png`, SHA-256 `18e254865286b7ec79648c00ea599243cac380ccbe2b2885ed4dc9a0b8a8040c`. A prancha de cinco estágios, focalizada no D11 realmente usado pelo Map0002 e com preview PAL.02 no estágio 4, `md08-map-five-stage-pal02-v3.png`, SHA-256 `0324b401ad2d8e24797ec0feb1627dca84b07f2bd9e19aac1860029270e297ca`, liga ChipSet `Interior` SHA-256 `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b` à captura da mesma ROM.

RPG_RT Map0002 estável usado na prancha: SHA-256 `31cbccafcfd4eaaaa10b14810517372812e2c5aca536f1c85d26011bdf822d7e`. A organização visual e os tiles podem ser inspecionados; a comparação de quadros não é estritamente equivalente por diferença de grupo/HUD/escala. SDL usa áudio dummy, então não há comprovação auditiva de XGM2. A tarefa permanece `IN_PROGRESS`.

## PAL.02 multiasset — rebuild da revisão commitada a900c46 — 2026-12-21

A revisão `a900c46844656383ae7e522ad457869c440daaa3` foi extraída em `/dev/shm` a partir de `git archive HEAD`, preservando os artefatos QA não rastreados da worktree. Duas execuções independentes de `make clean` e `make all QA_AUTODEMO=0 MD08_SCENE_PALETTE_V2=1` concluíram com os assets reais obrigatórios (`--require-real-assets`) e o RTP instalado. Ambas produziram ROM de 262.144 bytes com SHA-256 `666dbf698be0988dd4612ff2c357094bc1c8f4107e64dc2da9ce15bfc4428cd5`; `EXTRA_FLAGS` ficou vazio e não houve `-DQA_AUTODEMO`.

O header gerado mede SHA-256 `7e6b958936fb7d2c8f9fa715c7ee8d73fc4707c1cef729276fc4d5688d979955`; relatório `md06_budget_report.json`, SHA-256 `ccaa41543b09b7074ab1226a10e73f61fda15b6993fbf982b69d0b6672d18d12`. O request exploração contém 759 tiles e distribui `[241,93,288,137]`; batalha contém 1.283 e distribui `[800,144,202,137]`, ambos sem diagnóstico. A distância ponderada é 1.705.727/3.119.340, respectivamente, na heurística RGB3/luminância BGR9.

A captura BlastEm e a prancha de cinco estágios existentes usam o mesmo SHA de ROM, portanto continuam vinculadas à saída byte-idêntica. Depois foi criada captura nova em host Xvfb `:177` + container BlastEm QA isolado: `pal02-v3-a900-xvfb.png` (800×600), SHA-256 `e6c49aab575e66f5f40989442e39b202bc8ab1dfe427f61ed9b7be951bcd9b77`. A imagem mostra a cena de exploração renderizada após dispensar o aviso de VSync. A prancha D11 mantém a ressalva de composição não equivalente a RPG_RT. O plano multiasset ainda não remapeia sprites, UI, backdrop ou monstros ativos e não representa melhoria visual desses recursos. Estado PAL.02/MD08: `IN_PROGRESS`.

O artefato canônico `sgd-maker-md08-graphics-fix-exploration.png` foi atualizado in-place no Drive (ID `1R8JK4BUIDcE8DNOelbRk4ukm428bKi6H`). O readback confirmou 104.723 bytes e SHA-256 idêntico ao PNG local `e6c49aab575e66f5f40989442e39b202bc8ab1dfe427f61ed9b7be951bcd9b77`.

Os registros desta revisão foram commitados em `a51c9b0896b744d17e15f3eb3ae7c50599187353` e publicados por SSH em `feat/md08-real-rtp-graphics`; `git ls-remote` confirmou o mesmo SHA no remoto.
