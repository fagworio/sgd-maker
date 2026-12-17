# ADR 0020: Propostas contextuais tipadas de personagem

- Status: accepted
- Data: 2026-12-16
- Escopo: R10.02, comparação read-only de personagens

## Contexto

O contrato Proposal já aceitava `character`, mas seus atributos eram um objeto
aberto e não havia validação contextual para referências a classes, habilidades,
equipamentos ou recursos. R10.01 adicionou catálogos LDB tipados e seletivos,
sem que isso autorizasse reserialização ou escrita.

## Decisão

Preservar o contrato conceitual e retrocompatível de `character` e acrescentar
campos opcionais:

- `attributes.attribute_profile`: perfil balanceado de exploração/suporte,
  nível de referência, seis atributos observados e ajustes propostos limitados
  a -20…20 por cento;
- `database_references`: pares tipados de categoria/ID com finalidade textual;
- `resource_references`: nomes exatos de recursos existentes no snapshot.

O JSON Schema valida forma, intervalos e enums. O MCP confere `base_actor_id`,
categoria/ID em `ProposalContextIndex.database_record_ids` e recurso em
`asset_values`. As evidências podem citar `database_record_read` como
`category:id` e `asset_list` pelo valor exato. Uma referência válida significa
somente que o registro existe no snapshot. Ela não atribui classe, ensina
habilidades, equipa itens ou prova compatibilidade em batalha.

## Evidência de projeto

No snapshot consistente do `SegaMegaDriveMaker` (`project_id`
`sha256:8421dddcc9817a7f69faacb5a81cab548ef33273e5fcc00bd292f0b3259828f`,
revisão `sha256:6c7a1305874810e979cfa9d32c58af46013d8b2b4648e6917242b9dbc896244e`),
Fiona (ator 13) foi escolhida como comparação. No nível 50, seus valores são
HP 2050, SP 190, ataque 227, defesa 241, agilidade 225 e espírito 229. O ator
tem `class_id: 0`; portanto nenhuma classe é atribuída ou inferida. `Hero A`
(classe 1) é apenas uma opção de catálogo para revisão humana. Fiona tem arma
Club (equipamento 17), armadura Leather Armor (55) e gráfico `Actor2`, índice
7. O inventário paginado de assets contém `Actor2`. As habilidades selecionadas
como referências de suporte foram Heal I/II (36/37), Cure I/II (42/43), Sleep
(55), Silence (52), Armor Bless (60) e Weapon Bless (58). Esses registros
confirmam disponibilidade no banco consultado, não a progressão que teria uma
personagem futura.

O conceito “Exploradora das Ruinas” permanece experimental. A memória R09
aprovada sobre ruínas de origem desconhecida orienta somente o tema; não torna
esta personagem um fato canônico. Nenhum LDB ou outro arquivo do jogo foi
alterado. A sessão MCP normal deste Desktop não anunciou as ferramentas LDB;
leituras e validação de referência foram realizadas por um processo release
independente read-only, no mesmo snapshot autorizado.

## Consequências e limites

- R10.02 valida propostas conceituais e não cria/aplica atores.
- O perfil percentual é uma sugestão experimental, não uma fórmula do RPG
  Maker; requer revisão humana e futura validação de balanceamento.
- Campos não publicados pelo catálogo são desconhecidos, não ausentes.
- A investigação inicial R10.03 foi ampliada pelo protótipo buffer-only descrito
  abaixo; a alteração de `RPG_RT.ldb` continua sem contrato transacional. O
  Transaction Store só aceita `MapNNNN.lmu` na raiz, logo qualquer operação LDB
  exigirá allowlist tipada, proteção de concorrência/revisão, bundle, backup,
  rollback, recovery e readback próprios.
