//! Live area queries and herd actions. Unit reads return owned facts so goals,
//! formations and births can reenter the simulation after the borrow ends.

use crate::astar::kinds::{AreaType, ContinentCategory};
use crate::ids::{AreaRef, ClassId, HerdHandle, SavedUnitId, UnitClassHandle, UnitHandle};
#[cfg(not(test))]
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use ee_data::known;

/// What the herd's unit filter reads of a unit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FilterUnit {
    pub on_map: bool,
    pub domains: Domains,
    pub unit_type: ClassId,
    /// `None`: no class
    pub category: Option<EEUnitCategory>,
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
    if !u.domains.has(Domains::SEA) || !u.on_map {
        return false;
    }
    let kind = if huntable {
        u.unit_type >= known::unit::S02_FISHING_BOAT_STONE
            && (u.unit_type <= known::unit::S04_FISHING_BOAT_BRONZE
                || u.unit_type == known::unit::S11_FISHING_BOAT_MODERN)
    } else {
        !matches!(
            u.category,
            Some(EEUnitCategory::kUnitCategorySubmergedNaval | EEUnitCategory::kUnitCategorySeaAnimal)
        ) && u.player_id != 0
    };
    kind && (continent == 0 || unit_continent() == continent) && (!moving || waypoints() > 1) && u.hit_points > 0
}

use super::Selection;
use crate::astar::area_continent::Measurements;
use crate::units::player::PlayerMutation;
use crate::units::rec::order_terrain;

/// Saved herd IDs can resolve to shadowed units during reload. Missing IDs
/// keep their place, including when a prey list is read after releasing a target.
struct SavedMember(Option<SavedUnitId>);

impl Selection for SavedMember {
    type Matched<'w> = &'w crate::world::Unit;
    fn select_in(self, w: &crate::World) -> Option<Self::Matched<'_>> {
        crate::units::ffi::resolve_unit_in(w, self.0?.raw())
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
            tile: unit.rts.tile_or_far().into(),
            hit_points: unit.unit.hit_points,
            herd: unit.complex.herd,
            growth: unit.complex.growth,
            has_goal: unit.complex.goal_state.is_some(),
            waypoints: unit.waypoints.as_deref().map_or(0, |path| path.len()),
        }
    }
}

