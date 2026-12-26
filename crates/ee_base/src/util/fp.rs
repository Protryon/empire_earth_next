//! The calling thread's floating-point rounding mode (`UMath.cpp`).
//!
//! The values are float.h's `_RC_*` (0 nearest, 0x100 down, 0x200 up, 0x300 chop). Windows sets them with the C
//! runtime's `_controlfp(mode, _MCW_RC)` as the original; elsewhere they map to `<fenv.h>`'s modes
//! (`fesetround`, whose values depend on the architecture). The original also set the x87's precision:
//! SSE and NEON have none to set.

/// float.h `_MCW_RC`: the rounding-control bits.
const MCW_RC: u32 = 0x300;

#[cfg(windows)]
mod imp {
    use super::MCW_RC;
    extern "C" {
        fn _controlfp(new: u32, mask: u32) -> u32;
    }
    pub fn set_rounding(mode: u32) {
        // SAFETY: plain integers; only the rounding bits of the calling thread's control word change
        unsafe { _controlfp(mode, MCW_RC) };
    }
}

// WebAssembly arithmetic always uses round-to-nearest, ties-to-even.
#[cfg(target_arch = "wasm32")]
mod imp {
    pub fn set_rounding(mode: u32) {
        assert_eq!(mode & super::MCW_RC, 0);
    }
}

#[cfg(not(any(windows, target_arch = "wasm32")))]
mod imp {
    use std::ffi::c_int;
    extern "C" {
        fn fesetround(mode: c_int) -> c_int;
    }
    /// `<fenv.h>`'s FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO, in `_RC_*` order.
    #[cfg(target_arch = "x86_64")]
    const MODES: [c_int; 4] = [0, 0x400, 0x800, 0xc00];
    #[cfg(target_arch = "aarch64")]
    const MODES: [c_int; 4] = [0, 0x80_0000, 0x40_0000, 0xc0_0000];
    pub fn set_rounding(mode: u32) {
        // SAFETY: one of the platform's four modes, for the calling thread
        unsafe { fesetround(MODES[((mode & super::MCW_RC) >> 8) as usize]) };
    }
}

/// Sets the calling thread to round to nearest: the only mode the game wants and the only one Rust's arithmetic is
/// defined under. The threads ask again on every turn, since a library may have left another one.
pub fn round_to_nearest() {
    imp::set_rounding(0);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// 1/3 and -1/3 as the thread's mode rounds them: how far each lies from the nearest value, in the last place.
    fn thirds() -> [i64; 2] {
        let third = |sign: f32| std::hint::black_box(sign) / std::hint::black_box(3.0f32);
        [third(1.0), third(-1.0)].map(|v| i64::from(v.abs().to_bits()) - 0x3eaa_aaab)
    }

    #[test]
    fn the_mode_reaches_the_arithmetic_and_goes_back() {
        assert_eq!(thirds(), [0, 0]);
        // down, up, chop: 1/3 lies between 0x3eaaaaaa and 0x3eaaaaab
        for (mode, expected) in [(0x100, [-1, 0]), (0x200, [0, -1]), (0x300, [-1, -1])] {
            imp::set_rounding(mode);
            let found = thirds();
            round_to_nearest();
            assert_eq!(found, expected, "{mode:#x}");
            assert_eq!(thirds(), [0, 0]);
        }
    }
}
