{ ... }: {
  perSystem = { pkgs, ... }: {
    packages.default = pkgs.rustPlatform.buildRustPackage {
      pname = "sonduit";
      # Single source of truth: the crate version.
      version = (pkgs.lib.importTOML ../apps/host/Cargo.toml).package.version;
      src = ../.;
      cargoLock.lockFile = ../Cargo.lock;
      meta = {
        license = pkgs.lib.licenses.gpl3Plus;
        mainProgram = "sonduit";
      };
    };
  };
}
