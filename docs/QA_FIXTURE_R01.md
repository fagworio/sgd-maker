# R01 — Fixture descartável e homologação manual

**Estado:** fixture técnica descartável preparada; abertura no editor, conferência visual e Test Play ainda não homologados.

**Caminho local:** `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture`

Esta fixture foi preparada pelo SGD Maker a partir de uma cópia do projeto
`ArcheiaPictureTutorial` que acompanha a instalação Steam do RPG Maker 2003. O
Sample original não foi alterado. A cópia tem três mapas de 20×15, banco de dados,
assets/runtime locais e título `SGD Maker QA Fixture`. Foi acrescentado ao mapa 1
(`Basement`) o evento 11 `Guardião QA`, com gráfico `People2`, posição (11,4) e fala
`Olá, viajante!`. O evento foi gerado sobre uma cópia descartável e relido pelo
Project Core/MCP.

Não é necessário criar outra fixture. Os recursos e executáveis ficam somente no
diretório local; nada deles deve ser copiado para o repositório. O nó raiz da árvore
LMT ainda preserva o título de origem `Picture Tutorial`.

O projeto `SegaMegaDriveMaker` aberto no editor é dado do usuário e não foi usado como
fixture. Abra a cópia indicada acima quando for possível conferir o editor; não crie
outra fixture nem copie recursos RTP ou executáveis para o Git.

## Abertura e homologação no RPG Maker 2003

1. Abra `SGD Maker QA Fixture.r3proj` no diretório indicado. Confirme a árvore importada
   (`Basement`, `Brian's House`, `World Map`) e as dimensões de 20×15.
2. Confira no LMT a posição inicial registrada para `Brian's House` (mapa 2) e registre
   os IDs/condições efetivamente mostrados pelo editor. Não presuma que o leitor já
   interpreta passabilidade.
3. Pelo caminho e eventos de transferência já existentes no Sample, tente chegar ao
   `Basement` e interagir com `Guardião QA` no evento 11, posição (11,4). Registre a
   rota realmente percorrida, o gráfico e o texto exibido.
4. Verifique páginas, comandos, switches, variáveis e diálogos do Sample no editor; use
   os IDs observados, sem inventar uma página ou condição para o NPC novo.
5. Execute `Test Play`, observe movimento, bloqueios, interação e transferências. Anote
   cada resultado; a leitura LCF e o teste MCP não substituem essa execução.
6. Se quiser cobrir a checklist opcional de batalha, use inimigos/habilidades já
   existentes na base local. Registre eventual limitação do RTP sem copiar recursos
   para o repositório.

## Verificação e hashes

1. Salve, feche e reabra a fixture no RPG Maker. Anote o comportamento esperado: o
   jogador começa no caminho, não atravessa a barreira, chega aos dois NPCs, vê os
   diálogos, muda a página do `Guardiao` após o switch, incrementa a variável e viaja
   entre mapas. Execute Test Play e registre se cada resultado ocorreu.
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

Além do LMU sintético dos testes Rust, existe agora um projeto local completo derivado
do Sample Steam. `project_inspect`/MCP retornou snapshot consistente e leu os três
mapas; `event_read` retornou o evento 11 e a fala acentuada. `inspect` e `audit-lcf`
foram executados sem diagnósticos, e os hashes antes/depois da inspeção coincidiram.
Uma cópia temporária de `Map0001.lmu` também foi relida pelo `lcf2xml` 0.8.1; a saída
XML contém o NPC e o diálogo. Isso comprova leitura técnica, não passabilidade,
abertura no editor, comportamento ou Test Play. Esses gates e a comparação visual
permanecem pendentes.
