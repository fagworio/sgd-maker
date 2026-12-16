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
- R10.03 permanece investigação. `lcf_audit` mostra atores em
  `Database.actors` e campo `Actor.name` de ID `0x01`; o registry marca campos
  Actor como payload opaco. O Transaction Store só aceita `MapNNNN.lmu` na
  raiz, logo uma alteração de `RPG_RT.ldb` exigirá contrato próprio de arquivo,
  proteção de concorrência/revisão, bundle, rollback, recovery e readback.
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
