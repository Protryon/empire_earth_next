//! The Rust records the C++ game objects derive from, at the world layout's offsets (ee_sim world layout.rs:
//! `EEWorldLayoutRegister` registers them from the build's own `static_cast`s): a unit's `EeUnitsRtsUnitFields`,
//! `EeUnitsUnitFields` and `EeUnitsComplexUnitFields`, a class's `EeUnitsUnitClassFields`, a player's
//! `EeUnitsRtsPlayerFields`, `EeUnitsPlayerSaved` and `EeUnitsPlayerFields` (were EEGameOps.cpp's `UnRts`,
//! `UnFields`, `CxFields`, `UcFields`, `PlRts`, `PlSaved` and `PlFields` cases: one cast each). A player's records
//! are at its head's offsets (ee_sim world heads.rs `PlayerHead`), not layout entries.

use crate::rts::physics::EeRtsPhysicsFields;
use ee_sim::app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use ee_sim::cp::town::EeTownFields;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::world::heads::{
    CalamityHead, EnvironmentManagerHead, GameOptionsHead, GameOptionsPlayerHead, GameStateHead,
};
use ee_sim::world::player::Player;
use ee_sim::world::player_fields::{EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use ee_sim::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use ee_sim::world::unit::Unit;
use ee_sim::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
use ee_sim::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

use super::P;

/// The record at a head's `offset` in `object` (ee_sim world heads.rs: an `offset_of!`, checked at start-up).
fn at_head<T>(object: P, offset: usize) -> *mut T {
    core::ptr::with_exposed_provenance_mut(object + offset)
}

/// Mutable reference to the record at `offset` in live handle `object`.
pub(crate) fn at_head_mut<'a, T>(object: P, offset: usize) -> &'a mut T {
    // SAFETY: the caller holds a live object handle for the record's layout offset.
    unsafe { &mut *at_head(object, offset) }
}

/// Borrows a live typed raw pointer as `&mut T` (type inferred from `ptr`).
pub(crate) fn ref_mut<'a, T>(ptr: *mut T) -> &'a mut T {
    at_head_mut(ptr as P, 0)
}

/// Borrows a live typed raw pointer as `&T` (type inferred from `ptr`).
pub(crate) fn ref_of<'a, T>(ptr: *const T) -> &'a T {
    // SAFETY: the caller supplies a live, aligned record for the read.
    // Other readers may hold shared borrows of the same record.
    unsafe { &*ptr }
}

/// A calamity's plain members (`EeCalamityFields`, its first base).
pub fn cal_fields(c: P) -> *mut ee_sim::tech::calamity_record::EeCalamityFields {
    at_head(c, core::mem::offset_of!(CalamityHead, fields))
}

/// A calamity's last members (`EeCalamityTail`: the effect generations, the tile; game core round 25).
pub fn cal_tail<'a>(c: P) -> &'a mut ee_sim::tech::calamity_record::EeCalamityTail {
    at_head_mut(c, core::mem::offset_of!(CalamityHead, tail))
}

/// A calamity's plain members (`EeCalamityFields`).
pub fn cal_mut<'a>(c: P) -> &'a mut ee_sim::tech::calamity_record::EeCalamityFields {
    at_head_mut(c, core::mem::offset_of!(CalamityHead, fields))
}

/// A calamity class's record (`EeCalamityClassFields`).
pub fn kl_mut<'a>(kl: P) -> &'a mut ee_sim::tech::calamity_class::EeCalamityClassFields {
    at_head_mut(kl, 0)
}

/// The environment manager's numbers (`EeEnvironmentFields`).
pub fn env_mut<'a>(m: P) -> &'a mut ee_sim::records::EeEnvironmentFields {
    at_head_mut(m, core::mem::offset_of!(EnvironmentManagerHead, fields))
}

/// The game state's plain members (`EeGameStateFields`).
pub fn state_mut<'a>(st: P) -> &'a mut ee_sim::records::EeGameStateFields {
    at_head_mut(st, core::mem::offset_of!(GameStateHead, fields))
}

/// Game options' plain members (`EeAppOptionsFields`).
pub fn opt_mut<'a>(opt: P) -> &'a mut EeAppOptionsFields {
    at_head_mut(opt, core::mem::offset_of!(GameOptionsHead, fields))
}

/// A game options slot's plain members (`EeAppOptionsPlayerFields`).
pub fn opt_player_mut<'a>(slot: P) -> &'a mut EeAppOptionsPlayerFields {
    at_head_mut(slot, core::mem::offset_of!(GameOptionsPlayerHead, fields))
}

/// The world's game options' plain members.
pub fn world_options_mut<'a>(w: P) -> &'a mut EeAppOptionsFields {
    opt_mut(world_options_ptr(w))
}

/// A unit's `RTSUnit` record.
pub fn un_rts_mut<'a>(u: P) -> &'a mut EeUnitsRtsUnitFields {
    at_head_mut(u, core::mem::offset_of!(Unit, rts))
}

/// A unit class's record (mutable).
pub fn uc_mut<'a>(uc: P) -> &'a mut EeUnitsUnitClassFields {
    at_head_mut(uc, core::mem::offset_of!(ee_sim::world::UnitClass, fields))
}

// ---- Players: borrowed from the game's `World`, which owns every `Player` (placed or not yet placed)

/// Read player `pl` (its transitional handle) under a shared borrow of the game's `World`. `None` for 0 or a handle
/// no live player has. Copy what is needed out: the borrow ends with `read`, and `read` must not call back into the
/// game (a nested `World` access on this thread panics).
#[track_caller]
pub(crate) fn try_with_player<R>(pl: P, read: impl FnOnce(&Player) -> R) -> Option<R> {
    if pl == 0 {
        return None;
    }
    crate::sim_world::cell()
        .inspect(std::panic::Location::caller(), |world| world.player_by_handle(pl as u64).map(read))
}

/// Edit player `pl` under the game `World`'s exclusive borrow: [`try_with_player`]'s rules, one writer at a time.
#[track_caller]
pub(crate) fn try_with_player_mut<R>(pl: P, edit: impl FnOnce(&mut Player) -> R) -> Option<R> {
    if pl == 0 {
        return None;
    }
    crate::sim_world::cell()
        .update(std::panic::Location::caller(), |world| world.player_by_handle_mut(pl as u64).map(edit))
}

/// [`try_with_player`] for a player the caller knows is live (panics otherwise: the C++ dereferenced it).
#[track_caller]
pub(crate) fn with_player<R>(pl: P, read: impl FnOnce(&Player) -> R) -> R {
    try_with_player(pl, read).expect("live player")
}

/// [`try_with_player_mut`] for a player the caller knows is live.
#[track_caller]
pub(crate) fn with_player_mut<R>(pl: P, edit: impl FnOnce(&mut Player) -> R) -> R {
    try_with_player_mut(pl, edit).expect("live player")
}

/// A copy of player `pl`'s `RTSPlayer` record.
#[track_caller]
pub(crate) fn player_rts(pl: P) -> EeUnitsRtsPlayerFields {
    with_player(pl, |p| p.rts)
}

/// A copy of player `pl`'s saved numbers.
#[track_caller]
pub(crate) fn player_saved(pl: P) -> EeUnitsPlayerSaved {
    with_player(pl, |p| p.saved)
}

/// `player->GetPlayerID()`.
#[track_caller]
pub(crate) fn player_id(pl: P) -> u32 {
    with_player(pl, |p| p.rts.mPlayerID)
}

// ---- Units, unit classes and class upgrades: borrowed from the game's `World` (its arenas), as players are

/// Read live unit `u` under a shared borrow of the game's `World` (panics for a handle no live unit has: the C++
/// dereferenced it). As [`try_with_player`]: copy facts out; `read` must not call back into the game.
#[track_caller]
pub(crate) fn with_unit<R>(u: P, read: impl FnOnce(&Unit) -> R) -> R {
    with_unit_in(crate::sim_world::cell(), u, read)
}

/// Edit live unit `u` under the game `World`'s exclusive borrow (one writer; a nested access panics).
#[track_caller]
pub(crate) fn with_unit_mut<R>(u: P, edit: impl FnOnce(&mut Unit) -> R) -> R {
    with_unit_mut_in(crate::sim_world::cell(), u, edit)
}

/// Read unit class `c` (its transitional handle) under a shared borrow of the game's `World`.
#[track_caller]
pub(crate) fn with_class<R>(c: P, read: impl FnOnce(&ee_sim::world::UnitClass) -> R) -> R {
    let caller = std::panic::Location::caller();
    crate::sim_world::cell()
        .inspect(caller, |world| ClassRef::Handle(c as u64).resolve(world).map(read))
        .expect("live unit class")
}

/// Edit unit class `c` under the game `World`'s exclusive borrow.
#[track_caller]
pub(crate) fn with_class_mut<R>(c: P, edit: impl FnOnce(&mut ee_sim::world::UnitClass) -> R) -> R {
    let caller = std::panic::Location::caller();
    crate::sim_world::cell()
        .update(caller, |world| {
            let id = ClassRef::Handle(c as u64).resolve(world)?.id();
            world.class_mut(id).map(edit)
        })
        .expect("live unit class")
}

/// Read class upgrade `s` (a unit's `mStats`, its transitional handle) under a shared borrow of the game's `World`.
#[track_caller]
pub(crate) fn with_upgrade<R>(s: P, read: impl FnOnce(&ee_sim::world::UnitClassUpgrade) -> R) -> R {
    let caller = std::panic::Location::caller();
    crate::sim_world::cell().inspect(caller, |world| world.upgrade(s as u64).map(read)).expect("live class upgrade")
}

/// Copies of a player's `RTSPlayer` record and saved numbers, taken without the `World` borrow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PresentedPlayer {
    pub rts: EeUnitsRtsPlayerFields,
    pub saved: EeUnitsPlayerSaved,
}

