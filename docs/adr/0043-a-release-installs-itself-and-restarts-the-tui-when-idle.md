# A Release installs itself and restarts the TUI when idle

`postal update` replaced the binary from a shell, and nothing told a TUI
user a Release was out. The TUI now finds a newer Release, installs it as
`update` in `config.toml` asks, and restarts on it.

## The setting

`update` is `off` (no request to GitHub), `notify` (the default) or
`install`. Settings lists the three on its Update tab, whose heading shows
the running version and the one found.

## The check

Only the TUI checks: at start, then every 24 hours while it runs, through
the `/releases/latest` redirect, which has no rate limit. The CLI and
`postal mcp` never check. A binary under cargo's bin, which `make install`
put there from a checkout, or in a directory Postal cannot write to and no
package manager keeps, is never checked for: the user could not act on what a
check found.

## A package manager's binary

Homebrew, mise and Nix keep a record of the version they installed, and
their next upgrade undoes a change made behind them. Postal never replaces a
binary of theirs, known by its path once its links are resolved:

- Homebrew: under `Cellar/<formula>/<version>/`;
- mise: under `$MISE_INSTALLS_DIR`, or `installs/` in `$MISE_DATA_DIR`,
  `$XDG_DATA_HOME/mise` or `~/.local/share/mise`; or under any
  `installs/<tool>/<version>/` whose tool is Postal's, as Postal may not see
  the variables mise was run with;
- Nix: under `nix/store/<hash>-<name>/`.

`postal update` fails and names the command to run. For Nix it names both ways,
a profile and a flake input, as the store does not say which one holds Postal.
The TUI checks on `notify` and `install` alike, even where the binary is
read-only, as in Nix's store: the manager replaces it, not Postal. Its Toast
names the command in place of `I`. It speaks of a Release only once that is
24 hours old: mise takes no younger one by default, and a Homebrew formula
follows after a while. The age is the `Last-Modified` of the Release's
`.sha256`, as the API that dates Releases has a rate limit.

## The install

The TUI and `postal update` share one install: download the archive, check
its sha256, on macOS check with `codesign --verify` that it is signed by
the Team ID every Release is signed with, run its `--version`, then rename
it over the running binary. A rename leaves the running process its open
file, so the old binary keeps working until it exits.

**What is tried again.** A network failure, a 404 or a Release with no
archive for the target is silent and tried at the next check. An archive
that fails its sha256 or its signature is a Release no one should run: one
error Toast says so, and its version is written to
`$XDG_STATE_HOME/postal/release-refused`, which the TUI and `postal update`
both read, so it is never downloaded again.

## The restart

`Exit::Restart` settles the Cache, restores the terminal and `exec`s the
binary's path, as found at start, with the same arguments. `postal.lock` is
opened close-on-exec, so the new process takes it as any start does.

The TUI restarts on its own only while nothing is lost by it: the terminal
unfocused for 5 minutes, or 10 minutes without a key where the terminal
never reports focus; no popup, Compose or Search open; the Outbox empty;
no first sync or Backfill running. Otherwise the next start runs the new
Release.

**After a restart.** Before the `exec` the TUI writes the version and the
terminal's focus to `$XDG_STATE_HOME/postal/release-installed`. The new
process reads and deletes it: its Toast says the Release was installed, and
its Notifier starts with the focus the old one knew, so the Notification
for the install follows the `notify` rule as mail does.

## The words

The Status says `updated` of a sync, so the TUI says a Release is
`installed`, never `updated`, and `I` installs, as `U` and `R` are taken.
`I` acts only while a Toast offers it.
