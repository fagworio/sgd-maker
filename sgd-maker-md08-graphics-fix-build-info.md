# MD08 — dados de build e homologação gráfica

**Data:** 2026-12-21
**Estado:** `IN_PROGRESS`
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`
**Base:** `feat/md07-audio-menus-sram@b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`
**Commit de implementação atual:** `304263ae85a18bd4be1357bd10fc63ed427c74ba` (`fix(md08): show selected battle targets`)

## Retomada canônica — 2026-12-21

Esta seção e a tabela de hashes abaixo descrevem a candidata atual e substituem os hashes de ROM/capturas anteriores mantidos no histórico deste documento.

- O Project Core read-only e a IR 1.2 agora transportam a ordem de `System.party`. O compilador seleciona somente esses membros como party de batalha, mantém a tabela completa de atores para referências do Event VM e associa o índice da pose ao slot da party. A fixture QA real declara `System.party=[1]`; o banco contém dois atores, mas a batalha usa um herói contra a tropa 0002 de três membros (Horse + dois Mantis). Não se forçou uma party maior que a do projeto.
- Duas cópias limpas independentes, compiladas com `QA_AUTODEMO=0`, `--require-real-assets`, a fixture QA R03 e RTP instalado, produziram ROMs byte idênticas de 262144 bytes: SHA-256 `94e8b403b2c08127d4f9b0e3e65842474dc25c1e97fa82a8668944263a9f548f`. `EXTRA_FLAGS` ficou vazio; não foi usado `-DQA_AUTODEMO`.
- Passaram `cargo fmt --all -- --check`, formato do workspace `md-assets`, Clippy all-targets do workspace raiz e `md-assets`, testes Rust do workspace (365 aprovados, 7 ignorados), testes de `md-assets` (16 aprovados), `make test` (layout 1v1/3v2/4v4 e FSM ATB) e `git diff --check`.
- A branch `feat/md08-real-rtp-graphics` foi enviada via SSH; o readback final de `git ls-remote` confirmou a revisão que contém esta implementação e documentação.
- A captura atual do BlastEm foi refeita ao vivo na ROM identificada: após A, a FSM entrou em seleção de alvo, a tela mostrou `Choose enemy target`/`Mantis`/`ENEMY` e o marcador ficou acima do Mantis. A prancha atual (`0ce11028…`) conserva os cinco estágios de conversão e mostra esse estado no estágio 5; a comparação inferior mantém Battle Test em estado de comandos. O par confirma lados e orientação; fundo e composição da UI ainda divergem. Os hashes completos constam na tabela de artefatos.
- O MP4 atual (`e34c8ddf…`, 416751 bytes) foi capturado por 15 s desta ROM com H.264 640×448 e AAC stereo 48 kHz a partir do monitor de saída PipeWire/Pulse real: RMS −23,6 dB e pico −13,8 dB. O trecho contém a interface de seleção e um turno de inimigo (`Mantis hits Brian 19`); não registra uma ação manual do herói nem atesta qualidade subjetiva integral do XGM2.
- O commit `304263ae85a18bd4be1357bd10fc63ed427c74ba` corrige mensagens ao entrar/sair da seleção de alvo, mostra o nome do alvo e destaca aliados selecionados. `make test` passou após a mudança; as duas builds limpas do parágrafo anterior são idênticas.
- Os oito artefatos desta revisão foram atualizados in-place nos IDs existentes de `Meu Drive / antigravity / sgdmaker`. O readback de metadados confirmou tamanhos e SHA-256 iguais aos arquivos locais; a listagem confirmou os oito nomes canônicos diretamente na pasta, sem duplicatas.
- Os dados reais confirmam a orientação inimigos à esquerda / herói à direita. A matriz 3×2, quatro heróis contra múltiplos inimigos, formações especiais, animações/efeitos simultâneos e assets mistos continuam cobertos apenas em parte ou por testes sintéticos. Diálogo/NPC, SRAM cold boot e leitura física de sprites por scanline seguem sem evidência. A prancha atual contém proveniência em cinco estágios e par visual atual `RPG_RT.exe`/BlastEm para 1×3; o par confirma posição/orientação, mas não equivalência total da UI, do fundo ou dos pixels.
- MD08 permanece `IN_PROGRESS`. Não declarar `PASS` para MD08.00-A, MD08.02, MD08.05 ou MD08.07.

## Causa raiz e dados de entrada

A auditoria de `21e88c5` (MD06) e `b604809` (MD07) localizou a causa dos placeholders: o compilador não passava as raízes semânticas do projeto/RTP e continha recursos geométricos/entidades fixos; esse caminho podia ocultar a ausência de imagens reais. O modo `--require-real-assets` agora exige raízes e referências válidas, rejeita recursos faltantes ou inválidos e não substitui erro por placeholder. Detalhes e casos negativos estão em [docs/MD08_GRAPHICS_RCA.md](docs/MD08_GRAPHICS_RCA.md).

O inventário [docs/MD08_ASSET_INVENTORY.md](docs/MD08_ASSET_INVENTORY.md) registra caminho, origem, dimensão, formato, SHA-256, transparência e cores para as 12 categorias solicitadas. As fontes foram a `SGD Maker QA Fixture` descartável e o RTP instalado do RPG Maker 2003. `Battle2` não existe nessas duas raízes. O resolver respeita projeto > RTP; `.xyz` (XYZ1/zlib), PNG e BMP têm decodificação real coberta por testes.

## Implementação entregue nesta revisão

- Project Core expõe projeções tipadas read-only dos membros de tropa (`enemy_id`, X/Y e `invisible`) e `battler_index` de poses; `md-ir` preserva esses campos e rejeita conteúdo malformado. `md-assets` consome essa IR, sem parser LCF/XML paralelo.
- A conversão usa tiles de ChipSet 16×16 em blocos 8×8, sprites CharSet 24×32 (3×4, column-major), BattleCharSet 48×48, Monster, Backdrop 320×160 e System/System2. A cena usa quatro paletas BGR9 e troca recursos de VRAM entre exploração e batalha.
- O runtime existente mantém Event VM, FSM ATB, menus, XGM2 e SRAM. Na batalha, a tropa fica à esquerda e o grupo à direita; o renderer espelha horizontalmente conforme orientação e posiciona/reorganiza sprites usando suas dimensões. A UI tem janelas de inimigos, status, comandos e mensagens, barras HP/MP/ATB, estado e cursor System/System2. Não foi introduzida barra LIMIT.
- A exportação estrita da tropa QA 0002 encontrou um ator e três membros, com dois assets Monster reais. O Battle Test comparativo usa Brian nível 1, tropa 0002 e Grassland tanto em `RPG_RT.exe` quanto em BlastEm. A captura RPG_RT está em `experiments/md08-real-rtp-graphics/out/captures/md08-rpg-rt-battle-test.png` e a comparação rotulada está na prancha final.
- A prancha obrigatória tem os cinco estágios asset original → região extraída → quantização BGR9 → preview reconstruído de tiles 8×8 → captura BlastEm. A evidência do asset original fica vinculada ao SHA-256 `08b5b47d555e01b0d80394e8dae2ba1fb727128192fabbe309daaa12b53cba8f`.

## Builds e verificações

Em duas cópias limpas e independentes da árvore de fonte, apontadas para a mesma fixture QA R03 e o RTP instalado, foram executados:

```text
make all QA_AUTODEMO=0
```

Ambas usaram o SGDK fixado em `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`. `EXTRA_FLAGS` ficou vazio; nenhum `-DQA_AUTODEMO` foi passado.

| Artefato | Resultado |
| --- | --- |
| ROM nas duas builds limpas atuais | 262144 bytes; SHA-256 `94e8b403b2c08127d4f9b0e3e65842474dc25c1e97fa82a8668944263a9f548f` |
| `cargo fmt --all -- --check` | passou |
| `cargo clippy --workspace --all-targets -- -D warnings` | passou |
| `cargo test --workspace` | passou; saída final sem falhas |
| `make test` | passou; layout 1×1, 3×2, 4×4, dimensões variadas/geometria inválida e FSM ATB com skill, item e salto de alvo morto |
| `git diff --check` | passou |

O relatório `experiments/md08-real-rtp-graphics/build/md06_budget_report.json` marca o orçamento estimado de batalha como dentro dos limites: 35 sprites ativos, máximo estimado de 11 por scanline/280 pixels, 54.720 bytes de VRAM e DMA de 7.040 bytes. Isso é uma estimativa do modelo de recursos, não uma amostragem física por scanline.

## Test Play e áudio/SRAM

BlastEm foi usado para exploração, batalha, menus e gameplay. O MP4 atual de 15 segundos foi capturado com monitor Pulse/PipeWire real do BlastEm, não com driver mudo: RMS −23,6 dB e pico −13,8 dB. O áudio aparece na captura; esses números provam sinal capturado, não uma avaliação subjetiva de qualidade musical.

O cold boot da candidata MD08 permanece sem PASS: o readback observado anteriormente exibiu slots vazios e o arquivo SRAM observado não mudou. Os arquivos temporários/capturas antigas não ligam shutdown, flush, ROM e leitura ao mesmo estado. Nenhum artefato SRAM é parte da publicação autorizada.

## Artefatos finais e hashes

Os seis artefatos binários/visuais abaixo ficam em `experiments/md08-real-rtp-graphics/out/captures/`. Tamanhos em bytes e SHA-256 identificam exatamente os arquivos locais.

| Nome | Bytes | SHA-256 |
| --- | ---: | --- |
| `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `94e8b403b2c08127d4f9b0e3e65842474dc25c1e97fa82a8668944263a9f548f` |
| `sgd-maker-md08-graphics-fix-gameplay.mp4` | 416751 | `e34c8ddfc9e48f2ea3465e037c7bc2f0d023a66c8f7b686bdc9c66526ddc7ff5` |
| `sgd-maker-md08-graphics-fix-exploration.png` | 8443 | `36bb4bf41400d11c53d04433a9e391dd22549c202aca538ad08c7de525743a1f` |
| `sgd-maker-md08-graphics-fix-battle.png` | 99408 | `60c68c4577c2d8236734550d5263cebd867106ef8852e8bb8943d9de68870ab4` |
| `sgd-maker-md08-graphics-fix-menu.png` | 6370 | `728ff8df498230d8acc1ee08cce74b21371605507c3ed147415e3d4df41809ba` |
| `sgd-maker-md08-graphics-fix-comparison.png` | 1316897 | `0ce110282528dae7faee11b8bfeba79da0b52a58dd42a5cd3ba27b862a2293a3` |

## Gates que continuam abertos

- 3×2, quatro heróis contra múltiplos inimigos, mixed assets por entidade, animações simultâneas e mudanças reais de formação estão cobertos apenas parcialmente ou por testes sintéticos. A execução com dados reais é 1×3. O runtime ainda não demonstra a matriz dinâmica completa pedida em MD08.07.
- Camadas de armas/efeitos e deslocamentos completos por animação não foram homologados como execução simultânea por entidade. A posição do cursor e o avanço básico de ataque têm cobertura; a semântica total de formação especial do projeto também não está demonstrada.
- Ainda não há medição de sprites por scanline diretamente capturada no VDP/emulador, nem execução de diálogo/NPC neste ciclo. Uma tentativa de navegação a NPC não gerou evidência utilizável.
- Não declarar `PASS` para MD08.00-A, MD08.02, MD08.05 ou MD08.07. Os resultados acima registram implementações e provas parciais, não fechamento da homologação total.

## Publicação e Git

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
