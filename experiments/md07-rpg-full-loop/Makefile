SGDK_IMAGE ?= ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE ?= md00-blastem-emu
QA_AUTODEMO ?= 0
EXTRA_CFLAGS := $(if $(filter 1,$(QA_AUTODEMO)),-DQA_AUTODEMO,)

.PHONY: all assets build clean

all: build

assets:
	mkdir -p build res
	cargo run --quiet --manifest-path ../../integrations/md-assets/Cargo.toml --bin md06_compile -- \
		build/md06_assets.h build/md06_budget_report.json
	cargo run --quiet --manifest-path ../../integrations/md-audio/Cargo.toml --bin md07_compile -- \
		res build/md07_inventory.h build/md07_budget_report.json

build: assets
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) \
		release "EXTRA_FLAGS=$(EXTRA_CFLAGS)"
	docker run --rm --entrypoint m68k-elf-size --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) /src/out/rom.out

clean:
	rm -rf out build res src/boot
