use super::*;
use crate::ids::{GoalId, HerdHandle, PatrolGroupId, PlayerHandle, TownHandle, UnitHandle};
use crate::units::player_units::EeUnitsPlayerUnit;
/// The player's areas: towns and herds by address (towns 100.., herds 200..) with the units they hold or can take
/// and their tile counts; the units (1..) as the bookkeeping's records; the random draw's answer; the log of the
/// changes.
/// Route number `n` of the tables below, as the typed calls name it.
fn route(n: u64) -> PatrolGroupId {
    PatrolGroupId::from_raw(1 << 32 | n).unwrap()
}
fn route_number(id: PatrolGroupId) -> u64 {
    id.to_raw() & 0xffff_ffff
}

/// The unit the tables below number `n`.
fn h(n: u64) -> UnitHandle {
    UnitHandle::from_u64(n).unwrap()
}

#[derive(Default)]
struct World {
    scans: usize,
    towns: Vec<u64>,
    herds: Vec<u64>,
    takes: Vec<(u64, u64)>,
    holds: Vec<(u64, u64)>,
    tiles: Vec<(u64, i32)>,
    contains: Vec<(u64, (i32, i32))>,
    after_removal: Option<(u64, (i32, i32))>,
    units: Vec<EeUnitsPlayerUnit>,
    town_units: Vec<u64>,
    animals: Vec<u64>,
    holder: u64,
    random: i32,
    groups: Vec<(u64, u64)>,
    reject: bool,
    points: Vec<u64>,
    patrols: Vec<(u64, GoalId, u64)>,
    log: Vec<String>,
}

fn town(n: u64) -> TownHandle {
    TownHandle::from_u64(n).unwrap()
}
fn herd(n: u64) -> HerdHandle {
    HerdHandle::from_u64(n).unwrap()
}
/// The kind and the number of an area in the tables below.
fn number(area: OwnedArea) -> (AreaKind, u64) {
    match area {
        OwnedArea::Town(town) => (Town, town.raw_u64()),
        OwnedArea::Herd(herd) => (Herd, herd.raw_u64()),
    }
}

