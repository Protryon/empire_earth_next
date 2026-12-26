use super::*;
use crate::ids::ClassId;
use crate::ids::{GoalId, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::units::uc_mock::Mock;
use ee_data::known;

#[derive(Default)]
pub(crate) struct Transport {
    adjacent: Option<(u64, u64)>,
    passengers: Vec<u64>,
    released: Vec<(Option<UnitHandle>, UnitHandle)>,
    unloaded: Option<(Option<UnitHandle>, [i32; 2], bool)>,
    height: f32,
    resource_at_lift: bool,
    landing: Option<(u64, [f32; 3])>,
    cleared: Option<(u64, usize)>,
    event: Option<(Option<UnitHandle>, [i32; 2])>,
}
impl HelicopterPath for Mock {
    fn destination(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> [f32; 3] {
        assert_eq!((unit, goal), (Some(UnitHandle::fixture(2)), GoalId::tagged(5)));
        [1.0, 2.0, 0.0]
    }
    fn landing_point(&mut self, unit: Option<UnitHandle>, target: &mut [f32; 3]) {
        self.transport.landing = Some((UnitHandle::opt_u64(unit), *target));
        target[2] = 9.0;
    }
}
impl TransportCargo for Mock {
    fn pick_adjacent(
        &mut self,
        transport: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        out: &mut [f32; 3],
        _sim_world: &crate::World,
    ) -> bool {
        self.transport.adjacent = Some((UnitHandle::opt_u64(transport), UnitHandle::opt_u64(cargo)));
        *out = [4.0, 5.0, 1.0];
        true
    }
    fn unload(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], tower: bool, _sim_world: &mut crate::World) {
        self.transport.unloaded = Some((unit, tile, tower))
    }
    fn unload_event(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], _sim_world: &mut crate::World) {
        self.transport.event = Some((unit, tile))
    }
}
impl UcxRust for Mock {
    fn evacuate(&mut self, unit: Option<UnitHandle>, passengers: Vec<UnitHandle>, _sim_world: &mut crate::World) {
        for cargo in passengers {
            self.transport.passengers.clear();
            self.transport.released.push((unit, cargo));
        }
    }
    fn clear_built(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.transport.cleared = Some((UnitHandle::opt_u64(unit), self.log.len()))
    }
}

#[test]
fn a_cargo_that_cannot_move_leaves_by_a_tile_around() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let mut out = [0.0f32; 3];
    let boarding = Boarding::read(&crate::World::new(), Some(UnitHandle::fixture(2)), Some(UnitHandle::fixture(3)));
    assert!(boarding_location(
        &mut h,
        boarding,
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(3)),
        [4.5, 5.5, 0.0],
        &mut out,
        sim_world
    ));
    assert_eq!(h.transport.adjacent, Some((2, 3)));
    assert_eq!(out, [4.0, 5.0, 1.0]);
    assert!(h.placements.is_empty());
}

#[test]
fn a_moving_cargo_takes_a_free_placement_or_the_location() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let boarding = Boarding::Moving { domains: Domains::SEA, size: 1, position: [9., 8., 7.] };
    h.placement = true;
    let mut out = [0.0f32; 3];
    assert!(boarding_location(
        &mut h,
        boarding,
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(3)),
        [4.5, 5.5, 0.0],
        &mut out,
        sim_world
    ));
    assert_eq!(h.placements[0].point, [9., 8., 7.]);
    let search = h.placements[0];
    assert_eq!(search.footprint.origin, [4, 5]);
    assert!(search.include_center && search.linked);
    assert!(!search.corners && !search.face_point);
    // the mock's placement leaves z at -1
    assert_eq!(out[2], -1.0);
    let mut h = Mock::default();
    let boarding = Boarding::Moving { domains: Domains::NONE, size: 0, position: [0.; 3] };
    let mut out = [0.0f32; 3];
    assert!(!boarding_location(
        &mut h,
        boarding,
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(3)),
        [4.5, 5.5, 0.25],
        &mut out,
        sim_world
    ));
    assert_eq!(out, [4.5, 5.5, 0.25]);
}

fn transport_world(category: EEUnitCategory, kind: i64, power: i32) -> (crate::World, UnitHandle) {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut c = UnitClass::new();
    c.fields.category = category;
    c.fields.unit_type = ClassId::new(kind as u16);
    c.fields.transport_capacity = 8;
    world.unit_classes_mut().insert(class, c);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(class);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.cargo_room = 2;
    unit.complex.power = power;
    let (_, handle) = world.units_mut().insert(unit, true);
    (world, handle)
}

fn unload_plan(world: &crate::World, unit: UnitHandle) -> UnloadPlan {
    let carrier = crate::world::UnitView::from_world_handle(world, unit).unwrap();
    UnloadPlan::read(&carrier, carrier.class_in(world).as_ref())
}

