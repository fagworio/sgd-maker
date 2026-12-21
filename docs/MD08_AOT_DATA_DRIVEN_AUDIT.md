# Auditoria MD08 — compilação AOT orientada por dados

**Estado:** auditoria arquitetural `IN_PROGRESS`; contratos abaixo são distinguidos entre implementação existente e proposta.
**Baseline:** `main@fcc2a371f25bbb38a3548ae7d23a2641129ed148` para AI Studio/Project Core; `feat/md08-real-rtp-graphics@0a2b0e26d9c111a75bc43a868e9b57a139031ad4` para MD08. A worktree MD08 estava ativa e dirty durante esta leitura; observações de arquivos alterados nessa worktree são evidência local não publicada.
**Escopo:** `project-core`, `md-ir`, `md-gfx`, `md-map`, `md-event`, `md-battle`, `md-assets`, `md-audio` e runtime SGDK.

## Resultado executivo

A base já contém um caminho parcial de compilação: Project Core importa/inspeciona o projeto, `md-ir` representa mapas, eventos e dados de banco, e `md06_compile` em `md-assets` orquestra compilers de assets, mapas, eventos e batalha num CLI e num header C agregado. O `md07_compile` de áudio permanece um passo separado. Isso é uma base concreta reutilizável, mas ainda não é um exportador AOT completo dirigido pelas referências semânticas de um projeto: `md06_compile` escolhe assets por nomes fixos, monta mapas/eventos e a base de batalha na própria implementação e emite headers C, enquanto a ROM mantém layouts, textos e seleção de cena específicos da demonstração.

`Presentation IR` completa, `Target IR` e UI declarativa compilada a partir do projeto permanecem propostas. O branch desta auditoria contém protótipos executáveis de envelope `SGD Game Package`, payload declarativo `PRES` com tabelas `STYL`/`BIND`/`STRS`, CLI AOT de snapshot que usa `ProjectSession` e consumidor C host-side. O CLI empacota `project_inspect` como seção `PINF`, listas completas paginadas de mapas/atores/catálogos tipados como `CATL`, party inicial tipada em `PTY1`, e IDs/revisão do Project Core em `MANF`; ainda não é uma Semantic IR serializada, não consome `md06_compile` e não chega ao runtime SGDK. Não há prova que compile duas configurações de batalha distintas pelo mesmo runtime sem editar C.

## Evidências por fronteira

