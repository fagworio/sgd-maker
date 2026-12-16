# ADR 0017 — Continuidade verificável da evidência de encoding

- **Status:** implementação e integração QA PASS limitado para duas operações consecutivas; Codex Desktop não verificado
- **Data:** 2026-12-16
- **Escopo:** R08 — manter evidência de encoding após transações verificadas
- **Relacionada:** [ADR 0016](0016-editor-runtime-encoding-evidence.md)

## Contexto

A evidência R07-ENC é vinculada ao `project_id` e à revisão exata. Isso evita
usar Windows-1252 por inferência depois de qualquer alteração, mas também deixa
o perfil obsoleto após uma transação oficial bem-sucedida. O Transaction Store
já registra identidade, revisão anterior, arquivo, hashes antes/depois,
operação, revisão aplicada e estado final; esses registros ainda não declaram
qual evidência de encoding validou a serialização.

Não é seguro aceitar apenas que o nome do projeto ou o `MapNNNN.lmu` coincida.
Uma edição externa, outra operação ou uma revisão intermediária não registrada
deve continuar invalidando a evidência.

## Decisão

Implementar continuidade como uma cadeia de recibos produzidos e verificados
pelo fluxo oficial de transação. O perfil original continuará imutável e
vinculado à revisão de referência. O Project Core poderá reportar a mesma prova
como efetiva em uma revisão posterior somente se todos os elos forem válidos:

1. O primeiro elo começa na identidade e revisão exatas do perfil R07-ENC, e a
   evidência original continua passando sua validação de bytes, artefatos,
   editor/runtime e Test Play.
2. Cada transação aponta para a revisão resultante do elo anterior, mantém a
   mesma identidade canônica e altera somente o arquivo LCF declarado no
   recibo.
3. O recibo vincula o hash original, o hash planejado, a operação tipada, o
   encoding e o resultado explícito
   `editor_runtime_evidence_matched` obtido no preview-base ou
   `editor_runtime_evidence_continuity_verified` obtido após resolver os elos.
4. A autorização e o journal pertencem à mesma transação e projeto; o estado
   final é `applied`, a revisão aplicada corresponde à revisão calculada pelo
   Project Core e o readback do arquivo coincide com o hash planejado.
5. O snapshot atual coincide exatamente com o fim da cadeia. Qualquer arquivo
   extra, elo ausente, revisão divergente, transação revertida/indeterminada,
   serialização sem prova ou edição externa torna o encoding `unverified`.

Somente operações tipadas que escrevem texto por meio do serializador
explicitamente informado poderão prolongar a cadeia. A allowlist inicial será
definida por testes; operações genéricas, clonagem, operações sem o marcador de
validação, manipulação direta de LCF e continuidade por mera semelhança de
hashes ficam excluídas. O `project_inspect` apresentará a origem como evidência
de runtime mais continuidade transacional, com hash do perfil-base e resumo da
cadeia verificável.

A continuidade não cria um novo teste de editor/runtime: ela prova que bytes
posteriores foram produzidos pelo serializador que usou o encoding já
homologado, dentro das fronteiras transacionais. Ela não transforma Windows-1252
em configuração global nem libera caracteres não representáveis.

## Integridade e confiança

O verificador deve ler recibo, autorização, journal, manifesto e arquivos de
staging pelo Transaction Store; não aceitar campos de continuidade enviados em
argumentos de ferramenta ou pelo conteúdo do projeto. Reutilizar validações
existentes de identidade, caminhos canônicos, revisão, hash, autorização e
readback. A cadeia será de leitura e não poderá recuperar, reaplicar, desfazer,
ou gravar arquivos durante `project_inspect`.

Se os dados necessários não estiverem disponíveis, forem antigos ou
inconsistentes, a resposta será conservadora: `effective=null` para texto
acentuado. Nenhum erro de leitura deve cair para ASCII/Windows-1252 como
fallback implícito.

## Plano de verificação

- Teste positivo: uma alteração de diálogo aprovada, aplicada e lida de volta
  prolonga o encoding para a revisão calculada.
- Testes negativos: alteração externa antes/depois do apply, perfil-base
  divergente, operação sem validação de encoding, estado `applying` ou
  `indeterminate`, journal adulterado, elo ausente/reordenado, hash/revisão
  incompatíveis, arquivo adicional alterado e Undo.
- Confirmar que a consulta é somente leitura, não toca a raiz do projeto e não
  altera o MCP normal para escrita.
- Homologar em cópia QA descartável; não inferir compatibilidade funcional do
  editor a partir do teste unitário.

## Estado

O preview inclui `encoding_serialization` v1 e o Transaction Store valida e
preserva o objeto no recibo/manifesto. O verificador read-only reconstrói
revisões anteriores do snapshot atual com os bytes `before.lmu`, verifica
autorização, estado aplicado, hash da saída e vínculo de cada revisão; rejeita
elos ausentes, ambíguos, interrompidos, alterados externamente ou adulterados.
Project Core aceita o contexto produzido pelo verificador e expõe origem,
revisão-base e IDs verificados em `project_inspect`; o próximo preview usa um
marcador de continuidade próprio. Testes de unidade cobrem duas aplicações
encadeadas, edição externa, bundle adulterado e vínculo de serialização. A
integração QA `tx-e9743b7ead318604e0d5168a` confirmou, em processo release
independente, preview com `editor_runtime_evidence_matched`, apply com backup,
substituição atômica/readback e inspeção por processo novo com
`editor_runtime_evidence_continuity` para um elo. O Undo oficial restaurou a
revisão-base e o hash original de `Map0002.lmu`; a inspeção voltou à origem
direta sem IDs ativos de continuidade. O hash aplicado foi idêntico ao da
substituição de ALEX previamente conferida no RPG Maker/Test Play conforme
ADR 0016, então não foi repetida essa execução funcional. Em seguida, duas
operações QA consecutivas (`tx-d64fb1b77981c3496ded7d23` e
`tx-c8fa902bc29331513e6c20dd`) foram aplicadas em revisões encadeadas. Uma
inicialização MCP nova verificou ambos os IDs; os Undos oficiais em ordem
inversa restauraram o hash e a revisão-base. A segunda saída foi relida por
liblcf 0.8.1, mas não foi aberta no RPG Maker nem executada em Test Play; isto
comprova a continuidade de encoding/transação e não a apresentação visual do
segundo texto. A conexão Codex Desktop segue sem `text_encoding` e não está
homologada.
