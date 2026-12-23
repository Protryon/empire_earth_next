//! The gather and build/repair goals' farm and resource searches (the units behaviour lane, round 1): the helpers
//! EEUGRust.cpp's goal host kept in C++ after round 22 (`EETendNextFarm` 0x61ec58, `EEGatherNearBuilding` 0x61ed5e,
//! the unit utilities' `EEWorkFarm`, `IsAtResourceSpot` 0x622271, `SendToNextFarm` 0x622593, `HasGatherRoom`
//! 0x623757), now Rust over the goals' host: the noted unit utilities (farm drop sites, free farms, tile rings,
//! resource spots, the place on a tile) are the same entry points the C++ forwarders called, so every UUTL note is
//! as before; the class's resource search (its UCBD note) and the goal calls stay host operations.

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::world::WorldHost;

/// `kActionMoveToWaitingArea`, `kActionMoveToResource`, `kActionMoveToRepairSite`
const ACTION_MOVE_TO_WAITING_AREA: i64 = 4023;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const ACTION_MOVE_TO_REPAIR_SITE: i64 = 8017;
/// `kUnitTypeFarm`; `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`
pub(super) const UNIT_TYPE_FARM: i32 = ee_data::known::unit::B_FARM;
const CATEGORY_LAND_CITIZEN: i32 = 6;
const CATEGORY_NAVAL_CITIZEN: i32 = 0x16;
/// the animal id of a class that is no animal (a mine's)
const NO_ANIMAL: i32 = 1000;
/// the squared distance within which a gatherer checks the resource's spots (0x44759c)
const GATHER_RANGE_SQUARED: f32 = 16.0;
/// `FindResourceOfKind`'s rings and kind for the search near a drop site (a mine: kind 1)
pub(super) const NEAR_BUILDING_RANGE: i32 = 6;
pub(super) const NEAR_BUILDING_KIND: i32 = 1;

/// Side tiles contribute two spaces and corners one. Blocked tiles and units
/// subtract one apiece using the simulation's wrapping unsigned arithmetic.
#[derive(Clone, Copy)]
struct GatherSpace(u32);

impl GatherSpace {
    fn around(sides: usize, corners: usize) -> Self {
        Self((sides as u32).wrapping_mul(2).wrapping_add(corners as u32))
    }
    fn block(&mut self) {
        self.0 = self.0.wrapping_sub(1);
    }
    fn available(self, users: u32, mining_limit: u32) -> bool {
        users < self.0.min(mining_limit)
    }
}

