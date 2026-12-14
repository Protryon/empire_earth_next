//! The world channel's reads the world views answer (game core lane, round 17): the effect run's, Create Units', the
//! class attributes', the unit change's and the run host's single-statement reads of a unit, its complex unit, class
//! and stats, a player, a class by index, the map's tiles and the world, which were cases of EESMEffect.cpp's
//! `ee_scenariocpp_world_*` hosts. entry.rs's `world` asks [`answer`] first; None hands the operation on to the C++
//! host world_route.rs names (its statements on C++ objects, the run's own state).
//!
//! Each answer is the C++'s `int64_t` conversion of its expression: a `long` sign-extended, an `unsigned long`
//! zero-extended, a `bool` 0 or 1, a `float` its bits ([`ee_scenario_f32_bits`]), a pointer its address. A unit by id
//! is `gWorld.GetUnit(id)` (the host's [`Lookups::unit`]); where the C++ would have read through a NULL pointer the
//! answer is 0.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::host::ScenarioRead;
use crate::scenario::world_route::WorldOp;
use std::ffi::c_void;

use crate::game_ids::EETerrainType::{kTerrainDeepWater, kTerrainShallowWater};
use crate::scenario::effect::*;
use crate::scenario::fields::{EeScenarioEffectFields, EeScenarioObjectFields};

use crate::scenario::unit_change::*;
use crate::scenario::world_route::ee_scenario_f32_bits as bits;
use crate::unit_ids::EEUnitActionID::kActionGatherResource;
use crate::unit_ids::EEUnitMovementFlag::{kMovementAir, kMovementSea};
use crate::world::view::{ClassView, PlayerView, Record, StatsView, TileView, UnitView, WorldRead, WorldView};
use crate::world::NodeView;

/// Shared read access to the simulation [`crate::World`] at a `scenario` boundary.
pub(crate) fn read_world<R>(f: impl FnOnce(&crate::World) -> R) -> R {
    crate::world::game_hooks::with_world(f)
}

/// Exclusive write access to the simulation [`crate::World`] at a `scenario` boundary.
pub(crate) fn write_world<R>(f: impl FnOnce(&mut crate::World) -> R) -> R {
    crate::world::game_hooks::with_world_mut(f)
}

/// Resolves a unit handle to its typed [`crate::ids::UnitId`] against `w`.
pub(crate) fn unit_id_in(w: &crate::World, handle: u64) -> Option<crate::ids::UnitId> {
    w.units().id_of_handle(handle)
}

/// Resolves a unit's complex unit `(handle, UnitId)` from its [`crate::ids::UnitId`] against `w`.
#[cfg(not(test))]
pub(crate) fn complex_of_id_in(w: &crate::World, id: crate::ids::UnitId) -> Option<(u64, crate::ids::UnitId)> {
    let cid = w.units().get(id)?.unit.mComplexUnit?;
    let ch = w.units().handle_of(cid)?;
    Some((ch, cid))
}

/// Reads plain fields of the unit at `handle` under a single [`crate::World`] read lock.
pub(crate) fn read_unit<R>(handle: u64, f: impl FnOnce(&crate::world::unit::Unit) -> R) -> Option<R> {
    read_world(|w| unit_id_in(w, handle).and_then(|id| w.units().get(id)).map(f))
}

/// Mutates plain fields of the unit at `handle` under a single [`crate::World`] write lock.
#[cfg(not(test))]
pub(crate) fn mutate_unit(handle: u64, f: impl FnOnce(&mut crate::world::unit::Unit)) {
    write_world(|w| {
        if let Some(id) = unit_id_in(w, handle) {
            if let Some(u) = w.units_mut().get_mut(id) {
                f(u);
            }
        }
    });
}

/// Reads plain fields of the complex unit of `handle` (passing `(&World, complex_handle, &Unit)`) under a single read lock.
#[cfg(not(test))]
pub(crate) fn read_complex<R>(
    handle: u64,
    f: impl FnOnce(&crate::World, u64, &crate::world::unit::Unit) -> R,
) -> Option<R> {
    read_world(|w| {
        let id = unit_id_in(w, handle)?;
        let (c, cid) = complex_of_id_in(w, id)?;
        w.units().get(cid).map(|u| f(w, c, u))
    })
}

/// Reads a unit class's plain fields by handle under a single [`WorldRead`] token.
#[cfg(not(test))]
pub(crate) fn with_class_fields(
    class: i64,
    f: &mut dyn FnMut(&crate::world::unit_class_fields::EeUnitsUnitClassFields),
) {
    with_read(|t| {
        if let Some(k) = ClassView::of(t, class as u64) {
            f(k.fields().get());
        }
    });
}

/// Return only the handle, so callers can release the view before recording statistics.
pub(super) fn player_handle(index: i64) -> Option<u64> {
    with_read(|t| WorldView::global(t)?.player(usize::try_from(index).ok()?).map(|p| p.handle()))
}

/// Update a live player after releasing the lookup borrow.
#[cfg(not(test))]
pub(super) fn update_player(index: i64, update: impl FnOnce(&mut crate::world::Player)) {
    let Some(handle) = player_handle(index) else {
        return;
    };
    write_world(|w| {
        if let Some(player) = w.player_id_of_addr(handle as usize).and_then(|id| w.player_mut(id)) {
            update(player);
        }
    });
}

/// Mutates player `player_index`'s `EeCpFields` under a single [`crate::World`] write lock.
#[cfg(not(test))]
pub(crate) fn with_cp_fields_by_index_mut(player_index: i64, f: &mut dyn FnMut(&mut crate::cp::fields::EeCpFields)) {
    update_player(player_index, |p| {
        if let Some(cp) = p.computer.as_deref_mut() {
            f(&mut cp.fields);
        }
    });
}

/// Mutates plain fields of the complex unit of `handle` under a single [`crate::World`] write lock.
#[cfg(not(test))]
pub(crate) fn mutate_complex(handle: u64, f: impl FnOnce(&mut crate::world::unit::Unit)) {
    write_world(|w| {
        if let Some((_, cid)) = unit_id_in(w, handle).and_then(|id| complex_of_id_in(w, id)) {
            if let Some(u) = w.units_mut().get_mut(cid) {
                f(u);
            }
        }
    });
}

/// Read a view's `Record` in place (the record is live while its `WorldRead` token lives).
fn rec<T, R>(record: Record<'_, T>, f: impl FnOnce(&T) -> R) -> R {
    f(record.get())
}

/// Write a view's `Record` in place on the simulation thread, returning the written value.
fn put_rec<T, V: Copy>(record: Record<'_, T>, f: impl FnOnce(&mut T) -> V) -> V {
    // SAFETY: a live, unaliased record (host contract, unverified: census-laundering.md)
    f(unsafe { crate::world::unit_arrays::mut_at(record.ptr() as usize) })
}

/// Begins a read token for the simulation thread's world views.
pub(crate) fn token() -> WorldRead {
    crate::units::rec::read_token()
}

/// Begin a read token for the simulation thread's world views.
pub(crate) fn with_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    let t = token();
    f(&t)
}

/// What the C++ host still looks up for the views: a unit by id, an effect's record.
pub trait Lookups {
    /// `gWorld.GetUnit((unsigned long)id)`'s handle (0: none).
    fn unit(&self, id: i64) -> u64;
    /// The effect `effect`'s fields.
    fn effect(&self, effect: *mut c_void) -> Option<EeScenarioEffectFields>;
    /// `gWorld.mScenarioManager->GetArea(index)->GetCenterTile()`, packed (x low, y high).
    fn area_center(&self, index: i64) -> i64;
    /// `GetArea(index)`'s typed id.
    fn area(&self, index: i64) -> Option<crate::ids::ScenarioElementId>;
    /// `GetScenarioObject(index)`'s typed id.
    fn object(&self, index: i64) -> Option<crate::ids::ScenarioElementId>;
    /// `GetTrigger(index)`'s typed id.
    fn trigger(&self, index: i64) -> Option<crate::ids::ScenarioElementId>;
    /// `EEChangeUnit(attribute, percent, unit, minimum, maximum, random, mode)` (entry.rs's).
    #[allow(clippy::too_many_arguments)]
    fn change_unit(
        &self,
        attribute: u32,
        percent: bool,
        unit: u64,
        minimum: i32,
        maximum: u32,
        random: bool,
        mode: i32,
    );
}

/// `EEEpochCount()`.
fn epoch_count() -> i64 {
    crate::tech::tech_ids::ee_tech_epoch_count() as i64
}

/// `EEComplexUnit::GetMaxAngularVelocity()` of the complex unit `unit`.
#[cfg(not(test))]
fn max_angular_velocity(unit: u64) -> f32 {
    crate::units::pm_flight::unit_rates(unit).angular.max
}
#[cfg(test)]
fn max_angular_velocity(unit: u64) -> f32 {
    (unit & 1) as f32
}

/// `SMEID(unit)`: its id as 32 bits, -1 for none.
fn id_or_none(u: Option<UnitView>) -> i64 {
    u.map_or(-1, |u| u.id() as i64)
}

