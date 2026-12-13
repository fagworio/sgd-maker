#!/usr/bin/env bash
set -euo pipefail

fail() {
  printf 'start-qa-desktop: %s\n' "$*" >&2
  exit 1
}

[[ "$(id -u)" -ne 0 ]] || fail 'run as the desktop user, never as root'

for command_name in Xephyr openbox xauth mcookie xdpyinfo wmctrl ss flock setsid; do
  command -v "$command_name" >/dev/null 2>&1 || fail "required command not found: $command_name"
done

qa_display="${SGD_MAKER_QA_DISPLAY:-:100}"
[[ "$qa_display" =~ ^:([0-9]+)$ ]] || fail 'SGD_MAKER_QA_DISPLAY must use the form :100'
display_number="${BASH_REMATCH[1]}"
outer_display="${DISPLAY:-}"
[[ -n "$outer_display" ]] || fail 'DISPLAY is unset; run this from the active desktop session'
[[ "$outer_display" != "$qa_display" ]] || fail 'the outer DISPLAY cannot also be the QA display'

runtime_base="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
[[ -d "$runtime_base" ]] || fail "runtime directory does not exist: $runtime_base"
[[ "$(stat -c %u "$runtime_base")" == "$(id -u)" ]] || fail 'runtime directory is not owned by the current user'

runtime_dir="$runtime_base/sgd-maker-qa-desktop-$display_number"
[[ ! -L "$runtime_dir" ]] || fail 'QA runtime directory must not be a symbolic link'
mkdir -p "$runtime_dir"
chmod 700 "$runtime_dir"
[[ "$(stat -c %u "$runtime_dir")" == "$(id -u)" ]] || fail 'QA runtime directory is not owned by the current user'
umask 077
exec 9>"$runtime_dir/lock"
flock -n 9 || fail 'another QA desktop start/stop operation is in progress'

auth_file="$runtime_dir/Xauthority"
xephyr_pid_file="$runtime_dir/xephyr.pid"
openbox_pid_file="$runtime_dir/openbox.pid"
xephyr_log="$runtime_dir/xephyr.log"
openbox_log="$runtime_dir/openbox.log"
server_lock="/tmp/.X${display_number}-lock"
server_socket="/tmp/.X11-unix/X${display_number}"

for state_path in "$auth_file" "$xephyr_pid_file" "$openbox_pid_file" "$xephyr_log" "$openbox_log"; do
  [[ ! -L "$state_path" ]] || fail "managed state path must not be a symbolic link: $state_path"
done

[[ ! -e "$server_lock" && ! -e "$server_socket" ]] || fail "display $qa_display has a lock or socket; inspect it before reusing the display"
if DISPLAY="$qa_display" xdpyinfo >/dev/null 2>&1; then
  fail "display $qa_display is already accepting connections"
fi

: > "$auth_file"
chmod 600 "$auth_file"
cookie="$(mcookie)"
xauth -f "$auth_file" add "$qa_display" MIT-MAGIC-COOKIE-1 "$cookie" >/dev/null
unset cookie

start_detached() {
  local role="$1"
  local pid_file="$2"
  local log_file="$3"
  shift 3

  nohup setsid -f sh -c '
    exec 9>&-
    pid_file="$1"
    shift
    printf "%s\n" "$$" > "$pid_file"
    exec "$@"
  ' "sgd-maker-qa-$role" "$pid_file" "$@" > "$log_file" 2>&1 </dev/null &
}

xephyr_command=(env "DISPLAY=$outer_display")
if [[ -n "${XAUTHORITY:-}" ]]; then
  xephyr_command+=("XAUTHORITY=$XAUTHORITY")
fi
xephyr_command+=(Xephyr "$qa_display" -screen 1280x900 -nolisten tcp -auth "$auth_file" -noreset -title 'SGD Maker QA Desktop')
start_detached xephyr "$xephyr_pid_file" "$xephyr_log" "${xephyr_command[@]}"

for attempt in $(seq 1 100); do
  if [[ -s "$xephyr_pid_file" ]] && kill -0 "$(cat "$xephyr_pid_file")" 2>/dev/null && DISPLAY="$qa_display" XAUTHORITY="$auth_file" xdpyinfo >/dev/null 2>&1; then
    break
  fi
  if (( attempt == 100 )); then
    tail -n 30 "$xephyr_log" >&2 || true
    fail "Xephyr did not become ready on $qa_display"
  fi
  sleep 0.1
done

start_detached openbox "$openbox_pid_file" "$openbox_log" env "DISPLAY=$qa_display" "XAUTHORITY=$auth_file" openbox --sm-disable
for attempt in $(seq 1 100); do
  if DISPLAY="$qa_display" XAUTHORITY="$auth_file" wmctrl -m >/dev/null 2>&1; then
    break
  fi
  if (( attempt == 100 )); then
    tail -n 30 "$openbox_log" >&2 || true
    fail 'Openbox did not become ready in the QA display'
  fi
  sleep 0.1
done

tcp_port=$((6000 + display_number))
if ss -ltn "( sport = :$tcp_port )" | tail -n +2 | grep -q .; then
  fail "unexpected TCP listener on port $tcp_port"
fi

printf 'SGD Maker QA desktop ready: DISPLAY=%s, resolution=1280x900, TCP=disabled\n' "$qa_display"
printf 'Private runtime state: %s\n' "$runtime_dir"
printf 'Note: Xephyr is a nested window; host pointer/focus may follow it. Use a VM for full desktop isolation.\n'
