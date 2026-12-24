//! The reads' bodies over a mock world (no game, data or window).
use crate::combat::query_views::{Field, FixtureReads};
use crate::combat::store::EeCombatStoredUnit;
use crate::ids::ClassId;
use ee_data::known;

use std::collections::BTreeMap;

use super::*;
use crate::unit_ids::Domains;

#[derive(Clone, Copy, Default)]
struct Unit {
    tile: (i32, i32),
    hp: i32,
    max_hp: i32,
    stats_scale: f32,
    model: bool,
    built: bool,
    unit_type: ClassId,
    category: EEUnitCategory,
    wall: bool,
    projectile: bool,
    melee: bool,
    targetable: bool,
    player: Option<PlayerHandle>,
    firing_high: bool,
    fire_over_walls: bool,
    passable: bool,
    in_set: bool,
    previous: Option<UnitHandle>,
    owner: Option<UnitHandle>,
    goal_target: Option<UnitHandle>,
    location: [f32; 3],
    prev: Option<UnitHandle>,
    next: Option<UnitHandle>,
    seen: bool,
    footprint: (i32, i32),
    hit_distance: f32,
}

#[derive(Default)]
struct World {
    units: BTreeMap<Option<UnitHandle>, Unit>,
    /// a player's id and enemies
    players: BTreeMap<Option<PlayerHandle>, (u32, [u8; 4])>,
    region: Option<Vec<Option<UnitHandle>>>,
    target: Option<UnitHandle>,
    path_attempts: u32,
    can_reach: bool,
    attack_reachable: bool,
    ignored: bool,
    in_range: bool,
    contact: bool,
    ballistic: Vec<bool>,
    weapon_tag: u32,
    tag_count: u32,
    intersecting: Vec<Option<UnitHandle>>,
    range: f32,
    heal_range: f32,
    special: bool,
    projectile: u32,
    collision: f32,
    search_timer: i32,
    sight_checks: std::cell::RefCell<Vec<Option<UnitHandle>>>,
    sight: f32,
    scale: f32,
    contact_point: [f32; 3],
    acts: Vec<Effect>,
    intersections: Vec<(Option<UnitHandle>, bool, u32, f32)>,
}

impl World {
    fn unit(&self, h: Option<UnitHandle>) -> Unit {
        self.units.get(&h).copied().unwrap_or_default()
    }
}

impl FixtureReads for World {
    fn sample(&mut self, code: Field, object: u64, arg: i32) -> u32 {
        let u = self.unit(UnitHandle::from_u64(object));
        let player = (object != 0).then(|| PlayerHandle::fixture(object as usize));
        match code {
            Field::TileX => u.tile.0 as u32,
            Field::TileY => u.tile.1 as u32,
            Field::HitPoints => u.hp as u32,
            Field::MaxHitPoints => u.max_hp as u32,
            Field::StatsScale => u.stats_scale.to_bits(),
            Field::Model => u.model as u32,
            Field::Built => u.built as u32,
            Field::UnitType => u.unit_type.raw().into(),
            Field::Category => u.category as u32,
            Field::Wall => u.wall as u32,
            Field::Melee => u.melee as u32,
            Field::Targetable => u.targetable as u32,
            Field::PlayerId => self.players[&player].0,
            Field::Enemy => self.players[&player].1[arg as usize] as u32,
            Field::FiringHigh => u.firing_high as u32,
            Field::FireOverWalls => u.fire_over_walls as u32,
            Field::Passable => u.passable as u32,
            Field::UnitSet => {
                assert_eq!(arg, 0x2a);
                u.in_set as u32
            }
            Field::Scale => self.scale.to_bits(),
            Field::PathAttempts => self.path_attempts,
            Field::CanReachUnit => self.can_reach as u32,
            Field::AttackReachable => self.attack_reachable as u32,
            Field::Ignored => self.ignored as u32,
            Field::LineOfSight => self.sight.to_bits(),
            Field::SpecialAttack => self.special as u32,
            Field::Range => self.range.to_bits(),
            Field::HealRange => self.heal_range.to_bits(),
            Field::ProjectileCategory => self.projectile,
            Field::CollisionRadius => self.collision.to_bits(),
            Field::HitDistanceSquared => u.hit_distance.to_bits(),
            Field::TagCount => self.tag_count,
            Field::WeaponTag => self.weapon_tag,
            Field::InRangeToHit => self.in_range as u32,
            Field::BallisticHit => self.ballistic[self.weapon_tag as usize] as u32,
            Field::ContactRange => {
                assert_eq!(f32::from_bits(arg as u32), u.hit_distance);
                self.contact as u32
            }
            Field::AttackGoal => u.goal_target.is_some() as u32,
            Field::ContactX => self.contact_point[0].to_bits(),
            Field::ContactY => self.contact_point[1].to_bits(),
            Field::ContactZ => self.contact_point[2].to_bits(),
            _ => panic!("read {code:?}"),
        }
    }
}
impl QueryHost for World {
    fn complex_unit(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        object
    }
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.unit(object).owner
    }
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.unit(object).goal_target
    }
    fn unit_player(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<PlayerHandle> {
        self.unit(object).player
    }
    fn attack_target(&mut self) -> Option<UnitHandle> {
        self.target
    }
    fn set_weapon_tag(&mut self, object: Option<UnitHandle>, tag: u32) {
        self.weapon_tag = tag;
        self.acts.push(Effect::WeaponTag(object, tag));
    }
    fn ignore_target(&mut self, object: Option<UnitHandle>) {
        self.acts.push(Effect::Ignore(object));
    }
    fn location(&mut self, object: Option<UnitHandle>) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        let p = self.unit(object).location;
        t.m[0][3] = p[0];
        t.m[1][3] = p[1];
        t.m[2][3] = p[2];
        t
    }

    fn footprint_tile(&mut self, object: Option<UnitHandle>) -> (i32, i32) {
        self.unit(object).footprint
    }
}

