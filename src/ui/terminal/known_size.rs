use std::{cell::Cell, io, rc::Rc};

use ratatui::layout::Size;

/// The terminal's size as last asked, shared by the backend that draws and
/// the input that sees it resized: crossterm opens `/dev/tty` on every ask,
/// twice a frame otherwise.
#[derive(Clone, Default)]
pub struct KnownSize(Rc<Cell<Option<Size>>>);

impl KnownSize {
    pub fn get(&self, ask: impl FnOnce() -> io::Result<Size>) -> io::Result<Size> {
        if let Some(size) = self.0.get() {
            return Ok(size);
        }

        let size = ask()?;
        self.0.set(Some(size));
        Ok(size)
    }

    pub fn forget(&self) {
        self.0.set(None);
    }
}
