//! The calamities' C++ glue in Rust (were EECalamity.cpp's `EECalamityIoCall` and the Load/Save frames,
//! EECalamityUpdate.cpp's `EECalamityRun`, EEContagionManager.cpp's `ee_contagion_world`): the saved game's I/O
//! switch of a calamity's record, a class's run over its host (the class, the calamity, the two sounds, the searches'
//! vectors: a C++ `EECalamityUpdateHost` made and deleted around the run, the calamity's members in and out), and
//! the world under the Rust contagion manager. Each C++ call or member is a one-statement case of
//! EEContagionManager.cpp's `EECore11OpC5` ([`super::EeGameCpp`]'s `C11Cal` / `C11Cg` ops).

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use ee_sim::tech::calamity_record::*;
use ee_sim::tech::calamity_update::EeCalamityParams;
use ee_sim::tech::contagion_save::*;
use ee_sim::tech::contagion_store::*;
use ee_sim::tech::ffi::{ee_calamity_start, ee_calamity_stop, ee_calamity_update, EeCalamityHostFfi};

use super::calamity::{ee_gamecpp_calamity_call, ee_gamecpp_calamity_set_state, ee_gamecpp_calamity_state};
use super::calamity_hosts::*;
use super::persistent::Pf;
use super::{h, hd, O, P};

/// `kErrorOK`, `kErrorFailed` (lle_enums.h).
const ERROR_OK: c_long = 0;
const ERROR_FAILED: c_long = 9;

/// The I/O context of one calamity's Load or Save.
struct CalamityIo {
    calamity: P,
    file: Pf,
    loading: bool,
}

/// The loaded or the saved form of a member's Load / Save.
fn either(loading: bool, load: O, save: O) -> O {
    if loading {
        load
    } else {
        save
    }
}

/// The calamity record's I/O (ee_sim calamity_record.rs `EE_CALAMITY_IO_*`): the numbers through the FSFile overload
/// the original called, the members by part.
unsafe extern "C" fn calamity_io_call(ctx: *mut c_void, op: u32, value: *mut c_void) -> c_long {
    let io = &*(ctx as *const CalamityIo);
    let (c, f, l) = (io.calamity, io.file, io.loading);
    let file = f.0 as i64;
    match op {
        EE_CALAMITY_IO_READ_ULONG => f.read_ulong(value as *mut c_ulong) as c_long,
        EE_CALAMITY_IO_READ_LONG => f.read_long(value as *mut c_long) as c_long,
        EE_CALAMITY_IO_READ_FLOAT => f.read_f32(value as *mut f32) as c_long,
        EE_CALAMITY_IO_READ_BOOL => f.read_bool(value as *mut bool) as c_long,
        EE_CALAMITY_IO_WRITE_ULONG => f.write_ulong(*(value as *const c_ulong)) as c_long,
        EE_CALAMITY_IO_WRITE_LONG => f.write_long(*(value as *const c_long)) as c_long,
        EE_CALAMITY_IO_WRITE_FLOAT => f.write_f32(*(value as *const f32)) as c_long,
        EE_CALAMITY_IO_WRITE_BOOL => f.write_bool(*(value as *const bool)) as c_long,
        EE_CALAMITY_IO_RECTANGLE => h(either(l, O::C11CalRectLoad, O::C11CalRectSave), c, &[file]) as c_long,
        EE_CALAMITY_IO_TARGET_LOCATION => h(either(l, O::C11CalTargetLoad, O::C11CalTargetSave), c, &[file]) as c_long,
        EE_CALAMITY_IO_SHAKE_LOCATION => h(either(l, O::C11CalShakeLoad, O::C11CalShakeSave), c, &[file]) as c_long,
        EE_CALAMITY_IO_EFFECT_GENERATION => effect_generations(c, f, l),
        EE_CALAMITY_IO_CLASS => ee_gamecpp_calamity_io_class(c as *mut c_void, f.0 as *mut c_void, l),
        EE_CALAMITY_IO_TARGET_ID => {
            *(value as *mut c_ulong) = unit_id(crate::gamecpp::records::cal_links(c).mTargetUnit as P) as c_ulong;
            ERROR_OK
        }
        EE_CALAMITY_IO_CASTER_ID => {
            *(value as *mut c_ulong) = unit_id(crate::gamecpp::records::cal_links(c).mCasterUnit as P) as c_ulong;
            ERROR_OK
        }
        EE_CALAMITY_IO_TILE_X => ee_gamecpp_calamity_io_tile(c as *mut c_void, f.0 as *mut c_void, l, false),
        EE_CALAMITY_IO_TILE_Y => ee_gamecpp_calamity_io_tile(c as *mut c_void, f.0 as *mut c_void, l, true),
        EE_CALAMITY_IO_EFFECT_HANDLE => h(either(l, O::C11CalHandleRead, O::C11CalHandleWrite), c, &[file]) as c_long,
        _ => ERROR_FAILED,
    }
}

