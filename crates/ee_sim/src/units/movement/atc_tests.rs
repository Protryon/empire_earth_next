//! atc.rs's tests: the bodies over a mock world of units (each a small number as its arena slot).

use super::*;
use crate::ids::FamilyId;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
struct U {
    weight: i64,
    capacity: i64,
    refs: i64,
    clearance: bool,
    hp: i64,
    cargo_room: i64,
    cargo: Vec<UnitId>,
    family: FamilyId,
    command: EEUnitActionID,
    exiting: Option<UnitId>,
    tile: (i64, i64),
    loc: [f32; 3],
    traffic: i64,
    cruise: f32,
    container: bool,
    home: Option<UnitId>,
    aircraft: bool,
    killed: bool,
    rerouted: Option<UnitId>,
}

#[derive(Default)]
struct World {
    units: BTreeMap<usize, U>,
    /// the control a kill reenters (the plane's weight off the used cargo, as `EEComplexUnit::Kill` does)
    atc: Option<crate::ids::AtcId>,
    requeue_on_reroute: Option<AtcRef>,
    append_on_release: Option<(AtcRef, UnitId)>,
    idle_on_release: Option<UnitId>,
    released: Vec<usize>,
    clearance_at_release: Vec<bool>,
}

fn u(n: usize) -> UnitId {
    UnitId::from_parts(n as u32, 1)
}

/// The queued planes' numbers, in order.
fn planes(queue: &VecDeque<Item>) -> Vec<usize> {
    queue.iter().map(|item| item.unit.live().expect("a repaired queue").slot_index()).collect()
}

impl World {
    fn unit(&mut self, unit: UnitId) -> &mut U {
        self.units.get_mut(&unit.slot_index()).expect("a mock unit")
    }
    fn add(&mut self, n: usize, x: U) {
        self.units.insert(n, x);
    }
}

impl PlaneRecords for World {
    fn capacity(&self, _: &crate::World, unit: UnitId) -> i32 {
        self.units[&unit.slot_index()].capacity as i32
    }
    fn tile(&self, _: &crate::World, unit: UnitId) -> (i64, i64) {
        self.units[&unit.slot_index()].tile
    }
    fn home_base(&self, _: &crate::World, unit: UnitId) -> Option<UnitId> {
        self.units[&unit.slot_index()].home
    }
    fn in_container(&self, _: &crate::World, unit: UnitId) -> bool {
        self.units[&unit.slot_index()].container
    }
    fn position(&self, _: &crate::World, unit: UnitId) -> [f32; 3] {
        self.units[&unit.slot_index()].loc
    }
    fn traffic_type(&self, _: &crate::World, unit: UnitId) -> i64 {
        self.units[&unit.slot_index()].traffic
    }
    fn cruise_altitude(&self, _: &crate::World, unit: UnitId) -> f32 {
        self.units[&unit.slot_index()].cruise
    }
    fn hit_points(&self, _: &crate::World, unit: UnitId) -> i32 {
        self.units[&unit.slot_index()].hp as i32
    }
    fn command_type(&self, _: &crate::World, unit: UnitId) -> EEUnitActionID {
        self.units[&unit.slot_index()].command
    }
    fn family(&self, _: &crate::World, unit: UnitId) -> FamilyId {
        self.units[&unit.slot_index()].family
    }
    fn is_aircraft(&self, _: &crate::World, unit: UnitId) -> bool {
        self.units[&unit.slot_index()].aircraft
    }
    fn unit_id(&self, _: &crate::World, unit: UnitId) -> u32 {
        unit.index() + 0x1000
    }
    fn weight(&self, _: &crate::World, unit: UnitId) -> i32 {
        self.units[&unit.slot_index()].weight as i32
    }
    fn slot_room(&self, _: &crate::World, slot: &Slot) -> i32 {
        let airport = &self.units[&slot.airport.live().unwrap().slot_index()];
        slot.room(
            airport.cargo_room as i32,
            |p| airport.cargo.contains(&p),
            |p| self.units[&p.slot_index()].weight as i32,
        )
    }
    fn release_exiting(&mut self, _: &mut crate::World, airport: UnitId, plane: UnitId) {
        if self.unit(airport).exiting == Some(plane) {
            self.unit(airport).exiting = None;
        }
    }
    fn set_clearance(&mut self, _: &mut crate::world::Units, unit: UnitId, requested: bool) -> bool {
        let plane = self.unit(unit);
        if requested && plane.hp as i32 <= 0 {
            return false;
        }
        plane.clearance = requested;
        requested
    }
    fn reference(&mut self, _: &mut crate::World, unit: UnitId) {
        self.unit(unit).refs += 1;
    }
    fn resolve(&self, _: &crate::World, id: SavedUnitId) -> Option<UnitId> {
        let n = id.raw() as usize - 0x1000;
        self.units.contains_key(&n).then(|| u(n))
    }
}

