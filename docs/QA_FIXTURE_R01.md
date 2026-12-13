# R01 — Fixture descartável e homologação manual

**Estado R01-QA-FINAL: PASS (2026-12-13).** As páginas do evento `Auto Process` foram verificadas em Test Play para os valores 0, 1 e 2; a matriz finita registra quatro movimentos observados; e o Battle Test `Grassland 1` chegou à vitória usando o executável instalado pela Steam sob Wine 10.0 do sistema. Isso não declara passabilidade integral. A mesma aba `Troops` ainda reproduz uma violação de acesso sob Proton Experimental 11.0-100; a diferença aponta para uma interação do runtime, mas a causa raiz não foi provada. Quatro conjuntos protegidos coincidem integralmente com os manifestos de preflight. A causa da diferença entre F9 em ALEX e no World Map também não foi isolada: `EV0002` forneceu o caminho nativo para testar as variáveis sem alterar `Auto Process`. Xephyr é uma janela aninhada, não uma fronteira de isolamento absoluta; pode acompanhar com ponteiro/foco a janela no desktop principal.

**Caminho local:** `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture`

Esta fixture foi preparada pelo SGD Maker a partir de uma cópia do projeto
`ArcheiaPictureTutorial` que acompanha a instalação Steam do RPG Maker 2003. O Sample
original não foi alterado. A cópia tem três mapas com camadas e tiles do Sample,
banco de dados, assets/runtime locais e título `SGD Maker QA Fixture`. Os mapas têm
20×15 tiles. O LMT registra o início em `Brian's House` (mapa 2), posição (10,6).

O mapa 1 (`Basement`) contém os NPCs existentes `Inti` (evento 9, posição 10,4) e
`Lenne` (evento 10, posição 9,8), além do evento 11 `Guardião QA` (posição 11,4,
gráfico `People2`). O evento novo foi derivado de `Inti`; sua primeira fala foi
substituída por `Olá, viajante!`, e as demais falas da página copiada continuam em
inglês. O evento 11 tem uma página sem condição de switch. No mapa 2, `ALEX` (evento
11) tem duas páginas; a segunda depende da variável 100 (`EVENT_TRIGGER`) igual a 1.
O evento `Auto Process` (evento 11 do mapa 3) também tem duas páginas, condicionadas
à variável 100 ser pelo menos 1 ou 2. O evento `ALEX` contém comandos de controle de
switches e variáveis do Sample; os switches do banco não têm nomes preenchidos.

Essas informações foram lidas com o MCP `sgd-maker` apontado explicitamente para a
fixture. A leitura confirmou snapshot consistente e os dados LCF descritos acima.
Ela não comprova que o personagem consegue percorrer o terreno nem que todos os
eventos funcionam visualmente no RPG Maker. O Test Play da alteração R03 descrito
adiante comprova somente o caminho até o diálogo de Inti e sua continuidade.

Não é necessário criar outra fixture de referência. Os recursos e executáveis ficam
somente no diretório local; nada deles deve ser copiado para o repositório. A fixture-
base ainda preserva o título de origem `Picture Tutorial`. Na validação de 2026-12-12,
o editor foi aberto numa cópia operacional separada e salvou nela o título-raiz
`SGD Maker QA Fixture` e o nó ativo `Brian's House`; essa normalização ficou isolada
na cópia.

O projeto `SegaMegaDriveMaker` aberto no editor é dado do usuário e não foi usado como
fixture. A validação gráfica usou somente o clone separado
`~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`;
não abra a fixture-base para edição e não copie recursos RTP ou executáveis para o Git.

## Abertura e homologação no RPG Maker 2003

1. Abra `SGD Maker QA Fixture.r3proj` no diretório indicado. Confirme a árvore importada
   (`Basement`, `Brian's House`, `World Map`), as dimensões 20×15 e o título da janela.
2. Confira o início do jogador em `Brian's House`, mapa 2, posição (10,6). Registre o
   que o editor mostra para tiles, chipset e assets carregados.
3. No `Basement`, confira os eventos `Inti`, `Lenne` e `Guardião QA`. Teste a interação
   com Guardião na posição (11,4) e registre todas as falas: além do cumprimento em
   português, o evento ainda conserva as falas copiadas de `Inti`.
4. No editor, confira as duas páginas do evento `ALEX` no mapa 2 e do `Auto Process`
   no mapa 3. Compare as condições reais com a variável 100 (`EVENT_TRIGGER`) e
   observe os comandos de switch/variável sem atribuir nomes aos switches que estão
   sem nome no banco.
