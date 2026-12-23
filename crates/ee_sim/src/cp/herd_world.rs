//! Live area queries and herd actions. Unit reads return owned facts so goals,
//! formations and births can reenter the simulation after the borrow ends.

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// cbindgen:ignore
#[cfg_attr(test, allow(dead_code))]
mod k {
    pub(super) const MOVEMENT_SEA: u8 = 4;
    pub(super) const TYPE_FISHING_BOAT_STONE: u32 = ee_data::known::unit::S02_FISHING_BOAT_STONE as u32;
    pub(super) const TYPE_FISHING_BOAT_BRONZE: u32 = ee_data::known::unit::S04_FISHING_BOAT_BRONZE as u32;
    pub(super) const TYPE_FISHING_BOAT_MODERN: u32 = ee_data::known::unit::S11_FISHING_BOAT_MODERN as u32;
    pub(super) const CATEGORY_SUBMERGED_NAVAL: u32 = 0xa;
    pub(super) const CATEGORY_SEA_ANIMAL: u32 = 0x1b;
    pub(super) const ACTION_INITIAL_ATTACK_STATE: i64 = 2016;
    pub(super) const ACTION_PREPARE_TO_MOVE: i64 = 8000;
}
use crate::ids::{AreaRef, HerdHandle, PlayerHandle, StatsHandle, UnitClassHandle, UnitHandle};
use k::*;

/// What the herd's unit filter reads of a unit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FilterUnit {
    pub on_map: bool,
    pub domains: u8,
    pub unit_type: u32,
    pub category: u32,
    pub player_id: u32,
    pub hit_points: i32,
}

/// The filter of Chase/GetPrey (`EEHerdUnitFilter`): a living sea-going unit on the map, on `continent` (0: any),
/// either a fishing boat (`huntable`) or a non-gaia unit that is no submarine or sea animal, moving when `moving`
/// (more than one waypoint). `unit_continent` and `waypoints` are asked only where the original's `&&` asked them.
pub(crate) fn herd_filter(
    huntable: bool,
    moving: bool,
    continent: u16,
    u: &FilterUnit,
    unit_continent: impl FnOnce() -> u16,
    waypoints: impl FnOnce() -> i64,
) -> bool {
    if u.domains & MOVEMENT_SEA == 0 || !u.on_map {
        return false;
    }
    let kind = if huntable {
        u.unit_type >= TYPE_FISHING_BOAT_STONE
            && (u.unit_type <= TYPE_FISHING_BOAT_BRONZE || u.unit_type == TYPE_FISHING_BOAT_MODERN)
    } else {
        u.category != CATEGORY_SUBMERGED_NAVAL && u.category != CATEGORY_SEA_ANIMAL && u.player_id != 0
    };
    kind && (continent == 0 || unit_continent() == continent) && (!moving || waypoints() > 1) && u.hit_points > 0
}

use super::Selection;
use crate::astar::area_continent::Measurements;
use crate::units::player::PlayerMutation;
use crate::units::rec::order_terrain;

/// Saved herd IDs can resolve to shadowed units during reload. Missing IDs
/// keep their place, including when a prey list is read after releasing a target.
struct SavedMember(u32);

impl Selection for SavedMember {
    type Matched<'w> = &'w crate::world::Unit;
    fn select_in(self, w: &crate::World) -> Option<Self::Matched<'_>> {
        crate::units::ffi::resolve_unit_in(w, self.0)
    }
}

impl SavedMember {
    fn handle_in(self, world: &crate::World) -> Option<UnitHandle> {
        self.select_in(world).and_then(crate::world::Unit::key)
    }
}

impl From<&crate::world::Unit> for super::herd::Member {
    fn from(unit: &crate::world::Unit) -> Self {
        Self {
            handle: unit.key(),
            tile: super::herd::EeHerdPoint::new(unit.rts.mTileX, unit.rts.mTileY),
            hit_points: unit.unit.mHitPoints,
            herd: unit.complex.mHerd,
            growth: unit.complex.mGrowth,
            has_goal: unit.complex.mGoalState.is_some(),
            waypoints: unit.waypoints.as_deref().map_or(0, |path| path.len()),
        }
    }
}

struct HerdMembers<'a>(&'a [u32]);

impl Selection for HerdMembers<'_> {
    /// A member that is gone keeps its place.
    type Matched<'w> = Vec<Option<UnitHandle>>;

    fn select_in(self, w: &crate::World) -> Option<Self::Matched<'_>> {
        Some(self.0.iter().map(|&id| SavedMember(id).handle_in(w)).collect())
    }
}

/// Only the candidate handles and leader survive the release callback.
struct PreySearch {
    leader: Option<UnitHandle>,
    herds: Vec<HerdHandle>,
}

impl PreySearch {
    fn begin(
        world: &crate::World,
        hunter: Option<HerdHandle>,
        fields: &super::herd::EeHerdFields,
        data: &ee_data::tables::SimulationData,
    ) -> Self {
        let leader = SavedMember(fields.mLeader)
            .handle_in(world)
            .or_else(|| fields.mLists.units.first().and_then(|&id| SavedMember(id).handle_in(world)));
        let mut herds = Vec::new();
        if let Some(owner) =
            PlayerHandle::from_u64(fields.mPlayer).and_then(|p| super::Owner::Installed(p).select_in(world))
        {
            let p = crate::world::PlayerView::from_player(owner);
            for i in (0..p.herds_len()).rev() {
                let handle = HerdHandle::from_u64(p.herd_handle(i));
                if handle == hunter {
                    continue;
                }
                let handle = handle.expect("live herd fields");
                let herd = world.areas().herd_fields(handle).expect("live herd fields");
                if herd.mAnimalID != fields.mAnimalID
                    && herd.mAnimal != 0
                    && !data.animal_fields(herd.mAnimal).unwrap_or_default().mIsPredator
                    && herd.mContinent == fields.mContinent
                {
                    herds.push(handle);
                }
            }
        }
        Self { leader, herds }
    }
}

/// Select only after release_target, measuring the surviving candidates
/// and resolving the winner's roster from a single world generation.
struct NearestPrey<'a> {
    hunter: Option<HerdHandle>,
    herds: &'a [HerdHandle],
}

impl Selection for NearestPrey<'_> {
    type Matched<'w> = (Vec<Option<UnitHandle>>, Measurements);

    fn select_in(self, w: &crate::World) -> Option<Self::Matched<'_>> {
        let mut measurements = Measurements::default();
        let herd = super::herd::nearest_herd(self.herds, |h| measurements.hull_distance_squared(w, h, self.hunter));
        let prey = match herd {
            Some(herd) => {
                let ids = &w.areas().herd_fields(herd).expect("live herd fields").mLists.units;
                HerdMembers(ids).select_in(w)?
            }
            None => Vec::new(),
        };
        Some((prey, measurements))
    }
}

use super::herd::{EeHerdRect, GrazeTimers, ShipSearch, TargetQuery, Targets};

fn bounds_in(w: &crate::World, area: impl crate::astar::objects::AreaKey) -> EeHerdRect {
    let b =
        crate::astar::objects::area_ref_in(w.areas(), w.towns(), area).map(|a| a.area.hull_bounds).unwrap_or_default();
    EeHerdRect { mBottom: b.bottom as i32, mLeft: b.left as i32, mRight: b.right as i32, mTop: b.top as i32 }
}

fn continent(w: &crate::World, id: u16) -> Option<(i64, EeHerdRect)> {
    let r = order_terrain(w)?;
    let c = r.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize)?;
    let cat = w.areas().continent(c).map_or(0, |co| i64::from(co.rec.category));
    Some((cat, bounds_in(w, c)))
}

/// `EEGetUnitsInRectangle(rect, units, filter, false)` (not made unique) over the
/// map's unit regions, each region's units from its last.
fn units_in_rect(
    world: &crate::World,
    grid: crate::cp::place_world::Terrain<'_>,
    rect: EeHerdRect,
    continent: u16,
    search: ShipSearch,
) -> Vec<UnitHandle> {
    let huntable = search == ShipSearch::Hunt;
    let moving = search == ShipSearch::Chase;
    let EeHerdRect { mBottom: bottom, mLeft: left, mRight: right, mTop: top } = rect;
    let Some(cm) = order_terrain(world) else {
        return Vec::new();
    };
    let mut units = Vec::new();
    grid.visit_units((left, top, right, bottom), |w, v, x, y| {
        let c = v.class_in(w);
        let facts = FilterUnit {
            on_map: (x as u32) < cm.width && (y as u32) < cm.height,
            domains: c.map_or(0, |c| c.domains()),
            unit_type: c.map_or(0, |c| c.unit_type()) as u32,
            category: c.map_or(0, |c| c.category()) as u32,
            player_id: v.player_in(w).map_or(0, |p| p.id()),
            hit_points: v.hit_points() as i32,
        };
        // The manager reads the grid first, falling back to sector
        // hulls. Keep its notes in the same region and unit order.
        if herd_filter(
            huntable,
            moving,
            continent,
            &facts,
            || cm.continent_id_at_in(w, crate::astar::continent_grid::TilePoint { x, y }),
            || v.waypoint_count() as i64,
        ) {
            units.push(v.key());
        }
    });
    units
}

enum Region<'a> {
    Grazers(&'a [u32]),
    Ships { search: ShipSearch, continent: u16, bounds: EeHerdRect },
    Prey { hunter: Option<HerdHandle>, search: PreySearch },
}

impl Region<'_> {
    fn scan(self, w: &crate::World) -> (Targets, Measurements) {
        match self {
            Self::Grazers(ids) => {
                (Targets::Grazers(HerdMembers(ids).select_in(w).expect("herd roster")), Measurements::default())
            }
            Self::Ships { search, continent, bounds } => {
                let grid = crate::cp::place_world::Terrain::from_world(w);
                (Targets::Ships(units_in_rect(w, grid, bounds, continent, search)), Measurements::default())
            }
            Self::Prey { hunter, search } => {
                let (members, measurements) =
                    NearestPrey { hunter, herds: &search.herds }.select_in(w).expect("prey roster");
                let location = |handle: Option<UnitHandle>| {
                    w.units().get_by_handle(handle).map(|u| {
                        let m = &u.physical_model.location.m;
                        [m[0][3], m[1][3]]
                    })
                };
                let leader = location(search.leader);
                let target = super::herd::closest_prey(members.into_iter().rev().map(|unit| {
                    let distance = leader
                        .zip(location(unit))
                        .map_or(0., |(a, b)| crate::units::u12a_small::distance_squared(a, b));
                    (unit, distance)
                }));
                (Targets::Prey(target), measurements)
            }
        }
    }
}

enum TargetSearch<'a> {
    Begin {
        hunter: Option<HerdHandle>,
        fields: &'a super::herd::EeHerdFields,
        data: &'a ee_data::tables::SimulationData,
        query: TargetQuery,
    },
    Resume(Region<'a>),
}

