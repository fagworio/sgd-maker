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

if [[ ! -e "$runtime_dir" && ! -L "$runtime_dir" ]]; then
  printf 'No managed QA desktop state exists for DISPLAY=%s; no processes were touched\n' "$qa_display"
  exit 0
fi
[[ -d "$runtime_dir" && ! -L "$runtime_dir" ]] || fail "managed QA runtime directory not found or is a symbolic link: $runtime_dir"
[[ "$(stat -c %u "$runtime_dir")" == "$(id -u)" ]] || fail 'QA runtime directory is not owned by the current user'
umask 077
exec 9>"$runtime_dir/lock"
flock -n 9 || fail 'another QA desktop start/stop operation is in progress'
for state_path in "$auth_file" "$xephyr_pid_file" "$openbox_pid_file"; do
  [[ ! -L "$state_path" ]] || fail "managed state path must not be a symbolic link: $state_path"
  if [[ -e "$state_path" ]]; then
    [[ -f "$state_path" && "$(stat -c %u "$state_path")" == "$(id -u)" ]] ||
      fail "managed state file is not a regular file owned by the current user: $state_path"
  fi
done

process_command() {
  { tr '\0' ' ' < "/proc/$1/cmdline"; } 2>/dev/null || true
}

process_start_ticks() {
  awk '{ sub(/^.*\) /, ""); print $20 }' "/proc/$1/stat" 2>/dev/null || true
}

process_env_value() {
  { tr '\0' '\n' < "/proc/$1/environ"; } 2>/dev/null |
    awk -v key="$2" 'index($0, key "=") == 1 { sub(/^[^=]*=/, ""); print; exit }' || true
}

current_uid="$(id -u)"
process_is_running() {
  local process_state
  kill -0 "$1" 2>/dev/null || return 1
  process_state="$(ps -o stat= -p "$1" 2>/dev/null | tr -d ' ' || true)"
  [[ -n "$process_state" && "$process_state" != Z* ]]
}

qa_windows() {
  local tree child_count
  if (( openbox_active )); then
    DISPLAY="$qa_display" XAUTHORITY="$auth_file" wmctrl -l 2>/dev/null
    return $?
  fi
  command -v xwininfo >/dev/null 2>&1 || return 1
  tree="$(DISPLAY="$qa_display" XAUTHORITY="$auth_file" xwininfo -root -tree 2>/dev/null)" || return 1
  child_count="$(awk '/^[[:space:]]*[0-9]+ (child|children)[.:]/ { print $1; exit }' <<< "$tree")"
  if [[ ! "$child_count" =~ ^[0-9]+$ ]]; then
    [[ "$tree" == *'No child windows.'* ]] && return 0
    return 1
  fi
  (( child_count == 0 )) && return 0
  printf '%s\n' "$tree"
}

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

load_managed_process() {
  local pid_file="$1"
  local label="$2"
  local pid_var="$3"
  local ticks_var="$4"
  local active_var="$5"
  local pid ticks
  printf -v "$pid_var" '%s' ''
  printf -v "$ticks_var" '%s' ''
  printf -v "$active_var" '%s' 0
  [[ -e "$pid_file" ]] || return 0
  [[ -s "$pid_file" ]] || fail "$label PID file is empty"
  read -r pid ticks < "$pid_file" || fail "$label PID file is malformed"
  [[ "$pid" =~ ^[0-9]+$ && "$ticks" =~ ^[0-9]+$ ]] || fail "$label PID file is malformed"
  process_is_running "$pid" || return 0
  validate_process_identity "$pid" "$ticks" "$label"
  printf -v "$pid_var" '%s' "$pid"
  printf -v "$ticks_var" '%s' "$ticks"
  printf -v "$active_var" '%s' 1
}

xephyr_pid=''
xephyr_start_ticks=''
xephyr_active=0
openbox_pid=''
openbox_start_ticks=''
openbox_active=0
load_managed_process "$xephyr_pid_file" Xephyr xephyr_pid xephyr_start_ticks xephyr_active
load_managed_process "$openbox_pid_file" Openbox openbox_pid openbox_start_ticks openbox_active

