use super::*;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::uc_mock::Mock;
use ee_data::known;

/// A unit that no table holds.
const fn u(number: usize) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(number))
}

type ClassAndUnit = (Option<UnitClassHandle>, Option<UnitHandle>);

#[derive(Default)]
pub(crate) struct Building {
    passengers: Vec<(Option<UnitHandle>, Passenger)>,
    queues: std::collections::BTreeMap<(Option<UnitHandle>, usize), Vec<Option<GoalId>>>,
    kind: Rally,
    exit: Exit,
    clears: Vec<(Option<UnitHandle>, bool)>,
    returned: Option<(Option<UnitHandle>, Option<UnitHandle>)>,
    home: Option<(Option<UnitHandle>, Option<UnitHandle>, usize)>,
    scale: Option<(Option<UnitHandle>, f32)>,
    unloaded: Option<(Option<UnitHandle>, u32, [f32; 3])>,
    drop: Option<(Option<UnitHandle>, [i32; 2])>,
    built: Option<Option<UnitHandle>>,
    quarter: i32,
    disabled: bool,
    turned: bool,
    pub(crate) power: Option<(Option<UnitClassHandle>, Option<UnitHandle>)>,
    healing: Option<(Option<UnitClassHandle>, Option<UnitHandle>)>,
    converting: bool,
    ended: Option<(Option<UnitClassHandle>, Option<UnitHandle>)>,
    mine: Option<(Option<UnitHandle>, Option<UnitHandle>)>,
    runway: ([i32; 2], i32),
    base: Option<(ClassAndUnit, i64, bool)>,
    rings: Vec<(i32, [i32; 4], bool)>,
}
impl BuildingActions for Mock {
    fn try_mine(&mut self, mine: Option<UnitHandle>, other: Option<UnitHandle>) -> bool {
        self.building.mine = Some((mine, other));
        true
    }