- A fonte versionada de liblcf 0.8.1 confirma que `rpg::Actor::name` é
  `DBString`; o tipo declara `size_type = uint32_t`, o que é apenas o limite
  representável pelo modelo da biblioteca, não um limite homologado do editor.
  `LcfReader::ReadString(DBString&, size)` converte os bytes nativos para UTF-8
  pelo encoder selecionado; `LcfWriter::Write(DBString)` converte de volta.
  Mais importante, `Struct<S>::ReadLcf` chama `Skip` para tags não reconhecidas,
  enquanto `Struct<S>::WriteLcf` emite apenas as entradas do mapa de campos
  conhecido. Portanto editar e salvar o modelo liblcf pode descartar campos LCF
  desconhecidos do registro Actor. Fontes: [actor.h](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/generated/lcf/rpg/actor.h), [dbstring.h](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/lcf/dbstring.h), [reader_struct_impl.h](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/reader_struct_impl.h), [reader_lcf.cpp](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/reader_lcf.cpp), [writer_lcf.cpp](https://github.com/EasyRPG/liblcf/blob/92c4450a1bc1acb58bd02bbb99b57e5036919cdf/src/writer_lcf.cpp).
- Na revisão liblcf 0.8.1, `lcf2xml` usa encoding do sistema por padrão e aceita
  substituição via `--encoding` ([release notes](https://github.com/EasyRPG/liblcf/releases/tag/0.8.1)).
  `inspect::run_lcf2xml` passa esse argumento somente quando Project Core
  conhece encoding efetivo. Neste projeto a codificação não está verificada,
  portanto a leitura textual de nome não comprova a sequência de bytes LCF.
- Nenhuma escrita em LDB será habilitada antes de demonstração versionada de
  preservação binária de campos/chunks não afetados, codificação efetiva do
  nome, leitura independente e abertura/Test Play no RPG Maker original.
- **Resultado R10.03 (2026-12-16):** o editor Steam 1.1.2.1 aceitou `Explorador Q`
  (12 caracteres ASCII) e rejeitou a 13ª letra no campo Name de Actor 1 em clone
  QA; isso não estabelece o limite em bytes/caracteres para outras codificações.
  O salvamento pelo editor alterou o nome `Brian` → `Explorador Q`, incrementou
  `System.save_count` de 2681 para 2683 e atualizou no LMT o título `Picture
  Tutorial` → `SGD Maker QA Fixture`. Esses efeitos ocorreram apenas na cópia
  descartável e mostram que a gravação do editor não é uma medição isolada do
  serializador do SGD Maker.
- O Project Core possui agora um protótipo exclusivamente em memória,
  `replace_actor_name_ascii`. Ele requer nome anterior exato, ID de ator único,
  ASCII sem controles e até 12 bytes; audita o LDB de saída e compara hashes dos
  demais chunks, inclusive chunks desconhecidos aninhados e de raiz. Testes
  sintéticos cobrem o caminho positivo e entradas inválidas/conflitantes. Um
  teste opt-in no LDB QA real passou para `Brian` → `Explorador Q`, sem gravar o
  resultado em arquivo. O protótipo não está ligado a writer, Proposal,
  ChangeSet, Transaction Store, CLI ou MCP.
- A evidência de encoding continua inconclusiva: o ensaio de nome usou somente
  ASCII. `lcf2xml`/liblcf 0.8.1 converteu o LDB para XML bem formado com
  `--encoding 1252`, enquanto forçar UTF-8 produziu XML inválido; isso não
  comprova que Windows-1252 seja a codificação efetiva do editor/runtime. Uma
  amostra acentuada criada e relida pelo editor/runtime continua necessária.
- **Evidência posterior de encoding (2026-12-16):** em uma segunda cópia QA,
  RPG Maker 2003 Steam 1.1.2.1 salvou o campo de nome `João–Ç` como bytes
  `4a 6f e3 6f 96 c7`; após fechar/reabrir o editor e executar Test Play, o
  runtime exibiu `João–Ç` via `\N[1]`. Isso identifica Windows-1252 para o
  campo/amostra nesse ambiente, não para todos os campos LDB ou LMU. O editor
  ainda mostrou aviso de projeto criado por versão mais nova. O salvamento
  também alterou `System.save_count` e título LMT, então não prova o writer do
  SGD Maker.
- `replace_actor_name_windows_1252` foi adicionado como primitivo exclusivamente
  em memória. Ele exige conversão sem perda, texto representável, valor anterior
  exato, ID único e preserva fingerprints dos chunks não selecionados. Um teste
  opt-in sobre o LDB QA real salvo pelo editor mudou `João–Ç` para `Guardiã`
  somente no buffer.
- **R10.04-A:** `database.actor_name.replace` agora é reconhecida no contrato
  ChangeSet e no preview Project Core/MCP. A operação exige que ID, nome atual
  e nome proposto coincidam com a Proposal, e que a prova Windows-1252 esteja
  ligada à revisão atual. O preview lê `RPG_RT.ldb`, retorna hashes/diff e
  permanece `write_applied=false`, `staging_status=not_staged`; teste sintético
  confirma que projeto sem prova de encoding é recusado e que o arquivo não
  muda. A skill/plugin 0.3.22 explica essa fronteira.
- **R10.04-B:** o Transaction Store aceita staging e transação somente para
  `database.actor_name.replace` em `RPG_RT.ldb`. Recalcula o arquivo planejado
  a partir dos bytes originais, liga o alvo ao ID/nome anterior/novo e à prova
  de Windows-1252, e usa o journal, backup, substituição atômica, readback,
  recovery e Undo existentes. O MCP exige `--write-root` idêntico à cópia
  descartável marcada antes de permitir staging. Operações genéricas no LDB,
  outros arquivos e projetos reais continuam bloqueados.
- Testes sintéticos em diretórios temporários cobrem stage, adulteração,
  apply e Undo com restauração exata dos bytes e revisão. Em R10.05, o ciclo
  QA real `tx-9fa237a41921d9e64ae5051c` também passou por liblcf 0.8.1 readback,
  autorização QA_AUTOMATIC, apply atômico com backup/readback e Undo oficial;
  a LDB voltou ao hash inicial `sha256:f5a4d9cc…30885cde`.
- O clone não foi aberto no editor nem executado em Test Play nesta transação:
  a janela do RPG Maker 2003 1.1.2.1 apareceu no Xephyr `:100`, mas o seletor
  `Open Project` mostrou conteúdo preto e não permitiu escolher o clone. O
  editor vazio foi fechado sem salvar. Por isso, R10.05 permanece parcial, não
  homologada.
- O preflight comparou 48/48 hashes da raiz transacional, 47/47 da fixture-base
  e 7/7 do projeto original sem diferenças. O limite de nomes acentuados e
  recovery após reinício continuam sem comprovação. Uma conexão MCP Desktop com
  staging root diferente não encontrou o journal (`encoding_lineage_gap`);
  um processo MCP release independente com a raiz/staging exatos completou o
  Undo oficial. Projetos reais permanecem sem escrita.


### Complemento da homologação R10.05 (2026-12-16)

O bloqueio visual foi resolvido sem reabrir a raiz transacional. Criei uma cópia
descartável de validação a partir da fixture de runtime já usada para o ensaio
de encoding e copiei para ela, sem transformação, o arquivo `after.lmu` (LDB)
exato produzido e aplicado pela transação `tx-9fa237a41921d9e64ae5051c`.
O SHA-256 no bundle e na cópia foi
`1e065add6bc22ff1967877f9b98c952651a7e57bf1bb85a9d88c7eb83d72d8a5`.

Com `RPG_RT.exe TestPlay Window` do runtime original, Wine 10.0 no Xephyr `:100`,
o evento de ação existente em Map 2 exibiu `Runtime actor name: Explorador Q`
por meio do escape nativo `\N[1]`. A evidência é
`~/.local/share/sgd-maker/qa-fixtures/experiments/r10-05-runtime-name-20261216/evidence/runtime-after-focus-check.png`
(SHA-256 `72043fcd96a91b6a3548be7b35e8bc7c719dc7660d15201f444a3184e2f2b752`).
O ensaio foi feito só no display dedicado; o arquivo de runtime e os eventos
não foram editados.

Após fechar o runtime, os 48/48 arquivos da cópia de validação corresponderam
ao estado derivado esperado. O experimento de runtime que serviu de base ficou
48/48 intacto; a fixture-base, 47/47; a raiz transacional, 48/48; e o projeto
original, 7/7. A raiz transacional continua `undone` com o LDB no hash original
`f5a4d9cc…30885cde`.

**Status:** R10.05 está PASS para a operação única `database.actor_name.replace`
do ator 1 (`Brian` → `Explorador Q`, ASCII, 12 caracteres) em cópia QA. Isso
comprova o ciclo transacional e a exibição textual dessa alteração no RPG Maker
original. Não comprova escrita geral em LDB, criação de atores, recovery após
reinício nem limite para nomes acentuados; esses gates permanecem separados.

### Complemento R10.06 — criação em memória do ator em branco

O RPG Maker 2003 Steam 1.1.2.1 criou o ator 2 em branco numa cópia QA e salvou
`Exploradora`/`Ruinas`. O protótipo `append_database_actor` gera somente o
registro de defaults observado e acrescenta o próximo ID sequencial ao buffer
LDB. Para os mesmos bytes de base e os mesmos textos, o chunk completo
`Database.actors` coincidiu byte a byte com o salvo pelo editor; lcf2xml/liblcf
0.8.1 leu o buffer com dois atores. Os registros preexistentes e seus chunks
desconhecidos são copiados literalmente.

O protótipo não é parte de ChangeSet, MCP ou Transaction Store e não grava
arquivos. O limite ASCII de 12 bytes para o título é conservador, não um limite
editorial medido. Essa evidência valida apenas o formato do registro criado em
memória; não homologa abertura/Test Play do buffer, campos adicionais ou
qualquer escrita transacional de criação. A allowlist de LDB continua limitada
à operação `database.actor_name.replace` homologada em R10.05.

### Complemento R10.06 — Proposal e preview de criação, sem staging

O contrato `character` agora permite `action: "create"` com um bloco obrigatório
`creation`, que vincula o próximo ID, nome, título e perfil de defaults em
branco. O contexto MCP exige o ID sequencial imediatamente após o maior ator do
snapshot e rejeita ID ocupado, salto de ID, atributos ou referências ainda sem
suporte. O Project Core liga esses campos à operação `database.actor.create`, à
identidade/revisão e ao hash da Proposal; o planner aplica `append_database_actor`
somente ao buffer LDB lido da sessão autorizada. O preview relata
`staging_status=not_staged` e `write_applied=false`.

Na decisão inicial desta etapa, o MCP mantinha a allowlist fechada para criação
de ator. Depois, uma evolução R10.06 passou a aceitar staging da operação
tipada somente em raiz QA descartável marcada. O Transaction Store recalcula
do LDB original, comparando a contagem
de registros e o buffer final; nessa etapa inicial, a capacidade era exercitada
somente em testes com `TempDir`, sem expor a operação pelo MCP. Testes cobrem vínculo
Proposal/ChangeSet, plano em memória e ausência de escrita, schema
incompleto/inválido, ID ocupado/saltado, campos não suportados e rejeição MCP
antes de criar bundle de staging. Um teste opt-in exporta o buffer do
preview para `TempDir` e confirma por `lcf2xml`/liblcf 0.8.1 os atores existentes
e o novo nome/título. Isso comprova readback independente do buffer sintético
produzido por `ProjectSession::change_set_plan`, mas não abertura/Test Play,
preservação real em clone nem homologação no editor. Outro teste sintético
exercita o backend Transaction Store em temporários: stage recomposto a partir
dos bytes originais e ciclo apply/undo com restauração exata. A chamada ao
registro de aprovação dentro desse teste não é aprovação humana real. R10.06
continua parcial; os gates agora pendentes são autoria pelo catálogo Codex
Desktop atualizado e homologação dos perfis opcionais no editor/runtime.

### R10.06 — referências gráficas opcionais no preview

O preview de criação aceita opcionalmente `character_graphic` e `face_graphic`,
cujos nomes e índices são ligados exatamente entre Proposal, ChangeSet e buffer
gerado. `resource_references` precisa conter uma lista textual correspondente
exatamente aos nomes selecionados; os gráficos precisam constar no inventário
do snapshot. Charset aceita índices 0–7 e FaceSet 0–8. A amostra QA observada
usava `Actor4/0` e `Actor2/8`; isso só comprova os valores estruturais da
amostra e sua presença no inventário consultado, não a disponibilidade no RTP
nem a exibição do novo ator no editor/runtime.

Esta extensão foi originalmente preview-only. O estado integrado passou a
permitir `database.actor.create` somente pelo fluxo transacional numa raiz QA
marcada. A transação específica `tx-cd5090bf08ee1bf34ac171ed` passou por apply,
readback e Undo, mas o perfil gráfico daquela operação não foi testado: o clone
de Test Play recebeu `Actor4` por edição separada. Essa evidência não libera
outras referências nem projetos reais.

### R10.06 — classe opcional no preview de ator

Uma criação experimental pode selecionar uma classe já existente por meio de
`creation.class_id`. A Proposal deve citar exatamente uma referência
`database_references` da categoria `classes` com o mesmo ID observado no
snapshot; referências adicionais, divergentes ou malformadas são rejeitadas.
O ChangeSet transporta o mesmo ID e o Project Core emite o chunk nativo
`Actor.class_id` (0x39) no buffer planejado. A ausência de classe é representada
pela ausência do campo e da referência, nunca por `null` ou ID zero.

Isso é somente suporte estrutural de preview e readback. Não altera a
allowlist MCP, não habilita staging e não comprova abertura do ator, gráficos ou
uso da classe no RPG Maker/Test Play. `Actor` tem campo `title` no schema
observado, mas não um campo geral de descrição; nível, atributos, crescimento,
habilidades e equipamentos permanecem fora deste incremento. A próxima prova
de R10.06 continua sendo abrir em clone QA um buffer gerado e confirmar o ator
no editor/runtime antes de discutir qualquer escrita transacional.

### R10.06 — limites explícitos de nível no preview

Proposal e ChangeSet podem incluir `initial_level` e `final_level` como par
opcional. Ambos devem estar no intervalo 1–99, e o nível inicial não pode
superar o final. O Project Core serializa os chunks nativos 0x07 e 0x08; o
Transaction Store revalida os limites antes de recomputar o buffer. A faixa
máxima 99 segue a documentação de diferenças do [EasyRPG Player para RM2K3](https://wiki.easyrpg.org/development/technical-details/differences-rpg-maker-2000-2003).

Um preview sintético com níveis 3/45 passou no readback liblcf. Isso não
comprova os valores no editor original nem no runtime. A extensão permanece
preview-only, a allowlist MCP para criação continua fechada, e nenhum arquivo
QA foi escrito. A homologação em clone e Test Play continua necessária.

### R10.06 — curvas explícitas de atributos

Uma Proposal e um ChangeSet de criação podem levar, opcionalmente, seis curvas
explícitas (`max_hp`, `max_sp`, `attack`, `defense`, `spirit`, `agility`),
cada uma com 99 pontos para os níveis 1–99. O encoder escreve os vetores
sequencialmente no chunk nativo `Actor.parameters` (0x1f), como valores
little-endian `int16`. Se o campo não for informado, mantém-se a serialização
prévia de defaults em branco. A Proposal e o ChangeSet devem conter exatamente
os mesmos valores. A camada MCP valida forma, contagem e representabilidade;
Project Core e Transaction Store repetem as verificações ao planejar e
recompor.

O limite atual para curvas explícitas é 1–9999, conforme a ajuda do RPG Maker
2003 instalada no ambiente QA. Isso documenta os valores de parâmetros no
editor, mas não comprova por si só a aceitação de curvas produzidas pelo SGD
Maker nem seu comportamento em runtime. Não se calcula automaticamente uma
curva a partir de uma estatística de um único nível. Curvas ainda não passaram
por abertura no RPG Maker original e Test Play.
`database.actor.create` pode ser staged somente pelo fluxo transacional em uma
raiz QA descartável marcada; isso não libera projetos reais. A transação
`tx-cd5090bf08ee1bf34ac171ed` passou por approval/apply/readback e foi desfeita
oficialmente com hash original restaurado. Essa evidência cobre aquele ator e
perfil, não curvas customizadas, classes/equipamentos ou escrita genérica. A
extensão não inicia R10.07.

### R10.06 — equipamento inicial no preview

Proposal e ChangeSet podem vincular `initial_equipment` aos IDs existentes de
arma, escudo, armadura, elmo e acessório. Cada ID precisa aparecer exatamente
uma vez em `database_references` como `equipment`, e o tipo do registro no
snapshot precisa corresponder ao slot nativo. O encoder preenche os cinco
inteiros little-endian do chunk `Actor.initial_equipment`; slots omitidos
permanecem zero. Na revisão QA consistente, `actor_read(1)` retornou equipamento
17/44/55/67/0; liblcf identificou os IDs 17/44/55/67/76 como tipos nativos
1–5, e o teste do buffer leu os cinco slots 17/44/55/67/76 por liblcf 0.8.1.

O readback é sintético e não demonstra compatibilidade com editor/runtime. A
transação de criação executada depois usou defaults em branco, sem estes
equipamentos opcionais; não houve Test Play dos slots customizados.


### R10.06 — staging QA para ator em branco (2026-12-16)

O MCP passou a aceitar `database.actor.create` na allowlist de staging somente
quando o processo QA tem `--write-root` apontando para a mesma cópia marcada,
canônica e sem symlinks. O Transaction Store recomputa o LDB planejado e grava
um bundle externo before/after. Isso não escreve o projeto nem constitui
homologação do ator no editor/runtime.

No processo release com 25 ferramentas, a fixture marcada manteve identidade
`sha256:0b136ce9…fa3fdab`, revisão consistente
`sha256:0a691095…17f48fa5` e LDB inicial
`sha256:f5a4d9cc…30885cde`. A transação
`tx-cd5090bf08ee1bf34ac171ed` planeja o ator ID 2 `Exploradora`/`Ruinas` a
partir de defaults em branco. O hash planejado é
`sha256:e00a8dd3…de7d37e`; `preservation_verified=true`, readback estrutural
aprovado e liblcf 0.8.1 leu ambos os registros no `after.lmu`. O hash do LDB
na raiz permaneceu inalterado.

A função de aprovação automática mantém uma allowlist independente:
`database.actor.create` é recusada com
`qa_automatic_operation_not_authorized`, até que a operação tenha homologação
específica e autorização QA revisada. Esta etapa não registrou aprovação, não
aplicou o bundle e não abriu o ator no editor nem em Test Play. R10.06 segue
parcial e o teste funcional gerado permanece pendente.

### R10.06 — ciclo de ator em branco em QA (2026-12-17)

A transação staged `tx-cd5090bf08ee1bf34ac171ed` foi conferida e aprovada pelo
mecanismo MCP de aprovação humana para uso somente na cópia descartável marcada.
O apply oficial gravou `RPG_RT.ldb` atomicamente após validar backup; o readback
do Transaction Store, MCP e liblcf 0.8.1 confirmou o ator ID 2
`Exploradora`/`Ruinas` e a preservação de Brian ID 1. A revisão depois do apply
foi `sha256:74793ad6…a0083eb`; o LDB passou de
`sha256:f5a4d9cc…30885cde` a `sha256:e00a8dd3…de7d37e`.

O RPG Maker Steam 1.1.2.1 abriu uma cópia separada derivada dos bytes aplicados
e mostrou o ator na lista Database. O registro estava sem classe, gráficos,
habilidades/equipamento e não foi adicionado à party inicial. Test Play
confirmou apenas que o projeto inicializa; não demonstrou que a Exploradora é
selecionável ou utilizável. A abertura do editor alterou LMT e nome do projeto
somente no clone, nunca na raiz transacional. A transação foi recuperada por
um processo MCP novo sem replay e desfeita pela ferramenta oficial; o LDB
retornou exatamente ao hash inicial, o ator 2 deixou de ser listado e o clone
pós-Undo abriu no editor e no Test Play.

Assim, a operação específica `database.actor.create` passou por apply e Undo
em QA, com readback no editor. Isso não demonstra jogabilidade geral nem
homologa classe, curvas, equipamento, skills, poses ou gráficos opcionais. O
uso da Exploradora como personagem jogável requer um perfil completo e uma
nova validação em clone independente. Nenhuma permissão de escrita em projeto
real ou de aprovação automática foi concedida.

Testes sintéticos adicionais no Transaction Store confirmam que um backup
adulterado bloqueia Undo sem alterar o LDB aplicado/journal, e que dois bundles
aprovados contra a mesma revisão não conseguem aplicar duplicadamente o mesmo
próximo ID quando concorrem: uma operação aplica, a outra é recusada por
revisão obsoleta.

### R10.06 — movimento em Test Play após configuração isolada (2026-12-17)

Em um clone independente derivado do LDB aplicado, o RPG Maker 2003 Steam
1.1.2.1 foi usado para atribuir `Actor4` índice 0 à Exploradora e incluí-la na
party inicial. O Test Play original exibiu a party e, após uma entrada `Left`
enviada somente ao Xephyr `:100`, mostrou a personagem deslocada para a
esquerda no mapa. As capturas `testplay-before-left.png` e
`testplay-after-left.png` e seus hashes estão no diretório QA externo
`experiments/r10-06-playability-20261217/evidence/`.

O LDB do clone permaneceu em
`sha256:a8048a2e…a3ba08e`; a raiz transacional permaneceu desfeita no hash
original `sha256:f5a4d9cc…30885cde`, e o projeto real permaneceu no hash
pré-teste. Isso comprova movimento em campo somente após a configuração
editorial do clone. Não homologa o ator vazio sem configuração, combate,
classe, equipamento ou menu/status. R10.06 segue parcial.
