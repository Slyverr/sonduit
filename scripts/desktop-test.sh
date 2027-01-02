#!/usr/bin/env bash
# Builds the desktop app and its host as they are now and starts them as "Sonduit Next", beside the
# installed app. Run it again after a change: it replaces the copy it started before
# (CONTRIBUTING.md).
#
# It needs what building the app and the host needs (Rust, bun, the Tauri CLI, WebKitGTK, PipeWire).
# `nix develop .#desktop` has all of it; any other distribution's packages do as well.
set -euo pipefail
cd "$(dirname "$0")/.."

export SONDUIT_VARIANT=Next
# Its logo and version, for the web build that the app build runs.
. scripts/next-version.sh
# The host handles audio, so it is optimized, but built quickly: releases are not built this way.
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=true
# Linking all of the app's debug information takes longer than everything else.
export CARGO_PROFILE_DEV_DEBUG=0

cargo build --release --bin sonduit
(cd apps/shell && cargo tauri build --debug --no-bundle --config '{"identifier":"dev.sonduit.app.next"}')

# The copy started before, and the host it started.
out="$PWD/apps/shell/target/debug"
pkill -f "^$out/sonduit" || true
for _ in {1..50}; do
  pgrep -f "^$out/sonduit" >/dev/null || break
  sleep 0.1
done

port=${SONDUIT_PORT:-8775}
if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
  echo "error: another host is running on port $port, so this one would not be tested: stop it first" >&2
  exit 1
fi

# The app starts the host next to it.
cp --remove-destination target/release/sonduit "$out/sonduit"
exec "$out/sonduit-app"