impl World {
    fn list(&self, kind: AreaKind) -> &[u64] {
        match kind {
            Town => &self.towns,
            Herd => &self.herds,
        }
    }
    fn list_mut(&mut self, kind: AreaKind) -> &mut Vec<u64> {
        match kind {
            Town => &mut self.towns,
            Herd => &mut self.herds,
        }
    }
}
impl AreaRoster for World {
    type Patrol = u64;
    fn publish(&mut self, area: OwnedArea) {
        let (_, area) = number(area);
        self.log.push(format!("publish {area}"));
    }
    fn append(&mut self, area: OwnedArea) {
        let (kind, area) = number(area);
        self.log.push(format!("append {area}"));
        self.list_mut(kind).push(area);
    }
    fn erase(&mut self, area: OwnedArea, index: Option<usize>) -> bool {
        let (kind, area) = number(area);
        self.log.push(format!("unregister {area}"));
        let Some(index) = index.or_else(|| self.list(kind).iter().position(|&a| a == area)) else { return false };
        self.log.push(format!("erase {kind:?} {index}"));
        self.list_mut(kind).remove(index);
        true
    }
    fn take_last_or_retain(&mut self, group: PatrolGroupId) -> Option<UnitHandle> {
        let group = route_number(group);
        let Some(point) = self.points.pop() else {
            self.log.push(format!("retain {group}"));
            return None;
        };
        self.log.push(format!("remove {group} {point}"));
        UnitHandle::from_u64(point)
    }
    fn new_town(&mut self, unit: UnitHandle) -> Option<TownHandle> {
        self.log.push(format!("new Town {unit}"));
        Some(town(150))
    }
    fn unassigned(&self, kind: AreaKind) -> Vec<UnitHandle> {
        self.units
            .iter()
            .enumerate()
            .filter_map(|(i, unit)| {
                let c = unit.complex?;
                match kind {
                    Town => {
                        let cu = self.units[c.fixture_tag() - 1];
                        let x = (i as i32 + 1) * 10;
                        (cu.land_building
                            && cu.container.is_none()
                            && self.previous_town(usize::MAX, Some((x, x + 1))).is_none())
                        .then_some(c)
                    }
                    Herd => (self.animal(c) && !self.herds.iter().any(|&n| self.herd_has(herd(n), c))).then_some(c),
                }
            })
            .collect()
    }
    fn previous_town(&self, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, TownHandle)> {
        let mut towns = self.towns.iter().enumerate().take(before).rev();
        let (index, &n) = towns.find(|&(_, &n)| n != 0 && tile.is_none_or(|t| self.contains.contains(&(n, t))))?;
        Some((index, town(n)))
    }
    fn previous_herd(&self, before: usize) -> Option<(usize, HerdHandle)> {
        self.herds.iter().enumerate().take(before).next_back().map(|(index, &n)| (index, herd(n)))
    }
    fn town_tile(&self, unit: UnitHandle) -> Option<(i32, i32)> {
        let x = unit.raw() as i32 * 10;
        self.town_units.contains(&unit.raw_u64()).then_some((x, x + 1))
    }
    fn animal(&self, unit: UnitHandle) -> bool {
        self.animals.contains(&unit.raw_u64())
    }
    fn town_accepts(&mut self, town: TownHandle, unit: UnitHandle) -> bool {
        self.takes.contains(&(town.raw_u64(), unit.raw_u64()))
    }
    fn herd_has(&self, herd: HerdHandle, unit: UnitHandle) -> bool {
        self.holds.contains(&(herd.raw_u64(), unit.raw_u64()))
    }
    fn tiles(&self, area: OwnedArea) -> i32 {
        let (_, area) = number(area);
        self.tiles.iter().find(|t| t.0 == area).map_or(1, |t| t.1)
    }
    fn group(&self, town: TownHandle) -> Option<PatrolGroupId> {
        self.groups.iter().find(|g| g.0 == town.raw_u64()).map(|g| route(g.1))
    }
    fn missing_patrol(&mut self, _mode: TownRefresh, scan: &mut super::super::player_rest::PatrolScan) -> Option<u64> {
        let cursor = scan.remaining.get_or_insert(self.towns.len());
        while *cursor != 0 {
            *cursor -= 1;
            if let Some(&n) = self.towns.get(*cursor).filter(|&&n| self.group(town(n)).is_none()) {
                return Some(n);
            }
        }
        None
    }
    fn next_patrol(&self, previous: Option<UnitHandle>) -> Option<(UnitHandle, GoalId)> {
        self.patrols.iter().find(|u| u.0 > UnitHandle::opt_u64(previous)).map(|u| (h(u.0), u.1))
    }
    fn herd_choice(&mut self, unit: UnitHandle) -> AreaChoice {
        use std::ops::ControlFlow::Break;
        if !self.animal(unit) {
            return Break(Membership::Rejected);
        }
        herd_choice(
            &self.herds.iter().map(|&n| Some(herd(n))).collect::<Vec<_>>(),
            unit,
            UnitHandle::from_u64(self.holder),
            |herd| self.takes.contains(&(herd.raw_u64(), unit.raw_u64())),
            |herd, u| self.herd_has(herd, u),
        )
        .unwrap_or_else(|| {
            self.log.push(format!("new Herd {unit}"));
            Break(Membership::NewHerd { animal: 1, id: 1 })
        })
    }
}

impl Areas for World {
    type Patrol = u64;
    type Records<'w> = World;
    fn roster<R>(&mut self, scan: impl FnOnce(&mut Self::Records<'_>) -> R, _sim_world: &mut crate::World) -> R {
        self.scans += 1;
        scan(self)
    }
    fn membership(
        &mut self,
        kind: AreaKind,
        unit: UnitHandle,
        pending: Option<OwnedArea>,
        sim_world: &mut crate::World,
    ) -> Membership {
        use std::ops::ControlFlow::{Break, Continue};
        match self.roster(|r| r.plan_member(kind, unit, pending), sim_world) {
            Break(choice) => choice,
            Continue(tie) => tie.choose(|hi| {
                self.log.push(format!("random 0 {hi}"));
                self.random
            }),
        }
    }
    fn add(&mut self, area: OwnedArea, unit: UnitHandle, _sim_world: &mut crate::World) -> bool {
        let (kind, area) = number(area);
        self.log.push(format!("add {kind:?} {area} {unit}"));
        !self.reject
    }
    fn remove(&mut self, area: OwnedArea, unit: UnitHandle, _sim_world: &mut crate::World) {
        let (kind, area) = number(area);
        self.log.push(format!("remove {kind:?} {area} {unit}"));
        if let Some(entry) = self.after_removal.take() {
            self.contains.push(entry);
        }
    }
    fn create_herd(&mut self, _animal: i32, _id: u16, _sim_world: &mut crate::World) -> HerdHandle {
        herd(250)
    }
    fn delete(&mut self, area: OwnedArea, _sim_world: &mut crate::World) {
        let (_, area) = number(area);
        self.log.push(format!("delete {area}"));
    }
    fn merge_members(&mut self, town: TownHandle, old: TownHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("merge {} {}", town.raw(), old.raw()));
    }
    fn refresh(&mut self, town: u64, _sim_world: &mut crate::World) {
        self.log.push(format!("refresh {town}"));
    }
    fn unpatrol(&mut self, point: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("unpatrol {point}"));
    }
    fn kill(&mut self, point: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("kill {point}"));
    }
    fn queue_kill(&mut self, point: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("queue {point}"));
    }
    fn release(&mut self, group: PatrolGroupId, _sim_world: &mut crate::World) {
        self.log.push(format!("release {}", route_number(group)));
    }
    fn patrol_group(&self, goal: GoalId, _sim_world: &mut crate::World) -> Option<PatrolGroupId> {
        Some(route(self.patrols.iter().find(|u| u.1 == goal).unwrap().2))
    }
    fn set_patrol(&mut self, goal: GoalId, group: PatrolGroupId, _sim_world: &mut crate::World) {
        let group = route_number(group);
        self.log.push(format!("set {goal} {group}", goal = GoalId::tag(goal)));
    }
}

