#!/usr/bin/env bash
# Installs the extension for the current user. GNOME on Wayland loads it at the next login.
set -euo pipefail
source_dir="$(dirname "$(realpath "$0")")/../apps/gnome-extension"
bundle_dir="$(mktemp -d)"
trap 'rm -r "$bundle_dir"' EXIT
gnome-extensions pack --force --extra-source panel.js --extra-source icons --out-dir "$bundle_dir" "$source_dir"
gnome-extensions install --force "$bundle_dir"/*.zip
# The top bar menu starts the app from here. An installed package does not need this.
app="$source_dir/../../target/release/pixeltrail-desktop"
if [ -x "$app" ]; then
    mkdir -p "$HOME/.local/bin"
    ln -sf "$(realpath "$app")" "$HOME/.local/bin/pixeltrail-desktop"
fi
echo "Installed. Log out and back in, then run:"
echo "  gnome-extensions enable pixeltrail@mustafarikan.dev"
