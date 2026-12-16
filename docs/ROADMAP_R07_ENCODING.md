# SGD Maker — R07-ENC: encoding de texto em português

- **Prioridade:** P0
- **Estado:** **PASS limitado** para Windows-1252 na fixture, revisão e operações descritas
- **Baseline:** `main@7a41ecf177272f12bdef0f401808fdce91ca2864`
- **Data de homologação:** 2026-12-15
- **Dependências:** Project Core, ChangeSet, serializador lossless, Transaction Store e MCP QA existentes

## Critério de encerramento

R07-ENC encerra somente estes gates: evidência real de encoding do editor e
runtime; leitura/escrita explícita no Project Core, `lcf2xml` e serializador;
testes negativos de encoding; criação de NPC com as duas escolhas especificadas;
substituição de uma linha `20110`; readback; Test Play pelo RPG Maker original;
Undo e hash restaurado. Não depende de repetir R07-B04A/B/C/D e não os altera.
D05 continua uma evolução futura.

| Gate | Resultado limitado |
| --- | --- |
| ENC01 — bytes do editor e comportamento no runtime | PASS: amostra criada/salva pelo RPG Maker original em cópia descartável; Windows-1252 corresponde aos bytes e à tela de Test Play. `RPG_RT.ini` não declara encoding. |
| ENC02 — consistência Core/ChangeSet/conversor/serializador | PASS: encoding explícito e vinculado à revisão; declaração conflitante, perfil inválido ou stale bloqueia a evidência; codificação sem representação falha sem substituição silenciosa. |
| ENC03 — caracteres e limites | PASS para a bateria direcionada abaixo, mais os limites nativos de byte da operação. Não é uma suíte de conformidade Unicode. |
| ENC04 — criação de NPC e edição existente | PASS limitado ao NPC de duas escolhas/respostas e à substituição descritos abaixo, na fixture e versões registradas. |
| ENC05 — publicação | Documentação, schema e plugin atualizados; validação final e CI registradas no DEVLOG após publicação. |

## Evidência de encoding

- **Projeto:** `SGD Maker QA Fixture`; identidade
  `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`.
- **Revisão de origem:**
  `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
- **Declaração:** nenhuma chave de encoding em `RPG_RT.ini`; nenhuma chave foi
  adicionada como experimento.
- **Editor/runtime:** RPG Maker 2003 Steam 1.1.2.1; executáveis SHA-256
  `29d5b064e8d7453a092cba7c724348bc5a3e3f1b4218f3c53e9a32b3246e8d5c` e
  `418e710fd0b5e6affe6cabe2e34871399c5060a162cfbd4943a3376aa6e4994b`.
- **Conversor:** liblcf/lcf2xml 0.8.1. Ambiente visual: Wine 10.0, Xephyr `:100`
  a 1280×900 com Xauthority isolada.
- **Texto gravado:** `ÁÉÍÓÚ ÀÂÊÔÛ ÃÕÇ; áéíóú àâêôû ãõç!`; bytes hex:
  `c1c9cdd3da20c0c2cad4db20c3d5c73b20e1e9edf3fa20e0e2eaf4fb20e3f5e721`.
- **Pontuação gravada:** `€ “Sim!” — 50%`; bytes hex:
  `80209353696d2194209720353025`.
- **Amostra LMU** em clone separado: SHA-256
  `5e9beb10ae5c780aeb12c7c225abef7419a3976a069e66f79b27a54498788505`.
- **Perfil local** `~/.local/share/sgd-maker/qa-fixtures/encoding-evidence/r07-enc-windows-1252.json`, SHA-256
  bruto `8b4b98e39c4ab0b4f64267a42c9d93eff8c748858ed79ea251d560c8573a60dd`;
  `evidence_sha256` canônico retornado pelo Core:
  `4dc3118f7d96f9c11c3e77050c1089d38db5ab8c2722f153325257b8bb2bd64a`.
  O perfil vincula a identidade/revisão acima, LMU-fonte, manifesto, bins e
  capturas; o MCP QA o aceitou como `editor_runtime_evidence`.

Capturas de referência fora do Git:

- Editor após salvar a amostra: `evidence/editor-sample-saved.png`, SHA-256
  `c79230c960bd3ab63cfd449159e960cce9fc2d2dc9189032004cba7291979df2`.
- Test Play com saudação e probes: `evidence/testplay-guardiao-greeting-complete-crop.png`, SHA-256
  `73e9926094ccd523862c3176e7c519022769ee6452dc99fa53490323b2faa234`.
- Test Play com pontuação: `evidence/testplay-guardiao-special-punctuation.png`, SHA-256
  `802895ebf3164e0cfcff45ad6d20a2c980ddffa3526158fbee8fdc59c3419f63`.

## Implementação e guards

`project_encoding_from_ini` continua reconhecendo somente declarações
suportadas existentes. Quando não há declaração, a evidência local válida pode
definir encoding efetivo apenas se `project_id` e `project_revision` coincidirem
exatamente. Se a evidência conflita com o INI, está malformada ou está stale,
ela não libera texto não ASCII.

O loader fica no processo dedicado `sgd-maker-r03-qa` com `QA_AUTOMATIC`, não é
controlável por argumentos MCP do agente e limita arquivos de evidência ao
escopo QA. `project_inspect` mostra a origem e o hash. Preview e ChangeSet usam
essa mesma revisão; Project Core passa `--encoding` explicitamente a
`lcf2xml` e ao serializador. O serializador verifica round-trip de bytes e
retorna erro para caracteres não representáveis. Depois de apply, o perfil
anterior não serve para nova escrita; Undo segue a transação e backup oficiais.
O MCP normal permanece read-only.

Testes de implementação exercitam bytes exatos, acentos em maiúsculas/minúsculas,
agudo/circunflexo, til, cedilha, euro/aspas/travessão, valores UTF-8 não
representáveis em Windows-1252, label não suportada, encoding declarado
conflitante, perfil stale, limites em bytes (4096 para linha experimental e 16
para rótulo nativo de escolha) e preservação dos chunks/registros não editados.
Os valores usados no Test Play couberam em linhas e escolhas nativas sem corte.

## ENC04 — transações reais em QA

Raiz fonte descartável:
`~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/SGD Maker QA Fixture`.
O MCP release independente confirmou identidade/revisão e snapshot consistente;
`QA_AUTOMATIC` usou somente essa raiz. Não houve uso do catálogo Desktop
potencialmente stale para escrita.

### Criação de NPC do zero com escolhas

- `Map0002.lmu`, mapa 2 `Brian's House`; evento 20 em `(8,6)`, personagem
  `Guardião`, gráfico People2 índice 7, estacionário, trigger de ação.
