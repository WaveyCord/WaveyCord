#!/bin/bash
# Tries WaveyCord inside a disposable copy of Discord with an empty profile and writes a report.
# Never modifies the installed Discord or your account.
set -euo pipefail

pinned_version=2.0.102247
pinned_sha256=d507dc1a04f983ffe71fa42a3ad39d8a7b6bfbd8ea37a684919afc50addbdc5f
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/.." && pwd)

version=${WAVEYCORD_TEST_VERSION:-$pinned_version}
app_source=${WAVEYCORD_TEST_APP:-}
distro_source=${WAVEYCORD_TEST_DISTRO:-}
install_app=
icon_from=
report=$PWD/waveycord-report.txt
timeout_secs=75
do_build=0
use_cache=0
run_check=0
keep_log=0
no_test=0

usage() {
    cat <<'USAGE'
Usage: macos-test.sh [options]

Options:
  --build                Build x86_64 WaveyCord from source before running
  --app <path>           Test a disposable copy of a local Discord Phoenix .app
  --distro <path>        Unpack a local full.distro instead of downloading
  --version <ver>        Download another Discord Phoenix canary version
  --cache                Keep the downloaded .distro in ~/.cache/waveycord-mod
  --install-app [path]   Clone & rename the Canary Phoenix app into a separate bundle
                         (default: ~/Applications/Discord Phoenix Canary.app), keeping
                         /Applications/Discord Canary.app and /Applications/Discord Phoenix.app untouched
  --icon-from <path>     Copy the .icns icon from this .app into the cloned app
                         (default: /Applications/Discord Phoenix.app if installed)
  --no-test              Skip the 20s self-test (useful with --install-app)
  --check                Append `waveycord-mod check` output to the report
  --timeout <secs>       Stop Discord if it is still running after N seconds (default: 75)
  --report <path>        Where to write the report (default: ./waveycord-report.txt)
  --keep-log             Save discord.log and sign.log next to the report
  -h, --help             Show this help
USAGE
}

while (($# > 0)); do
    case "$1" in
        --build) do_build=1; shift ;;
        --app) app_source=${2:?--app requires a path}; shift 2 ;;
        --distro) distro_source=${2:?--distro requires a path}; shift 2 ;;
        --version) version=${2:?--version requires a version}; shift 2 ;;
        --cache) use_cache=1; shift ;;
        --install-app)
            if (($# >= 2)) && [[ $2 != -* ]]; then
                install_app=$2; shift 2
            else
                install_app="$HOME/Applications/Discord Phoenix Canary.app"; shift
            fi
            ;;
        --icon-from) icon_from=${2:?--icon-from requires a path}; shift 2 ;;
        --no-test) no_test=1; shift ;;
        --check) run_check=1; shift ;;
        --timeout) timeout_secs=${2:?--timeout requires seconds}; shift 2 ;;
        --report) report=${2:?--report requires a path}; shift 2 ;;
        --keep-log) keep_log=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "Unknown option: $1 (see --help)" >&2; exit 2 ;;
    esac
done

if [[ -n $app_source && -n $distro_source ]]; then
    echo "Use either --app or --distro, not both." >&2
    exit 2
fi
if ((no_test)) && [[ -z $install_app ]]; then
    echo "--no-test requires --install-app." >&2
    exit 2
fi
if [[ -n $install_app && $install_app != *.app ]]; then
    echo "--install-app destination must end in .app: $install_app" >&2
    exit 2
fi
if ! [[ $timeout_secs =~ ^[0-9]+$ ]] || ((timeout_secs < 1)); then
    echo "--timeout must be a positive integer." >&2
    exit 2
fi

if [[ $(uname) != Darwin ]]; then
    echo "This is for Macs." >&2
    exit 1
fi
host_arch=$(uname -m)
if [[ $host_arch == arm64 ]] && ! /usr/bin/arch -x86_64 /usr/bin/true 2>/dev/null; then
    echo "This Mac needs Rosetta first. Install it with: softwareupdate --install-rosetta" >&2
    exit 1
fi

has_arch() {
    local archs
    archs=$(lipo -archs "$1" 2>/dev/null || true)
    [[ " $archs " == *" $2 "* ]]
}