impl<'a> PlayerMutation for TargetSearch<'a> {
    type Output = std::ops::ControlFlow<(Targets, Measurements), (Box<crate::units::FinalRelease>, Region<'a>)>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        use std::ops::ControlFlow::{Break, Continue};
        let (region, pending) = match self {
            Self::Begin { hunter, fields, data, query } => {
                let region = match query {
                    TargetQuery::Rest => return Break(Region::Grazers(&fields.mLists.units).scan(world)),
                    TargetQuery::Disengage => Region::Grazers(&fields.mLists.units),
                    TargetQuery::Ships(search) => {
                        const WATER: i64 = 2;
                        let Some((WATER, bounds)) = continent(world, fields.mContinent) else {
                            return Break((Targets::Keep, Measurements::default()));
                        };
                        Region::Ships { search, continent: fields.mContinent, bounds }
                    }
                    TargetQuery::Prey => {
                        Region::Prey { hunter, search: PreySearch::begin(world, hunter, fields, data) }
                    }
                };
                let Some(old) = SavedMember(fields.mTarget).select_in(world) else {
                    return Break(region.scan(world));
                };
                if matches!(&region, Region::Ships { search: ShipSearch::Chase, .. })
                    && ShipSearch::Chase.keep_target(&super::herd::Member::from(old))
                {
                    return Break((Targets::Keep, Measurements::default()));
                }
                let old = old.as_handle();
                (region, crate::units::FinalRelease::take(world, crate::ids::UnitHandle::from_u64(old)))
            }
            Self::Resume(region) => (region, None),
        };
        if let Some(release) = pending {
            return Continue((Box::new(release), region));
        }
        // A chase keeps the rectangle captured before the release. A hunt
        // rechecks the resulting continent even if no destructor ran.
        let mut region = region;
        if let Region::Ships { search: ShipSearch::Hunt, continent: id, bounds } = &mut region {
            let Some((_, current)) = continent(world, *id) else {
                return Break((Targets::Ships(Vec::new()), Measurements::default()));
            };
            *bounds = current;
        }
        Break(region.scan(world))
    }
}

/// Resolve the member's live herd in the same borrow as the herd fields
/// and generation. A missing unit follows the original null herd path.
pub(super) fn member_edit(
    world: &crate::World,
    unit: UnitHandle,
) -> crate::astar::objects::AreaEdit<super::herd::EeHerdFields> {
    let herd = super::read_unit_in(world, unit, |_, u| u.complex_fields().mHerd).flatten();
    crate::astar::objects::AreaEdit::Update(herd)
}

/// Check occupants in tile order. Passability and herd ownership are pure
/// record queries, so neither needs to release the tile or copy its unit list.
fn stand_nodes<'a>(
    w: &'a crate::World,
    mover: &crate::world::Unit,
    pos: crate::ids::TilePos,
    members: &[u32],
) -> Option<impl Iterator<Item = (Option<UnitHandle>, bool)> + 'a> {
    let tile = w.map()?.tile_at_pos(pos)?;
    let units = w.units();
    let handle = mover.key();
    let class = w.class(mover.unit.mUnitClass?)?;
    let stats = w.upgrade(StatsHandle::opt_u64(mover.unit.mStats));
    if !crate::units::cls_answers::can_move_on_terrain(&class.fields, stats.map(|s| &s.fields), tile.terrain_type()) {
        return None;
    }
    let key_of = |id: Option<crate::ids::UnitId>| id.and_then(|id| units.key_of(id));
    let holder = key_of(mover.complex.mHolder);
    let members = HerdMembers(members).select_in(w)?;
    Some(tile.units().iter().map(move |&node| {
        let Some(unit) = units.get_by_handle(node) else { return (None, false) };
        let owner = unit.unit.mComplexUnit.and_then(|id| units.get(id));
        let blocked = owner
            .is_some_and(|o| holder != o.key() && members.contains(&o.key()) && key_of(o.complex.mHolder) != handle);
        (UnitHandle::from_u64(node), blocked)
    }))
}

/// Resolve all linked records through the same owner, including model and waypoints.
fn unit_record(w: &crate::World, u: crate::world::UnitView<'_>, r: &mut super::herd::EeHerdUnit) {
    let c = u.complex_fields();
    let stats = w.upgrade(StatsHandle::opt_u64(u.unit_fields().mStats));
    r.unit_id = u.id();
    r.handle = r.unit_id;
    r.tile_x = u.rts_fields().mTileX;
    r.tile_y = u.rts_fields().mTileY;
    r.hit_points = u.unit_fields().mHitPoints;
    r.growth = c.mGrowth;
    r.graze_time = c.mGrazeTime;
    r.grow_time = c.mGrowTime;
    r.command = u.command_type() as i32;
    r.waypoints = u.waypoint_count() as i64;
    r.held = c.mHeldUnits.len() as i64;
    r.holder = c.mHolder.and_then(|id| w.units().key_of(id));
    r.herd = c.mHerd;
    r.herd_animal = w.areas().herd_fields(r.herd).map(|h| h.mAnimal);
    r.player = u.player_in(w).map(|p| p.key());
    r.last_attacker = c.mLastAttacker.and_then(|id| w.units().key_of(id));
    r.model = stats.map_or(0, |s| s.model_handle());
    if let Some(k) = u.class_in(w) {
        let f = &k.unit_class().fields;
        r.attack = f.mAttack;
        r.ammo_type = f.mAmmoType;
        r.animal_id = f.mAnimalID;
    }
    r.disabled = c.mIsDisabled;
    r.initialized = stats.is_some_and(|s| s.fields.mIsInitialized);
    r.has_goal = c.mGoalState.is_some();
    r.regrowing = c.mIsRegrowing;
    r.b34f = c.mB34F;
}

/// Retaining a unit is just an arena count. Bind it and read the timers
/// and initialization together, before the first graze draw.
struct JoinHerd {
    unit: UnitHandle,
    herd: Option<HerdHandle>,
}

impl PlayerMutation for JoinHerd {
    type Output = (bool, u32);

    fn apply_in(self, w: &mut crate::World) -> Self::Output {
        let Some(key) = w.units().id_of_handle(self.unit) else { return (false, 0) };
        w.units_mut().add_holder(key);
        let unit = w.units_mut().get_mut(key).expect("retained herd member");
        unit.complex.mHerd = self.herd;
        let graze_time = unit.complex.mGrazeTime;
        let stats = StatsHandle::opt_u64(unit.unit.mStats);
        (w.upgrade(stats).is_some_and(|s| s.fields.mIsInitialized), graze_time)
    }
}

impl PlayerMutation for GrazeTimers<'_> {
    type Output = Option<(Vec<super::herd::EeHerdPoint>, super::herd::EeHerdUnit)>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let (unit, ids) = match self {
            Self::Set { units, time } => {
                for &handle in units.iter().rev() {
                    if let Some(u) = world.units_mut().get_by_handle_mut(handle) {
                        u.complex.mGrazeTime = time;
                    }
                }
                return None;
            }
            Self::Joined { unit, time, ids } => {
                if let Some(u) = world.units_mut().get_by_handle_mut(unit) {
                    u.complex.mGrazeTime = time;
                }
                (unit, ids)
            }
        };
        let tiles = ids
            .iter()
            .rev()
            .map(|&id| {
                let handle = SavedMember(id).handle_in(world);
                super::read_unit_in(world, handle, |_, u| {
                    let r = u.rts_fields();
                    super::herd::EeHerdPoint::new(r.mTileX, r.mTileY)
                })
                .unwrap_or_default()
            })
            .collect();
        Some((tiles, member_record(world, unit)))
    }
}

pub(super) fn member_record(world: &crate::World, unit: UnitHandle) -> super::herd::EeHerdUnit {
    let mut u = super::herd::EeHerdUnit::default();
    super::read_unit_in(world, unit, |w, member| unit_record(w, member, &mut u));
    u
}

fn vulnerable(w: &crate::World, u: crate::world::UnitView<'_>, ammo: i32) -> bool {
    u.class_in(w).is_some_and(|c| {
        let fields = &c.unit_class().fields;
        !fields.mIsFlare && w.unit_classes().damage_factor(fields.mFamily as i32, ammo) > 0.0
    })
}

/// The attacker, and the whole herd's roster from before the first attack goal.
pub(super) fn counter_attack(
    world: &crate::World,
    member: &super::herd::EeHerdUnit,
    ids: &[u32],
) -> Option<(UnitHandle, Vec<Option<UnitHandle>>)> {
    if member.attack <= 0 {
        return None;
    }
    let attacker = member.last_attacker?;
    if !super::read_unit_in(world, attacker, |w, u| vulnerable(w, u, member.ammo_type)).unwrap_or(false) {
        return None;
    }
    Some((attacker, HerdMembers(ids).select_in(world)?))
}

/// Save repair starts from the player bucket, then resolves the resulting ID
/// through the shadow-aware roster before adding a reference.
struct RestoredMember(u32);

impl Selection for RestoredMember {
    type Matched<'w> = u32;

    fn select_in(self, world: &crate::World) -> Option<u32> {
        if crate::world::WorldView::from_world(world).is_none() {
            // Native setup has installed the same player buckets, but has
            // no published RTS header to index them through.
            let slot = crate::ids::PlayerId::from_index((self.0 >> 24) as usize)?;
            let bucket = world.player(slot)?.buckets[self.0 as usize & 0x7f];
            let handle = crate::units::player_units::find_bucket_unit(world.units(), bucket, self.0);
            let unit = world.units().get_by_handle(handle as u64)?;
            return (unit.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT).then_some(self.0);
        }
        let handle = crate::units::player_units::UnitQuery::WorldComplex(self.0).resolve(world)?;
        Some(world.units().get_by_handle(handle)?.rts.mUnitID)
    }
}

fn restore_link(world: &mut crate::World, saved: u32, herd: Option<HerdHandle>) -> u32 {
    use super::herd::NO_UNIT;
    if saved == NO_UNIT {
        return NO_UNIT;
    }
    let id = RestoredMember(saved).select_in(world).unwrap_or(NO_UNIT);
    if let Some(key) = SavedMember(id).handle_in(world).and_then(|h| world.units().id_of_handle(h)) {
        let _ = world.units_mut().add_holder(key);
        if herd.is_some() {
            world.units_mut().get_mut(key).unwrap().complex.mHerd = herd;
        }
    }
    id
}

/// The unit holder increment and the herd link have no callbacks. Restore
/// in reverse order, retaining the leader's separate reference last.
pub(super) fn restore_roster(world: &mut crate::World, herd: Option<HerdHandle>, f: &mut super::herd::EeHerdFields) {
    f.mPlayer = super::Owner::Slot(f.mPlayer as u32).select_in(world).map_or(0, |p| p.as_handle());
    f.mAnimal = world.data().animal_handle(f.mAnimal as i32);
    let animal = world.data().animal_fields(f.mAnimal);
    if let Some(a) = animal {
        f.mRadiusSquared = a.mHerdRadius.wrapping_mul(a.mHerdRadius);
    }
    for saved in f.mLists.units.iter_mut().rev() {
        *saved = restore_link(world, *saved, herd);
    }
    f.mLists.units.retain(|&id| SavedMember(id).handle_in(world).is_some());
    if let Some(unit) = f.mLists.units.first().and_then(|&id| crate::units::ffi::resolve_unit_in(world, id)) {
        let actual = unit.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.fields.mAnimalID);
        if animal.is_none_or(|a| a.mAnimalID != actual) {
            f.mAnimal = world.data().animal_handle(actual);
        }
    }
    f.mLeader = restore_link(world, f.mLeader, None);
}

/// `kAIAreaHerd` (ee/EEAIKindIDs.h)
pub(super) const AREA_KIND_HERD: i32 = 9;

/// Current native saves carry the exact tiles. Rebuild the hull before
/// restoring its serial. Keep the saved territory, without a margin draw.
pub(crate) fn stage_native(
    world: &mut crate::World,
    saved: &super::herd::EeHerdFields,
) -> Result<HerdHandle, &'static str> {
    let tiles = saved.mLists.loaded_tiles.as_deref().ok_or("missing native herd tiles")?;
    let points: Vec<_> = tiles.iter().map(|p| crate::astar::continent_grid::TilePoint { x: p.mX, y: p.mY }).collect();
    let (_, handle) = world.areas_mut().alloc_herd(AREA_KIND_HERD);
    let fields = world.areas_mut().herd_fields_mut(handle).unwrap();
    fields.clone_from(saved);
    fields.mIsActive = true; // Clear before Load, not serialized
    fields.mLists.loaded_tiles = None;
    crate::astar::cm_host::area_create_in(world, handle, &points);
    Ok(handle)
}

