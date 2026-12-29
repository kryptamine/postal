# Contributing

Thanks for wanting to help. Postal is young and has one maintainer, so a short
conversation first saves both of us work.

## Before you write code

Propose a feature with the
[feature request form](https://github.com/kryptamine/postal/issues/new?template=feature.yml);
the scope is settled on that issue. Anything beyond a typo or an obvious bug
needs an issue first: a pull request without one may be closed and turned into
one. Wait for the maintainer to agree on the scope before you start.

Security problems go to [SECURITY.md](SECURITY.md), never to a public issue.

## Building

You need Rust 1.98+ and a C++17 compiler; Neovim for the plugin's checks.

```sh
make          # list the targets
make demo     # Postal over a demo mailbox, no account needed
make check    # lint, cargo deny, tests, the Neovim check
make install  # a release build where a user has it
```

`make check` needs `cargo-nextest`, `cargo-deny`,
`clang-format`, `clang-tidy`, `shellcheck`, `stylua` and `nvim` on `PATH`. A change to
`landing/` also needs `make landing` (Node and pnpm).

`make mutants-diff` (needs `cargo-mutants`) mutates the lines changed since the
last release and fails on any change no test notices. It is slow, so no pull
request waits for it: the maintainer runs it before a release.
`make mutants FILE=src/...` does the same for a whole file, and `make coverage`
(`cargo-llvm-cov`) shows the lines no test runs. See
[ADR 0042](docs/adr/0042-no-test-misses-a-mutant.md).

## The rules

[AGENTS.md](AGENTS.md) holds the rules every change follows, for people and
coding agents alike. The ones a review checks first:

- **Tests go through an external boundary**: the mail servers are faked at
  the protocol level, and the whole behaviour is checked. See
  [ADR 0002](docs/adr/0002-test-boundary.md).
- **One file holds one concept**, and a struct field exists only if code reads
  it.
- **A comment is at most three lines.** A longer decision goes in
  [`docs/adr/`](docs/adr/).
- [ARCHITECTURE.md](ARCHITECTURE.md) says which layer a new module belongs in.

## Code written with an AI agent

Agents are welcome here, and `AGENTS.md` is written for them too. You answer for
the result: read every line, run it, and be able to explain it in review. A pull
request its author cannot explain is closed.

## Commits and pull requests

Fork the repository, work on a branch of your fork and open the pull request
against `main`. On your first one, CI waits for the maintainer to approve the
run.

Commits follow [Conventional Commits](https://www.conventionalcommits.org):
`feat(imap): add folder listing`, imperative and lowercase, with a body that
says why. One logical change per commit; a refactor and a feature are two.

Every change reaches `main` through a pull request that passes CI. "Landing a
change" in [AGENTS.md](AGENTS.md) gives the order of the checks before it. Put
`Closes #N` in the commit that finishes an issue.

## License

By contributing you agree that your work is licensed under the
[MIT License](LICENSE).