/// `GetUnitType()` (a `long`).
fn unit_type(k: ClassView) -> i64 {
    k.unit_type() as i32 as i64
}

/// `(mDomains & flag) != 0`.
fn domains(k: ClassView, flag: u8) -> bool {
    k.unit_class().fields.mDomains & flag != 0
}

/// `gWorld.GetPlayerIndex(player)`: the last world slot below `mNumPlayers` holding it, -1 for none.
fn player_index(w: &WorldView, player: u64) -> i64 {
    let mut result = -1;
    for i in 0..w.num_players() as usize {
        if w.player(i).map_or(0, |p| p.handle()) == player {
            result = i as i64;
        }
    }
    result
}

/// External queries may borrow World themselves. Only carry their arguments out
/// of the unit lookup, never a borrowed class, player or unit.
enum UnitAnswer {
    Value(i64),
    PlayerIndex(u64),
    Turns(u64),
}

impl UnitAnswer {
    fn finish(self, w: &WorldView) -> i64 {
        match self {
            Self::Value(v) => v,
            Self::PlayerIndex(player) => player_index(w, player),
            Self::Turns(handle) => (max_angular_velocity(handle) > 0.0) as i64,
        }
    }
}

/// `SMEUnitValue(id, field)`. A missing source yields zero.
fn unit_value(world: &crate::World, handle: u64, field: EffectUnitField) -> Option<UnitAnswer> {
    let u = UnitView::from_world_handle(world, handle)?;
    if field == EffectUnitField::Exists {
        return Some(UnitAnswer::Value(1));
    }
    let c = u.complex_unit_in(world);
    let k = u.class_in(world);
    let container = |complex: UnitView| UnitView::from_world_id(world, complex.container_id()?);
    let value = match field {
        EffectUnitField::Complex => c.is_some() as i64,
        EffectUnitField::HitPoints => u.hit_points(),
        EffectUnitField::Damaged => (u.hit_points() < u.stats()?.max_hit_points()) as i64,
        EffectUnitField::TileX => u.tile_xy().0,
        EffectUnitField::TileY => u.tile_xy().1,
        EffectUnitField::OnTile => u.tile_in(world).is_some() as i64,
        EffectUnitField::Player => u.player_in(world).map_or(-1, |p| p.id() as i64),
        EffectUnitField::PlayerIndex => {
            return Some(UnitAnswer::PlayerIndex(u.player_in(world).map_or(0, |p| p.handle())))
        }
        EffectUnitField::Type => unit_type(k?),
        EffectUnitField::Category => k?.category() as i64,
        EffectUnitField::Command => c?.command_type() as i64,
        EffectUnitField::Disabled => c?.complex_fields().mIsDisabled as i64,
        EffectUnitField::Commandable => c?.complex_fields().mIsCommandable as i64,
        EffectUnitField::ClassDeletable => k?.unit_class().fields.mIsDeletable as i64,
        EffectUnitField::Wall => k?.wall() as i64,
        EffectUnitField::HasGoal => (c?.goal_handle() != 0) as i64,
        EffectUnitField::Turns => return Some(UnitAnswer::Turns(c?.handle())),
        EffectUnitField::Tree => k?.tree() as i64,
        EffectUnitField::Id => u.id() as i64,
        EffectUnitField::Container => id_or_none(container(c?)),
        EffectUnitField::ContainerType => unit_type(container(c?)?.class_in(world)?),
        EffectUnitField::Air => domains(k?, kMovementAir as u8) as i64,
        EffectUnitField::LandBuilding => k?.land_building() as i64,
        EffectUnitField::Transport => i64::from(k?.unit_class().fields.is_transport()),
        EffectUnitField::DropSite => i64::from(k?.unit_class().fields.is_drop_site()),
        EffectUnitField::Garrison => k?.unit_class().fields.mGarrisonCapacity as i64,
        EffectUnitField::Detached => c?.complex_fields().mIsDetachedFromAI as i64,
        EffectUnitField::Cargo => c?.cargo_len() as i64,
        EffectUnitField::Exists => 1,
    };
    Some(UnitAnswer::Value(value))
}

/// EEChangeUnit's read of field `field` (`EE_SCENARIO_CU_*`, the three unit variables after them) of the context's
/// unit `u` (`WorldOp::CuValue`).
fn change_unit_value(world: &crate::World, handle: u64, field: i64) -> i64 {
    let Some(u) = UnitView::from_world_handle(world, handle) else { return 0 };
    let c = u.complex_unit_in(world);
    let k = u.class_in(world);
    let s = u.stats();
    let v = || -> Option<i64> {
        Some(match field {
            EE_SCENARIO_CU_EXISTS => 1,
            EE_SCENARIO_CU_COMPLEX => c.is_some() as i64,
            EE_SCENARIO_CU_HIT_POINTS => u.hit_points(),
            EE_SCENARIO_CU_MAX_HIT_POINTS => s?.max_hit_points(),
            EE_SCENARIO_CU_CATEGORY => k?.category() as i64,
            EE_SCENARIO_CU_CARRY => s?.upgrade().fields.mCarryAmount as i64,
            EE_SCENARIO_CU_RESOURCE_AMOUNT => u.resource_amount(),
            EE_SCENARIO_CU_GATHERING => (c?.command_type() == kActionGatherResource as u32) as i64,
            EE_SCENARIO_CU_RESOURCE_TYPE => c?.resource_type() as i64,
            EE_SCENARIO_CU_STATS_FLIGHT_TIME => s?.upgrade().fields.mFlightTime as i64,
            EE_SCENARIO_CU_FLIGHT_TIME => c?.complex_fields().mFlightTime as i64,
            EE_SCENARIO_CU_GARRISON_CAPACITY => k?.unit_class().fields.mGarrisonCapacity as i64,
            EE_SCENARIO_CU_GARRISON => c?.complex_fields().mGarrisonCount as i64,
            EE_SCENARIO_CU_CLASS_AMMUNITION => k?.unit_class().fields.mAmmunition as i64,
            EE_SCENARIO_CU_AMMUNITION => c?.complex_fields().mAmmunition as u32 as i64,
            EE_SCENARIO_CU_CLASS_SCALE => bits(k?.unit_class().fields.mScale),
            EE_SCENARIO_CU_SCALE => bits(c?.model_scale()),
            EE_SCENARIO_CU_STATS_RELOAD => s?.upgrade().fields.mReloadTime as i64,
            EE_SCENARIO_CU_RELOAD_TIMER => c?.complex_fields().mReloadTimer as i64,
            EE_SCENARIO_CU_STATS_POWER => s?.upgrade().fields.mPower as i64,
            EE_SCENARIO_CU_POWER => c?.complex_fields().mPower as i64,
            EE_SCENARIO_CU_CLASS_ROTTING => k?.unit_class().fields.mRottingTime as i64,
            EE_SCENARIO_CU_ROTTING => c?.complex_fields().mRottingAwayTime as i64,
            f if (EE_SCENARIO_CU_VARIABLE..EE_SCENARIO_CU_VARIABLE + 3).contains(&f) => {
                i64::from(*c?.complex_fields().mUnitVariables.get((f - EE_SCENARIO_CU_VARIABLE) as usize)?)
            }
            _ => 0,
        })
    };
    v().unwrap_or(0)
}

/// Only the direct assignments from EEChangeUnit. Virtual actions stay with
/// the host, outside the mutable World borrow.
enum UnitEdit {
    ResourceAmount(i32),
    ResourceType(u32),
    FlightTime(i32),
    Variable(usize, i32),
    Ammunition(u32),
    ReloadTimer(i32),
    Power(i32),
    Rotting(i32),
}

impl UnitEdit {
    fn from_field(field: i64, value: i64) -> Option<Self> {
        Some(match field {
            EE_SCENARIO_CU_RESOURCE_AMOUNT => Self::ResourceAmount(value as i32),
            EE_SCENARIO_CU_RESOURCE_TYPE => Self::ResourceType(value as u32),
            EE_SCENARIO_CU_FLIGHT_TIME => Self::FlightTime(value as i32),
            f if (EE_SCENARIO_CU_VARIABLE..EE_SCENARIO_CU_VARIABLE + 3).contains(&f) => {
                Self::Variable((f - EE_SCENARIO_CU_VARIABLE) as usize, value as i32)
            }
            EE_SCENARIO_CU_AMMUNITION => Self::Ammunition(value as u32),
            EE_SCENARIO_CU_RELOAD_TIMER => Self::ReloadTimer(value as i32),
            EE_SCENARIO_CU_POWER => Self::Power(value as i32),
            EE_SCENARIO_CU_ROTTING => Self::Rotting(value as i32),
            _ => return None,
        })
    }