/// The world calls of the searches beyond the build goals' (the FFI adapter; the tests' mock).
pub trait GatherWorldHost: WorldHost {
    /// the unit's `StartAction(action)` alone (the class told after)
    fn start_only(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World);
    /// Select a farm before issuing any goal or class calls.
    fn choose_farm(&mut self, search: FarmChoice, sim_world: &mut crate::World) -> Option<UnitHandle>;
    /// Return a candidate, or the first rejected mine in shuffle order on exhaustion.
    fn find_mine(
        &mut self,
        search: &MineSearch,
        taken: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Option<UnitHandle>);
    /// Check capacity before replacing the worker's front order.
    fn assign_mine(
        &mut self,
        search: &mut MineSearch,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
}

/// A worker's distance, current tile and candidate placements must agree.
pub(super) trait ResourceSite {
    fn worker_tile(&mut self, unit: UnitHandle) -> (Option<UnitClassHandle>, (i32, i32));
    /// `complex->DistanceSquaredToUnit(other)`
    fn squared_distance_to_unit(&mut self, complex: Option<UnitHandle>, other: Option<UnitHandle>) -> f32;
    /// `EEGetResourceSpots(resource, tiles)`
    fn resource_spots(&mut self, resource: Option<UnitHandle>) -> Vec<(i32, i32)>;
    /// `EEFindPlaceOnTile(unit, class, x, y, 1, x, y, 1, &zero)`
    fn place_on_tile(&mut self, unit: UnitHandle, class: Option<UnitClassHandle>, x: i32, y: i32) -> bool;
}

/// `EETileDistanceLess(center)(a, b)` on units: the farther tile first (the sort puts the nearest last)
fn tile_distance_squared(center: (i32, i32), tile: (i32, i32)) -> i32 {
    let dy = center.1.wrapping_sub(tile.1);
    let dx = center.0.wrapping_sub(tile.0);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// The unit utilities' `EEWorkFarm(farm, unit)`: a gather goal on a built, unhurt farm, else a build/repair goal
/// for its player; the move started, then the class told.
pub fn work_farm(
    h: &mut dyn GatherWorldHost,
    farm: Option<UnitHandle>,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    let f = h.build_unit(farm, sim_world);
    if f.built && f.hit_points == f.max_hit_points {
        h.assign_gather(unit, farm, None, sim_world);
        h.start_only(unit, ACTION_MOVE_TO_RESOURCE, sim_world);
    } else {
        let goal = h.new_build_goal(f.player, farm, sim_world);
        h.set_goal(unit, goal, 0, 0, sim_world);
        h.start_only(unit, ACTION_MOVE_TO_REPAIR_SITE, sim_world);
    }
    h.action_changed(unit, sim_world);
}

/// Both searches share a ring counter across all drop sites. The gather
/// goal stops at the first free farm, while the repair goal sorts all results.
pub enum FarmChoice {
    First { resource: Option<UnitHandle> },
    Nearest { worker: UnitHandle, target: Option<UnitHandle> },
}

trait Farms {
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn tile(&mut self, unit: UnitHandle) -> (i32, i32);
    fn drop_sites(&mut self, farm: Option<UnitHandle>) -> Vec<UnitHandle>;
    fn free_farm(&mut self, site: Option<UnitHandle>, ring: &mut i32) -> Option<UnitHandle>;
}

impl FarmChoice {
    fn select(self, records: &mut impl Farms) -> Option<UnitHandle> {
        let (target, worker) = match self {
            Self::First { resource } => (records.complex(resource), None),
            Self::Nearest { worker, target } => (target, Some(worker)),
        };
        let mut ring = 1;
        let mut free = Vec::new();
        for site in records.drop_sites(target) {
            let complex = records.complex(Some(site));
            while let Some(farm) = records.free_farm(complex, &mut ring) {
                if worker.is_none() {
                    return Some(farm);
                }
                free.push(farm);
            }
        }
        if free.is_empty() {
            return None;
        }
        let center = records.tile(worker?);
        let tiles: Vec<_> = free.iter().map(|&f| records.tile(f)).collect();
        let mut order: Vec<usize> = (0..free.len()).collect();
        crate::units::msvc_sort::sort_by(&mut order, |&a, &b| {
            tile_distance_squared(center, tiles[a]) > tile_distance_squared(center, tiles[b])
        });
        records.complex(Some(free[*order.last()?]))
    }
}

struct FarmWalk<'a> {
    world: &'a mut crate::World,
    notes: FarmNotes,
}

impl Farms for FarmWalk<'_> {
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        super::rec::complex_of(self.world, unit)
    }
    fn tile(&mut self, unit: UnitHandle) -> (i32, i32) {
        super::rec::unit_in(self.world, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY))
    }
    fn drop_sites(&mut self, farm: Option<UnitHandle>) -> Vec<UnitHandle> {
        self.notes.drop_sites(self.world, farm)
    }
    fn free_farm(&mut self, site: Option<UnitHandle>, ring: &mut i32) -> Option<UnitHandle> {
        self.notes.free_farm(self.world, site, ring)
    }
}

impl super::goal_obj::GoalMutation for FarmChoice {
    type Pending = (Option<UnitHandle>, FarmNotes);
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let mut walk = FarmWalk { world, notes: FarmNotes::default() };
        (self.select(&mut walk), walk.notes)
    }
}

/// Preserve one UUTL record per utility, including failed searches. Publish
/// after releasing the arena, in the exact order the queries ran.
#[derive(Default)]
pub(crate) struct FarmNotes(Vec<(i64, FarmCall)>);

enum FarmCall {
    Sites(Vec<u32>),
    Free { before: i32, id: i64, after: i32 },
}

