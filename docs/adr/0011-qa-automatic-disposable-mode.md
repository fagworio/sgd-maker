# ADR 0011 — QA_AUTOMATIC para cópias descartáveis

- **Status:** aceito e implementado; ciclo funcional R07-B04A homologado em cópia descartável
- **Data:** 2026-12-15
- **Escopo:** approval, apply, undo e recovery automáticos somente na conexão QA dedicada

## Contexto

Confirmações humanas individuais a cada chamada interrompem testes descartáveis
que já foram autorizados pelo usuário como uma unidade. Alterar apenas o modo de
aprovação do cliente não é suficiente: o MCP e o Transaction Store precisam
registrar qual política autorizou cada transação, sem produzir um recibo de
aprovação humana.

## Decisão

- Manter o MCP `sgd-maker` normal read-only e os processos de escrita sem a flag
  `--qa-automatic` no modo manual. A flag é explícita, desabilitada por padrão e
  só aceita `--connection-name sgd-maker-r03-qa`.
- No startup e antes de cada worker, exigir projeto com marcador descartável
  válido e raiz, staging e write-root canônicos sem componentes symlink. Projeto
  e staging ficam dentro de `~/.local/share/sgd-maker/qa-fixtures`; o write-root
  precisa ser exatamente o projeto e o staging precisa ser externo, sem
  sobreposição. Projetos fora da raiz, roots divergentes e a conexão normal
  são recusados.
- Reutilizar Project Core para revalidar proposta, ChangeSet, operação
  allowlisted, revisão, identidade, origem e hashes. A API MCP expõe schema e
  texto distintos no modo QA, com `authorization_sha256`; chamadas manuais
  preservam `approval_sha256` e o recibo humano existente.
- O Transaction Store persiste `qa_authorization.json`, content-bound à
  conexão, raiz, projeto, transação, proposta, operação, arquivo e hashes. O
  journal identifica `authorization_mode=qa_automatic` e o hash da autorização;
  `approval_sha256` fica ausente. As duas modalidades não podem coexistir ou
  reclassificar a mesma transação.
- Apply continua atômico, com backup, lock, editor fechado, readback, revisão
  completa e journal. Undo continua condicionado à identidade/revisão/hash
  aplicado. Recovery reconcilia hashes e journal sem repetir apply/undo. Falhas
  indeterminadas não são tratadas como autorização para replay.
- O cliente Codex declara `approval_mode="approve"` somente nas quatro
  ferramentas da conexão QA, depois de habilitar `--qa-automatic`. A conexão
  `sgd-maker` não recebe overrides nem flag. O `doctor` mostra valores
  declarados e divergência de processo, mas mantém aprovação efetiva do host
  como `UNVERIFIED` se não puder observá-la diretamente.
- A política QA não autentica uma pessoa nem fabrica decisão humana. A
  autorização explícita do usuário delimita cada lote de trabalho; o modo
  automático não pode ampliar esse escopo para outro projeto ou operação.

## Alternativas rejeitadas

- Reutilizar `HumanApprovalReceipt` com `approval_mode="approve"`: rejeitado,
  pois confundiria execução automática com aprovação humana.
- Criar servidor, assinatura, FIDO2/WebAuthn ou autorizador em lote: fora do
  requisito para fixtures descartáveis; o Transaction Store existente fornece
  persistência, hashes, backup, journal e recovery.
- Habilitar escrita no MCP normal ou permitir projetos fora da raiz QA: rejeitado.

## Validação e limites

Testes verificam recibo QA separado, ausência de recibo humano, apply/undo por
hash, recovery de apply interrompido sem replay, incompatibilidade de modos,
conexão dedicada, raiz, symlinks, configuração Codex e estado do `doctor`.
O ciclo funcional R07-B04A também passou pelo MCP oficial e pelo Test Play do
RPG Maker 2003. A transação preservada `tx-2fe7763f59d0acafa7f96c43` tinha um
bundle incompatível com o preview recalculado e permaneceu intocada. A
substituta `tx-910e0eab21cd2a770dd8dd8f` foi aplicada com recibo
`qa_automatic`; as duas falas foram vistas, incluindo a página condicionada ao
switch QA 5. O Undo oficial restaurou o mapa ao hash original
`sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`,
retornou à revisão
`sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`
e deixou 36 eventos, sem o evento 20. Evidências persistentes locais, incluindo
capturas e manifesto de hashes, estão fora do Git em
`~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/qa-auto-b04a-20261215T131955/evidence/`.

## Consequências

O QA descartável pode executar sem prompts repetitivos, mantendo recibos e
recovery auditáveis. Projetos reais permanecem sem escrita habilitada; expansão
do allowlist, mudança de raiz ou nova conexão exige outra decisão de produto.

## Autorização persistente de trabalho QA (2026-12-17)