    fn apply(self, world: &mut crate::World, handle: u64) -> Option<i64> {
        let id = unit_id_in(world, handle);
        let units = world.units_mut();
        let complex = |id| units.get(id)?.unit.mComplexUnit;
        match self {
            // The host consumed these operations even when no target existed.
            Self::ResourceAmount(amount) => {
                if let Some(u) = id.and_then(|id| units.get_mut(id)) {
                    u.unit.mResourceAmount = amount;
                }
            }
            Self::ResourceType(kind) => {
                if let Some(u) = id.and_then(|id| units.get_mut(id)) {
                    u.unit.mResourceType = kind;
                }
            }
            Self::FlightTime(time) => {
                if let Some(u) = id.and_then(complex).and_then(|cid| units.get_mut(cid)) {
                    u.complex.mFlightTime = time;
                }
            }
            Self::Variable(index, value) => {
                if let Some(slot) = id
                    .and_then(complex)
                    .and_then(|cid| units.get_mut(cid))
                    .and_then(|u| u.complex.mUnitVariables.get_mut(index))
                {
                    *slot = value;
                }
            }
            Self::Ammunition(n) => units.get_mut(complex(id?)?)?.complex.mAmmunition = n,
            Self::ReloadTimer(t) => units.get_mut(complex(id?)?)?.complex.mReloadTimer = t,
            Self::Power(n) => units.get_mut(complex(id?)?)?.complex.mPower = n,
            Self::Rotting(t) => units.get_mut(complex(id?)?)?.complex.mRottingAwayTime = t,
        }
        Some(0)
    }
}

/// The answer to world operation `op` with the arguments `a` on the context `ctx` (an `EESMHostContext*`, an
/// `EESMEffectRun*` for the effect run's), or None for the C++ host's.
pub fn answer(ctx: &mut crate::scenario::host::ScenarioHostTarget<'_>, op: WorldOp, look: &dyn Lookups) -> Option<i64> {
    answer_from(None, op, ctx, look)
}

