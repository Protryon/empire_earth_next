//! The values of `include/platform/Plat*.h`, the contract the C++ callers compiled against, and the records that
//! cross the C ABI with their layout pinned. The file layer's values are `game_file`'s.

use std::mem::{offset_of, size_of};

pub const PLAT_WAIT_INFINITE: u32 = 0xFFFF_FFFF;
pub const PLAT_WAIT_TIMEOUT: i32 = -1;
pub const PLAT_WAIT_FAILED: i32 = -2;
pub const PLAT_WAIT_MAX: u32 = 64;

pub const PLAT_THREAD_STILL_ACTIVE: u32 = 259;

pub const PLAT_PRIORITY_IDLE: i32 = -15;
pub const PLAT_PRIORITY_LOWEST: i32 = -2;
pub const PLAT_PRIORITY_BELOW_NORMAL: i32 = -1;
pub const PLAT_PRIORITY_NORMAL: i32 = 0;
pub const PLAT_PRIORITY_ABOVE_NORMAL: i32 = 1;
pub const PLAT_PRIORITY_HIGHEST: i32 = 2;
pub const PLAT_PRIORITY_TIME_CRITICAL: i32 = 15;
pub const PLAT_PRIORITY_ERROR: i32 = 0x7FFF_FFFF;

pub const PLAT_AF_INET: u16 = 2;

/// `SockAddrIn`, laid out as Windows' `sockaddr_in`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SockAddrIn {
    pub mFamily: u16,
    pub mPort: u16,
    pub mAddress: u32,
    pub mZero: [u8; 8],
}

const _: () = assert!(size_of::<SockAddrIn>() == 16);
const _: () = assert!(offset_of!(SockAddrIn, mPort) == 2);
const _: () = assert!(offset_of!(SockAddrIn, mAddress) == 4);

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
