#!/usr/bin/env bash
# Runs Discord Phoenix with WaveyCord inside an isolated, offline sandbox backed
# by a local mock Discord server and virtual display.
#
# Usage:
#   harness/start.sh <phoenix-dir> <out-dir> [steps.sh]

set -euo pipefail

readonly HARNESS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly REPO_ROOT="$(cd "$HARNESS_DIR/.." && pwd)"
readonly MOD_LIB="$REPO_ROOT/target/release/libwaveycord_mod.so"

# ---------------------------------------------------------------------------
# Logging & CLI helpers
# ---------------------------------------------------------------------------

if [[ -t 2 ]]; then
  readonly C_RESET=$'\033[0m'
  readonly C_BOLD=$'\033[1m'
  readonly C_CYAN=$'\033[36m'
  readonly C_RED=$'\033[31m'
else
  readonly C_RESET=''
  readonly C_BOLD=''
  readonly C_CYAN=''
  readonly C_RED=''
fi

info() {
  printf '%s[harness]%s %s\n' "${C_BOLD}${C_CYAN}" "$C_RESET" "$*" >&2
}

die() {
  printf '%s[harness] error:%s %s\n' "${C_BOLD}${C_RED}" "$C_RESET" "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: harness/start.sh <phoenix-dir> <out-dir> [steps.sh]

Arguments:
  phoenix-dir   Unpacked phoenix-* directory prepared with `waveycord-mod prepare`.
  out-dir       Output directory for logs, screenshots, and disposable sandbox home.
  steps.sh      Optional script sourced inside the sandbox after Discord signs in.

Environment:
  SCALE             GPUI_X11_SCALE_FACTOR (default: 1)
  TIMEOUT_SECONDS   Sandbox hard timeout in seconds (default: 90)
  SECONDS_TO_RUN    Seconds to settle after Gateway IDENTIFY (default: 4)
  DISPLAY_WIDTH     Virtual screen width (default: 1280)
  DISPLAY_HEIGHT    Virtual screen height (default: 800)
EOF
}

# ---------------------------------------------------------------------------
# Preflight & sandbox setup
# ---------------------------------------------------------------------------