| Fronteira | Implementado e observado | Lacuna para o objetivo |
| --- | --- | --- |
| Source Model / importação | `integrations/md-ir/src/reader.rs` abre `ProjectSession` do `sgd-maker-project-core` e constrói `IrDocument`. O Project Core é a origem semântica compartilhada na main. | `integrations/md-ir/src/lmu_events.rs` contém leitura própria de chunks/eventos LMU; `integrations/md-map/src/audit.rs` também lê cabeçalho/chunks LCF. A semântica de evento e mapa não está toda consolidada no Core. `System.party` ainda não é catálogo tipado, mas agora o relatório semântico de inspeção do Project Core preserva party configurada, lista vazia e default Actor 1, com diagnóstico para IDs ausentes/inválidos. A integração ao `IrDocument` ainda depende de coordenação com o workspace MD e comparação diferencial. |
| Semantic IR | `integrations/md-ir/src/model.rs` define `IrDocument`, `IrMap`, eventos, atores, habilidades, itens, classes, estados, inimigos e tropas. `reader.rs` inclui diagnósticos e dados do Project Core. | A existência desses tipos não comprova cobertura integral, serialização estável/versionada, identidade/revisão suficiente para todos os recursos, nem semântica completa para exportação. Não adicionar tipos SGDK/VDP à Semantic IR. |
| Compilação AOT | `md-assets/src/bin/md06_compile.rs` é um orquestrador parcial: chama compilação de mapas, eventos e batalha, agrega os codegens em `md06_assets.h` e grava relatório de orçamento/proveniência. Os crates emitem codegen C e bytecode determinístico por domínio. | O CLI não é exportador completo de projeto: asset names são fixos, mapas e evento da demo são montados em código e `battle_doc` é um `IrDocument` sintético com Alex/Goblin/PoisonStrike. `md-audio/src/bin/md07_compile.rs` é separado e gera score/items padrão. Não existe artefato único versionado que inclua esses outputs, manifeste inputs/diagnósticos e seja validado pelo runtime. |
| Assets e mapas | `md-gfx/src/inventory.rs` resolve inventário e `md-assets/src/resolver.rs` resolve/decodifica assets; `md-map` possui tipos compilados e relatório de orçamento. | O compilador `md06_compile` ainda escolhe recursos por nomes como `Exterior`, `Actor1`, `Male Hero A`, `Goblin`, `Grassland`, `System` e `System2A`. A flag `--require-real-assets` exige arquivos reais, mas não demonstra seleção pelas referências semânticas usadas pelo jogo. A cena `Village` e camadas de demonstração permanecem codificadas no runtime MD08. |
| Batalha | `md-battle/src/compiler.rs` contém `CompiledBattleSet`, `CompiledBattlerActor`, `CompiledSkill`, `CompiledEnemy` e `CompiledTroop`; os testes do crate cobrem compilação de domínio. | `md05_compile` inclui caminho `synthetic_battle_doc` e construtores de herói/Goblin. A demonstração C mantém textos de comando fixos. O trabalho dirty MD08 adiciona navegação/layout, mas não prova que os registros compilados de duas fixtures cheguem ao mesmo runtime sem código C específico. |
| Party inicial | A party inicial é configurada em `System` no LDB. O Project Core agora emite `initial_party.actor_ids` com `source` (`database_system` ou `default_actor_one`), preserva lista explícita vazia e diagnostica IDs inválidos ou sem ator correspondente. O pacote tem seção `PTY1` schema 1, encoder/decoder Rust e leitor C host. | O campo ainda não foi incorporado ao `IrDocument` da worktree MD08. O CLI o exporta como seção obrigatória do pacote snapshot, mas o runtime SGDK não lê `PTY1`. `TroopMember` descreve formação de batalha, não party inicial de exploração. Fonte do default: [EasyRPG liblcf update](https://blog.easyrpg.org/2019/03/). |
| Áudio | `md-audio` contém inventário e conversão VGM/SFX. | O CLI `md07_compile` observado gera inventário/faixas `default_*`; não demonstra ingestão da trilha de áudio referenciada por cada projeto e empacotamento de recursos variados. |
| Presentation/UI | O runtime desenha sprites, caixas, texto, barras e menus com APIs SGDK; a worktree MD08 ativa adicionou `battle_layout.c/.h` e teste C de geometria 1v1, 3v2 e 4v4. Esta branch tem schemas host `PRES` v1/v2 e referências `STYL`/`BIND`/`STRS` em Rust/C, mais `sgdp_ui_compile`: um frontend JSON de autoria que compila duas cenas versionadas para seções SGDP e valida referências no host. O golden `testdata/ui-presentation-v1.sgp` tem 394 bytes e SHA-256 `4bdc08a64f171a65e1c02ecf07ed88e71997a84796cd3db85bbf39dcfdbbd301`; o CI compara bytes compilados com ele. | O documento JSON ainda não é derivado da Semantic IR nem do projeto RPG Maker, e o pacote não chega ao runtime SGDK. Faltam transformações semânticas/temas/recursos a partir das fontes reais, cursor/clipping/renderização e comparação dos layouts no console. |
| Target/backend | Orçamento VDP e codegen SGDK existem em crates separados. | Não há `Target IR`/contrato de backend versionado observado que descreva capacidades, limites e referências antes da geração SGDK. Não promover tipos de hardware para dentro da IR semântica. |
| Pacote e runtime | Runtime C está dividido em `event_vm`, `battle_fsm`, `save_sram` e `main`; headers gerados fornecem dados estáticos à ROM. O branch desta auditoria implementa envelope Rust/C, Manifest v1, CLI Project Core e schemas host `PRES`, `STYL`, `BIND`, `STRS` e `PTY1`; `PINF`/`CATL` carregam snapshot JSON e `PTY1` party inicial tipada. | O protótipo não está ligado ao exporter `md06_compile`/`md07_compile` nem ao runtime SGDK; `PINF` e `CATL` não constituem Semantic IR estável/versionada e schemas binários dos demais domínios ainda não foram definidos. Não há persistência de save versionada neste pacote nem prova em ROM. |
| Reprodutibilidade e compatibilidade | Crates têm workspaces/testes próprios; MD08 tem build SGDK e capturas BlastEm. O pacote AOT tem workflow host dedicado para fmt, Clippy, testes Rust e leitor C. | Os demais workspaces MD não fazem parte da CI raiz nem têm workflow próprio observado. O checkpoint local da sessão MD08 registra uma build temporária e um Test Play de batalha, mas declara que ainda faltam duas builds limpas, segunda fixture e prova de mesmo runtime. Não há compatibilidade integral demonstrada. |

## Hardcoding observado no runtime MD08

Na worktree dirty MD08, `experiments/md08-real-rtp-graphics/src/main.c` ainda seleciona `md08_village_bg_*`/`md08_shrine_bg_*`, mantém o texto `PoisonStrike (Battle 4MP)`, carrega arrays `md08_*` específicos e chama `battle_start_with_party` com um troop index e seed fixos. `event_vm.c` consome `md04_bytecode` e `md04_string_blob` compilados para a demo. `battle_fsm.c` contém política de seleção de ação/target e ligação direta aos arrays `md05_*`. Isso prova runtime funcional para a demonstração, não um runtime parametrizado por pacote.

O fluxo atual do Makefile confirma a divisão: `md06_compile` gera `build/md06_assets.h`; `md07_compile` separado gera recursos de áudio/inventário; SGDK compila o projeto C e incorpora ambos. `md06_compile` compõe codegens existentes, mas seus dados de mapa/evento/batalha e nomes de domínio ainda não vêm todos de uma compilação end-to-end da Semantic IR real.

O patch dirty também troca o menu de batalha para navegação 2×2, adiciona estados de seleção de habilidade/item e define layout geométrico. Essa evidência é limitada à worktree ativa, ainda não é commit/CI, e não altera a conclusão sobre falta de um pacote end-to-end.

## Contratos existentes e contratos ainda a propor

1. **Semantic IR versionada:** preservar IDs, referências, semântica e proveniência da origem; tipos independentes de SGDK/VDP. Diagnósticos de incompatibilidade ficam explícitos.
2. **Presentation IR:** cenas, tema, formação, recursos, posições relativas, janelas, textos, listas, cursores, barras, retratos, animações e bindings com IDs estáveis. Layout estático calcula-se no host; execução só atualiza bindings dinâmicos.
3. **Target IR:** capacidades e decisões específicas do Mega Drive, incluindo paleta/tiles/VRAM/DMA/sprites/scanline/ROM/RAM, referenciando Semantic e Presentation IR por IDs; nunca redefine semântica de origem.
4. **SGD Game Package:** o envelope wire v1 e o Manifest v1 têm protótipo executável abaixo, com magic, versões, capabilities, tamanho, tabela de seções tipadas, IDs/offsets, alinhamento, big endian e checksums. Ainda faltam schemas dos domínios, integração ao exporter, referência validada seção por seção e execução pelo runtime. Rust escreve campos individualmente; o consumidor C não interpreta structs nativas Rust.
5. **Compilador declarativo de UI:** `sgdp_ui_compile` agora prova um frontend host JSON versionado para `PRES`/`STYL`/`BIND`/`STRS`; JSON é lido somente no host e o resultado é SGDP binário validado. Este frontend é um contrato de compilação intermediário, ainda não uma projeção gerada da Semantic IR.
6. **Runtime modular:** renderer/UI, Scene Manager, Map Runtime, Event VM, Battle FSM, áudio, SRAM, input e Resource Manager consomem o pacote. Seleção estática pode remover módulos não usados; código crítico fica nativo e não depende de parser JSON/XML no console.

Os schemas de domínio, versionamento de cada seção e limites de pacote ainda precisam ser fechados com a prova vertical e medições. O protótipo do envelope não declara esses contratos de domínio como implementados.

### Wire format v1 (protótipo executável; schemas de domínio em aberto)

Para tornar o gate testável, a primeira candidata usa serialização explícita big endian e alinhamento de 4 bytes; Rust escreve cada campo com conversões explícitas e C lê byte a byte, sem `fwrite(struct)`/casts de structs nativas.

| Offset | Tamanho | Campo |
| ---: | ---: | --- |
| 0 | 4 | Magic ASCII `SGDP` |
| 4 | 2 | Versão major |
| 6 | 2 | Versão minor |
| 8 | 4 | Flags/capacidades requeridas |
| 12 | 4 | Tamanho total do pacote |
| 16 | 4 | Offset da tabela de seções (v1: 32) |
| 20 | 2 | Quantidade de seções |
| 22 | 2 | Tamanho da entrada de seção (v1: 28) |
| 24 | 4 | CRC-32 do payload/diretório `[32,total_size)` |
| 28 | 4 | CRC-32 dos bytes do cabeçalho `[0,28)` |

Cada entrada de 28 bytes contém `type: u32` (FourCC), `schema_version: u16`, `flags: u16` (bit `required`), `id: u32`, `offset: u32`, `length: u32`, `alignment: u16`, `reserved: u16` e `crc32: u32`. IDs são únicos dentro do tipo. Offsets referem-se ao início do pacote, começam depois da tabela, são alinhados ao valor declarado e não podem se sobrepor. Entrada é ordenada por `(type,id)`; padding é zero. CRC usa CRC-32/ISO-HDLC (reflected polynomial `0xEDB88320`, init/xorout `0xFFFFFFFF`). O CRC do payload/diretório cobre `[32,total_size)`; o CRC do cabeçalho cobre `[0,28)`; o CRC por seção cobre exatamente `[offset,offset+length)`. A entrada v1 requer tamanho de arquivo exatamente igual a `total_size`. Seções desconhecidas podem ser ignoradas somente quando `required=0`; desconhecidas requeridas são erro. Versão major incompatível, faixa fora do arquivo, overflow, CRC inválido, alinhamento não suportado, flags desconhecidas, duplicata de `(type,id)` ou reserved não zero são rejeitados antes de qualquer referência ser usada.

A seção `MANF`, ID `0`, required e schema de seção `1`, tem payload `SGMF`, schema `u16=1`, source engine FourCC, target backend FourCC, versão do compilador (3×`u16`), tamanho de `project_id` e `source_revision` (`u16` cada), reservado `u16=0`, seguido pelos tokens ASCII. Cada token deve ter 1–1024 bytes imprimíveis; os valores de identidade/revisão do Project Core são transportados como opaque tokens, sem redefinir seu algoritmo. Capabilities ficam no header do pacote. Rust e C validam o tamanho exato, versão, reservado e caracteres.

O Manifest v1 do protótipo carrega tokens de identidade e revisão da origem, versão do compilador, backend e validação de capacidade pelo cabeçalho. O algoritmo dos tokens continua sob responsabilidade do Project Core. As seções de dados ainda precisam de schemas próprios e IDs estáveis; referência a seção ausente deve ser erro. Limite de pacote e limite por seção dependem da ROM alvo e precisam ser medidos nas duas fixtures. Este candidato não define serialização de save SRAM: save schema e migração têm versão própria. Compatibilidade minor só é permitida para campos opcionais ou seções opcionais preservando o significado major.

**Status:** implementado como protótipo `integrations/md-package`, ainda sem adoção pelo runtime. `scripts/check-rust-c.sh` roda testes Rust e compila consumidores C11 com warnings como erros; valida o exemplo sintético, exporta a fixture CI LCF pelo Project Core, lê MANF/PINF/CATL/PTY1 no C, verifica exportações repetidas byte a byte e compara o wire format com `testdata/package-v1.sgp`; também rejeita destinos dentro do projeto, symlinks e colisões de caminho pacote/relatório. Testa CRC conhecido, Manifest, capabilities, required/optional, versão maior, checksum, trailing bytes, overlap, offset fora da faixa e padding. `PTY1` v1 contém source e IDs positivos da party inicial, com validação do default Actor 1 e das referências pelo diagnóstico do Project Core. Próximo gate: incorporar party e demais dados à Semantic IR versionada, integrar assets/compiladores e ler o pacote sob SGDK. A compatibilidade de CPU 68000/SDK e o limite máximo de ROM continuam não verificados.

## Prova vertical que libera implementação mais ampla

Preparar duas fixtures descartáveis declarativas sem ativos privados novos: três atores/dois inimigos/System A e outra composição com personagens/inimigos/System B. Usar a mesma versão do compilador e o mesmo runtime SGDK, sem alterar C entre exports. O teste deve demonstrar: mudança de formação/tema/habilidades produz mudanças somente nos dados do pacote; ambos os pacotes passam o mesmo decoder C; seleção de alvo, ação e resultado são dirigidos pelos dados; alteração de um campo seguido de recompilação aparece na ROM; diagnósticos recusam IDs/offsets/versões inválidos; hashes das origens permanecem iguais.

Artefatos mínimos: manifests legíveis de cada fixture, pacote binário e dump de seções, ROM e SHA-256 por fixture, logs/versões, capturas equivalentes do runtime, teste Rust produtor, teste C consumidor e relatório de memória. Não editar manualmente o runtime entre builds. BlastEm comprova somente execução nesse emulador; outro emulador/hardware permanece gate separado.

## Continuidade por DAG — fatias executáveis

A agenda é por tarefa e recurso, não por goal monolítico. A tarefa de implementação MD08 permanece `WAITING_LOCK` enquanto a sessão titular possui `megadrive`; isso não impede trabalho isolado sem conflito. O probe é apenas uma fotografia: antes de editar, a tarefa precisa adquirir seu bundle real. Uma worktree diferente, por si só, não libera o mesmo recurso lógico.

| Fatia | Escopo permitido nesta faixa | Dependências/gate | Lock |
| --- | --- | --- | --- |
| AOT audit/evidence | Revisar código e provas já existentes; mapear fronteiras, dependências, formatos e gaps nesta auditoria/checkpoint. Não editar os módulos MD08 ativos. | Pode avançar paralelamente; fatos de checkout concorrente identificados como observação local e datada. | `aot-runtime` + `shared-architecture` |
| Package host contracts | Evoluir somente schemas e testes do workspace `integrations/md-package` em sua worktree, desde que não altere ABI/runtime compartilhado. | Requer revisão contra MD08/IR; qualquer contrato compartilhado ou integração ao runtime aguarda titular e `megadrive`. | `aot-runtime` + `shared-architecture`; `megadrive` para ABI/integration |
| Semantic IR integration | Incorporar dados de origem na IR e resolver importação/paridade. | Aguarda `parser-consolidation` e evidência diferencial; não criar parser concorrente. | `shared-architecture` + `megadrive` |
| Vertical runtime proof | Exportar duas fixtures e consumir ambos pacotes com o mesmo C/SGDK. | Depois de IR e contratos aprovados; mesma base C entre as builds e QA isolada. | `megadrive` + `shared-architecture` |
| Hardware and compatibility | Medir limites e executar matriz de plataformas. | Depois da prova vertical; cada plataforma recebe evidência separada. | `homologation` e locks de alteração que forem necessários |

Assim, um goal superior segue ativo enquanto existir fatia independente `READY`/`IN_PROGRESS`. Use `WAITING_LOCK` apenas na tarefa conflitante, `WAITING_DEPENDENCY` nas descendentes e `BLOCKED` somente após demonstrar que alternativas seguras se esgotaram. A classificação do scheduler não é execução nem prova de aceite.

## Ordem e dependências

1. Fechar os gates gráficos/funcionais de MD08.00-A sem reabrir P0; manter a prova de layout atual separada da homologação completa.
2. Concluir MD08.02 e a prova vertical de batalha como etapa inicial de dados: extrair da IR battle actors/troops/skills/items e a Presentation de batalha, sem nomes Alex/Goblin/PoisonStrike fixos.
3. Definir Semantic/Presentation/Target IR a partir dos campos realmente requeridos por duas fixtures; validar diagnósticos e referências antes de gerar.
4. Especificar e testar o pacote de forma versionada Rust↔C; portar um domínio por vez, mantendo headers antigos como comparação até paridade comprovada.
5. Generalizar assets/mapas/áudio e consolidar exportador read-only. Remover leitores LCF duplicados só após paridade diferencial com Project Core.
6. Medir ROM/RAM/VRAM/stack/DMA/sprites/CPU/áudio/SRAM e adicionar CI própria aos workspaces MD restantes quando os respectivos contratos forem deliberadamente ampliados.

## Gates e estado

| Requisito | Estado atual | Evidência necessária |
| --- | --- | --- |
| Semantic IR reutilizada e sem hardware | Parcial | Cobertura e proveniência versionada; teste de invariância sem dependência backend. |
| Presentation IR e UI declarativa | `IN_PROGRESS` — codec/decoder host v1/v2 e frontend declarativo JSON→SGDP implementados | Rust compila duas cenas v1/v2; consumidor C host valida schemas e referências. Falta derivar os dados da Semantic IR/RPG Maker e executar/renderizar ambos no runtime SGDK. |
| Target IR/backend SGDK | `NOT_IMPLEMENTED` como contrato | Capacidades e limites testados fora da Semantic IR. |
| Pacote versionado Rust↔C | `IN_PROGRESS` — envelope/produtor Rust/leitor C host implementados no branch de auditoria | Golden v1 versionado e smoke host aprovados; faltam versionamento minor/compatibilidade, schemas e referências de domínio, build SGDK e integração exporter/runtime, além de testes no target. |
| Runtime modular orientado por pacote | `NOT_INTEGRATED`, demo-specific | Mesmo runtime SGDK consumir dois pacotes válidos sem edição manual e executar cenas/batalha. |
| Primeira prova AOT de duas fixtures | `NOT_RUN` | ROMs reproduzíveis, alteração de dado observável, hashes e Test Play no BlastEm. |
| Métricas do hardware | Parcial/incompleto | Medição real por fixture e relatório com método e ferramenta. |

### Presentation payload schemas v1 and v2

O pacote SGDP tem descritores `PRES` versionados. Schema 1 (`PUI1`) aceita `Window`, `Text`, `Sprite`, `Gauge` e `List`; schema 2 (`PUI2`) mantém o layout fixo do descritor e acrescenta `Cursor`, `Portrait`, `Menu`, `Dialogue`, `Indicator` e `Animation`. O produtor Rust e o leitor C despacham pelo schema da seção; leitor v1 rejeita os tipos introduzidos em v2. Cada componente carrega ID, alinhamento, retângulo lógico, `style_id`, `binding_id` e `content_id`. O C lê views sobre bytes validados e não depende de layout de struct Rust.

O fixture de wire carrega duas cenas diferentes: `PRES` ID 0/schema 1 e ID 1/schema 2. Rust e C validam os 11 tipos em v2 e o limite de compatibilidade v1. Os schemas host `STYL`, `BIND` e `STRS` têm codecs e referências cruzadas validadas. Isso prova somente o contrato de bytes e o decoder host; não compila descritores a partir da Semantic IR, não calcula layout a partir de dados do jogo, não resolve bindings dinâmicos e não desenha com SGDK. A UI declarativa gerada segue incompleta.

### Gate de integração entre workspaces

O experimento de dependência direta do pacote em `sgd-maker-md-ir` não pode ser compilado nesta branch: `integrations/md-ir/Cargo.toml` não existe em `main@fcc2a371f25bbb38a3548ae7d23a2641129ed148`; `md-ir` está em uma worktree/branch independente. O experimento foi revertido sem alterar os arquivos anteriores do pacote. Para incluir Semantic IR no SGDP, a integração de workspace/crate deve ser deliberada e coordenada com a branch MD08, com CI para ambos os workspaces e contrato de versionamento. Até isso ocorrer, `PINF` e `CATL` permanecem snapshots de inspeção/catálogo e não podem ser renomeados como Semantic IR.

## Limites desta auditoria

É uma auditoria de repositório e teste isolado do wire container, não teste de runtime completo. Não houve build SGDK, Test Play, análise de áudio ou medição de hardware. Não foi verificado aqui o conteúdo integral de todos os outputs de cada CLI; resultados negativos permanecem lacunas, não prova de inexistência universal.