impl World {
    fn run<P: Phase>(&mut self, control: AtcRef, mut phase: P) -> P::Output {
        loop {
            let result = crate::world::game_hooks::with_world_mut(|world| {
                phase.advance(&mut Traffic { world, control, planes: self })
            });
            match result {
                Continue(result) => return result,
                Break(Action::Release(unit)) => self.dereference(unit),
                Break(Action::Kill { unit, .. }) => self.kill(unit),
                Break(Action::Reroute(plane, target)) => self.reroute(plane, target),
            }
        }
    }
    fn dereference(&mut self, unit: UnitId) {
        self.released.push(unit.slot_index());
        self.clearance_at_release.push(self.units[&unit.slot_index()].clearance);
        self.unit(unit).refs -= 1;
        if let Some(plane) = self.idle_on_release.take() {
            self.unit(plane).command = EEUnitActionID::kActionIdle;
        }
        if let Some((control, airport)) = self.append_on_release.take() {
            add_airport(control, self, airport);
        }
    }
    fn kill(&mut self, unit: UnitId) {
        self.unit(unit).killed = true;
        self.unit(unit).hp = 0;
        if let Some(atc) = self.atc {
            crate::world::game_hooks::with_world_mut(|world| {
                Traffic { world, control: AtcRef(atc), planes: self }.remove_weight(unit)
            });
        }
    }
    fn reroute(&mut self, plane: UnitId, target: UnitId) {
        self.unit(plane).home = Some(target);
        self.unit(plane).rerouted = Some(target);
        if let Some(control) = self.requeue_on_reroute {
            assert_eq!(queue_request(control, self, target, plane, RequestKind::LANDING), 0);
        }
    }
}

fn add_airport(control: AtcRef, planes: &mut World, airport: UnitId) {
    crate::world::game_hooks::with_world_mut(|world| Traffic { world, control, planes }.add_airport(airport));
}
fn queue_request(p: AtcRef, w: &mut World, airport: UnitId, unit: UnitId, kind: RequestKind) -> i32 {
    w.run(p, Request::new(airport, unit, Some(kind)))
}
fn clear_airport_queue(p: AtcRef, w: &mut World, airport: UnitId, kind: i32) -> bool {
    w.run(p, Departures { mode: Cancel::Idle { airport, filter: kind.into() }, pending: None })
}
fn candidates(p: AtcRef, w: &World, airport: UnitId) -> Vec<Candidate> {
    crate::world::game_hooks::with_world(|world| p.control(world).candidates_in(world, w, airport))
}
fn destroy(p: AtcRef, w: &mut World) {
    let mut s = 0;
    while s < p.slot_count() {
        w.run(p, ReleaseSlot::new(s));
        s += 1;
    }
    p.with(|a| a.slots.clear());
}
fn airport(capacity: i64, room: i64, tile: (i64, i64)) -> U {
    U { capacity, cargo_room: room, hp: 100, tile, ..Default::default() }
}

fn plane(weight: i64) -> U {
    U { weight, hp: 10, aircraft: true, cruise: 20.0, traffic: 1, ..Default::default() }
}

/// Airports 1 (room 4, at 0,0), 2 (room 10, at 3,4) and 3 (room 10, at 1,1) in that order; planes 10..14 of weight 2.
fn world() -> (World, AtcRef) {
    let mut w = World::default();
    w.add(1, airport(4, 4, (0, 0)));
    w.add(2, airport(10, 10, (3, 4)));
    w.add(3, airport(10, 10, (1, 1)));
    for n in 10..15 {
        w.add(n, plane(2));
    }
    let p = AtcRef::new(alloc_atc(EeUnitsAtc::default()));
    for n in 1..4 {
        add_airport(p, &mut w, u(n));
    }
    (w, p)
}

#[test]
fn restore_replaces_the_saved_control_without_touching_another_players_airports() {
    let mut arena = crate::World::new();
    let control = EeUnitsAtc { used_cargo: 0, max_cargo: 24, slots: (1..=3).map(|i| Slot::new(u(i))).collect() };
    let p = arena.atcs_mut().insert(control.clone());
    let other = arena.atcs_mut().insert(control.clone());
    let mut loaded = EeUnitsAtc { used_cargo: -2, max_cargo: 12, slots: vec![Slot::new(u(7))] };
    loaded.slots[0].takeoff.push_back(Item::new(u(31), RequestKind::from_saved(2)));
    RestoreControl(p, loaded.clone()).apply_in(&mut arena);
    assert_eq!(arena.atcs().get(p), Some(&loaded));
    assert_eq!(arena.atcs().get(other), Some(&control));
}

#[test]
fn airports_add_their_capacity_and_a_reference() {
    let (w, p) = world();
    assert_eq!(p.with(|a| a.max_cargo), 24);
    assert_eq!(p.with(|a| a.slots.len()), 3);
    assert_eq!(w.units[&1].refs, 1);
}

#[test]
fn queue_request_refuses_unknown_airports_full_landings_and_overused_cargo() {
    let (mut w, p) = world();
    assert_eq!(queue_request(p, &mut w, u(9), u(10), RequestKind::LANDING), 3);
    assert_eq!(queue_request(p, &mut w, u(1), u(10), RequestKind::LANDING), 0);
    assert_eq!(queue_request(p, &mut w, u(1), u(11), RequestKind::LANDING), 0);
    // airport 1 has room 4: a third plane of weight 2 does not fit
    assert_eq!(queue_request(p, &mut w, u(1), u(12), RequestKind::LANDING), 7);
    assert_eq!(w.units[&10].refs, 1);
    assert_eq!(w.units[&12].refs, 0);
    // a requeue moves the plane: still one entry
    w.unit(u(10)).clearance = true;
    assert_eq!(queue_request(p, &mut w, u(1), u(10), RequestKind::TAKEOFF), 0);
    assert!(!w.units[&10].clearance);
    assert_eq!(p.with(|a| a.slots[0].landing.len()), 1);
    assert_eq!(p.with(|a| a.slots[0].takeoff.len()), 1);
    assert_eq!(w.units[&10].refs, 1);
    // Other takeoff codes remain distinct from the ordinary request.
    let unusual = RequestKind::from_saved(u32::MAX);
    assert_eq!(queue_request(p, &mut w, u(2), u(13), unusual), 0);
    assert_eq!(p.with(|a| a.slots[1].takeoff.back().unwrap().kind.saved()), u32::MAX);
    // used over max: only kind 0 still queues
    p.with(|a| a.used_cargo = 100);
    assert_eq!(queue_request(p, &mut w, u(2), u(13), unusual), REFUSED);
    assert_eq!(queue_request(p, &mut w, u(2), u(13), RequestKind::LANDING), 3);
    assert_eq!(queue_request(p, &mut w, u(2), u(13), RequestKind::TAKEOFF), 0);
}

