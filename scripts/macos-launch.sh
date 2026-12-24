set -euo pipefail
library=$1
shift
app=${WAVEYCORD_DISCORD_APP:-}
if [[ -z "$app" ]]; then
    for candidate in "/Applications/Discord Phoenix.app" "/Applications/Discord Development.app" "/Applications/Discord Canary.app" "$HOME/Applications/Discord Phoenix.app"; do
        if [[ -d "$candidate" && ! -d "$candidate/Contents/Frameworks/Electron Framework.framework" && ! -f "$candidate/Contents/Helpers/updater_bootstrap" ]]; then app=$candidate; break; fi
    done
fi
if [[ -z "$app" ]]; then
    root="$HOME/Library/Application Support/discordcanary"
    version=$(for build in "$root"/phoenix-[0-9]*.[0-9]*.[0-9]*; do
        [[ -d "$build" ]] || continue
        printf '%s\n' "${build##*/phoenix-}"
    done | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
    if [[ -n "$version" ]]; then
        for candidate in "$root/phoenix-$version"/*.app; do
            if [[ -d "$candidate" ]]; then app=$candidate; break; fi
        done
    fi
fi
if [[ ! -d "$app/Contents/MacOS" || -d "$app/Contents/Frameworks/Electron Framework.framework" || -f "$app/Contents/Helpers/updater_bootstrap" ]]; then
    echo "Set WAVEYCORD_DISCORD_APP to the native Discord Phoenix .app bundle (not Electron Discord)." >&2
    exit 1
fi
identifier=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")
case "$identifier" in
    com.discord.DesktopGpui|com.hnc.Discord*) ;;
    *) echo "The selected app is not a Discord Phoenix bundle." >&2; exit 1 ;;
esac
executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
if [[ "$executable" == */* || ! -x "$app/Contents/MacOS/$executable" ]]; then
    echo "Invalid Discord Phoenix bundle executable." >&2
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
env -u LD_PRELOAD WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" \
    DYLD_INSERT_LIBRARIES="$library" "$target" "$@"