5. Execute `Test Play` e anote movimento, colisões, interação, diálogos, alterações de
   switch/variável e transferências que realmente ocorrerem. Não presuma uma rota,
   bloqueio ou mudança de página antes de observá-los no jogo.
6. Se quiser cobrir a checklist opcional de batalha, use inimigos/habilidades já
   existentes na base local. Registre eventual limitação do RTP sem copiar recursos
   para o repositório.

## Verificação e hashes

1. Salve, feche e reabra a fixture no RPG Maker. Use os passos anteriores para registrar
   o comportamento observado; este roteiro não declara previamente que o caminho é
   navegável nem que uma página do `Guardião QA` depende de switch.
2. Antes da inspeção CLI, salve um manifesto local dos arquivos de projeto. No terminal,
   defina `FIXTURE` para a pasta descartável e execute:

   ```sh
   find "$FIXTURE" -maxdepth 1 -type f \
     \( -iname 'RPG_RT.ldb' -o -iname 'RPG_RT.lmt' -o -iname 'RPG_RT.ini' -o -iname 'Map*.lmu' \) \
     -print0 | sort -z | xargs -0 -r sha256sum
   ```

3. Execute `cargo run -p sgd-maker -- inspect "$FIXTURE" --json` e audite todos os
   LCFs da raiz:

   ```sh
   find "$FIXTURE" -maxdepth 1 -type f \
     \( -iname 'RPG_RT.ldb' -o -iname 'RPG_RT.lmt' -o -iname 'Map*.lmu' \) \
     -print0 | while IFS= read -r -d '' file; do
       cargo run -p sgd-maker -- audit-lcf "$file" --json
     done
   ```

   Compare IDs, dimensões, posições, páginas e texto com o editor. Repita o manifesto
   de hashes; os arquivos devem permanecer iguais.
4. Mantenha o projeto, screenshots, manifesto e RTP local fora do Git. Registre somente
   os nomes de arquivo, hashes, resultados observados e limitações no DEVLOG.

## Estado da evidência técnica

Além do LMU sintético dos testes Rust, existe um projeto local completo derivado do
Sample Steam. `project_inspect`, `map_read`, `event_read`, `switch_list` e
`variable_list` foram chamados pelo MCP configurado para a raiz da fixture. O snapshot
foi consistente; `inspect` e `audit-lcf` terminaram sem diagnósticos; os hashes antes
e depois das leituras coincidiram. Uma cópia temporária de `Map0001.lmu` também foi
relida pelo `lcf2xml` 0.8.1 e contém o NPC e a fala de boas-vindas. Essa evidência
comprova estrutura LCF e leitura semântica, não passabilidade.

Em 2026-12-12, o clone operacional separado abriu, salvou, fechou e reabriu sem
mensagem de corrupção. O editor normalizou somente `RPG_RT.lmt` (335 bytes,
`de8783a1…b8d9bc` → 339 bytes, `245b5f91…c60ee5`) e o nome do descriptor de
`SGD Maker QA Fixture.r3proj` para `SGD_Maker_QA_Fixture.r3proj`; o conteúdo do
descriptor manteve o hash `d17b7bf3…d102f7`. O readback `lcf2xml` 0.8.1 mostrou que
o LMT mudou o nome do nó-raiz de `Picture Tutorial` para `SGD Maker QA Fixture` e o
nó ativo de 1 para 2 (`Brian's House`); o ponto inicial continuou no mapa 2. Os LMUs
e o LDB não mudaram.

O Test Play inicialmente falhou com `Cannot open System2C file` porque o prefixo
Proton não tinha o drive `S:` referenciado pelo INI do RTP. Um mapeamento simbólico
temporário para a biblioteca Steam permitiu iniciar o jogo; ele foi removido depois
que o Test Play e o editor fecharam. Na execução funcional, o personagem moveu-se
um tile no mapa 2 e acionou ALEX: o diálogo foi exibido, a lista de quatro escolhas
abriu e a escolha `Select a Hero` retornou `That hero does not exist.`; a pergunta
seguinte retornou ao menu do evento. Isso prova a interação observada, não a execução
de todas as opções nem de outros mapas.

O MCP read-only do clone retornou `project_id=sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`,
revisão final `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`,
`snapshot_consistent=true`, `project_validate.status=ok`, sem diagnósticos e com cinco
auditorias LCF `ok`. O catálogo continha 14 ferramentas, sem capacidade de escrita.
As condições retornadas para a página 2 de ALEX (variável 100 igual a 1) e as duas
páginas de `Auto Process` (variável 100 maior ou igual a 1 e 2) coincidiram com o
registro semântico; a segunda página de ALEX e `Auto Process` não foram verificadas
visualmente no editor/Test Play.

