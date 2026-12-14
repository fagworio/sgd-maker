# ADR 0007 — Candidato de NPC tipado somente em memória

- **Status:** Implementado no Project Core e exposto em MCP somente leitura; sem escrita LCF
- **Data:** 2026-12-14
- **Escopo:** R07-B01, primeira representação semântica de um NPC novo

## Contexto

O analisador R07 já determina ocupação, entrada e acesso a uma posição adjacente
quando os dados do mapa e o estado de runtime são conhecidos. A autoria do
primeiro NPC não deve clonar um evento existente: isso carregaria comandos,
condições e rotas que não foram solicitados. Também não há evidência suficiente
para serializar um evento novo em LCF sem round-trip e Test Play próprios.

## Decisão

- `ProjectSession::plan_npc_candidate` aceita identidade/revisão atuais, mapa,
  ID novo, nome, coordenada, camada, origem, estado de runtime e gráfico
  opcional.
- O Project Core deriva uma única página incondicional, estacionária, com
  trigger de ação e lista de comandos vazia. A ausência de comandos é explícita:
  não afirma interação funcional; a interação visual será verificada no gate
  R07-B03.
- O plano exige ID único, dimensões conhecidas, posição desocupada, gráfico
  referenciado especificamente como `character_name` no inventário semântico,
  nome de arquivo simples de até 255 bytes, índice de charset entre 0 e 7,
  estado de runtime de até 1024 entradas, e resultados `PASSABLE` para ocupação, entrada e acesso de
  interação. `UNKNOWN` e
  `BLOCKED` recusam o plano.
- O resultado inclui um resumo hash dos eventos preexistentes antes/depois da
  construção e só é retornado quando os hashes coincidem. O snapshot é emprestado
  imutavelmente; nenhum evento existente é clonado ou alterado.
- `npc_candidate_plan` é uma ferramenta read-only do MCP existente, ligada ao
  Project Core e limitada a 16 KiB de argumentos. A operação retorna somente
  uma estrutura semântica em memória. Não produz bytes LCF, ChangeSet executável,
  staging, aprovação, apply ou undo. Qualquer uma dessas capacidades exige
  gates separados.

## Consequências

- O teste focal na fixture R01 pode demonstrar posicionamento e preservação dos
  registros sem editar o projeto.
- O candidato não é um NPC funcional em jogo: a página ainda não contém
  comandos de interação nem foi validada pelo RPG Maker original.
- A revisão do projeto protege o plano contra snapshots obsoletos. A integração
  MCP confirma identidade/revisão/snapshot e segue read-only; o plugin deve
  consultar o catálogo atualizado para usar a ferramenta.

## Evidência inicial

O MCP release read-only, iniciado com `--project` apontado à fixture R01,
retornou snapshot consistente para `Brian's House` (20×15), mapa 2. A posição
`(8,6)` foi `PASSABLE`; a entrada de `(8,5)` e o acesso de `(10,6)` até `(8,5)`
também foram `PASSABLE`. O plano em memória usou evento novo 20, camada `same`,
trigger `action` e sem gráfico. O teste focal confirmou 19 eventos existentes,
IDs intactos, hashes semânticos iguais e revisão de projeto inalterada. Os
hashes dos arquivos do projeto coincidiram antes/depois. Nenhum Test Play novo
ou NPC persistido é reivindicado.

## Integração read-only pelo MCP — 2026-12-14

`npc_candidate_plan` foi acrescentada ao servidor existente. A chamada real na
fixture R01 release read-only anunciou 16 ferramentas e retornou snapshot
consistente: projeto `sha256:412d45d8f5c15456e6984c68d5b2c88c52d55ded261585fbec42f0fd1b03f152`,
revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
O evento 20 em `(8,6)` teve ocupação, entrada e acesso adjacente via `(8,5)`
`PASSABLE`; os 19 eventos preexistentes mantiveram hashes iguais. O relatório
confirmou `memory_only`, `no_commands`, `lcf_bytes_created=false` e
`write_applied=false`. Todos os hashes dos arquivos da fixture permaneceram
iguais. O catálogo read-only cresceu de 15 para 16 ferramentas; os processos
com staging e escrita cresceram proporcionalmente sem mudança em suas regras.

Contratos negativos verificam escrita não tipada, entradas de runtime acima dos
limites, payload maior que 16 KiB e tentativa de usar referência não
`character_name` como gráfico. Não foi feita escrita ou abertura do editor.
