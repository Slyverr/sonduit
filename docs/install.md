# Install

Sonduit needs Linux with PipeWire, and an Android phone on the same network.

## Debian and Ubuntu

Install `Sonduit_…_amd64.deb` from the [latest release](https://github.com/Slyverr/sonduit/releases/latest)
(Ubuntu 24.04, Debian 13 or newer):

```sh
sudo apt install ./Sonduit_*_amd64.deb
```

It holds the desktop app and the host it starts, and pulls in the PipeWire tools.
[playerctl](https://github.com/altdesktop/playerctl) lets the phone see and control what is playing.

## AppImage

For other x86_64 distributions, `Sonduit_…_amd64.AppImage` from the same release is the desktop
app with its host in one file. It uses the system's PipeWire, so it needs PipeWire with its `pw-cli`
and `pw-link` tools, `ip`, glibc 2.39 or newer, and optionally `playerctl`.

```sh
chmod +x Sonduit_*_amd64.AppImage
./Sonduit_*_amd64.AppImage
```

From 0.6.0 on it carries its update information, so tools such as
[AppManager](https://github.com/kem-a/AppManager) and
[AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate) can keep it up to date. They
use the `.zsync` file of the release; you do not need to download it.

## NixOS and Nix

See [nix.md](nix.md).

## Other Linux

`sonduit-host-…-linux-x86_64.tar.gz` is the host without a window. It needs glibc 2.39 or newer,
PipeWire with its `pw-cli` and `pw-link` tools, and `ip` to list the computer's addresses.

```sh
tar -xzf sonduit-host-*-linux-x86_64.tar.gz
./sonduit serve          # keep it running
./sonduit pair           # in another terminal: shows a PIN and your address
```

Release builds are for x86_64. On other processors use Nix, or [build it](../CONTRIBUTING.md#setup).

## The phone

Download `sonduit-v….apk` from the release on the phone and open it; Android asks you to allow
installing from that source. That file works on 64-bit and 32-bit ARM phones. The smaller `-arm64` file
is enough for most newer phones, and `-armv7` is for 32-bit ones.

[Obtainium](https://github.com/ImranR98/Obtainium) can install and update the app from the releases:
add `https://github.com/Slyverr/sonduit` in it.

## Updating

Settings has **Check for updates**. Install the new version over the old one: pairings are kept.

## Firewall

The phone reaches the computer on **TCP 8765** (pairing) and **UDP 8767** (audio). Sonduit does not
change your firewall, except through the [NixOS module](nix.md).

```sh
# ufw
sudo ufw allow 8765/tcp && sudo ufw allow 8767/udp
# firewalld
sudo firewall-cmd --permanent --add-port=8765/tcp --add-port=8767/udp && sudo firewall-cmd --reload
```
