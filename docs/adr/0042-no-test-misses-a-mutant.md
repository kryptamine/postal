# No test misses a mutant

Coverage says a line ran; it does not say a test would notice the line
change. The tests go through the fake mail servers (ADR 0002), and a
scenario that checks the whole behaviour can pass through code without
asserting its edges: a `<` for a `<=`, a dropped branch, an error mapped
to `Ok(())`. `cargo-mutants` makes those changes one at a time and reports
each one the suite still passes: a missed mutant.

The bar is zero missed mutants, held three ways:

- **`make mutants-diff` runs by hand before a release**, on the maintainer's
  machine. It mutates only the lines changed since the last release tag,
  uncommitted ones included, so new code ships with no missed mutant. A gap
  it finds is closed in a pull request of its own before the release pull
  request merges. `SINCE=origin/main` narrows it to one branch. It writes to
  `target/mutants.out` and leaves `mutants.out/` to a layer run.
- **The code already there is swept a layer at a time**, about two hours of
  `cargo mutants` each, one issue per sweep. A whole run is some 6,900
  mutants, more than a day on one machine.
- **Once every layer is at zero, the layers are run again in full** now and
  then, without `--iterate`. A diff run mutates only changed lines, so a
  weakened test or a change nearby can let a mutant of an untouched line
  through; only a full run sees it.

A missed mutant is one of three things, and each has one answer:

1. **A gap in the tests**: the behaviour changes and no test sees it. Add a
   short scenario through the same harness; a unit test only where ADR 0002
   allows one.
2. **Code nothing needs**: the mutant changes nothing because the code does
   nothing. Delete it, as the Type rule in AGENTS.md asks.
3. **An equivalent mutant**: the behaviour is the same by construction, such
   as a `Display` text or a cache that only saves time. Exclude it in
   `.cargo/mutants.toml` with `exclude_re`, one line saying why.

No list of missed mutants is committed. It names lines, so it drifts with
every edit, and `cargo-mutants` cannot diff against one; the exclusions in
`.cargo/mutants.toml` are the only record. A layer is checked again with
`--iterate`, which skips the mutants a past run caught: minutes, not hours.

The suite waits on timers, and a loaded machine can fail a test on its own,
which counts a missed mutant as caught. A mutant whose outcome looks odd is
run again with `--jobs 1`.

## Considered options

- **Commit `missed.txt` as a baseline.** Line numbers move with every edit,
  so the file churns, and nothing compares a run to it.
- **A score threshold**, such as 90% caught. It lets any one gap through and
  says nothing about which mutants matter.
- **`#[mutants::skip]` on the code.** Adds the `mutants` crate as a
  dependency of the binary for an attribute; `exclude_re` keeps the reason
  in one file.
- **`make mutants-diff` in `make check`.** Each mutant rebuilds and runs
  the whole suite: 19 mutants took five minutes, a feature's branch tens of
  minutes on every check. Periodic full runs, as rust-bitcoin holds its
  bar weekly, catch the same gaps a little later.
- **`make mutants-diff` before every pull request.** What the repository did
  at first: a feature's branch could wait over an hour to merge. One run
  before a release holds the same bar for what users get; the price is that
  `main` can carry a missed mutant between releases.
- **Mutate only in review, by hand.** What the repository did before this ADR:
  `make mutants` ran on a file now and then, and nothing held the result.
