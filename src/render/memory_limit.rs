use std::{mem::MaybeUninit, thread, time::Duration};

/// The largest cached mails take under 100 MB, see docs/adr/0006.
const MOST: u64 = 512 << 20;
/// Hostile mail takes a few MB a millisecond.
const EVERY: Duration = Duration::from_millis(5);
/// What `ru_maxrss` counts in.
const UNIT: u64 = if cfg!(target_os = "macos") { 1 } else { 1024 };

/// Ends this process, as a failure, once it takes `MOST` more memory than now.
pub fn keep() {
    // On Linux the peak starts at that of the process that started this one.
    let most = peak().saturating_add(MOST);
    thread::spawn(move || {
        while peak() < most {
            thread::sleep(EVERY);
        }

        // SAFETY: `_exit` takes any status. `exit` would run C++ destructors
        // under the layout still going on the main thread.
        unsafe { libc::_exit(1) }
    });
}

/// The most memory this process has held, in bytes.
fn peak() -> u64 {
    let mut usage = MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: the pointer is to a `rusage` of this frame, valid zeroed too.
    let usage = unsafe {
        libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr());
        usage.assume_init()
    };

    u64::try_from(usage.ru_maxrss).unwrap_or(0) * UNIT
}
