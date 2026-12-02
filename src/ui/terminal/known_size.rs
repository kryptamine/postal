use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use ratatui::layout::Size;

/// The terminal's size as last asked, shared by the backend that draws and
/// the input that sees it resized: crossterm opens `/dev/tty` on every ask,
/// twice a frame otherwise.
#[derive(Clone, Default)]
pub struct KnownSize(Arc<AtomicU32>);

/// Width and height share one word; a terminal of no cells packs to this
/// too, and is asked again each time.
const UNKNOWN: u32 = 0;

impl KnownSize {
    pub fn get(&self, ask: impl FnOnce() -> io::Result<Size>) -> io::Result<Size> {
        let packed = self.0.load(Ordering::Relaxed);
        if packed != UNKNOWN {
            return Ok(unpack(packed));
        }

        let size = ask()?;
        self.0.store(pack(size), Ordering::Relaxed);
        Ok(size)
    }

    pub fn forget(&self) {
        self.0.store(UNKNOWN, Ordering::Relaxed);
    }
}

const fn pack(size: Size) -> u32 {
    let [w1, w0] = size.width.to_be_bytes();
    let [h1, h0] = size.height.to_be_bytes();
    u32::from_be_bytes([w1, w0, h1, h0])
}

const fn unpack(packed: u32) -> Size {
    let [w1, w0, h1, h0] = packed.to_be_bytes();
    Size {
        width: u16::from_be_bytes([w1, w0]),
        height: u16::from_be_bytes([h1, h0]),
    }
}