/// Player `pl`'s records for presentation reads (map sight, minimap, picking, effect visibility) that run from draw
/// passes or inside a `World` borrow, where [`try_with_player`] would panic. Later: snapshot these facts in Pass 0
/// and drop this read. Copies only; it never lends a reference.
pub(crate) fn presented_player(pl: P) -> PresentedPlayer {
    assert!(pl != 0, "presented_player: no player");
    let player: *const Player = core::ptr::with_exposed_provenance(pl);
    // SAFETY: validity: `pl` is a handle the game read from the World's roster or a unit's owner, the address of a
    // `Box<Player>` the World keeps (never moved) until the player is removed between frames; it is aligned and of
    // type `Player`. Exclusivity: no reference is made, only the two `Copy` records are read by value through raw
    // field pointers, so no `&mut Player` held elsewhere is aliased by a reference from here. Concurrency: callers
    // read under the world's read lock (the frame capture, `WorldScope::read`) or on the thread holding its write
    // lock, so no player edit runs at the same time: the C++'s own rule for these reads.
    unsafe {
        PresentedPlayer {
            rts: core::ptr::addr_of!((*player).rts).read(),
            saved: core::ptr::addr_of!((*player).saved).read(),
        }
    }
}

/// A calamity's remembered tile (x, y).
pub fn cal_tile(c: P) -> [u32; 2] {
    let t = cal_tail(c).mTilePlaceHolder1;
    [t.mX, t.mY]
}

/// A calamity class's record (`EECalamityClass`'s only base and its only data: no vtable, no member of its own, so the
/// record is at the class's address; game core round 25, was the KlFields case).
pub fn kl_fields(kl: P) -> *mut ee_sim::tech::calamity_class::EeCalamityClassFields {
    kl as *mut _
}

/// The environment manager's numbers (`EeEnvironmentFields`, after `FSPersistent`).
pub fn env_fields(m: P) -> *mut ee_sim::records::EeEnvironmentFields {
    at_head(m, core::mem::offset_of!(EnvironmentManagerHead, fields))
}

/// The game state's plain members (`EeGameStateFields`, after `TSLockable`).
pub fn state_fields(st: P) -> *mut ee_sim::records::EeGameStateFields {
    at_head(st, core::mem::offset_of!(GameStateHead, fields))
}

/// Game options' plain members (`EeAppOptionsFields`, the first base of `EEGameOptions`).
pub fn opt_fields(opt: P) -> *mut EeAppOptionsFields {
    at_head(opt, core::mem::offset_of!(GameOptionsHead, fields))
}

/// A game options slot's plain members (`EeAppOptionsPlayerFields`, the first base of `EEGameOptionsPlayer`).
pub fn opt_player_fields(slot: P) -> *mut EeAppOptionsPlayerFields {
    at_head(slot, core::mem::offset_of!(GameOptionsPlayerHead, fields))
}

