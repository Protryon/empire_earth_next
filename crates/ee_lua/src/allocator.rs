use super::*;
use std::alloc::{alloc, dealloc, realloc, Layout};

// malloc's alignment; Lua needs 8
fn layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size, 16).ok()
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
    if new > old && next > a.limit {
        a.failed.store(true, Ordering::Relaxed);
        return ptr::null_mut(); // Lua collects and tries once more, then raises "not enough memory"
    }
    let b: *mut c_void = match (layout(old), layout(new)) {
        (Some(was), Some(_)) if !block.is_null() => realloc(block.cast(), was, new).cast(),
        (_, Some(layout)) => alloc(layout).cast(),
        _ => ptr::null_mut(),
    };
    if b.is_null() {
        a.failed.store(true, Ordering::Relaxed);
        return ptr::null_mut();
    }
    a.bytes.store(next, Ordering::Relaxed);
    if next > a.peak.load(Ordering::Relaxed) {
        a.peak.store(next, Ordering::Relaxed);
    }
    b
}
