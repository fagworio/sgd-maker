# PAL.01 — auditoria e baseline do Palette Compiler

**Estado: refinamento incremental de PAL.01; PAL.02 permanece pendente.** A auditoria executável mede a saída do compilador real. A seleção pondera frequência, contraste local e suporte em tiles-fonte 8×8; rampas suaves BGR9 desempatarão apenas cores com pontuação primária e frequência iguais. O remapeamento pondera a distância de luminância 2×. A paleta ainda é global por ChipSet.

## Escopo e reprodução

A amostra homologada é Map0002 (`Brian's House`, 20×15), ChipSet `Interior`, da fixture QA instalada fora do Git. O relatório valida a proveniência pelo SHA-256 do ChipSet original e cruza os padrões D1, D2, D5 e D11 com as células reais compiladas e os quadrantes publicados por `md06_compile`.

```sh
python3 -m py_compile experiments/md08-real-rtp-graphics/tools/pal01_palette_audit.py
make -C experiments/md08-real-rtp-graphics palette-audit
```

A regra exige os assets reais, valida o SHA do original e falha se a paleta exportada divergir do header/runtime ou se os índices reconstruídos divergem. Saídas: `experiments/md08-real-rtp-graphics/out/captures/pal01-map0002-palette-audit.json` e `.png`. O JSON detalha cada combinação bloco/padrão, cada célula, frequência de cores, bancos e quadrantes; não contém os bytes dos assets-fonte.

## Auditoria do código e consumidores

- `integrations/md-gfx/src/palette.rs::compile_palettes` compila cada imagem de entrada separadamente: conta cores BGR9, mantém até 15 mais frequentes (empate pelo código BGR9 ascendente) e atribui o pixel ao código mais próximo pela distância euclidiana quadrática sem peso sobre os três canais de 3 bits. As entradas são colocadas nos primeiros bancos até o limite de quatro; excesso vira erro e o caminho reporta banco 3 para entradas adicionais. Não é agrupamento de tiles nem planejamento de cena.
- O consumidor real da ROM usa `quantize_to_md_palette15_local_contrast` para o ChipSet do mapa. Considera o ChipSet inteiro antes de recortar/compilar os autotiles usados. A saída atual ainda é um único array de paleta, fornecido com fallback escalar. `md-map::TilesetInput` agora aceita atribuições opcionais por identidade da folha fonte (tile estático, autotile ou água/frame); o teste do compilador prova bancos distintos para bytes de tile iguais, mas o planejador/remapeamento por tile ainda não é consumidor do build real.
- O quantizador atual de ChipSet, `quantize_to_md_palette15_local_contrast`, classifica cada cor pelo total `frequência + 2 × exposição a bordas locais + 24 × número de tiles-fonte 8×8 distintos`. Seleciona primeiro até 15 cores por esse total e, em seguida, preenche níveis BGR9 de luminância ausentes somente trocando uma cor de nível duplicado. O remapeamento usa distância quadrática RGB de 3 bits mais `2 × distância quadrática da luminância inteira`. O suporte por tile é um peso espacial genérico; não classifica materiais e não reserva bancos por categoria.
- O tipo `md-gfx::TileRef` carrega `palette_index` por tile 8×8 e a deduplicação mantém esse atributo. Um teste cobre bancos 0–3 sobre a mesma imagem de tile deduplicada. Isso comprova capacidade do contrato genérico, não uso dinâmico no compilador de mapas ou runtime atual.
- A seleção de PAL0/1/2/3 e dos assets correspondentes no caminho atual está codificada por consumidor. A auditoria não identifica PAL0–PAL3 como categorias universais nem propõe reservas rígidas.
- A paleta PNG original do ChipSet tem 256 entradas indexadas e não possui chunk `tRNS`. O importador RM2K3 vigente reserva o índice de origem 0 para transparência. Este contrato vem do formato/caminho de importação; a transparência não é inferida de alpha PNG. A auditoria não presume que o índice 0 possa ser opaco.
- A conversão de RGB de 8 bits para BGR9 trunca os três canais para códigos de 3 bits. O caminho inverso do exportador/runtime expande cada código com `channel × 255 / 7`. Teste exaustivo cobre os 512 códigos CRAM válidos. O header `md03_map_palette` e a paleta de exploração `md08_explore_pal0` são idênticos nesta compilação. Portanto a reconstrução de CRAM é exata para código BGR9; a perda ocorre antes, na redução/se seleção da paleta.

