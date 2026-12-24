# The host: `sonduit serve` and the commands that talk to it.
{ lib, rustPlatform, makeWrapper, pkg-config, pipewire, iproute2, playerctl }:
rustPlatform.buildRustPackage {
  pname = "sonduit";
  # Single source of truth: the workspace version.
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  src = ../.;
  cargoLock.lockFile = ../Cargo.lock;
  nativeBuildInputs = [ makeWrapper pkg-config rustPlatform.bindgenHook ];
  buildInputs = [ pipewire ];
  # CI runs the tests; here they would compile the whole tree a second time.
  doCheck = false;
  # The host creates its devices with pw-cli and pw-link, lists its addresses with ip and drives
  # media players with playerctl.
  postInstall = ''
    wrapProgram $out/bin/sonduit --prefix PATH : ${lib.makeBinPath [ pipewire iproute2 playerctl ]}
  '';
  meta = {
    description = "Use your phone as a microphone and speaker for your Linux desktop";
    license = lib.licenses.gpl3Plus;
    mainProgram = "sonduit";
    platforms = lib.platforms.linux;
  };
}
