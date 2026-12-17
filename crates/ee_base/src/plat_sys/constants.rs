//! The values of `include/platform/Plat*.h`, the contract the C++ callers compiled against, and the records that
//! cross the C ABI with their layout pinned. The file layer's values are `game_file`'s.

pub const PLAT_WAIT_INFINITE: u32 = 0xFFFF_FFFF;
pub const PLAT_WAIT_TIMEOUT: i32 = -1;
pub const PLAT_WAIT_FAILED: i32 = -2;
pub const PLAT_WAIT_MAX: u32 = 64;

pub const PLAT_THREAD_STILL_ACTIVE: u32 = 259;

#[cfg(test)]
mod tests {
    use super::*;

    // The header's numbers, written out: the C++ callers and the WON library compare against them.
    #[test]
    fn header_values() {
        assert_eq!(PLAT_WAIT_TIMEOUT, -1);
        assert_eq!(PLAT_WAIT_FAILED, -2);
        assert_eq!(PLAT_THREAD_STILL_ACTIVE, 259);
    }
}
