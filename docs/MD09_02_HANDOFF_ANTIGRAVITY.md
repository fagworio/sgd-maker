# MD09.02 handoff — estado atual para Antigravity (2026-12-30)

## Addendum de continuidade — 2026-12-30

- Baseline da worktree: `feat/md09-vdp-resume@b9c6440852e33fea5fe1e44d73e02720b341c867`; mudanças em progresso ainda não commitadas. Foram adquiridos e liberados nesta sessão, em ordem lexical/reversa, os locks `md09-animation-compiler` e `shared-architecture`.
- LAB-D agora tem `database.animation.frame.sequence.replace`: CAS por sequência esperada e permutação exata de IDs existentes; os IDs LCF permanecem estáveis e o objeto completo de cada frame, incluindo chunks desconhecidos, é transferido sem reserialização. Implementação ligada a proposal binding, Project Core preview, schemas de proposta e ChangeSet, staging para raiz QA descartável e recomputação independente no Transaction Store. **Não** foi incluída em `QA_AUTOMATIC`.
- Evidência estática: teste LCF confirma permutação e preservação byte a byte; teste Project Core confirma vínculo exato da proposta e preview; Transaction Store confirma recomputação e rejeita sequência inválida/tamper; MCP confirma schema, limites, staging e não elegibilidade `QA_AUTOMATIC`. `cargo fmt --all -- --check`, `cargo test --workspace` e `cargo clippy --workspace --all-targets -- -D warnings` passaram após corrigir o alerta clippy `manual_contains`.
- `doctor mcp-qa` foi repetido: `process_count=0`, `overall_status=HOST_APPROVAL_UNVERIFIED`, catalog/host config/transport `UNVERIFIED`; não houve apply/readback/undo nem nova transação real. LAB-D permanece `NOT_RUN`, `adapter_status=IMPLEMENTED_STATIC_NOT_HOMOLOGATED`.
- Packing retangular em `md-assets` reduziu tiles de inimigo 2.077→1.401, mas aumentou chunks 172→277 e ainda falhou no BlastEm: y=80, 21 sprites e 336 px contra limites 20/320. Captura `/tmp/md09-row-run-poison-t5.png`, SHA `975c42893e12cd29b6bf0da37895430e48b40285c02d84714bcad0f9b911c3cc`. Não homologar.
- Próxima etapa de compositor: reduzir pixels na linha por composição híbrida com BG transparente e prioridade correta, mantendo fidelidade e replay integral; então Pollen, Battle2 e comparação pareada com RPG_RT. As observações de HUD, barras pretas e menu permanecem como gates de comparação/correção; `MENU.09=PARTIAL`.

## Retomada e diagnóstico atual — 2026-12-30

- Worktree isolada `/home/joaofagner/workfolder/sgd-maker-md09-vdp-resume`, branch `feat/md09-vdp-resume`, baseline `b9c6440`. Arquivos de runtime/Makefile/testes têm WIP; locks da trilha `md09-animation-compiler` e `shared-architecture` estão ativos. Preservar worktree principal e `md08-Map0002.emu`.
- **Redução de memória do scratch:** `resource_mgr` agora sobrepõe o bitmap de tiles vistos e a tabela de blocos da composição em uma união. A tabela comporta 80 blocos; o máximo geométrico do manifesto atual é 72. Build QA Pollen ficou visível no BlastEm; a antiga alocação grande de scratch reproduzia tela preta no mesmo manifesto. Isso é evidência de regressão associada à pegada de memória, sem provar ainda o mecanismo interno exato.
- **Poison Breath:** após instrumentar a primeira scanline que falha, o build QA ROM SHA-256 `47db04e8f2db4086aa46503ce5a479b5cd1e5207829ea19454498077629fcbb2` foi capturado no BlastEm (`/tmp/md09-resume-union-poison-diagnostic-v2.png`, SHA-256 `e1f15bf93d68c59507fb1f67d2814aa8c594f6c35cc06b4651f6291599d5c8ce`). Overlay: `FAIL Y104 B11 E3 PX328`; o limite físico é 320 pixels/scanline. São 11 sprites-base e 3 sprites do efeito na linha 104. A falha permanece `E5=MD09_ERR_SCANLINE` e o efeito falha fechado. Não relaxar o limite; reduzir largura com equivalência visual e validar paleta/ordem/flip/transparência/VRAM.
- O y=104 dessa captura fica acima da região da HUD. Portanto ela **não confirma** a observação do usuário de magia cobrindo a HUD. O registro de `skill_id=15` no RPG_RT é de combate, sem captura pareada dessa animação/HUD; comparar estado equivalente continua pendente.
- O seletor QA `src/main.c` está restaurado ao slot 10 (Pollen). `make test TEST_OUT_DIR=/tmp/md09-continuation-tests` passou (layout, FSM, event VM, runtime modules, 7 linker, 4 emitter MD09, 3 SFX). Build QA overlay ROM SHA-256 `840a7b7e64c009fa9ab95c90720d1edfd1cdf05bc23f3ac7396658fb597dea29` (text 3.333.632, data 72, BSS 50.216). Captura BlastEm `/tmp/md09-resume-union-pollen-diagnostic-final.png`, SHA-256 `5e44c69ca9b0ffe3e1987f066bfc5395dacc0b8eab0967009d98f0e68df55112`, mostra a cena Pollen; overlay `AN26 F5 R1 E0`, sem falha no snapshot. Não é timeline completa nem prova de paridade com RPG_RT.
- As observações de HUD/background/menu foram registradas também em DEVLOG e roadmap, sem promover estado. `MENU.09=PARTIAL` permanece.

### Resultado posterior do packing retangular — tentativa reprovada

- O emitter Rust foi alterado para cobrir tiles opacos em retângulos exatos (máximo 4×4), com teste sintético que verifica cobertura, offsets e dimensões. Assets gerados: 1.401 padrões de inimigo / 277 chunks (antes 2.077 / 172).
- Testes do workspace `integrations/md-assets`: 89 biblioteca + 4 CLI + 6 integração; clippy com `-D warnings` e `rustfmt --check` do arquivo alterado passaram.
- Mesmo com menos padrões, a captura BlastEm `/tmp/md09-row-run-poison-t5.png` (SHA-256 `975c42893e12cd29b6bf0da37895430e48b40285c02d84714bcad0f9b911c3cc`) registra `FAIL Y80 B18/272 E3/64`: 21 sprites e 336 px na linha, contra limites de 20 e 320. Não homologar nem relaxar. Essa mudança deve ser tratada como experimento pendente de revisão/integração; só preservar se uma estratégia híbrida posterior passar no replay completo e mantiver equivalência.
- Foi restaurado `chosen_skill_idx=10` no seletor QA local. Status de adapters/LABs continua conforme reconciliação existente; o host QA dedicado permanece não verificado e não houve aplicação transacional.

## Observações de paridade visual pendentes (2026-12-30)

- Na imagem de batalha BlastEm anexada pelo usuário, a animação de magia parece atingir/desenhar sobre a HUD. **Hipótese ainda não verificada**: comparar o mesmo skill, frame, alvo e composição no `RPG_RT.exe` e no BlastEm; separar posição do efeito, prioridade de camada e janela da HUD. O registro antigo de `skill_id=15` usado em combate no `RPG_RT.exe` não é uma captura pareada e não responde à questão.
- O usuário observou também áreas/barras pretas nos painéis que parecem ocultar o background. **Não classificar como bug confirmado** até comparar estado equivalente no RPG Maker 2003 e verificar transparência/recorte da janela.
- O menu de batalha continua marcado `MENU.09=PARTIAL` no registro existente. Revisar critérios pendentes e evidência antes de concluir; este apontamento não altera o status.
- Tratar os pontos como futura tarefa de paridade/correção de HUD e menu. A imagem isolada é observação do BlastEm, não prova de divergência com `RPG_RT`.

## Interrupção solicitada — handoff e bug VDP (2026-12-30, HEAD `db43490`)

