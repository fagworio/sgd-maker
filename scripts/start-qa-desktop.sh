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
start_succeeded=0
xephyr_launch_requested=0
openbox_launch_requested=0

for state_path in "$auth_file" "$xephyr_pid_file" "$openbox_pid_file" "$xephyr_log" "$openbox_log"; do
  [[ ! -L "$state_path" ]] || fail "managed state path must not be a symbolic link: $state_path"
done

[[ ! -e "$server_lock" && ! -e "$server_socket" ]] || fail "display $qa_display has a lock or socket; inspect it before reusing the display"
if DISPLAY="$qa_display" xdpyinfo >/dev/null 2>&1; then
  fail "display $qa_display is already accepting connections"
fi
[[ ! -e "$xephyr_pid_file" && ! -e "$openbox_pid_file" ]] || fail 'managed PID records already exist; inspect them before reusing this display'

: > "$auth_file"
chmod 600 "$auth_file"
cookie="$(mcookie)"
xauth -f "$auth_file" add "$qa_display" MIT-MAGIC-COOKIE-1 "$cookie" >/dev/null
unset cookie

process_start_ticks() {
  awk '{ sub(/^.*\) /, ""); print $20 }' "/proc/$1/stat" 2>/dev/null || true
}

process_command() {
  tr '\0' ' ' < "/proc/$1/cmdline" 2>/dev/null || true
}

process_is_running() {
  local state
  kill -0 "$1" 2>/dev/null || return 1
  state="$(ps -o stat= -p "$1" 2>/dev/null | tr -d ' ' || true)"
  [[ -n "$state" && "$state" != Z* ]]
}

cleanup_failed_start() {
  local exit_status=$?
  local label pid_file pid start_ticks command attempt launched actual_ticks
  (( exit_status == 0 || start_succeeded == 1 )) && return 0
  trap - EXIT
  set +e
  for label in openbox xephyr; do
    if [[ "$label" == openbox ]]; then
      pid_file="$openbox_pid_file"
    else
      pid_file="$xephyr_pid_file"
    fi
    if [[ "$label" == openbox ]]; then
      launched="$openbox_launch_requested"
    else
      launched="$xephyr_launch_requested"
    fi
    [[ -s "$pid_file" ]] || continue
    read -r pid start_ticks < "$pid_file"
    [[ "$pid" =~ ^[0-9]+$ && "$start_ticks" =~ ^[0-9]+$ ]] || continue
    actual_ticks="$(process_start_ticks "$pid")"
    if [[ "$actual_ticks" != "$start_ticks" ]]; then
      (( launched == 1 )) && unlink "$pid_file" 2>/dev/null || true
      continue
    fi
    command="$(process_command "$pid")"
    if [[ "$label" == openbox ]]; then
      [[ "$command" == *'openbox --sm-disable'* || "$command" == *sgd-maker-qa-openbox* ]] || continue
    else
      [[ "$command" == *"Xephyr $qa_display "* || "$command" == *sgd-maker-qa-xephyr* ]] || continue
    fi
    kill -TERM "$pid" 2>/dev/null || continue
    for attempt in $(seq 1 50); do
      process_is_running "$pid" || break
      sleep 0.1
    done
    if process_is_running "$pid"; then
      printf 'start-qa-desktop: cleanup left %s PID %s running after SIGTERM\n' "$label" "$pid" >&2
    else
      unlink "$pid_file" 2>/dev/null || true
    fi
  done
  if [[ ! -s "$xephyr_pid_file" ]]; then
    unlink "$auth_file" 2>/dev/null || true
  fi
  exit "$exit_status"
}
trap cleanup_failed_start EXIT

start_detached() {
  local role="$1"
  local pid_file="$2"
  local log_file="$3"
  shift 3

  nohup setsid -f sh -c '
    exec 9>&-
    pid_file="$1"
    shift
    start_ticks="$(awk '\''{ sub(/^.*\) /, ""); print $20 }'\'' "/proc/$$/stat")"
    printf "%s %s\n" "$$" "$start_ticks" > "$pid_file"
    exec "$@"
  ' "sgd-maker-qa-$role" "$pid_file" "$@" > "$log_file" 2>&1 </dev/null &
}

xephyr_command=(env "DISPLAY=$outer_display")
if [[ -n "${XAUTHORITY:-}" ]]; then
  xephyr_command+=("XAUTHORITY=$XAUTHORITY")
fi
xephyr_command+=(Xephyr "$qa_display" -screen 1280x900 -nolisten tcp -auth "$auth_file" -noreset -title 'SGD Maker QA Desktop')
xephyr_launch_requested=1
start_detached xephyr "$xephyr_pid_file" "$xephyr_log" "${xephyr_command[@]}"

for attempt in $(seq 1 100); do
  if [[ -s "$xephyr_pid_file" ]]; then
    read -r xephyr_pid _ < "$xephyr_pid_file"
    if [[ "$xephyr_pid" =~ ^[0-9]+$ ]] && kill -0 "$xephyr_pid" 2>/dev/null && DISPLAY="$qa_display" XAUTHORITY="$auth_file" xdpyinfo >/dev/null 2>&1; then
      break
    fi
  fi
  if (( attempt == 100 )); then
    tail -n 30 "$xephyr_log" >&2 || true
    fail "Xephyr did not become ready on $qa_display"
  fi
  sleep 0.1
done

openbox_launch_requested=1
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
start_succeeded=1