impl ImpactWalk for World {
    fn body(&self, object: Option<UnitHandle>) -> Body {
        let u = self.unit(object);
        Body {
            complex: object,
            player: u.player,
            category: Some(u.category),
            unit_type: u.unit_type,
            wall: u.wall,
            projectile: u.projectile,
            paratrooper_bomber: false,
            model: u.model,
            scale: u.stats_scale,
            built: u.built,
            hp: u.hp,
            max_hp: u.max_hp,
            high: u.firing_high,
            over_walls: u.fire_over_walls,
        }
    }
    fn at(&self, object: Option<UnitHandle>) -> Ge3DPoint {
        let [x, y, z] = self.unit(object).location;
        Ge3DPoint { x, y, z }
    }
    fn region(&self, _: Option<UnitHandle>) -> Option<Vec<Option<UnitHandle>>> {
        self.region.clone()
    }
    fn targetable(&self, candidate: Option<UnitHandle>) -> bool {
        self.unit(candidate).targetable
    }
    fn passable(&self, candidate: Option<UnitHandle>, _: Option<UnitHandle>) -> bool {
        self.unit(candidate).passable
    }
    fn carrier(&self, mut unit: Option<UnitHandle>) -> Option<UnitHandle> {
        while self.unit(unit).previous.is_some() {
            unit = self.unit(unit).previous;
        }
        unit
    }
    fn enemies(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool {
        self.players[&player].1[self.players[&other].0 as usize] != 0
    }
    fn fire_high_set(&self, unit: Option<UnitHandle>) -> bool {
        self.unit(unit).in_set
    }
    fn raise_fire(&mut self, owner: Option<UnitHandle>) {
        self.acts.push(Effect::FiringHigh(owner));
    }
    fn collides(
        &mut self,
        _: Option<UnitHandle>,
        candidate: Option<UnitHandle>,
        line: Option<&Ge3DLine>,
        lod: u32,
        scale: f32,
    ) -> bool {
        self.intersections.push((candidate, line.is_some(), lod, scale));
        self.intersecting.contains(&candidate)
    }
}

fn impact_unit(h: &mut World, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<UnitHandle> {
    let shot = Projectile {
        position: h.position(unit, sim_world),
        goal: Ge3DPoint {
            x: h.contact_x(sim_world, unit),
            y: h.contact_y(sim_world, unit),
            z: h.contact_z(sim_world, unit),
        },
        scale: h.model_scale(sim_world, unit),
        owner: h.unit_owner(unit),
        attack: h.has_attack_goal(sim_world, unit),
        target: h.goal_target(unit),
    };
    impact(h, unit, shot)
}

const SHOT: Option<UnitHandle> = Some(UnitHandle::fixture(1));
const LAUNCHER: Option<UnitHandle> = Some(UnitHandle::fixture(2));
const TARGET: Option<UnitHandle> = Some(UnitHandle::fixture(3));
const OTHER: Option<UnitHandle> = Some(UnitHandle::fixture(4));
const WALL: Option<UnitHandle> = Some(UnitHandle::fixture(5));
const P1: Option<PlayerHandle> = Some(PlayerHandle::fixture(100));
const P2: Option<PlayerHandle> = Some(PlayerHandle::fixture(200));

fn players(w: &mut World) {
    w.players.insert(P1, (1, [0, 0, 1, 0]));
    w.players.insert(P2, (2, [0, 1, 0, 0]));
}

fn shot_world() -> World {
    let mut w = World { scale: 0.5, contact_point: [3.0, 0.0, 0.0], ..Default::default() };
    players(&mut w);
    let unit = |player, x: f32| Unit {
        hp: 10,
        max_hp: 10,
        stats_scale: 1.0,
        model: true,
        built: true,
        targetable: true,
        player,
        location: [x, 0.0, 0.0],
        ..Default::default()
    };
    w.units.insert(SHOT, Unit { goal_target: TARGET, owner: LAUNCHER, ..unit(P1, 0.0) });
    w.units.insert(LAUNCHER, unit(P1, -5.0));
    w.units.insert(TARGET, unit(P2, 1.5));
    w.units.insert(OTHER, unit(P2, 0.5));
    w
}

#[test]
fn a_shot_hits_its_target_first() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world();
    w.intersecting = vec![TARGET, OTHER];
    w.region = Some(vec![OTHER]);
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), TARGET);
    // the segment: the contact point is 3 away, past the 0.5 scale; a small unit's LOD 1, built: scale 1
    assert_eq!(w.intersections, vec![(TARGET, true, 1, 1.0)]);
    assert!(w.acts.is_empty());
}

