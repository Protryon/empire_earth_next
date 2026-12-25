//! citizen.rs' tests over a mock map: units as records on tiles, the unit utilities as simple rings, every effect
//! logged.

use super::*;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::TileHandle;
use crate::unit_ids::EEUnitGoalKind;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Default)]
struct Mock {
    units: BTreeMap<u64, EeUnitsCzUnit>,
    terrain: BTreeMap<(i32, i32), TerrainType>,
    goals: BTreeMap<Option<GoalId>, (u64, u64, bool)>,
    walls: BTreeMap<Option<GoalId>, ClassId>,
    drop_sites: Vec<u64>,
    takes: bool,
    player_list: Vec<u64>,
    log: Vec<String>,
    overlaps: BTreeMap<CzTile, Vec<UnitHandle>>,
    gathered: Vec<CzTile>,
    paths: Vec<CzTile>,
}

fn tile_id(x: i32, y: i32) -> TileHandle {
    TileHandle::fixture(((x + 1000) as usize) << 16 | (y + 1000) as usize)
}

fn tile_xy(t: TileHandle) -> (i32, i32) {
    let t = t.raw_u64();
    ((t >> 16) as i32 - 1000, (t & 0xffff) as i32 - 1000)
}

fn handle(unit: u64) -> UnitHandle {
    UnitHandle::from_u64(unit).unwrap()
}

fn handles(units: &[u64]) -> Vec<UnitHandle> {
    units.iter().copied().map(handle).collect()
}

impl Mock {
    fn put(&mut self, obj: u64, x: i32, y: i32, f: impl FnOnce(&mut EeUnitsCzUnit)) {
        let mut u = EeUnitsCzUnit {
            obj: UnitHandle::from_u64(obj),
            complex: UnitHandle::from_u64(obj),
            tile_x: x,
            tile_y: y,
            hit_points: 10,
            on_map: 1,
            built: 1,
            tile_size: 1,
            goal_kind: None,
            category: EEUnitCategory::kUnitCategoryResource,
            ..Default::default()
        };
        f(&mut u);
        self.units.insert(obj, u);
    }
}

