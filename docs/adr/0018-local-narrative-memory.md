# ADR 0018 — Modelo e armazenamento local de memória narrativa

- **Status:** aceito e homologado para o ciclo de memória local do R09; política de confirmação do host e Hermes Desktop não verificados
- **Data:** 2026-12-16
- **Escopo:** R09.01–R09.08
- **Relacionada:** [ADR 0003](0003-project-core-and-read-only-agents.md)

## Contexto

R09 exige distinguir fatos derivados do jogo, fatos aprovados pelo usuário,
sugestões, hipóteses, conteúdo obsoleto e decisões rejeitadas. Cada registro
precisa manter vínculo ao projeto, à fonte e à revisão. A integração do Codex
Desktop segue sem política de aprovação efetiva verificável, portanto esta
primeira etapa precisa ser útil sem expor operações MCP ou autorizar escrita no
projeto.

## Decisão

Adicionar `sgd-maker-narrative-memory` como crate independente e usar SQLite com
`rusqlite` e a biblioteca SQLite embarcada. O crate pode consumir o Project Core
para derivação semântica somente leitura, mas não depende do MCP, CLI ou bridge.
`ProjectId` é um SHA-256 canônico; todo acesso é obtido por
um handle de projeto e todas as consultas/referências internas incluem esse ID.
Registros guardam origem, referência de origem, revisão, estado, referências e
hash opcional da evidência.

O armazenamento expõe inserção, leitura e listagem filtrada/paginada. A inserção
aceita fatos de LCF/documento autorizado, sugestões de agente e hipóteses de
usuário/agente. A transição explícita de sugestão/hipótese para aprovada ou
rejeitada exige o hash completo esperado do registro, usa CAS em transação e
grava um evento no journal SQLite. Essa API não autentica a identidade humana;
o cliente deve obter confirmação direta antes de chamar a operação. No Unix,
exige diretório sem acesso de grupo/outros e limita o banco a `0600`. A
localização padrão do banco ainda não foi definida.

`derive_project_facts` lê um snapshot do Project Core, verifica identidade,
revisão, consistência e contagens, e produz um lote imutável vinculado à revisão.
`import_project_facts` persiste apenas lotes completos e sem diagnósticos, em
transação SQLite; uma repetição idêntica na mesma revisão é idempotente. A
migração v1→v2 adiciona referências a switches/variáveis; v2→v3 adiciona o
journal de decisões. A importação serializa escritores e recusa fontes LCF
ambíguas sem apagar registros.
Uma revisão diferente é recusada na importação comum; dados antigos são mantidos
até uma reconciliação explícita e nenhum arquivo LCF é alterado.

`ProjectMemory::reconcile_project_facts` é a operação explícita de atualização
para fatos derivados LCF. Ela exige lote completo e sem diagnósticos, revisão
nova, e uma revisão anterior esperada que corresponda a todos os fatos ativos
(compare-and-swap). Dentro de uma transação SQLite imediata, marca os fatos
LCF ativos anteriores como `stale`, importa a derivação nova e só confirma se
todo o lote foi persistido. Fatos anteriores permanecem consultáveis como
histórico; decisões e origens não LCF não são alteradas. Reconciliar para hash
anteriormente visto representa Undo sem replay nem inferir ordem temporal dos
hashes. Erros de validação ou persistência revertem a transação inteira. A API
não observa mudanças por conta própria e não reconcilia documentos narrativos.

`ProjectMemory::search` oferece busca textual por substring, filtros de tipo e
estado, ID de entidade/referência exato e ID interno de registro. O caller precisa
fornecer a revisão atual observada; cada resultado recebe uma classificação de
freshness computada sem mutar o banco. Resultados são ordenados e paginados por
ID crescente. O orçamento é medido nos bytes JSON dos hits, limitado a 32 KiB;
um primeiro resultado maior que o orçamento gera erro explícito em vez de ser
truncado. Consultas exigem filtro de texto, tipo ou ID.

`check_memory_consistency` compara referências estruturadas e fontes LCF com
um índice semântico atual do Project Core, informa fatos derivados de revisão
anterior e sinaliza conflitos explícitos de conteúdo por fonte/revisão ou
potenciais conflitos em histórico/relacionamentos. Trata-se de diagnóstico
somente leitura: não altera estado nem declara contradição a partir de prosa.

O MCP oferece, somente quando configurado no startup, busca, sync, proposta,
decisão, exportação e exclusão de memória. Search/export usam abertura SQLite
fisicamente somente leitura e retornos limitados. Sync grava somente fatos
derivados; propose só cria `ai_suggestion`; decide altera hipótese/sugestão com
hash/CAS e journal; delete remove um registro por projeto com hash/CAS e recusa
dependências ainda referenciadas. O caminho não é argumento de ferramenta:
fica fixo por processo, precisa ser absoluto, dentro de diretório privado e
sem symlink no arquivo. As consultas sempre usam o `project_id` da única sessão
MCP. Os schemas JSON são versionados como contrato 1.0 e negam propriedades
extras. O hint destrutivo de decide/delete informa o cliente, mas não prova que
o host obteve aprovação; a política efetiva do Codex continua sem verificação.

## Consequências

- A primeira implementação não requer pacote SQLite do sistema nem modifica
  arquivos do RPG Maker.
- A persistência é durável entre aberturas e os registros permanecem separados
  por projeto mesmo quando compartilham o arquivo de banco.
