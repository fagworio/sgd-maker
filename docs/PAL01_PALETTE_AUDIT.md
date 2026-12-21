# PAL.01 — auditoria e baseline do Palette Compiler

**Estado: baseline homologado; PAL.02 permanece pendente.** Esta entrega audita o fluxo atual e integra uma ferramenta reexecutável ao build de assets. Ela não troca o quantizador de produção nem aloca paletas dinamicamente.

## Escopo e reprodução

A amostra homologada é Map0002 (`Brian's House`, 20×15), ChipSet `Interior`, da fixture QA instalada fora do Git. O relatório valida a proveniência pelo SHA-256 do ChipSet original e cruza os padrões D1, D2, D5 e D11 com as células reais compiladas e os quadrantes publicados por `md06_compile`.

```sh
python3 -m py_compile experiments/md08-real-rtp-graphics/tools/pal01_palette_audit.py
make -C experiments/md08-real-rtp-graphics palette-audit
```

A regra exige os assets reais, valida o SHA do original e falha se a paleta exportada divergir do header/runtime ou se os índices reconstruídos divergem. Saídas: `experiments/md08-real-rtp-graphics/out/captures/pal01-map0002-palette-audit.json` e `.png`. O JSON detalha cada combinação bloco/padrão, cada célula, frequência de cores, bancos e quadrantes; não contém os bytes dos assets-fonte.

## Auditoria do código e consumidores

- `integrations/md-gfx/src/palette.rs::compile_palettes` compila cada imagem de entrada separadamente: conta cores BGR9, mantém até 15 mais frequentes (empate pelo código BGR9 ascendente) e atribui o pixel ao código mais próximo pela distância euclidiana quadrática sem peso sobre os três canais de 3 bits. As entradas são colocadas nos primeiros bancos até o limite de quatro; excesso vira erro e o caminho reporta banco 3 para entradas adicionais. Não é agrupamento de tiles nem planejamento de cena.
- O consumidor da ROM nesta trilha é diferente: `md06_compile` usa `quantize_to_md_palette15`, `quantize_shared_palette15` e variantes de sistema. Para o mapa, considera o ChipSet inteiro antes de recortar/compilar os autotiles usados. O resultado de mapa é um único array de paleta, fornecido ao `md-map::TilesetInput` com `palette_id` escalar. Isso faz os quatro quadrantes 8×8 de cada tile RM2K3 16×16 usarem o mesmo banco.
- O tipo `md-gfx::TileRef` carrega `palette_index` por tile 8×8 e a deduplicação mantém esse atributo. Um teste cobre bancos 0–3 sobre a mesma imagem de tile deduplicada. Isso comprova capacidade do contrato genérico, não uso dinâmico no compilador de mapas ou runtime atual.
- A seleção de PAL0/1/2/3 e dos assets correspondentes no caminho atual está codificada por consumidor. A auditoria não identifica PAL0–PAL3 como categorias universais nem propõe reservas rígidas.
- A paleta PNG original do ChipSet tem 256 entradas indexadas e não possui chunk `tRNS`. O importador RM2K3 vigente reserva o índice de origem 0 para transparência. Este contrato vem do formato/caminho de importação; a transparência não é inferida de alpha PNG. A auditoria não presume que o índice 0 possa ser opaco.
- A conversão de RGB de 8 bits para BGR9 trunca os três canais para códigos de 3 bits. O caminho inverso do exportador/runtime expande cada código com `channel × 255 / 7`. Teste exaustivo cobre os 512 códigos CRAM válidos. O header `md03_map_palette` e a paleta de exploração `md08_explore_pal0` são idênticos nesta compilação. Portanto a reconstrução de CRAM é exata para código BGR9; a perda ocorre antes, na redução/se seleção da paleta.

## Resultado visual e numérico

ChipSet original SHA-256: `48ce422b8fd503a06574f10f2b241b97d8536a0b274da68c7d5c56dd9ce2901b`.
Header compilado SHA-256: `73f7adc42e1798df88ce2e2b16993c12fff65333d56d55b66a9bd2c953bac05c`.
Foram examinados 32 padrões e 187 células (47.872 pixels opacos). Os 748 quadrantes 8×8 auditados apontam para banco 0. A reconstrução de índices/pixels a partir dos tiles, flips e atributos de palette do header teve **0 divergências**. O JSON guarda paleta original/frequências por padrão, paleta efetiva, frequências descartadas e métricas completas por padrão e célula.

| Bloco | Células | Cores de origem BGR9 observadas | ΔOKLab×100 médio ponderado (p95 máximo por padrão) | Cores BGR9 fora da paleta efetiva (pixels afetados) | Alteração de amplitude de luminância por padrão |
| --- | ---: | ---: | ---: | ---: | ---: |
| D1 | 37 | 3 | 3,08 (5,34) | 0 (0) | +3,0% |
| D2 | 103 | 5 | 4,98 (8,73) | 2 (11.993) | +18,9% a +33,5% |
| D5 | 6 | 9 | 5,54 (10,34) | 2 (367) | +9,3% a +17,1% |
| D11 | 41 | 6 | 6,57 (23,56) | 4 (5.466) | −134,0% a +47,9% |

`ΔOKLab×100` é apenas uma métrica de avaliação, calculada após conversão para cores de tela; não é o algoritmo atual de quantização. A alteração negativa significa aumento da amplitude medida naquele padrão, não “contraste negativo”. A prancha separa ORIG, BGR9 (perda de conversão), PAL15 (perda de seleção), COMPILED e RECON (verde indica igualdade exata). A transparência é desenhada em fundo escuro apenas para visualização; não afirma que esse fundo seja cor CRAM opaca.

![Prancha PAL.01 dos autotiles D1, D2, D5 e D11](../experiments/md08-real-rtp-graphics/out/captures/pal01-map0002-palette-audit.png)

## Contratos preparados para PAL.02

A API futura precisa receber pedidos associados à cena (asset, região/tile 8×8, cores válidas, transparência, prioridade semântica e bancos permitidos), antes de escolher as cores finais; emitir atribuição de banco por referência de tile; manter ordenação e tie-break determinísticos; e publicar reconstrução/relatório de custo junto do pacote compilado. Não deve codificar associação permanente entre banco e categoria de asset. Fundo global, restrições de raster e animação devem ser opções/contratos explícitos, condicionados à composição real.

**Próxima alteração mínima (PAL.02):** introduzir tipos de entrada/saída versionados para pedido de paleta por cena e tile 8×8, incluindo transparência, prioridade, banco atribuído e diagnóstico. Ligar o contrato a um único compilador/pipeline de prova sem mudar o resultado da PAL.01; depois decidir o algoritmo perceptual/agrupamento com métricas e golden fixtures. OKLab como quantizador, dithering, Color Cycling, Shadow & Highlight, H-Blank e format de descritor binário ficam fora desta PAL.01.