impl FarmNotes {
    #[cfg(not(test))]
    pub(super) fn pending(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn drop_sites(&mut self, world: &crate::World, farm: Option<UnitHandle>) -> Vec<UnitHandle> {
        let mut handles = Vec::new();
        let record = super::uu::UuView(super::uu::unit_record(world, UnitHandle::opt_u64(farm)));
        super::uu::farm_drop_sites(&mut super::uu_cases::View(world), record, &mut handles);
        if super::uu_note::recording(world) {
            let ids = super::uu_note::unit_ids_in(world, &handles);
            self.0.push((super::uu_note::unit_id_in(world, UnitHandle::opt_u64(farm)), FarmCall::Sites(ids)));
        }
        handles.into_iter().filter_map(UnitHandle::from_u64).collect()
    }

    pub(super) fn free_farm(
        &mut self,
        world: &mut crate::World,
        site: Option<UnitHandle>,
        ring: &mut i32,
    ) -> Option<UnitHandle> {
        let before = *ring;
        let record = super::uu::UuView(super::uu::unit_record(world, UnitHandle::opt_u64(site)));
        let farm = super::uu::find_free_farm(world, record, true, ring);
        let complex = super::rec::complex_of(world, UnitHandle::from_u64(farm));
        if super::uu_note::recording(world) {
            let id = super::uu_note::unit_id_in(world, UnitHandle::opt_u64(complex));
            self.0.push((
                super::uu_note::unit_id_in(world, UnitHandle::opt_u64(site)),
                FarmCall::Free { before, id, after: *ring },
            ));
        }
        complex
    }

    pub(super) fn publish(self, world: &crate::World) {
        use super::uu_note::Note;
        for (source, call) in self.0 {
            match call {
                FarmCall::Sites(ids) => {
                    let n = Note::begin(world, 16);
                    n.i(source).ids(std::iter::empty()).b(!ids.is_empty()).ids(ids.into_iter());
                }
                FarmCall::Free { before, id, after } => {
                    let n = Note::begin(world, 17);
                    n.i(source).i(1).i(before.into()).i(id).i(after.into());
                }
            }
        }
    }
}

/// 0x61ec58 `EETendNextFarm`: work the nearest free farm, using MSVC tie ordering.
pub fn tend_next_farm(
    h: &mut dyn GatherWorldHost,
    unit: UnitHandle,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let farm = h.choose_farm(FarmChoice::Nearest { worker: unit, target }, sim_world);
    if farm.is_some() {
        work_farm(h, farm, unit, sim_world);
    }
}

impl super::step::UnitStep<'_> {
    fn mine_full(&mut self, player: Option<PlayerHandle>) -> bool {
        let Some(class) = self
            .key
            .and_then(|id| self.world.units().get(id))
            .and_then(|u| u.unit.mUnitClass)
            .and_then(|id| self.world.class(id))
        else {
            return false;
        };
        if class.fields.mIsTree || class.fields.mAnimalID != NO_ANIMAL {
            return false;
        }
        let users = self.world.units_mut().resource_users(UnitHandle::opt_u64(self.handle));
        let limit = self.world.player_by_handle(player).map_or(0, |p| p.fields.mMiningLimit as u32);
        users >= limit
    }

    fn open_spot(self, worker: UnitHandle, space: GatherSpace) -> bool {
        let mining = crate::units::rec::unit_in(self.world, worker)
            .and_then(|u| u.rts.mPlayer)
            .and_then(|id| self.world.player(id))
            .map_or(0, |p| p.fields.mMiningLimit as u32);
        space.available(self.world.units_mut().resource_users(UnitHandle::opt_u64(self.handle)), mining)
    }

    pub(super) fn workers_and_type(self) -> (i32, Option<u64>) {
        let users = self.world.units_mut().resource_users(UnitHandle::opt_u64(self.handle)) as i32;
        let kind = self
            .key
            .and_then(|id| self.world.units().get(id))
            .and_then(|u| u.unit.mUnitClass)
            .and_then(|id| self.world.class(id))
            .map(|class| u64::from(class.fields.mUnitType));
        (users, kind)
    }
}

