# MD08 — dados de build e homologação gráfica

**Data:** 2026-12-20
**Estado:** `IN_PROGRESS`
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`
**Base:** `feat/md07-audio-menus-sram@b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`
**Implementação:** `30dadc4319ea32bb46c9f7cc1d8e6450a745226f`
**HEAD local antes desta atualização documental:** `690001a`
**Remoto observado:** `origin/feat/md08-real-rtp-graphics@3b47d3b236328f44c7a44b154a3bb81d19deb82d` (push pendente)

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

Em duas cópias limpas e independentes, foram executados:

```text
make clean
make all QA_AUTODEMO=0
```

Ambas usaram o SGDK fixado em `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`. `EXTRA_FLAGS` ficou vazio; nenhum `-DQA_AUTODEMO` foi passado.

| Artefato | Resultado |
| --- | --- |
| ROM nas duas builds | 262144 bytes; SHA-256 `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380` |
| `cargo fmt --all -- --check` | passou |
| `cargo clippy --workspace --all-targets -- -D warnings` | passou |
| `cargo test --workspace` | passou; saída final sem falhas |
| `make test` | passou; layout 1×1, 3×2, 4×4, dimensões variadas/geometria inválida e FSM ATB com skill, item e salto de alvo morto |
| `git diff --check` | passou |

O relatório `experiments/md08-real-rtp-graphics/build/md06_budget_report.json` marca o orçamento estimado de batalha como dentro dos limites: 35 sprites ativos, máximo estimado de 8 por scanline/160 pixels, 54.720 bytes de VRAM e DMA de 7.040 bytes. Isso é uma estimativa do modelo de recursos, não uma amostragem física por scanline.

## Test Play e áudio/SRAM

BlastEm foi usado para exploração, batalha, menus e gameplay. O MP4 de 15 segundos foi capturado com saída Pulse real do BlastEm, não com driver mudo: RMS −23.5088 dB e pico −13.096 dB. O áudio XGM2 convertido aparece na captura; esses números provam sinal capturado, não uma avaliação subjetiva de qualidade musical.

A SRAM foi testada em sequência controlada: gravar slot 1, encerrar o emulador, reiniciar em cold boot e carregar o slot. Evidências locais: `/tmp/md08-sram-persistent-saved.png`, `/tmp/md08-sram-coldboot-load.png`, `/tmp/md08-sram-coldboot-loaded.png`. O backing file persistido tem 32768 bytes e SHA-256 `773eb76cd2c3e1231b2b811fb433657b2de737d5732e203c565a54afcd292e18`. O arquivo de SRAM e essas capturas auxiliares não são parte da publicação autorizada.

## Artefatos finais e hashes

Os seis artefatos binários/visuais abaixo ficam em `experiments/md08-real-rtp-graphics/out/captures/`. Tamanhos em bytes e SHA-256 identificam exatamente os arquivos locais.

| Nome | Bytes | SHA-256 |
| --- | ---: | --- |
| `sgd-maker-md08-graphics-fix-demo.bin` | 262144 | `3e7952874b47c4ce9534c1a745cd7a71a15633584a50190d1a2f614e7d331380` |
| `sgd-maker-md08-graphics-fix-gameplay.mp4` | 827495 | `b592295879a9e102c7410c0c49f5c562b36da3f3b7411ad3fc79cf58e699a056` |
| `sgd-maker-md08-graphics-fix-exploration.png` | 8443 | `36bb4bf41400d11c53d04433a9e391dd22549c202aca538ad08c7de525743a1f` |
| `sgd-maker-md08-graphics-fix-battle.png` | 19605 | `20aa05d4331bb63b3e265d8e329e71d07c1a88dfa88195acae2e13872847c982` |
| `sgd-maker-md08-graphics-fix-menu.png` | 6370 | `728ff8df498230d8acc1ee08cce74b21371605507c3ed147415e3d4df41809ba` |
| `sgd-maker-md08-graphics-fix-comparison.png` | 436975 | `a130d95429ce3cf4a919cd5c64bf567cbc2cb0b0785b9c723bcecbb411afda08` |

## Gates que continuam abertos

- 3×2, quatro heróis contra múltiplos inimigos, mixed assets por entidade, animações simultâneas e mudanças reais de formação estão cobertos apenas parcialmente ou por testes sintéticos. A execução com dados reais é 1×3. O runtime ainda não demonstra a matriz dinâmica completa pedida em MD08.07.
- Camadas de armas/efeitos e deslocamentos completos por animação não foram homologados como execução simultânea por entidade. A posição do cursor e o avanço básico de ataque têm cobertura; a semântica total de formação especial do projeto também não está demonstrada.
- Ainda não há medição de sprites por scanline diretamente capturada no VDP/emulador, nem execução de diálogo/NPC neste ciclo. Uma tentativa de navegação a NPC não gerou evidência utilizável.
- Não declarar `PASS` para MD08.00-A, MD08.02, MD08.05 ou MD08.07. Os resultados acima registram implementações e provas parciais, não fechamento da homologação total.

## Publicação e Git

As saídas autorizadas são os seis artefatos da tabela, este build-info e `latest-checkpoint-md08-gfx.md`, na pasta plana `Meu Drive / antigravity / sgdmaker`. Os oito IDs existentes foram atualizados in-place; o primeiro readback de bytes/tamanhos/SHA-256 conferiu. Os dois documentos receberam atualização posterior e serão regravados após o commit documental final. Sem subpastas, RTP ou SRAM na publicação. `git push origin feat/md08-real-rtp-graphics` foi tentado e falhou com exit 128: `fatal: could not read Username for 'https://github.com': No such device or address`. O remoto permanece em `3b47d3b`; não houve CI remota.
