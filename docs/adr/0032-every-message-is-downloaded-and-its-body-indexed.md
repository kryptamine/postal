# Every Message is downloaded, and its body indexed

A Search matched only what the Cache held of a Message: sender, subject,
Snippet and recipients (ADR 0023). A word past the Snippet found nothing,
though the server had it. Desktop clients that search everything, notmuch,
Thunderbird, Apple Mail, download the mailbox and index it themselves;
Postal does the same, so a Search stays in process (ADR 0007), matches
bodies, and works offline. Issue #157.

## The long passes in turn

Once the pass over Sent is done, the fetch connection's `SpareWork` runs
the long passes, a step each in turn, so none waits on another to end:
every Folder whole into the Cache, the bodies the index lacks, the
envelopes the Correspondents are learnt from (ADR 0031), and on Gmail the
Labels (ADR 0049).

## The Folder pass

- On its first step it lists the Folders. On Gmail it walks All Mail,
  which holds every label's Messages once, then Trash and Spam, which All
  Mail leaves out; elsewhere it walks every Folder, Trash and Spam last. A
  Search counts what those two hold (ADR 0044), which the pass first left
  at their newest page.
- A Folder never synced gets its newest 100 Messages, `EXAMINE`d: this
  connection never stores a flag.
- Then, a step at a time, the 100 Messages older than every cached one, as
  a Backfill does, until the server has nothing older. A Preview waits on
  one such page at most.
- The Inbox is left to the sync connection until its first sync has
  written a page, which that connection starts with, and any Folder is
  left while the sync connection's first fetch still writes its pages
  (ADR 0040). Fetched by both at once, the Inbox held a Preview behind the
  second fetch: 15 s on Yandex for 213 Messages, and Yandex dropped a
  connection after (issue #299). While no Folder left can be taken, the
  pass looks again every 5 seconds.
- A Folder the server refuses to give is passed over.
- It runs once per connection; only the shown Folder is kept fresh after,
  by IDLE (ADR 0008). Moves and expunges in another Folder reach the Cache
  and the index when it is next shown.

## The body pass

- A batch is the 20 newest Messages whose body the index lacks, all in the
  Folder of the newest one. Trash and Spam are indexed too, so counting
  what is left reads the partial index alone; a Search still lists them
  only for an `in:`, or when nothing else matches (ADR 0044). Their text parts (ADR
  0024) are fetched with `BODY.PEEK[n]<0.32768>`: past 32 KiB a body is
  mostly quoted history. Attachments are never fetched.
- Each batch is one Cache write, in its own transaction, so the sync
  connection's writes never wait long behind it.
- A request (a Preview, a Reply, a Backfill) waits on one batch at most:
  the queue is read after every batch, and requests go first.
- A Message still without a Snippet gets it cut from the same fetch.
- A Folder that does not open is passed over until the next connection:
  its Message, the newest, was asked for again each time, and no other
  Folder was indexed.
- Once no body is left, the pass looks again every 5 seconds, for mail
  IDLE brought, a Backfill or a resync wrote.
- Gmail's `[OVERQUOTA]` rests the pass for a day. A batch refused for
  another reason is indexed without its bodies, or the pass would ask for
  it forever. `[THROTTLED]` is an outage: the connection backs off and
  reconnects, and the passes start again from what the Cache holds.

## Progress

While a Search is open, its hint line shows how far the index is after the
Query, `search index 37% (120,312 of 325,000)`, until it is whole. Indexed
are the cached Messages with their body; the total adds to every cached
Message what the server last counted in each walked Folder past the rows
cached there, so the share does not fall back as the Folder pass brings
rows. A Folder never synced counts once its first fetch counts it.

Counting reads the partial index and every row's Folder once, 22 ms at
500,000 (84 ms if Trash and Spam were left out of the body pass, which is
why they are indexed). So it is counted every 5 seconds
at most while a pass runs, and at once when the passes end.

## Ranking a match in a body

FTS5 finds the candidates and nucleo ranks them by the card's text (ADR
0023), and what nucleo did not match was dropped. A Message matched only in
its body has no card text to match, so a Thread nucleo cannot score now
comes after every scored one, newest first. Smart case still holds: a
Thread nucleo matches ignoring case, but not as typed, is dropped. Case is
not known of a body, so `Zeppelin` also finds `zeppelin` there.

## The index

