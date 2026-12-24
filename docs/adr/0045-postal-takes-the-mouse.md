# Postal takes the mouse from the terminal

A terminal selects over whole screen rows, so a copy takes the Message List
and the borders along with the mail, and a link opens only through Hint mode.
Postal now asks the terminal for the mouse: the wheel scrolls the pane under
the pointer, and a click opens a link or an attachment. It is on by default;
`mouse = false` in `config.toml`, or the Mouse tab of Settings, gives the
mouse back at once. Issues #444 and #445.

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

A drag no longer selects. Until Postal highlights text itself (issue #446)
only the terminal's bypass key does: `Shift` in most, `Option` in iTerm2,
`Fn` in Terminal.app. So this is not released before that. A terminal that
opens the plain URLs it finds may want the same key for them.

## What a click does

- It opens on release, where the press was, with no drag between, so a drag
  is free to highlight. What it opens is what the press was on: mail that
  comes in between may move another link there.
- A URL passes the check Hint mode makes, and an attachment is opened as `a`
  does. Nothing is saved, moved, deleted or sent by the mouse.
- In Hint mode it ends that, as a key that is no label does; so does the
  wheel, which moves the links from under their labels.
- The right button and `Ctrl`+click stay unbound.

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

A Draft's preview is a wrapped `Paragraph`, and to stop at its last row takes
the count of rows it wraps to. Only ratatui's own wrapping knows it, behind
the feature `unstable-rendered-line-info`. A second wrapping of ours would
have to agree with it on every line. Should the API change, an update of
ratatui fails to compile at its one call, and `Cargo.lock` keeps it until then.

## Considered options

- **Off by default.** Nobody loses the terminal's selection unasked, but
  nobody finds the mouse either.
- **`EnableMouseCapture`.** One call, at the cost of a frame per cell moved.
- **The wheel moving the selection.** No second window to read, but it marks
  mail read by scrolling past it.
