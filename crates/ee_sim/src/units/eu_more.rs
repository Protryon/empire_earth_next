//! EEUnit construction and lifetime. Only record-only work happens inside
//! the same world borrow. Callbacks and RNG draws remain in simulation order.

use crate::units::{
    kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT},
    player_upgrades, rec,
};
use ee_base::math::um::lrintf;
#[path = "eu_records.rs"]
pub(super) mod record;
use record::UnitEdit;

pub(super) trait UnitRecords {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R) -> R;
}
impl UnitRecords for crate::World {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R) -> R {
        change(self)
    }
}

pub(super) trait Lifecycle: UnitRecords {
    fn reset_complex(&mut self, unit: u64);
    fn free_node(&mut self, unit: u64);
    fn removal_media(&mut self, unit: u64, complex: bool);
    fn invalidate(&mut self, unit: u64);
}

/// RTSUnit::Reset preserves dynamic kind and store membership.
fn reset_rts(u: &mut crate::world::Unit) {
    let f = &mut u.rts;
    f.mUnitID = u32::MAX;
    f.mTileNode = None;
    f.mTile = None;
    f.mTileX = -10000;
    f.mTileY = -10000;
    f.mNext = None;
    f.mPrevious = None;
    f.mPlayer = None;
    f.mIsQueuedForDelete = false;
    f.mIsEditorSelected = false;
    f.mIsValid = false;
    f.mIsNodeFreed = false;
    u.tile_node = None;
}

fn initialize_rts(w: &mut crate::World, unit: u64, linked: bool) {
    let id = rec::unit_id_in(w, unit).expect("live unit");
    let u = w.units_mut().get_mut(id).expect("live unit");
    reset_rts(u);
    if linked {
        u.tile_node = Some(Default::default());
        u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
    }
    u.rts.mIsValid = true;
}

/// Invalidation removes the live ID. Final release clears its deferred entry.
/// A failed check can reenter and replace the unit. Only retry on the same generation.
pub(super) fn release_node(
    w: &mut crate::World,
    unit: u64,
    verified: Option<crate::ids::UnitId>,
) -> Result<(), crate::ids::UnitId> {
    let id = if let Some(id) = verified {
        if w.units().handle_of(id) != Some(unit) {
            return Ok(());
        }
        id
    } else {
        rec::unit_id_in(w, unit).expect("live unit")
    };
    let record = w.units().get(id).expect("live unit");
    if verified.is_none() && record.rts.mIsValid {
        return Err(id);
    }
    let key = record.rts.mUnitID;
    if key != u32::MAX {
        w.unit_ids.unregister(key, unit as usize);
    }
    w.with_unit_store_ctx(|s, _| s.remove_stored_unit(unit));
    let u = w.units_mut().get_mut(id).expect("live unit");
    u.tile_node = None;
    u.rts.mTileNode = None;
    u.rts.mIsNodeFreed = true;
    Ok(())
}

fn verify_invalid_node() {
    ee_base::error::verify(r"C:\EEX\RTS Engine\Units\RTSUnit.cpp", 119, "this->mIsValid == false");
}

/// If the verification callback reused the slot, the replacement must keep
/// both its node and its holders. Check the generation before changing either.
fn release_verified(world: &mut crate::World, unit: u64, id: crate::ids::UnitId, last: bool) -> bool {
    release_node(world, unit, Some(id)).expect("already verified");
    !last || (world.units().handle_of(id) == Some(unit) && world.units_mut().set_holders(id, 0))
}

#[cfg(not(test))]
pub(super) fn verify_release(h: &mut impl UnitRecords, unit: u64, id: crate::ids::UnitId, last: bool) -> bool {
    verify_invalid_node();
    h.records(|w| release_verified(w, unit, id, last))
}

fn reset_unit(u: &mut crate::world::Unit) {
    u.unit.mUnitClass = None;
    u.unit.mComplexUnit = None;
    u.unit.mResourceAmount = 0;
    u.unit.mResourceType = record::CU_VIEW_RESOURCE_NONE;
    u.unit.mHitPoints = 0;
    u.hidden_flags.store(0, std::sync::atomic::Ordering::Relaxed);
    u.unit.mStats = None;
}

/// Unlinked defaults shared by a freshly published allocation and a recycled complex unit.
pub(super) fn reset_base(u: &mut crate::world::Unit) {
    reset_rts(u);
    reset_unit(u);
}

