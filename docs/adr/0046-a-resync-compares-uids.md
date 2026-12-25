# A resync compares UIDs, not counts

A resync used to search for expunged Messages only when the server held fewer
Messages in the cached range than the Cache did. No UID is ever assigned
inside that range, so equal counts meant that none was gone, as long as the
Cache held every Message there. Once it lacked one, a Message gone from the
server balanced it: the row stayed in the list for good, and the Message
missing never came (issue #470). `CHANGEDSINCE` names neither.

**Every resync sends `UID SEARCH UID first:*`**, from the oldest cached
Message on. A cached UID the answer leaves out is dropped, one between the
cached ones that the Cache lacks is fetched, and one above them is new mail. It
costs about 7 bytes per cached Message, some 50 KB for a Folder of 7000. What
fills a gap notifies of nothing. One flagged `\Deleted` is left out: a move on
a server without UIDPLUS leaves the Message behind that way.

**That answer numbers the Folder**, not the Cache. An `EXPUNGE` names a
sequence number, and the Cache may lack a Message on purpose, as above: counted
over its rows, every number past the gap named the Message after the right one.

**An `EXPUNGE` told amid a resync starts it over**, before anything is written.
A UID command may carry one (RFC 3501 7.4.1), and a search after it leaves the
Message out already, so the open and the answer number the Folder apart.

**A body the server answers nothing for drops its row**, in whichever Folder it
is, once a `UID SEARCH` leaves it out too. A resync there instead would write
new mail the Notifier never hears of.

## Considered options

- **Search only when HIGHESTMODSEQ moved.** Saves the list on a quiet Folder,
  but a Cache already wrong stays so until something changes, and a server
  without CONDSTORE has none.
- **QRESYNC (RFC 7162).** The server names what vanished, but Gmail does not
  list it, and it never names a Message the Cache lost.