#[test]
fn siege_towers_unload_with_the_tower_flag() {
    let sim_world = &mut crate::World::new();
    let (world, unit) =
        transport_world(EEUnitCategory::kUnitCategoryLandTransport, known::unit::SIEGE06_HEAVY_TOWER.raw().into(), 0);
    let mut h = Mock::default();
    assert!(unload_plan(&world, unit).run(&mut h, Some(unit), [3, 4], sim_world).is_none());
    assert_eq!(h.transport.unloaded, Some((Some(unit), [3, 4], true)));
    let (world, unit) = transport_world(EEUnitCategory::kUnitCategoryFortress, 0, 0);
    assert!(unload_plan(&world, unit).run(&mut h, Some(unit), [3, 4], sim_world).is_none());
    assert_eq!(h.transport.unloaded, Some((Some(unit), [3, 4], false)));
}

#[test]
fn a_badly_hurt_transport_unloads_everyone() {
    let sim_world = &mut crate::World::new();
    use crate::world::{Unit, UnitClass, World};
    let mut world = World::new();
    let (first, a) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (last, b) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut carrier = Box::new(Unit::new(true));
    carrier.complex.cargo = vec![Some(first), None, Some(last)];
    let (id, transport) = world.units_mut().insert(carrier, false);
    let mut piece = Unit::new(false);
    piece.unit.complex_unit = Some(id);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandTransport;
    let unload = UnloadPassengers::read(&world, &piece, Some(&class)).unwrap();
    world.units_mut().get_mut(id).unwrap().complex.cargo.clear();
    let mut h = Mock::default();
    unload.run(&mut h, sim_world);
    assert_eq!(h.transport.released, [(Some(transport), a), (Some(transport), b)]);
    world.units_mut().remove(id);
    assert!(UnloadPassengers::read(&world, &piece, Some(&class)).is_none());
}

#[test]
fn a_transport_helicopter_lifts_off_after_its_set_up() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.transport.height = 6.0;
    let mut pose = GeTransformation::IDENTITY;
    h.read_transform(Some(UnitHandle::fixture(2)), &mut pose.m, sim_world);
    Lift::HelicopterTransport.create(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        pose,
        |host| {
            host.transport.resource_at_lift =
                host.edited(Some(UnitHandle::fixture(2)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1))));
            host.transport.height
        },
        sim_world,
    );
    let (unit, _, completed) = h.transform_reads[0];
    assert_eq!(unit, 2);
    assert!(h.edits[completed..].iter().any(|e| e.2 == UnitEdit::HealDelayFrom(Some(UnitClassHandle::fixture(1)))));
    assert!(h.transport.resource_at_lift);
    assert_eq!(h.transform_writes[0].2, 6.0);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::Height(6.0)));
    let mut h = Mock::default();
    let mut pose = GeTransformation::IDENTITY;
    h.read_transform(Some(UnitHandle::fixture(2)), &mut pose.m, sim_world);
    Lift::SpaceTransport.create(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        pose,
        |host| {
            host.transport.resource_at_lift =
                host.edited(Some(UnitHandle::fixture(2)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1))));
            host.transport.height
        },
        sim_world,
    );
    assert!(!h.transport.resource_at_lift);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))));
    assert_eq!(h.transform_writes, [(h.edit_at(UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))), 2, 0.0)]);
}

#[test]
fn the_helicopter_paths_to_its_landing_point() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .with_goal(Some(GoalId::fixture(5)))
        .with_goal_kind(crate::unit_ids::EEUnitGoalKind::kGoalExplore)
        .cruise(3.0);
    helicopter_path(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.transport.landing, Some((2, [1.0, 2.0, 3.0])));
    assert_eq!(h.ground.path, Some((2, false)));
}

#[test]
fn a_space_transport_sits_on_its_own_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_complex(Some(UnitHandle::fixture(8))).with_tile(4);
    space_tile(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), true, sim_world);
    space_tile(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), false, sim_world);
    assert_eq!(h.ground.tiles, [(4, 8, true), (4, 8, false)]);
}

#[test]
fn a_fortress_clears_built_before_setting_its_timer() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    fortress_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.transport.cleared, Some((2, 0)));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::RegenerationTimer(1000)));
}

#[test]
fn a_teleporter_spends_faith_by_the_cargo_unloaded() {
    let sim_world = &mut crate::World::new();
    let (mut world, unit) =
        transport_world(EEUnitCategory::kUnitCategoryFortress, known::unit::B_TELEPORTER.raw().into(), 250);
    let mut h = Mock::default();
    let charge = unload_plan(&world, unit).run(&mut h, Some(unit), [3, 4], sim_world).unwrap();
    assert_eq!(h.transport.unloaded, Some((Some(unit), [3, 4], false)));
    // The unload callback can change power as well as room. Four of
    // eight slots emptied, so subtract 50 from the refreshed balance.
    let id = world.units().id_of_handle(unit).unwrap();
    let cargo = &mut world.units_mut().get_mut(id).unwrap().complex;
    cargo.cargo_room = 6;
    cargo.power = 210;
    charge.apply_in(&mut world);
    assert_eq!(world.units().get(id).unwrap().complex.power, 160);
    let (world, unit) =
        transport_world(EEUnitCategory::kUnitCategoryFortress, known::unit::B_TELEPORTER.raw().into(), 99);
    let mut h = Mock::default();
    assert!(unload_plan(&world, unit).run(&mut h, Some(unit), [3, 4], sim_world).is_none());
    assert_eq!(h.transport.event, Some((Some(unit), [3, 4])));
    assert!(h.transport.unloaded.is_none());
}
