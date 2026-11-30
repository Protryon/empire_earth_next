//! More of the civilization builder's and the civilization manager's host calls Rust answers itself (player/tech
//! lane, round 8): the calls of [`Cpp`](crate::screens::game_cpp::Cpp) marked `= civ_direct2::x` in game_cpp.rs,
//! which were one-statement C++ shims of EECivilizationBuilder.cpp: the class upgrades' range and speed (ee_sim's
//! own exports on their records), the game variant's factor, a player's selection areas, a unit's sight, and the
//! civilization manager's reads of its db file (any C++ file through ee_base's cppfile.rs).

use core::ffi::{c_long, c_ulong, c_void};
use std::sync::Mutex;

use ee_base::fs::cppfile::{self, CppFile};
use ee_data::tables::EeDataGameVariantFields;
use ee_sim::app::unit_sets::ee_unit_sets_contains;
use ee_sim::units::player_objects::objects_of;
use ee_sim::world::layout::layout;
use ee_sim::world::{StatsView, WorldRead, WorldView};

use crate::gamecpp::{rec, O};
use crate::screens::game_cpp::EeScreensShimOut;

mod sys {
    extern "C" {
        // RTS Engine/Units/RTSUnit.cpp's (the unit's SightOnHere, SightOffHere; as rts/units.rs declares them)
        pub fn ee_rtsucpp_sight_on(unit: usize);
        pub fn ee_rtsucpp_sight_off(unit: usize);
    }
}

fn token() -> WorldRead {
    // SAFETY: these calls come from hosts that hold the world (the module's threads)
    unsafe { WorldRead::begin() }
}

/// `gWorld.mPlayers[index]` (0: none).
fn player_handle(index: i64) -> u64 {
    let t = token();
    usize::try_from(index)
        .ok()
        .and_then(|i| WorldView::global(&t).and_then(|w| w.player(i)))
        .map_or(0, |p| p.handle())
}

/// An upgrade's record, its class's, and the class's projectile class's (0: none).
fn upgrade_records(up: usize) -> (usize, usize, usize) {
    let t = token();
    // SAFETY: a live class upgrade
    let class = unsafe { StatsView::of(&t, up as u64) }.map_or(0, |s| s.class_handle() as usize);
    let fields = up + layout().stats_fields as usize;
    if class == 0 {
        return (fields, 0, 0);
    }
    // SAFETY: a live class's pointer member (`mProjectileClass`)
    let projectile = unsafe { *((class + layout().class_projectile_class as usize) as *const usize) };
    let projectile_fields = if projectile == 0 { 0 } else { projectile + layout().unit_class_fields as usize };
    (fields, class + layout().unit_class_fields as usize, projectile_fields)
}

// ---- the simulation's host (civ_manager_calls.rs)

/// `upgrade->SetRange(v)` (EEUnitClass.cpp's: ee_units_upgrade_set_range on its records).
pub(crate) fn civh_put_range(up: usize, v: f32) {
    let (fields, class, projectile) = upgrade_records(up);
    // SAFETY: the live upgrade's, its class's and its projectile class's records
    unsafe {
        ee_sim::units::improve::ee_units_upgrade_set_range(fields as *mut _, class as *const _, projectile as *const _, v)
    }
}

/// `upgrade->SetMaxVelocity(v)` (EEUnitClass.cpp's: ee_units_upgrade_set_max_velocity on its records).
pub(crate) fn civh_put_max_velocity(up: usize, v: f32) {
    let (fields, class, _) = upgrade_records(up);
    // SAFETY: the live upgrade's and its class's records
    unsafe { ee_sim::units::stats::ee_units_upgrade_set_max_velocity(fields as *mut _, class as *const _, v) }
}

/// `gWorld.GetGameVariant()->GetFactor(kind)`: the factor of the first (set, factor) pair whose unit set holds the
/// type, else 0.
pub(crate) fn civh_variant_factor(kind: i64) -> f32 {
    // SAFETY: the world's game variant record
    let v = unsafe { &*rec::<EeDataGameVariantFields>(O::TkVariant, 0) };
    for i in 0..10 {
        if v.mSets[i] > 0 && ee_unit_sets_contains(v.mSets[i] as usize, kind as c_long as u32) {
            return v.mFactors[i];
        }
    }
    0.0
}

/// `civh_variant_factor` for ee_sim's scenario events (event_native.rs: was EECivilizationBuilder.cpp's shim).
#[no_mangle]
pub extern "C" fn ee_screenscpp_civh_variant_factor(kind: i64) -> f32 {
    civh_variant_factor(kind)
}

/// `unit->SightOnHere()`.
pub(crate) fn civh_sight_on(unit: usize) {
    // SAFETY: a live unit
    unsafe { sys::ee_rtsucpp_sight_on(unit) }
}

/// `unit->SightOffHere()`.
pub(crate) fn civh_sight_off(unit: usize) {
    // SAFETY: a live unit
    unsafe { sys::ee_rtsucpp_sight_off(unit) }
}

/// `gWorld.mPlayers[player]->mSelectedGroup->ShowSelectionAreas()` (the group's op 7).
pub(crate) fn civh_show_selection_areas(player: i32) {
    let p = player_handle(player as i64);
    if p == 0 {
        return;
    }
    // SAFETY: the live player's objects record and its selected group
    unsafe {
        let group = (*objects_of(p)).mSelectedGroup;
        ee_sim::units::group_host::ee_units_group_do(group as *mut _, 7, core::ptr::null_mut());
    }
}

// ---- the civilization manager's db file (civ_manager_obj.rs)

struct Chunk {
    bytes: [u8; 0x1000],
    read: c_ulong,
    byte: u8,
}

static CHUNK: Mutex<Chunk> = Mutex::new(Chunk { bytes: [0; 0x1000], read: 0, byte: 0 });

fn chunk<R>(f: impl FnOnce(&mut Chunk) -> R) -> R {
    f(&mut CHUNK.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `file->Open(kFileAccessRead)`.
pub(crate) fn civm_file_open(file: usize) -> i32 {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_open(file as *mut c_void, 1) as i32 }
}

/// `file->Read(chunk, 0x1000, read)`.
pub(crate) fn civm_read_chunk(file: usize) -> i32 {
    chunk(|c| {
        // SAFETY: a live C++ file; the chunk's bytes and count
        unsafe { cppfile::file_read(file as *mut c_void, c.bytes.as_mut_ptr(), 0x1000, &mut c.read) }
    })
}

/// The chunk's 0x1000 bytes.
pub(crate) fn civm_chunk_bytes(o: EeScreensShimOut) {
    chunk(|c| {
        // SAFETY: an out text is a live Vec<u8> for the call
        unsafe { crate::screens::game_cpp::ee_screens_shim_out(o.0, c.bytes.as_ptr(), c.bytes.len()) }
    })
}

/// `file->Read(byte)`.
pub(crate) fn civm_read_byte(file: usize) -> i32 {
    chunk(|c| CppFile(file as *mut c_void).read_u8(&mut c.byte))
}

/// The byte `civm_read_byte` read.
pub(crate) fn civm_byte() -> u8 {
    chunk(|c| c.byte)
}

/// `file->Close()`.
pub(crate) fn civm_file_close(file: usize) {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_close(file as *mut c_void) };
}
