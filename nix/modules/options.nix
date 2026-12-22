# Options and command line shared by the NixOS and Home Manager modules.
{ lib, pkgs }:
let
  inherit (lib) mkOption mkEnableOption types;
  # ExecStart expands % and $, so both are doubled.
  quote = arg: builtins.toJSON (lib.replaceStrings [ "%" "$" ] [ "%%" "$$" ] arg);
in
{
  options = {
    enable = mkEnableOption "the Sonduit host as a systemd user service";

    package = mkOption {
      type = types.package;
      default = pkgs.sonduit or (pkgs.callPackage ../package.nix { });
      defaultText = lib.literalExpression "sonduit from this flake, built with your nixpkgs";
      description = "Sonduit package to run.";
    };

    port = mkOption {
      # The audio port, two above, must exist too.
      type = types.ints.between 1 65533;
      default = 8765;
      description = "TCP port for pairing and control. Audio uses UDP on this port + 2.";
    };

    virtualSpeaker = mkOption {
      type = types.bool;
      default = false;
      description = ''
        Create a separate "Sonduit Speaker" output and send only what is routed to it,
        instead of mirroring the default desktop output.
      '';
    };

    allowedHosts = mkOption {
      type = types.listOf types.str;
      default = [ ];
      example = [ "desk.tail1234.ts.net" ];
      description = ''
        Extra public host names the computer may be reached by. IP addresses and local names
        are always accepted.
      '';
    };

    extraArgs = mkOption {
      type = types.listOf types.str;
      default = [ ];
      example = [ "--name" "Living room PC" ];
      description = "Extra arguments for `sonduit serve` (see `sonduit serve --help`).";
    };

    autoStart = mkOption {
      type = types.bool;
      default = true;
      description = "Start at login. If false, run `systemctl --user start sonduit`.";
    };
  };

  udpPort = cfg: cfg.port + 2;

  execStart = cfg: lib.concatMapStringsSep " " quote (
    [ (lib.getExe cfg.package) "serve" "--port" (toString cfg.port) ]
    ++ lib.optional cfg.virtualSpeaker "--virtual-speaker"
    ++ lib.concatMap (name: [ "--allow-host" name ]) cfg.allowedHosts
    ++ cfg.extraArgs
  );

  description = "Sonduit host";
  # PartOf: a PipeWire restart drops the virtual devices, so restart with it.
  after = [ "pipewire.service" "wireplumber.service" ];
}