#[test]
fn an_unfinished_target_is_scaled_by_its_health() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world();
    w.units.get_mut(&TARGET).unwrap().built = false;
    w.units.get_mut(&TARGET).unwrap().hp = 0;
    w.units.get_mut(&TARGET).unwrap().stats_scale = 2.0;
    w.region = Some(vec![]);
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), None);
    assert!(w.intersections.is_empty(), "a dead foundation is never hit");
    w.units.get_mut(&TARGET).unwrap().hp = 0;
    w.units.get_mut(&TARGET).unwrap().hp = 1;
    w.intersecting = vec![TARGET];
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), TARGET);
    // 1 / 10 = 0.1 (the minimum); a large unit's LOD 2
    assert_eq!(w.intersections, vec![(TARGET, true, 2, 0.1)]);
}

#[test]
fn the_region_walk_skips_friends_shots_and_buildings() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world();
    w.units.get_mut(&TARGET).unwrap().location = [50.0, 0.0, 0.0];
    let [friend, shot, building] = [6, 7, 8].map(UnitHandle::from_raw);
    w.units.insert(friend, Unit { player: P1, ..w.unit(OTHER) });
    w.units.insert(shot, Unit { projectile: true, ..w.unit(OTHER) });
    w.units.insert(building, Unit { category: EEUnitCategory::kUnitCategoryBuilding, ..w.unit(OTHER) });
    w.units.insert(Some(UnitHandle::fixture(9)), Unit { targetable: false, ..w.unit(OTHER) });
    w.region = Some(vec![LAUNCHER, Some(UnitHandle::fixture(9)), friend, shot, building, OTHER]);
    w.intersecting = vec![friend, shot, building, OTHER, LAUNCHER];
    w.units.get_mut(&OTHER).unwrap().in_set = true;
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), OTHER);
    assert_eq!(w.intersections, vec![(OTHER, true, 1, 1.0)]);
    // a fire-high set unit that is not the target: the launcher fires high
    assert_eq!(w.acts, vec![Effect::FiringHigh(LAUNCHER)]);
    // a bomb hits buildings
    let mut w2 = shot_world();
    w2.units.get_mut(&TARGET).unwrap().location = [50.0, 0.0, 0.0];
    w2.units.get_mut(&SHOT).unwrap().category = EEUnitCategory::kUnitCategoryBomb;
    w2.units.insert(building, Unit { category: EEUnitCategory::kUnitCategoryBuilding, ..w2.unit(OTHER) });
    w2.region = Some(vec![building]);
    w2.intersecting = vec![building];
    assert_eq!(impact_unit(&mut w2, SHOT, sim_world), building);
}

#[test]
fn some_shots_hit_only_their_target() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world();
    w.intersecting = vec![OTHER];
    w.region = Some(vec![OTHER]);
    for ty in [known::unit::FLAMING_ARROW, known::unit::PILUM, known::unit::CP_ICBM] {
        w.units.get_mut(&SHOT).unwrap().unit_type = ty;
        assert_eq!(impact_unit(&mut w, SHOT, sim_world), None);
    }
    w.units.get_mut(&SHOT).unwrap().unit_type = ClassId::new(0);
    w.region = None;
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), None);
}

#[test]
fn walls_are_hit_unless_passable_or_fired_over() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world();
    w.units.get_mut(&TARGET).unwrap().location = [50.0, 0.0, 0.0];
    w.units.insert(WALL, Unit { wall: true, player: P1, ..w.unit(OTHER) });
    w.region = Some(vec![WALL]);
    w.intersecting = vec![WALL];
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), WALL, "a wall of any player");
    w.units.get_mut(&LAUNCHER).unwrap().fire_over_walls = true;
    w.units.get_mut(&LAUNCHER).unwrap().firing_high = true;
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), None, "fired over");
    // the target's own wall (one part chain) is hit even when firing high
    w.units.get_mut(&TARGET).unwrap().previous = WALL;
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), WALL);
    w.units.get_mut(&WALL).unwrap().passable = true;
    assert_eq!(impact_unit(&mut w, SHOT, sim_world), None);
}

