{
  description = "Sonduit - Use your phone as a microphone and speaker for your Linux desktop";

  nixConfig = {
    extra-substituters = [ "https://slyverr.cachix.org" ];
    extra-trusted-public-keys = [
      "slyverr.cachix.org-1:tFIbzs6mljdFs+QMN42bKBnn2x+1sBH7Gh9+voJGRyc="
    ];
  };

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
  };

  outputs = inputs@{ flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" "aarch64-linux" ];
      imports = [
        ./nix/shells.nix
        ./nix/packages.nix
        ./nix/modules.nix
      ];
    };
}
