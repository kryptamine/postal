# A Search counts what Trash and Spam hold

A Search leaves Trash and Spam out unless an `in:` names them (ADR 0010,
ADR 0031), and nothing said so: a Message just deleted looked lost, its
words finding nothing, or only other mail. Their matches still stay out of
the results, where spam would crowd them and the `N` = 500 newest
candidates (ADR 0023), and the Search now says they exist. Issue #388.

## What the Search shows

- **Other matches exist.** The last row of the list reads `3 more in Trash
  and Spam`, naming only the Folders that hold a match. `Enter` on it
  writes `in:trash in:spam` into the Query, for those it named, so what is
  listed is an ordinary Query: it is on the Query line, `Esc` and typing
  work as ever, and the operator is learnt by seeing it. The row is no
  Thread: nothing previews, and no action takes it.
- **No other match.** The matches in Trash and Spam are listed at once.
- A card of a match in Trash or Spam names that Folder at the end of its
  Snippet's row, however the Search came to list it.
- A Query with an `in:`, negated or not, picked its Folders: no row. An
  `account:` narrows the count as it does the results. A Query of no terms
  matches everything, and has no row either.
- The count is of Threads, over every Account the Query reads, by smart
  case as the list ranks (ADR 0023), among the newest `N` matching
  Messages there: past them it reads `500+ more`. So it is the number of
  rows `Enter` then lists.

## The count is off the keypress

Reading the matches of Trash and Spam is the candidates' statement over
other Folders, but where they are few it does not stop at `N`: FTS5 hands
every match of the Query to the join that tells its Folder. Measured with
`sqlite3` on the reference machine, 500,000 synthetic Messages as in ADR
0031, without bodies in the index:

| Trash or Spam holds | Query | Time |
| --- | --- | --- |
| 24,776 Messages, 5% | `a` | 5 ms, stopped at `N` |
| 269 Messages | `a`, 441,288 matches | 220 ms |
| 269 Messages | `the`, 19,550 matches | 28 ms |
| 269 Messages | `unc`, 20,681 matches | 30 ms |

A real Trash is the small one, so the count cannot share the keypress's
16 ms (ADR 0001). Asking FTS5 for each row of Trash instead was worse:
0.7 s for 269 rows and `the`, as a prefix of three letters merges its
terms on every probe.

So a thread of its own counts, on a read-only connection of its own, as the
Correspondents are read (ADR 0031). A keypress only asks; the thread takes
the last Query asked and drops those before it; the event loop looks for
the answer every 20 ms while one is due, and the row appears a frame or a
few after the results. Until the new count is in, the row keeps the last
one, so it does not blink at every letter. A keypress itself gains one
read of the Folders. A Cache in memory (after a failed write) has no second
connection, and its Search no row.

Listing Trash and Spam's matches when there are no others stays on the
keypress, as those rows are the list. Where no word matches elsewhere, FTS5
has only theirs to hand over. Where a filter emptied the results, as in
`the is:unread` with nothing Unread, it reads every match a second time:
the results' own worst case (ADR 0031), once more.

## Trash and Spam whole in the Cache

The Folder pass stopped at their newest page (ADR 0032), so an older
Message there would not be found and the count would be too low. It now
brings both whole, after every other Folder: on Gmail after All Mail. The
body pass indexed what was cached of them already.

Not measured anew; by ADR 0032's figures a Message costs about 4.4 KB of
index with its body, and a page of 100 comes every 1 to 3.7 s. A Trash of
25,000 Messages, 5% of that Cache, adds about 110 MB and 250 pages, 4 to
15 minutes at the end of the first pass.

## Acting on a match in Trash

`Backspace` took a Search never to show Trash. It now asks of the Messages
it would take: all in Trash, it is a Delete Forever, asked twice, as in
Trash itself; else a move to Trash as before, which leaves alone the
Picks already there.

## The commands

`postal message search` and the MCP `message_search` leave Trash and Spam
out as the TUI does, and list their matches when there are no others. With
others, the count is a note beside the rows, `postal: 3 more in Trash and
Spam: add in:trash in:spam to list them`: on stderr, so `--json` on stdout
stays the array it was (ADR 0017), and to an MCP client a second text
beside the first, `structuredContent` unchanged (ADR 0030). A command has
no frame to keep, so it counts every match, uncapped.

## Considered options

- **Trash and Spam among the results.** Nothing to explain, but spam
  crowds every broad Query and takes its share of the `N` candidates.
- **The count on the keypress.** No thread, and the row comes with the
  results, at up to 220 ms a keypress.
- **A flag on the Search rather than operators in the Query.** `Enter`
  would list the matches with the Query untouched, but then two Searches
  with the same Query line show different rows.
- **A notice in the hint line.** No row to select, so nothing to press
  `Enter` on, and the line is already short of room.
- **A field beside the rows in `--json`.** The array would become an
  object, breaking every script that reads it.
