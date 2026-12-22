# Sonduit

Use your phone as a microphone and speaker for your Linux desktop.

## Getting started

Sonduit runs on Linux with PipeWire. Building it takes a recent [Rust](https://rustup.rs) toolchain,
[bun](https://bun.sh), `pkg-config`, libclang and PipeWire's development headers. If you use
[Nix](https://nixos.org) with flakes, `nix develop` provides all of them.

```sh
cargo run -- serve                                 # host
cargo run -- pair                                  # pair a phone (in another terminal)
cd apps/web && bun install && bun run dev          # web UI
```

Phones reach the computer on TCP port 8765 (pairing) and UDP port 8767 (audio), so allow both
through your firewall.

## Contributing

Contributions of all sizes are welcome, from a bug report or an idea to a pull request. Start with
[CONTRIBUTING.md](CONTRIBUTING.md). Changes per version are in [CHANGELOG.md](CHANGELOG.md).

## Support

Sonduit is free. If you find it useful, you can support it through
[GitHub Sponsors](https://github.com/sponsors/Slyverr) or Ko-fi.

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/Slyverr)

## License

[GNU GPL, version 3 or later](LICENSE).