impl CitizenRecords for Mock {
    fn can_gather(&mut self, _: UnitHandle, _: UnitHandle, tile: CzTile) -> bool {
        self.gathered.push(tile);
        true
    }
    fn side_tiles(&mut self, footprint: TileFootprint, tiles: &mut Vec<CzTile>) {
        match footprint {
            TileFootprint::Square(square) => {
                let [x, y] = square.origin;
                *tiles = vec![[x + square.side, y], [x - 1, y]];
            }
            TileFootprint::Rectangle { origin: [x, y], width, .. } => {
                tiles.extend([[x + width, y], [x - 1, y], [x, y + 1]]);
            }
        }
    }
    fn ring_corners(&mut self, _c: i32, footprint: TileFootprint, tiles: &mut Vec<CzTile>) {
        let ([x, y], [w, h]) = footprint.dimensions();
        tiles.extend([[x - 1, y - 1], [x + w, y + h]]);
    }
    fn unit(&mut self, u: UnitHandle) -> EeUnitsCzUnit {
        self.units.get(&u.raw_u64()).copied().unwrap_or_default()
    }
    fn map_size(&mut self) -> (u32, u32) {
        (64, 64)
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<TileHandle> {
        (x >= 0 && y >= 0).then(|| tile_id(x, y))
    }
    fn tile_units(&mut self, tile: TileHandle) -> Vec<UnitHandle> {
        let (x, y) = tile_xy(tile);
        if let Some(overlap) = self.overlaps.get(&[x, y]) {
            return overlap.clone();
        }
        self.units.values().filter(|u| u.tile_x == x && u.tile_y == y && u.on_map != 0).filter_map(|u| u.obj).collect()
    }
    fn tile_terrain(&mut self, tile: TileHandle) -> TerrainType {
        self.terrain.get(&tile_xy(tile)).copied().unwrap_or_default()
    }
    fn tile_height(&mut self, tile: TileHandle) -> f32 {
        tile_xy(tile).0 as f32 / 10.0
    }
    fn distance_2d(&mut self, u: UnitHandle, x: f32, y: f32) -> f32 {
        let s = self.units[&u.raw_u64()];
        let dx = s.tile_x as f32 - x;
        let dy = s.tile_y as f32 - y;
        dx * dx + dy * dy
    }
    fn tile_distance(&mut self, u: UnitHandle, c: UnitHandle) -> f32 {
        let (a, b) = (self.units[&u.raw_u64()], self.units[&c.raw_u64()]);
        ((a.tile_x - b.tile_x).pow(2) + (a.tile_y - b.tile_y).pow(2)) as f32
    }
    fn path_area(&mut self, _x: i32, _y: i32) -> u16 {
        1
    }
    fn gather_units(&mut self, g: Option<GoalId>) -> (Option<UnitHandle>, Option<UnitHandle>) {
        let (storage, resource, _) = self.goals[&g];
        (UnitHandle::from_u64(resource), UnitHandle::from_u64(storage))
    }
    fn active_resource(&mut self, g: Option<GoalId>) -> Option<UnitHandle> {
        let (_, resource, active) = self.goals[&g];
        UnitHandle::from_u64(resource).filter(|_| active)
    }
    fn wall_type(&mut self, g: Option<GoalId>) -> Option<ClassId> {
        self.walls.get(&g).copied()
    }
    fn can_take(&mut self, storage: Option<UnitHandle>, kind: ResourceType) -> bool {
        self.takes || self.units[&UnitHandle::opt_u64(storage)].resource_type == kind
    }
    fn distance_to_unit(&mut self, a: UnitHandle, b: UnitHandle) -> f32 {
        let (a, b) = (self.units[&a.raw_u64()], self.units[&b.raw_u64()]);
        ((a.tile_x - b.tile_x).pow(2) + (a.tile_y - b.tile_y).pow(2)) as f32
    }
    fn distance_to(&mut self, a: UnitHandle, b: UnitHandle) -> f32 {
        self.distance_to_unit(a, b)
    }
    fn player_units(&mut self, _p: Option<PlayerHandle>) -> Vec<UnitHandle> {
        handles(&self.player_list)
    }
}
impl StorageRecords for Mock {
    fn empty_load(&mut self, u: UnitHandle, t: ResourceType) {
        self.log.push(format!("empty {} {}", u.raw(), t.raw()));
        self.units.get_mut(&u.raw_u64()).unwrap().resource_type = t;
    }
}
impl WoodSite for Mock {
    fn class_tile_size(&mut self, _t: ClassId) -> i32 {
        1
    }
    fn square_ring_tiles(&mut self, [x, y]: CzTile, r: i32) -> Vec<CzTile> {
        vec![[x + r, y], [x - r, y]]
    }
    fn tile_continent(&mut self, x: i32, _y: i32) -> u16 {
        (x >= 0) as u16
    }
    fn unit_continent(&mut self, _u: UnitHandle) -> u16 {
        1
    }
    fn block_takes(&mut self, _u: UnitHandle, _t: ClassId, square: TileSquare) -> bool {
        assert_eq!(square.side, 1);
        square.origin[0] > 12
    }
}

#[test]
fn wood_site_is_the_first_ring_tile_on_the_continent_that_takes_the_building() {
    let mut m = Mock::default();
    m.put(1, 10, 10, |_| {});
    // rings 2..: (12, 10) is refused, (8, 10) refused, radius 3: (13, 10) taken
    assert_eq!(find_wood_site(&mut m, handle(1), ClassId::new(0x2b)), Some([13.0, 10.0]));
    m.put(2, -20, 10, |_| {});
    assert_eq!(find_wood_site(&mut m, handle(2), ClassId::new(0x2b)), None);
}

#[test]
fn resource_kinds() {
    let tree = EeUnitsCzUnit { resource_type: ResourceType::WOOD, family: FamilyId::new(1), ..Default::default() };
    let animal = EeUnitsCzUnit { family: known::family::ANIMAL, ..Default::default() };
    let farm =
        EeUnitsCzUnit { unit_type: known::unit::B_FARM, resource_type: ResourceType::NONE, ..Default::default() };
    assert!(is_resource_of_kind(&tree, None, ResourceType::WOOD, false));
    assert!(!is_resource_of_kind(&tree, None, ResourceType::FOOD, false));
    assert!(is_resource_of_kind(&tree, None, ResourceType::ANY, false));
    assert!(!is_resource_of_kind(&animal, None, ResourceType::ANY, false));
    assert!(is_resource_of_kind(&animal, Some(&animal), ResourceType::GOLD, true));
    assert!(is_resource_of_kind(&farm, Some(&farm), ResourceType::FOOD, false));
}

#[test]
fn gather_point_is_the_nearest_free_ring_tile_else_the_corner() {
    let mut m = Mock::default();
    m.put(1, 12, 10, |_| {});
    // the ring of (10, 10) 1x1: (11, 10), (9, 10), (10, 11); (11, 10) is held
    m.put(5, 11, 10, |u| u.category = EEUnitCategory::kUnitCategoryBuilding);
    let p = find_gather_point(&mut m, handle(1), [10, 10], [1, 1]);
    assert_eq!(p, [10.5, 11.5, 1.0]);
    // a farm and a foundation do not hold a tile; a cliff is dropped
    m.units.get_mut(&5).unwrap().unit_type = known::unit::B_FARM;
    assert_eq!(find_gather_point(&mut m, handle(1), [10, 10], [1, 1]), [11.5, 10.5, 1.1]);
    m.terrain.insert((11, 10), TerrainType::CLIFF);
    m.terrain.insert((10, 11), TerrainType::CLIFF);
    m.terrain.insert((9, 10), TerrainType::CLIFF);
    assert_eq!(find_gather_point(&mut m, handle(1), [10, 10], [1, 1]), [10.0, 10.0, 1.0]);
    // unit 5's ring from (12, 10): (12, 10) is the citizen's own tile (held), (11, 11) the nearest free one
    assert!(has_gather_point(&mut m, handle(1), handle(5)));
}

#[test]
fn a_scouting_fishing_boat_can_use_a_school_surrounded_by_water() {
    let mut m = Mock::default();
    m.put(1, 6, 10, |u| {
        u.goal_state = Some(GoalId::fixture(77));
        u.goal_kind = Some(EEUnitGoalKind::kGoalExplore);
        u.category = EEUnitCategory::kUnitCategoryNavalCitizen;
    });
    m.put(2, 10, 10, |u| (u.family, u.category) = (known::family::FISH, EEUnitCategory::kUnitCategoryNaval));
    for x in 9..=11 {
        for y in 9..=11 {
            m.terrain.insert((x, y), TerrainType::DEEP_WATER);
        }
    }
    assert!(has_gather_point(&mut m, handle(1), handle(2)));
    m.units.get_mut(&1).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalBuildRepair);
    assert!(!has_gather_point(&mut m, handle(1), handle(2)));
}

