# ADR 0003 — Project Core e acesso read-only por agentes

- **Status:** aceita para R05-A/B/C; R06 depende de prova independente por cliente
- **Data:** 2026-12-11
- **Escopo:** leitura do projeto RPG Maker 2003 por CLI, MCP stdio e API loopback

## Contexto

O CLI já continha o leitor semântico `inspect` e o auditor estrutural `audit-lcf`, mas ambos estavam no crate de executável. A leitura útil por agente não precisa aguardar a preservação binária de escrita de R03 nem a ABI do plugin/editor de R02. A lógica de domínio deve continuar em Rust compartilhado; clientes não devem receber caminhos arbitrários ou capacidades de mutação.

## Decisões

- Extrair inspect, auditor LCF e parser PE para `sgd-maker-project-core`; o CLI conserva `doctor`, `inspect` e `audit-lcf`.
- Usar contratos JSON versionados (`1.0`). Cada sessão fixa uma única pasta explicitamente informada no startup. O ID de projeto não expõe o caminho; a revisão é SHA-256 ordenado dos arquivos LDB/LMT/LMU, INI e runtime encontrados na raiz.
- Recalcular a revisão antes/depois da inspeção e em cada leitura subsequente. Se os bytes mudarem, rejeitar publicação; `project_refresh` recaptura uma revisão estável da mesma raiz e substitui apenas o snapshot em memória. Symlinks de arquivos fonte, paths absolutos, traversal e arquivos fora da lista LCF autorizada são rejeitados.
- MCP usa stdio e publica doze ferramentas de consulta/validação read-only e uma ferramenta de atualização de contexto. `proposal_validate` reutiliza o schema Draft 2020-12 canônico do plugin, limita drafts a 64 KiB e confere identidade/revisão, diagnósticos de erro, mapas, referências existentes de atores/switches/variáveis, ocupação/limites de coordenadas NPC e IDs citados como evidência. As frases de observação da evidência continuam sem verificação semântica. A ferramenta não aplica propostas. Hints read-only são informativos; a ausência de qualquer rota de escrita no projeto e a validação de argumentos são a proteção efetiva. `project_refresh` não aceita argumentos, não escolhe outra raiz e é marcado como stateful, não read-only. Listas aceitam páginas de 1–100 e cada resposta fica limitada a 256 KiB.
- O conversor LCF é invocado diretamente como um executável confiável conhecido, com argv fixo, sem shell; recebe apenas cópias temporárias privadas e tem timeout. O conteúdo dos projetos é dado não confiável e nunca vira comando.
- Bridge HTTP oferece apenas GET, exige bearer token de 256 bits em variável de ambiente, usa comparação de digest em tempo constante e só vincula endereços loopback. O token não entra em argumentos ou logs.
- MCP/bridge não escrevem em arquivos do projeto, não executam shell, não acessam assets arbitrários e não tornam o plugin R02 nem a escrita R03 aprovados. A bridge continua GET-only; somente MCP tem a operação local de refresh do snapshot.

## Consequências

- R05-A/B/C pode avançar após a capacidade read-only R01. R02 e R03 permanecem gates independentes para integração interna e escrita, respectivamente.
- `asset_list` entrega referências encontradas pelo leitor semântico; não transmite bytes de áudio, imagem ou RTP.
- Revisão cobre entradas LCF/INI/runtime, não todos os assets. Uma futura ferramenta que leia assets deve ampliar explicitamente o manifesto e seus limites.
- Cada cliente R06 deve comprovar que usou MCP e dados retornados reais. Codex, Hermes e OpenAI são avaliados separadamente; login de um não autentica os outros.
- Codex CLI e Hermes foram verificados separadamente com consultas reais no Steam Sample. O cliente Hermes foi restrito ao toolset `mcp-sgd-maker`.
- OpenAI Responses API usa o tipo de ferramenta MCP e Secure MCP Tunnel para servidores locais. A adoção fica pendente até o provisionamento do runtime key e tunnel ID; não se deve expor o serviço publicamente ou declarar a integração testada antes de uma chamada real.

## Evolução das propostas e limite R03/R04 — 2026-12-11

`proposal_validate` rejeita IDs além de u32, referências ausentes de ator/switch/variável, eventos existentes na mesma coordenada de NPC, citações cujo ID não resolve e snapshots com diagnósticos semânticos de erro. Coordenadas precisam caber nas dimensões; passabilidade segue desconhecida. O contrato `proposal-v1` ganhou limites u32 compatíveis sem mudar a versão conceitual. A resposta lista diagnósticos e distingue referência verificada de observação não verificada. O MCP continua com as mesmas 13 ferramentas e sem operações de escrita. A configuração Codex pode ser feita com o script sem instalar Hermes; Hermes só é acessado quando explicitamente selecionado.

