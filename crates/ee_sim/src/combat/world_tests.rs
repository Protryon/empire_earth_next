use super::*;
use crate::combat::query_views::{Field, FixtureReads};
use crate::combat::reads::EE_COMBAT_CLASS_PROJECTILE;
use crate::combat::reads::{Effect, Link};
use ee_base::math::types::{Ge3DLine, GeTransformation};
use std::collections::HashMap;

/// A world of plain values: reads by (code, object) (0 when unset), handles by (code, object), the ignored lists as
/// vectors, every operation logged with its answer from `answers` (0 when unset; an argument block out from `outs`).
#[derive(Clone, Debug, Default)]
pub(crate) struct World {
    reads: HashMap<(Field, u64), u32>,
    handles: HashMap<(Link, u64), u64>,
    ignored: HashMap<u64, Vec<Ignored>>,
    answers: HashMap<(i32, u64, u64), u64>,
    outs: HashMap<(i32, u64, u64), EeCombatWorldArgs>,
    footprint: (i32, i32),
    direct_reach: bool,
    continents: HashMap<u64, u64>,
    continent_reads: Vec<u64>,
    adjacent: Option<(u64, u64)>,
    connected: Option<(u64, (u64, u64))>,
    connection_reads: Vec<(u64, (u64, u64))>,
    blocked: Vec<usize>,
    corners: Vec<[i32; 4]>,
    paths: Vec<AttackPath>,
    first_tile: Option<(i32, i32)>,
    log: Vec<(i32, u64, u64, EeCombatWorldArgs)>,
    acts: Vec<Effect>,
}

impl World {
    fn set(&mut self, code: Field, object: u64, value: u32) -> &mut Self {
        self.reads.insert((code, object), value);
        self
    }
    fn real(&mut self, code: Field, object: u64, value: f32) -> &mut Self {
        self.set(code, object, value.to_bits())
    }
    fn answer(&mut self, code: i32, object: u64, other: u64, value: u64) -> &mut Self {
        self.answers.insert((code, object, other), value);
        self
    }
    fn tile(&mut self, object: u64, x: i32, y: i32) -> &mut Self {
        self.set(Field::TileX, object, x as u32).set(Field::TileY, object, y as u32)
    }
    /// the codes of the logged operations (a hit's (damage.rs) only as its end, `APPLY_HIT`)
    fn ops(&self) -> Vec<i32> {
        self.log.iter().map(|l| l.0).collect()
    }
    /// the first logged operation `code`
    fn first(&self, code: i32) -> (i32, u64, u64, EeCombatWorldArgs) {
        *self.log.iter().find(|l| l.0 == code).unwrap()
    }
}

impl FixtureReads for World {
    fn sample(&mut self, code: Field, object: EeCombatHandle, _arg: i32) -> u32 {
        if code == Field::IgnoredCount {
            return self.ignored.get(&object).map_or(0, |l| l.len() as u32);
        }
        if code == Field::Id && !self.reads.contains_key(&(code, object)) {
            return object as u32;
        }
        self.reads.get(&(code, object)).copied().unwrap_or(0)
    }
}
impl QueryHost for World {
    fn complex_unit(&mut self, object: u64) -> u64 {
        self.handles.get(&(Link::Complex, object)).copied().unwrap_or(0)
    }
    fn previous_part(&mut self, _object: u64) -> u64 {
        0
    }
    fn unit_owner(&mut self, object: u64) -> u64 {
        self.handles.get(&(Link::Owner, object)).copied().unwrap_or(0)
    }
    fn goal_target(&mut self, object: u64) -> u64 {
        self.handles.get(&(Link::GoalTarget, object)).copied().unwrap_or(0)
    }
    fn unit_player(&mut self, object: u64) -> u64 {
        self.handles.get(&(Link::Player, object)).copied().unwrap_or(0)
    }
    fn previous_on_tile(&mut self, _object: u64) -> u64 {
        0
    }
    fn next_on_tile(&mut self, _object: u64) -> u64 {
        0
    }
    fn attack_target(&mut self) -> u64 {
        0
    }
    fn active_goal_target(&mut self, object: u64) -> u64 {
        self.handles.get(&(Link::ActiveGoalTarget, object)).copied().unwrap_or(0)
    }
    fn mark_firing_high(&mut self, object: u64) {
        self.acts.push(Effect::FiringHigh(object));
    }
    fn set_weapon_tag(&mut self, object: u64, tag: u32) {
        self.acts.push(Effect::WeaponTag(object, tag));
    }
    fn ignore_target(&mut self, object: u64) {
        self.acts.push(Effect::Ignore(object));
    }
    fn location(&mut self, _object: EeCombatHandle) -> GeTransformation {
        GeTransformation::IDENTITY
    }
    fn intersects(&mut self, _: EeCombatHandle, _: &Ge3DLine, _: bool, _: u32, _: f32) -> bool {
        false
    }
    fn footprint_tile(&mut self, _object: EeCombatHandle) -> (i32, i32) {
        self.footprint
    }
}

