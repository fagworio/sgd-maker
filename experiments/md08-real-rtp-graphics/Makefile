SGDK_IMAGE := ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE  := md00-blastem-emu
QA_AUTODEMO ?= 0
EXTRA_CFLAGS := $(if $(filter 1,$(QA_AUTODEMO)),-DQA_AUTODEMO,)
RM2K3_PROJECT_DIR ?= $(HOME)/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture
RM2K3_RTP_DIR ?= $(HOME)/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP

.PHONY: all assets build clean

all: assets build

assets:
	mkdir -p build/comparison res
	cargo run --quiet --manifest-path ../../integrations/md-assets/Cargo.toml --bin md06_compile -- \
		--require-real-assets \
		--project-dir "$(RM2K3_PROJECT_DIR)" \
		--rtp-dir "$(RM2K3_RTP_DIR)" \
		--out-h build/md06_assets.h \
		--out-report build/md06_budget_report.json \
		--comparison-dir build/comparison
	cargo run --quiet --manifest-path ../../integrations/md-audio/Cargo.toml --bin md07_compile -- \
		res build/md07_inventory.h build/md07_budget_report.json

build:
	mkdir -p out src/boot
	docker run --rm --user $(shell id -u):$(shell id -g) -v "$(CURDIR)":/src -w /src $(SGDK_IMAGE) \
		release "EXTRA_FLAGS=$(EXTRA_CFLAGS)"
	sha256sum out/rom.bin

clean:
	rm -rf out build
