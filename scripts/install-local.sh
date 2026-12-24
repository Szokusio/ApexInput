#!/usr/bin/env bash
# Install an already tested release for the current desktop user.
set -euo pipefail
cd "$(dirname "$0")/.."
name=apexinput
bin="$HOME/.local/bin/$name"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/swcc.desktop"
cargo build --release --locked
case "$bin" in *['"$%\`']*|*$'\n'*|*$'\r'*) echo 'Unsupported Exec path' >&2; exit 1;; esac
mkdir -p "$apps" "$(dirname "$bin")"
work=$(mktemp -d "$apps/.swcc-XXXXXX")
binary=$(mktemp "$bin.XXXXXX")
trap 'rm -f "$binary" "$work/swcc.desktop" "$work/start.desktop"; rmdir "$work"' EXIT
install -m755 "target/release/$name" "$binary"
"$binary" --version
cp packaging/swcc.desktop "$work/swcc.desktop"
desktop-file-edit --set-key=Exec --set-value="\"$bin\" --show" "$work/swcc.desktop"
desktop-file-validate "$work/swcc.desktop"
if [[ -e "$apps/swcc.desktop" ]] && ! grep -Fxq 'X-SWCC=true' "$apps/swcc.desktop"; then
    echo "$apps/swcc.desktop already exists" >&2
    exit 1
fi
install -Dm644 packaging/swcc.svg "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/swcc.svg"
mv -fT "$binary" "$bin"
mv -fT "$work/swcc.desktop" "$apps/swcc.desktop"
# Preserve the user's enabled/disabled state and unrelated autostart entries.
if [[ -f "$autostart" && ! -L "$autostart" ]] && grep -Fxq 'X-SWCC=true' "$autostart"; then
    cp -p "$autostart" "$work/start.desktop"
    desktop-file-edit --set-key=Exec --set-value="\"$bin\"" "$work/start.desktop"
    desktop-file-validate "$work/start.desktop"
    mv -fT "$work/start.desktop" "$autostart"
fi