impl WorldHost for World {
    fn hit_class(&mut self, _: u64) -> HitClass {
        HitClass::default()
    }
    fn damage_inputs(&mut self, _: u64, _: u64, _: Option<(i32, i32)>, _: &mut crate::combat::EeCombatDamageIn) {}
    fn capture_hit(&mut self, unit: u64, target: u64) {
        self.log.push((APPLY_HIT, unit, target, [0; 12]));
    }

    fn direct_reach(&mut self, _: u64, _: u64) -> bool {
        self.direct_reach
    }
    fn continent(&mut self, unit: u64) -> u64 {
        self.continent_reads.push(unit);
        self.continents.get(&unit).copied().unwrap_or(0)
    }
    fn adjacent_continents(&mut self, from: u64, to: u64) -> bool {
        self.adjacent == Some((from, to))
    }
    fn continents_connected(&mut self, target: u64, pair: (u64, u64)) -> bool {
        self.connection_reads.push((target, pair));
        self.connected == Some((target, pair))
    }
    fn corner_blocked(&mut self, edge: [i32; 4]) -> bool {
        let i = self.corners.len();
        self.corners.push(edge);
        self.blocked.contains(&i)
    }
    fn attack_path(&mut self, _: u64, _: u64, path: AttackPath) -> Option<(i32, i32)> {
        self.paths.push(path);
        self.first_tile
    }

    fn ignored_list<R>(&mut self, unit: u64, read: impl FnOnce(&[Ignored]) -> R) -> Option<R> {
        self.ignored.get(&unit).map(|items| read(items))
    }
    fn edit_ignored(&mut self, unit: u64, edit: impl FnOnce(&mut Vec<Ignored>)) {
        edit(self.ignored.entry(unit).or_default())
    }

    fn op(&mut self, code: i32, object: EeCombatHandle, other: EeCombatHandle, args: &mut EeCombatWorldArgs) -> u64 {
        self.log.push((code, object, other, *args));
        if let Some(out) = self.outs.get(&(code, object, other)) {
            *args = *out;
        }
        self.answers.get(&(code, object, other)).copied().unwrap_or(0)
    }
}

/// ApplyHit's end (its capture operation): where the C++ ApplyHit was called
const APPLY_HIT: i32 = -1;

const UNIT: u64 = 0x100;
const TARGET: u64 = 0x200;

fn entry(tile: (i32, i32), from: (i32, i32), unit_id: u32, time: u32) -> Ignored {
    Ignored { mTileX: tile.0, mTileY: tile.1, mFromX: from.0, mFromY: from.1, mUnitID: unit_id, mTime: time }
}

// ---- the ignored targets

#[test]
fn an_unlisted_target_is_not_ignored_and_reads_no_tile() {
    let mut w = World::default();
    w.ignored.insert(UNIT, vec![entry((1, 1), (2, 2), 7, 900)]);
    assert!(!is_target_ignored(&mut w, UNIT, TARGET, true));
    assert_eq!(w.ignored[&UNIT].len(), 1);
    assert!(w.ops().is_empty());
}

#[test]
fn an_expired_entry_goes_with_every_one_behind_it() {
    let mut w = World::default();
    let id = TARGET as u32;
    w.ignored.insert(
        UNIT,
        vec![entry((0, 0), (0, 0), 5, 9000), entry((1, 1), (2, 2), id, 1000), entry((0, 0), (0, 0), 6, 50)],
    );
    w.set(Field::GameTime, 0, 1000);
    assert!(!is_target_ignored(&mut w, UNIT, TARGET, false));
    assert_eq!(w.ignored[&UNIT], vec![entry((0, 0), (0, 0), 5, 9000)]);
}

#[test]
fn with_the_location_only_the_same_tiles_count_else_the_entry_goes() {
    let id = TARGET as u32;
    let mut w = World::default();
    w.ignored.insert(UNIT, vec![entry((3, 4), (5, 6), id, 2000), entry((0, 0), (0, 0), 9, 2000)]);
    w.set(Field::GameTime, 0, 1999).tile(UNIT, 3, 4).tile(TARGET, 5, 6);
    assert!(is_target_ignored(&mut w, UNIT, TARGET, true));
    assert_eq!(w.ignored[&UNIT].len(), 2);
    // the target moved: this entry alone goes
    w.tile(TARGET, 5, 7);
    assert!(!is_target_ignored(&mut w, UNIT, TARGET, true));
    assert_eq!(w.ignored[&UNIT], vec![entry((0, 0), (0, 0), 9, 2000)]);
    // without the location the tiles do not matter
    w.ignored.insert(UNIT, vec![entry((3, 4), (5, 6), id, 2000)]);
    assert!(is_target_ignored(&mut w, UNIT, TARGET, false));
}

#[test]
fn the_time_compares_unsigned() {
    let id = TARGET as u32;
    let mut w = World::default();
    w.ignored.insert(UNIT, vec![entry((0, 0), (0, 0), id, 0x8000_0000)]);
    w.set(Field::GameTime, 0, 5);
    assert!(is_target_ignored(&mut w, UNIT, TARGET, false));
}

