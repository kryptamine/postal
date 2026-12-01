# A notification on macOS comes from Postal.app

macOS shows a notification with the icon of the app that sent it. Sent by
`osascript` it showed Script Editor's, and a click brought nothing forward;
sent as the terminal's `OSC 9` it showed the terminal's, and inside herdr,
which passes no `OSC 9` on, it fell back to `osascript`. Postal already
carries an app, `Postal.app` (ADR 0034), so the app sends them.

## The app

`postal-mailto notify <title> <body> [<program> <argument>...]` asks for
permission the first time, posts one notification through
`UNUserNotificationCenter`, keeping the command in it, and exits. A click
relaunches the app, which runs the command through no shell. The app knows
no terminal and no herdr: Postal hands it `postal bring-forward` with what
the TUI's environment says, and the logic stays in Rust, where a test
reaches it. The app carries `AppIcon.icns`, which `make launcher` draws
from `assets/brand/postal-app-icon-macos-1024.png`.

**Registered before it notifies.** Notification Center keeps the icon it
first finds for a bundle identifier, and never looks again: a new version
does not refresh it. The app therefore calls `LSRegisterURL` on itself
before each notification, so the record Notification Center reads is this
app's.

**A new identifier.** The app was `dev.postalmail.mailto`, which one
development machine had already cached without an icon; it is now
`dev.postalmail.app`. `register` moves the handler it replaced from the
old preferences to the new ones, and Postal re-registers an app that was
the mailto: handler as it replaces it.

## What a click brings forward

`postal bring-forward`, a hidden command, with:

- **`--terminal`**: `__CFBundleIdentifier`, which macOS sets for whatever
  an app starts, the terminal's shell and so Postal included. `open -b`
  brings the app forward, not the window: a terminal's own `OSC 9` did
  focus the window, and is given up for Postal's icon.
- **`--herdr`**: inside herdr, `HERDR_SOCKET_PATH` and the ids of Postal's
  workspace, tab and pane. herdr's CLI focuses a pane by id only when it
  runs an agent, so Postal sends `workspace.focus`, `tab.focus` and
  `pane.focus` to herdr's API socket, one connection each: `pane.focus`
  alone leaves another workspace showing.

## Kept up to date

Postal finds the app at first notification, under a lock as notifications
come on threads of their own. When the binary carries an app whose SHA-256
differs from the one last unpacked, kept in `$XDG_STATE_HOME/postal/
postal-app.sha256` (a file inside the app would break its signature), it
unpacks the carried app over the installed one. A build without the app,
as `cargo build` leaves, uses an installed one as it is, and falls back to
ADR 0025's delivery when there is none. A failure, or permission refused,
is only logged: the user said no to Postal's notifications, and the
fallback would show them anyway.

`setup-mailto` reads whether it is the handler from the app's preferences,
as the app now exists for notifications alone too.

## Considered options

- **`terminal-notifier`**: its `-appIcon` no longer works on current macOS,
  and it is not installed by default.
- **The terminal's `OSC 9` first**: the right window on a click, but the
  terminal's icon, and nothing at all inside herdr.
- **Bumping `CFBundleVersion`** to refresh a cached icon: tried, and
  Notification Center kept the empty one.