struct HerdMembers<'a>(&'a [Option<SavedUnitId>]);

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
        let leader = SavedMember(fields.leader)
            .handle_in(world)
            .or_else(|| fields.lists.units.first().and_then(|&id| SavedMember(id).handle_in(world)));
        let mut herds = Vec::new();
        if let Some(owner) = fields.player.live().and_then(|p| super::Owner::Installed(p).select_in(world)) {
            let p = crate::world::PlayerView::from_player(owner);
            for &handle in p.herds().iter().rev() {
                if handle == hunter {
                    continue;
                }
                let handle = handle.expect("live herd fields");
                let herd = world.areas().herd_fields(handle).expect("live herd fields");
                if herd.animal_id != fields.animal_id
                    && herd.animal != 0
                    && !data.animal_fields(herd.animal).unwrap_or_default().is_predator
                    && herd.continent == fields.continent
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
                let ids = &w.areas().herd_fields(herd).expect("live herd fields").lists.units;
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
    EeHerdRect { bottom: b.bottom, left: b.left, right: b.right, top: b.top }
}

fn continent(w: &crate::World, id: u16) -> Option<(Option<ContinentCategory>, EeHerdRect)> {
    let r = order_terrain(w)?;
    let c = r.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize)?;
    let cat = w.areas().continent(c).and_then(|co| co.rec.category);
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
    let EeHerdRect { bottom, left, right, top } = rect;
    let Some(cm) = order_terrain(world) else {
        return Vec::new();
    };
    let mut units = Vec::new();
    grid.visit_units(crate::units::uu_tiles::TileRect { left, top, right, bottom }, |w, v, x, y| {
        let c = v.class_in(w);
        let facts = FilterUnit {
            on_map: (x as u32) < cm.width && (y as u32) < cm.height,
            domains: c.map_or(Domains::NONE, |c| c.domains()),
            unit_type: c.map(|c| c.unit_type()).unwrap_or_default(),
            category: c.map(|c| c.category()),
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
    Grazers(&'a [Option<SavedUnitId>]),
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
                    TargetQuery::Rest => return Break(Region::Grazers(&fields.lists.units).scan(world)),
                    TargetQuery::Disengage => Region::Grazers(&fields.lists.units),
                    TargetQuery::Ships(search) => {
                        let Some((Some(ContinentCategory::Water), bounds)) = continent(world, fields.continent) else {
                            return Break((Targets::Keep, Measurements::default()));
                        };
                        Region::Ships { search, continent: fields.continent, bounds }
                    }
                    TargetQuery::Prey => {
                        Region::Prey { hunter, search: PreySearch::begin(world, hunter, fields, data) }
                    }
                };
                let Some(old) = SavedMember(fields.target).select_in(world) else {
                    return Break(region.scan(world));
                };
                if matches!(&region, Region::Ships { search: ShipSearch::Chase, .. })
                    && ShipSearch::Chase.keep_target(&super::herd::Member::from(old))
                {
                    return Break((Targets::Keep, Measurements::default()));
                }
                let old = old.key();
                (region, crate::units::FinalRelease::take(world, old))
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
    let herd = super::read_unit_in(world, unit, |_, u| u.complex_fields().herd).flatten();
    crate::astar::objects::AreaEdit::Update(herd)
}

/// Check occupants in tile order. Passability and herd ownership are pure
/// record queries, so neither needs to release the tile or copy its unit list.
fn stand_nodes<'a>(
    w: &'a crate::World,
    mover: &crate::world::Unit,
    pos: crate::ids::TilePos,
    members: &[Option<SavedUnitId>],
) -> Option<impl Iterator<Item = (Option<UnitHandle>, bool)> + 'a> {
    let tile = w.map()?.tile_at_pos(pos)?;
    let units = w.units();
    let handle = mover.key();
    let class = w.class(mover.unit.unit_class?)?;
    let stats = w.upgrade(mover.unit.stats);
    if !crate::units::cls_answers::can_move_on_terrain(&class.fields, stats.map(|s| &s.fields), tile.terrain_type()) {
        return None;
    }
    let key_of = |id: Option<crate::ids::UnitId>| id.and_then(|id| units.key_of(id));
    let holder = key_of(mover.complex.holder);
    let members = HerdMembers(members).select_in(w)?;
    Some(tile.units().iter().map(move |&node| {
        let Some(unit) = units.get_by_handle(node) else { return (None, false) };
        let owner = unit.unit.complex_unit.and_then(|id| units.get(id));
        let blocked = owner
            .is_some_and(|o| holder != o.key() && members.contains(&o.key()) && key_of(o.complex.holder) != handle);
        (Some(node), blocked)
    }))
}

/// Resolve all linked records through the same owner, including model and waypoints.
fn unit_record(w: &crate::World, u: crate::world::UnitView<'_>, r: &mut super::herd::EeHerdUnit) {
    let c = u.complex_fields();
    let stats = w.upgrade(u.unit_fields().stats);
    r.saved = SavedUnitId::from_record(u.id() as i32);
    r.tile = u.rts_fields().tile_or_far().into();
    r.hit_points = u.unit_fields().hit_points;
    r.growth = c.growth;
    r.graze_time = c.graze_time;
    r.grow_time = c.grow_time;
    r.command = u.command_type();
    r.waypoints = u.waypoint_count() as i64;
    r.held = c.held_units.len() as i64;
    r.holder = c.holder.and_then(|id| w.units().key_of(id));
    r.herd = c.herd;
    r.herd_animal = w.areas().herd_fields(r.herd).map(|h| h.animal);
    r.player = u.player_in(w).map(|p| p.key());
    r.last_attacker = c.last_attacker.and_then(|id| w.units().key_of(id));
    if let Some(k) = u.class_in(w) {
        let f = &k.unit_class().fields;
        r.attack = f.attack;
        r.ammo_type = f.ammo_type;
        r.animal_id = f.animal_id;
    }
    r.disabled = c.is_disabled;
    r.initialized = stats.is_some_and(|s| s.fields.is_initialized);
    r.has_goal = c.goal_state.is_some();
    r.regrowing = c.is_regrowing;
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
        unit.complex.herd = self.herd;
        let graze_time = unit.complex.graze_time;
        let stats = unit.unit.stats;
        (w.upgrade(stats).is_some_and(|s| s.fields.is_initialized), graze_time)
    }
}