if ((do_build)); then
    if [[ ! -f $repo/Cargo.toml ]]; then
        echo "--build needs a source checkout (Cargo.toml not found in $repo)." >&2
        exit 1
    fi
    (
        cd "$repo"
        if [[ $host_arch == arm64 ]]; then
            if ! command -v rustup >/dev/null 2>&1; then
                echo "Cross-compiling for x86_64 needs rustup (Homebrew's standalone rust only includes arm64)." >&2
                exit 1
            fi
            if ! rustup target list --installed 2>/dev/null | grep -qx x86_64-apple-darwin; then
                echo "Installing Rust target x86_64-apple-darwin…"
                rustup target add x86_64-apple-darwin
            fi
            # Use rustup's toolchain directly so a standalone Homebrew cargo/rustc earlier in PATH does not shadow it.
            if rustup_cargo=$(rustup which cargo 2>/dev/null); then
                export PATH="$(dirname "$rustup_cargo"):$PATH"
                unset RUSTC
            fi
            echo "Building WaveyCord for x86_64-apple-darwin…"
            MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --release --locked --target x86_64-apple-darwin
        else
            echo "Building WaveyCord…"
            MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --release --locked
        fi
    )
fi

# Find an x86_64 dylib first, before downloading anything.
library=
wrong_arch_lib=
for candidate in \
    "$here/libwaveycord_mod.dylib" \
    "$repo/target/x86_64-apple-darwin/release/libwaveycord_mod.dylib" \
    "$repo/target/release/libwaveycord_mod.dylib" \
    "$repo/target/x86_64-apple-darwin/debug/libwaveycord_mod.dylib" \
    "$repo/target/debug/libwaveycord_mod.dylib"; do
    [[ -f $candidate ]] || continue
    if has_arch "$candidate" x86_64; then
        library=$candidate
        break
    fi
    [[ -n $wrong_arch_lib ]] || wrong_arch_lib=$candidate
done

if ((! no_test)) && [[ -z $library ]]; then
    if [[ -n $wrong_arch_lib ]]; then
        have=$(lipo -archs "$wrong_arch_lib" 2>/dev/null || echo unknown)
        echo "Found $wrong_arch_lib ($have), but Discord's tested build needs x86_64." >&2
        echo "Re-run with --build, or build it yourself:" >&2
        echo "  rustup target add x86_64-apple-darwin && cargo build --release --locked --target x86_64-apple-darwin" >&2
    else
        echo "libwaveycord_mod.dylib not found. Re-run with --build or run cargo build --release." >&2
    fi
    exit 1
fi

tool=
for candidate in \
    "$here/waveycord-mod" \
    "$repo/target/release/waveycord-mod" \
    "$repo/target/x86_64-apple-darwin/release/waveycord-mod" \
    "$repo/target/debug/waveycord-mod" \
    "$repo/target/x86_64-apple-darwin/debug/waveycord-mod"; do
    if [[ -x $candidate ]]; then
        tool=$candidate
        break
    fi
done

if [[ -z $app_source && -z $tool ]]; then
    echo "waveycord-mod executable not found (needed to unpack .distro). Re-run with --build." >&2
    exit 1
fi
if ((run_check)) && [[ -z $tool ]]; then
    echo "waveycord-mod executable not found (needed for --check). Re-run with --build." >&2
    exit 1
fi

box=$(mktemp -d "${TMPDIR:-/tmp}/waveycord-test.XXXXXX")
running=
part_file=
clean() {
    if [[ -n $running ]]; then
        kill "$running" 2>/dev/null || true
        wait "$running" 2>/dev/null || true
    fi
    [[ -n $part_file ]] && rm -f -- "$part_file"
    if ((keep_log)); then
        local dir
        dir=$(dirname "$report")
        mkdir -p "$dir" 2>/dev/null || true
        [[ -f $box/discord.log ]] && cp "$box/discord.log" "$dir/waveycord-discord.log" 2>/dev/null || true
        [[ -f $box/sign.log ]] && cp "$box/sign.log" "$dir/waveycord-sign.log" 2>/dev/null || true
    fi
    rm -rf -- "$box"
}
trap clean EXIT

if [[ -n $app_source ]]; then
    if [[ ! -d $app_source/Contents/MacOS || -d "$app_source/Contents/Frameworks/Electron Framework.framework" || -f "$app_source/Contents/Helpers/updater_bootstrap" ]]; then
        echo "--app must point to a native Discord Phoenix .app bundle (not Electron Discord)." >&2
        exit 1
    fi
    echo "1/4 Copying $app_source…"
    app="$box/Discord.app"
    /usr/bin/ditto "$app_source" "$app"
    executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
    target="$app/Contents/MacOS/$executable"
    version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist" 2>/dev/null \
        || /usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$app/Contents/Info.plist" 2>/dev/null \
        || echo "local")
    echo "2/4 Using local app ($version)…"