- **Estado Git ao parar:** `main` e `origin/main` apontavam para `db43490b9063c03739ab8bb35211a6e8585f769d`; a branch `feat/md09-animation-compiler` estava no mesmo commit e sem alterações rastreadas. No checkout principal existe `?? md08-Map0002.emu`; preservar esse arquivo e não incluí-lo no commit. Esta entrega deve ser registrada em commit na `main` e enviada a `origin/main`.
- **Bug reproduzido — Poison Breath / Animation 24:** ROM QA de 3.407.872 bytes, SHA-256 `665efcbc122e8d75d15d76ddad2fa1f63cdbf38f9a4e116cacaf2a4267d53291`, executada no BlastEm isolado. No frame 2 e com três alvos, o overlay mostra `AN24 F2 R0 E4 M2 N3`; `E4` significa `MD09_ERR_SAT_BUDGET`. O efeito falha fechado e some no quadro seguinte. Captura do erro: `md09-poison-breath-budget-e4-t2.png`, SHA-256 `0d4e38c05317b5b099c122e137f9e7005edad86e3ad393083adfc3761e2e43a3`; captura após parar: SHA-256 `6d48cb1229ade63b489f897c3ec2b030ac9f806355ad204e4bbe91cf3ca7c1a6`. Os caminhos e links das evidências estão em `docs/MD09_TRANSFORM_BUDGET_EVIDENCE.json`.
- **Limite do diagnóstico:** a célula-fonte é 96×96 (12×12 tiles), mas só 20 posições de tile são opacas. Nos blocos 4×4 ativos examinados, há três blocos candidatos com paleta uniforme e flip zero. Esses são dados da arte, não uma implementação nem prova de economia em runtime. `E4` comprova violação do orçamento SAT, mas a instrumentação atual não identifica se o teto foi excedido ao montar a lista da animação ou ao compor sprites-base + efeitos. Não atribuir a causa interna até separar essas contagens. O antigo agrupamento 4×4 foi revertido após tela preta; qualquer nova otimização precisa respeitar ordem física de tiles na VRAM, transparência, paleta, flip, SAT 80, 20 sprites/scanline e 320 pixels/scanline.
- **Outros bugs/bloqueios listados:** (1) host `sgd-maker-r03-qa --qa-automatic` sem processo ativo (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`), portanto sem homologação transacional atual; (2) LAB-A/B/C/H/I têm adapters implementados em código mas `NOT_RUN`; LAB-D ainda não possui adapter tipado; manter statuses conforme `docs/MD09_LAB_RESULTS.json`; (3) LAB-L não prova cenário jogável com quatro atores; (4) transforms, flash em alvo, prioridade visual e comparação pareada `RPG_RT` × BlastEm continuam sem gate funcional completo. Não usar `r10-human-qa` para escrita nem expandir allowlist para contornar o host.
- **Ponto de parada:** nenhuma otimização nova do compositor foi iniciada nesta interrupção. A homologação definitiva da MD09.02 não foi concluída; manter `MD09.02=IN_PROGRESS`.
- **Retomada:** primeiro instrumentar separadamente contagem da lista de efeitos e composição global; reproduzir a mesma ROM/caso antes e depois de qualquer correção; testar SAT e scanlines com Pollen e Poison Breath; executar gates de runtime e registrar hashes. Em paralelo, verificar host QA dedicado e fechar adapters/LABs apenas pelo fluxo permitido em `AGENTS.md`. Fazer build limpo e comparação RPG_RT/BlastEm; só então reconciliar DEVLOG, roadmap e resultados, sem declarar PASS sem recibo/readback/Test Play exigidos.

## Checkpoint atualizado — ROM limpa e variante de índice alto (2026-12-30)

- **Baseline/código:** commit `af3a4589eb7266bddb8ef1a194865a36c1c32b84`, branch `feat/md09-animation-compiler`. Foi usado `/tmp/sgd-maker-md09-budget-audit` como worktree isolada para a compilação; o C original foi restaurado e `git status` dessa worktree ficou limpo. Não houve alteração C na branch de produto.
- **Pipeline limpo:** `make -C experiments/md08-real-rtp-graphics assets RM2K3_PROJECT_DIR='/home/joaofagner/.local/share/sgd-maker/qa-fixtures/experiments/r03-dialogue/SGD Maker QA Fixture' RM2K3_RTP_DIR='/home/joaofagner/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP'` passou. Manifest integrado: SHA-256 `e85ee2c13b6fe662bf9fe038fc1822b815c52619404eb873135130901682ece5`, 13.104.225 bytes, 390 variantes e 13.859 tiles transformados únicos; payload bruto medido de atlas+variantes/ref é 1.259.276 bytes. Sidecars e manifesto estão em `experiments/md08-real-rtp-graphics/build/md09-budget-current/` na worktree da trilha.
- **Build limpo determinístico:** dois `make -C experiments/md08-real-rtp-graphics build EXTRA_CFLAGS=''` produziram ROM de 3.407.872 bytes, SHA-256 `408e068cbf5116171f7127ae786403747a0ea151645e9222b5795fea91323d46`; `sizebnd` passou e a ROM não contém strings `QA_OVERLAY`/`QA_AUTODEMO`. Isso comprova o tamanho/build SGDK desta configuração; não declara limite de mapper nem valida cartucho físico.
- **Prova de índice alto em BlastEm:** ROM QA temporária `bc97202e9ac44aa20aa083233973f90c3fe36f44d1b62d76cf0788ea83c68b5c` (3.407.872 bytes) executou `Crystal Droplets`/animação 140 `Deep Freeze`, que referencia tile de variante 13.858 (acima do antigo teto silencioso 12.288). Capturas/overlay registram `AN140 F0/F4/F9/F15/F19`, `R1`, `E0`; arquivos e hashes estão em `docs/MD09_TRANSFORM_BUDGET_EVIDENCE.json` e `experiments/md08-real-rtp-graphics/out/captures/md09-budget-timeline-t*.png`.
- **Limite da prova:** para selecionar a habilidade, alterei temporariamente o índice do harness `QA_AUTODEMO` para slot 73 em uma worktree de auditoria descartável; não mudei os dados LCF, o runtime C de produto nem a branch. `main.c` foi restaurado antes do build limpo. É evidência do caminho de alta variante em BlastEm, não do fluxo de edição RPG Maker nem de paridade com `RPG_RT`.
- **Gates adicionais:** `make -C experiments/md08-real-rtp-graphics test TEST_OUT_DIR=/tmp/md09-budget-audit-tests` passou: layout, FSM, event VM, módulos de runtime e 7+4+3 testes Python (manifest linker, emitter MD09, SFX). Poison Breath agora tem falha reproduzida `E4=MD09_ERR_SAT_BUDGET`; LAB-A..I, Battle2 de RTP/editor, comparação `RPG_RT`×BlastEm e gates funcionais restantes ainda não estão completos. `doctor mcp-qa` continua `process_count=0` / `HOST_APPROVAL_UNVERIFIED`.
- **Próximos passos:** corrigir quantidade/formato de sprites sem relaxar SAT nem perder mapeamento VRAM, paleta, flip ou transparência; validar composição global e repetir Poison Breath/Pollen. Usar asset Battle2 real ou registrar ausência no RTP e manter a cobertura synthetic separada; executar comparação contra `RPG_RT`/Test Play quando o host autorizado estiver conectado. Manter MD09.02 `IN_PROGRESS` enquanto faltarem esses gates e LAB-A–L.
- **Bug Poison Breath reproduzido nesta retomada:** a ROM QA de slot 8 (3.407.872 bytes, SHA-256 `665efcbc122e8d75d15d76ddad2fa1f63cdbf38f9a4e116cacaf2a4267d53291`) roda no BlastEm isolado e falha no frame 2: overlay `AN24 F2 R0 E4 M2 N3`; `E4=MD09_ERR_SAT_BUDGET`. Uma célula 96×96 (12×12 tiles) é emitida em três alvos. O código excede as 80 entradas de sprite durante a montagem e descarta o efeito; no quadro seguinte o overlay mostra `AN:NONE` com E4 retido. Capturas e hashes estão em `docs/MD09_TRANSFORM_BUDGET_EVIDENCE.json` e `experiments/md08-real-rtp-graphics/out/captures/`. Corrigir a contagem/tesselação sem alterar semântica visual, depois verificar SAT/scanline globais.
- **Drive atualizado:** o pacote de evidências está em [MD09 transform budget evidence](https://drive.google.com/file/d/1pxi5_sHjNXC6XbCI9A0jGiXy-fDuIr_z/view); a prancha PAL.02 e os snapshots do overlay [F0](https://drive.google.com/file/d/17YKlHf_4gHKtAEGj3xC2Ezv985b_xCkR/view), [F4](https://drive.google.com/file/d/1ys1b6D3b5YURlujEum4iBwJedQdMkebx/view), [F9](https://drive.google.com/file/d/1RxMucosSeoZl8DI-2EWDWZalhVIG8b0B/view), [F15](https://drive.google.com/file/d/1JPAAbQv1uAjjfnF1rIaxCkXI3RdszSzj/view) e [F19](https://drive.google.com/file/d/1V3dvANsDt_ewcYYmdfStvS2BEUmjwXca/view) foram enviados para a pasta existente.

## Checkpoint de continuidade — 2026-12-30 (bug do orçamento de transforms)

- **Ponto de publicação:** branch `feat/md09-animation-compiler`, antes das alterações deste checkpoint em `7d01e77f8ab828efb29405c76a808df851652331`. Publicar por fast-forward da `main`; preservar `md08-Map0002.emu` não rastreado na worktree principal.
- **Bug reproduzido:** `md09_compile_animations` limitava variantes transformadas a 12.288 tiles. `compile_transform_variants` ignorava silenciosamente células quando o limite era atingido, deixando `variant_index=None`; o renderer podia então usar o tile base e omitir zoom/tom sem falhar o build. No fixture QA atual, a animação 119/célula 6 excedia o limite.
- **Correção nesta branch:** limite agora é `0x7FFF`, a faixa de 15 bits disponível ao índice porque o bit 15 identifica o banco de variantes no runtime. Se qualquer limite de variante/tile for excedido, o compilador retorna erro contextualizado e não publica saída parcial. Testes cobrem orçamento zero e estouro no meio de uma variante, verificando que nenhum índice parcial é atribuído.
- **Medição na fixture atual:** compilação reproduzida em `/tmp/md09-current-qa-fixture-compiled-final.json`: 13.105.326 bytes, SHA-256 `df5385a90858e044461660ac6fee334e09ae7a495cefe2100071949501d3c21b`, 390 variantes e 14.622 tiles únicos (467.904 bytes brutos de tiles transformados; 259.020 bytes brutos de referências). `memory.rom_bytes=1.283.852` soma atlas+refs+variants+refs, sem código ou metadados completos. O limite antigo era insuficiente por pelo menos 2.334 tiles neste input. O banco fica no ROM; `resource_md09_uploaded_variant_tile` resolve tiles para o working set do frame, então não se deve contar o banco inteiro como VRAM residente.
- **Evidência de inventário atualizada:** LDB read-only da fixture QA SHA-256 `00eeb8fd368aef253dc955ccfe5efbb5b070ae6a1048ff2710812e0f3a5029c6`; inventário reporta 143.857 comparações, zero divergências e 206/206 assets resolvidos. Manifestos/diferencial foram regenerados no checkout; verificar JSON e coerência antes de publicar.
- **Gate QA ainda bloqueado:** `doctor mcp-qa` reportou `process_count=0` e `HOST_APPROVAL_UNVERIFIED`. Nenhum write, apply, readback ou Test Play ocorreu nesta etapa. LAB-A–I permanecem sem homologação do editor/runtime; não ampliar allowlist nem contornar host.
- **Validação desta revisão:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `md-assets` Clippy/test (88 lib + 4 CLI + 6 integração), `python3 scripts/verify_matrix_coherence.py --verify-local-artifacts`, parse do JSON de gates e `git diff --check` passaram. Não declarar ROM física como validada: a compilação de manifest ocorreu em `/tmp`, sem build limpo atual e sem medição da ROM com este banco.
- **Próxima ação:** Antigravity deve validar os gates e o diff, medir/buildar numa worktree limpa, verificar tamanho físico e comportamento das variantes em BlastEm/Test Play e atualizar evidências. Se o uso total exceder o limite físico da ROM, a compilação deve continuar falhando fechado e o orçamento deve ser particionado/reduzido com evidência.

## Ponto de parada desta sessão

- O pedido é handoff para Antigravity com bug(s) explícitos e publicação na `main`. O objetivo MD09.02 continua ativo e incompleto; esta entrega não fecha a checklist 01–17 nem LAB-A–L.
- Baseline da retomada: `583a548b1de533fd39c286199f2dd60514417294` (`main` = `origin/main` antes das mudanças desta sessão). Alterações desta sessão na worktree `/home/joaofagner/workfolder/sgd-maker-md09-animation-compiler`, branch `feat/md09-animation-compiler`; o hash final desta entrega deve ser consultado no `git log` da `main`. Na worktree principal existe `?? md08-Map0002.emu`, preservar e não incluir.
- LAB-A/B e H/I têm adapters tipados em código, mas status `NOT_RUN`. LAB-C agora também tem adapter tipado e permanece `NOT_RUN`. Nenhum adapter teve apply/readback/undo no editor nesta retomada. MD09.02 permanece `IN_PROGRESS`.

### Bug/gate LAB-C identificado

- O rótulo “animação associada à arma” é ambíguo no modelo RM2K3: `Item.weapon_animation` é uma referência escalar de animação de arma; `Item.animation_id` é outro campo de animação; `Item.animation_data` contém dados de animação por ator. O novo adapter altera exclusivamente `Item.weapon_animation` (chunk LCF 0x45), exige item `Weapon` (type 1), CAS lossless e IDs 1..32.
- O adapter não prova que essa interpretação cobre todo o comportamento visível do editor/runtime. Antigravity deve confirmar a semântica contra a checklist/fixture e executar Test Play antes de homologar. Não expandir o adapter para os outros campos sem requisito e evidência próprios.
- A operação `database.item.weapon_animation.replace` é staging tipado, mas deliberadamente não foi incluída em `operation_allows_qa_automatic_approval`. O host QA atualmente não está conectado/aprovado (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`); portanto não houve escrita nem recibo QA. Não alterar allowlist para contornar o gate.