Os manifestos finais confirmaram 47/47 hashes da fixture-base, 48/48 da raiz
transacional R03 e 7/7 do projeto original, todos iguais ao preflight. O clone
operacional manteve 47 arquivos e não continha links simbólicos; só teve as duas
normalizações locais descritas acima. Na continuação R01 de 2026-12-12, Test Play
mostrou a transferência de Brian's House para Basement, o diálogo original de Inti,
as falas de Lenne e o diálogo de Guardião QA. O último exibiu `Olá, viajante!` e
depois as linhas preservadas de Inti. A passagem de volta, ALEX página 2 e as páginas
do `Auto Process` não foram confirmadas visualmente.

O movimento livre confirmado foi um passo Down de `(10,6)` para `(10,7)` em Brian's
House. No Basement, após mover Down pelo corredor inferior a partir da aproximação de
Lenne, outro Down no limite visível não mudou a posição. A coordenada final do jogador
não foi registrada; portanto isso é somente uma observação pontual, não um mapa de
passabilidade nem uma colisão atribuída a um tile específico. Os eventos Interativos
Inti, Lenne e Guardião QA têm uma página sem condição e comandos de diálogo; não houve
comando de switch/variável nesses registros. Naquela etapa, a batalha ainda não havia sido executada.

Um processo MCP novo foi iniciado sem `--write-root`, apontado somente ao clone. O
catálogo tinha 14 ferramentas sem operações de escrita; `project_refresh` retornou
`revision_changed=false`, `project_inspect` confirmou `snapshot_consistent=true`, e
`project_validate` retornou `ok` com cinco auditorias LCF `ok` e diagnósticos vazios.
Após fechar o jogo/editor e remover o mapeamento temporário `S:`, manifestos novos
confirmaram fixture-base 47/47, clone operacional 47/47 contra o manifesto pós-editor,
raiz R03 48/48 e projeto original 7/7, sem diferenças nem symlinks. As capturas e
manifestos continuam fora do Git em
`~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/`, incluindo
`mcp-final-recheck.json`, `r01-final-continuation-manifests.json` e
`r01-final-continuation-result.json` (resumo dos casos observados e hashes das capturas).

Separadamente, a operação R03 de uma linha de diálogo foi conferida no editor e em
Test Play; após o Undo oficial, um segundo Test Play mostrou a fala original
restaurada. H03–H07 passaram para esse caso delimitado. As respectivas capturas
continuam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.

A limitação histórica da ativação CUA/Wayland foi resolvida para QA por meio do display Xephyr descrito abaixo; os resultados posteriores substituem as pendências gráficas daquele parágrafo.


## Ambiente Xephyr e continuação da verificação — 2026-12-13