#[test]
fn room_counts_landings_outside_and_departures_inside() {
    let (mut w, p) = world();
    queue_request(p, &mut w, u(2), u(10), RequestKind::LANDING);
    queue_request(p, &mut w, u(2), u(11), RequestKind::LANDING);
    w.unit(u(2)).cargo = vec![u(11), u(12)];
    queue_request(p, &mut w, u(2), u(12), RequestKind::TAKEOFF);
    // 10 - 2 (plane 10 not inside) + 2 (plane 12 inside, leaving)
    assert_eq!(with_atc(p.id(), |a| a.slots[1].room(10, |x| x == u(11) || x == u(12), |_| 2)), Some(10));
    assert_eq!(crate::world::game_hooks::with_world(|world| free_cargo_weight(world, p, &w, u(2))), 10);
    assert_eq!(crate::world::game_hooks::with_world(|world| free_cargo_weight(world, p, &w, u(7))), -1);
}

#[test]
fn candidates_are_the_other_airports_with_room_nearest_first() {
    let (mut w, p) = world();
    let c = candidates(p, &w, u(1));
    assert_eq!(c.iter().map(|c| c.airport.slot_index()).collect::<Vec<_>>(), vec![3, 2]);
    assert_eq!(c[0].distance, 2.0);
    assert_eq!(c[1].distance, 25.0);
    // equal distances keep the slots' order
    w.unit(u(3)).tile = (3, 4);
    let c = candidates(p, &w, u(1));
    assert_eq!(c.iter().map(|c| c.airport.slot_index()).collect::<Vec<_>>(), vec![2, 3]);
    // no room: no candidate
    w.unit(u(2)).cargo_room = 0;
    assert_eq!(candidates(p, &w, u(1)).len(), 1);
    // plane 10 stands on airport 1's tile
    assert_eq!(crate::world::game_hooks::with_world(|world| find_nearest_airport(world, p, &w, u(10))), Some(u(1)));
    p.with(|a| a.used_cargo = a.max_cargo + 1);
    assert_eq!(crate::world::game_hooks::with_world(|world| find_nearest_airport(world, p, &w, u(10))), None);
}

#[test]
fn clearing_departures_observes_command_changes_made_by_release() {
    let (mut w, p) = world();
    for n in [10, 11, 12] {
        assert_eq!(queue_request(p, &mut w, u(1), u(n), RequestKind::TAKEOFF), 0);
        w.unit(u(n)).clearance = true;
    }
    w.unit(u(11)).command = EEUnitActionID::kActionIdle;
    w.idle_on_release = Some(u(12));
    assert!(!clear_airport_queue(p, &mut w, u(1), -1));
    assert!(clear_airport_queue(p, &mut w, u(1), 0));
    assert_eq!(w.released, [11, 12]);
    assert_eq!(w.clearance_at_release, [false, false]);
    assert_eq!(p.with(|a| a.slots[0].takeoff[0].unit), Listed::Live(u(10)));
    assert!(p.with(|a| a.slots[0].takeoff.len() == 1));
}

#[test]
fn clear_airport_queue_drops_idle_planes_of_the_kind() {
    let (mut w, p) = world();
    w.unit(u(10)).family = known::family::BOMBER;
    w.unit(u(10)).command = EEUnitActionID::kActionIdle;
    w.unit(u(11)).family = known::family::BOMBER;
    w.unit(u(11)).command = EEUnitActionID::kActionReacquireGoal;
    w.unit(u(12)).family = known::family::AIRCRAFT;
    w.unit(u(12)).command = EEUnitActionID::kActionIdle;
    w.unit(u(1)).exiting = Some(u(10));
    for n in 10..13 {
        queue_request(p, &mut w, u(1), u(n), RequestKind::TAKEOFF);
    }
    assert!(clear_airport_queue(p, &mut w, u(1), 2));
    assert_eq!(p.with(|a| planes(&a.slots[0].takeoff)), vec![11, 12]);
    assert_eq!(w.units[&1].exiting, None);
    assert_eq!(w.units[&10].refs, 0);
    assert!(!clear_airport_queue(p, &mut w, u(1), 3));
    assert!(clear_airport_queue(p, &mut w, u(1), 0));
    assert_eq!(p.with(|a| a.slots[0].takeoff.len()), 1);
}