#[test]
fn a_town_building_joins_the_only_town_or_a_new_one() {
    let sim_world = &mut crate::World::new();
    let mut w = World { towns: vec![100, 101], town_units: vec![1, 2], takes: vec![(101, 1)], ..Default::default() };
    assert!(w.add_unit_to_town(h(1), sim_world));
    assert!(w.add_unit_to_town(h(2), sim_world));
    assert!(!w.add_unit_to_town(h(3), sim_world), "not a town building");
    assert_eq!(w.log, ["add Town 101 1", "new Town 2", "publish 150", "add Town 150 2", "append 150"]);
}

#[test]
fn of_several_towns_the_largest_merges_the_others() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        towns: vec![100, 101, 102],
        town_units: vec![1],
        takes: vec![(100, 1), (101, 1), (102, 1)],
        tiles: vec![(100, 5), (101, 9), (102, 5)],
        groups: vec![(100, 7), (101, 8)],
        patrols: vec![(1, GoalId::fixture(3), 7)],
        ..Default::default()
    };
    assert!(w.add_unit_to_town(h(1), sim_world));
    assert_eq!(
        w.log,
        [
            "merge 101 100",
            "unregister 100",
            "erase Town 0",
            "retain 7",
            "delete 100",
            "merge 101 102",
            "unregister 102",
            "erase Town 1",
            "delete 102",
            "add Town 101 1",
            "set 3 8",
            "release 7"
        ]
    );
    // a tie keeps the later of the list's walk (the first found from the back)
    let mut w = World {
        towns: vec![100, 101],
        town_units: vec![1],
        takes: vec![(100, 1), (101, 1)],
        tiles: vec![(100, 5), (101, 5)],
        ..Default::default()
    };
    w.add_unit_to_town(h(1), sim_world);
    assert_eq!(w.log, ["merge 100 101", "unregister 101", "erase Town 1", "delete 101", "add Town 100 1"]);
}

#[test]
fn herd_tie_draw_uses_the_pre_callback_order() {
    let mut world = World {
        herds: vec![200, 201, 202],
        animals: vec![1],
        takes: vec![(200, 1), (201, 1), (202, 1)],
        ..Default::default()
    };
    let std::ops::ControlFlow::Continue(tie) = world.plan_member(Herd, h(1), None) else { panic!("missing tie") };
    assert!(world.log.is_empty());
    let target = tie.choose(|hi| {
        assert_eq!(hi, 2);
        world.herds.clear();
        1
    });
    assert!(matches!(target, Membership::Join(area) if number(area) == (Herd, 201)));
    assert!(world.herds.is_empty());
}

#[test]
fn a_draw_past_the_candidates_joins_no_herd() {
    for index in [3, i32::MAX, -1] {
        let mut world = World {
            herds: vec![200, 201, 202],
            animals: vec![1],
            takes: vec![(200, 1), (201, 1), (202, 1)],
            ..Default::default()
        };
        let std::ops::ControlFlow::Continue(tie) = world.plan_member(Herd, h(1), None) else { panic!("missing tie") };
        assert!(matches!(tie.choose(|_| index), Membership::Rejected), "index {index}");
        assert!(world.log.is_empty());
    }
}

