# ADR 0004 — Usar as interfaces nativas do Codex e Hermes

> **Atualização de política — ADR 0011:** as confirmações Codex `prompt`
> registradas neste ADR descrevem o modo manual padrão. `QA_AUTOMATIC` é
> restrito à conexão QA e a cópias descartáveis; usa autorização própria, sem
> recibo humano. Consulte [ADR 0011](0011-qa-automatic-disposable-mode.md).
> O MCP normal continua read-only e projetos reais permanecem protegidos.

- **Status:** aceita; Codex Desktop testado via MCP; homologação Hermes Desktop pendente
- **Data:** 2026-12-11
- **Escopo:** R06-A/R06-B do [roadmap](../ROADMAP_RM2K3_AI_STUDIO.md)

## Contexto

O objetivo é integrar assistência de autoria ao fluxo do RPG Maker sem manter uma segunda interface de chat ou um editor paralelo. Codex Desktop já fornece conversa e execução de agente. A instalação Hermes local inclui o SDK oficial de plugins desktop, com contribuições de painel e acesso suportado ao composer. O Project Core e o MCP stdio já centralizam leitura e regras de domínio.

## Decisões

- Não criar aplicação desktop independente em Tauri, React ou outro framework, nem duplicar chat, sessões, credenciais ou gerenciamento de agentes.
- Usar a conta já autenticada em cada aplicação host para inferência. O Agent Plugin do Codex não configura um provedor nem exige chave própria. O plugin Hermes apenas insere texto na conversa ativa, que usa o modelo e a conta selecionados no Hermes Desktop. `OPENAI_API_KEY` é necessária somente para a integração direta Responses API R06-C, fora do escopo dos fluxos locais R06-A/R06-B.
- Distribuir a extensão Codex como Agent Plugin portátil: manifesto `plugin.json`, skill de autoria e schema de proposta; registrar no marketplace local `.agents/plugins/marketplace.json`. A conexão MCP do projeto continua configurada pelo host local, fora do repositório.
- Distribuir Hermes Desktop como plugin do SDK nativo, carregado de `$HERMES_HOME/desktop-plugins/sgd-maker-ai-studio/plugin.js`. O painel só insere uma solicitação na conversa ativa; o modelo chama o MCP pela configuração do Hermes. Não há acesso próprio a arquivos, rede, shell ou gravação.
- Selecionar uma raiz explicitamente no startup do servidor MCP com `--project`. O utilitário de setup recebe uma única pasta, canonicaliza-a e associa a raiz ao cliente escolhido. Codex é o destino padrão e não depende de Hermes instalado; o modo `hermes` ou `both` só consulta Hermes quando selecionado. A troca de raiz exige executar novamente o setup; ferramentas MCP não recebem caminhos.
- Depois de salvar externamente, `project_refresh` captura duas manifestações estáveis, recalcula o contexto e troca a sessão em memória, mantendo a mesma identidade/root. Se o refresh não for estável, rejeita sem substituir o snapshot.
- Preparar NPC, personagem e evento como JSON drafts vinculados a ID/revisão do projeto, evidências MCP e aprovação humana requerida. `map_read` expõe dimensões e eventos; `proposal_validate` confere o schema canônico, a revisão, erros semânticos, existência de referências de registros e IDs de evidência, ocupação e limites das coordenadas de NPC. O resumo de referências de evidência distingue `all_resolved`, `some_unresolved` e `not_verified`; schema inválido ou diagnósticos truncados não resultam em confirmação positiva. Isso não confirma passabilidade, não verifica as frases de observação, não aplica a proposta e não substitui a leitura MCP de outras referências. Não são operações executáveis nem autorização para editar LCF.
- Usar o Codex Desktop como primeiro cliente para a etapa read-only de propostas. Manter o mesmo contrato v1.0 no painel Hermes e homologar sua chamada MCP separadamente, à medida que a evolução avançar; isso não libera escrita nem bloqueia entregas exclusivamente Codex.
- Declarar a integração desktop homologada apenas após observar descoberta/renderização do plugin e chamadas reais MCP na interface desktop. Listagem CLI, instalação, build, logs ou chamada em CLI não bastam.