#[test]
fn queue_position_and_length_read_the_home_airport() {
    let (mut w, p) = world();
    queue_request(p, &mut w, u(2), u(10), RequestKind::TAKEOFF);
    queue_request(p, &mut w, u(2), u(11), RequestKind::TAKEOFF);
    queue_request(p, &mut w, u(2), u(12), RequestKind::LANDING);
    w.unit(u(11)).home = Some(u(2));
    w.unit(u(12)).home = Some(u(2));
    assert_eq!(
        crate::world::game_hooks::with_world(|world| queue_position(world, p, &w, u(11), AirportQueue::Takeoff)),
        1
    );
    assert_eq!(
        crate::world::game_hooks::with_world(|world| queue_position(world, p, &w, u(11), AirportQueue::Landing)),
        -1
    );
    assert_eq!(
        crate::world::game_hooks::with_world(|world| queue_position(world, p, &w, u(12), AirportQueue::Landing)),
        0
    );
    assert_eq!(p.with(|a| a.queue_length(u(2))), 2);
    assert_eq!(p.with(|a| a.queue_length(u(1))), 0);
    assert!(w.run(p, Departures { mode: Cancel::First(u(10)), pending: None }));
    assert!(!w.run(p, Departures { mode: Cancel::First(u(10)), pending: None }));
    w.run(p, Request::new(u(2), u(12), None));
    assert!(p.with(|a| a.slots[1].landing.is_empty()));
}

#[test]
fn takeoffs_clear_until_the_first_still_leaving() {
    let (mut w, p) = world();
    for n in 10..13 {
        queue_request(p, &mut w, u(2), u(n), RequestKind::TAKEOFF);
    }
    w.unit(u(10)).loc = [0.0, 0.0, 1.0]; // 1 >= 20 * 0.05 + 0: done
    w.unit(u(11)).hp = 0; // dead: dropped
    w.unit(u(12)).loc = [0.0, 0.0, 0.5]; // still climbing
    assert!(!w.run(p, Takeoffs { slot: 1, ..Default::default() }));
    assert_eq!(p.with(|a| planes(&a.slots[1].takeoff)), vec![12]);
    assert!(w.units[&12].clearance);
    assert!(!w.units[&10].clearance);
    // type 2: by distance (sqrt 6) from the airport
    w.unit(u(12)).traffic = 2;
    w.unit(u(12)).loc = [2.0, 1.0, 1.0];
    assert!(!w.run(p, Takeoffs { slot: 1, ..Default::default() }));
    w.unit(u(12)).loc = [2.0, 1.0, 1.01];
    assert!(w.run(p, Takeoffs { slot: 1, ..Default::default() }));
}

#[test]
fn landings_stop_at_the_first_landed_and_reroute_an_overfull_airport() {
    let (mut w, p) = world();
    p.with(|a| {
        a.slots[0].landing.push_back(Item::new(u(10), RequestKind::LANDING));
        a.slots[0].landing.push_back(Item::new(u(11), RequestKind::LANDING));
        a.slots[0].landing.push_back(Item::new(u(12), RequestKind::LANDING));
    });
    w.unit(u(1)).cargo_room = -4; // overfull: -4 - 6 < -2
    w.unit(u(11)).container = true;
    assert!(w.run(p, Landings::default()));
    // plane 10 went to the nearest airport with room (3), plane 11 landed and left the queue, 12 is untouched
    assert_eq!(w.units[&10].rerouted, Some(u(3)));
    assert_eq!(p.with(|a| planes(&a.slots[2].landing)), vec![10]);
    assert_eq!(p.with(|a| planes(&a.slots[0].landing)), vec![10, 12]);
    // the requeue at airport 3 revoked plane 10's clearance; plane 11 had it when it landed
    assert!(!w.units[&10].clearance);
    assert!(w.units[&11].clearance);
    assert!(!w.units[&12].clearance);
}

#[test]
fn a_lost_airport_kills_low_departures_and_sends_landings_away() {
    let (mut w, p) = world();
    w.unit(u(12)).weight = 20; // no airport has room for it
    crate::world::game_hooks::with_world_mut(|world| {
        let weight = w.weight(world, u(10));
        add_cargo_weight(world, p, weight)
    });
    crate::world::game_hooks::with_world_mut(|world| {
        let weight = w.weight(world, u(11));
        add_cargo_weight(world, p, weight)
    });
    crate::world::game_hooks::with_world_mut(|world| {
        let weight = w.weight(world, u(12));
        add_cargo_weight(world, p, weight)
    });
    queue_request(p, &mut w, u(1), u(10), RequestKind::TAKEOFF);
    queue_request(p, &mut w, u(1), u(11), RequestKind::LANDING);
    p.with(|a| a.slots[0].landing.push_back(Item::new(u(12), RequestKind::LANDING)));
    w.unit(u(12)).refs += 1;
    w.unit(u(1)).hp = 0;
    w.atc = Some(p.id());
    w.run(p, Airports::default());
    assert!(w.units[&10].killed);
    assert_eq!(w.units[&11].rerouted, Some(u(3)));
    assert!(w.units[&12].killed);
    assert_eq!(p.with(|a| a.slots.len()), 2);
    assert_eq!(p.with(|a| a.max_cargo), 20);
    // the kills took their weight off (reentering the control)
    assert_eq!(p.with(|a| a.used_cargo), 2);
    for n in [1, 10, 11, 12] {
        assert_eq!(w.units[&n].refs, 0, "unit {n}");
    }
}

#[test]
fn rerouting_can_reenter_the_control_before_the_lost_airport_is_removed() {
    let (mut w, p) = world();
    assert_eq!(queue_request(p, &mut w, u(1), u(10), RequestKind::LANDING), 0);
    w.requeue_on_reroute = Some(p);
    w.run(p, Airports { remove: Some(u(1)), ..Default::default() });
    assert_eq!(w.units[&10].home, Some(u(3)));
    assert_eq!(
        crate::world::game_hooks::with_world(|world| queue_position(world, p, &w, u(10), AirportQueue::Landing)),
        0
    );
    assert_eq!(w.units[&10].refs, 1);
    assert_eq!(w.units[&1].refs, 0);
    destroy(p, &mut w);
    assert_eq!(w.units[&10].refs, 0);
}

