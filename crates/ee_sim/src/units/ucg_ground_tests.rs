use super::*;
use crate::game_ids::ResourceType;
use crate::ids::{GoalId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::uc_mock::Mock;
use ee_data::known;

#[derive(Default)]
pub(crate) struct Ground {
    at: [i32; 2],
    queued: bool,
    pub tiles: Vec<(u64, u64, bool)>,
    pub hull: Hull,
    pub waypoints: (usize, [f32; 3]),
    health: Option<u64>,
    plane: Option<[f32; 3]>,
    unload: Option<(u64, [i32; 2])>,
    pub path: Option<(u64, bool)>,
}

impl ParatroopHost for Mock {
    fn create_plane(
        &mut self,
        _: Option<UnitClassHandle>,
        caller: Option<UnitHandle>,
        t: &GeTransformation,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.ground.plane = Some([t.m[0][3], t.m[1][3], t.m[2][3]]);
        assert_eq!(caller, Some(UnitHandle::fixture(2)));
        Some(UnitHandle::fixture(40))
    }
    fn unload_goal(&mut self, plane: Option<UnitHandle>, tile: [i32; 2], _sim_world: &mut crate::World) -> GoalId {
        self.ground.unload = Some((UnitHandle::opt_u64(plane), tile));
        GoalId::fixture(41)
    }
}
impl TileHost for Mock {
    fn tile_status(&self, _: Option<UnitHandle>) -> ([i32; 2], bool) {
        (self.ground.at, self.ground.queued)
    }
    fn tile_membership(&mut self, tile: u64, unit: Option<UnitHandle>, add: bool) {
        self.ground.tiles.push((tile, UnitHandle::opt_u64(unit), add))
    }
}
impl UcgRust for Mock {
    fn initialize_health(&mut self, unit: Option<UnitHandle>) {
        self.ground.health = Some(UnitHandle::opt_u64(unit))
    }
    fn hull(&self, _: Option<UnitHandle>) -> Hull {
        self.ground.hull
    }
    fn waypoints(&self, _: Option<UnitHandle>) -> (usize, [f32; 3]) {
        self.ground.waypoints
    }
}
impl PathToward for Mock {
    fn path_toward(
        &mut self,
        unit: Option<UnitHandle>,
        _from: [f32; 3],
        _to: [f32; 3],
        snap: bool,
        _sim_world: &mut crate::World,
    ) {
        self.ground.path = Some((UnitHandle::opt_u64(unit), snap));
    }
}

#[test]
fn a_footprint_is_walked_from_its_own_tile() {
    let mut h = Mock::default().tile_size(2).with_tile(9);
    h.ground.at = [5, 6];
    ambient_tiles(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        true,
        &mut crate::World::new(),
    );
    let tiles: Vec<(i64, i64)> = h.tile_queries.iter().map(|&[x, y]| (i64::from(x), i64::from(y))).collect();
    assert_eq!(tiles, [(5, 6), (5, 7), (6, 6), (6, 7)]);
    assert_eq!(h.ground.tiles, [(9, 2, true); 4]);
    let mut h = Mock::default().tile_size(1).with_tile(9);
    ambient_tiles(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        false,
        &mut crate::World::new(),
    );
    assert_eq!(h.ground.tiles, [(9, 2, false)]);
}

#[test]
fn a_resource_queued_for_deletion_stays_off_its_tiles() {
    let mut h = Mock::default().tile_size(1);
    h.ground.queued = true;
    resource_add(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), &mut crate::World::new());
    assert!(h.tile_queries.is_empty());
}

#[test]
fn new_units_take_the_class_resource() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    resource_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(7)), sim_world);
    assert_eq!(h.ground.health, Some(7));
    assert!(h.edited(Some(UnitHandle::fixture(7)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))));
    let mut h = Mock::default().unit_type(known::unit::INF10_RADIO_MAN);
    land_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::PowerFromClass));
    assert!(h.edits[h.class_actions[0].3..]
        .iter()
        .any(|e| e.2 == UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))));
}

#[test]
fn the_paratroop_plane_comes_in_beyond_the_map() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().cruise(3.0).with_location([7.5, 8.5, 0.0]);
    let start = approach_tile([1, 3], |x, y| x == 1 && (y == 3 || y == 4 || y == 6));
    call_paratroop_plane(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), start, sim_world);
    assert_eq!(h.class_queries, [known::unit::A_PARATROOPER_PLANE]);
    assert_eq!(h.ground.plane, Some([1.0, 4.0, 3.0]));
    assert_eq!(h.ground.unload, Some((40, [7, 8])));
    assert!(h.edited(Some(UnitHandle::fixture(40)), UnitEdit::FlightTime(1_000_000)));
    assert_eq!(h.goals_queued, [(40, GoalId::tagged(41))]);
    assert_eq!(h.ground.path, Some((40, true)));
    assert_eq!(h.start_actions, [(40, EEUnitActionID::kActionFly)]);
}

#[test]
fn a_new_ship_sits_at_sea_level() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let mut pose = GeTransformation::IDENTITY;
    h.read_transform(Some(UnitHandle::fixture(2)), &mut pose.m, sim_world);
    naval_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), pose, sim_world);
    let (unit, _, completed) = h.transform_reads[0];
    assert_eq!(unit, 2);
    assert!(h.edits[completed..].iter().any(|e| e.2 == UnitEdit::HealDelayFrom(Some(UnitClassHandle::fixture(1)))));
    let (at, id, z) = h.transform_writes[0];
    assert!(at >= h.class_actions[0].2);
    assert_eq!((id, z), (2, 0.0));
}

#[test]
fn a_ship_arrives_slow_or_at_its_last_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(naval_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 0.01, sim_world));
    let mut h = Mock::default();
    h.ground.waypoints = (2, [0.5, 0.5, 3.0]);
    h.ground.hull.radius = 1.0;
    assert!(naval_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 0.5, sim_world));
    assert!(!naval_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 2.0, sim_world));
    let mut h = Mock::default();
    h.ground.waypoints = (0, [0.5, 0.5, 3.0]);
    assert!(!naval_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 0.5, sim_world));
}

#[test]
fn a_fish_rots_by_its_command() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_command(EEUnitActionID::kActionResourcesRotting);
    update_resource_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(
        h.ticks,
        [TickCall::Orbitals(Some(UnitHandle::fixture(2))), TickCall::Resources(Some(UnitHandle::fixture(2)))]
    );
    assert_eq!(h.command_reads, [(2, 0)]);
}

#[test]
fn land_creation_takes_resources_and_current_radio_power_from_distinct_classes() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let mut resource = UnitClass::new();
    resource.fields.resource_type = ResourceType::FOOD;
    resource.fields.resource_amount = 7;
    let creator = world.unit_classes_mut().insert(ClassId::new(1), resource);
    let id = ClassId::new(2);
    let mut radio = UnitClass::new();
    radio.fields.unit_type = known::unit::INF10_RADIO_MAN;
    radio.fields.power = 31;
    world.unit_classes_mut().insert(id, radio);
    let mut row = Box::new(Unit::new(true));
    row.unit.unit_class = Some(id);
    let (key, unit) = world.units_mut().insert(row, false);
    UnitEdit::LandResources(Some(creator)).apply_in(&mut world, unit).unwrap();
    let row = world.units().get(key).unwrap();
    assert_eq!((row.unit.resource_type, row.unit.resource_amount, row.complex.power), (ResourceType::FOOD, 7, 31));
}
