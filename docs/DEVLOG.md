# Diário de desenvolvimento

## 2026-12-11 — Bootstrap R00 e leitor inicial R01

**Base:** `main@0a949d057feb1e60c1bbb1febc97b05271b255cf` (`chore: bootstrap project setup`).

**Escopo:** workspace Rust e CLI mínima; diagnóstico de dependências; leitura LCF sem escrita; CI e documentação. Nenhum módulo de etapas futuras foi criado.

### Ambiente observado

- Ubuntu `x86_64`, kernel `7.0.0-48-generic`.
- Rust `1.100.1`, Cargo `1.100.1`, rustfmt `1.11.0-stable`, Clippy `0.1.100`; toolchain do repositório segue `stable` com perfil mínimo.
- liblcf `0.8.1`; `lcf2xml` e `lcfstrings` em `~/.local/bin`. Os dois dependem de `liblcf.so.0` no prefixo local, então o CLI passa `~/.local/lib` em `LD_LIBRARY_PATH` ao executá-los. `lcf2xml` sem argumentos imprime uso e termina com código 1; `lcfstrings --help` imprime uso e termina com código 2.
- O arquivo `rpg2003.exe` da instalação Steam foi identificado por `file` como PE32, Intel i386; SHA-256 `29d5b064e8d7453a092cba7c724348bc5a3e3f1b4218f3c53e9a32b3246e8d5c`. O `RPG_RT.exe` do Sample Steam também é PE32, Intel i386; SHA-256 `418e710fd0b5e6affe6cabe2e34871399c5060a162cfbd4943a3376aa6e4994b`. A versão de produto desses executáveis não foi extraída nesta etapa.
- Prefixo Steam AppID `362870`: Proton `11.0-100`. O usuário informa que o editor funciona no ambiente local; não foi iniciado nesta execução.

### Entregas

- Workspace Cargo com o binário `sgd-maker`, lockfile e dependências diretas `roxmltree 0.21.2`, `serde 1.0.230` e `serde_json 1.0.157`.
- `doctor` verifica Rust, Clippy, ferramentas LCF (incluindo carregamento da biblioteca), liblcf, executável do editor e versão do prefixo Proton. Não inicia o editor nem altera projetos ou a instalação Steam.
- `inspect <projeto> [--json]` lê cópias temporárias privadas (modo `0700` no Linux) de `RPG_RT.ldb`, `RPG_RT.lmt`, `RPG_RT.ini` e `Map*.lmu`; executa `lcf2xml` somente na cópia e remove a pasta temporária ao encerrar. O relatório distingue o alvo `--2k3`, a versão da liblcf e `engine_version` (ainda `null`). INI não UTF-8 gera diagnóstico sem substituir bytes inválidos.
- Workflow Linux executa formatação, Clippy e testes. `AGENTS.md`, este diário e o roadmap registram limites e gates pendentes.

### Verificações executadas

- `cargo fmt --all -- --check` — passou.
- `cargo clippy --workspace --all-targets -- -D warnings` — passou.
- `cargo test --workspace` — 4 testes passaram nesta etapa inicial.
- `cargo run --quiet -p sgd-maker -- doctor` — terminou com sucesso; todas as dependências obrigatórias foram reconhecidas.
- `cargo run --quiet -p sgd-maker -- inspect "$RPG_MAKER_SAMPLE_PROJECT" --json` (caminho local redigido) — `status=ok`, título `Picture Tutorial`, 4 mapas, 1 ator, 35 eventos, 234 referências e 0 diagnósticos. SHA-256 de `RPG_RT.ini`, LDB, LMT e três LMUs conferido antes/depois; os seis arquivos permaneceram iguais.
- A conversão de LCF gerou XML apenas na pasta temporária. Não foram adicionados ao repositório arquivos do jogo, RTP, assets, executáveis ou dados do Sample.

### Estado dos gates

