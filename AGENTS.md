# AGENTS.md

Postal is a command-line mail client written in Rust.

## Language rule (mandatory)

**Everything written into this repository is in English**: code comments, commit
messages, log and error messages, documentation, test names, ticket text. Only
the conversation with the user follows the user's language.

## Commit convention (mandatory)

Commits follow [Conventional Commits](https://www.conventionalcommits.org):

```
<type>(<optional scope>): <subject>

<optional body explaining why, wrapped at 72 columns>
```

Types in use: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `chore`. Scope
is an area (`imap`, `smtp`, `cli`), or `deps` for a dependency update, which
is always `chore(deps)`.

- Subject in the imperative mood, lowercase, no trailing period, ≤72 characters
  ("add folder listing", not "Added folder listing.").
- The body explains why; the diff already says what.
- One logical change per commit.
- Commits carry no co-author trailer or attribution line.

## Branches (mandatory)

**Every change reaches `main` through a pull request that passes CI**, merged
by rebase or squash so the history stays linear. Postal is in production and
nothing is pushed to `main` directly; the ruleset in
`.github/rulesets/main.json` rejects such a push. Work on a branch, open a pull
request in the order of [Landing a change](#landing-a-change-mandatory), and
merge it with `gh pr merge --rebase`.
A pull request body follows
[.github/pull_request_template.md](.github/pull_request_template.md): Summary,
Evidence, Merge Danger and the checklist, every section filled and no
attribution line. How to fill each section is in
[.claude/skills/pr/SKILL.md](.claude/skills/pr/SKILL.md), for any agent.
Keep each commit to one thing: a refactor, a feature and a formatting sweep
are three commits.

## Landing a change (mandatory)

**The full gate runs once, over the final code.** Each step may edit what the
later ones check, so keep the order:

1. Write the change and commit it on the branch. While working, run the single
   test file you touch: `cargo nextest run inbox::`.
2. Review the code, if a review is due, and commit its fixes.
3. Run what the change calls for: `make rendered-diff` for the rendered View,
   `scripts/sanitize.sh` for `cpp/` and `vendor/`.
4. Run the `delete-comment` skill with the branch as its scope.
5. Run the gate: `make check`, and `make landing` when `landing/` or
   `assets/brand/` changed. A branch that touches only one of these runs less:
   - `landing/`, `assets/brand/`: `make landing`;
   - `lua/`, `nvim/`, `doc/`: `make nvim` and `cargo nextest run nvim::`;
   - `docs/`, `.claude/`, root `*.md`: nothing.

   A changed shell script adds `make lint-sh` to any of these.
6. After a feature or a bug fix, run `make install`, so the user can try it in
   their own Postal. Then push and open the pull request with the `pr` skill.

- **Mutation tests never hold up a pull request.** The maintainer runs
  `make mutants-diff` locally before merging the release pull request, over
  everything since the last release (ADR 0042). Do not run it for a branch
  unless asked. The pull request that closes the gaps it found takes the
  `mutants` label.
- When a target of the gate fails, fix it and rerun that target, plus
  `make lint` if the fix changed code; the rest stays green.
- After a green gate, an edit to comments alone reruns only the linter of its
  language: `make lint`, `make -C nvim lint` or `make landing`. Docs and commit
  messages rerun nothing. Any other edit reruns step 5.

## Type rule (mandatory)

**A struct field exists only if code reads it.** Protocol payloads carry far more
than Postal needs, and every unread field claims a dependency nothing exercises.
Add a field in the change that reads it, and delete it with its last reader. The
same holds for methods, constants and enum variants.

## Constructor rule (mandatory)

**A named constructor exists when its name says what a literal cannot**: the
type has cases worth naming (`Changes::replacing`, `Changes::update`), or an
invariant the constructor holds. A plain bag of data is built with a literal,
whose field names document the call site; a `new` that takes the fields in
order only hides them.

## File rule (mandatory)

**One Rust file holds one concept: a type with its impls, or one piece of
behaviour.** Split by meaning, and keep the public path stable with `pub use` in
the parent. A trait may share a file with its one production implementation, and
private structs mapping a single document may share one file. No linter checks
this.

## Test rule (mandatory)

**Tests are integration tests through an external boundary.** Only mail servers
are faked, at the protocol level, and the whole behaviour is checked. Cover an
edge case with a short synthetic scenario through the same harness. A unit test
is allowed only for a function with many invariants that is far cheaper to
cover directly; it says so in a comment. See `docs/adr/0002-test-boundary.md`.
`tests/architecture.rs` is the one test that reads the source: it checks the
imports of each layer (`docs/adr/0038-a-test-reads-the-imports-of-each-layer.md`).

## Lint rules (mandatory)

- **Clippy runs `all`, `pedantic` and `nursery` as errors**, with chosen
  `restriction` lints in `Cargo.toml`; complexity thresholds live in
  `clippy.toml`.
- **The C++ in `cpp/` is formatted by `clang-format`** (`.clang-format`).
  `make fmt` formats the Rust, the C++ and the Lua before a commit; the gate
  only checks. `vendor/` keeps upstream's style.
- **`clang-tidy cpp/*.cpp` passes** with `bugprone`, `performance` and
  `modernize` as errors (`.clang-tidy`, flags in `compile_flags.txt`).
- **`make lint-sh` passes after a change to a shell script**, wherever it
  lives: `shellcheck` over every `*.sh` outside `vendor/`. A script without
  that extension is named in the target. `make lint` runs it too.
- **`make -C nvim check` passes after a change to `lua/`, `nvim/` or `doc/`**:
  `stylua` checks the Lua (`.stylua.toml`), and `make smoke` runs
  `nvim/scripts/smoke.lua` in a bare headless Neovim against a stub `postal`
  and a stub ACP agent. `tests/nvim.rs` runs the same check with the real
  binary; both need `nvim`.
- **`make landing` passes after a change to `landing/` or `assets/brand/`**:
  Prettier and ESLint (`landing/eslint/`, a file to a concern), then
  `astro check` and the build of the site, which reads the brand files
  directly. Edit the brand in `assets/brand/tokens.json` and
  `scripts/brand.py`, then `make brand`; see `landing/README.md`.
- **`scripts/sanitize.sh` passes after a change to `cpp/` or `vendor/`**: it
  lays out every cached HTML mail under ASan and UBSan.
- **`cargo deny check` passes** (`deny.toml`): advisories, licenses and sources
  of every dependency. An ignored advisory says why in its `reason`.
- **A review finding a linter could have caught becomes a rule.** Where a lint
  checks it, turn it on in the same change and fix every place it flags.
- A linter exception is `#[expect(..., reason = "...")]`, so it fails once
  nothing trips it; `#![allow]` only for a whole module.

## Comment rule (mandatory)

**A comment is at most three lines**, in every language in the repository, and
it says what is surprising rather than what is visible. A decision that needs a
paragraph goes in `docs/adr/`, with one line in the code pointing at it.

Before writing or editing a comment, read
[.claude/rules/comments.md](.claude/rules/comments.md).

## Help text rule (mandatory)

**A key's description in the `?` popup is one to four plain words a newcomer
understands**: `open in pager`, not `open the Message in $PAGER`.

- A verb and its object, or one word where that is clear: `send draft`, `undo`.
- Lowercase, no articles; only names keep their capitals: `Local Drafts`, `HTML`.
- No glossary terms a user has not met (Pick, Query, Toast), and none of the
  words `GLOSSARY.md` says to avoid.
- Two opposite keys share a row: `next / previous message`.
- No explanations, except a warning that an action cannot be undone:
  `delete (in Trash: forever)`.
- Only keys are listed: what the mouse does is left out.

## Key hints rule (mandatory)

**A popup says on its own last row what its keys do right now**, where the eye
already is: `enter add · tab select · esc cancel`. Every popup does it the same
way, through `key_row.rs`; `label_footer.rs` is the example.

- The words name the result, not the key's role: `save 2 changes`, not `apply`.
- They change with the state: `enter` says `add`, `create and add` or `close`,
  whichever it would do if pressed now.
- A key that does nothing now is left out.
- The hint line at the bottom of the screen belongs to what is under the popup:
  while one is open it stays as it was, muted, and repeats none of its keys.
- What has no box of its own, such as a Search being typed, names its keys in
  the hint line.
- The words follow the help text rule above.

## Rendering rule (mandatory)

**A fix to the rendered View holds for every mail.** A mail a report names is
an example of a class of breakage: reduce it to a minimal HTML repro, fix the
cause in the engine or the container in `cpp/`, and never match the sender,
markup or text of that one mail. `make rendered-diff` lays out the whole cache
before and after; every mail it changes must read better, and the count of
mails that do not fit must not grow. See `docs/adr/0006-rendered-view-engine.md`.

## Spacing rule (mandatory)

**A statement that spans several lines and ends in a brace (`if`, `match`,
`for`, `let ... else`, a struct literal) is followed by a blank line** before
the next statement. rustfmt keeps blank lines but never adds them, and no lint
checks this.

## Working here

- `ARCHITECTURE.md` maps the layers of `src/` and the direction imports go;
  a new module goes in the layer its imports say.
- Search the repository through the `fff` MCP (`.mcp.json`), for file names and
  contents alike. It needs `fff-mcp` on `PATH`.
- Non-trivial work starts from an issue, with scope settled there. Small fixes
  go straight to a commit: a typo, an obvious bug, a dependency bump.
- The commit that finishes an issue closes it: `Closes #N` in the body, and
  its landing on `main` closes the issue. A commit for part of one says `Refs #N`.
- Tests land with the behaviour they cover.
- `make` lists the targets: `make check` is lint, `cargo deny`, tests
  and the Neovim check; `make install` puts a release build where a user
  has it.
- The code is the source of truth, then the docs, then a comment. A doc that
  contradicts the code is a bug in the doc: fix it in the change that found it.

## Agent skills

### Issue tracker

Issues live in GitHub Issues (kryptamine/postal), via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