/// The world's game options (`&w->mGameOptions`, an `EEGameOptions*`).
pub fn world_options_ptr(w: P) -> P {
    w + core::mem::offset_of!(super::global_objects::WorldM, mGameOptions)
}

/// The world's game options' plain members.
pub fn world_options_at(w: P) -> *mut EeAppOptionsFields {
    opt_fields(world_options_ptr(w))
}

/// `&st->mGameOptions` (a game state's `EEGameOptions`; every `EEGameState` has gGameState's layout, global_objects.rs).
pub fn state_options_ptr(st: P) -> P {
    st + super::global_objects::STATE_OPTIONS
}

/// A game state's options' plain members.
pub fn state_options<'a>(st: P) -> &'a mut EeAppOptionsFields {
    opt_mut(state_options_ptr(st))
}

/// `gGameState.mGameOptions`' plain members.
pub fn g_state_options<'a>() -> &'a mut EeAppOptionsFields {
    state_options(super::global_objects::state())
}

/// A unit's `RTSUnit` record.
pub fn un_rts(u: P) -> *mut EeUnitsRtsUnitFields {
    at_head(u, core::mem::offset_of!(Unit, rts))
}

/// An `EEUnit`'s record.
pub fn un_fields(u: P) -> *mut EeUnitsUnitFields {
    at_head(u, core::mem::offset_of!(Unit, unit))
}

/// An `EEComplexUnit`'s record.
pub fn cx_fields(cx: P) -> *mut EeUnitsComplexUnitFields {
    at_head(cx, core::mem::offset_of!(Unit, complex))
}

/// A short-lived snapshot of the published map and game slots, including players
/// being staged before installation into the simulation arena. Consume it
/// before calls which can replace either the map or any player.
#[derive(Default)]
pub(crate) struct PublishedWorld {
    pub owner: Option<&'static crate::sim_world::WorldCell>,
    pub map: P,
    slots: [P; ee_sim::world::view::EE_WORLD_PLAYER_SLOTS],
    pub count: u32,
    pub current_index: i32,
}

impl PublishedWorld {
    #[inline]
    pub fn capture() -> Self {
        crate::sim_world::WorldScope::with_current(|scope| {
            let Some(view) = scope.view() else { return Self::default() };
            let mut out = Self::from_fields(view.rts().get(), view.fields().get().mCurrentPlayer);
            out.owner = scope.owner;
            out
        })
    }

    fn from_fields(rts: &ee_sim::records::EeRtsWorldFields, current_index: i32) -> Self {
        Self {
            owner: None,
            map: rts.mMap as P,
            slots: rts.mPlayers.map(|p| p as P),
            count: rts.mNumPlayers,
            current_index,
        }
    }

    pub fn at(&self, index: i64) -> P {
        usize::try_from(index).ok().and_then(|i| self.slots.get(i)).copied().unwrap_or(0)
    }

    pub fn current(&self) -> P {
        self.at(i64::from(self.current_index))
    }
}

#[test]
fn roster_preserves_staged_slots_and_rejects_out_of_range_indices() {
    let mut rts = ee_sim::records::EeRtsWorldFields {
        mMap: core::ptr::with_exposed_provenance_mut(1234),
        mNumPlayers: 2,
        ..Default::default()
    };
    rts.mPlayers[16] = core::ptr::with_exposed_provenance_mut(42);
    let first = PublishedWorld::from_fields(&rts, 16);
    rts.mMap = core::ptr::null_mut();
    rts.mPlayers[16] = core::ptr::null_mut();
    let second = PublishedWorld::from_fields(&rts, -1);
    assert_eq!((first.map, first.count, first.current()), (1234, 2, 42));
    assert_eq!(first.at(17), 0);
    assert_eq!(first.at(i64::MAX), 0);
    assert_eq!((second.map, second.at(16), second.current()), (0, 0, 0));
}

use ee_sim::units::rec::ClassRef;

