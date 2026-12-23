use termlens::{Key, Screen, Terminal};

/// Sends `Esc` and waits for the screen it leads to: a key read with it in
/// one go is taken for Alt, and the `Esc` is lost.
pub fn escape(t: &mut Terminal, until: impl FnMut(&Screen) -> bool) {
    t.send(Key::Esc).unwrap();
    t.wait_until(until).unwrap();
}
