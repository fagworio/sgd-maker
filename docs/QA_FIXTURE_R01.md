# R01 — Fixture descartável e homologação manual

**Estado:** especificação pronta; fixture no editor e Test Play ainda não homologados.

O projeto `SegaMegaDriveMaker` aberto no editor é dado do usuário e não deve ser usado
como fixture. Crie um projeto separado fora deste checkout e não copie recursos RTP ou
executáveis para o Git.

## Montagem no RPG Maker 2003

1. Em `Project → New Project`, crie `SGD Maker QA Fixture` numa pasta descartável
   fora do repositório. Use apenas RTP já instalado localmente ou recursos próprios.
2. Crie dois mapas pequenos. No primeiro, use o chipset RTP disponível para desenhar
   uma faixa de grama navegável, uma rota de chão e uma barreira de água/parede. No
   segundo, desenhe uma pequena área de destino. Deixe o caminho inicial livre.
3. Defina a posição inicial do grupo no caminho do primeiro mapa.
4. No mapa inicial, crie `Guardiao` com um gráfico RTP local e duas páginas:
   - Página 1 sem condição: mostrar `Olá, viajante!`, ligar o switch 0001 e somar 1 à
     variável 0001.
   - Página 2 condicionada ao switch 0001: mostrar `O caminho está aberto.`
5. Crie um segundo NPC em uma posição distinta com um diálogo de acentos. Crie eventos
   de transferência nos dois mapas para permitir ida e volta.
6. Registre pelo editor os IDs efetivos de mapas, eventos, páginas, ator, switch e
   variável. Não presuma IDs além dos que o editor mostrar.
7. Para cobrir a checklist histórica completa de R01, acrescente um inimigo e uma
   habilidade existentes na base de dados e uma batalha lateral simples. Se o RTP local
   não oferecer um recurso utilizável, registre essa limitação e deixe esse subteste
   pendente; não copie arquivos RTP para o repositório.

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

Os testes Rust usam um LMU sintético isolado em memória/temporário para exercitar a
edição experimental de uma linha, preservar chunks desconhecidos e fazer readback pela
liblcf instalada. Essa fixture técnica não contém camadas navegáveis, RTP ou um projeto
completo, portanto não substitui esta homologação no editor. Até anexar o manifesto,
comparação visual e resultado de Test Play, R00/R01 permanecem pendentes.
