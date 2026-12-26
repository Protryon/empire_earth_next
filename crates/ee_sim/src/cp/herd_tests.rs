//! The herd over a fake world: the units by address, a scripted random stream, the calls recorded.

use crate::ids::{AreaHandle, AreaRef, HerdHandle, PathRequestId, PlayerHandle, SavedUnitId, UnitHandle};
use crate::save_versions::SaveVersion;
use std::collections::BTreeMap;

use ee_data::tables::EeDataAnimalFields;

use super::file::test_file;
use super::herd::*;

const HERD: HerdHandle = HerdHandle::fixture(0x5000);
const A: UnitHandle = UnitHandle::fixture(0x100);
const B: UnitHandle = UnitHandle::fixture(0x200);
const C: UnitHandle = UnitHandle::fixture(0x300);
const D: UnitHandle = UnitHandle::fixture(0x400);
const FOE: UnitHandle = UnitHandle::fixture(0x900);
const PLAYER: PlayerHandle = PlayerHandle::fixture(0x7000);
const ANIMAL: u64 = 0x9000;

use ee_base::math::types::Ge3DPoint;

#[derive(Debug, PartialEq)]
enum Goal {
    Attack(UnitHandle, UnitHandle),
    Move(UnitHandle, f32),
}

#[derive(Default)]
struct World {
    vulnerable: Option<UnitHandle>,
    units: BTreeMap<UnitHandle, EeHerdUnit>,
    refs: BTreeMap<UnitHandle, i64>,
    /// the draws `RANDOM_LONG` hands out in turn (then the minimum)
    draws: Vec<i64>,
    /// every long draw asked: (min, max)
    asked: Vec<(i64, i64)>,
    animal: Box<EeDataAnimalFields>,
    tiles: i64,
    hull: Vec<(i64, i64)>,
    off_map: bool,
    graze_checks: Option<Vec<i32>>,
    graze_retries: i32,
    loading: bool,
    height: f32,
    formation_center: [f32; 3],
    goals: Vec<Goal>,
    fled: Vec<UnitHandle>,
    generate: f32,
    prey: Vec<u32>,
    prey_on_release: Option<Vec<u32>>,
    busy_after_attack: Option<UnitHandle>,
    /// the formation's slots (x, y, z, heading)
    slots: Vec<[f32; 4]>,
}

impl World {
    fn new() -> World {
        let animal = EeDataAnimalFields {
            animal_id: 3,
            herd_radius: 6,
            min_herd_size: 4,
            max_herd_size: 9,
            min_birth_interval: 100,
            max_birth_interval: 200,
            min_graze_time: 10,
            max_graze_time: 20,
            min_territory_margin: 2,
            max_territory_margin: 6,
            breeds: true,
            ..Default::default()
        };
        World { animal: Box::new(animal), ..Default::default() }
    }
    fn unit(&mut self, p: UnitHandle, id: u32, x: i32, y: i32, hp: i32) {
        let u = EeHerdUnit {
            saved: Some(SavedUnitId::new(id)),
            tile: EeHerdPoint::new(x, y),
            hit_points: hp as _,
            growth: 1.0,
            player: Some(PLAYER),
            animal_id: 3,
            initialized: true,
            ..Default::default()
        };
        self.units.insert(p, u);
    }
}