fn answer_from(
    view: Option<WorldView<'_>>,
    op: WorldOp,
    ctx: &mut crate::scenario::host::ScenarioHostTarget<'_>,
    look: &dyn Lookups,
) -> Option<i64> {
    let (ctx_host, ctx_run) = match ctx {
        crate::scenario::host::ScenarioHostTarget::Host(h) => (&mut **h, None),
        crate::scenario::host::ScenarioHostTarget::Run(r) => (&mut r.ctx, Some(&mut r.state)),
    };
    with_read(|t| {
        {
            let by = |handle: u64| UnitView::of(t, handle);
            let unit = |id: i64| by(look.unit(id));
            let complex = |id: i64| unit(id).and_then(|u| u.complex_unit());
            let stats_of = |handle: i64| StatsView::of(t, handle as u64);
            let class_of = |handle: i64| ClassView::of(t, handle as u64);
            let player_of = |handle: i64| PlayerView::of(t, handle as u64);
            let class_at = |i: i64| if i < 0 { None } else { ClassView::by_index(t, i as usize) };
            let h = |v: Option<u64>| v.unwrap_or(0) as i64;
            let effect = || look.effect(ctx_host.effect);
            let ctx_unit = ctx_host.unit as u64;
            let b = |v: bool| Some(v as i64);
            if let WorldOp::CuValue(arg0) = op {
                return Some(read_world(|world| change_unit_value(world, ctx_unit, arg0)));
            }
            if let WorldOp::CuSet(arg0, arg1) = op {
                let edit = UnitEdit::from_field(arg0, arg1)?;
                return write_world(|world| edit.apply(world, ctx_unit));
            }
            if let Some((c, x)) = effect_camera_op(op) {
                // the camera's statements (gamecpp camera_io.rs)
                camera(c, x)?;
                return Some(0);
            }
            if crate::scenario::run_state::is_op(op) {
                let state = ctx_run?;
                let mut location = |o: WorldOp, id: i64| {
                    let u = if matches!(o, WorldOp::TFrom(..)) { by(id as u64) } else { unit(id) };
                    Some(ee_base::math::types::GeTransformation { m: u?.complex_unit()?.transform() })
                };
                return crate::scenario::run_state::op(state, op, &mut location);
            }
            match op {
                // a gate's part (arg0 the `EEComplexUnit*` GATE_SECOND / GATE_FOURTH answered): `mIsLocked`, its write
                WorldOp::PartLocked(arg0) => return b(by(arg0 as u64).is_some_and(|c| c.complex_fields().mIsLocked)),
                WorldOp::PartSetLocked(arg0, arg1) => {
                    let v = arg1 != 0;
                    return write_world(|w| {
                        let uid = unit_id_in(w, arg0 as u64)?;
                        w.units_mut().get_mut(uid)?.complex.mIsLocked = v;
                        Some(v as i64)
                    });
                }
                // the graphic effect's `mKind` (arg0 its record, which GFX_GET answered)
                WorldOp::GfxKind(arg0) => {
                    return Some(
                        crate::world::game_hooks::shared()
                            .graphic_effects
                            .active_fields(arg0 as u64)
                            .map_or(0, |f| f.mKind as i64),
                    );
                }
                _ => {}
            }
            let w = match view {
                Some(w) => w,
                None => WorldView::global(t)?,
            };
            let node_of = |handle: i64| NodeView::of(t, handle as u64);
            let tile_of = |handle: i64| TileView::of(t, handle as u64);
            use crate::ids::{ScenarioElementId, ScenarioMessageId};
            use crate::scenario::store;
            let trigger =
                |e: i64| ScenarioElementId::from_raw(e as u64).and_then(|id| store::with_trigger(id, |r| r.mFields));
            let condition =
                |e: i64| ScenarioElementId::from_raw(e as u64).and_then(|id| store::with_condition(id, |r| r.mFields));
            let object =
                |e: i64| ScenarioElementId::from_raw(e as u64).and_then(|id| store::with_object(id, |r| r.mFields));
            let context_complex = || by(ctx_host.unit as u64).and_then(|u| u.complex_unit());
            let player = |i: i64| if i < 0 { None } else { w.player(i as usize) };
            let tile = |x: i64, y: i64| w.map().and_then(|m| m.tile(x as i32 as i64, y as i32 as i64));
            let effect_object_id = || look.object(effect()?.mObject as i64);
            let effect_object = || effect_object_id().and_then(|id| store::with_object(id, |o| o.mFields));
            let area = |i: i64| look.area(i).and_then(|id| store::with_area(id, |r| r.mFields));
            let msg_id = |m: i64| ScenarioMessageId::from_raw(m as u64);
            let trigger_id_at = |i: i64| look.trigger(i);
            // the effect's technology's node in player slot `i`'s tree
            let effect_node = |i: i64| player(i)?.tech_tree()?.node(effect()?.mTechnology as i64);
            match op {
                // a class attribute's and Set AI Variable's reads (ca_compose.rs, ai_store.rs; on handles)
                WorldOp::Player(arg0) => Some(h(player(arg0).map(|p| p.handle()))),
                WorldOp::UpgradeFields(arg0) => Some(h(stats_of(arg0).map(|s| s.fields().ptr() as u64))),
                WorldOp::AttributeClass(arg0) => Some(h(stats_of(arg0).map(|s| s.class_handle()))),
                WorldOp::ClassFields(arg0) => Some(h(class_of(arg0).map(|k| k.fields().ptr() as u64))),
                WorldOp::PlayerId(arg0) => Some(h(player_of(arg0).map(|p| p.id() as u64))),
                WorldOp::AttributeFirstUnit(arg0) => {
                    Some(h(player_of(arg0).and_then(|p| p.first_unit()).map(|u| u.handle())))
                }
                WorldOp::AttributeNextUnit(arg0) => Some(h(by(arg0 as u64).and_then(|u| u.next()).map(|u| u.handle()))),
                WorldOp::AttributeUnitComplex(arg0) => b(by(arg0 as u64).is_some_and(|u| u.complex_unit_handle() != 0)),
                WorldOp::UnitClass(arg0) => Some(h(by(arg0 as u64).and_then(|u| u.class()).map(|k| k.handle()))),
                // the run host's (effect.rs)
                WorldOp::Unit(arg0, arg1) => {
                    let handle = look.unit(arg0);
                    let answer = read_world(|world| unit_value(world, handle, arg1));
                    Some(answer.map_or(0, |a| a.finish(&w)))
                }
                WorldOp::AreaCenter(arg0) => Some(look.area_center(arg0)),
                WorldOp::CurrentPlayer => Some(w.current_player_index()),
                WorldOp::InCinematic => b(w.in_cinematic()),
                WorldOp::PlayerObserver(arg0) => b(player(arg0).is_some_and(|p| p.observer())),
                // Create Units' unit's (world_compose.rs create_unit; on handles)
                WorldOp::CreationClass(arg0) => Some(h(class_at(arg0).map(|k| k.handle()))),
                WorldOp::IsLandBuilding(arg0) => b(class_of(arg0).is_some_and(|k| k.land_building())),
                WorldOp::OnNode(arg0) => b(by(arg0 as u64).is_some_and(|u| u.has_tile_node())),
                WorldOp::Air(arg0) => {
                    b(by(arg0 as u64).and_then(|u| u.class()).is_some_and(|k| domains(k, kMovementAir as u8)))
                }
                WorldOp::MapSize => Some(w.map().map_or(0, |m| m.size())),
                WorldOp::ComplexPower(arg0) => Some(
                    by(arg0 as u64)
                        .and_then(|u| u.complex_unit()?.stats())
                        .map_or(0, |s| s.upgrade().fields.mPower as i64),
                ),
                WorldOp::CreationTechNode(arg0, arg1) => Some(h(w
                    .player(arg0 as u32 as usize)
                    .and_then(|p| p.tech_tree()?.node(class_of(arg1)?.technology()))
                    .map(|n| n.handle()))),
                WorldOp::CreationTechKind(arg0, arg1) => Some(
                    w.player(arg0 as u32 as usize)
                        .and_then(|p| p.tech_tree()?.node(class_of(arg1)?.technology())?.data())
                        .map_or(0, |d| d.mKind as i64),
                ),
                WorldOp::AttributeCheck => Some(object(ctx_host.object as i64)?.mHasAttributeCheck as i64),
                WorldOp::ChangeUnit(arg0, arg1, arg2, arg3, arg4) => {
                    let u = if arg0 < 0 { 0 } else { look.unit(arg0) };
                    look.change_unit(arg1 as u32, arg2 != 0, u, arg3 as i32, 0, false, arg4 as i32);
                    Some(0)
                }
                WorldOp::CreationChangeUnit(arg0) => {
                    let o = object(ctx_host.object as i64)?;
                    let random = o.mHasAttributeCheck == 2;
                    let exactly = crate::scenario::ids::EE_SCENARIO_SM_ATTRIBUTE_MODE_EXACTLY as i32;
                    look.change_unit(
                        o.mAttribute,
                        o.mIsAttributePercent,
                        arg0 as u64,
                        o.mAttributeMin as i32,
                        o.mAttributeMax,
                        random,
                        exactly,
                    );
                    Some(0)
                }
                WorldOp::AttributeEffectFields(arg0) => Some(arg0),
                WorldOp::TextEffectFields => Some(ctx_host.effect as usize as i64),
                WorldOp::MsgDuration(arg0, arg1) => store::with_message_mut(msg_id(arg0)?, |m| {
                    m.mFields.mDuration = arg1 as u32;
                    m.mFields.mDuration as i64
                }),
                WorldOp::MsgCinematic(arg0, arg1) => b(store::with_message_mut(msg_id(arg0)?, |m| {
                    m.mFields.mIsCinematic = arg1 != 0;
                    m.mFields.mIsCinematic
                })?),
                WorldOp::MsgUnitType(arg0, arg1) => store::with_message_mut(msg_id(arg0)?, |m| {
                    m.mFields.mUnitType = arg1 as u32;
                    m.mFields.mUnitType as i64
                }),
                WorldOp::MsgScroll(arg0, arg1) => store::with_message_mut(msg_id(arg0)?, |m| {
                    m.mFields.mScrollSpeed = arg1 as i32;
                    m.mFields.mScrollSpeed as i64
                }),
                WorldOp::MsgUnitId(arg0, arg1) => store::with_message_mut(msg_id(arg0)?, |m| {
                    m.mFields.mUnitID = arg1 as u32;
                    m.mFields.mUnitID as i64
                }),
                WorldOp::TimeOfDayRuns(arg0) => {
                    put_rec(w.physics()?, |f| f.mTimeOfDayRuns = arg0 != 0);
                    Some(0)
                }
                WorldOp::SoundLocal(arg0) => b(by(arg0 as u64)
                    .and_then(|u| u.player())
                    .is_some_and(|p| p.id() == w.current_player_index() as u32)),
                // the effect run's texts' (effect_text.rs)
                WorldOp::UnitId(arg0) => Some(by(arg0 as u64).map_or(0, |u| u.id() as i64)),
                // the effect run's single statements' (world_compose.rs; units by id, players by index)
                WorldOp::HasComplex(arg0) => b(complex(arg0).is_some_and(|c| c.complex_unit_handle() != 0)),
                WorldOp::GoalKind(arg0) => Some(complex(arg0).and_then(|c| c.goal()).map_or(0, |g| g.0 as i64)),
                WorldOp::LocationAt(arg0, arg1, arg2) => {
                    let m = complex(arg0)?.transform();
                    Some(bits(*m.get(arg1 as usize)?.get(arg2 as usize)?))
                }
                WorldOp::TileExists(arg0, arg1) => b(tile(arg0, arg1).is_some()),
                WorldOp::EnvExists => b(!rec(w.fields(), |f| f.mEnvironmentManager).is_null()),
                // computer player arg0's record (player/tech round 11: EEComputerPlayer is a player with the cp records
                // after it, cp fields.rs): the scenario's AI writes, toggles and favourite types, its next attack now
                WorldOp::AiFields(arg0) => {
                    let cp = player(arg0)?.player().computer.as_deref()?;
                    Some(core::ptr::from_ref(&cp.fields) as usize as i64)
                }
                #[cfg(not(test))]
                WorldOp::AiNextAttackNow(arg0) => {
                    let (p, now) = (player(arg0)?.handle(), w.game_time() as u32);
                    crate::cp::player_game::ee_cp_pl_set_next_attack_time(p, now);
                    Some(0)
                }
                WorldOp::AiSetActive(arg0, arg1)
                | WorldOp::AiSetCheating(arg0, arg1)
                | WorldOp::AiSetAttack(arg0, arg1)
                | WorldOp::AiSetDefense(arg0, arg1)
                | WorldOp::AiSetBuilding(arg0, arg1)
                | WorldOp::AiSetExploration(arg0, arg1)
                | WorldOp::AiIgnoreOthers(arg0, arg1)
                | WorldOp::AiSetGathering(arg0, arg1)
                | WorldOp::AiFavoriteAir(arg0, arg1)
                | WorldOp::AiFavoriteLand(arg0, arg1)
                | WorldOp::AiFavoriteSea(arg0, arg1) => {
                    let pl = player(arg0)?;
                    let pl_handle = pl.handle();
                    let on = arg1 != 0;

                    #[cfg(not(test))]
                    if matches!(op, WorldOp::AiSetActive(..)) {
                        crate::cp::player_game::ee_cp_pl_set_active(pl_handle, on);
                        return Some(0);
                    }
                    write_world(|w| {
                        if let Some(cp) = w
                            .player_id_of_addr(pl_handle as usize)
                            .and_then(|id| w.player_mut(id))
                            .and_then(|p| p.computer.as_deref_mut())
                        {
                            let c = &mut cp.fields;
                            match op {
                                WorldOp::AiSetActive(..) => {}
                                WorldOp::AiSetCheating(..) => c.mIsCheating = on,
                                WorldOp::AiSetAttack(..) => c.mCanAttack = on,
                                WorldOp::AiSetDefense(..) => c.mCanDefend = on,
                                WorldOp::AiSetBuilding(..) => c.mCanBuild = on,
                                WorldOp::AiSetExploration(..) => c.mCanExplore = on,
                                WorldOp::AiIgnoreOthers(..) => c.mIgnoreOthers = on,
                                WorldOp::AiSetGathering(..) => c.mCanGather = on,
                                _ => {
                                    let v = arg1 as u32;
                                    match op {
                                        WorldOp::AiFavoriteAir(..) => c.mFavoriteAirType = v,
                                        WorldOp::AiFavoriteLand(..) => c.mFavoriteLandType = v,
                                        _ => c.mFavoriteSeaType = v,
                                    }
                                }
                            }
                        }
                    });
                    Some(0)
                }
                WorldOp::ApplyTileHeight(arg0, arg1) | WorldOp::TileGetHeight(arg0, arg1) => {
                    Some(bits(tile(arg0, arg1)?.height()))
                }
                WorldOp::TileWater(arg0, arg1) => {
                    let terrain = tile(arg0, arg1)?.terrain_type();
                    b(terrain == kTerrainDeepWater as i64 || terrain == kTerrainShallowWater as i64)
                }
                WorldOp::Locked(arg0) => b(complex(arg0).is_some_and(|c| c.complex_fields().mIsLocked)),
                WorldOp::PlayerIsCurrent(arg0) => {
                    b(h(player(arg0).map(|p| p.handle())) == h(w.current_player().map(|p| p.handle())))
                }
                WorldOp::UnitOnTile(arg0) => b(unit(arg0).is_some_and(|u| u.tile().is_some())),
                WorldOp::UnitTileX(arg0) => Some(unit(arg0).map_or(0, |u| u.tile_xy().0)),
                WorldOp::UnitTileY(arg0) => Some(unit(arg0).map_or(0, |u| u.tile_xy().1)),
                WorldOp::UnitHasComplex(arg0) => b(unit(arg0).is_some_and(|u| u.complex_unit_handle() != 0)),
                WorldOp::UnitInContainer(arg0) => b(complex(arg0).is_some_and(|c| c.container_id().is_some())),
                WorldOp::ContainerOnTile(arg0) => {
                    b(complex(arg0).and_then(|c| c.container()).is_some_and(|k| k.tile().is_some()))
                }
                WorldOp::ContainerTileX(arg0) => {
                    Some(complex(arg0).and_then(|c| c.container()).map_or(0, |k| k.tile_xy().0))
                }
                WorldOp::ContainerTileY(arg0) => {
                    Some(complex(arg0).and_then(|c| c.container()).map_or(0, |k| k.tile_xy().1))
                }
                WorldOp::LandBuilding(arg0) => {
                    b(complex(arg0).and_then(|c| c.class()).is_some_and(|k| k.land_building()))
                }
                WorldOp::Airport(arg0) => {
                    let traffic =
                        unit(arg0).and_then(|u| u.class()).is_some_and(|k| k.unit_class().fields.mAirTrafficType != 0);
                    let base =
                        || complex(arg0).and_then(|c| c.class()).is_some_and(|k| k.unit_class().fields.is_air_base());
                    b(traffic && base())
                }
                WorldOp::UnitAir(arg0) => {
                    b(unit(arg0).and_then(|u| u.class()).is_some_and(|k| domains(k, kMovementAir as u8)))
                }
                WorldOp::UnitZ(arg0) => Some(bits(complex(arg0)?.location()[2])),
                WorldOp::Cruise(arg0) => Some(bits(unit(arg0)?.class()?.unit_class().fields.mCruiseAltitude)),
                WorldOp::Pitches(arg0) => {
                    b(unit(arg0).and_then(|u| u.class()).is_some_and(|k| k.unit_class().fields.mPitchesWithTerrain))
                }
                WorldOp::Rolls(arg0) => {
                    b(unit(arg0).and_then(|u| u.class()).is_some_and(|k| k.unit_class().fields.mRollsWithTerrain))
                }
                WorldOp::ContainerNull(arg0) => b(complex(arg0).is_some_and(|c| c.container_id().is_none())),
                WorldOp::TileSize(arg0) => Some(unit(arg0).and_then(|u| u.class()).map_or(0, |k| k.tile_size())),
                WorldOp::Category(arg0) => Some(unit(arg0).and_then(|u| u.class()).map_or(0, |k| k.category() as i64)),
                WorldOp::FlightTime(arg0) => Some(complex(arg0).map_or(0, |c| c.complex_fields().mFlightTime as i64)),
                WorldOp::HomeBase(arg0) => b(complex(arg0).is_some_and(|c| c.home_base_handle() != 0)),
                WorldOp::EffectTech => Some(effect()?.mTechnology as i64),
                WorldOp::EffectTaskArea => Some(effect()?.mTaskArea as i64),
                WorldOp::TechMakesUnit(arg0) => {
                    b(effect_node(arg0).and_then(|n| n.data()).is_some_and(|d| d.mMakesUnit))
                }
                WorldOp::TechClassExists(arg0) => {
                    b(effect_node(arg0).and_then(|n| n.data()).is_some_and(|d| class_at(d.mUnitClass as i64).is_some()))
                }
                WorldOp::ApplyTechKind(arg0) => {
                    Some(effect_node(arg0).and_then(|n| n.data()).map_or(0, |d| d.mKind as i64))
                }
                WorldOp::TreeEndEpoch(arg0) => {
                    Some(player(arg0).and_then(|p| p.tech_tree()).map_or(0, |k| k.with_fields(|f| f.mEndEpoch) as i64))
                }
                WorldOp::EpochCount => Some(epoch_count()),
                WorldOp::TechEpochZero(arg0) => Some(effect_node(arg0)?.update(|f| {
                    f.mEpoch = 0;
                    0i64
                })),
                WorldOp::TechObsoleteEpoch(arg0) => {
                    let v = epoch_count() as i32;
                    Some(effect_node(arg0)?.update(|f| {
                        f.mObsoleteEpoch = v;
                        v as i64
                    }))
                }
                WorldOp::TechMediaLoaded(arg0) => b(effect_node(arg0)?.update(|f| {
                    f.mIsUnitMediaLoaded = true;
                    true
                })),
                WorldOp::TreeWondersZero(arg0) => Some(player(arg0)?.tech_tree()?.update(|f| {
                    f.mEpochsBeforeWonders = 0;
                    0i64
                })),
                WorldOp::SetLocked(arg0, arg1) => {
                    let v = arg1 != 0;
                    let h = look.unit(arg0);
                    write_world(|w| {
                        let uid = unit_id_in(w, h)?;
                        let cid = w.units().get(uid)?.unit.mComplexUnit?;
                        w.units_mut().get_mut(cid)?.complex.mIsLocked = v;
                        Some(v as i64)
                    })
                }
                WorldOp::SetSeesAll(arg0, arg1) => {
                    let v = arg1 != 0;
                    let ph = player(arg0)?.handle();
                    write_world(|w| {
                        let pid = w.player_id_of_addr(ph as usize)?;
                        w.player_mut(pid)?.rts.mSeesAll = v;
                        Some(v as i64)
                    })
                }
                WorldOp::TriggerStart(arg0, arg1) => store::with_trigger_mut(trigger_id_at(arg0)?, |r| {
                    r.mFields.mConditionStartTime = arg1 as u32;
                    r.mFields.mConditionStartTime as i64
                }),
                WorldOp::ApplyTriggerOn(arg0, arg1) => b(store::with_trigger_mut(trigger_id_at(arg0)?, |r| {
                    r.mFields.mIsOn = arg1 != 0;
                    r.mFields.mIsOn
                })?),
                WorldOp::ApplyTriggerFired(arg0, arg1) => b(store::with_trigger_mut(trigger_id_at(arg0)?, |r| {
                    r.mFields.mHasFired = arg1 != 0;
                    r.mFields.mHasFired
                })?),
                WorldOp::ObjectExists(arg0) => b(look.object(arg0).is_some()),
                WorldOp::ObjInAreaCheck => Some(effect_object()?.mInAreaCheck as i64),
                WorldOp::ObjArea => Some(effect_object()?.mArea as i64),
                WorldOp::ObjNearCheck => Some(effect_object()?.mNearCheck as i64),
                WorldOp::ObjSetInAreaCheck(arg0) => store::with_object_mut(effect_object_id()?, |o| {
                    o.mFields.mInAreaCheck = arg0 as u32;
                    o.mFields.mInAreaCheck as i64
                }),
                WorldOp::ObjSetArea(arg0) => store::with_object_mut(effect_object_id()?, |o| {
                    o.mFields.mArea = arg0 as u32;
                    o.mFields.mArea as i64
                }),
                WorldOp::ObjSetNearCheck(arg0) => store::with_object_mut(effect_object_id()?, |o| {
                    o.mFields.mNearCheck = arg0 as u32;
                    o.mFields.mNearCheck as i64
                }),
                WorldOp::AreaExists(arg0) => b(area(arg0).is_some()),
                WorldOp::AreaUnset(arg0) => b(area(arg0)?.is_unset()),
                WorldOp::AreaOffMap(arg0) => b(area(arg0)?.is_off_map()),
                WorldOp::TaskAreaOffMap => b(area(effect()?.mTaskArea as i64)?.is_off_map()),
                WorldOp::ClassCount => Some(ClassView::count(t) as i64),
                WorldOp::ClassExists(arg0) => b(class_at(arg0).is_some()),
                WorldOp::ClassAir(arg0) => b(class_at(arg0).is_some_and(|k| domains(k, kMovementAir as u8))),
                WorldOp::ClassSea(arg0) => b(class_at(arg0).is_some_and(|k| domains(k, kMovementSea as u8))),
                WorldOp::ClassProjectile(arg0) => {
                    b(class_at(arg0).is_some_and(|k| k.unit_class().fields.mIsProjectile))
                }
                WorldOp::ClassLandBuilding(arg0) => b(class_at(arg0).is_some_and(|k| k.land_building())),
                WorldOp::ClassAttacks(arg0) => b(class_at(arg0).is_some_and(|k| k.unit_class().fields.mAttack > 0)),
                WorldOp::ClassMoves(arg0) => {
                    b(class_at(arg0).is_some_and(|k| k.unit_class().fields.mMaxVelocity > 0.0))
                }
                WorldOp::ClassCategory(arg0) => Some(class_at(arg0).map_or(0, |k| k.category() as i64)),
                // the host's reads' (read_compose.rs; on handles)
                WorldOp::ReadTechNode(arg0, arg1) => {
                    Some(h(player(arg0).and_then(|p| p.tech_tree()?.node(arg1 as i32 as i64)).map(|n| n.handle())))
                }
                WorldOp::NodeMakesUnit(arg0) => b(node_of(arg0).and_then(|n| n.data()).is_some_and(|d| d.mMakesUnit)),
                WorldOp::NodeResearched(arg0) => b(node_of(arg0).is_some_and(|n| n.researched())),
                WorldOp::NodeSetResearched(arg0, arg1) => {
                    let v = arg1 != 0;
                    b(node_of(arg0)?.update(|f| {
                        f.mIsResearched = v;
                        v
                    }))
                }
                WorldOp::ObjectHasAttributeCheck(arg0) => Some(object(arg0).map_or(0, |o| o.mHasAttributeCheck as i64)),
                WorldOp::ReadUnit(arg0) => Some(look.unit(arg0) as i64),
                WorldOp::UnitType(arg0) => Some(by(arg0 as u64).and_then(|u| u.class()).map_or(0, unit_type)),
                WorldOp::ReadTriggerFired(arg0) => b(trigger(arg0).is_some_and(|r| r.mHasFired)),
                WorldOp::ReadTriggerOn(arg0) => b(trigger(arg0).is_some_and(|r| r.mIsOn)),
                WorldOp::ConditionType(arg0) => Some(condition(arg0).map_or(0, |r| r.mType as i64)),
                WorldOp::ConditionPlayer(arg0) => Some(condition(arg0).map_or(0, |r| r.mPlayer as i64)),
                WorldOp::ConditionAttribute(arg0) => Some(condition(arg0).map_or(0, |r| r.mAttribute as i64)),
                // the object reads' (object_reads.rs; units by 32-bit id or handle)
                WorldOp::ObjectUnit(arg0) => Some(look.unit(arg0 as i32 as u32 as i64) as i64),
                WorldOp::UnitHitPoints(arg0) => Some(by(arg0 as u64).map_or(0, |u| u.hit_points())),
                WorldOp::UnitIsTree(arg0) => b(by(arg0 as u64).and_then(|u| u.class()).is_some_and(|k| k.tree())),
                WorldOp::ObjectUnitComplex(arg0) => b(by(arg0 as u64).is_some_and(|u| u.complex_unit_handle() != 0)),
                WorldOp::UnitCarried(arg0) => {
                    b(by(arg0 as u64).and_then(|u| u.complex_unit()).is_some_and(|c| c.previous_part_handle() != 0))
                }
                WorldOp::PlayerSlot(arg0) => Some(h(player(arg0).map(|p| p.handle()))),
                WorldOp::ViewedUnit(arg0, arg1) => {
                    b(player_of(arg0).is_some_and(|p| p.viewed_unit_handle() == arg1 as u64))
                }
                WorldOp::FirstPlayerUnit(arg0) => {
                    Some(h(player_of(arg0).and_then(|p| p.first_unit()).map(|u| u.handle())))
                }
                WorldOp::ObjectNextUnit(arg0) => Some(h(by(arg0 as u64).and_then(|u| u.next()).map(|u| u.handle()))),
                WorldOp::Cursor => Some(ctx_host.cursor as i64),
                WorldOp::SetCursor(arg0) => {
                    ctx_host.cursor = core::ptr::with_exposed_provenance_mut(arg0 as usize);
                    Some(0)
                }
                WorldOp::ChainUnit(arg0) => Some(
                    by(arg0 as u64)
                        .map_or(-1, |u| u.id() as i64 | ((u.class().map_or(0, |k| k.unit_type()) as u32 as i64) << 32)),
                ),
                WorldOp::Tile(arg0, arg1) => Some(h(tile(arg0, arg1).map(|k| k.handle()))),
                WorldOp::TileTerrain(arg0) => Some(tile_of(arg0).map_or(0, |k| k.terrain_type())),
                WorldOp::UnitVariable(arg0) => {
                    Some(context_complex().and_then(|c| c.unit_variables().get(arg0 as usize).copied()).unwrap_or(0))
                }
                WorldOp::UnitScale => Some(context_complex().map_or(0, |c| bits(c.model_scale()))),
                _ => None,
            }
        }
    })
}

