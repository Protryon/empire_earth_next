//! The persistent helpers' file layer (game core lane, round 9): an `FSFile`'s typed reads and writes with the
//! overload the C++ called, each one case of EESaveLoad.cpp's `EECore9OpC` ([`super::EeGameCpp`]'s lane C section).
//! A value crosses by its address (a member's, as the C++ read into it, or a Rust local's), so the bytes in the file
//! are the C++'s own: `unsigned long` and `long` as 4 bytes on every data model (FSFile's `Read(long&)` and
//! `Write(const long&)`), `float`, `bool`, `unsigned short`, `signed char`, `unsigned char` as themselves.
//!
//! The bodies over it: [`super::persist_world`] (EEPWorldHelper.cpp), [`super::persist_save`] (EESaveLoad.cpp,
//! EEGameStateLoader.cpp), [`super::persist_parts`] (the players', header's, multiplayer, calamity and checksum chunks).

use std::ffi::{c_long, c_ulong, c_void};

use ee_base::math::types::Ge3DPoint;
use ee_render::geval::values::{ee_ge_3d_point_load, ee_ge_3d_point_save};
use ee_render::gfx::ffi_manager::EeGfxEffectManager;

use super::persist_save::{
    PS_TAG_CALAMITIES, PS_TAG_CAMERA, PS_TAG_CHECKSUM, PS_TAG_EFFECTS, PS_TAG_ENVIRONMENT, PS_TAG_MAP,
    PS_TAG_MULTIPLAYER, PS_TAG_PLAYERS, PS_TAG_SCENARIO, PS_TAG_SEED, PS_TAG_WORLD,
};
use super::{h, O, P};

/// `kErrorOK`.
pub(super) const PF_OK: i64 = 0;
/// `kErrorFailed`.
pub(super) const PF_FAILED: i64 = 9;
/// `kErrorBeyondEnd`.
pub(super) const PF_BEYOND_END: i64 = 0xa;

/// An `FSFile*` (any of its kinds: the memory file of a save, a file spec).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pf(pub P);

fn at<T>(v: *const T) -> i64 {
    v as usize as i64
}

impl Pf {
    /// `Read(unsigned long&)`
    pub fn read_ulong(self, v: *mut c_ulong) -> i64 {
        h(O::PfReadULong, self.0, &[at(v)])
    }
    /// `Read(long&)`
    pub fn read_long(self, v: *mut c_long) -> i64 {
        h(O::PfReadLong, self.0, &[at(v)])
    }
    /// `Read(unsigned short&)`
    pub fn read_u16(self, v: *mut u16) -> i64 {
        h(O::PfReadU16, self.0, &[at(v)])
    }
    /// `Read(signed char&)`
    pub fn read_i8(self, v: *mut i8) -> i64 {
        h(O::PfReadI8, self.0, &[at(v)])
    }
    /// `Read(unsigned char&)`
    pub fn read_u8(self, v: *mut u8) -> i64 {
        h(O::PfReadU8, self.0, &[at(v)])
    }
    /// `Read(float&)`
    pub fn read_f32(self, v: *mut f32) -> i64 {
        h(O::PfReadF32, self.0, &[at(v)])
    }
    /// `Read(bool&)`
    pub fn read_bool(self, v: *mut bool) -> i64 {
        h(O::PfReadBool, self.0, &[at(v)])
    }
    /// `Read(char*, length, read)`: the result and the count read
    pub fn read_chars(self, out: *mut u8, len: c_ulong) -> (i64, c_ulong) {
        let mut read: c_ulong = 0;
        let r = h(O::PfReadChars, self.0, &[at(out), len as i64, at(&mut read as *mut c_ulong)]);
        (r, read)
    }
    /// `Write(const unsigned long&)`
    pub fn write_ulong(self, v: c_ulong) -> i64 {
        h(O::PfWriteULong, self.0, &[at(&v)])
    }
    /// `Write(const long&)`
    pub fn write_long(self, v: c_long) -> i64 {
        h(O::PfWriteLong, self.0, &[at(&v)])
    }
    /// `Write(const unsigned short&)`
    pub fn write_u16(self, v: u16) -> i64 {
        h(O::PfWriteU16, self.0, &[at(&v)])
    }
    /// `Write(const signed char&)`
    pub fn write_i8(self, v: i8) -> i64 {
        h(O::PfWriteI8, self.0, &[at(&v)])
    }
    /// `Write(const unsigned char&)`
    pub fn write_u8(self, v: u8) -> i64 {
        h(O::PfWriteU8, self.0, &[at(&v)])
    }
    /// `Write(const float&)`
    pub fn write_f32(self, v: f32) -> i64 {
        h(O::PfWriteF32, self.0, &[at(&v)])
    }
    /// `Write(const bool&)`
    pub fn write_bool(self, v: bool) -> i64 {
        h(O::PfWriteBool, self.0, &[at(&v)])
    }
    /// `Write(const char*, length, written)`
    pub fn write_chars(self, data: &[u8]) -> i64 {
        let mut written: c_ulong = 0;
        h(O::PfWriteChars, self.0, &[at(data.as_ptr()), data.len() as i64, at(&mut written as *mut c_ulong)])
    }
}