else
    distro="$box/distro"
    if [[ -n $distro_source ]]; then
        if [[ ! -f $distro_source ]]; then
            echo "Distro file not found: $distro_source" >&2
            exit 1
        fi
        echo "1/4 Using local distro $distro_source…"
        distro=$distro_source
    else
        address="https://canary.dl2.discordapp.net/distro/phoenix/canary/osx/x64/$version/full.distro"
        if ((use_cache)); then
            cache_dir="${XDG_CACHE_HOME:-$HOME/.cache}/waveycord-mod"
            mkdir -p "$cache_dir"
            distro="$cache_dir/discord-$version.distro"
        fi
        if [[ ! -f $distro ]]; then
            echo "1/4 Downloading Discord $version from Discord (~358 MB)…"
            part_file="$distro.part"
            curl -f --progress-bar -o "$part_file" "$address"
            mv "$part_file" "$distro"
            part_file=
        else
            echo "1/4 Using cached Discord $version ($distro)…"
        fi
        if [[ $version == "$pinned_version" ]]; then
            if ! echo "$pinned_sha256  $distro" | shasum -a 256 -c - >/dev/null; then
                ((use_cache)) && rm -f "$distro"
                echo "Checksum mismatch for Discord $version." >&2
                exit 1
            fi
        else
            echo "Note: skipping pinned checksum for custom version $version." >&2
        fi
    fi
    echo "2/4 Unpacking it…"
    "$tool" unbrotli < "$distro" | tar -x -C "$box"
    [[ $distro == "$box/distro" ]] && rm -f "$distro"
    app="$box/files/Discord Canary.app"
    if [[ ! -d $app ]]; then
        for candidate in "$box"/files/*.app; do
            if [[ -d $candidate ]]; then app=$candidate; break; fi
        done
    fi
    executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
    target="$app/Contents/MacOS/$executable"
fi

if [[ -z $executable || $executable == */* || ! -x $target ]]; then
    echo "Discord executable not found: $target" >&2
    exit 1
fi

if [[ -n $install_app ]]; then
    cloned="$box/cloned.app"
    /usr/bin/ditto "$app" "$cloned"
    display_name=$(basename "$install_app" .app)
    plist="$cloned/Contents/Info.plist"
    /usr/libexec/PlistBuddy -c "Set :CFBundleDisplayName $display_name" "$plist" 2>/dev/null \
        || /usr/libexec/PlistBuddy -c "Add :CFBundleDisplayName string $display_name" "$plist"
    /usr/libexec/PlistBuddy -c "Set :CFBundleName $display_name" "$plist" 2>/dev/null \
        || /usr/libexec/PlistBuddy -c "Add :CFBundleName string $display_name" "$plist"
    /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier com.hnc.DiscordPhoenix" "$plist"

    # Keep the Phoenix icon if installed (or passed via --icon-from), without touching that app.
    icon_source=$icon_from
    if [[ -z $icon_source ]]; then
        for candidate in "/Applications/Discord Phoenix.app" "$HOME/Applications/Discord Phoenix.app"; do
            if [[ -d $candidate && $candidate != "$install_app" ]]; then
                icon_source=$candidate
                break
            fi
        done
    fi
    if [[ -n $icon_source && -f "$icon_source/Contents/Info.plist" ]]; then
        icon_file=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$icon_source/Contents/Info.plist" 2>/dev/null || echo "Discord.icns")
        [[ $icon_file == *.icns ]] || icon_file="$icon_file.icns"
        if [[ -f "$icon_source/Contents/Resources/$icon_file" ]]; then
            cp "$icon_source/Contents/Resources/$icon_file" "$cloned/Contents/Resources/Discord.icns"
            /usr/libexec/PlistBuddy -c "Set :CFBundleIconFile Discord" "$plist" 2>/dev/null \
                || /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string Discord" "$plist"
            /usr/libexec/PlistBuddy -c "Delete :CFBundleIconName" "$plist" 2>/dev/null || true
            echo "Copied icon from $icon_source"
        fi
    fi

    if ! codesign --force --deep --sign - "$cloned" 2> "$box/install-sign.log"; then
        echo "Signing cloned app failed:" >&2
        cat "$box/install-sign.log" >&2
        exit 1
    fi
    mkdir -p "$(dirname "$install_app")"
    rm -rf -- "$install_app"
    mv "$cloned" "$install_app"
    touch "$install_app"
    echo "Installed $install_app ($version)"
    if ((no_test)); then
        exit 0
    fi
