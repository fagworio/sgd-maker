SGDK_IMAGE ?= ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE ?= md00-blastem-emu
QA_AUTODEMO ?= 0
EXTRA_CFLAGS := $(if $(filter 1,$(QA_AUTODEMO)),-DQA_AUTODEMO,)

.PHONY: all assets build clean

all: build

assets:
	cargo run --quiet --manifest-path ../../integrations/md-battle/Cargo.toml --bin md05_compile -- \
		build/md05_maps_assets.h build/md05_battle_assets.h build/md05_battle_report.json

build: assets
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) \
		release "EXTRA_FLAGS=$(EXTRA_CFLAGS)"
	docker run --rm --entrypoint m68k-elf-size --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) /src/out/rom.out

clean:
	rm -rf out build src/boot
