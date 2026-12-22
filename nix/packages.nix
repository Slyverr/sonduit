{ ... }: {
  perSystem = { pkgs, ... }: {
    packages.default = pkgs.callPackage ./package.nix { };
    packages.desktop = pkgs.callPackage ./desktop.nix { };
  };

  flake.overlays.default = final: _prev: {
    sonduit = final.callPackage ./package.nix { };
    sonduit-desktop = final.callPackage ./desktop.nix { };
  };
}
