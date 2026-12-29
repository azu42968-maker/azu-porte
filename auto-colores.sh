#!/bin/sh
# Uso: ./auto-colores.sh /ruta/a/azu [carpeta de Brawlhalla]
set -e
APP=$(realpath "$1")
GAME=${2:-$HOME/.local/share/Steam/steamapps/common/Brawlhalla}
U=$HOME/.config/systemd/user
mkdir -p "$U"
printf '[Service]\nType=oneshot\nExecStartPre=/bin/sleep 5\nExecStart="%s" --update\n' "$APP" > "$U/azu-colores.service"
printf '[Path]\nPathChanged=%s/UI_MainMenu.swf\n\n[Install]\nWantedBy=default.target\n' "$GAME" > "$U/azu-colores.path"
systemctl --user daemon-reload
systemctl --user enable --now azu-colores.path
