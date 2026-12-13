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

process_command() {
  tr '\0' ' ' < "/proc/$1/cmdline" 2>/dev/null || true
}

process_start_ticks() {
  awk '{ sub(/^.*\) /, ""); print $20 }' "/proc/$1/stat" 2>/dev/null || true
}

process_env_value() {
  tr '\0' '\n' < "/proc/$1/environ" 2>/dev/null |
    awk -v key="$2" 'index($0, key "=") == 1 { sub(/^[^=]*=/, ""); print; exit }'
}

current_uid="$(id -u)"
read -r xephyr_pid xephyr_start_ticks < "$xephyr_pid_file"
read -r openbox_pid openbox_start_ticks < "$openbox_pid_file"
[[ "$xephyr_pid" =~ ^[0-9]+$ && "$openbox_pid" =~ ^[0-9]+$ && "$xephyr_pid" != "$openbox_pid" ]] || fail 'managed PID file is malformed'

validate_process_identity() {
  local pid="$1"
  local expected_ticks="$2"
  local label="$3"
  local command actual_ticks owner
  owner="$(stat -c %u "/proc/$pid" 2>/dev/null || true)"
  [[ "$owner" == "$current_uid" ]] || fail "$label PID is not owned by the current desktop user"
  actual_ticks="$(process_start_ticks "$pid")"
  [[ -n "$actual_ticks" ]] || fail "$label process is no longer running"
  if [[ -n "$expected_ticks" && "$actual_ticks" != "$expected_ticks" ]]; then
    fail "$label PID was reused; leaving the process untouched"
  fi
  command="$(process_command "$pid")"
  if [[ "$label" == Xephyr ]]; then
    [[ "$command" == *"Xephyr $qa_display "* && "$command" == *"-auth $auth_file"* ]] || fail 'recorded Xephyr PID no longer matches the managed display'
  else
    [[ "$command" == *'openbox --sm-disable'* ]] || fail 'recorded Openbox PID no longer matches the managed window manager'
    [[ "$(process_env_value "$pid" DISPLAY)" == "$qa_display" ]] || fail 'recorded Openbox process has a different DISPLAY'
    [[ "$(process_env_value "$pid" XAUTHORITY)" == "$auth_file" ]] || fail 'recorded Openbox process has a different Xauthority file'
  fi
}

validate_process_identity "$xephyr_pid" "${xephyr_start_ticks:-}" Xephyr
validate_process_identity "$openbox_pid" "${openbox_start_ticks:-}" Openbox
DISPLAY="$qa_display" XAUTHORITY="$auth_file" xdpyinfo >/dev/null 2>&1 || fail "managed display $qa_display is not reachable"

if ! windows="$(DISPLAY="$qa_display" XAUTHORITY="$auth_file" wmctrl -l 2>/dev/null)"; then
  fail 'could not inspect QA windows; leaving the desktop running'
fi
if [[ -n "$windows" ]]; then
  printf 'QA display still has open windows; close them normally before stopping:\n%s\n' "$windows" >&2
  exit 1
fi

qa_application_processes() {
  local proc_path pid owner command comm lowered app_display
  for proc_path in /proc/[0-9]*; do
    [[ -d "$proc_path" ]] || continue
    pid="${proc_path##*/}"
    owner="$(stat -c %u "$proc_path" 2>/dev/null || true)"
    [[ "$owner" == "$current_uid" ]] || continue
    command="$(process_command "$pid")"
    comm="$(cat "$proc_path/comm" 2>/dev/null || true)"
    lowered="${command,,} ${comm,,}"
    [[ "$lowered" == *rpg2003.exe* || "$lowered" == *rpg_rt.exe* ]] || continue
    if [[ ! -r "$proc_path/environ" ]]; then
      printf 'PID %s: RPG Maker process DISPLAY could not be verified\n' "$pid"
      continue
    fi
    app_display="$(process_env_value "$pid" DISPLAY)"
    if [[ "$app_display" == "$qa_display" || "$app_display" == "$qa_display".* || "$app_display" == "unix$qa_display" || "$app_display" == "unix$qa_display".* ]]; then
      printf 'PID %s DISPLAY=%s %s\n' "$pid" "$app_display" "$command"
    elif [[ -z "$app_display" ]]; then
      printf 'PID %s: RPG Maker process DISPLAY is missing\n' "$pid"
    fi
  done
}

if ! qa_apps="$(qa_application_processes)"; then
  fail 'could not inspect RPG Maker process identities; leaving the QA desktop running'
fi
if [[ -n "$qa_apps" ]]; then
  printf 'RPG Maker/Test Play processes still reference the QA desktop; close them normally before stopping:\n%s\n' "$qa_apps" >&2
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