#[test]
fn replaced_planes_hand_over_their_entries_and_weight() {
    let (mut w, p) = world();
    crate::world::game_hooks::with_world_mut(|world| {
        let weight = w.weight(world, u(10));
        add_cargo_weight(world, p, weight)
    });
    queue_request(p, &mut w, u(1), u(10), RequestKind::LANDING);
    queue_request(p, &mut w, u(2), u(10), RequestKind::TAKEOFF);
    w.unit(u(11)).weight = 3;
    w.run(p, Swaps { remaining: &[(Some(u(10)), Some(u(11)))], sweep: None });
    assert_eq!(p.with(|a| a.used_cargo), 3);
    assert_eq!(p.with(|a| a.slots[1].takeoff[0].unit), Listed::Live(u(11)));
    assert_eq!((w.units[&10].refs, w.units[&11].refs), (0, 2));
    // no aircraft any more: out of every queue
    w.unit(u(12)).aircraft = false;
    w.run(p, Swaps { remaining: &[(Some(u(11)), Some(u(12)))], sweep: None });
    assert!(p.with(|a| a.slots.iter().all(|s| s.landing.is_empty() && s.takeoff.is_empty())));
    assert_eq!(p.with(|a| a.used_cargo), 0);
}

#[test]
fn repair_turns_ids_into_units_and_drops_the_missing() {
    let mut w = World::default();
    w.add(1, airport(4, 4, (0, 0)));
    w.add(10, plane(2));
    let mut a = EeUnitsAtc::default();
    let mut s = Slot::new(SavedUnitId::new(0x1001));
    s.landing.push_back(Item::new(SavedUnitId::new(0x1000 + 10), RequestKind::LANDING));
    s.landing.push_back(Item::new(SavedUnitId::new(0x1099), RequestKind::LANDING));
    a.slots.push(s);
    a.slots.push(Slot::new(SavedUnitId::new(0x1077)));
    let p = AtcRef::new(alloc_atc(a));
    crate::world::game_hooks::with_world_mut(|world| Traffic { world, control: p, planes: &mut w }.repair());
    assert_eq!(p.with(|a| a.slots.len()), 1);
    assert_eq!(p.with(|a| a.slots[0].airport), Listed::Live(u(1)));
    assert_eq!(p.with(|a| planes(&a.slots[0].landing)), vec![10]);
    assert_eq!((w.units[&1].refs, w.units[&10].refs), (1, 1));
}

#[test]
fn the_checksum_and_the_dump_read_every_entry() {
    let (mut w, p) = world();
    queue_request(p, &mut w, u(2), u(10), RequestKind::LANDING);
    queue_request(p, &mut w, u(2), u(11), RequestKind::TAKEOFF);
    p.with(|a| a.used_cargo = 3);
    let ids = 0x1001 + 0x1002 + 0x1003 + 0x100a + 1 + 0x100b;
    let queues = p.with(|atc| atc.clone());
    assert_eq!(queues.checksum_with(|unit| unit.live().unwrap().index() + 0x1000), 24 + 3 + ids);
    let mut lines = Vec::new();
    crate::world::game_hooks::with_world(|world| dump(world, p, &w, &mut lines));
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0], "EEAirTrafficControl::DumpOOSInformation - The max cargo weight is 24\n");
    assert_eq!(lines[3], "EEAirTrafficControl::DumpOOSInformation - The Airport 1 ID is #00001002\n");
    assert_eq!(
        lines[4],
        "EEAirTrafficControl::DumpOOSInformation - The Landing Request 0 has a unit ID of #0000100a with a request of 1\n"
    );
    assert_eq!(
        lines[5],
        "EEAirTrafficControl::DumpOOSInformation - The Takeoff Request 0 has a unit ID of #0000100b with a request of 0\n"
    );
}

#[test]
fn the_destructor_releases_every_plane_and_airport() {
    let (mut w, p) = world();
    queue_request(p, &mut w, u(2), u(10), RequestKind::LANDING);
    queue_request(p, &mut w, u(2), u(11), RequestKind::TAKEOFF);
    destroy(p, &mut w);
    assert!(p.with(|a| a.slots.is_empty()));
    assert!(w.units.values().all(|x| x.refs == 0));
}

#[test]
fn destroy_rechecks_slots_after_reentrant_dereference() {
    let (mut w, p) = world();
    w.add(4, airport(2, 2, (5, 5)));
    w.append_on_release = Some((p, u(4)));
    queue_request(p, &mut w, u(2), u(10), RequestKind::LANDING);
    queue_request(p, &mut w, u(2), u(11), RequestKind::TAKEOFF);
    w.released.clear();
    destroy(p, &mut w);
    assert_eq!(w.released, [1, 11, 10, 2, 3, 4]);
    assert!(w.units.values().all(|unit| unit.refs == 0));
}

#[test]
fn removing_a_plane_reenters_before_revocation_and_keeps_the_next_item() {
    let (mut w, p) = world();
    w.add(4, airport(4, 4, (8, 8)));
    for n in [10, 11] {
        assert_eq!(queue_request(p, &mut w, u(1), u(n), RequestKind::TAKEOFF), 0);
        w.unit(u(n)).clearance = true;
    }
    w.append_on_release = Some((p, u(4)));
    w.run(p, Sweep::new(0, Selection::Remove(u(10))));
    assert_eq!(p.slot_count(), 4);
    assert_eq!(p.with(|a| a.slots[3].airport), Listed::Live(u(4)));
    assert_eq!(p.with(|a| a.slots[0].takeoff[0].unit), Listed::Live(u(11)));
    assert_eq!(w.released, [10]);
    assert_eq!(w.clearance_at_release, [true]);
    assert!(!w.units[&10].clearance);
    assert!(w.units[&11].clearance);
    destroy(p, &mut w);
    assert!(w.units.values().all(|unit| unit.refs == 0));
}

