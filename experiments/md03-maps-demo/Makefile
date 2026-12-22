SGDK_IMAGE ?= ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE ?= md00-blastem-emu
QA_AUTODEMO ?= 0
EXTRA_CFLAGS := $(if $(filter 1,$(QA_AUTODEMO)),-DQA_AUTODEMO,)

.PHONY: all maps build clean

all: build

maps:
	cargo run --quiet --manifest-path ../../integrations/md-map/Cargo.toml --bin md03_compile -- \
		build/md03_maps_assets.h build/md03_maps_report.json

build: maps
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) \
		release "EXTRA_FLAGS=$(EXTRA_CFLAGS)" "LIBGCC=-lgcc -Wl,-Map=out/rom.map"
	docker run --rm --entrypoint m68k-elf-size --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) /src/out/rom.out

clean:
	rm -rf out build src/boot
