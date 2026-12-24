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

## Considered options

- **Off by default.** Nobody loses the terminal's selection unasked, but
  nobody finds the mouse either.
- **`EnableMouseCapture`.** One call, at the cost of a frame per cell moved.
