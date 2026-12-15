//! Scenario queries and edits over world views. The effect host reads typed
//! positions and classes directly.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::host::ScenarioRead;

use crate::game_ids::EETerrainType::{kTerrainDeepWater, kTerrainShallowWater};
use crate::scenario::effect::*;
use crate::scenario::fields::EeScenarioObjectFields;

use crate::scenario::unit_change::*;
use crate::unit_ids::EEUnitActionID::kActionGatherResource;
use crate::unit_ids::EEUnitMovementFlag::{kMovementAir, kMovementSea};
use crate::world::view::{ClassView, PlayerView, UnitView, WorldRead, WorldView};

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

/// Return only the handle, so callers can release the view before recording statistics.
pub(super) fn player_handle(index: i64) -> Option<u64> {
    with_read(|t| WorldView::global(t)?.player(usize::try_from(index).ok()?).map(|p| p.handle()))
}

/// Resolve the published slot first, then validate its handle in this world's player arena.
#[cfg(not(test))]
fn published_player_in(world: &crate::World, index: i64) -> Option<u64> {
    Some(WorldView::from_world(world)?.player(usize::try_from(index).ok()?)?.handle())
}

#[cfg(not(test))]
pub(super) fn update_player(index: i64, update: impl FnOnce(&mut crate::world::Player)) {
    write_world(|world| {
        let id = published_player_in(world, index).and_then(|handle| world.player_id_of_addr(handle as usize));
        if let Some(player) = id.and_then(|id| world.player_mut(id)) {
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

/// Write a view's `Record` in place on the simulation thread, returning the written value.
#[cfg(not(test))]
pub(super) fn put_rec<T, V: Copy>(record: crate::world::view::Record<'_, T>, f: impl FnOnce(&mut T) -> V) -> V {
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

pub(super) fn unit_transform(handle: u64) -> Option<ee_base::math::types::GeTransformation> {
    with_read(|t| {
        Some(ee_base::math::types::GeTransformation { m: UnitView::of(t, handle)?.complex_unit()?.transform() })
    })
}

#[cfg(not(test))]
pub(super) fn cruise_altitude(handle: u64) -> Option<f32> {
    with_read(|t| Some(UnitView::of(t, handle)?.class()?.unit_class().fields.mCruiseAltitude))
}

pub(super) fn graphic_kind(handle: usize) -> GraphicKind {
    let kind = crate::world::game_hooks::shared().graphic_effects.active_fields(handle as u64).map_or(0, |f| f.mKind);
    GraphicKind::from_id(kind)
}

pub(super) fn placement_point(x: i32, y: i32, height: f32, terrain: i32) -> ee_base::math::types::Ge3DPoint {
    let water = terrain == kTerrainDeepWater as i32 || terrain == kTerrainShallowWater as i32;
    ee_base::math::types::Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: if water { 0.0 } else { height } }
}

/// A flare follows a carried unit to its container. An absent tile suppresses it.
pub(super) fn flare_tile(handle: u64) -> Option<(i32, i32)> {
    with_read(|t| {
        let unit = UnitView::of(t, handle)?;
        let complex = unit.complex_unit()?;
        let target = if complex.container_id().is_some() { complex.container()? } else { unit };
        target.tile()?;
        let (x, y) = target.tile_xy();
        Some((x as i32, y as i32))
    })
}

#[cfg(not(test))]
pub(super) fn read_tile<R>(x: i32, y: i32, f: impl FnOnce(&crate::world::Tile) -> R) -> Option<R> {
    read_world(|w| w.map()?.tile(x.into(), y.into()).map(f))
}

/// `EEEpochCount()`.
fn epoch_count() -> i64 {
    crate::tech::tech_ids::ee_tech_epoch_count() as i64
}

/// `EEComplexUnit::GetMaxAngularVelocity()` of the complex unit `unit`.
#[cfg(not(test))]
pub(super) fn max_angular_velocity(unit: u64) -> f32 {
    crate::units::pm_flight::unit_rates(unit).angular.max
}
#[cfg(test)]
pub(super) fn max_angular_velocity(unit: u64) -> f32 {
    (unit & 1) as f32
}

/// `(mDomains & flag) != 0`.
fn domains(k: ClassView, flag: u8) -> bool {
    k.unit_class().fields.mDomains & flag != 0
}

/// Set Favorite Units checks movement and attack capabilities on the same class.
pub(super) fn can_favor(slot: crate::scenario::effect_types::Favorite, class: i32) -> bool {
    let Ok(index) = usize::try_from(class) else { return false };
    with_read(|t| ClassView::by_index(t, index).is_some_and(|k| favorite_eligible(slot, &k.unit_class().fields)))
}

fn favorite_eligible(
    slot: crate::scenario::effect_types::Favorite,
    fields: &crate::world::unit_class_fields::EeUnitsUnitClassFields,
) -> bool {
    use crate::scenario::effect_types::Favorite;
    const NOT_LAND: [u32; 22] = [0, 1, 2, 3, 4, 9, 10, 11, 12, 14, 17, 18, 19, 20, 21, 22, 24, 25, 31, 32, 33, 34];
    let moves = fields.mMaxVelocity > 0.;
    if fields.mIsProjectile || !moves {
        return false;
    }
    let air = fields.mDomains & kMovementAir as u8 != 0;
    let sea = fields.mDomains & kMovementSea as u8 != 0;
    match slot {
        Favorite::Air => air && !fields.mIsLandBuildingClass && fields.mAttack > 0,
        Favorite::Land => {
            !sea && !fields.mIsLandBuildingClass
                && !NOT_LAND.contains(&fields.mCategory)
                && (!air || crate::units::cls_dispatch::flies_over(fields.mCategory as usize, fields.mDomains))
        }
        Favorite::Sea => sea && fields.mAttack > 0,
    }
}

/// `gWorld.GetPlayerIndex(player)`: the last world slot below `mNumPlayers` holding it, -1 for none.
fn player_index(w: &WorldView, player: u64) -> i32 {
    let mut result = -1;
    for i in 0..w.num_players() as usize {
        if w.player(i).map_or(0, |p| p.handle()) == player {
            result = i as i32;
        }
    }
    result
}

#[cfg(not(test))]
pub(super) fn effect_unit(id: u32) -> Option<EffectUnit> {
    read_world(|world| {
        let handle = crate::units::uu_cases::world_unit_in(world, id);
        let view = WorldView::from_world(world)?;
        effect_unit_in(world, &view, handle)
    })
}

fn effect_unit_in(world: &crate::World, view: &WorldView, handle: u64) -> Option<EffectUnit> {
    let u = UnitView::from_world_handle(world, handle)?;
    let complex = u.complex_unit_in(world);
    let class = u.class_in(world);
    let player = u.player_in(world);
    let container = complex.and_then(|c| UnitView::from_world_id(world, c.container_id()?));
    let (x, y) = u.tile_xy();
    Some(EffectUnit {
        id: u.id(),
        complex_handle: complex.map_or(0, |c| c.handle()),
        hit_points: u.unit_fields().mHitPoints,
        damaged: u.stats().is_some_and(|s| u.hit_points() < s.max_hit_points()),
        tile: (x as i32, y as i32),
        on_tile: u.tile_in(world).is_some(),
        player: player.map_or(-1, |p| p.id() as i32),
        player_index: player_index(view, player.map_or(0, |p| p.handle())),
        unit_type: class.map_or(0, |k| k.unit_type() as i32),
        category: class.map_or(0, |k| k.category() as u32),
        command: complex.map_or(0, |c| c.command_type()),
        disabled: complex.is_some_and(|c| c.complex_fields().mIsDisabled),
        commandable: complex.is_some_and(|c| c.complex_fields().mIsCommandable),
        deletable: class.is_some_and(|k| k.unit_class().fields.mIsDeletable),
        wall: class.is_some_and(|k| k.wall()),
        has_goal: complex.is_some_and(|c| c.goal_handle() != 0),
        tree: class.is_some_and(|k| k.tree()),
        // Plain units historically answered 0 for a missing complex record.
        container: if complex.is_none() { Some(0) } else { container.map(|c| c.id()) },
        container_type: container.and_then(|c| c.class_in(world)).map_or(0, |k| k.unit_type() as i32),
        air: class.is_some_and(|k| domains(k, kMovementAir as u8)),
        land_building: class.is_some_and(|k| k.land_building()),
        transport: class.is_some_and(|k| k.unit_class().fields.is_transport()),
        drop_site: class.is_some_and(|k| k.unit_class().fields.is_drop_site()),
        garrison: class.map_or(0, |k| k.unit_class().fields.mGarrisonCapacity),
        cargo: complex.map_or(0, |c| c.cargo_len()),
    })
}

/// Read one unit and its linked records under a single world borrow. The part
/// owns resource amounts, while its complex owner owns the runtime counters.
pub(super) fn change_state(world: &crate::World, handle: u64) -> Option<ChangeState> {
    let u = UnitView::from_world_handle(world, handle)?;
    let c = u.complex_unit_in(world);
    let k = u.class_in(world).map(|k| &k.unit_class().fields);
    let s = u.stats().map(|s| &s.upgrade().fields);
    Some(ChangeState {
        complex: c.is_some(),
        hp: u.hit_points() as i32,
        max_hp: u.stats().map_or(0, |s| s.max_hit_points() as i32),
        resource: u.class_in(world).is_some_and(|c| c.category() == 1),
        carry: s.map_or(0, |v| v.mCarryAmount as i32),
        amount: u.resource_amount() as i32,
        gathering: c.is_some_and(|u| u.command_type() == kActionGatherResource as u32),
        resource_type: c.map_or(0, |u| u.resource_type() as u32),
        max_flight: s.map_or(0, |v| v.mFlightTime as i32),
        flight: c.map_or(0, |u| u.complex_fields().mFlightTime as i32),
        capacity: k.map_or(0, |k| k.mGarrisonCapacity as i32),
        garrison: c.map_or(0, |u| u.complex_fields().mGarrisonCount as i32),
        max_ammo: k.map_or(0, |k| k.mAmmunition as u32),
        ammo: c.map_or(0, |u| u.complex_fields().mAmmunition as u32),
        class_scale: k.map_or(0., |k| k.mScale),
        scale: c.map_or(0., |u| u.model_scale()),
        reload: (s.map_or(0, |v| v.mReloadTime as i32), c.map_or(0, |u| u.complex_fields().mReloadTimer as i32)),
        power: (s.map_or(0, |v| v.mPower as i32), c.map_or(0, |u| u.complex_fields().mPower as i32)),
        rotting: (k.map_or(0, |k| k.mRottingTime as i32), c.map_or(0, |u| u.complex_fields().mRottingAwayTime as i32)),
        variables: std::array::from_fn(|i| {
            c.and_then(|u| u.complex_fields().mUnitVariables.get(i).copied()).unwrap_or_default()
        }),
    })
}

/// Only the direct assignments from EEChangeUnit. Virtual actions stay with
/// the host, outside the mutable World borrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UnitEdit {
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
    pub(super) fn apply(self, world: &mut crate::World, handle: u64) -> Option<i64> {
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

/// Resolve the player's saved-id bucket and inspect the result under one
/// arena borrow. Never call game or virtual operations from the inspector.
#[cfg(not(test))]
pub(super) fn read_saved_unit<R: Default>(id: i32, inspect: impl FnOnce(&crate::World, u64) -> R) -> R {
    if !crate::world::game_hooks::is_installed() {
        return R::default();
    }
    read_world(|world| inspect(world, crate::units::uu_cases::world_unit_in(world, id as u32)))
}

pub(super) fn object_unit(world: &crate::World, handle: u64) -> Option<crate::scenario::host::ObjectUnit> {
    use crate::scenario::host::ObjectUnit;
    let u = UnitView::from_world_handle(world, handle)?;
    let alive = u.hit_points() as i32 > 0;
    let tree = u.class_in(world).is_some_and(|k| k.tree());
    let complex = u.complex_unit_in(world);
    Some(ObjectUnit {
        alive,
        tree,
        complex: complex.is_some(),
        part: complex
            .and_then(|c| c.previous_part_id())
            .and_then(|id| world.units().handle_of(id))
            .is_some_and(|handle| handle != 0),
    })
}

pub(super) fn advance_player_cursor(
    world: &crate::World,
    ctx: &mut crate::scenario::entry::EeScenarioHostContext,
    unit: Option<UnitView<'_>>,
) -> Option<(u32, u32)> {
    ctx.cursor = core::ptr::with_exposed_provenance_mut(unit.map_or(0, |u| u.handle() as usize));
    unit.map(|u| (u.id(), u.class_in(world).map_or(0, |k| k.unit_type() as u32)))
}

pub(super) fn map_size(map: crate::world::MapView<'_>) -> (i32, i32) {
    let r = &map.as_map().rts;
    (r.mL195610 as i32, r.mL195614 as i32)
}

pub(super) fn unit_tile(handle: u64) -> (i32, i32) {
    read_unit(handle, |u| (u.rts.mTileX as i32, u.rts.mTileY as i32)).unwrap_or_default()
}

pub(super) fn line_of_sight(world: &crate::World, handle: u64) -> f32 {
    let Some(c) = UnitView::from_world_handle(world, handle).and_then(|u| u.complex_unit_in(world)) else {
        return 0.;
    };
    c.stats().map_or(0., |s| s.upgrade().fields.mLineOfSight + c.sight())
}

pub(super) fn unit_range(world: &crate::World, handle: u64) -> f32 {
    UnitView::from_world_handle(world, handle).and_then(|u| u.stats()).map_or(0., |s| s.range())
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
        // the world's player slot a (none outside the array, as no original index reached)
        let slot = |a: i32| if a < 0 { None } else { w.player(a as usize) };
        let at = |b: i32, len: usize| (b >= 0 && (b as usize) < len).then_some(b as usize);

        let fl = |v: bool| Some(v as i64);
        match op {
            ScenarioRead::World => return Some(w.handle() as i64),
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
                ScenarioRead::UnitTileSize(_) => u.class_in(world)?.tile_size(),
                _ => return None,
            })
        };
        match op {
            ScenarioRead::UnitClassType(a)
            | ScenarioRead::UnitPlayer(a)
            | ScenarioRead::UnitCommand(a)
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
pub(super) struct ScenarioContext {
    pub manager: Option<crate::ids::ScenarioManagerId>,
    pub speed: f32,
    pub time_of_day: f32,
    pub cinematic: bool,
    pub players: usize,
}

impl From<WorldView<'_>> for ScenarioContext {
    fn from(w: WorldView<'_>) -> Self {
        let fields = w.fields().get();
        Self {
            manager: crate::ids::ScenarioManagerId::from_raw(fields.mScenarioManager as u64),
            speed: w.game_speed(),
            time_of_day: fields.mTimeOfDay,
            cinematic: w.in_cinematic(),
            players: w.num_players() as usize,
        }
    }
}

pub(super) fn scenario_context() -> ScenarioContext {
    with_read(|t| WorldView::global(t).map(ScenarioContext::from).unwrap_or_default())
}

pub fn in_cinematic() -> bool {
    scenario_context().cinematic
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
                running: w.physics().is_some_and(|r| r.get().mTimeOfDayRuns),
                cinematic: w.in_cinematic(),
                ..Default::default()
            },
            fields.mEnvironmentManager as u64,
        ))
    }) else {
        return CaptureClock::default();
    };
    state.weather = environment != 0 && environment_enabled(environment).unwrap_or(false);
    if let Some(camera) = CAMERA.get() {
        (state.keys, state.path) = (camera.path_progress)();
    }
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

