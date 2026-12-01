#!/bin/sh
# Installs kioku-sync-server (Anki's sync server, same version as kioku) as a
# systemd user service on this machine. The first run creates a login and
# prints it; enter it in kioku under Settings > Sync.
# `./sync-server.sh --remove` stops and removes the service (login and the
# synced data stay).
set -eu
cd "$(dirname "$0")"

config="${XDG_CONFIG_HOME:-$HOME/.config}"
data="${XDG_DATA_HOME:-$HOME/.local/share}/kioku-sync"
bin="$HOME/.local/bin/kioku-sync-server"
envfile="$config/kioku/sync-server.env"
unit="$config/systemd/user/kioku-sync-server.service"
port=27710

if [ "${1:-}" = "--remove" ]; then
    systemctl --user disable --now kioku-sync-server.service 2>/dev/null || true
    rm -f "$bin" "$unit"
    systemctl --user daemon-reload
    echo "Sync server removed. The login ($envfile) and the data ($data) stay."
    exit 0
fi

cargo build --release -p kioku-core --bin kioku-sync-server
install -Dm755 target/release/kioku-sync-server "$bin"

if [ ! -f "$envfile" ]; then
    mkdir -p "$(dirname "$envfile")"
    password="$(head -c 18 /dev/urandom | base64 | tr '+/' 'xy')"
    (
        umask 077
        cat > "$envfile" <<ENV
# login for kioku: SYNC_USER1=<user>:<password>
SYNC_USER1=$(id -un):$password
SYNC_BASE=$data
# all interfaces; the firewall decides who gets in
SYNC_HOST=0.0.0.0
SYNC_PORT=$port
ENV
    )
fi

mkdir -p "$(dirname "$unit")"
cat > "$unit" <<UNIT
[Unit]
Description=kioku sync server
After=network-online.target

[Service]
EnvironmentFile=$envfile
ExecStart=$bin
Restart=on-failure
RestartSec=5
NoNewPrivileges=yes

[Install]
WantedBy=default.target
UNIT
systemctl --user daemon-reload
systemctl --user enable kioku-sync-server.service
systemctl --user restart kioku-sync-server.service

login="$(sed -n 's/^SYNC_USER1=//p' "$envfile")"
echo "The sync server runs on port $port."
echo "User:     ${login%%:*}"
echo "Password: ${login#*:}"
echo "In kioku enter \"localhost\" as the server on this machine, and this machine's name or address on the others."
