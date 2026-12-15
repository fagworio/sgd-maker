# ADR 0010 — Perfil experimental de NPC com duas páginas

- **Status:** implementação corrigida; primeira transação desfeita após falha de Test Play; nova homologação pendente
- **Data:** 2026-12-14
- **Escopo:** R07-B04A, primeira visita e retorno condicionados por um switch existente

## Contexto

> O fluxo de confirmação por ferramenta descrito neste ADR é o modo manual padrão. A exceção descartável `QA_AUTOMATIC` e seu recibo de autorização não humano estão definidos em [ADR 0011](0011-qa-automatic-disposable-mode.md). Ela não altera a semântica das páginas nem libera projetos reais.

O primeiro NPC criado do zero foi homologado com uma página simples. A próxima
evolução precisa alterar o diálogo após a primeira interação, sem clonar eventos
nem transformar o ChangeSet em um interpretador aberto. O perfil deve continuar
usando o Project Core, o serializador lossless, o MCP e o Transaction Store já
existentes.

## Decisão

- Adicionar ao draft e ao `event.npc.create` uma sequência opcional de exatamente
  duas páginas. Sem `pages`, a operação simples já homologada mantém seu contrato.
- Aceitar somente página 1 incondicional com uma mensagem seguida da ativação de
  um switch, e página 2 condicionada ao mesmo switch ON com uma mensagem. Ambas
  mantêm a mesma referência gráfica, camada, trigger de ação e movimento
  estacionário. Página, ordem, condições e comandos são validados no Project
  Core; a proposta e o ChangeSet precisam conter páginas idênticas.
- A lista de comandos não aceita IDs ou parâmetros LCF arbitrários. A
  serialização usa `10110` para iniciar a mensagem, `20110` para o texto e
  `10210` para ligar um switch existente, com parâmetros `[0, switch_id, 0, 0]`
  (modo `0` = ON). Um teste verifica o vetor completo e o readback por `lcf2xml`.
  A condição switch-on usa os chunks de condição do schema LCF. O readback
  independente por `lcf2xml` confirma esses campos e a ordem dos comandos.
- A camada dentro do objeto de página usa os códigos RM2K3 `0` (abaixo), `1`
  (mesma) e `2` (acima), iguais aos aceitos pelo tipo Rust `NpcPageSpec`; a
  camada principal existente do NPC continua usando o enum textual do ChangeSet.
- Só referenciar switch presente no LDB. O switch não pode ser presumido livre
  por estar sem nome; a verificação de usos precisa abranger eventos de mapa,
  eventos comuns e condições de batalha da mesma revisão. Se não houver evidência
  de ausência de efeitos colaterais, não preparar a proposta para aplicação.
- Preview não grava bytes. Staging, autorização, apply e undo permanecem no fluxo
  transacional já existente, limitado à cópia QA. O modo manual usa confirmações
  humanas individuais; a execução B04A pode usar `QA_AUTOMATIC` conforme ADR 0011.
- O EasyRPG continua ferramenta opcional de QA, sem dependência no Project Core
  ou MCP de produção. O runner QA existente agora tem consulta `event_page`: o
  `MockGame` carrega o mapa, recebe estados explícitos, atualiza o evento e
  retorna a página ativa. Não executa o diálogo nem o comando de ativação de
  switch; a seleção da nova página e a troca automática ainda precisam de Test
  Play no RPG Maker original.

## Evidência atual

Na cópia QA conectada, `project_inspect` retornou snapshot consistente,
`project_id=sha256:0b136ce92e288791b2cf543bd1e1f1b31022f863085f93a4a934d0d60fa3fdab`
e revisão
`sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
`map_read(2)` identificou `Brian's House` (20×15), 19 eventos e ID livre 20.
`People2` aparece como referência gráfica existente. A posição `(8,6)` com
origem `(8,5)` e o gráfico People2 índice 7 passou por `npc_candidate_plan`:
ocupação, entrada e acesso adjacente `PASSABLE`, preservação dos 19 eventos e
nenhuma alteração aplicada. Consultas explícitas de candidato retornaram
`PASSABLE` com switch 1 tanto OFF quanto ON; isso mede o mapa atual antes de o
novo evento existir, não executa nem verifica a seleção das páginas novas.

