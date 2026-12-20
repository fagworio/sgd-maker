# ADR 0028 — Criação de classes e expansão de atores

- **Status:** Em validação (R10.12, 2026-12-20)
- **Escopo:** `Database.classes` (`RPG_RT.ldb`, chunk `0x1e`), registro `Class` e vínculo opcional de `Actor` a classe/equipamentos/aprendizados.
- **Decisão:** manter toda validação e serialização no Project Core Rust; usar Proposal/ChangeSet tipados e o Transaction Store existente. O MCP normal permanece somente leitura. Escrita permanece restrita ao allowlist QA em cópias marcadas.

## Evidência de formato disponível

O schema versionado do Project Core identifica `Database.classes` como array de objetos `Class` em `0x1e`. O schema de auditoria lista os campos nativos abaixo. A definição instalada de liblcf 0.8.1 confirma os tipos semânticos e os defaults da estrutura C++; isso não demonstra, por si só, os defaults produzidos pelo Editor RM2K3 nem compatibilidade do runtime. A comparação de escrita com uma classe criada no Editor e o Test Play ainda são gates obrigatórios.

| Chunk `Class` | Campo liblcf | Codificação usada no codec | Estado da evidência |
|---|---|---|---|
| `0x01` | `name` | bytes conforme encoding validado do projeto | contrato e teste sintético |
| `0x15`–`0x18` | `two_weapon`, `lock_equipment`, `auto_battle`, `super_guard` | flag BER `1`, omissão para falso | leitura tipada; omissão ainda precisa de amostra do Editor |
| `0x1f` | `parameters` | seis curvas de nível 1–99 | round-trip sintético; limites do Editor pendentes |
| `0x29`–`0x2b` | `exp_base`, `exp_inflation`, `exp_correction` | BER inteiro; correção signed serializada em int32 | codec sintético; defaults/limites do Editor pendentes |
| `0x3e` | `battler_animation` | ID BER opcional | referência validada; comportamento visual pendente |
| `0x3f` | `skills[]` (`Learning`) | array de objetos com nível e ID da skill | codec e referência tipados; aprendizado em runtime pendente |
| `0x47`/`0x48` | tamanho e `state_ranks` | BER + bytes de ranks | round-trip sintético; semântica de runtime pendente |
| `0x49`/`0x4a` | tamanho e `attribute_ranks` | BER + bytes de ranks | round-trip sintético; semântica de runtime pendente |
| `0x50` | `battle_commands` | sequência de inteiros little-endian | round-trip sintético; defaults do Editor pendentes |

Nenhuma omissão de campo acima deve ser promovida como default comprovado sem uma fixture criada/salva pelo Editor RM2K3 e readback independente por liblcf. Valores oferecidos pelo perfil do Proposal são valores explícitos do perfil de autoria, não alegações de default nativo.

## Expansão retrocompatível de ator

`database.actor.create` conserva os payloads anteriores. Os campos novos são opcionais: `class_id`, `initial_equipment` e `skill_learnings` (expostos como `learnings[]` na linguagem de autoria). Quando fornecidos, as referências devem existir e ser citadas. A elegibilidade de equipamento considera os bitsets `actor_set` e `class_set`; uma arma `two_handed` não pode coexistir com escudo inicial. A validação do MCP é antecipatória; o Project Core revalida o ChangeSet antes de gerar bytes.

## Prova de preservação e limites

