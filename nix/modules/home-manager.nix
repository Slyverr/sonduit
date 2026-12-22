{ config, lib, pkgs, ... }:
let
  shared = import ./options.nix { inherit lib pkgs; };
  cfg = config.services.sonduit;
in
{
  options.services.sonduit = shared.options;

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];

    systemd.user.services.sonduit = {
      Unit = {
        Description = shared.description;
        After = shared.after;
        Requires = [ "pipewire.service" ];
        PartOf = [ "pipewire.service" ];
      };
      Service = {
        ExecStart = shared.execStart cfg;
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install.WantedBy = lib.optional cfg.autoStart "default.target";
    };
  };
}