- Xephyr `:100`, 1280×900, `-nolisten tcp`, autenticação Xauthority privada e Openbox no mesmo display. O RPG Maker e o Test Play rodaram via Steam/Proton contra o clone operacional `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`. As capturas e manifestos ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/`.
- **ALEX página 2 — PASS observado:** em um Test Play descartável, `EVENT_TRIGGER`/variável 100 foi alterada para 1 pelo F9. O jogador caminhou de `(10,6)` para a posição do evento `(10,5)`; a página 2 ficou ativa sem gráfico, conforme a condição lida (`variable 100 = 1`). A mudança existiu somente no runtime e não foi salva no projeto. Captura: `alex-approach.png`.
- **Transferência de retorno — PASS observado:** do Basement, subir dois passos acionou o evento de toque na saída e retornou a Brian's House. Captura: `basement-return-after-up2.png`.
- **Colisões — amostras, não PASS geral:** com variável 100 em 0, o movimento norte de `(10,6)` foi bloqueado pelo evento ALEX em `(10,5)`. Em outra sequência, o jogador andou a oeste de `(10,6)` até `(5,6)` e o passo seguinte a oeste foi bloqueado. Isso não é uma varredura de passabilidade dos mapas. Capturas: `passability-start.png`, `passability-blocked-at-alex.png`, `passability-walk-left.png` e `passability-west-wall.png`.
- **Battle Test — PARCIAL (registro histórico):** Brian nível 1, Fight/Attack e um turno inimigo foram observados; HP caiu de 514 para 445. A batalha terminou antes do resultado final. A composição anotada na captura parcial não foi confirmada e não deve ser usada como inventário da tropa; a composição verificada no ensaio completo está registrada abaixo.
- **Auto Process — PENDENTE naquele ensaio:** para alcançar o mapa `World Map` (ID 3), o início foi temporariamente movido no clone para `(10,10)` e salvo pelo editor. Test Play abriu esse mapa sem erro, mas não foi possível alterar a variável 100 pelo F9 nessa sessão e nenhuma página automática foi confirmada. O início foi restaurado pelo editor a Brian's House `(10,6)` e o projeto foi fechado normalmente. `RPG_RT.lmt` voltou ao hash de preflight `245b5f914dc85cd1a56d0b3ff0ed47c80a18bbc2a90bffb6e62ef83432c60ee5`; os casos 0/1/2 foram verificados mais tarde no fluxo nativo descrito abaixo.
- A comparação SHA-256 final confirmou zero arquivos adicionados/removidos/alterados e zero symlinks nos quatro conjuntos: fixture-base (47), clone operacional (47), raiz transacional R03 (48) e projeto original (7). O salvamento temporário reserializou `Map0002.lmu` e `Map0003.lmu` além do LMT no clone; os dois LMUs foram restaurados a partir de cópias com hashes idênticos ao preflight, e o LMT foi restaurado pelo editor.
- Scripts reutilizáveis: `scripts/start-qa-desktop.sh` cria o display QA com Xauthority e sem TCP; `scripts/stop-qa-desktop.sh` recusa parar enquanto existirem janelas no display. `xev` em `:100` registrou a tecla enviada e `xeyes`/capturas confirmaram o display. Ao ativar a janela de QA, porém, o ponteiro e o foco do display principal também mudaram para acompanhar Xephyr. Portanto, Xephyr provê separação de janelas X11, não uma fronteira de isolamento completa; o requisito estrito de não afetar o foco/ponteiro principal não está homologado.
- Evidência visual relevante fora do repositório inclui `r01-autoprocess-map3-start.png` (SHA-256 `a5e36e1430098f2945be6800b8a3348c1706f776549d0f3e7ac5967818ce9cfd`) e os arquivos de ALEX, retorno, colisões e Battle Test listados acima. **Estado naquele ensaio:** R01 continuava `IN_PROGRESS`; as páginas condicionais e o Battle Test foram concluídos posteriormente, e a matriz permanece amostral.

## R01-QA-FINAL — atualização dos gates restantes — 2026-12-13

- **Baseline:** `main@764249c`. Foi reutilizado somente o clone operacional `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`, com RPG Maker 2003 Steam/Proton 1.1.2.1. H01–H07 não foram repetidos; o evento `Auto Process` não foi editado.
- **Auto Process — páginas verificadas no Test Play:** o MCP read-only confirmou que o mapa 3 `World Map`, evento 11 `Auto Process`, tem duas páginas `auto_start`: página 1 com variável 100 ≥ 1 e página 2 com variável 100 ≥ 2. O evento 2 (`EV0002`) de Brian's House oferece a sequência nativa: Yes define variável 100 como 1 e transfere ao mapa 3; No define 2 e transfere ao mesmo mapa. Com valor 0 (início de jogo) nenhuma mensagem automática apareceu; com 1 apareceu “The realization that you are the only sentient being alive causes you to have an existential crisis.” e o evento retornou a Brian's House; com 2 apareceu “You feel uncomfortable going outside and decided to go back home.” e também retornou. As capturas e leituras MCP ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/` (`r01-qafinal-testplay-new-game-screen-20261212.png`, `r01-qafinal-auto-page1-waiting-20261212.png`, `r01-qafinal-auto-page1-after-transfer-wait-20261212.png`, `r01-qafinal-auto-page2-no-branch-message-20261213.png`, `r01-qafinal-auto-page2-worldmap-message-20261213.png` e `r01-qafinal-auto-page2-after-transfer-20261213.png`). Os valores foram estabelecidos pelos ramos do evento de entrada, não exibidos por uma leitura direta do runtime.
- **Matriz representativa de movimento:** coordenadas seguem a grade zero-based do MCP e as observações visuais do Test Play. Os IDs lower/upper foram lidos pelo `lcf2xml` 0.8.1 em uma cópia temporária do LMU; eles são registrados como IDs crus, sem interpretar seus flags direcionais de ChipSet como uma regra geral.

  | Mapa/caso | Início e direção | Pretendida → observada | Tile ou evento | Camada/condição relevante | Resultado |
  |---|---|---|---|---|---|
  | Brian's House (mapa 2), piso livre | `(10,6)`, Down | `(10,7)` → `(10,7)` | Piso interior; sem evento listado | lower tile `5127`, upper `10000` (vazio); sem condição | Permitido, amostra |
  | Brian's House, ALEX página 1 | `(10,6)`, North | `(10,5)` → `(10,6)` | ALEX, evento 11, em `(10,5)` | lower `5115`, upper `10000`; página 1 `same`, com gráfico e sem condição de variável; sessão em 100=0 | Bloqueado, observado |
  | Brian's House, ALEX página 2 | `(10,6)`, North | `(10,5)` → `(10,5)` | ALEX, evento 11, página 2 sem gráfico/comandos | lower `5115`, upper `10000`; página 2 `below`, variável 100=1 | Permitido, observado |
  | Brian's House, parede oeste | `(5,6)`, West | `(4,6)` → `(5,6)` | Parede oeste visível; nenhum evento relacionado | lower tile `4532`, upper `10000` (vazio); sessão em 100=0 | Bloqueado, amostra |

  As capturas relacionadas são `passability-start.png`, `passability-blocked-at-alex.png`, `alex-approach.png`, `passability-walk-left.png` e `passability-west-wall.png`. Um antigo toque Down no limite inferior do Basement não tem coordenadas finais registradas e fica fora da matriz como `NOT_VERIFIED`. A cobertura não afirma passabilidade de mapa inteiro.
