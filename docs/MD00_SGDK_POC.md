# MD00 — Prova de Conceito da Toolchain SGDK + Emulador (Trilha B)

## 1. Objetivo e Isolamento

Esta PoC valida a viabilidade mínima de ponta a ponta da toolchain de **Sega Mega Drive / Genesis** no ambiente Linux local, de forma estritamente isolada na branch `feat/md00-sgdk-poc` e na worktree `../sgd-maker-md00` (a partir de `f216bc6`), sem alterar `crates/`, `plugins/`, `scripts/` ou a branch `main`.

## 2. Pré-requisitos e Ambiente Validado

- **Docker Engine:** `26.0.2` (único pré-requisito no host além de `make`).
- **Toolchain SGDK (container):** `ghcr.io/stephane-d/sgdk:latest`
  - **SGDK:** `2.09` (`#define SGDK_VERSION 2.09` em `/sgdk/inc/genesis.h`)
  - **Compilador:** `m68k-elf-gcc (crosstool-NG 1.26.0) 13.2.0`
- **Emulador Mega Drive (container):** `md00-blastem-emu` (definido em `experiments/md00-rom-poc/Dockerfile.emu`, baseado em `ubuntu:24.04`)
  - **Emulador:** `blastem` `0.6.3.4-1build1` (`/usr/games/blastem`)
  - **Display headless e captura:** `Xvfb` (`xvfb`), `fontconfig`, `fonts-dejavu-core`, `imagemagick` (`import`), `libgl1`, `libgl1-mesa-dri`.

## 3. Estrutura da PoC

- `experiments/md00-rom-poc/src/main.c` — Programa mínimo SGDK exibindo `"SGD MAKER - MD00 OK"`, `"MEGA DRIVE / SGDK 2.09 POC"` e `"TRILHA B - ISOLATED BUILD"` em modo 320×224 sobre fundo azul (`0x0600`).
- `experiments/md00-rom-poc/Makefile` — Alvos `build`, `clean`, `emu-image` e `emu-screenshot`.
- `experiments/md00-rom-poc/Dockerfile.emu` — Imagem reproduzível do emulador BlastEm para execução headless.
- `experiments/md00-rom-poc/.gitignore` — Ignora artefatos gerados (`out/`, `src/boot/`).

## 4. Passos Reproduzíveis

A partir de `experiments/md00-rom-poc/`:

```bash
# 1. Compilar a ROM mínima (gera out/rom.bin com 131072 bytes)
make build

# 2. Construir a imagem Docker do emulador BlastEm (uma vez)
make emu-image

# 3. Executar a ROM no BlastEm headless e capturar out/screenshot.png
make emu-screenshot
```

## 5. Evidências Obtidas

- **ROM compilada (`out/rom.bin`, 131072 bytes):**
  - SHA-256: `28d4e99eab371a01cce16742987430414f1725c60063084e7312d7d25b18cb32`
- **Captura de tela no BlastEm (`out/screenshot.png`, 1044 bytes):**
  - SHA-256: `da310dd4e971a599d19f4cb793b878b32c208f07b6109ac3ce42fc63a30ec2f0`
  - Renderização confirmada visualmente com o texto `"SGD MAKER - MD00 OK"`, `"MEGA DRIVE / SGDK 2.09 POC"` e `"TRILHA B - ISOLATED BUILD"`.

## 6. Notas de Ambiente

- O host não possuía `m68k-elf-gcc` nem emuladores instalados nativamente, e não dispunha de `sudo` não interativo; toda a compilação e execução emulada foi isolada em containers Docker reproduzíveis.
- No BlastEm em container sem root, foi necessário definir `HOME=/tmp`, instalar `fontconfig` + `fonts-dejavu-core` (para `fc-match`) e executar com `-g` sob `Xvfb :99` (evitando bloqueio do `xvfb-run` e falhas de VSync/OpenGL).
