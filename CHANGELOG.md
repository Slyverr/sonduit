# Changelog

All notable changes to this project are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). How to add entries and cut releases is described in
[docs/releasing.md](docs/releasing.md).

## [Unreleased]

### Added

- `sonduit serve` gives the computer a "Sonduit Mic" microphone that apps can record from, and picks
  up the computer's sound for the phone.
- `sonduit pair` pairs a phone with a six-digit PIN; `sonduit devices` and `sonduit forget` manage
  the paired devices.
- An Android app: pair it with the PIN to use the phone as the computer's microphone and speaker
  while the app is open.
- Paired phones send their microphone to the computer and play its sound, over an encrypted
  connection.
- NixOS and Home Manager modules run the host as a service from login.
- The phone shows what the computer is playing, with its cover, and can play, pause and skip it;
  the desktop app turns each off per device.
- Pair by scanning the desktop app's code with the phone's camera; the app fills in the details and
  pairs when you tap Pair.
- The desktop app can ask a phone with the app open to connect; you confirm on the phone.
- A desktop app with a tray icon: pair phones, see which are connected, and set what each one may
  do and how loud it is.
- The phone's Audio screen picks lower delay or steadier playback, switches echo cancellation and
  exclusive audio, and shows where the delay comes from.
- Smart audio: the phone pauses or lowers Sonduit for calls and other apps' audio, says why, and
  turns its speaker off when headphones are unplugged. It can be switched off.
- The phone can pair with several computers and connect to the one you pick; a computer that asks
  is picked for you.
- An optional notification on the phone connects with one tap, also when the app is closed.
- The app has Live, Devices, Audio and Settings screens with level meters, a volume for each direction, a
  sideways layout, light and dark themes, and English, French, Spanish and Arabic.
