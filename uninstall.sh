#!/usr/bin/env bash
set -euo pipefail
data=${XDG_DATA_HOME:-$HOME/.local/share}
config=${XDG_CONFIG_HOME:-$HOME/.config}
bin="$HOME/.local/bin/apexinput"
for entry in "$data/applications/swcc.desktop" "$config/autostart/swcc.desktop"; do
    if [[ -f "$entry" && ! -L "$entry" ]] && grep -Fxq 'X-SWCC=true' "$entry" && grep -Fq "Exec=\"$bin\"" "$entry"; then
        rm -- "$entry"
    fi
done
rm -f -- "$bin" "$data/icons/hicolor/scalable/apps/swcc.svg"
printf '%s\n' 'SWCC: zachowano profile i kopie zapasowe.'
