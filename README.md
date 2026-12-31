<div align="center">
  <img src="assets/brand/social-preview.png" alt="Postal" width="100%">
  <p>A mail client for the terminal. Works with Gmail, Outlook, iCloud and any IMAP server, shows HTML mail with its layout, and keeps everything on your computer.</p>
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

On macOS 13+ or Linux with glibc 2.35+:

```sh
curl -fsSL https://postalmail.dev/install.sh | sh
postal
```

You can also [install it with Homebrew, mise or manually](https://postalmail.dev/install/).

Or with Nix, from this repository as a flake input:

```nix
{
  inputs.postal.url = "github:kryptamine/postal";
}
```

`nix profile install` or `nix run` the flake's `packages.<system>.postal`. In Home
Manager, import `inputs.postal.homeModules.postal`:

```nix
programs.postal = {
  enable = true;
  settings = {
    notify = "always";
    account = [ { email = "jane@example.com"; provider = "google"; } ];
  };
};
```

`settings` is `config.toml`, with the same keys. Each switch writes it again,
so an account added with `postal login` or a change made in the settings is
gone afterwards. So is a file put in its place by hand, with no backup. Leave
`settings` and `secretFiles` empty to keep `config.toml` yours.
`secretFiles` copies a secret file per address, such as a sops-nix secret,
where postal reads it. The mailto: handler is set with `xdg.mimeApps.enable`.

On first run, pick your mail provider and sign in. For Gmail, tick the box on
Google's consent screen that gives Postal access to your mail.

Press `?` for the keys and `,` for the settings. To select text with the
terminal instead of Postal, hold `Shift` while you drag (`Option` in iTerm2,
`Fn` in Terminal.app).

## Neovim

Drafts open in `$EDITOR`. The optional [Neovim plugin](nvim/) completes
addresses and attachments, sends the draft with `:PostalSend`, and lets an AI
agent edit it while you review each change. With
[lazy.nvim](https://github.com/folke/lazy.nvim):

```lua
{ "kryptamine/postal", version = "*", main = "postal", opts = {} }
```

## Mail links

Run `postal setup-mailto` once, and clicking an email address on a web page
opens a new draft in Postal.

## AI agents

`postal mcp` lets an agent read and search your mail over
[MCP](https://modelcontextprotocol.io). It can't send, move or delete
anything. In Claude Code:

```sh
claude mcp add postal -- postal mcp
```

## Building from source

You need Rust 1.98+ and a C++ compiler:

```sh
git clone https://github.com/kryptamine/postal && cd postal
make install
```

or `nix develop`, which provides the toolchain and the check tools.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). `make demo` runs Postal on a demo
mailbox, without an account.
