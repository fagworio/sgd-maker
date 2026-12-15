# ADR 0002 — Fronteira de leitura e escrita LCF

- **Status:** leitura aceita; transformação experimental; transação de diálogo habilitada somente em cópia descartável; projetos reais bloqueados
- **Data:** 2026-12-11
- **Escopo:** R01/R03 do [roadmap](../ROADMAP_RM2K3_AI_STUDIO.md)

## Contexto

O CLI atual usa `lcf2xml` da liblcf 0.8.1 em cópias temporárias privadas e não grava no projeto informado. A próxima etapa precisa de um modelo semântico útil sem prometer preservação de campos binários que não foram verificados.

## APIs encontradas em liblcf 0.8.1

Os headers de `lcf::LDB_Reader`, `LMT_Reader` e `LMU_Reader` expõem `Load`/`LoadXml`, que retornam `std::unique_ptr` para modelos C++; `Save`/`SaveXml` recebem esses modelos e retornam `bool`. Há overloads de caminho e stream. Os readers binários aceitam um nome de encoding; `ReaderUtil` oferece descoberta/conversão de encoding e consulta ao INI. Isso é uma API C++ útil, mas não uma ABI C para o Rust.

Se for criado um wrapper, manter STL, ownership C++ e exceções dentro do lado C++. A fronteira deve usar handles opacos, buffers com tamanho e ownership explícito, códigos de erro e funções de liberação; nenhuma exceção pode atravessar a ABI. A escolha entre esse wrapper e o CLI/XML ainda deve considerar fixture, encoding e os dados desconhecidos.

## Prova de round-trip disponível

Em uma cópia descartável local de projeto de referência, `lcf2xml` converteu LDB, LMT e três LMUs de LCF para XML e de volta para LCF. A segunda leitura produziu a mesma árvore XML canônica para os cinco arquivos. Os hashes dos arquivos LCF de origem permaneceram iguais. Nenhum projeto, título, caminho ou recurso dessa prova foi incluído no repositório.

Essa prova cobre a representação que a liblcf modela nesse conjunto. Ela não é uma prova de igualdade byte a byte, de execução no editor nem de preservação de dados não modelados.

## Limite de dados desconhecidos

Na implementação local 0.8.1, o reader estrutural descarta chunks cujo ID não reconhece. Campos conhecidos pela liblcf que não têm interpretação de domínio podem aparecer como `unknownXX` e são distintos de chunks desconhecidos descartados. Portanto, igualdade XML canônica nesse sample não demonstra round-trip integral de dados desconhecidos. Até cobrir uma fixture real com revisão no editor e teste de comportamento, qualquer escrita LCF deve permanecer desativada.

## Auditor estrutural somente leitura

O CLI `audit-lcf` percorre apenas containers e registros descritos pela tabela estrutural gerada do liblcf 0.8.1. Para cada chunk encontrado, informa caminho lógico, ID, offset do cabeçalho e payload, tamanho, SHA-256 do payload, reconhecimento e formato opaco/estrutural. LDB, LMT e LMU têm tratamentos próprios; o parser não tenta encontrar padrões em bytes arbitrários. Limites de entrada, registros, arrays e profundidade produzem erros explícitos.

Payloads crus como comandos de evento, parâmetros, equipamentos e outros campos de representação opaca não são reinterpretados pelo auditor. Portanto, `unknown_chunks=0` significa apenas que nenhum ID desconhecido foi visto nos containers percorridos. Isso não garante ausência de dados desconhecidos dentro de payloads opacos.

Uma fixture LDB programática com chunks desconhecidos no banco e dentro de Actor foi aceita pelo liblcf e pelo auditor. A sequência XML→LCF→XML preservou a árvore XML canônica, enquanto a segunda auditoria encontrou zero chunks desconhecidos. Essa perda confirma que a conversão normal não preserva chunks que o liblcf ignora. O script mantém fixture e conversões em diretório temporário e não representa uma fixture criada ou aprovada no RPG Maker.

## Decisão e consequências

- Continuar `inspect` como caminho somente leitura e modelar campos verificados pelo XML/header da liblcf.
- Preservar IDs e códigos numéricos de enums; para comandos de evento, conservar código e payload textual bruto, sem inferir semântica de códigos desconhecidos.
- Não usar a prova atual para liberar `Save`, transações ou edição dos projetos do usuário.
- Usar `audit-lcf` como evidência forense complementar, nunca como prova de round-trip ou como autorização de escrita.
- Gate de escrita: fixture própria, comparação dos campos preserváveis, encoding, dados não reconhecidos, reabertura no RPG Maker e comportamento executado; manter original intacto e validar staging/readback.

## Evolução read-only R05/R06 — 2026-12-11

`Project Core`, MCP stdio, API loopback e adaptadores de agente de leitura podem reutilizar `inspect` e `audit-lcf` sem chamar `Save` nem gravar nos LCF originais. Portanto R05/R06 read-only dependem de R01, não da homologação de escrita R03. O estado **BLOCKED para escrita** e todos os critérios deste ADR permanecem inalterados; revisão/hash de projeto é controle de consistência, não autorização para editar.