impl PlayerMutation for GrazeTimers<'_> {
    type Output = Option<(Vec<super::herd::EeHerdPoint>, super::herd::EeHerdUnit)>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let (unit, ids) = match self {
            Self::Set { units, time } => {
                for &handle in units.iter().rev() {
                    if let Some(u) = world.units_mut().get_by_handle_mut(handle) {
                        u.complex.graze_time = time;
                    }
                }
                return None;
            }
            Self::Joined { unit, time, ids } => {
                if let Some(u) = world.units_mut().get_by_handle_mut(unit) {
                    u.complex.graze_time = time;
                }
                (unit, ids)
            }
        };
        let tiles = ids
            .iter()
            .rev()
            .map(|&id| {
                let handle = SavedMember(id).handle_in(world);
                super::read_unit_in(world, handle, |_, u| u.rts_fields().tile_or_far().into()).unwrap_or_default()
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

fn within_range(w: &crate::World, herd: HerdHandle, [x, y]: [i32; 2], continent: u16, radius_squared: i32) -> bool {
    use crate::astar::continent_grid::TilePoint;
    let id = order_terrain(w).map_or(0, |r| r.continent_id_at_in(w, TilePoint { x, y }));
    if id != continent && continent != 0 {
        return false;
    }
    let point = TilePoint::new(x, y);
    let inside = crate::astar::area_ops::hull_contains_in(w, herd, point);
    super::herd::within_radius([x, y], radius_squared, inside, || {
        crate::astar::area_ops::closest_in(w, herd, point).map(|p| (p.x, p.y)).unwrap_or_default()
    })
}

pub(crate) fn can_join(world: &crate::World, herd: HerdHandle, u: &super::herd::EeHerdUnit) -> bool {
    let Some(fields) = world.areas().herd_fields(herd) else { return false };
    if !fields.has_room_for(u) {
        return false;
    }
    if crate::astar::objects::area_ref_in(world.areas(), world.towns(), herd).is_none_or(|a| a.tiles.set.size() == 0)
        || within_range(world, herd, [u.tile.x, u.tile.y], fields.continent, fields.radius_squared)
    {
        return true;
    }

    // A grazing parent can cross the herd's original region boundary. Rejecting its
    // young there starts another breeding herd and leaves the parent's slot open.
    let Some(parent) = world.units().get_by_handle(u.holder) else { return false };
    let Some(id) = SavedUnitId::from_record(parent.rts.unit_id as i32) else { return false };
    if u.growth >= 1.0
        || !parent.rts.is_valid
        || parent.complex.herd != Some(herd)
        || !fields.lists.units.contains(&Some(id))
    {
        return false;
    }
    world
        .units()
        .id_of_handle(SavedMember(u.saved).handle_in(world))
        .is_some_and(|child| parent.complex.held_units.contains(&Some(child)))
}

fn vulnerable(w: &crate::World, u: crate::world::UnitView<'_>, ammo: i32) -> bool {
    u.class_in(w).is_some_and(|c| {
        let fields = &c.unit_class().fields;
        !fields.is_flare && w.unit_classes().damage_factor(fields.family, ammo) > 0.0
    })
}

/// The attacker, and the whole herd's roster from before the first attack goal.
pub(super) fn counter_attack(
    world: &crate::World,
    member: &super::herd::EeHerdUnit,
    ids: &[Option<SavedUnitId>],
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
struct RestoredMember(SavedUnitId);

impl Selection for RestoredMember {
    type Matched<'w> = SavedUnitId;

    fn select_in(self, world: &crate::World) -> Option<SavedUnitId> {
        if crate::world::WorldView::from_world(world).is_none() {
            // Native setup has installed the same player buckets, but has
            // no published RTS header to index them through.
            let slot = self.0.player()?;
            let bucket = world.player(slot)?.buckets[self.0.raw() as usize & 0x7f];
            let handle = crate::units::player_units::find_bucket_unit(world.units(), bucket, self.0.raw());
            let unit = world.units().get_by_handle(handle)?;
            return unit.rts.object_kind.is_complex().then_some(self.0);
        }
        let handle = crate::units::player_units::UnitQuery::WorldComplex(self.0.raw()).resolve(world)?;
        SavedUnitId::from_record(world.units().get_by_handle(handle)?.rts.unit_id as i32)
    }
}

fn restore_link(world: &mut crate::World, saved: Option<SavedUnitId>, herd: Option<HerdHandle>) -> Option<SavedUnitId> {
    let id = RestoredMember(saved?).select_in(world)?;
    if let Some(key) = SavedMember(Some(id)).handle_in(world).and_then(|h| world.units().id_of_handle(h)) {
        let _ = world.units_mut().add_holder(key);
        if herd.is_some() {
            world.units_mut().get_mut(key).unwrap().complex.herd = herd;
        }
    }
    Some(id)
}

/// The unit holder increment and the herd link have no callbacks. Restore
/// in reverse order, retaining the leader's separate reference last.
pub(super) fn restore_roster(world: &mut crate::World, herd: Option<HerdHandle>, f: &mut super::herd::EeHerdFields) {
    f.player = crate::units::obj_fields::ImageLink::to(
        super::Owner::Slot(f.player.saved()).select_in(world).and_then(|p| p.key()),
    );
    f.animal = world.data().animal_handle(f.animal as i32);
    let animal = world.data().animal_fields(f.animal);
    if let Some(a) = animal {
        f.radius_squared = a.herd_radius.wrapping_mul(a.herd_radius);
    }
    for saved in f.lists.units.iter_mut().rev() {
        *saved = restore_link(world, *saved, herd);
    }
    f.lists.units.retain(|&id| SavedMember(id).handle_in(world).is_some());
    if let Some(unit) = f.lists.units.first().and_then(|&id| SavedMember(id).select_in(world)) {
        let actual = unit.unit.unit_class.and_then(|id| world.class(id)).map_or(0, |c| c.fields.animal_id);
        if animal.is_none_or(|a| a.animal_id != actual) {
            f.animal = world.data().animal_handle(actual);
        }
    }
    f.leader = restore_link(world, f.leader, None);
}

/// Current native saves carry the exact tiles. Rebuild the hull before
/// restoring its serial. Keep the saved territory, without a margin draw.
pub(crate) fn stage_native(
    world: &mut crate::World,
    saved: &super::herd::EeHerdFields,
) -> Result<HerdHandle, &'static str> {
    let tiles = saved.lists.loaded_tiles.as_deref().ok_or("missing native herd tiles")?;
    let points: Vec<_> = tiles.iter().map(|p| crate::astar::continent_grid::TilePoint { x: p.x, y: p.y }).collect();
    let (_, handle) = world.areas_mut().alloc_herd(AreaType::Herd);
    let fields = world.areas_mut().herd_fields_mut(handle).unwrap();
    fields.clone_from(saved);
    fields.is_active = true; // Clear before Load, not serialized
    fields.lists.loaded_tiles = None;
    crate::astar::cm_host::area_create_in(world, handle, &points);
    Ok(handle)
}

/// Restore the same distinct
/// holders as RepairPointers, including the separate leader and prey links.
pub(crate) fn link_native(world: &mut crate::World, handle: HerdHandle) -> Result<(), &'static str> {
    let mut fields = std::mem::take(world.areas_mut().herd_fields_mut(handle).ok_or("missing native herd")?);
    restore_roster(world, Some(handle), &mut fields);
    fields.target = restore_link(world, fields.target, None);
    fields.num_young = fields
        .lists
        .units
        .iter()
        .filter_map(|&id| SavedMember(id).select_in(world))
        .filter(|u| u.complex.growth < 1.0)
        .count() as i32;
    *world.areas_mut().herd_fields_mut(handle).unwrap() = fields;
    Ok(())
}

/// Missing leaders can only be elected after FinishLoad converts each
/// saved fraction using that member's upgraded maximum hit points.
pub(crate) fn elect_native_leader(world: &mut crate::World, herd: HerdHandle) -> Result<(), &'static str> {
    let fields = world.areas().herd_fields(herd).ok_or("missing native herd")?;
    if fields.leader.is_some() || !world.data().animal_fields(fields.animal).is_some_and(|a| a.has_leader) {
        return Ok(());
    }
    let best = super::herd::leader_candidate(
        fields
            .lists
            .units
            .iter()
            .map(|&id| SavedMember(id).select_in(world).map(super::herd::Member::from).unwrap_or_default()),
    );
    if let Some(best) = best {
        let key = world.units().id_of_handle(best).ok_or("missing native herd leader")?;
        let id = world.units().get(key).unwrap().rts.unit_id;
        world.units_mut().add_holder(key).ok_or("missing native herd leader")?;
        world.areas_mut().herd_fields_mut(herd).unwrap().leader = SavedUnitId::from_record(id as i32);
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
        (fields.num_young != 0).then_some(Self { remaining: fields.lists.units.len(), young: 0, clearing: None })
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
                let holder = world.units_mut().get_mut(child).and_then(|unit| unit.complex.holder.take());
                if let Some(handle) = holder.and_then(|id| world.units().key_of(id)) {
                    if let Some(release) = FinalRelease::take(world, Some(handle)) {
                        return Some(release);
                    }
                }
            }
            self.remaining = self.remaining.checked_sub(1)?;
            let saved = fields.lists.units[self.remaining];
            let Some(child) = SavedMember(saved).handle_in(world).and_then(|u| world.units().id_of_handle(u)) else {
                // An unresolved roster entry read as the default zero-growth unit.
                self.young = self.young.wrapping_add(1);
                continue;
            };
            let cx = &world.units().get(child).unwrap().complex;
            let initial = cx.growth;
            if initial.is_nan() || initial >= 1.0 {
                continue;
            }
            self.young = self.young.wrapping_add(1);
            if cx.grow_time > time {
                continue;
            }
            let mut scale = animal.growth_step + initial;
            if scale > 1.0 {
                scale = 1.0;
            }
            UnitStep::retained(world, child).grow(scale);
            let cx = &mut world.units_mut().get_mut(child).unwrap().complex;
            cx.grow_time = (clock.unwrap_or(-1) as u32).wrapping_add(animal.grow_interval as u32);
            let holder = cx.holder;
            if scale >= 1.0 {
                if let Some(parent) = holder.and_then(|id| world.units().key_of(id)) {
                    self.young = self.young.wrapping_sub(1);
                    self.clearing = Some(child);
                    if let Some(release) = UnitStep::retained(world, child).detach_held(Some(Some(parent))).1 {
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
    let leaving = crate::units::goals::with_queue_in(world, unit, 0, |q| {
        q.goals.iter().rev().any(|&goal| {
            if goal.is_none()
                || crate::units::goal_obj::goal_kind_at_in(world, goal) != Some(EEUnitGoalKind::kGoalLocation)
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
    player: crate::ids::PlayerId,
    growth: f32,
}

impl Selection for Birth {
    type Matched<'w> = BirthPlan;
    fn select_in(self, w: &crate::World) -> Option<BirthPlan> {
        let fields = w.data.animal_fields(self.animal)?;
        let u = w.units().get_by_handle(self.parent)?;
        Some(BirthPlan {
            class: w.unit_classes().handle_at(fields.unit_type as usize),
            tile: u.rts.tile_or_far(),
            player: u
                .rts
                .player
                .and_then(|id| w.player(id))
                .map_or(crate::ids::PlayerId::GAIA, crate::world::Player::player_id),
            growth: fields.newborn_growth,
        })
    }
}

fn is_newborn_animal(unit: &crate::world::Unit) -> bool {
    unit.rts.object_kind.is_complex()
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
            .map_or(0, |c| c.unit_class().fields.target_search_interval);
        if let Some(u) = world.units_mut().get_mut(id) {
            u.complex.grow_time = self.now.wrapping_add(4000);
            u.complex.target_search_timer = search;
        }
        self.created
    }
}

fn destination(world: &crate::World, point: super::herd::EeHerdPoint, continent: u16) -> Option<i32> {
    let tile = crate::astar::continent_grid::TilePoint::new(point.x, point.y);
    let r = order_terrain(world)?;
    if tile.x as u32 >= r.width || tile.y as u32 >= r.height {
        return None;
    }
    let side = world.map().map_or(0, |m| m.size() as i32);
    (r.continent_id_at_in(world, tile) == continent).then_some(side)
}

struct Circle {
    handle: crate::ids::FormationHandle,
    retain: bool,
    members: Vec<Option<UnitHandle>>,
}

fn circle_radius(draw: f32) -> f32 {
    draw * (2.75 - 1.25) + 1.25
}

/// Publish the centre before choosing a radius. Draw in this edit only
/// when the original session is still active and no callback must run.
enum CirclePlacement<'a> {
    Start(super::herd::Formation, &'a [Option<SavedUnitId>], &'a SharedWorld),
    Resume(Circle, f32),
}

impl PlayerMutation for CirclePlacement<'_> {
    type Output = std::ops::ControlFlow<(Vec<Option<UnitHandle>>, Vec<super::herd::Slot>), Circle>;

    fn apply_in(self, w: &mut crate::World) -> Self::Output {
        use super::herd::Formation;
        use crate::formations::{units as formations, FormationKind};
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
                        let super::herd::EeHerdPoint { x, y } = tile;
                        let height = w
                            .map()
                            .and_then(|m| m.tile(i64::from(x), i64::from(y)).map(|_| m.terrain.z(x as u32, y as u32)))
                            .unwrap_or_default();
                        if destination(w, tile, continent).is_none() {
                            // Even skipped moves consume a formation ID.
                            let handle = formations::formation_new_in(w, FormationKind::InwardCircle);
                            formations::formation_dereference_in(w, handle);
                            return Break((Vec::new(), Vec::new()));
                        }
                        let center = super::herd::movement_center(tile, height);
                        (members(), [center.x, center.y, center.z])
                    }
                    Formation::Chase { target_id } => {
                        let units = members();
                        let target = SavedMember(Some(target_id)).handle_in(w);
                        (units, position(target))
                    }
                    Formation::Surround { target } => {
                        let center = position(Some(target));
                        (members(), center)
                    }
                };
                let handle = formations::formation_new_in(w, FormationKind::InwardCircle);
                formations::formation_fields_mut_in(w, handle).center = center;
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
        formations::formation_fields_mut_in(w, circle.handle).min_radius = radius;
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
pub mod game;

#[cfg(test)]
#[path = "herd_world_tests.rs"]
mod tests;
