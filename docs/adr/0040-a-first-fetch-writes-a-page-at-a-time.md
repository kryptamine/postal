# A first fetch writes a page at a time

A Folder's first resync, with no sync state in the Cache or after a
UIDVALIDITY change, fetches its newest 500 Messages. It used to send one
`FETCH n:*` and write the whole answer in one transaction, so the Message
List never showed a half-applied resync. On Yandex 213 envelopes took 15 to
44 s, with `Loading Inbox…` on the screen all that while, and a long fetch
seemed to draw `* BYE problems with connection`, which threw it all away
(issue #300).

**Pages of 50, newest first.** The first page, `FETCH n:*`, replaces every
cached row of the Folder and writes the sync state the open saw: UIDVALIDITY,
UIDNEXT, HIGHESTMODSEQ, the counts. The Message List shows it at once. Each
older page, `FETCH a:b` just below the last, is added beneath it as a
Backfill adds rows, leaving that state alone. Only plain `FETCH`es go
between the pages, during which a server sends no `EXPUNGE`, so the
sequence numbers hold. Any other resync still writes in one transaction, and the Folder pass
takes its first page of 100 (ADR 0032) whole.

**The state written with the first page is safe to keep.** It is what the
open saw, before any page was fetched. A later page is fetched after it, so
its flags are at least as new. A Message that arrives meanwhile has a UID at
or past the stored UIDNEXT, and the next resync asks for every UID past the
newest cached one. A flag changed on a written page after the open is past
the stored HIGHESTMODSEQ, so the next resync's `CHANGEDSINCE` brings it.

**A dropped connection keeps the pages written.** The Cache then holds the
newest pages of the Folder, contiguous, under a state that describes them:
the same shape as a Folder whose first fetch took fewer than 500 Messages.
The next resync updates them as any resync does, and does not fetch the
first page again. The rest of the 500 comes as the rest of the Folder
does: a Backfill as the list nears its end, and the Folder pass (ADR 0032).

**Nothing else pages the Folder while its first fetch runs.** The Cache
marks, in memory alone, each Folder whose first fetch is writing its pages.
The Message List asks no Backfill of a marked Folder, the fetch connection
answers one asked before the mark with no rows, and the Folder pass passes
a marked Folder over: each would fetch the pages the first fetch is about
to, and two fetches at once held a Preview behind the second (issue #299).
The list, with its first page of 50 on the screen, would otherwise ask at
once. The mark goes with the fetch, a dropped connection included; the list
asks again if its selection is still near the end.

**No gap below the written pages.** The Folder pass may start its own first
fetch of a Folder just before the sync connection starts one, and each
first page replaces every row. A first fetch therefore stops paging once
the Cache's oldest row is no longer the oldest it wrote: a page below
another's rows would leave a gap, and IDLE numbers the cached rows as the
newest of the Folder, without one (ADR 0008).

`mail::edge_pager` pages below the oldest cached row for the first fetch,
the Backfill and the Folder pass, and holds the first-fetch mark.

**Considered.** Writing the state with the last page, so a half-written
first fetch showed nothing: the Message List would wait for the whole
fetch, as before, and a drop would throw the pages away.
