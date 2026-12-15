# ADR 0012 — Perfil experimental de NPC com variáveis e condições de página

- **Status:** implementação em validação; Test Play e transação QA pendentes
- **Data:** 2026-12-15
- **Escopo:** R07-B04C, operações limitadas de variável em NPC de duas páginas

## Contexto

Os perfis homologados B04A e B04B cobrem uma troca por switch e escolhas em uma
página. A próxima evolução é contar interações e selecionar a página seguinte
por estado de variável, sem criar uma VM de eventos nem permitir parâmetros LCF
livres.

## Decisão

- Estender os contratos tipados Rust, Proposal/ChangeSet v1, schemas e validação
  MCP para `modify_variable` (`assign`, `add`, `subtract`), seis comparadores
  nativos e a conjunção switch ON + comparação numérica.
- No primeiro perfil de escrita, exigir duas páginas. A primeira é incondicional
  e executa uma mensagem seguida por uma alteração da variável existente; pode
  também ativar um switch QA existente. A segunda compara a mesma variável e,
  na forma composta, exige o mesmo switch ativado na primeira página. A forma
  switch-only de B04A continua preservada.
- Serializar Controle de Variáveis (`10220`) com sete parâmetros; usar os
  códigos tipados `0` (atribuir), `1` (somar) e `2` (subtrair). Codificar as
  condições nativas com flags de variável `4` e switch+variável `5`, e os
  operadores de comparação `0` a `5` na ordem `==`, `>=`, `<=`, `>`, `<`, `!=`.
- Restringir IDs a referências existentes no snapshot. Nesta primeira versão,
  valores e limiares aceitam apenas inteiros não negativos até 9.999.999;
  incrementos/decrementos exigem magnitude positiva. Operandos negativos,
  variável-para-variável, aleatório, multiplicação/divisão/resto, condições
  múltiplas além da conjunção suportada e mais de duas páginas permanecem fora.
- Manter o encoder lossless e a fronteira transacional existente. Preview e
  readback estrutural não homologam seleção de página ou refresh do runtime;
  a homologação depende do RPG Maker 2003 original em cópia descartável,
  incluindo matriz de estados, três interações, Undo e hashes restaurados.

## Consequências e gates

Os testes Rust exercitam os seis comparadores, as três operações e a validação
de referências. `lcf2xml`/liblcf 0.8.1 relê a estrutura gerada. Esses resultados
confirmam a forma serializada, mas não a semântica funcional no editor. A
prioridade entre páginas, a transição após alteração de variável, a saudação
nas duas primeiras interações e a fala de retorno na terceira permanecem gates
obrigatórios antes de marcar B04C como PASS.

O formato continua restrito a perfis; nenhum cliente pode criar comandos
arbitrários a partir dos novos tipos. O MCP normal permanece somente leitura e
o Transaction Store não ganha uma nova fronteira de escrita.