/// The staged world cannot run a media callback. Restore the same distinct
/// holders as RepairPointers, including the separate leader and prey links.
pub(crate) fn link_native(world: &mut crate::World, handle: HerdHandle) -> Result<(), &'static str> {
    let mut fields = std::mem::take(world.areas_mut().herd_fields_mut(handle).ok_or("missing native herd")?);
    restore_roster(world, Some(handle), &mut fields);
    fields.mTarget = restore_link(world, fields.mTarget, None);
    fields.mNumYoung = fields
        .mLists
        .units
        .iter()
        .filter_map(|&id| SavedMember(id).select_in(world))
        .filter(|u| u.complex.mGrowth < 1.0)
        .count() as i32;
    *world.areas_mut().herd_fields_mut(handle).unwrap() = fields;
    Ok(())
}

/// Missing leaders can only be elected after FinishLoad converts each
/// saved fraction using that member's upgraded maximum hit points.
pub(crate) fn elect_native_leader(world: &mut crate::World, herd: HerdHandle) -> Result<(), &'static str> {
    let fields = world.areas().herd_fields(herd).ok_or("missing native herd")?;
    if fields.mLeader != super::herd::NO_UNIT
        || !world.data().animal_fields(fields.mAnimal).is_some_and(|a| a.mHasLeader)
    {
        return Ok(());
    }
    let best = super::herd::leader_candidate(
        fields
            .mLists
            .units
            .iter()
            .map(|&id| SavedMember(id).select_in(world).map(super::herd::Member::from).unwrap_or_default()),
    );
    if let Some(best) = best {
        let key = world.units().id_of_handle(best).ok_or("missing native herd leader")?;
        let id = world.units().get(key).unwrap().rts.mUnitID;
        world.units_mut().add_holder(key).ok_or("missing native herd leader")?;
        world.areas_mut().herd_fields_mut(herd).unwrap().mLeader = id;
    }
    Ok(())
}

/// The player sweep grows members in reverse order, yielding only when
/// releasing a reciprocal holder can invoke a destructor.
pub(crate) struct Growth {
    remaining: usize,
    pub(crate) young: i32,
    clearing: Option<crate::ids::UnitId>,
}
impl Growth {
    pub(crate) fn new(fields: &super::herd::EeHerdFields) -> Option<Self> {
        (fields.mNumYoung != 0).then_some(Self { remaining: fields.mLists.units.len(), young: 0, clearing: None })
    }
    pub(crate) fn advance(
        &mut self,
        world: &mut crate::World,
        fields: &super::herd::EeHerdFields,
        animal: ee_data::tables::EeDataAnimalFields,
        time: u32,
        clock: Option<i32>,
    ) -> Option<crate::units::FinalRelease> {
        use crate::units::{step::UnitStep, FinalRelease};
        loop {
            if let Some(child) = self.clearing.take() {
                let holder = world.units_mut().get_mut(child).and_then(|unit| unit.complex.mHolder.take());
                if let Some(handle) = holder.and_then(|id| world.units().handle_of(id)) {
                    if let Some(release) = FinalRelease::take(world, crate::ids::UnitHandle::from_u64(handle)) {
                        return Some(release);
                    }
                }
            }
            self.remaining = self.remaining.checked_sub(1)?;
            let saved = fields.mLists.units[self.remaining];
            let Some(child) = SavedMember(saved).handle_in(world).and_then(|u| world.units().id_of_handle(u)) else {
                // An unresolved roster entry read as the default zero-growth unit.
                self.young = self.young.wrapping_add(1);
                continue;
            };
            let cx = &world.units().get(child).unwrap().complex;
            let initial = cx.mGrowth;
            if initial.is_nan() || initial >= 1.0 {
                continue;
            }
            self.young = self.young.wrapping_add(1);
            if cx.mGrowTime > time {
                continue;
            }
            let mut scale = animal.mGrowthStep + initial;
            if scale > 1.0 {
                scale = 1.0;
            }
            UnitStep::retained(world, child).grow(scale);
            let cx = &mut world.units_mut().get_mut(child).unwrap().complex;
            cx.mGrowTime = (clock.unwrap_or(-1) as u32).wrapping_add(animal.mGrowInterval as u32);
            let holder = cx.mHolder;
            if scale >= 1.0 {
                if let Some(parent) = holder.and_then(|id| world.units().handle_of(id)) {
                    self.young = self.young.wrapping_sub(1);
                    self.clearing = Some(child);
                    if let Some(release) =
                        UnitStep::retained(world, child).detach_held(Some(crate::ids::UnitHandle::from_u64(parent))).1
                    {
                        return Some(release);
                    }
                }
            }
        }
    }
}

fn tile_exists(world: &crate::World, x: i32, y: i32) -> bool {
    world.map().is_some_and(|map| map.tile(i64::from(x), i64::from(y)).is_some())
}

/// Check the current position first, then the queued location goals in
/// reverse. An animal already on its way out requires no new edge draw.
fn exit_state_in(world: &crate::World, unit: Option<UnitHandle>) -> super::herd::ExitState {
    use super::herd::ExitState;
    use ee_base::math::um;
    let placed = |x, y| tile_exists(world, um::floor(x) as i32, um::floor(y) as i32);
    let [x, y, _] =
        crate::world::UnitView::from_world_handle(world, unit).map(|u| u.location_in(world)).unwrap_or_default();
    if !placed(x, y) {
        return ExitState::Outside;
    }
    let leaving = crate::units::goals::with_queue_in(world, UnitHandle::opt_u64(unit), 0, |q| {
        q.goals.iter().rev().any(|&goal| {
            if goal.is_none()
                || crate::units::goal_obj::goal_kind_at_in(world, goal) != crate::units::location::GOAL_LOCATION
            {
                return false;
            }
            let p = crate::units::goal_calls::location_goal_point_in(world, goal);
            !placed(p.x, p.y)
        })
    })
    .unwrap_or(false);
    if leaving {
        ExitState::HeadingOut
    } else {
        ExitState::NeedsGoal
    }
}

impl super::herd::ExitWalk<'_> {
    /// The next member to order out: `Some(None)` for one that is gone.
    fn next_unit(&mut self, world: &crate::World) -> Option<Option<UnitHandle>> {
        use super::herd::ExitState;
        for &id in &mut self.members {
            let unit = SavedMember(id).handle_in(world);
            match exit_state_in(world, unit) {
                ExitState::Outside => continue,
                ExitState::HeadingOut => self.all_outside = false,
                ExitState::NeedsGoal => {
                    self.all_outside = false;
                    return Some(unit);
                }
            }
        }
        None
    }
}

/// Copy only the parent and species data needed across creation.
struct Birth {
    parent: UnitHandle,
    animal: u64,
}
struct BirthPlan {
    class: Option<UnitClassHandle>,
    tile: [i32; 2],
    player: i32,
    growth: f32,
}

impl Selection for Birth {
    type Matched<'w> = BirthPlan;
    fn select_in(self, w: &crate::World) -> Option<BirthPlan> {
        let fields = w.data.animal_fields(self.animal)?;
        let u = w.units().get_by_handle(self.parent)?;
        Some(BirthPlan {
            class: w.unit_classes().handle_at(fields.mUnitType as usize),
            tile: [u.rts.mTileX, u.rts.mTileY],
            player: u.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.raw_id() as i32),
            growth: fields.mNewbornGrowth,
        })
    }
}

fn is_newborn_animal(unit: &crate::world::Unit) -> bool {
    use crate::units::kinds::{object_kinds_of, EE_OBJECT_KIND_COMPLEX_UNIT};
    object_kinds_of(unit.rts.mObjectKind.mValue) & EE_OBJECT_KIND_COMPLEX_UNIT != 0
}

struct Newborn {
    class: Option<UnitClassHandle>,
    created: Option<UnitHandle>,
    growth: f32,
    now: u32,
}
impl PlayerMutation for Newborn {
    type Output = Option<UnitHandle>;
    fn apply_in(self, world: &mut crate::World) -> Option<UnitHandle> {
        let id = world.units().id_of_handle(self.created)?;
        if !is_newborn_animal(world.units().get(id).unwrap()) {
            return None;
        }
        crate::units::step::UnitStep::retained(world, id).grow(self.growth);
        let search = crate::world::ClassView::from_world_handle(world, self.class)
            .map_or(0, |c| c.unit_class().fields.mTargetSearchInterval);
        if let Some(u) = world.units_mut().get_mut(id) {
            u.complex.mGrowTime = self.now.wrapping_add(4000);
            u.complex.mTargetSearchTimer = search as i32;
        }
        self.created
    }
}

fn destination(world: &crate::World, [x, y]: [i32; 2], continent: u16) -> Option<i32> {
    let tile = crate::astar::continent_grid::TilePoint { x, y };
    let r = order_terrain(world)?;
    if tile.x as u32 >= r.width || tile.y as u32 >= r.height {
        return None;
    }
    let side = world.map().map_or(0, |m| m.size() as i32);
    (r.continent_id_at_in(world, tile) == continent).then_some(side)
}

struct Circle {
    handle: Option<crate::ids::FormationHandle>,
    retain: bool,
    members: Vec<Option<UnitHandle>>,
}

fn circle_radius(draw: f32) -> f32 {
    draw * (2.75 - 1.25) + 1.25
}

/// Publish the centre before choosing a radius. Draw in this edit only
/// when the original session is still active and no callback must run.
enum CirclePlacement<'a> {
    Start(super::herd::Formation, &'a [u32], &'a SharedWorld),
    Resume(Circle, f32),
}

impl PlayerMutation for CirclePlacement<'_> {
    type Output = std::ops::ControlFlow<(Vec<Option<UnitHandle>>, Vec<super::herd::Slot>), Circle>;

    fn apply_in(self, w: &mut crate::World) -> Self::Output {
        use super::herd::Formation;
        use crate::formations::units as formations;
        use ee_base::math::types::Ge3DPoint;
        use std::ops::ControlFlow::{Break, Continue};
        let (circle, radius) = match self {
            Self::Start(plan, ids, session) => {
                let members = || HerdMembers(ids).select_in(w).expect("herd roster");
                let position = |target: Option<UnitHandle>| {
                    w.units().get_by_handle(target).map_or([0.0; 3], |u| {
                        let m = &u.physical_model.location.m;
                        [m[0][3], m[1][3], m[2][3]]
                    })
                };
                let (units, center) = match plan {
                    Formation::MoveTo { tile, continent, .. } => {
                        let [x, y] = tile;
                        let height = w
                            .map()
                            .and_then(|m| m.tile(i64::from(x), i64::from(y)).map(|_| m.terrain.z(x as u32, y as u32)))
                            .unwrap_or_default();
                        if destination(w, tile, continent).is_none() {
                            // Even skipped moves consume a formation ID.
                            let handle = formations::formation_new_in(w, 6);
                            formations::formation_dereference_in(w, handle);
                            return Break((Vec::new(), Vec::new()));
                        }
                        let center = super::herd::movement_center(tile, height);
                        (members(), [center.x, center.y, center.z])
                    }
                    Formation::Chase { target_id } => {
                        let units = members();
                        let target = SavedMember(target_id).handle_in(w);
                        (units, position(target))
                    }
                    Formation::Surround { target } => {
                        let center = position(Some(target));
                        (members(), center)
                    }
                };
                let handle = formations::formation_new_in(w, 6);
                formations::formation_fields_mut_in(w, handle).mCenter = center;
                let circle = Circle { handle, retain: matches!(plan, Formation::Chase { .. }), members: units };
                match plan {
                    Formation::MoveTo { radius, .. } => (circle, radius),
                    _ if !std::ptr::eq(w.shared.as_ref(), session) => return Continue(circle),
                    _ => match w.draw_before_delivery() {
                        Some(draw) => (circle, circle_radius(draw)),
                        None => return Continue(circle),
                    },
                }
            }
            Self::Resume(circle, radius) => (circle, radius),
        };
        formations::formation_fields_mut_in(w, circle.handle).mMinRadius = radius;
        let members: Vec<_> = circle.members.iter().flatten().copied().collect();
        let slots = formations::formation_place_in(w, circle.handle, &members);
        if !circle.retain {
            formations::formation_dereference_in(w, circle.handle);
        }
        let slots = slots
            .into_iter()
            .map(|s| {
                let [x, y, z] = s.position;
                super::herd::Slot { position: Ge3DPoint { x, y, z }, heading: s.heading }
            })
            .collect();
        Break((circle.members, slots))
    }
}