/// Read both inputs before starting the AI's living-unit scan.
#[cfg(not(test))]
pub(crate) fn workers_and_type(world: &mut crate::World, resource: Option<UnitHandle>) -> (i32, Option<u64>) {
    super::step::UnitStep::for_tick(world, resource).workers_and_type()
}

/// The first search can change ownership. Retain that player for retries.
pub struct MineSearch {
    pub(super) worker: UnitHandle,
    pub(super) storage: Option<UnitHandle>,
    owner: Option<Option<PlayerHandle>>,
}

impl MineSearch {
    pub(super) fn try_resource(&mut self, mut step: super::step::UnitStep<'_>) -> Option<crate::ids::GoalId> {
        let player = self.owner.get_or_insert_with(|| {
            let worker = crate::world::UnitView::from_world_handle(step.world, self.worker).expect("a unit handle");
            worker.player_in(step.world).map(|p| p.key())
        });
        if step.handle.is_none() || step.mine_full(*player) {
            return None;
        }
        let order = super::goal_obj::GoalSeed::Gather { resource: step.handle, storage: self.storage };
        Some(order.insert_in(step.world, false).expect("a gather goal accepts absent targets"))
    }
}

/// 0x61ed5e `EEGatherNearBuilding`: the unit gathers a mine near a drop site, passing over mines at the player's
/// worker limit (then a random one of those). The original repeats the identical first search when it finds none:
/// both searches are kept.
pub fn gather_near_building(
    h: &mut dyn GatherWorldHost,
    unit: UnitHandle,
    target: UnitHandle,
    sim_world: &mut crate::World,
) {
    let mut rejected = Vec::new();
    let mut search = MineSearch { worker: unit, storage: Some(target), owner: None };
    let mut resource = h.find_mine(&search, &rejected, sim_world).0;
    if resource.is_none() {
        resource = h.find_mine(&search, &rejected, sim_world).0;
    }
    loop {
        if h.assign_mine(&mut search, resource, sim_world) {
            break;
        }
        let Some(taken) = resource else { return };
        rejected.push(taken);
        let (candidate, fallback) = h.find_mine(&search, &rejected, sim_world);
        resource = candidate;
        if fallback.is_some() {
            h.assign_gather(unit, fallback, Some(target), sim_world);
            break;
        }
    }
    h.start_action(unit, ACTION_MOVE_TO_WAITING_AREA, sim_world);
}

impl ResourceSite for &crate::World {
    fn worker_tile(&mut self, unit: UnitHandle) -> (Option<UnitClassHandle>, (i32, i32)) {
        let worker = crate::world::UnitView::from_world_handle(self, unit).expect("a live gatherer");
        let (x, y) = worker.tile_xy();
        (worker.class_in(self).map(|c| c.handle()), (x as i32, y as i32))
    }
    fn squared_distance_to_unit(&mut self, complex: Option<UnitHandle>, other: Option<UnitHandle>) -> f32 {
        super::unit_geom::distance_squared_to_unit_of_in(self, UnitHandle::opt_u64(complex), UnitHandle::opt_u64(other))
    }
    fn resource_spots(&mut self, resource: Option<UnitHandle>) -> Vec<(i32, i32)> {
        super::uu_direct::resource_spots(self, UnitHandle::opt_u64(resource)).into_iter().map(|[x, y]| (x, y)).collect()
    }
    fn place_on_tile(&mut self, unit: UnitHandle, class: Option<UnitClassHandle>, x: i32, y: i32) -> bool {
        super::uu_direct::place_on_tile(self, unit.raw_u64(), class, [x, y])
    }
}

/// 0x622271 `IsAtResourceSpot`: within 4 tiles of the resource, on one of its gather spots with room to stand.
pub(super) fn at_resource_spot(h: &mut impl ResourceSite, unit: UnitHandle, resource: Option<UnitHandle>) -> bool {
    if resource.is_none() || h.squared_distance_to_unit(Some(unit), resource) > GATHER_RANGE_SQUARED {
        return false;
    }
    let spots = h.resource_spots(resource);
    let (class, tile) = h.worker_tile(unit);
    if !spots.contains(&tile) {
        return false;
    }
    h.place_on_tile(unit, class, tile.0, tile.1)
}