O preview `ChangeSet` em Project Core é exposto pelo MCP como `change_set_preview`, com anotação read-only. A proposta precisa passar pela validação conceitual; o planejador confere identidade/revisão/hash, mapa e arquivo dentro do snapshot autorizado. A resposta traz operação, hashes, diff limitado, `not_staged`, `write_applied=false` e aprovação humana requerida, sem retornar os bytes planejados. O staging MCP é separado e opt-in por `--staging-root`; sem esse argumento, o catálogo padrão de 14 ferramentas não muda. `change_set_stage` é habilitada com a raiz externa. `change_set_recover` exige também `--write-root` igual à raiz descartável marcada, pois o recovery de journal pode remover um temporário na raiz do projeto; sem essa permissão, a ferramenta não aparece e o worker recusa a rota antes de abrir o projeto. O recovery compara hashes e revisão observados, sem replay de apply/undo. Readback no editor e escrita no projeto continuam indisponíveis até a homologação descrita no ADR 0002.

## Estado das referências de evidência — 2026-12-11

`proposal_validate.data.evidence_verification.record_references` tem três estados. `all_resolved` exige uma coleção de evidências válida e IDs resolvidos; `some_unresolved` requer ao menos uma referência cujo registro não existe no snapshot; `not_verified` é usado quando a coleção ou uma entrada está malformada, ou quando o limite de diagnósticos de schema foi atingido. Assim, um erro de schema ou uma lista truncada nunca produz uma confirmação positiva indevida. `observations` continua como `not_verified`: o servidor não comprova o conteúdo textual afirmado pelo agente. O contrato conceitual v1.0 e as ferramentas disponíveis não mudam.


## Expansão do catálogo para preview read-only — 2026-12-11

O MCP anuncia 14 ferramentas no startup padrão: as 13 capacidades de consulta/validação continuam preservadas e `change_set_preview` é acrescentada. Treze ferramentas são read-only; `project_refresh` é stateful e apenas substitui o snapshot em memória da mesma raiz. A bridge continua GET-only. Codex Desktop permanece o cliente principal e precisa iniciar uma versão atualizada do processo MCP para descobrir o catálogo. Hermes fica em segundo plano; a validação de sua sessão com o contrato novo não é requisito deste marco.

## Separação do staging R04 — 2026-12-11

O MCP depende do crate `sgd-maker-transaction-store` para `change_set_stage` e `change_set_recover`. `change_set_stage` entra no catálogo com `--staging-root` apontando para um diretório existente e separado do projeto. `change_set_recover` só entra quando o mesmo processo também recebeu `--write-root` idêntico à raiz marcada da cópia descartável. Recovery pode reconciliar o journal externo e remover somente o temporário da transação na raiz da cópia; não substitui o LMU nem repete apply/undo. Sem `--write-root`, a rota MCP retorna indisponível sem canonicalizar ou abrir a raiz. As ferramentas não aceitam caminhos em argumentos. `change_set_recover` sinaliza anotação destrutiva e limita sua resposta a 100 IDs por lista.

## Smoke histórico do preview NPC na fixture descartável — 2026-12-12

O cliente `scripts/smoke_mcp_qa_fixture.py` confirmou o handshake stdio, a validação de uma proposta e o preview de criação de NPC contra a fixture R01. A revisão completa e o hash de `Map0001.lmu` coincidiram antes e depois. A chamada foi feita por um cliente JSON-RPC de teste; não é evidência de uma conversa Codex Desktop nem altera o limite read-only do servidor.

**Correção em 2026-12-12:** o preview de clonagem de NPC foi removido após identificar herança de condições e comandos não solicitados. O smoke atual cobre somente substituição de fala em evento existente; veja [ADR 0005](0005-rpgsync-reuse.md) e o registro mais recente do [DEVLOG](../DEVLOG.md).

## Ferramenta read-only de passabilidade — 2026-12-13

O `map_passability` reutiliza o parser e snapshot interno do Project Core para consultar um movimento cardinal ou uma rota intramapa. Não acrescenta camadas/arrays aos contratos antigos, não aceita caminho em argumento e aparece como ferramenta read-only. O catálogo base era de 15 ferramentas; `npc_candidate_plan` amplia a sessão atual para 16 read-only. Com `--staging-root`, o catálogo atual tem 17 ferramentas; no processo separado com staging e `--write-root`, 21. A autorização de escrita e suas confirmações humanas não mudam.

**Limite histórico (2026-12-13):** naquele momento, a ferramenta ainda não integrava `proposal_validate`, a busca de candidatos de NPC não estava implementada e a conexão Codex anunciava o catálogo antigo. O smoke stdio da ferramenta `npc_candidate_plan` descrita no registro R07 abaixo é evidência separada da chamada Desktop. Casos de runtime não representados continuam retornando `UNKNOWN`. Consulte [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md).

## R07 — candidatos e diagnóstico de proposta — 2026-12-13

`map_passability` acrescentou `mode=candidates` sem novo processo nem capacidade de escrita. Candidatos ocupados/incompatíveis recebem diagnóstico limitado; um candidato só retorna `PASSABLE` quando a ocupação, a entrada no terreno e, se pedida, a rota até um tile adjacente estão comprovadas. A simulação bloqueia a coordenada futura do NPC durante o BFS. Raio, resultados, nós e posições hipotéticas possuem limites explícitos.