#[track_caller]
pub(crate) fn with_class_at_in<R>(
    owner: &crate::sim_world::WorldCell,
    k: usize,
    read: impl FnOnce(ee_sim::world::view::ClassView<'_>) -> R,
) -> Option<R> {
    let key = ClassRef::at(k)?;
    let caller = std::panic::Location::caller();
    owner.inspect(caller, |world| key.resolve(world).map(|class| read(ee_sim::world::ClassView::from_class(class))))
}

#[track_caller]
pub(crate) fn with_class_at<R>(k: usize, read: impl FnOnce(ee_sim::world::view::ClassView<'_>) -> R) -> Option<R> {
    let key = ClassRef::at(k)?;
    let caller = std::panic::Location::caller();
    crate::sim_world::WorldScope::with_current(|scope| {
        let owner = scope.owner?;
        owner.inspect(caller, |world| key.resolve(world).map(|class| read(ee_sim::world::ClassView::from_class(class))))
    })
}

#[track_caller]
pub(crate) fn try_with_class_in<R>(
    owner: &crate::sim_world::WorldCell,
    handle: P,
    read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
) -> Option<R> {
    let caller = std::panic::Location::caller();
    owner.inspect(caller, |world| ClassRef::Handle(handle as u64).resolve(world).map(read))
}

#[cfg(not(test))]
#[track_caller]
pub(crate) fn try_with_class<R>(handle: P, read: impl FnOnce(&ee_sim::world::UnitClass) -> R) -> Option<R> {
    let caller = std::panic::Location::caller();
    crate::sim_world::WorldScope::with_current(|scope| {
        let owner = scope.owner?;
        owner.inspect(caller, |world| ClassRef::Handle(handle as u64).resolve(world).map(read))
    })
}

#[test]
fn class_lookup_uses_the_supplied_world_and_rejects_truncated_indices() {
    let mut world = ee_sim::World::new();
    let id = ee_sim::ids::ClassId::new(1);
    let handle = world.unit_classes_mut().insert(id, ee_sim::world::UnitClass::new());
    assert_eq!(ClassRef::at(1).unwrap().resolve(&world).unwrap().as_handle(), handle);
    assert!(ClassRef::at(65537).is_none());
    assert!(ClassRef::Handle(handle).resolve(&ee_sim::World::new()).is_none());
    world.unit_classes_mut().insert(id, ee_sim::world::UnitClass::new());
    assert!(ClassRef::Handle(handle).resolve(&world).is_none());
}

/// `gUnitClassTable[k]` in `owner` (0 for an empty slot or past the table).
#[track_caller]
pub fn uc_at_in(owner: &crate::sim_world::WorldCell, k: usize) -> P {
    with_class_at_in(owner, k, |c| c.handle() as P).unwrap_or(0)
}

/// `gUnitClassTable[k]` (0 for an empty slot or past the table).
#[track_caller]
pub fn uc_at(k: usize) -> P {
    with_class_at(k, |c| c.handle() as P).unwrap_or(0)
}

/// An `EEUnitClass`'s record.
pub fn uc_fields(uc: P) -> *mut EeUnitsUnitClassFields {
    at_head(uc, core::mem::offset_of!(ee_sim::world::UnitClass, fields))
}

/// `gWorld.mGameOptions` (an `EEGameOptions`: the record at its address).
pub fn world_options() -> *mut crate::app::game_options::EeAppOptionsFields {
    opt_fields(world_options_ptr(g_world()))
}

// ---- round 18, fork B: the records as references, for readers that hold the object live across the read (no C++
// call in between)

/// A unit's `RTSUnit` record ([`un_rts`]).
pub fn rts<'a>(u: P) -> &'a EeUnitsRtsUnitFields {
    un_rts_mut(u)
}

/// Resolves a unit handle to its arena [`ee_sim::ids::UnitId`] inside an already-held `Units` borrow.
pub fn unit_id_in(units: &ee_sim::world::unit::Units, handle: u64) -> Option<ee_sim::ids::UnitId> {
    (handle != 0).then(|| units.id_of_handle(handle)).flatten()
}

/// Resolves a unit handle in `owner` to its arena [`ee_sim::ids::UnitId`], if registered.
#[track_caller]
pub fn arena_unit_id_in(owner: &crate::sim_world::WorldCell, handle: u64) -> Option<ee_sim::ids::UnitId> {
    read_unit_in(owner, UnitKey::Handle(handle as P), |world, unit| world.units().id_of_handle(unit.as_handle()))
}

/// Resolves a unit handle to its arena [`ee_sim::ids::UnitId`], if registered.
pub fn arena_unit_id(handle: u64) -> Option<ee_sim::ids::UnitId> {
    arena_unit_id_in(crate::sim_world::cell(), handle)
}

/// Runs `f` on the `Unit` in `owner`'s `Units` arena for `u` if present.
#[track_caller]
pub fn try_with_unit_in<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: P,
    f: impl FnOnce(&ee_sim::world::unit::Unit) -> R,
) -> Option<R> {
    read_unit_in(owner, UnitKey::Handle(u), |_, unit| Some(f(unit)))
}

/// Runs `f` on the live `Unit` in `owner`'s `Units` arena for `u`.
#[track_caller]
pub fn with_unit_in<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: P,
    f: impl FnOnce(&ee_sim::world::unit::Unit) -> R,
) -> R {
    try_with_unit_in(owner, u, f).expect("live unit")
}

/// Resolve the source and its related records in `owner` before borrowing the edit
/// target mutably. Neither closure may call back into the game.
#[track_caller]
pub(crate) fn edit_unit_in<T, R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    source: P,
    prepare: impl FnOnce(&ee_sim::World, ee_sim::ids::UnitId) -> Option<(ee_sim::ids::UnitId, T)>,
    apply: impl FnOnce(&mut Unit, T) -> R,
) -> Option<R> {
    owner.update(|world| {
        let id = world.units().id_of_handle(source as u64)?;
        let (target, value) = prepare(world, id)?;
        let target = world.units_mut().get_mut(target)?;
        Some(apply(target, value))
    })
}

/// Edit a live unit in `owner` without following any links.
#[track_caller]
pub fn with_unit_mut_in<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: P,
    f: impl FnOnce(&mut Unit) -> R,
) -> R {
    edit_unit_in(owner, u, |_, id| Some((id, ())), |unit, ()| f(unit)).expect("live unit")
}

/// Walks a complex unit's `mPreviousPart` chain to its outermost carrier and its [`ee_sim::ids::UnitId`].
pub fn outer_part_with_id_in(
    units: &ee_sim::world::unit::Units,
    id: ee_sim::ids::UnitId,
    unit: P,
) -> (P, ee_sim::ids::UnitId) {
    let Some(complex) = units.get(id).and_then(|u| u.unit.mComplexUnit) else {
        return (unit, id);
    };
    let carrier = outer_carrier(units, complex);
    (units.handle_of(carrier).expect("live carrier") as P, carrier)
}

pub(super) fn outer_carrier(
    units: &ee_sim::world::unit::Units,
    mut cur_id: ee_sim::ids::UnitId,
) -> ee_sim::ids::UnitId {
    while let Some(prev_id) = units.get(cur_id).expect("live carrier").complex.mPreviousPart {
        cur_id = prev_id;
    }
    cur_id
}

/// Resolves an `Option<UnitId>` in `owner` to its transitional handle (`0` when `None` or absent).
#[track_caller]
pub fn unit_handle_opt_in(owner: &crate::sim_world::WorldCell, id: Option<ee_sim::ids::UnitId>) -> P {
    let Some(id) = id else {
        return 0;
    };
    read_unit_in(owner, UnitKey::Id(id), |_, unit| Some(unit.as_handle() as P)).unwrap_or(0)
}

/// Resolves an `Option<UnitId>` to its transitional handle (`0` when `None` or absent).
pub fn unit_handle_opt(id: Option<ee_sim::ids::UnitId>) -> P {
    unit_handle_opt_in(crate::sim_world::cell(), id)
}

/// `u->mComplexUnit` in `owner` as a transitional handle (`0` when `u == 0` or not a complex unit).
#[track_caller]
pub fn complex_of_in(owner: &dyn ee_sim::world::game_hooks::GameWorld, u: P) -> P {
    read_unit_in(owner, UnitKey::Handle(u), |world, unit| {
        world.units().handle_of(unit.unit.mComplexUnit?).map(|h| h as P)
    })
    .unwrap_or(0)
}

/// `u->mComplexUnit` as a transitional handle (`0` when `u == 0` or not a complex unit).
pub fn complex_of(u: P) -> P {
    complex_of_in(crate::sim_world::cell(), u)
}

/// `u->mComplexUnit` as an opaque pointer (`null` when `u == 0` or not a complex unit).
pub fn complex_ptr(u: P) -> *mut core::ffi::c_void {
    core::ptr::with_exposed_provenance_mut(complex_of(u))
}