/// 0x622593 `SendToNextFarm`: the first free farm around the drop sites of the gatherer's farm is worked.
pub fn next_farm(
    h: &mut dyn GatherWorldHost,
    unit: UnitHandle,
    resource: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let farm = h.choose_farm(FarmChoice::First { resource }, sim_world);
    if farm.is_some() {
        work_farm(h, farm, unit, sim_world);
    }
}

impl GatherSpace {
    /// Off-map tiles and each impassable non-citizen cost one space each.
    /// Keep separate entries for co-located units, even when space reaches zero.
    fn visit(&mut self, world: &crate::World, worker: UnitHandle, occupants: Option<Vec<u64>>) {
        let Some(units) = occupants else { return self.block() };
        for other in units.into_iter().filter_map(UnitHandle::from_u64) {
            let (unit, class) = super::rec::unit_and_class_in(world, other).expect("live occupant");
            let category = class.map_or(0, |c| c.fields.mCategory as i32);
            if category != CATEGORY_LAND_CITIZEN
                && category != CATEGORY_NAVAL_CITIZEN
                && !super::unit_calls::unit_is_passable_by(world, unit, class, worker.raw_u64())
            {
                self.block();
            }
        }
    }
}

impl super::step::UnitStep<'_> {
    /// 0x623757 `HasGatherRoom`: resolve the resource, perimeter, occupants and
    /// worker limit together. Neither tile geometry nor passability calls out.
    pub(super) fn has_gather_room(self, worker: UnitHandle) -> bool {
        use super::goal_obj::GoalMutation;
        let (r, users) = super::build::ResourceSite(self.handle).prepare_in(self.world);
        if r.unit_type == UNIT_TYPE_FARM {
            return users < 1;
        }
        let (x, y, size) = (r.tile_x, r.tile_y, r.tile_size);
        let sides = super::uu_direct::square_ring(self.world, x, y, size, size, true);
        let corners = super::uu_direct::corners_in(self.world, 0, [x, y], [size, size], true);
        let mut space = GatherSpace::around(sides.len(), corners.len());
        for [x, y] in sides.into_iter().chain(corners) {
            let occupants = super::rec::TileSource::Order(x.into(), y.into()).unit_handles_in(self.world);
            space.visit(self.world, worker, occupants);
        }
        self.open_spot(worker, space)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::units::build::tests::World;
    use crate::units::rust_goal::EeUnitsBuildUnit;

    impl Farms for World {
        fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
            self.unit(unit).complex
        }
        fn tile(&mut self, unit: UnitHandle) -> (i32, i32) {
            let u = self.unit(unit);
            (u.tile_x, u.tile_y)
        }
        fn drop_sites(&mut self, farm: Option<UnitHandle>) -> Vec<UnitHandle> {
            self.log.push(format!("drop sites {farm:x}", farm = UnitHandle::opt_u64(farm)));
            self.radius_units.clone()
        }
        fn free_farm(&mut self, unit: Option<UnitHandle>, ring: &mut i32) -> Option<UnitHandle> {
            let unit = UnitHandle::opt_u64(unit);
            self.log.push(format!("site {unit:x} ring {ring}"));
            *ring += 1;
            let farms = self.blocking.get_mut(&(unit as i32, 0)).filter(|farms| !farms.is_empty())?;
            Some(farms.remove(0))
        }
    }

    impl GatherWorldHost for World {
        fn start_only(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start only {u:x} {a}"));
        }
        fn choose_farm(&mut self, search: FarmChoice, _sim_world: &mut crate::World) -> Option<UnitHandle> {
            search.select(self)
        }
        fn find_mine(
            &mut self,
            _: &MineSearch,
            taken: &[UnitHandle],
            _sim_world: &mut crate::World,
        ) -> (Option<UnitHandle>, Option<UnitHandle>) {
            self.log.push(format!("search {NEAR_BUILDING_RANGE} {NEAR_BUILDING_KIND} {}", taken.len()));
            match self.footprint_units.iter().copied().find(|r| !taken.contains(r)) {
                Some(found) => (Some(found), None),
                None => (None, taken.last().copied()),
            }
        }
        fn assign_mine(
            &mut self,
            search: &mut MineSearch,
            resource: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            use crate::units::build::BuildHost;
            search.owner.get_or_insert_with(|| self.build_unit(Some(search.worker), sim_world).player);
            if resource.is_none()
                || (self.unit(resource).unit_class == Some(UnitClassHandle::fixture(0x900)) && self.users as u32 >= 3)
            {
                return false;
            }
            self.assign_gather(search.worker, resource, search.storage, sim_world);
            true
        }
    }

    impl ResourceSite for World {
        fn worker_tile(&mut self, unit: UnitHandle) -> (Option<UnitClassHandle>, (i32, i32)) {
            let u = self.unit(unit);
            (u.unit_class, (u.tile_x, u.tile_y))
        }
        fn squared_distance_to_unit(&mut self, _c: Option<UnitHandle>, _o: Option<UnitHandle>) -> f32 {
            9.0
        }
        fn resource_spots(&mut self, _r: Option<UnitHandle>) -> Vec<(i32, i32)> {
            self.surrounding.clone()
        }
        fn place_on_tile(&mut self, _u: UnitHandle, _c: Option<UnitClassHandle>, x: i32, y: i32) -> bool {
            self.log.push(format!("place {x},{y}"));
            true
        }
    }

    #[test]
    fn rejected_mine_uses_the_same_draws_as_a_full_shuffle() {
        let store = crate::world::game_hooks::WorldStore::default();
        let order = store.inspect(crate::World::gameplay_shuffle);
        let mut expected = ee_base::random::LcgRandom::default();
        for count in 0..32u64 {
            let mut mines: Vec<_> = (1..=count).collect();
            let first =
                (&store as &dyn crate::world::game_hooks::GameWorld).update(|world| order.first(&store, &mines, world));
            crate::units::uu_direct::ai_random_shuffle(&mut mines, |lo, hi| expected.generate_int(lo, hi));
            assert_eq!(first, mines.first().copied());
            assert_eq!(store.inspect(|world| world.gameplay_seed()), expected.seed);
        }
    }

    #[test]
    fn a_ready_farm_is_gathered_and_another_repaired() {
        let sim_world = &mut crate::World::new();
        let mut w = World::default();
        *w.unit(0xf1) = EeUnitsBuildUnit { built: true, hit_points: 5, max_hit_points: 5, ..Default::default() };
        *w.unit(0xf2) = EeUnitsBuildUnit {
            built: true,
            hit_points: 4,
            max_hit_points: 5,
            player: Some(PlayerHandle::fixture(0x50)),
            ..Default::default()
        };
        work_farm(&mut w, Some(UnitHandle::fixture(0xf1)), UnitHandle::fixture(0xa), sim_world);
        work_farm(&mut w, Some(UnitHandle::fixture(0xf2)), UnitHandle::fixture(0xa), sim_world);
        assert_eq!(
            w.log,
            [
                "new gather f1 0 false",
                "set goal a 7777 0 0",
                "start only a 8008",
                "changed a",
                "build 50 f2",
                "set goal a 80f2 0 0",
                "start only a 8017",
                "changed a"
            ]
        );
    }

    #[test]
    fn the_nearest_free_farm_is_tended() {
        let sim_world = &mut crate::World::new();
        let mut w = World::default();
        w.radius_units = UnitHandle::known([0x10]).to_vec();
        *w.unit(0x10) = EeUnitsBuildUnit { complex: Some(UnitHandle::fixture(0x10)), ..Default::default() };
        w.blocking.insert((0x10, 0), UnitHandle::known([0x21, 0x22, 0x23]).to_vec());
        *w.unit(0xa) = EeUnitsBuildUnit { tile_x: 10, tile_y: 10, ..Default::default() };
        for (f, x) in [(0x21, 20), (0x22, 11), (0x23, 15)] {
            *w.unit(f) = EeUnitsBuildUnit {
                complex: UnitHandle::from_u64(f),
                tile_x: x,
                tile_y: 10,
                built: true,
                ..Default::default()
            };
        }
        tend_next_farm(&mut w, UnitHandle::fixture(0xa), Some(UnitHandle::fixture(0xf0)), sim_world);
        assert!(w.log.contains(&"new gather 22 0 false".to_string()), "{:?}", w.log);
    }

    #[test]
    fn farm_search_continues_the_ring_across_sites_and_stops_at_first_match() {
        let mut w = World::default();
        w.unit(0x40).complex = Some(UnitHandle::fixture(0x41));
        w.radius_units = UnitHandle::known([0x10, 0x11, 0x12]).to_vec();
        w.unit(0x10).complex = Some(UnitHandle::fixture(0x20));
        w.unit(0x11).complex = Some(UnitHandle::fixture(0x21));
        w.blocking.insert((0x21, 0), UnitHandle::known([0x33, 0x34]).to_vec());
        assert_eq!(
            FarmChoice::First { resource: Some(UnitHandle::fixture(0x40)) }.select(&mut w),
            Some(UnitHandle::fixture(0x33))
        );
        assert_eq!(w.log, ["drop sites 41", "site 20 ring 1", "site 21 ring 2"]);
        assert_eq!(w.blocking[&(0x21, 0)], UnitHandle::known([0x34]));
    }

    #[test]
    fn a_mine_at_its_limit_is_passed_over_then_one_drawn() {
        let sim_world = &mut crate::World::new();
        let mut w = World::default();
        w.footprint_units = UnitHandle::known([0x31, 0x32]).to_vec();
        w.users = 3;
        for m in [0x31, 0x32] {
            *w.unit(m) = EeUnitsBuildUnit { unit_class: Some(UnitClassHandle::fixture(0x900)), ..Default::default() };
        }
        gather_near_building(&mut w, UnitHandle::fixture(0xa), UnitHandle::fixture(0xb), sim_world);
        // two first searches (the original's repeat only when the first finds none: here one), each rejection a search
        assert_eq!(w.log.iter().filter(|l| l.starts_with("search")).count(), 3, "{:?}", w.log);
        assert!(w.log.contains(&"new gather 32 b false".to_string()), "{:?}", w.log);
        assert!(w.log.contains(&"start a 4023".to_string()));
    }

    #[test]
    fn room_counts_sides_twice_and_ignores_both_kinds_of_citizen() {
        let mut world = crate::World::new();
        let mut add = |index, category| {
            let id = crate::ids::ClassId::new(index);
            let mut class = crate::world::UnitClass::new();
            class.fields.mCategory = category as _;
            class.fields.mBlocksTile = true;
            world.unit_classes_mut().insert(id, class);
            let mut unit = Box::new(crate::world::Unit::new(false));
            unit.unit.mUnitClass = Some(id);
            unit.unit.mHitPoints = 10;
            world.units_mut().insert(unit, false).1
        };
        let land = add(1, CATEGORY_LAND_CITIZEN);
        let worker = UnitHandle::from_u64(land).unwrap();
        let boat = add(2, CATEGORY_NAVAL_CITIZEN);
        let blocker = add(3, 3);
        let mut space = GatherSpace::around(2, 1);
        space.visit(&world, worker, Some(vec![0, land, boat, blocker]));
        assert_eq!(space.0, 4);
        space.visit(&world, worker, None);
        assert!(space.available(2, 3));
        assert!(!space.available(3, 3));
        space.visit(&world, worker, Some(vec![blocker, blocker]));
        assert_eq!(space.0, 1);
    }

    #[test]
    fn a_spot_needs_the_unit_on_one_of_the_resources_tiles() {
        let mut w = World::default();
        w.surrounding = vec![(3, 4)];
        *w.unit(0xa) = EeUnitsBuildUnit { tile_x: 3, tile_y: 4, ..Default::default() };
        assert!(at_resource_spot(&mut w, UnitHandle::fixture(0xa), Some(UnitHandle::fixture(0x50))));
        assert!(!at_resource_spot(&mut w, UnitHandle::fixture(0xa), None));
        *w.unit(0xa) = EeUnitsBuildUnit { tile_x: 2, tile_y: 4, ..Default::default() };
        assert!(!at_resource_spot(&mut w, UnitHandle::fixture(0xa), Some(UnitHandle::fixture(0x50))));
    }
    #[test]
    fn blocking_a_full_set_wraps_before_the_mining_limit() {
        let mut space = GatherSpace::around(1, 1);
        for _ in 0..3 {
            space.block();
        }
        assert!(!space.available(0, 2));
        space.block();
        assert!(space.available(1, 2));
        assert!(!space.available(2, 2));
    }

    #[test]
    fn mine_capacity_uses_the_selected_player_and_farm_capacity_only_counts_workers() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 17;
        class.fields.mAnimalID = NO_ANIMAL;
        world.unit_classes_mut().insert(id, class);
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.fields.mMiningLimit = 1;
        world.set_player(pid, player);
        let p = world.player_key(pid);
        let mut resource = Box::new(crate::world::Unit::new(false));
        resource.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        resource.unit.mUnitClass = Some(id);
        let (key, r) = world.units_mut().insert(resource, false);
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.rts.mPlayer = Some(pid);
        worker.complex.mGatheredResource = Some(key);
        worker.push_owned_goal_queue(Default::default());
        let (_, h) = world.units_mut().insert(worker, true);
        let worker = UnitHandle::from_u64(h).unwrap();
        assert!(!UnitStep::new(&mut world, r, false).mine_full(p));
        assert!(!UnitStep::new(&mut world, r, false).open_spot(worker, GatherSpace(0)));
        assert!(UnitStep::new(&mut world, r, false).open_spot(worker, GatherSpace(1)));
        world.units_mut().set_gathering(h, true);
        assert_eq!(UnitStep::new(&mut world, r, false).workers_and_type(), (1, Some(17)));
        assert!(UnitStep::new(&mut world, r, false).mine_full(p));
        let mut search = MineSearch { worker, storage: None, owner: None };
        use crate::units::{goal_obj::GoalMutation, goals::WorkerOrder};
        assert!(WorkerOrder::Mine { search: &mut search, resource: UnitHandle::from_u64(r) }
            .prepare_in(&mut world)
            .is_none());
        assert!(world.goals().is_empty());
        // A path search can move the worker to another player. Recheck
        // capacity for the originally sampled player, then allocate.
        world.units_mut().get_by_handle_mut(h).unwrap().rts.mPlayer = None;
        world.player_mut(pid).unwrap().fields.mMiningLimit = 2;
        world.goals_mut().enable_fixture_orders();
        let (gatherer, _, _) = WorkerOrder::Mine { search: &mut search, resource: UnitHandle::from_u64(r) }
            .prepare_in(&mut world)
            .unwrap();
        assert_eq!(gatherer, worker);
        let goal = world.units().get_by_handle(h).unwrap().owned_goal_queue(0).unwrap().goal(0).unwrap();
        assert_eq!(world.units().holders(key), Some(2));
        assert_eq!(world.goals().get(goal).unwrap().kind, crate::units::gather::GOAL_GATHER);
        world.player_mut(pid).unwrap().fields.mMiningLimit = 1;
        world.units_mut().get_by_handle_mut(h).unwrap().rts.mPlayer = Some(pid);
        assert!(!UnitStep::new(&mut world, r, false).open_spot(worker, GatherSpace(2)));
        world.class_mut(id).unwrap().fields.mIsTree = true;
        assert!(!UnitStep::new(&mut world, r, false).mine_full(p));
        world.class_mut(id).unwrap().fields.mUnitType = UNIT_TYPE_FARM as _;
        assert!(!UnitStep::new(&mut world, r, false).has_gather_room(worker));
        world.units_mut().set_gathering(h, false);
        assert!(UnitStep::new(&mut world, r, false).has_gather_room(worker));
    }
}
