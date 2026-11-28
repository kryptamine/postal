use crate::mail::held;

/// Whether the event loop ends for a TUI in another terminal: as soon as
/// it is asked and no Send is under way. A Send ends within SMTP's own
/// limit; cut short, it would go out again from the other TUI.
pub fn due() -> bool {
    held::released() || (held::leaving() && !held::sending())
}