#[test]
fn an_animal_joins_a_herd_by_its_holder_or_at_random() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        herds: vec![200, 201, 202],
        animals: vec![1],
        takes: vec![(200, 1), (201, 1), (202, 1)],
        holder: 9,
        holds: vec![(201, 9), (202, 9)],
        ..Default::default()
    };
    assert!(w.add_unit_to_herd(h(1), sim_world));
    assert_eq!(w.log, ["add Herd 201 1"]);
    w.log.clear();
    w.holds.clear();
    w.random = 0;
    w.add_unit_to_herd(h(1), sim_world);
    assert_eq!(w.log, ["random 0 2", "add Herd 202 1"], "the candidates from the back: index 0 is the last herd");
    // a herd that holds it already: nothing
    w.log.clear();
    w.holds = vec![(202, 1)];
    assert!(w.add_unit_to_herd(h(1), sim_world));
    assert!(w.log.is_empty());
    // none can take it: a new herd
    w.takes.clear();
    w.holds.clear();
    w.add_unit_to_herd(h(1), sim_world);
    assert_eq!(w.log, ["new Herd 1", "publish 250", "add Herd 250 1", "append 250"]);
}

#[test]
fn leaving_units_drop_the_emptied_areas() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        herds: vec![200, 201],
        towns: vec![100, 101],
        animals: vec![1],
        town_units: vec![2],
        holds: vec![(200, 1), (201, 1)],
        tiles: vec![(200, 0), (201, 3), (100, 0)],
        contains: vec![(100, (20, 21)), (101, (20, 21))],
        ..Default::default()
    };
    w.remove_unit_from_herd(h(1), sim_world);
    w.remove_unit_from_town(h(2), sim_world);
    assert_eq!(
        w.log,
        [
            "remove Herd 201 1",
            "remove Herd 200 1",
            "unregister 200",
            "erase Herd 0",
            "delete 200",
            "remove Town 101 2",
            "remove Town 100 2",
            "unregister 100",
            "erase Town 0",
            "delete 100"
        ]
    );
}

#[test]
fn the_assignments_take_the_units_no_area_holds() {
    let sim_world = &mut crate::World::new();
    let unit = |complex: u64, land: bool| EeUnitsPlayerUnit {
        complex: UnitHandle::from_u64(complex),
        land_building: land,
        ..Default::default()
    };
    let mut w = World {
        units: vec![unit(1, true), unit(2, true), unit(3, false), unit(0, true)],
        towns: vec![100],
        contains: vec![(100, (10, 11))],
        town_units: vec![2],
        animals: vec![3],
        ..Default::default()
    };
    w.assign_towns(sim_world);
    w.assign_herds(sim_world);
    // unit 1's tile is in town 100; unit 2 joins a new town; every town gets its patrol; unit 3 a new herd
    assert_eq!(
        w.log,
        [
            "new Town 2",
            "publish 150",
            "add Town 150 2",
            "append 150",
            "refresh 150",
            "refresh 100",
            "new Herd 3",
            "publish 250",
            "add Herd 250 3",
            "append 250"
        ]
    );
}

#[test]
fn a_rejected_herd_is_deleted_without_listing() {
    let sim_world = &mut crate::World::new();
    let mut w = World { animals: vec![5], reject: true, ..Default::default() };
    assert!(!w.add_unit_to_herd(h(5), sim_world));
    assert!(w.herds.is_empty());
    assert_eq!(w.log, ["new Herd 5", "publish 250", "add Herd 250 5", "delete 250"]);
}
#[test]
fn patrol_points_die_before_retaining_the_group_and_deleting_the_town() {
    let sim_world = &mut crate::World::new();
    let mut w = World { towns: vec![10, 20], groups: vec![(20, 77)], points: vec![55], ..Default::default() };
    assert_eq!(w.merge(town(10), town(20), sim_world), Some(route(77)));
    assert_eq!(
        w.log,
        [
            "merge 10 20",
            "unregister 20",
            "erase Town 1",
            "remove 77 55",
            "unpatrol 55",
            "kill 55",
            "queue 55",
            "retain 77",
            "delete 20"
        ]
    );
    w.log.clear();
    assert_eq!(w.merge(town(10), town(20), sim_world), None);
    assert_eq!(w.log, ["merge 10 20", "unregister 20"]);
}
#[test]
fn patrol_goals_move_before_releasing_both_old_groups() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        patrols: [(1, 100, 62), (2, 101, 63), (3, 102, 61)]
            .map(|(id, goal, group)| (id, GoalId::fixture(goal), group))
            .to_vec(),
        ..Default::default()
    };
    w.repatrol(TownHandle::fixture(10), &[route(61), route(62)], sim_world);
    assert!(w.log.is_empty());
    w.groups.push((10, 70));
    w.towns.push(10);
    w.refresh_towns(TownRefresh::Assigned, sim_world);
    w.repatrol(TownHandle::fixture(10), &[route(61), route(62)], sim_world);
    assert_eq!(w.log, ["set 100 70", "set 102 70", "release 61", "release 62"]);
}
#[test]
fn only_off_map_buildings_use_the_floored_last_position() {
    let last = ee_base::math::types::Ge3DPoint { x: 7.5, y: -1.2, ..Default::default() };
    assert_eq!(assignment_tile(Some([3, -2]), false, last), Some((7, -2)));
    assert_eq!(assignment_tile(Some([3, -2]), true, last), Some((3, -2)));
}