/// The answer to the host's read `op` (`ScenarioRead`; the conditions', objects' and placements' reads that
/// the C++ host answered from the world: EEScenarioHost.cpp's and EESMObject.cpp's cases), or None for the C++
/// host's. `unit` is `gWorld.GetUnit(id)`'s handle, `object` the scenario object `GetScenarioObject(i)`'s record.
pub fn read(
    op: ScenarioRead,
    unit: &mut dyn FnMut(i64) -> u64,
    object: &dyn Fn(i32) -> Option<EeScenarioObjectFields>,
) -> Option<i64> {
    read_from(None, op, unit, object)
}

fn read_from(
    view: Option<WorldView<'_>>,
    op: ScenarioRead,
    unit: &mut dyn FnMut(i64) -> u64,
    object: &dyn Fn(i32) -> Option<EeScenarioObjectFields>,
) -> Option<i64> {
    use crate::app::unit_sets::{contains_in, count_in, set_handle_in};
    match op {
        ScenarioRead::CategoryInSet(category, set) => {
            return Some(read_world(|w| contains_in(w, set as u32 as usize, category as u32) as i64))
        }
        ScenarioRead::UnitSetCount => return Some(read_world(|w| count_in(w) as i64)),
        ScenarioRead::UnitSetHas(set, category) => {
            return Some(read_world(|w| {
                let index = set as u32 as usize;
                if set_handle_in(w, index) == 0 {
                    -1
                } else {
                    contains_in(w, index, category as u32) as i64
                }
            }))
        }
        _ => {}
    }
    with_read(|t| {
        let Some(w) = view.or_else(|| WorldView::global(t)) else {
            // These queries historically returned zero when no game world was registered.
            return match op {
                ScenarioRead::Epoch(_) | ScenarioRead::World | ScenarioRead::PlayerHuman(_) => Some(0),
                _ => None,
            };
        };
        let pack = |x: i64, y: i64| crate::scenario::world_route::ee_scenario_pack_xy(x as i32, y as i32);
        // the world's player slot a (none outside the array, as no original index reached)
        let slot = |a: i32| if a < 0 { None } else { w.player(a as usize) };
        let at = |b: i32, len: usize| (b >= 0 && (b as usize) < len).then_some(b as usize);

        let fl = |v: bool| Some(v as i64);
        match op {
            ScenarioRead::World => return Some(w.handle() as i64),
            ScenarioRead::TimeOfDay => return Some(bits(w.fields().get().mTimeOfDay)),
            ScenarioRead::WorldPopulationLimit => return Some(w.player_population_limit()),
            ScenarioRead::NumPlayers => return Some(w.num_players() as i64),
            ScenarioRead::PlayerExists(a) => return fl(slot(a).is_some()),
            ScenarioRead::PlayerHuman(a) => {
                return fl(slot(a).is_some_and(|p| !p.player().objects.mHumanPlayer.is_null()))
            }
            ScenarioRead::Enemy(a, b) => return Some(slot(a)?.enemy(at(b, 17)?) as i64),
            ScenarioRead::Resource(a, b) => return Some(slot(a)?.player().saved.mResourceCaps[at(b, 7)?] as i64),
            ScenarioRead::Statistic(a, b) => {
                return Some(slot(a).map_or(0, |p| p.player().stats_store.last(b as u32 as usize) as i64))
            }
            ScenarioRead::UnitCount(a) => return Some(slot(a)?.player().rts.mUnitCount as i64),
            ScenarioRead::Variable(a, b) => return Some(slot(a)?.player().saved.mScenarioVariables[at(b, 10)?] as i64),
            ScenarioRead::Tribute(a, b) => return Some(slot(a)?.player().saved.mTributes[at(b, 10)?] as i64),
            ScenarioRead::MiningLimit(a) => return Some(slot(a)?.player().fields.mMiningLimit as i64),
            ScenarioRead::ShareBonus(a) => return Some(slot(a)?.player().fields.mShareBonus as i64),
            ScenarioRead::PlayerId(a) => return Some(slot(a)?.player().rts.mPlayerID as i64),
            ScenarioRead::PlayerComputer(a) => return fl(slot(a).is_some_and(|p| p.has_computer_player())),
            ScenarioRead::ComputerDifficulty(a) => {
                return Some(
                    slot(a).and_then(|p| p.player().computer.as_deref()).map_or(-1, |cp| cp.fields.mDifficulty as i64),
                );
            }
            ScenarioRead::EpochCount => return Some(epoch_count()),
            ScenarioRead::Epoch(a) => {
                return Some(slot(a).and_then(|p| p.tech_tree()).map_or(0, |k| k.current_epoch()))
            }
            ScenarioRead::TownCount(a) => return Some(slot(a).map_or(0, |p| p.towns_len() as i64)),
            ScenarioRead::ObjectExists(a) => return fl(object(a).is_some()),
            ScenarioRead::ObjectSelectOnMap(a) => return fl(object(a).is_some_and(|o| o.mIsSelectOnMap)),
            ScenarioRead::ObjectSelectedByCheck(a) => return Some(object(a).map_or(0, |o| o.mSelectedByCheck as i64)),
            ScenarioRead::MapSize => {
                let r = &w.map()?.as_map().rts;
                return Some(pack(r.mL195610 as i64, r.mL195614 as i64));
            }
            ScenarioRead::ClassTileSize(a) => {
                return Some(if a < 0 { None } else { ClassView::by_index(t, a as usize) }.map_or(0, |k| k.tile_size()))
            }
            ScenarioRead::MapTileExists(a, b) => {
                return fl(w.map().and_then(|m| m.tile(a as u32 as i64, b as u32 as i64)).is_some())
            }
            _ => {}
        }
        // the reads of the unit of 32-bit id a

        let of_unit = |world: &crate::World, handle: u64| -> Option<i64> {
            let u = UnitView::from_world_handle(world, handle)?;
            Some(match op {
                ScenarioRead::UnitClassType(_) => u.class_in(world)?.unit_type() as i64,
                ScenarioRead::UnitPlayer(_) => u.player_in(world)?.id() as i64,
                ScenarioRead::UnitCommand(_) => u.complex_unit_in(world)?.command_type() as i64,
                ScenarioRead::UnitTileOf(_) => pack(u.tile_xy().0, u.tile_xy().1),
                ScenarioRead::UnitLineOfSight(_) => {
                    let c = u.complex_unit_in(world)?;
                    bits(c.stats()?.upgrade().fields.mLineOfSight + c.sight())
                }
                ScenarioRead::UnitRange(_) => bits(u.stats()?.range()),
                ScenarioRead::UnitTileSize(_) => u.class_in(world)?.tile_size(),
                _ => return None,
            })
        };
        match op {
            ScenarioRead::UnitClassType(a)
            | ScenarioRead::UnitPlayer(a)
            | ScenarioRead::UnitCommand(a)
            | ScenarioRead::UnitTileOf(a)
            | ScenarioRead::UnitLineOfSight(a)
            | ScenarioRead::UnitRange(a)
            | ScenarioRead::UnitTileSize(a) => {
                // Unit lookup may call the host and borrow World itself.
                let handle = unit(a as u32 as i64);
                Some(read_world(|world| of_unit(world, handle)).unwrap_or(0))
            }
            _ => None,
        }
    })
}

