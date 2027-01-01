# Gmail Labels are read and changed by X-GM-LABELS, through All Mail

A Message on Gmail may have several Labels, and Postal could only swap one
for another by a Move (issue #522). Now it shows a Message's Labels, and
puts them on and takes them off while the Message stays where it is.

**Labels are read from `X-GM-LABELS`**, not from which Folders hold a
Message. The Folder pass brings All Mail whole, but only the newest page of
each Label's Folder (ADR 0032), so an older Message would seem to have none.
The Cache keeps them by `X-GM-MSGID`, once for every copy of a Message.

**Every change is a `UID STORE ±X-GM-LABELS` in All Mail**, on the UID a
search by `X-GM-MSGID` finds. A change waits in a queue of its own, as a
flag's does (ADR 0011), and names a Message by that ID, so no UIDVALIDITY
can strand it. The Messages are looked up 50 to a search, joined by `OR`.
Its Undo is the opposite change. All Mail holds nothing of Trash and Spam,
so Labels are not changed there.

**What the server tells yields to the queue.** Until a change is sent, a
sync of Labels writes it over what it read. A refused one is dropped, and
the Labels of its Message are read again in the same open of All Mail.

**A new Label is a change like any other.** Gmail makes it on the first
`STORE` that names it, in modified UTF-7, so nothing creates it apart. Until
then its queued change lists it in the popup; after the `STORE` the Folders
are listed, and only then does the change leave the queue. A name Gmail
refuses is dropped as any refused change, and a Toast says so. An Undo takes
the Label off the Messages and leaves it in Gmail, where another client may
use it by now.

**Labels are sent between the moves.** Those to Trash and Spam go after
them, as they take the Message out of All Mail. The rest go before: an Undo
of a Delete brings the Message back into it, and a Move out of a Label's
Folder needs the UID there, which goes with the Label.

**A Label taken off takes the row out of its Folder**, into `moved` as a
Move would, marked `by_label` so that no `UID MOVE` is sent for it. An Undo
or a refusal puts the row back. Put back on once the server took it off, the
Message gets a new UID there, and the old row gives way to the new one.

**One background sync of All Mail keeps them current.** It remembers the
mod-sequence up to which the Labels are known, and asks for those changed
since, on connecting and every two minutes. With nothing remembered, after
an upgrade or a new UIDVALIDITY, it reads all of them, a page at a time.
New rows bring theirs along.

It takes turns with the long passes of the fetch connection (ADR 0032), 200
Messages a step, so a Preview waits on one page. A round is one `EXAMINE`,
whose `HIGHESTMODSEQ` says whether anything changed. If so, the UIDs come
first and their Labels a page at a time, as a flag raises the mod-sequence
too and one search on the web may label every Message. The new mod-sequence is
kept after the last page; cut short, the round starts over.

**A Label renamed or deleted elsewhere is read anew.** Gmail raises the
mod-sequence of All Mail for it but of no Message, so `CHANGEDSINCE` names
none. A round that finds the mod-sequence raised lists the Folders first. A
Label gone from the list goes from every Message in the Cache, and if any
had it, the first read starts over and brings the new name.

The first read is the same round with every UID in it, listed by one
`UID SEARCH`, again after a restart. It keeps the mod-sequence from before
its first page and the UID it got down to, so it goes on from there, and
what changed meanwhile is asked for once it ends.

## Measured on Gmail, 2027-01-01

- `STORE +X-GM-LABELS` with an unknown name makes the Label.
- With a name Gmail keeps to itself, such as `Chats` or `Unread`, or one of
  266 characters, `STORE` with `+` or `-` answers `BAD Invalid Arguments:
  Label name is not allowed`. The connection stays usable.
- A Label renamed on the web raised `HIGHESTMODSEQ` of All Mail. Its Message
  kept its `MODSEQ`, and `CHANGEDSINCE` did not name it 90 seconds later.
- A changed Label raises the Message's `MODSEQ`, in the Inbox and in All
  Mail, and `CHANGEDSINCE` names the Message in both.
- IDLE on the Inbox said nothing of it in 25 seconds.
- `X-GM-LABELS` leaves out the Label of the open Folder.
- `STORE -X-GM-LABELS` of the open Folder's own Label answers `OK` and
  changes nothing. From another Folder it works.

## Considered options

- **`UID COPY` to put a Label on, `UID MOVE` to All Mail to take it off.**
  No new item to parse, and Move already does it (ADR 0026), but it reads
  no Labels, and taking one off takes the Message's UID in that Label's
  Folder, which the Cache often lacks. Move and Archive keep `UID MOVE`.
- **`STORE` in the shown Folder.** No search first, but it does nothing for
  that Folder's own Label.
