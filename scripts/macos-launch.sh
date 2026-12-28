set -euo pipefail
library=$1
shift

is_phoenix_bundle() {
    local candidate=$1
    [[ -d "$candidate/Contents/MacOS" \
        && -f "$candidate/Contents/Info.plist" \
        && ! -d "$candidate/Contents/Frameworks/Electron Framework.framework" \
        && ! -f "$candidate/Contents/Helpers/updater_bootstrap" ]]
}

bundle_version() {
    local candidate=$1 ver=
    ver=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$candidate/Contents/Info.plist" 2>/dev/null \
        || /usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$candidate/Contents/Info.plist" 2>/dev/null \
        || true)
    if [[ ! $ver =~ ^[0-9]+(\.[0-9]+)*$ ]]; then
        case "$candidate" in
            */phoenix-[0-9]*/*.app)
                ver=${candidate%/*.app}
                ver=${ver##*/phoenix-}
                ;;
            *) ver=0.0.0 ;;
        esac
    fi
    printf '%s\n' "$ver"
}

has_arch() {
    local archs
    archs=$(lipo -archs "$1" 2>/dev/null || true)
    [[ " $archs " == *" $2 "* ]]
}

# Compare dotted numeric versions: succeeds when $1 > $2.
version_gt() {
    [[ "$1" != "$2" ]] || return 1
    local higher
    higher=$(printf '%s\n%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n -k4,4n | tail -n 1)
    [[ "$higher" == "$1" ]]
}

app=${WAVEYCORD_DISCORD_APP:-}
if [[ -z "$app" ]]; then
    best_app=
    best_ver=0.0.0
    for candidate in \
        "/Applications/Discord Phoenix.app" \
        "/Applications/Discord Development.app" \
        "/Applications/Discord Canary.app" \
        "$HOME/Applications/Discord Phoenix.app" \
        "$HOME/Applications/Discord Phoenix"*.app \
        "$HOME/Applications/Discord Development.app" \
        "$HOME/Applications/Discord Canary.app" \
        "$HOME/Library/Application Support/discordcanary"/phoenix-[0-9]*.[0-9]*.[0-9]*/*.app; do
        is_phoenix_bundle "$candidate" || continue
        cand_ver=$(bundle_version "$candidate")
        if [[ -z "$best_app" ]] || version_gt "$cand_ver" "$best_ver"; then
            best_app=$candidate
            best_ver=$cand_ver
        fi
    done
    app=$best_app
fi

if [[ -z "$app" ]] || ! is_phoenix_bundle "$app"; then
    echo "Set WAVEYCORD_DISCORD_APP to the native Discord Phoenix .app bundle (not Electron Discord)." >&2
    exit 1
fi
identifier=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")
case "$identifier" in
    com.discord.DesktopGpui|com.hnc.Discord*) ;;
    *) echo "The selected app is not a Discord Phoenix bundle." >&2; exit 1 ;;
esac
executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
if [[ -z "$executable" || "$executable" == */* || ! -x "$app/Contents/MacOS/$executable" ]]; then
    echo "Invalid Discord Phoenix bundle executable." >&2
    exit 1
fi
selected_version=$(bundle_version "$app")
echo "Launching $app ($selected_version)…" >&2

if ! has_arch "$library" x86_64; then
    echo "WaveyCord on macOS currently requires an x86_64 build (Rosetta on Apple Silicon)." >&2
    echo "Build and run it with:" >&2
    echo "  rustup target add x86_64-apple-darwin && MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --release --target x86_64-apple-darwin" >&2
    echo "  target/x86_64-apple-darwin/release/waveycord-mod launch" >&2
    exit 1
fi
if ! has_arch "$app/Contents/MacOS/$executable" x86_64; then
    echo "$app has no x86_64 slice; arm64 is not supported yet." >&2
    exit 1
fi

root="$HOME/Library/Application Support/Waveycord"
if [[ "$root" == *:* ]]; then
    echo "DYLD_INSERT_LIBRARIES does not support a home directory containing a colon." >&2
    exit 1
fi
mkdir -p "$root"
stage=$(mktemp -d "$root/run.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
copy="$stage/Waveycord Phoenix.app"
/usr/bin/ditto "$app" "$copy"
/usr/bin/ditto "$library" "$stage/libwaveycord_mod.dylib"
library="$stage/libwaveycord_mod.dylib"
target="$copy/Contents/MacOS/$executable"
case "$app" in
    "$HOME/Library/Application Support/discordcanary"/phoenix-*/*.app)
        export LIBDISCORD_DATA_DIR="$HOME/Library/Application Support/discordcanary/phoenix"
        ;;
esac
# Sign only the disposable copy; retain the installed Discord bundle unchanged.
cat > "$stage/entitlements.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>com.apple.security.cs.disable-library-validation</key><true/>
<key>com.apple.security.cs.allow-dyld-environment-variables</key><true/>
<key>com.apple.security.cs.allow-unsigned-executable-memory</key><true/>
</dict></plist>
PLIST
# Do not pass injection variables to Apple's signing tools.
/usr/bin/codesign --force --sign - "$library"
/usr/bin/codesign --force --deep --sign - --options runtime \
    --entitlements "$stage/entitlements.plist" "$copy"
/usr/bin/codesign --verify --deep --strict "$copy"

if [[ "$(uname -m)" == arm64 ]] && has_arch "$target" arm64 && has_arch "$target" x86_64 && has_arch "$library" x86_64 && ! has_arch "$library" arm64; then
    env -u LD_PRELOAD WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" \
        /usr/bin/arch -x86_64 -e "DYLD_INSERT_LIBRARIES=$library" "$target" "$@"
else
    env -u LD_PRELOAD WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" \
        DYLD_INSERT_LIBRARIES="$library" "$target" "$@"
fi