fn zero_holders(w: &mut crate::World, unit: u64) -> Option<crate::ids::UnitId> {
    let id = rec::unit_id_in(w, unit)?;
    w.units_mut().set_holders(id, 0);
    Some(id)
}

fn prepare_complex(record: &mut crate::world::unit::Unit) {
    record.waypoints = Some(Box::default());
    crate::world::unit_arrays::clear(&mut record.complex);
}

/// Publish the base object and finish the record-only part of both constructors
/// in order. The complex reset can invoke gameplay code and runs separately.
fn publish(
    w: &mut crate::World,
    mut record: Box<crate::world::Unit>,
    complex: bool,
    run_constructors: bool,
) -> (crate::ids::UnitId, u64) {
    if run_constructors {
        record.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    } else if complex {
        prepare_complex(&mut record);
    }
    let pooled = complex && w.units().pools_complex_units();
    let (id, unit) = w.units_mut().insert(record, pooled);
    if run_constructors {
        reset_base(w.units_mut().get_mut(id).expect("new unit"));
        w.units_mut().set_holders(id, 0);
        if complex {
            let record = w.units_mut().get_mut(id).expect("new unit");
            prepare_complex(record);
            record.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            record.complex.mDisabledReason = 0;
            reset_base(record);
        }
    }
    (id, unit)
}

fn finish_complex(h: &mut impl Lifecycle, unit: u64) {
    h.reset_complex(unit);
    h.records(|w| zero_holders(w, unit));
}

/// Final store removal and unlinking must operate on the same generation.
/// Return the entry to let its owned fields drop outside the world borrow.
fn detach(w: &mut crate::World, id: crate::ids::UnitId) -> Option<crate::world::unit::UnitEntry> {
    let unit = w.units().handle_of(id)?;
    w.with_unit_store_ctx(|store, _| store.remove_stored_unit(unit));
    unlink_unit(w.units_mut(), id)
}

/// The base destructor installs the simple-unit kind before dispatching
/// FreeNode. The callback may retire this generation or reuse its slot.
pub(super) struct BaseDestruction {
    id: crate::ids::UnitId,
    handle: u64,
}

impl BaseDestruction {
    #[cfg(test)]
    pub(super) fn target(&self) -> (crate::ids::UnitId, u64) {
        (self.id, self.handle)
    }

    pub(super) fn begin(units: &mut crate::world::Units, id: crate::ids::UnitId) -> Option<Self> {
        let record = units.get_mut(id)?;
        record.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        Some(Self { id, handle: record.as_handle() })
    }

    pub(super) fn retire(self, lifecycle: &mut impl UnitRecords) {
        Retirement::Base(self).run(lifecycle);
    }
}

/// The base kind has no model callback. Release its node, clear the kind
/// and detach in one borrow unless verification must run outside it.
enum Retirement {
    AfterFree(u64),
    Begin(crate::ids::UnitId),
    Base(BaseDestruction),
    RetryNode(BaseDestruction),
    RetryDetach(crate::ids::UnitId),
}

impl Retirement {
    fn advance(self, world: &mut crate::World) -> Result<Option<crate::world::unit::UnitEntry>, Self> {
        let (base, verified) = match self {
            Self::AfterFree(unit) => {
                let Some(id) = zero_holders(world, unit) else { return Ok(None) };
                return Self::Begin(id).advance(world);
            }
            Self::Begin(id) => {
                let Some(base) = BaseDestruction::begin(world.units_mut(), id) else { return Ok(None) };
                (base, false)
            }
            Self::Base(base) => (base, false),
            Self::RetryNode(base) => (base, true),
            Self::RetryDetach(id) => return Ok(detach(world, id)),
        };
        if world.units().handle_of(base.id) != Some(base.handle) {
            return Ok(None);
        }
        if release_node(world, base.handle, verified.then_some(base.id)).is_err() {
            return Err(Self::RetryNode(base));
        }
        let record = world.units_mut().get_mut(base.id).expect("released base unit");
        record.rts.mObjectKind.mValue = 0;
        if record.rts.mIsValid {
            return Err(Self::RetryDetach(base.id));
        }
        Ok(detach(world, base.id))
    }

    fn run(mut self, records: &mut impl UnitRecords) {
        loop {
            self = match records.records(|world| self.advance(world)) {
                Ok(entry) => {
                    drop(entry);
                    return;
                }
                Err(next) => next,
            };
            match self {
                Self::RetryNode(_) => verify_invalid_node(),
                Self::RetryDetach(_) => ee_base::error::verify("Empire Earth.cpp", 62, "this->mIsValid == false"),
                _ => unreachable!("only verification suspends base destruction"),
            }
        }
    }
}

