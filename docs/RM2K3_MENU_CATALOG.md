# Catálogo Visual e Funcional de Menus — RPG Maker 2003 (P2.15)

- **Fonte de verdade:** `RPG_RT.exe` (`1.032.704` bytes) executado em cópia descartável da `SGD Maker QA Fixture` com 4 personagens (`Brian`, `Elena`, `Clara`, `Lucas`), `500G`, inventário populado, habilidades, NPC `Shop` (`10720`), NPC `Battle` (`10710`) e NPC `OpenMenu` (`11950`).
- **Manifesto de capturas:** [RM2K3_MENU_CAPTURE_MANIFEST.json](RM2K3_MENU_CAPTURE_MANIFEST.json)
- **Pranchas de referência:** `RM2K3_MENU_REFERENCE_BOARD.png`, `RM2K3_BATTLE_MENU_REFERENCE_BOARD.png`, `RM2K3_SHOP_REFERENCE_BOARD.png`, `RM2K3_SAVE_REFERENCE_BOARD.png`.

---

## 1. Menu Principal (`MENU.01` — `02_menu_main_4party.png`)
- **Ocupação:** Tela inteira (`320×240` no RM2K3 → alvo `320×224` no Mega Drive).
- **Janela esquerda superior (Comandos):** `Items`, `Skills`, `Equipment`, `Save`, `Status`, `Row`, `Formation`, `Wait ON`, `To Title` — derivados de `system.menu_commands = [1, 2, 3, 4, 5, 6, 7, 8]` + `To Title`.
- **Janela esquerda inferior (Ouro):** `500G` alinhado à direita.
- **Painel direito (Grupo — até 4 personagens):** 4 linhas empilhadas, cada uma contendo:
  - Retrato `48×48` (`FaceSet` `Actor1[0..3]`).
  - Linha 1: Nome (`Brian`) + Título/Apelido (`Survivor`).
  - Linha 2: Nível (`L 1`), Estado (`Normal`), HP (`H 514/ 514`).
  - Linha 3: EXP (`0/ 718`), MP (`M 43/ 43`).

## 2. Inventário (`MENU.02` — `03_menu_item.png` + seleção de alvo)
- **Janela superior:** Descrição real do item selecionado (`Recovers 50 HP`).
- **Janela principal (2 colunas):** Lista paginada `Nome : Qtd` (`Potion : 3`, `Hi-Potion : 2`, `Magic Water : 2`, `Antidote : 2`, `HP Up : 1`).
- **Seleção de alvo:** Ao confirmar item de cura, exibe janela à esquerda com nome + `Owned` e à direita os 4 personagens com retrato, `L`, estado, `H` e `M`.

## 3. Habilidades (`MENU.03` — `04_menu_skill.png`)
- **Fluxo:** Seleção de personagem → Tela de habilidades do personagem escolhido.
- **Janela superior:** Descrição da habilidade (`Damages and poisons an enemy`).
- **Faixa intermediária:** Resumo do ator (`Brian L 1 Normal H 514/ 514 M 43/ 43`).
- **Janela inferior (2 colunas):** Nome da habilidade + custo de MP (`Poison Attack - 0`), desabilitada visualmente (cinza) quando utilizável somente em batalha ou MP insuficiente.

## 4. Equipamentos (`MENU.04` — `05_menu_equip.png`)
- **Janela superior:** Descrição real do equipamento (`A simple wooden club`).
- **Janela esquerda (Atributos + Preview):** Nome (`Brian`) e 4 atributos (`ATK 69 >`, `DEF 59 >`, `INT 45 >`, `AGI 43 >`) com setas de comparação ao vivo.
- **Janela direita (5 Slots):** `Weapon: Club`, `Weapon` (suporte `Two Swords` quando ativo no ator; padrão `Shield`), `Bodygear: Leather Armor`, `Headgear`, `Accessory`.
- **Janela inferior:** Lista de itens compatíveis no inventário para o slot selecionado.

## 5. Status (`MENU.05` — `06_menu_status.png`)
- **Painel esquerdo:** Retrato `48×48` + posição (`Front`), `Name`, `Class` (`Hero A`), `Nickname` (`Survivor`), `State` (`Normal`), `Level` (`1`) e caixa de dinheiro (`500G`).
- **Painel direito superior:** `HP 514/ 514`, `MP 43/ 43`, `E 0/ 718`.
- **Painel direito médio:** `ATK 69`, `DEF 59`, `INT 45`, `AGI 43`.
- **Painel direito inferior:** Todos os 5 slots de equipamento atuais.

## 6. Loja (`MENU.07` — `08_shop_main.png`, `09_shop_buy.png`)
- **Saudação:** `Welcome.` com escolhas `Buy`, `Sell`, `Cancel`.
- **Lista de compra:** Descrição no topo (`Recovers 250 HP`), produtos + preço à esquerda (`Hi-Potion 300`, `Magic Water 180`, `Antidote 30`, `HP Up 200`), sprites CharSet dos **4 personagens** + `Owned` + `Equipped` + `500G` à direita, e mensagem `What will you be buying?` na base.

## 7. Save (`MENU.12` — `07_menu_save.png`)
- **Topo:** `Save to which file?`
- **Slots:** `File 1`, `File 2`, `File 3` (até 15 slots no RM2K3; no Mega Drive adaptado para 2 slots em SRAM `64 KiB` com ABI `"SGD7"` v2 cobrindo os 5 slots de equipamento).

## 8. Batalha (`MENU.09` — `10_battle_4party_init.png`, `11_battle_command.png`, `12_battle_target.png`)
- **Campo:** Fundo `Grassland`, inimigos à esquerda (`Horse` + 2 `Mantis`), **4 heróis em formação lateral à direita** voltados para a esquerda.
- **Faixa inferior:** Comandos de grupo (`Fight`, `Auto`, `Escape`) + cartões dos 4 personagens com retrato `48×48`, HP, MP e barra ATB (`T`).