## Prova experimental de transformação localizada — 2026-12-11

`lcf_lossless::replace_event_message_line` agora altera em memória o texto de uma linha RM2K3 `ShowMessage_2` (`code=20110`) num LMU validado pelo parser estrutural compartilhado. Ele conserva os bytes de IDs de chunk e de todos os payloads opacos/desconhecidos fora dos dois campos de comando afetados; recalcula os tamanhos do fluxo de comandos, do campo `event_commands_size` e dos chunks `pages`/`events`. A conversão exige encoding explícito e rejeita comando, página, stream ou caracteres não suportados. O no-op do texto atual retorna os bytes idênticos.

Teste local da fixture sintética confirmou chunks desconhecidos na raiz, em `Event` e em `EventPage` com os mesmos hashes depois da transformação. O `lcf2xml`/liblcf 0.8.1 instalado releu o LMU transformado e retornou o texto acentuado esperado. O teste não abriu o arquivo no editor nem executou Test Play; a fixture não tem camadas RTP navegáveis. O transformador recebe/devolve buffers em memória e não é chamado por CLI, MCP ou bridge. `ChangeSet` v1 valida ID/revisão/hash da proposta e produz preview/diff em memória; não há staging, approval/apply ou undo.

**Decisão:** aceitar essa prova apenas como R03 experimental e localizada. Não liberar mutação em projeto real, promoção de R03/R04 ou R07-B. O gate continua exigindo a fixture própria completa, conferência no RPG Maker, Test Play, preservação do original e recuperação/undo antes de qualquer rota de escrita.

### Fronteira dos comandos de mensagem

No formato de eventos RM2K3, `10110` (`ShowMessage`) abre a caixa e contém a primeira linha; linhas seguintes usam `20110` (`ShowMessage_2`). A rotina atual só substitui um comando `20110`. Ela conserva os bytes do `10110` e recusa seleção desse comando. Um teste de regressão cobre explicitamente esse limite.