/// An active RTS ID uses the reload-aware registry. An existing unit handle can
/// also identify a dying unit still held by the caller.
pub(crate) enum UnitKey {
    FirstPlaced,
    Id(ee_sim::ids::UnitId),
    Handle(P),
    Active(u32),
    PlayerBucket { player: P, id: u32 },
}

impl UnitKey {
    /// Network messages follow RTSWorld::GetUnit through the player slot
    /// encoded in the high byte, including during a staged reload.
    pub(crate) fn message(id: u32) -> Option<Self> {
        let roster = world_rts();
        let slot = id >> 24;
        if slot >= roster.mNumPlayers {
            return None;
        }
        Some(Self::PlayerBucket { player: *roster.mPlayers.get(slot as usize)? as P, id })
    }

    pub(crate) fn resolve(self, world: &ee_sim::World) -> Option<&Unit> {
        match self {
            Self::FirstPlaced => world.units().first_placed(),
            Self::Id(id) => world.units().get(id),
            Self::Handle(handle) => world.units().get_by_handle(handle as u64),
            Self::Active(id) => ee_sim::units::ffi::resolve_unit_in(world, id),
            Self::PlayerBucket { player, id } => ee_sim::units::player_units::player_unit_in(world, player as u64, id),
        }
    }
}

/// Resolve the unit and all associated records in `owner` under one shared borrow.
/// Return copied facts before any callback that might update the world.
#[track_caller]
pub(crate) fn read_unit_in<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    key: UnitKey,
    read: impl FnOnce(&ee_sim::World, &Unit) -> Option<R>,
) -> Option<R> {
    if matches!(key, UnitKey::Handle(0)) {
        return None;
    }
    owner.inspect(|world| key.resolve(world).and_then(|unit| read(world, unit)))
}

/// Walk a player's current chain in `owner` under one arena borrow. Project owned
/// facts here and invoke game callbacks only once the scan returns.
#[track_caller]
pub(crate) fn visit_player_units_in(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: &ee_sim::world::PlayerView<'_>,
    mut visit: impl FnMut(&ee_sim::World, ee_sim::world::UnitView<'_>),
) {
    let head = player.player().objects.mFirstUnit.raw();
    read_unit_in(owner, UnitKey::Handle(head), |world, _| {
        for unit in player.units_in(world) {
            visit(world, unit);
        }
        Some(())
    });
}

/// Walk a player's current chain under one arena borrow. Project owned
/// facts here and invoke game callbacks only once the scan returns.
pub(crate) fn visit_player_units(
    player: &ee_sim::world::PlayerView<'_>,
    visit: impl FnMut(&ee_sim::World, ee_sim::world::UnitView<'_>),
) {
    visit_player_units_in(crate::sim_world::cell(), player, visit);
}

/// `u->mPlayer` in `owner` as a transitional handle (`0` when `None` or absent).
#[track_caller]
pub fn unit_player_in(owner: &dyn ee_sim::world::game_hooks::GameWorld, u: P) -> P {
    read_unit_in(owner, UnitKey::Handle(u), |world, unit| Some(world.player_handle(unit.rts.mPlayer?) as P))
        .unwrap_or(0)
}

/// `u->mPlayer` as a transitional handle (`0` when `None` or absent).
pub fn unit_player(u: P) -> P {
    unit_player_in(crate::sim_world::cell(), u)
}

/// A linked head is carried too. Preserve the raw link test even if a
/// predecessor has gone stale and the walk falls back to the starting unit.
pub(crate) fn linked_carrier(u: P) -> Option<P> {
    read_unit_in(crate::sim_world::cell(), UnitKey::Handle(u), |world, unit| {
        (unit.complex.mPreviousPart.is_some() || unit.complex.mNextPart.is_some())
            .then(|| ee_sim::units::cu_inline::outermost_carrier(world.units(), unit).as_handle() as P)
    })
}

/// Preserve staged player handles while reading the class of the same unit.
#[cfg(not(test))]
pub(crate) fn owner_and_type(u: P) -> Option<(P, u32)> {
    read_unit_in(crate::sim_world::cell(), UnitKey::Handle(u), |world, unit| {
        let owner = unit.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P);
        Some((owner, world.class(unit.unit.mUnitClass?)?.fields.mUnitType))
    })
}

/// Read the class while its unit and class table are borrowed together in `owner`.
/// Finish the read before calling back into the game or simulation.
#[track_caller]
pub(crate) fn try_with_unit_class_in<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: P,
    read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
) -> Option<R> {
    read_unit_in(owner, UnitKey::Handle(u), |world, unit| world.class(unit.unit.mUnitClass?).map(read))
}

/// Read the class while its unit and class table are borrowed together.
/// Finish the read before calling back into the game or simulation.
#[cfg(not(test))]
pub(crate) fn try_with_unit_class<R>(u: P, read: impl FnOnce(&ee_sim::world::UnitClass) -> R) -> Option<R> {
    try_with_unit_class_in(crate::sim_world::cell(), u, read)
}

/// `u->mUnitClass` in `owner` as a transitional handle (`0` when `None` or absent).
#[track_caller]
pub fn unit_class_in(owner: &dyn ee_sim::world::game_hooks::GameWorld, u: P) -> P {
    try_with_unit_class_in(owner, u, |class| class.as_handle() as P).unwrap_or(0)
}

/// `u->mUnitClass` as a transitional handle (`0` when `None` or absent).
pub fn unit_class(u: P) -> P {
    unit_class_in(crate::sim_world::cell(), u)
}

/// `u->mTile` as a transitional handle (`0` when `None` or absent).
pub fn unit_tile(u: P) -> P {
    read_unit_in(crate::sim_world::cell(), UnitKey::Handle(u), |world, unit| {
        world.map()?.tile_at_pos(unit.rts.mTile?).map(|tile| tile.as_handle() as P)
    })
    .unwrap_or(0)
}

/// Snapshot the complex part's transform in `owner` for placement and aiming.
#[track_caller]
pub(crate) fn complex_location_in(
    owner: &crate::sim_world::WorldCell,
    unit: P,
) -> ee_base::math::types::GeTransformation {
    read_unit_in(owner, UnitKey::Handle(unit), |world, u| {
        Some(world.units().get(u.unit.mComplexUnit?)?.physical_model.location)
    })
    .expect("live complex unit")
}

