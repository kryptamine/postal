# Postal

A keyboard-driven terminal mail client that reads one or more IMAP mailboxes.

## Language

**Account**:
One mailbox identity Postal reads: an email address at a Provider and its credential. Postal may hold several.
_Avoid_: user, profile, login

**Folder**:
One mailbox on the server, holding Messages; on Gmail, a Label or one of Gmail's own. Postal shows one Folder at a time.
_Avoid_: mailbox, directory

**Label**:
A name the user puts on a Message of a Gmail Account, which may have several at once; `/` in it makes a sub-label. Each is also a Folder, showing the Messages it is on. Gmail's own, such as the Inbox, Starred or Important, are none. It is shown on a tint its top-level name is given once and keeps (ADR 0050). `t` lists the Account's Labels for the Messages a Delete would take, or in Reading for the one under the cursor: `[x]` is on all of them, `[-]` on some. Typing narrows the list, `Tab` ticks, and `Enter` puts the ticked on and takes the others off, or with no tick changed puts on the selected one. A typed name no Label has, in any case, is offered last as a new one: `Tab` ticks it, `Enter` puts it on, and Gmail makes it with the change; an Undo takes it off but keeps it in Gmail. It shows at once and reaches the server once connected. Taken off in its own Folder, the Message leaves that Folder and stays in All Mail. Not in Trash or Spam.
_Avoid_: tag, category, keyword

**Inbox**:
The Folder named `INBOX` of an Account; with one Account, the one every run starts in.
_Avoid_: feed

**Folder Picker**:
A popup over the screen listing every Folder with its Unread count over its total (the total alone when nothing is Unread), and Local Drafts, opened with `f`; with more than one Account, All Inboxes first, then a section per Account headed by its address; typing narrows it, `Enter` shows the chosen Folder. Opened by a Move, it lists only the Account's other Folders, and `Enter` moves there.
_Avoid_: folder list, switcher, sidebar

**Message**:
One email as stored on the server.
_Avoid_: mail, letter, email

**Message List**:
The ordered rows of the shown Folder, one row per Thread, by its newest arrival first. A row names the senders in order of first appearance (the Account as `me`), counts the Messages when more than one, and shows the oldest subject with the newest Snippet and date. Beside the Snippet stand up to two Labels of the Thread's Messages in that Folder, by the last part of their names, then `+N` for the rest; the shown Folder's own is left out. The wheel over it moves its window alone: the selection and the Preview stay, and the next move of the selection brings the window back to it.
_Avoid_: index, table, thread list

**Date Group**:
A run of Message List rows whose newest Message arrived in the same span of local time: Today, Yesterday, This Week (from Monday), Last Week, then each earlier month of this year, then each older year. Each is headed by its name, and the top one's header stays in view while scrolling. A Search has none.
_Avoid_: section, bucket, separator

**Thread**:
The Messages of one conversation, as Gmail groups them by `X-GM-THRID`; on another server, by their root: the first `Message-ID` of `References`, else of `In-Reply-To`, else the Message's own. A Thread never spans Accounts. In the Message List, those in the shown Folder and the Cache, joined in its count by those found in other Folders once it has been read. Unread while any of its Messages in the shown Folder is.
_Avoid_: conversation, chain

**Unread**:
A Message the server has not marked as seen. Postal clears it by a Mark Read.
_Avoid_: new, unseen

**Dwell**:
The selection resting on one Thread for a second after its Preview shows the body; moving on first cancels it.
_Avoid_: hover, linger, debounce

**Mark Read**:
Clearing Unread on every Unread Message of a Thread in its Folder: after a Dwell in the Message List or a Search, at once on entering Reading. It shows at once and reaches the server once connected.
_Avoid_: mark seen, read receipt

**Mark Unread**:
Making a Message Unread again with `U`: the newest of the selected Thread, or the one under the cursor in Reading. It shows at once, and no Dwell starts on that Thread until the selection leaves it and comes back.
_Avoid_: unmark, keep unread

**Star**:
The mark a user puts on a Message to come back to it, `\Flagged` on the server, set and taken off with `*`: in the Message List or a Search, taken off every Message of the selected Thread, or put on its newest when none has one; in Reading, on the one under the cursor; on the Picks, put on each Thread without one, or taken off all when each has one. A `★` stands on the card of a Thread with one in the shown Folder, and by the date in the Preview and Reading. It shows at once and reaches the server once connected.
_Avoid_: flag, favourite, pin, important