server_lock="/tmp/.X${display_number}-lock"
server_socket="/tmp/.X11-unix/X${display_number}"
display_reachable=0
if DISPLAY="$qa_display" XAUTHORITY="$auth_file" xdpyinfo >/dev/null 2>&1; then
  display_reachable=1
fi
if (( xephyr_active )); then
  [[ -r "$auth_file" ]] || fail 'managed Xephyr is running but its Xauthority file is missing'
  (( display_reachable )) || fail "managed display $qa_display is not reachable"
elif (( display_reachable )) || [[ -e "$server_lock" || -S "$server_socket" ]]; then
  fail "display $qa_display has a live server or stale X artifacts without a verified managed Xephyr; leaving it untouched"
fi

if (( xephyr_active )); then
  if ! windows="$(qa_windows)"; then
    fail 'could not inspect QA windows; leaving the desktop running'
  fi
  if [[ -n "$windows" ]]; then
    printf 'QA display still has open windows; close them normally before stopping:\n%s\n' "$windows" >&2
    exit 1
  fi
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

if (( ! xephyr_active )); then
  is_script_descendant() {
    local candidate="$1"
    local parent depth=0
    while [[ "$candidate" =~ ^[0-9]+$ ]] && (( depth < 32 )); do
      [[ "$candidate" == "$$" || "$candidate" == "$BASHPID" ]] && return 0
      [[ -r "/proc/$candidate/stat" ]] || return 1
      parent="$(awk '{ sub(/^.*\) /, ""); print $2 }' "/proc/$candidate/stat" 2>/dev/null || true)"
      [[ "$parent" =~ ^[0-9]+$ && "$parent" != 0 ]] || return 1
      candidate="$parent"
      ((depth += 1))
    done
    return 1
  }

  for proc_path in /proc/[0-9]*; do
    [[ -d "$proc_path" ]] || continue
    pid="${proc_path##*/}"
    is_script_descendant "$pid" && continue
    if (( openbox_active )) && [[ "$pid" == "$openbox_pid" ]]; then
      continue
    fi
    owner="$(stat -c %u "$proc_path" 2>/dev/null || true)"
    [[ "$owner" == "$current_uid" ]] || continue
    app_display="$(process_env_value "$pid" DISPLAY)"
    if [[ "$app_display" == "$qa_display" || "$app_display" == "$qa_display".* || "$app_display" == "unix$qa_display" || "$app_display" == "unix$qa_display".* ]]; then
      fail "process PID $pid still references the stopped QA display; leaving managed state untouched"
    fi
  done
fi

terminate_managed_process() {
  local pid="$1"
  local label="$2"
  local expected_ticks="$3"
  process_is_running "$pid" || return 0
  validate_process_identity "$pid" "$expected_ticks" "$label"
  kill -TERM "$pid" || fail "could not request $label shutdown"
  for attempt in $(seq 1 50); do
    process_is_running "$pid" || return 0
    sleep 0.1
  done
  fail "$label did not stop after SIGTERM; it was left running"
}

if (( openbox_active )); then
  terminate_managed_process "$openbox_pid" Openbox "$openbox_start_ticks"
fi
if (( xephyr_active )); then
  if ! windows="$(qa_windows)"; then
    fail 'could not recheck QA windows before stopping Xephyr; leaving the display running'
  fi
  if [[ -n "$windows" ]]; then
    printf 'A QA window appeared during shutdown; Xephyr remains running:\n%s\n' "$windows" >&2
    exit 1
  fi
  terminate_managed_process "$xephyr_pid" Xephyr "$xephyr_start_ticks"
fi

for state_file in "$openbox_pid_file" "$xephyr_pid_file" "$auth_file"; do
  [[ ! -e "$state_file" ]] || unlink "$state_file"
done
printf 'SGD Maker QA desktop stopped: DISPLAY=%s\n' "$qa_display"
