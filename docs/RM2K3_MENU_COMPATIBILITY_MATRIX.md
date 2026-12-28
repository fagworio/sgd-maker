# Matriz de Compatibilidade de Menus e Interfaces RM2K3 (P2.15)

Fonte estruturada: [RM2K3_MENU_COMPATIBILITY_MATRIX.json](RM2K3_MENU_COMPATIBILITY_MATRIX.json) · Catálogo: [RM2K3_MENU_CATALOG.md](RM2K3_MENU_CATALOG.md) · Arquitetura UI: [RM2K3_UI_ARCHITECTURE.md](RM2K3_UI_ARCHITECTURE.md) · Navegação: [RM2K3_MENU_NAVIGATION.json](RM2K3_MENU_NAVIGATION.json).

| ID | Sistema | Parser / IR (`v1.5`) | Compilador MD | Runtime MD | Referência `RPG_RT.exe` | Status | Etapa Alvo |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `MENU.01` | Menu Principal | `system.menu_commands [1..8]` + `terms` | Parcial (rótulos em C) | Parcial (overlay 8 opções, 1 ator) | `02_menu_main_4party.png` | `PARTIAL` | `P2.19` |
| `MENU.02` | Inventário e Itens | 84 itens na IR | Parcial (`default_md07_items` 9 itens) | Parcial (scroll + descrição, sem alvo) | `03_menu_item.png` | `PARTIAL` | `P2.20` |
| `MENU.03` | Habilidades | 134 skills + curvas de aprendizado | Parcial (`md05_skills`) | Parcial (`actors[0]`, sem seletor de ator/alvo) | `04_menu_skill.png` | `PARTIAL` | `P2.20` |
| `MENU.04` | Equipamentos (5 slots) | 5 slots + restrições + `two_weapons` | Parcial (5 slots + `spi`/`agi`) | Parcial (5 slots + preview `dA/dD/dS/dG` + SRAM v2; restrições pendentes) | `05_menu_equip.png` | `PARTIAL` | `P2.20` |
| `MENU.05` | Status | `IrActor` + `IrClass` + stats + equip | Parcial | Parcial (`actors[0]` completo; sem FaceSet/4 atores) | `06_menu_status.png` | `PARTIAL` | `P2.20` |
| `MENU.06` | Grupo (4 atores), Row e Formação | `system.party [1..4]` | Parcial (batalha 4; exploração 1) | Pendente (`PartyRuntime` 1 ator) | `02_menu_main_4party.png` | `PENDING` | `P2.17` |
| `MENU.07` | Shop (Compra/Venda) | `CallShop (10720)` no LMU | Pendente | Pendente | `08_shop_main.png`, `09_shop_buy.png` | `PENDING` | `P2.21` |
| `MENU.08` | Pousada (Inn) | `ShowInn (10730)` no LMU | Pendente | Pendente | `NOT_RUN` | `PENDING` | `P2.21` |
| `MENU.09` | Interface de Batalha (4 atores) | `IrTroop`/`Enemy`/`BattlerAnim` | Parcial (4 comandos fixos) | Parcial (4-party FSM + 110/110 0 flicker; sem retratos/Active-Wait) | `10..12_battle_*.png` | `PARTIAL` | `P2.22` |
| `MENU.10` | Tela de Título | `system.title_name` (`Title1`) | Pendente | Pendente | `00_title.png` | `PENDING` | `P2.23` |
| `MENU.12` | Save / Load SRAM | `OpenSaveMenu (11910)` + `Md07SaveData` v2 | Suportado (2×96 B odd-byte) | Suportado (5 slots de equip persistidos + cold boot; 4 atores em P2.17) | `07_menu_save.png` | `PARTIAL` | `P2.17` |
| `MENU.13` | Game Over | `system.gameover_name` | Pendente | Parcial (recupera na cidade) | `NOT_RUN` | `PENDING` | `P2.23` |
| `MENU.14` | Diálogos com FaceSet | `ChangeFaceGraphic` + `FaceSet` | Parcial (cabeçalho texto) | Parcial (sem retrato `48×48` VDP) | `02_menu_main_4party.png` | `PARTIAL` | `P2.18` |
| `MENU.15` | Escolhas Múltiplas | `ShowChoices (10140)` | Suportado (até 5) | Suportado (`VM_STATE_WAIT_CHOICE`) | `NOT_RUN` | `PARTIAL` | `P2.24` |
| `MENU.16` | Entrada Numérica | `InputNumber (10150)` | Suportado | Suportado (`VM_STATE_WAIT_INPUT_NUMBER`) | `NOT_RUN` | `PARTIAL` | `P2.24` |
| `MENU.20` | Menus por Eventos | `Pictures` + `Vars` + `KeyInput` | Parcial | Pendente | `NOT_RUN` | `PENDING` | `P2.24` |
