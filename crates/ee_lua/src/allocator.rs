use super::*;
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
        libc::free(block);
        a.bytes.store(cur.wrapping_sub(old), Ordering::Relaxed);
        return ptr::null_mut();
    }
    let next = cur.saturating_sub(old).saturating_add(new);
    if new > old && next > a.limit {
        a.failed.store(true, Ordering::Relaxed);
        return ptr::null_mut(); // Lua collects and tries once more, then raises "not enough memory"
    }
    let b = libc::realloc(block, new);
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
