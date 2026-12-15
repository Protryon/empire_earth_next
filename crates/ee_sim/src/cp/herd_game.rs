//! Run a herd operation on an owned snapshot so nested calls can access the live herd.
#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use super::file::SaveFile;
use super::herd::{EeHerdFields, EeHerdPoint, Herd};
use super::herd_world::Game;
use crate::astar::objects::{AreaEdit, HerdSnapshot};
use crate::units::player_save::SaveCtx;
use crate::world::game_hooks::GameWorld;

fn edit_herd_in<'a, R>(
    owner: &'a dyn GameWorld,
    edit: AreaEdit<EeHerdFields>,
    body: impl FnOnce(&mut Herd<'_, Game<&'a dyn GameWorld>>) -> R,
) -> (u64, R) {
    edit.run_with_in(
        owner,
        |world| world.shared.clone(),
        |herd, fields, runtime, assets| {
            let mut game = Game { tick: owner, herd, runtime, assets };
            (herd, body(&mut Herd::new(&mut game, fields)))
        },
    )
}

fn edit_herd<R>(edit: AreaEdit<EeHerdFields>, body: impl FnOnce(&mut Herd<'_, Game>) -> R) -> (u64, R) {
    edit.run_with(
        |world| world.shared.clone(),
        |herd, fields, runtime, assets| {
            let mut game = Game { tick: (), herd, runtime, assets };
            (herd, body(&mut Herd::new(&mut game, fields)))
        },
    )
}

fn with_herd_in<'a, R>(
    owner: &'a dyn GameWorld,
    h: u64,
    body: impl FnOnce(&mut Herd<'_, Game<&'a dyn GameWorld>>) -> R,
) -> R {
    edit_herd_in(owner, AreaEdit::Update(h), body).1
}