    fn return_to_base(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.building.returned = Some((unit, cargo))
    }
    fn update_healing(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> bool {
        assert!(self.building.power.is_none());
        self.building.healing = Some((class, unit));
        false
    }
}
impl Garrison for Mock {
    fn count(&self, unit: Option<UnitHandle>) -> usize {
        let sim_world = &mut crate::World::new();
        self.passenger_count(unit, sim_world) as usize
    }
    fn occupant(&self, _: Option<UnitHandle>, index: usize) -> Option<(Option<UnitHandle>, Passenger)> {
        let (unit, passenger) = self.building.passengers[index];
        Some((unit, passenger))
    }
    fn computer(&self, _: Option<UnitHandle>) -> bool {
        false
    }
    fn rally_ready(&mut self, unit: Option<UnitHandle>, queue: usize) -> bool {
        let sim_world = &mut crate::World::new();
        self.first_queued_goal(unit, queue, sim_world).is_some()
    }
    fn first_rally(&self, unit: Option<UnitHandle>) -> Option<Rally> {
        self.queued_order(unit, (1, 0)).filter(|o| o.goal.is_some()).map(|o| o.rally)
    }
}

impl UcbRust for Mock {
    fn select_passenger(
        &mut self,
        unit: Option<UnitHandle>,
        naval: bool,
        _sim_world: &mut crate::World,
    ) -> Option<Departure> {
        self.choose(unit, naval)
    }
    fn passenger(&self, cargo: Option<UnitHandle>) -> Passenger {
        self.building.passengers.iter().find(|p| p.0 == cargo).unwrap().1
    }
    fn clear_orders(&mut self, cargo: Option<UnitHandle>, refresh: bool) {
        self.building.clears.push((cargo, refresh))
    }
    fn queued_order(&self, unit: Option<UnitHandle>, (queue, index): (usize, usize)) -> Option<RallyOrder> {
        let orders = self.building.queues.get(&(unit, queue))?;
        Some(RallyOrder { goal: *orders.get(index)?, rally: self.building.kind, last: index + 1 == orders.len() })
    }
    fn alive(&self, _: Option<UnitHandle>) -> bool {
        true
    }
    fn unload_goal(&mut self, cargo: Option<UnitHandle>, at: [i32; 2], _sim_world: &mut crate::World) -> GoalId {
        self.building.drop = Some((cargo, at));
        GoalId::fixture(66)
    }
    fn exit(&self, _: Option<UnitHandle>) -> Exit {
        self.building.exit
    }
    fn position_passenger(
        &mut self,
        unit: Option<UnitHandle>,
        id: u32,
        _: &mut GeTransformation,
        position: &mut [f32; 3],
    ) {
        self.tag_reads.push(UnitHandle::opt_u64(unit));
        let points = self.weapon_count;
        let cargo = self.building.passengers.iter().find(|p| p.1.id == id as i32).unwrap().0;
        if points.is_some() {
            assert_eq!((unit, cargo), (u(2), u(70)));
            *position = [4.0, 5.0, 2.75];
        }
        self.building.scale = Some((cargo, position[2]));
    }
    fn unload(
        &mut self,
        unit: Option<UnitHandle>,
        id: u32,
        location: &GeTransformation,
        yaw: f32,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, ReleaseOrders) {
        self.building.unloaded = Some((unit, id, [location.m[0][3], location.m[1][3], location.m[2][3]]));
        let cargo = self.building.passengers.iter().find(|p| p.1.id == id as i32).unwrap().0;
        self.edit_unit(
            cargo,
            UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw, pitch: 0., roll: 0. }),
            sim_world,
        );
        self.set_land_planet(cargo);
        let orders = if let Some(first) = self.queued_order(cargo, (1, 0)) {
            ReleaseOrders::Own(first)
        } else {
            ReleaseOrders::for_passenger(self.exit(unit), self.passenger(cargo), |queue| {
                self.first_queued_goal(unit, queue, sim_world)
            })
        };
        (cargo, orders)
    }

    fn set_home(&mut self, cargo: Option<UnitHandle>, base: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.building.home = Some((cargo, base, self.log.len()))
    }

    fn clear_built(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.building.built = Some(unit);
    }
    fn finish_building(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        finish_building(
            &mut (self, sim_world),
            class,
            unit,
            |(h, world), unit, edit| h.edit_unit(unit, edit, world),
            |(h, sim_world)| match h.class_profile(class, sim_world).unit_type {
                known::unit::B_AIRPORT | known::unit::B_SPACE_DOCK => {
                    let mut t = GeTransformation::IDENTITY;
                    h.read_transform(unit, &mut t.m, sim_world);
                    if h.creation.unit_type == known::unit::B_AIRPORT {
                        BuildingFacing::Airport(t, h.building.quarter)
                    } else {
                        BuildingFacing::Dock(t, 0.75)
                    }
                }
                known::unit::B_NAVY_YARD => BuildingFacing::NavyYard(3),
                _ => BuildingFacing::Unchanged,
            },
        );
    }
    fn quarter(&mut self, _: [i32; 2]) -> i32 {
        self.building.quarter
    }
    fn runway(&mut self, _: Option<UnitHandle>) -> ([i32; 2], i32) {
        self.building.runway
    }
    fn base_surrounding(
        &mut self,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        _: &mut Vec<[i32; 2]>,
        corners: i64,
        append: bool,
    ) {
        self.building.base = Some(((objects.0, objects.1), corners, append))
    }
    fn disabled(&mut self, _: Option<UnitHandle>) -> bool {
        self.building.disabled
    }
    fn moving(&mut self, _: Option<UnitHandle>) -> bool {
        false
    }
    fn turn_turrets(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.building.turned = true;
    }
    fn converting(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.building.converting
    }
    fn end_conversion(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.building.ended = Some((class, unit))
    }
    fn block_ring(&mut self, corners: i32, ring: [i32; 4], _: &mut Vec<[i32; 2]>, append: bool) {
        self.building.rings.push((corners, ring, append));
    }
}
#[test]
fn a_healed_unit_with_a_goal_is_picked_to_leave() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(2);
    h.building.passengers = vec![
        (u(70), Passenger { goal: Some(GoalId::fixture(8)), ..Default::default() }),
        (u(71), Passenger { id: 333, goal: Some(GoalId::fixture(9)), healed: true, ..Default::default() }),
    ];
    assert!(select_to_release(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ExitingUnit(333)));
    // a computer player's unit keeps its goals
    assert!(h.building.clears.is_empty());
}