/// `unit->mComplexUnit->mUnitClass` resolved via the `Units` arena.
pub fn unit_complex_class(unit: P) -> P {
    read_unit_in(crate::sim_world::cell(), UnitKey::Handle(unit), |world, unit| {
        let complex = world.units().get(unit.unit.mComplexUnit?)?;
        Some(world.class(complex.unit.mUnitClass?)?.as_handle() as P)
    })
    .unwrap_or(0)
}

/// `static_cast<EEUnit*>(unit->mNext)`: the owner's next unit (0 at the end).
pub fn unit_next(u: P) -> P {
    read_unit_in(crate::sim_world::cell(), UnitKey::Handle(u), |world, unit| {
        world.units().handle_of(unit.rts.mNext?).map(|h| h as P)
    })
    .unwrap_or(0)
}

/// The following unit in the world's x-sorted chain.
pub fn unit_tile_next(u: P) -> P {
    try_with_unit_in(crate::sim_world::cell(), u, |unit| unit.tile_node.map_or(0, |link| link.next)).unwrap_or(0)
}

/// `player->IsHuman()` (its kind tag)
pub fn player_is_human(owner: &dyn ee_sim::world::game_hooks::GameWorld, p: P) -> bool {
    owner.inspect(|w| ee_sim::units::player_kind::kind_of(w, p as u64))
        == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human
}

/// An `EEUnit`'s record ([`un_fields`]).
pub fn un<'a>(u: P) -> &'a mut EeUnitsUnitFields {
    at_head_mut(u, core::mem::offset_of!(Unit, unit))
}

/// `EEUnitClass::IsSidePart(gate)`: the gate's last part with one before it, or its middle part (second to last
/// with one before it).
pub fn gate_is_side_part_in(world: &ee_sim::World, gate: &Unit) -> bool {
    let part = &gate.complex;
    part.mPreviousPart.is_some()
        && part
            .mNextPart
            .is_none_or(|next| world.units().get(next).expect("live gate next").complex.mNextPart.is_none())
}

/// An `EEComplexUnit`'s record ([`cx_fields`]).
pub fn cx<'a>(c: P) -> &'a mut EeUnitsComplexUnitFields {
    at_head_mut(c, core::mem::offset_of!(Unit, complex))
}

/// A unit class's record ([`uc_fields`]).
pub fn uc<'a>(c: P) -> &'a EeUnitsUnitClassFields {
    uc_mut(c)
}

/// A unit class's pointer members (`EeUnitsUnitClassLinks`).
pub fn uc_links<'a>(c: P) -> &'a EeUnitsUnitClassLinks {
    &at_head_mut::<ee_sim::world::UnitClass>(c, 0).links
}

/// An `EEUnitClassUpgrade`'s plain record (a unit's `mStats`).
pub fn stats<'a>(s: P) -> &'a EeUnitsUnitClassUpgradeFields {
    &at_head_mut::<ee_sim::world::UnitClassUpgrade>(s, 0).fields
}

/// An `EEUnitClassUpgrade`'s pointer members.
pub fn stats_links<'a>(s: P) -> &'a EeUnitsUnitClassUpgradeLinks {
    &at_head_mut::<ee_sim::world::UnitClassUpgrade>(s, 0).links
}

/// An `EETown`'s record (`EeTownFields`).
pub fn town<'a>(t: P) -> &'a EeTownFields {
    &at_head_mut::<ee_sim::cp::town::EeCpTownObj>(t, 0).town
}

/// A live `EePhysicsObject` by address.
pub fn physics_obj<'a>(physics: P) -> &'a mut crate::physics::EePhysicsObject {
    at_head_mut(physics, 0)
}

/// Copy the record before any call that can reenter the physics worker.
pub fn physics_saved(physics: P) -> EeUnitsPhysicsSaved {
    physics_obj(physics).shared.clock.saved()
}

pub fn g_physics_saved() -> EeUnitsPhysicsSaved {
    physics_saved(super::globals::get!(gPhysics) as P)
}

/// `gPhysics`' `RTSPhysics` record.
pub fn g_physics_rts<'a>() -> &'a mut EeRtsPhysicsFields {
    physics_rts(super::globals::get!(gPhysics) as P)
}

/// A physics' `RTSPhysics` record.
pub fn physics_rts<'a>(physics: P) -> &'a mut EeRtsPhysicsFields {
    &mut physics_obj(physics).rts
}

/// Access the current HUD only for the duration of the field operation.
pub fn with_main_form<R>(
    f: impl FnOnce(&mut crate::screens::main_form_fields::EeScreensMainFormFields) -> R,
) -> Option<R> {
    crate::screens::main_form_fields::with_fields(crate::screens::ui_objects::main_game_form() as usize, f)
}

/// `gWorld.mLobbyOptions`' record (`gGameOptions`: the world's cast, one case).
pub fn lobby_options<'a>() -> &'a mut crate::app::game_options::EeAppOptionsFields {
    opt_mut(lobby_options_ptr())
}

/// `&gWorld.mLobbyOptions` (the `EEGameOptions` whose record [`lobby_options`] is).
pub fn lobby_options_ptr() -> P {
    g_world() + core::mem::offset_of!(super::global_objects::WorldM, mLobbyOptions)
}

/// A terrain type's record (`EETerrainTypeTable`'s only base, no vtable: the same address).
pub fn terrain_type<'a>(t: P) -> &'a mut ee_data::tables::EeDataTerrainTypeFields {
    at_head_mut(t, 0)
}

/// Snapshot the live map dimensions without lending a mutable record across callbacks.
pub fn world_map_rts() -> ee_sim::world::map_fields::EeUnitsRtsMapFields {
    *super::map::rts(super::map::world_map())
}

/// A terrain's record (`EETerrainTable`'s base: its cast, one case).
pub fn terrain<'a>(t: P) -> &'a mut ee_data::tables::EeDataTerrainFields {
    super::db_media::terrain_fields(t)
}

/// A unit class's upgrade table (`mImprovements`: its Rust record).
pub fn improvements<'a>(c: P) -> &'a ee_data::tables::EeDataUpgradeFields {
    at_head_mut(uc_links(c).mImprovements.as_ptr() as P, 0)
}

/// `gUserInterface`'s record (the UI object is live: the C++ read it through the global).
pub fn user_interface() -> std::sync::Arc<crate::screens::ui_objects::EeScreensUserInterfaceFields> {
    crate::screens::ui_objects::ui().expect("gUserInterface")
}

