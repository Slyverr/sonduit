<div align="center">

<img src="apps/web/src/assets/sonduit-logo.svg" width="120" alt="Sonduit logo">

# Sonduit

**Use your phone as a microphone and speaker for your Linux or Windows computer.**

[![Latest release](https://img.shields.io/github/v/release/Slyverr/sonduit)](https://github.com/Slyverr/sonduit/releases/latest)
[![CI](https://github.com/Slyverr/sonduit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Slyverr/sonduit/actions/workflows/ci.yml)
![Linux with PipeWire](https://img.shields.io/badge/Linux-PipeWire-36baf4?logo=linux&logoColor=white)

[Features](#features) •
[Install](#install) •
[Getting started](#getting-started) •
[Troubleshooting](docs/troubleshooting.md) •
[Contributing](#contributing)

</div>

Talk into your phone and any app on your computer can hear you. Play something on the computer and
listen to it on the phone. The two connect directly over your own network, with no account.

## Features

- **A microphone for every app.** Your phone shows up on the computer as *Sonduit Mic* (on Windows,
  as [VB-CABLE](docs/install.md#windows)'s *CABLE Output*).
- **Desktop sound on your phone.** Listen on its loudspeaker or your headphones.
- **Encrypted.** Audio and controls are encrypted between the phone and the computer.
- **Works in the background.** The link stays up with the screen off or another app in front.
- **Media controls.** See what the computer is playing, then pause or skip it from the phone.
- **Tuned to your network.** Choose the lowest delay, the smoothest sound, or a balance of both. The mic adds
  about 50 ms over Wi-Fi and 40 ms over USB (one computer and phone, as the app reports it).
- **You stay in charge.** Set what each phone may use, and how loud it is, from the desktop app.

## Install

You need a computer with Linux and PipeWire, or Windows 11 (experimental), and a phone with Android 7 or newer
(tested on Android 16).

### On the computer

**Debian 13, Ubuntu 24.04 or newer:** download the `.deb` from the
[latest release](https://github.com/Slyverr/sonduit/releases/latest), then run:

```sh
sudo apt install ./Sonduit_*_amd64.deb
```

**Nix:** install the desktop app, or [run Sonduit as a service](docs/nix.md) on NixOS and Home Manager:

```sh
nix profile add github:Slyverr/sonduit#desktop
```

**Windows 11 (experimental):** run `Sonduit_…_x64-setup.exe` from the
[latest release](https://github.com/Slyverr/sonduit/releases/latest). For the microphone, tick
**Install VB-CABLE** in the setup, a donationware driver by VB-Audio ([more](docs/install.md#windows)).
Sonduit has not been tried on many Windows computers yet: if something does not work, please
[open an issue](https://github.com/Slyverr/sonduit/issues/new/choose).

**Other distributions:** use the [AppImage](docs/install.md#appimage), the desktop app in one file.

**Without a window:** there is a command-line version for [Linux](docs/install.md#other-linux) and
[Windows](docs/install.md#without-the-desktop-app).

### On the phone

Download `sonduit-v….apk` from the [same release](https://github.com/Slyverr/sonduit/releases/latest)
and open it. Android will ask you to allow the installation. Most newer phones can use the smaller
`-arm64.apk` instead. To get updates straight from GitHub, add this repository to
[Obtainium](https://github.com/ImranR98/Obtainium).

## Getting started

1. **Connect both devices to the same network**, then open Sonduit on each.
2. **Pair them.** Choose **Pair a phone** on the computer and scan the code with the phone's camera,
   or type the address and PIN.
3. **Connect** from the phone.
4. **Pick the microphone.** Choose **Sonduit Mic** (on Windows, **CABLE Output**) in the app you want to
   talk to.

> [!TIP]
> If the phone gets no answer, your firewall may be blocking it.
> On Linux, [open TCP 8765 and UDP 8767](docs/install.md#firewall), then try again.

[Using Sonduit](docs/usage.md) explains the audio settings, permissions and commands.

## Contributing

Bug reports, ideas, translations and pull requests are welcome.
[CONTRIBUTING.md](CONTRIBUTING.md) covers building from source and how changes are made.

## Support

Sonduit is free. If you find it useful, you can support it through
[GitHub Sponsors](https://github.com/sponsors/Slyverr) or Ko-fi.

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/Slyverr)

## License

[GNU GPL, version 3 or later](LICENSE).