#[test]
fn a_human_bomber_leaves_by_its_rally_queue() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(1).with_first_goal(Some(GoalId::fixture(5)));
    h.building.passengers.push((
        u(70),
        Passenger { healed: true, human: true, family: known::family::BOMBER, paratrooper: true, ..Default::default() },
    ));
    assert!(select_to_release(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert_eq!(h.queue_reads, [(2, 4)]);
}

#[test]
fn nobody_leaves_an_empty_building() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(!select_to_release(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert!(!naval_select_to_release(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        sim_world
    ));
}

#[test]
fn a_human_ship_with_a_move_goal_leaves_the_dock() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(1);
    h.building.passengers.push((u(70), Passenger { id: 7, healed: true, human: true, ..Default::default() }));
    h.building.queues.insert((u(70), 1), [44].map(GoalId::tagged).to_vec());
    h.building.kind = Rally::Location;
    assert!(naval_select_to_release(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        sim_world
    ));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ExitingUnit(7)));
}

#[test]
fn no_exiting_unit_releases_nothing() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.building.exit.id = u32::MAX;
    release_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.building.unloaded.is_none());
}

fn airfield(mut h: Mock) -> Mock {
    h.building.exit = Exit { id: 12, traffic: 1, ..Default::default() };
    h.building.passengers.push((u(70), Passenger { id: 12, ..Default::default() }));
    h
}
#[test]
fn a_release_uses_the_passenger_frame_and_the_projected_height() {
    let sim_world = &mut crate::World::new();
    let mut h = airfield(Mock::default());
    h.weapon_count = Some(1);
    h.building.exit.traffic = 0;
    release_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.building.scale, Some((u(70), 2.75)));
    assert_eq!(h.tag_reads, [2]);
    assert_eq!(h.planet_units, [70]);
    assert_eq!(h.building.unloaded, Some((u(2), 12, [4.0, 5.0, 2.75])));
}

#[test]
fn a_released_unit_without_goals_goes_back_in() {
    let sim_world = &mut crate::World::new();
    let mut h = airfield(Mock::default());
    release_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.building.returned, Some((u(2), u(70))));
    assert_eq!(h.edits.last(), Some(&(h.log.len(), 2, UnitEdit::ExitingUnit(-1))));
    assert!(h.building.home.is_none());
}

#[test]
fn a_released_unit_copies_its_own_queue_and_takes_off() {
    let sim_world = &mut crate::World::new();
    let mut h = airfield(Mock::default());
    h.copied_goal = Some(GoalId::fixture(88));
    h.building.exit.facing = 1;
    h.building.queues.insert((u(70), 1), [42, 43].map(GoalId::tagged).to_vec());
    release_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.orientation(Some(UnitHandle::fixture(70))).yaw, std::f32::consts::PI);
    assert_eq!(h.goals_queued, [(70, GoalId::tagged(88)), (70, GoalId::tagged(88))]);
    assert_eq!(h.start_actions, [(70, EEUnitActionID::kActionTakeoff)]);
    assert_eq!(h.building.home, Some((u(70), u(2), h.action_at)));
}

#[test]
fn a_paratrooper_rally_drops_where_the_last_tile_is_free() {
    let sim_world = &mut crate::World::new();
    let mut h = airfield(Mock::default().with_first_goal(Some(GoalId::fixture(5))).with_tile(9));
    h.forced_move = Some(GoalId::fixture(55));
    h.building.passengers[0].1 = Passenger {
        id: 12,
        human: true,
        airplane: true,
        family: known::family::BOMBER,
        paratrooper: true,
        ..Default::default()
    };
    h.building.queues.insert((u(2), 4), [40, 41].map(GoalId::tagged).to_vec());
    release_unit(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.goals_queued, [(70, GoalId::tagged(55)), (70, GoalId::tagged(66))]);
    assert_eq!(h.building.drop, Some((u(70), [0, 0])));
}

#[test]
fn an_airport_faces_its_quarter() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().unit_type(known::unit::B_AIRPORT);
    h.building.quarter = 2;
    unit_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.building.built, Some(u(2)));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1)))));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::Facing(2)));
    assert!(h.edits.iter().any(|(_, unit, edit)| *unit == 2 && matches!(edit, UnitEdit::Transform(_))));
    // BaseUnitCreated's statements ran before the resource stock
    assert!(
        h.edit_at(UnitEdit::HealDelayFrom(Some(UnitClassHandle::fixture(1))))
            <= h.edit_at(UnitEdit::ResourceFrom(Some(UnitClassHandle::fixture(1))))
    );
}