#[test]
fn gather_point_adds_the_corners_for_a_non_gather_goal_on_water() {
    let mut m = Mock::default();
    m.put(1, 0, 0, |u| {
        (u.goal_state, u.goal_kind) = (Some(GoalId::fixture(77)), Some(EEUnitGoalKind::kGoalBuildRepair))
    });
    m.terrain.insert((10, 10), TerrainType::DEEP_WATER);
    m.terrain.insert((11, 10), TerrainType::DEEP_WATER);
    m.terrain.insert((9, 10), TerrainType::DEEP_WATER);
    m.terrain.insert((10, 11), TerrainType::SHALLOW_WATER);
    // the corners (9, 9) and (11, 11) are land: the nearest to (0, 0) wins
    assert_eq!(find_gather_point(&mut m, handle(1), [10, 10], [1, 1]), [9.5, 9.5, 0.9]);
    // a wall build drops the tiles of its own pieces
    m.walls.insert(Some(GoalId::fixture(77)), ClassId::new(0x99));
    m.put(9, 9, 9, |u| (u.unit_type, u.foundation) = (ClassId::new(0x99), 0));
    m.units.get_mut(&9).unwrap().category = EEUnitCategory::kUnitCategoryAmbient;
    assert_eq!(find_gather_point(&mut m, handle(1), [10, 10], [1, 1]), [11.5, 11.5, 1.1]);
}

