# ADR 0006 — Transação de diálogo somente em cópia descartável

- **Status:** R04-HARDEN aprovada na fronteira de código; ChangeSet experimental restrito a cópias descartáveis; uso em projeto real bloqueado
- **Data:** 2026-12-12
- **Escopo:** uma substituição de linha `ShowMessage_2` via MCP/Codex

## Contexto

O preview do Project Core já produz bytes determinísticos em memória para uma operação tipada de diálogo e o transaction store consegue guardar um bundle externo. A primeira aplicação exige que o fluxo seja reversível, isolado da instalação/projeto do usuário e vinculado a approval humana específica. O processo MCP padrão e a configuração Codex `sgd-maker` já autorizada para leitura não podem ganhar escrita implicitamente.

## Decisão

> **Atualização de política — ADR 0011:** as confirmações por ferramenta descritas neste ADR continuam sendo o modo manual padrão. A exceção `QA_AUTOMATIC` existe somente para a conexão QA dedicada e cópias descartáveis marcadas; consulte [ADR 0011](0011-qa-automatic-disposable-mode.md). Projetos reais permanecem protegidos.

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
- A estratégia de validação em clone foi exercitada. No ciclo R03, clones separados receberam a abertura visual e Test Play antes/depois do Undo; a validação R01 usou clones descartáveis e preservou as raízes protegidas. Os registros de 2026-12-12 descrevem o estado parcial de então; o adendo final abaixo registra R01-QA-FINAL. Passabilidade abrangente continua fora do escopo transacional e pertence à trilha R07.
- O Codex Desktop participou do ciclo R03 de uma linha: consulta, plano, staging, aprovação humana, apply, validação no editor/Test Play e Undo. H01–H07 passaram somente para essa operação limitada em cópias descartáveis; isso não libera escrita em projetos reais nem comprova outros eventos ou autoria ampla.
- **Atualização R04-HARDEN — 2026-12-13:** recibo de approval v1.1 e contexto de confirmação vinculam connection name, raiz canônica, nome/ID/revisão do projeto, ID da transação, operação e hashes. Approval usa commit atômico; falhas mutáveis retornam efeito indeterminado e apply/undo nunca são repetidos automaticamente. Recovery MCP é direcionado e recusa acesso sem `--write-root`. Regressões novas encerram subprocessos com `SIGKILL` em oito pontos controlados: antes/depois do commit do recibo, durante o journal, após approval completa mas antes da resposta, apply antes/depois do rename e undo antes/depois de restaurar. O recovery do apply/undo interrompido é executado em subprocesso pelo dispatcher MCP; journal e hash/revisão reconciliam sem regravar o LMU. A perda da resposta do próprio recovery também tem teste de processo separado. Checkpoints só são compilados para testes. A CI #106 aprovou a correção de worker no commit `b3606605d608e9ccdfddc54876f297a762692359`. Confirmação humana nova por chamada continua obrigatória; nenhuma operação real foi aprovada ou executada nesta hardening.
- Recibos de approval v1.0 não podem ser migrados com segurança porque não vinculam conexão, raiz canônica nem nome do projeto; o código novo os recusa para operações mutáveis. A evidência local R03 v1.0 foi apenas lida: journal `undone`; o recibo e o staging foram preservados sem alteração.
- A capacidade segue apenas experimental em cópia descartável. Projetos reais, integração interna do editor e Hermes permanecem fora do escopo.

## Estado parcial de R01 naquele ensaio — 2026-12-13

O fluxo nativo de `EV0002` em Brian's House confirmou no RPG Maker as duas páginas de `Auto Process` do mapa 3 para variável 100=1 e 2; com valor 0 nenhuma delas foi ativada. Naquele ensaio, a matriz de movimento registrava quatro observações pontuais e o Battle Test ainda não havia sido concluído: `Tools → Database` abriu uma janela preta no Proton sem controles visíveis após 10 segundos. Esse bloqueio foi contornado em uma sessão posterior com Wine 10.0; não se alteram aqui os limites da matriz de passabilidade.

## Estado atual R01-QA-FINAL — 2026-12-13

`docs/QA_FIXTURE_R01.md` registra **PASS** para os critérios delimitados de R01-QA-FINAL: abertura/salvamento/reabertura, NPCs, páginas condicionais, transferências, matriz representativa, Battle Test concluído sob Wine 10.0 e integridade dos projetos protegidos. A compatibilidade da aba Troops sob Proton e passabilidade integral permanecem limitações externas/fora daquele gate; a segunda continua em R07. A evidência da abertura de autotile ID 35/33 nos dois sentidos está em `docs/DEVLOG.md`; o clone e projeto original foram restaurados aos hashes de preflight.