#[test]
fn ignoring_pushes_a_new_entry_at_the_front_or_renews_the_old_one() {
    let id = TARGET as u32;
    let mut w = World::default();
    w.ignored.insert(UNIT, vec![entry((0, 0), (0, 0), 9, 10)]);
    w.set(Field::GameTime, 0, 4000).tile(UNIT, 3, 4).tile(TARGET, -1, 6);
    ignore_target(&mut w, UNIT, TARGET);
    assert_eq!(w.ignored[&UNIT], vec![entry((3, 4), (-1, 6), id, 34000), entry((0, 0), (0, 0), 9, 10)]);
    w.set(Field::GameTime, 0, 5000).tile(UNIT, 8, 8);
    ignore_target(&mut w, UNIT, TARGET);
    assert_eq!(w.ignored[&UNIT][0], entry((3, 4), (-1, 6), id, 35000));
    assert_eq!(w.ignored[&UNIT].len(), 2);
}

// ---- reach

#[test]
fn reach_tries_the_direct_test_the_link_then_the_connection_with_the_target() {
    let (from, to) = (0x10, 0x20);
    let mut w = World::default();
    w.direct_reach = true;
    assert!(can_reach_unit(&mut w, UNIT, TARGET));
    assert!(w.continent_reads.is_empty());
    w.direct_reach = false;
    w.continents.insert(UNIT, from);
    assert!(!can_reach_unit(&mut w, UNIT, TARGET));
    assert_eq!(w.continent_reads, [UNIT, TARGET]);
    w.continents.insert(TARGET, to);
    w.adjacent = Some((from, to));
    assert!(can_reach_unit(&mut w, UNIT, TARGET));
    assert!(w.connection_reads.is_empty());
    w.adjacent = None;
    w.connected = Some((TARGET, (from, to)));
    assert!(can_reach_unit(&mut w, UNIT, TARGET));
    assert_eq!(w.connection_reads, [(TARGET, (from, to))]);
}

fn bordering(unit: (i32, i32), target: (i32, i32), size: u32, range: f32, blocked: &[usize]) -> (bool, World) {
    let mut w = World::default();
    w.tile(UNIT, unit.0, unit.1).tile(TARGET, target.0, target.1).set(Field::TileSize, TARGET, size);
    w.real(Field::Range, UNIT, range);
    w.blocked = blocked.to_vec();
    let r = on_tile_bordering(&mut w, UNIT, TARGET);
    (r, w)
}

#[test]
fn bordering_needs_range_one_and_counts_the_own_tile() {
    assert!(!bordering((5, 5), (5, 5), 1, 1.5, &[]).0);
    let (r, w) = bordering((5, 5), (5, 5), 1, 1.0, &[]);
    assert!(r);
    assert!(w.corners.is_empty());
}

#[test]
fn bordering_takes_the_side_tiles_without_a_corner_test() {
    // a 2x2 target at (10, 20): the sides are x 9 and 12 for y 20..21, y 19 and 22 for x 10..11
    for side in [(9, 20), (12, 21), (10, 19), (11, 22)] {
        let (r, w) = bordering(side, (10, 20), 2, 1.0, &[]);
        assert!(r, "{side:?}");
        assert!(w.corners.is_empty());
    }
    // the tiles inside the footprint (not the corner tile) are no bordering tile
    assert!(!bordering((11, 21), (10, 20), 2, 1.0, &[]).0);
}

#[test]
fn bordering_corners_are_tested_in_order_and_a_blocked_one_does_not_count() {
    let (r, w) = bordering((9, 19), (10, 20), 2, 1.0, &[]);
    assert!(r);
    // the second test passes `inHeight + 1` (3) as its last y, as the original
    assert_eq!(w.corners, vec![[9, 20, 10, 19], [9, 21, 10, 3], [12, 20, 11, 19], [11, 22, 12, 21]]);
    assert!(!bordering((9, 19), (10, 20), 2, 1.0, &[0]).0);
    assert!(bordering((12, 22), (10, 20), 2, 1.0, &[0, 1, 2]).0);
    assert!(!bordering((12, 22), (10, 20), 2, 1.0, &[3]).0);
    assert!(!bordering((13, 22), (10, 20), 2, 1.0, &[]).0);
}

fn reachable_world() -> World {
    let mut w = World::default();
    w.tile(UNIT, 10, 10).tile(TARGET, 20, 14).set(Field::TileSize, TARGET, 1);
    w.real(Field::Range, UNIT, 3.0).real(Field::ClassMaxVelocity, UNIT, 2.0);
    w.set(Field::Domains, UNIT, 2).real(Field::DistanceSquared, TARGET, 116.0);
    w.real(Field::LineOfSight, UNIT, 6.2).set(Field::MapSize, 0, 25);
    w
}

#[test]
fn an_attack_off_the_map_or_on_another_continent_leaves_the_tile() {
    let mut w = reachable_world();
    w.tile(TARGET, -10000, 3);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (false, None));
    let mut w = reachable_world();
    w.answer(EE_COMBAT_W_OTHER_CONTINENT, UNIT, TARGET, 1);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (false, None));
}