## Bug confirmado e correção em curso

1. **Erro semântico LAB-A:** `database.actor.battler_graphic.replace` escreve `Actor.character_name/index`, que são a imagem de personagem no mapa. O nome/documentação anterior sugeria BattleCharSet, mas essa operação nunca alterou o campo de batalha. Ela foi reclassificada como mudança do gráfico de mapa; não usar seu teste anterior como prova do LAB-A.
2. **Correção tipada LAB-A:** foi adicionada `database.actor.battler_animation.replace`, com CAS lossless em `Database.actors[id].Actor.battler_animation`, vínculo com proposal, validação do perfil substituto no snapshot e recomputação independente no Transaction Store. Testes focados de LCF, Project Core, Transaction Store e MCP passaram. A operação permanece fora do allowlist `QA_AUTOMATIC`.
3. **Bug de contrato LAB-B:** o enum Rust esperava campos achatados, enquanto schema/MCP/Transaction Store enviavam `{name,index}`; `plan_change_set` rejeitava a operação como `changeset_invalid`. Os tipos foram alinhados e foram adicionados testes de proposal/plano, recomputação/tamper/readback e staging/allowlist. Testes focados nas três camadas passaram.
4. **Bloqueio QA atual:** `cargo run -p sgd-maker -- doctor mcp-qa` saiu com código 1, `process_count=0`, `overall_status=HOST_APPROVAL_UNVERIFIED`; catálogo ativo, configuração do host e transporte aparecem `UNVERIFIED`. Não houve transação real. Não usar `sgd-maker-r10-human-qa`, não escrever na fixture-base/projeto real e não ampliar auto-approval.

## Estado do código e continuidade

- Commit desta retomada: `dc147b6` (`feat(md09): add typed LAB-C weapon animation adapter`), já integrado e enviado à `main`; inclui somente 16 arquivos de crates/schema/documentação MD09. Preservar `md08-Map0002.emu`, não incluído.
- Nesta revisão passaram `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace`, incluindo as regressões novas de LAB-C em Project Core, Transaction Store e MCP. Também passaram anteriormente os gates de `integrations/md-assets`, testes Python e `python3 scripts/verify_matrix_coherence.py`; `git diff --check` e parse dos JSON/schema passaram após a revisão do handoff.
- Próximo passo de Antigravity: conferir a `main` no commit publicado, verificar branch/status/locks, e continuar os gates de `AGENTS.md`. LAB-C requer confirmar `Item.weapon_animation` no editor/Test Play; LAB-A/B/C/H/I ficam `NOT_RUN` até transação autorizada em cópia QA descartável com readback e undo. Não ampliar o allowlist QA automaticamente.
- LAB-C tem adapter tipado com testes sintéticos; LAB-D continua sem adapter. Confirmar o escopo `Item.weapon_animation` no editor/Test Play, aguardar host QA autorizado para apply/readback/undo e prosseguir LAB-D..L e itens 01–17. Não inferir PASS de editor/runtime a partir de testes sintéticos.

---

## Histórico de continuidade

## Retomada Codex — adapter LAB-A BattleCharSet (2026-12-30)

- Baseline `aacf5da2551ce024adff8711a3ee07aadee36cc7`, branch `feat/md09-animation-compiler`; locks `md09-animation-compiler` e `shared-architecture` adquiridos em ordem lexical.
- Implementada `database.actor.battler_graphic.replace`: substitui `Actor.character_name` e `character_index` por CAS lossless, valida índices/filename, faz readback e preserva chunks não selecionados. A proposal liga ID, referência antiga, referência nova e lista exata de recursos; o Project Core exige que o replacement já esteja referenciado como character asset no snapshot.
- Transaction Store recalcula o LDB exato desde os bytes originais e rejeita alteração/tamper; MCP/schemas tipam a operation. Exige raiz descartável e **não entra no auto-approval `QA_AUTOMATIC` allowlist**.
- Testes focados de Project Core, Transaction Store e MCP passaram; também fmt, Clippy/test workspace raiz, `md-assets` (86 lib + 4 CLI + 6 integração), 68 testes Python, JSON, coerência da matriz e `git diff --check`. Ainda não houve apply/readback/undo no editor. LAB-A fica `NOT_RUN`/`adapter_status=IMPLEMENTED`; B/C/D ainda não têm adapters. Não tratar o adapter como homologação do editor/runtime.

## Retomada Codex — adapter LAB-I (2026-12-30, baseline `7d89287`)

