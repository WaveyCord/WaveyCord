#!/usr/bin/env bash
# Prepares a disposable ad-hoc signed copy of Discord Phoenix on macOS and
# launches it with WaveyCord injected via DYLD_INSERT_LIBRARIES.
#
# Usage:
#   scripts/macos-launch.sh <libwaveycord_mod.dylib> [discord-args...]

set -euo pipefail

die() {
  printf 'waveycord: error: %s\n' "$*" >&2
  exit 1
}

is_native_phoenix_bundle() {
  local bundle="$1"
  [[ -d "$bundle/Contents/MacOS" ]] \
    && [[ ! -d "$bundle/Contents/Frameworks/Electron Framework.framework" ]] \
    && [[ ! -f "$bundle/Contents/Helpers/updater_bootstrap" ]]
}

find_discord_app() {
  if [[ -n "${WAVEYCORD_DISCORD_APP:-}" ]]; then
    printf '%s\n' "$WAVEYCORD_DISCORD_APP"
    return 0
  fi

  local candidates=(
    "/Applications/Discord Phoenix.app"
    "/Applications/Discord Development.app"
    "/Applications/Discord Canary.app"
    "$HOME/Applications/Discord Phoenix.app"
  )

  local candidate
  for candidate in "${candidates[@]}"; do
    if [[ -d "$candidate" ]] && is_native_phoenix_bundle "$candidate"; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done

  local canary_root="$HOME/Library/Application Support/discordcanary"
  local latest_version
  latest_version="$(
    for build in "$canary_root"/phoenix-[0-9]*.[0-9]*.[0-9]*; do
      [[ -d "$build" ]] || continue
      printf '%s\n' "${build##*/phoenix-}"
    done | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1
  )"

  if [[ -n "$latest_version" ]]; then
    for candidate in "$canary_root/phoenix-$latest_version"/*.app; do
      if [[ -d "$candidate" ]]; then
        printf '%s\n' "$candidate"
        return 0
      fi
    done
  fi

  return 1
}

validate_bundle() {
  local app="$1"

  if ! is_native_phoenix_bundle "$app"; then
    die "Set WAVEYCORD_DISCORD_APP to a native Discord Phoenix .app bundle (not Electron Discord)."
  fi

  local identifier
  identifier="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")"
  case "$identifier" in
    com.discord.DesktopGpui | com.hnc.Discord*) ;;
    *) die "The selected app ($identifier) is not a Discord Phoenix bundle." ;;
  esac

  local executable
  executable="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")"
  if [[ "$executable" == */* || ! -x "$app/Contents/MacOS/$executable" ]]; then
    die "Invalid Discord Phoenix bundle executable: $executable"
  fi

  printf '%s\n' "$executable"
}

write_entitlements() {
  local path="$1"
  cat > "$path" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.cs.disable-library-validation</key>
  <true/>
  <key>com.apple.security.cs.allow-dyld-environment-variables</key>
  <true/>
  <key>com.apple.security.cs.allow-unsigned-executable-memory</key>
  <true/>
</dict>
</plist>
PLIST
}

main() {
  (($# >= 1)) || die "Usage: macos-launch.sh <libwaveycord_mod.dylib> [args...]"
  local source_library="$1"
  shift

  local app
  app="$(find_discord_app)" \
    || die "No native Discord Phoenix .app bundle found. Set WAVEYCORD_DISCORD_APP."

  local executable
  executable="$(validate_bundle "$app")"

  local stage_root="$HOME/Library/Application Support/Waveycord"
  if [[ "$stage_root" == *:* ]]; then
    die "DYLD_INSERT_LIBRARIES does not support a home directory containing a colon."
  fi

  mkdir -p "$stage_root"
  local stage
  stage="$(mktemp -d "$stage_root/run.XXXXXXXX")"
  trap 'rm -rf -- "$stage"' EXIT

  local staged_app="$stage/Waveycord Phoenix.app"
  local staged_library="$stage/libwaveycord_mod.dylib"
  local target="$staged_app/Contents/MacOS/$executable"

  /usr/bin/ditto "$app" "$staged_app"
  /usr/bin/ditto "$source_library" "$staged_library"

  case "$app" in
    "$HOME/Library/Application Support/discordcanary"/phoenix-*/*.app)
      export LIBDISCORD_DATA_DIR="$HOME/Library/Application Support/discordcanary/phoenix"
      ;;
  esac

  # Sign only the disposable copy so the installed Discord bundle stays untouched.
  write_entitlements "$stage/entitlements.plist"

  /usr/bin/codesign --force --sign - "$staged_library"
  /usr/bin/codesign --force --deep --sign - --options runtime \
    --entitlements "$stage/entitlements.plist" "$staged_app"
  /usr/bin/codesign --verify --deep --strict "$staged_app"

  env -u LD_PRELOAD \
    WAVEYCORD_ENABLE=1 \
    WAVEYCORD_TARGET="$target" \
    DYLD_INSERT_LIBRARIES="$staged_library" \
    "$target" "$@"
}

main "$@"
