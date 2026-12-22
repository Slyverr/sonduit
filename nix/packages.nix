{ ... }: {
  perSystem = { pkgs, ... }: {
    packages.default = pkgs.callPackage ./package.nix { };
  };

  flake.overlays.default = final: _prev: {
    sonduit = final.callPackage ./package.nix { };
  };
}
