# ADR 0018 — Modelo e armazenamento local de memória narrativa

- **Status:** aceito; adaptador MCP opcional parcial, compartilhamento contextual entre agentes pendente
- **Data:** 2026-12-16
- **Escopo:** R09.01–R09.07 (R09.07 parcial)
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
usuário/agente. Ela não permite criar estados aprovados, rejeitados ou obsoletos;
esses estados aguardam operações explícitas de aprovação, rejeição e
sincronização. No Unix, exige diretório sem acesso de grupo/outros e limita o
banco a `0600`. A localização padrão do banco ainda não foi definida.

`derive_project_facts` lê um snapshot do Project Core, verifica identidade,
revisão, consistência e contagens, e produz um lote imutável vinculado à revisão.
`import_project_facts` persiste apenas lotes completos e sem diagnósticos, em
transação SQLite; uma repetição idêntica na mesma revisão é idempotente. A
migração de schema v1 para v2 adiciona referências a switches/variáveis. A
importação serializa escritores e recusa fontes LCF ambíguas sem apagar registros.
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

O MCP oferece, somente quando configurado no startup, `narrative_memory_search`
e `narrative_memory_sync`. O primeiro abre SQLite existente em modo
fisicamente somente leitura; o segundo grava fatos derivados apenas no arquivo
SQLite apontado pelo operador, em chamada opt-in, e permanece separado das
ferramentas transacionais de projeto. O caminho não é argumento de ferramenta:
fica fixo por processo, precisa ser absoluto, dentro de diretório privado e
sem symlink no arquivo. As consultas sempre usam o `project_id` e a revisão da
única sessão MCP. O schema JSON é versionado como contrato 1.0 e nega
propriedades extras. A sincronização/repetição idempotente usa o snapshot
carregado; reconciliar uma revisão exige compare-and-swap com a revisão ativa
anterior explicitamente informada.

## Consequências

- A primeira implementação não requer pacote SQLite do sistema nem modifica
  arquivos do RPG Maker.
- A persistência é durável entre aberturas e os registros permanecem separados
  por projeto mesmo quando compartilham o arquivo de banco.
- Não há criptografia em repouso, backup gerenciado, exportação, exclusão,
  reconciliação automática ou indexação de quests/documentos narrativos. A
  configuração compartilhada do mesmo arquivo por Codex e Hermes é manual e
  não foi homologada nesta decisão. A derivação atual cobre mapas, eventos,
  atores, textos de comandos e referências de condições de página; não deriva usos de switch/
  variável nos comandos. A busca é SQLite substring/cursor local, não full-text
  search ou ranking semântico. A API MCP é opt-in, mas ainda não comprova uso
  contextual compartilhado entre agentes. Diagnósticos narrativos são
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
`Brian's House` e confirmou que a revisão do projeto não mudou. Isso valida o
adaptador MCP local, mas não satisfaz o Gate R09 de continuidade entre
sessões/agentes, uso contextual autorizado, consentimento de envio,
exportação ou exclusão.