#[test]
fn a_unit_that_does_not_move_or_is_close_reaches_at_once() {
    let mut w = reachable_world();
    w.real(Field::ClassMaxVelocity, UNIT, 0.0);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (true, Some((0, 0))));
    let mut w = reachable_world();
    w.set(Field::Domains, UNIT, 1);
    assert!(attack_reachable(&mut w, UNIT, TARGET).0);
    let mut w = reachable_world();
    w.real(Field::DistanceSquared, TARGET, 9.0);
    assert!(attack_reachable(&mut w, UNIT, TARGET).0);
    // a range below the square root of 2 counts as 2
    let mut w = reachable_world();
    w.real(Field::Range, UNIT, 0.5).real(Field::DistanceSquared, TARGET, 2.0);
    assert!(attack_reachable(&mut w, UNIT, TARGET).0);
    assert!(w.paths.is_empty());
}

#[test]
fn a_contained_unit_or_target_searches_no_path() {
    let mut w = reachable_world();
    w.set(Field::Container, TARGET, 1);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (false, Some((0, 0))));
    assert!(w.paths.is_empty());
}

#[test]
fn the_path_window_is_the_two_tiles_grown_by_twice_the_sight() {
    let mut w = reachable_world();
    w.first_tile = Some((18, 13));
    // the first tile (18, 13) is 5 from (20, 14): within the range squared 9
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (true, Some((18, 13))));
    let path = w.paths[0];
    // sight 6.2 > 9? no: the range squared 9 is the radius (ceil 9), margin 18; bounds top 10-18 -> 0, left 0,
    // bottom min(14 + 18, 24), right min(20 + 18, 24); the limit max(116, 18) * 2 capped at 35
    assert_eq!(
        path,
        AttackPath {
            from: (10, 10),
            to: (20, 14),
            window: EePathWindow { top: 0, left: 0, bottom: 24, right: 24 },
            limit: 35
        }
    );
    // the first tile out of range
    w.first_tile = Some((10, 13));
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (false, Some((10, 13))));
    // no path: the tile stays (0, 0)
    w.first_tile = None;
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (false, Some((0, 0))));
}

#[test]
fn the_sight_sets_the_margin_when_beyond_the_range_and_a_big_target_its_nearest_tile() {
    let mut w = reachable_world();
    w.real(Field::Range, UNIT, 1.0).real(Field::LineOfSight, UNIT, 2.2);
    w.set(Field::TileSize, TARGET, 3);
    w.footprint = (19, 13);
    w.set(Field::MapSize, 0, 200);
    attack_reachable(&mut w, UNIT, TARGET);
    let path = w.paths[0];
    // the range 1 counts 2; the sight 2.2 > 2: radius ceil(2.2) 3, margin 6; the limit 9*9+3*3 = 90 -> 35
    assert_eq!(
        path,
        AttackPath {
            from: (10, 10),
            to: (19, 13),
            window: EePathWindow { top: 4, left: 4, bottom: 19, right: 25 },
            limit: 35
        }
    );
}

#[test]
fn a_legionnaires_special_attack_reaches_by_its_heal_range() {
    let mut w = reachable_world();
    w.set(Field::UnitType, UNIT, W_TYPE_ROMAN_LEGIONNAIRE).set(Field::SpecialAttack, UNIT, 1);
    w.real(Field::HealRange, UNIT, 11.0);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET), (true, Some((0, 0))));
}

#[test]
fn the_short_limit_is_doubled() {
    let mut w = reachable_world();
    w.tile(TARGET, 12, 10).real(Field::Range, UNIT, 1.0).real(Field::LineOfSight, UNIT, 1.0);
    w.real(Field::DistanceSquared, TARGET, 4.0);
    attack_reachable(&mut w, UNIT, TARGET);
    let path = w.paths[0];
    // margin 2 * ceil(2) = 4, the squared distance 4: limit 4 * 2 = 8
    assert_eq!(path.limit, 8);
}

// ---- Attacked

const PLAYER: u64 = 0x1;
const ENEMY: u64 = 0x2;
const GOAL_TARGET: u64 = 0x300;

fn attacked_world() -> World {
    let mut w = World::default();
    w.answer(EE_COMBAT_W_LAST_ATTACKER, UNIT, 0, TARGET).answer(EE_COMBAT_W_SEEN_BY_OWNER, TARGET, UNIT, 1);
    w.handles.insert((Link::Player, UNIT), PLAYER);
    w.handles.insert((Link::Player, TARGET), ENEMY);
    w.set(Field::PlayerId, PLAYER, 2).set(Field::PlayerId, ENEMY, 3);
    w
}

fn helper(w: &mut World, near: u64) {
    w.handles.insert((Link::Player, near), PLAYER);
    w.set(Field::HitPoints, near, 10).set(Field::TargetsEnemies, near, 1);
    w.set(Field::MovesFreely, near, 1).set(Field::GoalKind, near, u32::MAX);
    w.answer(EE_COMBAT_W_CAN_ATTACK_CLASS, near, TARGET, 1);
}