fn search(m: &mut Mock, range: i32, taken: &[UnitHandle]) -> u64 {
    let mut search = ResourceSearch::start(
        m,
        ResourceRequest {
            category: Some(EEUnitCategory::kUnitCategoryLandCitizen),
            worker: handle(1),
            center: handle(1),
            wanted: None,
            range,
            kind: ResourceType::WOOD,
            taken,
            farms: false,
        },
    );
    let mut random = ee_base::random::LcgRandom::default();
    while search.next_ring(m) {
        crate::units::uu_direct::ai_random_shuffle(search.tiles_for_shuffle(), |lo, hi| random.generate_int(lo, hi));
        while let Some(candidate) = search.candidate(m) {
            let (x, y) = candidate.destination();
            m.paths.push([x, y]);
            search.rank(m, candidate);
        }
    }
    UnitHandle::opt_u64(search.result)
}

#[test]
fn search_keeps_the_tile_list_but_rechecks_eligibility_after_pathfinding() {
    let mut m = Mock::default();
    m.put(1, 5, 5, |_| {});
    for id in [10, 11, 12] {
        m.put(id, 6, 5, |u| u.resource_type = ResourceType::WOOD);
    }
    m.overlaps.insert([6, 5], handles(&[10, 11, 12]));
    let mut search = ResourceSearch::start(
        &mut m,
        ResourceRequest {
            category: Some(EEUnitCategory::kUnitCategoryLandCitizen),
            worker: handle(1),
            center: handle(1),
            wanted: None,
            range: 1,
            kind: ResourceType::WOOD,
            taken: &[],
            farms: false,
        },
    );
    assert!(search.next_ring(&mut m));
    assert_eq!(search.candidate(&mut m).unwrap().handle, handle(10));
    m.overlaps.insert([6, 5], Vec::new());
    m.units.get_mut(&11).unwrap().resource_type = ResourceType::STONE;
    assert_eq!(search.candidate(&mut m).unwrap().handle, handle(12));
    assert!(search.candidate(&mut m).is_none());
}

#[test]
fn resource_of_kind_takes_the_nearest_in_the_shuffled_rings() {
    let mut m = Mock::default();
    m.put(1, 5, 5, |u| u.category = EEUnitCategory::kUnitCategoryLandCitizen);
    // the side tiles of (5, 5): (6, 5), (4, 5); a tree at each, the corners empty
    m.put(10, 6, 5, |u| (u.resource_type, u.category) = (ResourceType::WOOD, EEUnitCategory::kUnitCategoryBuilding));
    m.put(11, 4, 5, |u| (u.resource_type, u.category) = (ResourceType::WOOD, EEUnitCategory::kUnitCategoryBuilding));
    let found = search(&mut m, 1, &[]);
    assert!(found == 10 || found == 11);
    // the taken one is skipped
    // (range 2: the farther tree's floor(2.5) is not under range 1's best, 2)
    let other = search(&mut m, 2, &[handle(found)]);
    assert!(other != found && other != 0);
    // no range: none
    assert_eq!(search(&mut m, 0, &[]), 0);
}

#[test]
fn resource_search_checks_the_scanned_tile_but_paths_to_the_origin() {
    let mut m = Mock::default();
    m.put(1, 5, 5, |u| u.category = EEUnitCategory::kUnitCategoryLandCitizen);
    m.put(10, 3, 5, |u| {
        (u.resource_type, u.category, u.tile_size) = (ResourceType::WOOD, EEUnitCategory::kUnitCategoryBuilding, 2)
    });
    m.overlaps.insert([4, 5], handles(&[10]));
    search(&mut m, 1, &[]);
    assert_eq!(m.gathered, [[4, 5]]);
    assert_eq!(m.paths, [[3, 5]]);
}

fn find_storage(m: &mut Mock, u: u64, any: bool) -> u64 {
    let found = match storage_search(m, handle(u), any) {
        StoragePhase::Found(result) => result,
        StoragePhase::Farm(search) => {
            let sites = handles(&m.drop_sites);
            search.finish(m, sites)
        }
    };
    UnitHandle::opt_u64(found)
}

