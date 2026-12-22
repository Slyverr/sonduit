{ ... }: {
  perSystem = { pkgs, ... }: {
    packages.default = pkgs.rustPlatform.buildRustPackage {
      pname = "sonduit";
      # Single source of truth: the workspace version.
      version = (pkgs.lib.importTOML ../Cargo.toml).workspace.package.version;
      src = ../.;
      cargoLock.lockFile = ../Cargo.lock;
      meta = {
        license = pkgs.lib.licenses.gpl3Plus;
        mainProgram = "sonduit";
      };
    };
  };
}