`proposal_validate` devolve `data.passability_diagnostic` para drafts NPC, vinculado ao ID/revisão do snapshot. O campo é consultivo e não participa de `data.valid`. Sem origem de jogador, o servidor não declara acesso ao ponto de interação e retorna `UNKNOWN`. Nenhum ChangeSet de NPC foi acrescentado; o MCP default continua read-only e os catálogos continuam em 15/16/20 ferramentas conforme o opt-in de startup.

O teste stdio release confirmou a integração e preservou os hashes do clone e do projeto original. O catálogo Codex ativo continua com 14 ferramentas e não expõe `map_passability`. Um thread Desktop novo tentou `project_inspect` e `map_list`, mas os workers falharam ao iniciar porque o processo servidor permanecia mapeado de um executável já removido. A chamada Desktop de passabilidade segue pendente até restart oficial da conexão. Verificações direcionadas no Test Play confirmaram duas arestas de terreno além dos casos existentes: upper tile sem flag de passagem acima e abertura de autotile de parede. A homologação de regras adicionais permanece parcial; ver [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md).

## R07 — EasyRPG como oráculo QA opcional — 2026-12-14

O helper C++ separado usa `MockGame` do EasyRPG Player para comparar movimento programático com o Rust MCP; não entra no Project Core nem no catálogo MCP de produção. A varredura de todas as arestas internas do mapa 2 da fixture R01 comparou 1.128 resultados conclusivos sem divergência; duas entradas no evento `Basement` permaneceram `UNKNOWN`. Os hashes de entrada ficaram estáveis. A comparação apoia os testes de terreno, mas não estabelece equivalência geral nem substitui Test Play no RPG Maker original. Mantemos Rust como implementação canônica, EasyRPG como referência sob GPLv3 e PASS-02/03/04/06 parciais. Comando, relatório e limites estão em [QA Runner POC](../QA_RUNNER_POC.md) e [ROADMAP R07](../ROADMAP_R07_PASSABILITY.md).

**Adendo — condições e prioridade de páginas:** o processo QA recebe presença explícita de atores/itens e estados de switches/variáveis. Dez estados conclusivos em quatro cópias descartáveis — ator, item, conjunção de dois switches e seleção por prioridade — concordaram entre Rust e EasyRPG; dois estados incompletos permaneceram `UNKNOWN` no Rust. Os sete hashes de entrada por cópia ficaram estáveis. O helper valida IDs existentes e não persiste party/inventário. Essa POC amplia somente o oráculo de QA; não altera o MCP de produção nem conclui suporte geral a condições.

## R07 — comparação funcional no Test Play — 2026-12-13

O analisador foi comparado com o RPG Maker no clone R01 por meio do Test Play em Xephyr. Movimento cardinal leste/norte e página condicional de ALEX com variável 100 em 0/1 concordaram com as respostas MCP. A rota até um tile adjacente também foi percorrida enquanto a posição do evento permanecia bloqueada. Não houve alteração persistida; os hashes dos projetos protegidos coincidiram com os manifestos.

Essa evidência valida somente os casos exercitados. As duas amostras adicionais de camada superior e autotile agora concordam entre MCP e Test Play, mas terreno ainda não possui cobertura geral. A conexão Codex Desktop ainda anunciava 14 ferramentas sem `map_passability` no momento daquele ensaio; uma conversa posterior recarregou o catálogo com 15 ferramentas e chamou a nova ferramenta no projeto original, conforme o [DEVLOG](../DEVLOG.md). Portanto, nenhuma mudança na decisão read-only ou no escopo de ferramentas é feita; os limites e gates estão no [roadmap R07](../ROADMAP_R07_PASSABILITY.md).

**Falha de subprocesso após atualização:** `worker_executable()` usa `/proc/self/exe` no Linux se o caminho retornado por `current_exe()` foi removido após substituir o executável. Assim, o worker mantém a mesma imagem/protocolo da sessão já conectada. Isso corrige `worker_start_failed` após rebuild, mas não atualiza o catálogo da conexão: o MCP ainda precisa ser reiniciado oficialmente para anunciar ferramentas novas.

## R07 — amostras adicionais de camada superior — 2026-12-13

No clone R01, uma consulta read-only do MCP release marcou `(8,4)→(8,3)` como `BLOCKED` por `upper_layer_direction_block`; o Test Play deixou o jogador em `(8,4)` após a tentativa. `map_read` não encontrou evento no destino, então o resultado observado corresponde ao terreno. A revisão das capturas corrigiu uma suspeita inicial de divergência. No mesmo mapa, o tile superior `10099` sem flag `Above` permitiu `(6,6)→(7,6)` no Test Play e no MCP (`upper_layer_allows_direction_without_above_flag`). Não houve alteração na implementação ou na decisão arquitetural; são amostras diferenciais, não homologação geral. PASS-02 e PASS-06 continuam parciais conforme [ROADMAP R07](../ROADMAP_R07_PASSABILITY.md).