pub(super) fn clear(record: &mut crate::world::Unit) {
    reset_unit(record);
    reset_rts(record);
}

pub(super) fn last_dereference(h: &mut impl Lifecycle, unit: u64) {
    h.free_node(unit);
    Retirement::AfterFree(unit).run(h);
}
fn removal_media(world: &mut crate::World, unit: u64, complex: bool, now: i32) -> bool {
    let foundation = complex && rec::unit_in(world, unit).is_some_and(|u| u.complex.mIsFoundation);
    crate::units::uc_rest::unit_removed(world, unit, || now);
    foundation
        && !world.shared.shutting_down()
        && !crate::world::WorldView::from_world(world).is_some_and(|v| v.clearing())
}

pub(super) fn remove(h: &mut impl Lifecycle, unit: u64, complex: bool) {
    h.removal_media(unit, complex);
    h.invalidate(unit)
}

/// After media callbacks, resolve the current complex link when invalidating
/// the roster entry. Queue the deactivation before any validity warning.
pub(super) fn deactivate(world: &mut crate::World, unit: u64) {
    UnitEdit::HitPoints(0).apply_in(world, unit);
    if let Some(complex) = rec::unit_in(world, unit).and_then(|u| u.unit.mComplexUnit) {
        let handle = world.units().handle_of_opt(Some(complex));
        crate::app::active_ffi::queue_unit_in(world, handle, false);
    }
}

fn scaled_health(points: i32, source_max: i32, target_max: i32) -> i32 {
    let fraction = points as f32 / source_max as f32;
    lrintf(target_max as f32 * fraction)
}
pub(super) fn copy_from(w: &mut crate::World, unit: u64, other: u64) {
    let other = rec::unit_in(w, other).filter(|x| x.rts.mObjectKind.mValue >= EE_OBJECT_UNIT);
    let (source, points, kind, amount) = other
        .map_or((0, 0, 0, 0), |u| (u.as_handle(), u.unit.mHitPoints, u.unit.mResourceType, u.unit.mResourceAmount));
    let source_max = player_upgrades::max_hit_points_in(w, source).unwrap_or_default();
    let target_max = player_upgrades::max_hit_points_in(w, unit).unwrap_or_default();
    if let Some(dst) = rec::unit_mut_in(w, unit) {
        dst.unit.mResourceType = kind;
        dst.unit.mHitPoints = scaled_health(points, source_max, target_max);
        dst.unit.mResourceAmount = amount;
    }
}

fn init_start(w: &mut crate::World, unit: u64, class: u64, player: u64, linked: bool) {
    initialize_rts(w, unit, linked);
    reset_unit(rec::unit_mut_in(w, unit).expect("live unit"));
    if let Some(id) = rec::unit_id_in(w, unit) {
        if w.units().holders(id) == Some(0) {
            w.units_mut().set_holders(id, 1);
        }
    }
    UnitEdit::Player(player).apply_in(w, unit);
    UnitEdit::Class(class).apply_in(w, unit);
    if linked {
        UnitEdit::ComplexSelf.apply_in(w, unit)
    }
    if class != 0 {
        player_upgrades::assign_stats_in(w, unit, player);
    }
    if linked {
        let u = rec::unit_mut_in(w, unit).expect("live unit");
        u.unit.mResourceAmount = 0;
        u.unit.mResourceType = record::CU_VIEW_RESOURCE_NONE;
        u.unit.mHitPoints = 0;
    }
}

pub(super) fn init_complex(world: &mut crate::World, unit: u64, class: u64, player: u64) {
    let class = if class == 0 { rec::unit_class_handle_in(world, unit) } else { class };
    init_start(world, unit, class, player, true)
}

