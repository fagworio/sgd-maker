# SGD Maker — RM2K3 AI Studio

**Roadmap técnico proposto — 2026-12-11**

**Repositório:** https://github.com/fagworio/sgd-maker

**Baseline histórica do roadmap:** `main@0a949d057feb1e60c1bbb1febc97b05271b255cf` (`chore: bootstrap project setup`). A evolução de integrações nativas parte de `main@a822370` (`feat: add scoped read-only MCP and loopback bridge`); decisões atuais estão registradas no [ADR 0004](adr/0004-native-desktop-integrations.md).

## 1. Objetivo e baseline

Construir uma extensão de autoria assistida por IA para o RPG Maker 2003 original da Steam, executado no Ubuntu via ambiente de compatibilidade Windows. O usuário continua a editar, salvar e testar no RPG Maker; a extensão acrescenta assistência contextual, propostas de alterações, geração de recursos e validação. O segundo produto, RM2K3 MD Compiler, consumirá o mesmo projeto salvo e o modelo semântico comum para gerar ROMs Mega Drive. O exportador não é requisito para liberar o primeiro plugin.

### Estado inicial

- Confirmado no GitHub: `main` aponta para o commit inicial citado; contém somente `README.md`, `.gitignore`, `rust-toolchain.toml`. Não há workspace Cargo nem implementação de plugin, backend, compilador ou testes.
- Confirmado no repositório: toolchain `stable` (perfil `minimal`, componentes `rustfmt` e `clippy`); README documenta liblcf 0.8.1 instalada no prefixo local do usuário com `LIBLCF_WITH_INI=OFF`, dependências C++17, ICU e Expat.
- Informado pelo usuário, ainda sem reexecução independente: RPG Maker 2003 Steam instalado; Rust 1.100.1, rustfmt, Clippy, liblcf 0.8.1, `lcf2xml`, `lcfstrings` disponíveis no Ubuntu. O checkout local foi informado; o caminho pessoal foi omitido deste documento.
- SGDK, Docker, EasyRPG Player, rpgsync e ferramentas de arte não fazem parte do bootstrap documentado. Instalar somente quando uma evolução exigir.
- O commit já está publicado. Metadados do conector GitHub indicam `push: true`, mas nenhum teste de escrita foi executado. O checkout local não foi acessado neste trabalho.