impl World {
    fn lookup(&self, id: Option<SavedUnitId>) -> Option<UnitHandle> {
        let id = id?;
        self.units.iter().find(|(_, u)| u.saved == Some(id)).map(|(&p, _)| p)
    }
    fn hull_bounds(&mut self) -> EeHerdRect {
        let xs = self.hull.iter().map(|t| t.0 as i32);
        let ys = self.hull.iter().map(|t| t.1 as i32);
        EeHerdRect {
            left: xs.clone().min().unwrap_or(0),
            right: xs.max().unwrap_or(0),
            top: ys.clone().min().unwrap_or(0),
            bottom: ys.max().unwrap_or(0),
        }
    }
}
impl World {
    fn add_unit(&mut self, unit: UnitHandle, fields: &mut EeHerdFields, sim_world: &mut crate::World) -> bool {
        let u = self.units[&unit];
        if self.tiles == 0 && !fields.has_room_for(&u) {
            return false;
        }
        self.reference(unit, sim_world);
        self.set_herd(unit, Some(HERD), sim_world);
        Herd::new(self, fields).join(unit, (u, 1), sim_world);
        true
    }
}
impl HerdHost for World {
    fn random_long(&mut self, min: i32, max: i32, _sim_world: &mut crate::World) -> i32 {
        self.asked.push((min as i64, max as i64));
        if self.draws.is_empty() {
            min
        } else {
            self.draws.remove(0) as i32
        }
    }
    fn cancel_request(&mut self, request: PathRequestId, sim_world: &mut crate::World) {
        crate::astar::request::cancel_and_release(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            request,
            sim_world,
        );
    }
    fn this(&self) -> Option<HerdHandle> {
        Some(HERD)
    }
    fn unit(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> EeHerdUnit {
        self.units[&u.unwrap()]
    }
    fn member(&mut self, id: Option<SavedUnitId>, _sim_world: &crate::World) -> Member {
        let handle = self.lookup(id);
        let Some(u) = handle.and_then(|h| self.units.get(&h)) else { return Member::default() };
        Member {
            handle,
            tile: u.tile,
            hit_points: u.hit_points,
            herd: u.herd,
            growth: u.growth,
            has_goal: u.has_goal,
            waypoints: u.waypoints as usize,
        }
    }
    fn reference(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        *self.refs.entry(u).or_default() += 1;
    }
    fn dereference(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        *self.refs.entry(u).or_default() -= 1;
        if let Some(prey) = self.prey_on_release.take() {
            self.prey = prey;
        }
    }
    fn set_herd(&mut self, u: UnitHandle, herd: Option<HerdHandle>, _sim_world: &mut crate::World) {
        self.units.get_mut(&u).unwrap().herd = herd
    }
    fn draw(&mut self, _sim_world: &mut crate::World) -> f32 {
        self.generate
    }
    fn game_time(&mut self) -> i32 {
        1000
    }
    fn targets(&mut self, query: TargetQuery, fields: &EeHerdFields, sim_world: &mut crate::World) -> Targets {
        if let TargetQuery::Ships(_) = query {
            return Targets::Keep;
        }
        if let Some(target) = self.lookup(fields.target).filter(|_| !matches!(query, TargetQuery::Rest)) {
            self.dereference(target, sim_world);
        }
        if matches!(query, TargetQuery::Rest | TargetQuery::Disengage) {
            return Targets::Grazers(fields.lists.units.iter().map(|&id| self.lookup(id)).collect());
        }
        Targets::Prey(closest_prey(self.prey.iter().rev().map(|&id| (self.lookup(Some(SavedUnitId::new(id))), 0.))))
    }
    fn area_create(&mut self, territory: HerdTerritory<'_>, _sim_world: &mut crate::World) -> EeHerdRect {
        let HerdTerritory::Tiles(tiles) = territory else { panic!("save repair uses live roster") };
        self.hull = tiles.iter().map(|t| (t.x as i64, t.y as i64)).collect();
        self.tiles = tiles.len() as i64;
        self.hull_bounds()
    }
    fn set_graze(
        &mut self,
        timers: GrazeTimers<'_>,
        _sim_world: &mut crate::World,
    ) -> Option<(Vec<EeHerdPoint>, EeHerdUnit)> {
        let (unit, ids) = match timers {
            GrazeTimers::Set { units, time } => {
                for &u in units.iter().rev() {
                    self.units.get_mut(&u.unwrap()).unwrap().graze_time = time;
                }
                return None;
            }
            GrazeTimers::Joined { unit, time, ids } => {
                self.units.get_mut(&unit).unwrap().graze_time = time;
                (unit, ids)
            }
        };
        let tiles = ids
            .iter()
            .rev()
            .map(|&id| {
                let u = self.units[&self.lookup(id).unwrap()];
                u.tile
            })
            .collect();
        Some((tiles, self.units[&unit]))
    }
    fn stand(
        &mut self,
        _: UnitHandle,
        tile: EeHerdPoint,
        _: &[Option<SavedUnitId>],
        _sim_world: &crate::World,
    ) -> bool {
        let Some(checks) = &mut self.graze_checks else { return false };
        checks.push(tile.x);
        checks.len() == 15
    }
    fn animal(&mut self, _: i32) -> u64 {
        ANIMAL
    }
    fn flee(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.fled.push(u)
    }
    fn can_damage(&mut self, unit: UnitHandle, _: i32, _sim_world: &crate::World) -> bool {
        self.vulnerable == Some(unit)
    }
    fn clear_attacker(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.units.get_mut(&u).unwrap().last_attacker = None
    }
    fn held(&mut self, _: UnitHandle, _: usize, _sim_world: &crate::World) -> Option<(UnitHandle, f32)> {
        None
    }
    fn waypoint(&mut self, _: Option<UnitHandle>, _: usize, _sim_world: &crate::World) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn position(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> Ge3DPoint {
        let u = self.units[&u.unwrap()];
        Ge3DPoint { x: u.tile.x as f32, y: u.tile.y as f32, z: 0. }
    }
    fn distance_squared(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, _sim_world: &crate::World) -> f32 {
        0.
    }
    fn next_exit(
        &mut self,
        walk: &mut ExitWalk<'_>,
        _sim_world: &mut crate::World,
    ) -> Option<(Option<UnitHandle>, EeHerdPoint)> {
        if self.off_map {
            return None;
        }
        let id = *walk.members.next()?;
        walk.all_outside = false;
        Some((self.lookup(id), EeHerdPoint::new(OFF_MAP, OFF_MAP)))
    }
    fn flags(&mut self) -> (bool, bool) {
        (self.loading, false)
    }
    fn goal_attack(
        &mut self,
        u: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        self.goals.push(Goal::Attack(u.unwrap(), target.unwrap()));
        if let Some(next) = self.busy_after_attack.take() {
            self.units.get_mut(&next).unwrap().has_goal = true;
        }
        true
    }
    fn goal_move(&mut self, u: Option<UnitHandle>, at: Ge3DPoint, _: MoveGoal, _sim_world: &mut crate::World) -> bool {
        self.goals.push(Goal::Move(u.unwrap(), at.x));
        true
    }
    fn animal_fields(&mut self, animal: u64) -> EeDataAnimalFields {
        if animal == ANIMAL + 1 {
            return EeDataAnimalFields::default();
        }
        *self.animal
    }
}

impl HerdTickHost for World {
    fn area_point(&mut self, _: AreaRef, _sim_world: &mut crate::World) -> EeHerdPoint {
        self.graze_retries += 1;
        EeHerdPoint::new(10 + self.graze_retries, 10)
    }
    fn formation(
        &mut self,
        plan: Formation,
        ids: &[Option<SavedUnitId>],
        sim_world: &mut crate::World,
    ) -> (Vec<Option<UnitHandle>>, Vec<Slot>) {
        let units = if matches!(plan, Formation::MoveTo { .. }) {
            Vec::new()
        } else {
            ids.iter().map(|&id| self.lookup(id)).collect()
        };
        let center = match plan {
            Formation::MoveTo { tile, .. } => movement_center(tile, if self.off_map { 0. } else { self.height }),
            Formation::Chase { target_id } => self.position(self.lookup(Some(target_id)), sim_world),
            Formation::Surround { target } => self.position(Some(target), sim_world),
        };
        self.formation_center = [center.x, center.y, center.z];
        let slots =
            self.slots.iter().map(|&[x, y, z, heading]| Slot { position: Ge3DPoint { x, y, z }, heading }).collect();
        (units, slots)
    }
    fn next_grazing(
        &mut self,
        walk: &mut GrazingWalk,
        fields: &EeHerdFields,
        _sim_world: &mut crate::World,
    ) -> Option<Grazing> {
        walk.check = None;
        while let Some(id) = walk.next_id(fields) {
            let unit = self.lookup(Some(id)).unwrap();
            let u = self.units[&unit];
            if walk.due(fields, &u) {
                let area = self.graze_checks.is_some().then_some(AreaRef::Pathing(AreaHandle::fixture(77)));
                return Some(Grazing::Sample { unit, area, tile: u.tile, continent: 1 });
            }
        }
        walk.birth_due(fields).then_some(if walk.prefer_young.is_some() {
            Grazing::ResetBirthTimer
        } else {
            Grazing::ChooseMother
        })
    }
}

fn record() -> EeHerdFields {
    EeHerdFields {
        bounds2: EeHerdRect::default(),
        p94: EeHerdPoint::default(),
        center: EeHerdPoint::default(),
        animal: 0,
        path_request: None,
        player: crate::units::obj_fields::ImageLink::None,
        leader: None,
        target: None,
        fb8: 0.0,
        animal_id: 0,
        graze_area_id: 0,
        state: 0,
        lc8: 0,
        birth_timer: 0,
        follow_time: 0,
        next_update_time: 0,
        ld8: 0,
        chase_time: 0,
        hunt_time: 0,
        le4: 0,
        radius_squared: 0,
        num_young: 0,
        max_units: 0,
        continent: 0,
        id: 0,
        breeds: false,
        is_active: false,
        lists: EeHerdLists::default(),
    }
}

fn units_of(f: &EeHerdFields) -> Vec<u32> {
    f.lists.units.iter().map(|id| id.unwrap().raw()).collect()
}

fn free(_f: &EeHerdFields) {}

/// A herd of the given units made by the constructor (draws at their minimum unless scripted).
fn herd_of(w: &mut World, units: &[UnitHandle], sim_world: &mut crate::World) -> EeHerdFields {
    let mut f = record();
    Herd::new(w, &mut f).construct(PLAYER, 3, 1, sim_world);
    for &u in units {
        w.add_unit(u, &mut f, sim_world);
    }
    f
}

#[test]
fn chase_keeps_only_a_live_moving_ship_while_hunt_releases_it() {
    let mut ship = Member { handle: Some(A), waypoints: 2, hit_points: 10, ..Default::default() };
    assert!(ShipSearch::Chase.keep_target(&ship));
    assert!(!ShipSearch::Hunt.keep_target(&ship));
    ship.waypoints = 1;
    assert!(!ShipSearch::Chase.keep_target(&ship));
    ship.waypoints = 2;
    ship.tile.x = OFF_MAP;
    assert!(!ShipSearch::Chase.keep_target(&ship));
    ship.tile.x = 1;
    ship.hit_points = 0;
    assert!(!ShipSearch::Chase.keep_target(&ship));
}

#[test]
fn move_center_uses_half_depth_only_at_submerged_tiles() {
    let sim_world = &mut crate::World::new();
    let mut world = World::new();
    let mut fields = herd_of(&mut world, &[], sim_world);
    for (off_map, height, z) in [(false, -6.0, -3.0), (false, 2.0, 0.0), (true, -6.0, 0.0)] {
        world.off_map = off_map;
        world.height = height;
        Herd::new(&mut world, &mut fields).move_to(EeHerdPoint::new(7, 2), 3, sim_world);
        assert_eq!(world.formation_center, [7.5, 2.5, z]);
    }
}

#[test]
fn construct_draws_the_birth_timer_then_the_size() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.draws = vec![150, 7];
    let f = herd_of(&mut w, &[], sim_world);
    assert_eq!(w.asked, vec![(100, 200), (4, 9)]);
    assert_eq!((f.birth_timer, f.max_units, f.radius_squared, f.id), (150, 7, 36, 1));
    assert_eq!(
        (f.animal, f.player, f.animal_id, f.is_active),
        (ANIMAL, crate::units::obj_fields::ImageLink::Live(PLAYER), 3, true)
    );
    free(&f);
}

#[test]
fn empty_herd_checks_room_before_retaining_but_established_territory_accepts_members() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    let mut f = herd_of(&mut w, &[], sim_world);
    f.max_units = 0;
    let before = w.asked.len();
    assert!(!w.add_unit(A, &mut f, sim_world));
    assert!(!w.refs.contains_key(&A));
    assert_eq!(before, w.asked.len());
    w.tiles = 1;
    assert!(w.add_unit(A, &mut f, sim_world));
    assert_eq!(units_of(&f), [11]);
    assert_eq!(w.units[&A].herd, Some(HERD));
    free(&f);
}