- O codec anexa o novo registro sem reserializar registros prévios e preserva chunks opacos no LDB de entrada. Se um banco sintético omite a coleção `Classes` vazia, insere somente esse chunk no lugar ordenado pelo ID e faz readback estrutural.
- A fixture CI `minimal-lcf` contém agora uma `Class` sintética gerada pelo codec; seus campos coincidem com `lcf2xml` na comparação semântica. Isso não é uma amostra criada pelo Editor.
- Testes sintéticos verificam curvas, ranks, aprendizados, flags e readback estrutural.
- O Transaction Store recompõe o LDB do original, rejeita diferença entre bytes planejados e recomputados, e tem teste de ciclo QA com aplicação, recovery sem replay e undo com hash exato.
- **Atualização QA (2026-12-20):** a classe 19 `Ranger QA` e o ator 2 `RangerQA` passaram por ChangeSet, QA authorization/apply e readback MCP/liblcf numa cópia marcada e independente. O Editor RM2K3 abriu um clone derivado dos bytes aplicados e exibiu a classe, suas curvas/Heal I no nível 2/rank Poison B, o ator, classe e equipamentos iniciais. O clone recebeu o ator na party pela aba System; o Test Play original abriu Brian's House e exibiu ambos os membros. Isso não é amostra de classe criada/salva pelo próprio Editor e não demonstra os efeitos das curvas, ranks, batalha ou aprendizado em runtime.
- **Comando de batalha (2026-12-20):** após usar `Apply` do Editor no ator de teste, o RPG_RT.exe Battle Test exibiu `Attack`, `Defend`, `Items` e `Escape`. A classe foi gravada com `battle_commands=[1,3,4,5,0,-1,0]`, enquanto os registros existentes `Mage A` e `Priest A` usam os comandos `6` e `7` para categorias de magia. Como `Ranger QA` aprende `Heal I` no nível 2, o teste atual não oferece acesso comprovado à habilidade; o próximo ensaio precisa incluir um comando de magia e confirmar o uso em batalha. Não há defeito do codec demonstrado: o campo tipado já recebe e serializa os sete IDs, mas esse perfil específico foi incompleto.
- **Test Play adicional (2026-12-20):** um clone independente com o ator 2 em party foi iniciado diretamente em `DISPLAY=:100` com `RPG_RT.exe TestPlay Window`. A tela mostrou dois membros e o líder se moveu com Left; o LDB e `Map0002.lmu` permaneceram estáveis durante esse ensaio. Escape e clique direito não abriram o menu, então nenhuma habilidade, curva, equipamento efetivo ou resistência foi validada no runtime. As capturas locais e hashes estão em `experiments/r10-12-class-runtime-menu-20261220-112758-1567920/evidence/runtime-menu-check.json`, fora do repositório.
- **Continuação do Test Play (2026-12-20):** o evento `Return Tint` (#19) de Brian's House executava `ChangeMainMenuAccess=Disable`, explicando o menu inicialmente fechado. Em um clone experimental independente, o Editor original alterou esse comando para `Enable`; o hash de `Map0002.lmu` mudou de `sha256:b24ea023d67b503cd18a63fd792ef427e170da4d8f05f71cd31ee7a6ac810e4f` para `sha256:9fd7df168821b5d18c7c8123dea12646a62f26c3df715283da05649ec4b4213d`. Após abrir o menu e a tela de status do ator 2, o RPG_RT exibiu `RangerQA`, `Ranger QA`, nível 2, HP `281/281`, MP `33/33`, ATK 36, DEF 30, INT 26, AGI 34, Club e Leather Armor. O readback LDB/liblcf confirma curvas do ator e da classe iguais no nível 2: HP 231, SP 33, ATK 31, DEF 24, espírito 26 e agilidade 34; Club e Leather Armor explicam ATK +5 e DEF +6, mas não explicam o HP observado. A diferença de 50 HP permanece sem causa comprovada. A captura `testplay-actor2-status-equipment.png` (SHA-256 `d47ddb7e83c23a3ef56192331b63eadc3f2859bb2419c38ab81fcc04b24ad7d1`) e o relatório atualizado estão no artefato QA local, fora do Git. O LDB permaneceu em `sha256:6b8e3454b81e9c46bedcbcef132db2ed7571b96acd1cc9888f8b33d5a6dc5c91`; não houve nova escrita transacional. Essa tela verifica que o runtime mostra ator/classe/equipamentos, mas não fecha a divergência de HP, uso de Heal I, batalha, ranks ou aprendizado por nível.
- **Leitura comparativa (2026-12-20):** `qa_lcf_semantics.py` comparou `8.671` valores no clone (incluindo 2 atores e 19 classes) com `lcf2xml 0.8.1`, sem divergências e sem alteração dos 7 arquivos LCF monitorados. O `minimal-lcf` passou com 568 valores. Isso confirma a comparação estrutural dos campos expostos, não semântica do runtime nem defaults produzidos pelo Editor.
- **Rollback da raiz de transação (2026-12-20):** o processo MCP dedicado `sgd-maker-r03-qa` em `QA_AUTOMATIC` recuperou sem replay e desfez em ordem inversa `tx-5376fd4aa01ce289f0bd2948` e `tx-14d37a73b3d3a0674f744a17`. Os hashes live foram `sha256:2ada675d...e17dd234` → `sha256:547ef2d7...ae310771` → `sha256:f5a4d9cc...30885cde`; os dois reports retornaram `undo_verified=true`. A cópia do Editor/Test Play era independente e não foi usada como alvo transacional.
- A raiz transacional foi fechada após recovery sem replay e undo reverso; o hash de `RPG_RT.ldb` voltou a `sha256:f5a4d9cc77b3476f396aa700e16f161eeac29cc2b0df5ef32352f74b30885cde` e os sete arquivos monitorados coincidem com a fixture-base. O editor/runtime rodaram somente na cópia de validação.
- R10.12.05/06 permanecem bloqueadas para homologação funcional até haver amostra criada/salva pelo Editor e Test Play que verifique curvas/atributos, equipamentos e restrições, comandos de batalha, resistências e aprendizado por nível. O menu de status agora foi aberto no clone após habilitar o menu de jogo pelo Editor, mas a diferença de HP (runtime 281 contra curva LDB 231) não está explicada, e ainda não houve validação de Heal I, batalha da classe ou resistência Poison.
- A matriz de cobertura de seis camadas não está completa: Project Core/Codec, MCP, Transaction Store, schemas e fixture/comparador CI têm testes direcionados; runtime real ainda está pendente.

## Consequências

O contrato pode ser desenvolvido e ensaiado em memória e fixtures sintéticas, mas a existência do caminho transacional não libera escrita em projetos reais nem permite marcar `database.class.create` como homologado no Editor/RPG_RT. A confirmação dos defaults e a homologação da classe e do ator precisam ocorrer em cópia QA canônica, com apply/undo oficiais e restauração de hash.
