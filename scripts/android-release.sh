#!/usr/bin/env bash
# Builds the release APKs into dist/: one per processor type and one for all of them.
#
# Run inside `nix develop .#android`. Signing uses your own key when these are set, and otherwise
# Android's debug key, which is only good for trying a build on your own phone:
#   SONDUIT_KEYSTORE           path to the keystore
#   SONDUIT_KEYSTORE_PASSWORD  its password (the key's alias is "sonduit")
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/shell/Cargo.toml | head -1)
tools="$ANDROID_HOME/build-tools/36.0.0"
apks=apps/shell/gen/android/app/build/outputs/apk

. scripts/android-sign.sh
if [ -n "${SONDUIT_KEYSTORE:-}" ]; then
  keystore=$SONDUIT_KEYSTORE
  alias=sonduit
  export SONDUIT_KEYSTORE_PASSWORD
else
  echo "warning: signing with the Android debug key; do not publish these APKs" >&2
  use_debug_key
fi

(cd apps/web && bun install --frozen-lockfile && bun run build)
mkdir -p dist
(cd apps/shell && cargo tauri android build --apk --target aarch64 armv7 --split-per-abi)
sign "$apks/arm64/release/app-arm64-release-unsigned.apk" "dist/sonduit-v$version-arm64.apk"
sign "$apks/arm/release/app-arm-release-unsigned.apk" "dist/sonduit-v$version-armv7.apk"
(cd apps/shell && cargo tauri android build --apk --target aarch64 armv7)
sign "$apks/universal/release/app-universal-release-unsigned.apk" "dist/sonduit-v$version.apk"
# Phones and app stores tell releases apart by the version inside the APK, not by its name.
for apk in dist/sonduit-v"$version"*.apk; do
  if [[ $("$tools/aapt2" dump badging "$apk") != *"versionName='$version'"* ]]; then
    echo "error: $apk does not say it is version $version" >&2
    exit 1
  fi
done
ls -l dist/sonduit-v"$version"*.apk
