#!/usr/bin/env bash
# Run after apps/web/bun.lock changes: puts the new hash of the web dependencies in nix/web.nix.
set -euo pipefail
cd "$(dirname "$0")/.."

file=nix/web.nix
fake=sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
old=$(sed -n 's/.*outputHash = "\(.*\)";/\1/p' "$file")
# A known hash would be taken from the store without fetching again, so ask with a wrong one.
sed -i "s#outputHash = \".*\";#outputHash = \"$fake\";#" "$file"
new=$(nix build --no-link .#desktop 2>&1 | sed -n 's/.*got: *\(sha256-[^ ]*\).*/\1/p' | head -n1 || true)
sed -i "s#$fake#${new:-$old}#" "$file"

if [[ -z $new ]]; then
  echo "Nix reported no hash, so $file is unchanged." >&2
  exit 1
fi
echo "$file: $new"