#[test]
fn a_departing_young_animal_leaves_the_count_for_the_growth_pass() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 12, 11, 90);
    w.units.get_mut(&A).unwrap().growth = 0.4;
    w.units.get_mut(&B).unwrap().growth = 0.2;
    let mut f = herd_of(&mut w, &[A, B], sim_world);
    assert_eq!(f.num_young, 2);
    assert!(Herd::new(&mut w, &mut f).remove_unit(B, sim_world));
    assert_eq!(units_of(&f), vec![11]);
    assert_eq!(f.num_young, 2);
    free(&f);
}

#[test]
fn units_join_lead_and_leave() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 12, 11, 90);
    let mut f = herd_of(&mut w, &[A, B], sim_world);
    assert_eq!(units_of(&f), vec![11, 12]);
    // the second, stronger animal leads (referenced twice: the herd, the leader)
    assert_eq!(f.leader, Some(SavedUnitId::new(12)));
    assert_eq!((w.refs[&A], w.refs[&B]), (1, 2));
    assert_eq!(w.units[&A].herd, Some(HERD));
    // the graze time: the clock plus the draw (the minimum here)
    assert_eq!(w.units[&A].graze_time, 1010);
    // the area from the units' tiles, from the last
    assert_eq!(w.hull, vec![(12, 11), (10, 10)]);
    let mut h = Herd::new(&mut w, &mut f);
    assert!(h.has_unit(B, sim_world));
    assert!(h.remove_unit(B, sim_world));
    assert!(!h.remove_unit(B, sim_world));
    assert!(!h.has_unit(B, sim_world));
    assert_eq!(units_of(&f), vec![11]);
    assert_eq!(f.leader, None);
    assert_eq!(w.refs[&B], 0);
    assert_eq!(w.units[&B].herd, None);
    free(&f);
}