#[test]
fn retirement_keeps_the_controller_visible_and_rechecks_generation_after_callbacks() {
    use super::super::player::PlayerMutation;
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    initialize_player(&mut world, player);
    let original = world.player_by_handle(player).unwrap().objects.air_traffic[0].unwrap();
    let mut state = RetireControl { player, index: 0, controller: None, slot: 0 };
    world.atcs_mut().get_mut(original).unwrap().slots.push(Slot::new(SavedUnitId::new(0)));
    assert_eq!(state.apply_in(&mut world), Some(original));
    assert_eq!(world.player_by_handle(player).unwrap().objects.air_traffic[0], Some(original));
    // An airport callback removed this controller and reused its slot.
    world.atcs_mut().remove(original);
    let replacement = world.atcs_mut().insert(EeUnitsAtc::default());
    assert_ne!(replacement, original);
    state.slot += 1;
    assert_eq!(state.apply_in(&mut world), None);
    assert_eq!(world.player_by_handle(player).unwrap().objects.air_traffic[0], None);
    assert!(world.atcs().get(replacement).is_some());
}

#[test]
fn equal_controller_ids_keep_aircraft_load_and_routing_in_the_supplied_world() {
    let mut planes = World::default();
    planes.add(1, airport(4, 4, (0, 0)));
    planes.add(2, airport(8, 8, (3, 4)));
    planes.add(10, plane(2));
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let control =
        AtcRef::new(first.atcs_mut().insert(EeUnitsAtc { slots: vec![Slot::new(u(1))], max_cargo: 4, used_cargo: 0 }));
    let other = second.atcs_mut().insert(EeUnitsAtc { slots: vec![Slot::new(u(2))], max_cargo: 8, used_cargo: 0 });
    assert_eq!(control.id(), other);
    let weight = planes.weight(&first, u(10));
    add_cargo_weight(&mut first, control, weight);
    assert_eq!(control.control(&first).used_cargo, 2);
    assert_eq!(control.control(&second).used_cargo, 0);
    assert_eq!(free_cargo_weight(&first, control, &planes, u(1)), 4);
    assert_eq!(free_cargo_weight(&second, control, &planes, u(1)), -1);
    assert_eq!(find_nearest_airport(&first, control, &planes, u(10)), Some(u(1)));
    assert_eq!(find_nearest_airport(&second, control, &planes, u(10)), Some(u(2)));
}

#[test]
fn registered_planes_and_callbacks_stay_with_the_queue_owner() {
    use crate::world::game_hooks::TestOwner;
    // Arena IDs repeat between worlds. Unlisted units keep the second pair distinct.
    fn fixture(unlisted: usize) -> (TestOwner, AtcId, UnitId, UnitId) {
        let mut world = crate::World::new();
        for _ in 0..unlisted {
            world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        }
        let id = world.atcs_mut().insert(EeUnitsAtc::default());
        let mut airport = Box::new(crate::world::Unit::new(true));
        airport.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        airport.complex.cargo_room = 5;
        let (airport, _) = world.units_mut().insert(airport, false);
        let mut plane = Box::new(crate::world::Unit::new(true));
        plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        plane.unit.hit_points = 100;
        plane.complex.home_base = Some(airport);
        let (plane, _) = world.units_mut().insert(plane, false);
        (TestOwner(std::sync::Mutex::new(world)), id, airport, plane)
    }
    let (a, id, airport, plane) = fixture(0);
    let (b, other, second, _) = fixture(2);
    assert_eq!(id, other);
    (&a as &dyn GameWorld).update(|world| add_airport_in(world, id, airport));
    (&b as &dyn GameWorld).update(|world| add_airport_in(world, other, second));
    assert_eq!(
        (&a as &dyn GameWorld).update(|sim_world| host_queue_request(
            &a,
            id,
            airport,
            plane,
            RequestKind::TAKEOFF,
            sim_world
        )),
        0
    );
    assert_eq!(
        (&b as &dyn GameWorld).update(|sim_world| host_queue_request(
            &b,
            other,
            airport,
            plane,
            RequestKind::TAKEOFF,
            sim_world
        )),
        3
    );
    let state = |owner: &dyn GameWorld| {
        owner.inspect(|world| {
            let count = world.atcs().get(id).unwrap().slots[0].takeoff.len();
            (
                count,
                request_queued(world, id, plane),
                airport_room(world, id, airport),
                nearest_airport(world, id, plane),
            )
        })
    };
    assert_eq!(state(&a), (1, true, 5, Some(airport)));
    assert_eq!(state(&b), (0, false, -1, Some(second)));
    (&a as &dyn GameWorld).update(|sim_world| host_remove_plane(&a, id, airport, plane, sim_world));
    assert_eq!(state(&a), (0, false, 5, Some(airport)));
    (&a as &dyn GameWorld).update(|sim_world| airport_removed(&a, id, airport, sim_world));
    (&b as &dyn GameWorld).update(|sim_world| airport_removed(&b, other, second, sim_world));
}

