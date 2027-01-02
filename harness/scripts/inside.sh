#!/usr/bin/env bash
# Sandbox entrypoint: boots the mock Discord server, virtual Wayland/Xwayland
# display, and Discord Phoenix with WaveyCord preloaded, then runs optional steps.

set -euo pipefail

readonly WIDTH="${DISPLAY_WIDTH:-1280}"
readonly HEIGHT="${DISPLAY_HEIGHT:-800}"
readonly SETTLE_SECONDS="${SECONDS_TO_RUN:-4}"

PIDS=()

cleanup() {
  local pid
  for pid in "${PIDS[@]}"; do
    kill "$pid" 2> /dev/null || true
  done
}
trap cleanup EXIT

# ---------------------------------------------------------------------------
# Readiness helpers
# ---------------------------------------------------------------------------

wait_for_socket() {
  local socket_path="$1"
  local attempts="${2:-100}"
  local i
  for ((i = 0; i < attempts; i++)); do
    if [[ -S "$socket_path" ]]; then
      return 0
    fi
    sleep 0.1
  done
  printf '[harness] timed out waiting for socket: %s\n' "$socket_path" >&2
  return 1
}

wait_for_gateway() {
  local attempts="${1:-400}"
  local i
  for ((i = 0; i < attempts; i++)); do
    if [[ -f "$OUT/requests.log" ]] && grep -qs '^GATEWAY < 2' "$OUT/requests.log"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

# ---------------------------------------------------------------------------
# Step helpers exposed to /steps.sh (coordinates in screen pixels)
# ---------------------------------------------------------------------------

shot() {
  import -window root "$OUT/$1.png"
}

move() {
  xdotool mousemove "$1" "$2"
  sleep 0.4
}

click() {
  move "$1" "$2"
  xdotool click "${3:-1}"
  sleep "${4:-0.6}"
}

scroll() {
  local x="$1"
  local y="$2"
  local steps="$3"
  local button=5

  if ((steps < 0)); then
    button=4
    steps=$((-steps))
  fi

  move "$x" "$y"
  xdotool click --repeat "$steps" --delay 30 "$button"
  sleep 0.8
}

key() {
  xdotool key "$1"
  sleep 0.5
}

event() {
  local event_type="$1"
  local payload="$2"
  curl -fsS --cacert /tls/ca.pem \
    -H 'content-type: application/json' \
    -d "[\"${event_type}\",${payload}]" \
    https://discord.com/api/v9/harness > /dev/null
  sleep 0.5
}

world() {
  curl -fsS --cacert /tls/ca.pem https://discord.com/api/v9/harness/world
}

# ---------------------------------------------------------------------------
# Boot sequence
# ---------------------------------------------------------------------------

node /harness/src/index.js > "$OUT/server.log" 2>&1 &
PIDS+=($!)

kwin_wayland --virtual --width "$WIDTH" --height "$HEIGHT" --no-lockscreen --socket box \
  > "$OUT/screen.log" 2>&1 &
PIDS+=($!)
wait_for_socket /run/user/0/box

WAYLAND_DISPLAY=box Xwayland :5 -geometry "${WIDTH}x${HEIGHT}" -ac \
  >> "$OUT/screen.log" 2>&1 &
PIDS+=($!)
wait_for_socket /tmp/.X11-unix/X5
export DISPLAY=:5

WAVEYCORD_ENABLE=1 \
  LD_PRELOAD=/waveycord.so \
  "$DISCORD/bin/discord-phoenix" \
    --multi-instance \
    --no-tray \
    --secrets file \
    --size "${WIDTH}x${HEIGHT}" \
  > "$OUT/discord.log" 2>&1 &
discord_pid=$!
PIDS+=("$discord_pid")

wait_for_gateway 400 || true
sleep "$SETTLE_SECONDS"

if [[ -f /steps.sh ]]; then
  # shellcheck source=/dev/null
  source /steps.sh
fi

shot end

if kill -0 "$discord_pid" 2> /dev/null; then
  echo 'running' > "$OUT/state"
else
  echo 'Discord is gone' > "$OUT/state"
fi