#[test]
fn the_territory_grows_by_a_margin() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let mut f = herd_of(&mut w, &[], sim_world);
    w.draws = vec![3];
    Herd::new(&mut w, &mut f).create(&[EeHerdPoint { x: 10, y: 20 }, EeHerdPoint { x: 14, y: 22 }], sim_world);
    // the margin drawn from ((6 - 2) / 2, 6), then the corners pushed out by it
    assert_eq!(w.asked.last(), Some(&(2, 6)));
    assert_eq!(f.bounds2, EeHerdRect { bottom: 25, left: 7, right: 17, top: 17 });
    free(&f);
}

#[test]
fn loading_a_large_territory_rebuilds_the_hull_without_drawing_another_margin() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let mut f = herd_of(&mut w, &[], sim_world);
    w.loading = true;
    let saved = EeHerdRect { left: 1, right: 10, top: 5, bottom: 15 };
    f.bounds2 = saved;
    let before = w.asked.len();
    Herd::new(&mut w, &mut f).create(&[EeHerdPoint { x: 3, y: 4 }, EeHerdPoint { x: 5, y: 6 }], sim_world);
    assert_eq!(w.hull, [(3, 4), (5, 6)]);
    assert_eq!(f.bounds2, saved);
    assert_eq!(w.asked.len(), before);
}