- **Battle Test — BLOCKED naquele ensaio:** com o editor no clone QA, abrir `Tools → Database` mostrou a janela `Database` com a área inteira preta; após 10 segundos, nenhum controle apareceu. `Esc` retornou ao mapa e o editor foi encerrado normalmente pelo menu Project → Quit, sem salvar. O Battle Test não foi iniciado nessa tentativa. Captura do bloqueio: `r01-qafinal-battle-db-black-20261213.png`, SHA-256 `e9a75ba9eaf7768cfe883dba049868e7356b4e0f7427542f8ff9c235fee5c272`; a limitação e a conclusão sob Wine estão descritas nas seções posteriores.
- **Integridade e MCP:** o salvamento experimental anterior havia reserializado `Map0002.lmu` e `Map0003.lmu` no clone; depois de fechar o editor, ambos foram restaurados da fixture-base e os hashes conferidos (`b24ea023…810e4f` e `70de19e4…948ddc2`). A conferência final por `r01-qafinal-final-manifests-20261213.json` encontrou fixture-base 47/47, clone 47/47, raiz transacional R03 48/48 e projeto original 7/7 iguais aos preflights, sem symlinks, arquivos extras, ausentes ou hashes divergentes. O MCP read-only reaberto após restauração anunciou 14 ferramentas, `snapshot_consistent=true`, projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`; preview retornou `write_applied=false`, `staging_status=not_staged` e preservou os hashes de entrada. Evidência: `r01-qafinal-mcp-restored-20261213.json`.
- **Xephyr e encerramento:** `start-qa-desktop.sh` iniciou `:100` em 1280×900 com Xauthority privada, TCP desabilitado e Openbox. `xeyes` rodou com `DISPLAY=:100`, foi listado por `wmctrl -l` e capturado em `r01-xeyes-display-probe-20261213.png` (SHA-256 `f0b05ee841634895672a0ea925e4d9cb3092ef3da4c751147b65b47cafac9298`). `stop-qa-desktop.sh` recusou encerrar enquanto a janela estava aberta, manteve Xephyr ativo e encerrou com sucesso depois que `xeyes` recebeu SIGTERM. Scripts e display não reconfiguram Wayland, GNOME ou GDM. Capturas e manifestos continuam fora do Git. Xephyr é uma janela aninhada: ativá-la pode mover ponteiro/foco do desktop principal, então não se declara isolamento absoluto. Nesta rechecagem adicional, `wmctrl -lp` sofreu segfault ao enumerar a janela `xev`; a validação do alvo abortou antes de enviar tecla ou clique. Esse probe não é contado como evidência nova de entrada; a evidência anterior de `xev` permanece no histórico local.
- **Estado naquele registro:** R01 continuava `IN_PROGRESS`; a falha de renderização da janela Database sob Proton foi investigada posteriormente e a batalha foi concluída sob Wine 10.0. Editor, Test Play e Xephyr estavam encerrados, e os projetos protegidos não foram alterados.

## R01-QA-FINAL — investigação do crash da aba Troops — 2026-12-13

- **Baseline:** `main@947384a`. H01–H07 não foram repetidos. Foi reutilizado somente o clone operacional existente `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`; nenhum arquivo LCF foi salvo pelo editor nesta tentativa.
- **Battle Test — BLOCKED:** o launch direto com Proton Experimental 11.0-100, prefixo temporário copiado e `DISPLAY=:100` mostrou a janela do projeto QA e conteúdo da aba Actors. Ao selecionar `Troops`, o editor exibiu `A load violation of address 00000018 occurred in address 0050E74F of module 'rpg2003.exe'.` O log do Proton registrou `EXCEPTION_ACCESS_VIOLATION` (`0xc0000005`) em `rpg2003.exe`, EIP `004979cf`, leitura em `00000608`. A captura local `r01-db-troops-tab.png` tem SHA-256 `e010461731d65753d7da35349fd78195173ec04e4990d15ec0d78e7ab3803f35`; o trecho do log está em `r01-db-troops-proton-exception-20261213.txt`, no mesmo diretório de evidências. A batalha não começou; o ensaio histórico `Grassland 1` (HP 514→445, um turno inimigo) segue parcial. O erro agora está delimitado à abertura da aba Troops nesse ambiente, mas não foi possível determinar se a causa final é compatibilidade do editor/Proton ou algum estado de dados não coberto pelas verificações estruturais.
- **Verificação read-only do banco:** `./target/release/sgd-maker audit-lcf "$HOME/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture/RPG_RT.ldb" --json` retornou `status=ok`, `diagnostics=[]`. `lcf2xml --2k3` leu uma cópia temporária do LDB: 88 tropas, 115 inimigos e 315 membros; IDs de tropas contíguos, nenhuma referência a inimigo ausente, nenhum membro vazio e todos os valores `x/y` dentro das faixas examinadas (0–320 e 0–160). O resumo da leitura está em `r01-db-troops-readonly-check-20261213.json`, fora do Git. Isso reduz a suspeita de corrupção estrutural nesses campos, mas não valida todos os comportamentos do editor nem demonstra a causa do crash.
- **MCP após a inspeção:** um processo stdio read-only explícito para o clone chamou `project_inspect` e `map_list`; `snapshot_consistent=true`, projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`. A lista manteve o root e os mapas 1–3. O catálogo não anunciou staging, recovery, approval, apply ou undo. Saída resumida: `r01-qafinal-mcp-post-crash-read-20261213.json`, fora do Git. Nenhum resultado de ferramenta foi interpretado como homologação visual.
- **Fechamento e integridade:** na auditoria de retomada, o processo RPG Maker já não existia e o wrapper de lançamento tinha terminado com código 143; não foi necessário enviar outro `kill`. O link temporário usado pelo seletor de arquivos foi removido, e `stop-qa-desktop.sh` encerrou Xephyr/Openbox após confirmar que não restavam janelas QA. O manifesto pós-tentativa `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r01-qafinal-battle-attempt-postflight-20261213.json` compara todos os arquivos e encontrou fixture-base 47/47, clone 47/47, raiz R03 48/48 e projeto original 7/7 iguais ao preflight, sem alterações, extras, ausentes ou symlinks. O projeto original, a fixture-base, a raiz R03 e a instalação Steam permaneceram intactos.
- **Estado naquele registro:** R01 permanecia `IN_PROGRESS`; naquele momento, Auto Process e a matriz estavam verificados, mas ainda não havia evidência de batalha concluída. A tentativa seguinte mudou o runtime para Wine 10.0 e concluiu o Battle Test.