/// Round inputs are read afresh after any call that may change the world.
#[derive(Default)]
pub(super) struct RoundState {
    pub speed: f32,
    pub players: u32,
    pub cinematic: bool,
}
impl From<WorldView<'_>> for RoundState {
    fn from(w: WorldView<'_>) -> Self {
        Self { speed: w.game_speed(), players: w.num_players() as u32, cinematic: w.in_cinematic() }
    }
}
pub(super) fn round_state() -> RoundState {
    with_read(|t| WorldView::global(t).map(RoundState::from).unwrap_or_default())
}
pub fn in_cinematic() -> bool {
    round_state().cinematic
}

#[cfg(not(test))]
#[derive(Default)]
pub(super) struct CaptureContext {
    pub manager: u64,
    pub cinematic: bool,
    pub players: usize,
}
#[cfg(not(test))]
pub(super) fn capture_context() -> CaptureContext {
    with_read(|t| {
        let Some(w) = WorldView::global(t) else { return CaptureContext::default() };
        CaptureContext {
            manager: w.fields().get().mScenarioManager as u64,
            cinematic: w.in_cinematic(),
            players: w.num_players() as usize,
        }
    })
}

#[cfg(not(test))]
pub(super) fn capture_clock() -> crate::scenario::sm_capture::CaptureClock {
    use crate::scenario::sm_capture::CaptureClock;
    let Some((mut state, environment)) = with_read(|t| {
        let w = WorldView::global(t)?;
        let fields = w.fields().get();
        Some((
            CaptureClock {
                time: fields.mTimeOfDay,
                speed: w.game_speed(),
                running: w.physics().is_some_and(|r| rec(r, |f| f.mTimeOfDayRuns)),
                cinematic: w.in_cinematic(),
                ..Default::default()
            },
            fields.mEnvironmentManager as u64,
        ))
    }) else {
        return CaptureClock::default();
    };
    state.weather = environment != 0 && environment_enabled(environment).unwrap_or(false);
    state.keys = camera(EE_SCENARIO_CAMERA_KEYS, 0).unwrap_or_default() as u32;
    state.path = camera(EE_SCENARIO_CAMERA_PATH_INDEX, 0).unwrap_or_default() as u32;
    state
}