Referências: [commit](https://github.com/fagworio/sgd-maker/commit/0a949d057feb1e60c1bbb1febc97b05271b255cf), [README](https://github.com/fagworio/sgd-maker/blob/0a949d057feb1e60c1bbb1febc97b05271b255cf/README.md), [toolchain](https://github.com/fagworio/sgd-maker/blob/0a949d057feb1e60c1bbb1febc97b05271b255cf/rust-toolchain.toml).

## 2. Princípios obrigatórios

1. RPG Maker 2003 é o editor principal e o formato LCF é a fonte de verdade do conteúdo (`RPG_RT.ldb`, `RPG_RT.lmt`, `MapXXXX.lmu`, `RPG_RT.ini` e recursos). JSON, XML, índices e memória são derivados ou auxiliares; nunca substituem o projeto original.
2. O core Rust roda nativamente no Ubuntu. Uma extensão Windows mínima comunica-se com o core, por IPC local autenticado; ela não contém credenciais, parser duplicado nem regras de domínio. ABI, arquitetura e mecanismo de extensão serão determinados por evidência.
3. Nenhuma escrita livre em binários, execução arbitrária de shell, acesso a arquivos fora do projeto ou comando com privilégios pela IA. Ferramentas tipadas geram propostas, não alterações diretas. O próprio agente não aprova a proposta que gerou.
4. Preservar IDs, referências, páginas e comandos de eventos, codificação de texto, dados desconhecidos e recursos não alterados. Não prometer preservação de campos desconhecidos pela liblcf sem teste; se não houver garantia de round-trip para a versão ou recurso, bloquear escrita e informar motivo.
5. Antes de gravar: validar proposta, revisão base e escopo; apresentar diff; obter aprovação humana vinculada ao hash da proposta; assegurar edição externa exclusiva; gravar em staging; validar releitura; manter backup e journal de recuperação; publicar com recuperação de falhas. Renomear um arquivo pode ser atômico; um conjunto de arquivos exige protocolo de recuperação, não mera alegação de atomicidade global.
6. Enquanto o editor mantém dados em memória, leitura usa snapshot salvo (rotulado como tal); escrita externa somente com editor fechado e verificado, até existir um contrato comprovado de save/reload/lock. Um simples lock do backend não impede o editor original de salvar.
7. Não distribuir executáveis proprietários, patch de terceiros sem autorização, RTP oficial ou assets sem licença. Resolver RTP instalado localmente; registrar licença/proveniência; usar fixtures e assets próprios/autorizados. Não assumir que a licença do RTP permite ROMs em outra engine.
8. Não acoplar IA à execução do jogo; jogos continuam funcionando sem agente, internet ou plugin. Não tornar o compilador Mega Drive dependente de OpenAI, Codex ou Hermes.
9. Compatibilidade deve ser explícita por versão, formato, recurso e teste: `SUPPORTED`, `ADAPTED`, `UNSUPPORTED`, `UNKNOWN`. Não silenciar incompatibilidades.
10. Repositório público: nunca versionar `.env`, tokens, cookies, chaves, dados do usuário, snapshots privados, ROMs/recursos proprietários nem executáveis do RPG Maker.

## 3. Arquitetura pretendida

```text
Codex Desktop (conversa + Agent Plugin)   Hermes Desktop (conversa + painel SDK)
                 \                         /
                  `---- MCP stdio, projeto selecionado explicitamente
                              |
                     Project Core Rust (Linux)
                       |-- inspeção/auditoria semântica
                       |-- propostas tipadas e revisão
                       |-- validação e, após R03/R04, escrita aprovada
                       `-- Bridge loopback autenticada (cliente HTTP local)
                              |
                     Projeto LCF salvo
                       |-- RPG Maker 2003 original (Steam / Proton)
                       |-- EasyRPG quando homologado
                       `-- exportador independente (futuro): Rust -> SGDK/C -> ROM .bin
```

### Estrutura inicial mínima (evolutiva, não criar todos os módulos vazios)

```text
sgd-maker/
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  crates/
    cli/                 # sgd-maker doctor, inspect e validate
    project-core/        # tipos de domínio, regras, revisão e comandos
    lcf-bridge/          # adaptador de leitura/escrita
  fixtures/              # projetos de teste próprios e versionáveis
  docs/
    ROADMAP_RM2K3_AI_STUDIO.md
    DEVLOG.md
    compatibility/
  scripts/               # apenas automações comprovadas
  AGENTS.md
```

Adicionar `bridge`, `mcp-server`, `asset-pipeline`, `integrations/codex-plugin`, `integrations/hermes-desktop`, `apps/editor-plugin` e `runtime/megadrive` quando as respectivas evoluções forem iniciadas. Preferir biblioteca e API de domínio únicas; não replicar regras na superfície do agente, no plugin e no MCP. Não criar outra aplicação de chat/desktop: Codex Desktop e Hermes Desktop são as interfaces de conversa. Plugins só preparam contexto e propostas usando as APIs documentadas. O plugin do editor RPG Maker permanece independente e exige ABI real. SQLite apenas se necessário para histórico/sessões, não para substituir LCF.

## 4. Fase A — Fundação e integração do editor

### R00 — Verificar ambiente e baseline | P0 | próxima etapa
**Dependências:** nenhuma. **Estado:** bootstrap informado e commit confirmado; homologação pendente.

- Verificar `git status --short`, `git rev-parse HEAD`, `git ls-remote origin refs/heads/main`; não fazer reset, force push ou sobrescrever trabalho local.
- Registrar saída de `rustc -Vv`, `cargo -V`, `rustfmt --version`, `cargo clippy --version`, `command -v lcf2xml lcfstrings`, `lcf2xml --help`, `lcfstrings --help`, `pkg-config --modversion liblcf` (se o nome/instalação permitir; registrar diagnóstico de prefixo), sistema, versão e arquitetura dos executáveis Windows e Proton/Wine selecionado.
- Abrir RPG Maker original; criar, salvar, reabrir e executar um projeto de teste. Preservar instalação original e registrar versões/hashes dos executáveis e localização de projeto/prefixo sem caminhos sensíveis em logs públicos.
- Criar `AGENTS.md`, `docs/DEVLOG.md`, este roadmap, `.gitignore` para credenciais, outputs e projetos privados. Workspace Cargo mínimo com `cli`, lockfile e comando `doctor` que relata dependências reais, sem declarar instalação ausente se apenas PATH estiver errado. Registrar versão observada; decidir pin da toolchain por ADR em vez de alterar `stable` silenciosamente.
- CI Linux mínima para `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, após o workspace existir.

**Gate:** projeto original abre, salva, reabre e executa; CLI compila e `doctor` retorna diagnóstico verdadeiro; comandos e resultados registrados. Se editor ainda não funcionar, separar tarefas bloqueadas das que podem avançar.

### R01 — Fixture de referência e leitura LCF | P0 | depende de R00 (ambiente de leitura)
- Reutilizar a fixture existente documentada em `docs/QA_FIXTURE_R01.md`; não criar outra fixture de referência. Usar um clone operacional descartável para o RPG Maker/Test Play e preservar a fixture-base, a raiz transacional R03 e o projeto original.
- Extrair LDB/LMT/LMU usando `lcf2xml` conforme CLI observada, sem escrever no original. Inspecionar também `RPG_RT.ini` e as referências a recursos. Tratar XML e codificação corretamente; capturar erros e códigos de saída.
- CLI `sgd-maker inspect <project> --json` retorna versão detectada, mapas, atores, eventos, referências e diagnósticos com IDs. Paths com espaço, UTF-8 e case-insensitive lookup quando exigido pelo RPG Maker.

**Gate:** contagens/IDs/textos conferidos no editor; hashes da fixture-base e do projeto original permanecem iguais; arquivos ausentes, corrompidos e encoding inválido têm diagnóstico explícito; fixture de teste reproduzível.

**Estado em 2026-12-13: PASS para o escopo R01-QA-FINAL.** No clone operacional existente e descartável, o fluxo nativo de `EV0002` em Brian's House levou ao World Map sem alterar o evento `Auto Process`; Test Play confirmou os valores 0, 1 e 2, inclusive mensagens e transferências de retorno. Uma matriz de quatro movimentos registra terreno livre, bloqueio por evento, página condicional de ALEX e parede, sem alegar análise integral. O Battle Test `Grassland 1` foi concluído com vitória sob Wine 10.0 do sistema, usando o executável instalado pela Steam; dois comandos normais Attack foram selecionados, sem habilidades, e Brian terminou com HP 482 e MP 43. A mesma aba `Troops` ainda reproduz violação de acesso sob Proton Experimental 11.0-100; a diferença de runtime foi reproduzida, mas sua causa interna permanece desconhecida. O postflight confirmou fixture-base 47/47, clone 47/47, raiz R03 48/48 e projeto original 7/7 iguais aos manifestos, sem extras, ausentes, divergências ou symlinks. O resultado completo, capturas externas e limites estão em [QA_FIXTURE_R01.md](QA_FIXTURE_R01.md). Xephyr pode mover foco/ponteiro do desktop host e não é isolamento absoluto. A diferença do F9 entre ALEX e World Map também não foi isolada; a rota nativa de `EV0002` evitou depender dela para verificar as páginas.

Os scripts `scripts/start-qa-desktop.sh` e `scripts/stop-qa-desktop.sh` preparam e encerram o display QA sem reconfigurar GNOME/Wayland; o encerramento recusa janelas abertas. Xephyr é uma janela aninhada e sua ativação também pode mover foco/ponteiro do display principal, então isolamento absoluto de entrada ainda não está homologado. Capturas e manifestos ficam fora do Git. Consulte [QA_FIXTURE_R01.md](QA_FIXTURE_R01.md) e o [DEVLOG](DEVLOG.md) para condições, coordenadas, hashes e limitações.
### R02 — Spike real do plugin de editor | P0 | pode avançar em paralelo a R01
- Investigar Maniacs Patch e suas condições. Changelog de 28/10/2024 confirma mecanismo de plugins do editor, não comprova ABI, inserção de menus ou refresh. Registrar versões e bitness de `rpg2003.exe` separadamente de `RPG_RT.exe`; não inferir bitness do editor pela mudança do runtime para 64 bits.
- Em cópia isolada da instalação/prefixo, avaliar documentação, exemplos, pontos de entrada, carregamento/descarregamento, seleção de projeto/mapa/evento, callbacks de save/reload e regras de distribuição. Não iniciar engenharia reversa profunda sem necessidade e autorização compatível com a licença.
- Compilar extensão mínima para ABI verificada (MinGW ou Rust target adequado somente se exigido); executar sob Proton/Wine; abrir uma janela ou comando real e obter projeto selecionado se possível. Registrar logs, screenshots, falhas e comportamento ao fechar/reabrir.
- ADR: **A** extensão suportada que abre painel/janela do AI Studio; **B** launcher/companion externo que usa projeto selecionado explicitamente se A não estiver disponível. Caso B, manter a integração interna como `BLOCKED`, não chamá-la de plugin integrado concluído. Não modificar executável original por padrão.

**Gate:** prova executada do carregamento e ação mínima com versão/ABI documentadas; ou bloqueio reproduzível e fallback aprovado. Um mockup não vale como integração.

### R03 — Adaptador LCF de produção e round-trip | P0 | a operação textual limitada foi homologada; expansão permanece condicionada aos gates
- Comparar abordagem CLI/XML e liblcf via wrapper C de ABI estável sobre C++17; implementar a mínima necessária. Não expor STL, exceções C++ ou ponteiros sem ownership definido ao Rust. Verificar erros, alocação e liblcf 0.8.1.
- Modelo tipado com IDs, mapa, eventos/páginas/condições, comandos, banco de dados e referências; manter representação fiel da origem e tratar campos não reconhecidos.
- Round-trip em cópia: ler, escrever sem mudança e comparar semântica, todos os campos preserváveis, encoding, referências, comandos/bytes desconhecidos onde aplicável. Comparar bytes quando viável; diferença de serialização não é necessariamente perda. Manter original intacto; bloquear caminhos não homologados.

**Gate:** fixture reabre no RPG Maker sem perda e executa comportamento esperado. Fixtures negativas incluem arquivo truncado, versão não suportada, comando/field desconhecido e texto não representável. Nenhuma exceção cruza ABI.

Para a primeira alteração de diálogo, o gate foi separado em duas evidências relacionadas: **integridade textual LCF** (operação única, revisão/hash vinculados, auditoria estrutural e releitura liblcf) e **comportamento no editor** (abrir, salvar, reabrir e executar Test Play para confirmar a fala). Passabilidade de tiles é necessária para alegar movimento/rota e pode impedir alcançar um NPC durante Test Play; ela não é inferida pela validação estrutural nem pelo preview. A separação não remove o Test Play da homologação funcional.

**Evidência experimental anterior (2026-12-11; clonagem revogada em 2026-12-12):** o Project Core transforma uma linha `ShowMessage_2` em buffer LMU. O readback compara inventário/hashes de chunks e containers fora do comando/arrays reconstruídos; testes cobrem Windows-1252, Shift_JIS, bytes desconhecidos e readback liblcf. A implementação de clonagem de NPC descrita nos registros anteriores foi removida após auditoria constatar que copiava condições, comandos e comportamento não declarados na proposta. O MCP aceita apenas substituição de uma linha existente.

**Atualização em 2026-12-12:** a operação `event.message_line.replace` para Inti (mapa 1, evento 9, comando 20110) completou H01–H07 em cópias descartáveis, incluindo confirmação humana, apply/readback, Test Play, Undo e segundo Test Play. Isso homologa somente a operação e os bytes testados; escrita em projetos reais, outras operações, NPCs novos e round-trip amplo continuam bloqueados. A separação entre integridade textual e passabilidade não remove o Test Play exigido para a alteração de diálogo. A homologação geral R01 prossegue em paralelo.

### R04 — Edição transacional de eventos | P0 | diálogo homologado; NPC criado do zero habilitado no código, homologação real pendente
- Comandos mínimos: criar evento e página de diálogo, editar texto, posição e referência a CharSet já existente. Identificar evento por ID estável; alocar IDs sem colisão. Validar posição, mapa, referências e condições.
- Pipeline `snapshot -> propose -> validate -> diff -> approve -> apply -> readback -> undo`. Aprovação humana vinculada à revisão/hash, idempotência, cópia staging, backup e journal. Projetos fechados na escrita até integração de lifecycle comprovada. Hashes antes/depois; rejeitar mudanças concorrentes ou paths externos/symlinks escapando da raiz.
- CLI de prova sem IA: `sgd-maker plan`, `diff`, `apply`, `undo` (nomes propostos).

**Gate:** criar NPC e diálogo, abrir no editor e executar; desfazer e recuperar original. Negativos: aprovação ausente, hash antigo, ID duplicado, mapa inexistente, projeto aberto/estado não verificável, falha de escrita/queda simulada, repetição de apply e tentativa fora da raiz. Nenhum arquivo não afetado é alterado.

O contrato v1 e o planejador em memória estão em `changeset-v1.schema.json` e `project-core::change_set`. `change_set_preview` valida proposta/ChangeSet e retorna hashes/diff com `write_applied=false`. Com `--staging-root`, o MCP oferece apenas staging; recovery não aparece no catálogo. Recovery, approval, apply e undo só aparecem no processo dedicado com `--write-root` igual à raiz autorizada e marcador de cópia descartável; a configuração normal `sgd-maker` permanece read-only. No modo manual padrão, cada chamada de recovery/approval/apply/undo exige confirmação humana separada no Codex (`approval_mode="prompt"`); a exceção `QA_AUTOMATIC` só vale na conexão QA e nas cópias descartáveis descritas no ADR 0011. Hints MCP sozinhos não autorizam. Apply requer RPG Maker/Test Play fechados, faz backup externo, journal, substituição atômica de um LMU e readback. Undo compara a revisão completa e o hash do alvo, recusando alterações externas. A capacidade continua experimental e limitada; não libera projetos reais nem substitui releitura liblcf, auditoria e Test Play.

**R04-HARDEN — PASS na fronteira transacional em 2026-12-13; sem ampliar escrita:** recibo de approval v1.1 e `confirmation_context` vinculam conexão MCP, raiz canônica, nome/ID/revisão do projeto, transação, operação, arquivo e hashes. Approval usa arquivo temporário sincronizado e criação atômica sem sobrescrita; retry explicitamente confirmado reconcilia recibo existente com journal ausente. Apply/undo reportam estados indeterminados após journal ou substituição; falha/timeout de worker impede replay e orienta recovery direcionado. Recovery exige contexto completo e marcador de cópia descartável; sem `--write-root`, recusa antes de acessar a raiz. Testes em subprocessos descartáveis encerram workers em oito pontos: antes do commit do recibo, depois do recibo, durante o journal, após approval completa e antes da resposta, apply antes/depois do rename e undo antes/depois da restauração. O recovery do apply/Undo interrompido passa pelo dispatcher MCP em processo separado e preserva bytes/inode ao reconciliar journal por hash/revisão. Um teste separado mata recovery após reconciliar e antes da resposta. Os checkpoints estão ausentes do build normal. A confirmação humana individual continua obrigatória; nenhum projeto real recebeu approval/apply/undo nesta hardening.

**Limite vigente de operação (histórico até 2026-12-13):** `event.npc.create` estava restrito a preview. A atualização de 2026-12-14 para R07-B02 estendeu a allowlist do MCP e do Transaction Store a essa operação tipada em staging/approval/apply/undo/recovery, sem alterar o MCP normal read-only. A nova variante continua experimental: o ciclo real em cópia QA, readback no editor e Test Play ainda não passaram.

**Verificações R04-HARDEN:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (153 aprovados, 1 ignorado), `cargo build --workspace`, `PYTHONDONTWRITEBYTECODE=1 python3 scripts/test_qa_lcf_semantics.py` (3 testes) e `git diff --check` passaram. O smoke MCP release read-only foi repetido no clone R01 e registrado em `docs/DEVLOG.md` e `docs/ROADMAP_R07_PASSABILITY.md`. A capacidade experimental permanece restrita a uma substituição de linha em cópia descartável; estes testes não homologam novas operações nem liberam projetos reais.

**Reteste de worker em CI:** a CI #105 revelou `ETXTBSY` ao iniciar o binário copiado do teste. O caso anterior apagava o executável e não representava uma troca atômica de release. No Linux, workers agora usam `/proc/self/exe` sempre, preservando o código mapeado mesmo quando o caminho original passa a apontar para outra versão. O teste substitui atomicamente o caminho por um script sentinela, exige que o processo filho/grandchild ainda executem a imagem antiga e faz retry curto somente para `ExecutableFileBusy` transitório. Esse teste passou localmente cinco vezes; a CI #106 (Rust CI) aprovou o commit `b3606605d608e9ccdfddc54876f297a762692359`, confirmando a correção.

Recibos legados de approval v1.0 não têm vínculo suficiente com conexão, raiz e nome do projeto para migração confiável; operações mutáveis os recusam. O recibo R03 local foi conferido somente em leitura e permanece v1.0 com journal `undone`, sem alteração.

## 5. Fase B — IA e produto integrado

### Sequência R04-HARDEN → R07-B01/B02 — atualização 2026-12-14

- **R04-HARDEN:** segue aprovada na fronteira de código; confirmação individual, identidade completa do alvo, reconciliação determinística e proibição de replay permanecem obrigatórias.
- **R07-B01:** o planejador/preview em memória foi consultado por MCP local read-only na cópia QA R03. O mapa 1 `Basement` recebeu proposta de evento ID 12 em `(12,4)`, gráfico existente `People2` índice 7, trigger de ação e saudação `Ola, viajante! Quer ver minhas mercadorias?`. A origem `(11,4)` foi lida do destino do evento de teleporte 18 na Brian’s House; a ferramenta retornou ocupação, entrada e acesso adjacente como `PASSABLE`, interação por `(12,5)`, com os 11 eventos anteriores preservados. O draft validou; o preview teve `write_applied=false` e `staging_status=not_staged`.
- **Codificação:** acentos foram recusados porque o MCP não comprovou encoding efetivo em `RPG_RT.ini`. A fala ASCII é apenas um draft seguro para preview e segue sujeita à revisão do usuário.
- **R07-B02:** a fronteira MCP e o Transaction Store agora permitem a operação `event.npc.create` tipada. Testes sintéticos verificam staging, approval vinculada, apply/undo por hashes e rejeição de operações desconhecidas. Nenhuma transação real foi staged/aprovada/aplicada nesta atualização.
- **Gates seguintes:** a conexão MCP do Codex nesta conversa segue `Transport closed` e schema antigo; validar pelo Codex Desktop atualizado com a conexão `sgd-maker-r03-qa`, revisar a saudação, fazer staging, solicitar a confirmação humana individual para approval e apply, fechar o editor, então verificar o NPC no RPG Maker/Test Play, executar undo com nova confirmação e validar a restauração. A escrita continua restrita ao clone descartável.

### R05 — Project Core, MCP e Bridge somente leitura | P0 | depende de R01; independente de R02 e da escrita R03

R05 é uma trilha somente leitura. O gate de round-trip e escrita de R03 continua obrigatório para qualquer mutação LCF, mas não bloqueia as ferramentas de leitura. A integração interna com o editor continua sujeita ao gate R02; MCP/Bridge não a substituem.

- **R05-A — Project Core:** extrair inspect/auditoria para uma biblioteca Rust reutilizável; preservar os três comandos CLI; versionar contratos JSON; gerar ID/revisão por hashes dos arquivos LCF/INI/runtime e rejeitar snapshots que mudem durante a leitura. Manter um parser semântico e as regras de domínio compartilhados. Diagnósticos de IDs ausentes/duplicados são erros; o QA semântico só aprova status `ok`, sem diagnósticos, divergências ou mudança de hash.
- **R05-B — MCP stdio:** publicar `project_inspect`, `map_list`, `map_read`, `event_read`, `actor_list`, `actor_read`, `switch_list`, `variable_list`, `asset_list`, `lcf_audit`, `project_validate` e `project_refresh`. Contratos `1.0`, paginação de 1–100 itens, resposta máxima de 256 KiB, timeout por ferramenta e diagnósticos estruturados. `actor_list` retorna metadados compactos; `actor_read` retorna o registro completo. A raiz é informada explicitamente ao iniciar uma sessão; argumentos não podem trocar de projeto nem fornecer caminhos arbitrários. `project_refresh` troca apenas a revisão em memória da mesma raiz após salvamento externo. Não há ferramenta de escrita em arquivos, shell, rede ou exploração de diretórios.
- **R05-C — Bridge local:** expor a mesma Project Core por API HTTP read-only, com bearer token de 256 bits recebido somente por variável de ambiente e comparação em tempo constante. Vincular apenas a IPv4/IPv6 loopback; rejeitar endereços públicos; nunca registrar o token. A API não é um plugin do editor nem prova seu ciclo save/reload.
- Usar os arquivos originais como somente leitura. O core executa apenas o conversor `lcf2xml` identificado pelo próprio programa, com argumentos fixos, cópias temporárias privadas e timeout; nenhum texto do projeto vira comando.
- Testar projeto fora do escopo, symlinks, paths relativos inválidos, escrita/ferramentas desconhecidas, alteração de mesmo tamanho durante a sessão, arquivo excessivo, resposta grande, token ausente/incorreto, timeout e bind não-loopback.

**Gate:** um cliente MCP consulta dados reais e confere com o CLI; API local recusa chamadas sem token e aceita somente loopback; hashes do projeto permanecem iguais. Esse gate comprova leitura, não edição ou integração interna com o editor.

### R06-A — Codex via MCP | P0 | depende de R05-B
- Verificar CLI/host Codex, versão e login local. Configurar o MCP stdio pela interface oficial e executar uma análise contextual real, em sandbox read-only.
- Conferir chamadas MCP e respostas estruturadas; usar os dados retornados como evidência da análise e não inferir conteúdo não consultado.
- O CLI Codex e a interface desktop são provas separadas; a homologação desktop requer descoberta do plugin e chamada MCP real pela própria interface.

### R06-B — Hermes | P0 | depende de R06-A e R05-B
- Identificar binário, versão, perfil ativo, protocolo MCP disponível e credencial realmente utilizável. Integrar de modo independente e fazer uma consulta real antes de declarar homologação.
- **Hermes CLI/MCP — PASS:** o perfil atual descobriu 13 ferramentas e uma consulta real chamou `project_inspect` e `map_read` no projeto `SegaMegaDriveMaker`, retornando a revisão selecionada, `snapshot_consistent=true` e `MAP0001` com 100×100 tiles. Isso não homologa Hermes Desktop.

### R06-C — OpenAI API | P0 | depende de R06-A e R05-B
- Verificar disponibilidade da credencial da API sem ler, imprimir ou armazenar seu valor. Implementar adaptador independente apenas para protocolo/capacidades disponíveis; executar consulta real. Assinatura ChatGPT/Codex não é evidência de chave da API.

**Gate R06:** registrar cada cliente como `PASS`, `BLOCKED` ou `NOT_RUN` por evidência independente. Não apresentar integração simulada como funcional. Nenhum adaptador solicita escrita ao core.

### R06-D — Integrações nativas Codex Desktop e Hermes Desktop | P0 | depende de R05-B e do contrato MCP
- Não construir uma aplicação de chat/desktop independente. Codex usa um Agent Plugin portátil, marketplace local do repositório e o MCP stdio autorizado em configuração local. Hermes usa o SDK nativo de desktop da versão instalada para um painel que prepara prompts na conversa ativa.
- A seleção de projeto é explícita no startup (`--project`) via `scripts/configure-agent-project.sh`; mudar a pasta exige selecionar novamente a raiz no cliente. O agente não recebe uma ferramenta para passar caminho ou trocar projeto.
- Após salvar externamente, o painel prepara uma chamada `project_refresh`. O core captura e valida uma revisão estável para a mesma raiz, substitui o contexto em memória e retorna a revisão; não altera arquivos do projeto.
- Propostas de NPC, personagem e evento seguem schema JSON `1.0`, vinculam evidências a `project_id` e `project_revision`, e permanecem drafts sujeitos a revisão humana. Nenhuma proposta é aplicada em LCF.
- **Codex Desktop — PASS (resultado da conversa reportado pelo usuário).** A conversa retornou `project_inspect` e `map_list` com os dados do projeto selecionado. **Hermes Desktop — conexão visível:** a captura enviada pelo usuário mostra `Sgd Maker` conectado em Connections. Ainda não há evidência de que o painel `SGD Maker AI Studio` foi carregado nem de chamadas MCP pela conversa Desktop; esses critérios seguem **NOT_RUN**. Por decisão do usuário, Codex é o cliente-base nesta fase e Hermes será atualizado nas próximas evoluções; a homologação Hermes não bloqueia entregas exclusivas do Codex. O gate de compatibilidade Hermes permanece aberto.

**Estado desta evolução:** pacotes locais implementados; Codex Desktop consultou o projeto por MCP segundo a resposta recebida; a conexão `Sgd Maker` está visível no Hermes Desktop, mas o painel SDK e uma chamada na conversa ainda precisam de validação independente. Instalação CLI, build, conexão visível e logs isolados não substituem a chamada real de cada superfície. O trabalho read-only pode avançar com Codex enquanto Hermes acompanha em uma evolução posterior.

### R07-PASSABILITY — análise read-only de movimento e rota | P0 | depende de R05-A/R05-B; não depende da homologação de escrita R03

A análise de movimento é uma faixa separada da autoria de NPC descrita abaixo. O detalhe de fases, contratos e limites está em [ROADMAP_R07_PASSABILITY.md](ROADMAP_R07_PASSABILITY.md).

- O Project Core agora captura dimensões, chipset, camadas e máscaras do ChipSet num snapshot interno, sem ampliar os arrays das APIs existentes. `map_passability` aceita um passo cardinal ou busca limitada de rota no mesmo mapa.
- Condições de página usam somente switches/variáveis explicitamente fornecidos Condições de item/ator/timer, movimento dinâmico, eventos autônomos com efeitos não neutros, chipset padrão não resolvido, layers/máscaras incompletas e casos de loop não modelados também resultam em `UNKNOWN`.
- A ferramenta é read-only, não executa o interpretador de eventos e não participa de propostas/aplicações. Ela não prova passabilidade geral nem habilita escrita.
- O smoke MCP stdio read-only no clone R01 agora repete dez amostras de movimento, uma rota inconclusiva e limites dinâmicos de eventos. Os hashes permanecem inalterados; a saída completa está resumida em [DEVLOG](DEVLOG.md) e no [roadmap R07](ROADMAP_R07_PASSABILITY.md).
- **Evidência posterior de Desktop — 2026-12-13:** depois de reiniciar a conexão, o Codex Desktop chamou `map_passability` no projeto original, com snapshot consistente e revisão rastreável; `(0,0)→(1,0)` retornou `BLOCKED` por `lower_layer_direction_block`. Isso comprova o transporte Desktop para essa consulta, mas não substitui Test Play diferencial no clone QA.

**Estado:** PASS-01 implementado; PASS-02 a PASS-06 permanecem parciais conforme a matriz de suporte em [ROADMAP_R07_PASSABILITY.md](ROADMAP_R07_PASSABILITY.md). O Codex Desktop já chamou a ferramenta no projeto original; o clone QA foi consultado por stdio e teve autotiles ID 35/33 comparados com Test Play real. A aresta ID 33→37 teve uma primeira captura inconclusiva, seguida de reteste visual independente que confirmou o mapa renderizado e o jogador avançando uma célula. Amostras posteriores confirmaram no RPG Maker e no MCP o bloqueio dos lower autotiles ID 39 e 32, a passagem de controle pelo ID 16 e a passagem/retorno sobre os IDs 43/45 no mapa 3. As amostras não homologam rotas gerais, outras prioridades ou todas as regras. Consulte as evidências em [DEVLOG](DEVLOG.md) e no [roadmap R07](ROADMAP_R07_PASSABILITY.md).

- **Amostra adicional de terreno — 2026-12-14:** no mapa 3 da cópia descartável, o Test Play confirmou Right de `(5,8)` para `(6,8)`, retorno com Left e bloqueio de Down para `(5,9)`. As consultas MCP read-only concordaram: `PASSABLE` no autotile ID 39/tile 4139/máscara 15 e `BLOCKED` no ID 22/tile 4172/máscara 0. A cópia foi restaurada ao preflight; PASS-02/06 continuam parciais. Evidências estão resumidas no [DEVLOG](DEVLOG.md) e no [roadmap R07](ROADMAP_R07_PASSABILITY.md).

### R07 — IA gera NPC, revisão e aprovação | P0 | propostas: depende de R05 e R06-A; aplicação: depende de R03/R04
- **R07-A — propostas read-only via Codex:** usar o contexto MCP e o schema JSON `1.0` para produzir drafts vinculados a `project_id` e `project_revision`, com evidências, suposições e perguntas em aberto. O draft não grava arquivos LCF nem substitui revisão humana. Codex é o primeiro adaptador; Hermes poderá ser homologado separadamente depois.
- `map_read` expõe dimensões positivas lidas do LMU convertido junto aos eventos e coordenadas existentes. `proposal_validate` aplica o schema canônico Draft 2020-12, confere `project_id` e `project_revision`, erros semânticos, existência de mapa/atores/switches/variáveis e IDs de referências de evidência, e rejeita NPC em coordenada ocupada ou fora dos limites; drafts continuam limitados a 64 KiB. `record_references` só confirma `all_resolved` para entradas válidas com IDs resolvidos, diferencia referências comprovadamente ausentes (`some_unresolved`) e evidência malformada ou diagnósticos truncados (`not_verified`). As frases de observação ainda não são verificadas. `proposal_validate` inclui diagnóstico read-only de passabilidade em escopo consultivo, sem alterar `data.valid`; nenhum draft é aplicado.
- A implementação read-only de passabilidade está registrada em R07-PASSABILITY acima. O diagnóstico de `proposal_validate` não é gate estrutural de autoria; casos `UNKNOWN` continuam explícitos. A criação permanece limitada aos perfis NPC tipados e aos gates transacionais/funcionais já registrados.
- **R07-B — autoria NPC:** B01–B03 foram homologados em cópia descartável para a operação limitada `event.npc.create`: criação do zero, preview, transação reversível e interação/Test Play no RPG Maker original. Isso não libera escrita em projetos reais nem generaliza para outros perfis. O primeiro NPC foi testado antes do Undo; após o Undo, a cópia restaurada foi reaberta no editor e o evento ausente foi confirmado, mas não há evidência registrada de um segundo Test Play. A codificação efetiva para acentos permanece não confirmada.
- **R07-B04A — PASS em cópia QA descartável (2026-12-15):** a transação `tx-2fe7763f59d0acafa7f96c43` foi preservada porque seu bundle não correspondia ao preview recalculado. A transação compatível `tx-910e0eab21cd2a770dd8dd8f` foi aplicada pelo MCP oficial com autorização `qa_automatic` separada, sem recibo humano. No RPG Maker 2003, a primeira fala foi exibida e a interação seguinte mostrou a fala de retorno condicionada ao switch QA 5. O Undo oficial restaurou `Map0002.lmu` a `sha256:b24ea023…6ac810e4f`, a revisão inicial `sha256:0a691095…817f48fa5` e os 36 eventos, sem o evento 20. A política automática não foi habilitada na conexão normal nem em projetos reais; detalhes e limites em [ADR 0011](adr/0011-qa-automatic-disposable-mode.md) e [DEVLOG](DEVLOG.md).
- **R07-B04B — escolhas e ramificações — PASS limitado (2026-12-15):** Test Play no RPG Maker original confirmou as duas escolhas e o comportamento de Esc; a transação QA foi desfeita e os hashes restaurados. Rótulos nativos seguem limitados a 16 caracteres; o usuário selecionou “Conhecer cidade” para o rótulo curto. Consulte os detalhes e limites em [ROADMAP_R07_PASSABILITY.md](ROADMAP_R07_PASSABILITY.md) e [DEVLOG](DEVLOG.md).
- **R07-B04C — PASS limitado em cópia QA (2026-12-15):** o processo comprovou `add 1`, comparação `>= 2` e condição switch+variável no RPG Maker 2003 original. As ferramentas `switch_usage` e `variable_usage` identificaram switch/variável 13 sem referências nas fontes LCF convertidas; apply, quatro estados, Test Play e Undo restauraram os hashes e os 19 eventos originais. Limites, hashes e capturas constam em [ROADMAP_R07_PASSABILITY.md](ROADMAP_R07_PASSABILITY.md) e [DEVLOG](DEVLOG.md). Não libera escrita real, acentos, extensões fora do LCF nem outros comparadores/operações.
- **R07-B04D — PASS limitado em cópia QA (2026-12-15):** o Project Core passou a planejar e serializar rota cardinal nativa tipada; o Test Play do RPG Maker 2003 confirmou patrulha horizontal repetitiva do `Guardiao`, orientação, interação, colisão com o jogador, pausa e retomada. A transação `tx-aed130fdd4f79a7c0e2b0f72` foi desfeita e os hashes originais restaurados. Planejamento verifica somente passabilidade estática; comportamento de runtime continua homologado apenas para esse caso. Outros perfis, obstáculos de terreno e rotas condicionais não estão liberados. Detalhes em [ADR 0015](adr/0015-deterministic-npc-movement-routes.md), [roadmap R07](ROADMAP_R07_PASSABILITY.md) e [DEVLOG](DEVLOG.md).
- **R07-ENC — PASS limitado (2026-12-15):** o RPG Maker 2003 Steam 1.1.2.1 gravou e exibiu Windows-1252 em uma revisão QA vinculada a evidência, para uma criação de NPC com escolhas e uma linha `20110` existente. Dois ciclos de QA_AUTOMATIC foram aplicados, conferidos no editor/Test Play e desfeitos; a fixture e o projeto real ficaram iguais aos manifestos iniciais. Não generaliza para outros projetos/encodings nem homologa o perfil no Codex Desktop. Consulte [ROADMAP_R07_ENCODING.md](ROADMAP_R07_ENCODING.md), [ADR 0016](adr/0016-editor-runtime-encoding-evidence.md) e [DEVLOG](DEVLOG.md). D05 continua futuro.
- Fornecer snapshot contextual mínimo: mapa, coordenadas, IDs, diálogos, switches e recursos existentes. Separar instruções do usuário de texto do jogo (dados não confiáveis, não comandos).
- O agente retorna `ChangeSet` com revisão base, operações tipadas, justificativa, arquivos previstos. A mutação continua no fluxo transacional oficial: confirmação individual no modo normal e exceção `QA_AUTOMATIC` estritamente limitada a cópias descartáveis autorizadas.
- IA pode propor novos NPCs nos perfis tipados habilitados; comandos não suportados, texto incompatível e referências inválidas são rejeitados. Alteração geral de eventos existentes permanece limitada às operações explicitamente implementadas.

**Gate R07-A:** Codex Desktop consulta dados reais por MCP e retorna draft JSON compatível com o schema, evidências rastreáveis à revisão e perguntas quando faltarem dados. Não altera os hashes do projeto. Validar Hermes em execução independente antes de declarar compatibilidade com Hermes.

**Evidência atual:** o Agent Plugin Codex `0.1.3` foi instalado pelo marketplace local. Smoke real no Codex Desktop consultou `project_inspect` e `map_read` no `SegaMegaDriveMaker`; o mapa 1 (`MAP0001`) retornou 100×100 e nenhum evento. Um draft contextual de NPC com coordenadas zero-based dentro dos limites retornou `data.valid=true`, `write_applied=false` e `human_review_required=true`; uma cópia em x=100 retornou `data.valid=false` com `npc_position_out_of_bounds`. O smoke anterior também validou um evento conceitual; o draft contextual de personagem já havia passado. Um smoke independente `project_inspect` → `project_refresh` → `project_inspect`/`map_read` confirmou a mesma raiz e revisão, `snapshot_consistent=true` e `revision_changed=false`, sem escrita. Passabilidade continua não verificada; mudança de revisão após um save externo permanece coberta por testes com fixture descartável. **R07-A Codex Desktop — PASS para personagem, evento e NPC read-only, além do refresh sem mudança.** No Hermes Desktop, a conexão `Sgd Maker` está visível em Connections; a presença do painel `SGD Maker AI Studio` e chamadas MCP na conversa ainda não têm evidência independente.

**Acompanhamento Hermes:** os prompts locais foram atualizados para refletir a validação e as evidências já usadas no Codex. A inspeção read-only do transcript CLI mostrou que a sessão reutilizava um servidor MCP anterior à atualização: ele anunciava 12 ferramentas, `map_read` sem dimensões e não tinha `proposal_validate`. Desativar e reativar somente `sgd-maker` substituiu esse processo no gateway sem reiniciá-lo. Depois, `hermes mcp test sgd-maker` descobriu 13 ferramentas e uma nova consulta real via `hermes chat --cli` chamou `project_inspect` e `map_read`, retornando o ID/revisão selecionados, snapshot consistente e `MAP0001` com 100×100. A captura enviada pelo usuário confirma que `Sgd Maker` aparece conectado na página Connections do Hermes Desktop, mas não mostra o painel SDK nem chamadas MCP na conversa. **Hermes CLI/MCP — PASS; Hermes Desktop — conexão visível, plugin/pedido MCP NOT_RUN.** Por decisão do usuário, isso não bloqueia entregas Codex; Codex permanece a base e Hermes acompanha evoluções futuras.

**Gate R07-B04A/B/C/D — registros homologados em perfis limitados:** os perfis testados em cópias descartáveis estão descritos em [ROADMAP_R07_PASSABILITY.md](ROADMAP_R07_PASSABILITY.md). B04C e B04D foram exercitados pelo processo MCP release independente com `QA_AUTOMATIC`; isso não comprova separadamente a experiência de autoria livre pelo plugin Codex Desktop. Permanecem os limites de cada perfil e a proibição de escrever em projetos reais.

### R08 — Autoria externa e contexto dos agentes | P0 | `IN_PROGRESS`; autoria via projeto salvo depende de R05–R07; plugin contextual depende também de R02
- Codex Desktop e Hermes Desktop fornecem as conversas; não duplicar sessões, provedores ou chat em uma aplicação própria. Os plugins nativos desses agentes permanecem limitados ao contexto MCP e a propostas estruturadas.
- Plugin interno do RPG Maker: adaptar somente ABI verificada; oferecer comando `AI Studio` se o mecanismo suportar. Abrir/ativar janela apenas se APIs reais existirem. Seleção de mapa/evento só será automática se API documentada permitir; caso contrário, leitura começa pelo último salvamento explicitamente selecionado no MCP. Nunca manipular memória do editor.
- Se o editor não oferecer save/reload seguros, pedir que o usuário salve antes do `project_refresh`. A instalação deve ser reversível e não bloquear/crashar o editor.
- Teste real no Ubuntu, editor original sob Proton/Wine e bridge Linux. O funcionamento dos plugins Codex/Hermes não prova integração dentro do RPG Maker.

**Gate MVP (v0.1):** o Codex Desktop pode analisar e produzir propostas vinculadas ao projeto salvo através do MCP sem depender de R02. Aplicar e testar NPC depende de contratos/autorização R03–R04/R07 e dos gates da fixture; o plugin interno com contexto de projeto/mapa/evento selecionado continua bloqueado em R02. Não tratar MCP/bridge como integração interna do editor nem prometer suporte nativo a Windows fora do ambiente testado.

**R08.01 — inventário concluído em 2026-12-16:** o catálogo-fonte oferece 18 ferramentas normais, 19 com staging e 23 na conexão QA dedicada; os processos Desktop expostos nesta sessão estão obsoletos (16/21 e executáveis removidos). Um smoke release independente confirmou 18 ferramentas no modo normal e, após configurar o perfil local version-bound na conexão QA, 23 ferramentas e `text_encoding.source=editor_runtime_evidence` para Windows-1252 na revisão autorizada. Naquele inventário, o plugin-fonte estava em 0.3.14 e o cache observado em 0.3.13; essa observação era anterior à retomada abaixo. O projeto normal tem somente `MAP0001`, sem eventos ou landmark de cidade; localização semântica não pode ser inventada. Matriz, perfis e próximos gates estão em [ROADMAP_R08_CONTEXTUAL_AUTHORING.md](ROADMAP_R08_CONTEXTUAL_AUTHORING.md). Naquele ponto, R08.02/R08.08 ainda estavam pendentes; ver atualização da retomada abaixo.

**R08.05 — continuidade de encoding implementada e homologada (2026-12-16):** ADR 0017 define a reconstrução verificável por recibos, journal e hashes. `project_inspect` na revisão QA-base retornou Windows-1252 com evidência version-bound; a transação contextual R08 reutilizou esse perfil e o Test Play exibiu textos acentuados. Isso continua limitado à identidade/revisão QA e ao perfil de operações documentado em R07-ENC.

**R08.04/R08.06–R08.08 — retomada de 2026-12-16:** o início foi lido do LMT (`Brian's House`, mapa 2, `(10,6)`); o NPC Mercador foi criado em `(10,7)` com `Actor1`, duas opções e respostas, exibido no Test Play e desfeito. O cenário A rejeitou staging obsoleto (`project_revision_mismatch`) sem novo bundle; o cenário B recusou Undo após edição externa e preservou journal `applied`, bytes do LMU aplicado e alteração LDB. Evidências e limites em [ROADMAP_R08_CONTEXTUAL_AUTHORING.md](ROADMAP_R08_CONTEXTUAL_AUTHORING.md). A política efetiva do Codex Desktop segue `HOST_APPROVAL_UNVERIFIED`, portanto R08 permanece `PARTIAL`; QA_AUTOMATIC release não comprova a política do host.

### R09 — Memória narrativa e contexto por projeto | P1 | `IN_PROGRESS`; integração de agentes depende de R08
- Índice derivado de mapas, personagens, lore e missões; busca seletiva; memória de decisões e fatos aprovados por projeto, vinculada a IDs e revisão. Invalidar índices ao detectar alteração externa.
- Armazenar histórico local, permitir exclusão/exportação, limitar contexto e distinguir fatos do jogo de sugestões. Não misturar projetos, não enviar recursos inteiros sem autorização.

**Gate:** duas sessões reconhecem o mesmo fato aprovado; mudança/reversão do projeto invalida contexto antigo; teste de isolamento e remoção de memória.

**R09.00 — inventário independente (2026-12-16):** a busca read-only não encontrou módulo de memória narrativa. A integração com agentes continua dependente de R08 enquanto `HOST_APPROVAL_UNVERIFIED`; modelo e persistência local podem avançar como componentes desacoplados.

**R09.01 — modelo tipado, parcial (2026-12-16):** o crate `sgd-maker-narrative-memory` representa personagens, locais, facções, relacionamentos, missões, história, eventos, regras, decisões e sugestões. Os registros vinculam projeto, origem, referência, revisão, hash opcional de evidência e estado. A API de escrita aceita fatos derivados, sugestões e hipóteses; aprovação, rejeição e obsolescência ainda exigem fluxos explícitos que não foram implementados. A derivação Project Core read-only começou em R09.03 e permanece parcial.

**R09.02 — SQLite local, parcial (2026-12-16):** SQLite com biblioteca embarcada foi escolhido para não depender de pacote SQLite do sistema. O armazenamento fornece inserção, leitura, listagem filtrada/paginada, referências a registros do mesmo projeto e readback após escrita. O escopo por projeto é imposto nas consultas e referências internas. No Unix, exige pasta sem permissões de grupo/outros e restringe o arquivo a `0600`; rejeita symlink no arquivo do banco. A migração v1→v2 está coberta. Não há localização padrão, exportação/exclusão, backup gerenciado ou acesso por MCP.

**R09.03 — derivação read-only do Project Core, parcial (2026-12-16):** `derive_project_facts` usa a sessão do Project Core, valida identidade/revisão/snapshot e cruza listagens paginadas com o índice semântico. Deriva fatos de mapas, eventos e atores; textos de comandos e condições de página ficam no conteúdo tipado. Referências a switches/variáveis só são incluídas quando os IDs existem no índice da mesma revisão. Lotes com diagnósticos não podem ser persistidos. Importação é transacional e idempotente para conteúdo e referências idênticos na mesma revisão; revisões antigas conflitam e ficam preservadas até R09.06. Importação recusa lotes com fontes duplicadas e fontes históricas ambíguas, sem apagar registros existentes. No ensaio read-only da fixture QA existente, revisão `sha256:0a691095…817f48fa`, foram derivados 40 registros (3 mapas, 36 eventos, 1 ator), 152 comandos com texto, zero diagnósticos; segunda importação inseriu zero e confirmou os 40 inalterados, com persistência/reabertura em SQLite temporário. Nenhum arquivo do projeto foi escrito. Ficam fora da cobertura: quests não representadas no contrato atual, documentos narrativos autorizados, links de uso de switches/variáveis nos comandos e reconciliação após mudança externa.

**R09.04 — busca seletiva local, parcial (2026-12-16):** `ProjectMemory::search` busca texto por substring no título, conteúdo e referência de origem; também aceita tipo/estado, ID exato de entidade/referência e ID interno do registro. A consulta permanece escopada ao handle de um projeto. A paginação é cursor por ID crescente; `max_context_bytes` limita os bytes JSON exatos dos hits (máximo 32 KiB), sem truncar fatos. Cada resultado informa `current_project_revision`, `older_project_revision`, `context_revision_changed` ou `explicitly_stale`; isso é uma classificação de resposta, não atualização de estado nem prova de contradição. Consulta sem filtro de texto/tipo/ID, cursor/limite inválidos e primeiro hit maior que o orçamento são recusados. Sem FTS/ranking semântico e sem API MCP nesta etapa.

**R09.05 — consistência estrutural, parcial (2026-12-16):** `check_memory_consistency` exige um snapshot consistente e índice semântico completo do Project Core, além de registros do mesmo projeto (máximo 10.000). Confere origens LCF de mapas/eventos/atores e referências a mapas, eventos, switches, variáveis, atores, quests e registros de memória; relaciona fatos LCF de revisão anterior; detecta conteúdo divergente sob a mesma identidade de fonte/revisão e sinaliza potenciais conflitos em história/relacionamentos com título e referências iguais. Não altera registros. Os conflitos de prosa são alertas para revisão humana e não uma conclusão semântica. Não detecta todas as contradições, estados temporais incompatíveis ou mudanças de enredo; estes casos seguem pendentes para uma camada narrativa com evidência tipada.

**Validação da fatia:** 24 testes do crate passaram e um ensaio de fixture continua opt-in. Os testes cobrem persistência/reabertura, isolamento, referências, estados sem aprovação, paginação, rollback, revisão/evidência, symlink, permissões, migração, derivação, importação idempotente, busca seletiva, limites de contexto, freshness e diagnósticos de referência/conflito. O ensaio na fixture escreveu apenas em SQLite temporário, não no projeto. Isto não satisfaz o Gate R09, pendente até duas sessões, uso contextual, atualização/invalidação e reconciliação, exportação/exclusão e testes de isolamento completos. A leitura do host permanece `HOST_APPROVAL_UNVERIFIED`; as operações locais de memória não concedem escrita no projeto.

### R10 — Personagens e banco de dados | P1 | depende de R08
- Propor atores, classes, atributos, equipamentos, itens, habilidades, inimigos e grupos. Preservar IDs e referências cruzadas, limites reais da versão, fórmulas, animações e recursos existentes.
- UI com comparação de atributos e seleção de recursos; aplicar em LDB pelo adaptador validado; sem exigir formatos novos no RPG Maker.

**Gate:** criar um ator e habilidade no editor com referências válidas e comprovar uso em Test Play; alterações múltiplas recuperáveis; negativas para referências quebradas e IDs concorrentes.

### R11 — RTP Resolver e gerador gráfico | P1 | depende de R03, R08
- Resolver recursos na pasta do jogo, RTP local configurado e pacotes autorizados conforme regras comprovadas da versão; tratar nomes/localização/case e imagens PNG/XYZ suportadas. Não copiar RTP para o repositório.
- Primeiro reutilizar assets existentes ou montar sprites deterministicamente a partir de peças próprias; depois integrar gerador de imagens quando provedor oferecer. Extrair/validar grades e transparência: CharSet, FaceSet, BattleCharSet, BattleWeapon, ChipSet e efeitos conforme especificação verificada. Preservar originais e registrar origem/licença, hashes e parâmetros de geração.
- Para consistência: identidade, direções, frames, pivô/alinhamento, paleta e animações; preview de folha e sequência real. Geração textual não equivale à geração de sprite. Falhas exigem revisão ou nova geração.

**Gate:** importar personagem com caminhada e retrato corretos no RPG Maker original, selecionar recursos no banco e executar; negativos para grade, alpha/cor transparente, recurso ausente, nome duplicado e licença desconhecida. BattleCharSet e efeitos passam testes específicos antes de anunciar suporte.

### R12 — Mapas, quests, diálogos e cutscenes | P1 | depende de R10, R11
- Gerar mapas a partir de ChipSets existentes, usando tiles/autotiles válidos, camadas, passabilidade, prioridades, eventos e destinos; preview e diff por célula. Não usar imagem gerada como mapa lógico automaticamente.
- Missões: switches, variáveis, páginas, objetivos, recompensas, NPCs, lojas, condições e transições; validar comandos nativos por matriz de suporte. Tradução preserva códigos de controle, encoding e largura de texto.

**Gate:** cidade/floresta navegáveis no editor, NPC com missão e recompensa funciona, mudanças de estado e teletransporte testados; detectar rota impossível e referência quebrada sem modificar dados não solicitados.

### R13 — Batalha, animação e balanceamento no RPG Maker | P1 | depende de R10, R11
- Assistência para atores, inimigos, tropas, habilidades, armas, fórmulas/atributos, estados, animações e ATB no formato original; não substituir runtime PC.
- Preview de alterações, reutilização das animações existentes e recursos importados; simulação é aproximação até comparação com runtime original.

**Gate:** batalha lateral de referência com habilidade animada, dano, estado e vitória/derrota funciona no RPG Maker; comparar resultados e registrar diferenças. HUD aprimorado para Mega Drive fica no exportador, não exige alteração do runtime original.

### R14 — Homologação e distribuição v1.0 | P1 | depende de R08–R13
- Instalador/desinstalador reversível, configurações locais, documentação e matriz editor/patch/Proton/versão; nenhum binário ou RTP proprietário distribuído sem permissão. Validar update, downgrade e recuperação de falhas.
- QA real: criação, edição, rejeição, undo, reconexão de IA, uso offline do editor, corrupção, falha de disco, colisão de IDs, concorrência, isolamento, vazamento de credenciais, prompt injection em conteúdo do projeto e regressão de jogos existentes.
- Testar Codex, Hermes e OpenAI em versões/transportes efetivamente homologados. Opcional: plugin ChatGPT externo via MCP remoto com auth e controle de aprovação somente se requerido; não expor daemon do PC diretamente à internet.

**Gate:** release reproduzível, suíte executada com logs e fixtures, operação integrada demonstrada, versões suportadas e incompatibilidades declaradas. Sem declarar release se a integração interna continuar bloqueada; distribuir apenas o componente honestamente homologado.

## 6. Fase C — Exportação Mega Drive (produto separado, reutiliza core)

Iniciar prova de toolchain após o core de leitura ficar estável, sem desviar do MVP AI Studio. SGDK, emuladores e tooling necessários serão instalados nesta fase. Não criar outro editor.

| Evolução | Entrega | Gate |
| --- | --- | --- |
| MD00 | Toolchain SGDK reproduzível, GCC m68k e emulador | ROM mínima real roda; registrar versão/hash e log. |
| MD01 | Modelo intermediário de exportação, inventário de features e RTP | LCF original somente leitura; referências resolvidas; comandos desconhecidos bloqueiam com localização. |
| MD02 | Compilador de gráficos em Rust | Tiles 16x16 -> 8x8, paletas VDP, deduplicação, sprites compostos, preview e limites. |
| MD03 | Map runtime SGDK | Mapa importado, scrolling, colisão, prioridade, movimentação e troca de mapa. |
| MD04 | Compilador de eventos e VM | NPC, diálogos, switches, variáveis, condições, escolhas, teletransporte e waits; comparação com fixture PC. |
| MD05 | Banco de dados e battle runtime | Combate side-view, turnos/ATB, dano, HP/MP, estados e progressão; perfil Classic fiel e Enhanced opcional. |
| MD06 | Animações, armas, magias e HUD | Quadros/pivôs/durações importados; efeitos adaptados com diagnóstico; barras HP/MP/ATB e números de dano. |
| MD07 | Áudio, inventário, menus, saves | Conversão musical FM/PSG e efeitos; SRAM conforme cartucho/mapeamento; carregar progresso. |
| MD08 | Otimização e hardware QA | Medir CPU, RAM, VRAM, DMA, sprites por linha, ROM e tempo por frame; NTSC/PAL em emulador e console real quando disponível. |
| MD09 | Exportador integrado ao AI Studio | Validate/Build/Play gera `.bin` a partir do projeto salvo; cache e relatório reproduzíveis, sem exigir agente. |
| MD10 | Spike Rust nativo no 68000 | Comparar C/SGDK com `no_std`/FFI em rotinas isoladas. Só adotar se ABI, ISA 68000, linker, startup e ganhos mensuráveis forem comprovados. |

Perfil inicial proposto: 320x224 H40, quatro paletas de 16 entradas (incluindo transparência conforme uso), 64 KiB RAM/64 KiB VRAM, tiles 8x8, orçamento de sprites e DMA por cena, ROM convencional até 4 MiB sem mapper especial. Estes são limites/assunções de projeto a confirmar nas versões de SGDK e hardware; não resultados de benchmark. Priorizar fidelidade sem prometer compatibilidade integral com qualquer jogo. O compilador Rust roda no host e gera dados/código para runtime C+SGDK inicialmente. A IA pode validar propostas para o alvo Mega Drive, mas não altera os assets originais durante o build.

## 7. Marcos e dependências

- **M0 — leitura e viabilidade:** R00–R01; R02 em paralelo. R03 continua sendo gate separado para escrita.
- **Trilha de leitura com IA:** R05-A/B/C e R06-A podem avançar após R01, sem depender de R02 ou de R03 escrita. R06-B/C dependem de teste real independente após R06-A.
- **M1 — edição confiável:** R03–R04. Mudanças reversíveis por CLI somente após round-trip aprovado; MCP read-only não libera mutação.
- **M2 — v0.1 AI Studio:** R06–R08 e os gates R02–R04. A interface principal é um agente desktop homologado; NPC só é aplicado e testado quando escrita, revisão/aprovação e Test Play passarem pelos gates. Plugin Codex/Hermes sozinho não satisfaz o gate de plugin interno do RPG Maker.
- **M3 — v0.5 autoria ampliada:** R09–R13. Contexto, personagens, assets, mapas, missões e batalhas. Cada recurso liberado após homologação.
- **M4 — v1.0:** R14. Instalação reversível, provedores homologados e regressões testadas.
- **M5 — Mega Drive MVP:** MD00–MD06. ROM do projeto de referência com mapa, NPC, combate lateral e animações; demais funcionalidades em evoluções posteriores.

## 8. Critérios transversais de conclusão

Cada evolução deve registrar: commit base, escopo e arquivos alterados, versão de dependências, comandos executados e seus resultados, evidência funcional real, testes negativos, diff/impacto, riscos e pendências. Estados `PLANNED`, `IN_PROGRESS`, `PASS`, `BLOCKED`, `FAIL`, `NOT_RUN`; bootstrap pode ser confirmado documentalmente sem equivaler a homologação. Não marcar PASS apenas por build, screenshot mock, resposta de IA ou ausência de erro. Para tarefas de plugin, exigir execução real no editor; para LCF, releitura e Test Play; para ROM, execução no emulador e homologação de hardware separada.

Usar um commit por evolução coerente, evitando criar módulos vazios de roadmap. Manter `docs/DEVLOG.md`, matriz de compatibilidade e roadmap atualizados. Trabalhar em branch de implementação e revisão antes de integrar; não fazer push para `main` sem autorização. Preservar arquivos não relacionados. Ferramentas de IA podem implementar/testar tarefas, mas evidências e logs são a fonte da conclusão. Não enviar conteúdo privado a serviços externos sem consentimento e nunca salvar credenciais.

## 9. Primeira ordem de execução (R00–R02)

1. Sincronizar/verificar o checkout local sem destruir alterações. Confirmar ambiente e executar a fixture no editor original. Não reinstalar ferramentas já presentes.
2. Criar os documentos de trabalho e o workspace mínimo. Implementar `doctor` e executar as verificações Rust.
3. Criar a fixture real, capturar hashes e comportamento esperado, implementar leitura e `inspect` (R01).
4. Em paralelo após inventário do editor, investigar o Maniacs em instalação isolada (R02). Obter primeira janela/comando real ou registrar bloqueio objetivo.
5. Reportar resultados, commits, testes e pendências. Não iniciar geração por IA nem escrita em projetos originais antes do round-trip e do protocolo transacional (R03/R04).

## 10. Referências e decisões pendentes

- [liblcf](https://github.com/EasyRPG/liblcf), [EasyRPG Player](https://github.com/EasyRPG/Player), [TestGame](https://github.com/EasyRPG/TestGame): leitura e comportamento de referência, respeitando licenças.
- [Maniacs Patch](https://bingshan1024.github.io/steam2003_maniacs/): changelog confirma introdução de plugins do editor; ABI/menus/callbacks/licença específica ainda precisam de validação. Não aplicar patch à instalação principal nesta etapa.
- [Codex como plataforma](https://developers.openai.com/blog/codex-as-a-platform): `exec`, SDK e App Server; escolher após prova local.
- [OpenAI — MCP](https://developers.openai.com/api/docs/mcp) e [plugins](https://developers.openai.com/plugins): integração externa opcional e autenticada; ChatGPT web não acessa automaticamente um servidor localhost no Ubuntu.
- [Hermes Agent — Programmatic Integration](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/developer-guide/programmatic-integration.md): ACP, gateway JSON-RPC e API HTTP; confirmar a instância efetiva do usuário.
- [SGDK](https://github.com/Stephane-D/SGDK): runtime Mega Drive futuro. [EasyRPG RTP](https://github.com/EasyRPG/RTP): candidato a recursos alternativos, verificar cobertura e licença por recurso.

Pendências críticas: execução real do editor sob Proton/Wine; ABI de extensão e contrato de sincronização; round-trip sem perda em liblcf 0.8.1; homologação OpenAI Responses API pelo Secure MCP Tunnel com credenciais disponíveis; autorização para uso/distribuição do RTP proprietário fora do runtime original; validação de SGDK e Rust nativo no 68000.

## Registro da execução inicial — 2026-12-11

- **R00 — IN_PROGRESS.** Workspace Cargo, CLI `doctor`, CI e instruções do repositório foram adicionados. O `doctor` reconhece Rust em `~/.cargo/bin`, liblcf 0.8.1, ferramentas LCF e Proton `11.0-100`; para o editor, reporta arquitetura PE e `FileVersion` quando disponíveis, sem executá-lo. A VERSIONINFO do editor e do runtime foi consultada separadamente e reporta versão `1.1.2.1` (hashes no DEVLOG). O usuário informa que o editor funciona; salvar/reabrir/Test Play ainda não foram verificados nesta execução.
- **R01 — IN_PROGRESS.** `sgd-maker inspect <projeto> --json` informa o modo de leitura `--2k3`, lê `engine_version` da VERSIONINFO `FileVersion` do `RPG_RT.exe` quando presente, informa a versão da liblcf e lê LDB/LMT/LMU através de cópias temporárias privadas, sem escrever na pasta de origem. A versão do editor que criou o projeto permanece distinta e não é detectada pelo LCF. Eventos expõem páginas e comandos com código, indentação, texto e parâmetros em texto; códigos desconhecidos não são reinterpretados. A suíte cobre IDs, texto UTF-8, caminhos com acentos, arquivos ausentes, falha do conversor, XML inválido, INI não UTF-8, PE32/PE32+ e preservação dos bytes fonte com conversor de teste. O `lcf2xml` real também foi exercitado com arquivos LCF truncados e produziu diagnóstico de erro sem deixar temporários. A leitura real passou no Sample `ArcheiaPictureTutorial` e no starter local vazio (um mapa, 14 atores padrão, zero eventos, zero diagnósticos; título/caminho omitidos e hashes inalterados). Esses casos não substituem a fixture de autoria própria criada e conferida no editor; comparação de uma fixture com eventos e Test Play ainda estão pendentes.
- **R02 — BLOCKED.** O changelog oficial registra um formato de plugin de editor na release Maniacs `241028`; isso ainda não documenta um SDK geral. O exemplo público `ExtraCommands` adiciona UI para comandos próprios do patch; a documentação da comunidade o associa ao editor `240822` e exige `cmdcs.dll 241126` no patch estável `241028` (dispensável no editor de desenvolvimento `250921`). Um guia mostra o carregamento via diretório `Plugin` e a aba `Plugin Settings`, mas não prova que um plugin próprio possa abrir uma janela AI Studio ou consultar projeto/mapa/evento selecionado. A instalação Steam original local não contém marcadores de patch/plugin; o Patch EULA não foi aceito e nenhum patch foi baixado/aplicado. A prova requer interface/ABI documentadas e deve ocorrer em cópia isolada, sob as condições do patch.

Detalhes de comandos, resultados e limitações estão em [DEVLOG.md](DEVLOG.md). O commit desta execução registra somente código, documentação e workflow; não contém arquivos do RPG Maker, RTP, fixtures proprietárias ou executáveis.

## Continuação da execução — 2026-12-11

- **R00 — IN_PROGRESS.** O usuário confirma que o RPG Maker 2003 da Steam funciona localmente. Nesta sessão não havia automação nativa autorizada/disponível para conduzir a janela; `xdotool` e `wmctrl` também não estão instalados. Assim, abrir/salvar/reabrir/Test Play não foi observado de novo e não é declarado PASS.
- **R01 — IN_PROGRESS.** O JSON agora diferencia `root`, `map`, `area` e `unknown`, conserva o código original de tipo, e só exige um `.lmu` para nó do tipo `map`. A inspeção inclui condições habilitadas de página, gráficos, velocidade e tipo de movimento, rota, trigger/layer/animação; atores incluem parâmetros, classe, equipamento inicial e aprendizados; switches e variáveis preservam IDs. Comandos de evento continuam expondo seu código e payload bruto. Teste de regressão cobre uma área sem `.lmu`; os 12 testes passaram. Isso não substitui a fixture real.
- **R01 — pendência para gate:** criar pelo editor uma fixture descartável própria/licenciada com dois mapas, dois NPCs, diálogo acentuado, switch, variável, duas páginas, teletransporte, ator, inimigo, habilidade e batalha lateral; salvar, fechar/reabrir, conferir IDs/texto e executar Test Play. A lista detalhada permanece na seção R01 acima. Até essa evidência, a leitura semântica é cobertura inicial, não homologação completa.
- **R02 — BLOCKED.** A pesquisa distinguiu o formato de plugins do Maniacs, o exemplo específico ExtraCommands, hooks Win32 e um companion externo. As fontes comprovam apenas que o patch carrega plugins de editor e que aquele exemplo estende comandos do patch; não demonstram SDK/ABI geral, criação de janela AI Studio, seleção de mapa/evento ou callbacks de save/reload. Companion não conta como plugin. Nenhum patch foi instalado. Ver [ADR 0001](adr/0001-editor-integration.md).
- **R03 — leitura em prova, escrita BLOCKED.** Headers de liblcf 0.8.1 têm readers/savers C++ de LDB/LMT/LMU, APIs XML e utilitários de encoding; um wrapper Rust precisaria manter exceções e STL no lado C++ e definir ownership explícito numa fronteira C. O round-trip real em cópia descartável preservou a árvore XML canônica de LDB, LMT e três LMUs e não mudou os arquivos de origem. A implementação do reader descarta chunks binários desconhecidos, então essa prova não autoriza escrita em projetos. Ver [ADR 0002](adr/0002-lcf-read-write-boundary.md).

## Evidência manual necessária para concluir R00/R01

1. Usar a fixture-base existente, abrir/salvar somente um clone descartável no RPG Maker e fechar o editor antes de inspeções que dependam de snapshot salvo.
2. Rodar `sgd-maker inspect <clone> --json`/MCP somente leitura e comparar mapas, IDs, condições, comandos e texto com o editor; chamar `project_refresh` após o salvamento.
3. Executar Test Play nos casos pendentes. ALEX página 2 e o retorno da transferência foram observados em Xephyr em 2026-12-13. As páginas de `Auto Process`, passabilidade abrangente e conclusão da batalha continuam gates explícitos.
4. Registrar hashes antes/depois e manter fora do Git a fixture, screenshots, manifestos locais e recursos que não possam ser redistribuídos. Nunca usar o projeto original do usuário para os experimentos.

O usuário já confirmou que o editor funciona no ambiente local. Esta lista é a evidência funcional ainda faltante para os gates, não um pedido para instalar ou modificar o editor.

## Continuação da execução — 2026-12-11

- **R00 — IN_PROGRESS.** O usuário confirma que o editor Steam funciona localmente. Esta evolução não alterou nem iniciou o editor. Criação, salvamento, reabertura e Test Play da fixture seguem como verificação manual.
- **R01 — IN_PROGRESS.** A comparação de `inspect --json` com a saída XML do `lcf2xml` 0.8.1 passou no Steam Sample (1.700 valores) e no starter local (381); nenhum mismatch ou diagnóstico, com hashes inalterados em 7 e 5 arquivos. O modelo semântico sinaliza valores numéricos/booleanos/IDs presentes e malformados; enum desconhecido conserva código e fica sem rótulo. A auditoria estrutural `audit-lcf` passou nos oito LCF locais e não observou chunks desconhecidos nos containers percorridos. Payloads opacos são explicitamente fora do escopo da recursão. Nenhum desses dados substitui a fixture criada e conferida no editor.
- **R02 — BLOCKED para plugin integrado.** A documentação publicada descreve Maniacs `241028`, plugin de editor e UI `Plugin Settings`; `ExtraCommands` adapta UI para comandos do próprio patch e depende da combinação publicada de versões. Não foi encontrado contrato geral que comprove painel próprio e acesso ao projeto/mapa/evento selecionado. DynRPG publica um SDK legado para RPG_RT v1.08 com runtime patchado, sem comprovar compatibilidade com o editor Steam observado. Uma prova separada passou para TCP loopback entre um cliente Windows PE32/i386 independente sob Wine e um servidor Rust nativo. Isso cobre transporte para um companion, não loader nem API do editor. O Patch EULA não foi aceito; nenhum patch foi instalado/aplicado.
- **R03 — leitura read-only em prova; escrita BLOCKED.** Uma fixture LDB técnica, gerada por código e isolada em diretório temporário, continha dois chunks desconhecidos. `lcf2xml` fez LCF→XML→LCF→XML com árvore XML canônica igual; `audit-lcf` contou dois chunks desconhecidos antes e nenhum depois. A mudança de tamanho da fixture (75→1.171 bytes) também confirma que igualdade semântica XML não significa round-trip binário integral. O procedimento está em `scripts/verify_lcf_unknown_roundtrip.py`; a fixture não foi criada no editor.

Comandos de verificação, contagens agregadas e referências estão em [DEVLOG.md](DEVLOG.md); decisões e limites em [ADR 0001](adr/0001-editor-integration.md) e [ADR 0002](adr/0002-lcf-read-write-boundary.md). O compilador PE32 Zig foi temporário; Cargo não recebeu dependência de plugin nem de IPC.

## Evidências R05/R06 — 2026-12-11

- **R05-A/B/C — implementados em modo somente leitura.** `sgd-maker-project-core` centraliza o leitor semântico e auditor LCF. MCP stdio e bridge loopback autenticada usam o mesmo core. R05-A/B/C dependem de R01; não esperam a homologação de escrita R03 nem o plugin R02.
- **R06-A — homologado via Codex CLI 0.175.0.** O servidor MCP local foi registrado com um único caminho explícito. A análise real usou `project_inspect`, `map_read` e `event_read` e retornou dados do Steam Sample. A conclusão sobre efeito visual do evento foi explicitamente marcada como não sustentada pelos dados.
- **R06-B — homologado via Hermes Agent 1.0.2.** O cliente nativo stdio descobriu 11 ferramentas; consulta independente real usou as mesmas três ferramentas e identificou mapa Basement/evento MgicCircle. O toolset da sessão foi restrito a `mcp-sgd-maker`.
- **R06-C — pendente.** OpenAI documenta MCP por Responses API e Secure MCP Tunnel para servidor local. Não havia API key, runtime key, tunnel ID ou `tunnel-client` disponível no ambiente; não houve chamada de API nem alegação de homologação.
- **Conta para R06-A/R06-B.** Os plugins desktop reutilizam a conta já configurada no respectivo host: Codex Desktop para a conversa Codex e Hermes Desktop para a conversa ativa Hermes. `codex login status` confirmou sessão ChatGPT no CLI e `hermes status` informou o provedor `ChatGPT or Codex Subscription`; isso confirma configuração local, não chamadas pelas interfaces. `OPENAI_API_KEY` continua exclusiva do gate R06-C e não é pré-requisito dos fluxos desktop locais.
- **R00/R01 permanecem IN_PROGRESS** pela fixture criada no editor e Test Play. **R02 continua BLOCKED** para plugin/editor interno; **R03 continua BLOCKED** para escrita LCF. Essas pendências não bloqueiam os fluxos read-only de R05.

Evidências operacionais, verificações e limites estão em [DEVLOG.md](DEVLOG.md). A integração oficial OpenAI usa [Responses API MCP](https://developers.openai.com/api/docs/guides/tools-connectors-mcp) com [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels), sem expor o serviço local publicamente.

## Auditoria R03-RPGSYNC — 2026-12-12

- `rpgsync` 0.3.2 foi avaliado no commit `daba8a1118d3753c9232ec91580fe27c28ce9bdb`. Sua API Python oferece parser/serializador LCF, comandos/eventos tipados e tabelas de banco; sua DSL é compilada por AST e `sync` escreve diretamente no projeto. O reuso fica restrito a uma POC isolada, sem dependência no runtime Rust/MCP/bridge. Ver [ADR 0005](adr/0005-rpgsync-reuse.md).
- Round-trip sem edição passou byte a byte em LDB, LMT e três LMUs. Testes diferenciais de chunks desconhecidos, fala acentuada, evento novo, páginas condicionais, comandos de diálogo/escolha/switch/variável, registros Actor e readback liblcf passaram em diretórios temporários. Mutação nested exige marcar os pais dirty.
- A suíte upstream teve 478 pass, 120 skip e 5 falhas por falta dos projetos `TestGame-2000` e `TestGame-2003` nas fixtures do checkout. Por isso não declaramos homologação integral da biblioteca.
- A POC `--rpgsync-poc` consulta `proposal_validate` e `change_set_preview` no MCP, aceita somente substituição tipada de linha e compara o SHA-256 rpgsync ao resultado planejado pelo Rust. O resultado foi escrito apenas em staging temporário externo, relido pela liblcf e removido; eventos não afetados e hash de origem permaneceram iguais.
- A revisão adicional isolou também `project_refresh`: todas as chamadas MCP rodam em processos filhos com timeout de 55 segundos e encerramento do filho no timeout. Cada worker confere `project_id` e revisão antes de despachar; o refresh só troca a revisão em memória se não tiver sido superado por outra atualização. Um teste de processo confirma que o worker bloqueado é encerrado, e o smoke real da fixture chamou refresh sem mudança de identidade/revisão.
- Depois dos smokes padrão, `--stage` e `--rpgsync-poc`, os seis hashes conhecidos da fixture `SGD Maker QA Fixture` permaneceram iguais. Isso não substitui a homologação visual no RPG Maker.
- **Estado atual:** R03 permanece BLOCKED para escrita no projeto. R01 continua aguardando abertura/salvamento, movimento/interação e Test Play na fixture. R02 continua sem ABI geral comprovada para integração interna. O MCP não oferece apply/undo; a POC não altera esses gates.

## Evolução R01-QA / R03 / R04 / R07-A2 — 2026-12-11

- **Ordem mantida:** a cópia descartável R01 foi preparada e lida pelo MCP. Abertura no editor, conferência visual e Test Play continuam sendo a primeira homologação manual; a implementação técnica R03 foi feita sem tocar no projeto privado aberto. O roteiro e o caminho local estão em [`QA_FIXTURE_R01.md`](QA_FIXTURE_R01.md).
- **R03 — experimental, somente em memória.** Uma linha existente `ShowMessage_2` pode ser substituída em buffer LMU, com encoding explícito, atualização localizada de tamanhos, auditoria e readback pela liblcf 0.8.1. O teste de NPC e o readback da cópia real do Sample Steam encontraram o nome/fala novos; testes sintéticos confirmam no-op binário e chunks desconhecidos preservados no root, em `Event` e `EventPage`. Nenhuma escrita de projeto foi liberada; o gate do editor/Test Play permanece.
- **R04 — contrato e planejamento.** `changeset-v1.schema.json` e o planner Rust produzem diff/hashes e vinculam proposta, projeto e revisão. O crate de staging isolado e sua recuperação limitada de bundles incompletos estão registrados na seção de extensão abaixo. Não há aprovação externa, apply, recuperação de escrita no projeto ou undo.
- **R07-A2 — validação read-only.** Propostas conceituais conservam schema v1. IDs u32, referências, diagnóstico do projeto, limites/ocupação de NPC e referências de evidência são verificados com um índice de snapshot. A resposta agora não trata evidência malformada ou diagnósticos truncados como resolvidos; distingue referências resolvidas, ausentes e não verificadas. Camadas/ChipSets foram investigados, mas tiles/passabilidade e texto de observação da evidência não são inferidos até implementar e conferir a semântica no RPG Maker original.
- **Integração:** Codex Desktop permanece o cliente-base já exercitado pelo usuário. O servidor anuncia nome, versão e capacidade MCP; o setup permite configurar Codex sozinho. Hermes acompanha em segundo plano e não é requisito desta trilha.
- **Verificações locais atualizadas:** 78 testes Rust (43 Project Core, 19 MCP, 3 bridge e 13 transaction store), 3 Python, formatação, Clippy, build workspace e build release MCP passaram. GitHub Actions [Rust CI #45](https://github.com/fagworio/sgd-maker/actions/runs/48922074632) passou para `dad48c0`; comandos e escopo estão no DEVLOG. Test Play, escrita real e undo seguem pendentes.

## Histórico revogado — smoke MCP do preview NPC na fixture R01 — 2026-12-12

- `scripts/smoke_mcp_qa_fixture.py` consultou a fixture por JSON-RPC stdio com 14 ferramentas anunciadas, validou proposta contextual e fez preview de um NPC derivado de `Inti`. Snapshot consistente, revisão igual antes/depois e `Map0001.lmu` sem alteração (`e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04`). O preview reportou `structural_pass`, `write_applied=false`, `not_staged` e `passability_verified=false`.
- Esse smoke confirma o servidor MCP contra dados reais da fixture, não a conversa Codex Desktop. A posição desocupada usada não foi homologada como caminhável. R01 ainda aguarda editor/Test Play; R03 não libera escrita de projeto e R04 não oferece apply/undo.
- GitHub Actions [Rust CI #47](https://github.com/fagworio/sgd-maker/actions/runs/48923353305) passou para o commit `1ec3f8b`.

## Extensão do preview R04 pelo MCP — 2026-12-11

- **Codex Desktop segue prioritário.** O smoke que o usuário executou com `project_inspect` e `map_list` confirmou projeto/revisão reais, snapshot consistente e dois nós de mapa. Não é necessário repetir setup nem homologação de leitura.
- **R04 — preview read-only disponível no código.** O catálogo preserva as 13 capacidades existentes e acrescenta `change_set_preview` (14 no total). Essa ferramenta valida proposta e ChangeSet, limita acesso ao LMU do mapa autorizado e retorna somente diff/hashes/status; nenhuma escrita ou staging ocorre. Aprovação/aplicação/undo continuam pendentes de R03 e R01.
- **R04 — staging interno preparado.** O crate separado `sgd-maker-transaction-store` grava cópias e manifesto fora do projeto. `verify_staged_preview` exige o recibo retido pelo chamador e compara operação, identidade, revisão e hashes; testes rejeitam adulteração coordenada do bundle e manifesto. `recover_staging` limpa somente staging incompleto e verifica consistência interna, sem aprovar ou aplicar. O crate não é dependência do CLI/MCP/bridge; o servidor segue sem ferramenta pública de staging ou escrita. Aprovação, aplicação, recuperação de escrita no projeto e undo continuam pendentes.
- **Codex Desktop:** o Agent Plugin `0.1.4` foi confirmado instalado e habilitado pelo marketplace local. Um cliente stdio separado descobriu as 14 ferramentas e exercitou `change_set_preview` no sample Steam, sem escrita e com o hash original preservado. A nova ferramenta ainda precisa ser descoberta e chamada numa conversa Desktop por um processo MCP atualizado; os processos ativos e o RPG Maker não foram interrompidos.
- **Hermes:** permanece em segundo plano, sem atualização/homologação desta capacidade nova. Isso não bloqueia o fluxo Codex.
- **R01/R03/R07-B:** a fixture técnica local passou pela leitura MCP/CLI e liblcf, mas editor, passabilidade e Test Play ainda não foram homologados. A transformação LCF permanece experimental; não houve escrita no projeto original, readback pelo editor ou undo.
- **Verificações anteriores:** 59 testes Rust (40 Project Core, 16 MCP, 3 bridge), 3 testes Python, fmt, Clippy, build workspace, build release MCP, validação dos schemas e sintaxe do script passaram. GitHub Actions [Rust CI #48910087173](https://github.com/fagworio/sgd-maker/actions/runs/48910087173) passou no commit `0a7236e`.
- **Verificações desta evolução:** 67 testes Rust (40 Project Core, 17 MCP, 3 bridge, 7 transaction store), fmt, Clippy, build workspace e build release MCP passaram; também passaram 3 testes Python e sintaxe do script de configuração. GitHub Actions [Rust CI #33](https://github.com/fagworio/sgd-maker/actions/runs/48915036667) passou no commit `05eb312`.

## 2026-12-12 — R01/R03/R04: transação experimental de diálogo

- A transformação permanece limitada a `event.message_line.replace` para uma linha existente. O MCP padrão continua sem ferramentas de escrita; a exposição exige processo e conexão dedicados à cópia descartável, `--staging-root`, `--write-root` idêntico à única raiz autorizada e marcador local. A ferramenta não aceita caminhos em argumentos.
- Approval e apply recebem a proposta e o ChangeSet completos e recalculam o plano Project Core. A autorização registra identidade, revisão base, hash da proposta, operação, LMU de origem, hashes before/after e ID da transação. No modo manual, cada chamada depende de confirmação Codex `approval_mode="prompt"`; na conexão QA dedicada, `QA_AUTOMATIC` é registrada separadamente e nunca apresentada como aprovação humana. O servidor local não atesta criptograficamente a identidade da pessoa.
- Apply recusa editor/Test Play ativo, requer recibo correspondente, guarda backup e journal fora do projeto, grava um LMU por rename atômico e confere bytes/hash e revisão do Project Core. O journal registra a revisão completa planejada; a recuperação não incorpora alterações concorrentes de outros arquivos. Undo restaura somente se projeto e LMU ainda correspondem ao estado aplicado.
- Testes negativos cobrem caminhos fora do escopo, marcador inválido/symlink, aprovação divergente, bundle alterado, revisão stale, editor ativo, concorrência, interrupções antes/depois do rename, alterações externas e undo após edição concorrente. Smoke MCP default rejeita as três ferramentas; smoke opt-in valida a descoberta e recusa argumentos incompletos sem escrever.
- **Gates funcionais pendentes:** aprovação humana explícita, apply e undo nessa cópia; abertura/salvamento/reabertura/Test Play no RPG Maker original. O editor ainda está aberto no projeto do usuário, então a guarda de processo deve recusar apply. Passabilidade/movimento R01 permanece separado: dimensões e posição não provam caminhabilidade.
- **Plugin:** o pacote Codex foi atualizado de `0.1.4` para `0.2.0` para documentar o fluxo opt-in e confirmações. Hermes permanece em segundo plano, conforme prioridade do usuário.

### Revisão da superfície textual e preparação de NPC sem template — 2026-12-12

- `event.message_line.replace` limita-se ao código `20110` (`ShowMessage_2`). O código `10110` abre a mensagem e contém a primeira linha; o planner preserva esse comando e rejeita sua seleção. Opções `10120`, face `10130`, escolhas `10140`/`20140`/`20141` e entrada numérica `10150` seguem sem edição tipada.
- A próxima evolução de NPC deve criar a partir de uma estrutura mínima, sem `source_event_id` ou clonagem. O contrato precisa declarar os campos do evento e cada página: condições, gráfico, movimento/rota, trigger, camada, animação, sobreposição e sequência tipada de comandos. ID, defaults e omissões precisam ser validados. Nenhuma ferramenta MCP ou escrita está autorizada por esta preparação.
- O teste de regressão confirma que `10110` permanece byte a byte e que a primeira linha é rejeitada. Referência de comandos/runtime: [EasyRPG Player](https://github.com/EasyRPG/Player/blob/master/src/game_interpreter.cpp); isso não substitui o editor/Test Play do RPG Maker Steam.
- R01 continua aguardando inspeção, salvamento/reabertura, interação e Test Play na fixture; R04 apply/undo segue condicionado à aprovação e à guarda de editor fechado.

### Evidência Codex Desktop — 2026-12-12

- Uma conversa real, usando a conexão isolada `sgd-maker-r03-qa`, consultou a cópia QA, validou e planejou a substituição da fala de `Inti`, chamou staging e recovery, e preservou uma única transação externa verificada. `audit-lcf` e liblcf 0.8.1 confirmaram a saída staged; os hashes de entrada da cópia permaneceram iguais.
- Proposta `sha256:5d2ae7ef3f9a64274e20c331525a97630e22a204432107a6471cb35be9301f12`; LMU `sha256:e7c5fe03f57eb182acb3b6f28f51865abaac25f13ddadeab39c72965750caf04` → `sha256:9edf95bf560894fc2c771de145e70ac26076ee547fb8fd8811c518469bde3527`; transação `tx-7b32809d2f6201f8b74bc16b`. A linha testada foi `Did you know that the magic circle is` → `Hello, Codex!`.
- **PASS:** integração real Codex para leitura, preview, staging e recovery da transação. **PENDENTE:** confirmação humana, apply, undo e validação no editor/Test Play. Como a fixture não declara encoding, essa prova usa texto ASCII e não afirma encoding efetivo.
- GitHub Actions [Rust CI #56](https://github.com/fagworio/sgd-maker/actions/runs/48984552405) passou no commit `a872d3c` com formatação, Clippy, testes Rust e policy do QA semântico.

## 2026-12-12 — R04-RECOVERY-MCP: recovery após timeout

- A auditoria da fronteira MCP confirmou que o catálogo staging-only podia expor `change_set_recover`, embora o transaction store possa remover um temporário da raiz do projeto e atualizar o journal externo. O catálogo agora reserva recovery ao processo dedicado com `--write-root` igual à cópia QA marcada; sem write root, o worker recusa a rota antes de canonicalizar ou abrir o projeto.
- Apply/undo com timeout agora retornam `effect_indeterminate=true`, indicam que os arquivos LCF podem ter mudado, requerem recovery e proíbem replay automático. A reconciliação pode passar pela revisão em memória anterior, mas só aceita o estado comprovado por hash e revisão completa do journal; em sucesso, devolve a revisão atual para sincronizar a sessão MCP. Não executa apply/undo novamente.
- Testes MCP em projetos temporários cobrem rejeição sem write root antes do acesso ao diretório, interrupção depois do rename de apply, interrupção após restauração de undo, estado de hash e inode sem rewrite/replay, atualização da revisão reconciliada e payload de timeout. O bundle `tx-7b32809d2f6201f8b74bc16b` em staging externo não foi modificado.
- O smoke `--stage` foi ajustado para testar apenas staging; recovery é exercitado somente com `--write-check`, em cópia marcada e staging temporário.
- **H01 — PASS:** a transação staged foi relida e comparada com o manifesto; somente o texto do comando `20110` do evento `Inti` mudou, o comando `10110` protegido e os demais comandos ficaram intactos, e auditor estrutural/liblcf 0.8.1 aceitaram os bytes. Evidência local fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/h01-staging-readback.json`; o bundle staged continua inalterado.
- **Verificações locais:** fmt, Clippy, builds debug/release MCP, 113 testes Rust, 3 testes Python, sintaxe Bash, `git diff --check` e smokes MCP de leitura, staging/liblcf e recovery em cópia marcada passaram. Hashes dos 7 arquivos originais, 48 arquivos da fixture e bundle staged continuam iguais ao inventário prévio. GitHub Actions [Rust CI #60](https://github.com/fagworio/sgd-maker/actions/runs/48991741029) passou no commit `3a1ba71`. Detalhes e comandos em [DEVLOG](DEVLOG.md).
- **H02–H07 — PENDENTES:** nenhuma aprovação/apply/undo foi chamada. H02 exige conexão Desktop atualizada e confirmação humana individual; H03–H06 dependem do fluxo aprovado e de Test Play real no RPG Maker. H07 depende da comparação final dos hashes do projeto original. A abertura/salvamento/reabertura independente da fixture no editor também não foi homologada. A janela foi iniciada pelo Steam e segue aberta vazia; a automação visual capturou a tela, mas não conseguiu ativar `Project > Open`. O processo MCP de QA ainda carregava o binário anterior ao rebuild; nenhum tool transacional foi chamado por ele.

## R03 — abertura visual inicial da cópia QA — 2026-12-12

- **H03 parcial, não PASS:** a cópia transacional abriu pelo `.r3proj`; a árvore de mapas e o mapa Basement foram exibidos sem aviso de corrupção. O diálogo alterado não foi visto porque a transação continua apenas staged, e Test Play não foi executado.
- O RPG Maker regravou `RPG_RT.lmt` (335→339 bytes) e normalizou o nome do descriptor no ciclo de abertura/fechamento. A cópia foi restaurada ao inventário prévio; depois disso, os 48/48 arquivos da QA e 7/7 do projeto original coincidiram com seus hashes anteriores, e a revisão voltou à revisão staged. A captura e o registro detalhado ficam fora do Git, em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.
- Para o ciclo após aprovação, preservar a raiz aplicada para Undo e validar editor/Test Play em um clone isolado desse estado. Isso é uma precaução baseada no efeito observado e ainda precisa ser testado; não reduz os critérios de H03–H06.
- Um processo novo do binário atual anunciou versão `0.1.0`, protocolo MCP `2025-06-18` e 14 ferramentas read-only. O processo QA já carregado no Codex Desktop continua associado ao inode anterior ao rebuild. A configuração `approval_mode="prompt"` está presente para as chamadas transacionais, mas H02 aguarda a recarga suportada em `Settings → MCP servers → Restart` e a confirmação humana individual. Não reiniciar o Codex à força nem usar CLI/argumentos como substituto de aprovação.

## R03 — aplicação e validação visual — 2026-12-12

- **H01 — PASS:** a substituição continua limitada ao comando `20110` do evento `Inti` (mapa 1, evento 9, página 1, índice 2); a linha `10110` e os seis comandos restantes foram preservados no readback.
- **H02 — PASS na cópia descartável:** a conexão MCP QA, após `Settings → MCP servers → Restart`, registrou aprovação pelo canal oficial e aplicou `Hello, Codex!`. O retorno confirmou `atomic_replace=true`, `backup_verified=true` e `readback_verified=true`. Hashes do LMU: `e7c5fe03…50caf04` → `9edf95bf…e3527`; revisão aplicada `e6d9fae9…11465`. O journal registra `approved → applying → applied`; `approval_mode="prompt"` estava configurado.
- **H03 — PARCIAL:** o RPG Maker 2003 Steam/Proton abriu um clone separado do estado aplicado e exibiu a árvore do projeto e o mapa Basement sem erro. A automação disponível não abriu o evento `Inti`, então a fala e a continuidade do evento ainda não foram conferidas no editor. A abertura regravou `RPG_RT.lmt` e normalizou o descriptor apenas no clone; ele foi restaurado byte a byte a partir da raiz aplicada. Capturas locais ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`.
- **H04 — BLOQUEADO:** nenhum Test Play foi executado porque não há entrada gráfica confiável para navegar/acionar o evento nesta sessão. MCP/readback não substituem Test Play.
- **H05/H06 — PENDENTES:** preservar a transação aplicada. Executar Undo somente após H04 e nova confirmação humana individual; depois validar o segundo Test Play.
- **H07 — PASS nesta conferência, repetir ao final:** os 7/7 hashes do projeto original coincidem com o inventário inicial. A raiz QA aplicada contém 48/48 arquivos e só `Map0001.lmu` diverge do baseline pelo hash planejado.
- O RPG Maker foi fechado normalmente. A transação continua aplicada somente na cópia descartável; R03 não está homologada e projetos reais continuam bloqueados.


### R03 — tentativa de automação Wayland — 2026-12-12

- **H03/H04 seguem incompletos.** O desktop está em Wayland e AT-SPI não expõe os controles do RPG Maker via Proton. A sessão oficial RemoteDesktop aceitou criar/selecionar dispositivos, mas `Start` continua sem resposta mesmo associado à janela X11 do clone; nenhum input foi enviado.
- Foi detectado um diálogo GNOME sobre apps ocupados/trabalho não salvo e outros usuários. Codex não interagiu com ele. O pedido de controle foi encerrado para não enviar eventos à janela incorreta. O usuário precisa resolver o diálogo do GNOME e aceitar o pedido de controle remoto na interface do sistema para que a automação prossiga.
- O projeto original continua 7/7 hashes iguais; a transação permanece aplicada apenas na cópia descartável.

## 2026-12-12 — R03/R04: ciclo H01–H07 da troca de diálogo

**Resultado: PASS para a operação experimental de uma linha em cópia QA descartável.** Isso não libera escrita em projetos reais nem amplia o ChangeSet. O checklist R01-QA-FINAL foi concluído separadamente em 2026-12-13; a passabilidade abrangente continua no gate R07.

- **H01 — PASS:** preview/staging da transação `tx-7b32809d2f6201f8b74bc16b`; somente `20110` do evento `Inti` (mapa 1, evento 9, página 1, índice 2) mudou de `Did you know that the magic circle is` para `Hello, Codex!`. O `10110` protegido e os demais comandos foram preservados; auditor estrutural e liblcf 0.8.1 releram o LMU staged.
- **H02 — PASS:** o MCP `sgd-maker-r03-qa` aplicou a aprovação humana explícita. O recibo `sha256:1a3aa0963982a8a370927fde31c9448f16f16d388482979819b651a69a117231` vincula projeto/revisão, proposta, operação, hashes e ID. Apply confirmou `atomic_replace=true`, `backup_verified=true` e `readback_verified=true`; LMU `e7c5fe03…50caf04` → `9edf95bf…e3527`.
- **H03 — PASS:** o clone `editor-validation/SGD Maker QA Fixture`, contendo o mesmo LMU aplicado, abriu no RPG Maker 2003 Steam/Proton. O evento `Inti` mostrou `Hello, Codex!` com o primeiro `10110` preservado. Captura: `h03-event-editor-inti.png` (`sha256:77452db5…0351d89`).
- **H04 — PASS:** Test Play passou da casa de Brian ao Basement pela transferência existente e exibiu `Hello, Codex!`, as linhas seguintes e `You should totally check it out!`. Capturas `h04-testplay-inti-hello-codex.png` (`9202dec5…6c227a2`) e `h04-testplay-inti-continuation.png` (`029dbd84…d9c3daf3`). A primeira tentativa falhou porque o prefixo Proton não tinha o drive `S:` indicado no INI do RTP; um link temporário `S:` para a biblioteca Steam permitiu o Test Play e foi removido depois que o editor fechou.
- **H05 — PASS:** com editor e Test Play fechados, a chamada oficial `change_set_undo` restaurou o backup na raiz transacional `experiments/r03-dialogue/SGD Maker QA Fixture`. A mensagem anterior nomeou incorretamente o clone `editor-validation`; o MCP operou na raiz QA vinculada ao journal. A auditoria imediata confirmou que o clone `editor-validation` continuou no hash aplicado e que o projeto original não foi tocado; essa diferença de escopo foi informada antes de H06. O journal registra `approved → applying → applied → undoing → undone`; `undo_verified=true`; LMU voltou de `9edf95bf…e3527` a `e7c5fe03…50caf04` e a revisão voltou a `sha256:0a691095…17f48fa5`.
- **H06 — PASS:** um segundo clone (`undo-validation/SGD Maker QA Fixture`) foi criado do estado restaurado. Test Play abriu e mostrou a fala original `Did you know that the magic circle is`, seguida pela continuidade original e `You should totally check it out!`. Capturas: `h06-testplay-inti-original-dialogue.png` (`ba84a2d7…a4dac6d3`) e `h06-testplay-inti-original-continuation.png` (`ccc7f84a…cfa7bb7`). Ao abrir esse clone, o editor mudou somente seus metadados locais: título raiz de `RPG_RT.lmt` (`de8783a1…b8d9bc` → `bb67f735…b84636e4`) e normalizou o nome do `.r3proj`; os LCFs de mapa/banco permaneceram iguais. A raiz transacional não foi aberta após Undo.
- **H07 — PASS:** os 7/7 arquivos do projeto original em `SegaMegaDriveMaker` correspondem ao manifesto anterior à homologação, sem arquivos novos ou ausentes. A raiz transacional QA também corresponde integralmente ao inventário anterior (48/48 arquivos).
- **Recovery antes de H02:** a fronteira MCP foi conferida. Timeout de apply/undo retorna `effect_indeterminate=true`, exige recovery e marca `automatic_replay=false`; recovery reconcilia journal/hash/revisão sem replay e só é anunciado no processo dedicado com `--write-root`. Os testes de interrupção, reconciliação e recusa sem write root já documentados foram executados antes de usar a transação.
- Após H06, `project_inspect` e `project_validate` retornaram snapshot consistente, revisão original, status `ok`, diagnósticos vazios e `write_capability=unavailable`; `event_read` retornou o texto original. MCP default continua sem escrita.
- Screenshots, hashes e manifesto ficam fora do Git em `~/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/evidence/`, incluindo `r03-h01-h07-result.json`. **R01-QA-FINAL: PASS** conforme `docs/QA_FIXTURE_R01.md`; a matriz de passabilidade permanece amostral e segue em R07. R02 segue sem contrato de plugin editor; R07-B e qualquer escrita em projeto real permanecem bloqueados.


## Evidência R07 — busca candidata em borda cíclica — 2026-12-14

O raio Manhattan de `map_passability(mode=candidates)` agora atravessa os eixos cíclicos do mapa, deduplica coordenadas repetidas e ordena pela menor distância. A implementação cobre `scroll_type=1`, `2` e `3` quando a dimensão é maior que um; as direções de movimento e os estados não modelados continuam explícitos. No clone R01 existente com loop horizontal, uma sessão MCP read-only confirmou que a busca centrada em `(19,4)`, raio 1, inclui `(0,4)` e retorna acesso `PASSABLE` a partir de `(19,4)`. Foram anunciadas 15 ferramentas sem mutações e 47/47 hashes permaneceram estáveis. Essa consulta amplia a confirmação de R07-A somente leitura, sem concluir o roadmap de passabilidade nem criar/aplicar NPC. Ver [ROADMAP R07](ROADMAP_R07_PASSABILITY.md) e [DEVLOG](DEVLOG.md).

## MCP-LIFECYCLE-HARDEN / QA-AUTH-01 — estado em 2026-12-15

- Desktop instalado: `26.1209.41427`; App Server/CLI bundled: `0.177.4`; CLI separado: `0.175.0`. Em `sgd-maker-r03-qa`, não há `default_tools_approval_mode`; os quatro overrides individuais de escrita estão em `prompt`. O `default_tools_approval_mode="approve"` encontrado pertence ao servidor separado `ai-memory`. O App Server observado iniciou antes da alteração do `~/.codex/config.toml`; portanto, `approval_mode="prompt"` no arquivo não comprova a política efetiva do Desktop. Os schemas oficiais dos CLIs incluem `mcpServerStatus/list` e `config/mcpServer/reload`; uma sessão App Server nova listou 21 ferramentas e aceitou reload. Não foi encontrado um endpoint suportado pelo qual o doctor ou CLI separado acessem a instância Desktop já ativa.
- Os dois CLIs, ao usar a configuração global compartilhada, falharam ao iniciar com `invalid transport` em `mcp_servers.cua_repl`. A configuração de usuário não foi alterada. Com uma configuração mínima isolada, o CLI interativo `0.175.0` exibiu o prompt MCP para uma ferramenta sintética sem efeitos; a chamada foi cancelada. Isto comprova o prompt do CLI isolado, não do host Desktop.
- `project_inspect` pela conexão QA atual confirmou projeto e revisão esperados, snapshot consistente. `tx-2fe7763f59d0acafa7f96c43` permanece staged; hashes de `before.lmu`/`after.lmu` seguem alinhados, sem `approval.json` ou `journal.json`. Nenhuma operação transacional ou restaging foi executado.
- Testes independentes sintéticos: `cargo test -p sgd-maker-transaction-store` — 35 aprovados, 0 falhas.
- Mapeamento QA-AUTH-01 confirmou que o Project Core fornece identidade/revisão, mas ChangeSet é limitado a uma operação e os recibos do Transaction Store são por transação. A autorização em lote exigirá uma via aditiva QA-only no Transaction Store; não se pode reutilizar `record_human_approval` para fingir a aprovação MCP. O contrato MCP e as confirmações existentes ficam inalterados.
- A revisão da proposta consolidou a fronteira de confiança e corrigiu a descrição do WebAuthn: o verificador precisa validar desafio, origem/RP ID, flags de presença e verificação do usuário, validade e uso único. `lsusb` mostrou um dispositivo Yubico `1050:0407`, mas não houve teste FIDO2; modelo/firmware, CTAP2 e `UV` não foram confirmados. FIDO2/WebAuthn segue apenas como candidato; não iniciar implementação do autorizador antes da revisão formal do contrato e da comprovação do mecanismo disponível.
- `sgd-maker doctor mcp-qa` agora gera preflight JSON read-only da conexão QA. Validou projeto/revisão consistentes, plugin instalado `0.3.7`, schemas locais e cinco manifests da área de staging. Detectou três processos usando executáveis removidos e retornou `MCP_STALE_BINARY`; o binário release novo é `0.1.0`, SHA-256 `61239b97…`. A reinstância da conexão QA é suficiente para carregar esse MCP; o processo Codex inteiro não precisa ser reiniciado para esse passo.
- O preflight observa que `tx-2fe7763f59d0acafa7f96c43` permanece somente `staged`, sem approval/journal. Os outros manifests foram apenas inventariados (três journals `undone`, um `approved` legado); nenhuma transação foi aberta para escrita ou reutilizada. Catálogo ativo, estado do transporte e approval efetivo continuam `UNVERIFIED`, então `READY` não é emitido.
- Rechecagem pós-commit: quatro processos correspondem à conexão QA; três ainda usam inodes removidos e hashes antigos, enquanto um já carregou o binário atual. O estado continua `MCP_STALE_BINARY`, apesar da reconexão. O hash do manifesto B04A permaneceu igual e a transação não foi tocada.
- Validação após a implementação: `cargo fmt --all -- --check`, Clippy com `-D warnings`, workspace tests (217 aprovados, 3 ignorados) e release build passaram. O teste de runtime `--version` retornou `sgd-maker-mcp 0.1.0`.
- **Próximo trabalho — registro histórico supersedido:** revisar a proposta [`QA_AUTH_01_PROPOSAL.md`](QA_AUTH_01_PROPOSAL.md) era a ação recomendada antes da decisão de produto de 2026-12-15. A política atual está no ADR 0011; R07-B04A foi concluída em cópia descartável, conforme o adendo ao final deste roadmap.
- **Correção de evidência:** o prompt nativo foi reproduzido numa sessão TUI isolada com MCP sintético sem efeitos colaterais e cancelado pelo operador. Essa prova não homologa o host Desktop. O preflight informa corretamente `UNVERIFIED` para catálogo, transporte e política efetiva quando não consegue consultar aquela instância por API suportada.
