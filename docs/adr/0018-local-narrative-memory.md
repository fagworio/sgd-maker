# ADR 0018 — Modelo e armazenamento local de memória narrativa

- **Status:** aceito para a primeira fatia R09; integração com agentes pendente
- **Data:** 2026-12-16
- **Escopo:** R09.01/R09.02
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
`rusqlite` e a biblioteca SQLite embarcada. O crate não depende do Project Core,
MCP, CLI ou bridge. `ProjectId` é um SHA-256 canônico; todo acesso é obtido por
um handle de projeto e todas as consultas/referências internas incluem esse ID.
Registros guardam origem, referência de origem, revisão, estado, referências e
hash opcional da evidência.

O armazenamento expõe inserção, leitura e listagem filtrada/paginada. A inserção
aceita fatos de LCF/documento autorizado, sugestões de agente e hipóteses de
usuário/agente. Ela não permite criar estados aprovados, rejeitados ou obsoletos;
esses estados aguardam operações explícitas de aprovação, rejeição e
sincronização. No Unix, exige diretório sem acesso de grupo/outros e limita o
banco a `0600`. A localização padrão do banco ainda não foi definida.

## Consequências

- A primeira implementação não requer pacote SQLite do sistema nem modifica
  arquivos do RPG Maker.
- A persistência é durável entre aberturas e os registros permanecem separados
  por projeto mesmo quando compartilham o arquivo de banco.
- Não há criptografia em repouso, backup gerenciado, exportação, exclusão,
  indexação Project Core, controle de obsolescência ou API MCP nesta fatia.
- Esta decisão não altera o modo read-only do MCP nem resolve o gate R08 de
  aprovação efetiva do Codex Desktop.

## Evidência e limites

Os testes do crate verificam reabertura, isolamento, validação, referências,
paginação, rollback e permissões locais. Essa evidência valida somente o modelo e
o armazenamento local; não satisfaz o Gate R09 de continuidade entre sessões e
uso contextual.
