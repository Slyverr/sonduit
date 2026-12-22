{ config, lib, pkgs, ... }:
let
  shared = import ./options.nix { inherit lib pkgs; };
  cfg = config.services.sonduit;
in
{
  options.services.sonduit = shared.options // {
    openFirewall = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Open the TCP port and the UDP audio port (port + 2).";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = config.services.pipewire.enable;
        message = "services.sonduit needs PipeWire: set services.pipewire.enable = true.";
      }
    ];

    environment.systemPackages = [ cfg.package ];

    systemd.user.services.sonduit = {
      inherit (shared) description after;
      requires = [ "pipewire.service" ];
      partOf = [ "pipewire.service" ];
      wantedBy = lib.optional cfg.autoStart "default.target";
      # Not for root or system accounts.
      unitConfig.ConditionUser = "!@system";
      serviceConfig = {
        ExecStart = shared.execStart cfg;
        Restart = "on-failure";
        RestartSec = 2;
      };
    };

    networking.firewall = lib.mkIf cfg.openFirewall {
      allowedTCPPorts = [ cfg.port ];
      allowedUDPPorts = [ (shared.udpPort cfg) ];
    };
  };
}