fi

target_archs=$(lipo -archs "$target" 2>/dev/null || echo unknown)
lib_archs=$(lipo -archs "$library" 2>/dev/null || echo unknown)
if ! has_arch "$target" x86_64; then
    echo "Target $target ($target_archs) has no x86_64 slice; arm64 is not supported yet." >&2
    exit 1
fi

echo "3/4 Signing the copy…"
cp "$library" "$box/libwaveycord_mod.dylib"
cat > "$box/entitlements.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>com.apple.security.cs.disable-library-validation</key><true/>
<key>com.apple.security.cs.allow-dyld-environment-variables</key><true/>
<key>com.apple.security.cs.allow-unsigned-executable-memory</key><true/>
</dict></plist>
PLIST
if ! codesign --force --sign - "$box/libwaveycord_mod.dylib" 2> "$box/sign.log" \
    || ! codesign --force --deep --sign - --options runtime --entitlements "$box/entitlements.plist" "$app" 2>> "$box/sign.log"; then
    echo "Signing failed:" >&2
    cat "$box/sign.log" >&2
    exit 1
fi

echo "4/4 Running it for 20 seconds. A window may open; there is no need to sign in."
mkdir -p "$box/home/Library"
mkdir -p "$(dirname "$report")"
{
    echo "WaveyCord $(cat "$here/BUILD" 2>/dev/null || echo "from source") on Discord $version"
    echo "macOS $(sw_vers -productVersion), $host_arch, $(sysctl -n machdep.cpu.brand_string)"
    echo "dylib: $lib_archs; target: $target_archs"
} > "$report"

started=$SECONDS
if [[ $host_arch == arm64 ]] && has_arch "$target" arm64; then
    # Universal app on Apple Silicon: force x86_64 under Rosetta and pass DYLD_INSERT_LIBRARIES through arch.
    env HOME="$box/home" CFFIXED_USER_HOME="$box/home" LIBDISCORD_DATA_DIR="$box/home/data" \
        WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" WAVEYCORD_SELF_TEST="$report" \
        /usr/bin/arch -x86_64 -e "DYLD_INSERT_LIBRARIES=$box/libwaveycord_mod.dylib" \
        "$target" --multi-instance --no-tray --secrets file > "$box/discord.log" 2>&1 &
else
    env HOME="$box/home" CFFIXED_USER_HOME="$box/home" LIBDISCORD_DATA_DIR="$box/home/data" \
        WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" WAVEYCORD_SELF_TEST="$report" \
        DYLD_INSERT_LIBRARIES="$box/libwaveycord_mod.dylib" \
        "$target" --multi-instance --no-tray --secrets file > "$box/discord.log" 2>&1 &
fi
running=$!

while kill -0 "$running" 2>/dev/null && ((SECONDS - started < timeout_secs)); do sleep 1; done
if kill -0 "$running" 2>/dev/null; then
    echo "FAIL it had to be stopped after $timeout_secs seconds" >> "$report"
    # What it was busy with, by the names of functions.
    sample "$running" 2 -mayDie 2>/dev/null | grep -m 25 -E "^ +[+!:| ]*[0-9]+ " | cut -c 1-160 >> "$report" || true
    tail -n 5 "$box/discord.log" | cut -c 1-300 | sed "s#$box#box#g; s#$HOME#~#g" >> "$report" || true
else
    status=0
    wait "$running" || status=$?
    running=
    if ((status != 0)); then
        echo "FAIL Discord ended with $status after $((SECONDS - started)) seconds" >> "$report"
        # The home folder has the name of the user in it.
        grep -iE "dyld|code signature|fatal|panicked|killed" "$box/discord.log" | tail -n 8 \
            | cut -c 1-300 | sed "s#$HOME#~#g; s#$box#box#g" >> "$report" || true
    fi
fi
if ! grep -q "WaveyCord was loaded" "$report"; then
    echo "FAIL WaveyCord was not loaded" >> "$report"
fi
if ((run_check)); then
    {
        echo
        echo "=== waveycord-mod check ==="
        if [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
            "$tool" check "$target" "$version" 2>&1 || true
        else
            "$tool" check "$target" 2>&1 || true
        fi
    } >> "$report"
fi
echo
cat "$report"
echo
if ((keep_log)); then
    echo "Logs saved next to $report. Everything else is deleted again."
else
    echo "Everything else is deleted again. Please send $(basename "$report") back."
fi
! grep -q "^FAIL" "$report"