## R01-QA-FINAL — reprodução com compatdata Proton alinhado — 2026-12-13

- **Baseline:** `main@4ed8688`. Uma preparação preliminar que copiou somente `pfx` parou antes de abrir o editor porque faltava `compatdata/tracked_files`; nenhuma entrada foi enviada nessa tentativa. A repetição usou a árvore `compatdata/362870` completa em prefixo temporário, omitindo apenas `pfx.lock`, e apontou `WINEPREFIX` e `STEAM_COMPAT_DATA_PATH` para a mesma cópia.
- **Alvo confirmado antes da entrada:** janela `SGD Maker QA Fixture - RPG Maker 2003`; PID `1474142`, `DISPLAY=:100`, `WINEPREFIX` e `STEAM_COMPAT_DATA_PATH` sob `/tmp/sgd-maker-r01-proton-qa2`; descritor `/proc/1474142/fd/22` apontava para o clone operacional R01. A aba Actors ficou legível após 10 segundos (`r01-db-aligned-prefix-actors-after-10s-20261213.png`, SHA-256 `96cf68849ce53b46d01557293804b317c75f31fcb2188cfba00b604ecf32aedc`). Ao clicar em `Troops`, reapareceu o mesmo erro: `A load violation of address 00000018 occurred in address 0050E74F of module 'rpg2003.exe'.` A captura `r01-db-aligned-prefix-troops-20261213.png` tem SHA-256 `e010461731d65753d7da35349fd78195173ec04e4990d15ec0d78e7ab3803f35`. O alinhamento remove a divergência anterior entre as variáveis de compatdata, mas não removeu o crash; a causa permanece indeterminada.
- **Fechamento:** sem alterações pendentes no editor, `SIGTERM` foi enviado somente ao PID validado do RPG Maker. O processo terminou; `stop-qa-desktop.sh` encerrou Xephyr/Openbox. A cópia temporária Proton foi removida e não houve arquivo recente na pasta de instalação do RPG Maker.
- **Integridade e MCP após a repetição:** o postflight completo `r01-qafinal-aligned-prefix-postflight-20261213.json` encontrou fixture-base 47/47, clone 47/47, raiz R03 48/48 e projeto original 7/7 iguais ao preflight, sem mudanças, extras, ausentes ou symlinks. O MCP stdio read-only voltou a ler o clone com `snapshot_consistent=true`, mesma identidade/revisão e quatro itens de mapa; o catálogo não anunciou staging, recovery, approval, apply ou undo. Evidências: `r01-qafinal-mcp-after-aligned-prefix-20261213.json` e `r01-db-aligned-prefix-attempt-20261213.json`, fora do Git.
- **Estado naquele registro:** R01 permanecia `IN_PROGRESS`; a falha da aba Database sob Proton foi investigada posteriormente e o Battle Test foi concluído sob Wine 10.0, conforme a seção final abaixo.

