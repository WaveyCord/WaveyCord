#!/bin/bash
# Tries WaveyCord inside a copy of Discord that is only there for this, with a profile of its
# own, and writes down what came of it. The Discord that is installed is not looked at.
set -euo pipefail
version=2.0.102247
sha256=d507dc1a04f983ffe71fa42a3ad39d8a7b6bfbd8ea37a684919afc50addbdc5f
address=https://canary.dl2.discordapp.net/distro/phoenix/canary/osx/x64/$version/full.distro
here=$(cd "$(dirname "$0")" && pwd)
report=$PWD/waveycord-report.txt
tool=$here/waveycord-mod library=$here/libwaveycord_mod.dylib
if [[ ! -x $tool ]]; then
    tool=$here/../target/release/waveycord-mod library=$here/../target/release/libwaveycord_mod.dylib
fi
if [[ $(uname) != Darwin ]]; then
    echo "This is for Macs." >&2
    exit 1
fi
if [[ $(uname -m) == arm64 ]] && ! /usr/bin/arch -x86_64 /usr/bin/true 2>/dev/null; then
    echo "This Mac needs Rosetta first. Install it with: softwareupdate --install-rosetta" >&2
    exit 1
fi

box=$(mktemp -d "${TMPDIR:-/tmp}/waveycord-test.XXXXXX")
running=
clean() {
    if [[ -n $running ]]; then
        kill "$running" 2>/dev/null || true
        wait "$running" 2>/dev/null || true
    fi
    rm -rf -- "$box"
}
trap clean EXIT

echo "1/4 Downloading Discord $version from Discord (358 MB)…"
curl -f --progress-bar -o "$box/distro" "$address"
echo "$sha256  $box/distro" | shasum -a 256 -c - > /dev/null
echo "2/4 Unpacking it…"
"$tool" unbrotli < "$box/distro" | tar -x -C "$box"
rm "$box/distro"
app="$box/files/Discord Canary.app"
target="$app/Contents/MacOS/Discord Canary"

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
codesign --force --sign - "$box/libwaveycord_mod.dylib" 2> "$box/sign.log"
codesign --force --deep --sign - --options runtime --entitlements "$box/entitlements.plist" "$app" 2>> "$box/sign.log"

echo "4/4 Running it for 20 seconds. A window may open; there is no need to sign in."
mkdir -p "$box/home/Library"
{
    echo "WaveyCord $(cat "$here/BUILD" 2>/dev/null || echo "from source") on Discord $version"
    echo "macOS $(sw_vers -productVersion), $(uname -m), $(sysctl -n machdep.cpu.brand_string)"
} > "$report"
started=$SECONDS
env HOME="$box/home" CFFIXED_USER_HOME="$box/home" LIBDISCORD_DATA_DIR="$box/home/data" \
    WAVEYCORD_ENABLE=1 WAVEYCORD_TARGET="$target" WAVEYCORD_SELF_TEST="$report" \
    DYLD_INSERT_LIBRARIES="$box/libwaveycord_mod.dylib" \
    "$target" --multi-instance --no-tray --secrets file > "$box/discord.log" 2>&1 &
running=$!
while kill -0 "$running" 2>/dev/null && ((SECONDS - started < 75)); do sleep 1; done
if kill -0 "$running" 2>/dev/null; then
    echo "FAIL it had to be stopped after 75 seconds" >> "$report"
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
echo
cat "$report"
echo
echo "Everything else is deleted again. Please send waveycord-report.txt back."
! grep -q "^FAIL" "$report"
