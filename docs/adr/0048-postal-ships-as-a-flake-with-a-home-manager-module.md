# Postal ships as a flake with a Home Manager module

A Nix user wants postal installed and configured declaratively. Issue #523.

`flake.nix` builds `packages.<system>.postal` from the locked `Cargo.lock`,
and `homeModules.postal` gives `programs.postal`. The package links
nixpkgs' `aws-lc` and `sqlite` rather than building the bundled copies,
because nixpkgs' cargo setup hook asks the `-sys` crates for system
libraries. Tests stay with CI, which needs cargo-nextest and Neovim.
`x86_64-darwin` is left out: nixpkgs 26.11 dropped it, so Intel Macs keep
the release binary.

`programs.postal.settings` is `config.toml` itself, freeform, with the keys
postal reads. Postal already rejects a key it does not know, so typed
options would only copy its schema and lag behind each new setting. Every
account is an `[[account]]`, because postal lends the top-level `[imap]`,
`[smtp]`, `name` and `compose-format` to all of them.

Activation copies `config.toml` in as a regular file instead of linking
it: postal writes the file through a link, and a link into the store is
read-only. Each switch replaces what postal wrote. A link beside it,
`postal/.home-manager`, says the file is the module's: a comment inside
would go when postal removes the key below it. Without the link, the
file stops the switch as a file in the way of a link does, and `-b`
moves it aside. The backup comes before the link and the writes after
it, so a switch that stops halfway can be run again. Empty `settings`
and `secretFiles` leave `config.toml` alone, and Home Manager removes
the link.

Secrets never pass through the store, which anyone can read.
`secretFiles` names a file per address, such as a sops-nix secret, and
activation copies it to `postal/secrets/<address>` at 0600 and sets
`secrets.store = "file"`. A secret not decrypted yet keeps its last copy.
