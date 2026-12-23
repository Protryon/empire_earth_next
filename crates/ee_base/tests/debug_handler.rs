//! The developer lines' handler lasts for the process, so it has a test process of its own.

use ee_base::plat_core::{message::debug_output, sim};
use std::ffi::CStr;
use std::sync::atomic::{AtomicU32, Ordering};

static FIRST: AtomicU32 = AtomicU32::new(0);
static SECOND: AtomicU32 = AtomicU32::new(0);

fn first(_: &CStr) {
    FIRST.fetch_add(1, Ordering::SeqCst);
}

fn second(_: &CStr) {
    SECOND.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn the_first_handler_gets_every_line() {
    assert!(sim::debug_handler().is_none());
    debug_output(c"to the debugger or stderr\n");
    sim::set_debug_handler(first);
    debug_output(c"x");
    sim::set_debug_handler(second);
    std::thread::spawn(|| debug_output(c"y")).join().unwrap();
    assert_eq!((FIRST.load(Ordering::SeqCst), SECOND.load(Ordering::SeqCst)), (2, 0));
}
