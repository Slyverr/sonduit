# Using Sonduit

## Pairing

On the computer choose **Pair a phone** in the desktop app, or run `sonduit pair`. The PIN lasts 60
seconds and closes after 5 wrong tries. Scan the desktop app's code with the phone's camera, or type
the address and PIN in the phone app. A phone can pair with several computers.

Pairing itself is not encrypted, so pair on a network you trust. Scanning the code also checks that
you reached the right computer. Audio after that is encrypted.

## On the computer

Choose **Sonduit Mic** as the microphone in the app you want to talk to. The desktop app sets, for
each phone, whether it may use the microphone, the speaker and the media controls, and how loud each
is. Closing the window leaves a tray icon; **Quit** stops the host the app started. **Start at
login** keeps it ready.

## On the phone

A link stays up with the screen off or another app in front, behind a notification with a Disconnect
button. The **Audio** screen has:

- **Auto** (balanced), **Ultra-Low** (fastest) and **Stable** (smoothest, for music or weak Wi-Fi).
- **Smart audio**: pauses for calls and other apps.
- **Echo cancellation**: keeps the computer's sound out of the microphone.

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