#[test]
fn missing_members_keep_their_slots_but_do_not_end_grazing() {
    let mut fields = record();
    let zero = Some(SavedUnitId::new(0));
    let high = Some(SavedUnitId::new(0x8100_0001));
    fields.lists.units = vec![zero, None, high, None];
    let mut walk = GrazingWalk { remaining: fields.lists.units.len(), time: 0, check: None, prefer_young: None };
    assert_eq!(walk.next_id(&fields), high);
    assert_eq!(walk.next_id(&fields), zero);
    assert_eq!(walk.next_id(&fields), None);
    let version = SaveVersion::minor(300);
    let mut bytes = test_file::Bytes::default();
    let mut world = crate::World::new();
    let members = [0, 0x8100_0001].map(|id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = id;
        let (_, member) = world.units_mut().insert(unit, false);
        (id, member)
    });
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&members, false);
    let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    *world.areas_mut().herd_fields_mut(herd).unwrap() = fields;
    let saved = SavedHerd::read(&world, Some(herd));
    assert_eq!(saved.write(version, &mut test_file::file(&mut bytes)), 0);
    bytes.at = 0;
    let mut decoded = record();
    assert_eq!(decoded.load_saved(version, &mut test_file::file(&mut bytes)), 0);
    // Native saves encode unresolved roster entries as zero.
    assert_eq!(decoded.lists.units, [zero, zero, high, zero]);
}

