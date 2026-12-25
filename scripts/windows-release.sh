#!/usr/bin/env bash
# Builds the Windows installer: the desktop app with the host it starts. Run it from the Windows
# development shell: nix develop .#windows -c scripts/windows-release.sh
set -euo pipefail
cd "$(dirname "$0")/.."

# Installers of earlier versions would be taken along.
rm -rf dist/*-setup.exe apps/shell/target/"$CARGO_BUILD_TARGET"/release/bundle/nsis
cargo build --release -p sonduit
(cd apps/shell && cargo tauri build --target "$CARGO_BUILD_TARGET" --bundles nsis)

mkdir -p dist
cp apps/shell/target/"$CARGO_BUILD_TARGET"/release/bundle/nsis/*-setup.exe dist/
ls -l dist/*-setup.exe
