# Using Sonduit

## Pairing

On the computer choose **Pair a phone** in the desktop app, or run `sonduit pair`. The PIN lasts 60
seconds and closes after 5 wrong tries. Scan the desktop app's code with the phone's camera, or type
the address and PIN in the phone app. A phone can pair with several computers.

Pairing itself is not encrypted, so pair on a network you trust. Scanning the code also checks that
you reached the right computer. Audio after that is encrypted.

## USB tethering

A cable is steadier than Wi-Fi. Plug the phone into the computer and turn on **USB tethering** in the
phone's network settings. A phone already paired over Wi-Fi needs to have connected once since, on
any network, to learn the computer's other addresses; then it tries USB first. It can also pair over
USB directly. The status line on both sides says **USB** or **Wi-Fi**.

A link that is already running moves by itself, without connecting again. Plug in while on Wi-Fi and
it moves to USB within a few seconds; pull the cable and it goes back to Wi-Fi after a break of about
a fifth of a second (about a second if nothing was playing). A cable that keeps dropping is left alone for longer each time. This needs the
phone and the computer on this version or newer, and Wi-Fi left on if it is to take over.

The ports are the same, TCP 8765 and UDP 8767. A [firewall](install.md#firewall) that opens them only
on some interfaces needs the tether's too. Its name (such as `enp48s0f4u1` or `usb0`) is in
`ip addr`, and can change with the port or the phone:

```sh
# ufw
sudo ufw allow in on <interface> to any port 8765 proto tcp
sudo ufw allow in on <interface> to any port 8767 proto udp
```

## On the computer

Choose **Sonduit Mic** as the microphone in the app you want to talk to. The desktop app sets, for
each phone, whether it may use the microphone, the speaker and the media controls, and how loud each
is. Closing the window leaves a tray icon; **Quit** stops the host the app started. **Start at
login** keeps it ready.

## On the phone

A link stays up with the screen off or another app in front, behind a notification. Its header
names the computer and says whether the link goes over USB or Wi-Fi. Expand it for **Mic**,
**Speaker** and **End**; a channel blocked on the computer shows as muted and cannot be pressed. While
the computer shows what is playing, it has the cover, the track and previous, play or pause, and next.

The **Audio** screen has:

- **Auto** (balanced), **Ultra-Low** (fastest) and **Stable** (smoothest, for music or weak Wi-Fi). A stall
  that happens once is a short gap in Auto; Stable waits longer so that it is not heard.
- **Smart audio**: pauses for calls and other apps.
- **Echo cancellation**: keeps the computer's sound and background noise out of the microphone, at the
  cost of a little delay. Ultra-Low does without it while the speaker is off or a headset with a
  microphone is plugged in, so the microphone then picks up more of the room.

## Commands

| Command | Does |
|---|---|
| `sonduit serve` | Create the virtual devices and serve paired phones |
| `sonduit pair` | Pair a phone with the running host |
| `sonduit devices` | List paired phones |
| `sonduit forget <id>` | Stop trusting one |

`serve` takes `--mic-name`, `--speaker-name`, `--virtual-speaker`, `--name` and `--allow-host`; see
`sonduit serve --help`.

### Another port

Give `--port` to every command, start the desktop app with `SONDUIT_PORT` set, and enter
`address:port` on the phone.