#[derive(Default)]
pub(super) struct CapturePlayer {
    pub result: u32,
    pub sees_all: bool,
    pub observer: bool,
    pub enemies: Vec<i32>,
    pub patrols: u32,
    pub available: u32,
    pub maximum: u32,
    pub favorites: Option<[u32; 3]>,
    pub difficulty: i32,
    pub resources: [i32; 7],
    pub share: i32,
    pub variables: [u32; 10],
    pub tributes: [u32; 10],
    pub mining: i32,
}
pub(super) fn capture_player(player: u64, players: usize) -> CapturePlayer {
    with_read(|t| {
        let Some(p) = PlayerView::of(t, player) else {
            return CapturePlayer { difficulty: -1, enemies: vec![0; players], ..Default::default() };
        };
        let d = p.player();
        let cp = p.computer_player_handle();
        let (favorites, difficulty) = if cp == 0 {
            (None, -1)
        } else {
            PlayerView::of(t, cp).and_then(|c| c.player().computer.as_deref()).map_or((Some([0; 3]), 0), |c| {
                let f = &c.fields;
                (
                    Some([f.mFavoriteLandType as u32, f.mFavoriteSeaType as u32, f.mFavoriteAirType as u32]),
                    f.mDifficulty as i32,
                )
            })
        };
        CapturePlayer {
            result: d.saved.mGameResult as u32,
            sees_all: p.sees_all(),
            observer: p.observer(),
            enemies: (0..players).map(|i| p.enemy(i) as i32).collect(),
            patrols: p.list(crate::units::player_lists::PlayerList::Patrols).len() as u32,
            available: d.civilization.mAvailablePoints as u32,
            maximum: d.civilization.mMaxPoints as u32,
            favorites,
            difficulty,
            resources: d.saved.mResourceCaps,
            share: d.fields.mShareBonus as i32,
            variables: d.saved.mScenarioVariables,
            tributes: d.saved.mTributes,
            mining: d.fields.mMiningLimit as i32,
        }
    })
}

pub(super) fn capture_next_unit(unit: u64) -> u64 {
    read_unit(unit, |u| u.tile_node.map_or(0, |node| node.next as u64)).unwrap_or(0)
}

pub(super) struct CaptureComplex {
    pub handle: u64,
    pub command: u32,
    pub goal: u64,
    pub queues: Vec<Vec<u64>>,
    pub flags: u32,
    pub behavior: u64,
    pub container: i32,
    pub flight: u32,
    pub ammunition: u32,
    pub cargo: u32,
    pub garrison: u32,
    pub scale: f32,
    pub reload: i32,
    pub power: i32,
    pub rotting: i32,
    pub built: bool,
    pub paused: bool,
    pub variables: Vec<i32>,
}

#[derive(Default)]
pub(super) struct CaptureUnit {
    pub player: i32,
    pub hp: i32,
    pub x: i32,
    pub y: i32,
    pub amount: i32,
    pub resource: i32,
    pub tile: bool,
    pub complex: Option<CaptureComplex>,
}

fn capture_queues(u: &crate::world::unit::Unit) -> Vec<Vec<u64>> {
    (0..u.goal_queues().len())
        .map(|index| u.owned_goal_queue(index).map_or_else(Vec::new, |q| q.goals.clone()))
        .collect()
}

/// Copy the queues while the unit is borrowed. Goal lookups and checksums can reenter the world.
pub(super) fn capture_unit(unit: u64) -> CaptureUnit {
    read_world(|w| {
        let Some(u) = UnitView::from_world_handle(w, unit) else {
            return CaptureUnit { player: -1, ..Default::default() };
        };
        let complex = u.unit_fields().mComplexUnit.and_then(|id| {
            let c = UnitView::from_world_id(w, id).filter(UnitView::is_complex)?;
            let data = w.units().get(id)?;
            let f = c.complex_fields();
            let flags = [f.mIsDisabled, f.mIsCommandable, f.mIsDeletable, f.mIsLocked, f.mIsDetachedFromAI]
                .into_iter()
                .enumerate()
                .fold(0, |bits, (i, value)| bits | ((value as u32) << i));
            Some(CaptureComplex {
                handle: c.handle(),
                command: c.command_type() as u32,
                goal: c.goal_handle() as u64,
                queues: capture_queues(data),
                flags,
                behavior: c.behavior_handle() as u64,
                container: c
                    .container_id()
                    .and_then(|id| UnitView::from_world_id(w, id))
                    .map_or(-1, |unit| unit.id() as i32),
                flight: f.mFlightTime as u32,
                ammunition: f.mAmmunition as u32,
                cargo: c.cargo_len() as u32,
                garrison: f.mGarrisonCount as u32,
                scale: data.physical_model.scale,
                reload: f.mReloadTimer as i32,
                power: f.mPower as i32,
                rotting: f.mRottingAwayTime as i32,
                built: f.mIsBuilt,
                paused: f.mIsAnimationPaused,
                variables: f.mUnitVariables.clone(),
            })
        });
        let (x, y) = u.tile_xy();
        CaptureUnit {
            player: u.player_in(w).map_or(-1, |p| p.id() as i32),
            hp: u.hit_points() as i32,
            x: x as i32,
            y: y as i32,
            amount: u.resource_amount() as i32,
            resource: u.resource_type() as i32,
            tile: u.has_tile_node(),
            complex,
        }
    })
}