**Pick**:
A Thread of the Message List or a Search held for the next Delete, Archive, Move, `t`, `U` or `*` to act on with the others at once: `J` and `K` move the selection down and up, picking every Thread from where the first was pressed to the selection. Each picked card is marked at its left edge, and the hint line counts them. `Esc`, any other move, another Folder, a new Search or Reading drops them, as does the action. A Move and `t` take only one Account's Picks; `U` makes them all Read while any is Unread, else Unread as a Mark Unread does. One Undo takes back the whole action.
_Avoid_: selection (the selection is the cursor), mark, tag

**Trash**:
The Folder the server names for deleted Messages; only a Delete Forever erases a Message for good, and only from here.
_Avoid_: bin, deleted items

**Delete**:
Moving Messages to Trash with `Backspace`: in the Message List or a Search, those of the selected Thread in its Folder; in Reading, the one under the cursor. It shows at once, reaches the server once connected. In Trash it is a Delete Forever.
_Avoid_: remove, erase, trash (as a verb)

**Delete Forever**:
Erasing Messages from the server, with `Backspace` pressed twice in Trash on the same Messages within three seconds: the first press only asks. It shows at once and reaches the server once connected, as a Delete does, but no Undo brings it back (ADR 0012).
_Avoid_: purge, expunge, permanent delete

**Archive**:
Moving Messages, as a Delete takes them, with `e` to the Account's Folder with the archive role (RFC 6154), or by the name `Archive` without one; on Gmail to All Mail, which takes the Inbox label off. It does nothing in that Folder.
_Avoid_: file, done

**Move**:
Moving Messages, as a Delete takes them, with `m` to the Folder the Folder Picker picks among the Account's. Not from All Mail, which holds every Message (ADR 0026).
_Avoid_: file, label (as a verb)

**Undo**:
Taking back the latest Delete, Archive, Move, change of Labels, Draft discard or held Send not yet taken back, with `u`, as many times as this run has made one: the Messages moved return to the Folder they left, the Labels changed are as before, and a discarded Draft or a held Send returns to its preview. A Send SMTP has is never taken back: its Undo is gone, and `u` takes the one before.
_Avoid_: restore, revert

**Preview**:
The body of the newest Message of the selected Thread as Postal shows it: plain text wrapped, HTML in the rendered or the text View, without its Quote. Its header names the sender, muted when it is the Account, and every `To` and `Cc` address with their names, the date at the right, the subject, and its Labels in full, as many as fit on one line, then `+N`. Each unfolded Message in Reading has the same header but the subject.
_Avoid_: reader, viewer, body pane

**Quote**:
The earlier mail a Message that answers another repeats at its end, with the line naming whom it is of: `>` lines, a `<blockquote>`, or all under Outlook's header (ADR 0015). The Preview and Reading leave it out and say so in one line; `z` shows it for that Message, or hides it again, and `$PAGER` and the editor `E` opens always show it. Quoted mail with words after it is no Quote.
_Avoid_: quoted text, citation, trimmed content

**Rendered View**:
How the Preview shows HTML mail by default: laid out as a mail client does, on the terminal cell grid, in the mail's colours moved onto the terminal's background. Images are never fetched.
_Avoid_: HTML mode, rich view, browser view

**Text View**:
How the Preview shows HTML mail after `v`: its text in reading order, wrapped to the pane, styled only by Postal's Theme.
_Avoid_: plain mode, raw view

**Attachment**:
A file a Message carries beside its text: a part sent as an attachment, or a non-text part with a file name; an image the HTML shows by `cid:` is none, and an attached Message counts as one. A row of the Message List whose Thread has one is marked left of its subject, and the Preview, Reading, `$PAGER` and the editor `E` opens name each with its size under the header. `a` opens one in the program the desktop picks for it, `s` saves one to the download directory; either fetches it from the server each time, as it is never cached. `postal attachment save` does so for an agent (ADR 0047).
_Avoid_: file, enclosure

