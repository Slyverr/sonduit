{ inputs, self, ... }: {
  flake.nixosModules.default = ./modules/nixos.nix;
  flake.homeModules.default = ./modules/home-manager.nix;

  # Building the service's unit file catches a module that no longer evaluates.
  perSystem = { system, ... }: {
    checks.nixos-module = (inputs.nixpkgs.lib.nixosSystem {
      inherit system;
      modules = [
        self.nixosModules.default
        {
          services.pipewire.enable = true;
          services.sonduit = { enable = true; openFirewall = true; };
          boot.isContainer = true;
          system.stateVersion = "26.05";
        }
      ];
    }).config.systemd.user.units."sonduit.service".unit;
  };
}
