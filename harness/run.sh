#!/usr/bin/env bash
# Runs Discord with Waveycord where it can do no harm: offline, with an empty home, signed in
# to a server that is not Discord's, on a screen that nobody sees.
#   harness/run.sh DISCORD OUT [STEPS]
# DISCORD is an unpacked phoenix-… folder that `waveycord-mod prepare` was run on. OUT gets
# the logs and a picture, taken once STEPS are done: a script that may use what
# `inside.sh` has for clicking around. With SCALE=1.5 all is drawn that much larger.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) discord=$(realpath "$1") steps=()
if [ -n "${3:-}" ]; then steps=(--ro-bind "$(realpath "$3")" /steps.sh); fi
mkdir -p "$2/home" "$2/tls"; out=$(realpath "$2") node=$(dirname "$(dirname "$(realpath "$(command -v node)")")")

# Discord only talks to who can prove to be its server, so the box trusts a certificate of
# its own. It is made anew for each folder and is of no use outside of it.
if [ ! -f "$out/tls/srv.pem" ]; then (
  cd "$out/tls"; key=(-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes)
  openssl req -x509 "${key[@]}" -keyout ca.key -out ca.pem -days 30 -subj "/CN=Waveycord harness" -addext keyUsage=critical,keyCertSign
  openssl req "${key[@]}" -keyout srv.key -out srv.csr -subj "/CN=discord.com"
  printf 'subjectAltName=DNS:discord.com,DNS:*.discord.com,DNS:*.discord.gg,DNS:*.discordapp.com,DNS:*.discordapp.net,DNS:*.discord.media\nextendedKeyUsage=serverAuth\n' > names
  openssl x509 -req -in srv.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 30 -extfile names -out srv.pem
) 2> "$out/tls/log"; fi
printf '127.0.0.1 %s\n' localhost {,status.,canary.}discord.com {gateway,remote-auth-gateway}.discord.gg {cdn,updates}.discordapp.com {media,images-ext-1}.discordapp.net latency.discord.media > "$out/hosts"

exec timeout -k 5 90 bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --uid 0 --gid 0 --cap-add CAP_NET_BIND_SERVICE \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/bin /sbin --symlink usr/lib /lib --symlink usr/lib /lib64 \
  --ro-bind /etc /etc --ro-bind "$out/hosts" /etc/hosts --proc /proc --dev /dev --dev-bind-try /dev/dri /dev/dri \
  --ro-bind /sys /sys --tmpfs /tmp --tmpfs /run --dir /run/user/0 --chmod 0700 /run/user/0 --dir /tmp/.X11-unix \
  --bind "$out/home" /home/test --bind "$out" /out --ro-bind "$out/tls" /tls --ro-bind "$node" /node \
  --ro-bind "$discord" "/discord/$(basename "$discord")" --setenv DISCORD "/discord/$(basename "$discord")" --ro-bind "$here" /harness --ro-bind "$here/../target/release/libwaveycord_mod.so" /waveycord.so "${steps[@]}" \
  --setenv HOME /home/test --setenv XDG_RUNTIME_DIR /run/user/0 --setenv PATH /node/bin:/usr/bin --setenv LANG C.UTF-8 \
  --setenv OUT /out --setenv SECONDS_TO_RUN 4 --setenv SSL_CERT_FILE /tls/ca.pem \
  --setenv GPUI_X11_SCALE_FACTOR "${SCALE:-1}" \
  dbus-run-session bash /harness/inside.sh
