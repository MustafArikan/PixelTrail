#!/usr/bin/env bash
# Builds the Windows installer into target/packages. Runs in Git Bash.
set -euo pipefail
cd "$(dirname "$0")/.."
(cd apps/desktop && npm ci)
python scripts/third-party-licenses.py
(cd apps/desktop && npx tauri build --bundles nsis --config src-tauri/windows-package.json -- --locked)
mkdir -p target/packages
cp target/release/bundle/nsis/PixelTrail_*_x64-setup.exe target/packages/pixeltrail-windows-x64-setup.exe
ls -l target/packages