O proprietário autorizou o `QA_AUTONOMOUS_MODE` como diretriz persistente de
execução: dentro da meta e da cópia descartável expressamente identificadas,
podemos preparar novas transações, validar, aplicar pelos mecanismos já
permitidos, executar o editor/Test Play, recuperar e desfazer sem repetir a
pergunta geral de autorização. Essa diretriz elimina pedidos conversacionais
redundantes. Em 2026-12-17, a autorização foi estendida ao ciclo técnico QA de
criação tipada de atores; a operação continua sujeita a opt-in QA, roots
canônicos marcados, allowlist exato e recibo técnico content-bound. Essa
ampliação não libera escrita genérica do LDB, não autentica a pessoa e não
cria recibos humanos.

Cada operação continua limitada ao caminho QA canônico e ao marcador válido,
com identidade, revisão, proposta, operação e hashes verificados pelo Project
Core/Transaction Store. O allowlist `qa_automatic` inclui agora
`database.actor.create` e `database.skill.create` tipadas além das operações já homologadas. Cada recibo
QA identifica expressamente `authorization_mode=qa_automatic` e
`human_approval_recorded=false`; aprovação narrativa continua exclusivamente
humana. A modalidade não remove os limites dos adaptadores, não ignora
permissões cruzadas e não declara Test Play por antecipação. O MCP normal
permanece somente leitura; projetos reais, fixture-base, instalação do RPG
Maker e memória narrativa canônica continuam fora do escopo. O usuário pode
revogar esta autorização de execução QA por instrução direta; operacionalmente,
remover `--qa-automatic` da conexão dedicada também desativa approval/apply/undo
automáticos no startup seguinte.

### Confirmação permanente de autonomia (2026-12-20)

O proprietário reafirmou a autorização para ciclos de engenharia e QA
autônomos em cópias descartáveis verificadas, incluindo metas futuras do
roadmap. Não se repetem perguntas conversacionais para operações rotineiras
incluídas na meta; staging, approval técnico, apply, Test Play, recovery e
undo continuam executados somente pelos mecanismos oficiais, com opt-in,
allowlist, identidade, hashes, backup e journal próprios. Esta confirmação não
expande o allowlist, não substitui confirmação nativa obrigatória do host,
nem torna uma execução QA equivalente a aprovação humana ou homologação
funcional. O escopo permanece revogável por instrução direta do proprietário.

### Consolidação do escopo QA (2026-12-20)

O proprietário autorizou autonomamente os ciclos técnicos em novas cópias QA
descartáveis marcadas, incluindo preparação, escrita tipada, homologação,
recovery e undo, sem perguntas conversacionais repetidas. Essa autorização
abrange somente operações já implementadas e presentes no allowlist efetivo;
ela não habilita uma operação MCP ausente, edição genérica de LDB, projeto
principal, fixture-base ou instalação Steam. A matriz normativa e as
precondições atualizadas ficam em `AGENTS.md`; o README resume os contratos
visíveis ao usuário.

O allowlist atual também inclui criações tipadas de classe, item, estado,
atributo, inimigo e grupo de monstros, além de ator, habilidade, diálogo/NPC e
renomeação ASCII de ator com evidência de encoding. A presença de uma operação
no allowlist autoriza somente o recibo técnico `qa_automatic` content-bound
para a chamada tipada validada pelo Project Core; não homologa campos,
referências, serialização, editor ou runtime. O processo precisa continuar
opt-in e validar caminho QA canônico, marcador, identidade/revisão, escopo,
bundle e hashes; backup, journal, atomicidade, readback e recovery sem replay
permanecem obrigatórios.

Esta consolidação alinha a decisão de 2026-12-15 com a diretriz permanente e
com as operações já implementadas. Não altera a política do host Codex, não
fabrica aprovação humana ou narrativa e não muda o status de homologação de
nenhuma operação.

### Extensão tipada para criação de ator (2026-12-17)

O proprietário autorizou ciclos QA técnicos autônomos em cópias descartáveis.
O MCP QA inclui `database.actor.create` no allowlist de aprovação técnica; o
Project Core valida também tipo do slot e bitsets de compatibilidade de ator e
classe para cada equipamento inicial. Permissão ausente, falsa ou malformada é
rejeitada. Essa autorização não muda transações já existentes entre os modos
humano e `qa_automatic`, não permite reaplicar bundle undone, não significa que
o perfil de ator esteja homologado e não concede aprovação narrativa. A etapa
editor/Test Play precisa comprovar cada campo escolhido.

Na revisão atual da fixture, a Exploradora ID 2 aceita Club 17 e Leather Armor
55; Wood Shield 44 e Bronze Helm 70 têm bit de permissão do ator ID 2 desligado
e não podem compor o perfil. O editor confirmou esses dois slots como `(None)`.
O ChangeSet deve omitir tais itens até que outra referência realmente
compatível seja identificada e verificada.