#[test]
fn naval_buildings_store_facing_and_space_docks_only_turn_the_model() {
    let sim_world = &mut crate::World::new();
    let mut navy = Mock::default().unit_type(known::unit::B_NAVY_YARD);
    unit_created(&mut navy, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(navy.edited(Some(UnitHandle::fixture(2)), UnitEdit::Facing(3)));
    assert!(navy.transform_reads.is_empty());
    let mut dock = Mock::default().unit_type(known::unit::B_SPACE_DOCK);
    unit_created(&mut dock, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(dock.edited(Some(UnitHandle::fixture(2)), UnitEdit::RegenerationTimer(1000)));
    assert!(dock.edits.iter().any(|(_, unit, edit)| *unit == 2 && matches!(edit, UnitEdit::Transform(_))));
    assert!(!dock.edits.iter().any(|(_, _, edit)| matches!(edit, UnitEdit::Facing(_))));
}

#[test]
fn a_disabled_armed_building_skips_its_tick() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_life(&[true]);
    h.building.disabled = true;
    update_armed(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.ticks.is_empty());
}

#[test]
fn an_armed_building_ticks_and_rots() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().physics().with_command(EEUnitActionID::kActionUnitRotting);
    update_armed(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.building.turned);
    assert_eq!(
        h.ticks,
        [
            TickCall::Physics(Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))),
            TickCall::Orbitals(Some(UnitHandle::fixture(2))),
            TickCall::Camouflage(Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))),
            TickCall::CombatTimers(Some(UnitHandle::fixture(2))),
            TickCall::Rot(Some(UnitHandle::fixture(2)))
        ]
    );
    assert!(h.timers_at <= h.command_reads[0].1);
}