check_dependencies() {
  local required=(
    bwrap
    curl
    dbus-run-session
    import
    kwin_wayland
    node
    openssl
    timeout
    xdotool
    Xwayland
  )
  local missing=()
  local cmd
  for cmd in "${required[@]}"; do
    if ! command -v "$cmd" > /dev/null 2>&1; then
      missing+=("$cmd")
    fi
  done
  if ((${#missing[@]} > 0)); then
    die "missing required commands: ${missing[*]}"
  fi
}

generate_tls_certs() {
  local tls_dir="$1"
  if [[ -f "$tls_dir/srv.pem" && -f "$tls_dir/srv.key" && -f "$tls_dir/ca.pem" ]]; then
    return 0
  fi

  info "Generating disposable TLS certificates in $tls_dir"
  (
    cd "$tls_dir"
    local key_args=(-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes)

    openssl req -x509 "${key_args[@]}" \
      -keyout ca.key -out ca.pem -days 30 \
      -subj '/CN=Waveycord harness' \
      -addext keyUsage=critical,keyCertSign

    openssl req "${key_args[@]}" \
      -keyout srv.key -out srv.csr \
      -subj '/CN=discord.com'

    cat > san.ext <<'EXT'
subjectAltName=DNS:discord.com,DNS:*.discord.com,DNS:*.discord.gg,DNS:*.discordapp.com,DNS:*.discordapp.net,DNS:*.discord.media
extendedKeyUsage=serverAuth
EXT

    openssl x509 -req -in srv.csr \
      -CA ca.pem -CAkey ca.key -CAcreateserial \
      -days 30 -extfile san.ext -out srv.pem
  ) 2> "$tls_dir/openssl.log"
}

write_hosts() {
  local hosts_file="$1"
  local domains=(
    localhost
    discord.com
    status.discord.com
    canary.discord.com
    gateway.discord.gg
    remote-auth-gateway.discord.gg
    cdn.discordapp.com
    updates.discordapp.com
    media.discordapp.net
    images-ext-1.discordapp.net
    latency.discord.media
  )
  printf '127.0.0.1 %s\n' "${domains[@]}" > "$hosts_file"
}

# ---------------------------------------------------------------------------
# Entrypoint
# ---------------------------------------------------------------------------

main() {
  if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    usage
    exit 0
  fi
  if (($# < 2 || $# > 3)); then
    usage >&2
    exit 2
  fi

  check_dependencies

  local discord_dir out_dir steps_file node_root
  discord_dir="$(realpath "$1")"
  [[ -x "$discord_dir/bin/discord-phoenix" ]] \
    || die "not a valid Phoenix directory (missing bin/discord-phoenix): $discord_dir"
  [[ -f "$MOD_LIB" ]] \
    || die "missing release library: $MOD_LIB (run 'cargo build --release' first)"

  mkdir -p "$2/home" "$2/tls"
  out_dir="$(realpath "$2")"
  node_root="$(dirname "$(dirname "$(realpath "$(command -v node)")")")"

  local step_binds=()
  if [[ -n "${3:-}" ]]; then
    steps_file="$(realpath "$3")"
    [[ -f "$steps_file" ]] || die "steps script not found: $steps_file"
    step_binds=(--ro-bind "$steps_file" /steps.sh)
  fi

  generate_tls_certs "$out_dir/tls"
  write_hosts "$out_dir/hosts"

  local timeout_secs="${TIMEOUT_SECONDS:-90}"
  local seconds_to_run="${SECONDS_TO_RUN:-4}"
  local width="${DISPLAY_WIDTH:-1280}"
  local height="${DISPLAY_HEIGHT:-800}"
  local scale="${SCALE:-1}"
  local discord_name
  discord_name="$(basename "$discord_dir")"

  info "Launching $discord_name (${width}x${height} @ ${scale}x) -> $out_dir"

  exec timeout -k 5 "$timeout_secs" bwrap \
    --die-with-parent \
    --unshare-all \
    --new-session \
    --clearenv \
    --uid 0 --gid 0 \
    --cap-add CAP_NET_BIND_SERVICE \
    --ro-bind /usr /usr \
    --symlink usr/bin /bin \
    --symlink usr/bin /sbin \
    --symlink usr/lib /lib \
    --symlink usr/lib /lib64 \
    --ro-bind /etc /etc \
    --ro-bind "$out_dir/hosts" /etc/hosts \
    --proc /proc \
    --dev /dev \
    --dev-bind-try /dev/dri /dev/dri \
    --ro-bind /sys /sys \
    --tmpfs /tmp \
    --tmpfs /run \
    --dir /run/user/0 --chmod 0700 /run/user/0 \
    --dir /tmp/.X11-unix \
    --bind "$out_dir/home" /home/test \
    --bind "$out_dir" /out \
    --ro-bind "$out_dir/tls" /tls \
    --ro-bind "$node_root" /node \
    --ro-bind "$discord_dir" "/discord/$discord_name" \
    --ro-bind "$HARNESS_DIR" /harness \
    --ro-bind "$MOD_LIB" /waveycord.so \
    "${step_binds[@]}" \
    --setenv DISCORD "/discord/$discord_name" \
    --setenv HOME /home/test \
    --setenv XDG_RUNTIME_DIR /run/user/0 \
    --setenv PATH /node/bin:/usr/bin \
    --setenv LANG C.UTF-8 \
    --setenv OUT /out \
    --setenv SECONDS_TO_RUN "$seconds_to_run" \
    --setenv DISPLAY_WIDTH "$width" \
    --setenv DISPLAY_HEIGHT "$height" \
    --setenv SSL_CERT_FILE /tls/ca.pem \
    --setenv GPUI_X11_SCALE_FACTOR "$scale" \
    dbus-run-session bash /harness/scripts/inside.sh
}

main "$@"