/// The effect generations as `FSLoadVector` / `FSSaveVector` (ee/EEVectorIO.h) read and wrote them: the count, then
/// each `long`; a load appends to the six the construction made; the last read's result, the first write error.
fn effect_generations(c: P, f: Pf, loading: bool) -> c_long {
    use ee_sim::world::unit_arrays::RawArray;
    if loading {
        let mut size: c_ulong = 0;
        let mut result = f.read_ulong(&mut size) as c_long;
        let mut element: c_long = 0;
        for _ in 0..size {
            result = f.read_long(&mut element) as c_long;
            super::records::cal_tail(c).mEffectGeneration.push(element);
        }
        return result;
    }
    let values = super::records::cal_tail(c).mEffectGeneration.as_slice().to_vec();
    let mut result = f.write_ulong(values.len() as c_ulong) as c_long;
    for v in values {
        if result != ERROR_OK {
            break;
        }
        result = f.write_long(v) as c_long;
    }
    result
}

/// EECalamity::Load (`loading`) or Save: the calamity's record read from or written to the saved game (the class by
/// id; target and caster as ids, -1 if none); the first error.
///
/// # Safety
/// `calamity` and `file` are live.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_calamity_io(calamity: *mut c_void, file: *mut c_void, loading: bool) -> c_long {
    let c = calamity as P;
    let mut io = CalamityIo { calamity: c, file: Pf(file as P), loading };
    let ffi = EeCalamityIoFfi { ctx: &mut io as *mut CalamityIo as *mut c_void, call: Some(calamity_io_call) };
    let fields = crate::gamecpp::records::cal_fields(c);
    if loading {
        ee_calamity_record_load(fields, ffi)
    } else {
        ee_calamity_record_save(fields, ffi)
    }
}

/// A class's run's host (game core round 25: Rust's; was ee/EECalamityUpdate.h's C++ `EECalamityUpdateHost`, made
/// and deleted around each run): the class, the calamity, its class's sound and secondary sound (UpdateSound's), the
/// last units-near search, a class step's object for its next step (the cloak's area effect), the steps' tile
/// searches and their own unit searches.
pub struct CalHost {
    pub class: P,
    pub calamity: P,
    pub sounds: [P; 2],
    pub units: Vec<u64>,
    pub pending: P,
    pub tiles: Vec<ee_sim::units::uu_tiles::Tile>,
    pub scratch: Vec<u64>,
}

/// A class's run (`which`: ee_sim calamity_class.rs `EE_CALAMITY_RUN_*`) over its host: the class, the calamity and
/// the two sounds in a new [`CalHost`], the calamity's members read before and written after.
pub fn class_run(which: u32, class: P, calamity: P, params: &EeCalamityParams, sounds: [P; 2], elapsed: f32) -> c_long {
    let mut host =
        CalHost { class, calamity, sounds, units: Vec::new(), pending: 0, tiles: Vec::new(), scratch: Vec::new() };
    // SAFETY: the live calamity; the host lives through the run
    unsafe {
        let mut state = ee_gamecpp_calamity_state(calamity as *mut c_void);
        let ffi = EeCalamityHostFfi { ctx: &mut host as *mut CalHost as *mut c_void, call: ee_gamecpp_calamity_call };
        let r = match which {
            ee_sim::tech::calamity_class::EE_CALAMITY_RUN_START => {
                ee_calamity_start(params, &mut state, &ffi) as c_long
            }
            ee_sim::tech::calamity_class::EE_CALAMITY_RUN_STOP => {
                ee_calamity_stop(params, &mut state, &ffi);
                0
            }
            _ => ee_calamity_update(params, &mut state, elapsed, &ffi) as c_long,
        };
        ee_gamecpp_calamity_set_state(&state, calamity as *mut c_void);
        r
    }
}

/// A unit's `GetUnitID()`, -1 for none (the calamity's target and caster ids)
fn unit_id(unit: P) -> i64 {
    if unit == 0 {
        return -1;
    }
    // SAFETY: the calamity's live unit
    unsafe { (*crate::gamecpp::records::un_rts(unit)).mUnitID as i64 }
}

/// A float's bits as the world answers it.
fn float_bits(v: f32) -> i64 {
    v.to_bits() as i64
}

/// The contagion manager's file I/O (`EE_CONTAGION_IO_*` of the numbers).
///
/// # Safety
/// `value` points at the number of the op's type.
unsafe fn contagion_file(f: Pf, op: u64, value: *mut c_void) -> i64 {
    match op as u32 {
        EE_CONTAGION_IO_READ_ULONG => f.read_ulong(value as *mut c_ulong),
        EE_CONTAGION_IO_READ_LONG => f.read_long(value as *mut c_long),
        EE_CONTAGION_IO_READ_FLOAT => f.read_f32(value as *mut f32),
        EE_CONTAGION_IO_WRITE_ULONG => f.write_ulong(*(value as *const c_ulong)),
        EE_CONTAGION_IO_WRITE_LONG => f.write_long(*(value as *const c_long)),
        EE_CONTAGION_IO_WRITE_FLOAT => f.write_f32(*(value as *const f32)),
        _ => ERROR_FAILED as i64,
    }
}