#[test]
fn reach_by_contact_range_and_ballistics() {
    let sim_world = &mut crate::World::new();
    let mut w = World { range: 4.0, ..Default::default() };
    w.units.insert(TARGET, Unit { hp: 1, hit_distance: 9.0, ..Default::default() });
    w.units.insert(SHOT, Unit { melee: true, ..Default::default() });
    w.contact = true;
    assert!(in_reach(&mut w, SHOT, TARGET, sim_world));
    w.range = 0.0;
    assert!(!in_reach(&mut w, SHOT, TARGET, sim_world), "no range");
    w.range = 4.0;
    w.units.get_mut(&TARGET).unwrap().hp = 0;
    assert!(!in_reach(&mut w, SHOT, TARGET, sim_world), "a dead target");
    w.units.get_mut(&TARGET).unwrap().hp = 1;
    // ranged without a projectile class: the range test
    w.units.get_mut(&SHOT).unwrap().melee = false;
    w.projectile = u32::MAX;
    w.in_range = true;
    assert!(in_reach(&mut w, SHOT, TARGET, sim_world));
    // a ballistic shooter tries its tag points from the current one round
    w.projectile = EEUnitCategory::kUnitCategoryProjectile as u32;
    w.tag_count = 3;
    w.weapon_tag = 1;
    w.ballistic = vec![true, false, false];
    assert!(in_reach(&mut w, SHOT, TARGET, sim_world));
    assert_eq!(w.acts, vec![Effect::WeaponTag(SHOT, 2), Effect::WeaponTag(SHOT, 0)]);
    assert_eq!(w.weapon_tag, 0, "the point that hit");
    w.acts.clear();
    w.ballistic = vec![false; 3];
    assert!(!in_reach(&mut w, SHOT, TARGET, sim_world));
    assert_eq!(w.weapon_tag, 2, "the last point tried");
    // out of range plus the collision radius
    w.collision = 0.5;
    w.units.get_mut(&TARGET).unwrap().hit_distance = 20.26;
    w.ballistic = vec![true; 3];
    assert!(!in_reach(&mut w, SHOT, TARGET, sim_world));
    w.units.get_mut(&TARGET).unwrap().hit_distance = 20.25;
    assert!(in_reach(&mut w, SHOT, TARGET, sim_world));
    // a legionnaire's special attack: its heal range, and not melee
    w.units.get_mut(&SHOT).unwrap().unit_type = known::unit::X04_ROMAN_LEGIONNAIRE;
    w.units.get_mut(&SHOT).unwrap().melee = true;
    w.special = true;
    w.heal_range = 0.0;
    assert!(!in_reach(&mut w, SHOT, TARGET, sim_world));
}

#[test]
fn still_reachable_or_ignored() {
    let sim_world = &mut crate::World::new();
    let mut w = World { target: TARGET, attack_reachable: true, path_attempts: 25, ..Default::default() };
    assert!(still_reachable(&mut w, SHOT, sim_world));
    assert!(w.acts.is_empty());
    w.path_attempts = 26;
    assert!(!still_reachable(&mut w, SHOT, sim_world));
    assert_eq!(w.acts, vec![Effect::Ignore(TARGET)]);
    w.acts.clear();
    w.ignored = true;
    assert!(!still_reachable(&mut w, SHOT, sim_world));
    assert!(w.acts.is_empty(), "already ignored");
    // a melee unit must reach the target first
    w.ignored = false;
    w.path_attempts = 0;
    w.units.insert(SHOT, Unit { melee: true, ..Default::default() });
    assert!(!still_reachable(&mut w, SHOT, sim_world));
    w.can_reach = true;
    assert!(still_reachable(&mut w, SHOT, sim_world));
}

