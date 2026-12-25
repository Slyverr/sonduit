# Releasing

How changes are recorded, which version comes next, and how a release is made. The rest of the
workflow is in [CONTRIBUTING.md](../CONTRIBUTING.md).

## Changelog

[CHANGELOG.md](../CHANGELOG.md) follows [Keep a Changelog](https://keepachangelog.com/). A change
users will notice adds its line under `[Unreleased]` in the same commit, saying what changed for
them and anything they have to do. Use `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or
`Security`, and only the headings that have entries.

Do not finish several changes and then add their entries in a later `docs` commit. If an entry was
missed, fold it into the commit it describes. A separate changelog commit is only for when that is
not possible: the commit is already pushed, or rewriting the commits after it would be impractical.

## Versions

Everything shares one version and [Semantic Versioning](https://semver.org/). Before `1.0.0`
nothing is promised to stay compatible: a minor release may break behavior, and the changelog says
what to do, for example "update the computer and the phone together". `1.0.0` waits until people
use it, it has been well tested, no serious bugs are known and the protocol and settings can stay
stable; after that a breaking change needs a major release.

| Change since the last release | Before 1.0.0 | From 1.0.0 |
|---|---|---|
| Breaking change | Minor | Major |
| New capability, or an intended change in behavior | Minor | Minor |
| Fix for a bug users can hit, or a security fix | Patch | Patch |
| Only documentation, tests, CI, refactoring or development tools | None | None |

`0.1.0` is the first version someone else can use.

## Release commits

A release commit exists to publish. Fixes and features collect under `[Unreleased]` without
touching the version, so the history has one release commit per published version, never one per fix.

- Only a release commit changes the version or adds a version heading to the changelog.
- Make it only when you are about to tag and publish; the tag goes on that commit.
- The release takes the highest level among everything under `[Unreleased]`.

There is no calendar. Release when a security fix or a fix for something badly broken is waiting, or
when the unreleased changes are worth shipping together.

## Making a release

Only maintainers bump versions, tag and push.

1. Check that CI passes on the branch being released, and try what changed. To check that the
   release itself builds, run the Release workflow by hand (`gh workflow run release.yml`): it
   publishes nothing.
2. In one commit, `chore(release): prepare vX.Y.Z`: set the version in `Cargo.toml` (`[workspace.package]`),
   `apps/shell/Cargo.toml` and `apps/web/package.json`, refresh both `Cargo.lock` files, and move
   the `[Unreleased]` entries under `[X.Y.Z] - YYYY-MM-DD`, leaving `[Unreleased]` empty; update
   the version links at the bottom of the changelog and the example version in [nix.md](nix.md).
3. Tag that commit `vX.Y.Z` and push the tag.

The tag is what publishes: release automation runs on version tags only, never because of a commit
message or a passing branch.

If a release fails before anything is published, fix it and move the tag. Once people can have
downloaded it, never move or reuse a tag: release the next patch.

## Android signing key

Android only installs an update signed with the same key as the app it replaces, so releases are
signed with one key kept outside the repository. Losing it means every user has to uninstall before
updating; back it up. Create it once and give it to the release workflow:

```sh
keytool -genkeypair -keystore ~/keys/sonduit-release.jks -alias sonduit -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 ~/keys/sonduit-release.jks | gh secret set ANDROID_KEYSTORE_BASE64
gh secret set ANDROID_KEYSTORE_PASSWORD     # paste the password when asked
```

`scripts/android-release.sh` builds the same APKs locally.

## Fixing a published version

Say `v0.13.0` is out, `main` already holds unfinished work for the next minor, and a serious bug
turns up.

1. Fix it on `main` first, so the next release has it.
2. If everything on `main` is ready to ship, release from `main` and stop here.
3. Otherwise create `release/v0.13` from the latest `v0.13.x` tag, if it does not exist yet, and
   bring the fix over with `git cherry-pick -x`, through a pull request against that branch.
4. Release `v0.13.1` from that branch, as above.
5. On `main`, add the `0.13.1` section to the changelog and remove that entry from
   `[Unreleased]`, as `docs: add v0.13.1 to the changelog`. The version on `main` stays as it is.

A release branch takes fixes only, never features. It is created when the first fix needs it and
deleted once the next minor is released, so only the latest release line gets fixes. If `main` has
changed so much that the fix does not apply, write it directly against the release branch.
