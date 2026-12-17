# sgd-maker

Base para desenvolver ferramentas que trabalhem com projetos do RPG Maker 2003 e investiguem a geração de jogos para Mega Drive. A arquitetura inicial e a ordem de desenvolvimento estão em [roadmap](docs/ROADMAP_RM2K3_AI_STUDIO.md); o estado e as evidências da implementação ficam no [DEVLOG](docs/DEVLOG.md).

## Ambiente inicial

- RPG Maker 2003 da Steam, instalado localmente. O caminho pode variar conforme a biblioteca Steam usada.
- Rust estável, instalado pelo [rustup](https://rustup.rs/). O arquivo `rust-toolchain.toml` seleciona `stable` com `rustfmt` e `clippy`.
- CMake, compilador C++17, `pkg-config`, ICU e Expat para compilar a [liblcf](https://github.com/EasyRPG/liblcf), que lê e grava formatos do RPG Maker 2000/2003.

Ferramentas como SGDK, Docker, rpgsync, EasyRPG Player e ferramentas de arte não são dependências de execução do SGD Maker. A avaliação do rpgsync está registrada em [ADR 0005](docs/adr/0005-rpgsync-reuse.md); sua POC opcional não é usada pelo CLI, MCP ou bridge.

O crate `sgd-maker-narrative-memory` implementa o modelo tipado, armazenamento SQLite local isolado por projeto, derivação read-only de fatos do Project Core, busca seletiva paginada e diagnósticos determinísticos de consistência. A importação é idempotente na mesma revisão e falha de forma fechada quando encontra revisão antiga ou lote incompleto. A reconciliação explícita recebe um lote completo de snapshot e a revisão anterior esperada, invalida fatos LCF derivados anteriores preservando-os como histórico, e importa a visão nova atomicamente; decisões e outras origens são preservadas. O MCP opcional expõe busca, sync, proposta, decisão, exportação e exclusão limitadas ao projeto do processo e a um SQLite local configurado no startup. Ainda não há observador automático de alterações nem reconciliação de documentos narrativos. A cobertura atual indexa mapas, eventos, textos de comandos, condições de página e atores; quests e documentos narrativos seguem pendentes. Essa memória não concede capacidade de escrita no projeto.

## Dependências locais

No Ubuntu, instale o Rust estável e os componentes do projeto:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable --component rustfmt,clippy
. "$HOME/.cargo/env"
```

O ambiente atual já possui `build-essential`, CMake, `pkg-config`, ICU e Expat. Se precisar instalá-los em outra máquina:

```sh
sudo apt install build-essential cmake pkg-config libicu-dev libexpat1-dev
```

Compile a liblcf 0.8.1 e suas ferramentas em uma pasta temporária, instalando no prefixo local do usuário:

```sh
git clone --depth 1 --branch 0.8.1 https://github.com/EasyRPG/liblcf.git /tmp/liblcf-0.8.1
cmake -S /tmp/liblcf-0.8.1 -B /tmp/liblcf-0.8.1-build \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$HOME/.local" \
  -DLIBLCF_WITH_INI=OFF \
  -DLIBLCF_ENABLE_TESTS=OFF \
  -DLIBLCF_ENABLE_BENCHMARKS=OFF \
  -DLIBLCF_UPDATE_MIMEDB=OFF
cmake --build /tmp/liblcf-0.8.1-build --parallel
cmake --install /tmp/liblcf-0.8.1-build
```

`LIBLCF_WITH_INI=OFF` omite a dependência `inih`, necessária para compilar o EasyRPG Player, que não faz parte deste setup. Para usar as ferramentas instaladas nesta sessão:

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export LD_LIBRARY_PATH="$HOME/.local/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
```

Confirme as versões com `rustc --version` e `cargo --version`; confirme as ferramentas com `command -v lcf2xml lcfstrings` e `lcfstrings --help`.

## CLI inicial

Carregue o ambiente Rust e execute o diagnóstico:

```sh
. "$HOME/.cargo/env"
cargo run -p sgd-maker -- doctor
```

O `doctor` informa também arquitetura PE e `FileVersion` do editor encontrado. Ele lê somente os metadados do executável: não inicia o RPG Maker nem altera a instalação Steam.

Para fazer preflight read-only da conexão QA do Codex:

```sh
cargo run -p sgd-maker -- doctor mcp-qa
```

O comando retorna JSON com hash/versão do MCP configurado, processos Linux que ainda usam inodes removidos, plugin e schemas instalados, identidade/revisão do único projeto `sgd-maker-r03-qa` e inventário de transações. Ele só abre a raiz se estiver sob `~/.local/share/sgd-maker/qa-fixtures` e tiver marcador válido de cópia descartável; não lê manifests via symlink, não valida bundles, não executa recovery e não altera projeto/staging. O relatório distingue a flag `--qa-automatic`, os quatro modos declarados e processos iniciados com modo incompatível. Isso é somente leitura: a configuração declarada não comprova a política efetiva carregada pelo host Codex. Catálogo, transporte e aprovação efetiva continuam `UNVERIFIED` até evidência do host.

O doctor não consulta o catálogo MCP da conexão aberta no Codex Desktop. Compare `tools/list` dessa conexão com um smoke read-only do binário release atual; a versão atual inclui `variable_usage` e `switch_usage`. Se alguma faltar, trate o catálogo como antigo e não use essa sessão para selecionar referências em uma nova transação. Reinicie somente a conexão afetada em **Settings → MCP servers**; isso não confirma a política de aprovação efetiva.

Para ler um projeto sem alterá-lo:

```sh
cargo run -p sgd-maker -- inspect "/caminho/do/projeto RPG Maker" --json
```

`inspect` copia somente `RPG_RT.ldb`, `RPG_RT.lmt`, `RPG_RT.ini` e arquivos `Map*.lmu` para uma pasta temporária privada, converte as cópias com `lcf2xml` e remove a pasta temporária ao terminar. Não grava XML nem altera arquivos no projeto informado. `RPG_RT.exe` é lido diretamente só para extrair sua versão PE; ele não é copiado nem enviado ao conversor. O JSON identifica o modo de leitura (`--2k3`), obtém `engine_version` do `FileVersion` em `RPG_RT.exe` quando disponível e informa a versão local da liblcf. Sem executável ou recurso de versão, o campo fica `null`; um executável presente sem versão reconhecida gera diagnóstico. Esse campo descreve o runtime do projeto, não a versão do editor que o criou. A inspeção expõe tipos de nó (raiz, mapa e área), atributos e equipamento de atores, switches e variáveis, além de condições, gráficos, movimento e gatilhos de páginas de evento. Comandos de evento mantêm código, indentação, texto e parâmetros brutos; códigos desconhecidos não são reinterpretados. Se o INI não estiver em UTF-8, o título não é decodificado e um diagnóstico é emitido. A conversão atual não comprova preservação de chunks LCF desconhecidos; escrita e round-trip de produção continuam desativados até homologação. A investigação do Maniacs Patch também não comprovou uma ABI geral para plugin; veja as [decisões de integração](docs/adr/0001-editor-integration.md) e de [fronteira LCF](docs/adr/0002-lcf-read-write-boundary.md).

Para inspecionar a estrutura binária LCF sem escrever nela:

```sh
cargo run -p sgd-maker -- audit-lcf "/caminho/do/projeto/RPG_RT.ldb" --json
```

`audit-lcf` informa chunks encontrados, IDs, offsets, tamanhos, hashes de payload e campos que o schema estrutural reconhece. Payloads opacos não são percorridos recursivamente; um relatório sem chunks desconhecidos não libera escrita nem comprova round-trip. Consulte o [ADR da fronteira LCF](docs/adr/0002-lcf-read-write-boundary.md).

O [roteiro da fixture R01](docs/QA_FIXTURE_R01.md) usa a fixture-base em `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture` e um clone operacional separado para edição/Test Play. **R01-QA-FINAL passou em 2026-12-13:** Test Play confirmou as duas páginas de `Auto Process` pelos valores 0, 1 e 2 da variável 100; a matriz documenta quatro amostras de movimento; e uma Battle Test `Grassland 1` terminou em vitória. A batalha usou o executável da instalação Steam sob Wine 10.0 do sistema; sob Proton Experimental 11.0-100, abrir `Troops` ainda reproduz uma violação de acesso. A causa interna não foi provada. Os quatro conjuntos protegidos coincidem com os manifestos de preflight e a leitura MCP após o teste permaneceu consistente e read-only. A matriz não representa passabilidade integral. Xephyr `:100` usa Xauthority privada e TCP desabilitado, sem reconfigurar GNOME/Wayland ou GDM; como janela aninhada, pode mover ponteiro e foco do desktop principal, portanto não fornece isolamento absoluto. A diferença do F9 entre ALEX e World Map também não foi diagnosticada; os casos Auto Process foram alcançados pelo fluxo nativo de eventos sem alterar o evento testado. Veja os resultados, hashes e evidências locais em [QA_FIXTURE_R01.md](docs/QA_FIXTURE_R01.md).

#### Display dedicado para QA gráfico

Inicie Xephyr/Openbox com `scripts/start-qa-desktop.sh`; o script informa `DISPLAY`, Xauthority e diretório runtime. Inicie o RPG Maker/Proton com esse `DISPLAY` e abra somente o clone descartável indicado no roteiro. Feche as janelas do display antes de executar `scripts/stop-qa-desktop.sh`; o script recusa encerrar Xephyr enquanto ainda houver janelas abertas e recupera a parada parcial de Xephyr ou Openbox após verificar processos e clientes X11. Não use `xhost +` nem rode os scripts como root. A janela aninhada compartilha foco/ponteiro com o desktop externo; use uma VM para exigir isolamento completo da sessão principal.
### R03/R04 — transação experimental de uma linha em cópia descartável

`sgd-maker-transaction-store` guarda `before.lmu`/`after.lmu` e manifesto em staging externo. Antes de approval/apply, o MCP recalcula proposta e ChangeSet com o Project Core e compara operação, revisão, hashes e bytes staged; bundles alterados junto com o manifesto são recusados. Recovery de transação pode reconciliar o journal e remover um temporário da raiz da cópia, então `change_set_recover` só aparece no processo dedicado com `--write-root` validado para a mesma cópia marcada. Sem essa permissão, o worker recusa recovery antes de abrir a raiz do projeto. A reconciliação compara hashes e revisão observados e nunca repete apply/undo.

O servidor normal permanece read-only e expõe 20 ferramentas. Com `--staging-root` explícito, acrescenta somente `change_set_stage` (21 ferramentas); recovery não está disponível nesse modo. No processo dedicado com `--staging-root`, `--write-root` exatamente igual à raiz autorizada e marcador válido de cópia descartável, o catálogo chega a 25 ferramentas e inclui recovery, approval, apply e undo. O modo padrão de escrita exige aprovação humana individual via Codex (`approval_mode="prompt"`) para cada chamada. A exceção `QA_AUTOMATIC` exige a flag explícita `--qa-automatic` e a conexão `sgd-maker-r03-qa`; o processo falha ao iniciar se projeto, staging, write-root, marcador, symlinks ou raízes não cumprirem o escopo descartável em `~/.local/share/sgd-maker/qa-fixtures`. Somente essa conexão pode declarar `approval_mode="approve"` nas quatro ferramentas. A autorização QA gera `qa_authorization.json` e um journal com modo/hash próprios; não cria nem alega recibo humano. `confirmation_context` e recibos vinculam conexão, raiz canônica, nome/ID/revisão, transação, operação e hashes. O servidor revalida o contexto e os bytes antes de cada etapa; recovery reconcilia sem replay, e backup, atomicidade, readback, rollback e checks estruturais continuam obrigatórios. Nunca passe `--qa-automatic` à conexão normal nem use o modo em projetos reais. Testes cobrem escopo, symlinks, hashes, concorrência, journal, interrupção, encerramento de worker e tentativas de undo após alterações externas.

O diagnóstico atual do host e a proposta de autorização local QA em lote ficam em [`QA_AUTH_01_PROPOSAL.md`](docs/QA_AUTH_01_PROPOSAL.md). A proposta não altera o fluxo transacional nem concede escrita; exige revisão e homologação próprias.

`sgd-maker-project-core` planeja em memória uma substituição de linha `ShowMessage_2` existente (`20110`) e a criação de eventos NPC do zero, sem template. Para NPC, exige candidato do mesmo snapshot com acesso adjacente `PASSABLE`, origem, runtime state, charset existente e ID vinculados ao draft; preserva hashes dos eventos existentes e retorna somente metadados/diff, sem expor bytes LCF. B04B adiciona um NPC de uma página com saudação e duas escolhas tipadas; o rótulo nativo tem até 16 caracteres (o encoding pode impor menos bytes), sem escolhas aninhadas ou comandos arbitrários. B04C está homologado em um perfil QA limitado de contador e condição composta; a sua evidência funcional é ASCII. R07-ENC comprova separadamente Windows-1252 no perfil de fixture, editor e revisão descritos no [roadmap de encoding](docs/ROADMAP_R07_ENCODING.md); isso não generaliza para outros projetos, encodings, extensões ou versões. B04D está homologado em uma fixture descartável para uma rota horizontal cardinal repetitiva; a passabilidade de cada segmento é estática e obstáculos dinâmicos só foram observados no cenário específico descrito no roadmap. Os perfis não comprovam comportamento geral do runtime. O Transaction Store só opera em uma cópia descartável marcada. `QA_AUTOMATIC` é restrito à conexão QA dedicada e não representa aprovação humana nem libera projetos reais; o MCP normal permanece read-only. Para diálogo, o comando de abertura `Show Message` (`10110`) contém a primeira linha e é preservado; selecioná-lo é rejeitado. A operação de substituição também exige que mapa, evento, página, índice e texto coincidam com a proposta revisada. A edição tipada não cobre face de evento (`10130`), entrada numérica (`10150`) ou comandos arbitrários. A clonagem de NPC segue removida por herdar comandos/condições não pedidos.

### R07-ENC — evidência de encoding limitada à revisão QA

O projeto de referência não declara encoding no `RPG_RT.ini`. O perfil local `project-encoding-evidence-v1` só é carregado pela conexão QA dedicada, verifica a amostra gravada pelo RPG Maker, bytes, manifesto e hashes das capturas, e vincula o resultado à identidade e à revisão-base exatas. Quando `project_inspect.data.text_encoding` informa `effective=windows-1252`, hash de evidência e origem `editor_runtime_evidence` ou `editor_runtime_evidence_continuity`, o Project Core passa `--encoding windows-1252` explicitamente ao `lcf2xml` e ao serializador. A origem contínua só é retornada após verificar, em modo read-only, toda a cadeia de autorizações, journals, bytes e revisões aplicadas; se houver divergência ou elo ausente, texto não ASCII continua bloqueado. Não se adiciona `Encoding=1252` ao INI, não se altera locale global e não se presume que todo projeto RM2K3 use Windows-1252.

O RPG Maker 2003 Steam 1.1.2.1 foi homologado com acentos e pontuação no clone QA para criação de NPC com duas escolhas e substituição de uma linha `20110`; ambos os ciclos usaram staging, autorização QA, Test Play e Undo oficiais. Os hashes, caminhos de captura e limites estão no [DEVLOG](docs/DEVLOG.md) e no [ADR 0016](docs/adr/0016-editor-runtime-encoding-evidence.md). O perfil permanece local e não libera escrita em projetos reais. A conexão MCP release independente foi usada para esse ciclo; isso não homologa uma conversa pelo Codex Desktop com o perfil local carregado.

### R08 — autoria contextual em andamento

O inventário R08.01 está registrado em [ROADMAP_R08_CONTEXTUAL_AUTHORING.md](docs/ROADMAP_R08_CONTEXTUAL_AUTHORING.md). O código atualizado define catálogos de 20/21/25 ferramentas conforme o perfil; a observação anterior desta sessão encontrou catálogos Desktop obsoletos e ainda não comprova a política efetiva do host. A skill fonte 0.3.20 mantém drafts JSON internos às ferramentas e orienta resumir ao usuário conteúdo, localização evidenciada, validações, preview e resultados realmente observados. A versão carregada na sessão Desktop ainda precisa ser confirmada. O preview e staging ligam a serialização ao hash da evidência; um verificador read-only reconstrói revisões aplicadas encadeadas e propaga a prova somente quando cada elo passa. Dois applies consecutivos com textos Windows-1252 foram inspecionados por processo novo; os dois Undos oficiais restauraram a revisão/hash-base. A segunda saída passou por readback liblcf, sem novo Test Play. A conexão Codex Desktop ainda não comprovou a carga da configuração e do plugin atuais.

Em 2026-12-12, `tx-7b32809d2f6201f8b74bc16b` completou o ciclo de uma troca de diálogo em cópia descartável: preview/staging, aprovação humana pelo MCP Codex, apply atômico com backup/readback, conferência do texto no editor e Test Play, Undo oficial e segundo Test Play com o texto original. O LMU passou de `e7c5fe03…50caf04` para `9edf95bf…e3527` e voltou a `e7c5fe03…50caf04`; journal final `undone`. A operação ficou restrita ao evento `Inti` (mapa 1, evento 9, página 1, comando 2); o comando protegido `10110` e os demais comandos foram preservados. A operação limitada está homologada experimentalmente na fixture; nenhum fluxo de escrita em projeto real é liberado.

O editor e o Test Play foram usados em clones separados para preservar a raiz da transação. No clone de validação após Undo, o RPG Maker normalizou o título raiz em `RPG_RT.lmt` e o nome do `.r3proj`; esse efeito ficou isolado nessa cópia descartável. A raiz da transação terminou byte a byte igual ao inventário inicial (48/48 arquivos), com journal `undone`. O projeto original `SegaMegaDriveMaker` permaneceu igual nos 7/7 arquivos inventariados. Evidências e hashes locais estão fora do Git, em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.

**R04-HARDEN passou na fronteira do código em 2026-12-13:** recibos v1.1 vinculam connection/root/project name+ID/revision/transaction/operation/hashes; recibo e journal de approval são reconciliáveis após interrupção; falhas mutáveis retornam efeito indeterminado e proíbem replay automático. Testes de subprocesso encerram workers em oito pontos de approval/apply/undo e exercitam recovery pelo dispatcher MCP sem repetir o rename. Os checkpoints existem somente no build de testes. Essa hardening protege também a nova operação NPC tipada. O modo manual conserva aprovação individual; o modo QA automático e seus limites estão descritos em [ADR 0011](docs/adr/0011-qa-automatic-disposable-mode.md). Veja os resultados em [DEVLOG](docs/DEVLOG.md).

Para repetir um smoke MCP stdio contra a fixture R01 descartável, use `--passability-check` para consultar 22 amostras diferenciais de movimento, uma rota e limites de estado dinâmico já registrados. A verificação é read-only e usa somente o clone QA:

```sh
cargo build --release -p sgd-maker-mcp
LD_LIBRARY_PATH="$HOME/.local/lib" SGD_MAKER_LCF2XML="$HOME/.local/bin/lcf2xml" \
  python3 scripts/smoke_mcp_qa_fixture.py \
  --project "$HOME/.local/share/sgd-maker/qa-fixtures/experiments/r01-final/SGD Maker QA Fixture" \
  --passability-check
```

Para exercitar `change_set_stage`, acrescente `--stage`. O smoke prepara uma troca ASCII segura em `Inti` (mapa 1, evento 9, página 1, comando 2), verifica manifesto/hashes, executa `audit-lcf` no LMU staged e pede ao `lcf2xml` local para reler a fala. Como o INI da fixture não declara encoding, o smoke não presume um encoding para texto acentuado. Para testar o catálogo dedicado com recovery, acrescente também `--write-check` e use uma cópia QA descartável marcada, por exemplo `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/SGD Maker QA Fixture`. O recovery pode reconciliar o journal externo e remover somente um temporário da transação nessa cópia; o smoke sem interrupção não contém temporário de projeto para remover. Approval/apply/undo recebem argumentos incompletos e são recusados. O staging do smoke é temporário e não equivale à chamada pelo Codex Desktop.

Para executar a POC diferencial do rpgsync, instale a revisão auditada em um ambiente Python separado e acrescente `--rpgsync-poc` ao comando. Defina `PYTHONPATH` para o checkout/ambiente da biblioteca. A POC primeiro chama `proposal_validate` e `change_set_preview` pelo MCP, aplica a operação tipada em memória, compara o hash completo com o Project Core e grava o resultado apenas em diretório temporário. Se `SGD_MAKER_LCF2XML` estiver definido, também exige a releitura pela liblcf. O commit auditado, licença, setup de teste e limites estão no [ADR 0005](docs/adr/0005-rpgsync-reuse.md).

No modo padrão, o script chama `project_inspect`, `project_refresh`, `map_read`, `event_read`, `proposal_validate` e `change_set_preview`, confirma identidade/revisão e o hash do LMU antes/depois e não grava nem faz staging. Com `--stage`, chama `change_set_stage` e usa staging temporário. Somente com `--write-check` o smoke habilita recovery, verifica que o bundle completo foi preservado e remove a raiz temporária ao terminar. É um cliente JSON-RPC de teste independente; não equivale a uma chamada pelo Codex Desktop. O resultado local mais recente está no [DEVLOG](docs/DEVLOG.md#2026-12-12--r03-rpgsync-e-timeout-de-workers-mcp).

## Leitura por agentes — R05

O workspace também oferece `sgd-maker-project-core`, reutilizado pelo MCP e pela bridge. Ele não grava nos projetos. Cada sessão é vinculada a uma única pasta de projeto informada explicitamente no startup. A revisão SHA-256 cobre `RPG_RT.ldb`, `RPG_RT.lmt`, `RPG_RT.ini`, `RPG_RT.exe` e `Map*.lmu` presentes na raiz; assets gráficos/sonoros não entram nesse manifesto. Se um arquivo coberto mudar, a sessão recusa novas leituras até que `project_refresh` recapture uma revisão estável da mesma pasta.

O servidor MCP usa stdio e publica somente as ferramentas implementadas:

- `project_inspect`, `map_list`, `map_read`, `map_passability`, `event_read`
- `actor_list`, `actor_read`, `database_catalog_list`, `database_record_read`, `switch_list`, `variable_list`, `asset_list`
- `lcf_audit`, `project_validate`, `proposal_validate`, `change_set_preview`, `project_refresh`, `npc_candidate_plan`
- `switch_usage` — varredura read-only de referências possíveis a switches em parâmetros numéricos de comandos e condições de páginas LCF.
- `variable_usage` — varredura read-only de referências possíveis a variáveis em comandos, condições de página e escapes de texto LCF.

`switch_usage` e `variable_usage` retornam referências potenciais localizadas em `RPG_RT.ldb` e mapas LMU. A consulta de switches inclui campos LDB explícitos, condições `switch_a`/`switch_b` de páginas e parâmetros numéricos de comandos. Igualdade numérica em parâmetros é tratada como possível referência e pode gerar falsos positivos. Ambas as consultas permanecem inconclusivas se conversão, diagnóstico semântico ou auditoria estrutural estiver incompleta. `no_references_found_in_complete_scan` só aparece quando todas as fontes LDB/LMU foram convertidas, o relatório semântico não tem diagnósticos e as auditorias LCF não encontram chunks desconhecidos; o resultado cobre dados LCF convertidos, não extensões externas ao LCF. Nenhuma consulta escolhe nem altera IDs.

O handshake MCP anuncia `sgd-maker-mcp` e somente as ferramentas disponíveis no processo atual. Contratos MCP estão na versão `1.0`; listas paginam 1–100 itens; cada resposta é limitada a 256 KiB e chamadas têm timeout de 55 s. Workers têm concorrência limitada a dois. Após substituir um binário Linux, workers já iniciados continuam usando a imagem mapeada via `/proc/self/exe`; reinicie a conexão MCP para atualizar o catálogo de ferramentas. `project_refresh` altera só o contexto em memória e publica revisão se nenhuma atualização concorrente mais recente venceu. `map_read` inclui dimensões/eventos, mas não calcula passagem. `map_passability` oferece consultas de movimento cardinal, rota intramapa e busca limitada de posições candidatas. A busca considera ocupação e entrada no tile; com uma origem explícita, também verifica rota até um tile adjacente enquanto simula o NPC bloqueando sua própria posição. O `runtime_state` aceita estados explícitos de switches, variáveis, posse de itens e presença de atores; IDs omitidos permanecem desconhecidos. Temporizadores e condições não suportadas continuam `UNKNOWN`. Resultados incompletos são `UNKNOWN`; quando registros de evento não puderem ser indexados, movimento e ocupação de candidatos também permanecem inconclusivos. Consultas de rota incluem até 16 exemplos de arestas desconhecidas com direção e motivo, preservando `tile_index` nos diagnósticos de gráficos upper ChipSet sem transformar incerteza em bloqueio. Eventos ativos same-layer bloqueiam quando o trigger é suportado; touch/collision permanecem `UNKNOWN`. Um gráfico de evento em outra camada também retorna `UNKNOWN` enquanto a colisão não estiver modelada, tanto para `tile_id` não zero quanto para `character_name` vazio com `character_index` não zero (gráfico upper ChipSet RM2k3). A ferramenta não executa eventos nem transfere de mapa. Para propostas NPC, `proposal_validate` acrescenta `data.passability_diagnostic` consultivo, vinculado à revisão atual e explicitamente excluído de `data.valid`. Sem origem explícita, o acesso de interação permanece `UNKNOWN`. Isso não certifica todos os mapas nem autoriza escrita de NPC. O catálogo normal possui 20 ferramentas, incluindo `switch_usage`, `variable_usage`, `npc_candidate_plan`, `database_catalog_list` e `database_record_read`; `change_set_preview` também aceita experimentalmente `event.npc.create` tipado e vinculado ao candidato do snapshot, mas só devolve hashes/diff e não libera staging, approval, apply ou undo. O staging segue restrito ao diálogo. A conexão de escrita descartável é outra configuração e outro escopo. Consulte o [roadmap de passabilidade R07](docs/ROADMAP_R07_PASSABILITY.md).

O analisador cobre somente as regras listadas em [ROADMAP_R07_PASSABILITY](docs/ROADMAP_R07_PASSABILITY.md). No clone QA, Test Play confirmou movimentos leste/norte, bloqueio de ALEX com variável 100=0, entrada após variável 100=1, acesso ao tile adjacente com o evento bloqueado, movimento de camada superior sem flag de passagem acima em `(7,6)→(6,6)` e `(6,6)→(7,6)`, passagem nos dois sentidos `(10,8)↔(10,9)` pela abertura do autotile inferior 4533/ID 33 (máscara 48), e ida e volta `(5,1)→(4,1)→(5,1)` pela abertura inferior dos autotiles ID 35/33 (máscara 48), o bloqueio do autotile inferior sólido 4541/ID 41 (máscara 48) e o bloqueio `(8,4)→(8,3)` por camada superior. Um reteste isolado também confirmou visualmente `(16,1)→(17,1)` sobre autotiles inferiores ID 33→37 (máscara 48), em acordo com a consulta MCP. Em uma cópia descartável, o Test Play percorreu `(9,13)→(9,14)→(10,14)→(9,14)→(9,13)`; o tile `(9,14)` é lower autotile ID 34, máscara 15, e os quatro movimentos concordaram com consultas MCP. Em uma amostra adicional, `(11,5)→(11,4)` foi bloqueado pelo tile inferior 5092 (máscara 0), enquanto `(11,5)→(12,5)` passou; com variável 100=1, o jogador também entrou em ALEX em `(10,5)` e ficou nesse tile ao tentar norte para `(10,4)`, bloqueado pelo lower tile 3078/máscara 0. A rota MCP desde `(10,6)` retornou `(10,6)→(11,6)→(11,5)→(12,5)`, percorrida no Test Play. Também foi confirmado que a rota até a casa adjacente `(12,5)` permite alcançar o evento `Basement` de toque em `(12,4)` e que tentar entrar nele exibe seu prompt. A ferramenta continua retornando `UNKNOWN` para essa aresta, pois não simula os efeitos do evento. As amostras concordaram com consultas MCP. Em 2026-12-14, um clone descartável também confirmou em Test Play a seleção da página 1 de ALEX condicionada à Potion ID 1 após um evento auxiliar de concessão; o readback confirmou a condição e a captura mostra o diálogo dessa página. Essa evidência não lê o inventário diretamente nem amplia a cobertura geral. Uma conversa Codex Desktop atualizada também chamou `map_passability` no projeto original; em `MAP0001` (100×100), a aresta `(0,0)→(1,0)` retornou `BLOCKED` por `lower_layer_direction_block`, com snapshot consistente e revisão rastreável. A cobertura continua parcial, incluindo essa outra regra ainda sem comparação visual. Os limites estão no [DEVLOG](docs/DEVLOG.md) e no roadmap. A decisão de manter casos não modelados como `UNKNOWN` está no [ADR 0002](docs/adr/0002-lcf-read-write-boundary.md#leitura-de-camadas-e-passabilidade).

As bordas respeitam o `scroll_type` LCF: 0 sem loop, 1 loop vertical, 2 horizontal e 3 em ambos os eixos. `mode=move`, `mode=route`, a adjacência de entrada/interação e o raio Manhattan da busca de candidatos atravessam cada eixo configurado quando sua dimensão é maior que um. A busca deduplica posições e ordena pela menor distância Manhattan considerando o loop. Valores ausentes ou fora do schema e dimensões cíclicas unitárias permanecem conservadores.

Em cópias experimentais, o RPG Maker e o MCP concordaram nas bordas `(0,4)↔(19,4)` (`scroll_type=2`), `(11,0)↔(11,14)` (`scroll_type=1`) e, em 2026-12-14, nos quatro sentidos em `scroll_type=3`. Nesse mapa 20×15, movimento direto, rota e acesso candidato retornaram `PASSABLE`, e o Test Play cruzou as bordas oeste/leste e norte/sul, retornando ao cenário inicial nos dois eixos. É uma amostra de um mapa; R07 continua parcial para outras máscaras, eventos e estados dinâmicos. Em outra consulta read-only da cópia R01 com loop horizontal, `mode=candidates` centrado em `(19,4)`, com raio 1 e origem `(19,4)`, incluiu `(0,4)` como candidato com entrada e acesso `PASSABLE`; os 47 arquivos permaneceram inalterados. No movimento, informe `direction` (`left`, `right`, `up` ou `down`); em um eixo de dois tiles com loop possível, omiti-la retorna `UNKNOWN`. Rotas incluem `step_directions`; adjacências de candidatos mantêm as direções distintas. Uma rota sem caminho conhecido e com arestas desconhecidas informa `analysis_complete=false`.

Um evento abaixo do jogador com gráfico de tile pode influenciar a passagem na origem e no destino. Enquanto essa interação não estiver modelada, o cálculo retorna `UNKNOWN` na célula afetada; uma obstrução independente na outra célula continua podendo bloquear o movimento.

No clone R01, o Test Play também percorreu a rota oeste `(10,6)→(9,6)→(8,6)`, que `map_passability` retornou como `PASSABLE`. É uma amostra cardinal adicional; o escopo geral de passabilidade continua parcial.

Em uma cópia descartável, o Test Play percorreu `(10,6)→(10,7)→(10,8)→(9,8)→(8,8)→(7,8)→(6,8)`. A rota MCP correspondente retornou `PASSABLE` com o mesmo caminho e direções; a volta imediata `(6,8)→(6,9)→(6,8)` também concordou. Nas arestas verticais, as regressões registram upper tile 10100/máscara 15 sem `PASS_ABOVE` e upper tile 10000/máscara 31 com `PASS_ABOVE`, além do lower autotile ID 33/máscara 48. A amostra contrasta com o bloqueio do lower ID 32/máscara 48 sob o mesmo upper tile com `PASS_ABOVE`. Isso acrescenta uma rota observada e uma comparação de camada, sem comprovar acessibilidade geral.

Na mesma fixture, uma consulta consultiva de candidato para `(6,8)`, com origem `(10,6)`, retornou ocupação, entrada e acesso de interação `PASSABLE`, mantendo `(6,8)` ocupado durante a rota até um tile adjacente. Não foi criado um evento; a validação confirma somente a análise read-only de posição.

A busca candidata no ponto `(8,6)`, com origem `(10,6)`, manteve o candidato bloqueado durante a rota e encontrou acesso adjacente consultivo `PASSABLE`. O smoke read-only também rejeita `(12,4)`, ocupado pelo evento `Basement`, com motivo `event_occupies_candidate_position`. Nas sondagens read-only de Basement e World Map, páginas Auto Start/Parallel ou movimento dinâmico sem estado suficiente continuam `UNKNOWN`; isso não foi tratado como homologação de Test Play nesses mapas.

No clone R01, a página 2 de ALEX requer variável 100 exatamente igual a 1: MCP e Test Play bloquearam a entrada em `(10,5)` com valor 0 e 2, e permitiram com 1; sem estado explícito, MCP retornou `UNKNOWN`. Esse caso específico não completa a cobertura dinâmica; PASS-03/PASS-06 e R07 seguem parciais. Veja o registro e as evidências locais em [DEVLOG](docs/DEVLOG.md) e [ROADMAP R07](docs/ROADMAP_R07_PASSABILITY.md).

O smoke MCP `--passability-check` também confere a fronteira do evento Auto Start no World Map em `(10,6)→(10,7)`: variável 100 ausente resulta em `UNKNOWN`, 0 em `PASSABLE`, 1 em `UNKNOWN` por movimento dinâmico e 2 em `UNKNOWN` por evento autônomo. Esse é um teste read-only do contrato; não substitui Test Play.

Em 2026-12-14, numa cópia descartável, Test Play e MCP também concordaram que `(18,2)→(17,2)` é bloqueado pelo lower autotile ID 32/máscara 48 e que o controle de piso ID 16/máscara 15 para `(18,2)→(18,3)` passa. O smoke e o teste local da fixture protegem as duas amostras. R07 continua parcial; veja as evidências e limites no [roadmap](docs/ROADMAP_R07_PASSABILITY.md) e [DEVLOG](docs/DEVLOG.md).

Em outra cópia descartável, o RPG Maker permitiu Down de `(6,8)` para `(6,9)` e Up de retorno. O MCP read-only concordou nas duas direções: o tile superior 10100/máscara 15 não exige a flag `PASS_ABOVE`, e o destino inferior é a abertura do autotile ID 33/tile 4533/máscara 48. As duas arestas agora fazem parte do teste de fixture e do smoke MCP; a matriz de camadas e prioridades continua parcial. Evidências gráficas e consultas estão fora do Git, no diretório `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-upper-priority-layer-2026-12-14/evidence/`.

Uma cópia descartável adicional testou presença de ator na página 1 de ALEX: MCP retornou `PASSABLE` com Brian (ator 1) ausente e `BLOCKED` com ele presente; o Test Play confirmou a colisão da página ativa e a interação adjacente. Isso comprova somente essa amostra. A condição de item teve Test Play apenas no ramo sem Potion; o ramo com Potion permanece pendente, e PASS-03/PASS-06 continuam parciais.

Em outra cópia descartável, a página 1 de ALEX foi condicionada à Potion (item 1), mantendo a página 2 condicionada à variável 100=1. O MCP read-only, com snapshot consistente, retornou `PASSABLE` com Potion ausente, `BLOCKED` com Potion presente e `UNKNOWN` sem estado de posse explícito. No Test Play, iniciado em `(10,6)`, o jogador avançou para `(10,5)`, comportamento correspondente à condição falsa. A posse positiva ainda não foi testada no jogo: o menu de inventário não abriu e o diálogo de comandos do editor renderizou preto; o evento temporário usado para investigar foi cancelado. PASS-03/PASS-06 seguem parciais. Evidências locais fora do Git: `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-item-condition-testplay-2026-12-14/evidence/`.

`actor_list` retorna resumos compactos (identidade, nível, classe, referências visuais/equipamento e posição de batalha); use `actor_read` para consultar a progressão completa, habilidades e ID da battler animation quando presente. `database_catalog_list` pagina classes, habilidades, equipamentos, itens, inimigos, tropas, estados, animações comuns e `battler_animations`; `database_record_read` retorna campos semânticos permitidos de um único registro. As poses de batalha RM2K3 são registros próprios, separados da tabela de animações comuns. O schema do ator tem um ID de battler animation, sem campo gráfico `BattleCharSet`. Equipamentos são itens de tipo 1–5 segundo a enumeração liblcf 0.8.1. Os contratos são seletivos: campos não publicados, extensões e chunks desconhecidos não são representados, portanto essas respostas não podem ser usadas para reserializar o LDB nem demonstram preservação binária. A conexão MCP deve anunciar as novas ferramentas após reiniciar seu processo. Nesta retomada, os catálogos e a Proposal foram validados por MCP release independente; isso não prova que o catálogo ativo do Codex Desktop tenha atualizado.

A R10.02 acrescenta ao draft conceitual `character` um perfil comparativo tipado e referências opcionais a registros do LDB e recursos já encontrados no snapshot. O validador confere IDs de ator, categoria/ID de banco e nome exato de asset. Isso valida existência e forma dos dados da proposta; não comprova balanceamento, combinação de classe/habilidade, disponibilidade visual no RTP nem autoriza escrita. Consulte [ADR 0020](docs/adr/0020-contextual-character-proposals.md).

A tabela de batalha usa `battler_animations`, distinta de `animations`. `actor_read` expõe `battle_x`, `battle_y` e o ID de pose quando disponíveis; os catálogos e referências são revision-bound. A leitura de um registro de pose também mostra IDs, nomes e `battler_name` citados pelo LDB, enquanto a listagem permanece resumida. Esses nomes não comprovam que arquivos existam no projeto/RTP ou funcionem no runtime. Isso descreve dados nativos e não homologa suas imagens, poses nem edição no RPG Maker.

A R10.03 comprovou Windows-1252 para o campo `Actor.name` no RPG Maker 2003 Steam 1.1.2.1: o editor salvou `João–Ç` como `4a 6f e3 6f 96 c7`, reabriu o nome e o Test Play exibiu `João–Ç`. O Project Core oferece `replace_actor_name_windows_1252`, que retorna um buffer e rejeita texto não representável, conflitos e entradas acima do limite conservador. O limite de 12 caracteres foi confirmado para nomes ASCII; o limite para nomes acentuados permanece desconhecido. O ChangeSet `database.actor_name.replace` é tipado, exige evidência de encoding ligada à revisão, ID e nome anterior exatos. R10.04-B/R10.05 passaram em QA, limitados à renomeação do ator 1 de `Brian` para `Explorador Q`: liblcf readback, autorização QA, apply atômico, Database do editor original, Test Play com `Runtime actor name: Explorador Q` via `\N[1]`, Undo exato e reconciliação sem replay após reiniciar o MCP dedicado. Depois do Undo, um segundo Test Play numa cópia descartável exibiu `Runtime actor name: Brian`. As capturas e manifestos ficam fora do repositório em `~/.local/share/sgd-maker/qa-fixtures/experiments/r10-05-runtime-name-20261216/` e `r10-05-post-undo-20261216/`. A raiz transacional terminou `undone`; a fixture-base e o projeto original mantiveram seus hashes. Isto não habilita escrita geral em LDB, criação de atores nem limite de nomes acentuados. O salvamento editorial anterior alterou `System.save_count` e LMT, portanto não é prova do writer lossless do SGD Maker. Consulte [ADR 0020](docs/adr/0020-contextual-character-proposals.md) e [roadmap](docs/ROADMAP_RM2K3_AI_STUDIO.md).

R10.06 tem um protótipo Rust em memória para acrescentar o próximo ator com defaults em branco observados no RPG Maker Steam 1.1.2.1. O array `Database.actors` gerado para `Exploradora`/`Ruinas` corresponde byte a byte ao salvo pelo editor na cópia QA (SHA-256 `6b7090c83b215f1bbfb348463362053df5555ebf797b0e10f24f7147c488335e`); `lcf2xml`/liblcf 0.8.1 leu o buffer com dois atores. A Proposal `character` e o ChangeSet tipado geram esse buffer no `change_set_preview`, vinculados à identidade/revisão, ID sequencial, nome/título ASCII e perfil de defaults em branco. O esquema nativo observado tem `title`, sem descrição genérica; o preview aceita opcionalmente uma classe existente vinculada por `class_id` à única referência `classes` correspondente e limites explícitos de nível inicial/final (ambos 1–99, inicial ≤ final). O preview também aceita curvas explícitas para os seis parâmetros, com exatamente 99 níveis por curva e valores não negativos representáveis como `int16`; os testes verificam serialização e vínculo exato Proposal/ChangeSet. `int16` é limite de representação do LCF/liblcf, não limite homologado do editor ou runtime. O preview aceita ainda equipamento inicial opcional nos cinco slots nativos, somente para IDs existentes no inventário e com o tipo correspondente ao slot; cada item precisa aparecer exatamente uma vez em `database_references`. O encoder escreve os cinco IDs no chunk existente e preserva os zeros dos slots omitidos. O readback sintético via `lcf2xml`/liblcf confirma arma 17, escudo 44, armadura 55, elmo 67 e acessório 76, sem comprovar aceitação pelo editor/runtime. Testes leem independentemente por liblcf o buffer produzido pelo preview e, em diretórios temporários sintéticos, exercitam staging recomputado e ciclo backend apply/undo com restauração exata. Esse ciclo automatizado não constitui aprovação humana real nem homologação em projeto RPG Maker; o MCP agora permite staging de `database.actor.create` somente em cópia QA marcada com `--write-root`; isso não habilita approval nem apply. O preview aceita referências opcionais de Charset/FaceSet tipadas e vinculadas exatamente à Proposal e a `resource_references`, com índices de 0–7 e 0–8. A amostra QA consultada tinha `Actor4/0` e `Actor2/8` no inventário; isso não comprova RTP disponível nem compatibilidade visual/runtime do ator criado. O staging release do buffer gerado está registrado no DEVLOG; o LDB da fixture não foi alterado, e editor/Test Play do ator criado ainda estão pendentes. O preview também aceita `skill_learnings` com IDs existentes do catálogo, níveis 1–99 e referências Proposal/ChangeSet exatas; o teste leu `Actor.skills` com liblcf 0.8.1. O preview aceita agora `battler_animation_id` positivo apenas com a referência exata a `battler_animations`; serializa o chunk `Actor.battler_animation` (0x3E), sem alegar que as imagens das poses estejam disponíveis. Criação permanece limitada a preview e staging QA: curvas, equipamentos, habilidades e battler animation não foram homologados no editor/runtime; apply continua bloqueado, QA_AUTOMATIC é recusado para criação e encoding não ASCII segue bloqueado. R10.06 segue parcial.

Na inspeção QA do Database, `LIBGL_ALWAYS_SOFTWARE=1` aplicado só ao processo do editor evitou a tela preta e permitiu ler o ator nativo ID 2. A cópia de teste permaneceu idêntica à amostra em 49/49 arquivos e não foi salva. Isso resolve a legibilidade do editor no prefixo testado, mas não homologa o buffer gerado pelo SGD Maker; o staging release agora produz um bundle revisável sem tocar no LDB da fixture.

Um processo MCP release iniciado com `--project` somente (20 ferramentas, sem escrita) confirmou na mesma revisão da fixture QA a animação 22 `Female 1`: 12 poses preenchidas referenciam `Woman1 A/B`, também listadas por `asset_list` como valores vindos do LDB. Isso não confirma que os arquivos existam no projeto/RTP. O plugin local está instalado e habilitado em 0.3.35, mas, mesmo após o usuário reiniciar a conexão QA, os processos MCP observados continuam mapeando o binário anterior como `(deleted)` (hash `3c11264a…c3c57202`); o release atual tem hash `15dbfd23…f4414dcc`. A conexão responde com a identidade/revisão da fixture, mas seu catálogo ativo não expõe as ferramentas de banco da R10. A leitura pelo processo release independente não representa uma chamada pelo Desktop.

Compile e inicie o servidor para uma pasta explicitamente autorizada:

```sh
cargo build --release -p sgd-maker-mcp
/caminho/do/sgd-maker/target/release/sgd-maker-mcp --project "/caminho/do/projeto RPG Maker"
```

Selecione explicitamente uma pasta no Codex com o script. Hermes é opcional e só é consultado se escolhido como destino:

```sh
scripts/configure-agent-project.sh "/caminho/do/projeto RPG Maker" codex
codex mcp list
```

Use `hermes` ou `both` como segundo argumento somente se também quiser configurar esse cliente; o modo Codex não exige Hermes instalado. O script remove a conexão anterior `sgd-maker` apenas nos clientes selecionados. A configuração é salva fora do repositório; as ferramentas continuam sem acesso a outros diretórios. Depois de salvar no RPG Maker, use o botão de atualização do painel nativo ou chame `project_refresh` na conversa. Veja a [documentação MCP do Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) e o [SDK Rust oficial de MCP](https://github.com/modelcontextprotocol/rust-sdk).

## Bridge loopback autenticada — R05-C

O executável `sgd-maker-bridge` serve a mesma Project Core por endpoints GET em `/v1/project`, `/v1/maps`, `/v1/actors`, `/v1/switches`, `/v1/variables`, `/v1/assets`, `/v1/lcf_audit` e `/v1/validate`, além de leituras individuais de mapa/evento/ator. Ele exige `SGD_MAKER_BRIDGE_TOKEN` com 32 bytes aleatórios em hexadecimal e recusa bind fora de loopback. O token não deve ser colocado em argumentos ou logs.

Exemplo local (o valor é gerado em memória pelo shell):

```sh
SGD_MAKER_BRIDGE_TOKEN="$(openssl rand -hex 32)" cargo run --release -p sgd-maker-bridge -- \
  --project "/caminho/do/projeto RPG Maker" --bind 127.0.0.1:43820
```

Envie chamadas com `Authorization: Bearer "$SGD_MAKER_BRIDGE_TOKEN"`. A bridge é um serviço local read-only; não carrega plugin no editor e não altera a instalação Steam.

## Plugins nativos para Codex e Hermes — R06

### Conta e autenticação

As extensões não fazem chamadas próprias a modelos nem armazenam credenciais. O Agent Plugin do Codex roda na conversa autenticada do Codex Desktop. O plugin Hermes apenas prepara o texto no composer da conversa ativa; o turno usa o modelo e a conta configurados no Hermes Desktop. Nesta máquina, `codex login status` informa `Logged in using ChatGPT` e `hermes status` informa o provedor `ChatGPT or Codex Subscription`; essas verificações CLI confirmam a configuração local, mas não substituem a homologação da interface desktop.

`OPENAI_API_KEY` não é requisito para esses dois fluxos locais. Essa chave pertence somente à futura integração direta OpenAI Responses API (R06-C), que permanece separada e pendente.

O plugin Codex segue o formato portátil oficial Agent Plugins: `plugins/sgd-maker-ai-studio/plugin.json`, skill de autoria, schemas versionados de proposta/ChangeSet e marketplace local em `.agents/plugins/marketplace.json`. A versão fonte `0.3.34` mantém as transações LCF limitadas a QA descartável e documenta os perfis B04A–B04D, continuidade de encoding, memória narrativa MCP opcional e autoria tipada R10, incluindo preview de criação de ator com classe, níveis, curvas, equipamento, habilidades aprendidas, battler animation e referências visuais opcionais, consulta de battler animations e o limite entre testes sintéticos do Transaction Store e a allowlist MCP ainda fechada. Sem `--memory-store`, o catálogo não recebe ferramentas de memória. Com a opção, o operador fixa um SQLite privado no startup; busca/export são somente leitura, sync/propose gravam apenas no banco e a skill instrui pedir confirmação direta antes de decisão/exclusão. Testes já comprovam persistência entre processos MCP e isolamento por projeto em SQLite temporário, sem alterações LCF. Nesta máquina, Codex e Hermes apontam suas conexões normais para o mesmo SQLite privado; sessões CLI independentes consultaram `MAP0001` na mesma revisão. Após reiniciar a conexão MCP, a conversa atual do Codex carregou 24 ferramentas e consultou `project_inspect` e `narrative_memory_search` com sucesso, retornando `MAP0001` atual. A base contém 15 fatos `in_game_fact` do projeto real, 40 fatos derivados da cópia QA sob outro `project_id` e um fato narrativo `user_approved` (ID 16, hash `sha256:8ee3813b…2d54b380`). João confirmou o fato diretamente; Codex Desktop/MCP e Hermes CLI independente o recuperaram. Uma Proposal contextual sobre as ruínas passou validação read-only sem afirmar que `MAP0001` contém as ruínas. A reconciliação na cópia QA após edição e Undo manteve a fala temporária stale e a original atual; a busca QA do ID 16 retornou zero hits. Hermes Desktop e a política efetiva global do host permanecem sem verificação. Instale/atualize a cópia local:

```sh
codex plugin marketplace add /caminho/do/sgd-maker
codex plugin add sgd-maker-ai-studio --marketplace sgd-maker-local
codex plugin list --marketplace sgd-maker-local --json
```

O plugin usa a conexão MCP `sgd-maker` para leitura. A aplicação experimental deve usar uma conexão Codex separada, explicitamente nomeada para a cópia QA; não altere a configuração `sgd-maker` do projeto real. O teste via cliente JSON-RPC continua diferente de uma chamada na conversa Codex Desktop. Hermes permanece em segundo plano; sua chamada pelo painel Desktop ainda não foi homologada. Consulte [DEVLOG](docs/DEVLOG.md) para resultados/gates. Após atualizar o pacote local, reinicie o Codex Desktop para carregar a versão nova.

O pacote Hermes usa o SDK oficial da versão instalada. `integrations/hermes-desktop/plugin.js` registra um painel nativo e ações que preparam uma solicitação na conversa ativa. Ele não contém cliente de chat, acesso arbitrário a arquivos ou gravação LCF. Instale o arquivo em `$HERMES_HOME/desktop-plugins/sgd-maker-ai-studio/plugin.js` (por padrão, `~/.hermes/desktop-plugins/`):

```sh
mkdir -p "${HERMES_HOME:-$HOME/.hermes}/desktop-plugins/sgd-maker-ai-studio"
install -m 0644 integrations/hermes-desktop/plugin.js \
  "${HERMES_HOME:-$HOME/.hermes}/desktop-plugins/sgd-maker-ai-studio/plugin.js"
```

O SDK observa essa pasta e recarrega o módulo; se o painel não aparecer, use `Reload desktop plugins` na paleta de comandos e confira Settings → Plugins. Se o perfil Hermes continuar usando um processo MCP anterior ao binário instalado, desative e reative somente essa conexão (`hermes mcp disable sgd-maker` e `hermes mcp enable sgd-maker`); o gateway reconcilia o servidor. A sessão Desktop ainda pode precisar atualizar sua lista de ferramentas. `hermes mcp test` cria uma conexão nova e não atualiza sessões ativas.

Os botões de NPC, personagem e evento preparam JSON `draft` vinculado a `project_id`/`project_revision`, evidências consultadas e aprovação humana obrigatória. Os prompts acompanham o contrato e o validador MCP do Codex, mas a instalação ou um smoke CLI não homologam Hermes Desktop. O contrato prepara propostas; não libera escrita LCF.

## Integração Hermes MCP — R06-B

Hermes Agent pode iniciar o mesmo servidor MCP por stdio. O comando registra a lista de ferramentas localmente no perfil ativo; `--` separa o executável e os argumentos do Hermes:

```sh
hermes mcp add sgd-maker -- /caminho/do/sgd-maker/target/release/sgd-maker-mcp --project "/caminho/do/projeto RPG Maker"
hermes mcp test sgd-maker
hermes chat --oneshot --toolsets mcp-sgd-maker --query "Analise o projeto com as ferramentas MCP autorizadas."
```

A homologação MCP é independente da do Codex. No perfil local atual, `hermes mcp test sgd-maker` descobriu 13 ferramentas. Uma consulta real via `hermes chat --cli` chamou `project_inspect` e `map_read` no `SegaMegaDriveMaker` e retornou a revisão esperada, `snapshot_consistent=true` e `MAP0001` com 100×100 tiles. Uma captura do Hermes Desktop também mostra `Sgd Maker` como conectado em **Connections**; isso confirma a conexão MCP visível, mas não a descoberta do painel `SGD Maker AI Studio` nem uma chamada pela conversa Desktop. Consulte [ADR 0004](docs/adr/0004-native-desktop-integrations.md) para o estado separado desses gates.

## OpenAI Responses API — R06-C pendente

A Responses API aceita o tipo de ferramenta MCP. Para um servidor local, a integração oficial é o Secure MCP Tunnel com `tunnel_id`; ele mantém o MCP fora da internet pública. A configuração ainda não está homologada neste ambiente: `OPENAI_API_KEY`, `CONTROL_PLANE_API_KEY` e `CONTROL_PLANE_TUNNEL_ID` não estavam disponíveis, e `tunnel-client` não está instalado. Nenhuma chamada de API foi simulada ou declarada funcional. Esse gate é apenas para a integração direta pela API e não bloqueia o uso das contas já autenticadas no Codex Desktop e Hermes Desktop. Quando o acesso estiver provisionado por um mecanismo local de segredos, a integração poderá usar o servidor MCP existente e exigir aprovação das ferramentas na primeira validação. Consulte a [Responses API MCP](https://developers.openai.com/api/docs/guides/tools-connectors-mcp) e [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels).

## Banco de dados — R10

R10.05 está homologada em escopo limitado para renomear em QA um ator existente com texto ASCII: a transação passou por preview, staging, apply, RPG Maker/Test Play e Undo. Também foi verificada a recuperação do journal após interromper e reiniciar o processo MCP no intervalo posterior à troca atômica; a recuperação não repetiu o apply e o Undo restaurou o hash inicial. Isso não habilita criação de atores nem escrita LDB geral: `database.actor.create` segue fora da allowlist MCP de staging, e cada operação nova exige sua própria homologação e autorização QA. O catálogo MCP ativo do Codex Desktop ainda não expõe as novas leituras do banco; a homologação feita pelo release independente não substitui esse gate. Consulte o [roadmap mestre](docs/ROADMAP_RM2K3_AI_STUDIO.md) e o [DEVLOG](docs/DEVLOG.md).

## Passabilidade somente leitura — R07

O inventário inicial do clone R01 (36 eventos, 38 páginas) procurou apenas `graphic.tile_id` não zero e não encontrou amostra. Uma verificação posterior em cópia descartável revelou a representação RM2k3 de gráfico upper ChipSet: `character_name` vazio e `character_index` diferente de zero. O Test Play bloqueou a entrada nessa casa; `map_passability` agora devolve `UNKNOWN` para essa colisão ainda não modelada. Ela não é declarada `BLOCKED`, e R07 permanece parcial.

`map_passability` analisa movimento cardinal, rotas no mesmo mapa e posições candidatas no snapshot do Project Core. `PASSABLE`, `BLOCKED` e `UNKNOWN` refletem apenas regras suportadas; o analisador não executa eventos nem altera LCF. A R07 segue `IN_PROGRESS`: além das amostras anteriores, o clone R01 confirmou no RPG_RT `(5,1)→(4,1)→(5,1)` como passagem nos dois sentidos entre autotiles inferiores ID 35/33 e `(4,1)→(3,1)` como bloqueio pela camada superior; o smoke compara os dois resultados e protege como `UNKNOWN` a rota até `(5,1)` porque cruza arestas do evento `Basement` não modeladas. Prioridades, autotiles, eventos e acessibilidade geral continuam com cobertura parcial; veja o [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md) e o [DEVLOG](docs/DEVLOG.md).

O Project Core obtém a estrutura semântica de mapas e ChipSets via `lcf2xml`/liblcf 0.8.1, lê o XML com `roxmltree` e calcula passabilidade em Rust. `rpgsync` não fornece esse cálculo: permanece referência e biblioteca opcional para uma POC de QA que chama o MCP como cliente; não é ferramenta oferecida pelo servidor nem dependência do runtime MCP ou do R07. O EasyRPG Player é referência de algoritmo, não dependência de execução nem substituto do Test Play no editor original.

Uma amostra adicional consultou `(16,1)→(17,1)` como `PASSABLE` entre autotiles inferiores ID 33 e 37, máscara 48. Um reteste visual independente no clone confirmou o mapa renderizado e o jogador avançando uma célula para leste, em acordo com o MCP; a nota anterior de “fundo preto” foi uma leitura incorreta da captura. O teste local da fixture fixa o resultado MCP e a matriz mantém os demais casos parciais.

Em uma cópia descartável separada, o Test Play confirmou que `(18,9)→(17,9)` é bloqueado pelo lower autotile ID 39 (tile 4539, máscara 48), enquanto `(18,9)→(18,8)→(18,9)` permanece transitável. As três consultas MCP concordaram no mesmo snapshot consistente. Essa amostra amplia a comparação de autotiles sólidos; não fecha a cobertura de PASS-02 nem PASS-06. Outra cópia confirmou no mapa 3 `World Map` o movimento `(6,1)→(5,1)→(6,1)` sobre os lower autotiles ID 43/tile 4143 e ID 45/tile 4145, máscara 15. Test Play e MCP read-only concordaram; os hashes do projeto protegido e do clone operacional permaneceram iguais. Detalhes e capturas estão no [DEVLOG](docs/DEVLOG.md) e no [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md). Em uma cópia independente, `(10,4)→(9,4)→(10,4)` também passou no Test Play e no MCP sobre lower autotile ID 20/tile 4120/máscara 15. Essa é mais uma amostra; PASS-02 e PASS-06 continuam parciais.

Em 2026-12-14, outra cópia descartável confirmou no mapa 3 `World Map` a passagem nos dois sentidos entre `(10,8)` e `(9,8)`: a aresta entra no lower autotile ID 46/tile 4096, máscara 15. O jogador avançou uma casa com Left e retornou com Right; MCP read-only concordou no mesmo snapshot. A amostra amplia a matriz, sem fechar PASS-02 ou PASS-06.

Uma segunda cópia confirmou o contraste do mesmo autotile ID 46 com máscara 0: `(4,2)→(3,2)` foi bloqueado ao entrar no tile 4196, partindo do autotile ID 42/tile 4142, máscara 15. No Test Play, o jogador chegou a `(4,2)` com Up, permaneceu ali após tentar Left e voltou com Down; o MCP retornou `BLOCKED` sem precisar avaliar colisão de evento. A cobertura geral segue parcial.

Uma terceira cópia testou a direção inversa: `(3,2)→(4,2)` foi bloqueado ao sair do ID 46/tile 4196/máscara 0, embora o destino seja piso ID 42/tile 4142/máscara 15. O Test Play manteve o jogador em `(3,2)` após Right, em acordo com `map_passability` (`BLOCKED`, `lower_layer_direction_block`, `event_collision=NOT_NEEDED`). A revisão adiciona essa aresta ao teste R01 e ao smoke read-only; veja a evidência e os limites no [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md) e no [DEVLOG](docs/DEVLOG.md).

Outra cópia descartável confirmou o bloqueio direcional do lower autotile ID 22/máscara 0: em `World Map`, o Test Play manteve o jogador em `(5,8)` ao pressionar Down para `(5,9)`. Right até `(6,8)` e Left de retorno funcionaram como controle. O MCP read-only concordou nos dois casos: ID 22/tile 4172/máscara 0 `BLOCKED`; ID 39/tile 4139/máscara 15 `PASSABLE`. A cópia foi restaurada ao preflight e PASS-02/PASS-06 continuam parciais. Evidências no [DEVLOG](docs/DEVLOG.md) e no [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md).

### QA Runner programático — POC EasyRPG

Uma POC isolada usa `MockGame` do EasyRPG Player para executar movimentos em memória e comparar diretamente com o Rust MCP. O primeiro gate — piso livre, parede e as duas páginas condicionais de ALEX — concordou entre helper e Project Core e com as observações históricas do RPG Maker na [fixture R01](docs/QA_FIXTURE_R01.md). Depois, outras 19 amostras já registradas de autotiles, direções e camadas também concordaram entre Rust e EasyRPG, sem novos testes gráficos. O helper usa commits fixos do Player/liblcf, não faz parte do core Rust/MCP e não muda a exigência de Test Play no RPG Maker original. O helper está sob GPLv3; veja [QA Runner POC](docs/QA_RUNNER_POC.md) para comando, licença, limites e resultados.

Uma varredura adicional cobre as 1.130 arestas cardinais internas de `Brian's House` na fixture R01: 1.128 resultados conclusivos coincidiram entre Rust e EasyRPG e 2 entradas no evento `Basement` permaneceram `UNKNOWN`. O ensaio foi read-only e preservou os sete hashes dos arquivos centrais. Essa comparação não substitui Test Play nem marca R07 como concluída; os detalhes e o comando estão em [QA Runner POC](docs/QA_RUNNER_POC.md).

O QA Runner também recebe switches, variáveis, itens e atores explicitamente. Em quatro cópias descartáveis já existentes, 10 estados conclusivos cobriram presença/ausência de Brian/Potion, conjunção de dois switches e prioridade entre páginas condicionadas; Rust e EasyRPG concordaram. Os estados incompletos permaneceram `UNKNOWN` no Rust com diagnósticos específicos para switch 2 e variável 100 omitidos. Os arquivos não mudaram. O [DEVLOG](docs/DEVLOG.md) registra os limites dessa amostra.

#### Fechamento do escopo MVP e próxima etapa

O escopo finito do analisador R07 cobre movimento cardinal estático nas máscaras/camadas suportadas, eventos estacionários, condições de página com estado explícito, rotas e candidatos com acesso adjacente. A matriz QA Runner existente registrou 3.390 arestas: 2.258 concordantes entre Rust e EasyRPG e 1.132 `UNKNOWN`, sem divergências nas comparações conclusivas. Esse resultado é uma comparação programática parcial, não homologação geral do RPG Maker 2003; as lacunas ficam em `R07-PASSABILITY-EXTENDED`. O Basement foi reduzido a um comando de apresentação comprovadamente neutro para passabilidade; não foi feita nova varredura completa.

Para R07-B01, o MCP read-only identificou `(8,6)` em `Brian's House` como ponto livre, caminhável e acessível desde `(10,6)` via `(8,5)`. `ProjectSession::plan_npc_candidate` também está disponível pela ferramenta MCP `npc_candidate_plan`: gera uma página estacionária tipada em memória, exige passabilidade e acesso adjacente conhecidos, valida identidade/revisão/ID e aceita apenas referências semânticas de `character_name`. Não clona eventos, não cria bytes LCF e não grava. A página continua sem comandos de interação; persistência e Test Play seguem nos gates posteriores. Consulte [QA Runner POC](docs/QA_RUNNER_POC.md), [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md) e [ADR 0007](docs/adr/0007-memory-only-npc-candidates.md).

#### R07-B02/B03 — primeiro NPC em cópia descartável

Em 2026-12-14, a transação `tx-38e14dd17c8091541b43a852` criou o evento 12 `Mercador` em Basement `(12,4)` com People2 índice 7 e fala ASCII. O RPG Maker 2003 1.1.2.1 mostrou as propriedades; o Test Play executado em Xephyr exibiu a saudação completa e bloqueou a entrada no tile do NPC. O Undo restaurou o LMU ao hash original e uma cópia restaurada abriu sem o evento. O ciclo não habilita escrita no servidor normal nem em projetos reais; veja [DEVLOG](docs/DEVLOG.md), [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md) e [ADR 0009](docs/adr/0009-npc-disposable-transactions.md).

R07-B04A foi homologado em 2026-12-15 na cópia descartável. A transação antiga `tx-2fe7763f59d0acafa7f96c43` foi preservada sem alterações, pois seu hash de bundle não correspondia ao preview recalculado. A transação substituta `tx-910e0eab21cd2a770dd8dd8f` foi autorizada no modo `QA_AUTOMATIC`, aplicada pelo MCP oficial, exercitada no RPG Maker 2003 (a primeira página ativou o switch QA 5 e a segunda exibiu a fala de retorno) e desfeita. O readback confirmou 36 eventos, ausência do evento 20, revisão inicial restaurada e `Map0002.lmu` com hash original `b24ea023…6ac810e4f`; a cópia do Test Play permaneceu idêntica ao manifesto em 48/48 arquivos. Nenhum recibo de aprovação humana foi criado. A codificação efetiva para acentos continua sem confirmação; as duas falas do perfil são ASCII. Veja [ADR 0010](docs/adr/0010-two-page-npc-profile.md), [ADR 0011](docs/adr/0011-qa-automatic-disposable-mode.md) e o [DEVLOG](docs/DEVLOG.md).

R07-B04B foi homologado em 2026-12-15 na cópia descartável `SGD Maker QA Fixture`. O Test Play do RPG Maker 2003 exibiu as duas opções; “Conhecer cidade” executou “Visite a praca e converse com os moradores.”, “Agora nao.” executou “Ate logo, viajante!”, e Esc também seguiu a ramificação de cancelamento explicitamente mapeada para a segunda opção. A transação `tx-1d5280951a5245a1057834e9` usou `QA_AUTOMATIC`, foi aplicada e desfeita pelo MCP oficial; o readback confirmou evento 20 ausente, os 19 eventos anteriores preservados, `Map0002.lmu` restaurado ao hash inicial `b24ea023…6ac810e4f` e a revisão inicial. O relatório e as capturas locais, fora do Git, estão em `~/.local/share/sgd-maker/qa-fixtures/experiments/r07-b04b-choices-20261215/evidence/`. O editor renomeou o `.r3proj` e alterou `RPG_RT.lmt` somente no clone de Test Play; a raiz transacional não foi aberta no editor. Isso não confirma encoding acentuado, não habilita escrita em projetos reais e não implementa comandos além do perfil tipado limitado.

R07-B04C está homologado em escopo limitado: na fixture QA, o RPG Maker 2003 confirmou `add 1`, comparação `>= 2`, switch+variável, quatro estados, Undo e hashes restaurados. Outros comparadores/operações, texto acentuado e dependências externas ao LCF continuam sem homologação.

#### R07-B04D — rota cardinal personalizada de NPC

O contrato tipado aceita comandos cardinais de movimento e direção, velocidade 1–6, frequência 1–8, repetição e possibilidade de ignorar bloqueio. O planner verifica posição inicial, limites e cada segmento pela análise estática existente; rotas repetitivas precisam fechar no ponto inicial. Isto não simula o interpretador de movimento nem prediz obstáculos dinâmicos. Na fixture QA, `Guardiao` percorreu uma rota horizontal de ida e volta com repetição; o Test Play registrou ciclos temporais, direção visual nas extremidades, diálogo de interação e pausa ao encontrar o jogador no caminho, retomando depois que ele saiu. A transação oficial foi desfeita e `Map0002.lmu` retornou ao hash original. O PASS se limita a esse perfil, mapa, rota e RPG Maker 2003 Steam 1.1.2.1; consulte [ADR 0015](docs/adr/0015-deterministic-npc-movement-routes.md), [roadmap R07](docs/ROADMAP_R07_PASSABILITY.md) e [DEVLOG](docs/DEVLOG.md). Não habilita escrita em projetos reais nem homologa rotas aleatórias, pausas, perseguição ou páginas condicionadas.
