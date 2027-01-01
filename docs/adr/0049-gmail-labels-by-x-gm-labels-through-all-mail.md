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
can strand it. Its Undo is the opposite change. All Mail holds nothing of
Trash and Spam, so Labels are not changed there.

**One background sync of All Mail keeps them current.** It remembers the
mod-sequence up to which the Labels are known, and asks for those changed
since, on connecting and every two minutes. With nothing remembered, after
an upgrade or a new UIDVALIDITY, it reads all of them, a page at a time.
New rows bring theirs along.

## Measured on Gmail, 2027-01-01

- `STORE +X-GM-LABELS` with an unknown name makes the Label.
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
