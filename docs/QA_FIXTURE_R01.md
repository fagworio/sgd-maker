# R01 — Fixture descartável e homologação manual

**Estado:** fixture técnica descartável preparada e consultada pelo MCP. Um ciclo separado de alteração de diálogo R03 passou no RPG Maker e em Test Play em clones descartáveis; a homologação geral R01 (salvar/fechar/reabrir e conferir os demais eventos, páginas, movimento e passabilidade) ainda está pendente.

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

Não é necessário criar outra fixture. Os recursos e executáveis ficam somente no
diretório local; nada deles deve ser copiado para o repositório. O nó raiz da árvore
LMT ainda preserva o título de origem `Picture Tutorial`.

O projeto `SegaMegaDriveMaker` aberto no editor é dado do usuário e não foi usado como
fixture. Abra a cópia indicada acima quando for possível conferir o editor; não crie
outra fixture nem copie recursos RTP ou executáveis para o Git.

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
comprova estrutura LCF e leitura semântica, não passabilidade nem o comportamento
geral da fixture. Em 2026-12-12, a operação R03 de uma linha de diálogo foi conferida
separadamente no editor e em Test Play; após o Undo oficial, um segundo Test Play
mostrou a fala original restaurada. H03–H07 passaram para esse caso delimitado.
O checklist geral R01 de salvar/fechar/reabrir, outros eventos e páginas e
passabilidade permanece pendente. As capturas R03 ficam fora do Git no diretório
local `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.