/// The contagion world's export, out of the generated headers (ee_sim's tech.h declares it: the Rust store calls it).
/// cbindgen:ignore
mod world {
    use super::*;

    /// The world under the Rust contagion manager and helpers (ee_sim contagion_store.rs `EE_CONTAGION_WORLD_*`): each
    /// op the original helper's or manager's statement on the units, functors and calamities by address.
    ///
    /// # Safety
    /// The objects named are live; `io` is what the op says.
    #[no_mangle]
    pub unsafe extern "C" fn ee_contagion_world(op: u32, a: u64, b: u64, c: u64, x: f32, io: *mut c_void) -> i64 {
        use crate::gamecpp::calamity_objects as fo;
        let (pa, ia, ib) = (a as P, a as i64, b as i64);
        match op {
            EE_CONTAGION_WORLD_REFERENCE => ee_gamecpp_contagion_reference(a, b),
            EE_CONTAGION_WORLD_MARK => ee_gamecpp_contagion_mark(a, b, c),
            // the functor's steps by path (calamity_objects.rs)
            EE_CONTAGION_WORLD_INFECT => {
                fo::ee_gamecpp_functor_infect(a as P as *mut c_void, b as P as *mut c_void, c as P as *mut c_void);
                0
            }
            EE_CONTAGION_WORLD_CURE => {
                fo::ee_gamecpp_functor_cure(a as P as *mut c_void, b as P as *mut c_void, c as P as *mut c_void);
                0
            }
            EE_CONTAGION_WORLD_APPLY => {
                fo::ee_gamecpp_functor_apply(a as P as *mut c_void, b as P as *mut c_void, x, c as P as *mut c_void);
                0
            }
            EE_CONTAGION_WORLD_FUNCTOR_UPDATE => {
                fo::ee_gamecpp_functor_update(a as P as *mut c_void, x, c as P as *mut c_void);
                0
            }
            EE_CONTAGION_WORLD_NEAR => ee_gamecpp_contagion_near(a, x, io),
            EE_CONTAGION_WORLD_CAN_INFECT => fo::functor_can_infect(pa, b as P) as i64,
            EE_CONTAGION_WORLD_IMMUNE => ee_gamecpp_contagion_immune(a),
            EE_CONTAGION_WORLD_RANDOM => float_bits(hd(O::C11CgRandom, 0, &[], &[])),
            EE_CONTAGION_WORLD_DISTANCE => float_bits(hd(O::C11CgDistance, pa, &[ib], &[])),
            EE_CONTAGION_WORLD_UNIT => crate::gamecpp::map::world_unit(ia) as i64,
            EE_CONTAGION_WORLD_CALAMITY_CHECKSUM => fo::ee_gamecpp_calamity_checksum(pa as *mut c_void) as i64,
            EE_CONTAGION_WORLD_CALAMITY_INDEX => ee_gamecpp_contagion_calamity_index(a),
            EE_CONTAGION_WORLD_CALAMITY_FUNCTOR => {
                (*crate::gamecpp::records::kl_fields(crate::gamecpp::records::cal_links(pa).mClass as P)).mFunctor as P
                    as i64
            }
            EE_CONTAGION_WORLD_CALAMITY_DUMP => {
                fo::ee_gamecpp_calamity_dump(pa as *mut c_void, b as P as *mut c_void);
                0
            }
            EE_CONTAGION_WORLD_TEXT => h(O::C11CgText, b as P, &[io as i64]),
            EE_CONTAGION_WORLD_FILE => contagion_file(Pf(b as P), a, io),
            EE_CONTAGION_WORLD_CAPTURE => {
                // CONT (TEST ONLY)
                crate::gamecpp::calamity_capture::ee_gamecpp_capture_contagion_event(
                    a as i32 as c_long,
                    b as i32 as c_long,
                    c as i32 as c_long,
                    x,
                    *(io as *const f32),
                );
                0
            }
            _ => h(O::C11CgUnknown, 0, &[]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_float_bits_are_the_unsigned_word() {
        assert_eq!(float_bits(1.0), 0x3f80_0000);
        assert_eq!(float_bits(-0.0), 0x8000_0000);
        assert!(float_bits(-1.0) > 0);
    }

    #[test]
    fn the_member_io_picks_load_or_save() {
        assert_eq!(either(true, O::C11CalRectLoad, O::C11CalRectSave), O::C11CalRectLoad);
        assert_eq!(either(false, O::C11CalRectLoad, O::C11CalRectSave), O::C11CalRectSave);
    }

    #[test]
    fn an_unknown_calamity_io_op_fails_without_a_host_call() {
        let mut io = CalamityIo { calamity: 0, file: Pf(0), loading: true };
        let r = unsafe { calamity_io_call(&mut io as *mut CalamityIo as *mut c_void, 0xffff, std::ptr::null_mut()) };
        assert_eq!(r, ERROR_FAILED);
        assert_eq!(unsafe { contagion_file(Pf(0), 0xffff, std::ptr::null_mut()) }, 9);
    }
}