**Invitation**:
A meeting a Message carries in a calendar part, inline or attached. Its card sits over the body in the Preview, Reading and `$PAGER`: the title, when in the local zone (and in the event's own when that differs), how it repeats, where, the link to join by, the organizer and the user's own answer. A cancelled one is marked so; an answer to the user's own invitation is one line, `Alice accepted`. Postal does not answer one: the RSVP links the sender puts in the body do, through Hint mode.
_Avoid_: event, meeting request, calendar invite

**Avatar**:
The tile that starts a card in the Message List: the initials of the newest Message's sender on a tint its address picks, the same on every card and every run (ADR 0039).
_Avoid_: picture, icon, logo

**Snippet**:
The first words of a Message's body, shown under its subject in the Message List.
_Avoid_: preview, excerpt, summary

**Cache**:
Messages kept on disk between runs, so the Message List shows before the server answers. In the background it fills with the newest Messages of every Folder, then every Message of every Folder, Trash and Spam last, and its search index with their bodies; the raw bodies are kept only as the Preview opens them. After a write to disk fails, it lives in memory for the rest of the session.
_Avoid_: store, database, offline copy

**Backfill**:
Fetching the next 500 Messages older than every cached one of an Account, as the selection or the wheel nears the end of the Message List. Rows never leave the Cache to make room. All Inboxes shows rows only down to the latest of the Accounts' oldest cached arrivals, and a Backfill there fetches for that Account.
_Avoid_: pagination, load more, infinite scroll

**Toast**:
A short notice in the right slot of the hint line, shown for three seconds; a new one replaces the old.
_Avoid_: notification, flash, alert

**Notification**:
The desktop's notice of new Unread mail in an Inbox while Postal runs, one per batch: its sender and subject, or how many came and from whom. None for mail the first sync or a Backfill finds, read elsewhere, or sent by the Account. One also says a Release was installed while the terminal had no focus. `notify` says when: while the terminal has no focus (the default), always or never (ADR 0025).
_Avoid_: alert, toast, popup

**Status**:
The connection state in the right slot of the hint line: syncing (the first fetch or a Backfill), updating, fetching what a Reply or a Forward waits on, connecting, or a countdown to the next reconnect. With more than one Account, it shows the worst state among them, named by its address only when the user must act on it (offline, IMAP closed, signed out). Once every Account is live it says `updated just now` for ten seconds, unless the hints need the room. A Toast covers it while shown.
_Avoid_: indicator, banner, connection bar

**Hint mode**:
Entered with `o`: each distinct URL the Preview window shows, or every unfolded body on screen in Reading, gets a label of home-row letters, and typing one opens it. `a` and `s` label the attachments of the selected Message, in Reading of the one at the cursor, the same way. A click opens a link or an attachment without it, and ends it while it is on.
_Avoid_: link mode, follow mode, footnotes

**Highlight**:
Text of a mail marked with the mouse and copied to the clipboard as the button is released: a drag over the header or the body, in the Preview, Reading or the preview of a Draft or an Outbox Message; a double click takes a word or a whole URL, a triple click a paragraph. It copies the lines as the mail has them, without the breaks Postal wrapped them at, borders, labels and the blanks a row ends in, scrolls with the mail, stays within one Message in Reading, and goes at the next click or key.
_Avoid_: selection (the selection is the cursor), copy mode

**Reading**:
The selected Thread filling the screen in place of the Message List, entered with `Enter`: its Messages in the Cache for the shown Folder at once, then on Gmail those All Mail holds in other Folders (never Trash or Spam) as the server answers, oldest on top and newest at the bottom, each folded to one line (sender, Snippet, date) or unfolded to its header but the Subject and its body as the Preview shows it; the border names the Thread's subject, its senders in order of first appearance and the cursor's place, and the Account's own Messages show their sender muted. Until the first fold, two or more folded in a row between the oldest and the newest take one line, `N earlier messages`. An unfolded Message scrolled past its top keeps its header pinned at the top over a rule, until the next Message pushes it up. On entry the newest and every Unread Message are unfolded, and the cursor sits on the oldest Unread, else the newest. An Unread Message from someone else that joins the Thread while it is open unfolds where it falls, the window kept on what it showed, and its header is marked `new` until the cursor reaches it; while it is below the window, the bottom border says `new below · G`. `q` or `Esc` goes back to the list.
_Avoid_: reader, zoom, full view

**Search**:
The Message List narrowed to the Threads holding a Message that matches a typed Query: a word in its sender, subject, Snippet or body starting with each of the Query's words, not a fuzzy match, and each of its operators; each Thread ranked by its best match (ADR 0023, ADR 0031). Bodies match once the background pass has indexed them, and a Thread matched only in a body comes last; the hint line shows how far the index is, as `search index 37% (120,312 of 325,000)` (ADR 0032). A Message the Account sent matches by its recipients' names and addresses too. It matches every Folder of every Account in the Cache but Trash and Spam, unless an `in:` names one, each Message once. What those two hold is listed when nothing else matches, each card naming its Folder; else the last row counts their Threads, as `3 more in Trash and Spam`, and `Enter` on it writes the `in:` that lists them (ADR 0044); a Message whose flags change while it is open stays until the Query does. `/` starts it, a menu over the Query line suggests what its last word can become, `Tab` writing one in, and `Esc` closes the menu, else ends the Search in the shown Folder, on the selected match when that Folder holds its Thread, else where `/` was pressed (ADR 0010).
_Avoid_: filter, find, fzf, lookup

**Query**:
The text typed into a Search: free words, and operators in Gmail's syntax, as `from:ada`, `is:unread`, `in:Trash`, `label:Payments`, `before:2024-01-31` or `-word` (ADR 0031). An unknown operator is searched as words.
_Avoid_: pattern, search string

**Compose**:
Writing a new Message with `c` from the Account of the shown Folder; in All Inboxes, of the selected Thread; with neither, from the first Account: Postal opens `$EDITOR` on a Draft holding its headers, an empty body and the Account's Signature; with more than one Account, its `From` names that Account, which the user may change. An editor that ends in Send sends it; any other exit keeps it in Local Drafts, with no preview. `postal <mailto-url>` composes the same way from a `mailto:` link, its recipients, Subject and body filled in and every other header dropped; with a TUI already open, it writes the Draft beside it and opens only the editor, and the TUI lists the Draft in Local Drafts.
_Avoid_: new mail, write

**Correspondent**:
An address an Account has mail from or has written to, with the name it goes by, as the Cache knows it; those the Account wrote to rank first. On macOS, with `contacts = "macos"`, each address of a person in Contacts is one too, under the name the user gave, ranked below every address with mail. Postal never keeps an address book: Contacts are read anew each time, never copied into the Cache (ADR 0035). The CLI lists them, for an editor to complete a Draft's recipients from.
_Avoid_: contact, address book, recipient

**Reply**:
Writing a Message in answer to one with `r`, from the Account it reached, to its sender, in its Thread, with the Account's Signature above its body quoted: in the Message List the newest of the selected Thread not from the Account, in Reading the one under the cursor. **Reply All** (`R`) adds everyone else it was sent to, but the Account. Once sent, the original is flagged `\Answered`. A Reply to a Message a Draft already answers opens that Draft. While connected, its Draft opens once every body of its Thread the Message List knows is in the Cache, those missing fetched first, so `postal thread show` reads the whole correspondence.
_Avoid_: respond, answer

**Forward**:
Passing a Message on with `F`, from the Account it reached, as a new Thread: the selected Message, in Reading the one under the cursor, below a forwarded-message header naming its From, Date, Subject, To and Cc, its text as sent, an HTML one laid out as text, and the Account's Signature above it. `To` is left for the user, and the Subject gains `Fwd: ` once. Its attachments are fetched first and attached on `Attach:` lines (ADR 0027).
_Avoid_: resend

**Signature**:
The lines an Account ends its Messages with, under a `-- ` line (RFC 3676): `signature` in `config.toml`, or the text file `signature-file` names, `~` the home directory and a relative path beside `config.toml`; at the top level for the Account named there, in an `[[account]]` for that one. Compose, Reply and Forward write it into the Draft, where it is the user's to change; `Enter` on its row under the Account in Settings opens `$EDITOR` on a copy of it, which the plugin's agent can write as it writes a Draft, and takes what the copy holds once the editor exits. In the Preview and Reading, the Signature of a plain-text Message shows muted, down to its Quote; an HTML one shows as the mail lays it out.
_Avoid_: footer, sign-off

**Draft**:
A Message being written, kept on this machine until it is sent or discarded (ADR 0013); the editor's exit after Compose, Reply or Forward, or `q` or Esc in its preview, keeps it for later; `d` there discards it. Its file holds `To`, `Cc`, `Subject` and `Attach` lines, one file attached per `Attach` line, then the body; with more than one Account, Compose, Reply and Forward open it on a `From` line too. `From` names the Account it goes out from: another Account's address there sends it from that one, whose Signature takes the place of the one before once the editor exits, and an address that does not parse or is no Account's refuses its Send with the reason; the files are read once, on Send, into the Outbox. With `compose-format = "markdown"` in `config.toml`, at the top level or in an `[[account]]`, the body is Markdown: Send adds its HTML beside the text as written, the signature, a Quote and a Forward's original kept as written, an image it shows, `![](file)`, a part of the Message the HTML names by its Content-ID, and the preview shows that HTML in the Rendered View, `v` the text (ADR 0036).
_Avoid_: unsent mail, composition

**Local Drafts**:
Postal's own Folder in the Folder Picker, never on the server: every Draft and every Outbox Message, newest first, with its recipients and subject, and its sender, as its `From` names it, when there is more than one Account. A held Send shows how long it has left. `Enter` opens a Draft's preview, or shows an Outbox Message read-only with its last error, and the wheel scrolls either; `Backspace` discards a Draft.
_Avoid_: Drafts (the server's Folder), unsent

**Send**:
Handing a Draft to the server over SMTP, from its preview with `y` or from the editor with the plugin's `:PostalSend` (ADR 0037); one that does not parse opens its preview with the reason. It waits in the Outbox until the server accepts it. It is first held there for `send-delay` seconds in `config.toml`, 10 unless set and none for `0`, while a Toast counts down and `u` takes it back to the Drafts; quit inside that time, it leaves on the next sync.
_Avoid_: submit, deliver

**Outbox**:
The Messages sent but not yet accepted by the server, retried on each sync (ADR 0013).
_Avoid_: queue, pending, spool

**Onboarding**:
The screen that signs an Account in: on a first run, and after `postal login` or Add account in Settings to add one, from the Provider list, then in the browser for Google and Microsoft, by an app-specific password for iCloud, or by the servers, as the domain publishes them, and a password for any other, checked on the server before anything is written. Signing in an address again replaces its secret. `L` and a lost secret skip the Provider list; for a lost secret it shows before the run, once per Account, and `Esc` runs without that Account. A failure is shown there and can be tried again: a sign-in by password opens at the last form typed, everything in it kept.
_Avoid_: setup wizard, registration

**Settings**:
A popup over the screen, opened with `,`, that changes `config.toml` without editing it, each change written at once. A tab per section, switched with `Tab` and `S-Tab`, says what it sets: Accounts, each with its Provider and under it its Signature by its first line, then Add account; Icons, Notify, Mailto and Secrets, each a list of values, the one in effect ticked, `Enter` applying the one selected; Name; and Send, the format of a Draft's body, a list of values, and the seconds a Send is held. Mouse says whether Postal takes the mouse from the terminal (ADR 0045). Mailto also switches whether the system hands `mailto:` links to Postal, and on macOS types a program of the user's own to open them in. `Enter` on a Signature opens `$EDITOR` on it; `d` unlinks an Account after `y`: a Google token is revoked, it leaves the config, its secret and its Cache rows go. A change that the Accounts read at start, the Name, the format, the Send delay, a Signature or the secret store, opens the TUI again when Settings closes.
_Avoid_: preferences, options, config screen

**Unlink**:
Taking an Account out of Postal from Settings: a Google token revoked at Google, which fails without holding it up, then the Account out of `config.toml`, its secret out of its store, its rows out of the Cache. Its Drafts and Outbox Messages stay.
_Avoid_: remove, sign out, log out

**Provider**:
The mail service an Account lives at, which decides how it signs in. Google and Microsoft, signed in through the browser; iCloud, by an app-specific password; or Other, any IMAP/SMTP server, by the servers typed and a password.
_Avoid_: service, host, backend

**All Inboxes**:
The Inbox of every Account in one Message List, by newest arrival, at the top of the Folder Picker and where every run starts when there is more than one Account. Every other Folder belongs to one Account.
_Avoid_: unified inbox, combined inbox, merged view

**CLI**:
Postal's commands run from a shell or by an agent, beside the TUI or without it: `postal <noun> <verb>`, the nouns those of this glossary, each answering in a table, or in JSON with `--json`.
_Avoid_: API, scripting mode

**Release**:
A published version of Postal, built for each supported system and checked against its sha256 and, on macOS, its signature. Putting the latest in place of the running binary installs it; the TUI never calls that updating, the word its Status uses for a sync.
_Avoid_: update, upgrade, new version