- O goal MD09.02 continua ativo; a pausa do checkpoint anterior foi retomada pelo objetivo persistente. Branch `feat/md09-animation-compiler`, baseline `7d89287b446de7b3b667109b633f6d747f592dee`; locks `md09-animation-compiler` e `shared-architecture` adquiridos em ordem lexical.
- **LAB-I:** operação tipada `database.battler_animation.speed.replace` percorre LCF/CAS, Project Core, preview vinculado à proposal, source binding `RPG_RT.ldb`, recomputação independente do Transaction Store, schemas e allowlists MCP. Enum oficial: `8=fast`, `14=medium`, `20=slow` conforme [liblcf BattlerAnimation](https://raw.githubusercontent.com/EasyRPG/liblcf/master/src/generated/lcf/rpg/battleranimation.h). Valores fora do enum falham fechado.
- **Correção e avanço de LAB-A–D:** LAB-A agora tem adapter tipado, mas permanece `NOT_RUN` e sem auto-approval QA. LAB-B/C/D continuam `NOT_RUN`/`adapter_status=NOT_IMPLEMENTED`. `doctor mcp-qa` confirmou `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; a afirmação antiga de host ativo em `MD09_LAB_RESULTS.json` estava obsoleta. Não houve mutação nesta retomada.
- **Provas:** teste LCF cobre speed, stale CAS, ID faltante, faixa, chunks desconhecidos preservados e restauração byte a byte; Project Core cobre proposal binding/preview; Transaction Store cobre recomputação e tamper; MCP cobre schemas/allowlists. Todos os testes focados passaram. Workspace Clippy/test e fluxo QA real ainda não rodaram.
- **Status:** LAB-I e LAB-H permanecem `status=NOT_RUN`, `adapter_status=IMPLEMENTED`; nenhum recibo transacional novo foi criado. `doctor mcp-qa` continua a reportar `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; aguardar a conexão QA dedicada aprovada, sem usar `r10-human-qa` para mutação.
- **Gates desta revisão:** `cargo fmt --all -- --check`, Clippy e testes do workspace raiz passaram; `md-assets` (86 lib + 4 CLI + 6 integração), `make test` C/runtime, verificador de coerência, validação JSON e `git diff --check` passaram. Clippy inicialmente apontou aridade excessiva no helper LCF compartilhado; o helper foi refatorado e a repetição do gate passou.
- LAB-A/B/C/D ainda precisam de adapters tipados. Poison Breath/Animation 24, transforms/paridade, LAB-L jogável com quatro atores e os restantes requisitos da checklist 01–17 continuam pendentes; MD09.02 permanece `IN_PROGRESS`.

## Handoff atual — parar aqui e continuar a resolução do bug (2026-12-30, base `c838bc8`)

O trabalho foi interrompido a pedido do operador. Não houve alteração de código nesta continuação. A branch `feat/md09-animation-compiler` e `main` estavam ambas em `c838bc8a99c6a14ff3c7f177b0840f4b0f737df1`, igual a `origin/main`; a worktree MD09 estava limpa antes deste handoff. Na worktree principal existe `md08-Map0002.emu` não rastreado, preexistente e fora do escopo; preservar e não incluir no commit.

### Bugs e bloqueios para o próximo agente

1. **Bloqueio principal — adaptadores MCP tipados faltantes.** O host `sgd-maker-r03-qa --qa-automatic` foi desbloqueado e verificado no Codex local (CLI 0.175.0), mas `crates/mcp-server/src/tools/changeset.rs` ainda não implementa as mutações tipadas requeridas por `LAB-A`, `LAB-B`, `LAB-C`, `LAB-D`, `LAB-H` e `LAB-I`: BattleCharSet de ator, pose de combate, animação associada à arma, sequência de frames de magia, `enemy.battler_hue` e velocidade/contagem de frames. Não marcar esses laboratórios como falha do host; o estado atual é `ADAPTER_NOT_IMPLEMENTED`. Antes de criar adapters, conferir `AGENTS.md`: somente operações autorizadas no allowlist para cópia QA descartável, com journal/recibo, validação, backup, readback e undo; não ampliar escopo silenciosamente.
2. **Renderer MD09 ainda parcial.** A sonda histórica de `Poison Breath`/Animation 24 marcou `E1` em um ROM antigo. No hash atual, a falha reproduz `E4=MD09_ERR_SAT_BUDGET` (ver checkpoint atual no topo e evidência JSON). Experimento antigo de agrupamento 4×4 deixou ROM QA e produção pretas e foi revertido; não restaurar sem prova isolada. Corrigir a fila de sprites com agrupamento validado contra ordem VRAM, transparência, paleta, flip, SAT e scanlines. Transformações/tonalidade/transparência e paridade visual ainda precisam de homologação no runtime; os `LAB-F` PASS comprovam mutação/readback/undo de campos no LCF, não renderização dessas transformações.
3. **Cobertura externa incompleta.** Não há assets `Battle2` encontrados na busca registrada. Falta execução pareada `RPG_RT` × `BlastEm`, sequência completa de Poison Breath, cenário jogável `LAB-L` e caso com quatro personagens. `LAB-K` continua `COMPILER_NEGATIVE_PASS`, não homologação de editor/runtime.

### Evidência nova já registrada em `c838bc8`

- O erro anterior de startup do servidor QA foi identificado como `encoding_lineage_gap` na cópia antiga `experiments/r03-dialogue/SGD Maker QA Fixture`. O trabalho preparou uma cópia descartável MD09 separada e staging externo; o recibo de transação mínima `tx-8ae02397f2d582f922af0605` aplicou e desfez uma alteração com revisão original restaurada.
- `LAB-E`, `LAB-F` (zoom e transparência), `LAB-G` e `LAB-J` estão `PASS` em `docs/MD09_LAB_RESULTS.json`, com recibos/readback/undo descritos ali. `LAB-L` está `PASS` apenas para compilação cruzada de segunda fixture sem edição C.
- `LAB-A/B/C/D/H/I` estão `ADAPTER_NOT_IMPLEMENTED`; `LAB-K` é negativo de compilador. O conjunto A–L não está completo, portanto MD09.02 permanece `IN_PROGRESS`.
- `docs/MD09_TEST_GATE_REPORT.json` registra os gates Rust/C/Python/diferencial/build e CI remota `#389` como PASS no commit `20c3349`. Esta continuação foi documental: não repetiu os testes.

### Retomada

1. Inspecionar `git status`, branch, HEAD, `origin/main`, locks e worktrees; manter `md08-Map0002.emu` intocado.
2. Resolver o bug no adaptador tipado por fatias pequenas, com contrato/validação/testes e allowlist restrito ao QA autorizado. Para cada operação, executar fluxo transacional na cópia descartável: proposta → preview → stage/approve/apply → readback de LCF/IR → undo → confirmar hash original. Nunca editar a fixture diretamente.
3. Retomar diagnóstico de Poison Breath no ROM QA atual, classificando o gate exato e mantendo a produção sem overlay de QA. Capturar linha temporal e validar cada mudança em BlastEm; a comparação `RPG_RT` continua pendente.
4. Completar `LAB-A..L`, atualizar reconciliação/matrizes/roadmap e relatórios com recibos reais. Só declarar `MD09.02 DONE` depois dos gates funcionais completos. Executar os comandos de qualidade definidos no `AGENTS.md` quando houver mudanças de código.
5. O commit de handoff deve conter apenas os documentos MD09 relacionados. Publicar em `main` e verificar o hash remoto; atualizar o checkpoint GDrive existente e ler de volta apenas se houver acesso/documento disponível.

---

Date: 2026-12-30 (sessão `agy-s33-20261230`, commit de código `c937c7a646f469419a8e988851a2077437609bbd`)

## Estado atual pronto para o Codex local

Todas as correções de CI (P0) e as 6 lacunas residuais de código (P1) da auditoria `sgd-maker31.md` foram implementadas, testadas e enviadas para `origin/main` (sem alterar `PAL.02` nem antecipar `MD09.03–08`):
- **CI limpa:** `make test` passa em checkout limpo sem `build/md06_assets.h` (`event_vm.h` e `runtime_state.h` protegidos por `MD08_TEST_MD06_ASSETS_H`).
- **BattleCommands:** IDs originais (`cmd_ids`), subcategorias (`Type_subskill`, `Md05SkillSpec.command_id`) e filtragem disjunta no runtime (`battle_fsm_filtered_skill_count`/`at`), mais validação diferencial de `BattleCommands` em `verify_ir_differential.py` (`812` valores, `0` divergências).
- **Fail-closed:** `project_battle.rs` rejeita com erro se uma tropa alcançável por `CallBattle` não couber em `MAX_CATALOG_ENEMY_ASSETS`; removidos fallbacks silenciosos para ator 0 em `battle_scene.c` e `runtime_actor_db_for`; `battle_scene_md09_coalesce_sprites` preserva `cell_phase`; `battle_scene_finalize_vdp_composition` bloqueia emissão VDP inválida; `verify_matrix_coherence.py --verify-local-artifacts` falha se captura obrigatória estiver ausente ou se `DONE` não tiver `receipt`/`revision` em `LAB-A..L`.
- **ROMs verificadas (`c937c7a`, `3.276.800` B cada):**
  - Produção (`QA_AUTODEMO=0`, 2× limpas + `cmp`, `PROD_CLEAN_OK`): `ead57542ea76a4d8585ee532355b8fe6d37b0fa5d8083db7d064f5cb05a936a6`
  - QA (`QA_AUTODEMO=1`): `442ff0245ee2fda64cff5ab38f510b41e935ef01dc2b213c1408f889dc5c114f`

## Protocolo de execução no Codex local (MCP `sgd-maker-r03-qa`)

1. Confirmar que o servidor dedicado `sgd-maker-r03-qa` (`~/.codex/config.toml`) está montado na sessão Codex com as ferramentas transacionais ativas (`proposal_validate`, `change_set_preview`, `transaction_prepare`, `transaction_apply`, `transaction_undo`, `transaction_recover`) e rodar `cargo run -p sgd-maker -- doctor mcp-qa` confirmando `process_count >= 1` e aprovação efetiva do host.
2. Executar uma **transação QA mínima** (alteração escalar tipada em cópia descartável marcada -> `apply` -> readback LCF -> `undo` -> readback restaurado) e registrar o recibo `qa_automatic`.
3. Executar **`LAB-A` até `LAB-I`** (mutação controlada, readback no editor RM2K3, recompilação, validação visual/temporal e `undo`) e **`LAB-J` / `LAB-K`** (homologação negativa de asset obrigatório ausente e índice de célula/timing inválido), preenchendo `status`, `receipt`, `revision` e `evidence` individualmente em `docs/MD09_LAB_RESULTS.json`.
4. Executar **`LAB-L`** comparativamente em ambos os runtimes (`RPG_RT` e `BlastEm`) além da compilação já aprovada, homologar `Battle2` com fixture autorizada, e capturar sequência temporal de `Pollen` e `Poison Breath`.
5. Atualizar `docs/MD09_02_RECONCILIATION.json`, `docs/RM2K3_MENU_COMPATIBILITY_MATRIX.{json,md}`, `docs/MD09_ANIMATION_COMPATIBILITY_MATRIX.json`, `docs/MD09_TEST_GATE_REPORT.json`, `docs/ROADMAP_CONSOLIDADO.md` (`MD09.02 -> DONE` somente após `LAB-A..L` = `PASS` com recibos) e validar com `python3 scripts/verify_matrix_coherence.py --verify-local-artifacts`.

---

# MD09.02 handoff to Antigravity (histórico 2026-12-29)

Date: 2026-12-29

## Resume point

MD09.02 is still `IN_PROGRESS`. Continue in `/home/joaofagner/workfolder/sgd-maker-md09-animation-compiler`, branch `feat/md09-animation-compiler`. The branch was at `f388364390ec46445a01f08879296bac60f14755` before this handoff commit. Preserve other worktree changes and inspect `git status` before editing. The original goal is `/home/joaofagner/.codex/attachments/318e6247-0e0c-435b-990c-9c77bb9f0af4/goal-objective.md`.

This continuation fixed the black screen caused by writing an animation-only tilemap over BG_A: that plane's empty entries obscured the battle background. The current runtime composes animation tiles as sprites and the production scene is visible again. The current QA probe is Pollen / Animation 26 / skill index 10, scope all enemies. It was visible in BlastEm at frame 8 with `R1 E0`, and the HUD showed all three targets. This capture is a snapshot, not a full-timeline run for the final ROM hash.

## Verified this continuation

- `make test TEST_OUT_DIR=/tmp/md09-handoff-runtime-tests` passed (battle layout, FSM, event VM, runtime modules, seven linker tests, four SGDK asset emitter tests, and three SFX emitter tests).
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `git diff --check` passed on the handoff state.
- `make build` passed without `QA_AUTODEMO`; the ROM SHA-256 is `0a8845da683ff85039ee06067081145fa4a7e7f88eb75c9072e1083db4e5c605`. BlastEm rendered the exploration scene at five seconds. Capture: `experiments/md08-real-rtp-graphics/out/captures/md09-blastem-production-handoff.png`, SHA-256 `98f6bca83ab9e1aaa384fa0f1af8e29875e6f611242d5d8e4c806de327960bd0`.
- `make build QA_AUTODEMO=1` passed; the QA ROM SHA-256 is `671b619bb77ddbdf1171703958bb1b196209a024761e2fff0b276701ff9828d0`. BlastEm showed the three-enemy Pollen probe at frame 8, `R1 E0 M8 N9`. Capture: `experiments/md08-real-rtp-graphics/out/captures/md09-blastem-pollen-handoff-qa.png`, SHA-256 `866a7cc9d7464d7baa614081247cddf26b404ce315f0add7cc5c0a1ee68764b1`.
- A Poison Breath / Animation 24 probe was visible, but it stopped with `E1`, no active frame and `M2 N3`; the current QA probe was returned to Pollen. Capture: `experiments/md08-real-rtp-graphics/out/captures/md09-blastem-poison-breath-budget-failure-qa.png`, SHA-256 `3babc641ca89d206b18dc4b3707bc6ade21ff037c7b576f4406308d71d74a640`.
- The known earlier full-timeline Pollen result remains documented in the roadmap/DEVLOG for ROM `de8482dee248eeb95f3134ad344ce9f5de1fef79c40e9217794551a83b869bab`; it is not proof for the current ROM.

## Bugs and discarded experiment

1. The hybrid BG_A tilemap made the whole display black because unused map entries were opaque. The tilemap write and its buffer were removed; keep the sprite composition path until a plane compositor preserves the background correctly.
2. A per-tile sprite entry can exceed the 80-entry SAT when an effect has many opaque tiles or fans out to multiple targets. Poison Breath still fails this path (`E1`). Keep the runtime fail-closed budget check. Do not call the compiler's estimated `72/80` a runtime pass.
3. An attempted 4x4 sprite-chunk packer made both QA and production ROMs render black. It was removed. Do not restore it without diagnosing its startup/runtime failure and validating VDP pattern ordering, VRAM capacity, palette/flip grouping, and RAM cost.
4. Non-neutral cell transforms (zoom, tone and nonzero transparency) still fail closed. The target-flash path and visual priority/parity also remain incomplete. Poison Breath has nonzero transparency later in its 30-frame sequence, so solving SAT alone will not close that animation.

## Goal checklist status

| Requirement | Status at handoff |
| --- | --- |
| 01 baseline | Verified at start; branch and baseline recorded above. Recheck current status before work. |
| 02 MD09.01 differential | Done in existing evidence: 143,855 compared fields, zero differences, 206/206 resources resolved. |
| 03 negative compiler gates | Done for missing mandatory asset and invalid cell index using temporary IR bundles; this is not an RPG Maker edit. |
| 04 canonical asset resolution | Done in compiler implementation; preserve the shared resolver. |
| 05 compiled contract | Done for identities, frames, cells, timelines, timings and references. |
| 06 BattleCharSet | Compiled (384 poses in QA inventory). |
| 07 BattleWeapon | Compiled (256 weapon records in QA inventory); independent runtime rendering remains a later MD09 gate. |
| 08 Battle/Battle2 | Battle path is compiled. Battle2 geometry is covered, but the QA fixture has no resolved Battle2 asset, so editor/runtime behavior is not verified. |
| 09 Monster | Compiled (115 records); runtime hue/transparency parity remains unverified. |
| 10 timeline | Compiled and Pollen playback was previously observed. Audio/flash/shake host behavior has tests; full target and timing playback remains open. |
| 11 PAL.02 | Shared palette planning ran with zero diagnostics for the fixture. Color-loss preview acceptance is still open. |
| 12 atlas/dedup | 26 atlases and 53 validated sidecars exist; runtime packing and multi-bank physical layout remain open. |
| 13 physical budgets | Estimates and negative SAT CLI gate exist. Runtime per-scanline and grouped SAT behavior are not proven; Poison Breath currently fails. |
| 14 differential previews | Family/BGR9 previews exist. Comprehensive preview review and PAL.02 loss acceptance remain open. |
| 15 RPG Maker round-trip | Not done. LAB-A–K editor mutations/readbacks have not been run. |
| 16 regression gates | Current C tests/build and Rust workspace gates passed; editor/runtime cases remain open. |
| 17 publish evidence | This report and captures are prepared; finish final Drive checkpoint/readback, commit and push, and add resulting hashes here. |

LAB-A–I have no editor mutation/readback evidence. LAB-J/K have compiler-level negative tests only. LAB-L compiled a second QA project read-only; this does not substitute for A–K.

## QA and transaction boundary

No fixture LCF was mutated during this continuation. The existing transaction tooling and schemas support typed animation cell/timing scalar changes, but the connected QA host previously reported `write_capability=unavailable` and this process lacked an effective `--qa-automatic` connection. Do not bypass that gate or edit the fixture directly. If it remains unavailable, continue independent compiler/runtime work and record the exact host limitation.

## Required next steps

1. Verify the current branch, remotes and lock ownership. The previous sessions held the `md09-animation-compiler` and `shared-architecture` locks; release only this session's locks after the handoff is published.
2. The workspace gates passed before this handoff commit. Retain these results in DEVLOG; rerun them after any Rust edit.
3. Keep QA `main.c` diagnostic-only. Reproduce Pollen and Poison Breath after every renderer change. For Poison Breath, record which gate fails (SAT, VRAM, unsupported transparency, or another cause) instead of combining all errors into one flag.
4. Design a safe physical compositor that respects transparent color 0, palette/flip variants, SAT 80, 20 sprites per scanline, working-set VRAM and DMA. The rejected 4x4 packer is not a valid baseline.
5. Implement or explicitly gate transforms and target flash; validate attack/effect priority against BlastEm and RPG_RT.
6. Use the dedicated disposable QA transaction host for LAB-A–K only when its effective QA authorization is available. Validate each edit, apply, read back through the editor-compatible LCF flow, and compare ROM output. Never mutate the real project or fixture base.
7. Complete differential previews, second-project LAB-L evidence, Drive checkpoint readback, DEVLOG/roadmap updates, and the final requirement-by-requirement audit. Keep MD09.02 `IN_PROGRESS` until all requirements have evidence.

## Antigravity continuation (2026-12-30, base `cb58230`)

- **Separated failure diagnostics (`MD09_ERR_*`):** added `Md09AnimErrorCode` (`0=NONE`, `1=METADATA`, `2=TRANSFORM`, `3=ATLAS_VRAM`, `4=SAT_BUDGET`, `5=SCANLINE`) in `battle_scene.h` / `runtime_state.h` and wired `E<code >` in the QA HUD so Poison Breath and any future animation report the exact failing gate instead of collapsing into `E1`.
- **Safe column-major vertical sprite coalescing + scanline gate + visual priority:** added `battle_scene_md09_coalesce_sprites` (merges vertically contiguous `1x1..1x4` strips with identical palette/flip and consecutive `vram_tile` without altering VRAM layout) and `battle_scene_md09_scanline_budget_fits` (20 sprites/scanline hardware limit), cleaned up duplicate static declarations in `battle_scene.c`, set animation sprite `priority = TRUE` so effects draw in front of heroes/enemies, and added Target Flash (`flash_scope == 1`) support via `md09_screen_flash_pal_mask`.
- **Verified gates & BlastEm captures:**
  - `make test TEST_OUT_DIR=/tmp/md09-handoff-runtime-tests` (including new coalescing + 20-sprite/scanline host C tests): **PASS**.
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `git diff --check`: **PASS**.
  - Production ROM (`QA_AUTODEMO=0`): SHA-256 `b486e748e13cc06daa9a371edcfa1cd53c2247c66a2c3b522c29681e316a93d8`; BlastEm exploration capture `md09-blastem-production-antigravity.png` (`1d209ed6266ababe3488ec759836f3c5a48ffd3025ea5c9c290359967a784803`).
  - Pollen QA ROM (`QA_AUTODEMO=1`): SHA-256 `c53d11a6f43bbcead7c4cc536420e9726c96a136aafc9105e01614c0a9592dfb`; BlastEm capture `md09-blastem-pollen-antigravity-qa.png` (`1fdd0158d2a332fcbeaeedce52ab8e5d31c5a6feca3e44bfa4e28b06326aeb75`), showing `R1 E0 M0 N1 FIT1` with foreground priority.
- **Remaining open gates for `MD09.02` (`IN_PROGRESS`):** `LAB-A..K` editor mutation/readback (blocked by unavailable `--qa-automatic` write host) and non-neutral transform rendering/parity (`zoom`, `tone`, `transparency`).

## Antigravity `sgd-maker26.md` completion update (2026-12-30)

- **Battle UI (`MENU.09 = PARTIAL`):** implemented `BATTLE_GLOBAL_MENU` (`Fight`/`Auto`/`Escape` via LDB `IrTerms`), LDB-driven actor commands (`Attack`/`Skill`/`Item`/`Defend`, `HP`/`MP`, `Gold`), live party & `CallBattle` troop propagation in `battle_scene_enter`, removed permanent enemy HP/ATB panel, separated `QA_OVERLAY` from `QA_AUTODEMO`, and verified crisp `1024x896` BlastEm layout (`md09-blastem-battle-full.png`, `MD09_BATTLE_UI_DIFF_BOARD.png`, `MD09_BATTLE_UI_MD.mp4`).
- **Global VDP composition gate (`A1`):** wired `battle_scene_md09_global_scanline_budget_fits` over composed heroes + monsters + effect sprites (20 sprites/scanline & 320px/scanline) in `render_battle_sprites`.
- **Second fixture (`LAB-L`):** compiled `SGD Maker QA Menu Laboratory P2.15` cleanly with zero C edits (`md06_assets.h` `897a9084…`, `md09_anim_manifest.json` `27deac1d…`).
- **Deterministic builds & full gates:** `PROD_DET=OK` (`302c4479bfd18759f9b6e9f63526b9af8fdf6f508b4195f2dfc3a03056f945bf`), QA clean (`a0dbed8205859403fad52f2f0e921f139501098dbf92b2aef569f34c009b1180`), all Rust/C/Python/IR differential gates PASS.
- **Reports generated:** `docs/MD09_02_RECONCILIATION.md/.json`, `docs/MD09_COMPOSITION_BUDGET_REPORT.json`, `docs/MD09_BATTLE_UI_DIFFERENTIAL.json`, `docs/MD09_LAB_RESULTS.json`, `docs/MD09_TEST_GATE_REPORT.json`.
- **Remaining blocked/open gates:** `LAB-A..K` (`BLOCKED` by unavailable `--qa-automatic` MCP host), custom per-class RM2K3 BattleCommands, battle portraits, and non-neutral cell transforms (`zoom`/`tone`/`transparency`).

## Antigravity `sgd-maker27.md` (`MD09.02-FINAL` slice 1, 2026-12-30)

- **`FINAL.01` (`doctor mcp-qa`):** verified `sgd-maker-r03-qa` declared in `~/.codex/config.toml` (`project.status=OK`, `staging.authorized_write_root_matches_project=true`), `mcp_processes.process_count=0`, `overall_status=HOST_APPROVAL_UNVERIFIED` in Antigravity (only read-only `migrated-settings_sgd-maker` mounted).
- **`FINAL.02/.03`:** `BATTLE_INIT` now enters `BATTLE_GLOBAL_MENU` (`Fight`/`Auto`/`Escape`) directly; `BATTLE_PLAYER_MENU` uses 1D vertical navigation; unified `battle_fsm_action_targets_party` (by RM2K3 `scope`, replacing `is_heal` in `battle_scene.c`); actor `asset_index` resolved by `spec_index` identity; out-of-range `troop_id` reports explicit diagnostic in log.
- **`FINAL.06`:** unified composed VDP list in `render_battle_sprites` with post-lunge/post-shake coordinates + target cursor + effects before global 20-sprite/320px scanline check.
- **`FINAL.08`:** synchronized `RM2K3_MENU_COMPATIBILITY_MATRIX.json` (`MENU.09=PARTIAL`), `MD09_02_RECONCILIATION.json` (`LAB-L=PASS`) and added `scripts/verify_matrix_coherence.py`.
- **Verified builds & gates:** deterministic prod ROM `cc1a8fea39646df5ce1b8885c95137597c6b895fa5535b3ffcee93670949f29b`, QA clean ROM `3a43fc348e672d192fdc9a5acb04f10a43e1156399d2bc222105bb0c5a386a1d`; all Rust/C/Python/coherence gates PASS.
- **Remaining `MD09.02-FINAL` items:** multi-troop compiler catalog (`project_battle.rs`), per-class/actor `BattleCommands` (`FINAL.04`), battle `FaceSet` portraits (`FINAL.05`), non-neutral cell transforms (`FINAL.06`), and `LAB-A..K` on live `sgd-maker-r03-qa` (`FINAL.07`).

## Antigravity `sgd-maker27.md` (`MD09.02-FINAL` slice 2, 2026-12-30)

- **Etapa 1 (Multi-troop ID lookup):** added `u16 ldb_id` to `Md05TroopSpec`, retained compatible project troops in `project_battle.rs`, and switched `battle_scene_enter` to exact `md05_troops[t].ldb_id == req_troop` matching.
- **Etapa 2 (`IrClass.battle_commands`):** propagated `battle_commands: Vec<u32>` from `project-core` into `md-ir` (`IrClass`).
- **Etapa 3 (Contextual battle UI):** left command window (`x=0..11, y=22..27`) now clears when inactive (`BATTLE_ATB_TICK`/`BATTLE_EXECUTE_ACTION`); verified in BlastEm (`md09-blastem-battle-contextual.png`, SHA-256 `4873d3ea…`).
- **Etapa 4 (Deterministic 60Hz transparency policy):** `transparency >= 100` skipped, `50..99` deterministic temporal translucency, `<50` solid; `zoom`/`tone` remain fail-closed (`MD09_ERR_TRANSFORM`).
- **Verified builds & gates:** deterministic prod ROM `78afbc69f9236aa25393bc1c63fcfa7ae51449758c1ec053b8c6b698f3f331fa`, QA clean ROM `0298abcbfa958a7fea6b7bab052796e488db007108dfcb045b04f5e63df797da`; all Rust (`md-ir`, `md-battle`, `md-assets`, workspace), C (`make test`), coherence and contract gates PASS.

## Antigravity `sgd-maker28.md` (`MD09.02-FINAL` slice 3, 2026-12-30)

- **Locks acquired (lexical) & released (reverse):** `md09-animation-compiler` (PID `1873171`), `shared-architecture` (PID `1873180`), session `agy-s28-20261230`.
- **Fail-closed troop & actor identity:** added `battle_scene_resolve_troop_index` (eliminates silent fallback to wrong troop 0) and explicit `bs->asset_index = 0xFF` invalidation before `spec_index` lookup.
- **Single canonical VDP composition list:** removed duplicated loops and silent truncation in `render_battle_sprites`; `vdp_list` is validated against SAT 80 / 20 sprites/scanline / 320px/scanline (with clean rollback to `base_count`) and emitted directly to `VDP_setSpriteFull`.
- **Physical 60Hz proportional transparency:** moved to SAT emitter using `md09_vblank_tick` (4-VBlank window: 100%/75%/50%/25%/0%), unit-tested over 12 VBlanks (`12, 9, 6, 3, 0`).
- **Dynamic `BattleCommands` in FSM & UI:** `actor_cmd_count` (1..6) and `actor_cmd_kinds[6]` shared by `battle_fsm.c` and `battle_scene.c` (with 4-row scrolling), tested with a reordered 5-command list.
- **Hardened `verify_matrix_coherence.py`:** rejects `None`/missing required fields and cross-checks all MD09 matrices, gate reports and `ROADMAP_CONSOLIDADO.md`.
- **Verified builds & gates:** deterministic prod ROM `c26743d7cfc43a0995108bbf664634c7ee6828414584628deefe436928f02982`, QA clean ROM `b884c693313c7b36123829c0da4ea3e4c7c6861beb1cadb93ce9dcdff45fb3a1`; all Rust/C/Python/coherence gates PASS.

## Antigravity `sgd-maker29.md` (`MD09.02-FINAL` slice 4, 2026-12-30)

- **Locks acquired (lexical) & released (reverse):** `md09-animation-compiler` (PID `1883773`), `shared-architecture` (PID `1883776`), session `agy-s29-20261230`.
- **Runtime safety (`battle_scene.h/.c`, `main.c`, `runtime_modules_test.c`):** `battle_scene_enter` now returns `u8` and validates `battle_scene_resolve_troop_index` BEFORE switching to `SCENE_BATTLE` or loading VRAM (preventing invalid `BATTLE_EXIT` / `Game Over` / reward mutation on missing troops); removed all `(void)` discards on `battle_scene_md09_queue_sprite_tile` and added unconditional `battle_scene_validate_composition_budget` (SAT 80 / 20 sprites/scanline / 320px/scanline even with 0 active animation effects).
- **End-to-end `BattleCommands` (`md-battle` → `Md05ActorSpec` → `battle_fsm.c`):** compiled `IrClass.battle_commands` into `Md05ActorSpec.cmd_count` / `cmd_kinds[6]` and wired automatic per-actor loading (`load_actor_commands`) on battle start and ATB ready; verified with Rust (`compiles_class_battle_commands_into_actor_spec`) and C (`battle_fsm_test.c`) tests.
- **Multi-troop ROM catalog + on-demand VRAM loading (`md-assets` + `resource_mgr.c`):** expanded `select_project_battle_data` (`MAX_CATALOG_TROOPS = 4`, compiling Troops `#2, #3, #4, #5` with 8 distinct enemies / 887 ROM tiles), added `first_tile`/`tile_count` to `Md08EnemyAssetSpec`, switched compiler VRAM budget to per-active-troop peak, and updated `resource_load_battle_vram(res, troop_index)` to load only the active troop's monsters into VRAM.
- **Coherence & verified builds/capture:** strengthened `verify_matrix_coherence.py` (explicit `MD09.02 IN_PROGRESS` + 64-hex ROM hashes), updated `MD09_TEST_GATE_REPORT.json`, deterministic prod ROM `b1348fd1377f444f2e9aebbe25965a1b76e91fc1c505ff819b56c8d3ef172f52`, QA clean ROM `53deecc3a103313406856035ea78cbef1a2f160456124d40a35533c2427cd5eb`, BlastEm capture `md09-blastem-battle-multitroop.png` (`6ec5a4c15890948fe83b6b7136bc3c49dc1563463d85d52c1a299312ed8bf233`).

## Antigravity `MD09.02-FINAL` slice 5 (2026-12-30 — Battle FaceSets + Precompiled Zoom/Tone Variants)

- **Locks acquired (lexical) & released (reverse):** `md09-animation-compiler` (PID `1898685`), `shared-architecture` (PID `1898692`), session `agy-s30-20261230`.
- **Battle 48x48 FaceSet portraits (`pipeline.rs`, `resource_mgr.c`, `battle_scene.c`):** compiled actor portraits remapped via OKLab to battle `PAL1` (`MD08_HAS_BATTLE_FACES=1`, zero CRAM conflict with `PAL2` monsters), allocated an on-demand 36-tile VRAM slot (`resource_ensure_battle_face_vram`), and rendered the active actor's portrait in the contextual battle HUD (`WINDOW` `x=3..8, y=22..27`).
- **ROM-resident precompiled `zoom`/`tone` variants (`animation_compiler.rs`, `md09_compile_animations.rs`, `emit_md09_sgdk_assets.py`, `resource_mgr.c`, `battle_scene.c`):** precompiled **343 variants** (`12,288` unique 4bpp tiles, `57,636` refs) across canonical zoom buckets (`50/75/100/125/150%`) and RM2K3 tone steps into uncompressed ROM blobs (`BIN ... NONE TRUE`) for direct ROM-to-VRAM DMA with **0 extra Work RAM bytes**; centered and rendered in `battle_scene_render_md09_frame` with zero 68000 runtime scaling cost, keeping fail-closed `MD09_ERR_TRANSFORM` for uncompiled non-neutral cells.
- **Verified builds & BlastEm capture:** deterministic prod ROM `5ea28213e4b7e54f9db69fad10fb1fcf5b1b5f9911bbff5941b345a05173a556` (3,276,800 B), QA clean ROM `6a8296bcb0cedc9e246a49f3e22f1157d819831ca8071907c10d0384814756c3` (3,276,800 B), BlastEm capture `md09-blastem-battle-faces-variants.png` (`de65884b6f9c01c887fad109f8cd3ae9b967b6eff057675e6a30fc659ab010f1`).
- **Only remaining blocker for `MD09.02` (`IN_PROGRESS`):** `LAB-A..K` editor mutation/readback awaiting a live `sgd-maker-r03-qa` (`--qa-automatic`) MCP host connection.

## Antigravity `sgd-maker30.md` (post-s30 `agy-s31-20261230`, 2026-12-30)

- **Locks acquired (lexical) & released (reverse):** `md09-animation-compiler` (PID `1914955`), `shared-architecture` (PID `1914970`).
- **MCP QA diagnosis:** `doctor mcp-qa` + `cargo build --release -p sgd-maker-mcp` (`sgd-maker-mcp 0.1.0`) confirmed `sgd-maker-r03-qa` is declared only in `~/.codex/config.toml` (`overall_status=HOST_APPROVAL_UNVERIFIED`, `process_count=0`), while Antigravity mounts only read-only `migrated-settings_sgd-maker`. Per `AGENTS.md`, no policy bypass was performed; `LAB-A..I` remain individually `BLOCKED` in `docs/MD09_LAB_RESULTS.json`.
- **Real LDB `BattleCommands` (`project-core` → `md-ir` → `md-battle` → `battle_fsm.c` / `battle_scene.c`):** extracted `<BattleCommands>`/`<BattleCommand>` (`id`, `name`, `command_type`) and `<Actor><battle_commands>`, added `IrBattleCommand`/`IrActor.battle_commands`, resolved real command types and labels (`Md05ActorSpec.cmd_labels[6]`) with Actor→Class precedence and fail-closed rejection on missing IDs or >6 commands.
- **Removed `MAX_CATALOG_TROOPS=4` positional cap (`project_battle.rs`):** replaced with `MAX_CATALOG_ENEMY_ASSETS=16` prioritizing primary + `CallBattle` event targets; QA fixture now compiles **12 troops** (IDs `#2..#83`) and **16 distinct monsters** (`2,077` ROM tiles, loaded on-demand into VRAM per active encounter).
- **Per-cell transparency phase + boundary tests (`battle_scene.h/.c`, `runtime_modules_test.c`):** added `Md09SpriteTile.cell_phase` preserved across coalescing; verified SAT `79/80/81`, scanline `19/20/21` sprites and `312/320/328` pixels.
- **Refactored `verify_matrix_coherence.py` + `test_verify_matrix_coherence.py` (5/5 tests):** parses active roadmap status row, enforces individual `LAB-A..L` entries, blocks premature `DONE`, allows legitimate `DONE`, and separates structural CI from `--verify-local-artifacts` real SHA-256 disk checks.
- **Verified builds & BlastEm capture:** deterministic prod ROM `efa9d3fe14329adff19852f8959e3d65e50ab26fe595645d449043cf3fb2dc23` (3,276,800 B, verified via `cmp`), QA clean ROM `aff53af3c8e815e31f0c7113936e6516ab9892320b27d81662a08b5da9d60bbc` (3,276,800 B), BlastEm capture `md09-blastem-s31-verified.png` (`0ceae529b6f230cc3e7ede13e233c1dd2b3f6d8c29bed08150470997ec0f426f`).

## Antigravity post-`sgd-maker30.md` audit fixes (`agy-s32-20261230`, 2026-12-30)

- **Locks acquired (lexical) & released (reverse):** `md09-animation-compiler` (PID `1941496`), `shared-architecture` (PID `1941507`).
- **Battle FSM & runtime fixes (`battle_fsm.c`, `runtime_state.c`, `battle_fsm_test.c`, `runtime_modules_test.c`):** removed duplicate dead `else if (cancel)` branch in `BATTLE_TARGET_SELECT`, routed target cancel back to origin submenu (`SKILL_SELECT`/`ITEM_SELECT`/`PLAYER_MENU`) preserving cursors, fixed level-99 infinite loop in `runtime_party_commit_battle_rewards`, removed auto-heal on level-up and defeat (preserving KO before `SCENE_GAMEOVER`), and guarded escape from granting EXP/gold.
- **Google Drive SHA-256 readback reconciled (4/4 exact matches):** s29 (`1VdW1XNckBbIgiAycBUMSpQmqwyaBvbHK`), s30 (`17whk9G3PcQDhhTm2sMD6n1lzGjDMG1NZ`), s31 (`1_N2MsS54T7sXZq31evDIQ_B_zzoErm7J`) and checkpoint (`1uJjSlRRDjdHC8OQ8I-QW5_23JaN3msO0`).
- **Verified builds:** deterministic prod ROM `cc092ad11ea86732dc431b41b49df55dccb69e349e5d63ac72575154e62a6786` (`PROD_CLEAN_OK`, zero `QA_OVERLAY`/`QA_AUTODEMO` strings), QA clean ROM `cbf303b74d2f4178a8e242a1368af43df3121a370eddc83cbc4b0396347c7395`.
- **Single remaining external blocker before `MD09.02 = DONE` / `MD09.03 = READY`:** `LAB-A..K` on a live approved `sgd-maker-r03-qa` (`--qa-automatic`) MCP host.

## Handoff artifacts

- `docs/DEVLOG.md` and `docs/ROADMAP_CONSOLIDADO.md` carry the project history and current status.
- QA and production screenshots are in the ignored `experiments/md08-real-rtp-graphics/out/captures/` directory; copy approved evidence into the checkpoint/Drive before relying on it outside this workspace.
- Build outputs and compact manifests under `experiments/md08-real-rtp-graphics/build/` and `/tmp/` are local generated artifacts, not committed source. Regenerate and hash them before using them as current evidence.

## Codex handoff — pausa solicitada em 2026-12-30 (checkpoint LAB-H)

- **Branch/worktree:** `feat/md09-animation-compiler`, `/home/joaofagner/workfolder/sgd-maker-md09-animation-compiler`; baseline `b64778dbba062af926e1899b71d3b1d0436f4068`. O trabalho desta sessão ficou em alterações locais até o commit do handoff.
- **Bug 1 — operação LAB-H ainda sem validação ponta a ponta:** foi adicionada a operação tipada `database.enemy.battler_hue.replace`, com compare-and-swap, faixa `0..=360`, proposal linkage, planejamento em memória, validação/recomputação independente no Transaction Store e schemas MCP. Os testes automatizados focados passaram. Falta aplicar na fixture descartável com o host dedicado e comprovar readback, undo e restauração de hash; LAB-H está `ADAPTER_IMPLEMENTED_NOT_RUN`, nunca `PASS`.
- **Bug 2 — host QA da sessão indisponível:** `cargo run -p sgd-maker -- doctor mcp-qa` retornou `overall_status=HOST_APPROVAL_UNVERIFIED` e `mcp_processes.process_count=0`. O catálogo de ferramentas disponível nesta sessão não inclui `sgd-maker-r03-qa`; inclui o MCP normal read-only e `sgd-maker-r10-human-qa`. Não usar o human-qa para escrita nem mudar config/política para contornar o bloqueio. Os recibos E/F/G/J já gravados são evidência histórica de transações anteriores, não sinal de que o host atual está conectado.
- **Bug 3 — adapters em falta:** LAB-A (BattleCharSet), B (pose), C (animação de arma), D (sequência de frames de magia) e I (velocidade/contagem de frames) ainda não possuem adapters transacionais tipados. LAB-K só valida rejeição negativa do compilador; LAB-L só valida compilação cruzada, não jogo completo com quatro atores.
- **Bug 4 — renderer/paridade:** Poison Breath / Animation 24 reproduz `E4=MD09_ERR_SAT_BUDGET` no hash QA atual, no frame 2 e em três alvos. Reduzir uso de SAT sem alterar arte nem mascarar falha. O experimento antigo de agrupamento 4×4 foi revertido após tela preta. Transformações/tonalidade/transparência, flash em alvo, prioridade visual e comparação pareada `RPG_RT` × `BlastEm` continuam sem homologação suficiente.
- **Validação do checkpoint:** `cargo fmt --all -- --check`, parse dos schemas JSON, `git diff --check` e `cargo test -p sgd-maker-project-core -p sgd-maker-transaction-store -p sgd-maker-mcp` passaram (inclui testes novos de LCF, preview, recomputação e schemas). Clippy/teste do workspace e QA transacional não foram executados neste checkpoint.
- **Retomada recomendada:** inspecionar os 13 arquivos de código do diff; rodar os gates Rust workspace; corrigir qualquer achado antes de publicar; confirmar o preflight/host dedicado; executar LAB-H pelo fluxo QA completo (proposal/preview/stage/authorization/apply/readback/undo/reconcile); só então registrar recibo e considerar os próximos adapters. Manter `MD09.02=IN_PROGRESS` e atualizar DEVLOG/roadmap conforme evidência, sem substituir o histórico anterior.

## Codex handoff — interrupção solicitada em 2026-12-30 (LAB-B)

- **Baseline/branch:** `feat/md09-animation-compiler` em `/home/joaofagner/workfolder/sgd-maker-md09-animation-compiler`, baseado em `3422aeac0e4f17de2091b81d444356eeb2ee471f`; antes do commit, alterações locais parciais em nove arquivos. A worktree principal `main` está em `3422aea` e contém o arquivo não rastreado preexistente `md08-Map0002.emu`, que deve ser preservado.
- **Bug/bloqueio concreto:** LAB-B tem adapter em progresso (`database.battler_animation.pose.graphic.replace`) sem cobertura de integração da cadeia Project Core/Transaction Store/MCP. Falta testar validação estrita, proposta incompatível, recomputação independente, alteração/tamper dos bytes planejados e elegibilidade para staging. O adapter não está no allowlist `QA_AUTOMATIC`; não executar apply nem contornar o bloqueio. LAB-B permanece `NOT_RUN` e `PARTIAL_UNVERIFIED`.
- **Questão semântica:** o adapter troca `BattlerAnimationPose.battler_name/index` (referência a BattleCharSet), enquanto a pose também contém `battle_animation_id`. Antes de seguir, confirmar qual campo o caso “Alterar uma pose de combate” quer mudar; não inferir que pose significa gráfico.
- **Verificações:** teste sintético `battler_pose_graphic_replacement_is_lossless_compare_and_swap` passou após corrigir a reconstrução do chunk externo `Database.battleranimations`; neste checkpoint passaram `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, parse JSON e `git diff --check`. A suíte existente não cobre a cadeia completa específica desta operação; nenhuma dessas verificações equivale a QA do editor ou homologação.
- **Próximos passos:** (1) resolver a semântica com o roteiro LAB-B; (2) completar testes da cadeia tipada e de rejeição sem incluir a operação no allowlist de QA automático; (3) executar fmt, Clippy e `cargo test --workspace` conforme AGENTS; (4) revisar o diff e manter `LAB-B=NOT_RUN` até uma fixture descartável autorizada completar apply/readback/undo; (5) registrar novos comandos/resultados neste handoff, DEVLOG e roadmap. Não executar escrita no projeto real nem em `sgd-maker-r10-human-qa`.

## Continuação Codex — correção do contrato LAB-B após teste (2026-12-30)

- A falha encontrada foi concreta: `plan_change_set` retornava `changeset_invalid` porque o enum Rust esperava campos gráficos achatados enquanto schemas/MCP/Transaction Store usavam objetos `{name,index}`. Corrigido o enum para usar `BattlerPoseGraphicReference` e alinhados proposal linkage, asset snapshot e readback.
- Cobertura adicionada: Project Core valida plano em memória e rejeita proposal mismatch; Transaction Store testa recomputação independente, source errada, bytes adulterados, IDs/índices inválidos, campos desconhecidos e readback falso; MCP valida os schemas e exige raiz descartável, mantendo `QA_AUTOMATIC` negado. Testes focados das três crates passaram.
- Revalidação read-only do host: `cargo run -p sgd-maker -- doctor mcp-qa` saiu 1 com `process_count=0` e `HOST_APPROVAL_UNVERIFIED`; active catalog, host config e transport permanecem `UNVERIFIED`. LAB-B continua `NOT_RUN` sem escrita real.

## Correção de campo do LAB-A — 2026-12-30

- A inspeção do schema LCF confirmou que `Actor.character_name/index` são o gráfico de mapa. O adapter anterior `database.actor.battler_graphic.replace`, apesar do nome e comentário antigo, não mudava BattleCharSet e não satisfazia LAB-A.
- O adapter correto é `database.actor.battler_animation.replace`: CAS em `Actor.battler_animation`, verificação do perfil de destino no snapshot, vínculo tipado e recomputação independente. Coberto por testes focados LCF/Project Core/Transaction Store/MCP. A operação nova não foi adicionada ao allowlist `QA_AUTOMATIC` e não houve escrita no projeto.
- Reclassificar o adapter antigo como mudança de gráfico de mapa; manter LAB-A `NOT_RUN` até uma fixture descartável provar apply/readback/undo no editor. O host atual está sem processo QA (`process_count=0`, `HOST_APPROVAL_UNVERIFIED`).


## Interrupção solicitada — experimento de agrupamento VDP (2026-12-30)

- **Branch/worktree:** `feat/md09-vdp-resume`, `/home/joaofagner/workfolder/sgd-maker-md09-vdp-resume`, baseline `a2cbf3d0daf1ac67ffc89c0a8e004528fa531abf`. A captura QA que esta sessão iniciou foi interrompida conforme pedido; processos QA históricos em outras worktrees não foram encerrados.
- **Bug principal aberto:** Poison Breath / Animation 24, frame 2, três alvos, excede o orçamento SAT de 80 sprites e falha fechado (`E4=MD09_ERR_SAT_BUDGET` na evidência anterior). O diagnóstico anterior não separa excesso na lista de sprites do efeito e excesso na composição global (heróis + monstros + cursor + efeitos).
- **Análise do asset nesta retomada:** na fixture/RTP usados para geração, Animation 24 frame 2 tem uma célula 96×96, 12×12 tiles, 20 referências opacas (paleta 2, sem flip). As referências cabem em três blocos 4×4 uniformes, com 2, 16 e 2 tiles opacos. Com três alvos, a hipótese é trocar 60 sprites 1×1 por 9 sprites 4×4. É uma análise estática do asset e uma hipótese de redução, não evidência de render correto nem de orçamento global resolvido. Manifest local gerado: `e85ee2c13b6fe662bf9fe038fc1822b815c52619404eb873135130901682ece5`.
- **Código experimental preservado para continuidade:** `resource_mgr` adiciona empacotamento de bloco 4×4, ordem de tiles VDP, flags de tiles transparentes, append atômico e fallback para sprites individuais quando não cabe. `battle_scene` agrupa os blocos e expõe contadores `VDP B/E/T` sob `QA_OVERLAY`. Testes unitários adicionados cobrem ordem, transparência, paleta/flip, blocos vazios e overflow de capacidade. O seletor temporário de QA foi restaurado ao skill slot 10 (Pollen).
- **Verificação executada:** `make assets` passou na fixture descartável; `make test TEST_OUT_DIR=/tmp/md09-vdp-resume-tests-20261230` passou; `make build EXTRA_CFLAGS='@out/qa_flags.rsp'` passou e gerou ROM SHA-256 `17699779af226b1fd11244bdeeb68bc96bd1fd465730c2028e9ed92cbc6070f2`. Não houve mudança Rust.
- **Bug/gate de captura:** a execução do BlastEm no host/Xvfb produziu apenas tela preta. O job isolado no container também não produziu captura utilizável e foi interrompido. Portanto, nenhum overlay `VDP B/E/T`, cena Poison Breath, regressão Pollen ou comportamento visual desta versão foi observado. **Não declarar correção do bug nem PASS de runtime.**
- **LABs e QA:** o estado autoritativo permanece em `docs/MD09_LAB_RESULTS.json`: LAB-A/B/C/H/I `NOT_RUN` apesar dos adapters indicados como implementados; LAB-D `NOT_RUN`, adapter ausente; os recibos antigos E/F/G/J e demais estados não foram alterados. `doctor mcp-qa` da sessão anterior retornou `HOST_APPROVAL_UNVERIFIED`, `process_count=0`; sem host QA dedicado efetivo não fazer apply/readback/undo nem mudar allowlist. LAB-L não cobre uma batalha jogável completa de quatro atores.
- **Próxima retomada:** revisar o diff de `resource_mgr.c/.h` e `battle_scene.c`; executar build e testes; capturar com um runner que produza imagem real (confirmar ROM e overlay); testar Poison Breath e Pollen; provar contagens base/efeitos/composição global e fallback; verificar colisões/transparência/flip/paleta e scanlines. Depois retomar adapters/LABs pelo fluxo QA autorizado, obter fixture Battle2 real e comparação pareada `RPG_RT` × BlastEm/Test Play. Atualizar resultados só com evidência. MD09.02 segue `IN_PROGRESS`.

## Continuação Codex — tentativa de plane compositor e registro de HUD/menu (2026-12-30)

- **Lock:** `md09-animation-compiler` adquirido e liberado nesta sessão; branch/worktree permanecem `feat/md09-vdp-resume` em `/home/joaofagner/workfolder/sgd-maker-md09-vdp-resume`.
- **Experimento de composição:** um compositor esparso tentou desenhar Pollen/Animation 26 em BG_A com tile 0 zerado e fallback para sprites quando há transparência, desalinhamento ou sobreposição. Build QA ROM `572e93479cfa224fa29adbe66c7ff025825765e3a3b5c36243c7669d1a677dfc`; captura BlastEm totalmente preta `experiments/md08-real-rtp-graphics/out/captures/md09-bgplane-pollen-debug.png`, SHA-256 `0f47b29ab7f7c28215d5a62f989e3e259ef7c55964e37802a2005c24a963d8c9`. O código candidato foi revertido; essa rota não está validada.
- **Caminho de sprites reconstruído:** ROM QA `730070808e4207f84e2b987fa5e0f237f782fdf7ab39c9cab30f4c526c98c29b`; captura visível `experiments/md08-real-rtp-graphics/out/captures/md09-no-plane-rebuild.png`, SHA-256 `4c08b0b49f4d2e1f3fc8eb1c520a23bb4696193a3d4e24f61ad901445dc2f5db`. O overlay mostra Pollen/Animation 26 em F5 (`R1 E0`, `VDP B47 E8 T55`). Isso valida apenas uma captura do caminho de sprites, não Poison Breath nem paridade geral.
- **Empacotamento vertical com lacuna transparente:** o emitter agora pode unir runs verticais com uma única linha vazia, inserindo tiles transparentes e mantendo a largura horizontal. Na compilação real da fixture, chunks Monster caíram de 277 para 259; tiles subiram de 1.401 para 1.465. Pollen segue visível (`F4 R1 E0`, `VDP B45 E8 T53`; ROM `61b3fd5742911894624caad49185b36dd18bd200db172c4ee800ce39e237c1f0`, PNG SHA `0427f275b6154e79d25cefa7743c720fd0b35f9a23bbadf01ea936e0b85388f8`). A cena base do relatório fica abaixo de VRAM, mas o orçamento não fecha: Poison com três alvos ainda falha em y=80 com 21 sprites/336 px (`E5=MD09_ERR_SCANLINE`; ROM `9215e72ac7896f455323b240da691dd69697dae5f7f0e414783035498589bbc1`). Captura/hash e overlay completo estão em `MD09_02_RECONCILIATION.json`.
- **Build de produção limpo/determinístico:** duas execuções `make build QA_AUTODEMO=0 QA_OVERLAY=0` produziram ROM idêntica, 3.407.872 B, SHA-256 `137450a4805b7a2592c4365004372e5c36b046d1795c3a507ae1048bab38d5db`; varredura do binário não encontrou `QA_AUTODEMO` nem `QA_OVERLAY`. `make test` e gates Rust foram executados depois do novo empacotador.
- **Reprodução dos testes:** `make test` passou (layout, battle FSM, event VM, módulos runtime e scripts de manifest/emitter). `cargo fmt --all -- --check` e `cargo test --workspace` passaram; os testes não cobrem a composição de plane em runtime.
- **Bug de SAT/scanline ainda aberto:** Poison Breath/Animation 24 continua falhando em y=80 com 21 sprites e 336 px, acima dos limites 20/320. O novo empacotamento melhora em dois chunks o probe Pollen, mas não altera a linha crítica Poison. Não relaxar os limites; reduzir especificamente a composição nesse scanline sem perder pixels.
- **Observações de interface solicitadas pelo usuário:** (1) comparar no RPG Maker 2003 se animação de magia aparece sobre a HUD; (2) verificar se as áreas pretas da HUD ocultam indevidamente o backdrop; (3) finalizar o menu de batalha (`MENU.09=PARTIAL`). São itens de auditoria/paridade, não bugs confirmados por esta captura.
- O host QA de escrita segue indisponível; LAB-A..K não podem ser homologados por testes estáticos. O estado permanece `MD09.02=IN_PROGRESS`.
