#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
name=apexinput
version=$(target/release/"$name" --version | awk '{print $NF}')
dir=$(mktemp -d "$PWD/target/swcc.XXXXXX")
trap 'rm -rf -- "$dir"' EXIT
chmod 755 "$dir"
install -Dm755 "target/release/$name" "$dir/usr/bin/$name"
cp packaging/swcc.{desktop,png} "$dir/"
ln -s "usr/bin/$name" "$dir/AppRun"
args=()
if [[ -n ${APPIMAGE_RUNTIME:-} ]]; then args+=(--runtime-file "$APPIMAGE_RUNTIME"); fi
ARCH=x86_64 VERSION="$version" "${APPIMAGETOOL:-appimagetool}" "${args[@]}" "$dir" "target/$name-$version-x86_64.AppImage"
