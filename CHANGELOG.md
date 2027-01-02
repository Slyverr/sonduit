# Changelog

All notable changes to this project are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). How to add entries and cut releases is described in
[docs/releasing.md](docs/releasing.md).

## [Unreleased]

## [0.13.0] - 2027-01-02

### Added

- **Follow system mute** in the desktop **Settings** on Linux: phones go silent while the computer's output is muted.
  Off by default.
- `--state` and, on Linux, `--node-prefix` for `sonduit serve`, so that two hosts can run side by side.

### Changed

- Shortened the message under **Pair your desktop** on the phone so the card height stays compact.
- The desktop pairing card shows the host port when it is not the default `8765`.

### Fixed

- During a call in an app, **Smart audio** lowers the computer's sound less (−9 dB instead of −12 dB), so it can still be
  heard.
- The phone's speaker no longer clicks when its volume changes or when it is muted.

## [0.12.0] - 2026-12-28

### Added

- Backgrounds, in **Settings** on the phone and the computer: three drawn ones, or a photo of your own, which stays on
  the device. The cards over them look like glass. Without one, everything looks as before.
- **Motion** in **Settings**: less movement, or all of it, whatever the system is set to. **Auto** follows the system,
  as before.

### Changed

- Closing the phone app during a connection no longer ends it: the sound goes on behind the notification, which has the
  button to end it.
- The ring that shows how far the track is sits right on the play button and glows while it plays (subtle on plain,
  stronger with a background, clipped inside the media card).
- Selecting the saved photo background again shows an edit icon so it is clear that tapping it replaces the photo.

### Fixed

- **Settings** in two columns, on a phone held sideways or in a wide window, no longer leaves a gap above the version and
  the update button.

## [0.11.0] - 2026-12-27

### Added

- **When headphones disconnect**, in the phone's **Audio** screen: pause what the computer is playing (the default),
  mute the speaker as before, or keep playing out loud. It works with **Smart audio** off too. Pausing needs this
  version on both.
- With **Quick-connect notification** on, the computer can ask the phone to connect while the app is closed. The request
  comes as a notification. Only the phone needs this version.

### Changed

- When the computer asks to connect, the phone shows it in a dialog with a **Connect** button, on any screen of the app.
- The phone's pairing sheet is shorter and points to **Pair a phone** in the desktop app. It fits on a phone held
  sideways.
- Messages appear over the bottom of the screen, on every tab, instead of pushing the controls down. They can be closed.

### Fixed

- The `.deb` package and the AppImage are listed under audio in application menus, instead of among the uncategorised.
- The notifications that stay while the phone is connected or offers to connect no longer show a number on the app's
  icon.
- The phone no longer stays on "Connecting…" on a Wi-Fi that drops packets marked as voice: the computer notices and
  sends that phone ordinary ones. Only the computer needs this version.

## [0.10.0] - 2026-12-27

### Added

- Devices can be renamed on the computer, with the pencil next to their name.
- They can have an icon or a photo of your choice there too: choose the icon to change it. It stays on the computer.
- The buttons of headphones on the phone play, pause and skip what the computer is playing, when the computer lets the
  phone control it.
- The phone shows a computer with the picture of its user's account, so several computers are easy to tell apart. It is
  sent encrypted, to paired phones only, and needs this version on both.
- A ring around the play button shows how far the track is, for players that say so. It needs this version on both.

### Changed

- When pairing, the phone suggests the name it has in Android's settings instead of "Android Phone". Phones already
  paired keep their name until you rename them.
- The desktop app's **Live** page shows each connected phone by name, with its microphone and speaker controls, and a
  button to pair another one.
- The tray menu hides the window while it is open, instead of offering to open it.
- **Keep on top** is only offered where it works: some Linux desktops, such as Hyprland, do not let apps ask for it.
- Quieter icons: the computer shows Wi-Fi or USB as an icon alone, and the phone's Bluetooth sign is gray, as it is no
  warning.
- Cards, notices and settings open and close smoothly instead of jumping into place.

### Fixed

- Switching Bluetooth headphones on or off no longer makes the phone reconnect to the computer.
- After five minutes out of sight or with the screen off, the phone's notification no longer keeps showing an old track,
  and its buttons no longer do the opposite of what they say.
