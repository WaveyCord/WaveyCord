# What runs in the box: the server, the screen, then Discord.
node /harness/server.js > /out/server.log 2>&1 &
kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket box > /out/screen.log 2>&1 &
until [ -S /run/user/0/box ]; do sleep 0.1; done
# X11, as that is what `xdotool` and `import` know.
WAYLAND_DISPLAY=box Xwayland :5 -geometry 1280x800 -ac >> /out/screen.log 2>&1 &
until [ -S /tmp/.X11-unix/X5 ]; do sleep 0.1; done
export DISPLAY=:5
WAVEYCORD_ENABLE=1 LD_PRELOAD=/waveycord.so "$DISCORD/bin/discord-phoenix" --multi-instance --no-tray --secrets file --size 1280x800 > /out/discord.log 2>&1 &
discord=$!
# Finding what to change takes Waveycord a while, more so with several boxes at once.
for _ in $(seq 400); do grep -qs "^GATEWAY < 2" /out/requests.log && break; sleep 0.1; done
sleep "$SECONDS_TO_RUN"

# For the steps of a test, in pixels of the picture.
shot() { import -window root "/out/$1.png"; }
move() { xdotool mousemove "$1" "$2"; sleep 0.4; }
click() { move "$1" "$2"; xdotool click "${3:-1}"; sleep "${4:-0.6}"; }
# `scroll X Y STEPS`, up if there are fewer than none.
scroll() {
    local button=5 steps=$3
    if [ "$steps" -lt 0 ]; then button=4 steps=$((-steps)); fi
    move "$1" "$2"; xdotool click --repeat "$steps" --delay 30 "$button"; sleep 0.8
}
key() { xdotool key "$1"; sleep 0.5; }
# Has the server tell of an event: `event MESSAGE_DELETE '{"id":"1",…}'`.
event() { curl -s --cacert /tls/ca.pem -d "[\"$1\",$2]" https://discord.com/api/v9/harness > /dev/null; sleep 0.5; }
world() { curl -s --cacert /tls/ca.pem https://discord.com/api/v9/harness/world; }
if [ -f /steps.sh ]; then . /steps.sh; fi
shot end
if kill -0 $discord; then echo running; else echo "Discord is gone"; fi > /out/state 2>&1