#[test]
fn borrowed_departures_resume_in_their_own_world_after_release() {
    fn queued<'a>(world: &'a mut crate::World, planes: &'a mut Planes) -> (Traffic<'a, Planes>, UnitId) {
        let control = AtcRef(world.atcs_mut().insert(EeUnitsAtc::default()));
        let mut insert = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.unit.hit_points = 100;
            world.units_mut().insert(unit, false).0
        };
        let airport = insert();
        let plane = insert();
        let mut t = Traffic { world, control, planes };
        t.add_airport(airport);
        assert_eq!(Request::new(airport, plane, Some(RequestKind::TAKEOFF)).advance(&mut t), Continue(0));
        (t, plane)
    }
    let (mut a, mut b) = (crate::World::new(), crate::World::new());
    let (mut left, mut right) = (Planes, Planes);
    let (mut first, dead) = queued(&mut a, &mut left);
    let (mut second, live) = queued(&mut b, &mut right);
    assert_eq!(first.control.id(), second.control.id());
    first.world.units_mut().get_mut(dead).unwrap().unit.hit_points = 0;
    let mut tick = Airports::default();
    assert_eq!(tick.advance(&mut first), Break(Action::Release(dead)));
    assert_eq!(first.item(0, true, 0), Some(dead));
    assert_eq!(Airports::default().advance(&mut second), Continue(()));
    first.world.units_mut().release_holder(dead).unwrap();
    assert_eq!(tick.advance(&mut first), Continue(()));
    assert_eq!(first.world.units().holders(dead), Some(1));
    assert_eq!(first.item(0, true, 0), None);
    assert_eq!(second.item(0, true, 0), Some(live));
    assert!(second.world.units().get(live).unwrap().complex.is_clearance_granted);

    // A retained release finishes queue cleanup in this borrow. The last
    // holder yields to the destructor before removing the same queue item.
    for retained in [true, false] {
        let mut world = crate::World::new();
        let mut planes = Planes;
        let (queue, unit) = queued(&mut world, &mut planes);
        queue.world.units_mut().get_mut(unit).unwrap().unit.hit_points = 0;
        if !retained {
            queue.world.units_mut().release_holder(unit).unwrap();
        }
        let mut job = OneController { source: Controller::Known(queue.control), phase: Airports::default() };
        let outcome = job.drain(queue.world);
        if retained {
            assert!(matches!(outcome, Continue(())));
            assert_eq!(queue.world.units().holders(unit), Some(1));
        } else {
            assert!(matches!(outcome,Break(Delivery::Last(p,_)) if p==unit));
            assert_eq!(queue.item(0, true, 0), Some(unit));
            assert!(matches!(job.drain(queue.world), Continue(())));
        }
        assert_eq!(queue.item(0, true, 0), None);
    }
}

#[test]
fn player_traffic_keeps_the_current_controller_and_follows_rebound_slots() {
    struct Pause(bool);
    impl Phase for Pause {
        type Output = ();
        fn advance(&mut self, _: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
            if self.0 {
                return Continue(());
            }
            self.0 = true;
            Break(Action::Release(UnitId::from_parts(0, 1)))
        }
    }

    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    initialize_player(&mut world, player);
    let controls = world.player_by_handle(player).unwrap().objects.air_traffic;
    let mut traffic = PlayerTraffic::new(player.into(), std::array::from_fn(|_| Pause(false)));
    assert!(traffic.advance(&mut world).is_break());
    assert_eq!(traffic.active.map(AtcRef::id), controls[0]);
    let next = world.atcs_mut().insert(EeUnitsAtc::default());
    world.player_by_handle_mut(player).unwrap().objects.air_traffic = [None, None, Some(next), None];
    assert!(traffic.advance(&mut world).is_break());
    assert_eq!(traffic.active.map(AtcRef::id), Some(next));
    assert!(traffic.advance(&mut world).is_continue());
    assert_eq!(traffic.phases.map(|phase| phase.0), [true, false, true, false]);
}

#[test]
fn retiring_traffic_waits_for_each_airport_release_before_detaching_the_controller() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    world.install_player_from_handle(crate::ids::PlayerId::new(1).unwrap(), player);
    initialize_player(&mut world, player);
    let controls = world.player_by_handle(player).unwrap().objects.air_traffic;
    let owner = TestOwner(std::sync::Mutex::new(world));
    let session: &dyn GameWorld = &owner;
    if let Some(pending) = session.update(|world| PendingTraffic::begin(world, player)) {
        session.update(|sim_world| pending.finish(session, sim_world));
    }
    session.update(|sim_world| replace_player_units(session, player, &[], sim_world));
    let mut retire = RetireTraffic::new(player);
    let (unit, release) = session.update(|world| {
        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().add_holder(id);
        world.atcs_mut().get_mut(controls[2].unwrap()).unwrap().slots.push(Slot::new(id));
        let release = retire.advance(world).unwrap();
        assert_eq!(world.player_by_handle(player).unwrap().objects.air_traffic, [None, None, controls[2], controls[3]]);
        (id, release)
    });
    session.update(|sim_world| release.release(session, sim_world));
    session.update(|world| {
        assert_eq!(world.units().holders(unit), Some(1));
        assert!(retire.advance(world).is_none());
        assert_eq!(world.player_by_handle(player).unwrap().objects.air_traffic, [None; 4]);
        assert!(controls.into_iter().flatten().all(|id| world.atcs().get(id).is_none()));
    });
}

