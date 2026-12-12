# R01 — Fixture descartável e homologação manual

**Estado geral: IN_PROGRESS (2026-12-12).** O clone operacional abriu, salvou, fechou e reabriu no RPG Maker 2003 Steam/Proton. Test Play confirmou movimento, diálogo/escolhas de ALEX, a transferência de Brian's House para Basement e interações com Inti, Lenne e Guardião QA. A fixture-base, a raiz transacional R03 e o projeto original permaneceram inalterados. Ainda faltam verificar visualmente ALEX página 2 e as páginas de `Auto Process`, documentar colisões/passabilidade com coordenadas completas e executar a cobertura de batalha.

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
comando de switch/variável nesses registros. Batalha fica explicitamente `NOT_RUN`.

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

Na rechecagem CUA posterior, `get_window_state` identificou as janelas RPG Maker
`Open Project` e `RPG Maker 2003`, mas não forneceu pixels de janela verificáveis. A
tentativa `bring_to_front` com o ID exato foi recusada porque o Wayland não oferece
um adaptador de ativação direcionado seguro. A captura CUA da área inteira também
não mostrou o RPG Maker; nenhum teclado ou mouse foi enviado nesta tentativa, e não
confirmamos que a cópia estivesse aberta no editor. Isso mantém pendentes os testes
gráficos de ALEX página 2, `Auto Process`, retorno da transferência, colisões com
coordenadas e batalha.