/// A C++ `std::vector<long>` the Rust made (`std::vector<long>` ops of lane C), deleted when it goes.
pub struct Longs(pub P);

impl Longs {
    pub fn new() -> Longs {
        Longs(h(O::LcLongVecNew, 0, &[]) as P)
    }
    pub fn to_vec(&self) -> Vec<c_long> {
        let n = h(O::LcLongVecSize, self.0, &[]) as usize;
        (0..n).map(|i| h(O::LcLongVecAt, self.0, &[i as i64]) as c_long).collect()
    }
}

impl Default for Longs {
    fn default() -> Self {
        Longs::new()
    }
}

impl Drop for Longs {
    fn drop(&mut self) {
        h(O::LcLongVecDelete, self.0, &[]);
    }
}

/// A Rust callback the loaded game runs at its first tick (`EEAfterLoad`): `run(data)`, which owns `data`.
pub fn after_load(run: extern "C" fn(usize), data: usize) {
    h(O::PvAfterLoad, 0, &[run as usize as i64, data as i64]);
}

// ------------------------------------------------------------------------- the saved-game persistents by kind
// (player/tech round 10: was EESaveLoad.cpp's EEPersistentCall, a C++ switch on the tag over these bodies)

/// `EEPTGeneric<unsigned long>` (ee/EEPersistentTemplates.h): the seed chunk.
#[repr(C)]
struct SeedChunk {
    tag: c_long,
    value: c_ulong,
}

/// `EEPTRestorable<GE3DPoint>`: the camera chunk.
#[repr(C)]
struct CameraChunk {
    tag: c_long,
    value: Ge3DPoint,
}

/// `EEPTPRestorable<T>`: a chunk holding a restorable game object (the map, scenario, effects, environment).
#[repr(C)]
struct ObjectChunk {
    tag: c_long,
    object: *mut c_void,
    owned: bool,
}

const _: () = assert!(
    std::mem::offset_of!(SeedChunk, value) == size_of::<c_long>()
        && std::mem::offset_of!(CameraChunk, value) == size_of::<c_long>()
        && std::mem::offset_of!(ObjectChunk, object) == size_of::<usize>()
        && std::mem::offset_of!(ObjectChunk, owned) == 2 * size_of::<usize>()
);

/// A template chunk's object (`EEPTPRestorable<T>::mObject`).
///
/// # Safety
/// `p` is a live `EEPTPRestorable<T>`.
unsafe fn object(p: *mut c_void) -> *mut c_void {
    // SAFETY: the function's contract
    unsafe { (*(p as *const ObjectChunk)).object }
}

/// `EEEffectManager::mRust` (after the FSRestorable vtable pointer; EESaveLoad.cpp's static_assert).
///
/// # Safety
/// `m` is a live `EEEffectManager`.
unsafe fn effects_rust(m: *mut c_void) -> *mut EeGfxEffectManager {
    // SAFETY: the function's contract
    unsafe { *(m as *const *mut EeGfxEffectManager).add(1) }
}

/// A saved-game persistent's tag (`EEPersistent::mTagID`, its kind); 0 for none.
///
/// # Safety
/// `p` is NULL or a live `EEPersistent`.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_persistent_tag(p: *mut c_void) -> c_long {
    if p.is_null() {
        return 0;
    }
    // SAFETY: the function's contract
    unsafe { *(p as *const c_long) }
}

/// A live (or NULL) saved-game persistent's tag.
pub fn tag_of(p: P) -> c_long {
    // SAFETY: the callers hold a live persistent (or none)
    unsafe { ee_gamecpp_persistent_tag(p as *mut c_void) }
}

/// A loaded persistent's scenario manager (`EEPTPRestorable<EEScenarioManager>::mObject`), or 0 for another kind.
pub fn scenario_object(p: P) -> P {
    if tag_of(p) as i64 != PS_TAG_SCENARIO {
        return 0;
    }
    // SAFETY: a live scenario chunk
    unsafe { object(p as *mut c_void) as P }
}

