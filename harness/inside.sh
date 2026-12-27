# What runs in the box: the server, the screen, then Discord.
node /harness/server.js > /out/server.log 2>&1 &
kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket box > /out/screen.log 2>&1 &
until [ -S /run/user/0/box ]; do sleep 0.1; done
# X11, as that is what `xdotool` and `import` know.
WAYLAND_DISPLAY=box Xwayland :5 -geometry 1280x800 -ac >> /out/screen.log 2>&1 &
until [ -S /tmp/.X11-unix/X5 ]; do sleep 0.1; done
export DISPLAY=:5
WAVEYCORD_ENABLE=1 LD_PRELOAD=/waveycord.so /discord/bin/discord-phoenix --multi-instance --no-tray --secrets file --size 1280x800 > /out/discord.log 2>&1 &
discord=$!
# Finding what to change takes Waveycord a while, more so with several boxes at once.
for _ in $(seq 400); do grep -qs "^GATEWAY < 2" /out/requests.log && break; sleep 0.1; done
sleep "$SECONDS_TO_RUN"
import -window root /out/end.png
if kill -0 $discord; then echo running; else echo "Discord is gone"; fi > /out/state 2>&1
