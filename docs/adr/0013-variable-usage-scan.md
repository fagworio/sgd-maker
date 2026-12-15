# ADR 0013 — Varredura conservadora de referências a variáveis

- **Status:** aceita para consulta read-only; seleção e uso transacional ainda pendentes
- **Data:** 2026-12-15
- **Escopo:** desbloqueio informativo de R07-B04C sem escrever no projeto

## Contexto

O perfil B04C precisa incrementar uma variável já existente. Antes, o MCP
fornecia apenas IDs e nomes e não permitia descobrir referências em páginas,
comandos ou common events. Escolher uma variável sem examinar esse uso poderia
alterar comportamento preexistente.

## Decisão

- Adicionar `variable_usage` ao Project Core e ao catálogo MCP normal. A
  consulta percorre as páginas de eventos convertidas de `RPG_RT.ldb` e dos
  mapas LMU, cobrindo condições de página, parâmetros numéricos de comandos e
  escapes `\\V[n]` em textos.
- Tratar qualquer igualdade numérica entre parâmetro de comando e ID de
  variável como `possible_reference_found`. Isso admite falsos positivos para
  evitar interpretar manualmente cada família de comandos nesta evolução.
- Retornar `no_references_found_in_complete_scan` somente quando a conversão
  cobrir todas as fontes LDB/LMU esperadas, o relatório semântico estiver sem
  diagnósticos, todas as auditorias estruturais LCF passarem sem chunks
  desconhecidos e a revisão permanecer estável. Falha ou cobertura incompleta
  resulta em `unknown_incomplete_scan`.
- Limitar as listas a 1–100 variáveis e a 20 localizações por ID. A resposta
  distingue ocorrência total de localizações truncadas e não aceita caminhos
  ou seleção de outro projeto.
- Manter o MCP e Project Core read-only. A ferramenta informa referências nos
  dados de evento LCF convertidos; não cobre extensões externas ao LCF, não
  decide que uma variável é semanticamente descartável e não cria/stageia uma
  proposta.

## Consequências

O processo MCP release iniciado somente com `--project` anunciou 17
ferramentas, sem stage/approval/apply/recovery/undo. Na fixture QA autorizada,
`project_inspect` manteve snapshot consistente e identidade/revisão iguais em
todas as chamadas; `project_validate` retornou `ok`. A varredura completa cobriu
quatro fontes LDB/LMU e 200 variáveis: 34 IDs tiveram uma ou mais referências
possíveis, 166 não tiveram referências nos dados convertidos e nenhum ficou
com estado desconhecido. Nenhuma variável foi selecionada para escrita e
nenhum draft, preview, staging ou operação transacional foi iniciado.

Testes positivos cobrem comandos de eventos e common events, condições de
página e escapes de variável. Casos negativos mantêm resultado desconhecido
para parâmetros opacos, auditoria estrutural incompleta, ID zero, limites de
paginação inválidos e argumentos de caminho. A serialização de B04C ainda
requer homologação de prioridade/refresh, matriz de estados, três interações,
Test Play no editor original, Undo e restauração de hashes.