// gWorld's two records (`RTSWorld`'s, `EEWorld`'s): global_objects owns them; copies to read, closures to write.
pub use super::global_objects::{
    with_world_fields, with_world_fields_mut, with_world_rts, with_world_rts_mut, world_fields, world_rts,
};

// `gGamePreferences`' settings (`GetSettings()`): global_objects owns them; reads are shared and writes scoped.
pub use super::global_objects::{settings_snapshot, with_settings, with_settings_mut};

/// `w->mPlayers[i]` (0 for an empty slot; `w` is gWorld).
pub fn world_player(w: P, i: usize) -> P {
    let _ = w;
    world_rts().mPlayers[i] as P
}

/// `w->GetCurrentPlayer()`: `mPlayers[mCurrentPlayer]` (`w` is gWorld).
pub fn world_current_player(w: P) -> P {
    world_player(w, world_fields().mCurrentPlayer as usize)
}

/// A calamity's pointer members and effect handle (`EeCalamityLinks`, after its `EeCalamityFields`).
pub fn cal_links<'a>(c: P) -> &'a mut ee_sim::tech::calamity_record::EeCalamityLinks {
    at_head_mut(c, core::mem::offset_of!(CalamityHead, links))
}

// ---- round 18, fork C: `gWorld`'s records (direct `WorldM` access)

/// `&gWorld`.
pub fn g_world() -> P {
    super::global_objects::gWorld.as_mut_ptr() as P
}