- **R00 — IN_PROGRESS.** Workspace, `doctor`, CI e registro do ambiente estão prontos. Falta evidência independente de abrir, salvar, reabrir e executar uma fixture pelo editor; a informação de que ele funciona vem do usuário.
- **R01 — IN_PROGRESS.** Leitura somente leitura foi exercitada no Sample incluído na instalação. Ainda falta criar no editor a fixture própria/licenciada, conferir IDs/textos no editor e fazer Test Play. O CLI não detecta a versão que criou o projeto (`engine_version: null`); preservação de campos desconhecidos e round-trip não foram testados.
- **R02 — BLOCKED.** A [página oficial do Maniacs Patch](https://bingshan1024.github.io/steam2003_maniacs/) documenta a introdução de plugins no editor, mas não prova ABI, menus, callbacks ou reload. Nenhum patch foi baixado/aplicado; investigação em cópia isolada e sob condições de licença permanece pendente.

### Impacto e segurança

As operações desta execução foram limitadas ao checkout e a diretórios temporários. Não houve alteração na instalação Steam, no Sample original ou em projetos privados. As mudanças de código permanecem somente leitura em relação aos projetos LCF; escrita e round-trip ficam bloqueados até gates posteriores.

## 2026-12-11 — Cobertura negativa de R01

**Base:** `main@8775ca97c1a80e270746d0e70d701541dd029186` (`feat: bootstrap read-only RM2K3 tooling`).

- `inspect` ganhou inventário de páginas e comandos de evento (código, indentação, texto e parâmetros em texto), sem reinterpretar códigos desconhecidos. Testes de fluxo com conversor substituto restrito ao código de teste verificam caminho/título UTF-8 com espaços e acentos, IDs/mapas/atores/eventos, bytes de entrada intactos, projeto/arquivos obrigatórios ausentes, falha do conversor, XML inválido e INI com encoding não suportado.
- `engine_version` agora é lido da VERSIONINFO `FileVersion` de `RPG_RT.exe` no projeto. O executável original é aberto somente para metadados; nunca é copiado ou passado ao `lcf2xml`. O parser PE local reconhece PE32 e PE32+ com limites verificados; ausência de versão em um executável presente gera aviso, sem interromper a leitura LCF. O build do editor continua sendo um metadado separado.
- Teste Unix verifica que a pasta temporária não tem permissões para grupo/outros. A conversão real continua coberta pelo smoke test local do Sample, fora da suíte e sem copiar dados proprietários para o repositório.
- A VERSIONINFO PE foi extraída em temporário: `rpg2003.exe` (editor) e `RPG_RT.exe` do Sample (runtime) reportam `1.1.2.1`, ambos PE32/i386. Os SHA-256 individuais estão registrados acima. Isso confirma metadados dos arquivos, não uma execução do editor.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passaram; 12 testes passaram.
- O smoke test real repetiu: Sample `ArcheiaPictureTutorial`, `engine_version=1.1.2.1`, 4 mapas, 1 ator, 35 eventos, 37 páginas, 241 comandos (145 com texto), 234 referências e 0 diagnósticos; hashes dos sete arquivos lidos (runtime, INI, LDB, LMT e três LMUs) iguais antes/depois; nenhuma pasta temporária de inspeção ficou em `/tmp`.
- Entrada LCF truncada criada em pasta descartável e executada contra o `lcf2xml` instalado: a CLI terminou com código 2, `status=error` e diagnóstico `lcf_conversion_failed`; arquivos XML ausentes também foram apontados. A pasta temporária de inspeção foi removida.
- R02, consulta documental somente leitura: a página do patch exige aceitar seu Patch EULA e declara uso por conta e risco. Documentação comunitária descreve plugins de editor no diretório `Plugin`, uma aba `Plugin Settings` e diferenças de compatibilidade entre releases de ExtraCommands/cmdcs.dll. A raiz da instalação Steam original não contém marcadores `Plugin`, `ExtraCommands.dll`, `cmdcs.dll`, `patch.exe` ou `utility.exe`. As fontes não documentam ABI/SDK suficiente para um plugin próprio; o Patch EULA não foi aceito nesta execução e nenhum patch foi baixado/aplicado. Referências: [página oficial do Maniacs Patch](https://bingshan1024.github.io/steam2003_maniacs/), [wiki VIPRPG](https://wikiwiki.jp/viprpg-dev/2003/%E6%8B%A1%E5%BC%B5%E3%83%91%E3%83%83%E3%83%81/%E3%83%97%E3%83%A9%E3%82%B0%E3%82%A4%E3%83%B3), [guia DrifterGames](https://drifter-games.com/2024/Maniacs/).
- **R01 permanece IN_PROGRESS.** O runtime do projeto passa a informar a própria versão quando traz VERSIONINFO; isso não identifica a versão do editor que criou o projeto. Os casos determinísticos não equivalem à fixture criada e conferida no editor; Test Play, round-trip e preservação de dados desconhecidos continuam pendentes. Nenhuma mudança foi feita na instalação Steam ou no Sample original.

## 2026-12-11 — Versão do editor no doctor

**Base:** `main@e906b2e` (`feat: detect RPG Maker project runtime version`).

- O `doctor` passa a reportar separadamente a arquitetura PE e a `FileVersion` de `rpg2003.exe`, reutilizando o parser PE do CLI. A leitura é limitada a executáveis de até 256 MiB; arquivo grande, inacessível ou sem VERSIONINFO aparece como `indisponível`, sem mudar o resultado de descoberta do editor.
- O executável continua sem ser iniciado. Nenhuma instalação, projeto ou configuração Steam é alterada.
- Documentação do CLI e R00 atualizada para distinguir a versão do editor da versão do runtime indicada por `inspect`.

## 2026-12-11 — Pesquisa adicional do formato de plugin Maniacs

- O changelog oficial registra a introdução do formato de plugin de editor na release `241028`. A lista comunitária descreve `ExtraCommands` como UI para os comandos adicionados pelo próprio patch; para a release estável `241028`, informa dependência de `cmdcs.dll 241126`, dispensada no editor de desenvolvimento `250921`. Um guia de instalação demonstra a pasta `Plugin` e a aba `Plugin Settings` para esse exemplo.
- As fontes consultadas não documentam ABI/SDK geral, criação de janela própria, acesso à seleção de projeto/mapa/evento nem callbacks de save/reload. Assim, a compatibilidade de um plugin AI Studio continua sem prova; o exemplo confirma apenas uma extensão específica de comandos.
- Nenhum patch ou binário foi baixado/executado, e a instalação Steam permaneceu intacta. R02 permanece **BLOCKED** até haver ABI/interface aplicável documentada e condições autorizadas para uma prova em cópia isolada.
- Referências: [changelog oficial Maniacs](https://bingshan1024.github.io/steam2003_maniacs/), [lista comunitária de plugins](https://wikiwiki.jp/viprpg-dev/2003/%E6%8B%A1%E5%BC%B5%E3%83%91%E3%83%83%E3%83%81/%E3%83%97%E3%83%A9%E3%82%B0%E3%82%A4%E3%83%B3), [guia de instalação](https://drifter-games.com/2024/Maniacs/).

## 2026-12-11 — Smoke read-only do projeto starter local

- `sgd-maker inspect <projeto> --json` leu o projeto starter salvo localmente: `status=ok`, runtime `1.1.2.1`, liblcf `0.8.1`, um mapa jogável, 14 atores padrão, zero eventos e zero diagnósticos. O título e o caminho local foram omitidos; nenhum dado do projeto foi adicionado ao repositório.
- SHA-256 dos cinco arquivos de entrada (runtime, INI, LDB, LMT e mapa) foi comparado antes/depois e permaneceu igual. Nenhum diretório temporário `sgd-maker-inspect-*` restou.
- Isso confirma leitura do starter, mas ele ainda não é a fixture R01: faltam NPCs, páginas/comandos de evento, conferência no editor e Test Play. O editor e os arquivos do projeto não foram alterados nesta verificação.

## 2026-12-11 — Modelo semântico inicial e investigação LCF

- `inspect` agora classifica nós do LMT como raiz, mapa, área ou tipo desconhecido e preserva o inteiro de origem. Diagnóstico de arquivo de mapa ausente só se aplica a nós `map`, não a áreas.
- Relatório adiciona condições ativas de páginas, gráfico, movimento, rota, trigger/layer/animação; parâmetros, classe, equipamento inicial e habilidades aprendidas de atores; e inventário de switches/variáveis. Valores enumerados mantêm o código numérico e só recebem rótulo quando o valor é conhecido. Comandos de evento preservam código e parâmetros brutos, sem reinterpretar códigos não conhecidos.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passaram; 12 testes passaram, incluindo uma regressão para nó de área sem `.lmu`.
- R01 continua **IN_PROGRESS**: o usuário informa que o editor Steam funciona no ambiente local, mas não havia automação nativa disponível nesta sessão (`xdotool`/`wmctrl` ausentes). Não foi possível observar criação/reabertura/Test Play da fixture. O roadmap lista os passos exatos da fixture e da conferência manual.
- R02 continua **BLOCKED** para plugin AI Studio. Pesquisa documental comprovou formato de plugin Maniacs e exemplo ExtraCommands específico, mas não SDK/ABI geral, acesso à seleção/callbacks ou janela própria. Não se instalou patch. Um companion pode existir como aplicação externa, sem ser contado como plugin. Registro: [ADR 0001](adr/0001-editor-integration.md).
- R03 permanece **BLOCKED para escrita**. Em cópia descartável, conversão LCF→XML→LCF→XML manteve a árvore XML canônica de LDB, LMT e três LMUs; hashes da origem ficaram iguais. Os headers 0.8.1 expõem readers/savers C++ e APIs XML, com parâmetros de encoding. O reader estrutural descarta chunks desconhecidos, portanto o ensaio não demonstra round-trip integral nem autoriza alteração do projeto. Registro: [ADR 0002](adr/0002-lcf-read-write-boundary.md).
- Nenhuma mudança foi feita no editor, em projeto do usuário ou na instalação Steam. Somente código e documentação do repositório foram alterados.

## 2026-12-11 — Auditoria LCF, preservação de desconhecidos e IPC isolado

**Base:** `main@4241a667` (`docs: record editor and liblcf integration boundaries`).

- `scripts/qa_lcf_semantics.py` comparou `inspect --json` com o XML produzido pelo `lcf2xml` 0.8.1 instalado: o Steam Sample comparou 1.700 valores e o starter local comparou 381. Ambos terminaram sem divergências nem diagnósticos; os hashes dos sete e cinco arquivos de entrada, respectivamente, permaneceram iguais. Os dados e caminhos dos projetos não entram no repositório.
- `sgd-maker audit-lcf <arquivo> [--json]` adiciona inventário estrutural read-only para LDB/LMT/LMU. Registra caminho lógico, ID, offsets, tamanho, SHA-256 do payload, reconhecimento pelo schema e formato do payload. O registro de campos é gerado de `fields.csv`/`structs.csv` do liblcf 0.8.1 no commit `92c4450a1bc1acb58bd02bbb99b57e5036919cdf`. Há limites de tamanho, contagem e profundidade; truncamento e varints inválidos geram diagnóstico. Campos estruturais reconhecidos com payload bruto e chunks desconhecidos não são interpretados como conteúdo de domínio.
- A auditoria terminou com status `ok` nos oito arquivos LCF dos dois projetos locais e não encontrou chunks desconhecidos nas estruturas que conseguiu percorrer. O leitor deixou payloads opacos marcados como opacos. Os arquivos originais conservaram os hashes. Esse resultado não atesta conteúdo desconhecido dentro dos payloads opacos.
- `scripts/verify_lcf_unknown_roundtrip.py` cria um LDB técnico descartável com dois chunks desconhecidos, incluindo um dentro do registro Actor. `lcf2xml` converteu LCF→XML→LCF→XML; a árvore XML canônica ficou igual, os chunks desconhecidos passaram de dois para zero e o LCF saiu de 75 para 1.171 bytes. Essa prova reproduzível demonstra por que a igualdade XML não libera escrita. A fixture é programática e não homologada pelo editor.
- A pesquisa R02 confirmou que Maniacs `241028` adiciona plugins ao editor Steam `240822`, e que o runtime do patch tem versão `241028`. `ExtraCommands` acrescenta UI para comandos do Maniacs e tem requisito de `cmdcs.dll 241126` na combinação estável publicada; o guia mostra `Plugin`/`Plugin Settings`. As fontes não especificam uma ABI geral para painel externo nem acesso ao projeto/mapa/evento selecionado. Também foi consultado o SDK DynRPG: o próprio build guide especifica um projeto/runtime RPG_RT v1.08, patch de runtime, loader e toolchain MinGW antiga; isso não comprova compatibilidade com o editor Steam observado (`1.1.2.1`). Nenhum patch foi baixado, instalado ou aplicado; a instalação Steam permaneceu intacta.
- Uma prova separada compilou um cliente Windows PE32/i386 temporário e executou-o sob Wine 10 em prefixo temporário. Ele enviou uma mensagem TCP na loopback e recebeu a resposta de um servidor Rust nativo independente; ambos confirmaram o payload. Isso prova apenas a viabilidade do transporte para um companion/bridge. O processo não iniciou nem carregou o RPG Maker, e não testou plugin, seleção, callbacks, save ou reload. O Zig 0.17.1 foi obtido em diretório temporário só para compilar o cliente; não foi incluído como dependência do projeto.
- O leitor semântico agora avisa sobre valores numéricos, booleanos ou IDs presentes e inválidos. Campos opcionais ausentes não geram aviso. Valores inteiros de enum desconhecidos mantêm o código original e ficam sem rótulo inventado.
- `cargo fmt --all -- --check` — passou; `cargo clippy --workspace --all-targets -- -D warnings` — passou; `cargo test --workspace` — 17 testes passaram; `git diff --check` — passou.
- **R00 permanece IN_PROGRESS:** o usuário confirma que o editor Steam funciona localmente; a criação, reabertura e execução da fixture no editor não foram automatizadas ou observadas nesta evolução.
- **R01 permanece IN_PROGRESS:** smoke semântico passou no Sample e starter. A fixture própria criada pelo editor, conferência visual e Test Play continuam pendentes.
- **R02 permanece BLOCKED para plugin integrado:** o IPC genérico PE32↔Rust passou. Falta uma ABI de editor aplicável e uma ação real com contexto; não houve patch install.
- **R03 permanece BLOCKED para escrita:** a fixture prova perda de chunks desconhecidos durante a conversão. `inspect` e `audit-lcf` continuam read-only.

Referências R02: [site Maniacs](https://bingshan1024.github.io/steam2003_maniacs/), [catálogo de plugins e compatibilidade](https://wikiwiki.jp/viprpg-dev/2003/%E6%8B%A1%E5%BC%B5%E3%83%91%E3%83%83%E3%83%81/%E3%83%97%E3%83%A9%E3%82%B0%E3%82%A4%E3%83%B3), [guia de instalação](https://drifter-games.com/2024/Maniacs/), [SDK DynRPG](https://github.com/CherryDT/DynRPG).

## R05/R06 — Project Core e primeira integração com agentes — 2026-12-11

- Extraí `inspect`, `audit-lcf`, o schema LCF e o parser PE para `sgd-maker-project-core`; o CLI mantém `doctor`, `inspect` e `audit-lcf`. O core fixa uma pasta autorizada, calcula identificador e revisão a partir das entradas LDB/LMT/INI/runtime/LMU, rejeita alteração do snapshot, paths fora do escopo e symlinks de entradas. Assets não são lidos nem fazem parte da revisão.
- Os contratos de leitura são versão `1.0`. Listagens têm paginação limitada a 100, respostas limitadas a 256 KiB e timeout de 55 s para MCP/bridge. `project_validate` exige status semântico `ok`, zero diagnósticos e auditorias LCF sem diagnósticos ou chunks desconhecidos para aprovar; aprovação não concede capacidade de escrita.
- O MCP stdio publica somente as 11 ferramentas de leitura solicitadas. Argumentos desconhecidos, caminhos arbitrários e capacidades de shell/escrita são rejeitados. A bridge usa o mesmo Project Core, somente GET, bearer de 256 bits, bind loopback, concorrência limitada e timeouts.
- Smoke real no Sample `ArcheiaPictureTutorial` da instalação Steam: `doctor`, `inspect --json` e `audit-lcf` passaram; inspector retornou 4 mapas, 1 ator, 35 eventos e zero diagnósticos. O Codex CLI 0.175.0 usou `project_inspect`, `map_read` e `event_read`; encontrou o mapa Basement (ID 1) e evento MgicCircle (ID 3, posição 0,14, uma página, sete comandos). O agente declarou que a presença visual do círculo não é demonstrada pelo metadado/comandos consultados.
- Hermes Agent `1.0.2` foi configurado localmente em `~/.hermes/config.yaml` para o mesmo servidor/projeto. O handshake descobriu 11/11 ferramentas. Um segundo teste real, com o Hermes restringido a `mcp-sgd-maker`, executou `project_inspect`, `map_read` e `event_read`; os resultados MCP continham os mesmos IDs/nome e campos do evento. Isso é homologação independente de cliente stdio, não uma integração do editor.
- A bridge foi exercitada com token efêmero não registrado: sem bearer respondeu `401`, GET autorizado `200`, POST `405` e traversal `400`. Hashes dos 47 arquivos regulares do projeto antes/depois permaneceram idênticos.
- OpenAI Responses API suporta ferramenta MCP com `tunnel_id` pelo Secure MCP Tunnel, sem publicar o servidor. `OPENAI_API_KEY`, `CONTROL_PLANE_API_KEY` e `CONTROL_PLANE_TUNNEL_ID` estavam ausentes; `tunnel-client` não está instalado. R06-C permanece pendente e nenhuma chamada foi simulada.
- Gates preservados: R00/R01 aguardam fixture no editor e Test Play; R02 continua BLOCKED para plugin/editor interno; R03 continua BLOCKED para escrita e round-trip binário sem perda. R05 leitura e os clientes R06-A/B não dependem desses gates.

### Verificações desta evolução

- `cargo fmt --all -- --check` — passou.
- `cargo clippy --workspace --all-targets -- -D warnings` — passou.
- `cargo build --workspace` — passou.
- `cargo test --workspace` — 30 testes Rust passaram, incluindo os testes existentes do core, MCP e bridge.
- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p 'test_*.py'` — 3 testes passaram.
- `git diff --check` — passou.
- Os comandos de QA acima foram executados sem gravar nos arquivos do Sample. A integração Codex e Hermes ficou em configuração do usuário, fora do repositório.

## 2026-12-11 — Refresh seguro da sessão MCP

- `ProjectSession::open` compara duas manifestações consecutivas antes de fixar a revisão. `ProjectSession::refresh` reabre somente a raiz canônica autorizada e rejeita uma identidade diferente.
- O MCP adiciona `project_refresh`, stateful e sem hint read-only: valida argumentos vazios, recaptura uma revisão estável, reexecuta a inspeção e substitui a sessão em memória somente se a resposta for consistente. O retorno informa a revisão anterior e se houve mudança. Nenhum arquivo é escrito.
- Leituras concorrentes que ainda usem o snapshot antigo continuam falhando com `snapshot_inconsistent`; a nova revisão só fica disponível após a troca atômica da referência da sessão. A ferramenta não aceita path nem troca o projeto autorizado.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace` e `cargo test --workspace` passaram. Foram aprovados 33 testes Rust (25 Project Core, 5 MCP e 3 bridge) e 3 testes Python.
- Gate R03 segue bloqueado para escrita; refresh apenas substitui contexto derivado na memória. A próxima evolução registra os pacotes desktop e a evidência do projeto SegaMegaDriveMaker.

## 2026-12-11 — Pacotes nativos Codex/Hermes e sessão SegaMegaDriveMaker

- Codex CLI `0.175.0`; Codex Desktop/ChatGPT package `26.1204.51411`, build `36969`, canal `prod`. Hermes Agent CLI `1.0.2 (2026.9.24)`, commit local `750c82d8c6ea`; o executável Hermes Desktop está instalado e em execução. A instalação local contém o SDK nativo documentado de plugins desktop.
- A seleção explícita do projeto agora é feita por `scripts/configure-agent-project.sh <pasta>`. O script canonicaliza a pasta, exige LDB/LMT regulares, configura o mesmo argumento `--project` em Codex e no perfil Hermes ativo, e confirma a conexão. Nenhum caminho foi incorporado ao repositório.
- Codex reconheceu o marketplace local `sgd-maker-local`; a listagem filtrada confirma `sgd-maker-ai-studio` instalado e habilitado (`version=0.1.0`). O Agent Plugin contém skill de autoria e schema JSON para NPC/personagem/evento em estado `draft`, com evidências e revisão humana requerida.
- O painel Hermes usa `@hermes/plugin-sdk` e `host.composer` para preparar solicitações na conversa ativa. O arquivo foi instalado em `~/.hermes/desktop-plugins/sgd-maker-ai-studio/plugin.js`; sintaxe ESM passou. A configuração não inclui cliente de chat, filesystem, shell, rede, credenciais ou escrita LCF.
- Teste MCP independente no Hermes descobriu 12 ferramentas. Codex CLI, em execução `read-only` e efêmera, registrou chamadas reais `project_inspect` e `map_list`. Hermes CLI, restrito ao toolset `mcp-sgd-maker`, também registrou essas duas chamadas. Ambos retornaram `SegaMegaDriveMaker`, revisão `sha256:5cd2f470cb24ca5bd89a39e47a0aec49f259c0230564883a026e791a1566eebd`, mapas 0/`SegaMegaDriveMaker` e 1/`MAP0001`, 14 atores, 0 eventos, 100 switches, 100 variáveis, 233 referências e 0 diagnósticos. A análise usa o último salvamento visível ao MCP.
- O Hermes CLI chamou `project_refresh` na mesma sessão: `snapshot_consistent=true`, `revision_changed=false`, revisão igual antes/depois. A alteração de bytes e atualização para revisão nova permanecem cobertas por testes unitários com fixture descartável.
- `doctor`, `inspect --json` e `audit-lcf RPG_RT.ldb --json` executaram no projeto; inspect e auditoria retornaram `status=ok`, sem diagnósticos. Runtime e editor Steam foram detectados na versão `1.1.2.1`; nenhum processo do RPG Maker foi iniciado.
- Hash composto de SHA-256 dos sete arquivos regulares na raiz do projeto foi `53cefbc93756a49cd4a1017289a9cddcea860a79047b9490f6faf7882afd1f18` antes e depois. Nenhum projeto, runtime, DLL, RTP ou asset foi adicionado ao Git.
- Verificações: `cargo fmt --all -- --check`, Clippy sem warnings, build workspace, 33 testes Rust, 3 testes Python, validação JSON, `bash -n`, sintaxe ESM com Node e `git diff --check` passaram.
- **R06-D Codex Desktop — PASS (retorno da conversa apresentado pelo usuário, 2026-12-11).** A resposta registrou o servidor `sgd-maker` e as chamadas `project_inspect` e `map_list`. Retornou projeto `SegaMegaDriveMaker`, ID `sha256:8421dddcc9817a7f69faacb5a81cab548ef33273e5fcc00bd292f0b3259828f8`, revisão `sha256:5cd2f470cb24ca5bd89a39e47a0aec49f259c0230564883a026e791a1566eebd`, `snapshot_consistent=true`, dois mapas (0 `SegaMegaDriveMaker`, root; 1 `MAP0001`, map) e diagnósticos vazios. A resposta foi colada no chat; não há captura separada do cartão de descoberta do plugin.
- **R06-D Hermes Desktop — NOT_RUN.** O arquivo está instalado no diretório observado pelo SDK, mas falta executar a ação do painel na interface e apresentar a chamada MCP real. O controle visual nativo não está disponível nesta sessão. O gate conjunto Codex/Hermes permanece aberto até a verificação Hermes.
- **Prioridade de evolução definida pelo usuário:** Codex Desktop é o cliente-base para a próxima etapa read-only de propostas; Hermes será atualizado em evoluções posteriores e não bloqueia entregas exclusivas do Codex. Escrita LCF segue bloqueada por R03/R04.
- **Autenticação dos fluxos desktop:** a decisão é reutilizar as contas já configuradas nos hosts. `codex login status` retornou `Logged in using ChatGPT`; `hermes status` informou `Provider: ChatGPT or Codex Subscription`. Nenhuma credencial foi lida, copiada ou gravada pelo projeto. Os plugins não têm cliente de modelo nem campo de chave; o Hermes só prepara texto na conversa ativa. `OPENAI_API_KEY` permanece pendente apenas para R06-C (Responses API direta), sem bloquear os fluxos locais.
- R02 permanece **BLOCKED** para extensão interna do editor; R03/R04 seguem como gates independentes para qualquer escrita. A execução não modificou o editor, os projetos originais nem instalou Maniacs Patch.

## 2026-12-11 — R07-A: contrato de proposta e resumos de atores

- Um smoke real, efêmero e read-only via Codex CLI chamou `project_inspect` e `actor_list` na sessão autorizada de `SegaMegaDriveMaker`. O snapshot retornou consistente, sem diagnósticos, com o mesmo `project_id` e revisão já informados pelo Codex Desktop. A primeira proposta gerada não respeitou o schema: achatou campos de `proposal` e usou nomes incorretos nos itens de `evidence`; portanto, não foi aceita como R07-A.
- A inspeção dessa resposta mostrou que `actor_list` enviava curvas de atributos e todas as habilidades dos 14 atores, apesar de ser descrito como lista resumida. Agora ele retorna apenas identidade, classe, níveis, referências visuais/equipamento e contagem de habilidades; `actor_read` continua fornecendo os detalhes completos. Um teste unitário confirma a omissão dos arrays extensos.
- O skill Codex e os prompts do painel Hermes foram reforçados com a estrutura exata do envelope v1.0, campos aninhados em `proposal` e a forma de cada item de evidência. A cópia instalada do plugin Hermes foi atualizada; seu SHA-256 coincide com `integrations/hermes-desktop/plugin.js`. O processo desktop já ativo não foi reiniciado.
- Novo smoke Codex CLI chamou somente as ferramentas de leitura `project_inspect` e `actor_list`, recebeu de ambas `snapshot_consistent=true` e a mesma revisão, e produziu uma proposta de personagem em JSON que passou pelo schema Draft 2020-12 local (Python `jsonschema 4.19.2`). Nenhuma ferramenta de escrita foi chamada. Isso comprova o formato no CLI, não a ação de proposta na interface Codex Desktop.
- Verificações locais: rustfmt, Clippy, build release do MCP, 34 testes Rust, 3 testes Python e sintaxe ESM do plugin passaram. O gate Codex Desktop R07-A e a chamada MCP via painel Hermes Desktop seguem pendentes.

## 2026-12-11 — R07-A: validador de drafts no MCP

- O MCP adiciona `proposal_validate`, reutilizando diretamente o schema Draft 2020-12 distribuído pelo plugin Codex. A dependência `jsonschema` está compilada sem os recursos de resolução HTTP/arquivo; não há busca remota de referências.
- O validador limita cada draft a 64 KiB, retorna no máximo 20 diagnósticos com tamanho limitado, compara `project_id` e `project_revision` com a sessão autorizada e confirma que o snapshot continua consistente antes e depois da verificação. O retorno indica `write_applied=false` e exige revisão humana. A checagem é estrutural/contextual; não afirma que as referências citadas existem no domínio do jogo e não aplica conteúdo.
- O skill Codex instrui a validar cada draft e corrigir os erros retornados. A versão do pacote subiu para `0.1.1`; a cópia atualmente instalada no cache Codex ainda precisa ser atualizada/recarregada para expor a instrução nova.
- Smoke real via Codex CLI, limitado à sessão MCP `sgd-maker`: `project_inspect` e `proposal_validate` retornaram projeto `SegaMegaDriveMaker`, ID `sha256:8421dddcc9817a7f69faacb5a81cab548ef33273e5fcc00bd292f0b3259828f8`, revisão `sha256:5cd2f470cb24ca5bd89a39e47a0aec49f259c0230564883a026e791a1566eebd`, `snapshot_consistent=true`, `data.valid=true`, `write_applied=false` e `human_review_required=true`. Isso comprova o MCP atualizado pelo Codex CLI, não a ação de proposta na interface Codex Desktop.
- Cobertura nova: draft válido, erro de schema, divergência de projeto/revisão, excesso de tamanho, argumentos com path e limite/truncamento de diagnósticos. O editor e os arquivos LCF do projeto não foram usados para escrita.
- Verificações: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `cargo build --release -p sgd-maker-mcp`, `cargo test --workspace` (38 testes Rust: 26 core, 9 MCP e 3 bridge), 3 testes Python, parsing dos contratos JSON e `git diff --check` passaram.
- Hermes Desktop permanece fora desta evolução e segue pendente de homologação própria, conforme a prioridade definida pelo usuário. R02/R03/R04 mantêm os gates existentes.

## 2026-12-11 — R07-A: teste no Codex Desktop e ajuste do schema

- O plugin `0.1.1` foi instalado e habilitado pelo marketplace local. Após encerrar somente os dois processos MCP antigos do Codex, uma conversa Desktop nova descobriu `proposal_validate` e chamou `project_inspect` + `proposal_validate` na sessão de `SegaMegaDriveMaker`.
- A chamada real retornou `snapshot_consistent=true` e `write_applied=false`, mas `data.valid=false`: o modelo enviou `schema_version`/`proposal_type` e omitiu `contract_version`, `kind`, `title` e `summary`. Logo, o teste prova descoberta/chamada do validador no Desktop, mas ainda não prova geração de draft válido.
- Essa execução revelou que os três condicionais `if/then` do schema aplicavam os requisitos de NPC/personagem/evento também quando `kind` estava ausente. Cada condição agora exige `kind`; um teste MCP confirma que a ausência produz somente o diagnóstico de campo raiz obrigatório. A descrição de `proposal_validate` também lista os campos obrigatórios do envelope.
- Naquele ponto, o próximo passo era compilar/reiniciar apenas o MCP read-only do Codex, instalar a versão `0.1.2` e repetir até obter `data.valid=true`. A seção seguinte registra essa execução; nenhuma escrita foi realizada no projeto.

## 2026-12-11 — R07-A: proposta contextual validada no Codex Desktop

- A versão `0.1.2` do Agent Plugin foi instalada pelo marketplace local e aparece instalada/habilitada no Codex. O processo MCP antigo do Codex foi reiniciado sem encerrar o processo Hermes nem o RPG Maker; a nova sessão abriu o binário release atualizado.
- Smoke real na interface Codex Desktop chamou `project_inspect`, `actor_list(offset=0, limit=10)` e `proposal_validate`. O draft de personagem citou como evidência somente o registro real `actor_list` ID `1` (`Zack`), manteve o personagem novo como conceito (`base_actor_id=null`), registrou suposição e pergunta em aberto, e foi validado com `data.valid=true`.
- A resposta confirmou `project_id=sha256:8421dddcc9817a7f69faacb5a81cab548ef33273e5fcc00bd292f0b3259828f8`, `project_revision=sha256:5cd2f470cb24ca5bd89a39e47a0aec49f259c0230564883a026e791a1566eebd`, `snapshot_consistent=true`, `write_applied=false` e `human_review_required=true`. A leitura MCP não alterou o projeto.
- Codex Desktop está homologado para um draft contextual de personagem. A cobertura unitária valida schemas de NPC, personagem e evento; smoke de conteúdo NPC/evento na interface ainda não foi executado. Hermes Desktop segue adiado pela prioridade definida pelo usuário.
- `cargo fmt --all -- --check`, Clippy, build workspace, build release MCP, 40 testes Rust (26 core, 11 MCP, 3 bridge), 3 testes Python, JSON contracts e `git diff --check` passaram após a correção do schema. A CI será verificada no commit que contém este registro e a correção.

## 2026-12-11 — R07-A: dimensões de mapa e NPC validado no Codex Desktop

- `map_read` agora inclui largura/altura positivas extraídas do `<Map>` no XML temporário do LMU. Dimensões ausentes ou inválidas geram o diagnóstico `map_dimensions_unavailable`; tiles e passabilidade não são inferidos.
- `proposal_validate` confirma que mapas de drafts NPC/evento correspondem a nós jogáveis da sessão. Para NPC, exige dimensões confiáveis e rejeita coordenadas fora dos intervalos zero-based. A resposta continua sendo somente validação; nenhuma proposta é aplicada.
- A correção do MCP foi compilada em release e o plugin Codex `0.1.3` foi instalado pelo marketplace local. Uma primeira conversa ainda reutilizou processos do binário anterior; somente os dois processos MCP inativos do Codex foram reiniciados. O processo MCP Hermes e o RPG Maker permaneceram intocados.
- Smoke real posterior no Codex Desktop chamou `project_inspect`, `map_read(id=1)` e `proposal_validate`. O mapa real `MAP0001` retornou 100×100 tiles e zero eventos. Draft NPC em (0,0) retornou `data.valid=true`, `snapshot_consistent=true`, `write_applied=false` e revisão humana requerida. A cópia com x=100 retornou `data.valid=false` e `npc_position_out_of_bounds`. O diálogo manteve a passabilidade como pergunta aberta.
- Um smoke Codex Desktop anterior produziu um draft conceitual de evento validado (`data.valid=true`, `write_applied=false`). Personagem e evento não geraram alterações LCF. Revisão de tiles e Test Play continuam necessários para escolher uma posição de NPC apropriada.
- Smoke read-only de refresh no Codex Desktop chamou `project_inspect`, `project_refresh`, `project_inspect` e `map_read(id=1)`. Antes/depois, `project_id` e revisão permaneceram iguais, `snapshot_consistent=true` e `revision_changed=false`; a leitura final confirmou `SegaMegaDriveMaker`/`MAP0001`. O refresh mudou apenas o contexto em memória e não escreveu arquivos. Uma revisão nova após salvamento externo segue coberta por testes unitários com fixture descartável.
- O CLI `inspect --json` real retornou projeto `SegaMegaDriveMaker`, mapa 1 com dimensões 100×100, `status=ok` e zero diagnósticos. Os hashes dos cinco arquivos LCF/INI/runtime presentes permaneceram iguais antes/depois da leitura.
- Verificações locais: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `cargo build --release -p sgd-maker-mcp`, `cargo test --workspace` (44 testes Rust: 28 core, 13 MCP, 3 bridge), 3 testes Python, validação dos contratos JSON e `git diff --check` passaram. O GitHub Actions Rust CI #18 para `565a047` passou em formato, Clippy, testes e semantic QA.
- R00/R01 seguem aguardando fixture/Test Play; R02 continua bloqueado para extensão do editor; R03/R04 continuam bloqueando escrita. Nenhum desses gates impede R07-A read-only pelo Codex. Hermes Desktop continua NOT_RUN conforme prioridade do usuário.

## 2026-12-11 — R07-A: alinhamento incremental dos prompts Hermes

- **Base:** `main@4b59f26`. Conforme a prioridade definida pelo usuário, Codex continua sendo o cliente-base e os prompts Hermes acompanham as capacidades read-only validadas no Codex.
- Os prompts do painel agora exigem evidências factuais curtas, validação do envelope exato por `proposal_validate`, dimensões positivas e coordenadas zero-based dentro dos limites para NPC, e leitura dos mapas/switches/variáveis reais para eventos. A passabilidade permanece pergunta em aberto. A cópia instalada do painel foi atualizada e seu SHA-256 coincide com `integrations/hermes-desktop/plugin.js`.
- `hermes mcp test sgd-maker` conectou via stdio e descobriu 13 ferramentas, incluindo `proposal_validate`. Uma chamada MCP stdio direta a `map_read(id=1)` retornou `MAP0001`, 100×100, `snapshot_consistent=true` e o mesmo ID/revisão do projeto `SegaMegaDriveMaker`.
- O transcript read-only do smoke Hermes CLI explicou a discrepância: a sessão usou um MCP persistente antigo. `tool_search` retornou `total_available=12`, a descrição de `map_read` não mencionava dimensões e a resposta real dessa sessão não continha `width`/`height`; `proposal_validate` ainda não estava no processo carregado. Esse processo começou antes da atualização do binário release. Assim, a resposta do agente correspondia ao servidor antigo, não foi uma inferência inventada.
- A conexão nova aberta por `hermes mcp test` descobriu 13 ferramentas. A conexão MCP persistente antiga foi renovada desativando e reativando apenas `sgd-maker`; o processo antigo terminou e o gateway iniciou um novo subprocesso, com a configuração restaurada em `enabled: true`.
- Uma consulta real via `hermes chat --cli` chamou `project_inspect` e `map_read` para o projeto configurado: `SegaMegaDriveMaker`, revisão `sha256:5cd2f470cb24ca5bd89a39e47a0aec49f259c0230564883a026e791a1566eebd`, `snapshot_consistent=true`, mapa `MAP0001` com 100×100 tiles. **Hermes CLI/MCP — PASS.** A captura enviada pelo usuário mostra `Sgd Maker` na seção **Connected** de **Connections** no Hermes Desktop, confirmando a conexão visível; não mostra o plugin `SGD Maker AI Studio` em Settings → Plugins/painel nem uma chamada MCP e resposta na conversa. Esses dois critérios do Hermes Desktop continuam **NOT_RUN**.
- Não houve escrita no projeto RPG Maker. A prova CLI confirma que o processo MCP atual responde; não substitui a homologação Hermes Desktop. Conforme a prioridade do usuário, isso não bloqueia a próxima evolução exclusiva Codex; Codex continua sendo a base.

## 2026-12-11 — R01-QA, R03 experimental, R04 preview e R07-A2

**Base:** `main@4cacfc3` (`docs: record Hermes desktop connection evidence`). Codex Desktop permanece o cliente principal; seu smoke MCP real de `project_inspect` e `map_list` já foi apresentado pelo usuário. Hermes fica em segundo plano: os prompts acompanham as regras novas, sem ampliar ou reabrir sua homologação nesta evolução.

- **R01-QA — IN_PROGRESS.** `docs/QA_FIXTURE_R01.md` descreve a criação de uma fixture descartável no RPG Maker com terreno caminhável, bloqueio, posição inicial, dois mapas, NPCs, páginas, diálogo acentuado, switch, variável, transferências e teste opcional de batalha. Inclui comparação dos hashes antes/depois e checklist de `inspect`/`audit-lcf`. O projeto privado aberto não foi usado. A fixture no editor, conferência visual, reabertura e Test Play continuam pendentes; o LMU sintético dos testes não substitui essa etapa.
- **R03 — prova localizada em memória; gate de produção pendente.** `lcf_lossless::replace_event_message_line` troca somente o texto de uma linha existente `ShowMessage_2` (`code=20110`) em buffer LMU. Usa o auditor estrutural compartilhado, encoding explícito, atualiza tamanhos do comando e containers e compara hashes dos payloads desconhecidos/opacos não afetados. A igualdade binária do no-op, preservação de chunks desconhecidos na raiz e em níveis aninhados, rejeições de entrada/comando/encoding e leitura pela liblcf 0.8.1 são cobertas pelos testes. Não há chamada do transformador pelo CLI, MCP ou bridge; nenhuma escrita em projeto foi liberada.
- **R04 — ChangeSet v1 preview-only.** `changeset-v1.schema.json` separa operações executáveis das propostas conceituais v1. `project_core::change_set` aceita uma operação tipada de troca de linha, vincula projeto, revisão e SHA-256 da proposta e retorna hashes/diff com `not_staged` e `write_applied=false`. Validações rejeitam identidade/revisão/hash incorretos, aprovação ausente, arquivo de mapa incompatível e múltiplas operações. Staging, aplicação, recuperação e undo não estão disponíveis; a IA não aprova a própria proposta.
- **R07-A2 — validação contextual reforçada.** O schema conceitual mantém a versão e restringe IDs a u32. O MCP consulta um índice extraído uma vez da sessão/snapshot para resolver mapa, ator, switch, variável, evento, asset e arquivos LCF; confirma consistência novamente antes de responder. Coordenadas de NPC fora dos limites ou ocupadas, referências ausentes e diagnósticos semânticos de erro invalidam o draft. A resposta limita diagnósticos, informa truncamento, marca referências e mantém observações como `not_verified`. Passabilidade dos tiles segue desconhecida.
- **Integração MCP e Codex.** O handshake informa `sgd-maker-mcp`, versão do pacote e capacidade de ferramentas; o catálogo continua com as mesmas 13 ferramentas. `scripts/configure-agent-project.sh` escolhe `codex` por padrão e só exige/chama Hermes quando esse destino é selecionado. Nenhuma conexão Codex real foi reconfigurada nesta evolução.
- **Arquivos originais.** A implementação e os testes usaram buffers sintéticos/temporários. Não foram escritos arquivos de projeto, dados do editor, RTP, executáveis proprietários ou credenciais. Os gates de Test Play e undo permanecem pendentes.

### Verificações desta evolução

- `cargo fmt --all -- --check` — passou.
- `LD_LIBRARY_PATH="$HOME/.local/lib" SGD_MAKER_LCF2XML="$HOME/.local/bin/lcf2xml" cargo test --workspace` — 54 testes Rust passaram: 36 Project Core, 15 MCP e 3 bridge. Inclui readback do LMU reescrito por `lcf2xml`/liblcf 0.8.1.
- `cargo clippy --workspace --all-targets -- -D warnings` — passou.
- `cargo build --workspace` e `cargo build --release -p sgd-maker-mcp` — passaram.
- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p 'test_*.py'` — 3 testes passaram; `bash -n scripts/configure-agent-project.sh` — passou. Um smoke com executáveis Codex/Hermes simulados e projeto temporário confirmou que selecionar `codex` chama somente Codex e não consulta Hermes; nenhuma configuração real de cliente foi modificada.
- Os dois schemas JSON foram carregados e `changeset-v1` validou uma operação válida, rejeitou aprovação `false` e rejeitou múltiplas operações.
- `git diff --check` — passou na revisão final após as alterações de código e documentação.
- GitHub Actions **Rust CI #25** para `8aa789c` — passou em formatação, Clippy, testes Rust e política de aprovação do QA semântico.

**Gates:** R00/R01 aguardam conferência no RPG Maker/Test Play. R03 foi demonstrado somente para uma transformação LMU experimental em memória, não para escrita segura de projeto. R04 permanece sem staging/apply/undo. R07-B (NPC criado e interativo pelo Codex com undo comprovado) não foi iniciado. R02 permanece uma trilha separada de integração interna com o editor. Hermes continua secundário e não bloqueia o trabalho Codex.

## 2026-12-11 — Investigação de camadas e passabilidade

- `lcf2xml` 0.8.1 leu cópias temporárias do sample `ArcheiaPictureTutorial` fornecido com a instalação Steam. Os XMLs mostraram mapas com `chipset_id`, largura/altura, vetores de tiles inferiores/superiores e ChipSets com vetores `passable_data_lower` e `passable_data_upper`. O schema gerado de liblcf modela 162 flags inferiores e 144 superiores. O sample instalado foi apenas lido; conversão e XML ficaram em `TemporaryDirectory` e nenhum recurso foi copiado para o repositório.
- A implementação de movimento consultada no EasyRPG Player usa máscaras direcionais e combina a camada superior com a inferior; também trata grupos distintos de IDs, autotiles, prioridades e eventos ativos com tile gráfico. Isso confirma que dimensões e coordenadas dentro dos limites não bastam para dizer que uma posição é caminhável. Como EasyRPG é um runtime independente, essa leitura não prova o comportamento do RPG_RT Steam.
- **Estado:** investigação concluída; análise de passabilidade pelo SGD Maker continua **não implementada** e sem homologação. `map_read`/`proposal_validate` não anunciam esse suporte. Para qualquer futura validação, a fixture R01 e o Test Play no editor original continuam sendo o critério de homologação.
- Referências consultadas: [EasyRPG Player `game_map.cpp`](https://raw.githubusercontent.com/EasyRPG/Player/master/src/game_map.cpp), [EasyRPG Player `map_data.h`](https://raw.githubusercontent.com/EasyRPG/Player/master/src/map_data.h).

## 2026-12-11 — R03-A: NPC experimental em buffer LMU

- A biblioteca `project-core::lcf_lossless` agora clona um evento que já tem gráfico para um novo ID e altera nome/coordenadas; `create_npc_from_event` também troca uma linha `ShowMessage_2`. Nenhuma rotina faz I/O ou está conectada à CLI, MCP ou bridge.
- As dimensões são fornecidas pelo chamador a partir dos metadados do projeto porque o sample verificado não traz `Map.width`/`Map.height` no LMU. A rotina exige que as camadas inferior e superior tenham exatamente dois bytes por tile conforme essas dimensões. Não afirma que a posição esteja caminhável.
- Um probe temporário derivou NPC do evento `Inti`/`People2` (ID 9) do mapa `Basement` no sample Steam: ID 11, nome `Guardiao QA`, posição (11,4), página 1/comando 2. O `lcf2xml`/liblcf 0.8.1 leu a saída escrita somente em diretório temporário e confirmou nome e diálogo. Hash da origem `Map0001.lmu` antes/depois: `887693a1b5755d7f6676d9dd72fcc0185ecb4275aefda9171e294dd080f24114`.
- Testes unitários confirmam no-op binário da substituição de texto, leitura liblcf de fixture, preservação byte a byte dos registros de evento preexistentes, hashes dos chunks auditados e rejeição de IDs, posições, dimensões, nomes e encoding inválidos. A suíte Project Core passou com 39 testes. O probe temporário foi removido; nenhum sample/RTP foi copiado ao repositório.
- **Verificações da evolução:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (57 testes Rust: 39 Project Core, 15 MCP, 3 bridge), `cargo build --workspace`, `cargo build --release -p sgd-maker-mcp`, 3 testes Python, `bash -n scripts/configure-agent-project.sh` e `git diff --check` passaram. A prova final do sample também passou com a API tipada e foi removida após a execução.
- **Estado:** R03 segue experimental/in-memory; R01 aguarda fixture conferida no editor e Test Play; R04 não tem staging/apply/undo; R07-B ainda não está disponível ao Codex. A compatibilidade observada no conversor não equivale à validação no RPG Maker.

## 2026-12-11 — R04: ChangeSet preview pelo MCP

- O Project Core passou a planejar duas operações tipadas em memória: substituição de uma linha de diálogo e clonagem de evento com gráfico como NPC, com nome, posição e fala novos.
- `ProjectSession::change_set_preview` resolve o mapa e o LMU pelo snapshot autorizado, confere identidade/revisão/hash, dimensões e consistência do arquivo. Para criação de NPC, nome e coordenadas precisam coincidir com a proposta previamente validada.
- O MCP adiciona `change_set_preview` ao catálogo; agora há 14 ferramentas. A chamada revalida a proposta e o contrato ChangeSet, e retorna hashes e diff limitado. Os bytes planejados permanecem internos; `write_applied=false`, `staging_status=not_staged` e `passability_verified=false`. Nenhum endpoint de escrita foi adicionado.
- O schema v1 aceita apenas as duas formas de operação previstas e rejeita campos extras. O Agent Plugin Codex passou para `0.1.4`; sua skill só orienta preview quando solicitado. Hermes permanece em segundo plano e não foi atualizado nesta evolução.
- **Verificações locais:** `cargo test --workspace` passou com 59 testes Rust (40 Project Core, 16 MCP, 3 bridge), incluindo readback do LMU transformado com liblcf 0.8.1; `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `cargo build --release -p sgd-maker-mcp`, 3 testes Python, validação dos schemas JSON e sintaxe do script Codex passaram.
- **CI remota:** GitHub Actions [Rust CI #48910087173](https://github.com/fagworio/sgd-maker/actions/runs/48910087173) passou para `0a7236e14e83287c651ddd800a1c082c615b1b9b` no evento `push`.
- **Limites/gates:** a resposta MCP ainda não foi exercitada numa conversa Codex Desktop atualizada; processos ativos não foram reiniciados. O projeto do usuário aberto permaneceu intacto. Fixture no editor/Test Play, staging, aprovação independente, escrita, readback no RPG Maker e undo seguem pendentes. R03 não está homologada para escrita e R07-B não está concluída.

## 2026-12-11 — Smoke MCP stdio do ChangeSet e teste negativo

- A cópia local do Agent Plugin `sgd-maker-ai-studio` foi confirmada na versão `0.1.4`, instalada e habilitada pelo marketplace `sgd-maker-local`. A conversa Codex Desktop que já está ativa não foi reiniciada; ainda falta confirmar `change_set_preview` numa conversa Desktop usando um processo MCP atualizado.
- Um cliente JSON-RPC stdio separado iniciou o servidor contra o sample `ArcheiaPictureTutorial` da instalação Steam, sem tocar nos processos MCP do usuário nem no editor aberto. O catálogo anunciou 14 ferramentas; `project_inspect` confirmou snapshot consistente e `event_read` leu `Inti` (evento 9) no mapa 1.
- `change_set_preview` planejou, somente em memória, a proposta de derivar o NPC `Guardiao QA` como evento 11, posição (11,4), diálogo `Bem-vindo, viajante!`. A resposta trouxe hash de origem `sha256:887693a1b5755d7f6676d9dd72fcc0185ecb4275aefda9171e294dd080f24114` e hash planejado `sha256:f39122244a31e5093d90dfb6bfc947a6e86548ba87cc75237abe3f88fe529093`; `write_applied=false`, `staging_status=not_staged` e `passability_verified=false`. O hash atual do LMU de origem continua igual ao hash anterior.
- Foi adicionado teste MCP que injeta `path: "/etc/passwd"` numa operação e confirma rejeição por schema (`changeset_invalid`) antes do planejamento do projeto. Nenhum caminho arbitrário foi aberto.
- **Verificações locais:** `cargo fmt --all -- --check`, `cargo test --workspace` (60 testes: 40 Project Core, 17 MCP e 3 bridge), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace` e `cargo build --release -p sgd-maker-mcp` passaram.
- **CI remota:** GitHub Actions [Rust CI #31](https://github.com/fagworio/sgd-maker/actions/runs/48911740032) passou após o push de `73efb3f` para `main`, incluindo formatação, Clippy, testes Rust e política de aprovação do QA semântico.
- **Limites:** este smoke confirma o servidor MCP e o preview no sample, não uma chamada nova pelo Codex Desktop. O projeto `SegaMegaDriveMaker` do usuário permaneceu intacto. Fixture R01/Test Play, escrita transacional R03/R04, readback no editor e undo seguem pendentes; Hermes fica em segundo plano.

## 2026-12-11 — R04: staging isolado e verificável

- Foi criado o crate separado `sgd-maker-transaction-store`. A API interna `stage_preview` copia os bytes atuais e planejados do LMU, junto com manifesto versionado, para uma pasta de staging preexistente e fora da raiz do projeto. O manifesto vincula ID/revisão do projeto, hash da proposta, arquivo, hashes antes/depois, operação e estado `staged`.
- `stage_preview` e `verify_staged_preview` reabrem `ProjectSession` e comparam a revisão completa do projeto, além do hash do LMU-alvo. Alterações em LDB/LMT/INI/runtime ou em outro mapa tornam o plano obsoleto. A verificação final da etapa de staging repete a revisão depois de gravar as cópias. A implementação rejeita identidade divergente, nome fora do padrão `MapNNNN.lmu`, symlinks, staging dentro/contendo o projeto, hash inválido, output adulterado e snapshot obsoleto. Limite de arquivo staged: 256 MiB; arquivos usam criação exclusiva, modo `0600` em Unix e sincronização antes de publicar o manifesto.
- O novo crate não é dependência do CLI, MCP ou bridge; não existe rota de escrita ou staging pública. Testes usaram projetos temporários e confirmaram que o LMU original permanece idêntico. Aprovação, aplicação atômica, recuperação de crash e undo continuam pendentes dos gates manuais R01/R03.
- **Verificações locais:** `cargo fmt --all -- --check`, `cargo test --workspace` (67 testes: 40 Project Core, 17 MCP, 3 bridge e 7 transaction store), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `cargo build --release -p sgd-maker-mcp`, 3 testes Python, `bash -n scripts/configure-agent-project.sh` e `git diff --check` passaram.
- **CI remota:** GitHub Actions [Rust CI #33](https://github.com/fagworio/sgd-maker/actions/runs/48915036667) passou para `05eb312` em `main`.

## 2026-12-11 — R01: fixture técnica criada e lida via MCP

- Foi preparada em `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture` uma cópia descartável do `ArcheiaPictureTutorial` que acompanha a instalação Steam. A origem não foi editada nem adicionada ao Git. O `.r3proj`, o título do INI e um novo evento foram ajustados somente na cópia; recursos e runtime continuam fora do checkout.
- A cópia tem três mapas LMT: ID 1 `Basement`, ID 2 `Brian's House` e ID 3 `World Map`, todos com 20×15. Um transformador lossless do Project Core criou no mapa 1 o evento 11 `Guardião QA`, gráfico `People2`, posição (11,4), fala `Olá, viajante!`. O `project_inspect` via MCP retornou `snapshot_consistent=true`, engine `1.1.2.1`, liblcf `0.8.1`, project ID `sha256:412d45d8f5c15456e6984c68d5b2c88c52d55ded261585fbec42f0fd1b03f152` e revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`. `event_read` confirmou o nome, posição, gráfico e diálogo.
- `inspect` terminou `status=ok` e sem diagnósticos. `audit-lcf` também terminou sem diagnósticos nos cinco arquivos `RPG_RT.ldb`, `RPG_RT.lmt` e `Map0001.lmu`–`Map0003.lmu`. Os hashes de LDB, LMT, INI e três LMUs foram iguais antes/depois da inspeção; manifesto local: `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture.before-inspect.sha256`.
- Hashes registrados: `RPG_RT.ldb` `f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde`; `RPG_RT.lmt` `de8783a18c05085fb546171133d87694bba113c60b41b5f88050b2c7cfb8d9bc`; `RPG_RT.ini` `c493f77538df5d3e8b6a1153c52b2bd674425bc1fd217d62ab6b8013558c1b7d`; `Map0001.lmu` `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`; `Map0002.lmu` `b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f`; `Map0003.lmu` `70de19e40f49c04ee6be85b44aba83bbdcc2d95f8077bc4a518b0e432948ddc2`. O Sample Steam original `Map0001.lmu` continua com hash `887693a1b5755d7f6676d9dd72fcc0185ecb4275aefda9171e294dd080f24114`.
- A releitura direta do `Map0001.lmu` desta cópia por `lcf2xml --2k3 --encoding windows-1252`, operando numa segunda cópia temporária, encontrou `Guardião QA` e `Olá, viajante!`. A origem e a fixture não foram alteradas por essa conversão.
- **Gate pendente:** a fixture não foi aberta no RPG Maker nesta sessão e `Test Play`, passabilidade, comportamento visual e undo não foram observados. A leitura estrutural não comprova ausência de dados em payloads opacos. O projeto `SegaMegaDriveMaker` e os processos MCP já abertos permaneceram intocados; Hermes segue em segundo plano.

## 2026-12-11 — R03: readback explícito e chunks desconhecidos

- Com `LD_LIBRARY_PATH=~/.local/lib` e `SGD_MAKER_LCF2XML=~/.local/bin/lcf2xml`, `cargo test -p sgd-maker-project-core rewritten_lmu_is_readable_by_installed_liblcf_when_configured` passou; o XML temporário contém o novo NPC e o diálogo, verificados por asserções.
- `LD_LIBRARY_PATH=~/.local/lib python3 scripts/verify_lcf_unknown_roundtrip.py --lcf2xml ~/.local/bin/lcf2xml --sgd-maker target/debug/sgd-maker` passou. Na fixture LDB técnica, os dois chunks desconhecidos (um no root e um em `Actor`) foram descartados pela conversão liblcf; a árvore XML canônica permaneceu igual (75→1.171 bytes) e nenhum arquivo-fonte foi alterado. Isso demonstra por que o conversor completo não é usado para escrever projeto.
- Os testes unitários do transformador LMU mantêm iguais os chunks desconhecidos no root, em `Event` e em `EventPage`, com bytes de registros preexistentes comparados. A prova permanece experimental: sem abertura no editor/Test Play não há liberação de escrita real.

## 2026-12-11 — R04: recuperação de staging interrompido

- `stage_preview` agora grava e sincroniza um marcador `.pending.json` antes dos bytes. Depois de gravar `before.lmu`, `after.lmu` e o manifesto `staged`, reabre o Project Core e confere novamente a revisão do projeto; só então remove o marcador.
- A API interna `recover_staging` examina apenas o bucket da identidade do projeto dentro da pasta de staging. Remove diretórios vazios interrompidos e bundles incompletos com marcador válido; verifica e preserva bundles `staged`. Se existir um marcador residual junto de um bundle completo, só o remove depois de verificar manifesto, hashes e revisão de origem.
- A recuperação falha sem apagar symlinks, arquivos desconhecidos, marcadores malformados/incompatíveis ou bundles completos que não possam ser verificados. Ela nunca escreve no diretório do projeto. Continua sem existir aprovação, aplicação, journal de escrita no projeto, recuperação de uma aplicação interrompida ou undo; o crate não está ligado ao CLI, MCP ou bridge.
- `verify_staged_preview` agora exige o `StagingReceipt` devolvido por `stage_preview`, mantido pelo chamador fora do bundle. Compara o manifesto completo, incluindo a operação, e rejeita adulteração conjunta do LMU planejado e do manifesto. `recover_staging` faz somente limpeza e consistência interna; não substitui essa verificação vinculada ao recibo.
- Testes cobrem remoção de bundle incompleto sem mudar o projeto, preservação de bundle completo, alteração coordenada de bytes/manifesto, alteração da operação e falha segura diante de entradas desconhecidas no bucket/transaction e de marcador inválido. O crate de staging passa a ter 13 testes; o workspace passa a ter 73 (40 Project Core, 17 MCP, 3 bridge e 13 transaction store).
- **CI remota:** GitHub Actions [Rust CI #36](https://github.com/fagworio/sgd-maker/actions/runs/48917845696) passou para o commit `196c2ef` em `main`.
- **CI remota:** GitHub Actions [Rust CI #38](https://github.com/fagworio/sgd-maker/actions/runs/48919181381) passou para o commit `1dccc2b` em `main`, incluindo o vínculo da releitura ao recibo original.
- **Gate:** essa recuperação cobre somente preparação em staging. Não promove R03/R04 ou R07-B e não libera escrita em projeto real.

## 2026-12-11 — R01: conferência MCP detalhada da fixture

- O processo `sgd-maker-mcp` foi iniciado com `--project` apontando explicitamente para `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture`. As chamadas `map_read`, `event_read`, `switch_list` e `variable_list` confirmaram os dados descritos em [`QA_FIXTURE_R01.md`](QA_FIXTURE_R01.md), com `snapshot_consistent=true` e revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5`.
- Uma conversão de cópia temporária de `RPG_RT.lmt` por liblcf 0.8.1 confirmou `party_map_id=2`, `party_x=10`, `party_y=6`. Nenhum arquivo da fixture foi convertido no local; a conversão ocorreu em diretório temporário.
- A leitura confirmou `Inti`, `Lenne` e `Guardião QA` no mapa 1. O `Guardião QA` tem uma página e conserva as falas posteriores do evento-base `Inti`. `ALEX` (mapa 2, evento 11) e `Auto Process` (mapa 3, evento 11) têm duas páginas; suas condições usam a variável 100, e `ALEX` contém comandos de switch/variável. Os switches do banco estão sem nomes.
- O roteiro R01 foi corrigido para retirar expectativas de uma barreira, de uma página do Guardião controlada por switch e de uma rota já comprovada. Passabilidade, comportamento no editor e Test Play continuam sem evidência; a imagem ilustrativa anexada descreve o resultado desejado, não um resultado observado.

## 2026-12-11 — R03: readback de containers conhecidos

- A revisão do transformador encontrou que a troca de diálogo comparava chunks opacos/desconhecidos, mas não a representação binária dos containers conhecidos. Uma reordenação de campos de um objeto poderia manter iguais os hashes dos campos-folha e ainda mudar a estrutura.
- `replace_event_message_line` agora compara `(caminho lógico, ID, tamanho, SHA-256)` de todos os chunks não alterados fora do array de eventos, array de páginas, comando de diálogo e seu campo de comprimento. A auditoria estrutural também precisa aceitar o LMU resultante.
- O teste de regressão reordena `flags` e `actor_id` conhecidos dentro do objeto `EventPageCondition`: `audit-lcf` ainda classifica a estrutura como válida e os hashes dos campos-folha continuam iguais, mas o fingerprint do container muda e a verificação de preservação rejeita a alteração.
- Um caso positivo altera a fala para japonês em Shift_JIS, confere o comprimento em bytes e, com o conversor configurado, lê o texto de volta pelo liblcf 0.8.1 em diretório temporário.
- Um teste opcional lê `Map0001.lmu` da fixture local, altera em memória `Inti` (evento 9, página 1, comando 2), grava somente em diretório temporário e confirma a fala `R03: Olá, viajante!` pela releitura liblcf 0.8.1. O teste compara byte a byte a origem antes/depois; hash registrado permaneceu `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`.
- **Verificações:** `cargo fmt --all -- --check`; `LD_LIBRARY_PATH=/home/joaofagner/.local/lib SGD_MAKER_LCF2XML=/home/joaofagner/.local/bin/lcf2xml SGD_MAKER_REAL_LMU_FIXTURE='/home/joaofagner/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture/Map0001.lmu' cargo test --workspace --quiet` (76 testes: 43 Project Core, 17 MCP, 3 bridge e 13 transaction store, com os probes liblcf ativos); `cargo clippy --workspace --all-targets -- -D warnings`; `cargo build --workspace`; `cargo build --release -p sgd-maker-mcp`; 3 testes Python; `bash -n scripts/configure-agent-project.sh`; `git diff --check` — passaram.
- **CI remota:** GitHub Actions [Rust CI #40](https://github.com/fagworio/sgd-maker/actions/runs/48920279082) passou para `13c0d6f`; [Rust CI #41](https://github.com/fagworio/sgd-maker/actions/runs/48920615053) passou para `e5fb553` em `main`.
- **CI remota:** GitHub Actions [Rust CI #43](https://github.com/fagworio/sgd-maker/actions/runs/48921306407) passou para `b3c38d3`, incluindo o teste opcional da fixture real.
- **Gate:** transformação somente em memória. Fixture no editor, passabilidade e Test Play não foram homologados; não há escrita no projeto do usuário, aplicação ou undo liberados.

## 2026-12-11 — R07-A2: resumo conservador de referências de evidência

- A auditoria encontrou um falso positivo em `evidence_verification.record_references`: quando faltava `record_id`, o validador de contexto pulava a entrada malformada e o resumo podia retornar `all_resolved` apesar do erro de schema.
- O resumo agora tem três estados: `all_resolved` somente para coleção/entradas válidas cujos IDs foram resolvidos; `some_unresolved` quando o snapshot confirma que algum registro não existe; `not_verified` quando a coleção/entrada está malformada ou o limite de diagnósticos de schema foi atingido. O texto de `observation` segue `not_verified`; o contrato conceitual v1.0 não mudou.
- Testes MCP verificam os casos positivo, referência ausente, `record_id` ausente e schema truncado. Não foi adicionada capacidade de escrita; a validação continua usando somente o snapshot autorizado.
- **Verificações locais:** `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `LD_LIBRARY_PATH="$HOME/.local/lib" SGD_MAKER_LCF2XML="$HOME/.local/bin/lcf2xml" SGD_MAKER_REAL_LMU_FIXTURE="$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture/Map0001.lmu" cargo test --workspace --quiet` (78 testes Rust: 43 Project Core, 19 MCP, 3 bridge e 13 transaction store); `cargo build --workspace`; `cargo build --release -p sgd-maker-mcp`; 3 testes Python; `bash -n scripts/configure-agent-project.sh`; `git diff --check` — passaram.
- O teste com fixture altera o buffer em memória e usa saída temporária; o `Map0001.lmu` da fixture permaneceu com SHA-256 `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`. Nenhum arquivo de projeto ou instalação do RPG Maker foi escrito.
- **CI remota:** GitHub Actions [Rust CI #45](https://github.com/fagworio/sgd-maker/actions/runs/48922074632) passou para `dad48c067a74c41830e7569a0d2185b39d923b40` no evento `push`.
- **Estado:** a resposta read-only de evidências está corrigida; R01 continua aguardando abertura no editor/Test Play, R03 não libera escrita de projeto e R04 ainda não oferece apply/undo.

## 2026-12-12 — Smoke MCP do preview NPC na fixture R01

- Foi adicionado `scripts/smoke_mcp_qa_fixture.py`, um cliente JSON-RPC stdio Python sem dependências externas. O script inicia `sgd-maker-mcp` com a raiz descartável explícita e chama `project_inspect`, `map_read`, `event_read`, `proposal_validate` e `change_set_preview`; exige as ferramentas, snapshot/revisão estáveis, evidências resolvidas, releitura estrutural, `write_applied=false`, `staging_status=not_staged` e `passability_verified=false`.
- Execução: `LD_LIBRARY_PATH="$HOME/.local/lib" SGD_MAKER_LCF2XML="$HOME/.local/bin/lcf2xml" python3 scripts/smoke_mcp_qa_fixture.py --project "$HOME/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"` — passou. O handshake negociou MCP `2025-06-18` e anunciou 14 ferramentas. `project_inspect` retornou projeto `sha256:412d45d8f5c15456e6984c68d5b2c88c52d55ded261585fbec42f0fd1b03f152`, revisão `sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f7461717f48fa5` e snapshot consistente. `event_read` confirmou `Inti` (mapa 1, evento 9).
- A proposta de smoke foi válida, com referências de evidência resolvidas. O preview planejou `event.npc.create_from_template`, novo evento 12 em (0,0), e retornou `readback_status=structural_pass`, `write_applied=false`, `staging_status=not_staged` e `passability_verified=false`. (0,0) foi selecionada por estar desocupada dentro das dimensões; não foi declarada caminhável.
- O SHA-256 de `Map0001.lmu` antes e depois ficou `e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`, e uma segunda inspeção retornou a mesma revisão. Nenhum arquivo da fixture ou projeto do usuário foi escrito.
- O smoke foi executado por um cliente JSON-RPC independente, não pela conversa Codex Desktop; portanto, não altera o status de homologação de cliente. Fixture no editor/Test Play, escrita LCF em arquivo, apply e undo seguem pendentes.
- **Verificações locais:** smoke MCP da fixture, 3 testes Python, `bash -n scripts/configure-agent-project.sh` e `git diff --check` — passaram. Não houve mudança em código Rust nesta atualização.
- **CI remota:** GitHub Actions [Rust CI #47](https://github.com/fagworio/sgd-maker/actions/runs/48923353305) passou para `1ec3f8b428bdd3f812ff33a86228c2ecab40911c` no evento `push`.