#[test]
fn an_attacked_unit_attacks_a_seen_attacker_and_goes_to_an_unseen_one() {
    let mut w = attacked_world();
    w.set(Field::PlayerId, PLAYER, 0);
    attacked(&mut w);
    assert_eq!(
        w.ops(),
        vec![
            EE_COMBAT_W_LAST_ATTACKER,
            EE_COMBAT_W_SEEN_BY_OWNER,
            EE_COMBAT_W_ATTACKED_GOAL,
            EE_COMBAT_W_RELEASE_ATTACKER
        ]
    );
    assert_eq!(w.log[2].3[0], 0);
    let mut w = attacked_world();
    w.set(Field::PlayerId, PLAYER, 0).answer(EE_COMBAT_W_SEEN_BY_OWNER, TARGET, UNIT, 0);
    attacked(&mut w);
    assert_eq!(w.log[2].3[0], 0, "an unseen attacker of a unit that does not move: attacked");
    w.real(Field::StatsMaxVelocity, UNIT, 1.5);
    w.log.clear();
    attacked(&mut w);
    assert_eq!(w.log[2].3[0], 1);
    let (goal, unit, target) = (w.log[2].0, w.log[2].1, w.log[2].2);
    assert_eq!((goal, unit, target), (EE_COMBAT_W_ATTACKED_GOAL, UNIT, TARGET));
}

fn attacked(w: &mut World) {
    super::attacked(w, UNIT);
}

#[test]
fn a_citizen_calls_for_help_only_against_a_player_not_nature() {
    let mut w = attacked_world();
    w.set(Field::Category, UNIT, W_CATEGORY_NAVAL_CITIZEN).set(Field::PlayerId, ENEMY, 0);
    attacked(&mut w);
    assert!(!w.ops().contains(&EE_COMBAT_W_UNITS_NEAR));
    w.set(Field::PlayerId, ENEMY, 3);
    attacked(&mut w);
    assert!(w.ops().contains(&EE_COMBAT_W_UNITS_NEAR));
}

#[test]
fn the_helpers_go_backwards_and_join_or_ignore_by_reach() {
    let (a, b, c) = (0x401, 0x402, 0x403);
    let mut w = attacked_world();
    w.answer(EE_COMBAT_W_UNITS_NEAR, UNIT, 0, 3);
    for near in [a, b, c] {
        helper(&mut w, near);
    }
    // the near units by index: the mock answers NEAR_UNIT by object 0 and other 0, so chain them through a log check
    struct Near<'a> {
        w: &'a mut World,
        units: [u64; 3],
    }
    impl FixtureReads for Near<'_> {
        fn sample(&mut self, c: Field, o: u64, a: i32) -> u32 {
            self.w.sample(c, o, a)
        }
    }
    impl QueryHost for Near<'_> {
        fn complex_unit(&mut self, object: u64) -> u64 {
            self.w.complex_unit(object)
        }
        fn previous_part(&mut self, object: u64) -> u64 {
            self.w.previous_part(object)
        }
        fn unit_owner(&mut self, object: u64) -> u64 {
            self.w.unit_owner(object)
        }
        fn goal_target(&mut self, object: u64) -> u64 {
            self.w.goal_target(object)
        }
        fn unit_player(&mut self, object: u64) -> u64 {
            self.w.unit_player(object)
        }
        fn previous_on_tile(&mut self, object: u64) -> u64 {
            self.w.previous_on_tile(object)
        }
        fn next_on_tile(&mut self, object: u64) -> u64 {
            self.w.next_on_tile(object)
        }
        fn attack_target(&mut self) -> u64 {
            self.w.attack_target()
        }
        fn active_goal_target(&mut self, object: u64) -> u64 {
            self.w.active_goal_target(object)
        }
        fn mark_firing_high(&mut self, object: u64) {
            self.w.mark_firing_high(object)
        }
        fn set_weapon_tag(&mut self, object: u64, tag: u32) {
            self.w.set_weapon_tag(object, tag)
        }
        fn ignore_target(&mut self, object: u64) {
            self.w.ignore_target(object)
        }
        fn location(&mut self, o: u64) -> GeTransformation {
            self.w.location(o)
        }
        fn intersects(&mut self, c: u64, l: &Ge3DLine, s: bool, lod: u32, sc: f32) -> bool {
            self.w.intersects(c, l, s, lod, sc)
        }
        fn footprint_tile(&mut self, o: u64) -> (i32, i32) {
            self.w.footprint_tile(o)
        }
    }
    impl WorldHost for Near<'_> {
        fn op(&mut self, code: i32, o: u64, other: u64, args: &mut EeCombatWorldArgs) -> u64 {
            let index = args[0];
            let r = self.w.op(code, o, other, args);
            if code == EE_COMBAT_W_NEAR_UNIT {
                return self.units[index as usize];
            }
            r
        }
    }
    // b cannot reach: it ignores the attacker; c is ignoring it already; a joins
    w.answer(EE_COMBAT_W_ATTACK_REACHABLE, a, TARGET, 1).answer(EE_COMBAT_W_IS_IGNORED, c, TARGET, 1);
    let mut n = Near { w: &mut w, units: [a, b, c] };
    super::attacked(&mut n, UNIT);
    let done: Vec<(i32, u64)> = w
        .log
        .iter()
        .filter(|l| matches!(l.0, EE_COMBAT_W_NEAR_UNIT | EE_COMBAT_W_HELP | EE_COMBAT_W_IGNORE))
        .map(|l| (l.0, if l.0 == EE_COMBAT_W_NEAR_UNIT { l.3[0] as u64 } else { l.1 }))
        .collect();
    assert_eq!(
        done,
        vec![
            (EE_COMBAT_W_NEAR_UNIT, 2),
            (EE_COMBAT_W_NEAR_UNIT, 1),
            (EE_COMBAT_W_IGNORE, b),
            (EE_COMBAT_W_NEAR_UNIT, 0),
            (EE_COMBAT_W_HELP, a),
        ]
    );
    assert_eq!(*w.ops().last().unwrap(), EE_COMBAT_W_RELEASE_ATTACKER);
}

