# Contributing

Thanks for helping with Sonduit. Bug reports, ideas, documentation fixes, translations and code are all
welcome, and you don't need to be an expert: a clear report of what didn't work already helps. For
anything large, open an issue first so we can agree on the approach before you build it.

This file is how work is done here, for people and AI agents alike. Changelog, version and release
rules are in [docs/releasing.md](docs/releasing.md).

## Setup

You need Linux with PipeWire, a recent stable Rust toolchain (with rustfmt and clippy), bun,
`pkg-config`, libclang and PipeWire's development headers. With Nix and flakes, `nix develop` (or
direnv) provides them; CI uses it, so it is the closest match.

| Task | Command |
|------|---------|
| Run (host) | `cargo run -- serve` |
| Run (desktop) | `cargo tauri dev`, in `apps/shell` inside `nix develop .#desktop`, after `bun run build` in `apps/web` |
| Package (desktop) | `nix build .#desktop`; after changing web dependencies, run `scripts/update-web-hash.sh` |
| Lint (desktop) | `cargo clippy -- -D warnings`, as for Run (desktop) |
| Build (phone) | `cargo tauri android build --debug --apk --target aarch64`, in `apps/shell` inside `nix develop .#android`; install it with `adb install` |
| Try on the computer | `scripts/desktop-test.sh`, beside an installed Sonduit (it uses port 8775); it needs the tools in `nix develop .#desktop`, from Nix or your distribution |
| Try on a phone | `scripts/android-test.sh`, inside `nix develop .#android`, with the phone plugged in |
| Build | `cargo build --release` · `cd apps/web && bun run build` |
| Test (screens) | `cd apps/web && bun test tests/` |
| Check (screens) | `cd apps/web && bun run check` |
| Lint (screens) | `cd apps/web && bun run lint` |
| Format (screens) | `cd apps/web && bun run fmt` |
| Package | `nix build` |
| Package (Windows) | `scripts/windows-release.sh`, inside `nix develop .#windows` |
| Lint and test (Windows) | the host's commands below, inside `nix develop .#windows`; tests run in Wine |
| Test (host) | `cargo test --workspace` |
| Lint (host) | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format (host) | `cargo fmt --all` |
| Lint (phone) | `cargo clippy --target aarch64-linux-android -- -D warnings`, as for Build (phone), after `bun run build` in `apps/web` |
| Format (phone) | `cargo fmt`, in `apps/shell` |

Both test apps are called "Sonduit Next" and run next to the released ones. The phone's is built with the
`testing` feature, which a release never has:

- its screens can be inspected from Chrome (`chrome://inspect`);
- `adb shell setprop debug.sonduit.fail 1` makes the audio devices fail, until set back to `0`;
- `adb logcat -s sonduit-test` shows how loud the microphone captures.

## Layout

| Path | Contains |
|------|----------|
| `apps/` | Things you run: `host/` (binary `sonduit`), `shell/` (the desktop and Android app, built with Tauri), `web/` (its Svelte 5 screens, following [DESIGN.md](DESIGN.md)) |
| `crates/` | Libraries: `link/` (`crypto/`, `protocol/`, link `quality/`), `client/` (the phone's side: the running `stream/`, the paired `host/`s), `dsp/` (real-time audio), `tune/` (adaptive buffer) |
| `nix/`, `flake.nix` | Dev shell and package |

## Rules

- Follow existing patterns; the formatter and linter have the final word.
- Group source files by what they are about. When a folder collects unrelated concerns, give each its
  own subfolder, named after it; don't make a folder for a single file, and split a file that has come
  to cover more than one thing.
- One concern per change, without unrelated refactors.
- What differs between systems goes in one module per system (`linux.rs`, `windows.rs`) with the same
  functions, beside a `mod.rs` that holds what they share. Another system is another such module.
- Add tests for new behavior, in `tests/` folders, never inline in `src/`.
- Discuss first: new dependencies, changes to the protocol or file formats, CI and build
  configuration, deleting files, anything security-related.
- Never commit secrets, edit generated files by hand, or rewrite published history.

## Changes

1. Branch from `main`: `<type>/<short-description>`, for example `fix/login-crash`. A fix for a
   published version may target a `release/vX.Y` branch (see [releasing](docs/releasing.md)).
2. Format, lint and test. CI runs the same checks on every pull request to `main` and release
   branches and must pass before merging; it skips them when only documentation changed.
3. Update the README or this file if setup, usage or commands changed, and the changelog if users
   will notice the change.
4. Open a pull request: what changed and why, the checks you ran, and whether it needs no
   release, a patch or a minor one.

## Merging

- Every change reaches `main` or a release branch through a pull request, including maintainers'
  own. The first commit and release commits are the only exceptions.
- CI must pass before merging.
- Merge by rebasing, never squashing, so each commit lands as written and history stays linear.
- A maintainer reviews contributors' pull requests. Maintainers' own need no approval.

## Dependencies

Dependabot opens grouped pull requests weekly, and monthly for the Nix inputs. Merge them like any
other change once CI passes. A security update is a reason to release a patch.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, with
`feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `ci` or `chore`. Add `!` after the
type or scope for a breaking change. Each
commit is one complete change that builds and passes the tests.

If you forgot part of the change you just committed, and that commit is not pushed, add it to that
commit (`git commit --amend`) instead of making a new one; for an earlier unpushed commit, use
`git commit --fixup` and squash it in. Keep unrelated work separate, and never rewrite a commit
that has been pushed.

The scope says where the change is, in at most two parts, `area/part`, and never three:

- **Area:** a piece of the project you can name on its own, such as an app, a library or a service.
- **Part:** one feature or module inside that area.

Pick it from what the commit touches:

1. One part of one area: both, as in `fix(host/pairing): …`.
2. Several parts of one area: the area alone, as in `feat(web): …`.
3. Several areas: the one the change is about, if the others only follow it; otherwise no scope.
4. Repository-wide files and settings: no scope.

Name areas and features, not file paths.

The body is optional. Add one when the commit covers several changes, when the summary does not
explain why, or when someone has to do something after it. Wrap it at about 72 characters:

```text
fix(host/pairing): say what the change does, in the imperative

A short paragraph on what was wrong or missing, and how this solves it.

- One line for each notable change
- Another one

Anything else worth knowing: trade-offs, limits, what to do after
updating. Leave this out if there is nothing to add.

Fixes #12
```

The last lines are references: `Fixes #12` closes the issue, `Refs #12` only links it, and a
breaking change adds `BREAKING CHANGE: what users must do`.

## Reporting problems

Use the [issue forms](https://github.com/Slyverr/sonduit/issues/new/choose): one for bugs, one for
ideas and one for packaging requests. For a bug, say what you expected, what happened, how to
reproduce it if you know, and the versions on the computer and the phone.
Report security issues [privately](https://github.com/Slyverr/sonduit/security/advisories/new),
never in a public issue.

## License

Contributions are accepted under [GPL-3.0-or-later](LICENSE).