- Não há criptografia em repouso, backup gerenciado, reconciliação automática
  ou indexação de quests/documentos narrativos. Nesta máquina, as configurações
  locais das conexões normais de Codex e Hermes apontam para o mesmo banco
  privado; sessões CLI independentes recuperaram o mesmo fato atual e, após
  restart da conexão, a sessão Codex ativa também consultou a memória. Isso não
  comprova o uso de fato aprovado em autoria nem o Hermes Desktop. A derivação
  atual cobre mapas, eventos,
  atores, textos de comandos e referências de condições de página; não deriva
  usos de switch/variável nos comandos. A busca é SQLite substring/cursor local, não full-text
  search ou ranking semântico. A API MCP é opt-in, mas ainda não comprova uso
  contextual compartilhado entre agentes. Requests locais separados não
  equivalem a duas conversas de agente. Diagnósticos narrativos são
  estruturais e conservadores; não substituem análise semântica humana de toda
  a história.
- Esta decisão não altera o modo read-only do MCP nem resolve o gate R08 de
  aprovação efetiva do Codex Desktop.

## Evidência e limites

Os testes do crate verificam reabertura, isolamento, validação, referências,
paginação, rollback, permissões, migração, derivação, importação idempotente,
busca seletiva, classificação de revisão e reconciliação transacional entre
snapshots, inclusive rollback em caso de referência inválida e preservação de
decisões não LCF.
Um ensaio read-only na fixture QA existente derivou e persistiu 40 registros
temporários de uma revisão, sem diagnósticos; segunda importação não inseriu
duplicatas. O smoke MCP R09.07 repetiu a importação pelo worker, consultou
`Brian's House` e confirmou que a revisão do projeto não mudou. Os testes locais
R09.08 exercitaram decisão hash-bound, journal, recuperação em request posterior,
referência cruzada, isolamento entre projetos, exportação/exclusão com CAS e
persistência entre quatro processos MCP independentes compartilhando um SQLite
temporário. Em 2026-12-16, as entradas locais normais de Codex e Hermes foram
configuradas para o mesmo SQLite privado (`0700` no diretório e `0600` no
arquivo); um sync read-only da sessão corrente gravou 15 fatos derivados do
projeto `SegaMegaDriveMaker`, e processos CLI independentes de Codex e Hermes
recuperaram `MAP0001` com o mesmo `project_id`, revisão e classificação
`current_project_revision`. Os 15 registros são `in_game_fact`; nenhuma decisão
`user_approved` foi criada. Antes do restart, o Codex Desktop anunciou o
catálogo anterior sem ferramentas `narrative_memory_*`. Após João reiniciar a
conexão MCP, a sessão ativa expôs 24 ferramentas; `project_inspect` retornou
snapshot consistente e o mesmo `project_id`/revisão. A chamada real
`narrative_memory_search` retornou `MAP0001` como `in_game_fact` com freshness
`current_project_revision`; export filtrado por `user_approved` não encontrou
registros. Hermes Desktop não foi verificado. Nenhum teste demonstra confirmação
humana real, uma memória narrativa aprovada recuperada em outra sessão, nem
Proposal de jogo baseada nesse fato. A revisão do projeto não mudou durante as
consultas.
O export read-only real do projeto principal percorreu os 15 fatos em duas
páginas, limitadas por orçamento; outra sessão release, escopada à fixture QA
e ao mesmo SQLite, exportou zero registros sob um `project_id` diferente.
Essas chamadas não alteraram a memória nem os projetos.

### Atualização final R09 — 2026-12-16

João confirmou diretamente um fato `world_history` sobre ruínas de origem
desconhecida. O MCP o registrou como ID 16 `user_approved`, hash final
`sha256:8ee3813ba26e10f1d5852f217f417586e661f71557f7852037060db82d54b380`,
com decisão no journal. Codex Desktop/MCP consultou o registro; uma sessão
Hermes CLI independente recuperou o mesmo conteúdo sem recebê-lo no prompt.
O retorno bruto do MCP Hermes tinha revisão correta, embora a resposta textual
final tenha duplicado o project_id no campo project_revision.

A Proposal contextual `Pesquisadora das Ruínas` foi validada com
`write_applied=false`. O projeto real só contém `MAP0001`, início `(17,15)` e
nenhum evento; a posição `(18,15)` foi verificada por chamada de passabilidade
separada com origem explícita, mas o mapa e gráfico das ruínas seguem
indefinidos. A localização não foi inventada.

A reconciliação foi exercitada através do MCP em uma cópia QA marcada. Uma
alteração ASCII transacional no evento 2 gerou uma revisão nova; a sync
invalidou 40 fatos da revisão anterior. Undo oficial restaurou o hash inicial
do `Map0002.lmu` (`b24ea023…6ac810e4f`) e a sync reconciliou para a revisão
anterior. O texto temporário ficou obsoleto e o original ficou atual. Sob o
project_id QA distinto, a busca pelo registro canônico ID 16 retornou zero;
no projeto real o registro continuou aprovado. Nenhum LCF do projeto real foi
escrito. A conexão QA ativa não tem memory store, então os ciclos de sync foram
executados por processos MCP release independentes, read-only para LCF.

O gate local R09 está concluído para memória aprovada, recuperação Codex/Hermes
CLI, Proposal contextual somente leitura, reconciliação em edição/Undo e
isolamento por projeto. A confirmação direta vale para esta decisão; ela não
prova a política efetiva global do Codex Desktop (`HOST_APPROVAL_UNVERIFIED`).
Hermes Desktop, indexação de quests/documentos e exclusão de um fato aprovado
não foram declarados homologados. Os testes CAS de export/delete permanecem a
evidência de remoção; o fato autorizado não foi apagado.
