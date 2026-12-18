SGDK_IMAGE ?= ghcr.io/stephane-d/sgdk@sha256:b0bb8a7171f8dcbf1625685b3a839d23c5c32000019a2023d0e039dd6eadcf31
EMU_IMAGE ?= md00-blastem-emu

.PHONY: all build clean emu-image emu-screenshot

all: build

build:
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE)

clean:
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/src $(SGDK_IMAGE) clean

emu-image:
	docker build -t $(EMU_IMAGE) -f Dockerfile.emu .

emu-screenshot: build
	timeout 15 docker run --rm --user "$$(id -u):$$(id -g)" -e HOME=/tmp -v "$(CURDIR)":/work $(EMU_IMAGE) bash -c '\
	  Xvfb :99 -screen 0 800x600x24 -nolisten tcp >/tmp/xvfb.log 2>&1 & \
	  XVFB_PID=$$!; \
	  sleep 1; \
	  export DISPLAY=:99; \
	  LIBGL_ALWAYS_SOFTWARE=1 SDL_AUDIODRIVER=dummy /usr/games/blastem -g /work/out/rom.bin 640 480 >/tmp/blastem.log 2>&1 & \
	  EMU_PID=$$!; \
	  sleep 3; \
	  import -display :99 -window root /work/out/screenshot.png; \
	  kill -9 $$EMU_PID $$XVFB_PID 2>/dev/null || true \
	'

