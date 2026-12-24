# The Message List holds every Thread's key and reads its cards for the window

The Message List keeps one small row per Thread of the shown Folder in
memory, its key and what orders it, and reads what a card shows (senders,
subject, Snippet, flags, count) from the Cache only for the Threads in the
window around the screen. An `Update::Inbox` rebuilds the rows from the
Cache in one grouped query and reads the window's cards again; nothing is
merged in memory, so the Cache stays the one truth.

## Why

Until now every `Update::Inbox`, `Folders` with a Backfill and `Paged`
read the whole Folder into `Message` values, its Threads found elsewhere
with it, and grouped them into a fresh `Listing`. The cost grows with the
Folder, not with the change. Measured on the reference machine (ADR 0001),
release build, 10,000 Messages in the Inbox through the fake IMAP server:

| What | Count | Worst |
| --- | --- | --- |
| applying one `Update` (`arrive`) during a Backfill to 10,000 | 210 | 25 ms |
| of which the Cache read (`Cache::inbox`, no limit) | 212 | 19–27 ms |
| of which building the `Listing` | 210 | 3 ms |
| a sync write (`state.rs` Backfill) | 19 | 11 ms |

The main query itself takes about 2 ms; the query for Threads found
elsewhere about 10 ms even when it returns nothing; the rest is building
10,000 `Message` values with five owned strings each. At 50,000 Messages a
single Update would cost around 100 ms. Every Message held costs a few
hundred bytes, so a Folder of 100,000 alone would pass the 30 MB RSS
budget. Postal targets any user's mailbox, not the maintainer's.

## The design

- **Rows.** The Message List holds one `ThreadRow` per Thread, newest
  first: its `Key` and its newest Message's arrival and UID, 40 bytes. They
  come from one scan of the shown Folder by arrival, on an index that
  covers it, keeping each Thread's first Message; in All Inboxes each
  Account's rows are merged by arrival (ADR 0014's edge stays). The same
  scan counts the Folder's Messages for its cache edge.
- **Cards.** The window is the rows on screen with a margin of three
  screens either side. Its Threads' Messages, in the shown Folder and
  those elsewhere, are read by the arrival range of its rows in two
  queries and grouped in Rust as before, into the same `Listing`. A card
  is answered when any Message of its Thread is, here or elsewhere.
  Scrolling inside the margin touches no Cache; crossing it reads the
  next window into the same slots, reusing their buffers, so the scroll
  hot path stays free of allocations (ADR 0001): the statements are
  prepared uncached, and `SQLite` gives each date its local offset.
- **A second window for the wheel.** The wheel moves the list and leaves
  the selection (ADR 0045), whose cards the Preview and Reading still need.
  While the rows on screen are outside the window around the selection,
  another is read around them, by the same rule and into slots of its own.
- **The open Thread.** The selection is always inside its window, so its
  stack, with the Messages found in other Folders, comes with the window
  rather than for every Thread on every Update, and Reading needs no read
  of its own.
- **Positions.** The rows are positional, so the selection, `keep` across
  an Update, the scroll offset and "n of total" work as they do now. A
  Thread is found again by a scan of the keys, which costs well under a
  millisecond at 100,000.
- **Updates.** `Update::Inbox` stays "something changed"; `mail` is
  untouched. Rebuilding the rows and the window is cheap enough that no
  delta is needed.
- **Search** keeps its own whole-cache corpus for now: a separate change.

Targets, at 100,000 Messages in one Folder on the reference machine:
an `Update::Inbox` to its frame within 16 ms, and the Message List's
memory within 5 MB.

## Measured

Release build, reference machine, the Inbox seeded in the Cache beside the
fake IMAP server, Threads of three, eight IDLE arrivals each:

| What | 10,000 Messages | 100,000 Messages |
| --- | --- | --- |
| an `Update::Inbox` to its frame | 1.1–5.7 ms (was up to 25) | 9.8–12.0 ms |
| of which the Thread rows | | about 10 ms |
| of which reading the window | | 0.2–0.4 ms |
| a key that crosses the window (`G`, `g`) | ≤ 2.5 ms | ≤ 1.3 ms |
| the rows held | 0.4 MB | 4.0 MB |

A row is 40 bytes; the window holds a few dozen Threads. The scan of the
Folder by arrival is most of an Update at 100,000: `SQLite` steps every
Message, about 80 ns each.

## Considered options

- **Merge deltas into an in-memory list.** `mail` would send what changed
  and the screen would merge it. The cost per Update becomes the change's,
  but the whole Folder stays in memory, past the RSS budget, and every kind
  of write (insert, expunge, flags, Snippets, moves and Undo, Threads
  elsewhere, a UIDVALIDITY reset) needs merge logic that must agree with
  the Cache. A list that silently drifts from the Cache is the worst bug a
  mail client can have. Thunderbird, which updates its view rows in place,
  still rebuilds the thread structure from its database in some cases "to
  avoid array desynchronization".
- **A keyset window only.** Read pages of Threads by key, with nothing for
  the whole Folder in memory. Least memory, but positions, "n of total" and
  jumping to the end need counting queries, and the selection must anchor
  the window. Web clients do this, with the server counting.
- **Coalesce Updates and tune the queries.** Cheap, and it raises the point
  where the budget breaks by perhaps two to three times, but the cost still
  grows with the Folder and the memory with it.
- **A thread of its own for the Cache.** It would free the event loop from
  the sync's writes, which mostly fit the budget already; the reads behind
  the Updates are the screen's own and would still block it.

Mature clients converge on these rows and cards. Thunderbird's
`nsMsgDBView` keeps `m_keys`, `m_flags` and `m_levels` for the whole view
and reads each row's header from the message database when the row is
drawn. aerc keeps every UID of the Folder and fetches the headers of the
visible rows alone. mutt holds every header in memory, and is known to be
slow to open a large mailbox.
