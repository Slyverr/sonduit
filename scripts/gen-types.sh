#!/usr/bin/env bash
# Regenerates apps/web/src/lib/generated/*.ts from the Rust API types via ts-rs.
# Android-only shell DTOs (Status, Computers, LinkView) live in apps/web/src/lib/shell.ts
# because apps/shell/src/phone is gated behind cfg(target_os = "android").
set -euo pipefail
cd "$(dirname "$0")/.."

export TS_RS_EXPORT_DIR="$PWD/apps/web/src/lib/generated"
export TS_RS_IMPORT_EXTENSION="ts"

rm -rf "$TS_RS_EXPORT_DIR"
mkdir -p "$TS_RS_EXPORT_DIR"

nix develop -c cargo test --lib -p sonduit-link -p sonduit --features ts export_bindings_
