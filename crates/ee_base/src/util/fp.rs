//! The calling thread's floating-point rounding mode (`UMath.cpp`).
//!
//! The values are float.h's `_RC_*` (0 nearest, 0x100 down, 0x200 up, 0x300 chop). Windows sets them with the C
//! runtime's `_controlfp(mode, _MCW_RC)` as the original; elsewhere they map to `<fenv.h>`'s modes
//! (`fegetround`/`fesetround`, whose values depend on the architecture). The original also set the x87's precision:
//! SSE and NEON have none to set.

/// float.h `_MCW_RC`: the rounding-control bits.
const MCW_RC: u32 = 0x300;

#[cfg(windows)]
mod imp {
    use super::MCW_RC;
    extern "C" {
        fn _controlfp(new: u32, mask: u32) -> u32;
    }
    pub fn rounding() -> u32 {
        // SAFETY: a mask of 0 only reads the control word
        unsafe { _controlfp(0, 0) & MCW_RC }
    }
    pub fn set_rounding(mode: u32) {
        // SAFETY: plain integers; only the rounding bits of the calling thread's control word change
        unsafe { _controlfp(mode, MCW_RC) };
    }
}

#[cfg(not(windows))]
mod imp {
    use std::ffi::c_int;
    extern "C" {
        fn fegetround() -> c_int;
        fn fesetround(mode: c_int) -> c_int;
    }
    /// `<fenv.h>`'s FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO, in `_RC_*` order.
    #[cfg(target_arch = "x86_64")]
    const MODES: [c_int; 4] = [0, 0x400, 0x800, 0xc00];
    #[cfg(target_arch = "aarch64")]
    const MODES: [c_int; 4] = [0, 0x80_0000, 0x40_0000, 0xc0_0000];
    pub fn rounding() -> u32 {
        // SAFETY: reads the calling thread's mode
        let mode = unsafe { fegetround() };
        MODES.iter().position(|&m| m == mode).map_or(0, |i| (i as u32) << 8)
    }
    pub fn set_rounding(mode: u32) {
        // SAFETY: one of the platform's four modes, for the calling thread
        unsafe { fesetround(MODES[((mode & super::MCW_RC) >> 8) as usize]) };
    }
}

/// `UMGetFloatingPointRoundingMode`: the `_RC_*` value.
pub fn rounding() -> u32 {
    imp::rounding()
}

/// Sets the calling thread to round to nearest when it does not: the only mode the game wants and the only one Rust's
/// arithmetic is defined under. The threads ask again on every turn, since a library may have left another one.
pub fn round_to_nearest() {
    if rounding() != 0 {
        imp::set_rounding(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_modes_round_trip() {
        assert_eq!(rounding(), 0);
        for mode in [0x300, 0x100, 0x200, 0] {
            imp::set_rounding(mode);
            assert_eq!(rounding(), mode);
        }
        imp::set_rounding(0x100);
        let down = std::hint::black_box(1.0f32) / std::hint::black_box(3.0f32);
        imp::set_rounding(0x200);
        let up = std::hint::black_box(1.0f32) / std::hint::black_box(3.0f32);
        round_to_nearest();
        assert_eq!(rounding(), 0);
        assert!(down < up, "the mode reaches the arithmetic");
    }
}
