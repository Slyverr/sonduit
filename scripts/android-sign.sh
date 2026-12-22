# Signing an APK, shared by the Android scripts. Source it after setting `tools`, `keystore` and
# `alias` and exporting SONDUIT_KEYSTORE_PASSWORD.

# Uses Android's debug key, made if this computer has none yet.
use_debug_key() {
  keystore=$HOME/.android/debug.keystore
  alias=androiddebugkey
  export SONDUIT_KEYSTORE_PASSWORD=android
  if [ ! -f "$keystore" ]; then
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -keystore "$keystore" -storepass android -keypass android \
      -alias "$alias" -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug"
  fi
}

sign() { # <unsigned apk> <output>
  local aligned
  aligned=$(mktemp --suffix=.apk)
  "$tools/zipalign" -f -p 4 "$1" "$aligned"
  "$tools/apksigner" sign --ks "$keystore" --ks-key-alias "$alias" \
    --ks-pass env:SONDUIT_KEYSTORE_PASSWORD --key-pass env:SONDUIT_KEYSTORE_PASSWORD \
    --v4-signing-enabled false --out "$2" "$aligned"
  rm -f "$aligned"
}