#[test]
fn area_sequences_are_world_owned_and_only_consume_valid_requests() {
    let mut world = crate::World::new();
    let other = crate::World::new();
    world.area_ids = AreaIds { town: i32::MAX, herd: u16::MAX };
    let Some(Reservation::Town(handle)) = reserve(&mut world, Town, PlayerHandle::fixture(77), h(1)) else {
        panic!("missing town")
    };
    let town = world.towns().get(handle).unwrap();
    assert_eq!(town.town.town_id, i32::MIN);
    assert_eq!(town.town.player, Some(PlayerHandle::fixture(77)));
    assert_eq!(town.town.reach, 0x100);
    assert!(town.town.patrol_group.is_none());
    assert_eq!(town.area.area.area_type, Some(crate::astar::kinds::AreaType::Town));
    assert!(!other.towns().contains(handle));
    assert_eq!(reserve(&mut world, Herd, PlayerHandle::fixture(77), h(1)), None);
    assert_eq!(world.area_ids.herd, u16::MAX);
    let class_id = crate::ids::ClassId::new(7);
    let mut class = crate::world::UnitClass::new();
    class.fields.animal_id = 32;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(crate::world::unit::Unit::new(false));
    unit.unit.unit_class = Some(class_id);
    let (_, handle) = world.units_mut().insert(unit, false);
    assert_eq!(
        reserve(&mut world, Herd, PlayerHandle::fixture(77), handle),
        Some(Reservation::Herd { animal: 32, id: 0 })
    );
    assert_eq!(other.area_ids, AreaIds::default());
    assert_eq!(world.area_ids.town, i32::MIN);
}

#[test]
fn town_removal_rechecks_earlier_areas_after_membership_changes() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        towns: vec![100, 101, 102],
        town_units: vec![1],
        contains: vec![(102, (10, 11))],
        after_removal: Some((100, (10, 11))),
        ..Default::default()
    };
    w.remove_unit_from_town(h(1), sim_world);
    assert_eq!(w.log, ["remove Town 102 1", "remove Town 100 1"]);
}

#[test]
fn each_membership_decision_scans_all_candidates_before_the_first_callback() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        towns: vec![101, 102, 103],
        town_units: vec![1],
        herds: vec![201, 202, 203],
        animals: vec![2],
        takes: vec![(102, 1), (201, 2), (202, 2)],
        ..Default::default()
    };
    assert!(w.add_unit_to_town(h(1), sim_world));
    assert_eq!(w.scans, 1);
    assert!(w.add_unit_to_herd(h(2), sim_world));
    assert_eq!(w.scans, 2);
    assert_eq!(w.log, ["add Town 102 1", "random 0 1", "add Herd 202 2"]);
}

#[test]
fn registration_and_retirement_complete_before_their_next_callback() {
    let sim_world = &mut crate::World::new();
    let mut w = World { towns: vec![10, 0, 20], herds: vec![30, 40], groups: vec![(20, 77)], ..Default::default() };
    w.register_areas(Town, sim_world);
    w.register_areas(Herd, sim_world);
    assert_eq!(w.log, ["publish 20", "publish 10", "publish 40", "publish 30"]);
    assert_eq!(w.scans, 2);
    w.log.clear();
    assert_eq!(w.merge(town(10), town(20), sim_world), Some(route(77)));
    assert_eq!(w.scans, 3);
    assert_eq!(w.log, ["merge 10 20", "unregister 20", "erase Town 2", "retain 77", "delete 20"]);
}

#[test]
fn new_town_joins_the_roster_before_the_next_building_is_checked() {
    let sim_world = &mut crate::World::new();
    let mut w = World { town_units: vec![1, 2], takes: vec![(150, 1)], ..Default::default() };
    assert!(w.assign_members(Town, &[h(1), h(2)], sim_world));
    assert_eq!(w.scans, 2);
    assert_eq!(w.log, ["new Town 2", "publish 150", "add Town 150 2", "append 150", "add Town 150 1"]);
}
