{ ... }: {
  perSystem = { pkgs, ... }: {
    packages.default = pkgs.rustPlatform.buildRustPackage {
      pname = "sonduit";
      # Single source of truth: the workspace version.
      version = (pkgs.lib.importTOML ../Cargo.toml).workspace.package.version;
      src = ../.;
      cargoLock.lockFile = ../Cargo.lock;
      nativeBuildInputs = with pkgs; [ pkg-config rustPlatform.bindgenHook makeWrapper ];
      buildInputs = [ pkgs.pipewire ];
      # The host creates its devices with pw-cli and pw-link, and lists its addresses with ip.
      postInstall = ''
        wrapProgram $out/bin/sonduit --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.pipewire pkgs.iproute2 ]}
      '';
      meta = {
        license = pkgs.lib.licenses.gpl3Plus;
        mainProgram = "sonduit";
      };
    };
  };
}