- The play button in the phone's notification changes as soon as it is pressed, instead of up to a second or more later.
- Bluetooth headphones on the phone no longer make the computer's sound break up every few seconds: the buffer now also
  follows how unevenly the headphones take their audio.

## [0.9.0] - 2026-12-25

### Added

- The Windows installer can also install [VB-CABLE](https://www.vb-cable.com), which apps need to hear the phone: tick
  **Install VB-CABLE**. Your speakers and microphone stay the default ones. VB-CABLE is a donationware by VB-Audio, all
  participations are welcome.
- The host without the desktop app is also available for Windows, as `sonduit-host-…-windows-x86_64.zip`.

### Changed

- On Windows, the title bar follows the theme chosen in the app, and the installer has Sonduit's own picture.

### Fixed

- On Windows, the phone's mic always goes into **CABLE Input**, not sometimes into the cable's 16-channel output. The app
  now also warns when that one is the computer's output, since phones could then hear their own mic.
- On Windows, `sonduit serve` no longer prints color codes as text in the console.

## [0.8.0] - 2026-12-25

### Added

- Sonduit runs on Windows 11, with an installer. This is **experimental**: it works in our tests on a virtual machine,
  but has not been tried on many computers yet. If something does not work, please
  [open an issue](https://github.com/Slyverr/sonduit/issues/new/choose) with your Windows version and sound device. The
  installer is not signed, so Windows may warn about it: choose **More info**, then **Run anyway**.
- On Windows, phones hear the computer and control its media right away. For apps to hear the phone, also install
  [VB-CABLE](https://vb-audio.com/Cable/), a donationware driver by VB-Audio.

## [0.7.1] - 2026-12-25

### Security

- Pairing no longer sends the PIN over the network, where it could be read. Someone able to change the traffic at that
  moment could have paired a device of their own or listened in. The phone and the computer now prove to each other that
  they know the PIN (SPAKE2), and the rest of pairing is encrypted. To pair, both need this version; an older phone or
  computer is refused and says which one to update. Phones already paired keep working. If you paired one on a network
  you do not trust, forget it on the computer and pair it again.

## [0.7.0] - 2026-12-25

### Added

- **Auto** theme, now the default: the app follows the system's light or dark theme, also when it changes while the
  app is open. A theme you already picked stays.
- The phone shows a Bluetooth sign next to **Speaker** while it plays over Bluetooth, which adds delay of its own. Tap
  it for how to have less.

### Changed

- Why the microphone or speaker is paused is shown in its own row on the phone, so nothing on the screen moves.
- The speaker, turned off when headphones are disconnected, turns on again when they are back, and says why until then.
- During a call in an app, the computer's sound is lowered instead of paused. Phone calls and ringing still pause it.

### Fixed

- A worn headset is recognised on phones that always list an FM radio output, so Ultra-Low can skip echo cancellation.
- Sonduit no longer takes the microphone from a voice assistant you are talking to on the phone.
- The cover on the phone no longer disappears when a browser returns to an earlier video without naming its cover.
- **Devices** on the computer says that the host is offline, instead of that no phone is paired.

## [0.6.0] - 2026-12-25

### Added

- AppImage managers can find and install new versions: the AppImage says where its updates are, and a
  `.zsync` file next to it lets them download only what changed.

### Changed

- Less delay in **Auto**: the buffers follow how late packets really come. One short network stall no longer keeps
  the phone's speaker up to 60 ms behind for a minute; it is heard as a short gap instead.
- **Ultra-Low** and **Stable** now shape the microphone's buffer on the computer too. Stable covers longer stalls,
  at the cost of more delay after one. This needs both the phone and the computer on this version or newer.
- Less microphone delay in **Ultra-Low** while the phone's speaker is off or a headset with a microphone is plugged
  in: echo cancellation, and the noise reduction that comes with it, then steps aside. Auto and Stable keep it.
- Switching echo cancellation no longer reconnects.
- The "AAudio exclusive mode" switch is gone: it made no measurable difference.
- "Sonduit Mic Bus" is no longer listed among the computer's outputs.
- The computer shows at once when a phone disconnects, instead of after a few seconds.

### Fixed

- The virtual microphone comes back by itself when PipeWire is restarted.
- The microphone works on a computer without any sound output, and the speaker joins in once there is one.
- Changing a phone's settings on the computer no longer makes the sound wait for the disk.
- The phone's **Connection** card keeps its height while its figures change.
- A phone that has gone no longer stays in `/api/stats` with its last figures.

## [0.5.0] - 2026-12-24

### Added

- The desktop app also comes as an AppImage, for distributions that do not install `.deb` packages.

## [0.4.1] - 2026-12-24

### Fixed

- The phone closes its microphone while it is switched off, so Android no longer shows it as in use.
- Without the microphone permission the phone's speaker still works, and the app says to allow it.

## [0.4.0] - 2026-12-23

### Changed

- The phone's notification shows what the computer is playing, with its cover and previous, play
  or pause, and next, as far as the computer lets the phone see and control it. Mic, Speaker and End
  buttons with icons mute either side and disconnect. Its header names the computer and says
  whether the link goes over USB or Wi-Fi.

### Fixed

- The keyboard focus ring is one rounded box instead of a ragged outline.

## [0.3.0] - 2026-12-23

### Added

- USB tethering: a paired phone learns the computer's addresses and tries the USB one first, falling
  back to the others. Both apps show whether the link goes over USB or Wi-Fi.
- A running link moves to USB when the cable is plugged in, and to another address when the one in
  use fails, in the same session: about 0.2 s of silence after a pulled cable, none on plugging in.

## [0.2.0] - 2026-12-23

### Added

- The desktop app comes with the host and starts it: installing and opening the app is enough. Quit
  stops the host it started.
- Settings of the desktop app can start it at login, in the tray.
- Settings can check whether a newer version is published, when asked.
- When a phone cannot connect, the apps say to check the firewall, and which ports.

### Changed

- The desktop app's Devices page is one column: offline phones take one line, and pairing is a
  button.

## [0.1.1] - 2026-12-23

### Fixed

- A late packet from the phone's microphone is covered smoothly instead of clicking into silence,
  and packets that only bunch up, without leaving a gap, are no longer sped up.
- The phone keeps trying when Android takes its microphone or speaker away, instead of leaving the
  link down, and says that this is why it is still connecting.
- Smart audio no longer pauses the microphone because another app's recording was silenced.
- The computer's sound plays on the phone's loudspeaker instead of quietly on its earpiece. Its
  volume is now the phone's media volume.
- A short stall of the network no longer leaves the phone's speaker silent and then hurrying: the
  phone holds more sound for a while, and short gaps are covered. Stable holds the most.
- The Audio screen says what each latency choice is for, not a delay the phone may not reach.
- In Arabic, setting titles line up with their descriptions and times read in the right order.
- The phone's speaker no longer crackles where Android takes the sound in larger pieces than were
  buffered.

## [0.1.0] - 2026-12-22

### Added

**On the computer** (`sonduit`)

- A "Sonduit Mic" microphone any app can record from, and the computer's sound sent to the phone.
- `sonduit pair`, `devices` and `forget` to pair phones and manage them.
- NixOS and Home Manager modules that run it from login.

**On the phone** (Android)

- The phone as the computer's microphone and speaker over an encrypted link, also with the screen
  off.
- Pairing by PIN or QR code, with one computer or several, and an optional one-tap connect
  notification.
- What the computer is playing, with its cover, and buttons to control it.
- Lower delay or steadier playback, echo cancellation, and smart audio that makes way for calls and
  other apps.
- Light and dark themes in English, French, Spanish and Arabic.
- It says when the computer has blocked its microphone or speaker, and level meters can be switched
  off to save battery.

**Desktop app**

- Pair phones, set what each may do and how loud it is, and ask a phone to connect.

[Unreleased]: https://github.com/Slyverr/sonduit/compare/v0.13.0...HEAD
[0.13.0]: https://github.com/Slyverr/sonduit/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/Slyverr/sonduit/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/Slyverr/sonduit/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/Slyverr/sonduit/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/Slyverr/sonduit/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/Slyverr/sonduit/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/Slyverr/sonduit/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/Slyverr/sonduit/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/Slyverr/sonduit/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Slyverr/sonduit/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/Slyverr/sonduit/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Slyverr/sonduit/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Slyverr/sonduit/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Slyverr/sonduit/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/Slyverr/sonduit/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Slyverr/sonduit/releases/tag/v0.1.0