## R01-QA-FINAL — Battle Test concluído sob Wine 10.0 — 2026-12-13

- **Baseline:** `main@4221fbd`. Foi reutilizado somente o clone operacional existente `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`. O RPG Maker original, a fixture-base e a raiz de transação R03 não foram abertos para edição; H01–H07 não foram repetidos.
- **Runtime e alvo:** o executável `rpg2003.exe` da instalação Steam foi iniciado por `/usr/bin/wine` 10.0, no Xephyr `:100` (1280×900, TCP desabilitado e Xauthority privada), usando cópia temporária do prefixo Proton. Antes de enviar entrada foram conferidos PID/UID, `DISPLAY`, prefixo, título/PID da janela, diretório de trabalho e descritores abertos apontando ao clone. A janela mostrava `SGD Maker QA Fixture - RPG Maker 2003`; a captura `r01-system-wine-project-open-20261213.png` tem SHA-256 `8770cd5bcf7c8ef406dbf65f8213a3c1f8f22eb92b8c82263b91c190d8e48999`.
- **Battle Test (não Test Play):** `Tools → Database → Troops → Battle Test` abriu corretamente sob Wine 10.0. A configuração foi grupo de 1, Brian nível 1, formação `Preemptive Attack` e profundidade `Choose from Terrain: Grassland`. A tropa `Grassland 1` continha três Slimes e dois Sylphs, conforme a janela e a leitura LDB; a preparação está em `r01-system-wine-battle-test-setup-20261213.png` (SHA-256 `8c94d9fed6c7ebecc609322d76ff312da11a77855bc3e52c7bdda6bd023ee424`).
- **Ações e resultado:** foram escolhidos dois comandos normais `Attack`; nenhuma habilidade foi usada. As capturas registram HP de Brian em 514 no início, 497/491/483 durante as transições, 485 durante a animação do segundo ataque e 482 na tela `You won!`; MP permaneceu 43. Os números intermediários são leituras de quadros capturados e não uma contagem inferida de golpes/dano por inimigo. A captura da vitória `r01-system-wine-battle-turn2-settled-20261213.png` tem SHA-256 `cc2ff6252f417260d0ba00f90dad76673c02ef985534799607d7470c05ef5765`. Depois de confirmar a tela de vitória, o runtime ficou preto e não respondeu a Esc; `SIGTERM` foi enviado somente ao PID `RPG_RT.exe` que havia sido revalidado como pertencente ao clone. Não houve gravação do projeto.
- **Diferença de runtime:** a mesma instalação/executável e os mesmos dados abrem `Troops` e completam a batalha no Wine 10.0; sob Proton Experimental 11.0-100, a seleção de `Troops` reproduziu a violação de acesso já registrada. Isso delimita uma diferença associada à forma de execução, sem provar a causa interna do crash. A hipótese de referência inválida do ator inicial foi eliminada para o caso verificado: o LDB aponta para o ator 1, que existe; isso não exclui outras incompatibilidades.
- **Integridade, readback e encerramento:** após fechar os diálogos sem aplicar alterações, o runtime da Battle Test e o editor foram encerrados; não havia Test Play ativo. Xephyr/Openbox foram encerrados pelo script oficial e o prefixo temporário foi removido. `r01-qafinal-system-wine-postflight-20261213.json` confirma todos os hashes e inventários iguais ao preflight: fixture-base 47/47, clone operacional 47/47, raiz R03 48/48 e projeto original 7/7, sem symlinks, extras, ausentes ou mudanças. O smoke MCP read-only posterior retornou `snapshot_consistent=true`, projeto `sha256:e789f09ae7de68c574065f9713d25f761bffa5460683da647bfbf5ffdc93fd55`, revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb`, `write_applied=false` e `staging_status=not_staged`.
- **Status e limites:** os critérios enumerados de R01-QA-FINAL estão atendidos. A matriz continua amostral, não se declara análise de passabilidade integral, e a origem do comportamento diferente de F9 não foi provada; o fluxo nativo de `EV0002` permitiu os casos 0/1/2 sem editar o evento sob teste. Xephyr pode mover foco/ponteiro no host e não oferece isolamento absoluto. Screenshots, manifestos e logs permanecem fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/`.

