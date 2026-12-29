---
name: delete-comment
description: "Audit the code comments of a path or of the whole repository: delete the ones that only restate the code or have gone stale, file an issue for each one that excuses a hack, and move a decision into an ADR. Use when asked to audit, prune or clean up comments, or to run /delete-comment."
---

# Delete comment

Audit every comment in the scope named: a path, a layer of `src/`, the whole
repository, or the branch, which is only the comments that
`git diff origin/main...HEAD` adds or changes. With no scope given, ask for one. `vendor/` keeps
upstream's comments and is never in scope.

Read [AGENTS.md](../../../AGENTS.md) and
[.claude/rules/comments.md](../../rules/comments.md) first: they say which
comments earn their place, and this skill removes the rest.

## Sort each comment

Treat a run of adjacent comment lines as one comment. Put it in exactly one
of these classes.

- **Tautology**: restates what the code, its name or its signature already
  says; names who calls it or when. *Delete it.*
- **Stale**: names a function, field, file, issue state or behaviour that is
  no longer true. Check the claim against the code before deciding. *Delete
  it.* If the code is wrong and the comment right, report it instead.
- **Excuse**: explains away a shortcut, a duplicate, a magic value with no
  source, a "for now", a known wrong case. *Delete it and record an issue*
  (see below).
- **Guard**: stops a reader "fixing" the code and breaking it: a measured
  value, a protocol or server constraint, an ordering that matters, a case
  that looks unhandled and is not, a `// SAFETY:` comment, a test comment
  saying what behaviour the case protects. *Keep it*, trimmed to three lines.
- **Decision record**: a design choice whose reasons span modules or need a
  paragraph. *Move it to an ADR* (see below) and leave one line pointing at
  it, or nothing if the code reads plainly without it.

When torn between Tautology and Guard, ask: would a capable reader who has
never seen this file break something without it? No means Tautology.

A doc comment a lint requires stays: `# Errors`, `# Panics`, `// SAFETY:`.

## Change comments only

Never change code, formatting or blank lines around code in this pass. A
deleted comment takes its own lines with it, nothing more. If the deletion
leaves two blank lines in a row, keep one.

## Excuses become issues

Gather every Excuse before filing anything. Group the ones that share a
cause into one issue. For each issue, state the hack, where it lives
(`path:line` at the commit before the deletion), why it is a hack, and what
a fix would look like. File them as `docs/agents/issue-tracker.md` says,
labelled `needs-triage`. Check `gh issue list --search` for one already open
first.

## Decisions become ADRs

Read [docs/agents/domain.md](../../../docs/agents/domain.md) and the latest
ADR in `docs/adr/` for the format. Take the next free number. One ADR per
decision; several comments on one decision become one ADR. Before writing a
new one, check whether an existing ADR already holds the decision: then add
to it, or just point at it.

## Commit

One commit per kind of change, each in the Conventional Commits form of
AGENTS.md:

1. `docs(adr): ...` per new ADR, with its pointer comments.
2. `refactor: delete comments that restate the code` for the deletions, its
   body listing the counts per class and `Refs #N` for each Excuse issue.

Before the commit run only the linter of each language touched: `make lint`
for Rust, C++ and shell, `make -C nvim lint` for Lua, `make landing` for the site.
Never run the tests or `make check` for this pass: a comment changes no
behaviour. With the branch as scope, skip the linters too when `make check`
is still to come, as the order in AGENTS.md has it.

## Report

Give the user the counts per class, the lines removed
(`git diff --shortstat`), the issues filed and the ADRs written.
