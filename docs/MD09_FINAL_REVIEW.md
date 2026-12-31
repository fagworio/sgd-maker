# MD09.02 — revisão final antes de pausar a evolução

Data da revisão: 2026-12-31  
Baseline desta revisão: `a703b6334b535c71e459dcdfdd3b22a27bd2f7e6` (`main`, igual a `origin/main`)  
Estado: **IN_PROGRESS; evolução pausada a pedido do proprietário para revisar progresso e escolher bugs individualmente.**

## Resultado técnico desta rodada

O fast path publicado copia tiles 4bpp alinhados numa célula vazia e materializa flips H/V. Os testes de pixel cobrem os quatro estados de flip, transparência e contagem de tiles/paletas. No perfil Pollen/slot 10, dez chamadas integradas do BlastEm caíram de 16.718.604,7 para 16.199.845,9 ciclos médios (-3,10%); o step lógico 20 foi idêntico byte a byte. Para Poison/slot 8, o build normal também teve igualdade byte a byte no step lógico 20. Um perfil diagnóstico `-fno-inline` do helper caiu apenas 0,00739%, com candidata melhor em 49/100 pares e pior em 51/100: sem ganho repetível demonstrado para esse perfil.

Esses resultados dão evidência positiva de desempenho no workload Pollen medido e preservação visual nos pontos amostrados. Não medem 68000 físico, SAT completo, VRAM/DMA, VBlank, todos os frames, Battle2 ou paridade com RPG Maker 2003. `QA_PIXEL_PLANE` continua opt-in.

## Estado dos LABs e adapters

| LAB | Estado atual | Próxima prova necessária |
| --- | --- | --- |
| A | `NOT_RUN`, adapter implementado | Aprovação suportada para a operação correta de BattleCharSet; apply/readback/undo e Test Play |
| B | `NOT_RUN`, adapter implementado | Aprovação suportada, apply/readback/undo e conferir pose no editor/runtime |
| C | `NOT_RUN`, adapter implementado | Confirmar no editor que o alvo do roteiro é `Item.weapon_animation`; depois transação e Test Play |
| D | `NOT_RUN`, adapter implementado estaticamente | Aprovação suportada, apply/readback/undo e verificar sequência de frames |
| E/F/G | `PASS` | Recibos e restauração exata já registrados em `MD09_LAB_RESULTS.json` |
| H/I | `NOT_RUN`, adapters implementados | Aprovação suportada, apply/readback/undo e conferir hue/velocidade no runtime |
| J | `PASS` | Rejeição fail-closed registrada |
| K | `COMPILER_NEGATIVE_PASS` | Não equivale a homologação de runtime |
| L | `PASS` | Compilação cruzada sem edição C; não prova batalha jogável com quatro atores |

O `doctor mcp-qa` foi executado nesta revisão e saiu com código 1: `process_count=0`, `NO_MATCHING_PROCESS`, `HOST_APPROVAL_UNVERIFIED`; catálogo, configuração ativa e transporte permanecem `UNVERIFIED`. A fixture MD09 continua consistente (`project_id=sha256:80cff767…`, revisão `sha256:0a691095…`). O inventário read-only encontrou sete transações históricas. Nenhuma transação, recuperação, limpeza ou escrita LCF foi feita. Não usar o transactor R10 ligado a outra fixture e não ampliar o allowlist `QA_AUTOMATIC`.

## Lista priorizada para corrigir ou confirmar individualmente

1. **Overlay QA instável e telemetria incompleta — defeito confirmado no diagnóstico.** Combinações anteriores de campos dinâmicos causaram Address Error e tela preta. A formatação limitada atual voltou a renderizar, mas a causa completa não foi isolada e o overlay ainda cobre texto de batalha/menu. Corrigir/validar o overlay antes de confiar em novos contadores.
2. **Limite de Poison/SAT — falha histórica confirmada; estado da candidata final ainda incompleto.** O probe histórico registrado em `MD09_TRANSFORM_BUDGET_EVIDENCE.json` reproduziu Animation 24 no frame 2 com três alvos: `E4=MD09_ERR_SAT_BUDGET`, falha fechada. Em outra revisão antiga, o limite de scanline também foi excedido. A candidata final só tem paridade visual de um frame Poison registrada; não concluir que todos os estados/lunge/morte estão fechados. Próxima correção deve medir lista global de sprites, largura por scanline, tile patterns/VRAM e upload.
3. **Magia atravessando ou atingindo a HUD — observação do proprietário, ainda não classificada como bug.** Reproduzir skill, alvo e frame equivalentes em RPG_RT e BlastEm; conferir prioridade, clipping e a ordem de desenho.
4. **Faixas pretas e backdrop — observação visual, ainda não classificada como bug.** O BlastEm mostra uma região preta junto ao status; a captura do usuário mostra retrato/background diferentes. Fazer comparação pareada após confirmar que ambos os processos abrem a mesma cópia QA marcada.
5. **Menu de batalha incompleto — gate confirmado como parcial, não como uma falha isolada.** `MENU.09=PARTIAL`; falta roteiro end-to-end com 1–4 atores, seleção/cancelamento/alvos e comparação visual/funcional.
6. **Battle2 real ausente da fixture — bloqueio de cobertura.** Não substituir a evidência real por teste sintético; conseguir asset/licença válida ou registrar explicitamente que esse gate não pode fechar com os recursos atuais.
7. **Adapters LAB-A/B/C/D/H/I sem homologação live.** A/B/C/D/H/I têm implementação tipada e testes estáticos, mas seguem `NOT_RUN`. LAB-A teve correção de semântica (BattleCharSet em vez de gráfico de mapa); LAB-B teve correção de contrato de payload; LAB-C ainda precisa confirmar a semântica do roteiro. São correções de código registradas, não aprovação do editor.
8. **Host QA sem conexão/política verificável — bloqueio de ambiente, não bug do compositor.** Sem processo dedicado e aprovação efetiva, os adapters fora do allowlist não podem executar apply/readback/undo.
9. **Timing físico VDP/68000, VBlank e DMA sem medida — gate de plataforma aberto.** BlastEm serve aos perfis de emulador registrados, não a homologação física.

## Próximas etapas para decisão do proprietário

1. Revisar e escolher um item do backlog por vez; manter os demais congelados enquanto aquele item recebe teste e evidência próprios.
2. Começar pelo overlay QA se for necessário usar telemetria para a etapa seguinte. Se a prioridade for visual, preparar primeiro a captura pareada HUD/backdrop em RPG_RT e BlastEm.
3. Para Poison, executar timeline completa no build final, incluindo frames de erro históricos, multi-target, lunge e morte; medir separadamente SAT, pixels por scanline, working set e custo de upload. Só então decidir outra mudança no compositor.
4. Para cada LAB, aguardar conexão MD09 dedicada com política efetiva e operação autorizada. Usar apenas a fixture descartável, transação tipada, recibo próprio, readback e undo. Manter statuses até evidência funcional.
5. Retomar evolução depois da revisão do proprietário; não declarar MD09.02 concluída enquanto faltarem esses gates.

Evidências detalhadas: `MD09_TEST_GATE_REPORT.json`, `MD09_LAB_RESULTS.json`, `MD09_TRANSFORM_BUDGET_EVIDENCE.json`, `MD09_02_HANDOFF_ANTIGRAVITY.md`, `DEVLOG.md` e `ROADMAP_CONSOLIDADO.md`.