/// No callbacks occur between simple-unit publication and its initial
/// placement. Move without an update, preserving the off-map no-op.
pub(super) fn create_simple(world: &mut crate::World, class: u64, [x, y]: [i32; 2], player: u64) -> u64 {
    let (_, unit) = publish(world, new_record(false), false, true);
    init_start(world, unit, class, player, false);
    super::eu_body::begin_move(world, unit, (i64::from(x), i64::from(y)), false);
    unit
}
#[cfg(not(test))]
pub(super) fn regrow_forest(h: &mut OwnedGame<'_>, unit: u64, by: u64) {
    use crate::astar::cm_world::Regrowth;
    use crate::units::uck_dispatch::game::{create_from_slot, create_unit};
    const TYPE_RES_EAGLE: u16 = 0x147;
    let mut created: Option<(Regrowth, u64)> = None;
    while let Some(tree) = h.records(|world| match created.take() {
        None => Regrowth::begin(world, unit, by),
        Some((tree, handle)) => tree.created(world, handle),
    }) {
        let tile = tree.tile;
        let handle = create_from_slot(h.owner, crate::ids::ClassId::new(TYPE_RES_EAGLE), tile, 0)
            .unwrap_or_else(|| create_unit(h.owner, 0, 0, tile, 0, false));
        created = Some((tree, handle as u64));
    }
}
/// Both kinds start with the RTS constructor's off-map, unlinked defaults.
/// Publish the allocation before the EE constructors, which look it up again.
fn new_record(complex: bool) -> Box<crate::world::Unit> {
    let mut unit = Box::new(crate::world::unit::Unit::new(complex));
    unit.rts.mUnitID = u32::MAX;
    unit.rts.mTileX = -10000;
    unit.rts.mTileY = -10000;
    unit.rts.mIsNodeFreed = true;
    unit
}
pub(super) fn allocate_unit(#[cfg(not(test))] owner: &dyn crate::world::game_hooks::GameWorld, complex: bool) -> u64 {
    let unit = new_record(complex);
    // Bare simulation tests allocate the same arena storage without live resets.
    #[cfg(not(test))]
    let mut records = Game::for_owner(owner);
    #[cfg(test)]
    let mut records = Game;
    let (_, handle) = records.records(|w| publish(w, unit, complex, !cfg!(test)));
    #[cfg(not(test))]
    if complex {
        finish_complex(&mut records, handle);
    }
    handle
}

pub(super) fn retire_unit(lifecycle: &mut impl UnitRecords, id: crate::ids::UnitId) {
    Retirement::Begin(id).run(lifecycle);
}

/// Detach only the generation that reached its last reference. Return the entry
/// so dropping its owned fields runs after releasing the arena borrow.
pub(super) fn unlink_unit(
    units: &mut crate::world::unit::Units,
    id: crate::ids::UnitId,
) -> Option<crate::world::unit::UnitEntry> {
    let unit = units.get_mut(id)?;
    unit.rts.mTileNode = None;
    unit.tile_node = None;
    units.remove(id)
}

#[derive(Clone, Copy)]
pub(crate) struct OwnedGame<'a> {
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
}

impl UnitRecords for OwnedGame<'_> {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R) -> R {
        self.owner.update(change)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Game;

impl Game {
    pub(crate) fn for_owner(owner: &dyn crate::world::game_hooks::GameWorld) -> OwnedGame<'_> {
        OwnedGame { owner }
    }
}

#[cfg(test)]
impl UnitRecords for Game {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R) -> R {
        crate::world::game_hooks::with_world_mut(change)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    pub(crate) use super::{Game, OwnedGame};
    impl Lifecycle for OwnedGame<'_> {
        fn reset_complex(&mut self, unit: u64) {
            crate::units::cu_life::reset(&mut crate::units::cu_body::game::Game::for_owner(self.owner), unit, 1, false)
        }
        fn free_node(&mut self, unit: u64) {
            crate::units::unit_calls::game::free_node(self.owner, unit)
        }
        fn removal_media(&mut self, unit: u64, complex: bool) {
            let deferred = self.records(|world| {
                let now = world.shared.clock.presentation_ms() as i32;
                removal_media(world, unit, complex, now)
                    .then(|| crate::units::tech_cases::UnitPreload::class(world, unit, false))
            });
            if let Some(post) = deferred {
                post.post();
            } else {
                crate::units::upgrade_media::game::unit_class_media(
                    self.owner,
                    unit,
                    crate::units::upgrade_media::Request::Unload,
                );
            }
        }
        fn invalidate(&mut self, unit: u64) {
            crate::units::player_roster::invalidate(self.owner, unit);
        }
    }
    pub fn new_unit(owner: &dyn crate::world::game_hooks::GameWorld) -> u64 {
        allocate_unit(owner, false)
    }
}

#[cfg(test)]
#[path = "eu_more_tests.rs"]
mod tests;
