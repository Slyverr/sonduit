# Sourced from the repository's root by the scripts that build a test app: how it looks and what it
# calls itself, so that it cannot be mistaken for a release.

export SONDUIT_LOGO=src/assets/sonduit-logo-next.svg
# The minor release after the last one.
export SONDUIT_VERSION="$(awk -F'"' '/"version":/ { split($4, v, "."); print v[1] "." v[2] + 1 ".0-next"; exit }' apps/web/package.json)"