use crate::astar::cm_inline::AreaSample;
use crate::world::game_hooks::{GameWorld, SharedWorld};

/// Herd timers and choices use the snapshot's session. The infallible
/// legacy interface gets the lower endpoint if that session went away.
fn herd_draw(owner: &dyn GameWorld, session: &SharedWorld, sim_world: &mut crate::World) -> f32 {
    owner.draw_for_reselection(session, sim_world).unwrap_or_default()
}

enum TerrainTarget {
    Edge,
    Area(AreaRef),
}

/// Keep the animal, area and first terrain lookup in one read. A finished
/// edge sample can check the corners in that same read only if no draw or
/// capture is pending. Otherwise those callbacks may replace the map.
fn terrain_point<T>(
    owner: &dyn GameWorld,
    initial: &SharedWorld,
    begin: impl FnOnce(&crate::World) -> (T, Option<TerrainTarget>),
    sim_world: &mut crate::World,
) -> (T, Option<super::herd::EeHerdPoint>) {
    use super::herd::{exit_tile, EeHerdPoint};
    use crate::astar::cm_inline::{AreaResult, TerrainRegion};
    use crate::astar::objects::AreaKey;
    use std::ops::ControlFlow::{Break, Continue};
    enum Read<F, T> {
        Begin(F),
        Next(T, AreaSample),
        Corner(T, EeHerdPoint),
    }
    let mut read = Read::Begin(begin);
    let mut alternate = None;
    let mut edge = false;
    loop {
        let step = (|world: &crate::World| {
            let corner = |p| exit_tile(p, |x, y| tile_exists(world, x, y));
            let (work, draw) = match read {
                Read::Begin(start) => match start(world) {
                    (work, None) => return Break((work, None)),
                    (work, Some(TerrainTarget::Area(area))) => {
                        (work, AreaSample::at(area.find(world.areas(), world.towns())).read(world))
                    }
                    (work, Some(TerrainTarget::Edge)) => {
                        let Some(cm) = order_terrain(world) else { return Break((work, None)) };
                        edge = true;
                        (work, AreaSample::terrain(TerrainRegion::MapEdge).read_with_terrain(world, Some(cm)))
                    }
                },
                Read::Next(work, next) => (work, next.read(world)),
                Read::Corner(work, p) => return Break((work, Some(corner(p)))),
            };
            if let Some(result) = draw.resolved() {
                let point = match result {
                    AreaResult::Hit([x, y]) => Some(EeHerdPoint::new(x, y)),
                    AreaResult::Miss => None,
                };
                return Break((work, if edge { point.map(corner) } else { point }));
            }
            // Region selection uses the original session. Bind the chosen
            // area's current session once for all coordinates and retries.
            if draw.starts_point() && !std::ptr::eq(initial, world.shared.as_ref()) {
                alternate = Some(world.shared.clone());
            }
            Continue((work, draw))
        })(sim_world);
        let (work, draw) = match step {
            Break(done) => return done,
            Continue(next) => next,
        };
        let session = alternate.as_deref().unwrap_or(initial);
        read = match draw.try_draw(|| owner.draw_for_reselection(session, sim_world)) {
            Some(Continue(next)) => Read::Next(work, next),
            Some(Break(Some(p))) if edge => Read::Corner(work, p),
            Some(Break(result)) => return (work, result),
            None => return (work, None),
        };
    }
}

#[cfg(not(test))]
pub(crate) use game::*;

#[cfg(not(test))]
pub mod game {

    use super::super::{herd::*, EditUnit, UnitKey};
    use super::*;
    use crate::astar::continent_grid::TilePoint;
    use crate::astar::hull::EeHullPoint;
    use crate::astar::objects;
    use ee_base::math::types::Ge3DPoint;

