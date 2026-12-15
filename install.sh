#!/usr/bin/env bash
set -euo pipefail

echo "Building Dynamic Island Mint (release)..."
cargo build --release

mkdir -p "$HOME/.local/bin" "$HOME/.config/autostart"
cp target/release/liquid-island "$HOME/.local/bin/liquid-island"
chmod +x "$HOME/.local/bin/liquid-island"

cat > "$HOME/.config/autostart/liquid-island.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Dynamic Island Mint
Comment=Lightweight Liquid Glass Dynamic Island for Linux Mint
Exec=$HOME/.local/bin/liquid-island
Icon=audio-x-generic
Terminal=false
Categories=Utility;
StartupNotify=false
X-GNOME-Autostart-enabled=true
X-GNOME-Autostart-Delay=2
EOF

echo "Installed to $HOME/.local/bin/liquid-island and enabled autostart!"
echo "You can run it now with: nohup $HOME/.local/bin/liquid-island >/dev/null 2>&1 &"
