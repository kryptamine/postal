# Releases come from release-please

A user installs Postal without Rust or a C++ compiler (issue #108). Each
release ships prebuilt binaries, and `https://postalmail.dev/install.sh`
fetches the one for the machine.

**Versions.** release-please reads the Conventional Commits on `main` and
keeps a release PR open that bumps `Cargo.toml` and writes `CHANGELOG.md`.
Merging it tags `vX.Y.Z` and creates the GitHub release as a draft; the
same run of `.github/workflows/release.yml` builds and uploads the binaries,
then publishes it. Until then `latest` still names the previous release, so
`postal update` and the install script never meet a release with no
archives; a failed run leaves the draft, and re-running its failed jobs
finishes it. Before 1.0
a `feat` bumps the minor version and a breaking change does too. The
manifest starts at `0.0.0`, below `Cargo.toml`'s `0.1.0`, so the first
`feat` releases `0.1.0`; `bootstrap-sha` starts the changelog at the commit
before release-please, not at the first commit of the repository.

**What releases.** The site deploys on its own from `landing.yml`, so a commit
to it releases no Postal. `exclude-paths` skips a commit whose files all lie
in `landing/`, `assets/`, `scripts/`, `demo/`, `docs/`, `.github/` or
`.claude/`, none of which ships; one file outside them and the commit counts.
What the binary embeds therefore lives elsewhere: the lockup in `src/cli/`,
the script and the icon of `Postal.app` in `macos/`. The last commit of a
rebased pull request can count with the files of the whole pull request:
release-please takes the two for one when the other commits fall on another
page of the history. So keep a change to the site out of a pull request that
changes Postal. A fix to the release workflow or to `scripts/sign-macos.sh`
alone opens no release PR either: a manual run finishes a draft, and new
binaries for a published version need `release-as` in the config.

**Token.** A PR opened with `GITHUB_TOKEN` starts no workflow, so the `ci`
check the ruleset requires would never run on the release PR. The workflow
requires `RELEASE_PLEASE_TOKEN`, a fine-grained token with contents and
pull request write access on this repository, and fails without it rather
than open a PR that can never merge.

**Targets.** `aarch64` and `x86_64`, macOS and Linux. Both macOS builds run
on an Intel runner, the arm64 one cross-compiled, for macOS 13 and later:
arm64 runners once ran out for hours and GitHub cancelled the queued job.
Linux builds on Ubuntu 22.04, so a binary needs its glibc (2.35); an older
or a musl system builds from source; a musl build was passed over, since
2.35 covers every supported Ubuntu and Debian and musl's allocator is slow.
The release links libstdc++, which litehtml needs, statically, so no matching
compiler runtime is needed; a build from source keeps the system's shared
one, since not every distribution ships `libstdc++.a`. The keychain backend
on Linux is zbus, pure Rust, with no libdbus, so neither choice touches it.

**Archive.** `make dist` packs `postal-<target>.tar.gz`: `postal` and the
licenses, next to a `.sha256` file the install script checks. The Makefile
owns the layout; the workflow only uploads it. The script puts the binary in
`~/.local/bin`. The Neovim plugin is not in the archive: a plugin manager
installs it from the repository, on the same release tag.

**Signing.** The macOS binaries are signed with a Developer ID and
notarized, by `scripts/sign-macos.sh` through `make dist SIGN=...`. The
keychain grants an item to the signature's designated requirement, the team
and the identifier `dev.postalmail.postal`; an unsigned binary asked
"Allow access" again after every update. The identifier never changes, or
every user allows access once more. `notarytool` takes a zip of the binary;
a bare binary cannot be stapled, so Gatekeeper fetches the ticket online.
The certificate, its password and an App Store Connect API key (role
Developer) are repository secrets. `make install` signs a local build the
same way when a Developer ID sits in the login keychain, so the keychain
stops asking after every rebuild; without one the build stays ad-hoc.

**Check.** Before anything is uploaded, each archive is unpacked on a runner
that did not build it and runs `postal --version`: a Linux one in an Ubuntu
22.04 container, checked to load no libstdc++, a macOS one with Gatekeeper
assessing the binary. The arm64 macOS one is checked on an Intel runner, for
its architecture and by Gatekeeper but not run: arm64 runners ran out and held
a finished release back. Only when all four pass are they attached to the
release. This runs only for a release, as macOS runners are scarce and
costly: a failure is fixed and the run rerun, and the assets land on the
same tag. A run that cannot be rerun, since a rerun keeps the workflow of
its commit, is replaced by a manual run of the workflow with that tag.

**Provenance.** A `.sha256` lives in the same release as its archive, so
whoever can edit the release can replace both. The publish job therefore
writes `SHA256SUMS` of all four and a build provenance attestation over it,
which ties each archive to this workflow and its commit; `gh attestation
verify` checks it. The repository has immutable releases on, so once a
release is published its archives can no longer change.

**Homebrew.** `brew install kryptamine/tap/postal` reads its formula from
`kryptamine/homebrew-tap`: Homebrew finds a tap by that name, and clones all
of it, which would be Postal's whole history were the formula kept here. Once
a release is public, the `tap` job writes the formula with
`scripts/formula.sh` from the release's `SHA256SUMS` and pushes it to the
tap's `main`. A failure there leaves Homebrew on the previous version, and
rerunning the job finishes it. The formula installs the archives and builds
nothing.

The push uses `HOMEBREW_TAP_KEY`, a deploy key of the tap: it can write there
and nowhere else, and unlike a fine-grained token it does not expire. The
tap's ruleset lets deploy keys past its pull request rule.