#[test]
fn a_converting_temple_keeps_its_conversion_effects() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_command(EEUnitActionID::kActionConvertEnemyUnit);
    assert!(priest_update(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert_eq!(h.building.healing, Some((Some(UnitClassHandle::fixture(1)), u(2))));
    assert_eq!(h.building.power, Some((Some(UnitClassHandle::fixture(1)), u(2))));
    assert!(h.building.ended.is_none());
    let mut h = Mock::default();
    h.building.converting = true;
    assert!(!priest_update(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::ClearConversionStart));
    assert_eq!(h.building.ended, Some((Some(UnitClassHandle::fixture(1)), u(2))));
}

#[test]
fn buildings_sit_just_above_the_ground_and_docks_on_the_water() {
    let sim_world = &mut crate::World::new();
    let mut m = GeTransformation::IDENTITY.m;
    m[2][3] = 2.0;
    let mut h = Mock::default().complex(1);
    create_unit_at(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        m,
        RecordedPlayer::from(crate::ids::PlayerId::new(3).unwrap()),
        false,
        None,
        sim_world,
    );
    // the transformation BaseCreateUnitAt levels: its z read into the levelling
    assert_eq!(h.levels[0], 2.0 + BUILDING_LIFT);
    let mut h = Mock::default().unit_type(known::unit::B_DOCK).complex(1);
    create_unit_at(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        m,
        RecordedPlayer::from(crate::ids::PlayerId::new(3).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(h.levels[0], 0.0);
}

#[test]
fn an_off_map_building_gets_the_sentinel() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().complex(1);
    create_unit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        3,
        4,
        RecordedPlayer::from(crate::ids::PlayerId::new(1).unwrap()),
        false,
        None,
        sim_world,
    );
    assert!(h.projections.is_empty());
}

#[test]
fn a_mine_ties_to_the_first_resource_it_can_gather() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock::default().tile_size(2).allocating(Some(UnitHandle::fixture(50))).with_tile(9).units_at(9, &[77, 78]);
    let mine = mining_create_unit_at(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        GeTransformation::IDENTITY.m,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(mine, Some(UnitHandle::fixture(50)));
    assert_eq!(h.building.mine, Some((u(50), u(77))));
}

#[test]
fn an_airport_ring_runs_along_its_runway() {
    let mut h = Mock::default().unit_type(known::unit::B_AIRPORT);
    h.building.runway = ([10, 20], 3);
    let mut tiles = vec![[1, 1]];
    surrounding_tiles(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        &mut tiles,
        1,
        false,
        &mut crate::World::new(),
    );
    assert!(tiles.is_empty());
    assert_eq!(h.building.rings, [(1, [10, 20, 3, 12], false)]);
    let mut h = Mock::default();
    surrounding_tiles(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        &mut tiles,
        1,
        true,
        &mut crate::World::new(),
    );
    assert_eq!(h.building.base, Some(((Some(UnitClassHandle::fixture(1)), u(2)), 1, true)));
}

#[test]
fn wall_pieces_name_their_parts() {
    let parts: Vec<(i64, bool)> = (0..9).map(wall_piece_part).collect();
    assert_eq!(
        parts,
        [(3, true), (0, false), (0, true), (3, false), (1, false), (2, false), (1, true), (1, false), (2, true)]
    );
}

#[test]
fn borrowed_selection_skips_damaged_cargo_and_refetches_rally_orders() {
    use crate::unit_ids::EEUnitGoalKind as K;
    use crate::units::goals::grow_unit_goal_queues;
    use crate::world::Unit;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(K::kGoalExplore, false, 0);
    let mut damaged = Box::new(Unit::new(true));
    damaged.unit.hit_points = 1;
    let (damaged, _) = world.units_mut().insert(damaged, true);
    let mut plane = Box::new(Unit::new(true));
    plane.unit.hit_points = 0;
    world.units_mut().name(&mut plane);
    grow_unit_goal_queues(&mut plane, 2);
    plane.owned_goal_queue_mut(1).unwrap().goals.push(Some(goal));
    let (plane_id, plane) = world.units_mut().insert(plane, true);
    let mut base = Box::new(Unit::new(true));
    base.complex.cargo.extend([None, Some(damaged), Some(plane_id)]);
    let (_, base) = world.units_mut().insert(base, true);
    let choice = (&world).choose(Some(base), false).unwrap();
    assert_eq!(choice.cargo, Some(plane));
    assert_eq!(choice.rally, Some(Rally::Explore));
    assert!(RallyOrder::read(&world, Some(plane), (1, 0)).unwrap().last);
    world.units_mut().get_mut(plane_id).unwrap().owned_goal_queue_mut(1).unwrap().goals.insert(0, None);
    assert!(!RallyOrder::read(&world, Some(plane), (1, 0)).unwrap().last);
    assert!((&world).choose(Some(base), false).is_none());
    assert_eq!(RallyOrder::read(&world, Some(plane), (1, 1)).unwrap().rally, Rally::Explore);
}

#[test]
fn release_rechecks_goals_after_the_passenger_has_been_unloaded() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut plane = Box::new(Unit::new(true));
    plane.rts.unit_id = 52;
    plane.unit.hit_points = 0;
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalExplore, false, 0);
    plane.complex.goal_state = Some(goal);
    world.units_mut().name(&mut plane);
    crate::units::goals::grow_unit_goal_queues(&mut plane, 2);
    let (key, cargo) = world.units_mut().insert(plane, true);
    let mut base = Box::new(Unit::new(true));
    base.complex.cargo.push(Some(key));
    let (base_key, unit) = world.units_mut().insert(base, true);
    assert_eq!(reserve_departure(&mut world, Some(unit), false).unwrap().cargo, Some(cargo));
    assert_eq!(world.units().get(base_key).unwrap().complex.exiting_unit_id, 52);
    world.units_mut().get_mut(base_key).unwrap().complex.cargo.clear();
    assert!(matches!(ReleaseOrders::landed(&mut world, Some(unit), Some(cargo), 0.5), ReleaseOrders::Takeoff));
    let passenger = world.units().get(key).unwrap();
    assert_eq!(passenger.complex.planet_id, 1);
    assert!((passenger.complex.orientation.yaw - 0.5).abs() < 1e-5);
    world.units_mut().get_mut(key).unwrap().complex.goal_state = None;
    assert!(matches!(ReleaseOrders::read(&world, Some(unit), Some(cargo)), ReleaseOrders::Return));
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(1).unwrap().goals.push(Some(goal));
    assert!(matches!(
        ReleaseOrders::read(&world, Some(unit), Some(cargo)),
        ReleaseOrders::Own(RallyOrder { rally: Rally::Explore, .. })
    ));
}

