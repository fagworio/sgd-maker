# sgd-maker

Base para desenvolver ferramentas que trabalhem com projetos do RPG Maker 2003 e investiguem a geração de jogos para Mega Drive. A arquitetura inicial e a ordem de desenvolvimento estão em [roadmap](docs/ROADMAP_RM2K3_AI_STUDIO.md); o estado e as evidências da implementação ficam no [DEVLOG](docs/DEVLOG.md).

## Ambiente inicial

- RPG Maker 2003 da Steam, instalado localmente. O caminho pode variar conforme a biblioteca Steam usada.
- Rust estável, instalado pelo [rustup](https://rustup.rs/). O arquivo `rust-toolchain.toml` seleciona `stable` com `rustfmt` e `clippy`.
- CMake, compilador C++17, `pkg-config`, ICU e Expat para compilar a [liblcf](https://github.com/EasyRPG/liblcf), que lê e grava formatos do RPG Maker 2000/2003.

Ferramentas como SGDK, Docker, rpgsync, EasyRPG Player e ferramentas de arte não fazem parte deste setup inicial; serão avaliadas quando definirmos os primeiros fluxos de desenvolvimento.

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

## Leitura por agentes — R05

O workspace também oferece `sgd-maker-project-core`, reutilizado pelo MCP e pela bridge. Ele não grava nos projetos. Cada sessão é vinculada a uma única pasta de projeto informada explicitamente no startup. A revisão SHA-256 cobre `RPG_RT.ldb`, `RPG_RT.lmt`, `RPG_RT.ini`, `RPG_RT.exe` e `Map*.lmu` presentes na raiz; assets gráficos/sonoros não entram nesse manifesto. Se um arquivo coberto mudar, a sessão recusa novas leituras e precisa ser iniciada outra vez.

O servidor MCP usa stdio e publica somente as ferramentas implementadas:

- `project_inspect`, `map_list`, `map_read`, `event_read`
- `actor_list`, `actor_read`, `switch_list`, `variable_list`, `asset_list`
- `lcf_audit`, `project_validate`

Contratos MCP estão na versão `1.0`. Listas aceitam páginas de 1 a 100 registros; cada resposta tem limite de 256 KiB e as chamadas têm timeout. `asset_list` expõe referências sem abrir os bytes dos recursos. Não há ferramenta para escrever, executar shell ou escolher outro projeto depois que a sessão começou.

Compile e inicie o servidor para uma pasta explicitamente autorizada:

```sh
cargo build --release -p sgd-maker-mcp
/caminho/do/sgd-maker/target/release/sgd-maker-mcp --project "/caminho/do/projeto RPG Maker"
```

No Codex CLI, a configuração oficial adiciona um servidor MCP stdio ao host Codex. Use caminho absoluto para o binário e para o projeto autorizado:

```sh
codex mcp add sgd-maker -- /caminho/do/sgd-maker/target/release/sgd-maker-mcp --project "/caminho/do/projeto RPG Maker"
codex mcp list
```

A configuração é salva pelo Codex em sua configuração local, não no repositório. Para remover essa conexão: `codex mcp remove sgd-maker`. Veja a [documentação MCP do Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) e o [SDK Rust oficial de MCP](https://github.com/modelcontextprotocol/rust-sdk).

## Bridge loopback autenticada — R05-C

O executável `sgd-maker-bridge` serve a mesma Project Core por endpoints GET em `/v1/project`, `/v1/maps`, `/v1/actors`, `/v1/switches`, `/v1/variables`, `/v1/assets`, `/v1/lcf_audit` e `/v1/validate`, além de leituras individuais de mapa/evento/ator. Ele exige `SGD_MAKER_BRIDGE_TOKEN` com 32 bytes aleatórios em hexadecimal e recusa bind fora de loopback. O token não deve ser colocado em argumentos ou logs.

Exemplo local (o valor é gerado em memória pelo shell):

```sh
SGD_MAKER_BRIDGE_TOKEN="$(openssl rand -hex 32)" cargo run --release -p sgd-maker-bridge -- \
  --project "/caminho/do/projeto RPG Maker" --bind 127.0.0.1:43820
```

Envie chamadas com `Authorization: Bearer "$SGD_MAKER_BRIDGE_TOKEN"`. A bridge é um serviço local read-only; não carrega plugin no editor e não altera a instalação Steam.

## Integração Hermes — R06-B

Hermes Agent pode iniciar o mesmo servidor MCP por stdio. O comando registra a lista de ferramentas localmente no perfil ativo; `--` separa o executável e os argumentos do Hermes:

```sh
hermes mcp add sgd-maker -- /caminho/do/sgd-maker/target/release/sgd-maker-mcp --project "/caminho/do/projeto RPG Maker"
hermes mcp test sgd-maker
hermes chat --oneshot --toolsets mcp-sgd-maker --query "Analise o projeto com as ferramentas MCP autorizadas."
```

A homologação é independente da do Codex. O Hermes local descobriu as 11 ferramentas e uma consulta real usou `project_inspect`, `map_read` e `event_read` no Sample da Steam. O cliente foi limitado ao toolset MCP durante essa análise.

## OpenAI Responses API — R06-C pendente

A Responses API aceita o tipo de ferramenta MCP. Para um servidor local, a integração oficial é o Secure MCP Tunnel com `tunnel_id`; ele mantém o MCP fora da internet pública. A configuração ainda não está homologada neste ambiente: `OPENAI_API_KEY`, `CONTROL_PLANE_API_KEY` e `CONTROL_PLANE_TUNNEL_ID` não estavam disponíveis, e `tunnel-client` não está instalado. Nenhuma chamada de API foi simulada ou declarada funcional. Quando o acesso estiver provisionado por um mecanismo local de segredos, a integração poderá usar o servidor MCP existente e exigir aprovação das ferramentas na primeira validação. Consulte a [Responses API MCP](https://developers.openai.com/api/docs/guides/tools-connectors-mcp) e [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels).
