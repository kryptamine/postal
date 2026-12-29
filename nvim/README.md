# postal.nvim

_Write mail for [Postal](https://postalmail.dev) in Neovim: recipients completed as you type, and an agent beside the Draft._

Postal opens a Draft, a Signature or a Message in your editor. The plugin
completes `To:` and `Cc:` from the people your accounts wrote to or heard
from, completes `Attach:` paths, and `:PostalAgent` opens a chat with an
[ACP](https://agentclientprotocol.com) agent that edits the text for you to
review hunk by hunk.

Needs Neovim 0.10 or newer and `postal` on `PATH`. Recipients come from what
Postal has synced: run `postal` once before.

`:PostalAgent` starts Claude through
[`claude-agent-acp`](https://github.com/agentclientprotocol/claude-agent-acp),
which you install yourself: `npm install -g
@agentclientprotocol/claude-agent-acp`, or a binary from its releases.

## Installation

The plugin is the repository itself, its Lua in [`lua/`](../lua/): install
it with lazy.nvim or `vim.pack` as the [README](../README.md#neovim) shows,
on the release tag of the `postal` you run. From a clone, point lazy.nvim's
`dir` at it instead: `{ dir = "~/src/postal", main = "postal", opts = {} }`.

## Reference

`:help postal`, or [`doc/postal.txt`](../doc/postal.txt), lists the
commands, the options of `setup()` and the keys. `:checkhealth postal` says
what is missing, and whether `postal` is the release the plugin came with.

## Development

`make check` lints and runs the headless smoke check against stub
`postal` and ACP agents.

## License

[MIT](../LICENSE)