Os comandos relacionados não fazem parte da operação tipada atual: `10120` configura a janela, `10130` seleciona face, `10140` inicia escolhas com `20140` para cada opção e `20141` para encerrar, e `10150` coleta número para variável. A [implementação aberta do runtime EasyRPG](https://github.com/EasyRPG/Player/blob/master/src/game_interpreter.cpp) documenta essa composição, mas não homologa o comportamento no RPG Maker Steam. Não editar opções, face, escolhas, entrada numérica nem várias linhas como uma unidade até haver contratos que preservem a relação entre os comandos e testes no editor original.

## Histórico — prova experimental de NPC derivado (revogada em 2026-12-12)

`lcf_lossless::clone_event_as_npc` acrescenta ao array `Map.events` uma cópia binária de um evento com gráfico existente, alterando somente nome e coordenadas. A operação exige ID sequencial, coordenadas livres e dentro dos limites, encoding representável, dimensões do projeto e camadas lower/upper com tamanho compatível. `create_npc_from_event` compõe essa cópia com `replace_event_message_line`; ambas retornam buffers e não escrevem arquivos. Os registros de evento anteriores são comparados byte a byte após a alteração, além dos hashes dos chunks auditados.

Um probe temporário usou o evento `Inti`/`People2` do mapa `Basement` no sample `ArcheiaPictureTutorial` incluído com RPG Maker 2003: criou em memória o evento ID 11, nome `Guardiao QA`, coordenadas (11,4) e diálogo de teste. `lcf2xml`/liblcf 0.8.1 releu o resultado em diretório temporário; nome e diálogo apareceram na saída XML. O SHA-256 de `Map0001.lmu` foi `887693a1b5755d7f6676d9dd72fcc0185ecb4275aefda9171e294dd080f24114` antes e depois. A primeira tentativa revelou que esse LMU não tem chunks explícitos `Map.width`/`Map.height`; a rotina passou a exigir dimensões vindas dos metadados do projeto e a conferir seus tamanhos contra os dois payloads de tiles. A coordenada não foi validada quanto à passabilidade.

O probe foi removido após a execução e nenhum sample, RTP ou fixture proprietária foi adicionado ao Git. Esta leitura comprova compatibilidade estrutural com esse sample, não abertura no editor, jogabilidade, Test Play ou undo. Não expor escrita pelo Codex/MCP nem promover R03, R04 ou R07-B até os gates completos.

**Correção:** essa operação foi removida após a auditoria R03-RPGSYNC identificar que clonava páginas, condições, comandos e fluxo de controle sem que esses comportamentos fossem declarados no ChangeSet. O experimento histórico não representa capacidade ativa; MCP/ChangeSet agora só permitem a substituição tipada de uma linha de diálogo.

## Analisador de movimento somente leitura R07 — 2026-12-13

O Project Core agora guarda, no mesmo snapshot da inspeção, dimensões, `chipset_id`, `scroll_type`, camadas e máscaras de passagem do ChipSet. `map_passability` oferece movimento cardinal e BFS intramapa limitado. A regra direcional usa a origem e o destino; switches, variáveis, posse de itens e presença de atores só são considerados quando informados explicitamente. Timers seguem sem suporte. Eventos same-layer bloqueiam; dados ausentes, coordenadas ilegíveis, triggers touch, condições de runtime não resolvidas, movimento de eventos, efeitos autônomos desconhecidos, ChipSet padrão e looping não homologado mantêm o resultado `UNKNOWN` quando impedem conclusão.

Em uma cópia descartável, a página 1 do evento ALEX foi condicionada ao ator Brian (ID 1). O MCP classificou a aresta de entrada como `PASSABLE` com o ator ausente e `BLOCKED` com ele presente; o RPG Maker 2003 confirmou no Test Play a colisão quando a condição estava ativa e abriu o diálogo por interação adjacente. É evidência de uma condição de ator e de uma página; não valida condições de item nem generaliza o comportamento. PASS-03 e PASS-06 continuam parciais. Respostas, hashes e capturas estão fora do Git no diretório da experiência R07 de 2026-12-14.

O índice de colisão por coordenada é construído uma vez por consulta de rota, evitando varredura de todos os eventos a cada aresta; eventos com posição ausente impedem resposta positiva. A capacidade não executa scripts/comandos de jogo e não escreve arquivos. `proposal_validate` inclui um diagnóstico de passabilidade somente consultivo (`affects_structural_validity=false`); ele não certifica uma posição nem autoriza um ChangeSet de NPC. As chamadas reais do Codex Desktop e os testes stdio read-only estão registrados abaixo; cada um prova somente os dados e o escopo consultados.

## Leitura de camadas e passabilidade

Em 2026-12-11, `lcf2xml --2k3` foi executado apenas sobre cópias temporárias do sample incluído na instalação Steam. A saída XML contém `chipset_id`, dimensões e vetores `lower_layer`/`upper_layer`; o banco convertido contém `passable_data_lower` e `passable_data_upper`. O cabeçalho de liblcf 0.8.1 modela esses vetores como 162 e 144 bytes, respectivamente. Nenhum arquivo do sample ou do projeto do usuário foi alterado.

A leitura do código aberto do EasyRPG Player mostrou uma regra mais rica que um booleano por tile: o movimento consulta máscaras direcionais, prioridades da camada superior, passagem da camada inferior, classes de tile/autotile e, em certos casos, eventos ativos e gráficos de evento. O código também combina camada, passagem do gráfico e `overlap_forbidden` em verificações específicas de colisão; isso orienta a manter esses casos conservadores no SGD Maker. Referências de implementação: [`game_map.cpp`](https://github.com/EasyRPG/Player/blob/master/src/game_map.cpp) e [`map_data.h`](https://raw.githubusercontent.com/EasyRPG/Player/master/src/map_data.h). EasyRPG é um interpretador independente; seu código não substitui o teste do RPG_RT original.

**Decisão:** não inferir passabilidade a partir apenas de dimensões ou IDs crus. `project_validate` não valida caminhabilidade; `proposal_validate` pode emitir um diagnóstico advisory limitado, mas não altera `data.valid` nem substitui evidência no editor original antes de qualquer regra ser promovida a gate de escrita. O analisador R07 mantém `UNKNOWN` para casos sem semântica comprovada.

**Fronteira de evento:** triggers de toque/colisão continuam `UNKNOWN`, pois o analisador não executa seus efeitos. Para outros triggers suportados, evento ativo na mesma camada é `BLOCKED`. Para evento ativo em outra camada, um `graphic.tile_id` não zero ou um `character_name` vazio com `character_index` não zero (gráfico upper ChipSet RM2k3) retorna `UNKNOWN` (`event_tile_graphic_collision_unmodeled`) até que a interação entre gráfico do evento, camada e máscaras seja modelada. Um teste unitário cobre o fail-closed; a evidência de um caso real no RPG Maker confirma que a entrada foi bloqueada, mas não libera uma regra geral de colisão. O inventário R01 anterior examinou apenas `graphic.tile_id` e não cobria a forma upper ChipSet. O campo `overlap_forbidden` também não é usado para concluir movimento do jogador, pois a evidência independente disponível o associa a colisão entre eventos, não a uma regra já comprovada para jogador-evento.

Eventos abaixo com gráfico de tile podem influenciar o terreno em ambas as extremidades, conforme a implementação de referência do EasyRPG. A análise retorna `UNKNOWN` para a célula sujeita a essa substituição; bloqueio independente da outra célula continua determinante. A entrada no evento experimental foi confrontada com Test Play; a saída possui apenas confirmação do comportamento conservador MCP e testes sintéticos. Prioridade e máscaras de gráfico de evento continuam sem modelo homologado.

**Bordas e looping:** o `scroll_type` do LMU usa 0 para sem loop, 1 para loop vertical, 2 para loop horizontal e 3 para ambos, conforme o [schema LCF MapUnit](https://wiki.easyrpg.org/development/data-structure-reference/lcfmapunit). O analisador retorna `BLOCKED` em uma borda cujo eixo não tem loop e `UNKNOWN` na borda configurada para loop até o wrapping ser implementado e homologado. Valor ausente ou desconhecido permanece `UNKNOWN`. A rota usa a mesma classificação por eixo, evitando tratar laterais não cíclicas como arestas incertas em mapas com apenas um eixo em loop.

Em cópia de experimento, o RPG Maker 2003 Steam confirmou o cruzamento horizontal `(0,4)→(19,4)` e retorno no mapa 2 configurado com `scroll_type=2`. A rota MCP ainda retorna `UNKNOWN`, com `analysis_complete=false`; a consulta direta atual não representa a travessia como movimento cardinal. A amostra não homologa wrap geral nem altera o gate de autoria. Evidências e hashes estão no roadmap R07.

**Evolução posterior:** a busca de rotas agora usa o crossing horizontal em `scroll_type=2` e largura maior que um. A resposta inclui `step_directions` para distinguir movimentos que chegam ao mesmo tile em mapas estreitos. As duas direções da amostra `(0,4)↔(19,4)` coincidiram com o Test Play registrado; movimento direto, adjacências de candidatos, loop vertical, dois eixos e largura um continuam sem wrapping modelado.

**Movimento direto:** `mode=move` aceita `direction` opcional e valida se ela corresponde ao destino. Em loop horizontal com largura maior que um, isso permite analisar a travessia da borda. Na largura dois, sem direção, o movimento horizontal retorna `UNKNOWN`, pois o destino não identifica a direção. O MCP confirmou as duas travessias e o bloqueio na linha 6 da cópia já testada no RPG Maker; outras formas de loop e adjacências de candidatos seguem pendentes.

**Loop vertical:** para `scroll_type=1` e altura maior que um, rotas e movimento direto com direção também analisam a borda vertical. Test Play e MCP concordaram para `(11,0)↔(11,14)` em uma cópia descartável. A altura dois tem teste sintético de direções opostas; altura um, loop nos dois eixos e adjacências de candidatos continuam sem wrapping modelado.

**Evidência adicional — 2026-12-13:** o analisador R07 continua somente leitura. No clone QA, o movimento `(10,5)→(10,4)` retornou `BLOCKED` por `lower_layer_direction_block` (lower tile `3078`, máscara `0`) com variável 100=1; no Test Play do RPG Maker 2003, o jogador entrou em ALEX `(10,5)` e permaneceu ali ao tentar subir. A consulta MCP e o comportamento do editor concordaram. A evidência amplia uma amostra direcional, mas não certifica as demais máscaras, camadas, prioridades, autotiles ou eventos, nem autoriza escrita; veja [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md).

**Evidência adicional — 2026-12-13:** no clone R01, o editor salvou o grupo inicial em Brian's House (mapa 2, `(5,1)`), e `lcf2xml` confirmou esses campos em `RPG_RT.lmt`. No Test Play, uma entrada oeste moveu o jogador para `(4,1)`; a seguinte não o moveu para `(3,1)`. O MCP concordou para os mesmos limites: `(5,1)→(4,1)` `PASSABLE` pelo autotile inferior ID 35/máscara 48 e `(4,1)→(3,1)` `BLOCKED` pela camada superior, tile 10011/máscara 0. O smoke MCP e o teste local da fixture preservam essas respostas, além de exigir que a rota desde `(10,6)` permaneça `UNKNOWN` devido às arestas não modeladas do evento `Basement`. `Map0002.lmu` e `RPG_RT.lmt` foram restaurados do backup; clone e original coincidem com os respectivos manifests de preflight. São duas arestas homologadas, sem generalização para outras formas de autotile, prioridades ou eventos; PASS-02/PASS-06 continuam parciais.

**Evidência adicional — autotile reverso — 2026-12-13:** no mesmo clone, Test Play percorreu `(5,1)→(4,1)→(5,1)`, uma casa em cada direção. MCP retornou `PASSABLE` para `(4,1)→(5,1)`: lower tile 4535/autotile 35/máscara 48 na origem e 4533/autotile 33/máscara 48 no destino. O teste R01 da fixture e o smoke MCP agora fixam essa direção; o ambiente e os hashes restaurados estão em `docs/ROADMAP_R07_PASSABILITY.md` e `docs/DEVLOG.md`. A amostra não generaliza outras formas, máscaras ou prioridades; R07 permanece `IN_PROGRESS`.

## R03/R04 — transação experimental de uma linha de diálogo — 2026-12-12

> Atualização: as confirmações Codex individuais abaixo descrevem o modo manual. A modalidade `QA_AUTOMATIC`, estritamente descartável, está definida em [ADR 0011](0011-qa-automatic-disposable-mode.md); ela não muda o contrato read-only da conexão normal.

O MCP ainda mantém `change_set_stage`, `change_set_approve`, `change_set_apply` e `change_set_undo` ocultas no processo default. O caminho opt-in exige processo separado, staging externo e `--write-root` igual à raiz autorizada de uma cópia com marcador descartável. O usuário ainda precisa manter essa conexão separada da raiz do projeto real.

Approval e apply recalculam proposta e ChangeSet no Project Core; o bundle só passa se corresponder exatamente à operação, revisão e hashes recomputados. O recibo registra `project_id`, revisão original, hash da proposta, operação, LMU, hashes before/after e ID da transação. A confirmação humana depende do host Codex aplicar `approval_mode="prompt"` a cada ferramenta; hints MCP não provam identidade nem substituem a confirmação. Se a política não estiver ativa, não usar o fluxo.

O apply guarda o backup no staging, registra journal antes do rename atômico, exige o editor e Test Play fechados e verifica o readback/hash/revisão completa. O journal guarda também a revisão completa esperada após substituir somente o mapa; recovery falha fechada se outros arquivos mudaram. Undo só repõe o backup quando a revisão completa ainda é exatamente a revisão aplicada e o mapa ainda tem o hash planejado.

No Linux, cada worker MCP é iniciado por `/proc/self/exe`, preservando a imagem de código já mapeada pelo servidor mesmo se um release substituir atomicamente o caminho de instalação. Um teste de subprocesso confirma que, após a troca, worker e grandchild ainda executam o binário antigo; a imagem nova no caminho recebe um script sentinela e não pode ser iniciada pelo worker antigo.

**Escopo aprovado:** a operação textual pode ser inspecionada estruturalmente e relida pela liblcf sem fazer alegação de passabilidade. Homologação de comportamento continua exigindo abrir/salvar/reabrir e Test Play para conferir a fala no RPG Maker; movimento/rota é um gate relacionado mas separado. Projetos reais seguem bloqueados até a fixture/Test Play e os demais gates previstos. A implementação e seus testes unitários não comprovam uma chamada MCP real do Codex Desktop, uma confirmação humana real nem comportamento no editor.


## Preview ChangeSet publicado no MCP — 2026-12-11

O MCP `change_set_preview` primeiro valida a proposta contra o schema/contexto da sessão e depois resolve somente o LMU do mapa correspondente dentro do manifesto autorizado. Reconfere o hash/tamanho do arquivo e a revisão do projeto antes de publicar o resultado. O plano binário permanece em memória no Project Core; a ferramenta retorna operação, hashes, diff limitado, status estrutural, `write_applied=false`, `staging_status=not_staged` e `passability_verified=false`. Não retorna o buffer editado.

O contrato ativo aceita somente troca de uma linha de diálogo existente. **Decisão:** preview read-only pode avançar sem homologação de escrita R03. O catálogo padrão continua sem staging. Se `--staging-root` for explicitamente passado no startup, o MCP acrescenta `change_set_stage`: a raiz existente é canonicalizada e deve ficar fora e sem sobreposição com o projeto; os argumentos da ferramenta não contêm caminhos. O servidor valida proposta e ChangeSet, cria apenas o bundle na raiz confiável e chama `verify_staged_preview` antes de responder. A resposta não contém o caminho e reporta `staging_verified=true`, `write_applied=false` e `passability_verified=false`. A configuração do Codex segue sem essa opção por padrão, mas o utilitário local pode recebê-la explicitamente. Essa capacidade não aprova nem aplica a proposta. Gravar o LMU autorizado continua bloqueado até fixture no editor/Test Play e gates de transação completos.

## Recuperação limitada do staging R04 — 2026-12-11

`stage_preview` escreve primeiro um marcador de preparação na pasta de staging, sincroniza os bytes e o manifesto e remove o marcador somente depois de confirmar novamente a revisão completa do projeto. `verify_staged_preview` exige o `StagingReceipt` devolvido na criação e mantido pelo chamador; compara o manifesto completo (incluindo a operação), os hashes dos bytes e a revisão de origem. Assim, alterar os bytes e o manifesto juntos não passa pelo readback quando o recibo original é preservado. `recover_staging` pode remover bundles incompletos marcados e diretórios de transação vazios; bundles completos são mantidos após checagem interna do manifesto, hashes e revisão, sem aprovação.

Essa rotina de staging é separada da escrita de LCF. A recuperação transacional do `transaction-store`, porém, pode reconciliar journal e remover um temporário da raiz da cópia descartável. Por isso, o MCP só expõe `change_set_recover` no processo dedicado com `--write-root` igual à raiz marcada; sem essa permissão a rota não abre o projeto. Recovery compara hash e revisão observados, atualiza journal sem replay e falha fechado diante de estado divergente. Nenhuma recuperação escreve ou restaura bytes de LMU. A aprovação, o apply, o readback no editor e o undo continuam sujeitos aos gates R01/R03/R04.

## Readback dos chunks não afetados — 2026-12-11

`replace_event_message_line` modifica somente o chunk de comandos do diálogo e seu comprimento; os arrays de páginas/eventos precisam ser reconstruídos para atualizar os comprimentos LCF. O readback agora compara o multiconjunto de `(caminho lógico, ID, tamanho, SHA-256)` de todos os outros chunks, incluindo objetos conhecidos, além da auditoria estrutural. Um teste troca a ordem dos campos reconhecidos de uma condição sem mudar os payloads dos campos-folha: a estrutura continua legível, mas o hash do container muda e a verificação rejeita o resultado. Casos positivos de Windows-1252 e Shift_JIS validam o comprimento codificado; ambos foram relidos por liblcf 0.8.1 em diretórios temporários. Um probe adicional altera a fala de `Inti` no LMU da fixture local somente em memória, compara a origem byte a byte e relê a saída temporária por liblcf. A transformação não grava a fixture nem o projeto do usuário; aplicação e undo seguem bloqueados pela homologação R01/R03/R04.

## Comparação diferencial com rpgsync — 2026-12-12

O resultado, suíte upstream, POC isolada, limitações de licença/dependência e referências estão consolidados no [ADR 0005](0005-rpgsync-reuse.md). Em resumo: rpgsync preservou byte a byte cinco arquivos LCF em round-trip sem alteração, editou uma linha e criou evento/páginas/registros em cópias de teste, mas a suíte oficial não terminou totalmente (5 falhas por fixtures ausentes). A POC de ChangeSet compara o hash rpgsync com o preview Rust e só escreve em diretório temporário. Isso não libera escrita de projeto nem altera os gates R01/R03/R04.

## H02 aplicado e H03/H04 pendentes — 2026-12-12

O Codex Desktop retomou o processo MCP QA atual após reiniciar a conexão. Pela ferramenta oficial, a transação `tx-7b32809d2f6201f8b74bc16b` foi aprovada e aplicada somente à cópia descartável marcada. Approval e journal vinculam projeto, revisão original, proposta, operação, hashes antes/depois e transação; o retorno confirmou substituição atômica, backup e readback. O LMU resultante foi relido pelo MCP e pelo auditor estrutural, com a nova linha no comando 20110 e o comando protegido 10110 intacto.

Um clone do estado aplicado abriu no RPG Maker Steam/Proton e exibiu o projeto e o mapa Basement sem erro. A automação da sessão não conseguiu abrir o evento nem executar Test Play; portanto H03 é parcial e H04 permanece bloqueado. O editor alterou apenas metadados locais do clone, restaurados a partir da cópia aplicada. A transação aplicada permanece preservada para Undo após a homologação visual e nova confirmação humana individual. Não liberar escrita em projetos reais.

## Homologação experimental H01–H07 — 2026-12-12

Uma única operação `event.message_line.replace` foi homologada funcionalmente em cópias descartáveis. O LMU aplicado foi aberto no editor original e o Test Play mostrou `Hello, Codex!`; depois do Undo oficial, um clone do LMU restaurado abriu e o segundo Test Play mostrou a fala original e a continuidade do evento. O journal terminou `undone`, o hash de `Map0001.lmu` voltou a `e7c5fe03…50caf04`, os 48/48 arquivos da raiz transacional voltaram ao inventário inicial e os 7/7 arquivos do projeto original coincidiram com o manifesto inicial.

A validação visual e os dois Test Plays ocorreram em clones independentes para preservar a revisão completa exigida pelo Undo. Ao abrir o clone pós-Undo, o RPG Maker normalizou o título raiz em `RPG_RT.lmt` e o nome do arquivo `.r3proj`; esses efeitos ficaram somente no clone e não mudaram mapas ou banco de dados. Uma falta do drive `S:` no prefixo Proton causou um erro inicial ao abrir `System2C`; o mapeamento temporário para a biblioteca Steam permitiu o Test Play e foi removido após o encerramento.

**Decisão:** aceitar como evidência de ponta a ponta somente esta substituição existente de uma linha de diálogo em cópia QA descartável. Esta homologação não libera apply em projetos reais, escrita pelo MCP default, criação de eventos/NPCs nem declara a passabilidade geral da fixture. O checklist geral R01 (salvamento/reabertura e outros eventos/páginas) continua pendente. As capturas e inventários permanecem fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.

## R07 — busca de posições e acesso adjacente — 2026-12-13

O Project Core reutiliza o mesmo snapshot LMU/LDB para `move`, `route` e `candidates`. A busca de candidatos é Manhattan, limitada a raio 4 e 20 resultados; BFS de rota é limitado a 10.000 nós e aceita até 32 posições hipoteticamente bloqueadas. O resultado separa ocupação, entrada conhecida no tile e acesso de interação. Com origem explícita, o caminho termina num tile adjacente enquanto o tile futuro do NPC permanece bloqueado. Estados ou arestas sem semântica suficiente são `UNKNOWN`; busca truncada nunca vira prova de impossibilidade.

`proposal_validate` agora acrescenta diagnóstico de passabilidade somente consultivo para drafts NPC com identidade/revisão atuais. A resposta declara `affects_structural_validity=false`; a validade continua baseada em schema e contexto. Como o contrato do draft não registra posição atual do jogador, o diagnóstico mantém acesso de interação `UNKNOWN` por `player_origin_required`. Uma posição candidata ou diagnóstico não cria operação executável e não libera escrita.

**Evidência e limite:** testes unitários cobrem ocupação hipotética, busca candidata, bloqueio por entrada, tile adjacente e ausência de origem. O smoke stdio no clone operacional reproduz as quatro observações R01 e mantém propostas sem origem explícita em `UNKNOWN`. Uma conversa Codex Desktop atualizada chamou `map_passability` no projeto original com snapshot consistente. No Test Play do clone, o bloqueio inferior `(11,5)→(11,4)` (tile 5092, máscara 0) e a passagem leste desde a mesma posição foram confirmados; o BFS MCP retornou `(10,6)→(11,6)→(11,5)→(12,5)`, caminho percorrido no jogo. A rota também levou ao tile adjacente do evento touch `Basement` em `(12,4)`; a tentativa de toque mostrou o prompt e a resposta “No” evitou a transferência. O analisador manteve `UNKNOWN` para a entrada e a rota ao tile por `event_trigger_effect_unmodeled`, e marcou o tile do evento como ocupado para candidatos. Isso amplia a evidência de movimento, navegação e evento sem atribuir semântica não implementada. Em comparações de autotiles inferiores com máscara 48, o ID 33 (tile 4533) permitiu a passagem pela abertura em ambos os sentidos `(10,8)↔(10,9)`, e o ID 41 (tile 4541) bloqueou a parede sólida tanto no MCP quanto no Test Play; demais prioridades, formas de autotile, máscaras, candidatos e eventos seguem parcialmente homologados. R07 permanece `IN_PROGRESS`; veja [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md) e o [DEVLOG](../DEVLOG.md).


No Test Play posterior, a rota oeste no clone `(10,6)→(9,6)→(8,6)` também concordou com `map_passability`; essa amostra não altera os limites de cobertura nem a semântica conservadora de `UNKNOWN`.

Sondagens read-only adicionais deixaram explícito que mapas com estado Auto Start/Parallel ou movimento dinâmico ainda não modelado retornam `UNKNOWN`. A busca candidata conserva o tile sugerido como bloqueado durante a rota e relata acesso adjacente somente como diagnóstico; nenhum NPC ou arquivo foi criado. Esses limites não alteram o contrato somente leitura.

Uma consulta e um Test Play adicionais confirmaram a fronteira da página de ALEX: ela exige variável 100 igual a 1. A aresta `(10,6)→(10,5)` ficou `UNKNOWN` sem estado; com 100=0 ou 2, MCP retornou `BLOCKED` pelo evento same-layer ativo; com 100=1, `PASSABLE`. No Test Play, definir 100=2 pelo F9 manteve o jogador em `(10,6)` ao tentar subir. A concordância vale para esta página e este estado; não substitui a cobertura de outras condições e mantém PASS-03/PASS-06 parciais. O clone (47/47) e o original protegido (7/7) mantiveram os hashes do preflight; evidência fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-alex-page-boundary-2026-12-13/`.

Para `mode=candidates`, a adjacência de entrada e interação também atravessa o eixo de loop unidirecional já suportado (`scroll_type=1` vertical ou `2` horizontal) quando a dimensão é maior que um. Cada vizinho mantém a direção do passo, inclusive quando os dois sentidos chegam à mesma coordenada em um eixo de dois tiles; a entrada do candidato avalia a direção inversa do vizinho para o candidato. `scroll_type=3` e dimensão cíclica unitária continuam inconclusivos. Testes sintéticos cobrem as máscaras direcionais; ainda não houve Test Play específico de candidato junto a uma borda cíclica, e a busca Manhattan de coordenadas candidatas não envolve o raio pelo mapa.

**Evidência de gráfico upper ChipSet — 2026-12-13:** em uma cópia descartável separada da fixture, EV0016 em `(10,9)` foi configurado no editor com gráfico upper ChipSet de índice 2, camada below e trigger action. `event_read` retornou `tile_id=null`, `character_name=null`, `character_index=2`. No Test Play, a tentativa de entrar em `(10,9)` a partir de `(10,8)` foi bloqueada; a implementação anterior, que consultava apenas `tile_id`, retornava `PASSABLE`. A leitura agora preserva `UNKNOWN` e a rota mantém `tile_index=2` no exemplo. O MCP release confirmou resultado `UNKNOWN` e hashes inalterados durante leitura. A alteração em `Map0002.lmu` ficou restrita à cópia descartável; o clone operacional (47/47) e o original (7/7) mantiveram seus manifests. Capturas e JSON de consulta estão fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/evidence/r07-event-tile-graphic-2026-12-13/`. Consulte a referência de campos da [página de evento LCF](https://wiki.easyrpg.org/development/data-structure-reference/lcfmapunit/map-event/event-page); ela documenta a representação, enquanto o Test Play local comprova apenas este caso.

#### Diagnóstico de rotas inconclusivas

O BFS mantém `UNKNOWN` quando arestas desconhecidas podem afetar a conclusão. A resposta route inclui até 16 exemplos observados, com coordenadas, direção e motivos resumidos; diagnósticos de evento são limitados a quatro por exemplo, com indicadores de truncamento. A amostra melhora a rastreabilidade, mas não prova rota nem impossibilidade e não avalia efeitos do evento. Na fixture R01, duas arestas em direção ao tile touch `Basement` ID 18 explicaram a rota `UNKNOWN` para `(5,1)`. O status e a leitura permanecem conservadores.

## Atualização R07 — `scroll_type=3` nos dois eixos — 2026-12-14

A implementação somente leitura agora aplica wrapping em ambos os eixos para movimento direto com direção explícita, BFS intramapa e adjacência de entrada/interação de candidatos quando a dimensão do eixo é maior que um. Testes Rust cobrem as quatro direções de movimento/rota e candidatos nas bordas. Dimensões unitárias, valores ausentes ou desconhecidos e demais semânticas não comprovadas continuam conservadores.

Em uma cópia descartável aberta no RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0/Xephyr, o mapa 2 (20×15) foi salvo com `scroll_type=3`. `lcf2xml` confirmou a gravação. Test Play e MCP read-only concordaram nos cruzamentos `(0,4)↔(19,4)` e `(11,0)↔(11,14)`, no retorno visual à cena inicial, nas rotas de uma aresta e em duas consultas de acesso candidato. Essa evidência valida uma amostra do mapa e não libera escrita, NPC, outras máscaras ou estados de evento. O clone de referência (47 arquivos) e o projeto protegido (7 arquivos) permaneceram iguais ao preflight; somente `Map0002.lmu` e `RPG_RT.lmt` da cópia descartável foram alterados. Respostas, hashes, XML e capturas ficam fora do Git no diretório de evidências local descrito em [ROADMAP R07](../ROADMAP_R07_PASSABILITY.md).


## Busca de candidatos em mapas cíclicos — 2026-12-14

`map_passability(mode=candidates)` usa distância Manhattan mínima com wrapping nos eixos configurados pelo `scroll_type` (`1` vertical, `2` horizontal, `3` ambos), quando o eixo tem mais de um tile. Offsets diferentes que chegam à mesma coordenada são deduplicados antes da ordenação/limite de resultados. O cálculo continua somente consultivo: ocupação, entrada e acesso de interação são validados separadamente, e qualquer semântica não modelada continua `UNKNOWN`. Testes cobrem eixos configurados, sem loop, dimensões curtas e eixo unitário. Uma consulta MCP real no clone R01 com loop horizontal incluiu `(0,4)` a partir do centro/origem `(19,4)`, retornou acesso `PASSABLE` e preservou os hashes dos 47 arquivos; a evidência está no roadmap R07. Isso não habilita escrita nem generaliza homologação de NPC para eixos verticais/duplo-loop.

## Evidência R07 — lower autotile sólido ID 39 — 2026-12-14

Em uma cópia descartável da fixture, o MCP read-only e o RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 concordaram: o movimento `(18,9)→(17,9)` foi bloqueado pelo lower tile 4539/autotile ID 39/máscara 48; o controle `(18,9)→(18,8)→(18,9)` foi permitido. O clone operacional permaneceu 47/47, o projeto protegido 7/7 e a cópia experimental não mudou durante o Test Play. A evidência local e os limites estão em [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md). A amostra não generaliza a tabela de autotiles nem altera o estado `IN_PROGRESS` de R07.

## Evidência R07 — lower autotiles ID 43 e 45 — 2026-12-14

Em uma cópia descartável no mapa 3 `World Map`, o Test Play do RPG Maker 2003 Steam 1.1.2.1 via Wine 10.0 e o MCP read-only concordaram: `(6,1)→(5,1)` passou sobre o lower tile 4143/autotile ID 43/máscara 15, e `(5,1)→(6,1)` retornou sobre o lower tile 4145/autotile ID 45/máscara 15. O clone operacional permaneceu 47/47, o projeto protegido 7/7 e os arquivos da cópia permaneceram estáveis durante Test Play. A evidência e os limites estão em [ROADMAP R07-PASSABILITY](../ROADMAP_R07_PASSABILITY.md). É uma amostra localizada, não homologação geral nem autorização para escrita; R07 permanece `IN_PROGRESS`.