#[test]
fn mine_scan_uses_widened_bounds_and_skips_an_absent_map() {
    assert_eq!(
        mine_tiles([i32::MAX, -1], 2).collect::<Vec<_>>(),
        [[i32::MAX, -1], [i32::MAX, 0], [i32::MIN, -1], [i32::MIN, 0]]
    );
    assert_eq!(mine_deposit(&crate::World::new(), None, [0; 2], 2), None);
}

#[test]
fn water_buildings_skip_terrain_and_only_on_map_buildings_get_lift() {
    for kind in [known::unit::B_DOCK, known::unit::B_NAVY_YARD] {
        assert_eq!(building_site(kind, [2, 3], |_| unreachable!()), [2.5, 3.5, 0.]);
    }
    assert_eq!(building_site(ClassId::new(0), [2, 3], |_| None), [-10000., -10000., 0.]);
    assert_eq!(
        building_site(ClassId::new(0), [2, 3], |center| {
            assert_eq!(center, [2.5, 3.5, 0.]);
            Some([2., 3., -1.])
        }),
        [2., 3., -1. + BUILDING_LIFT]
    );
}

#[test]
fn passenger_projection_uses_the_current_manifest_and_passenger_frame() {
    let mut world = crate::World::new();
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.unit_id = 19;
    plane.physical_model.frame = 8;
    let (id, handle) = world.units_mut().insert(plane, true);
    let mut building = Box::new(crate::world::Unit::new(true));
    building.complex.cargo.push(Some(id));
    let (base, unit) = world.units_mut().insert(building, true);
    let exit = PassengerExit::read(&world, Some(unit), 19).unwrap();
    assert_eq!((exit.cargo, exit.frame), (Some(handle), 8));
    assert!(exit.carrier_scale.is_none() && exit.flight.is_none());
    world.units_mut().get_mut(base).unwrap().complex.cargo.clear();
    assert!(PassengerExit::read(&world, Some(unit), 19).is_none());
}

#[test]
fn a_tiled_mine_uses_terrain_height_before_scanning_its_new_footprint() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .complex(1)
        .tile_size(1)
        .allocating(Some(UnitHandle::fixture(50)))
        .with_tile(9)
        .units_at(9, &[77]);
    h.elevation = 2.0;
    let mine = mining_create_unit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        3,
        4,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(mine, Some(UnitHandle::fixture(50)));
    assert_eq!(h.levels[0], 2.0 + BUILDING_LIFT);
    assert_eq!(h.building.mine, Some((u(50), u(77))));
    assert_eq!(h.tile_queries, [[3, 4], [3, 4]]);
}

#[test]
fn space_placement_keeps_the_projected_transform_for_the_caller() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().complex(1).cruise(4.);
    h.leveled = Some(2.);
    let mut t = GeTransformation::IDENTITY;
    space_create_unit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        &mut t,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(h.levels, [4.]);
    assert_eq!(t.m[2][3], 4.);
}

#[test]
fn rally_tile_follows_target_health_and_retains_the_issued_goal_id() {
    use crate::unit_ids::EEUnitGoalKind;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.tile_xy = Some([9, 3]);
    unit.unit.hit_points = 1;
    unit.physical_model.location.m[0][3] = 4.;
    let (id, target) = world.units_mut().insert(unit, false);
    let kind = EEUnitGoalKind::kGoalAttackUnit;
    let goal = world.goals_mut().alloc(kind, false, 0);
    let attack = crate::combat::goal_attack::EeCombatAttackGoal { target: Some(target), ..Default::default() };
    world.goals_mut().set_kind_state(goal, crate::world::GoalKind::AttackUnit(attack));
    world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(goal);
    assert_eq!(crate::units::uc_rest::flight_origin(&world, Some(target)), ([4., 0., 0.], Some(goal), Some(kind)));
    assert_eq!(attack_destination(&world, Some(goal), true), None);
    assert_eq!(attack_destination(&world, Some(goal), false), Some([9, 3]));
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    assert_eq!(attack_destination(&world, Some(goal), true), Some([9, 3]));
}