## Consequências

- O RPG Maker continua sendo editor/fonte de verdade; o agente lê o último salvamento confirmado. `project_refresh` só troca o contexto derivado em memória.
- O MCP permanece por sessão em uma raiz explicitamente selecionada; a ferramenta de refresh não pode mudar a seleção.
- A API bridge continua loopback e GET-only; não é usada como um servidor público nem como mecanismo de plugin.
- R02 (plugin interno do editor) e R03/R04 (escrita transacional) continuam com seus gates atuais. Esta integração não os substitui.
- Codex Desktop e Hermes Desktop precisam de homologações independentes. A versão do Codex/Hermes CLI ou a presença de configuração MCP não comprova disponibilidade da superfície desktop.
- A verificação local de conta é somente evidência de configuração: `codex login status` retornou `Logged in using ChatGPT`; `hermes status` informou `ChatGPT or Codex Subscription`. A homologação ainda precisa observar chamadas dentro de cada interface.
- A sessão de automação não disponibiliza superfícies nativas. O Codex Desktop foi exercitado pelo usuário e retornou dados MCP; Hermes Desktop ainda depende da execução e apresentação de evidência equivalente.

## Evolução incremental — 2026-12-11

A prioridade foi reafirmada pelo usuário: Codex Desktop é a base para propostas read-only, e Hermes acompanha as capacidades em evoluções posteriores. A investigação read-only do transcript mostrou que o smoke Hermes CLI reutilizou um processo MCP persistente iniciado antes da atualização do binário: nele, `map_read` não incluía dimensões e `proposal_validate` não existia. Desativar e reativar somente `sgd-maker` encerrou esse processo; o gateway iniciou outro. Em seguida, `hermes mcp test` descobriu 13 ferramentas e uma consulta real via `hermes chat --cli` chamou `project_inspect` e `map_read`, retornando o projeto configurado, revisão consistente e `MAP0001` com dimensões 100×100. Assim, Hermes CLI/MCP está validado para leitura. A captura do usuário mostra `Sgd Maker` conectado em **Connections** no Hermes Desktop; ela confirma a conexão visível, mas não o painel SDK nem uma chamada MCP pela conversa. A homologação desktop continua aguardando essas evidências e não bloqueia trabalho exclusivo Codex nem altera os gates de escrita R03/R04.

## Referências de protocolo

- [OpenAI — Package your plugin](https://developers.openai.com/plugins/build/plugins)
- [Hermes — Desktop Plugin SDK](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/developer-guide/desktop-plugin-sdk.md)
- [Hermes — MCP client](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/user-guide/features/mcp.md)

## R01/R03/R04 — Codex como cliente-base de transação descartável — 2026-12-12

O pacote Codex `0.2.0` documenta a superfície opcional de uma única troca de diálogo. A conexão read-only `sgd-maker` não muda. Testes de autoria/aplicação usam uma conexão própria (`sgd-maker-r03-qa`) apontada a uma cópia descartável, com ferramentas de approval/apply/undo visíveis somente quando `--staging-root` e `--write-root` estiverem configurados no processo.

O Codex deve configurar `approval_mode="prompt"` por ferramenta para `change_set_approve`, `change_set_apply` e `change_set_undo`. Approval e apply recalculam o plano e retornam/consomem os mesmos hashes; cada chamada apresenta uma confirmação nova. Tool annotations são apenas hints. Em 2026-12-12, uma conversa real Codex Desktop usou `sgd-maker-r03-qa` para leitura, validação, preview, staging, recovery, aprovação e apply em uma cópia descartável. O journal confirmou a transação aplicada com backup e readback; o clone abriu no RPG Maker, mas o evento alterado e Test Play ainda não foram verificados. Undo aguarda o gate Test Play e confirmação individual. Hermes permanece adiado conforme a prioridade do usuário.
