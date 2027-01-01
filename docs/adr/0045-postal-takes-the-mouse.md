# Postal takes the mouse from the terminal

A terminal selects over whole screen rows, so a copy takes the Message List
and the borders along with the mail, and a link opens only through Hint mode.
Postal now asks the terminal for the mouse: the wheel scrolls the pane under
the pointer, a click selects a row or opens a link, and a drag highlights text
of the mail and copies it. It is on by default; `mouse = false` in
`config.toml`, or the Mouse tab of Settings, gives the mouse back at once.
Issues #444 to #448.

## What is asked for

Presses, drags and the wheel, in SGR's form (`?1000`, `?1002`, `?1006`).
Never plain movement (`?1003`), which crossterm's `EnableMouseCapture` turns
on too: each cell the pointer crossed would wake the loop and draw a frame
(ADR 0001).

The mouse goes with the terminal: released for `$EDITOR` and `$PAGER`, on
quit, on a panic, and when a session ends. Onboarding does not take it, so
an address, a password or a sign-in link is selected and pasted as in a
shell.

## What the terminal's selection loses

A drag no longer selects in the terminal, only a Highlight in a mail. For the
rest of the screen there is the terminal's bypass key: `Shift` in most,
`Option` in iTerm2, `Fn` in Terminal.app. A terminal that opens the plain URLs
it finds may want the same key for them.

## A Highlight is of the mail, not of the screen

Its ends are rows of the mail, header first, and columns of its text. So it
scrolls with the mail, a drag held past the edge goes on over rows that were
never drawn, and mail that comes in above it in Reading does not move it. The
copy draws each of its rows again, off the screen, by the code that draws the
pane: what is copied is what shows, and a header, a body and a wrapped Draft
need no text of their own. Only the breaks Postal added go.

- **Borders the mail draws carry a mark**, `FRAME`, whatever their colour. The
  glyph alone does not tell: a mail may type `│`. A border between two cells
  copies as a space, one before the text not at all.
- **A drag from the body** does not reach the header while rows are scrolled
  out under it: over the header it scrolls back first. One from the header
  stays there then. Else either would take every row hidden between.
- **A row knows whether it goes on from the one above** (`GoesOn`): the
  spaces the break took the place of, none inside a word, and the columns
  before the line goes on, such as the `>` a quote repeats. The copy joins
  such rows, and the prefix is neither copied nor highlighted. Our own `wrap`,
  which the pane of a Draft uses too, knows it as it breaks a line. html2text
  does not say where it broke one, so the Text View lays the
  mail out a second time, too wide to wrap, and reads its rows off that; a row
  not found there keeps its break. The layout process flags the rows itself
  (`cpp/wraps.cpp`), and only where all the words of both are of one line of
  the mail: columns side by side copy row by row.
- **A word broken over rows is one word**, a URL above all.
- **A resize ends it**: the rows wrap anew.
- It needs no focus, as a drag cannot be the click that only focuses.
- It goes out as OSC 52, so it works over SSH; a terminal that ignores it
  does not say so. herdr shows its own notice, so there is no Toast in it.

## What a click does

- It opens on release, where the press was, with no drag between, so a drag
  is free to highlight. What it opens is what the press was on: mail that
  comes in between may move another link there. The first click of a double
  click opens it too: to wait for a second would slow every click.
- A URL passes the check Hint mode makes, and an attachment is opened as `a`
  does. Nothing is saved, moved, deleted or sent by the mouse: a click on a
  Folder to move mail to only selects it, for `Enter` to move.
- In Hint mode it ends that, as a key that is no label does; so does the
  wheel, which moves the links from under their labels.
- The right button and `Ctrl`+click stay unbound.

## A click on a row

- **In the Message List, a Search and Local Drafts** a click selects and a
  double click does what `Enter` does, on the row the first click selected:
  selecting a card cut short scrolls it into sight, so another may be under
  the pointer by then. In a Search the Query is typed on after a click, as
  after an arrow key.
- **In the Folder Picker and Settings** one click does what `Enter` does.
  Among the Labels `t` lists it ticks, as `Tab` does, for several at once.
  While Settings asks before an unlink, a click on a row or a tab only takes
  the question back. A click outside closes the popup, as `q` or `Esc` does,
  and what is being typed there is lost.
- **After a click that changed what is under it**, one that unfolded a Message
  or took or closed a popup, the rest of a double click does nothing: it would
  copy a word, or select a card, nobody pointed at.
- **The popups' rows scroll as the Message List's do**, the selection left in
  place. A window worked out from the selection would move under a click.

## The wheel over the Message List

It moves the window and leaves the selection: with the selection following,
each notch would load another Preview and, after a Dwell, mark mail read
that nobody opened. The next key that moves the selection, a Delete too,
brings the window back to it. Mail that comes or goes meanwhile leaves the
Thread at the top of the window where it is. The cards this needs are ADR
0022's second window. A list that fits whole is never held.

## Sharing it with herdr

Once a pane's program asks for the mouse, herdr passes on presses, drags and
the wheel and starts no selection of its own there. It keeps the right click
for its menu and `Ctrl`+click for URLs, which is why Postal binds neither.

It also passes on the click that focuses the pane, which would open a link
under it. So while the terminal says it has no focus a click opens nothing,
nor does one pressed within 150 ms of the focus: which of the two comes first
differs, so it is the release that decides. A terminal that never reports
focus has every click taken. The wheel works at once, focused or not.

## Scrolling a Draft

A Draft wraps as a plain Message does, by our own `wrap`, so its rows are
counted, scrolled and copied alike: a quoted line repeats its `>` on each row
and a tab is four spaces. A `Paragraph` of ratatui's wrapped it before, which
says how many rows it takes, behind an unstable feature, but not where it
broke them.

## Considered options

- **Off by default.** Nobody loses the terminal's selection unasked, but
  nobody finds the mouse either.
- **`EnableMouseCapture`.** One call, at the cost of a frame per cell moved.
- **The wheel moving the selection.** No second window to read, but it marks
  mail read by scrolling past it.