    struct HerdArea(Option<HerdHandle>);
    impl Selection for HerdArea {
        type Matched<'w> = &'w objects::EeAStarAreaObj;
        fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
            objects::area_ref_in(world.areas(), world.towns(), self.0)
        }
    }

    /// `kUnitFamilyAnimal`, `kUnitFamilyFish`
    const FAMILY_ANIMAL: u32 = 0x11;
    const FAMILY_FISH: u32 = 0x12;

    pub(crate) fn is_placed_animal(w: &crate::World, u: &crate::world::Unit) -> bool {
        let Some(class) = u.unit.mUnitClass.and_then(|id| w.class(id)) else { return false };
        matches!(class.fields.mFamily, FAMILY_ANIMAL | FAMILY_FISH)
            && w.data.find_animal_id(class.fields.mUnitType as i32).is_some()
            && u.rts.mTileX != -10000
            && u.rts.mTileY != -10000
    }

    /// Resolve a part and its animal class against the same unit arena.
    pub fn is_animal_on_map_in(world: &crate::World, unit: UnitHandle, already_complex: bool) -> bool {
        let Some(part) = world.units().get_by_handle(unit) else { return false };
        if already_complex {
            is_placed_animal(world, part)
        } else {
            part.unit.mComplexUnit.and_then(|id| world.units().get(id)).is_some_and(|u| is_placed_animal(world, u))
        }
    }

    fn within_range(w: &crate::World, herd: HerdHandle, [x, y]: [i32; 2], continent: u16, radius_squared: i32) -> bool {
        let id = order_terrain(w).map_or(0, |r| r.continent_id_at_in(w, TilePoint { x, y }));
        if id != continent && continent != 0 {
            return false;
        }
        let point = EeHullPoint::new(x, y);
        let inside = crate::astar::area_ops::hull_contains_in(w, herd, point);
        within_radius([x, y], radius_squared, inside, || {
            crate::astar::area_ops::closest_in(w, herd, point).map(|p| (p.x, p.y)).unwrap_or_default()
        })
    }

    /// A placed animal has already passed the roster's eligibility check.
    /// Read the unit once for the entire candidate walk.
    pub(crate) fn placed_animal(world: &crate::World, unit: UnitHandle) -> Option<EeHerdUnit> {
        if !world.units().get_by_handle(unit).is_some_and(|u| is_placed_animal(world, u)) {
            return None;
        }
        crate::cp::read_unit_in(world, unit, |w, u| {
            let mut record = EeHerdUnit::default();
            unit_record(w, u, &mut record);
            record
        })
    }

    pub(crate) fn can_join(world: &crate::World, herd: HerdHandle, u: &EeHerdUnit) -> bool {
        let Some(fields) = world.areas().herd_fields(herd) else { return false };
        if !fields.has_room_for(u) {
            return false;
        }
        objects::area_ref_in(world.areas(), world.towns(), herd).is_none_or(|a| a.tiles.set.size() == 0)
            || within_range(world, herd, [u.tile_x, u.tile_y], fields.mContinent, fields.mRadiusSquared)
    }

    pub(crate) type Game<'a> = crate::cp::player_game::Cp<'a, HerdContext>;

    pub(crate) struct HerdContext {
        pub(crate) assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
        data: std::sync::Arc<ee_data::tables::SimulationData>,
        pub(crate) herd: Option<HerdHandle>,
        pub(crate) runtime: objects::AreaRuntime,
    }

    struct HerdHull<'a> {
        herd: Option<HerdHandle>,
        territory: HerdTerritory<'a>,
    }
    impl PlayerMutation for HerdHull<'_> {
        type Output = EeHerdRect;
        fn apply_in(self, world: &mut crate::World) -> Self::Output {
            let points: Vec<_> = match self.territory {
                HerdTerritory::Tiles(tiles) => tiles.iter().map(|t| TilePoint { x: t.mX, y: t.mY }).collect(),
                HerdTerritory::Restore { fields, keep_continent } => {
                    fields.mTarget = restore_link(world, fields.mTarget, None);
                    let units = &fields.mLists.units;
                    if !keep_continent && !units.is_empty() {
                        let first = SavedMember(units[0]).handle_in(world);
                        fields.mContinent = continent_at_unit(world, first);
                    }
                    if let Some(loaded) = &fields.mLists.loaded_tiles {
                        loaded.iter().map(|t| TilePoint { x: t.mX, y: t.mY }).collect()
                    } else {
                        units
                            .iter()
                            .rev()
                            .map(|&id| {
                                crate::units::ffi::resolve_unit_in(world, id).map_or(TilePoint { x: 0, y: 0 }, |u| {
                                    TilePoint { x: u.rts.mTileX, y: u.rts.mTileY }
                                })
                            })
                            .collect()
                    }
                }
            };
            crate::astar::cm_host::area_create_in(world, self.herd, &points);
            bounds_in(world, self.herd)
        }
    }

    fn continent_at_unit(world: &crate::World, unit: Option<UnitHandle>) -> u16 {
        let (x, y) = crate::world::UnitView::from_world_handle(world, unit).map(|u| u.tile_xy()).unwrap_or_default();
        let Some(r) = order_terrain(world) else { return 0 };
        if (x as u32) < r.width && (y as u32) < r.height {
            r.continent_id_at_in(world, TilePoint { x: x as i32, y: y as i32 })
        } else {
            0
        }
    }

    pub(crate) fn admit(
        world: &mut crate::World,
        herd: Option<HerdHandle>,
        fields: &EeHerdFields,
        unit: UnitHandle,
    ) -> Option<(EeHerdUnit, u16)> {
        // A populated territory accepts members unconditionally.
        // A new herd still requires an eligible animal and an open slot.
        let occupied = HerdArea(herd).select_in(world).is_some_and(|a| a.tiles.set.size() != 0);
        let mut u = member_record(world, unit);
        if !occupied
            && (!fields.has_room_for(&u)
                || !world.units().get_by_handle(unit).is_some_and(|v| is_placed_animal(world, v)))
        {
            return None;
        }
        let continent = continent_at_unit(world, Some(unit));
        (u.initialized, u.graze_time) = JoinHerd { unit, herd }.apply_in(world);
        Some((u, continent))
    }

    impl<'a> Game<'a> {
        pub(crate) fn for_herd(
            owner: &'a dyn GameWorld,
            herd: Option<HerdHandle>,
            runtime: objects::AreaRuntime,
            inputs: objects::HerdInputs,
        ) -> Self {
            Self { owner, ctx: HerdContext { herd, runtime, assets: inputs.assets, data: inputs.data } }
        }

        fn with_unit<R>(
            &self,
            handle: Option<UnitHandle>,
            read: impl FnOnce(&crate::World, &crate::world::Unit) -> R,
            sim_world: &crate::World,
        ) -> Option<R> {
            UnitKey::from(handle).read_for(self.owner, |w, id| Some(read(w, w.units().get(id)?)), sim_world).flatten()
        }

        fn detach_unit(
            &self,
            handle: UnitHandle,
            change: impl FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            self.notify(EditUnit(UnitKey::from(handle), change), sim_world)
        }

        fn edit_unit(
            &self,
            handle: UnitHandle,
            change: impl FnOnce(&mut crate::world::Unit),
            sim_world: &mut crate::World,
        ) {
            self.detach_unit(
                handle,
                |unit| {
                    change(unit);
                    None
                },
                sim_world,
            );
        }

        /// `CanStandOn` (0xa1e75): walkable terrain, passable units and no other herd member (the `input` units) there.
        fn stand(&self, handle: UnitHandle, tile: EeHerdPoint, members: &[u32], sim_world: &crate::World) -> bool {
            let (Ok(x), Ok(y)) = (u16::try_from(tile.mX), u16::try_from(tile.mY)) else { return false };
            let pos = crate::ids::TilePos::new(x, y);
            self.with_unit(
                Some(handle),
                |world, mover| {
                    stand_nodes(world, mover, pos, members).is_some_and(|mut nodes| {
                        nodes.all(|(unit, blocked)| {
                            crate::units::unit_calls::game::is_passable_by_in(
                                world,
                                UnitHandle::opt_u64(unit),
                                handle.raw_u64(),
                            ) && !blocked
                        })
                    })
                },
                sim_world,
            )
            .unwrap_or(false)
        }

        /// `GiveGoal` (0xa31b4): a live, enabled, placed animal takes the goal and starts the action; else the goal is
        /// deleted.
        fn give_goal(
            &self,
            handle: Option<UnitHandle>,
            goal: Option<crate::ids::GoalId>,
            keep: bool,
            action: i64,
            sim_world: &mut crate::World,
        ) -> bool {
            let ok = self
                .with_unit(
                    handle,
                    |_, u| u.unit.mHitPoints > 0 && !u.complex.mIsDisabled && u.rts.mTileX != -10000,
                    sim_world,
                )
                .unwrap_or(false);
            if let Some(handle) = handle.filter(|_| ok) {
                let handle = handle.raw_u64();
                let owner = self.owner;
                crate::units::goals::set_goal(
                    handle,
                    goal,
                    keep,
                    0,
                    &mut crate::units::goals::ScopedGoals(owner),
                    sim_world,
                );
                crate::units::cu_body::start_action(
                    &mut crate::units::cu_body::game::Game::for_owner(owner),
                    crate::ids::UnitHandle::from_u64(handle),
                    action,
                    sim_world,
                );
                crate::units::uck_kinds::game::current_action(owner, handle, false, sim_world);
                return true;
            }
            if goal.is_some() {
                crate::units::goal_obj::goal_delete_in(self.owner, goal, sim_world);
            }
            false
        }
    }

    impl HerdHost for Game<'_> {
        fn random_long(&mut self, min: i32, max: i32, sim_world: &mut crate::World) -> i32 {
            ee_base::random::RandomStream::integer_from_draw(self.draw(sim_world), min, max)
        }
        fn cancel_request(&mut self, request: u64, sim_world: &mut crate::World) {
            crate::astar::request::cancel_and_release(self.owner, request, sim_world);
        }
        fn this(&self) -> Option<HerdHandle> {
            self.ctx.herd
        }
        fn animal_fields(&mut self, animal: u64) -> ee_data::tables::EeDataAnimalFields {
            self.ctx.data.animal_fields(animal).unwrap_or_default()
        }
        fn unit(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> EeHerdUnit {
            let mut r = EeHerdUnit::default();
            self.read_unit(u, |w, u| unit_record(w, u, &mut r), sim_world);
            r
        }
        fn member(&mut self, id: u32, sim_world: &crate::World) -> Member {
            SavedMember(id).read_for(self.owner, |_, u| Member::from(u), sim_world).unwrap_or_default()
        }
        fn reference(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
            crate::units::cu_fwd_view::add_unit_ref_in(self.owner, Some(u), sim_world);
        }
        fn dereference(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
            crate::units::cu_fwd_view::release_unit_ref_in(self.owner, Some(u), sim_world);
        }
        fn set_herd(&mut self, u: UnitHandle, herd: Option<HerdHandle>, sim_world: &mut crate::World) {
            self.edit_unit(u, |u| u.complex.mHerd = herd, sim_world)
        }
        fn set_graze(
            &mut self,
            timers: GrazeTimers<'_>,
            sim_world: &mut crate::World,
        ) -> Option<(Vec<EeHerdPoint>, EeHerdUnit)> {
            self.notify(timers, sim_world)
        }
        fn draw(&mut self, sim_world: &mut crate::World) -> f32 {
            herd_draw(self.owner, &self.ctx.assets, sim_world)
        }
        fn game_time(&mut self) -> i32 {
            self.ctx.runtime.time.unwrap_or(-1)
        }
        fn targets(&mut self, query: TargetQuery, fields: &EeHerdFields, sim_world: &mut crate::World) -> Targets {
            use std::ops::ControlFlow::{Break, Continue};
            let mut next = TargetSearch::Begin { hunter: self.ctx.herd, fields, data: &self.ctx.data, query };
            loop {
                match self.notify(next, sim_world) {
                    Break((targets, measurements)) => {
                        measurements.commit();
                        return targets;
                    }
                    Continue((release, region)) => {
                        release.finish(self.owner, sim_world);
                        next = TargetSearch::Resume(region);
                    }
                }
            }
        }
        fn area_create(&mut self, territory: HerdTerritory<'_>, sim_world: &mut crate::World) -> EeHerdRect {
            self.notify(HerdHull { herd: self.ctx.herd, territory }, sim_world)
        }
        fn stand(&mut self, u: UnitHandle, x: i32, y: i32, members: &[u32], sim_world: &crate::World) -> bool {
            Self::stand(self, u, EeHerdPoint { mX: x, mY: y }, members, sim_world)
        }
        fn media(&mut self, media: u64, load: bool, sim_world: &mut crate::World) {
            self.ctx.assets.areas.object_media(self.owner, media as usize, load, sim_world);
        }
        fn animal(&mut self, index: i32) -> u64 {
            self.ctx.data.animal_handle(index)
        }
        fn animal_media(&mut self, animal: u64) -> u64 {
            self.ctx.data.animal_media(animal).unwrap_or(0) as u64
        }
        fn flee(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
            let raw = u.raw_u64();
            let class =
                self.with_unit(Some(u), |w, _| crate::units::rec::unit_class_handle_in(w, raw), sim_world).flatten();
            crate::units::cls_move_host::ee_units_mv_flee(self.owner, class, raw, sim_world);
        }
        fn can_damage(&mut self, unit: UnitHandle, ammo: i32, sim_world: &crate::World) -> bool {
            self.read_unit(unit, |w, u| vulnerable(w, u, ammo), sim_world).unwrap_or(false)
        }
        fn clear_attacker(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
            if let Some(attacker) = self.detach_unit(u, |u| u.complex.mLastAttacker.take(), sim_world) {
                self.dereference(attacker, sim_world)
            }
        }
        fn held(&mut self, u: UnitHandle, index: usize, sim_world: &crate::World) -> Option<(UnitHandle, f32)> {
            self.with_unit(
                Some(u),
                |w, u| {
                    let child = w.units().get(u.complex.mHeldUnits.get(index).copied().flatten()?)?;
                    Some((child.key()?, child.complex.mGrowth))
                },
                sim_world,
            )
            .flatten()
        }
        fn waypoint(&mut self, u: Option<UnitHandle>, index: usize, sim_world: &crate::World) -> Ge3DPoint {
            let [x, y, z] = self
                .with_unit(u, |_, u| u.waypoints.as_deref()?.get(index).map(|w| w.location), sim_world)
                .flatten()
                .unwrap_or_default();
            Ge3DPoint { x, y, z }
        }
        fn position(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> Ge3DPoint {
            self.with_unit(
                u,
                |_, u| {
                    let m = u.physical_model.location.m;
                    Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] }
                },
                sim_world,
            )
            .unwrap_or_default()
        }
        fn distance_squared(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
            self.with_unit(
                a,
                |w, u| {
                    let other = w.units().get_by_handle(b)?;
                    Some((u.physical_model.location.m, other.physical_model.location.m))
                },
                sim_world,
            )
            .flatten()
            .map_or(0., |(ma, mb)| crate::units::u12a_small::game::cu_distance_squared(&ma, &mb))
        }
        fn next_exit(
            &mut self,
            walk: &mut ExitWalk<'_>,
            sim_world: &mut crate::World,
        ) -> Option<(Option<UnitHandle>, EeHerdPoint)> {
            let (unit, point) = terrain_point(
                self.owner,
                &self.ctx.assets,
                |world| {
                    let unit = walk.next_unit(world);
                    (unit, unit.map(|_| TerrainTarget::Edge))
                },
                sim_world,
            );
            Some((unit?, point.unwrap_or(EeHerdPoint::new(OFF_MAP, OFF_MAP))))
        }
        fn flags(&mut self) -> (bool, bool) {
            self.ctx.runtime.transition
        }
        fn goal_attack(
            &mut self,
            u: Option<UnitHandle>,
            target: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            let (attacker, target) = (UnitHandle::opt_u64(u), UnitHandle::opt_u64(target));
            let goal = crate::units::goal_calls::attack_in(self.owner, true, attacker, target, false, sim_world);
            self.give_goal(u, Some(goal), false, ACTION_INITIAL_ATTACK_STATE, sim_world)
        }
        fn goal_move(
            &mut self,
            u: Option<UnitHandle>,
            at: Ge3DPoint,
            move_goal: MoveGoal,
            sim_world: &mut crate::World,
        ) -> bool {
            let goal = crate::units::goal_calls::goal_new_location_in(
                self.owner,
                true,
                crate::units::location::EeUnitsLocationGoal {
                    location: [at.x, at.y, at.z],
                    forced_move: move_goal.forced,
                    should_face: move_goal.face,
                    yaw: move_goal.heading,
                    ..Default::default()
                },
                sim_world,
            );
            self.give_goal(u, Some(goal), move_goal.keep, ACTION_PREPARE_TO_MOVE, sim_world)
        }
    }

    enum GrazingWork {
        Sample { unit: UnitHandle, area: Option<AreaRef>, origin: EeHerdPoint, continent: u16 },
        Move { unit: UnitHandle, tile: EeHerdPoint, side: i32 },
        ChooseMother,
        Birth(Option<(UnitHandle, BirthPlan)>),
    }

    fn grazing_member(world: &crate::World, id: u32) -> (Option<UnitHandle>, EeHerdUnit) {
        let handle = SavedMember(id).handle_in(world);
        let mut info = EeHerdUnit::default();
        crate::cp::read_unit_in(world, handle, |w, u| unit_record(w, u, &mut info));
        (handle, info)
    }

    impl GrazingWalk {
        fn advance(&mut self, world: &crate::World, fields: &EeHerdFields) -> Option<GrazingWork> {
            if let Some((unit, tile, continent)) = self.check.take() {
                if let Some(side) = destination(world, [tile.mX, tile.mY], continent) {
                    return Some(GrazingWork::Move { unit, tile, side });
                }
            }
            while let Some(id) = self.next_id(fields) {
                let (unit, u) = grazing_member(world, id);
                // (a member that is gone has no command, so it is never due)
                let Some(unit) = unit.filter(|_| self.due(fields, &u)) else { continue };
                let manager = order_terrain(world);
                let area = manager.and_then(|r| r.tables().area(fields.mGrazeAreaID));
                let (x, y) = (u.tile_x, u.tile_y);
                let continent = manager.map_or(0, |r| r.continent_id_at_in(world, TilePoint { x, y }));
                return Some(GrazingWork::Sample { unit, area, origin: EeHerdPoint::new(x, y), continent });
            }
            if !self.birth_due(fields) {
                return None;
            }
            let Some(prefer) = self.prefer_young else { return Some(GrazingWork::ChooseMother) };
            let animals = fields.mLists.units.iter().rev().map(|&id| grazing_member(world, id));
            let parent = find_mother(animals, prefer);
            let plan =
                parent.and_then(|parent| Some((parent, Birth { parent, animal: fields.mAnimal }.select_in(world)?)));
            Some(GrazingWork::Birth(plan))
        }
    }

    impl HerdTickHost for Game<'_> {
        fn area_point(&mut self, area: AreaRef, sim_world: &mut crate::World) -> EeHerdPoint {
            terrain_point(self.owner, &self.ctx.assets, |_| ((), Some(TerrainTarget::Area(area))), sim_world)
                .1
                .unwrap_or_default()
        }
        fn formation(
            &mut self,
            plan: Formation,
            ids: &[u32],
            sim_world: &mut crate::World,
        ) -> (Vec<Option<UnitHandle>>, Vec<Slot>) {
            let mut next = CirclePlacement::Start(plan, ids, &self.ctx.assets);
            loop {
                match self.notify(next, sim_world) {
                    std::ops::ControlFlow::Break(result) => return result,
                    std::ops::ControlFlow::Continue(circle) => {
                        let radius = circle_radius(herd_draw(self.owner, &self.ctx.assets, sim_world));
                        next = CirclePlacement::Resume(circle, radius);
                    }
                }
            }
        }
        fn next_grazing(
            &mut self,
            walk: &mut GrazingWalk,
            fields: &EeHerdFields,
            sim_world: &mut crate::World,
        ) -> Option<Grazing> {
            let (work, point) = terrain_point(
                self.owner,
                &self.ctx.assets,
                |world| {
                    let work = walk.advance(world, fields);
                    let target = match &work {
                        Some(GrazingWork::Sample { area, .. }) => area.map(TerrainTarget::Area),
                        _ => None,
                    };
                    (work, target)
                },
                sim_world,
            );
            Some(match work? {
                GrazingWork::Sample { unit, area, origin, continent } => {
                    let tile = if area.is_none() { origin } else { point? };
                    Grazing::Sample { unit, area, tile, continent }
                }
                GrazingWork::Move { unit, tile, side } => Grazing::Move { unit, tile, side },
                GrazingWork::ChooseMother => Grazing::ChooseMother,
                GrazingWork::Birth(plan) => {
                    if let Some((parent, plan)) = plan {
                        self.birth(parent, plan, sim_world);
                    }
                    Grazing::ResetBirthTimer
                }
            })
        }
    }
    impl Game<'_> {
        fn birth(&mut self, parent: UnitHandle, plan: BirthPlan, sim_world: &mut crate::World) {
            let now = self.ctx.runtime.time.unwrap_or(0) as u32;
            let created = crate::units::uck_dispatch::game::create_unit(
                self.owner,
                plan.class,
                0,
                plan.tile,
                plan.player,
                false,
                sim_world,
            ) as u64;
            let created = UnitHandle::from_u64(created);
            // Creation can reenter AssignHerds. Validate the resulting object
            // and initialize its scale and timers in one world edit.
            let young = self.notify(Newborn { class: plan.class, created, growth: plan.growth, now }, sim_world);
            crate::units::cu_small::hold_unit(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                Some(parent),
                young,
                sim_world,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herd_draws_observe_reseeds_and_never_charge_a_replacement_session() {
        use crate::world::game_hooks::TestOwner;
        use std::sync::Arc;
        let owner = Arc::new(TestOwner::default());
        let game: &dyn GameWorld = owner.as_ref();
        let session = game.inspect(|world| world.shared.clone());

        game.update(|world| {
            world.observe_draws(|_, world| {
                world.ignore_draws();
                world.restore_gameplay_seed(73);
            });
        });
        let mut expected = ee_base::random::RandomStream::default();
        assert_eq!(game.update(|world| herd_draw(game, &session, world)), expected.generate());
        expected.set_seed(73);
        assert_eq!(game.update(|world| herd_draw(game, &session, world)), expected.generate());
        assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());
        game.update(|world| *world = crate::World::new());
        let seed = game.inspect(crate::World::gameplay_seed);
        assert_eq!(game.update(|world| herd_draw(game, &session, world)), 0.);
        assert_eq!(game.inspect(crate::World::gameplay_seed), seed);
    }

    #[test]
    fn a_new_grazing_point_binds_live_tiles_but_a_sparse_retry_cannot_switch_sessions() {
        use crate::astar::continent_grid::TilePoint;
        use crate::world::game_hooks::TestOwner;
        use std::sync::Arc;
        let owner = Arc::new(TestOwner::default());
        let game: &dyn GameWorld = owner.as_ref();
        let initial = crate::World::new().shared.clone();
        let area = game.update(|world| {
            let (_, town) = world.towns_mut().alloc_town(None::<crate::ids::PlayerHandle>);
            world.towns_mut().get_mut(town).unwrap().area.tiles.set.create(&[TilePoint { x: 4, y: 6 }]);
            town
        });
        let sample = || {
            game.update(|sim_world| {
                terrain_point(game, &initial, |_| ((), Some(TerrainTarget::Area(area.into()))), sim_world)
            })
            .1
        };
        let point = sample().unwrap();
        assert_eq!([point.mX, point.mY], [4, 6]);
        let mut expected = ee_base::random::RandomStream::default();
        for _ in 0..3 {
            expected.generate();
        }
        assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());

        let replacement = initial.clone();
        game.update(|world| {
            world.observe_draws(move |_, world| {
                world.ignore_draws();
                world.shared = replacement.clone();
            });
        });
        assert!(sample().is_none());
        expected.generate();
        assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());
    }

    #[test]
    fn edge_corners_share_a_resolved_read_but_see_map_changes_after_a_draw() {
        use super::super::herd::EeHerdPoint;
        use crate::astar::{cm::EeAStarCmTable, continent_grid::TilePoint, world_view::install_manager};
        use std::{
            panic::Location,
            sync::{
                atomic::{AtomicUsize, Ordering::Relaxed},
                Arc, Mutex,
            },
        };

        #[derive(Default)]
        struct Probe {
            world: Mutex<crate::World>,
            reads: AtomicUsize,
        }
        impl GameWorld for Probe {
            fn read(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                self.reads.fetch_add(1, Relaxed);
                f(&self.world.try_lock().unwrap());
            }
            fn write(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.world.try_lock().unwrap());
            }
        }
        let owner = Arc::new(Probe::default());
        let (edge, session) = {
            let mut world = owner.world.lock().unwrap();
            let table = EeAStarCmTable::Continents;
            let (_, edge) = world.areas_mut().alloc(table);
            world.areas_mut().continent_mut(edge).unwrap().rec.category = 5;
            install_manager(&mut world).tables_mut().tables[table as usize] = vec![None, Some(edge)];
            (edge, world.shared.clone())
        };
        let pick = || {
            (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| {
                    terrain_point(owner.as_ref(), &session, |_| ((), Some(TerrainTarget::Edge)), sim_world)
                })
                .1
        };
        // Empty runs resolve directly to (0,0) after the region draw.
        assert_eq!(pick(), Some(EeHerdPoint::new(-10, -10)));
        assert_eq!(owner.reads.swap(0, Relaxed), 0);

        owner
            .world
            .lock()
            .unwrap()
            .areas_mut()
            .continent_mut(edge)
            .unwrap()
            .base
            .tiles
            .set
            .create(&[TilePoint { x: 10, y: 10 }]);
        let draws = Arc::new(AtomicUsize::new(0));
        let count = draws.clone();

        let observer = move |_, world: &mut crate::World| {
            // On the last sparse-coordinate draw put the first corner on the map.
            if count.fetch_add(1, Relaxed) == 3 {
                world.ignore_draws();
                let mut map = Box::new(crate::world::Map::new(1.0));
                map.rts.mSize = 1;
                map.reserve_tiles(1);
                map.reset_grid(1);
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(0, 0, Some(index));
                world.install_map(map);
            }
        };
        owner.world.lock().unwrap().observe_draws(observer);
        assert_eq!(pick(), Some(EeHerdPoint::new(20, 0)));
        assert_eq!(draws.load(Relaxed), 4);
        assert_eq!(owner.reads.load(Relaxed), 0);
    }

    #[test]
    fn installed_herds_choose_only_living_boats_in_their_own_sea() {
        use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Unit, UnitClass, WorldView};
        let mut world = crate::World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 4;
        map.init_unit_regions(1, 4);
        let class = crate::ids::ClassId::new(1);
        let mut boat = UnitClass::new();
        boat.fields.mUnitType = TYPE_FISHING_BOAT_BRONZE;
        boat.fields.mDomains = MOVEMENT_SEA;
        world.unit_classes_mut().insert(class, boat);
        let ships = [(1, 5), (2, 7), (1, 0)].map(|(y, hp)| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mTileX = 1;
            unit.rts.mTileY = y;
            unit.unit.mHitPoints = hp;
            unit.unit.mUnitClass = Some(class);
            let (_, handle) = world.units_mut().insert_unit(unit, false);
            map.unit_regions_mut().unwrap().add(0, 0, Some(handle));
            handle
        });
        world.install_map(map);
        let mut cm = EeAStarCmRecord::new();
        cm.width = 4;
        cm.height = 4;
        let mut grid = vec![1; 16];
        grid[6] = 2; // Column-major tile (1,2).
        cm.continent_ids = Some(grid.into());
        let mut continents = vec![None];
        for id in [1, 2] {
            let (_, handle) = world.areas_mut().alloc(EeAStarCmTable::Continents);
            let c = world.areas_mut().continent_mut(handle).unwrap();
            c.rec.id = id;
            c.rec.category = 2;
            c.base.area.hull_bounds.right = 3;
            c.base.area.hull_bounds.bottom = 3;
            continents.push(Some(handle));
        }
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = continents;
        crate::astar::pm::install_standalone(&mut world, cm);
        let hunt = |w: &mut crate::World, sea| {
            let fields = crate::cp::herd::EeHerdFields { mContinent: sea, ..Default::default() };
            let data = w.data().clone();
            let search = TargetSearch::Begin {
                hunter: None,
                fields: &fields,
                data: &data,
                query: TargetQuery::Ships(ShipSearch::Hunt),
            };
            search.apply_in(w).break_value().unwrap().0
        };
        assert_eq!(hunt(&mut world, 1), Targets::Keep);
        world.set_standalone_rate(2, 1.);
        assert_eq!(hunt(&mut world, 1), Targets::Ships(vec![ships[0]]));
        assert_eq!(hunt(&mut world, 2), Targets::Ships(vec![ships[1]]));
        assert_eq!(destination(&world, [1, 1], 1), Some(4));
        assert_eq!(destination(&world, [1, 2], 1), None);
        let header = FakeWorld::default();
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert_eq!(hunt(&mut world, 1), Targets::Keep);
        assert_eq!(destination(&world, [1, 1], 1), None);
    }

    #[test]
    fn disengage_resolves_after_release_but_applies_to_the_pre_shuffle_roster() {
        use std::ops::ControlFlow::{Break, Continue};
        let mut world = crate::World::new();
        let mut animal = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.complex.mGrazeTime = 51;
            world.units_mut().insert_unit(unit, false)
        };
        let (id, old) = animal();
        let (a, first) = animal();
        let (b, second) = animal();
        world.units_mut().set_holders(id, 1);
        world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, old.raw_u64()), (8, first.raw_u64())], false);
        let mut fields = crate::cp::herd::EeHerdFields { mTarget: 7, ..Default::default() };
        fields.mLists.units = vec![8, 9];
        let data = world.data().clone();
        let start = |query| TargetSearch::Begin { hunter: None, fields: &fields, data: &data, query };
        let Break((Targets::Grazers(units), _)) = start(TargetQuery::Rest).apply_in(&mut world) else {
            panic!("attack keeps target")
        };
        assert_eq!(units, [Some(first), None]);
        let Continue((_, resume)) = start(TargetQuery::Disengage).apply_in(&mut world) else {
            panic!("pursuit drops target")
        };
        world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(8, second.raw_u64())], false);
        let Break((Targets::Grazers(units), _)) = TargetSearch::Resume(resume).apply_in(&mut world) else {
            panic!("resume")
        };
        assert_eq!(units, [Some(second), None]);
        world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(8, first.raw_u64())], false);
        assert!(GrazeTimers::Set { units: &units, time: 0 }.apply_in(&mut world).is_none());
        assert_eq!(world.units().get(a).unwrap().complex.mGrazeTime, 51);
        assert_eq!(world.units().get(b).unwrap().complex.mGrazeTime, 0);
    }

    #[test]
    fn prey_search_keeps_the_leader_but_rechecks_the_roster_after_final_release() {
        use crate::units::player_lists::PlayerList;
        use std::ops::ControlFlow::{Break, Continue};
        let mut w = crate::World::new();
        let mut animal = |x: f32| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.physical_model.location.m[0][3] = x;
            w.units_mut().insert_unit(unit, false)
        };
        let (old_id, old) = animal(6.);
        let (_, leader) = animal(1.);
        let (_, near) = animal(3.);
        let (_, far) = animal(12.);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(
            &[(7, old.raw_u64()), (8, leader.raw_u64()), (9, near.raw_u64()), (10, far.raw_u64())],
            false,
        );
        let (_, hunter) = w.areas_mut().alloc_herd(9);
        let (_, prey) = w.areas_mut().alloc_herd(9);
        let record = w.areas_mut().herd_fields_mut(prey).unwrap();
        record.mAnimalID = 2;
        record.mAnimal = 1;
        record.mContinent = 4;
        record.mLists.units = vec![10];
        let mut player = Box::new(crate::world::Player::new());
        player.lists.get_or_insert_default()[PlayerList::Herds] = vec![prey.raw_u64()];
        let fields = crate::cp::herd::EeHerdFields {
            mPlayer: w.name_player(&mut player).raw_u64(),
            mLeader: 8,
            mTarget: 7,
            mAnimalID: 1,
            mContinent: 4,
            ..Default::default()
        };
        w.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let data = w.data().clone();
        let start =
            || TargetSearch::Begin { hunter: Some(hunter), fields: &fields, data: &data, query: TargetQuery::Prey };
        w.units_mut().set_holders(old_id, 2);
        let Break((first, notes)) = start().apply_in(&mut w) else { panic!("retained target") };
        notes.commit();
        assert_eq!(first, Targets::Prey(Some(far)));
        let Continue((release, region)) = start().apply_in(&mut w) else { panic!("last holder") };
        drop(release);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(
            &[(8, far.raw_u64()), (9, near.raw_u64()), (10, far.raw_u64())],
            false,
        );
        w.areas_mut().herd_fields_mut(prey).unwrap().mLists.units = vec![10, 9];
        let Break((second, notes)) = TargetSearch::Resume(region).apply_in(&mut w) else { panic!("resume once") };
        notes.commit();
        assert_eq!(second, Targets::Prey(Some(near)));
        let ship = TargetSearch::Begin {
            hunter: Some(hunter),
            fields: &fields,
            data: &data,
            query: TargetQuery::Ships(ShipSearch::Hunt),
        };
        assert!(matches!(ship.apply_in(&mut w), Break((Targets::Keep, _))));
    }

    #[test]
    fn join_and_retaliation_read_the_live_roster_before_callbacks() {
        let mut w = crate::World::new();
        let key = crate::ids::ClassId::new(3);
        let mut class = crate::world::UnitClass::new();
        class.fields.mFamily = 0;
        class.fields.mIsFlare = false;
        let class = w.unit_classes_mut().insert(key, class);
        w.unit_classes_mut().damage =
            crate::combat::damage_table::DamageTables::build(&[[100; crate::combat::DAMAGE_COLUMNS]], 1., 1., 1.);
        let mut attacker = Box::new(crate::world::Unit::new(true));
        attacker.unit.mUnitClass = Some(key);
        attacker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (attacker, target) = w.units_mut().insert_unit(attacker, false);
        let mut animal = Box::new(crate::world::Unit::new(true));
        animal.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        animal.complex.mLastAttacker = Some(attacker);
        animal.rts.mTileX = 4;
        animal.rts.mTileY = 5;
        let (_, unit) = w.units_mut().insert_unit(animal, false);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, unit.raw_u64())], false);
        let ids = &[7, 8];
        let (tiles, mut member) = GrazeTimers::Joined { unit, time: 456, ids }.apply_in(&mut w).unwrap();
        assert_eq!((member.graze_time, member.last_attacker), (456, Some(target)));
        assert_eq!(tiles, [crate::cp::herd::EeHerdPoint::default(), crate::cp::herd::EeHerdPoint::new(4, 5)]);
        member.attack = 0;
        assert_eq!(counter_attack(&w, &member, ids), None);
        member.attack = 1;
        member.ammo_type = 0;
        assert_eq!(counter_attack(&w, &member, ids), Some((target, vec![Some(unit), None])));
        w.unit_classes_mut().by_handle_mut(class).unwrap().fields.mIsFlare = true;
        assert_eq!(counter_attack(&w, &member, ids), None);
    }

    #[test]
    fn a_member_edit_targets_the_herd_selected_before_the_callback() {
        use crate::astar::objects::AreaEdit;
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let owner: &dyn GameWorld = &TestOwner::default();
        let (unit, first, second) = owner.update(|world| {
            let first = world.areas_mut().alloc_herd(9).1;
            let second = world.areas_mut().alloc_herd(9).1;
            let mut animal = Box::new(crate::world::Unit::new(true));
            animal.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            animal.complex.mHerd = Some(first);
            (world.units_mut().insert_unit(animal, false).1, first, second)
        });
        owner.update(|sim_world| {
            AreaEdit::run_phase(
                owner,
                |w| member_edit(w, unit),
                |_, herd, _, _| std::ops::ControlFlow::Continue(herd),
                |fields, herd, _sim_world| {
                    assert_eq!(herd, Some(first));
                    {
                        let world = &mut *_sim_world;
                        world.units_mut().get_by_handle_mut(unit).unwrap().complex.mHerd = Some(second)
                    }
                    fields.mState = 7;
                },
                sim_world,
            )
        });
        owner.inspect(|world| {
            assert_eq!(world.areas().herd_fields(first).unwrap().mState, 7);
            assert_ne!(world.areas().herd_fields(second).unwrap().mState, 7);
            assert!(matches!(member_edit(world, unit), AreaEdit::Update(h) if h == Some(second)));
            assert!(matches!(member_edit(world, UnitHandle::fixture(usize::MAX)), AreaEdit::Update(None)));
        });
    }

    #[test]
    fn leaving_checks_the_live_queue_and_floors_negative_coordinates() {
        use crate::cp::herd::ExitState;
        use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
        let mut w = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        w.install_map(map);
        let mut animal = Box::new(crate::world::Unit::new(true));
        animal.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        animal.physical_model.location.m[0][3] = 0.5;
        animal.physical_model.location.m[1][3] = 0.5;
        let goal = w.goals_mut().alloc(GOAL_LOCATION, false, 0);
        let other = w.goals_mut().alloc(2, false, 0);
        animal.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![Some(goal), None, Some(other)],
            ..Default::default()
        }));
        let (id, unit) = w.units_mut().insert_unit(animal, false);
        assert_eq!(exit_state_in(&w, Some(unit)), ExitState::NeedsGoal);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, unit.raw_u64())], false);
        let mut walk = crate::cp::herd::ExitWalk::new(&[7, 7]);
        assert_eq!(walk.next_unit(&w), Some(Some(unit)));
        let location = EeUnitsLocationGoal { location: [-0.25, 0.5, 0.], ..Default::default() };
        w.goals_mut().set_kind_state(goal, crate::world::GoalKind::Location(location));
        assert_eq!(exit_state_in(&w, Some(unit)), ExitState::HeadingOut);
        assert_eq!(walk.next_unit(&w), None);
        assert!(!walk.all_outside);
        w.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = -0.1;
        assert_eq!(exit_state_in(&w, Some(unit)), ExitState::Outside);
    }

    #[test]
    fn birth_and_growth_read_the_post_callback_records() {
        let mut w = crate::World::new();
        let species = ee_data::tables::EeDataAnimalFields { mUnitType: 3, mNewbornGrowth: 0.25, ..Default::default() };
        std::sync::Arc::make_mut(&mut w.data).animals = vec![(species, 0)];
        let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(3), crate::world::UnitClass::new());
        let mut mother = Box::new(crate::world::Unit::new(true));
        mother.rts.mTileX = 8;
        mother.rts.mTileY = 4;
        let (id, parent) = w.units_mut().insert_unit(mother, false);
        assert!(Birth { parent, animal: 0 }.select_in(&w).is_none());
        let plan = Birth { parent, animal: 1 }.select_in(&w).unwrap();
        assert_eq!((plan.class, plan.tile, plan.player, plan.growth), (Some(class), [8, 4], 0, 0.25));
        let mut child = Box::new(crate::world::Unit::new(true));
        child.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        assert!(!is_newborn_animal(&child));
        child.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        child.complex.mHolder = Some(id);
        child.complex.mGrowth = 1.0;
        let (child, young) = w.units_mut().insert_unit(child, false);
        assert!(is_newborn_animal(w.units().get(child).unwrap()));
        w.unit_classes_mut().by_handle_mut(class).unwrap().fields.mTargetSearchInterval = 37;
        let initialized =
            Newborn { class: Some(class), created: Some(young), growth: plan.growth, now: u32::MAX }.apply_in(&mut w);
        assert_eq!(initialized, Some(young));
        let fields = &w.units().get(child).unwrap().complex;
        assert_eq!((fields.mGrowTime, fields.mTargetSearchTimer), (3999, 37));
        assert_eq!((fields.mGrowth, fields.mHolder), (plan.growth, Some(id)));
    }

    #[test]
    fn only_chase_keeps_the_circle_and_moves_never_request_a_draw() {
        use crate::cp::herd::Formation;
        use crate::formations::units::{formation_dereference_in, formation_fields_in};
        let mut w = crate::World::new();
        let center = ee_base::math::types::Ge3DPoint { x: 5.0, y: 7.0, z: 9.0 };
        let session = w.shared.clone();
        let seed = w.gameplay_seed();
        for tile in [[-1, -1], [5, 7]] {
            let movement = CirclePlacement::Start(Formation::MoveTo { tile, continent: 0, radius: 2.0 }, &[], &session);
            assert!(movement.apply_in(&mut w).is_break());
            assert!(w.formations.is_empty());
        }
        let mut animal = Box::new(crate::world::Unit::new(true));
        let class_id = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.mOuterCollisionSphere = 0.5;
        w.unit_classes_mut().insert(class_id, class);
        animal.unit.mUnitClass = Some(class_id);
        let m = &mut animal.physical_model.location.m;
        m[0][3] = center.x;
        m[1][3] = center.y;
        m[2][3] = center.z;
        animal.complex.mGrazeTime = 37;
        let (id, target) = w.units_mut().insert_unit(animal, false);
        let holders = w.units().holders(id).unwrap();
        assert_eq!(JoinHerd { unit: target, herd: Some(HerdHandle::fixture(42)) }.apply_in(&mut w), (false, 37));
        assert_eq!(w.units().holders(id), Some(holders + 1));
        assert_eq!(w.units().get(id).unwrap().complex.mHerd, Some(HerdHandle::fixture(42)));
        assert_eq!(w.gameplay_seed(), seed);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, target.raw_u64())], false);
        let quiet = CirclePlacement::Start(Formation::Surround { target }, &[7], &session);
        let (members, slots) = quiet.apply_in(&mut w).break_value().unwrap();
        assert_eq!(members, [Some(target)]);
        assert_eq!(slots.len(), 1);
        let mut expected = ee_base::random::RandomStream::default();
        expected.set_seed(seed);
        expected.generate();
        assert_eq!(w.gameplay_seed(), expected.seed());
        let foreign = crate::World::new().shared.clone();
        let stale = CirclePlacement::Start(Formation::Surround { target }, &[7], &foreign);
        let deferred = stale.apply_in(&mut w).continue_value().unwrap();
        assert_eq!(w.gameplay_seed(), expected.seed());
        formation_dereference_in(&mut w, deferred.handle);
        w.observe_draws(|_, _| panic!("draw inside placement"));
        for (plan, keep) in [(Formation::Surround { target }, false), (Formation::Chase { target_id: 7 }, true)] {
            w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, target.raw_u64())], false);
            let start = CirclePlacement::Start(plan, &[7], &session);
            let pending = start.apply_in(&mut w).continue_value().unwrap();
            let circle = pending.handle;
            assert_eq!(pending.retain, keep);
            assert_eq!(formation_fields_in(&w, circle).mCenter, [5.0, 7.0, 9.0]);
            assert_eq!(formation_fields_in(&w, circle).mMinRadius, 0.5);
            // Do not resolve member IDs again after yielding for the draw.
            w.unit_ids = Default::default();
            let (members, slots) = CirclePlacement::Resume(pending, 1.75).apply_in(&mut w).break_value().unwrap();
            assert_eq!(members, [Some(target)]);
            assert_eq!(slots.len(), 1);
            if keep {
                assert_eq!(formation_fields_in(&w, circle).mMinRadius, 1.75);
                formation_dereference_in(&mut w, circle);
            }
            assert!(w.formations.is_empty());
        }
    }

    #[test]
    fn native_missing_leader_uses_finished_hp_and_keeps_first_tie_and_saved_leader() {
        let mut world = crate::World::new();
        let mut data = ee_data::tables::SimulationData::default();
        data.animals.push((ee_data::tables::EeDataAnimalFields { mHasLeader: true, ..Default::default() }, 0));
        world.install_data(std::sync::Arc::new(data));
        let (_, herd) = world.areas_mut().alloc_herd(AREA_KIND_HERD);
        let fields = world.areas_mut().herd_fields_mut(herd).unwrap();
        fields.mLeader = crate::cp::herd::NO_UNIT;
        fields.mAnimal = 1;
        fields.mLists.units = vec![31, 18, 9];
        let [weak, first, tied] = [(31, 1.0f32, 10), (18, 0.5, 80), (9, 1.0, 40)].map(|(id, fraction, max)| {
            let mut member = Box::new(crate::world::Unit::new(true));
            member.rts.mUnitID = id;
            member.unit.mHitPoints = fraction.to_bits() as i32;
            crate::units::unit_load::finish_hit_points(&mut member.unit, max);
            let (key, handle) = world.units_mut().insert_unit(member, false);
            world.unit_ids.register(id, handle.raw());
            key
        });
        let before = world.units().holders(first).unwrap();
        elect_native_leader(&mut world, herd).unwrap();
        world.units_mut().get_mut(tied).unwrap().unit.mHitPoints = 100;
        elect_native_leader(&mut world, herd).unwrap();
        assert_eq!(world.areas().herd_fields(herd).unwrap().mLeader, 18);
        assert_eq!(world.units().holders(first), Some(before + 1));
        assert_eq!(world.units().holders(weak), Some(before));
        assert_eq!(world.units().holders(tied), Some(before));
    }

    #[test]
    fn native_herd_restores_saved_territory_and_each_member_hold() {
        use crate::cp::herd::{EeHerdFields, EeHerdPoint};
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(0).unwrap();
        let mut member = Box::new(crate::world::Unit::new(true));
        member.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        member.rts.mUnitID = 17;
        member.complex.mGrowth = 0.5;
        let (key, handle) = world.units_mut().insert_unit(member, false);
        world.unit_ids.register(17, handle.raw());
        let mut player = Box::new(crate::world::Player::new());
        player.buckets[17].first = handle.raw();
        player.buckets[17].count = 1;
        world.set_player(slot, player);
        let before = world.units().holders(key).unwrap();
        let mut saved = EeHerdFields { mLeader: 17, mTarget: 17, mContinent: 4, ..Default::default() };
        saved.mLists.units = vec![17, 42];
        saved.mLists.loaded_tiles = Some(vec![EeHerdPoint::new(5, 6), EeHerdPoint::new(6, 6)]);
        let area = stage_native(&mut world, &saved).unwrap();
        assert_eq!(crate::astar::cm_io::area_tile_count_in(&world, area), 2);
        link_native(&mut world, area).unwrap();
        let herd = world.areas().herd_fields(area).unwrap();
        assert!(herd.mIsActive);
        assert_eq!(herd.mLists.units, [17]);
        assert_eq!((herd.mLeader, herd.mTarget, herd.mNumYoung, herd.mContinent), (17, 17, 1, 4));
        assert_eq!(herd.mPlayer, world.player_handle(slot));
        assert_eq!(world.units().holders(key), Some(before + 3));
        assert_eq!(world.units().get(key).unwrap().complex.mHerd, Some(area));
    }

    #[test]
    fn roster_repair_resolves_player_and_drops_missing_members_before_media() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::from_index(2).unwrap();
        world.set_player(slot, Box::new(crate::world::Player::new()));
        let mut data = ee_data::tables::SimulationData::default();
        data.animals.push((ee_data::tables::EeDataAnimalFields { mHerdRadius: 9, ..Default::default() }, 0));
        world.install_data(std::sync::Arc::new(data));
        let mut f = crate::cp::herd::EeHerdFields { mPlayer: 2, mAnimal: 0, mLeader: 42, ..Default::default() };
        f.mLists.units = vec![42, u32::MAX, 13];
        restore_roster(&mut world, Some(HerdHandle::fixture(37)), &mut f);
        assert_eq!(f.mPlayer, world.player_handle(slot));
        assert_eq!((f.mAnimal, f.mRadiusSquared, f.mLeader), (1, 81, u32::MAX));
        assert!(f.mLists.units.is_empty());
    }

    #[test]
    fn saved_member_selection_observes_shadowing_and_retains_empty_slots() {
        let mut w = crate::World::new();
        let (_, prior) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        let (_, current) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        assert_eq!(RestoredMember(42).select_in(&w), None);
        let generations = [(42, prior.raw_u64()), (42, current.raw_u64())];
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&generations, false);
        let mut fields = crate::cp::herd::EeHerdFields { mLeader: u32::MAX, ..Default::default() };
        fields.mLists.units = vec![42, 7];
        let search = PreySearch::begin(&w, None, &fields, w.data());
        assert_eq!(search.leader, Some(current));
        w.units_mut().get_by_handle_mut(current).unwrap().unit.mHitPoints = 47;
        w.units_mut().get_by_handle_mut(prior).unwrap().unit.mHitPoints = 16;
        let member = |world: &crate::World| super::super::herd::Member::from(SavedMember(42).select_in(world).unwrap());
        assert_eq!(member(&w).hit_points, 47);
        let ids = [0xffff_ffff, 42, 7, 42];
        assert_eq!(HerdMembers(&ids).select_in(&w), Some(vec![None, Some(current), None, Some(current)]));
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&generations, true);
        assert_eq!(HerdMembers(&ids).select_in(&w), Some(vec![None, Some(prior), None, Some(prior)]));
        assert_eq!(member(&w).hit_points, 16);
        assert_eq!(search.leader, Some(current));
        assert!(search.herds.is_empty());
        assert_eq!(PreySearch::begin(&w, None, &fields, w.data()).leader, Some(prior));
        let (_, hunter) = w.areas_mut().alloc_herd(9);
        let (_, prey) = w.areas_mut().alloc_herd(9);
        w.areas_mut().herd_fields_mut(prey).unwrap().mLists.units = ids.to_vec();
        let (members, measurements) = NearestPrey { hunter: Some(hunter), herds: &[prey] }.select_in(&w).unwrap();
        measurements.commit();
        assert_eq!(members, [None, Some(prior), None, Some(prior)]);
    }

    #[test]
    fn tile_checks_keep_prepend_order_and_exempt_held_members() {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.mTerrainTypes[3] = true;
        class.fields.mAttack = 17;
        w.unit_classes_mut().insert(cid, class);
        let mut mover = Box::new(crate::world::Unit::new(true));
        mover.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        mover.rts.mUnitID = 41;
        mover.unit.mUnitClass = Some(cid);
        let (id, handle) = w.units_mut().insert_unit(mover, false);
        let (other, member) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        w.units_mut().get_mut(other).unwrap().unit.mComplexUnit = Some(other);
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        let tile = map.tile_mut(0, 0).unwrap();
        tile.set_terrain_type(3);
        tile.add_unit_raw(0);
        tile.add_unit_raw(member.raw_u64());
        w.install_map(map);
        let pos = crate::ids::TilePos::new(0, 0);
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(42, member.raw_u64())], false);
        assert_eq!(
            stand_nodes(&w, w.units().get(id).unwrap(), pos, &[42]).map(|nodes| nodes.collect::<Vec<_>>()),
            Some(vec![(Some(member), true), (None, false)])
        );
        w.units_mut().get_mut(other).unwrap().complex.mHolder = Some(id);
        assert_eq!(
            stand_nodes(&w, w.units().get(id).unwrap(), pos, &[42]).map(|nodes| nodes.collect::<Vec<_>>()),
            Some(vec![(Some(member), false), (None, false)])
        );
        w.map_mut().unwrap().tile_mut(0, 0).unwrap().set_terrain_type(2);
        assert_eq!(
            stand_nodes(&w, w.units().get(id).unwrap(), pos, &[42]).map(|nodes| nodes.collect::<Vec<_>>()),
            None
        );
        w.units_mut().get_mut(id).unwrap().complex.mLastAttacker = Some(other);
        let mut info = crate::cp::herd::EeHerdUnit::default();
        unit_record(&w, crate::world::UnitView::from_world_handle(&w, handle).unwrap(), &mut info);
        assert_eq!((info.unit_id, info.attack, info.last_attacker), (41, 17, Some(member)));
    }

    fn boat() -> FilterUnit {
        FilterUnit { on_map: true, domains: 4, unit_type: 0x6c, category: 1, player_id: 2, hit_points: 5 }
    }

    #[test]
    fn the_filter_takes_living_sea_units_of_its_kind() {
        let b = boat();
        assert!(herd_filter(true, false, 0, &b, || unreachable!(), || unreachable!()));
        assert!(herd_filter(true, false, 0, &FilterUnit { unit_type: 0xd3, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { unit_type: 0x6e, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { domains: 1, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { on_map: false, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { hit_points: 0, ..b }, || 0, || 0));
        // not huntable: any non-gaia ship but submarines and sea animals
        assert!(herd_filter(false, false, 0, &FilterUnit { unit_type: 9, ..b }, || 0, || 0));
        assert!(!herd_filter(false, false, 0, &FilterUnit { player_id: 0, ..b }, || 0, || 0));
        assert!(!herd_filter(false, false, 0, &FilterUnit { category: 0x1b, ..b }, || 0, || 0));
    }

    #[test]
    fn the_filter_asks_the_continent_and_the_waypoints_only_when_needed() {
        let b = boat();
        assert!(herd_filter(true, true, 3, &b, || 3, || 2));
        assert!(!herd_filter(true, true, 3, &b, || 4, || unreachable!()));
        assert!(!herd_filter(true, true, 0, &b, || unreachable!(), || 1));
    }
}
