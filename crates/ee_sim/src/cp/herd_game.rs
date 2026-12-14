//! Run a herd operation on an owned snapshot so nested calls can access the live herd.
#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use super::file::SaveFile;
use super::herd::{EeHerdFields, EeHerdPoint, Herd};
use super::herd_world::Game;
use crate::units::player_save::SaveCtx;

/// Runs `body` over the live herd identified by handle `h`. The body runs host calls that take the World, so it works
/// on a copy of the herd's record: the World keeps the record meanwhile (a nested reader, another herd's merge or a
/// unit's herd lookup, sees the herd as it was, never an empty one), and afterwards only the members the body changed
/// are written back, so a nested write to another member is kept.
fn with_herd<R>(h: u64, body: impl FnOnce(&mut Herd<'_, Game>) -> R) -> R {
    let before = crate::astar::objects::with_herd_fields(h, EeHerdFields::clone);
    let mut fields = before.clone().unwrap_or_default();
    let mut game = Game { herd: h };
    let result = {
        let mut herd = Herd::new(&mut game, &mut fields);
        body(&mut herd)
    };
    if let Some(before) = before {
        crate::astar::objects::with_herd_fields_mut(h, |stored| stored.merge_changed(&before, fields));
    }
    result
}

/// `kAIAreaHerd` (ee/EEAIKindIDs.h)
const AREA_KIND_HERD: i32 = 9;

/// `new EEHerd()`: no units, leader, target or path request, then `Clear`. Its handle (the `EEAIArea*`).
pub fn new_default() -> u64 {
    let h = crate::astar::objects::new_herd(AREA_KIND_HERD);
    with_herd(h, |x| {
        x.reset_handles();
        x.clear();
    });
    h
}

/// `new EEHerd(player, animal, id)`: its handle.
pub fn new_herd(player: u64, animal: i32, id: u16) -> u64 {
    let h = crate::astar::objects::new_herd(AREA_KIND_HERD);
    with_herd(h, |x| x.construct(player, animal, id));
    h
}

/// `delete` of a herd (0: nothing): `Clear`, then the area's hull and tile set.
pub fn delete_herd(h: u64) {
    if h == 0 {
        return;
    }
    with_herd(h, |x| x.clear());
    crate::astar::objects::delete_herd_storage(h);
}

/// Herd `h`'s record (the C++ reads `mIsActive` and `mAnimal` in place).
pub fn ee_cp_herd_record(h: u64) -> *mut EeHerdFields {
    crate::astar::objects::herd_fields_ptr(h)
}

/// The unit's herd's `AttackBack(unit, true)` (`inAll`) or `HandleUnitHit(unit)` (ActionChanged's; was the update
/// host's, EEUnitAI.cpp).
///
/// # Safety
/// `unit` a live complex unit with a herd.
pub fn unit_herd_act(unit: u64, attack_back: bool) {
    let h = crate::cp::read_unit(unit, |_, u| u.herd_handle()).unwrap_or(0);
    if attack_back {
        with_herd(h, |x| x.attack_back(unit, true));
    } else {
        with_herd(h, |x| x.handle_unit_hit(unit));
    }
}

/// `AddUnit`.
pub(crate) fn add_unit(herd: u64, unit: u64) -> bool {
    with_herd(herd, |h| h.add_unit(unit))
}

/// `RemoveUnit`.
pub(crate) fn remove_unit(herd: u64, unit: u64) -> bool {
    with_herd(herd, |h| h.remove_unit(unit))
}

/// `HasUnit`.
pub(crate) fn has_unit(herd: u64, unit: u64) -> bool {
    with_herd(herd, |h| h.has_unit(unit))
}

/// `CanTake`.
pub(crate) fn can_take(herd: u64, unit: u64, check_range: bool) -> bool {
    with_herd(herd, |h| h.can_take(unit, check_range))
}

/// `Update`.
pub(crate) fn update(herd: u64, time: u32) {
    with_herd(herd, |h| h.update(time))
}

/// `Create` (the area's override) over `tiles`.
pub(crate) fn herd_create(herd: u64, tiles: &[EeHerdPoint]) {
    with_herd(herd, |h| h.create(tiles))
}

/// `GetRandomPoint` (the area's override).
pub(crate) fn herd_random_point(herd: u64) -> EeHerdPoint {
    with_herd(herd, |h| h.random_point())
}

/// `Load` over the saved game's file.
pub(crate) fn load(herd: u64, major: u32, minor: u32, mut stream: SaveCtx) -> i32 {
    let mut file = SaveFile::new(&mut stream);
    with_herd(herd, |h| h.load(major, minor, &mut file))
}

/// `Save`.
pub(crate) fn save(herd: u64, major: u32, minor: u32, mut stream: SaveCtx) -> i32 {
    let mut file = SaveFile::new(&mut stream);
    with_herd(herd, |h| h.save(major, minor, &mut file))
}

/// `RepairPointers`.
pub(crate) fn repair_pointers(herd: u64, major: u32, minor: u32) -> i32 {
    with_herd(herd, |h| h.repair_pointers(major, minor))
}
