# Sonduit

Use your phone as a microphone and speaker for your Linux desktop.

## Getting started

You need Linux and [Nix](https://nixos.org) with flakes; the dev shell provides Rust, cargo and bun.

```sh
nix develop
cargo run                                          # host
cd apps/web && bun install && bun run dev          # web UI
```

## Contributing

Contributions of all sizes are welcome, from a bug report or an idea to a pull request. Start with
[CONTRIBUTING.md](CONTRIBUTING.md). Changes per version are in [CHANGELOG.md](CHANGELOG.md).

## Support

Sonduit is free. If you find it useful, you can support it through
[GitHub Sponsors](https://github.com/sponsors/Slyverr) or Ko-fi.

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/Slyverr)

## License

[GNU GPL, version 3 or later](LICENSE).
