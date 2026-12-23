//! EEUnit construction and lifetime. Only record-only work happens inside
//! the same world borrow. Callbacks and RNG draws remain in simulation order.

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::{
    kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT},
    player_upgrades, rec,
};
use ee_base::math::um::lrintf;
#[path = "eu_records.rs"]
pub(super) mod record;
use record::UnitEdit;

pub(super) trait UnitRecords {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, sim_world: &mut crate::World) -> R;
}
impl UnitRecords for crate::World {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
        change(self)
    }
}

pub(super) trait Lifecycle: UnitRecords {
    #[cfg(test)]
    fn reset_complex(&mut self, unit: UnitHandle);
    #[cfg(test)]
    fn free_node(&mut self, unit: UnitHandle);
    fn removal_media(&mut self, unit: UnitHandle, complex: bool, sim_world: &mut crate::World);
    fn invalidate(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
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

fn initialize_rts(w: &mut crate::World, unit: UnitHandle, linked: bool) {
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
    unit: UnitHandle,
    verified: Option<crate::ids::UnitId>,
) -> Result<(), crate::ids::UnitId> {
    let id = if let Some(id) = verified {
        if w.units().key_of(id) != Some(unit) {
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
        w.unit_ids.unregister(key, unit.raw());
    }
    w.remove_stored_unit(unit);
    let u = w.units_mut().get_mut(id).expect("live unit");
    u.tile_node = None;
    u.rts.mTileNode = None;
    u.rts.mIsNodeFreed = true;
    Ok(())
}

pub(super) fn verify_invalid_node() {
    ee_base::error::verify(r"C:\EEX\RTS Engine\Units\RTSUnit.cpp", 119, "this->mIsValid == false");
}

/// If the verification callback reused the slot, the replacement must keep
/// both its node and its holders. Check the generation before changing either.
pub(super) fn release_verified(world: &mut crate::World, unit: UnitHandle, id: crate::ids::UnitId, last: bool) -> bool {
    release_node(world, unit, Some(id)).expect("already verified");
    !last || (world.units().key_of(id) == Some(unit) && world.units_mut().set_holders(id, 0))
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

fn zero_holders(w: &mut crate::World, unit: UnitHandle) -> Option<crate::ids::UnitId> {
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
) -> (crate::ids::UnitId, UnitHandle) {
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
    (id, UnitHandle::from_u64(unit).expect("a new unit has a handle"))
}

#[cfg(test)]
fn finish_complex(h: &mut impl Lifecycle, unit: UnitHandle, sim_world: &mut crate::World) {
    h.reset_complex(unit);
    h.records(|w| zero_holders(w, unit), sim_world);
}

/// Final store removal and unlinking must operate on the same generation.
/// Return the entry to let its owned fields drop outside the world borrow.
fn detach(w: &mut crate::World, id: crate::ids::UnitId) -> Option<crate::world::unit::UnitEntry> {
    let unit = w.units().key_of(id)?;
    w.remove_stored_unit(unit);
    unlink_unit(w.units_mut(), id)
}

/// Carry the detached allocation out of the arena borrow. A live node
/// instead suspends destruction until its verification callback returns.
#[must_use]
pub(super) struct BaseDestruction(Result<Option<crate::world::unit::UnitEntry>, Retirement>);

impl BaseDestruction {
    pub(super) fn begin(world: &mut crate::World, id: crate::ids::UnitId) -> Self {
        Self(Retirement::Begin(id).advance(world))
    }

    pub(super) fn after_free(world: &mut crate::World, unit: UnitHandle) -> Self {
        Self(Retirement::AfterFree(unit).advance(world))
    }

    /// Called outside the world borrow. Drop the detached entry here or
    /// let the caller resume the same generation after verification.
    pub(super) fn finish(self) -> Option<Retirement> {
        let pending = self.0.err()?;
        pending.verify();
        Some(pending)
    }
}

pub(super) struct BaseNode {
    id: crate::ids::UnitId,
    handle: UnitHandle,
}

/// The base kind has no model callback. Release its node, clear the kind
/// and detach in one borrow unless verification must run outside it.
pub(super) enum Retirement {
    AfterFree(UnitHandle),
    Begin(crate::ids::UnitId),
    RetryNode(BaseNode),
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
                let Some(record) = world.units_mut().get_mut(id) else { return Ok(None) };
                record.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
                let Some(handle) = record.key() else { return Ok(None) };
                (BaseNode { id, handle }, false)
            }
            Self::RetryNode(base) => (base, true),
            Self::RetryDetach(id) => return Ok(detach(world, id)),
        };
        if world.units().key_of(base.id) != Some(base.handle) {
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

    fn verify(&self) {
        match self {
            Self::RetryNode(_) => verify_invalid_node(),
            Self::RetryDetach(_) => ee_base::error::verify("Empire Earth.cpp", 62, "this->mIsValid == false"),
            _ => unreachable!("only verification suspends base destruction"),
        }
    }

    pub(super) fn resume(self, world: &mut crate::World) -> BaseDestruction {
        BaseDestruction(self.advance(world))
    }
}

pub(super) fn clear(record: &mut crate::world::Unit) {
    reset_unit(record);
    reset_rts(record);
}

#[cfg(test)]
fn last_dereference(h: &mut impl Lifecycle, unit: UnitHandle, sim_world: &mut crate::World) {
    h.free_node(unit);
    assert!(h.records(|world| BaseDestruction::after_free(world, unit), sim_world).finish().is_none());
}
fn removal_media(world: &mut crate::World, unit: UnitHandle, complex: bool, now: i32) -> bool {
    let foundation = complex && rec::unit_in(world, unit).is_some_and(|u| u.complex.mIsFoundation);
    crate::units::uc_rest::unit_removed(world, unit.raw_u64(), || now);
    foundation
        && !world.shared.shutting_down()
        && !crate::world::WorldView::from_world(world).is_some_and(|v| v.clearing())
}

pub(super) fn remove(h: &mut impl Lifecycle, unit: UnitHandle, complex: bool, sim_world: &mut crate::World) {
    h.removal_media(unit, complex, sim_world);
    h.invalidate(unit, sim_world)
}

/// After media callbacks, resolve the current complex link when invalidating
/// the roster entry. Queue the deactivation before any validity warning.
pub(super) fn deactivate(world: &mut crate::World, unit: UnitHandle) {
    UnitEdit::HitPoints(0).apply_in(world, unit);
    if let Some(complex) = rec::unit_in(world, unit).and_then(|u| u.unit.mComplexUnit) {
        crate::app::active_ffi::queue_unit_in(world, world.units().handle_of_opt(Some(complex)), false);
    }
}

fn scaled_health(points: i32, source_max: i32, target_max: i32) -> i32 {
    let fraction = points as f32 / source_max as f32;
    lrintf(target_max as f32 * fraction)
}
pub(super) fn copy_from(w: &mut crate::World, unit: UnitHandle, other: Option<UnitHandle>) {
    let other = rec::unit_in(w, other).filter(|x| x.rts.mObjectKind.mValue >= EE_OBJECT_UNIT);
    let (points, kind, amount) =
        other.map_or((0, 0, 0), |u| (u.unit.mHitPoints, u.unit.mResourceType, u.unit.mResourceAmount));
    let source_max = other.and_then(|u| player_upgrades::max_hit_points_in(w, u.key()?)).unwrap_or_default();
    let target_max = player_upgrades::max_hit_points_in(w, unit).unwrap_or_default();
    if let Some(dst) = rec::unit_mut_in(w, unit) {
        dst.unit.mResourceType = kind;
        dst.unit.mHitPoints = scaled_health(points, source_max, target_max);
        dst.unit.mResourceAmount = amount;
    }
}

fn init_start(
    w: &mut crate::World,
    unit: UnitHandle,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    linked: bool,
) {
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
    if class.is_some() {
        player_upgrades::assign_stats_in(w, unit, player);
    }
    if linked {
        let u = rec::unit_mut_in(w, unit).expect("live unit");
        u.unit.mResourceAmount = 0;
        u.unit.mResourceType = record::CU_VIEW_RESOURCE_NONE;
        u.unit.mHitPoints = 0;
    }
}

pub(super) fn init_complex(
    world: &mut crate::World,
    unit: UnitHandle,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
) {
    let class = if class.is_none() { rec::unit_class_handle_in(world, unit) } else { class };
    init_start(world, unit, class, player, true)
}

/// No callbacks occur between simple-unit publication and its initial
/// placement. Move without an update, preserving the off-map no-op.
pub(super) fn create_simple(
    world: &mut crate::World,
    class: Option<UnitClassHandle>,
    [x, y]: [i32; 2],
    player: Option<PlayerHandle>,
) -> UnitHandle {
    let unit = publish_simple(world);
    init_start(world, unit, class, player, false);
    super::eu_body::begin_move(world, unit, (i64::from(x), i64::from(y)), false);
    unit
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
/// Bare simulation tests allocate the same arena storage without live resets.
#[cfg(test)]
pub(super) fn allocate_unit(complex: bool, sim_world: &mut crate::World) -> UnitHandle {
    Game.records(|w| publish(w, new_record(complex), complex, false).1, sim_world)
}

/// Publish an unlinked, uninitialized simple unit for placement or load.
pub fn publish_simple(world: &mut crate::World) -> UnitHandle {
    publish(world, new_record(false), false, true).1
}

/// A complex unit enters its first reset in the edit that publishes it.
pub(super) fn publish_complex(world: &mut crate::World) -> UnitHandle {
    publish(world, new_record(true), true, true).1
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
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, sim_world: &mut crate::World) -> R {
        change(sim_world)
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
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
        crate::world::game_hooks::with_world_mut(change)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    pub(crate) use super::{Game, OwnedGame};
    impl Lifecycle for OwnedGame<'_> {
        fn removal_media(&mut self, unit: UnitHandle, complex: bool, sim_world: &mut crate::World) {
            let deferred = self.records(
                |world| {
                    let now = world.shared.clock.presentation_ms() as i32;
                    removal_media(world, unit, complex, now)
                        .then(|| crate::world::preload::PreloadPost::class(world, unit.raw_u64(), false))
                },
                sim_world,
            );
            if let Some(post) = deferred {
                post.post(sim_world);
            } else {
                crate::units::upgrade_media::game::unit_class_media(
                    self.owner,
                    unit.raw_u64(),
                    crate::units::upgrade_media::Request::Unload,
                    sim_world,
                );
            }
        }
        fn invalidate(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
            crate::units::player_roster::invalidate(self.owner, unit, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "eu_more_tests.rs"]
mod tests;