Uma auditoria anterior da mesma identidade e revisão QA encontrou switch 1
existente sem referências em eventos de mapa, eventos comuns ou condições de
batalha. A lista MCP atual mostra switches 1–100 sem nomes. A confirmação da
seleção e do estado inicial para Test Play ainda é necessária.

Os testes `sgd-maker-project-core` passaram: 115 aprovados, 3 testes locais
ignorados; incluem perfil de serialização, rejeição de switch divergente/nulo,
referências inexistentes e compatibilidade sem `pages`. Testes com `lcf2xml`
precisam ser repetidos com o conversor explicitamente configurado nesta
validação. O schema agora declara a camada numérica de página correspondente ao
tipo Rust.

O helper EasyRPG compilado no checkout fixado em
`546b1bb690e9eafc0da8bd6e987bff517703e01b` leu o evento 11 existente em
`Brian's House` e retornou página ativa 1 para variável 100 igual a 0 e página
ativa 2 para variável 100 igual a 1. A consulta sem variável 100 foi rejeitada,
e os hashes de `RPG_RT.ldb`, `RPG_RT.lmt` e `Map0002.lmu` permaneceram iguais.
Isso confirma que o MockGame pode observar prioridade/seleção de página em
estados explícitos; não verifica a nova operação LCF de B04A nem executa o
switch após a primeira mensagem.

## Consequências e gates pendentes

- O escopo é limitado a duas mensagens e uma ativação de switch. Escolhas,
  variáveis, timers, movimentos, paralelismo e códigos genéricos ficam fora.
- A transação `tx-d13a4cf97cc9bc53ad2f45ec` passou por staging, approval e apply
  somente na cópia QA e foi desfeita pelo MCP oficial. No Test Play do RPG Maker
  2003 sob Wine/Xephyr, a primeira fala apareceu; depois dela, F9 mostrou o
  switch 1 `OFF`, e a segunda interação repetiu a primeira fala. A transição
  automática falhou; a fala de retorno não apareceu no Test Play.
- O EasyRPG Player `546b1bb` interpreta `ControlSwitches` com `mode == 0` como
  ON e `mode == 1` como OFF. A transação inicial gravou `[0,1,0,1]`, causando o
  estado OFF observado. O encoder foi corrigido para `[0,switch_id,0,0]` e um
  teste de regressão confere parâmetros e readback. A nova operação precisa de
  novo ChangeSet; a transação desfeita não pode ser reaplicada.
- O Undo retornou `state=undone`, `undo_verified=true` e restaurou
  `Map0002.lmu` de `sha256:ad628a42…e307854e` para
  `sha256:b24ea023…6ac810e4f`. `project_inspect` retornou a revisão inicial
  `sha256:0a691095…817f48fa5`, snapshot consistente e 36 eventos; `event_read`
  retornou `event_not_found` para o ID 20.
- A primeira chamada de Undo foi rejeitada porque o schema publicado tornava
  `confirmation_context` obrigatório sem incluí-lo em `properties`. A correção
  agora publica o mesmo objeto fechado usado por approval/apply, e um teste de
  catálogo verifica sua presença em `properties` e `required`.
- O primeiro ciclo B02/B03 continua válido para seu escopo, mas não há evidência
  de Test Play após o Undo; o retorno foi verificado reabrindo a cópia no editor.
- Codificação acentuada permanece não confirmada; esta amostra usa texto ASCII.
- Evidências gráficas da primeira fala, do switch 1 OFF e da fala repetida ficam
  fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b04a-2026-12-14/evidence/`.
- O editor abriu somente a cópia derivada do projeto, sob uma cópia privada da
  instalação e prefixo Wine em Xephyr `:100`. A única diferença de arquivo
  observada na cópia de validação foi a renomeação de `.r3proj`; os LCF ficaram
  iguais à cópia aplicada. A raiz transacional não foi aberta no editor.