pub(super) fn capture_goal_kind(goal: u64) -> i32 {
    if goal == 0 {
        -1
    } else {
        crate::units::goal_obj::goal_kind_at(goal as usize) as i32
    }
}

// ---- the camera's statements (`EECameraControl`'s: gamecpp camera_io.rs, which registers them at start-up)
/// `ResetPath()`.
pub const EE_SCENARIO_CAMERA_RESET_PATH: u32 = 0;
/// `ClearUnitA()`.
pub const EE_SCENARIO_CAMERA_CLEAR_A: u32 = 1;
/// `ClearUnitB()`.
pub const EE_SCENARIO_CAMERA_CLEAR_B: u32 = 2;
/// `mTurnYaw = 0.0f`.
pub const EE_SCENARIO_CAMERA_TURN_RESET: u32 = 3;
/// `SetMode(a)`.
pub const EE_SCENARIO_CAMERA_SET_MODE: u32 = 4;
/// `SetChanged()`.
pub const EE_SCENARIO_CAMERA_SET_CHANGED: u32 = 5;
/// `Update(0.0f)`.
pub const EE_SCENARIO_CAMERA_UPDATE: u32 = 6;
/// `mMode`.
pub const EE_SCENARIO_CAMERA_MODE: u32 = 7;
/// `GetZoom()` (`mZoom`), its bits.
pub const EE_SCENARIO_CAMERA_ZOOM: u32 = 8;
/// `SetZoom(a's float)`.
pub const EE_SCENARIO_CAMERA_SET_ZOOM: u32 = 9;
/// `mKeys.size()`.
pub const EE_SCENARIO_CAMERA_KEYS: u32 = 10;
/// `mPathIndex`.
pub const EE_SCENARIO_CAMERA_PATH_INDEX: u32 = 11;

/// Cinematic key operations borrow the actual source or destination field for one call.
pub enum ScenarioCameraCommand<'a> {
    Scalar(u32, i64),
    SetOffset(&'a ee_base::math::types::Ge3DPoint),
    SetLocation(&'a ee_base::math::types::Ge3DPoint),
    SetViewTurn(&'a ee_base::math::types::GeTransformation),
    SetOffsetTurn(&'a ee_base::math::types::GeTransformation),
    GetOffset(&'a mut ee_base::math::types::Ge3DPoint),
    GetLocation(&'a mut ee_base::math::types::Ge3DPoint),
    GetViewTurn(&'a mut ee_base::math::types::GeTransformation),
    GetOffsetTurn(&'a mut ee_base::math::types::GeTransformation),
}

fn save_key(key: &mut crate::scenario::store::ScenarioCameraKey, mut call: impl FnMut(ScenarioCameraCommand<'_>)) {
    use ScenarioCameraCommand::*;
    call(GetOffset(&mut key.offset));
    call(GetLocation(&mut key.focus));
    call(GetViewTurn(&mut key.view_turn));
    call(GetOffsetTurn(&mut key.offset_turn));
}
fn restore_key(key: &crate::scenario::store::ScenarioCameraKey, mut call: impl FnMut(ScenarioCameraCommand<'_>)) {
    use ScenarioCameraCommand::*;
    call(SetOffset(&key.offset));
    call(SetLocation(&key.focus));
    call(SetViewTurn(&key.view_turn));
    call(SetOffsetTurn(&key.offset_turn));
}

#[cfg(not(test))]
pub(super) fn camera_zoom() -> f32 {
    f32::from_bits(camera(EE_SCENARIO_CAMERA_ZOOM, 0).unwrap_or_default() as u32)
}
#[cfg(not(test))]
pub(super) fn save_camera(mid: crate::ids::ScenarioManagerId) {
    use crate::scenario::store::{with_manager, with_manager_mut};
    let mut key = with_manager(mid, |m| m.camera_key).expect("live manager");
    save_key(&mut key, |cmd| {
        camera_command(cmd);
    });
    with_manager_mut(mid, |m| m.camera_key = key);
    let mode = camera(EE_SCENARIO_CAMERA_MODE, 0).unwrap_or_default() as i32;
    with_manager_mut(mid, |m| m.fields.mSavedCameraMode = mode);
    let zoom = camera_zoom();
    with_manager_mut(mid, |m| m.fields.mSavedZoom = zoom);
    reset_camera();
}
#[cfg(not(test))]
fn reset_camera() {
    camera(EE_SCENARIO_CAMERA_RESET_PATH, 0);
    camera(EE_SCENARIO_CAMERA_CLEAR_B, 0);
    camera(EE_SCENARIO_CAMERA_CLEAR_A, 0);
}
#[cfg(not(test))]
pub(super) fn restore_camera(mid: crate::ids::ScenarioManagerId) {
    use crate::scenario::store::with_manager;
    reset_camera();
    camera(EE_SCENARIO_CAMERA_TURN_RESET, 0);
    let mode = with_manager(mid, |m| m.fields.mSavedCameraMode).expect("live manager");
    camera(EE_SCENARIO_CAMERA_SET_MODE, i64::from(mode));
    let zoom = with_manager(mid, |m| m.fields.mSavedZoom).expect("live manager");
    camera(EE_SCENARIO_CAMERA_SET_ZOOM, i64::from(zoom.to_bits()));
    let key = with_manager(mid, |m| m.camera_key).expect("live manager");
    restore_key(&key, |cmd| {
        camera_command(cmd);
    });
    camera(EE_SCENARIO_CAMERA_SET_CHANGED, 0);
    camera(EE_SCENARIO_CAMERA_UPDATE, 0);
}
#[cfg(not(test))]
pub(super) fn clear_dialog_camera() {
    camera(EE_SCENARIO_CAMERA_CLEAR_A, 0);
    camera(EE_SCENARIO_CAMERA_CLEAR_B, 0);
    camera(EE_SCENARIO_CAMERA_SET_MODE, 0);
}
pub type EeScenarioCameraFn = fn(ScenarioCameraCommand<'_>) -> i64;
static CAMERA: std::sync::OnceLock<EeScenarioCameraFn> = std::sync::OnceLock::new();

/// ee_game's camera (its first registration stands: one world, one camera).
pub fn register_camera(f: EeScenarioCameraFn) {
    let _ = CAMERA.set(f);
}

/// The camera's statement `op` (None before ee_game registered the camera).
fn camera(op: u32, a: i64) -> Option<i64> {
    camera_command(ScenarioCameraCommand::Scalar(op, a))
}

pub(crate) fn camera_command(command: ScenarioCameraCommand<'_>) -> Option<i64> {
    CAMERA.get().map(|f| f(command))
}

/// Whether the weather manager `manager` is enabled (`static_cast<EeEnvironmentFields*>(manager)->mIsEnabled`).
pub type EeScenarioEnvironmentFn = fn(manager: u64) -> bool;
static ENVIRONMENT: std::sync::OnceLock<EeScenarioEnvironmentFn> = std::sync::OnceLock::new();

/// ee_game's weather-enabled query (its first registration stands).
pub fn register_environment(f: EeScenarioEnvironmentFn) {
    let _ = ENVIRONMENT.set(f);
}

/// Whether weather is enabled on `manager` (`None` before `ee_game` registered the query).
#[cfg(not(test))]
fn environment_enabled(manager: u64) -> Option<bool> {
    ENVIRONMENT.get().map(|f| f(manager))
}

fn effect_camera_op(op: WorldOp) -> Option<(u32, i64)> {
    Some(match op {
        WorldOp::CameraReset => (EE_SCENARIO_CAMERA_RESET_PATH, 0),
        WorldOp::CameraTurnReset => (EE_SCENARIO_CAMERA_TURN_RESET, 0),
        WorldOp::CameraMode => (EE_SCENARIO_CAMERA_SET_MODE, 3),
        WorldOp::CameraSetZoom(a) => (EE_SCENARIO_CAMERA_SET_ZOOM, a),
        _ => return None,
    })
}

#[cfg(not(test))]
pub(super) fn set_in_cinematic(enabled: bool) {
    with_read(|t| {
        if let Some(w) = WorldView::global(t) {
            put_rec(w.fields(), |f| f.mInCinematic = enabled);
        }
    });
}
#[cfg(not(test))]
pub(super) fn human_playing(index: u32) -> bool {
    player_handle(i64::from(index))
        .and_then(|p| crate::units::player::with_player(p, |player| player.is_human() && !player.rts.mObserverMode))
        .unwrap_or(false)
}
#[cfg(not(test))]
pub(super) fn copy_selection(index: u32) {
    let groups = player_handle(i64::from(index)).and_then(|p| {
        crate::units::player::with_player(p, |player| {
            let o = &player.objects;
            (o.mSelectedGroup, o.mActiveGroup)
        })
    });
    if let Some((selected, active)) = groups {
        crate::units::group_obj::copy_selection(
            &mut crate::units::group_host::GameGroups,
            selected.cast(),
            active.cast(),
        );
    }
}
#[cfg(test)]
#[path = "world_views_tests.rs"]
mod tests;
