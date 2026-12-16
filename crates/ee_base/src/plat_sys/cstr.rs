//! C string helpers of the tests.

/// `strncpy` of a string without its terminator: at most `dst.len()` bytes copied, the rest of `dst` zero-filled. The
/// result is terminated only when `src` is shorter than `dst`, as `strncpy`.
pub fn strncpy(dst: &mut [u8], src: &[u8]) {
    let n = src.len().min(dst.len());
    dst[..n].copy_from_slice(&src[..n]);
    dst[n..].fill(0);
}

#[path = "cstr_tests.rs"]
mod tests;