## Resultado visual e numérico

ChipSet original SHA-256: `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.
Header compilado SHA-256 atual: `0e80af45d1bcc87d472a499f310d49d4287aafd1b9a5876bc03a62a2f31fad32`.
Foram examinados 32 padrões e 187 células (47.872 pixels opacos). Os 748 quadrantes 8×8 auditados apontam para banco 0. A reconstrução de índices/pixels a partir dos tiles, flips e atributos de palette do header teve **0 divergências**. O JSON guarda paleta original/frequências por padrão, paleta efetiva, frequências descartadas e métricas completas por padrão e célula.

| Bloco | Padrões usados | Cores de origem → efetivas por padrão | ΔOKLab×100 médio por padrão (p95 máximo) | Pixels com cor BGR9 descartada | Alteração de amplitude de luminância |
| --- | ---: | ---: | ---: | ---: | ---: |
| D1 | 4 | 3 → 3 | 3,08 (5,34) | 0 | +3,0% |
| D2 | 16 | 4–5 → 3–4 | 3,74 (19,85) | 11.993 | −27,9% a +33,5% |
| D5 | 6 | 9 → 8 | 4,76 (11,82) | 308 | +9,3% a +11,3% |
| D11 | 6 | 6 → 5 | 6,70 (13,52) | 5.466 | −19,3% a +28,3% |

Na atualização recente, uma tentativa de seleção gulosa global foi descartada por reduzir D1 de três cores efetivas a duas. A seleção anterior foi preservada e mudou somente a distância de remapeamento: D1 continuou em 3/3 e D5 em 8/9. D2 reduziu sua perda média de contraste adjacente por padrão de 27,8% para 10,4%; D11 aumentou de quatro para cinco tons efetivos, e a perda média de contraste passou de −35,2% para −4,7% (antes havia contraste excessivo). A perda média de amplitude em D11 passou de −48,3% para −11,4%. D2/D11 ainda descartam cores e a parede lilás permanece visualmente alterada. Esses dados avaliam a quantização e não comprovam paridade da cena.

`ΔOKLab×100` é apenas uma métrica de avaliação, calculada após conversão para cores de tela; não é o algoritmo atual de quantização. A alteração negativa significa aumento da amplitude medida naquele padrão, não “contraste negativo”. A prancha separa ORIG, BGR9 (perda de conversão), PAL15 (perda de seleção), COMPILED e RECON (verde indica igualdade exata). A transparência é desenhada em fundo escuro apenas para visualização; não afirma que esse fundo seja cor CRAM opaca.

![Prancha PAL.01 dos autotiles D1, D2, D5 e D11](../experiments/md08-real-rtp-graphics/out/captures/pal01-map0002-palette-audit.png)

## Contratos preparados para PAL.02

### Desempate conservador por rampa — 2026-12-21

O seletor agora conta pares adjacentes de pixels com diferença de luminância BGR9 de 1–2 níveis e diferença máxima de 2 códigos por canal. Esse suporte só desempata depois do score existente (`frequência + 2× bordas + 24× tiles-fonte`) **e da frequência**; não pode trocar uma cor com frequência maior, nem mudar a alocação primária por contraste/suporte. Um teste sintético verifica que os dois tons de uma rampa suave sobrevivem quando competem em condições equivalentes.

Na amostra real, o desempate não foi acionado na seleção final: header e paleta mantiveram os mesmos hashes (`0e80af45…fad32` e `db52077d…01fa4c` para JSON; a prancha manteve `24fb9264…39707`). Os quatro grupos D1/D2/D5/D11 mantiveram exatamente contagem, ΔOKLab e contraste da baseline. Isso confirma ausência de regressão no mapa controlado, mas não demonstra ganho visual nesta cena. A versão agressiva que somava todas as ocorrências de rampa ao score foi descartada: no mesmo mapa ela reduziu D1 para 2 cores e D2 para 2; não deve ser usada.

### Leitura do anexo visual — parede e materiais — 2026-12-21

O anexo descreve uma perda que começa na seleção/remapeamento da paleta: os tons intermediários aparecem já reduzidos no estágio BGR9/PAL15, enquanto a reconstrução a partir dos índices compilados é exata. Na amostra controlada, D11 tem seis cores de origem e cinco efetivas em média, com ΔOKLab×100 médio 6,70; D2 perde 11.993 pixels BGR9 entre os padrões auditados. Esses dados sustentam competição entre materiais dentro da paleta global. Não atribuem automaticamente copas, porta, sprites ou HUD à quantização; composição e seleção de tiles permanecem hipóteses separadas.

O quantizador atual já pondera suporte em tiles-fonte 8×8, bordas locais e distância de luminância, e o desempate conservador reconhece pares de rampa. Acrescentei uma regressão sintética de rampa lilás fria: os dois níveis sobrevivem quando têm suporte primário equivalente. Os cinco testes `local_contrast_quantizer` passaram. Como a auditoria real não mudou de algoritmo, não há alegação de ganho na imagem da Map0002. A limitação restante é estrutural: o consumidor passa um único banco para os quatro quadrantes 8×8 do tile 16×16 e quantiza o ChipSet inteiro antes de conhecer a cena. PAL.02 deve introduzir o contrato por cena/tile; alocação dinâmica e mudança de bancos ficam para evolução posterior, sem reserva permanente por material.

Experimento controlado: mover o desempate de rampa antes da frequência e somar um bônus de rampa limitado a 24 pontos foram avaliados com `TMPDIR=/dev/shm make -C experiments/md08-real-rtp-graphics palette-audit`. Ambos produziram a mesma saída real: header SHA `0e80af45…fad32`, JSON `db52077d…01fa4c`, prancha `24fb9264…39707` e 0 divergências de reconstrução. As duas variações foram descartadas; não se registra ganho visual na Map0002.

A API futura precisa receber pedidos associados à cena (asset, região/tile 8×8, cores válidas, transparência, prioridade semântica e bancos permitidos), antes de escolher as cores finais; emitir atribuição de banco por referência de tile; manter ordenação e tie-break determinísticos; e publicar reconstrução/relatório de custo junto do pacote compilado. Não deve codificar associação permanente entre banco e categoria de asset. Fundo global, restrições de raster e animação devem ser opções/contratos explícitos, condicionados à composição real.

**Próxima alteração mínima (PAL.02):** introduzir tipos de entrada/saída versionados para pedido de paleta por cena e tile 8×8, incluindo transparência, prioridade, banco atribuído e diagnóstico. Ligar o contrato a um único compilador/pipeline de prova sem mudar o resultado da PAL.01; depois decidir o algoritmo perceptual/agrupamento com métricas e golden fixtures. OKLab como quantizador, dithering, Color Cycling, Shadow & Highlight, H-Blank e format de descritor binário ficam fora desta PAL.01.

### Experimentos de amostragem de cena e peso de rampas — 2026-12-21

Foi auditada uma hipótese de treinar PAL0 apenas com quadrantes 8×8 referenciados pela Map0002, repetindo amostras conforme o uso do mapa e incluindo frames C/água. A auditoria real confirmou que não é seguro aplicar esse plano como uma paleta global: D2 caiu de 11.993 para 0 pixels descartados e o ΔOKLab médio caiu de 3,773 para 2,366, enquanto D5 regrediu de 308 para 951 pixels descartados (Δ 4,757 → 6,992) e D11 perdeu detalhe (média de 5 para 3 cores efetivas, Δ 6,767 → 5,704). O experimento foi revertido.

Também foi testado um bônus aditivo de 12 pontos por suporte em rampa. No mesmo mapa, D11 melhorou o Δ médio de 6,767 para 4,567, mas caiu de cinco para três cores efetivas e a perda de contraste subiu de −3,81% para 17,41%; D5 caiu de oito para sete cores efetivas. O header de teste `1a6e9c49…34bc3d28` foi descartado. O resultado final foi regenerado com o quantizador homologado: ChipSet SHA `48ce422b…9ce2901b`, header SHA `0e80af45…a2f31fad32`, 32 padrões, 47.872 pixels e zero divergências na reconstrução.

Conclusão: a disputa entre grama, piso, parede e objetos não se resolve com peso global de rampa nem com frequência de uso da cena. A evidência confirma a fronteira necessária para evolução: escolha/remapeamento por tile 8×8 e atribuição de banco na referência do tile; não codificar categorias fixas. Foi acrescentado `remap_indices_to_palette15`, que reaplica deterministicamente uma paleta selecionada e mantém índice zero transparente, com teste unitário. Ele ainda não é chamado pelo compilador da ROM e não altera o resultado visual atual.
