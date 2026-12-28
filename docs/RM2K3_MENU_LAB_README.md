# RM2K3 Menu Reference Laboratory — Guia de Uso (P2.15)

## 1. Laboratório jogável no RPG Maker 2003 original

- **Caminho da cópia descartável autorizada:**
  `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Menu Laboratory P2.15`
- **Fixture-base original (intacta, verificada por SHA-256 antes e depois):**
  `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture`

### Como abrir no RPG Maker 2003 / Test Play
1. Abra o RPG Maker 2003 e carregue `SGD Maker QA Fixture.r3proj` dentro da pasta `~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Menu Laboratory P2.15` (ou execute `wine RPG_RT.exe TestPlay Window` nessa pasta).
2. Ao iniciar em `Map0002`, o evento `LabInit` (Autorun) libera Menu/Save, entrega `500G` e popula o inventário com consumíveis (`Potion`, `Hi-Potion`, `Magic Water`, `Antidote`, `HP Up`) e equipamentos dos 5 slots para o grupo de 4 atores (`1:Brian`, `2:Elena`, `3:Clara`, `4:Lucas`, com `FaceSet Actor1[0..3]`).

### Estações jogáveis em `Map0002` (em torno do ponto inicial `(10, 6)`)
| Estação | Coordenada | Famílias RM2K3 | O que testar |
| --- | --- | --- | --- |
| `LabMenu` | `(10, 8)` (ou tecla `ESC`/`X`) | `MENU.01–06` | Menu principal nativo com 4 atores, retratos 48×48, Items, Skills, Equip (5 slots), Status, Order e 500G. |
| `LabShop` | `(12, 7)` | `MENU.07` | Loja nativa (Compra + Venda) com pré-visualização dos 4 atores e saldo `500G`. |
| `LabInn` | `(11, 6)` | `MENU.08`, `MENU.18` | Pousada com FaceSet, confirmação `Yes (50G) / No`, cobrança e cura completa. |
| `LabBattle` | `(8, 7)` | `MENU.09` | Encontro nativo `Troop 2` (`Grassland 2`) 4×3 com ATB, comandos e seleção de alvos. |
| `LabEventUI` | `(9, 6)` | `MENU.14–17`, `MENU.20` | Diálogo com FaceSet, Escolhas (`ShowChoices`), `InputNumber`, `EnterHeroName` e Menu personalizado por eventos. |
| `LabSave` | `(10, 5)` | `MENU.12` | Tela de Save nativa (`File 1..3`) com persistência real em disco. |

## 2. Demo jogável de menus em tela cheia no Mega Drive (BlastEm)

- **ROM homologada P2.15 (2 builds limpas determinísticas):**
  SHA-256 `812866bb1b602eede485b029de93ceeda2490cf98ecc7680fcc1f7cc6a59eaf8` (`262.144 bytes`)
- **Build a partir do repositório:**
  `make -C experiments/md08-real-rtp-graphics QA_AUTODEMO=0`

### Controles da Demo Mega Drive (padrão RPG clássico)
- **Exploração:** `D-Pad` movimenta com colisão bidirecional RM2K3; `A`/`C` interage; `B` ou `START` abre o Menu Principal em tela cheia.
- **Menu Principal (3 painéis em tela cheia, 320×224):**
  - `D-Pad Cima/Baixo`: move o cursor `System2` pelos 8 comandos (`ITEM`, `SKILL`, `EQUIP`, `STATUS`, `SAVE`, `LOAD`, `BATTLE`, `CLOSE`).
  - `A`/`C`: entra no submenu; `B` ou `START`: retorna / fecha o menu restaurando o mapa e sprites sem artefatos.
- **Submenus jogáveis:**
  - **ITEM:** lista com tags de tipo (`[HP]`, `[MP]`, `[CR]`, `[WP]`, `[SH]`, `[AR]`, `[HL]`, `[AC]`), descrição dinâmica no topo e barras `HP`/`MP` ao vivo no rodapé.
  - **SKILL:** lista de habilidades aprendidas do ator (`md05_actors[0]`) com custo de `MP` e distinção `[FLD]` / `[BTL]`.
  - **EQUIP:** 5 slots (`WPN`, `SHD`, `ARM`, `HLM`, `ACC`) à esquerda, atributos (`ATK`, `DEF`, `SPI`, `AGI`) com preview ao vivo `atual > novo` à direita e lista de equipamentos compatíveis + `[UNEQUIP SLOT]` na base.
  - **STATUS:** ficha completa com nível, `EXP/NEXT`, `GOLD`, barras `HP`/`MP`, atributos base+bônus e os 5 equipamentos.
  - **SAVE / LOAD:** persistência SRAM v2 (`MD07_SAVE_VERSION = 2`) gravando e restaurando integralmente os 5 slots de equipamento + atributos + posição + inventário.
