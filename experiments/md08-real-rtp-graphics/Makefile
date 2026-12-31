SGDK_IMAGE := ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE  := md00-blastem-emu
QA_AUTODEMO ?= 0
QA_OVERLAY ?= 0
QA_AUTODEMO_SKILL_SLOT ?= 10
QA_SHOW_EXPLORE_HUD ?= 0
QA_PIXEL_PLANE ?= 0
TEST_OUT_DIR ?= out
EXTRA_CFLAGS := $(strip $(if $(filter 1,$(QA_AUTODEMO)),-DQA_AUTODEMO -DQA_AUTODEMO_SKILL_SLOT=$(QA_AUTODEMO_SKILL_SLOT),) $(if $(filter 1,$(QA_OVERLAY)),-DQA_OVERLAY,) $(if $(filter 1,$(QA_SHOW_EXPLORE_HUD)),-DQA_SHOW_EXPLORE_HUD,) $(if $(filter 1,$(QA_PIXEL_PLANE)),-DQA_PIXEL_PLANE,))
MD08_SCENE_PALETTE_V2 ?= 1
SCENE_PALETTE_FLAG := $(if $(filter 1,$(MD08_SCENE_PALETTE_V2)),--scene-palette-v2,)
MD09_BATTLE_PALETTE_FLAG := $(if $(filter 1,$(MD08_SCENE_PALETTE_V2)),--battle-palette-report build/md06_budget_report.json,)
MD08_EVENT_SKIP_UNSUPPORTED ?= 0
EVENT_POLICY_FLAG := $(if $(filter 1,$(MD08_EVENT_SKIP_UNSUPPORTED)),--event-skip-unsupported,)
RM2K3_PROJECT_DIR ?= $(HOME)/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture
RM2K3_RTP_DIR ?= $(HOME)/.local/share/Steam/steamapps/common/RPG Maker 2003/RTP
REPO_ROOT := $(abspath ../..)
MD_ASSETS_MANIFEST := $(REPO_ROOT)/integrations/md-assets/Cargo.toml
MD_IR_MANIFEST := $(REPO_ROOT)/integrations/md-ir/Cargo.toml
PROJECT_CORE_MANIFEST := $(REPO_ROOT)/crates/project-core/Cargo.toml

.PHONY: all assets build palette-audit clean test-layout test-battle-fsm test-event-vm test-runtime-modules test-build-manifest test check-repo-deps

all: assets build

check-repo-deps:
	@test -f "$(PROJECT_CORE_MANIFEST)" || { echo "missing $(PROJECT_CORE_MANIFEST); run from a complete repository worktree, not a copied experiment directory" >&2; exit 2; }

assets: check-repo-deps
	mkdir -p build/comparison res
	cargo run --quiet --manifest-path "$(MD_ASSETS_MANIFEST)" --bin md06_compile -- \
		--require-real-assets \
		$(SCENE_PALETTE_FLAG) \
		$(EVENT_POLICY_FLAG) \
		--project-dir "$(RM2K3_PROJECT_DIR)" \
		--rtp-dir "$(RM2K3_RTP_DIR)" \
		--out-h build/md06_assets.h \
		--out-report build/md06_budget_report.json \
		--comparison-dir build/comparison
	cargo run --quiet --manifest-path "$(MD_IR_MANIFEST)" --bin md01_dump_ir -- \
		--project-dir "$(RM2K3_PROJECT_DIR)" > build/md09_ir_bundle.json
	cargo run --quiet --manifest-path "$(MD_ASSETS_MANIFEST)" --bin md09_compile_animations -- \
		--ir build/md09_ir_bundle.json \
		--project-dir "$(RM2K3_PROJECT_DIR)" \
		--rtp-dir "$(RM2K3_RTP_DIR)" \
		$(MD09_BATTLE_PALETTE_FLAG) \
		--output build/md09_animation_manifest.json
	python3 "$(REPO_ROOT)/scripts/emit_md09_sgdk_assets.py" \
		build/md09_animation_manifest.json build/md09_sgdk res/md09_generated.res \
		build/md09_sgdk_assets.json build/md09_runtime_assets.h
	python3 "$(REPO_ROOT)/scripts/md09_shared_palette_preview.py" \
		build/md09_animation_manifest.json "$(RM2K3_RTP_DIR)" \
		out/captures/md09-shared-battle-palette-preview.png
	cargo run --quiet --manifest-path ../../integrations/md-audio/Cargo.toml --bin md07_compile -- \
		res build/md07_inventory.h build/md07_budget_report.json
	python3 "$(REPO_ROOT)/scripts/emit_md09_sfx_resources.py" \
		build/md09_animation_manifest.json "$(RM2K3_PROJECT_DIR)" "$(RM2K3_RTP_DIR)" \
		res/resources.res build/md09_sfx build/md09_sfx_map.h
	python3 "$(REPO_ROOT)/scripts/link_build_manifest.py" \
		--experiment-dir "$(CURDIR)" \
		--out "$(CURDIR)/build/md08_build_manifest.json"

