# Sonduit

Use your phone as a microphone and speaker for your Linux desktop.

## Getting started

Sonduit runs on Linux with PipeWire, with an Android phone on the same network. There are no
prebuilt downloads yet: you build both parts from source.

### On the computer

Building takes a recent [Rust](https://rustup.rs) toolchain, `pkg-config`, libclang and PipeWire's
development headers, and [playerctl](https://github.com/altdesktop/playerctl) lets phones see and
control what is playing. If you use [Nix](https://nixos.org) with flakes, `nix develop` provides them.

```sh
cargo run --release -- serve          # keep it running
cargo run --release -- pair           # in another terminal: shows a PIN and your address
```

The phone reaches the computer on TCP port 8765 (pairing) and UDP port 8767 (audio), so allow both
through your firewall.

### As a service, with Nix

`nix profile install github:Slyverr/sonduit` installs the host on its own. The flake also has modules that run the host as a user service from login:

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
permissions and volume. It talks to the running host, so install and start that first.

```sh
nix profile install github:Slyverr/sonduit#desktop
```

Set `SONDUIT_PORT` if your host does not use port 8765.

### On the phone

The app is built with Nix and installed over USB, with USB debugging switched on:

```sh
nix develop .#android
cd apps/shell
cargo tauri android build --debug --apk --target aarch64
adb install gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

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
