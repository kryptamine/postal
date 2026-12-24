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

## The wheel over the Message List

It moves the window and leaves the selection: with the selection following,
each notch would load another Preview and, after a Dwell, mark mail read
that nobody opened. The next key that moves the selection, a Delete too,
brings the window back to it. Mail that comes or goes meanwhile leaves the
Thread at the top of the window where it is. The cards this needs are ADR
0022's second window. A list that fits whole is never held.

It ends Hint mode, as it moves the links from under their labels.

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