#[test]
fn a_helper_must_be_idle_or_besieging_an_unarmed_building() {
    let near = 0x401;
    let screen = |setup: &dyn Fn(&mut World)| {
        let mut w = attacked_world();
        helper(&mut w, near);
        w.answer(EE_COMBAT_W_ATTACK_REACHABLE, near, TARGET, 1);
        setup(&mut w);
        helps(&mut w, near, PLAYER, TARGET)
    };
    assert!(screen(&|_| {}));
    assert!(!screen(&|w| {
        w.set(Field::HitPoints, near, 0);
    }));
    assert!(!screen(&|w| {
        w.handles.insert((Link::Player, near), ENEMY);
    }));
    assert!(!screen(&|w| {
        w.set(Field::TargetsEnemies, near, 0);
    }));
    assert!(!screen(&|w| {
        w.set(Field::MovesFreely, near, 0);
    }));
    assert!(!screen(&|w| {
        w.set(Field::ClassFlags, near, EE_COMBAT_CLASS_PROJECTILE);
    }));
    assert!(!screen(&|w| {
        w.set(Field::Category, near, W_CATEGORY_LAND_CITIZEN);
    }));
    assert!(!screen(&|w| {
        w.answer(EE_COMBAT_W_CAN_ATTACK_CLASS, near, TARGET, 0);
    }));
    let goal = |b1c: u32, kind: u32, building: u32, attack: f32| {
        move |w: &mut World| {
            w.set(Field::GoalKind, near, kind).set(Field::GoalB1C, near, b1c);
            w.handles.insert((Link::GoalTarget, near), GOAL_TARGET);
            w.set(Field::LandBuilding, GOAL_TARGET, building).real(Field::Attack, GOAL_TARGET, attack);
        }
    };
    assert!(screen(&goal(0, W_GOAL_ATTACK_UNIT, 1, 0.0)));
    assert!(!screen(&goal(1, W_GOAL_ATTACK_UNIT, 1, 0.0)));
    assert!(!screen(&goal(0, 3, 1, 0.0)));
    assert!(!screen(&goal(0, W_GOAL_ATTACK_UNIT, 0, 0.0)));
    assert!(!screen(&goal(0, W_GOAL_ATTACK_UNIT, 1, 4.0)));
}

// ---- FireShot

const DROP: u64 = 0x500;
const BLOCKER: u64 = 0x600;

fn shot_world(class: u32) -> World {
    let mut w = World::default();
    w.set(Field::TagCount, UNIT, 3).set(Field::ShotClass, 0, class);
    w.set(Field::ReloadTimer, UNIT, 100).answer(EE_COMBAT_W_FIND_DROP, UNIT, 0, DROP);
    w.real(Field::Range, UNIT, 6.0);
    w
}

#[test]
fn a_missile_base_only_launches_its_missile() {
    let mut w = shot_world(0);
    w.set(Field::UnitType, UNIT, W_TYPE_CP_MISSILE_BASE);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_LAUNCH_STORED_MISSILE]);
    assert!(w.acts.is_empty());
}

#[test]
fn the_reload_timer_is_drawn_when_run_out_and_half_again_when_firing_high_over_walls() {
    let mut w = shot_world(0);
    w.set(Field::ReloadTimer, UNIT, 0).set(Field::ReloadTime, UNIT, 2500);
    fire_shot(&mut w, UNIT);
    assert_eq!((w.log[0].0, w.log[0].3[0]), (EE_COMBAT_W_RELOAD, 2500));
    let mut w = shot_world(0);
    w.set(Field::FireOverWalls, UNIT, 1).set(Field::FiringHigh, UNIT, 1).set(Field::ReloadTimer, UNIT, 1001);
    fire_shot(&mut w, UNIT);
    // lrintf(1001 * 1.5) = 1502 (1501.5 to even)
    assert_eq!((w.log[0].0, w.log[0].3[0]), (EE_COMBAT_W_RELOAD, 1502));
    // over walls the line is not tested
    assert!(!w.ops().contains(&EE_COMBAT_W_LINE_BLOCKED));
}

