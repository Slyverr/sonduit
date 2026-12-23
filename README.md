# Sonduit

Use your phone as a microphone and speaker for your Linux desktop.

## Getting started

Sonduit runs on Linux with PipeWire, with an Android phone on the same network. Get it from the
[latest release](https://github.com/Slyverr/sonduit/releases/latest): the host for the computer, the
app for the phone and, if you want a window for it, the desktop app. With [Nix](https://nixos.org),
the computer's side installs from the flake instead.

### On the computer

The host, `sonduit-host-…-linux-x86_64.tar.gz`, needs glibc 2.39 or newer (Ubuntu 24.04, Debian 13
and later), PipeWire with its `pw-cli` and `pw-link` tools, and `ip`.
[playerctl](https://github.com/altdesktop/playerctl) lets phones see and control what is playing.

```sh
tar -xzf sonduit-host-*-linux-x86_64.tar.gz
./sonduit serve          # keep it running
./sonduit pair           # in another terminal: shows a PIN and your address
```

The phone reaches the computer on TCP port 8765 (pairing) and UDP port 8767 (audio), so allow both
through your firewall. To build the host yourself, see [CONTRIBUTING.md](CONTRIBUTING.md#setup).

### As a service, with Nix

`nix profile install github:Slyverr/sonduit` installs the host (`sonduit serve`, `sonduit pair`). The
flake also has modules that run it as a user service from login:

```nix
# flake input: sonduit.url = "github:Slyverr/sonduit";
imports = [ sonduit.nixosModules.default ];   # or sonduit.homeModules.default
services.sonduit = {
  enable = true;
  openFirewall = true;   # NixOS only
};
```

The other options, such as the port and a separate "Sonduit Speaker" output, are in
[nix/modules/options.nix](nix/modules/options.nix).

### The desktop app

A window and tray icon on the computer: pair phones, see what is connected, and set each device's
permissions and volume. It comes with the host and starts it, so it is all the computer needs; the
firewall ports above still have to be open. Quitting from the tray stops the host it started, and
Settings can start it at login.

On Debian or Ubuntu, install the release's `Sonduit_…_amd64.deb`. With Nix:

```sh
nix profile install github:Slyverr/sonduit#desktop
```

Set `SONDUIT_PORT` if your host does not use port 8765.

### On the phone

Download `sonduit-v….apk` from the release on your phone and open it; Android asks you to allow
installing from that source. The `-arm64` and `-armv7` files are smaller ones for one processor type
each. Later versions install over it. To build the app yourself, see
[CONTRIBUTING.md](CONTRIBUTING.md#setup).

Open the app, enter the computer's address and the PIN (or scan the desktop app's code with the
phone's camera), and connect. On the computer, choose "Sonduit Mic" as the microphone in the app
you want to talk to. A link stays up with the screen off or another app in front, behind a
notification with a Disconnect button.

- The Audio screen trades delay against steadiness, and switches how the phone makes way for calls
  and other apps.
- A phone can pair with several computers; each pairing is made the same way.
- The media card shows what the computer is playing and can pause or skip it, as far as the desktop
  app allows that phone.
- Settings can keep a notification that connects with one tap.

## Contributing

Contributions of all sizes are welcome, from a bug report or an idea to a pull request. Start with
[CONTRIBUTING.md](CONTRIBUTING.md). Changes per version are in [CHANGELOG.md](CHANGELOG.md).

## Support

Sonduit is free. If you find it useful, you can support it through
[GitHub Sponsors](https://github.com/sponsors/Slyverr) or Ko-fi.

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/Slyverr)

## License

[GNU GPL, version 3 or later](LICENSE).