/// A seed chunk's value (`EEPTGeneric<unsigned long>::mValue`).
pub fn seed_value(p: P) -> c_ulong {
    // SAFETY: a live seed chunk (the caller matched its tag)
    unsafe { (*(p as *const SeedChunk)).value }
}

/// A camera chunk's point (`EEPTRestorable<GE3DPoint>::mValue`).
pub fn camera_value(p: P) -> Ge3DPoint {
    // SAFETY: a live camera chunk (the caller matched its tag)
    unsafe { (*(p as *const CameraChunk)).value }
}

/// A template chunk's object (`EEPTPRestorable<T>::mObject`).
pub fn chunk_object(p: P) -> P {
    // SAFETY: a live object chunk (the caller matched its tag)
    unsafe { object(p as *mut c_void) as P }
}

/// A template chunk lets its object go (`mOwned = false`: its delete keeps the object).
pub fn chunk_unown(p: P) {
    // SAFETY: a live object chunk (the caller matched its tag)
    unsafe { (*(p as *mut ObjectChunk)).owned = false }
}

/// `CreateDefault` by kind (FSPersistentList's prototypes; kFSCppCalls, lle/FSMemoryFile.h): a new default object
/// of the persistent's kind; NULL for none or an unknown tag.
///
/// # Safety
/// `p` is NULL or a live `EEPersistent`.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_persistent_create_default(p: *mut c_void) -> *mut c_void {
    // SAFETY: the function's contract
    let op = match unsafe { ee_gamecpp_persistent_tag(p) } as i64 {
        _ if p.is_null() => return std::ptr::null_mut(),
        PS_TAG_CHECKSUM => O::PkNewChecksum,
        PS_TAG_SEED => O::PkNewSeed,
        PS_TAG_CAMERA => O::PkNewCamera,
        PS_TAG_MAP => O::PkNewMap,
        PS_TAG_SCENARIO => O::PkNewScenario,
        PS_TAG_EFFECTS => O::PkNewEffects,
        PS_TAG_ENVIRONMENT => O::PkNewEnvironment,
        PS_TAG_PLAYERS => O::PkNewPlayers,
        PS_TAG_WORLD => O::PkNewWorld,
        PS_TAG_MULTIPLAYER => O::PsNewMultiplayerHelper,
        PS_TAG_CALAMITIES => O::PsNewCalamityHelper,
        _ => return std::ptr::null_mut(),
    };
    super::hp(op, 0, &[]) as *mut c_void
}

/// `EEPTGeneric<unsigned long>`'s Load or Save: the value as 4 bytes; 0xe for a short read or write.
///
/// # Safety
/// `p` is a live seed chunk; `file` a live C++ `FSFile*`.
unsafe fn seed_io(p: *mut c_void, file: *mut c_void, save: bool) -> c_long {
    // SAFETY: the function's contract
    let chunk = unsafe { &mut *(p as *mut SeedChunk) };
    let mut bytes = (chunk.value as u32).to_le_bytes();
    let f = Pf(file as P);
    let (r, n) = if save {
        let mut written: c_ulong = 0;
        let r = h(O::PfWriteChars, f.0, &[at(bytes.as_ptr()), 4, at(&mut written as *mut c_ulong)]);
        (r, written)
    } else {
        let (r, read) = f.read_chars(bytes.as_mut_ptr(), 4);
        chunk.value = u32::from_le_bytes(bytes) as c_ulong;
        (r, read)
    };
    if r == PF_OK && n != 4 {
        0xe
    } else {
        r as c_long
    }
}