#[test]
fn a_gate_uses_the_attack_goal_target_and_its_first_parts_command() {
    use crate::combat::goal_attack::EeCombatAttackGoal;
    use crate::world::goal::GoalKind;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut gate = crate::world::UnitClass::new();
    gate.fields.category = EEUnitCategory::kUnitCategoryGate;
    world.unit_classes_mut().insert(class, gate);
    let [(head, first), (middle, target), (next, _), (tail, _)] = [(); 4].map(|_| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.unit_class = Some(class);
        world.units_mut().insert(u, false)
    });
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    world
        .goals_mut()
        .set_kind_state(goal, GoalKind::AttackUnit(EeCombatAttackGoal { target: Some(target), ..Default::default() }));
    let gate = world.units_mut().get_mut(middle).unwrap();
    gate.unit.complex_unit = Some(middle);
    gate.complex.previous_part = Some(head);
    gate.complex.next_part = Some(next);
    world.units_mut().get_mut(next).unwrap().complex.next_part = Some(tail);
    assert!(gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
    world.combat_records.put_unit(EeCombatStoredUnit {
        object: Some(first),
        command: crate::unit_ids::EEUnitActionID::kActionClosed,
        ..Default::default()
    });
    assert!(!gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
    world.combat_records.put_unit(EeCombatStoredUnit {
        object: Some(first),
        command: crate::unit_ids::EEUnitActionID::kActionInvalid,
        ..Default::default()
    });
    assert!(gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
    world.units_mut().get_mut(next).unwrap().complex.next_part = None;
    assert!(!gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
    world.units_mut().get_mut(next).unwrap().complex.next_part = Some(tail);
    world.class_mut(class).unwrap().fields.category = EEUnitCategory::kUnitCategoryBuilding;
    assert!(!gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
    world.goals_mut().remove(goal);
    assert!(!gate_closed(crate::combat::goal_objects::GoalRecord::in_world(&world, goal), Some(first)));
}

impl EnemyWalk for World {
    fn tile(&self, object: Option<UnitHandle>) -> SearchTile {
        let u = self.unit(object);
        SearchTile {
            xy: u.tile,
            player: u.player,
            hp: u.hp,
            complex: object,
            previous: u.prev,
            next: u.next,
            timer: self.search_timer,
        }
    }
    fn sight(&self, _: Option<UnitHandle>) -> f32 {
        self.sight
    }
    fn hostile(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool {
        let id = self.players[&other].0;
        id != 0 && self.players[&player].1[id as usize] != 0
    }
    fn targetable_by(&self, _: Option<UnitHandle>, candidate: Option<UnitHandle>) -> bool {
        self.unit(candidate).targetable
    }
    fn visible(&self, _: Option<UnitHandle>, seen: Option<UnitHandle>) -> bool {
        self.sight_checks.borrow_mut().push(seen);
        self.unit(seen).seen
    }
    fn footprint(&self, _: Option<UnitHandle>, candidate: Option<UnitHandle>) -> (i32, i32) {
        self.unit(candidate).footprint
    }
}

fn chain_world() -> World {
    let mut w = World { sight: 3.0, ..Default::default() };
    players(&mut w);
    // the chain: 11 <- SHOT(1) -> 12 -> 13
    let enemy = |x| Unit {
        tile: (x, 0),
        footprint: (x, 0),
        hp: 5,
        targetable: true,
        seen: true,
        player: P2,
        ..Default::default()
    };
    w.units.insert(Some(UnitHandle::fixture(11)), enemy(8));
    w.units.insert(
        SHOT,
        Unit {
            tile: (10, 0),
            player: P1,
            prev: Some(UnitHandle::fixture(11)),
            next: Some(UnitHandle::fixture(12)),
            ..Default::default()
        },
    );
    w.units.insert(Some(UnitHandle::fixture(12)), Unit { next: Some(UnitHandle::fixture(13)), ..enemy(12) });
    w.units.insert(Some(UnitHandle::fixture(13)), enemy(14));
    w
}

#[test]
fn visibility_checks_alternate_and_keep_the_first_unit_on_each_side() {
    let mut w = chain_world();
    w.units.get_mut(&Some(UnitHandle::fixture(11))).unwrap().seen = false;
    w.units.get_mut(&Some(UnitHandle::fixture(12))).unwrap().seen = false;
    assert!(!enemy_in_range(&w, SHOT));
    assert_eq!(*w.sight_checks.borrow(), [11, 12, 12].map(UnitHandle::from_raw));
    w.sight_checks.borrow_mut().clear();
    w.units.get_mut(&Some(UnitHandle::fixture(11))).unwrap().hp = 1;
    w.units.get_mut(&Some(UnitHandle::fixture(12))).unwrap().hp = 1;
    assert!(!enemy_in_range(&w, SHOT));
    assert_eq!(*w.sight_checks.borrow(), [12].map(UnitHandle::from_raw));
}

#[test]
fn an_enemy_in_sight_along_the_chain() {
    let mut w = chain_world();
    assert!(enemy_in_range(&w, SHOT));
    w.search_timer = 1;
    assert!(!enemy_in_range(&w, SHOT), "the search timer runs");
    w.search_timer = 0;
    // the near ones are allies: 13 is 4 tiles out (16 > 9)
    w.units.get_mut(&Some(UnitHandle::fixture(11))).unwrap().player = P1;
    w.units.get_mut(&Some(UnitHandle::fixture(12))).unwrap().player = P1;
    assert!(!enemy_in_range(&w, SHOT));
    w.units.get_mut(&Some(UnitHandle::fixture(13))).unwrap().footprint = (13, 0);
    assert!(enemy_in_range(&w, SHOT), "the footprint's nearest tile");
    // the seen test is the first unit's on each side (the original's)
    w.units.get_mut(&Some(UnitHandle::fixture(12))).unwrap().seen = false;
    assert!(!enemy_in_range(&w, SHOT));
    // nature (player 0) and a unit at 1 hit point are no enemies
    let mut w = chain_world();
    w.units.get_mut(&Some(UnitHandle::fixture(11))).unwrap().hp = 1;
    w.players.insert(P2, (0, [0, 1, 0, 0]));
    w.players.get_mut(&P1).unwrap().1[0] = 1;
    assert!(!enemy_in_range(&w, SHOT));
}

fn facing(point: [f32; 2]) -> EeCombatFacingIn {
    let mut location = [0f32; 16];
    location[0] = 1.0;
    location[5] = 1.0;
    location[10] = 1.0;
    location[15] = 1.0;
    EeCombatFacingIn { location, point, firing_arc: 1.0, ..Default::default() }
}

#[test]
fn facing_a_point_ahead() {
    let none = |_| -> EeCombatTurret { panic!("no turrets") };
    // the model's forward is +y
    assert!(faces_point(&facing([0.0, 5.0]), none));
    assert!(!faces_point(&facing([5.0, 5.0]), none));
    let mut wide = facing([5.0, 5.0]);
    wide.use_tolerance = 1;
    wide.firing_arc = 1.6;
    assert!(faces_point(&wide, none), "45 degrees within a 1.6 arc");
    wide.firing_arc = 1.5;
    assert!(!faces_point(&wide, none));
    wide.main_gun = true;
    wide.firing_arc = 6.2831855;
    assert!(!faces_point(&wide, none), "the special arc replaces the full one");
    wide.main_gun = false;
    assert!(faces_point(&wide, none), "the full arc");
    // broadside: behind counts
    let mut behind = facing([0.0, -5.0]);
    assert!(!faces_point(&behind, none));
    behind.fires_broadside = 1;
    assert!(faces_point(&behind, none));
    // the point under the unit
    assert!(faces_point(&facing([0.0, 0.0]), none));
    // the facing offset turns the forward (a quarter turn: +y to -x)
    let mut turned = facing([-5.0, 0.0]);
    turned.facing_offset = std::f32::consts::FRAC_PI_2;
    assert!(faces_point(&turned, none));
}

#[test]
fn every_turret_must_face() {
    let mut identity = [0f32; 16];
    identity[0] = 1.0;
    identity[5] = 1.0;
    identity[10] = 1.0;
    identity[15] = 1.0;
    let mut i = facing([0.0, 10.0]);
    i.turrets = 2;
    i.use_tolerance = 1;
    i.scale = 2.0;
    let mut asked = Vec::new();
    let ahead = faces_point(&i, |index| {
        asked.push(index);
        EeCombatTurret { position: [0.5, 0.0, 0.0], transformation: identity, angle: 0.0 }
    });
    assert!(ahead);
    assert_eq!(asked, vec![0, 1]);
    asked.clear();
    // the first turret looks away: the second is never read
    let away = faces_point(&i, |index| {
        asked.push(index);
        EeCombatTurret { position: [0.0; 3], transformation: identity, angle: 2.0 }
    });
    assert!(!away);
    assert_eq!(asked, vec![0]);
}

/// A host that answers the C++'s values (the store's must win where it has the unit).
struct Plain {
    asked: Vec<Field>,
}

impl FixtureReads for Plain {
    fn sample(&mut self, code: Field, _object: u64, _arg: i32) -> u32 {
        self.asked.push(code);
        match code {
            Field::TileX => 5,
            Field::LineOfSight => 2.0f32.to_bits(),
            _ => 1,
        }
    }
}
impl QueryHost for Plain {
    fn complex_unit(&mut self, _object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        Some(UnitHandle::fixture(0x77))
    }
    fn unit_owner(&mut self, _object: Option<UnitHandle>) -> Option<UnitHandle> {
        Some(UnitHandle::fixture(0x77))
    }
    fn goal_target(&mut self, _object: Option<UnitHandle>) -> Option<UnitHandle> {
        Some(UnitHandle::fixture(0x77))
    }
    fn unit_player(&mut self, _object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<PlayerHandle> {
        Some(PlayerHandle::fixture(0x77))
    }
    fn attack_target(&mut self) -> Option<UnitHandle> {
        Some(UnitHandle::fixture(0x77))
    }
    fn set_weapon_tag(&mut self, _object: Option<UnitHandle>, _tag: u32) {}
    fn ignore_target(&mut self, _object: Option<UnitHandle>) {}
    fn location(&mut self, _object: Option<UnitHandle>) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 1.0;
        t
    }
    fn footprint_tile(&mut self, _object: Option<UnitHandle>) -> (i32, i32) {
        (0, 0)
    }
}

#[test]
fn plain_reads_come_from_the_unit_store() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    world.combat_records.put_unit(EeCombatStoredUnit {
        object: Some(UnitHandle::fixture(61)),
        player: Some(PlayerHandle::fixture(0x500)),
        id: 900_061,
        object_kind: crate::units::kinds::EE_OBJECT_COMPLEX_UNIT,
        tile_x: 9,
        hit_points: -3,
        location: [7.5f32.to_bits(), 0, 0],
        target_search_timer: 250,
        wall: true,
        melee: true,
        goal_kind: None,
        reload_timer: 40,
        domains: Domains::LAND | Domains::SEA,
        container: 1,
        land_building: 1,
        unit_type: Some(ClassId::new(0x2dc)),
        category: Some(EEUnitCategory::kUnitCategoryGate),
        command: crate::unit_ids::EEUnitActionID::kActionClosed,
        built: 1,
        ..Default::default()
    });
    world.combat_records.put_player(0x500, 3, &[1, 4]);
    let mut host = Plain { asked: Vec::new() };
    {
        let mut h = Stored::with_world(&mut host, &world);
        assert_eq!(h.tile_x(Some(UnitHandle::fixture(61))) as u32, 9, "the store's");
        assert_eq!(h.hit_points(Some(UnitHandle::fixture(61))) as u32, (-3i32) as u32);
        assert_eq!(h.position(Some(UnitHandle::fixture(61)), sim_world).x, 7.5);
        assert_eq!(store::unit_of_in(&world, Some(UnitHandle::fixture(61))).unwrap().target_search_timer, 250);
        assert_eq!(h.unit_id(Some(UnitHandle::fixture(61))), 900_061);
        assert!(h.is_wall(Some(UnitHandle::fixture(61))) && h.is_melee(Some(UnitHandle::fixture(61))));
        assert_eq!(h.goal_kind(Some(UnitHandle::fixture(61))), None);
        assert_eq!(h.reload_timer(Some(UnitHandle::fixture(61))) as u32, 40);
        assert_eq!(h.domains(Some(UnitHandle::fixture(61))), 6);
        assert_eq!(u32::from(h.has_container(Some(UnitHandle::fixture(61)))), 1);
        assert_eq!(u32::from(h.land_building(Some(UnitHandle::fixture(61)))), 1);
        assert_eq!(h.unit_type(Some(UnitHandle::fixture(61))), Some(ClassId::new(0x2dc)));
        assert_eq!(h.category(Some(UnitHandle::fixture(61))), Some(EEUnitCategory::kUnitCategoryGate));
        assert_eq!(h.command_type(Some(UnitHandle::fixture(61))), crate::unit_ids::EEUnitActionID::kActionClosed);
        assert_eq!(u32::from(h.built(Some(UnitHandle::fixture(61)))), 1);
        assert_eq!(
            h.unit_player(Some(UnitHandle::fixture(61)), sim_world),
            Some(PlayerHandle::fixture(0x500)),
            "the record's player"
        );
        assert_eq!(h.player_id(Some(PlayerHandle::fixture(0x500))), 3);
        assert_eq!(u32::from(h.is_enemy(Some(PlayerHandle::fixture(0x500)), 4)), 1);
        assert_eq!(u32::from(h.is_enemy(Some(PlayerHandle::fixture(0x500)), 2)), 0);
    }
    assert!(host.asked.is_empty(), "no host read: {:?}", host.asked);
    {
        let mut h = Stored::with_world(&mut host, &world);
        // a read the store does not mirror, no record, no table, no handle: the host's
        assert_eq!(h.line_of_sight(sim_world, Some(UnitHandle::fixture(61))).to_bits(), 2.0f32.to_bits());
        assert_eq!(h.tile_x(Some(UnitHandle::fixture(63))) as u32, 5);
        assert_eq!(h.position(Some(UnitHandle::fixture(63)), sim_world).x, 1.0);
        assert_eq!(h.tile_x(None) as u32, 5, "no handle");
        assert_eq!(h.player_id(Some(PlayerHandle::fixture(0x501))), 1);
        assert_eq!(u32::from(h.is_enemy(Some(PlayerHandle::fixture(0x500)), 17)), 1, "out of the table");
        assert_eq!(h.unit_player(Some(UnitHandle::fixture(63)), sim_world), Some(PlayerHandle::fixture(0x77)));
        assert_eq!(h.unit_owner(Some(UnitHandle::fixture(61))), Some(UnitHandle::fixture(0x77)));
    }
    assert_eq!(host.asked.len(), 5);
}

#[test]
fn the_damage_reads_and_the_complex_unit_come_from_the_unit_store() {
    let sim_world = &mut crate::World::new();
    use crate::combat::store::StoredComplex;
    let mut world = crate::World::new();
    let unit = |object, complex| EeCombatStoredUnit {
        object,
        id: UnitHandle::opt_raw(object) as u32,
        object_kind: crate::units::kinds::EE_OBJECT_COMPLEX_UNIT,
        complex,
        herd: 1,
        cloak_timer: 0xffff_fff0,
        resource_amount: 175,
        ..Default::default()
    };
    world.combat_records.put_unit(unit(Some(UnitHandle::fixture(71)), StoredComplex::Itself));
    world.combat_records.put_unit(unit(Some(UnitHandle::fixture(72)), StoredComplex::None));
    world.combat_records.put_unit(unit(Some(UnitHandle::fixture(73)), StoredComplex::Other));
    let mut host = Plain { asked: Vec::new() };
    let mut h = Stored::with_world(&mut host, &world);
    assert_eq!(h.resource_amount(Some(UnitHandle::fixture(71))) as u32, 175);
    assert_eq!(u32::from(h.has_herd(Some(UnitHandle::fixture(71)))), 1);
    assert_eq!(h.cloak_timer(Some(UnitHandle::fixture(71))), 0xffff_fff0);
    assert_eq!(h.resource_amount(Some(UnitHandle::fixture(72))) as u32, 175);
    assert_eq!(
        h.complex_unit(Some(UnitHandle::fixture(71)), sim_world),
        Some(UnitHandle::fixture(71)),
        "the unit itself"
    );
    assert_eq!(h.complex_unit(Some(UnitHandle::fixture(72)), sim_world), None, "none");
    assert_eq!(
        h.complex_unit(Some(UnitHandle::fixture(73)), sim_world),
        Some(UnitHandle::fixture(0x77)),
        "another object: the host's"
    );
    assert_eq!(h.complex_unit(None, sim_world), Some(UnitHandle::fixture(0x77)), "no handle: the host's");
}

#[test]
fn the_stats_reads_come_from_the_stats_table() {
    use crate::combat::store::EeCombatStoredStats;
    let mut world = crate::World::new();
    world.combat_records.put_stats(
        0x8800,
        EeCombatStoredStats {
            scale: 1.25f32.to_bits(),
            range: 6.0f32.to_bits(),
            max_velocity: 0.5f32.to_bits(),
            attack: 9.0f32.to_bits(),
            flight_time: 1,
            reload_time: 1800,
            max_hit_points: 420,
            healing_points: 2,
            armor: [0, 0, 4.5f32.to_bits(), 0, 0, 0],
            can_fire_over_walls: 1,
        },
    );
    let unit = |object, stats| EeCombatStoredUnit {
        object,
        object_kind: crate::units::kinds::EE_OBJECT_COMPLEX_UNIT,
        stats,
        ..Default::default()
    };
    world.combat_records.put_unit(unit(Some(UnitHandle::fixture(81)), Some(crate::ids::StatsHandle::fixture(0x8800))));
    world.combat_records.put_unit(unit(Some(UnitHandle::fixture(82)), None));
    let mut host = Plain { asked: Vec::new() };
    {
        let mut h = Stored::with_world(&mut host, &world);
        assert_eq!(h.max_hit_points(Some(UnitHandle::fixture(81))) as u32, 420);
        assert_eq!(h.stats_scale(Some(UnitHandle::fixture(81))).to_bits(), 1.25f32.to_bits());
        assert_eq!(u32::from(h.fire_over_walls(Some(UnitHandle::fixture(81)))), 1);
        assert_eq!(h.range(Some(UnitHandle::fixture(81))).to_bits(), 6.0f32.to_bits());
        assert_eq!(h.stats_max_velocity(Some(UnitHandle::fixture(81))).to_bits(), 0.5f32.to_bits());
        assert_eq!(h.attack_strength(Some(UnitHandle::fixture(81))).to_bits(), 9.0f32.to_bits());
        assert_eq!(h.reload_time(Some(UnitHandle::fixture(81))) as u32, 1800);
        assert_eq!(h.armor(Some(UnitHandle::fixture(81)), 2).to_bits(), 4.5f32.to_bits(), "the weapon column's");
        assert_eq!(h.armor(Some(UnitHandle::fixture(81)), 6).to_bits(), 0, "out of the table");
        // no stats object: 0, never the host
        assert_eq!(h.range(Some(UnitHandle::fixture(82))).to_bits(), 0);
    }
    assert!(host.asked.is_empty(), "no host read: {:?}", host.asked);
    // no record (a test's store without the unit): the host's
    let mut h = Stored::with_world(&mut host, &world);
    assert_eq!(h.range(Some(UnitHandle::fixture(83))).to_bits(), 1);
}

#[test]
fn healing_uses_current_class_range_and_three_dimensional_positions() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let [(_, healer), (_, target)] = [0., 4.].map(|z| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.unit_class = Some(class);
        unit.physical_model.location.m[0][3] = if z == 0. { 0. } else { 3. };
        unit.physical_model.location.m[2][3] = z;
        world.units_mut().insert(unit, false)
    });
    world.class_mut(class).unwrap().fields.heal_range = 5.;
    assert!(heal_in_range(&world, Some(healer), Some(target)));
    world.class_mut(class).unwrap().fields.heal_range = 3.;
    assert!(!heal_in_range(&world, Some(healer), Some(target)));
}

#[test]
fn projectile_reads_its_launcher_and_goal_together_and_stops_at_a_stale_part() {
    use crate::combat::goal_attack::EeCombatAttackGoal;
    use crate::world::goal::GoalKind;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let [(head, owner), (middle, part), (tail, shot)] = [1., 2., 3.].map(|x| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.unit_class = Some(class);
        u.physical_model.location.m[0][3] = x;
        u.physical_model.scale = 0.5;
        world.units_mut().insert(u, false)
    });
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    world
        .goals_mut()
        .set_kind_state(goal, GoalKind::AttackUnit(EeCombatAttackGoal { target: Some(part), ..Default::default() }));
    world.units_mut().get_mut(middle).unwrap().complex.previous_part = Some(head);
    let cx = &mut world.units_mut().get_mut(tail).unwrap().complex;
    cx.owner = Some(head);
    cx.previous_part = Some(middle);
    cx.initial_contact_location = Ge3DPoint::new(5., 6., 7.);
    cx.goal_state = Some(goal);
    let read = Projectile::read(&world, Some(shot));
    assert_eq!((read.owner, read.target), (Some(owner), Some(part)));
    assert_eq!((read.position.x, read.goal, read.scale), (3., Ge3DPoint::new(5., 6., 7.), 0.5));
    assert_eq!(first_part_in(&world, Some(shot)), Some(owner));
    assert_eq!(impact_in(&mut world, Some(shot)), None);
    assert!(!world.units().get(head).unwrap().complex.is_firing_high);
    world.units_mut().get_mut(tail).unwrap().unit.complex_unit = Some(tail);
    assert!(crate::combat::leaves::is_attacked_by(&world, Some(part), Some(shot)));
    world.class_mut(class).unwrap().fields.is_tower = true;
    assert!(!crate::combat::leaves::is_attacked_by(&world, Some(part), Some(shot)));
    world.class_mut(class).unwrap().fields.is_tower = false;
    assert!(!crate::combat::leaves::is_attacked_by(&world, Some(owner), Some(shot)));
    world.units_mut().remove(head);
    world.goals_mut().remove(goal);
    assert_eq!(first_part_in(&world, Some(shot)), Some(part));
    assert!(!crate::combat::leaves::is_attacked_by(&world, Some(part), Some(shot)));
    let stale = Projectile::read(&world, Some(shot));
    assert_eq!((stale.owner, stale.target), (None, None));
}

#[test]
fn blockers_use_the_firing_players_enemy_table_and_preserve_missing_owner_defaults() {
    let mut world = crate::World::new();
    for (object, player) in [(61, 0x500), (62, 0x501), (63, 0x500)] {
        world.combat_records.put_unit(EeCombatStoredUnit {
            object: UnitHandle::from_raw(object),
            player: Some(PlayerHandle::fixture(player)),
            ..Default::default()
        });
    }
    world.combat_records.put_player(0x500, 3, &[4]);
    world.combat_records.put_player(0x501, 4, &[]);
    assert!(!friendly_blocker(&world, Some(UnitHandle::fixture(61)), Some(UnitHandle::fixture(62))));
    assert!(friendly_blocker(&world, Some(UnitHandle::fixture(62)), Some(UnitHandle::fixture(61))));
    assert!(friendly_blocker(&world, Some(UnitHandle::fixture(61)), Some(UnitHandle::fixture(63))));
    assert_eq!(owners(&world, [Some(UnitHandle::fixture(62)), None]), [Some(PlayerHandle::fixture(0x501)), None]);
}