palette-audit:
	$(MAKE) MD08_SCENE_PALETTE_V2=0 assets
	python3 tools/pal01_palette_audit.py

build:
	mkdir -p out src/boot
	@if [ ! -f out/.last_extra_flags ] || [ "$$(cat out/.last_extra_flags)" != "$(EXTRA_CFLAGS)" ]; then \
		printf '%s\n' '$(EXTRA_CFLAGS)' > out/.last_extra_flags; \
		find out/src out/res -name '*.o' -delete; \
		find out -maxdepth 1 -name '*.o' -delete; \
	fi
	docker run --rm --user $(shell id -u):$(shell id -g) -e "EXTRA_FLAGS=$(EXTRA_CFLAGS)" \
		-v "$(CURDIR)":/src -w /src $(SGDK_IMAGE) release
	sha256sum out/rom.bin

test-layout:
	mkdir -p "$(TEST_OUT_DIR)"
	cc -std=c11 -Wall -Wextra -Werror -pedantic tests/battle_layout_test.c src/battle_layout.c -o "$(TEST_OUT_DIR)/battle_layout_test"
	"$(TEST_OUT_DIR)/battle_layout_test"

test-battle-fsm:
	mkdir -p "$(TEST_OUT_DIR)"
	cc -std=gnu11 -Wall -Wextra -Werror -DMD08_BATTLE_FSM_TEST_DB -Itests/stubs -Ibuild tests/battle_fsm_test.c src/battle_fsm.c -o "$(TEST_OUT_DIR)/battle_fsm_test"
	"$(TEST_OUT_DIR)/battle_fsm_test"

test-event-vm:
	mkdir -p "$(TEST_OUT_DIR)"
	cc -std=gnu11 -Wall -Wextra -Werror -include tests/stubs/md06_assets_test.h -Itests/stubs -Isrc tests/event_vm_menu_test.c src/event_vm.c src/event_sprite.c -o "$(TEST_OUT_DIR)/event_vm_menu_test"
	"$(TEST_OUT_DIR)/event_vm_menu_test"

test-runtime-modules:
	mkdir -p "$(TEST_OUT_DIR)"
	cc -std=gnu11 -Wall -Wextra -Werror -DMD08_RUNTIME_HOST_TEST -DMD08_BATTLE_FSM_TEST_DB -include tests/stubs/md06_assets_test.h -Itests/stubs -Ibuild -Isrc \
		tests/runtime_modules_test.c \
		src/runtime_state.c \
		src/resource_mgr.c \
		src/audio_mgr.c \
		src/persistence_mgr.c \
		src/ui_renderer.c \
		src/explore_scene.c \
		src/battle_scene.c \
		src/event_vm.c \
		-o "$(TEST_OUT_DIR)/runtime_modules_test"
	"$(TEST_OUT_DIR)/runtime_modules_test"

test-build-manifest:
	python3 "$(REPO_ROOT)/scripts/test_link_build_manifest.py"
	python3 "$(REPO_ROOT)/scripts/test_emit_md09_sgdk_assets.py"
	python3 "$(REPO_ROOT)/scripts/test_emit_md09_sfx_resources.py"
	python3 "$(REPO_ROOT)/scripts/test_audit_md09_sprite_block_packing.py"

test: test-layout test-battle-fsm test-event-vm test-runtime-modules test-build-manifest

clean:
	rm -rf out build
	rm -f res/md09_generated.res res/md09_generated.h
