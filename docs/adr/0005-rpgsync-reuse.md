# ADR 0005 — Reaproveitamento de rpgsync e autoria avançada

- **Status:** rpgsync aceito como referência diferencial e POC isolada; não adotado como dependência de produção
- **Data:** 2026-12-12
- **Escopo:** R03, transformações LCF e interfaces de autoria
- **Baseline:** `main@058c319`
- **rpgsync auditado:** release 0.3.2, commit [`daba8a1118d3753c9232ec91580fe27c28ce9bdb`](https://github.com/oulianov/rpgsync/tree/daba8a1118d3753c9232ec91580fe27c28ce9bdb)

## Decisão

Manter Rust/Project Core como fonte canônica das regras, contratos e capacidades do SGD Maker. rpgsync fica como dependência opcional de uma prova diferencial fora do produto. Não adicionar Python/rpgsync ao workspace, CLI, MCP, bridge ou plugin. A POC aceita a única operação do ChangeSet atualmente suportada, pede ao MCP validação da proposta e do plano Rust, calcula a saída com rpgsync em memória, exige o mesmo SHA-256 planejado pelo Project Core e grava apenas num diretório temporário externo. Divergência aborta antes de criar o arquivo staged. Nenhuma rota MCP chama a POC.

Não adotar `rpgsync sync`: o fluxo de sync gerencia scripts, histórico e arquivos de projeto e escreve LCF. Também não executar scripts de autoria como Python; a biblioteca compila DSL usando `ast.parse` e traduz chamadas tipadas. A POC recebe JSON de ChangeSet, não interpreta scripts gerados por agentes.

Remover a operação de clonar NPC. A cópia binária de um evento herda páginas, condições, gráficos, comandos e comportamento do template; validar apenas nome, posição e linha de diálogo não representa nem aprova esses comportamentos. A autoria de NPC/páginas condicionais fica indisponível até existir um contrato tipado que declare esses campos e testes próprios de preservação/semântica.

## Comparação técnica

| Opção | O que oferece | Limites encontrados | Decisão |
|---|---|---|---|
| Rust/Project Core | Regras do domínio, identidade/revisão, ChangeSet tipado, parser lossless próprio, validação e preview MCP compartilhados. Não traz Python ao produto. | Escrita de projeto permanece bloqueada pelos gates do editor/Test Play e transação. | Fonte canônica; suportar apenas operações validadas. |
| liblcf 0.8.1 | Leitura e escrita de modelos C++ LDB/LMT/LMU, XML e ferramentas de inspeção/readback; útil como verificador independente. | Não oferece ABI C estável consumível diretamente pelo Rust; a conversão estrutural descarta chunks de IDs desconhecidos. Sem round-trip integral, não substitui o writer lossless. | Usar para readback/testes e continuar auditoria; não como writer de produção. |
| rpgsync 0.3.2 | Parser/serializador LCF Python com chunks crus, DSL tipada para comandos, condições/choices, scripts de mapas e tabelas do banco. Testes upstream e comparação local cobrem estruturas RM2K/RM2K3. | API Python interna, dependências/runtime adicionais e integração direta de sync com arquivos do projeto. Mutation de nested structs exige marcar o pai dirty para emitir o chunk. Cinco testes upstream de banco não executaram por faltar o jogo `TestGame` nas fixtures do checkout. | Referência e backend opcional da POC diferencial; sem dependência de produção. |
| EasyRPG Player | Interpretador RPG Maker 2000/2003 que consome liblcf e ajuda em investigação de runtime/formato. | É um player, não camada de autoria nem homologação do RPG Maker Steam original. | Referência complementar; não substitui editor nem Test Play original. |

## Testes diferenciais na fixture QA

Todos os ensaios gravaram somente em cópias/pastas temporárias. Hashes de origem da fixture foram verificados antes/depois; nenhum projeto privado, editor, patch ou runtime foi alterado.

1. **Round-trip sem edição:** 5/5 arquivos (`RPG_RT.ldb`, `RPG_RT.lmt`, `Map0001.lmu`–`Map0003.lmu`) retornaram bytes idênticos após parse/serialize rpgsync.
2. **Chunks desconhecidos:** chunks-sentinela foram inseridos em cópia nos containers root, Event e EventPage. Eles sobreviveram a uma edição de diálogo quando os pais foram marcados dirty. A mutação direta de filho sem atualizar o estado dirty do pai omitiu chunks aninhados; essa armadilha exige chamadas tipadas explícitas e impede confiar em alteração informal do grafo.
3. **Diálogo com acentos:** `Olá, viajante! — Café.` foi codificado em Windows-1252; os 10 eventos não alvo permaneceram binariamente iguais no mapa de ensaio.
4. **NPC novo:** a DSL criou evento ID 12 sem clonar outro, com duas páginas, condições em switches 1 e 2, diálogos, escolhas e comandos de switch/variável (10 comandos no total). Os 10 eventos antigos não afetados foram comparados byte a byte.
5. **Páginas condicionais:** as duas páginas foram lidas de volta com as condições e comandos previstos.
6. **Banco de dados:** um registro Actor novo (ID 2, `Ator QA`, nível final 99) foi compilado por tabela tipada e adicionado à cópia da LDB.
7. **Readback independente:** `lcf2xml`/liblcf 0.8.1 leu diálogo acentuado, evento e página condicional no LMU, além do novo Actor na LDB. IDs, nomes e campos testados estavam na saída.
8. **Arquivos e compatibilidade:** o round-trip cobriu LDB, LMT e LMUs; a mutação diferencial foi exercitada sobre projeto RM2K3 derivado do sample da instalação Steam. Isso demonstra compatibilidade estrutural com esses arquivos, não abertura no editor original, passabilidade nem Test Play.

Versão upstream: o README do rpgsync declara suporte a RPG Maker 2000/2003 antigo e Steam 1.12a. O teste local usou uma cópia QA baseada no Steam Sample e arquivos já reconhecidos pelo Project Core. Não se conclui que todos os patches, runtimes ou projetos reais são compatíveis.

## Licença e dependências

O commit avaliado declara licença MIT. O SGD Maker não copia nem distribui código do rpgsync; a POC importa a biblioteca instalada em um ambiente Python externo. Uma adoção futura ainda deverá preservar a atribuição MIT e manter os avisos da distribuição. O `pyproject.toml` requer Python `>=3.11` e declara `pydantic>=2.14.0`, `rich>=15.0.0`, `ruff>=0.16.10` e `typer>=0.27.3`; pytest/pytest-xdist e ty entram no grupo de desenvolvimento. Isso adicionaria um runtime Python e uma cadeia de pacotes ao produto Rust, um custo não necessário para a única transformação atualmente homologada no core.

### Suíte upstream

Checkout fixado no commit acima; Python 3.11 e dependências isoladas em `/tmp`. Resultado de `pytest -q -n 4 --ignore=tests/test_venv.py`: **478 passaram, 120 foram pulados e 5 falharam** porque os testes `test_database.py` dependem de `tests/TestGame/TestGame-2000` e `TestGame-2003`, ausentes do checkout. Não houve falha de assertiva nas demais áreas; a suíte upstream completa permanece parcialmente não verificada. Os cinco testes não foram marcados como aprovados.

## POC ChangeSet → rpgsync

`scripts/smoke_mcp_qa_fixture.py --rpgsync-poc` acrescenta um modo opcional ao smoke existente. Ele primeiro chama `project_inspect`, `proposal_validate` e `change_set_preview` no MCP da fixture. A POC aceita apenas `event.message_line.replace`, confere o hash de entrada atual, altera a linha tipada usando o parser/writer rpgsync, compara o SHA-256 de saída com o plano Rust, lê de volta com rpgsync, compara eventos não afetados e grava o arquivo somente em `TemporaryDirectory` externo. Com `SGD_MAKER_LCF2XML`, também exige readback liblcf. A raiz temporária é removida ao terminar e o script confirma o hash da origem.

Reprodução após compilar o MCP release e disponibilizar a revisão auditada do rpgsync no `PYTHONPATH`:

```sh
git clone https://github.com/oulianov/rpgsync.git /tmp/sgd-maker-rpgsync
git -C /tmp/sgd-maker-rpgsync checkout daba8a1118d3753c9232ec91580fe27c28ce9bdb
python3 -m venv /tmp/sgd-maker-rpgsync-venv
/tmp/sgd-maker-rpgsync-venv/bin/pip install -e /tmp/sgd-maker-rpgsync

PYTHONPATH=/tmp/sgd-maker-rpgsync \
PATH="/tmp/sgd-maker-rpgsync-venv/bin:$PATH" \
LD_LIBRARY_PATH="$HOME/.local/lib" \
SGD_MAKER_LCF2XML="$HOME/.local/bin/lcf2xml" \
python3 scripts/smoke_mcp_qa_fixture.py \
  --project "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture" \
  --rpgsync-poc
```


A POC não está conectada ao MCP normal e não persiste nem aplica staging. A comparação exata de hashes é evidência experimental para a operação testada, não autorização para escrita ou prova de segurança geral do rpgsync.

## Riscos e gates mantidos

- Os testes de criação de NPC/páginas e Actor exercitam rpgsync diretamente, não uma nova capacidade MCP de produção.
- A POC é deliberadamente de escopo único (uma linha existente, uma página/comando e quatro encodings allowlisted); não valida NPC novo nem grava LDB/LMT.
- Os testes upstream de DB requerem fixtures que não puderam ser executadas. Completar essas fixtures é pré-requisito para reconsiderar rpgsync como dependência de runtime.
- Nenhum teste diferencial substitui abrir/salvar/reabrir a fixture, movimentar/interagir e executar Test Play no RPG Maker Steam. No registro de 2026-12-12, R01 ainda estava `IN_PROGRESS`; o resultado final R01-QA-FINAL foi atualizado abaixo e não declara passabilidade integral.
- R02/editor interno permanece bloqueado: o Maniacs Patch 241028 anuncia formato de plugin de editor, mas as fontes estudadas não definem ABI geral, seleção de projeto/evento e ciclo de save/reload. DynRPG é um SDK do runtime RPG_RT v1.08 patchado; não prova ABI do editor Steam. Não instalar patch nem modificar executáveis.
- Estado histórico desta auditoria: naquele momento a escrita não estava homologada. A atualização posterior limita a homologação R03/R04 a uma substituição de uma linha de diálogo em cópia descartável; isso não valida o rpgsync como dependência operacional nem libera escrita em projeto real.

## Estado atual — 2026-12-13

- O ensaio diferencial continua sendo referência de QA; Rust/Project Core permanece canônico e rpgsync não foi adicionado como dependência do produto.
- H01–H07 foram concluídos para a operação única `event.message_line.replace` em cópias descartáveis. R01-QA-FINAL está `PASS` no escopo de `docs/QA_FIXTURE_R01.md`; a matriz ampla de passabilidade permanece parcial na trilha R07. A aba Troops ainda apresenta a diferença histórica entre Proton e Wine, sem causa raiz confirmada, mas isso não invalida o Battle Test básico concluído sob Wine 10.0.
- A autoria externa pelo Codex usando MCP não depende de R02. R02 continua `BLOCKED` somente para plugin integrado ao editor, contexto selecionado e callbacks de save/reload.

## Referências

- [rpgsync README](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/README.md), [LCF parser/writer](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/rpgsync/lcf.py), [script DSL](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/rpgsync/script.py), [database tables](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/rpgsync/database.py), [sync flow](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/rpgsync/sync.py), [MIT license](https://github.com/oulianov/rpgsync/blob/daba8a1118d3753c9232ec91580fe27c28ce9bdb/LICENSE).
- [EasyRPG liblcf](https://github.com/EasyRPG/liblcf), [EasyRPG Player](https://github.com/EasyRPG/Player), [Oulianov Editor](https://github.com/oulianov/Editor), [DynRPG](https://github.com/CherryDT/DynRPG), [Maniacs Patch 241028 announcement](https://bingshan1024.github.io/steam2003_maniacs/).

## Follow-up — isolamento de timeout do MCP

A auditoria do refresh encontrou uma exceção ao isolamento: `project_refresh` usava `spawn_blocking` e segurava o lock do estado enquanto reabria o projeto. Um timeout podia deixar a thread trabalhando e bloquear chamadas seguintes. O servidor agora mantém apenas a identidade/revisão autorizada em memória e encaminha também o refresh ao processo filho que atende as demais ferramentas. O timeout de 55 segundos encerra o filho; o worker verifica identidade e revisão antes do despacho. A revisão só é adotada depois de uma resposta válida e não pode sobrescrever um refresh concorrente mais novo.

O teste MCP inicia um processo filho bloqueante, espera o timeout curto e confirma que ele não conclui o trabalho depois do cancelamento. O teste de refresh cobre troca de revisão, argumentos de seleção de projeto, identidade divergente e resultado concorrente obsoleto. O smoke MCP da fixture exercita `project_refresh`, staging/recovery e a POC rpgsync. Nos três modos, os seis hashes documentados da fixture permaneceram iguais; a saída diferencial bateu com o SHA-256 do plano Rust e teve readback por rpgsync e liblcf. O teste de GUI, salvamento pelo editor, movimento/interação e Test Play continuam pendentes conforme R01.

## Preparação tipada para NPC criado do zero

A criação futura deve ser uma operação `event.npc.create` sem `source_event_id` e sem clonar template. O contrato terá de declarar identidade/nome e coordenadas do evento, alocação de ID sem colisão e ao menos uma página completa. Cada página precisa representar explicitamente condição (switches, variável, item, ator e timers), gráfico (arquivo/índice, direção, padrão e transparência), tipo/frequência/velocidade e rota de movimento, trigger, camada/prioridade, animação, sobreposição e a lista ordenada de comandos com indentação e parâmetros tipados. Valores padrão também precisam estar no contrato ou no schema versionado; omissões não podem herdar estado de outro evento.

O schema de autoria semântica existente continua sendo apenas um draft e não fornece todos esses campos. O próximo passo seguro é definir o DTO tipado e sua semântica usando o construtor de DSL do rpgsync como referência, sem expor capacidade MCP de escrita. Antes de preview de produção, comparar criação desde bytes-base mínimos em cópias temporárias, testar round-trip e chunks sentinela, reler por liblcf e manter bloqueio até abertura/Test Play e undo no editor original. Isso não promove os testes upstream de NPC para suporte do produto.

## Limite atual de comandos de mensagem

A substituição atual cobre apenas uma linha de continuação `20110` (`ShowMessage_2`). Ela não edita a primeira linha em `10110` (`ShowMessage`), nem opções `10120`, face `10130`, escolhas `10140`/`20140`/`20141` ou entrada numérica `10150`. O runtime EasyRPG confirma que esses comandos compõem uma caixa de mensagem; seu comportamento não foi homologado no RPG Maker Steam. Uma expansão deve modelar o grupo e suas relações, preservar comando/código/ordem/indentação e continuar sujeita à verificação de encoding e Test Play.