/// `gWorld.mPlayers[i]` (0 for an empty slot).
pub fn g_player(i: usize) -> P {
    world_player(g_world(), i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_records_are_the_object_plus_the_struct_offsets() {
        let o: P = 0x1000;
        // a unit's records are at `Unit`'s field offsets
        assert_eq!(un_rts(o) as P, 0x1000 + core::mem::offset_of!(Unit, rts));
        assert_eq!(un_fields(o) as P, 0x1000 + core::mem::offset_of!(Unit, unit));
        assert_eq!(cx_fields(o) as P, 0x1000 + core::mem::offset_of!(Unit, complex));
        assert_eq!(uc_fields(o) as P, 0x1000 + std::mem::offset_of!(ee_sim::world::UnitClass, fields));
    }

    #[test]
    fn players_are_borrowed_from_the_world_one_writer_at_a_time() {
        let pl = crate::sim_world::with_world_mut(|w| w.register_unplaced_player(Box::new(Player::new()))) as P;
        with_player_mut(pl, |p| {
            p.rts.mPlayerID = 3;
            p.saved.mEnemies[2] = 1;
            p.fields.mShareBonus = 7;
        });
        assert_eq!(player_id(pl), 3);
        assert_eq!(player_saved(pl).mEnemies[2], 1);
        assert_eq!(with_player(pl, |p| p.fields.mShareBonus), 7);
        assert_eq!(presented_player(pl).rts.mPlayerID, 3);
        // no player: None, not a dangling record
        assert_eq!(try_with_player(0, |p| p.rts.mPlayerID), None);
        assert_eq!(try_with_player_mut(pl + 8, |p| p.rts.mPlayerID), None);
        // a second borrow nested inside a writer (e.g. a callback) panics instead of aliasing the `&mut Player`
        let nested = std::panic::catch_unwind(|| with_player_mut(pl, |_| with_player(pl, |p| p.rts.mPlayerID)));
        assert!(nested.is_err());
        let nested = std::panic::catch_unwind(|| with_player(pl, |_| with_player_mut(pl, |p| p.rts.mSlot = 1)));
        assert!(nested.is_err());
        // the record is unchanged by the refused edits and the World is usable again
        assert_eq!(player_rts(pl).mSlot, Player::new().rts.mSlot);
    }

    #[test]
    fn g_world_is_the_global_world_storage() {
        assert_eq!(g_world(), super::super::global_objects::gWorld.as_mut_ptr() as P);
        assert_eq!(std::mem::offset_of!(super::super::global_objects::WorldM, rts), 0);
    }

    #[test]
    fn unit_edits_and_reads_stay_isolated_across_world_cells_sharing_unit_slots() {
        fn populate(
            cell: &crate::sim_world::WorldCell,
            (rts_id, hp, power): (u32, i32, i32),
        ) -> (ee_sim::ids::UnitId, P, ee_sim::ids::UnitId, P) {
            cell.update(std::panic::Location::caller(), |world| {
                let mut source = Box::new(Unit::new(false));
                source.rts.mUnitID = rts_id;
                source.unit.mHitPoints = hp;
                let (source_id, source_handle) = world.units_mut().insert(source, false);

                let mut complex = Box::new(Unit::new(true));
                complex.rts.mUnitID = rts_id + 1;
                complex.complex.mPower = power;
                let (complex_id, complex_handle) = world.units_mut().insert(complex, false);

                world.units_mut().get_mut(source_id).unwrap().unit.mComplexUnit = Some(complex_id);
                world.units_mut().get_mut(complex_id).unwrap().unit.mComplexUnit = Some(complex_id);
                (source_id, source_handle as P, complex_id, complex_handle as P)
            })
        }

        let first = crate::sim_world::WorldCell::isolated();
        let second = crate::sim_world::WorldCell::isolated();
        let (first_src_id, first_src, first_cx_id, first_cx) = populate(&first, (100, 40, 10));
        let (second_src_id, second_src, second_cx_id, second_cx) = populate(&second, (100, 95, 25));

        // Both isolated WorldCell arenas assign identical generational UnitId slots.
        assert_eq!(first_src_id, second_src_id);
        assert_eq!(first_cx_id, second_cx_id);

        assert_eq!(read_unit_in(&first, UnitKey::Id(first_src_id), |_, u| Some(u.unit.mHitPoints)), Some(40));
        assert_eq!(read_unit_in(&second, UnitKey::Id(second_src_id), |_, u| Some(u.unit.mHitPoints)), Some(95));
        assert_eq!(read_unit_in(&second, UnitKey::Handle(first_src), |_, u| Some(u.unit.mHitPoints)), None);

        assert_eq!(try_with_unit_in(&first, first_src, |u| (u.rts.mUnitID, u.unit.mHitPoints)), Some((100, 40)));
        assert_eq!(try_with_unit_in(&second, second_src, |u| (u.rts.mUnitID, u.unit.mHitPoints)), Some((100, 95)));
        assert_eq!(try_with_unit_in(&second, first_src, |u| u.unit.mHitPoints), None);
        assert_eq!(try_with_unit_in(&first, second_src, |u| u.unit.mHitPoints), None);
        assert_eq!(try_with_unit_in(&first, 0, |u| u.unit.mHitPoints), None);

        assert_eq!(with_unit_in(&first, first_cx, |u| (u.rts.mUnitID, u.complex.mPower)), (101, 10));
        assert_eq!(with_unit_in(&second, second_cx, |u| (u.rts.mUnitID, u.complex.mPower)), (101, 25));
        assert_eq!(arena_unit_id_in(&first, first_src as u64), Some(first_src_id));
        assert_eq!(arena_unit_id_in(&second, first_src as u64), None);
        assert_eq!(arena_unit_id_in(&second, second_src as u64), Some(second_src_id));
        assert_eq!(complex_of_in(&first, first_src), first_cx);
        assert_eq!(complex_of_in(&second, second_src), second_cx);
        assert_eq!(complex_of_in(&second, first_src), 0);
        assert_eq!(unit_handle_opt_in(&first, Some(first_src_id)), first_src);
        assert_eq!(unit_handle_opt_in(&second, Some(second_src_id)), second_src);

        with_unit_mut_in(&first, first_src, |u| {
            u.unit.mHitPoints = 17;
            u.rts.mIsEditorSelected = true;
        });
        assert_eq!(
            read_unit_in(&first, UnitKey::Id(first_src_id), |_, u| Some((u.unit.mHitPoints, u.rts.mIsEditorSelected))),
            Some((17, true))
        );
        assert_eq!(
            read_unit_in(&second, UnitKey::Id(second_src_id), |_, u| {
                Some((u.unit.mHitPoints, u.rts.mIsEditorSelected))
            }),
            Some((95, false))
        );

        assert_eq!(
            edit_unit_in(
                &second,
                first_src,
                |w, id| Some((w.units().get(id)?.unit.mComplexUnit?, 88)),
                |target, power| target.complex.mPower = power,
            ),
            None
        );
        let applied = edit_unit_in(
            &second,
            second_src,
            |w, id| Some((w.units().get(id)?.unit.mComplexUnit?, 88)),
            |target, power| {
                target.complex.mPower = power;
                target.complex.mCloaked = 3;
                target.as_handle() as P
            },
        );
        assert_eq!(applied, Some(second_cx));
        assert_eq!(
            read_unit_in(&first, UnitKey::Handle(first_cx), |_, u| Some((u.complex.mPower, u.complex.mCloaked))),
            Some((10, 0))
        );
        let second_dyn: &dyn ee_sim::world::game_hooks::GameWorld = &second;
        assert_eq!(
            read_unit_in(second_dyn, UnitKey::Id(second_cx_id), |_, u| Some((u.complex.mPower, u.complex.mCloaked))),
            Some((88, 3))
        );
        assert_eq!(with_unit_in(&first, first_cx, |u| (u.complex.mPower, u.complex.mCloaked)), (10, 0));
        assert_eq!(with_unit_in(&second, second_cx, |u| (u.complex.mPower, u.complex.mCloaked)), (88, 3));
    }
}

/// Remembered buildings can outlive the source unit. Their recorded frame
/// and built state retain their meaning even after removal from the map.
pub mod dop {
    use super::P;
    use ee_sim::ids::DoppelgangerId;
    use ee_sim::units::obj_fields::DoppelgangerObj;

    #[derive(Clone, Copy)]
    pub struct ImageClass {
        pub handle: P,
        pub tree: bool,
        pub obstacle: bool,
        pub faces_camera: bool,
        pub air: bool,
        pub scale: f32,
        pub shadow: f32,
        pub ff4: f32,
        pub collision: f32,
        pub tile_size: i32,
        pub category: u32,
        pub kind: u32,
        pub family: u32,
    }

    /// Owned image fields and the owner's current upgrade. Re-read the
    /// record after loading media, which may have changed the frame.
    #[derive(Default)]
    pub struct Image {
        pub object: DoppelgangerObj,
        pub owner: P,
        pub class: Option<ImageClass>,
        pub live_foundation: bool,
        pub model: P,
        pub maximum: Option<i32>,
    }

    impl Image {
        pub fn animation(&self) -> i32 {
            self.object.complex_fields().map_or(0, |c| c.mAnimation as i32)
        }

        pub fn frame(&self) -> u32 {
            self.object.complex_fields().map_or(0, |c| c.mFrame)
        }
    }

    #[track_caller]
    pub fn image(owner: &crate::sim_world::WorldCell, id: DoppelgangerId) -> Image {
        let caller = std::panic::Location::caller();
        owner.inspect(caller, |world| {
            let Some(&object) = world.doppelganger(id) else { return Image::default() };
            let unit = world.units().get_by_handle(object.base.mUnit.raw() as u64);
            let owner = unit.and_then(|u| u.rts.mPlayer).map_or(0, |id| world.player_handle(id));
            let class = unit.and_then(|u| world.class(u.unit.mUnitClass?));
            let live_foundation = unit.is_some_and(|u| {
                u.rts.mTileNode.is_some()
                    && u.unit
                        .mComplexUnit
                        .and_then(|id| world.units().get(id))
                        .is_some_and(|cx| cx.complex.mIsFoundation)
            });
            let upgrade = class.and_then(|c| {
                let upgrades = &world.player_by_handle(owner)?.objects.upgrades;
                world.upgrade(*upgrades.get(c.fields.mUnitType as usize)?)
            });
            let model = object
                .complex_fields()
                .map_or_else(|| upgrade.map_or(0, |up| up.model_handle() as P), |cx| cx.mModel.raw());
            Image {
                object,
                owner: owner as P,
                class: class.map(|c| {
                    let f = &c.fields;
                    ImageClass {
                        handle: c.as_handle() as P,
                        tree: f.mIsTree,
                        obstacle: f.mIsObstacle,
                        faces_camera: f.mFacesCamera,
                        air: f.mDomains & 1 != 0,
                        scale: f.mScale,
                        shadow: f.mShadowScale,
                        ff4: f.mL170,
                        collision: f.mInnerCollisionSphere,
                        tile_size: f.mTileSize,
                        category: f.mCategory,
                        kind: f.mUnitType,
                        family: f.mFamily,
                    }
                }),
                live_foundation,
                model,
                maximum: upgrade.map(|up| up.fields.mMaxHitPoints),
            }
        })
    }
}
