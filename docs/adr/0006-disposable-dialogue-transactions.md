# ADR 0006 — Transação de diálogo somente em cópia descartável

- **Status:** aceita para experimento R04; uso em projeto real bloqueado
- **Data:** 2026-12-12
- **Escopo:** uma substituição de linha `ShowMessage_2` via MCP/Codex

## Contexto

O preview do Project Core já produz bytes determinísticos em memória para uma operação tipada de diálogo e o transaction store consegue guardar um bundle externo. A primeira aplicação exige que o fluxo seja reversível, isolado da instalação/projeto do usuário e vinculado a approval humana específica. O processo MCP padrão e a configuração Codex `sgd-maker` já autorizada para leitura não podem ganhar escrita implicitamente.

## Decisão

- Implementar somente `event.message_line.replace` em um único `MapNNNN.lmu`. Criação de NPC, alteração de posição, LDB/LMT, recursos, shell e acesso a outras pastas continuam indisponíveis.
- Manter `change_set_preview` read-only. `change_set_stage` exige `--staging-root` fora do projeto. `change_set_recover`, approval, apply e undo só entram no catálogo quando o mesmo processo recebe `--write-root` exatamente igual à única raiz de projeto e essa raiz tem um marcador local de cópia descartável. Sem write root, recovery retorna indisponível antes de abrir a raiz do projeto. A configuração MCP normal permanece inalterada.
- Recalcular proposta e ChangeSet pelo Project Core ao aprovar e ao aplicar. Comparar recibo staged, identidade/revisão, operação, arquivo, bytes e hashes. Uma alteração coordenada do payload e manifesto não substitui o plano recomputado.
- Usar uma confirmação Codex nova por chamada para `change_set_recover`, `change_set_approve`, `change_set_apply` e `change_set_undo` via `approval_mode="prompt"`. MCP annotations não são autorização. O servidor não afirma autenticação criptográfica da identidade; a chamada só é confiável quando o cliente Codex exige confirmação interativa.
- Recusar apply/undo enquanto processo RPG Maker 2003/Test Play estiver ativo. Criar backup/journal fora do projeto, gravar um único LMU por arquivo temporário no mesmo diretório e rename atômico, fsync, readback e revisão completa. Recovery pode remover esse temporário da raiz da cópia e reconciliar journal pelo hash do LMU e revisão completa observada. Recovery nunca repete apply/undo; se a revisão não corresponde ao estado anterior ou planejado, falha fechado.
- Permitir undo apenas se a revisão completa atual for a revisão aplicada registrada e o LMU ainda tiver o hash planejado. Mudanças externas tornam undo recusado; não sobrescrever dados concorrentes.
- Separar evidência de integridade textual da passabilidade. Auditoria estrutural/liblcf e hashes podem provar o estado dos bytes; abertura/salvamento/reabertura e Test Play no RPG Maker seguem obrigatórios para homologar a fala. Um resultado de dimensões/posição não prova movimento.

## Alternativas consideradas

- **Escrita disponível na conexão MCP comum:** rejeitada porque ampliaria a capacidade do servidor já usado em projetos reais e aumentaria risco de erro de seleção.
- **Approval como simples argumento/hash enviado pelo modelo:** rejeitada como única barreira porque um campo no JSON não prova confirmação. A confirmação interativa do Codex é requisito da conexão opt-in.
- **Serialização ampla com liblcf ou clonagem de NPC:** rejeitada para esta evolução; round-trip geral e herança de comportamento não estão homologados. O ChangeSet continua limitado a uma linha existente e usa o editor original como fonte de verdade.
- **Aplicação automática após preview:** rejeitada; preview, stage, approval, apply e undo são chamadas separadas e não equivalentes.

## Consequências e gates

- Testes automatizados cobrem escopo, editor aberto, recibo divergente, bundle alterado, revisão obsoleta, concorrência, interrupção e edição externa antes do undo. Os testes da fronteira MCP verificam que recovery sem write root não abre a raiz e que timeouts/falhas de approval, apply, undo e recovery informam incerteza, exigem retry/reconciliação confirmados e proíbem replay automático de apply/undo.
- A estratégia de validação em clone foi exercitada. No ciclo R03, clones separados receberam a abertura visual e Test Play antes/depois do Undo; na validação R01 de 2026-12-12, outro clone foi salvo, fechado e reaberto. O editor normalizou somente metadados locais do LMT e o nome do descriptor. A continuação de R01 confirmou em Test Play Inti, Lenne e Guardião QA, além da transferência para Basement. ALEX página 2 e as páginas do `Auto Process` ainda não foram vistas em jogo; passabilidade abrangente continua sem homologação e batalha está `NOT_RUN`. A raiz transacional e o projeto original permaneceram inalterados.
- O Codex Desktop participou do ciclo R03 de uma linha: consulta, plano, staging, aprovação humana, apply, validação no editor/Test Play e Undo. H01–H07 passaram somente para essa operação limitada em cópias descartáveis; isso não libera escrita em projetos reais nem comprova outros eventos ou autoria ampla.
- **Atualização R04-HARDEN — 2026-12-13:** recibo de approval v1.1 e contexto de confirmação vinculam connection name, raiz canônica, nome/ID/revisão do projeto, ID da transação, operação e hashes. Approval usa commit atômico; falhas mutáveis retornam efeito indeterminado e apply/undo nunca são repetidos automaticamente. Recovery MCP é direcionado e recusa acesso sem `--write-root`. Regressões novas encerram subprocessos com `SIGKILL` em oito pontos controlados: antes/depois do commit do recibo, durante o journal, após approval completa mas antes da resposta, apply antes/depois do rename e undo antes/depois de restaurar. O recovery do apply/undo interrompido é executado em subprocesso pelo dispatcher MCP; journal e hash/revisão reconciliam sem regravar o LMU. A perda da resposta do próprio recovery também tem teste de processo separado. Checkpoints só são compilados para testes. Confirmação humana nova por chamada continua obrigatória; nenhuma operação real foi aprovada ou executada.
- Recibos de approval v1.0 não podem ser migrados com segurança porque não vinculam conexão, raiz canônica nem nome do projeto; o código novo os recusa para operações mutáveis. A evidência local R03 v1.0 foi apenas lida: journal `undone`; o recibo e o staging foram preservados sem alteração.
- Até essas evidências, a capacidade é apenas experimental em cópia descartável. Projetos reais, integração interna do editor e Hermes permanecem fora do escopo.

## Atualização dos gates R01 — 2026-12-13

O fluxo nativo de `EV0002` em Brian's House confirmou no RPG Maker as duas páginas de `Auto Process` do mapa 3 para variável 100=1 e 2; com valor 0 nenhuma delas foi ativada. A matriz de movimento agora registra quatro observações pontuais de terreno, evento/página condicional e parede, sem alterar a decisão de que passabilidade geral permanece desconhecida. Fixture-base, clone QA restaurado, raiz R03 e projeto original coincidem com os inventários iniciais. O Battle Test ainda não concluiu: `Tools → Database` abriu uma janela preta no Proton sem controles visíveis após 10 segundos; ver [QA_FIXTURE_R01.md](QA_FIXTURE_R01.md). Portanto, R01 permanece `IN_PROGRESS`; a homologação delimitada R03 não muda.