#[test]
fn save_and_load_keep_the_record() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    let mut f = herd_of(&mut w, &[A], sim_world);
    f.state = 7;
    f.center = EeHerdPoint { x: 3, y: 4 };
    f.fb8 = 1.5;
    let mut bytes = test_file::Bytes::default();
    let mut world = crate::World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.animals.push((*w.animal, 0));
    world.install_data(std::sync::Arc::new(data));
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(4).unwrap();
    f.player = crate::units::obj_fields::ImageLink::Live(world.register_unplaced_player(player));
    f.animal = 1;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 11;
    let (key, member) = world.units_mut().insert(unit, false);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(11, member)], false);
    let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    *world.areas_mut().herd_fields_mut(herd).unwrap() = f.clone();
    let record_to_write = SavedHerd::read(&world, Some(herd));
    world.units_mut().remove(key);
    assert_eq!(record_to_write.write(SaveVersion::minor(300), &mut test_file::file(&mut bytes)), 0);
    assert_eq!(&bytes.data[8..16], &[11, 0, 0, 0, 255, 255, 255, 255]);
    // Zero names a real unit. Every bit but the all-ones marker survives
    // the interval between decoding a save and repairing its player links.
    let mut redirected = test_file::Bytes { data: bytes.data.clone(), ..Default::default() };
    redirected.data[8..12].copy_from_slice(&0u32.to_le_bytes());
    redirected.data[12..16].copy_from_slice(&0x8100_0001u32.to_le_bytes());
    let mut other = record();
    assert_eq!(other.load_saved(SaveVersion::minor(300), &mut test_file::file(&mut redirected)), 0);
    assert_eq!(other.leader, Some(SavedUnitId::new(0)));
    assert_eq!(other.target, Some(SavedUnitId::new(0x8100_0001)));
    let mut g = record();
    bytes.at = 0;
    assert_eq!(Herd::new(&mut w, &mut g).load(SaveVersion::minor(300), &mut test_file::file(&mut bytes)), 0);
    assert_eq!(bytes.at, bytes.data.len());
    // the animal and player as their saved ids, the leader as its unit id
    assert_eq!(
        (g.animal, g.player, g.leader, g.target),
        (3, crate::units::obj_fields::ImageLink::Saved(4), Some(SavedUnitId::new(11)), None)
    );
    assert_eq!((g.state, g.center, g.fb8, g.id), (7, EeHerdPoint { x: 3, y: 4 }, 1.5, 1));
    assert_eq!((g.bounds2, g.max_units, g.breeds), (f.bounds2, f.max_units, f.breeds));
    assert_eq!(units_of(&g), vec![11]);
    free(&f);
    free(&g);
}

#[test]
fn a_shuffle_draws_once_a_position_from_the_second() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    for i in 0..4u32 {
        w.unit(UnitHandle::fixture(0x100 * (i as usize + 1)), 20 + i, 10, 10, 40);
    }
    let mut f = herd_of(&mut w, &[A, B, C, D], sim_world);
    w.asked.clear();
    f.state = 7;
    // a chase with no target ends at once: the graze times reset after a shuffle, the chase timer drawn
    Herd::new(&mut w, &mut f).update(5000, sim_world);
    assert_eq!(&w.asked[..3], &[(0, 1), (0, 2), (0, 3)]);
    assert!(w.units.values().all(|u| u.graze_time == 0));
    assert_eq!((f.state, f.next_update_time), (0, 6000));
    free(&f);
}

#[test]
fn birth_keeps_reverse_priority_and_the_original_held_count_rule() {
    let adult = |held| EeHerdUnit { growth: 1.0, held, ..Default::default() };
    let young = EeHerdUnit { growth: 0.2, ..adult(1) };
    let (a, b, c) = (Some(A), Some(B), Some(C));
    let roster = [(c, adult(0)), (b, young), (a, adult(0))];
    assert_eq!(find_mother(roster.into_iter(), true), b);
    assert_eq!(find_mother(roster.into_iter(), false), c);
    assert_eq!(find_mother([(b, adult(2)), (a, adult(3))].into_iter(), false), a);
    assert_eq!(find_mother([(b, adult(4)), (a, adult(3))].into_iter(), false), None);
    assert_eq!(find_mother([(a, adult(0))].into_iter(), true), a);
}