/// Cinematic key operations borrow the actual source or destination field for one call.
pub enum ScenarioCameraCommand<'a> {
    ResetPath,
    ClearA,
    ClearB,
    TurnReset,
    SetMode(i32),
    SetChanged,
    Update,
    SetZoom(f32),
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
    CAMERA.get().map_or(0., |camera| (camera.zoom)())
}
#[cfg(not(test))]
pub(super) fn save_camera(mid: crate::ids::ScenarioManagerId) {
    use crate::scenario::store::{with_manager, with_manager_mut};
    let mut key = with_manager(mid, |m| m.camera_key).expect("live manager");
    save_key(&mut key, |cmd| {
        camera_command(cmd);
    });
    with_manager_mut(mid, |m| m.camera_key = key);
    let mode = CAMERA.get().map_or(0, |camera| (camera.mode)());
    with_manager_mut(mid, |m| m.fields.mSavedCameraMode = mode);
    let zoom = camera_zoom();
    with_manager_mut(mid, |m| m.fields.mSavedZoom = zoom);
    reset_camera();
}
#[cfg(not(test))]
fn reset_camera() {
    camera_command(ScenarioCameraCommand::ResetPath);
    camera_command(ScenarioCameraCommand::ClearB);
    camera_command(ScenarioCameraCommand::ClearA);
}
#[cfg(not(test))]
pub(super) fn restore_camera(mid: crate::ids::ScenarioManagerId) {
    use crate::scenario::store::with_manager;
    reset_camera();
    camera_command(ScenarioCameraCommand::TurnReset);
    let mode = with_manager(mid, |m| m.fields.mSavedCameraMode).expect("live manager");
    camera_command(ScenarioCameraCommand::SetMode(mode));
    let zoom = with_manager(mid, |m| m.fields.mSavedZoom).expect("live manager");
    camera_command(ScenarioCameraCommand::SetZoom(zoom));
    let key = with_manager(mid, |m| m.camera_key).expect("live manager");
    restore_key(&key, |cmd| {
        camera_command(cmd);
    });
    camera_command(ScenarioCameraCommand::SetChanged);
    camera_command(ScenarioCameraCommand::Update);
}
#[cfg(not(test))]
pub(super) fn clear_dialog_camera() {
    camera_command(ScenarioCameraCommand::ClearA);
    camera_command(ScenarioCameraCommand::ClearB);
    camera_command(ScenarioCameraCommand::SetMode(0));
}
pub struct ScenarioCamera {
    pub command: fn(ScenarioCameraCommand<'_>),
    pub mode: fn() -> i32,
    pub zoom: fn() -> f32,
    pub path_progress: fn() -> (u32, u32),
}

static CAMERA: std::sync::OnceLock<ScenarioCamera> = std::sync::OnceLock::new();

pub fn register_camera(camera: ScenarioCamera) {
    let _ = CAMERA.set(camera);
}

#[cfg(not(test))]
pub(crate) fn camera_command(command: ScenarioCameraCommand<'_>) -> Option<()> {
    CAMERA.get().map(|camera| (camera.command)(command))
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
    read_world(|world| {
        published_player_in(world, index.into())
            .and_then(|handle| world.player_by_handle(handle))
            .is_some_and(|player| player.is_human() && !player.rts.mObserverMode)
    })
}
#[cfg(not(test))]
pub(super) fn copy_selection(index: u32) {
    let groups = read_world(|world| {
        let handle = published_player_in(world, index.into())?;
        let o = &world.player_by_handle(handle)?.objects;
        Some((o.mSelectedGroup, o.mActiveGroup))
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