#[test]
fn a_direct_shot_hits_the_target_or_its_blocker() {
    let mut w = shot_world(0);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, EE_COMBAT_W_LINE_BLOCKED, APPLY_HIT]);
    assert_eq!(w.first(APPLY_HIT).2, DROP);
    // the weapon tag point moves on (0 + 1) % 3
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 1)]);

    // an enemy blocker takes the hit
    let mut w = shot_world(0);
    let mut out = [0; 12];
    out[0] = BLOCKER as i64;
    w.outs.insert((EE_COMBAT_W_LINE_BLOCKED, UNIT, DROP), out);
    w.answer(EE_COMBAT_W_LINE_BLOCKED, UNIT, DROP, 1);
    w.handles.insert((Link::Player, UNIT), PLAYER);
    w.handles.insert((Link::Player, BLOCKER), ENEMY);
    w.set(Field::PlayerId, ENEMY, 3);
    w.reads.insert((Field::Enemy, PLAYER), 1);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.log.last().map(|l| (l.0, l.2)), Some((APPLY_HIT, BLOCKER)));

    // an allied blocker only sparks (when its class has sparks)
    w.reads.insert((Field::Enemy, PLAYER), 0);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert!(!w.ops().contains(&EE_COMBAT_W_SPARKS_ON) && !w.ops().contains(&APPLY_HIT));
    w.set(Field::SparksEffect, BLOCKER, 1);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(w.log.last().map(|l| (l.0, l.1)), Some((EE_COMBAT_W_SPARKS_ON, BLOCKER)));

    // open ground blocks: the sparks on its tile
    let mut w = shot_world(0);
    let mut out = [0; 12];
    out[1] = 7;
    out[2] = 9;
    w.outs.insert((EE_COMBAT_W_LINE_BLOCKED, UNIT, DROP), out);
    w.answer(EE_COMBAT_W_LINE_BLOCKED, UNIT, DROP, 1);
    fire_shot(&mut w, UNIT);
    let last = w.log.last().unwrap();
    assert_eq!((last.0, last.3[0], last.3[1]), (EE_COMBAT_W_SPARKS_AT, 7, 9));

    // a melee unit (range 1) or no target: no line test
    let mut w = shot_world(0);
    w.real(Field::Range, UNIT, 1.0);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, APPLY_HIT]);
}

#[test]
fn a_projectile_class_launches_from_the_model_or_its_turrets() {
    let mut w = shot_world(EE_COMBAT_SHOT_CLASS_PROJECTILE);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, EE_COMBAT_W_LAUNCH_SHOT]);
    w.set(Field::TurretParts, UNIT, 2);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, EE_COMBAT_W_LAUNCH_FROM_TURRET]);
    // a legionnaire without its special attack hits directly
    w.set(Field::UnitType, UNIT, W_TYPE_ROMAN_LEGIONNAIRE);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, APPLY_HIT]);
    // with it, it throws (and plays no shot effect)
    w.set(Field::SpecialAttack, UNIT, 1).set(
        Field::ShotClass,
        0,
        EE_COMBAT_SHOT_CLASS_PROJECTILE | EE_COMBAT_SHOT_CLASS_SHOT_EFFECT,
    );
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, EE_COMBAT_W_LAUNCH_SHOT]);
}

#[test]
fn a_capital_ships_special_attack_fires_from_its_last_tag_point_once() {
    let mut w = shot_world(EE_COMBAT_SHOT_CLASS_PROJECTILE);
    w.set(Field::UnitType, UNIT, W_TYPE_SP15_CAPITAL_SHIP).set(Field::SpecialAttack, UNIT, 1);
    w.answer(EE_COMBAT_W_CAN_ATTACK_CLASS, UNIT, DROP, 0);
    fire_shot(&mut w, UNIT);
    assert_eq!(
        w.ops(),
        vec![
            EE_COMBAT_W_FIND_DROP,
            EE_COMBAT_W_SPECIAL_EFFECT,
            APPLY_HIT,
            EE_COMBAT_W_CAN_ATTACK_CLASS,
            EE_COMBAT_W_START_ACTION,
            EE_COMBAT_W_SPECIAL_OFF,
        ]
    );
    assert_eq!(w.first(EE_COMBAT_W_START_ACTION).3[0], W_ACTION_IDLE);
    // the last tag point (2) set; the mock keeps the read at 0, so the next is (0 + 1) % 3 = 1
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 2), Effect::WeaponTag(UNIT, 1)]);
    // a capital ship skips its last (special) tag point in the turn
    let mut w = shot_world(EE_COMBAT_SHOT_CLASS_PROJECTILE);
    w.set(Field::UnitType, UNIT, W_TYPE_CAPITAL_SHIP_YAMATO).set(Field::WeaponTag, UNIT, 1);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, APPLY_HIT]);
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 0)]);
}

