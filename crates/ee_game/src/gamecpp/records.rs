//! The Rust records the C++ game objects derive from, at the world layout's offsets (ee_sim world layout.rs:
//! `EEWorldLayoutRegister` registers them from the build's own `static_cast`s): a unit's `EeUnitsRtsUnitFields`,
//! `EeUnitsUnitFields` and `EeUnitsComplexUnitFields`, a class's `EeUnitsUnitClassFields`, a player's
//! `EeUnitsRtsPlayerFields`, `EeUnitsPlayerSaved` and `EeUnitsPlayerFields` (were EEGameOps.cpp's `UnRts`,
//! `UnFields`, `CxFields`, `UcFields`, `PlRts`, `PlSaved` and `PlFields` cases: one cast each). A player's records
//! are at its head's offsets (ee_sim world heads.rs `PlayerHead`), not layout entries.

use ee_sim::app::options_fields::EeAppOptionsFields;
use ee_sim::cp::town::EeTownFields;
use ee_sim::world::heads::CalamityHead;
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

pub use super::global_objects::{
    calamity_class, calamity_fields, calamity_links, contagion_functor, edit_calamity, edit_calamity_class,
    edit_contagion_functor, with_calamity,
};
pub use super::global_objects::{edit_environment, edit_state, state_record, with_environment, with_state};
pub use super::global_objects::{edit_options, edit_options_player, options, options_player, with_options};
pub use super::global_objects::{edit_state_checksum, with_state_checksum};

/// A copy of the world's game options' plain members.
pub fn world_options(w: P) -> EeAppOptionsFields {
    options(world_options_ptr(w))
}

