#!/usr/bin/env bash
set -euo pipefail

fail() {
  printf 'stop-qa-desktop: %s\n' "$*" >&2
  exit 1
}

[[ "$(id -u)" -ne 0 ]] || fail 'run as the desktop user, never as root'
command -v wmctrl >/dev/null 2>&1 || fail 'required command not found: wmctrl'
command -v xdpyinfo >/dev/null 2>&1 || fail 'required command not found: xdpyinfo'
command -v flock >/dev/null 2>&1 || fail 'required command not found: flock'

qa_display="${SGD_MAKER_QA_DISPLAY:-:100}"
[[ "$qa_display" =~ ^:([0-9]+)$ ]] || fail 'SGD_MAKER_QA_DISPLAY must use the form :100'
display_number="${BASH_REMATCH[1]}"
runtime_base="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
runtime_dir="$runtime_base/sgd-maker-qa-desktop-$display_number"
auth_file="$runtime_dir/Xauthority"
xephyr_pid_file="$runtime_dir/xephyr.pid"
openbox_pid_file="$runtime_dir/openbox.pid"

[[ -d "$runtime_dir" && ! -L "$runtime_dir" ]] || fail "managed QA runtime directory not found or is a symbolic link: $runtime_dir"
[[ "$(stat -c %u "$runtime_dir")" == "$(id -u)" ]] || fail 'QA runtime directory is not owned by the current user'
umask 077
exec 9>"$runtime_dir/lock"
flock -n 9 || fail 'another QA desktop start/stop operation is in progress'
[[ -s "$xephyr_pid_file" && -s "$openbox_pid_file" && -r "$auth_file" ]] || fail 'managed PID or Xauthority file is missing'
for state_path in "$auth_file" "$xephyr_pid_file" "$openbox_pid_file"; do
  [[ ! -L "$state_path" ]] || fail "managed state path must not be a symbolic link: $state_path"
done

xephyr_pid="$(cat "$xephyr_pid_file")"
openbox_pid="$(cat "$openbox_pid_file")"
[[ "$xephyr_pid" =~ ^[0-9]+$ && "$openbox_pid" =~ ^[0-9]+$ ]] || fail 'managed PID file is malformed'

process_command() {
  tr '\0' ' ' < "/proc/$1/cmdline" 2>/dev/null || true
}

xephyr_command="$(process_command "$xephyr_pid")"
openbox_command="$(process_command "$openbox_pid")"
[[ "$xephyr_command" == *"Xephyr $qa_display "* && "$xephyr_command" == *"-auth $auth_file"* ]] || fail 'recorded Xephyr PID no longer matches the managed display'
[[ "$openbox_command" == *'openbox --sm-disable'* ]] || fail 'recorded Openbox PID no longer matches the managed window manager'
DISPLAY="$qa_display" XAUTHORITY="$auth_file" xdpyinfo >/dev/null 2>&1 || fail "managed display $qa_display is not reachable"

if ! windows="$(DISPLAY="$qa_display" XAUTHORITY="$auth_file" wmctrl -l 2>/dev/null)"; then
  fail 'could not inspect QA windows; leaving the desktop running'
fi
if [[ -n "$windows" ]]; then
  printf 'QA display still has open windows; close them normally before stopping:\n%s\n' "$windows" >&2
  exit 1
fi

process_is_running() {
  local process_state
  kill -0 "$1" 2>/dev/null || return 1
  process_state="$(ps -o stat= -p "$1" 2>/dev/null | tr -d ' ' || true)"
  [[ -n "$process_state" && "$process_state" != Z* ]]
}

terminate_managed_process() {
  local pid="$1"
  local label="$2"
  kill -TERM "$pid" || fail "could not request $label shutdown"
  for attempt in $(seq 1 50); do
    process_is_running "$pid" || return 0
    sleep 0.1
  done
  fail "$label did not stop after SIGTERM; it was left running"
}

terminate_managed_process "$openbox_pid" Openbox
terminate_managed_process "$xephyr_pid" Xephyr

for state_file in "$openbox_pid_file" "$xephyr_pid_file" "$auth_file"; do
  [[ ! -e "$state_file" ]] || unlink "$state_file"
done
printf 'SGD Maker QA desktop stopped: DISPLAY=%s\n' "$qa_display"