#[test]
fn the_effects_follow_the_tag_points_and_a_low_tech_citizen_plays_no_shot() {
    let all = EE_COMBAT_SHOT_CLASS_MUZZLE_FLASH | EE_COMBAT_SHOT_CLASS_SHOT_EFFECT;
    let mut w = shot_world(all);
    w.real(Field::Range, UNIT, 1.0);
    fire_shot(&mut w, UNIT);
    assert_eq!(&w.ops()[2..], &[EE_COMBAT_W_MUZZLE_FLASH, EE_COMBAT_W_SHOT_EFFECT_BETWEEN]);
    w.answer(EE_COMBAT_W_FIND_DROP, UNIT, 0, 0);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(&w.ops()[2..], &[EE_COMBAT_W_MUZZLE_FLASH, EE_COMBAT_W_SHOT_EFFECT_AT]);
    w.set(Field::Category, UNIT, W_CATEGORY_LAND_CITIZEN);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(&w.ops()[2..], &[EE_COMBAT_W_MUZZLE_FLASH]);
    w.set(Field::HighTechTools, UNIT, 1);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(&w.ops()[2..], &[EE_COMBAT_W_MUZZLE_FLASH, EE_COMBAT_W_SHOT_EFFECT_AT]);
    // no tag points: no effect and the weapon tag point stays 0
    w.set(Field::TagCount, UNIT, 0);
    w.log.clear();
    w.acts.clear();
    fire_shot(&mut w, UNIT);
    assert_eq!(w.ops(), vec![EE_COMBAT_W_FIND_DROP, APPLY_HIT]);
    assert!(w.acts.is_empty());
}

#[test]
fn the_ammunition_runs_down_and_the_last_round_ends_the_flight() {
    let mut w = shot_world(EE_COMBAT_SHOT_CLASS_AMMUNITION);
    w.set(Field::Ammunition, UNIT, 4);
    fire_shot(&mut w, UNIT);
    assert_eq!(w.log.last().map(|l| (l.0, l.3[0])), Some((EE_COMBAT_W_SET_AMMUNITION, 3)));
    w.set(Field::Ammunition, UNIT, 1);
    w.log.clear();
    fire_shot(&mut w, UNIT);
    let tail: Vec<(i32, i64)> = w.log.iter().rev().take(2).map(|l| (l.0, l.3[0])).collect();
    assert_eq!(tail, vec![(EE_COMBAT_W_SET_FLIGHT_TIME, 0), (EE_COMBAT_W_SET_AMMUNITION, 0)]);
}

#[test]
fn the_world_entry_point_dispatches_and_writes_the_tile_only_when_set() {
    // Exercise the complete callback table with a world owned by this invocation.
    use crate::combat::cg_query::QueryContext;
    use std::cell::RefCell;
    fn fixture(ctx: Option<&RefCell<QueryContext>>) -> std::cell::RefMut<'_, World> {
        std::cell::RefMut::map(ctx.unwrap().borrow_mut(), |ctx| ctx.fixture.as_deref_mut().unwrap())
    }
    fn location(_: Option<&RefCell<QueryContext>>, _: u64) -> [f32; 16] {
        [0.0; 16]
    }
    fn intersects(_: Option<&RefCell<QueryContext>>, _: u64, _: Option<&[f32; 6]>, _: u32, _: f32) -> i32 {
        0
    }
    fn footprint(_: Option<&RefCell<QueryContext>>, _: u64) -> [i32; 2] {
        [0, 0]
    }
    fn op(
        ctx: Option<&RefCell<QueryContext>>,
        code: i32,
        object: u64,
        other: u64,
        args: &mut EeCombatWorldArgs,
    ) -> u64 {
        WorldHost::op(&mut *fixture(ctx), code, object, other, args)
    }
    let ctx = RefCell::new(QueryContext { fixture: Some(Box::new(reachable_world())), ..Default::default() });
    let host = EeCombatWorldHost {
        query: EeCombatQueryHost { ctx: Some(&ctx), location, intersects, footprint_tile: footprint },
        op,
        class: 0,
    };
    let mut tile = [7, 7];
    assert_eq!(combat_world(EE_COMBAT_WORLD_ATTACK_REACHABLE, UNIT, TARGET, &host, &mut tile), 0);
    assert_eq!(tile, [0, 0]);
    *fixture(Some(&ctx)) =
        World { reads: reachable_world().tile(TARGET, -10000, 0).reads.clone(), ..Default::default() };
    let mut tile = [7, 7];
    assert_eq!(combat_world(EE_COMBAT_WORLD_ATTACK_REACHABLE, UNIT, TARGET, &host, &mut tile), 0);
    assert_eq!(tile, [7, 7]);
    {
        let mut w = fixture(Some(&ctx));
        *w = World::default();
        w.ignored.insert(UNIT, vec![entry((0, 0), (0, 0), TARGET as u32, 10)]);
        w.set(Field::GameTime, 0, 5);
    }
    assert_eq!(combat_world(EE_COMBAT_WORLD_IS_IGNORED_ANYWHERE, UNIT, TARGET, &host, &mut tile), 1);
    // with the location: the tiles (0, 0) match
    assert_eq!(combat_world(EE_COMBAT_WORLD_IS_IGNORED, UNIT, TARGET, &host, &mut tile), 1);
    assert_eq!(combat_world(EE_COMBAT_WORLD_IGNORE, UNIT, 0x999, &host, &mut tile), 0);
    assert_eq!(fixture(Some(&ctx)).ignored[&UNIT].len(), 2);
    assert_eq!(combat_world(99, UNIT, TARGET, &host, &mut tile), 0);
}