#[test]
fn grazing_tries_the_initial_sample_before_fourteen_more_draws() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    let mut f = herd_of(&mut w, &[A], sim_world);
    w.graze_checks = Some(Vec::new());
    f.is_active = true;
    f.breeds = false;
    w.units.get_mut(&A).unwrap().command = crate::unit_ids::EEUnitActionID::kActionIdle;
    Herd::new(&mut w, &mut f).update(5000, sim_world);
    assert_eq!(w.graze_checks.unwrap(), (10..25).collect::<Vec<_>>());
    assert_eq!(w.graze_retries, 14);
    free(&f);
}

#[test]
fn a_leaving_herd_is_gone_once_every_unit_is_off_the_map() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    let mut f = herd_of(&mut w, &[A], sim_world);
    f.state = 0xa;
    w.off_map = true;
    Herd::new(&mut w, &mut f).update(5000, sim_world);
    assert_eq!(f.state, 0xb);
    free(&f);
}

#[test]
fn a_hit_animal_flees_unless_a_predator_strikes_back() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(FOE, 50, 12, 10, 80);
    w.vulnerable = Some(FOE);
    let mut f = herd_of(&mut w, &[A], sim_world);
    w.units.get_mut(&A).unwrap().last_attacker = Some(FOE);
    w.units.get_mut(&A).unwrap().attack = 5;
    // a harmless animal flees, and forgets its attacker
    let member = w.units[&A];
    Herd::new(&mut w, &mut f).handle_unit_hit(A, member, sim_world);
    assert_eq!((w.fled.clone(), w.goals.len()), (vec![A], 0));
    assert_eq!(w.units[&A].last_attacker, None);
    // a predator strikes back when the draw is not below 0.75
    w.animal.is_predator = true;
    w.generate = 0.8;
    w.units.get_mut(&A).unwrap().last_attacker = Some(FOE);
    let member = w.units[&A];
    Herd::new(&mut w, &mut f).handle_unit_hit(A, member, sim_world);
    assert_eq!(w.goals, vec![Goal::Attack(A, FOE)]);
    assert_eq!(w.fled.len(), 1);
    free(&f);
}

#[test]
fn the_whole_herd_attacks_back_from_the_last() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 10, 11, 40);
    w.unit(FOE, 50, 12, 10, 80);
    let mut f = herd_of(&mut w, &[A, B], sim_world);
    Herd::new(&mut w, &mut f).attack(FOE, &[Some(A), Some(B)], sim_world);
    assert_eq!(w.goals, vec![Goal::Attack(B, FOE), Goal::Attack(A, FOE)]);
    free(&f);
}

#[test]
fn hunting_follows_the_roster_after_releasing_the_old_target() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.animal.is_predator = true;
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 20, 10, 40);
    w.unit(C, 13, 21, 10, 40);
    w.unit(D, 14, 22, 10, 40);
    let mut f = herd_of(&mut w, &[A], sim_world);
    f.target = Some(SavedUnitId::new(12));
    f.is_active = true;
    f.breeds = false;
    f.follow_time = 0;
    f.continent = 0;
    w.prey = vec![12];
    w.prey_on_release = Some(vec![13, 14]);
    // Resolve the new members in order. Reverse iteration and <= favor
    // the first member when two targets are equally far away.
    Herd::new(&mut w, &mut f).update(1, sim_world);
    assert_eq!((f.state, f.target), (2, Some(SavedUnitId::new(13))));
    assert_eq!(w.refs.get(&C), Some(&1));
    free(&f);
}

