# Checkpoint MD08 — reauditoria e layout de batalha

# Checkpoint MD08 — complemento de composição de batalha

**Data:** 2026-12-20
**Estado:** `IN_PROGRESS`
**Trilha:** Mega Drive / MD08.02.01, MD08.05, MD08.07
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`

## Baseline e isolamento

- Base MD07: `b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`.
- Revisão no início deste complemento: `0a2b0e26d9c111a75bc43a868e9b57a139031ad4`.
- Commit de implementação e documentação desta etapa: `033d4f1e9c0cb9eb2e5c30fe730ab79d3222d89e`, já enviado a `origin/feat/md08-real-rtp-graphics` e confirmado no readback GitHub.
- Commit de registro Git subsequente: `50459169d166027ecdfed618dd8dc72056b01350`, confirmado como HEAD remoto antes do readback final do Drive.
- Branch/worktree permanecem dedicadas a MD08. Nenhum arquivo de `crates/`, `plugins/`, `scripts/` ou do checkout `main` foi editado.
- O lock da sessão `md08-battle-continuation-20261220` foi liberado e uma tentativa exclusiva não bloqueante confirmou a trilha livre. A sessão `md08-drive-readback-20261220` readquiriu o lock para fechar o primeiro sync do Drive e também foi liberada. Esta verificação final readquiriu o lock como `md08-multiformation-parity-20261220`; nenhuma fonte foi alterada nesta inspeção e a liberação ocorrerá após o checkpoint ser enviado e lido de volta.
- `docs/DEVLOG.md` e `docs/ROADMAP_RM2K3_AI_STUDIO.md` já tinham alterações locais e foram mantidos. `docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md` e `docs/adr/0029-architecture-boundaries-and-multiagent-continuity.md` já estavam sem rastreamento nesta branch; foram preservados sem staging.

## Alterações

- `battle_layout.c/.h`: layout geométrico de até quatro slots por lado. Usa dimensões pixel informadas, mantém posições da tropa quando o espelhamento cabe sem sobreposição e aplica grade determinística na metade esquerda em caso de colisão/posição inválida.
- `main.c`: inimigos à esquerda e heróis à direita; espelhamento horizontal no hardware VDP com reordenação das colunas de origem; deslocamentos de ataque para dentro; cursor individual baseado nos tiles System2. A UI tem painéis separados para mensagem, inimigos, grupo e comandos, usando recursos System/System2, com barras HP/MP/ATB e estados.
- `battle_fsm.c/.h`: seleção e navegação de habilidades/itens e salto de alvos mortos/inativos, mantendo a FSM ATB existente.
- `Makefile` + testes C: targets de layout e FSM.
- Não foi adicionada barra LIMIT. Event VM, menus, SRAM e XGM2 existentes foram preservados.

## Validação executada

- `make test`: passou. Cobre layout 1×1, 3×2, 4×4 sintético com dimensões inimigas variadas, geometria inválida, transição ATB, habilidade/item e salto de alvo morto.
- Duas cópias temporárias limpas e independentes regeneraram assets instalados e executaram `make clean` + `make all QA_AUTODEMO=0`. SGDK: `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`.
- Ambas as ROMs: `262144` bytes; SHA-256 idêntico `8a4c3269af706911633325fefc87f1ff6238c249964a517af7b5724b4d503af1`. Sem `-DQA_AUTODEMO`.
- BlastEm/Xvfb executou a ROM da build final. Capturas reais mostram exploração, menu, composição 1×1, alvo, habilidades e itens. O MP4 é uma captura visual real de 15 s, sem faixa de áudio. `SDL_AUDIODRIVER=dummy` foi usado nessa captura visual e não valida audibilidade XGM2.
- A prancha `sgd-maker-md08-graphics-fix-comparison.png` mantém os cinco estágios e atualiza as amostras finais BattleCharSet/Monster para a nova orientação. RTP original: `Male Hero A.png` SHA-256 `dc7dc80f79a708c55fe6661e94c6b437386c285aeee6b6ab9aa7418492266433`; `Goblin.png` SHA-256 `3b3454e2fa40476bfc0760d0d4709c62d6cef67857207509855a17362273861d`.
- Hashes e tamanhos dos artefatos estão em [sgd-maker-md08-graphics-fix-build-info.md](sgd-maker-md08-graphics-fix-build-info.md). `git diff --check` passou.

## Gating e pendências

- Só foi executado um encontro real com um ator e um inimigo. A fixture gera uma superfície única de ator `48×48` e uma de monstro `48×80`. Múltiplos battlers com assets/dimensões reais, mudanças de formação e animações simultâneas não estão demonstrados; 3×2/4×4/mistos são testes sintéticos do layout.
- `integrations/md-assets/src/bin/md06_compile.rs` ainda constrói em código um `IrDocument` de batalha com `Alex`, `Goblin` e `GoblinScout` contendo um único membro. Não há ligação entre party/tropas e referências BattleCharSet/Monster extraídas do LDB; por isso a captura runtime continua 1×1 e não comprova formações do projeto.
- Efeitos/armas não têm camada de renderização própria neste incremento; somente o avanço do battler e as poses de herói existentes foram ajustados. O posicionamento de efeitos, armas e animações simultâneas segue pendente.
- Não foi medido limite de sprites por scanline.
- Não foi capturada cena equivalente no `RPG_RT.exe`; a prancha avisa que a captura existente usa outra cena/câmera e não prova paridade.
- SRAM/cold boot e XGM2 audível não foram repetidos neste complemento.
- `MD08.02`, `MD08.05` e `MD08.07` seguem `IN_PROGRESS`; não declarar `PASS`.
- Próximo gate: substituir a fixture literal pela party/tropa e associação de assets extraídas do projeto, carregar superfícies por entidade e dimensões do arquivo original, depois capturar a mesma formação no `RPG_RT.exe` e BlastEm, incluindo 1×1, 3×2 e 4×N.
- Oito artefatos foram atualizados in-place na pasta plana [Meu Drive / antigravity / sgdmaker](https://drive.google.com/drive/folders/1PPPQ-tLp2kfD10_YiUeR6roJTJTjNxiF), sem criar subpastas/cópias. Readback de metadados confirmou título, MIME, tamanho e SHA-256 de cada arquivo contra a cópia local; os mesmos oito IDs foram preservados. O build-info local registra os hashes. O checkpoint técnico mantém os gates abertos descritos acima.

---

# Checkpoint anterior — reauditoria e layout de batalha (histórico supersedido)

**Data:** 2026-12-20
**Estado:** `IN_PROGRESS`
**Trilha:** Mega Drive / MD08.02
**Branch:** `feat/md08-real-rtp-graphics`
**Worktree:** `/home/joaofagner/workfolder/sgd-maker-md08-gfx`

## Baseline

- Base MD07: `b6048097eae4529a1f99fb7bdc0ce5b34e7eea3d`.
- HEAD de entrada e `origin/feat/md08-real-rtp-graphics`: `0a2b0e26d9c111a75bc43a868e9b57a139031ad4`.
- A branch diverge da `origin/main` (`26` commits só em `main`, `16` só em MD08); não integrar `main` inteira sem revisão de limites.
- Ao iniciar este incremento, `docs/DEVLOG.md` e `docs/ROADMAP_RM2K3_AI_STUDIO.md` já tinham alterações locais. Foram preservadas e complementadas; não houve `reset`, `clean` ou descarte.

## Trabalho desta etapa

- Auditoria do compilador confirmou que os assets são resolvidos por nome fixo (`Exterior`, `Actor1`, `Male Hero A`, `Goblin`, `Grassland`, `System`, `System2A`) em `integrations/md-assets/src/bin/md06_compile.rs` e que a cena `Village` e suas camadas são construídas manualmente. A flag de assets reais exige recursos válidos, mas não torna a seleção orientada pelas referências reais do projeto.
- `integrations/md-audio/src/bin/md07_compile.rs` ainda gera faixas e inventário padrão (`default_*`); música, itens e recursos de áudio não vêm do projeto compilado.
- MD08.01 incorporou os documentos P0 de `origin/main` (`docs/ENGINEERING_STANDARD.md`, `docs/ROADMAP_CONSOLIDADO.md`, ADR 0029) a esta branch por arquivo. Não houve cherry-pick de código, CI ou scripts; o checkout `main` e os caminhos `scripts/`, `crates/` e `plugins/` ficaram intactos.
- A captura de batalha anterior tinha sobreposição de texto, barras e comandos. Em `experiments/md08-real-rtp-graphics/src/main.c`, as linhas foram separadas para log, status, barras e opções de comando. `battle_fsm.c` mantém a sequência de ações e usa navegação D-pad 2×2.
- O runtime continua com Event VM, FSM ATB, menu, áudio XGM2 e SRAM existentes. Este patch não extrai esses subsistemas nem resolve a dependência de demonstração.

## Verificação

- Build executado em cópia temporária de `HEAD` com os dois arquivos C modificados copiados por cima: `make all QA_AUTODEMO=0` em `/tmp/sgd-maker-md08-ui-check-20261220/experiments/md08-real-rtp-graphics`.
- Build terminou com sucesso no SGDK pinned `ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31`; não foi usado `-DQA_AUTODEMO`. É uma build única, não duas builds limpas reproduzíveis.
- ROM temporária: `262144` bytes; SHA-256 `0ec7ede4054b59298985c70ea0d7c3f7fed7e27a5112a806e9caf4343347169c`.
- Test Play em BlastEm/Xvfb: D-pad moveu foco entre Attack, Skill, Item e Defend; Attack abriu seleção de alvo e executou `Alex hits Goblin 16`.
- Captura visual local ignorada pelo Git: `experiments/md08-real-rtp-graphics/out/captures/md08-battle-ui-layout-check-20261220.png`, 800×600; SHA-256 `20c72d1131e4b4e89901374005e9b0225ae3a392ebf5a751a4a973df115ebe76`.
- `git diff --check` passou. Formatação/Clippy/testes Rust não foram repetidos porque não houve alteração Rust nesta etapa.

## Gates e pendências

- **MD08.02:** `IN_PROGRESS`; o layout do menu de batalha foi verificado em BlastEm. Faltam as demais telas, margem e clipping em exploração/diálogo, comparação com RPG_RT.exe e repetição dos ciclos completos.
- **MD08.03/04/07/09:** pendentes: resolver assets a partir das referências do projeto, importar mapas/IR em vez de dados `Village` fixos, consumir dados reais de batalha e conectar entrada única de compilação.
- **MD08.06/08/10/11:** pendentes: generalização de atores/animações, runtime reutilizável, segunda fixture independente, medidas reais de hardware e gates de qualidade.
- Duas builds limpas, gameplay integral, SRAM em cold boot, áudio real e publicação no Google Drive não foram repetidos nesta etapa. Não declarar `PASS` para MD08.02 nem para a evolução MD08.
- Nenhum commit, push ou upload Drive foi feito nesta continuação.

## Lock

- O PID anterior `1552984` (com filho `1553048`) mantinha `flock` sem metadados de sessão. Ambos foram encerrados após autorização direta do usuário.
- O lock oficial foi adquirido e liberado após o checkpoint da correção gráfica pela sessão `md08-analysis-dev-20261220`, PID `1848884`.
- Para a continuação MD08.01, o lock foi readquirido pelo `scripts/session_lock.py`, sessão `md08-p0-audit-20261220`, PID `1867800`; será liberado depois de salvar este checkpoint atualizado.

## Próxima ação

Reconciliar o contrato MD08 com o Engineering Standard/P0 sem merge indiscriminado de `main`; depois substituir seletores e cenas fixos por referências fornecidas por `md-ir`/`md-map`, mantendo os módulos existentes e o runtime de Trilha A.

# Continuação — validação de formação incompleta (IN_PROGRESS)

**Data:** 2026-12-20
**Branch/HEAD remoto confirmado:** `feat/md08-real-rtp-graphics@3b47d3b236328f44c7a44b154a3bb81d19deb82d`. A consulta `git fetch origin feat/md08-real-rtp-graphics` confirmou o mesmo HEAD remoto. `origin/main` foi consultada e está em `fcc2a371f25bbb38a3548ae7d23a2641129ed148`.

- `AGENTS.md`, `docs/ENGINEERING_STANDARD.md`, ADR 0029 e roadmap foram relidos nesta retomada. Os gates P0 aplicados foram lock exclusivo, testes direcionados, preservação de worktrees, diagnóstico explícito e não declarar PASS amplo.
- Estado observado em `md-ir/src/reader.rs`: a conversão de `TroopInfo` só copia `member_count` e `page_count`; `IrTroop.members` fica vazio. `md-battle` anteriormente ignorava a divergência, portanto uma futura ligação do IR real ao `md06_compile` produziria tropa sem membros sem erro.
- `integrations/md-battle/src/compiler.rs` agora retorna erro explícito quando `members.len() != member_count`, após checar primeiro o limite existente de quatro para preservar o diagnóstico anterior. Teste negativo em `integrations/md-battle/tests/md05_battle_compiler.rs` confirma o caso não decodificado.
- Validação executada: `cargo fmt --manifest-path integrations/md-battle/Cargo.toml -- --check`; `cargo clippy --manifest-path integrations/md-battle/Cargo.toml --all-targets -- -D warnings`; `cargo test --manifest-path integrations/md-battle/Cargo.toml` (7 testes de integração passaram, 0 falhas); `git diff --check` passou.
- A Trilha A tem alterações locais em `crates/project-core/src/inspect.rs` e outros arquivos; não foram lidos/escritos bytes do checkout dela nem alterados arquivos `crates/` nesta worktree MD08. O contrato read-only de `TroopMember` precisa ser coordenado com o trabalho ativo da Trilha A antes de compilar formações reais.
- Lock oficial da sessão atual: `megadrive` (`codex-md08-formation-compile-20261220`) e `shared-architecture` (`codex-md08-troop-contract-20261220`) ativos até registrar este checkpoint; liberação em ordem inversa após validar o registro.
- Commit local: `80f2c28` (`fix(md-battle): reject incomplete troop formation IR`). Push pendente: `git push` falhou sem Username/credenciais no ambiente sem TTY; `gh` não está instalado; o conector GitHub retornou 403 `Resource not accessible by integration` ao criar blob. O remoto permanece em `3b47d3b`, portanto nenhuma CI remota foi iniciada.
- Estado continua `IN_PROGRESS`. Nenhuma ROM nova, BlastEm, comparação com RPG_RT.exe, medida de sprites por scanline, cold boot SRAM ou homologação auditiva foi executada nesta continuação.
