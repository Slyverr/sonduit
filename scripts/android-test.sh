#!/usr/bin/env bash
# Builds the test app and installs it on the phone plugged in. It sits next to the released app as
# "Sonduit Next", signed with the debug key, and has what trying it needs (CONTRIBUTING.md).
#
# Run inside `nix develop .#android`.
set -euo pipefail
cd "$(dirname "$0")/.."

tools="$ANDROID_HOME/build-tools/36.0.0"
. scripts/android-sign.sh
use_debug_key

# Only for the phone's own processor, to keep the build short.
processor=$(adb shell getprop ro.product.cpu.abi | tr -d '\r')
case $processor in
  arm64-v8a) target=aarch64 flavour=arm64 ;;
  armeabi-v7a) target=armv7 flavour=arm ;;
  x86_64) target=x86_64 flavour=x86_64 ;;
  x86) target=i686 flavour=x86 ;;
  *)
    echo "error: no build for a phone with a '$processor' processor" >&2
    exit 1
    ;;
esac

# Its logo, also for the web build that the app build runs.
export SONDUIT_LOGO=src/assets/sonduit-logo-next.svg
# What it calls itself: the minor release after the last one.
export SONDUIT_VERSION="$(awk -F'"' '/"version":/ { split($4, v, "."); print v[1] "." v[2] + 1 ".0-next"; exit }' apps/web/package.json)"
# A quick build over the smallest, fastest one: a test is built again and again. Releases are not
# built this way.
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=true

(cd apps/web && bun install --frozen-lockfile && bun run build)
(cd apps/shell && SONDUIT_TEST=1 cargo tauri android build --apk --target "$target" --split-per-abi --features testing)
mkdir -p dist
sign "apps/shell/gen/android/app/build/outputs/apk/$flavour/release/app-$flavour-release-unsigned.apk" dist/sonduit-test.apk
adb install -r dist/sonduit-test.apk
