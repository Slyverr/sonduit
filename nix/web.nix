# The app's web screens, built to the single page the app embeds.
{ lib, stdenvNoCC, bun }:
let
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  # Fetching needs the network, which only a derivation with a known result has.
  nodeModules = stdenvNoCC.mkDerivation {
    pname = "sonduit-web-dependencies";
    inherit version;
    src = lib.fileset.toSource {
      root = ../apps/web;
      fileset = lib.fileset.unions [ ../apps/web/package.json ../apps/web/bun.lock ];
    };
    nativeBuildInputs = [ bun ];
    dontConfigure = true;
    # Every platform's native parts, so the hash below holds on all of them.
    buildPhase = ''
      HOME=$TMPDIR bun install --frozen-lockfile --ignore-scripts --no-progress --os='*' --cpu='*'
    '';
    installPhase = "cp -R node_modules $out";
    dontFixup = true;
    outputHashMode = "recursive";
    # Changes with bun.lock: build, and copy the hash Nix says it got.
    outputHash = "sha256-kWv2WRcaRMG7OpA6x4vnDb0jPD8DKUD2efG0Eh+9Z6s=";
  };
in
stdenvNoCC.mkDerivation {
  pname = "sonduit-web";
  inherit version;
  src = ../apps/web;
  nativeBuildInputs = [ bun ];
  dontConfigure = true;
  # Vite is run by Bun directly: its script asks for Node through /usr/bin/env, which is not there.
  buildPhase = ''
    cp -R ${nodeModules} node_modules
    chmod -R u+w node_modules
    HOME=$TMPDIR bun --bun node_modules/vite/bin/vite.js build
  '';
  installPhase = "cp -R dist $out";
}
