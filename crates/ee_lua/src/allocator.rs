use super::*;
use std::alloc::{alloc, dealloc, realloc, Layout};

// malloc's alignment; Lua needs 8
fn layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size, 16).ok()
}

/// lauxlib.c's LUAL_BUFFERSIZE: a buffer up to it lies on the C stack.
const BUFFER_SIZE: usize = 16 * size_of::<*const ()>() * size_of::<f64>();

impl Memory {
    /// Whether the state may grow to `next` bytes by a request for `new`.
    ///
    /// Lua answers a refusal with a collection and asks again, but for the buffer of a library's function (string.rep,
    /// table.concat): there it raises "not enough memory" at once, whatever garbage lies about. So what may be a buffer
    /// can go over the limit, up to twice of it. The next small request, one of which comes before each buffer, is then
    /// refused until a collection has brought the state below the limit.
    fn allows(&self, new: usize, next: usize) -> bool {
        next <= if new > BUFFER_SIZE { self.limit.saturating_mul(2) } else { self.limit }
    }

    fn refuse(&self, new: usize) {
        // the second time, or an earlier one that did not come again
        if self.refused.swap(new, Ordering::Relaxed) != 0 {
            self.failed.store(true, Ordering::Relaxed);
        }
    }

    /// A refusal that a collection cured is none.
    fn grant(&self, new: usize) {
        if self.refused.load(Ordering::Relaxed) == new && !self.failed.load(Ordering::Relaxed) {
            self.refused.store(0, Ordering::Relaxed);
        }
    }
}

// Rust's global allocator, so that a program chooses one for the VM too (EE-SIM: mimalloc).
// Lua supplies the original allocation and size to the same allocator until close.
pub(super) unsafe extern "C" fn lua_allocate(
    ud: *mut c_void,
    block: *mut c_void,
    old: usize,
    new: usize,
) -> *mut c_void {
    let a = &(*ud.cast::<Data>()).memory;
    let old = if block.is_null() { 0 } else { old }; // then it is the object's type
    let cur = a.bytes.load(Ordering::Relaxed);
    if new == 0 {
        if let (false, Some(layout)) = (block.is_null(), layout(old)) {
            dealloc(block.cast(), layout);
        }
        a.bytes.store(cur.wrapping_sub(old), Ordering::Relaxed);
        return ptr::null_mut();
    }
    let next = cur.saturating_sub(old).saturating_add(new);
    if new > old && !a.allows(new, next) {
        a.refuse(new);
        return ptr::null_mut(); // Lua collects and tries once more, then raises "not enough memory"
    }
    let b = match (layout(old), layout(new)) {
        (Some(was), Some(_)) if !block.is_null() => realloc(block.cast(), was, new),
        (_, Some(layout)) => alloc(layout),
        _ => ptr::null_mut(),
    };
    if b.is_null() {
        a.refuse(new);
        return ptr::null_mut();
    }
    a.grant(new);
    a.bytes.store(next, Ordering::Relaxed);
    if next > a.peak.load(Ordering::Relaxed) {
        a.peak.store(next, Ordering::Relaxed);
    }
    b.cast()
}
