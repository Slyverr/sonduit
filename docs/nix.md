# Nix and NixOS

The flake builds for `x86_64-linux` and `aarch64-linux`.

## Try it or install it

```sh
nix run github:Slyverr/sonduit -- serve            # the host, once
nix profile add github:Slyverr/sonduit             # the host
nix profile add github:Slyverr/sonduit#desktop     # the desktop app, which includes a host to start
```

Older Nix calls `add` `install`. A bare address follows the `main` branch; add a release to stay on
it, for example `github:Slyverr/sonduit/v0.12.0`.

## Binary cache (Cachix)

Prebuilt `x86_64-linux` packages (`default` and `desktop`) are published to the `slyverr`
[Cachix](https://www.cachix.org/) cache so you do not have to compile from source. `aarch64-linux`
is not built in CI yet and still builds locally.

The flake declares the cache in `nixConfig`, so Nix asks whether to trust it (or pass
`--accept-flake-config` to accept it for one command). To enable it permanently:

With Cachix installed:

```sh
cachix use slyverr
```

Or in your NixOS configuration:

```nix
nix.settings = {
  extra-substituters = [ "https://slyverr.cachix.org" ];
  extra-trusted-public-keys = [
    "slyverr.cachix.org-1:tFIbzs6mljdFs+QMN42bKBnn2x+1sBH7Gh9+voJGRyc="
  ];
};
```

For maintainers: CI pushes to `slyverr` on pushes to `main` and `release/*` branches when the
`CACHIX_AUTH_TOKEN` secret is set in GitHub Actions.

## Run it as a service

```nix
# flake input
sonduit.url = "github:Slyverr/sonduit";
```

NixOS:

```nix
imports = [ inputs.sonduit.nixosModules.default ];
services.sonduit = {
  enable = true;
  openFirewall = true;
};
```

Home Manager (it cannot open the firewall, so do that in your system configuration):

```nix
imports = [ inputs.sonduit.homeModules.default ];
services.sonduit.enable = true;
```

NixOS needs `services.pipewire.enable = true`. The service runs for each user from login.

## Options

All under `services.sonduit`.

| Option | Default | Meaning |
|---|---|---|
| `enable` | `false` | Run the host as a systemd user service |
| `package` | this flake's `sonduit` | Package to run |
| `port` | `8765` | TCP port for pairing and control; audio uses UDP on this port + 2 |
| `virtualSpeaker` | `false` | A separate "Sonduit Speaker" output, sending only what is routed to it |
| `allowedHosts` | `[ ]` | Extra public names the computer is reached by, such as a VPN name |
| `extraArgs` | `[ ]` | More arguments for `sonduit serve`, such as `[ "--name" "Living room PC" ]` |
| `autoStart` | `true` | Start at login; if off, `systemctl --user start sonduit` |
| `openFirewall` | `false` | NixOS only: open the TCP and UDP ports |

## The desktop app with the service

The modules install the host only. Add the desktop app to see and change things in a window; it uses
the running service. Turn on either the service or the app's "Start at login", not both.

```nix
environment.systemPackages = [ inputs.sonduit.packages.${pkgs.system}.desktop ];
```

The flake also has `overlays.default`, adding `pkgs.sonduit` and `pkgs.sonduit-desktop`.

## Logs

```sh
systemctl --user status sonduit
journalctl --user -u sonduit -f
```