#[test]
fn a_surrounding_herd_attacks_when_its_follow_time_is_up() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 20, 10, 40);
    w.unit(FOE, 50, 15, 10, 80);
    // the last slot (taken first) is by the second animal
    w.slots = vec![[10.0, 10.0, 0.0, 0.0], [20.0, 10.0, 0.0, 0.0]];
    let mut f = herd_of(&mut w, &[A, B], sim_world);
    f.target = Some(SavedUnitId::new(50));
    f.state = 2;
    f.follow_time = 9000;
    // the target moved: the herd surrounds it, the nearest animal to each slot from the last
    Herd::new(&mut w, &mut f).update(5000, sim_world);
    assert_eq!(w.goals, vec![Goal::Move(B, 20.), Goal::Move(A, 10.)]);
    assert_eq!((f.center, f.state, f.next_update_time), (EeHerdPoint { x: 15, y: 10 }, 2, 7000));
    // the follow time is up: every animal attacks (from the last), the state is the attack's
    w.goals.clear();
    Herd::new(&mut w, &mut f).update(9000, sim_world);
    assert_eq!(w.goals, vec![Goal::Attack(B, FOE), Goal::Attack(A, FOE)]);
    assert_eq!(f.state, 3);
    free(&f);
}

/// As the town's: a herd body's changed members are written back, a nested write to another member kept.
#[test]
fn a_herd_bodys_changes_merge_over_a_nested_write() {
    let before = EeHerdFields { state: 2, ..Default::default() };
    let mut after = before.clone();
    after.state = 7;
    after.lists.units.push(Some(SavedUnitId::new(42)));
    let mut stored = before.clone();
    stored.is_active = !before.is_active;
    stored.merge_changed(&before, after);
    assert_eq!(
        (stored.state, stored.is_active, stored.lists.units.as_slice()),
        (7, !before.is_active, &[Some(SavedUnitId::new(42))][..])
    );
}

#[test]
fn nearest_herd_uses_reverse_tie_order_and_resets_after_zero_distance() {
    let mut order = Vec::new();
    let herds = [1, 2, 3].map(HerdHandle::fixture);
    let chosen = nearest_herd(&herds, |id| {
        order.push(id);
        if id == herds[2] {
            0.0
        } else {
            7.0
        }
    });
    assert_eq!(order, [herds[2], herds[1], herds[0]]);
    assert_eq!(chosen, Some(herds[0]));
    assert_eq!(nearest_herd(&[], |_| unreachable!()), None);
}

#[test]
fn range_short_circuits_on_the_hull_and_includes_the_radius_boundary() {
    assert!(within_radius([1, 2], 0, true, || panic!("already inside")));
    assert!(within_radius([1, 2], 25, false, || (4, 6)));
    assert!(!within_radius([1, 2], 24, false, || (4, 6)));
}

#[test]
fn an_exit_takes_the_first_missing_corner_clockwise() {
    let mut visited = Vec::new();
    let exit = exit_tile(EeHerdPoint::new(2, 8), |x, y| {
        visited.push((x, y));
        y < 0
    });
    assert_eq!(visited, [(-8, -2), (12, -2), (12, 18)]);
    assert_eq!(exit, EeHerdPoint::new(12, 18));
    assert_eq!(exit_tile(EeHerdPoint::default(), |_, _| true), EeHerdPoint::new(-10000, -10000));
}

#[test]
fn closest_prey_prefers_the_earlier_tie_and_restarts_after_a_missing_member() {
    let (a, b) = (Some(A), Some(B));
    assert_eq!(closest_prey([(b, 0.), (a, 1.)].into_iter()), b);
    assert_eq!(closest_prey([(b, 1.), (a, 1.)].into_iter()), a);
    assert_eq!(closest_prey([(b, 1.), (None, 0.), (a, 9.)].into_iter()), a);
}

#[test]
fn attacking_herd_rechecks_the_next_members_goal_after_each_order() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.unit(A, 11, 10, 10, 40);
    w.unit(B, 12, 20, 10, 40);
    w.unit(FOE, 50, 15, 10, 80);
    let mut f = herd_of(&mut w, &[A, B], sim_world);
    f.target = Some(SavedUnitId::new(50));
    f.state = 3;
    w.busy_after_attack = Some(A);
    Herd::new(&mut w, &mut f).update(5000, sim_world);
    assert_eq!(w.goals, [Goal::Attack(B, FOE)]);
}