#[test]
fn farm_storage_rechecks_sites_after_the_utility_callback() {
    let mut m = Mock::default();
    m.put(1, 0, 0, |u| {
        (u.category, u.goal_state, u.goal_kind) =
            (EEUnitCategory::kUnitCategoryLandCitizen, Some(GoalId::fixture(50)), Some(EEUnitGoalKind::kGoalGather))
    });
    m.put(30, 2, 0, |u| u.unit_type = known::unit::B_FARM);
    m.put(31, 3, 0, |_| {});
    m.put(32, 4, 0, |_| {});
    m.goals.insert(Some(GoalId::fixture(50)), (0, 30, true));
    let StoragePhase::Farm(search) = storage_search(&mut m, handle(1), false) else { panic!("expected farm") };
    assert_eq!(search.farm, Some(handle(30)));
    m.units.get_mut(&31).unwrap().disabled = 1;
    assert_eq!(search.finish(&mut m, handles(&[31, 32])), Some(handle(32)));
}

#[test]
fn storage_prefers_the_goal_then_the_nearest_drop_site() {
    let mut m = Mock::default();
    m.put(1, 0, 0, |u| (u.category, u.resource_type) = (EEUnitCategory::kUnitCategoryLandCitizen, ResourceType::WOOD));
    m.put(20, 10, 0, |u| u.drop_site = 1);
    m.put(21, 3, 0, |u| u.drop_site = 1);
    m.put(22, 1, 0, |u| (u.drop_site, u.built) = (1, 0));
    m.player_list = vec![20, 21, 22];
    m.takes = true;
    assert_eq!(find_storage(&mut m, 1, false), 21);
    // a gather goal's storage is kept unless asked for any
    m.goals.insert(Some(GoalId::fixture(50)), (20, 0, true));
    m.units.get_mut(&1).unwrap().goal_state = Some(GoalId::fixture(50));
    m.units.get_mut(&1).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalGather);
    assert_eq!(find_storage(&mut m, 1, false), 21);
    m.takes = false;
    assert_eq!(find_storage(&mut m, 1, false), 20);
    assert_eq!(find_storage(&mut m, 1, true), 0);
}

#[test]
fn storage_of_a_farm_is_its_drop_site_and_empties_a_load_it_does_not_take() {
    let mut m = Mock::default();
    m.put(1, 0, 0, |u| (u.category, u.resource_type) = (EEUnitCategory::kUnitCategoryLandCitizen, ResourceType::ANY));
    m.put(30, 2, 0, |u| u.unit_type = known::unit::B_FARM);
    m.put(31, 4, 0, |u| (u.drop_site, u.resource_type) = (1, ResourceType::IRON));
    m.goals.insert(Some(GoalId::fixture(50)), (0, 30, true));
    m.units.get_mut(&1).unwrap().goal_state = Some(GoalId::fixture(50));
    m.units.get_mut(&1).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalGather);
    m.drop_sites = vec![31];
    m.player_list = vec![];
    assert_eq!(find_storage(&mut m, 1, false), 31);
    assert_eq!(m.log, vec!["empty 1 6"]);
}

#[test]
fn later_sites_see_the_load_changed_by_an_unfinished_drop_site() {
    let mut m = Mock::default();
    m.put(1, 0, 0, |u| {
        (u.category, u.resource_type, u.goal_state, u.goal_kind) = (
            EEUnitCategory::kUnitCategoryLandCitizen,
            ResourceType::WOOD,
            Some(GoalId::fixture(50)),
            Some(EEUnitGoalKind::kGoalGather),
        )
    });
    m.put(30, 2, 0, |u| u.unit_type = known::unit::B_FARM);
    m.put(31, 3, 0, |u| (u.resource_type, u.built) = (ResourceType::IRON, 0));
    m.put(32, 4, 0, |u| u.resource_type = ResourceType::IRON);
    m.goals.insert(Some(GoalId::fixture(50)), (0, 30, true));
    m.drop_sites = vec![31, 32];
    assert_eq!(find_storage(&mut m, 1, false), 32);
    assert_eq!(m.log, ["empty 1 6"]);
}