/// `Load` (`save` false) or `Save` by kind: the persistent's own body over a file; 0 for none or an unknown tag.
///
/// # Safety
/// `p` is NULL or a live `EEPersistent`; `file` a live C++ `FSFile*`.
unsafe fn persistent_io(p: *mut c_void, major: c_ulong, minor: c_ulong, file: *mut c_void, save: bool) -> c_long {
    use super::fx_world::{ee_gamecpp_fw_load, ee_gamecpp_fw_save};
    use super::map_more::{ee_gamecpp_mx_load, ee_gamecpp_mx_save};
    use super::persist_parts::*;
    use super::persist_world::{ee_gamecpp_pwh_load, ee_gamecpp_pwh_save};
    use super::weather::{ee_gamecpp_env_load, ee_gamecpp_env_save};
    use ee_sim::scenario::entry::{ee_scenario_en_manager_load, ee_scenario_en_manager_save};
    if p.is_null() {
        return 0;
    }
    // SAFETY: the function's contract; each kind's own record and body
    unsafe {
        match ee_gamecpp_persistent_tag(p) as i64 {
            PS_TAG_CHECKSUM if save => ee_gamecpp_pc_save(p, file),
            PS_TAG_CHECKSUM => ee_gamecpp_pc_load(p, file),
            PS_TAG_SEED => seed_io(p, file, save),
            PS_TAG_CAMERA if save => ee_ge_3d_point_save(&(*(p as *const CameraChunk)).value, file),
            PS_TAG_CAMERA => ee_ge_3d_point_load(&mut (*(p as *mut CameraChunk)).value, file),
            PS_TAG_MAP if save => ee_gamecpp_mx_save(object(p), file, major, minor),
            PS_TAG_MAP => ee_gamecpp_mx_load(object(p), file, major, minor),
            PS_TAG_SCENARIO if save => ee_scenario_en_manager_save(object(p), file, major, minor),
            PS_TAG_SCENARIO => ee_scenario_en_manager_load(object(p), file, major, minor),
            PS_TAG_EFFECTS if save => ee_gamecpp_fw_save(effects_rust(object(p)), file, major, minor),
            PS_TAG_EFFECTS => ee_gamecpp_fw_load(effects_rust(object(p)), file, major, minor),
            PS_TAG_ENVIRONMENT if save => ee_gamecpp_env_save(object(p), file),
            PS_TAG_ENVIRONMENT => ee_gamecpp_env_load(object(p), file),
            PS_TAG_PLAYERS if save => ee_gamecpp_pph_save(p, major, minor, file),
            PS_TAG_PLAYERS => ee_gamecpp_pph_load(p, major, minor, file),
            PS_TAG_WORLD if save => ee_gamecpp_pwh_save(p, major, minor, file),
            PS_TAG_WORLD => ee_gamecpp_pwh_load(p, major, minor, file),
            PS_TAG_MULTIPLAYER if save => ee_gamecpp_pmh_save(major, minor, file),
            PS_TAG_MULTIPLAYER => ee_gamecpp_pmh_load(major, minor, file),
            PS_TAG_CALAMITIES if save => ee_gamecpp_pch_save(major, minor, file),
            PS_TAG_CALAMITIES => ee_gamecpp_pch_load(p, major, minor, file),
            _ => 0,
        }
    }
}

/// `Load` by kind (FSChunk's load of a persistent; kFSCppCalls, lle/FSMemoryFile.h).
///
/// # Safety
/// As [`persistent_io`].
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_persistent_load(
    p: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    // SAFETY: the function's contract
    unsafe { persistent_io(p, major, minor, file, false) }
}

/// `Save` by kind (FSChunk's save of a persistent).
///
/// # Safety
/// As [`persistent_io`].
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_persistent_save(
    p: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    // SAFETY: the function's contract
    unsafe { persistent_io(p, major, minor, file, true) }
}

/// `delete` by kind (a template chunk deletes its object when it owns it); nothing for NULL or an unknown tag.
///
/// # Safety
/// `p` is NULL or a live `EEPersistent` made by C++ `new`; it is gone after the call.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_persistent_delete(p: *mut c_void) {
    // SAFETY: the function's contract
    let op = match unsafe { ee_gamecpp_persistent_tag(p) } as i64 {
        _ if p.is_null() => return,
        PS_TAG_CHECKSUM => O::PkDeleteChecksum,
        PS_TAG_SEED => O::PkDeleteSeed,
        PS_TAG_CAMERA => O::PkDeleteCamera,
        PS_TAG_MAP => O::PkDeleteMap,
        PS_TAG_SCENARIO => O::PkDeleteScenario,
        PS_TAG_EFFECTS => O::PkDeleteEffects,
        PS_TAG_ENVIRONMENT => O::PkDeleteEnvironment,
        PS_TAG_PLAYERS => O::PkDeletePlayers,
        PS_TAG_WORLD => O::PkDeleteWorld,
        PS_TAG_MULTIPLAYER => O::PkDeleteMultiplayer,
        PS_TAG_CALAMITIES => O::PkDeleteCalamities,
        _ => return,
    };
    h(op, p as P, &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_codes_are_the_engines() {
        assert_eq!((PF_OK, PF_FAILED, PF_BEYOND_END), (0, 9, 10));
    }

    #[test]
    #[should_panic(expected = "no C++")]
    fn a_read_is_a_host_call() {
        let mut v: c_ulong = 0;
        Pf(1).read_ulong(&mut v);
    }
}
