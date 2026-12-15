# ADR 0012 — Perfil experimental de NPC com variáveis e condições de página

- **Status:** homologação QA limitada concluída (2026-12-15)
- **Data:** 2026-12-15
- **Escopo:** R07-B04C, operações limitadas de variável em NPC de duas páginas

## Contexto

Os perfis homologados B04A e B04B cobrem uma troca por switch e escolhas em uma
página. B04C adiciona um contador de interações e seleção de página por variável,
sem criar uma VM de eventos nem permitir parâmetros LCF livres. A homologação
funcional limita-se ao perfil `add 1`, condição `>= 2` combinada com switch ON,
duas páginas e mensagens ASCII numa cópia QA descartável.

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
de referências. `lcf2xml`/liblcf 0.8.1 releu a estrutura aplicada. O RPG Maker
2003 Steam 1.1.2.1 confirmou no Test Play os estados `OFF/0`, `ON/1`, `ON/2` e,
após uma sondagem adicional, `OFF/2`. O Undo oficial restaurou o hash original
do LMU e o evento criado deixou de existir. Os detalhes e capturas estão no
[DEVLOG](../DEVLOG.md#r07-b04c04--homologacao-funcional-limitada--2026-12-15).

Este resultado é **PASS limitado**: os demais comparadores e operações não
foram homologados funcionalmente, o texto ASCII não confirma a codificação de
acentos, e varreduras de referências cobrem somente dados LCF convertidos,
nunca dependências de extensões externas. Nenhum projeto real foi escrito. O
perfil não libera novos usos fora da raiz descartável autorizada.

O formato continua restrito a perfis; nenhum cliente pode criar comandos
arbitrários a partir dos novos tipos. O MCP normal permanece somente leitura e
o Transaction Store não ganha uma nova fronteira de escrita. A operação de
homologação usou `QA_AUTOMATIC` apenas na fixture descartável. A conexão MCP QA
funcionou nesta sessão; autoria livre separada pela interface do plugin Codex
Desktop não foi validada por esse ensaio.