/// Change the world's game options' plain members.
pub fn edit_world_options<R>(w: P, f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    edit_options(world_options_ptr(w), f)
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
pub(crate) fn try_with_player<R>(pl: P, read: impl FnOnce(&Player) -> R, sim_world: &ee_sim::World) -> Option<R> {
    if pl == 0 {
        return None;
    }
    {
        let world = &*sim_world;
        world.player_by_handle(pl as u64).map(read)
    }
}

/// Edit player `pl` under the game `World`'s exclusive borrow: [`try_with_player`]'s rules, one writer at a time.
#[track_caller]
pub(crate) fn try_with_player_mut<R>(
    pl: P,
    edit: impl FnOnce(&mut Player) -> R,
    sim_world: &mut ee_sim::World,
) -> Option<R> {
    if pl == 0 {
        return None;
    }
    {
        let world = &mut *sim_world;
        world.player_by_handle_mut(pl as u64).map(edit)
    }
}

/// [`try_with_player`] for a player the caller knows is live (panics otherwise: the C++ dereferenced it).
#[track_caller]
pub(crate) fn with_player<R>(pl: P, read: impl FnOnce(&Player) -> R, sim_world: &ee_sim::World) -> R {
    try_with_player(pl, read, sim_world).expect("live player")
}

/// [`try_with_player_mut`] for a player the caller knows is live.
#[track_caller]
pub(crate) fn with_player_mut<R>(pl: P, edit: impl FnOnce(&mut Player) -> R, sim_world: &mut ee_sim::World) -> R {
    try_with_player_mut(pl, edit, sim_world).expect("live player")
}

/// A copy of player `pl`'s `RTSPlayer` record.
#[track_caller]
pub(crate) fn player_rts(pl: P, sim_world: &ee_sim::World) -> EeUnitsRtsPlayerFields {
    with_player(pl, |p| p.rts, sim_world)
}

/// A copy of player `pl`'s saved numbers.
#[track_caller]
pub(crate) fn player_saved(pl: P, sim_world: &ee_sim::World) -> EeUnitsPlayerSaved {
    with_player(pl, |p| p.saved, sim_world)
}

/// `player->GetPlayerID()`.
#[track_caller]
pub(crate) fn player_id(pl: P, sim_world: &ee_sim::World) -> u32 {
    with_player(pl, |p| p.rts.mPlayerID, sim_world)
}

// ---- Units, unit classes and class upgrades: borrowed from the game's `World` (its arenas), as players are

/// Read live unit `u` under a shared borrow of the game's `World` (panics for a handle no live unit has: the C++
/// dereferenced it). As [`try_with_player`]: copy facts out; `read` must not call back into the game.
#[track_caller]
pub(crate) fn with_unit<R>(u: P, read: impl FnOnce(&Unit) -> R, sim_world: &ee_sim::World) -> R {
    with_unit_in(u, read, sim_world)
}

/// Edit live unit `u` under the game `World`'s exclusive borrow (one writer; a nested access panics).
#[track_caller]
pub(crate) fn with_unit_mut<R>(u: P, edit: impl FnOnce(&mut Unit) -> R, sim_world: &mut ee_sim::World) -> R {
    with_unit_mut_in(u, edit, sim_world)
}

/// Read unit class `c` (its transitional handle) under a shared borrow of the game's `World`.
#[track_caller]
pub(crate) fn with_class<R>(c: P, read: impl FnOnce(&ee_sim::world::UnitClass) -> R, world: &ee_sim::World) -> R {
    ClassRef::Handle(c as u64).resolve(world).map(read).expect("live unit class")
}

/// Read class upgrade `s` (a unit's `mStats`, its transitional handle) under a shared borrow of the game's `World`.
#[track_caller]
pub(crate) fn with_upgrade<R>(
    s: P,
    read: impl FnOnce(&ee_sim::world::UnitClassUpgrade) -> R,
    world: &ee_sim::World,
) -> R {
    world.upgrade(s as u64).map(read).expect("live class upgrade")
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
    let t = with_calamity(c, |h| h.tail.mTilePlaceHolder1);
    [t.mX, t.mY]
}

/// A calamity class's record (`EECalamityClass`'s only base and its only data: no vtable, no member of its own, so the
/// record is at the class's address; game core round 25, was the KlFields case).
pub fn kl_fields(kl: P) -> *mut ee_sim::tech::calamity_class::EeCalamityClassFields {
    kl as *mut _
}

/// The world's game options (`&w->mGameOptions`, an `EEGameOptions*`).
pub fn world_options_ptr(w: P) -> P {
    w + core::mem::offset_of!(super::global_objects::WorldM, mGameOptions)
}

/// `&st->mGameOptions` (a game state's `EEGameOptions`; every `EEGameState` has gGameState's layout, global_objects.rs).
pub fn state_options_ptr(st: P) -> P {
    st + super::global_objects::STATE_OPTIONS
}

/// A copy of a game state's options' plain members.
pub fn state_options(st: P) -> EeAppOptionsFields {
    options(state_options_ptr(st))
}

/// Change a game state's options' plain members.
pub fn edit_state_options<R>(st: P, f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    edit_options(state_options_ptr(st), f)
}

/// Change `gGameState.mGameOptions`' plain members.
pub fn edit_g_state_options<R>(f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    edit_state_options(super::global_objects::state(), f)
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
    pub map: P,
    slots: [P; ee_sim::world::view::EE_WORLD_PLAYER_SLOTS],
    pub count: u32,
    pub current_index: i32,
}

impl PublishedWorld {
    pub(crate) fn from_world(world: &ee_sim::World) -> Self {
        let Some(view) = ee_sim::world::WorldView::from_world(world) else { return Self::default() };
        Self::from_fields(view.rts().get(), view.fields().get().mCurrentPlayer)
    }

    fn from_fields(rts: &ee_sim::records::EeRtsWorldFields, current_index: i32) -> Self {
        Self { map: rts.mMap as P, slots: rts.mPlayers.map(|p| p as P), count: rts.mNumPlayers, current_index }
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

pub(crate) fn with_class_at_in<R>(
    world: &ee_sim::World,
    k: usize,
    read: impl FnOnce(ee_sim::world::view::ClassView<'_>) -> R,
) -> Option<R> {
    ClassRef::at(k)?.resolve(world).map(|class| read(ee_sim::world::ClassView::from_class(class)))
}

pub(crate) fn try_with_class_in<R>(
    world: &ee_sim::World,
    handle: P,
    read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
) -> Option<R> {
    ClassRef::Handle(handle as u64).resolve(world).map(read)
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

/// Resolve a unit class in the caller's arena.
pub fn uc_at_in(world: &ee_sim::World, k: usize) -> P {
    with_class_at_in(world, k, |c| c.handle() as P).unwrap_or(0)
}

/// An `EEUnitClass`'s record.
pub fn uc_fields(uc: P) -> *mut EeUnitsUnitClassFields {
    at_head(uc, core::mem::offset_of!(ee_sim::world::UnitClass, fields))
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
pub fn arena_unit_id_in(handle: u64, sim_world: &ee_sim::World) -> Option<ee_sim::ids::UnitId> {
    read_unit_in(UnitKey::Handle(handle as P), |world, unit| world.units().id_of_handle(unit.as_handle()), sim_world)
}

/// Resolves a unit handle to its arena [`ee_sim::ids::UnitId`], if registered.
pub fn arena_unit_id(handle: u64, sim_world: &ee_sim::World) -> Option<ee_sim::ids::UnitId> {
    arena_unit_id_in(handle, sim_world)
}

/// Runs `f` on the `Unit` in `owner`'s `Units` arena for `u` if present.
#[track_caller]
pub fn try_with_unit_in<R>(
    u: P,
    f: impl FnOnce(&ee_sim::world::unit::Unit) -> R,
    sim_world: &ee_sim::World,
) -> Option<R> {
    read_unit_in(UnitKey::Handle(u), |_, unit| Some(f(unit)), sim_world)
}

/// Runs `f` on the live `Unit` in `owner`'s `Units` arena for `u`.
#[track_caller]
pub fn with_unit_in<R>(u: P, f: impl FnOnce(&ee_sim::world::unit::Unit) -> R, sim_world: &ee_sim::World) -> R {
    try_with_unit_in(u, f, sim_world).expect("live unit")
}

/// Resolve the source and its related records in `owner` before borrowing the edit
/// target mutably. Neither closure may call back into the game.
#[track_caller]
pub(crate) fn edit_unit_in<T, R>(
    source: P,
    prepare: impl FnOnce(&ee_sim::World, ee_sim::ids::UnitId) -> Option<(ee_sim::ids::UnitId, T)>,
    apply: impl FnOnce(&mut Unit, T) -> R,
    sim_world: &mut ee_sim::World,
) -> Option<R> {
    (|world: &mut ee_sim::World| {
        let id = world.units().id_of_handle(source as u64)?;
        let (target, value) = prepare(world, id)?;
        let target = world.units_mut().get_mut(target)?;
        Some(apply(target, value))
    })(sim_world)
}

/// Edit a live unit in `owner` without following any links.
#[track_caller]
pub fn with_unit_mut_in<R>(u: P, f: impl FnOnce(&mut Unit) -> R, sim_world: &mut ee_sim::World) -> R {
    edit_unit_in(u, |_, id| Some((id, ())), |unit, ()| f(unit), sim_world).expect("live unit")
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
pub fn unit_handle_opt_in(id: Option<ee_sim::ids::UnitId>, sim_world: &ee_sim::World) -> P {
    let Some(id) = id else {
        return 0;
    };
    read_unit_in(UnitKey::Id(id), |_, unit| Some(unit.as_handle() as P), sim_world).unwrap_or(0)
}

/// Resolves an `Option<UnitId>` to its transitional handle (`0` when `None` or absent).
pub fn unit_handle_opt(id: Option<ee_sim::ids::UnitId>, sim_world: &ee_sim::World) -> P {
    unit_handle_opt_in(id, sim_world)
}

/// `u->mComplexUnit` in `owner` as a transitional handle (`0` when `u == 0` or not a complex unit).
#[track_caller]
pub fn complex_of_in(u: P, sim_world: &ee_sim::World) -> P {
    read_unit_in(
        UnitKey::Handle(u),
        |world, unit| world.units().handle_of(unit.unit.mComplexUnit?).map(|h| h as P),
        sim_world,
    )
    .unwrap_or(0)
}

/// `u->mComplexUnit` as a transitional handle (`0` when `u == 0` or not a complex unit).
pub fn complex_of(u: P, sim_world: &ee_sim::World) -> P {
    complex_of_in(u, sim_world)
}

/// `u->mComplexUnit` as an opaque pointer (`null` when `u == 0` or not a complex unit).
pub fn complex_ptr(u: P, sim_world: &ee_sim::World) -> *mut core::ffi::c_void {
    core::ptr::with_exposed_provenance_mut(complex_of(u, sim_world))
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
    pub(crate) fn message(id: u32, sim_world: &ee_sim::World) -> Option<Self> {
        let roster = world_rts(&sim_world.shared);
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
    key: UnitKey,
    read: impl FnOnce(&ee_sim::World, &Unit) -> Option<R>,
    sim_world: &ee_sim::World,
) -> Option<R> {
    if matches!(key, UnitKey::Handle(0)) {
        return None;
    }
    key.resolve(sim_world).and_then(|unit| read(sim_world, unit))
}

/// Walk a player's current chain in `owner` under one arena borrow. Project owned
/// facts here and invoke game callbacks only once the scan returns.
#[track_caller]
pub(crate) fn visit_player_units_in(
    player: &ee_sim::world::PlayerView<'_>,
    mut visit: impl FnMut(&ee_sim::World, ee_sim::world::UnitView<'_>),
    sim_world: &ee_sim::World,
) {
    let head = player.player().objects.mFirstUnit.raw();
    read_unit_in(
        UnitKey::Handle(head),
        |world, _| {
            for unit in player.units_in(world) {
                visit(world, unit);
            }
            Some(())
        },
        sim_world,
    );
}

/// Walk a player's current chain under one arena borrow. Project owned
/// facts here and invoke game callbacks only once the scan returns.
pub(crate) fn visit_player_units(
    player: &ee_sim::world::PlayerView<'_>,
    visit: impl FnMut(&ee_sim::World, ee_sim::world::UnitView<'_>),
    sim_world: &ee_sim::World,
) {
    visit_player_units_in(player, visit, sim_world);
}

/// `u->mPlayer` in `owner` as a transitional handle (`0` when `None` or absent).
#[track_caller]
pub fn unit_player_in(u: P, sim_world: &ee_sim::World) -> P {
    read_unit_in(UnitKey::Handle(u), |world, unit| Some(world.player_handle(unit.rts.mPlayer?) as P), sim_world)
        .unwrap_or(0)
}

/// `u->mPlayer` as a transitional handle (`0` when `None` or absent).
pub fn unit_player(u: P, sim_world: &ee_sim::World) -> P {
    unit_player_in(u, sim_world)
}

/// Preserve staged player handles while reading the class of the same unit.
#[cfg(not(test))]
pub(crate) fn owner_and_type(u: P, sim_world: &ee_sim::World) -> Option<(P, u32)> {
    read_unit_in(
        UnitKey::Handle(u),
        |world, unit| {
            let owner = unit.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P);
            Some((owner, world.class(unit.unit.mUnitClass?)?.fields.mUnitType))
        },
        sim_world,
    )
}

/// Read the class while its unit and class table are borrowed together in `owner`.
/// Finish the read before calling back into the game or simulation.
#[track_caller]
pub(crate) fn try_with_unit_class_in<R>(
    u: P,
    read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
    sim_world: &ee_sim::World,
) -> Option<R> {
    read_unit_in(UnitKey::Handle(u), |world, unit| world.class(unit.unit.mUnitClass?).map(read), sim_world)
}

/// Read the class while its unit and class table are borrowed together.
/// Finish the read before calling back into the game or simulation.
#[cfg(not(test))]
pub(crate) fn try_with_unit_class<R>(
    u: P,
    read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
    sim_world: &ee_sim::World,
) -> Option<R> {
    try_with_unit_class_in(u, read, sim_world)
}

/// `u->mUnitClass` in `owner` as a transitional handle (`0` when `None` or absent).
#[track_caller]
pub fn unit_class_in(u: P, sim_world: &ee_sim::World) -> P {
    try_with_unit_class_in(u, |class| class.as_handle() as P, sim_world).unwrap_or(0)
}

/// `u->mUnitClass` as a transitional handle (`0` when `None` or absent).
pub fn unit_class(u: P, sim_world: &ee_sim::World) -> P {
    unit_class_in(u, sim_world)
}

/// `u->mTile` as a transitional handle (`0` when `None` or absent).
pub fn unit_tile(u: P, sim_world: &ee_sim::World) -> P {
    read_unit_in(
        UnitKey::Handle(u),
        |world, unit| world.map()?.tile_at_pos(unit.rts.mTile?).map(|tile| tile.as_handle() as P),
        sim_world,
    )
    .unwrap_or(0)
}

/// Snapshot the complex part's transform in `owner` for placement and aiming.
#[track_caller]
pub(crate) fn complex_location_in(unit: P, sim_world: &ee_sim::World) -> ee_base::math::types::GeTransformation {
    read_unit_in(
        UnitKey::Handle(unit),
        |world, u| Some(world.units().get(u.unit.mComplexUnit?)?.physical_model.location),
        sim_world,
    )
    .expect("live complex unit")
}

/// `unit->mComplexUnit->mUnitClass` resolved via the `Units` arena.
pub fn unit_complex_class(unit: P, sim_world: &ee_sim::World) -> P {
    read_unit_in(
        UnitKey::Handle(unit),
        |world, unit| {
            let complex = world.units().get(unit.unit.mComplexUnit?)?;
            Some(world.class(complex.unit.mUnitClass?)?.as_handle() as P)
        },
        sim_world,
    )
    .unwrap_or(0)
}

/// `static_cast<EEUnit*>(unit->mNext)`: the owner's next unit (0 at the end).
pub fn unit_next(u: P, sim_world: &ee_sim::World) -> P {
    read_unit_in(UnitKey::Handle(u), |world, unit| world.units().handle_of(unit.rts.mNext?).map(|h| h as P), sim_world)
        .unwrap_or(0)
}

/// The following unit in the world's x-sorted chain.
pub fn unit_tile_next(u: P, sim_world: &ee_sim::World) -> P {
    try_with_unit_in(u, |unit| unit.tile_node.map_or(0, |link| link.next), sim_world).unwrap_or(0)
}

/// `player->IsHuman()` (its kind tag)
pub fn player_is_human(p: P, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::player_kind::kind_of(sim_world, p as u64) == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human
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

/// Run `f` with a live physics object, by shared reference.
pub fn with_physics<R>(physics: P, f: impl FnOnce(&crate::physics::EePhysicsObject) -> R) -> R {
    assert_ne!(physics, 0, "a live physics");
    // SAFETY: `physics` is the address `new_physics` published (`gPhysics`, or the worker's parameter): a boxed
    // `EePhysicsObject` freed only by `destroy`, after its thread has stopped and the global is cleared. Only shared
    // references to it are ever made, and every member the UI and the worker change is an atomic or behind a lock
    // (`Plain`, `Slot`, `Mutex`), so this borrow, nested or on two threads at once, aliases no `&mut`; it cannot
    // outlive `f`.
    f(unsafe { &*core::ptr::with_exposed_provenance::<crate::physics::EePhysicsObject>(physics) })
}

/// [`with_physics`] on `gPhysics`.
pub fn with_g_physics<R>(f: impl FnOnce(&crate::physics::EePhysicsObject) -> R) -> R {
    with_physics(super::globals::get!(gPhysics) as P, f)
}

/// Driver, UI and log fields from one read. These callers can run during
/// setup or shutdown, when a worker exists but its clock is unpublished.
#[derive(Clone, Copy)]
pub(crate) struct PhysicsStatus {
    pub game_ms: i32,
    pub ticks: u32,
    pub game_over: bool,
    pub average_ms: i32,
    pub game_clock: f32,
}

impl PhysicsStatus {
    pub(crate) fn sample(clock: &ee_sim::units::physics_save::SessionClock) -> Self {
        let saved = clock.saved();
        Self {
            game_ms: saved.mGameTime,
            ticks: saved.mNumTicksDone,
            game_over: saved.mGameOver,
            average_ms: saved.mAveragePhysicsUpdateTime,
            game_clock: saved.mGameClock,
        }
    }
}

pub(crate) fn physics_status() -> Option<PhysicsStatus> {
    let handle = super::globals::get!(gPhysics) as P;
    (handle != 0).then(|| with_physics(handle, |o| PhysicsStatus::sample(&o.shared.clock)))
}

/// Access the current HUD only for the duration of the field operation.
pub fn with_main_form<R>(
    f: impl FnOnce(&mut crate::screens::main_form_fields::EeScreensMainFormFields) -> R,
) -> Option<R> {
    crate::screens::main_form_fields::with_fields(crate::screens::ui_objects::main_game_form() as usize, f)
}

/// A copy of `gWorld.mLobbyOptions`' record (`gGameOptions`: the world's cast, one case).
pub fn lobby_options(shared: &ee_sim::world::game_hooks::SharedWorld) -> crate::app::game_options::EeAppOptionsFields {
    options(lobby_options_ptr(shared))
}

/// Change `gWorld.mLobbyOptions`' record.
pub fn edit_lobby_options<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    f: impl FnOnce(&mut crate::app::game_options::EeAppOptionsFields) -> R,
) -> R {
    edit_options(lobby_options_ptr(shared), f)
}

/// `&gWorld.mLobbyOptions` (the `EEGameOptions` whose record [`lobby_options`] is).
pub fn lobby_options_ptr(shared: &ee_sim::world::game_hooks::SharedWorld) -> P {
    world_handle(shared) + core::mem::offset_of!(super::global_objects::WorldM, mLobbyOptions)
}

/// Snapshot the live map dimensions without lending a mutable record across callbacks.
pub fn world_map_rts(sim_world: &ee_sim::World) -> ee_sim::world::map_fields::EeUnitsRtsMapFields {
    *super::map::rts(super::map::map_in(sim_world))
}

/// A copy of a published terrain's record (`EETerrainTable`'s base).
pub fn terrain_record(t: super::db_media::TerrainIndex) -> ee_data::tables::EeDataTerrainFields {
    super::db_media::terrain_record(t)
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

/// Address of this session's legacy world object.
pub fn world_handle(shared: &ee_sim::world::game_hooks::SharedWorld) -> P {
    shared.host_world_ptr() as P
}

pub fn player_at(shared: &ee_sim::world::game_hooks::SharedWorld, i: usize) -> P {
    world_rts(shared).mPlayers[i] as P
}

pub fn current_player_in(shared: &ee_sim::world::game_hooks::SharedWorld) -> P {
    player_at(shared, world_fields(shared).mCurrentPlayer as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_status_is_a_single_copy_even_before_header_publication() {
        let mut world = ee_sim::World::new();
        let clock = world.shared.clock.clone();
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mGameTime: -25,
            mGameClock: 12.5,
            mNumTicksDone: u32::MAX,
            mAveragePhysicsUpdateTime: 7,
            mGameOver: true,
            ..Default::default()
        });
        assert!(clock.snapshot().is_none());
        let status = PhysicsStatus::sample(&clock);
        world.install_legacy_physics(Default::default());
        assert_eq!((status.game_ms, status.game_clock, status.ticks), (-25, 12.5, u32::MAX));
        assert!(status.game_over);
        assert_eq!(status.average_ms, 7);
        assert_eq!(PhysicsStatus::sample(&clock).game_ms, 0);
    }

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
        let cell = crate::sim_world::WorldCell::isolated();
        let caller = std::panic::Location::caller();
        let pl = cell.update(caller, |w| w.register_unplaced_player(Box::new(Player::new()))) as P;
        cell.update(caller, |sim_world| {
            with_player_mut(
                pl,
                |p| {
                    p.rts.mPlayerID = 3;
                    p.saved.mEnemies[2] = 1;
                    p.fields.mShareBonus = 7;
                },
                sim_world,
            );
            assert_eq!(player_id(pl, sim_world), 3);
            assert_eq!(player_saved(pl, sim_world).mEnemies[2], 1);
            assert_eq!(with_player(pl, |p| p.fields.mShareBonus, sim_world), 7);
            assert_eq!(presented_player(pl).rts.mPlayerID, 3);
            // no player: None, not a dangling record
            assert_eq!(try_with_player(0, |p| p.rts.mPlayerID, sim_world), None);
            assert_eq!(try_with_player_mut(pl + 8, |p| p.rts.mPlayerID, sim_world), None);
            // a second borrow nested inside a writer (e.g. a callback) panics instead of aliasing the `&mut Player`
        });
        let nested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cell.update(caller, |w| {
                with_player_mut(pl, |_| cell.inspect(caller, |w| with_player(pl, |p| p.rts.mPlayerID, w)), w)
            })
        }));
        assert!(nested.is_err());
        let nested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cell.inspect(caller, |w| {
                with_player(pl, |_| cell.update(caller, |w| with_player_mut(pl, |p| p.rts.mSlot = 1, w)), w)
            })
        }));
        assert!(nested.is_err());
        // the record is unchanged by the refused edits and the World is usable again
        assert_eq!(cell.inspect(caller, |w| player_rts(pl, w).mSlot), Player::new().rts.mSlot);
    }

    #[test]
    fn world_records_are_isolated_between_sessions() {
        let a = ee_sim::World::new();
        let b = ee_sim::World::new();
        assert_ne!(world_handle(&a.shared), world_handle(&b.shared));
        with_world_rts_mut(&a.shared, |r| r.mNumPlayers = 3);
        with_world_fields_mut(&a.shared, |r| r.mCurrentPlayer = 2);
        assert_eq!(world_rts(&b.shared).mNumPlayers, 0);
        assert_eq!(world_fields(&b.shared).mCurrentPlayer, 0);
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

        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Id(first_src_id),
                |_, u| Some(u.unit.mHitPoints),
                world
            )),
            Some(40)
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Id(second_src_id),
                |_, u| Some(u.unit.mHitPoints),
                world
            )),
            Some(95)
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Handle(first_src),
                |_, u| Some(u.unit.mHitPoints),
                world
            )),
            None
        );

        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| try_with_unit_in(
                first_src,
                |u| (u.rts.mUnitID, u.unit.mHitPoints),
                world
            )),
            Some((100, 40))
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| try_with_unit_in(
                second_src,
                |u| (u.rts.mUnitID, u.unit.mHitPoints),
                world
            )),
            Some((100, 95))
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| try_with_unit_in(
                first_src,
                |u| u.unit.mHitPoints,
                world
            )),
            None
        );
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| try_with_unit_in(
                second_src,
                |u| u.unit.mHitPoints,
                world
            )),
            None
        );
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| try_with_unit_in(0, |u| u.unit.mHitPoints, world)),
            None
        );

        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| with_unit_in(
                first_cx,
                |u| (u.rts.mUnitID, u.complex.mPower),
                world
            )),
            (101, 10)
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| with_unit_in(
                second_cx,
                |u| (u.rts.mUnitID, u.complex.mPower),
                world
            )),
            (101, 25)
        );
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| arena_unit_id_in(first_src as u64, world)),
            Some(first_src_id)
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| arena_unit_id_in(first_src as u64, world)),
            None
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| arena_unit_id_in(second_src as u64, world)),
            Some(second_src_id)
        );
        assert_eq!(first.inspect(std::panic::Location::caller(), |world| complex_of_in(first_src, world)), first_cx);
        assert_eq!(second.inspect(std::panic::Location::caller(), |world| complex_of_in(second_src, world)), second_cx);
        assert_eq!(second.inspect(std::panic::Location::caller(), |world| complex_of_in(first_src, world)), 0);
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| unit_handle_opt_in(Some(first_src_id), world)),
            first_src
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| unit_handle_opt_in(Some(second_src_id), world)),
            second_src
        );

        first.update(std::panic::Location::caller(), |world| {
            with_unit_mut_in(
                first_src,
                |u| {
                    u.unit.mHitPoints = 17;
                    u.rts.mIsEditorSelected = true;
                },
                world,
            )
        });
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Id(first_src_id),
                |_, u| Some((u.unit.mHitPoints, u.rts.mIsEditorSelected)),
                world
            )),
            Some((17, true))
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Id(second_src_id),
                |_, u| { Some((u.unit.mHitPoints, u.rts.mIsEditorSelected)) },
                world
            )),
            Some((95, false))
        );

        assert_eq!(
            second.update(std::panic::Location::caller(), |world| edit_unit_in(
                first_src,
                |w, id| Some((w.units().get(id)?.unit.mComplexUnit?, 88)),
                |target, power| target.complex.mPower = power,
                world
            )),
            None
        );
        let applied = second.update(std::panic::Location::caller(), |world| {
            edit_unit_in(
                second_src,
                |w, id| Some((w.units().get(id)?.unit.mComplexUnit?, 88)),
                |target, power| {
                    target.complex.mPower = power;
                    target.complex.mCloaked = 3;
                    target.as_handle() as P
                },
                world,
            )
        });
        assert_eq!(applied, Some(second_cx));
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| read_unit_in(
                UnitKey::Handle(first_cx),
                |_, u| Some((u.complex.mPower, u.complex.mCloaked)),
                world
            )),
            Some((10, 0))
        );
        let second_dyn: &dyn ee_sim::world::game_hooks::GameWorld = &second;
        assert_eq!(
            second_dyn.inspect(|world| read_unit_in(
                UnitKey::Id(second_cx_id),
                |_, u| Some((u.complex.mPower, u.complex.mCloaked)),
                world
            )),
            Some((88, 3))
        );
        assert_eq!(
            first.inspect(std::panic::Location::caller(), |world| with_unit_in(
                first_cx,
                |u| (u.complex.mPower, u.complex.mCloaked),
                world
            )),
            (10, 0)
        );
        assert_eq!(
            second.inspect(std::panic::Location::caller(), |world| with_unit_in(
                second_cx,
                |u| (u.complex.mPower, u.complex.mCloaked),
                world
            )),
            (88, 3)
        );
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
