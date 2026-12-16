# ADR 0016 — Evidência vinculada para encoding de texto

- **Status:** PASS limitado em fixture QA descartável (2026-12-15)
- **Baseline:** `7a41ecf177272f12bdef0f401808fdce91ca2864`
- **Escopo:** R07-ENC; Windows-1252, uma identidade/revisão QA, criação de NPC com escolhas e substituição de uma linha `20110`

## Contexto

`RPG_RT.ini` da fixture não declara encoding. `Encoding=1252` não é uma chave
confirmada pelo editor original e autodetectar por idioma ou bytes seria uma
suposição insegura. O Project Core já exige que ChangeSet e serializador
concordem com o encoding; sem declaração válida, texto não ASCII deve continuar
bloqueado.

## Decisão

- Aceitar evidência de encoding somente como argumento local de inicialização
  do processo MCP QA dedicado. Ela não é um argumento de ferramenta controlável
  pelo projeto nem pelo agente.
- O perfil `project-encoding-evidence-v1` valida versão, identidade e revisão
  exatas, encoding homologado, amostra escrita pelo editor, igualdade entre texto
  e bytes, manifest, hashes dos executáveis e capturas do editor/runtime/Test
  Play. Caminhos e hashes dos artefatos são conferidos pelo loader QA; o perfil
  fica fora da raiz transacional.
- Para esta fixture, somente `windows-1252` foi comprovado. Uma declaração INI
  conflitante, evidência inválida ou revisão diferente impede seu uso. Depois de
  uma alteração de conteúdo, o perfil da revisão anterior fica obsoleto; Undo
  continua usando o backup e o fluxo transacional oficial.
- `project_inspect` informa `text_encoding.effective`, `source` e
  `evidence_sha256`. Preview exige o mesmo encoding. Project Core fornece o
  encoding explicitamente ao `lcf2xml` e ao serializador Rust. Texto não
  representável causa erro; não há substituição silenciosa.
- O editor e runtime originais continuam fonte de verdade. Nenhum INI, locale
  global, Wine ou instalação Steam foi alterado para fazer o perfil passar.

## Evidência e limite

No RPG Maker 2003 Steam 1.1.2.1, o editor gravou em uma cópia de referência
`ÁÉÍÓÚ ÀÂÊÔÛ ÃÕÇ; áéíóú àâêôû ãõç!` e `€ “Sim!” — 50%`. Os bytes no LMU
correspondem a Windows-1252. O Test Play mostrou `Guardião`, saudação com `Olá`,
`Você`, `está`, `missão`, as duas escolhas e as duas respostas; a tela de
pontuação mostrou euro, aspas curvas, travessão e `%`. A amostra e as capturas
estão fora do Git, em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-enc-20261215/`.

Foram executados dois ciclos separados em cópias descartáveis, ambos pelo MCP
release oficial em `QA_AUTOMATIC`, com staging, readback independente por
liblcf 0.8.1, apply, validação no RPG Maker/Test Play, encerramento normal e
Undo oficial:

1. `tx-f614179cb31eb542b110b22b`: NPC `Guardião` com saudação, duas escolhas e
   respostas. `Map0002.lmu`: `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`
   → `1dbc7b9cb85be4e6db2390fb84f320776fa1a549a8bfe10e09537080f5ab82b6` → hash
   original após Undo.
2. `tx-ecc8bad69b31d288c6ff0c36`: substituição de `ALEX`, mapa 2, evento 11,
   página 1, comando `20110`, de `RPG Maker 2003 ver 1.12a Update has` para
   `Olá, viajante!`. Hash: `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`
   → `0c6feeeb93a1dcb4d0292e1fe2f30255a21b15172de0334082c37d522d248e41` → hash
   original após Undo. Readback XML mostrou somente o texto do comando-alvo
   diferente; os outros 158 comandos permaneceram iguais.

O `evidence_sha256` canônico retornado pelo Project Core é
`4dc3118f7d96f9c11c3e77050c1089d38db5ab8c2722f153325257b8bb2bd64a`; o arquivo
JSON local tem SHA-256 bruto
`8b4b98e39c4ab0b4f64267a42c9d93eff8c748858ed79ea251d560c8573a60dd`. O perfil está
vinculado à identidade `sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`
e revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
O executável do editor tinha SHA-256
`29d5b064e8d7453a092cba7c724348bc5a3e3f1b4218f3c53e9a32b3246e8d5c`; o runtime,
`418e710fd0b5e6affe6cabe2e34871399c5060a162cfbd4943a3376aa6e4994b`. Versões:
RPG Maker/runtime 1.1.2.1, Wine 10.0, liblcf/lcf2xml 0.8.1.

Os 48/48 hashes do clone QA e os 7/7 do projeto real protegido coincidiram com
os manifestos anteriores ao ensaio. O editor foi aberto somente em cópias de
validação: numa delas renomeou o descritor `.r3proj` e alterou apenas
`RPG_RT.lmt`/`active_node`; esse efeito ficou fora da raiz transacional e do
projeto original. As capturas têm hashes no DEVLOG.

Este resultado **não** habilita Windows-1252 para outros projetos, revisões,
versões, operações ou payloads não convertidos; não prova Unicode geral nem
extensões fora dos chunks convertidos. A conversa/plugin Codex Desktop não foi
homologada com esse perfil local. Projeto sem declaração e sem evidência
correspondente continua com escrita não ASCII bloqueada.