#[test]
fn takeoff_cancellation_keeps_its_original_queue_after_an_aircraft_changes_control() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let id = crate::ids::PlayerId::new(1).unwrap();
    world.install_player_from_handle(id, player);
    initialize_player(&mut world, player);
    let controls = world.player_by_handle(player).unwrap().objects.air_traffic;
    let mut class = crate::world::UnitClass::new();
    class.fields.air_traffic_type = 1;
    let slot = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(slot, class);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.unit.unit_class = Some(slot);
    plane.rts.player = Some(id);
    let (key, unit) = world.units_mut().insert(plane, true);
    world.unit_ids.register(42, unit);
    let mut order = ClearOrder { id: 42, queue: None };
    assert!(matches!(order.advance(&mut world), Continue(false)));
    assert!(world.unit_ids.unregister(42, unit));
    assert!(order.select(&world).is_none());
    let mut queue = Controller::Airport { unit, traffic: None };
    assert_eq!(Some(queue.resolve(&world).unwrap().id()), controls[0]);
    let mut request = Controller::Aircraft(unit);
    assert_eq!(Some(request.resolve(&world).unwrap().id()), controls[0]);
    world.class_mut(slot).unwrap().fields.air_traffic_type = 2;
    assert_eq!(Some(request.resolve(&world).unwrap().id()), controls[0]);
    assert_eq!(Some(Controller::Aircraft(unit).resolve(&world).unwrap().id()), controls[1]);
    assert_eq!(Some(queue.resolve(&world).unwrap().id()), controls[0]);
    let selected = order.queue.as_mut().unwrap();
    assert_eq!(Some(selected.source.resolve(&world).unwrap().id()), controls[0]);
    assert!(matches!(selected.phase.mode,Cancel::Idle{airport,filter:DepartureFilter::All} if airport == key));
    let mut remove = Controller::Airport { unit, traffic: Some(ControllerSlot::from_type(3).unwrap()) };
    assert_eq!(Some(remove.resolve(&world).unwrap().id()), controls[2]);
    for invalid in [0, 5, i32::MIN, i32::MAX] {
        world.class_mut(slot).unwrap().fields.air_traffic_type = invalid;
        assert!(Controller::Airport { unit, traffic: None }.resolve(&world).is_none());
        assert!(Controller::Aircraft(unit).resolve(&world).is_none());
    }
}

#[test]
fn a_lost_plane_credits_only_its_live_controller_and_resets_collisions() {
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(id, Box::new(crate::world::Player::new()));
    let player = world.player_key(id).unwrap();
    initialize_player(&mut world, player);
    let controls = world.player(id).unwrap().objects.air_traffic;
    let first = AtcRef(controls[0].unwrap());
    let second = AtcRef(controls[1].unwrap());
    add_cargo_weight(&mut world, first, 8);
    add_cargo_weight(&mut world, second, 7);
    let slot = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.air_traffic_type = 2;
    class.fields.weight = 3;
    class.fields.category = EEUnitCategory::kUnitCategoryHelicopter;
    world.unit_classes_mut().insert(slot, class);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.rts.player = Some(id);
    plane.unit.unit_class = Some(slot);
    plane.complex.collision_resolution_count = 5.;
    let (key, unit) = world.units_mut().insert(plane, true);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| lose_unit(&owner, unit, sim_world));
    let world = owner.0.into_inner().unwrap();
    assert_eq!(first.control(&world).used_cargo, 8);
    assert_eq!(second.control(&world).used_cargo, 4);
    let plane = &world.units().get(key).unwrap().complex;
    assert_eq!(plane.collision_resolution_count, 0.);
    assert_eq!(plane.collision_tile.x, -10000);
}

#[test]
fn native_air_traffic_binds_saved_ids_once_and_rejects_partial_queues() {
    use crate::ids::{PlayerId, SavedUnitId};

    let mut world = crate::World::new();
    let owner = PlayerId::new(2).unwrap();
    world.set_player(owner, Box::new(crate::world::Player::new()));
    let player = world.player_key(owner).unwrap();
    initialize_player(&mut world, player);
    let control = world.player(owner).unwrap().objects.air_traffic[3].unwrap();
    let mut insert = |id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = id;
        let (key, _) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        key
    };
    let [base, incoming, outgoing] = [0x0200_0001, 0x0200_0002, 0x0200_0003].map(&mut insert);
    let mut slot = Slot::new(SavedUnitId::new(0x0200_0001));
    slot.landing.push_back(Item::new(SavedUnitId::new(0x0200_0002), RequestKind::LANDING));
    slot.takeoff.push_back(Item::new(SavedUnitId::new(0x0200_0004), RequestKind::from_saved(3)));
    let mut saved = std::array::from_fn(|_| EeUnitsAtc::default());
    saved[3] = EeUnitsAtc { slots: vec![slot], max_cargo: 10, used_cargo: 4 };

    assert_eq!(restore_native(&mut world, player, &saved), Err("unresolved native air traffic unit"));
    assert_eq!(world.units().holders(base), Some(1));
    assert!(world.atcs().get(control).unwrap().slots.is_empty());
    saved[3].slots[0].takeoff[0] = Item::new(SavedUnitId::new(0x0200_0003), RequestKind::from_saved(3));
    restore_native(&mut world, player, &saved).unwrap();
    let current = world.atcs().get(control).unwrap();
    let bound = &current.slots[0];
    assert_eq!(bound.airport, Listed::Live(base));
    assert_eq!(bound.landing[0].unit, Listed::Live(incoming));
    assert_eq!(bound.takeoff[0].unit, Listed::Live(outgoing));
    assert_eq!(current.checksum(&world), 0x0600_0006 + 1 + 3 + 10 + 4);
    assert_eq!(restore_native(&mut world, player, &saved), Err("native air traffic already installed"));
    for key in [base, incoming, outgoing] {
        assert_eq!(world.units().holders(key), Some(2));
    }
}