A body is the seventh column of the contentless `message_text`, matched by
a word without an operator. Neither its text nor the raw body is kept: the
raw bodies stay the Preview's ~200 MB LRU (ADR 0005). So an index entry
cannot be rewritten with its body, and `message.bodied` says whether the
entry holds it:

- Any rewrite of the entry (a new row, a changed Snippet or sender, a Move,
  a UIDVALIDITY change) leaves it without the body and `bodied` at 0, and
  the pass fetches the body again.
- A Message Gmail files under several labels shares one body key (ADR 0005),
  `X-GM-MSGID`, and each copy is indexed from one fetch. Elsewhere no
  two rows share one.
- A row replaced while its batch was on the wire, with another body key,
  is left for the next batch.
- `message_unbodied`, a partial index, finds the next batch without
  reading the indexed rows.

A negated word, `-word`, now leaves out a Message with it in its body too.

The `prefix` indexes now hold one and two characters, not up to four: a
word of three or more is a range scan of the terms.

## Measured

`sqlite3` on the reference machine: 500,000 synthetic Messages as in ADR
0023, words of a dictionary at Zipf frequencies, each body as many words as
one of 117 real bodies sampled (mean 290 words, 1.3 KB of synthetic text,
about 3.1 KB of real), reading the newest 500 candidates:

| Index | Size | Build | Slowest Query |
| --- | --- | --- | --- |
| no bodies, `prefix = '1 2 3 4'` (before) | 614 MB | 35 s | 0.5 ms |
| bodies, `prefix = '1 2 3 4'` | 3.7 GB | 251 s | 0.3 ms |
| bodies, `prefix = '1 2'` (as built) | 2.2 GB | 142 s | 21 ms (`the inv`) |
| bodies, no `prefix` | 1.3 GB | 90 s | 2.9 s (`a`) |

Real mail has longer words and a wider vocabulary, so expect 1–1.5 times
these sizes. Keeping the text beside the index would add 0.65 GB here.

## Considered options

- **The server's search (`UID SEARCH`, Gmail's `X-GM-RAW`).** No download,
  but a round trip per Query, no fuzzy ranking, nothing offline, and it
  would only matter until the download ends.
- **The text kept in the Cache.** An entry could then be rebuilt without a
  fetch, at about 1.5 GB more on a large real mailbox.
- **`prefix = '1 2 3 4'` as before.** A millisecond faster on short words,
  for 1.5 GB more.
- **Bodies only as the Preview fetches them.** Free, but a Search would
  depend on what was once opened.

## Amendment: the newest page of every Folder first

On Gmail the pass walked All Mail alone, and elsewhere it left out Trash and
Spam, so a label, Trash or Spam opened for the first time waited on its
first fetch: 22 s for Trash on a fresh Gmail Cache. Before walking anything
whole, the pass now fetches the newest page of every listed Folder, Trash,
Spam and every Gmail label included, so a first open lists what the Cache
already holds and only resyncs past it.

A label's page is downloaded a second time in All Mail, and Trash's and
Spam's pages join the body pass as anything cached does: at most 100
envelopes a Folder, against a wait on every first open. Past its newest page
a Folder is walked whole only as the Folder pass says above.

These pages go before the long passes take turns: in turn with them each
waited on a body batch and an envelope step, one Folder every 3.7 s on
Gmail, a minute for 17. Back to back, one comes about every second.

## Amendment: a renumbered Folder is cached anew

A cached UID names its Message only while the Folder keeps its UIDVALIDITY.
The sync connection notices a new one when it opens the Folder it shows, so
a Folder nobody opened stayed cached under dead UIDs: its bodies could not
be fetched, and the Folder pass took it for whole.

Every fetch by a cached UID now compares the two (`mail::cached_uids`) and
refuses on a mismatch. After each step the fetch connection compares its open
Folder with the Cache, whichever work opened it, and `mail::passes::refetch`
then puts the newest page in place of the old rows, ahead of the other
passes. It does so for the shown Folder as well, as the fetch connection does
not know which one that is; the Message List holds that one page until the
walk or a Backfill brings the rest, and the sync connection selects the
Folder again at its next announcement.

The sync connection may be the one to replace the rows, so the Cache notes
each Folder it cached under a new UIDVALIDITY. The fetch connection takes the
note: it walks and indexes the Folder again, and the screen forgets the old
UIDs. A Folder the server will not open is left to the
next `LIST`: a refusal may pass, and its rows would be lost. One whose
newest page is refused waits for the next connection: still open, it would
be found renumbered again at once.