fn with_herd<R>(h: u64, body: impl FnOnce(&mut Herd<'_, Game>) -> R) -> R {
    edit_herd(AreaEdit::Update(h), body).1
}

/// `kAIAreaHerd` (ee/EEAIKindIDs.h)
const AREA_KIND_HERD: i32 = 9;

/// `new EEHerd()`: no units, leader, target or path request, then `Clear`. Its handle (the `EEAIArea*`).
pub(crate) fn new_default(owner: &dyn GameWorld) -> u64 {
    let snapshot = owner.update(|w| {
        let (_, handle) = w.areas_mut().alloc_herd(AREA_KIND_HERD);
        HerdSnapshot::archive(w, handle)
    });
    snapshot.run(owner, |herd, fields, runtime, assets| {
        let mut game = Game { tick: owner, herd, runtime, assets };
        let mut h = Herd::new(&mut game, fields);
        h.reset_handles();
        h.clear();
        herd
    })
}

/// `new EEHerd(player, animal, id)` in `owner`: its handle.
pub fn new_herd_in(owner: &dyn GameWorld, player: u64, (animal, id): (i32, u16)) -> u64 {
    edit_herd_in(owner, AreaEdit::Create(AREA_KIND_HERD), |x| x.construct(player, animal, id)).0
}

/// `new EEHerd(player, animal, id)`: its handle.
pub fn new_herd(player: u64, animal: i32, id: u16) -> u64 {
    edit_herd(AreaEdit::Create(AREA_KIND_HERD), |x| x.construct(player, animal, id)).0
}

/// `delete` of a herd in `owner` (0: nothing).
pub fn delete_herd_in(owner: &dyn GameWorld, h: u64) {
    if h == 0 {
        return;
    }
    edit_herd_in(owner, AreaEdit::Delete(h), |x| x.clear());
}

/// `delete` of a herd (0: nothing): `Clear`, then the area's hull and tile set.
pub fn delete_herd(h: u64) {
    if h == 0 {
        return;
    }
    edit_herd(AreaEdit::Delete(h), |x| x.clear());
}

/// The unit's herd's `AttackBack(unit, true)` or `HandleUnitHit(unit)` in `owner`.
pub fn unit_herd_act_in(owner: &dyn GameWorld, unit: u64, attack_back: bool) {
    let h = owner.inspect(|w| crate::world::UnitView::from_world_handle(w, unit).map_or(0, |u| u.herd_handle()));
    if attack_back {
        with_herd_in(owner, h, |x| x.attack_back(unit, true));
    } else {
        with_herd_in(owner, h, |x| x.handle_unit_hit(unit));
    }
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

/// `AddUnit` in `owner`.
pub fn add_unit_in(owner: &dyn GameWorld, herd: u64, unit: u64) -> bool {
    edit_herd_in(owner, AreaEdit::TimedUpdate(herd), |h| h.add_unit(unit)).1
}

/// `AddUnit`.
pub(crate) fn add_unit(herd: u64, unit: u64) -> bool {
    edit_herd(AreaEdit::TimedUpdate(herd), |h| h.add_unit(unit)).1
}

/// `RemoveUnit` in `owner`.
pub fn remove_unit_in(owner: &dyn GameWorld, herd: u64, unit: u64) -> bool {
    with_herd_in(owner, herd, |h| h.remove_unit(unit))
}

/// `RemoveUnit`.
pub(crate) fn remove_unit(herd: u64, unit: u64) -> bool {
    with_herd(herd, |h| h.remove_unit(unit))
}

/// `HasUnit` in `owner`.
pub fn has_unit_in(owner: &dyn GameWorld, herd: u64, unit: u64) -> bool {
    with_herd_in(owner, herd, |h| h.has_unit(unit))
}

/// `HasUnit`.
pub(crate) fn has_unit(herd: u64, unit: u64) -> bool {
    with_herd(herd, |h| h.has_unit(unit))
}

/// `CanTake` in `owner`.
pub fn can_take_in(owner: &dyn GameWorld, herd: u64, unit: u64, check_range: bool) -> bool {
    with_herd_in(owner, herd, |h| h.can_take(unit, check_range))
}

/// `CanTake`.
pub(crate) fn can_take(herd: u64, unit: u64, check_range: bool) -> bool {
    with_herd(herd, |h| h.can_take(unit, check_range))
}

/// `Update`.
pub(crate) fn update(
    owner: &dyn crate::world::game_hooks::GameWorld,
    step: crate::astar::objects::HerdSnapshot,
    time: u32,
) {
    step.run(owner, |herd, fields, runtime, assets| {
        let mut game = Game { tick: owner, herd, runtime, assets };
        Herd::new(&mut game, fields).update(time);
    });
}

/// `Create` (the area's override) over `tiles` in `owner`.
pub fn herd_create_in(owner: &dyn GameWorld, herd: u64, tiles: &[EeHerdPoint]) {
    with_herd_in(owner, herd, |h| h.create(tiles))
}

/// `Create` (the area's override) over `tiles`.
pub(crate) fn herd_create(herd: u64, tiles: &[EeHerdPoint]) {
    with_herd(herd, |h| h.create(tiles))
}

/// Release the roster borrow before touching the archive or invoking game callbacks.
pub(crate) fn transfer(
    owner: &dyn GameWorld,
    snapshot: HerdSnapshot,
    major: u32,
    minor: u32,
    mut stream: SaveCtx,
    save: bool,
) -> i32 {
    let mut file = SaveFile::new(&mut stream);
    snapshot.run(owner, |herd, fields, runtime, assets| {
        let mut game = Game { tick: owner, herd, runtime, assets };
        let mut h = Herd::new(&mut game, fields);
        if save {
            h.save(major, minor, &mut file)
        } else {
            h.load(major, minor, &mut file)
        }
    })
}

/// `RepairPointers` in `owner`.
pub fn repair_pointers_in(owner: &dyn GameWorld, herd: u64, (major, minor): (u32, u32)) -> i32 {
    with_herd_in(owner, herd, |h| h.repair_pointers(major, minor))
}

/// `RepairPointers`.
pub(crate) fn repair_pointers(herd: u64, major: u32, minor: u32) -> i32 {
    with_herd(herd, |h| h.repair_pointers(major, minor))
}