- Saudação: `Olá, viajante!` / `Você está pronto para a missão?`.
- Rótulos: `Aceitar missão` e `Agora não`.
- Ramos: `Ótimo! Sua missão começa agora.` e `Até logo, viajante!`.
- Proposal, ChangeSet, preview, staging, leitura independente liblcf 0.8.1,
  autorização QA, apply atômico, cópia derivada para o editor/Test Play e Undo
  foram completados. Os 19 eventos anteriores foram preservados.
- Transação `tx-f614179cb31eb542b110b22b`: hash anterior
  `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`, aplicado
  `1dbc7b9cb85be4e6db2390fb84f320776fa1a549a8bfe10e09537080f5ab82b6`, depois
  Undo restaurou o hash anterior e o evento 20 deixou de existir.
- Test Play confirmou saudação completa, os dois rótulos, ambos os ramos e
  a exibição da pontuação especial. Capturas e hashes estão no DEVLOG.

### Substituição de uma linha existente

- `Map0002.lmu`, `ALEX`, evento 11, página 1, comando `20110`.
- `RPG Maker 2003 ver 1.12a Update has` foi substituído por `Olá, viajante!`.
- Transação `tx-ecc8bad69b31d288c6ff0c36`: hash anterior
  `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`, aplicado
  `0c6feeeb93a1dcb4d0292e1fe2f30255a21b15172de0334082c37d522d248e41`, depois
  Undo restaurou o hash anterior. O readback independente mostrou somente o
  nó XML da linha alvo diferente; 158 outros comandos foram preservados.
- O editor abriu o evento na cópia de validação e exibiu o texto acentuado; o
  Test Play mostrou `Olá, viajante!` e a linha original `been released!`
  imediatamente depois. Capturas em
  `line-edit-validation/evidence/editor-alex-accented-line.png` (SHA-256
  `fc9249079cb80898637e76609b79342b285c5bfb28674f499e8599f499dcfce8`) e
  `testplay-alex-accented-line.png` (SHA-256
  `016312f243bcd567f86702855477fc98d5acdc11b50dff83209515a531ead665`).

## Integridade, limites e pendências

Após os dois ciclos, os 48/48 hashes da raiz QA e os 7/7 arquivos do projeto
original protegido coincidiram com os manifestos anteriores. Editor/runtime
foram encerrados normalmente. Em cópias de validação, o editor renomeou o
descritor `.r3proj` e alterou `RPG_RT.lmt/active_node`; essas cópias são
descartáveis e não foram reutilizadas como raiz transacional.

**PASS limitado**: as evidências se aplicam à identidade/revisão QA e versão
explicitadas, ao Windows-1252 e às duas operações descritas. Não liberar
escrita não ASCII genérica, outros encodings/projetos, nomes além do caso,
comandos fora dos perfis, chunks opacos nem projetos reais. Não foi homologado
o carregamento do perfil pela conversa Codex Desktop. D05 permanece futuro.

Ver comandos e resultados de validação/CI no [DEVLOG](DEVLOG.md). A decisão
arquitetural está no [ADR 0016](adr/0016-editor-runtime-encoding-evidence.md).
