# Performance budget and allocation policy

Postal is meant to feel instant, so the MVP holds measurable targets and a
narrow allocation policy instead of a general "be fast". Timings are checked by
hand on the reference machine, because shared CI runners are too noisy; the
allocation count is deterministic, so it is asserted in CI.

## Budget

Reference: the maintainer's Mac, with a Cache of 10,000 Messages (about 20
times the first-run fetch).

| Target | Budget | Check |
| --- | --- | --- |
| Cold start to a Message List drawn from Cache | ≤ 100 ms | `hyperfine` |
| Keypress to frame (scroll, change selection) | ≤ 16 ms | manual trace |
| Keypress in a Query to narrowed Message List | ≤ 16 ms | manual trace |
| Steady-state RSS after scrolling the whole list | ≤ 30 MB | `/usr/bin/time` |
| `EXISTS` received to new row on screen | ≤ 500 ms | manual trace |
| Allocations per frame in steady state | 0 | CI, `alloc-count` |

- Cold start reads only the visible window of rows from Cache, never the whole
  Inbox. The network is not part of it: an OAuth access token is bought by
  the first connection, after the first frame. Nor is the check of the
  whole Cache, which follows only a session that did not end in order
  (ADR 0021).
- A Folder of 100,000 Messages keeps an `Update::Inbox` within a frame and
  the Message List within 5 MB: its Threads are rows, and only the cards
  around the selection are read (ADR 0022, where the numbers are).
- A Search over 500,000 cached Messages answers a keypress in its Query in
  6 ms on average and holds under 1 MB: an FTS5 index finds at most 500
  candidates, and only the cards around the selection are read (ADR 0023).
- A Preview not yet rendered shows a placeholder; it never blocks a frame.
- Rendered Previews live in a byte-bounded LRU of about 8 MB. The converter's
  transient peak (up to ~14 MB on a 395 KB outlier) is outside the RSS budget
  but must be released. The rendered View's engine runs in a process of its
  own, so its memory is the system's again once the layout is back (ADR 0006).
- Cold start includes asking the terminal for its background: one round trip,
  or 2 s where a terminal answers neither query. Every terminal in use answers
  one of them; given up on sooner, a slow answer would be read as keys.
- IDLE latency is measured from the client receiving `EXISTS`; Gmail's own
  delay is not ours to control.

A red allocation test blocks a release. A timing or RSS regression over 20%
needs an issue that explains it.

## Allocation policy

Hot paths do not allocate in steady state: borrow (`Cow`, `&str` into a read
buffer) and reuse buffers. The hot paths are:

1. the frame loop (layout and drawing);
2. scrolling and selection in the Message List, including reading the row
   window from Cache;
3. parsing IMAP responses (`FETCH`, IDLE);
4. showing an already rendered Preview.

A frame started by a keypress in a Search Query is exempt: matching and
its highlights allocate (ADR 0007). Moving through a narrowed list is not.

An enabled `tracing` event allocates, so hot paths emit nothing at `info` or
above; debug and trace events there are allowed, because the allocation check
runs at the default level.

Everywhere else (Onboarding, config, sync logic, the HTML converter, which runs
off the UI thread and is cached) `clone` is fine when it reads more simply.
Arenas only after a measurement shows the need.

## Check

A test-only Cargo feature `alloc-count` swaps in a counting global allocator;
the binary logs allocations per frame. A pty test scrolls the Message List
through the fake IMAP server and asserts zero allocations per frame. Release
builds keep the system allocator.

The count covers the UI thread only, from the input or Cache read that starts
a frame to the end of its draw; waiting for input and the log writer's thread
are left out. CI runs it as
`cargo test --features alloc-count --test frame_allocations`.