## Continuação R07 — direção inferior e rota no clone — 2026-12-13

- Foi reutilizado somente o clone operacional `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture`, aberto no RPG Maker 2003 via Wine 10.0 dentro do Xephyr autenticado `:100` (1280×900, TCP desabilitado). A sequência começou no início do mapa `Brian's House` (ID 2, `(10,6)`): leste para `(11,6)`, norte para `(11,5)`, tentativa ao norte bloqueada em `(11,5)`, e leste para `(12,5)`.
- O MCP com revisão `sha256:1e85576dfea2d62675551ca82b98fc74e9d3ec06f6f3a3a72983b5dab10804cb` retornou `BLOCKED` para `(11,5)→(11,4)` por `lower_layer_direction_block` no tile inferior 5092/máscara 0 e `PASSABLE` para `(11,5)→(12,5)`. A rota desde `(10,6)` retornou exatamente `(10,6)→(11,6)→(11,5)→(12,5)`, percorrida no Test Play.
- O editor e o Test Play foram fechados sem salvar. O preflight e o postflight coincidiram: fixture-base 47/47, clone operacional 47/47, raiz R03 48/48 e projeto original 7/7; sem symlinks, arquivos extras/ausentes ou divergências. Evidências e consultas permanecem fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-directional-block-2026-12-13/`.
- Essa amostra amplia a evidência de direção inferior e rota real, mas não conclui PASS-02, PASS-04 ou PASS-06; continuam pendentes outras máscaras/direções, prioridades, autotiles, candidatos e cenários com eventos.

## Continuação R07 — alcance de evento touch — 2026-12-13

- O evento 18 `Basement` em `Brian's House` (mapa 2, `(12,4)`) tem trigger `touched` e camada `same`. O MCP leu os comandos e identificou a pergunta “Do you want to go down the basement?”; a opção “Yes” transfere de mapa, portanto o Test Play foi encerrado pelo ramo “No”.
- Pela rota MCP `PASSABLE` de `(10,6)` a `(12,5)`, o Test Play chegou ao tile adjacente e a tentativa para `(12,4)` exibiu a pergunta. A consulta de movimento e a rota que terminam no tile do evento ficaram `UNKNOWN` (`event_trigger_effect_unmodeled`); a posição candidata `(12,4)` foi `BLOCKED` por ocupação. O analisador não simula o efeito do evento nem a transferência.
- Só o clone operacional R01 foi usado; o projeto não foi salvo. Os 47 arquivos do clone e os 7 do projeto original coincidiram com o preflight. Editor, Test Play e Xephyr foram fechados. Capturas, consultas e manifestos estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-touch-event-2026-12-13/`.


## Continuação R07 — autotile de parede sólido — 2026-12-13

- No clone operacional R01, mapa 2 `Brian's House`, a consulta MCP confirmou `BLOCKED` para `(5,9)→(4,9)` no lower tile `4541` (autotile ID 41, máscara 48); a origem `(5,9)` usa lower tile `4533`/ID 33, cuja abertura é passável. Não havia evento nas duas coordenadas.
- No Test Play, a rota MCP de `(10,6)` a `(5,9)` foi percorrida; a tentativa para oeste não moveu o jogador. Resultado em acordo com MCP. RPG Maker 2003 Steam 1.1.2.1 rodou via Wine 10.0 no Xephyr `:100`; o projeto não foi salvo.
- Clone 47/47 e projeto original 7/7 coincidiram com o preflight, sem symlinks. Editor, Test Play, Xephyr e Openbox foram encerrados. Evidências fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-autotile-wallblock-2026-12-13/`.
- O teste unitário `only_supported_wall_autotile_shapes_open_the_lower_layer` fixa o contraste dos IDs 33 e 41. A matriz continua amostral e R07 permanece `IN_PROGRESS`.
