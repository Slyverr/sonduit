#!/usr/bin/env bash
# Builds what a release has for Windows, into dist/: the installer, which is the desktop app with the
# host it starts, and the host alone. Run it from the Windows development shell: nix develop .#windows -c scripts/windows-release.sh
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/shell/Cargo.toml | head -1)

# Those of earlier versions would be taken along.
rm -rf dist/*-setup.exe dist/*-windows-x86_64.zip apps/shell/target/"$CARGO_BUILD_TARGET"/release/bundle/nsis
cargo build --release -p sonduit
(cd apps/shell && cargo tauri build --target "$CARGO_BUILD_TARGET" --bundles nsis)

mkdir -p dist
cp apps/shell/target/"$CARGO_BUILD_TARGET"/release/bundle/nsis/*-setup.exe dist/
host=dist/sonduit-host-v$version-windows-x86_64.zip
zip -qr "$host" LICENSE README.md docs
zip -qj "$host" target/"$CARGO_BUILD_TARGET"/release/sonduit.exe
ls -l dist/*-setup.exe "$host"
