<div align="center">
  <img src="assets/brand/social-preview.png" alt="Postal" width="100%">
  <p>A mail client for the terminal. Works with Gmail, iCloud and any IMAP server, shows HTML mail with its layout, and keeps everything on your computer.</p>
  <p>
    <a href="https://github.com/kryptamine/postal/releases"><img src="https://img.shields.io/github/v/release/kryptamine/postal?logo=github&logoColor=white&color=0797ff&style=for-the-badge&labelColor=000000" alt="Latest release"></a>
    <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-1.98%2B-0797ff?logo=rust&logoColor=white&style=for-the-badge&labelColor=000000" alt="Rust 1.98+"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-0797ff?style=for-the-badge&labelColor=000000" alt="MIT licence"></a>
  </p>
  <p>
    <a href="https://postalmail.dev"><b>Website</b></a> ·
    <a href="nvim/"><b>Neovim plugin</b></a>
  </p>
</div>

<img src="assets/tour.gif" alt="Postal: an HTML newsletter and an invitation in the preview, a thread read full screen, then a search" width="100%">

## Install

On macOS 13+ or Linux with glibc 2.35+ (Ubuntu 22.04, Debian 12), arm64 or
x86_64:

```sh
curl -fsSL https://postalmail.dev/install.sh | sh
postal
```

The script puts `postal` in `~/.local/bin`. On first run Postal asks for a
mail provider and a sign-in; `?` lists every key. The TUI says when a newer
release is out and `I` installs it; `update` in `config.toml` (or the Release
tab of Settings) makes that `install`, to install it at once and restart once
you are away, or `off`, to never ask GitHub. `postal update` replaces it with
the latest release from a shell. Each archive carries a build provenance
attestation; `gh attestation verify postal-<target>.tar.gz -R kryptamine/postal`
checks that the release workflow built it from this repository.

To build from source instead, with Rust 1.98+ and a C++ compiler:

```sh
git clone https://github.com/kryptamine/postal && cd postal
make install
```

`make install` puts `postal` in `~/.cargo/bin`, and over the `postal` found
first on `PATH` when that is another, as `install.sh`'s is.

Windows is not supported.

### Signing in to Gmail

Google has not verified Postal yet, so signing in to Gmail goes through a
**"Google hasn't verified this app"** screen: click **Go to Postal (unsafe)**,
then tick the box that grants access to your mail.

<img src="assets/gmail-unverified.png" alt="Google's warning: Google hasn't verified this app, with the Go to Postal (unsafe) link" width="600">

Postal asks for full mail access because IMAP and SMTP need it; the token
stays in your system's keychain, and your mail goes only between your
computer and Google.

Until verification, Google lets at most 100 Gmail accounts ever sign in to
Postal. Verification needs a paid yearly security assessment; it will
follow once enough people use Postal. Microsoft, iCloud and other IMAP
accounts have no such limit.

## Mouse

The wheel scrolls the list, the mail, the Draft or the popup under the
pointer. A click selects a Thread, or a row of Local Drafts, and a double
click opens it, as `Enter` does. In a mail a click opens a link or an
attachment, and in Reading it unfolds a folded Message. In the Folder Picker
and Settings a click takes the row or the tab, and one outside a popup closes
it. No click deletes, moves or sends anything: of the Folders to move mail to,
it only selects one, for `Enter` to move.

Drag over the text of a mail to copy it, without the borders and the list
beside it; a double click copies a word or a whole URL, a triple click a
paragraph. The copy goes through the terminal (OSC 52), so it reaches your
clipboard over SSH too, if the terminal allows it.

To select text the terminal's own way, hold its bypass key while you drag:
`Shift` in most terminals, `Option` in iTerm2, `Fn` in Terminal.app.
`mouse = false` in `config.toml`, or the Mouse tab of Settings (`,`), leaves
the mouse to the terminal.

## Neovim

Postal opens a Draft in `$EDITOR`. In Neovim 0.10+, the
[plugin](nvim/) completes `To:`, `Cc:` and `Attach:` as you type,
`:PostalSend` sends the Draft without leaving the editor, and
`:PostalAgent` lets an [ACP](https://agentclientprotocol.com) agent edit the
Draft for you to review hunk by hunk. The plugin is optional, and calls
`postal`: keep it on the latest release with `postal update`.

### [lazy.nvim](https://github.com/folke/lazy.nvim)

```lua
{
  "kryptamine/postal",
  version = "*",
  main = "postal",
  opts = {},
}
```

### Without a plugin manager

```lua
vim.pack.add({
  {
    src = "https://github.com/kryptamine/postal",
    version = vim.version.range("*"),
  },
})
require("postal").setup({})
```

`vim.pack` needs Neovim 0.12; on older versions clone the repository at its
latest tag into a `pack/*/start/` directory on your `packpath`, then call
`require("postal").setup({})`.

`:help postal` ([`doc/postal.txt`](doc/postal.txt)) lists the commands,
options and keys.

## Mail links

`postal setup-mailto` makes Postal the system's handler of `mailto:` links:
a click on one in a browser opens a terminal on a new Draft. On macOS it
installs a small launcher app in `~/Applications`, and Settings (`,`, the
Mailto tab) chooses Terminal.app, Ghostty, kitty, WezTerm, iTerm2 or a
program of your own; on Linux it writes a desktop entry, and the desktop
picks the terminal. `postal setup-mailto --remove`, or the same switch in
Settings, gives the links back to the handler before.

## Agents

`postal mcp` serves Postal's mail to any [MCP](https://modelcontextprotocol.io)
client on its stdio: Folders, Threads, Messages and Search, from what the
last sync left, `folder_sync`, which fetches new mail when the TUI is not
open, and `attachment_save`, which fetches an attachment into a file for the
agent to read. In Claude Code:

```sh
claude mcp add postal -- postal mcp
```

The same tools are commands for a shell, `postal message list`, `postal
folder sync` and their siblings; `postal help` lists them, and `--json`
prints what the tools answer.

## Development

```sh
make        # list the targets
make check  # lint, cargo deny, tests, the Neovim check
```
