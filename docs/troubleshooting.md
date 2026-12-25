# Troubleshooting

## The phone gets no answer

- Both must be on the same network. Guest Wi-Fi often keeps devices apart.
- Open [TCP 8765 and UDP 8767](install.md#firewall) in the firewall.
- Is the host running? Open the desktop app, or run `sonduit serve`.
- Pair again if the computer's address changed.

## "Cannot listen on port 8765"

A host is already running. Use it, or stop it first (`systemctl --user stop sonduit`).

## A host name is refused

IP addresses and local names (`.local`, `.lan`, `.home.arpa`) always work. For another name, such as
a VPN's, start the host with `--allow-host NAME` (in Nix: `allowedHosts`).

## The phone shows nothing playing

Install [playerctl](https://github.com/altdesktop/playerctl), and check that the desktop app allows
that phone to see and control media.

## The sound cuts or lags

Choose **Stable** on the phone's Audio screen. A 5 GHz Wi-Fi network helps.

## The sound comes late

[Bluetooth headphones](usage.md#bluetooth-headphones) add the most delay. Without them, choose
**Ultra-Low** on the phone's Audio screen or use [USB tethering](usage.md#usb-tethering).

## Starting again

Pairings are in `~/.config/sonduit/state.json`. It holds a private key: do not share it. Deleting it
unpairs every phone.

## Logs

Run `sonduit serve` in a terminal, with `RUST_LOG=sonduit=debug` for more. As a service:
`journalctl --user -u sonduit`.
