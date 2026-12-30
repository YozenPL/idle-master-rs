#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release
dest="$HOME/.local/share/idle-master-rs"
cfg="$HOME/.config/idle-master-rs"
mkdir -p "$dest" "$cfg" "$HOME/.local/bin"
install -m755 target/release/idle-master-rs "$dest/"
so=$(find target/release/build -path '*steamworks-sys*' -name libsteam_api.so | head -n1)
install -m644 "$so" "$dest/"
ln -sf "$dest/idle-master-rs" "$HOME/.local/bin/idle-master-rs"
install -m755 uninstall.sh "$HOME/.local/bin/idle-master-rs-uninstall"
apps="$HOME/.local/share/applications"
mkdir -p "$apps"
printf '[Desktop Entry]\nType=Application\nName=Idle Master RS\nExec="%s"\nIcon=applications-games\nCategories=Game;\n' "$dest/idle-master-rs" > "$apps/idle-master-rs.desktop"
[ -e "$cfg/config.toml" ] || install -m600 config.example.toml "$cfg/config.toml"
echo "Gotowe. Uzupełnij $cfg/config.toml"
