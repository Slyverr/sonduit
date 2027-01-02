# Using Sonduit

## Pairing

On the computer choose **Pair a phone** in the desktop app, or run `sonduit pair`. The PIN lasts 60
seconds and closes after 5 wrong tries. Scan the desktop app's code with the phone's camera, or type
the address and PIN in the phone app.

A phone can pair with several computers and uses one at a time: choose it under **Devices**. A computer
can have several phones connected; its microphone follows one of them until that one goes quiet.
To tell phones apart in the desktop app, choose the pencil next to one to rename it, or its icon to give
it another icon or a photo.

The PIN is never sent. Both sides prove to each other that they know it, and what they exchange is
encrypted, so nobody else on the network can read it or take the place of either one. Scanning the code
also checks the computer's own key. Pairing needs 0.7.1 or newer on both sides; phones paired before keep
working.

Before 0.7.1 the PIN was sent unencrypted. If you paired on a network you do not trust, forget the phone
on the computer and pair it again.

## USB tethering

A cable is steadier than Wi-Fi. Plug the phone into the computer and turn on **USB tethering** in the
phone's network settings. A phone already paired over Wi-Fi needs to have connected once since, on
any network, to learn the computer's other addresses; then it tries USB first. It can also pair over
USB directly. The status line on both sides says **USB** or **Wi-Fi**.

A link that is already running moves by itself, without connecting again. Plug in while on Wi-Fi and
it moves to USB within a few seconds; pull the cable and it goes back to Wi-Fi after a break of about
a fifth of a second (about a second if nothing was playing). A cable that keeps dropping is left alone
for longer each time. This needs 0.3.0 or newer on both, and Wi-Fi left on if it is to take over.

The ports are the same, TCP 8765 and UDP 8767. A [firewall](install.md#firewall) that opens them only
on some interfaces needs the tether's too. Its name (such as `enp48s0f4u1` or `usb0`) is in
`ip addr`, and can change with the port or the phone:

```sh
# ufw
sudo ufw allow in on <interface> to any port 8765 proto tcp
sudo ufw allow in on <interface> to any port 8767 proto udp
```

## On the computer

Choose **Sonduit Mic** (on Windows, **CABLE Output**) as the microphone in the app you want to
talk to. The desktop app sets, for each phone, whether it may use the microphone, the speaker and the media controls, and how loud it
is. These choices are kept for each phone until you forget it. Closing the window leaves a tray icon;
**Quit** stops the host the app started. **Start at login** keeps it ready.

## On the phone

A link stays up with the screen off or another app in front, behind a notification. Its header
names the computer and says whether the link goes over USB or Wi-Fi. Expand it for **Mic**,
**Speaker** and **End**; a channel blocked on the computer shows as muted and cannot be pressed. While
the computer shows what is playing, it has the cover, the track and previous, play or pause, and next,
and the buttons of headphones on the phone do the same.

The computer is shown with the picture of its user's account (on Linux, the one from the desktop's
settings or `~/.face`), up to 2 MB. Only paired phones get it, encrypted.

The **Audio** screen has:

- **Auto** (balanced), **Ultra-Low** (fastest) and **Stable** (smoothest, for music or weak Wi-Fi). A stall
  that happens once is a short gap in Auto; Stable waits longer so that it is not heard.
- **Smart audio**: pauses for phone calls and other apps' sound. A call in an app gets the microphone, and the
  computer's sound is lowered until it ends.
- **When headphones disconnect**: pauses what the computer is playing, mutes the speaker until they are back, or
  keeps playing on the phone's loudspeaker. When the computer has no player that the phone can pause, the first
  mutes the speaker too.
- **Echo cancellation**: keeps the computer's sound and background noise out of the microphone, at the
  cost of a little delay. Ultra-Low does without it while the speaker is off or a headset with a
  microphone is plugged in, so the microphone then picks up more of the room.

These choices belong to the phone and are the same for every computer it is paired with.

A connection goes on with the screen off, and after the app is closed. Its notification has the switches for the
microphone and the speaker, and **End**.

**Settings** has the theme, how much things move, the language, an update check and two switches: **Level
meters**, which use some battery, and **Quick-connect notification**. While the app is closed or behind others and there is no
link, that one keeps a Connect button in the notification shade, and the computer can still ask to connect: the
request comes as a notification. It uses a little battery, a request can be late or missed while the screen is off,
and after restarting the phone the app has to be opened once.

**Background**, there and in the desktop app's settings, puts a picture behind the cards, which then look
like glass. A photo is softened, so that text stays readable. Choose your photo again to replace it.

### Bluetooth headphones

Bluetooth adds delay of its own, often more than the rest of the way together, and an app cannot take
it away. A Bluetooth sign next to **Speaker** says when it is in use. For less delay, use wired
headphones, or connect the Bluetooth ones to the computer and use Sonduit for the microphone alone.

## Commands

| Command | Does |
|---|---|
| `sonduit serve` | Create the virtual devices and serve paired phones |
| `sonduit pair` | Pair a phone with the running host |
| `sonduit devices` | List paired phones |
| `sonduit forget <id>` | Stop trusting one |

`forget` takes the id that `devices` shows. The options of `serve`:

| Option | Does |
|---|---|
| `--name <NAME>` | The name phones see, instead of the computer's own |
| `--mic-name <NAME>` | Linux: the name of the microphone, instead of "Sonduit Mic" |
| `--virtual-speaker` | Linux: add a separate output and send only what is routed to it, instead of everything the computer plays |
| `--speaker-name <NAME>` | Linux: the name of that output, instead of "Sonduit Speaker" |
| `--mic-output <NAME>` | Windows: play the phone's microphone into the output with this in its name, instead of VB-CABLE's |
| `--state <PATH>` | The file with the host's identity and paired phones, instead of the usual one |
| `--node-prefix <PREFIX>` | Linux: what its PipeWire nodes are called, instead of "sonduit" |
| `--allow-host <NAME>` | Another name the computer is reached by, such as a VPN's; can be repeated |
| `--no-audio` | Run without creating audio devices, for testing |

### Another port

Give `--port` to every command, start the desktop app with `SONDUIT_PORT` set, and enter
`address:port` on the phone.

For a second host beside the first, give `serve` its own `--state` too and, on Linux, its own `--node-prefix`.
