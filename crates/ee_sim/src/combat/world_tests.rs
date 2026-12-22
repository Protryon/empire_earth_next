use super::*;
use crate::combat::query_views::{Field, FixtureReads, ReadKey};
use crate::combat::reads::{Effect, Link};
use ee_base::math::types::GeTransformation;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    StoredMissile,
    Reload(i32),
    Drop,
    Line,
    Hit(Option<UnitHandle>),
    Sparks(UnitHandle),
    Terrain([i32; 2]),
    Launch,
    Turret,
    Special,
    CanAttack,
    Idle,
    Flash,
    Between,
    At,
    Ammo(u32),
    EndFlight,
    EndSpecial,
}
use Shot::*;
#[derive(Clone, Debug, Default)]
pub(crate) struct World {
    reads: HashMap<(Field, u64), u32>,
    links: HashMap<(Link, Option<UnitHandle>), Option<UnitHandle>>,
    players: HashMap<Option<UnitHandle>, Option<PlayerHandle>>,
    shot: ShotClass,
    finished: Vec<bool>,
    tag_during_trail: Option<u32>,
    ammunition: u32,
    turret: bool,
    drop_target: Option<UnitHandle>,
    obstruction: Option<Obstruction>,
    sparks: Option<UnitHandle>,
    can_attack: Vec<Option<UnitHandle>>,
    separate: bool,
    footprint: (i32, i32),
    direct_reach: bool,
    continents: HashMap<Option<UnitHandle>, crate::ids::AreaHandle>,
    continent_reads: Vec<Option<UnitHandle>>,
    adjacent: Option<(crate::ids::AreaHandle, crate::ids::AreaHandle)>,
    connected: Option<(Option<UnitHandle>, (crate::ids::AreaHandle, crate::ids::AreaHandle))>,
    connection_reads: Vec<(Option<UnitHandle>, (crate::ids::AreaHandle, crate::ids::AreaHandle))>,
    blocked: Vec<usize>,
    corners: Vec<[i32; 4]>,
    paths: Vec<AttackPath>,
    first_tile: Option<(i32, i32)>,
    log: Vec<Shot>,
    acts: Vec<Effect>,
}

impl World {
    fn set(&mut self, code: Field, object: impl ReadKey, value: u32) -> &mut Self {
        self.reads.insert((code, object.number()), value);
        self
    }
    fn real(&mut self, code: Field, object: impl ReadKey, value: f32) -> &mut Self {
        self.set(code, object, value.to_bits())
    }
    fn tile(&mut self, object: Option<UnitHandle>, x: i32, y: i32) -> &mut Self {
        self.set(Field::TileX, object, x as u32).set(Field::TileY, object, y as u32)
    }
}

impl FixtureReads for World {
    fn sample(&mut self, code: Field, object: u64, _arg: i32) -> u32 {
        if code == Field::Id && !self.reads.contains_key(&(code, object)) {
            return object as u32;
        }
        self.reads.get(&(code, object)).copied().unwrap_or(0)
    }
}
impl QueryHost for World {
    fn complex_unit(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        self.links.get(&(Link::Complex, object)).copied().flatten()
    }
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.links.get(&(Link::Owner, object)).copied().flatten()
    }
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.links.get(&(Link::GoalTarget, object)).copied().flatten()
    }
    fn unit_player(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<PlayerHandle> {
        self.players.get(&object).copied().flatten()
    }
    fn attack_target(&mut self) -> Option<UnitHandle> {
        None
    }
    fn set_weapon_tag(&mut self, object: Option<UnitHandle>, tag: u32) {
        self.acts.push(Effect::WeaponTag(object, tag));
    }
    fn ignore_target(&mut self, object: Option<UnitHandle>) {
        self.acts.push(Effect::Ignore(object));
    }
    fn location(&mut self, _object: Option<UnitHandle>) -> GeTransformation {
        GeTransformation::IDENTITY
    }
    fn footprint_tile(&mut self, _object: Option<UnitHandle>) -> (i32, i32) {
        self.footprint
    }
}

impl WorldHost for World {
    fn other_continent(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        self.separate
    }
    fn obstruction(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<Obstruction> {
        self.log.push(Line);
        self.obstruction
    }
    fn direct_reach(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>) -> bool {
        self.direct_reach
    }
    fn linked_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
        self.continent_reads.extend([unit, target]);
        linked_reach(
            self.continents.get(&unit).copied(),
            self.continents.get(&target).copied(),
            |from, to| self.adjacent == Some((from, to)),
            |from, to| {
                let pair = (target, (from, to));
                self.connection_reads.push(pair);
                self.connected == Some(pair)
            },
        )
    }
    fn corner_blocked(&mut self, edge: [i32; 4]) -> bool {
        let i = self.corners.len();
        self.corners.push(edge);
        self.blocked.contains(&i)
    }
    fn attack_path(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, path: AttackPath) -> Option<(i32, i32)> {
        self.paths.push(path);
        self.first_tile
    }
}

const UNIT: Option<UnitHandle> = UnitHandle::from_raw(0x100);
const TARGET: Option<UnitHandle> = UnitHandle::from_raw(0x200);

fn entry(tile: (i32, i32), from: (i32, i32), unit_id: u32, time: u32) -> Ignored {
    Ignored { mTileX: tile.0, mTileY: tile.1, mFromX: from.0, mFromY: from.1, mUnitID: unit_id, mTime: time }
}

#[test]
fn ignore_checks_the_first_match_and_drops_expired_entries_and_the_older_tail() {
    let mut pair = IgnoreTarget { here: (3, 4), from: (5, 6), id: 7, now: 5 };
    let first = entry((0, 0), (0, 0), 5, 9000);
    let mut entries = vec![first, entry((3, 4), (5, 6), 7, 0x8000_0000), entry((0, 0), (0, 0), 7, 50)];
    assert!(pair.check(&mut entries, true));
    pair.now = 0x8000_0000;
    assert!(!pair.check(&mut entries, false));
    assert_eq!(entries, [first]);
    assert!(!pair.check(&mut entries, true));
    assert_eq!(entries, [first]);
}

#[test]
fn ignored_locations_remove_only_the_moved_target() {
    let mut pair = IgnoreTarget { here: (3, 4), from: (5, 6), id: 7, now: 1999 };
    let older = entry((0, 0), (0, 0), 9, 2000);
    let mut entries = vec![entry((3, 4), (5, 6), 7, 2000), older];
    assert!(pair.check(&mut entries, true));
    pair.from = (5, 7);
    assert!(pair.check(&mut entries, false));
    assert!(!pair.check(&mut entries, true));
    assert_eq!(entries, [older]);
}

#[test]
fn renewing_an_ignored_target_keeps_the_first_tiles_and_order() {
    let mut pair = IgnoreTarget { here: (3, 4), from: (-1, 6), id: 7, now: 4000 };
    let older = entry((0, 0), (0, 0), 9, 10);
    let mut entries = vec![older];
    pair.remember(&mut entries);
    assert_eq!(entries, [entry((3, 4), (-1, 6), 7, 34000), older]);
    pair.now = 5000;
    pair.here = (8, 8);
    pair.remember(&mut entries);
    assert_eq!(entries, [entry((3, 4), (-1, 6), 7, 35000), older]);
}

// ---- reach

#[test]
fn installed_target_reach_uses_the_directed_continent_link_after_a_failed_path() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
    use crate::world::{Map, Unit};
    let mut w = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 4;
    w.install_map(map);
    let mut cm = EeAStarCmRecord::new();
    cm.width = 4;
    cm.height = 4;
    let mut continents = vec![None];
    let mut tiles = vec![0; 16];
    for i in 1..=2 {
        let (_, h) = w.areas_mut().alloc(Table::Continents);
        w.areas_mut().continent_mut(h).unwrap().rec.id = i;
        continents.push(Some(h));
        tiles[usize::from(i) * 4 + 1] = i;
    }
    cm.continent_ids = Some(tiles.into());
    cm.tables_mut().tables[Table::Continents as usize] = continents;
    cm.flags_width = 3;
    let mut flags = vec![false; 9];
    flags[5] = true; // continent 1 to 2 only
    cm.tile_flags = Some(flags.into());
    crate::astar::pm::install_standalone(&mut w, cm);
    let mut place = |x| {
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.rts.mTileX = x;
        u.rts.mTileY = 1;
        w.units_mut().insert(u, false).1
    };
    let source = place(1);
    let destination = place(2);
    let outside = place(-1);
    let reach = |w: &crate::World, a, b| linked_reach_in(w, w.units().get_by_handle(a).unwrap(), b);
    assert!(!reach(&w, source, UnitHandle::from_u64(destination)), "no published manager in a staged session");
    w.set_standalone_rate(2, 1.);
    assert!(reach(&w, source, UnitHandle::from_u64(destination)));
    assert!(!reach(&w, destination, UnitHandle::from_u64(source)));
    assert!(!reach(&w, source, UnitHandle::from_u64(outside)));
    assert!(reach(&w, source, UnitHandle::from_u64(source)));
}

#[test]
fn reach_tries_the_direct_test_the_link_then_the_connection_with_the_target() {
    let [from, to] = [0x10, 0x20].map(crate::ids::AreaHandle::fixture);
    let mut w = World { direct_reach: true, ..Default::default() };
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
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    w.tile(UNIT, unit.0, unit.1).tile(TARGET, target.0, target.1).set(Field::TileSize, TARGET, size);
    w.real(Field::Range, UNIT, range);
    w.blocked = blocked.to_vec();
    let r = on_tile_bordering(&mut w, UNIT, TARGET, sim_world);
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
    w.real(Field::LineOfSight, UNIT, 6.2).set(Field::MapSize, (), 25);
    w
}

#[test]
fn attack_destination_defers_only_an_on_map_flight() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mDomains = 1;
    world.unit_classes_mut().insert(id, class);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.unit.mUnitClass = Some(id);
    actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let (_, unit) = world.units_mut().insert(actor, false);
    let mut other = Box::new(crate::world::Unit::new(true));
    other.rts.mTileX = W_OFF_MAP;
    other.rts.mTileY = 14;
    other.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let (key, target) = world.units_mut().insert(other, false);
    assert!(matches!(
        Destination::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target)),
        Destination::Unavailable
    ));
    world.units_mut().get_mut(key).unwrap().rts.mTileX = 9;
    assert!(matches!(
        Destination::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target)),
        Destination::Flight((9, 14))
    ));
    assert!(!high_shot(&world, UnitHandle::from_u64(unit)));
    let mut grounded = crate::world::UnitClass::new();
    grounded.fields.mMaxVelocity = 0.;
    let second = crate::ids::ClassId::new(2);
    world.unit_classes_mut().insert(second, grounded);
    world.units_mut().get_mut(key).unwrap().unit.mUnitClass = Some(second);
    assert!(matches!(
        Destination::read(&world, UnitHandle::from_u64(target), UnitHandle::from_u64(unit)),
        Destination::Ready(Approach::InRange)
    ));
}

#[test]
fn attack_approach_uses_the_live_special_range_and_nearest_footprint() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mTileSize = 3;
    class.fields.mUnitType = W_TYPE_ROMAN_LEGIONNAIRE;
    class.fields.mDomains = 2;
    class.fields.mMaxVelocity = 1.;
    class.fields.mHealRange = 5.;
    world.unit_classes_mut().insert(id, class);
    let make = |tile: i32, x: f32| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = tile;
        unit.rts.mTileY = tile;
        unit.physical_model.location.m[0][3] = x;
        unit
    };
    let mut unit = make(20, 5.);
    unit.complex.mIsSpecialAttack = true;
    let (key, source) = world.units_mut().insert(unit, false);
    let (_, target) = world.units_mut().insert(make(10, 0.), false);
    assert!(matches!(
        Approach::read(&world, UnitHandle::from_u64(source), UnitHandle::from_u64(target)),
        Approach::InRange
    ));
    world.units_mut().get_mut(key).unwrap().complex.mIsSpecialAttack = false;
    let Approach::Search(path, range) =
        Approach::read(&world, UnitHandle::from_u64(source), UnitHandle::from_u64(target))
    else {
        panic!("expected a path search")
    };
    assert_eq!(range, 2.);
    assert_eq!(path.from, (20, 20));
    assert_eq!(path.to, (12, 12));
    assert_eq!(path.limit, W_PATH_LIMIT);
}

#[test]
fn an_attack_off_the_map_or_on_another_continent_leaves_the_tile() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.tile(TARGET, -10000, 3);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (false, None));
    let mut w = reachable_world();
    w.separate = true;
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (false, None));
}

#[test]
fn a_unit_that_does_not_move_or_is_close_reaches_at_once() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.real(Field::ClassMaxVelocity, UNIT, 0.0);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (true, Some((0, 0))));
    let mut w = reachable_world();
    w.set(Field::Domains, UNIT, 1);
    assert!(attack_reachable(&mut w, UNIT, TARGET, sim_world).0);
    let mut w = reachable_world();
    w.real(Field::DistanceSquared, TARGET, 9.0);
    assert!(attack_reachable(&mut w, UNIT, TARGET, sim_world).0);
    // a range below the square root of 2 counts as 2
    let mut w = reachable_world();
    w.real(Field::Range, UNIT, 0.5).real(Field::DistanceSquared, TARGET, 2.0);
    assert!(attack_reachable(&mut w, UNIT, TARGET, sim_world).0);
    assert!(w.paths.is_empty());
}

#[test]
fn a_contained_unit_or_target_searches_no_path() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.set(Field::Container, TARGET, 1);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (false, Some((0, 0))));
    assert!(w.paths.is_empty());
}

#[test]
fn the_path_window_is_the_two_tiles_grown_by_twice_the_sight() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.first_tile = Some((18, 13));
    // the first tile (18, 13) is 5 from (20, 14): within the range squared 9
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (true, Some((18, 13))));
    let path = w.paths[0];
    // sight 6.2 > 9? no: the range squared 9 is the radius (ceil 9), margin 18; bounds top 10-18 -> 0, left 0,
    // bottom min(14 + 18, 24), right min(20 + 18, 24); the limit max(116, 18) * 2 capped at 35
    assert_eq!(
        path,
        AttackPath {
            map: 0,
            from: (10, 10),
            to: (20, 14),
            window: EePathWindow { top: 0, left: 0, bottom: 24, right: 24 },
            limit: 35
        }
    );
    // the first tile out of range
    w.first_tile = Some((10, 13));
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (false, Some((10, 13))));
    // no path: the tile stays (0, 0)
    w.first_tile = None;
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (false, Some((0, 0))));
}

#[test]
fn the_sight_sets_the_margin_when_beyond_the_range_and_a_big_target_its_nearest_tile() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.real(Field::Range, UNIT, 1.0).real(Field::LineOfSight, UNIT, 2.2);
    w.set(Field::TileSize, TARGET, 3);
    w.footprint = (19, 13);
    w.set(Field::MapSize, None::<UnitHandle>, 200);
    attack_reachable(&mut w, UNIT, TARGET, sim_world);
    let path = w.paths[0];
    // the range 1 counts 2; the sight 2.2 > 2: radius ceil(2.2) 3, margin 6; the limit 9*9+3*3 = 90 -> 35
    assert_eq!(
        path,
        AttackPath {
            map: 0,
            from: (10, 10),
            to: (19, 13),
            window: EePathWindow { top: 4, left: 4, bottom: 19, right: 25 },
            limit: 35
        }
    );
}

#[test]
fn a_legionnaires_special_attack_reaches_by_its_heal_range() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.set(Field::UnitType, UNIT, W_TYPE_ROMAN_LEGIONNAIRE).set(Field::SpecialAttack, UNIT, 1);
    w.real(Field::HealRange, UNIT, 11.0);
    assert_eq!(attack_reachable(&mut w, UNIT, TARGET, sim_world), (true, Some((0, 0))));
}

#[test]
fn the_short_limit_is_doubled() {
    let sim_world = &mut crate::World::new();
    let mut w = reachable_world();
    w.tile(TARGET, 12, 10).real(Field::Range, UNIT, 1.0).real(Field::LineOfSight, UNIT, 1.0);
    w.real(Field::DistanceSquared, TARGET, 4.0);
    attack_reachable(&mut w, UNIT, TARGET, sim_world);
    let path = w.paths[0];
    // margin 2 * ceil(2) = 4, the squared distance 4: limit 4 * 2 = 8
    assert_eq!(path.limit, 8);
}

// ---- Attacked

const PLAYER: Option<PlayerHandle> = PlayerHandle::from_raw(0x1);
const ENEMY: Option<PlayerHandle> = PlayerHandle::from_raw(0x2);
// ---- FireShot

const DROP: Option<UnitHandle> = UnitHandle::from_raw(0x500);
const BLOCKER: Option<UnitHandle> = UnitHandle::from_raw(0x600);

impl World {
    fn begin_shot(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<u32> {
        use crate::combat::query_views::QueryReads;
        let count = self.weapon_tag_count(sim_world, unit);
        if self.unit_type(unit) == W_TYPE_CP_MISSILE_BASE {
            return None;
        }
        if let Some(time) = ReloadSource::Expired.duration(self.reload_timer(unit), || self.reload_time(unit)) {
            self.log.push(Reload(time));
        }
        if self.fire_over_walls(unit) && self.firing_high(sim_world, unit) {
            if let Some(time) = ReloadSource::HighShot.duration(self.reload_timer(unit), || self.reload_time(unit)) {
                self.log.push(Reload(time));
            }
        }
        Some(count)
    }
}

fn fire_shot(h: &mut World, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let tags = h.begin_shot(unit, sim_world);
    super::fire_shot(h, unit, tags, sim_world);
}

impl ShotHost for World {
    fn apply_hit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        kind: HitKind,
        sim_world: &mut crate::World,
    ) -> HitResult {
        use crate::combat::query_views::QueryReads;
        if kind == HitKind::Obstacle {
            let other = self.unit_player(target, sim_world);
            let player = self.unit_player(unit, sim_world);
            let id = self.player_id(other);
            if other == player || !self.is_enemy(player, id) {
                return HitResult::Friendly;
            }
        }
        self.log.push(Hit(target));
        if kind == HitKind::CapitalSpecial {
            self.log.push(CanAttack);
            if !self.can_attack.contains(&unit) {
                return HitResult::Idle;
            }
        }
        HitResult::Complete
    }
    fn launch_stored(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(StoredMissile);
    }
    fn launch(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        point: [f32; 3],
        turret: bool,
        _sim_world: &mut crate::World,
    ) {
        assert_eq!(point, [1., 2., 3.]);
        self.log.push(if turret { Turret } else { Launch });
    }
    fn idle(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(Idle);
    }

    fn aim(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3], ShotPlan) {
        use crate::combat::query_views::QueryReads;
        self.log.push(Drop);
        (
            self.drop_target,
            [1., 2., 3.],
            ShotPlan {
                class: self.shot,
                turret: self.turret,
                check_line: self.range(unit) > 1. && !self.fire_over_walls(unit),
                unit_type: self.unit_type(unit),
                special: self.special_attack(sim_world, unit),
            },
        )
    }

    fn emit(
        &mut self,
        unit: Option<UnitHandle>,
        events: impl Iterator<Item = ShotEvent>,
        sim_world: &mut crate::World,
    ) {
        for event in events {
            self.show(unit, event, sim_world);
        }
    }
}

impl World {
    fn show(&mut self, unit: Option<UnitHandle>, effect: ShotEvent, sim_world: &mut crate::World) {
        use crate::combat::query_views::QueryReads;
        if matches!(&effect, ShotEvent::Trail { .. })
            && self.category(unit) == W_CATEGORY_LAND_CITIZEN
            && !self.high_tech_tools(sim_world, unit)
        {
            return;
        }
        if let (ShotEvent::Trail { .. }, Some(tag)) = (&effect, self.tag_during_trail) {
            assert!(self.acts.is_empty(), "trail must precede weapon tag advance");
            self.set(Field::WeaponTag, unit, tag);
        }
        if matches!(&effect, ShotEvent::Special { .. }) {
            let last = self.weapon_tag_count(sim_world, unit).wrapping_sub(1);
            if self.weapon_tag(sim_world, unit) != last {
                self.set_weapon_tag(unit, last);
            }
        }
        let output = match effect {
            ShotEvent::Finish(end) => return self.finish_shot(unit, end, sim_world),
            ShotEvent::Impact(Obstruction::Unit(unit)) if self.sparks == Some(unit) => Sparks(unit),
            ShotEvent::Impact(Obstruction::Unit(_)) => return,
            ShotEvent::Impact(Obstruction::Terrain(tile)) => Terrain(tile),
            ShotEvent::Special { target } => {
                assert_eq!(target, self.drop_target);
                Special
            }
            ShotEvent::Muzzle => Flash,
            ShotEvent::Trail { target, point } => {
                assert_eq!(point, [1., 2., 3.]);
                if target.is_none() {
                    At
                } else {
                    Between
                }
            }
        };
        self.log.push(output);
    }

    fn finish_shot(&mut self, unit: Option<UnitHandle>, end: Option<ShotEnd>, sim_world: &mut crate::World) {
        self.finished.push(end.is_some());
        let Some(end) = end else { return };
        use crate::combat::query_views::QueryReads;
        let changes = end.changes(
            capital(self.unit_type(unit)),
            self.special_attack(sim_world, unit),
            self.ammunition,
            self.weapon_tag(sim_world, unit),
        );
        if let Some(left) = changes.ammunition {
            self.log.push(Ammo(left));
            if left == 0 {
                self.log.push(EndFlight);
            }
        }
        if changes.end_special {
            self.log.push(EndSpecial);
        }
        if let Some(tag) = changes.tag {
            self.set_weapon_tag(unit, tag);
        }
    }
}

#[test]
fn shot_preparation_resolves_the_post_animation_class_and_defers_random_draws() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    world.reload_range = Some((0.9, 1.1));
    let seed = world.gameplay_seed();
    let id = crate::ids::ClassId::new(1);
    let class = world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
    let mut shooter = Box::new(crate::world::Unit::new(true));
    shooter.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    shooter.physical_model.frame = 4;
    let (key, _) = world.units_mut().insert(shooter, false);
    let animation = |world: &mut crate::World, sound| {
        ShotTrigger::Animation { sound, reload: 20 }.prepare(&mut UnitStep::retained(world, key))
    };
    assert!(matches!(animation(&mut world, 4), (4, ShotStart::MissingClass)));
    let (frame, ShotStart::Reload(draw)) = animation(&mut world, 3) else { panic!("expected a deferred reload") };
    assert_eq!(frame, 4);
    let _ = draw.sampled(0.5);
    world.units_mut().get_mut(key).unwrap().unit.mUnitClass = Some(id);
    let (frame, ShotStart::Fire { class: current, tags, draw }) = animation(&mut world, 4) else {
        panic!("expected an ordinary shot");
    };
    assert_eq!((frame, current, tags), (4, Some(class), 0));
    assert!(draw.is_some());
    assert_eq!(world.gameplay_seed(), seed);
    world.unit_classes_mut().get_mut(id).unwrap().fields.mUnitType = W_TYPE_CP_MISSILE_BASE;
    let (_, ShotStart::Stored { class: current }) =
        (ShotTrigger::Direct { class: Some(class) }).prepare(&mut UnitStep::retained(&mut world, key))
    else {
        panic!("expected a stored missile");
    };
    assert_eq!(current, Some(class));
}

#[test]
fn high_shot_rechecks_mode_after_the_draw_and_uses_the_committed_timer() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use std::sync::{Arc, Mutex};
    let mut world = crate::World::new();
    world.reload_range = Some((1., 1.));
    let id = crate::ids::ClassId::new(1);
    let class = world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mCanFireOverWalls = true;
    stats.fields.mReloadTime = 1001;
    let mut shooter = Box::new(crate::world::Unit::new(true));
    shooter.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    shooter.unit.mUnitClass = Some(id);
    shooter.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    let (key, unit) = world.units_mut().insert(shooter, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    world.restore_gameplay_seed(1);
    world.observe_draws(move |_, w| {
        w.ignore_draws();
        let shooter = w.units_mut().get_mut(key).unwrap();
        assert_eq!(shooter.complex.mReloadTimer, 0);
        shooter.complex.mIsFiringHigh = true;
    });
    let session = Arc::new(TestOwner(Mutex::new(world)));
    let owner: &dyn GameWorld = session.as_ref();
    let shot = || {
        owner.update(|sim_world| {
            ShotTrigger::Direct { class: Some(class) }.timing(owner, UnitHandle::from_u64(unit), sim_world)
        })
    };
    assert_eq!(shot(), (0, Some(ShotLaunch { class: Some(class), tags: Some(0) })));
    let seed = || owner.inspect(|w| w.gameplay_seed());
    assert_eq!(seed(), 1_210_316_419);
    let timer = || owner.inspect(|w| w.units().get(key).unwrap().complex.mReloadTimer);
    assert_eq!(timer(), 1502);
    // A running timer skips the ordinary draw but still receives the high-shot multiplier.
    let _ = shot();
    assert_eq!(timer(), 2253);
    let before = seed();
    owner.update(|w| w.units_mut().get_mut(key).unwrap().complex.mIsFiringHigh = false);
    let _ = shot();
    assert_eq!(timer(), 2253);
    assert_eq!(seed(), before);

    // A new arena can reuse the exact key sampled by the shooter. Its
    // timer and launch must be independent of the retired stream.
    owner.update(|w| {
        w.units_mut().get_mut(key).unwrap().complex.mReloadTimer = 0;
        w.observe_draws(move |_, w| {
            *w = crate::World::new();
            let mut replacement = Box::new(crate::world::Unit::new(true));
            replacement.complex.mReloadTimer = 47;
            let (next, _) = w.units_mut().insert(replacement, false);
            assert_eq!(next, key);
        });
    });
    assert_eq!(shot(), (0, None));
    assert_eq!(timer(), 47);
}

#[test]
fn shot_rotation_uses_the_installed_animation_even_with_no_renderer_tags() {
    use crate::geom::{
        graphic::GraphicGeometry,
        graphic_store::{GraphicAllocation, GraphicTable},
        model_info::{self, ModelInfo},
    };
    use crate::world::{unit_class_fields::GraphicObjectHandle, UnitClassUpgrade};
    let mut world = crate::World::new();
    let (mut source, shared) = model_info::tests::sample();
    source.tag_point_names[0] = b"weapon_mount".to_vec();
    // Root and child each supply one point. The alternate animation has none.
    let mut geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&source, &shared));
    geometry.weapon_counts[3] = None;
    let mut row = GraphicAllocation {
        record: Default::default(),
        names: Box::new(std::array::from_fn(|_| Box::default())),
        parts: Default::default(),
    };
    row.record.fields.mMediaIndex = 1;
    let mut table = GraphicTable::default();
    let handle = table.push_with_geometry(row, &world.shared.collision, geometry);
    drop(world.shared.graphics.replace(table, |_| {}));
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut stats = UnitClassUpgrade::new(Some(class));
    stats.links.mModel = GraphicObjectHandle::from_raw(handle);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(class);
    unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.complex.mAnimation = 1;
    let (id, unit) = world.units_mut().insert(unit, false);
    assert_eq!(world.shared.graphics.part(handle as u64, 1, crate::geom::graphic::Tags::Count).tag_count, Some(2));
    let (tags, index) = weapon_tags(&world, UnitHandle::from_u64(unit));
    assert_eq!((tags, index), (2, 0));
    let end = ShotEnd { tags, uses_ammunition: false };
    end.commit(&mut world, id);
    assert_eq!(weapon_tags(&world, UnitHandle::from_u64(unit)), (2, 1));
    world.units_mut().get_mut(id).unwrap().complex.mAnimation = 3;
    assert_eq!(weapon_tags(&world, UnitHandle::from_u64(unit)), (0, 1));
    assert_eq!(world.shared.graphics.weapon_count(handle as u64, 3), None);
}

#[test]
fn filtered_impacts_run_through_to_the_next_output_and_trails_precede_ammo() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let class_handle = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(class);
    unit.complex.mAmmunition = 4;
    let (key, _) = world.units_mut().insert(unit, false);
    let mut events = [
        ShotEvent::Impact(Obstruction::Unit(UnitHandle::fixture(99))), // no such unit
        ShotEvent::Muzzle,
        ShotEvent::Trail { target: None, point: [1., 2., 3.] },
        ShotEvent::Finish(Some(ShotEnd { tags: 4, uses_ammunition: true })),
    ]
    .into_iter();
    for tag in [1, 2] {
        assert!(!ShotEvent::advance(&mut UnitStep::retained(&mut world, key), Some(class_handle), &mut events));
        assert_eq!(world.take_outputs().unwrap().len(), 1);
        let unit = world.units_mut().get_mut(key).unwrap();
        assert_eq!(unit.complex.mAmmunition, 4);
        unit.complex.mWeaponTagPoint = tag;
    }
    assert!(ShotEvent::advance(&mut UnitStep::retained(&mut world, key), Some(class_handle), &mut events));
    let unit = &world.units().get(key).unwrap().complex;
    assert_eq!((unit.mAmmunition, unit.mWeaponTagPoint), (3, 3));
}

#[test]
fn after_effects_the_last_round_ends_flight_and_skips_the_special_tag() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut ship = crate::world::UnitClass::new();
    ship.fields.mUnitType = W_TYPE_SP15_CAPITAL_SHIP;
    world.unit_classes_mut().insert(class, ship);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(class);
    unit.complex.mWeaponTagPoint = 1;
    unit.complex.mFlightTime = 200;
    unit.complex.mIsSpecialAttack = true;
    unit.complex.mAmmunition = 1;
    let (key, _) = world.units_mut().insert(unit, false);
    let end = ShotEnd { tags: 3, uses_ammunition: true };
    end.commit(&mut world, key);
    let u = &world.units().get(key).unwrap().complex;
    assert_eq!((u.mAmmunition, u.mFlightTime, u.mWeaponTagPoint), (0, 0, 0));
    assert!(!u.mIsSpecialAttack);
    world.units_mut().remove(key);
    let mut replacement = Box::new(crate::world::Unit::new(true));
    replacement.complex.mAmmunition = 4;
    let (new_key, _) = world.units_mut().insert(replacement, false);
    end.commit(&mut world, key);
    assert_eq!(world.units().get(new_key).unwrap().complex.mAmmunition, 4);
}

fn shot_world(shot: ShotClass) -> World {
    let mut w = World { shot, drop_target: DROP, ..Default::default() };
    w.set(Field::TagCount, UNIT, 3).set(Field::ReloadTimer, UNIT, 100);
    w.real(Field::Range, UNIT, 6.0);
    w
}

#[test]
fn a_missile_base_only_launches_its_missile() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass::default());
    w.set(Field::UnitType, UNIT, W_TYPE_CP_MISSILE_BASE);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![StoredMissile]);
    assert_eq!(w.finished, [false]);
    assert!(w.acts.is_empty());
}

#[test]
fn the_reload_timer_is_drawn_when_run_out_and_half_again_when_firing_high_over_walls() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass::default());
    w.set(Field::ReloadTimer, UNIT, 0).set(Field::ReloadTime, UNIT, 2500);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log[0], Reload(2500));
    let mut w = shot_world(ShotClass::default());
    w.set(Field::FireOverWalls, UNIT, 1).set(Field::FiringHigh, UNIT, 1).set(Field::ReloadTimer, UNIT, 1001);
    fire_shot(&mut w, UNIT, sim_world);
    // lrintf(1001 * 1.5) = 1502 (1501.5 to even)
    assert_eq!(w.log[0], Reload(1502));
    // over walls the line is not tested
    assert!(!w.log.contains(&Line));
}

#[test]
fn a_direct_shot_hits_the_target_or_its_blocker() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass::default());
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Line, Hit(w.drop_target)]);
    assert_eq!(w.finished, [true]);
    // the weapon tag point moves on (0 + 1) % 3
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 1)]);

    // an enemy blocker takes the hit
    let mut w = shot_world(ShotClass::default());
    w.obstruction = Some(Obstruction::Unit(BLOCKER.unwrap()));
    w.players.insert(UNIT, PLAYER);
    w.players.insert(BLOCKER, ENEMY);
    w.set(Field::PlayerId, ENEMY, 3);
    w.reads.insert((Field::Enemy, PLAYER.number()), 1);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log.last(), Some(&Hit(BLOCKER)));

    // an allied blocker only sparks (when its class has sparks)
    w.reads.insert((Field::Enemy, PLAYER.number()), 0);
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert!(w.log == [Drop, Line]);
    w.sparks = BLOCKER;
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log.last(), Some(&Sparks(BLOCKER.unwrap())));

    // open ground blocks: the sparks on its tile
    let mut w = shot_world(ShotClass::default());
    w.obstruction = Some(Obstruction::Terrain([7, 9]));
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log.last(), Some(&Terrain([7, 9])));

    // a melee unit (range 1) or no target: no line test
    let mut w = shot_world(ShotClass::default());
    w.real(Field::Range, UNIT, 1.0);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Hit(w.drop_target)]);
}

#[test]
fn a_projectile_class_launches_from_the_model_or_its_turrets() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass { projectile: true, ..Default::default() });
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Launch]);
    w.turret = true;
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Turret]);
    // a legionnaire without its special attack hits directly
    w.set(Field::UnitType, UNIT, W_TYPE_ROMAN_LEGIONNAIRE);
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Hit(w.drop_target)]);
    // with it, it throws (and plays no shot effect)
    w.set(Field::SpecialAttack, UNIT, 1);
    w.shot.shot_effect = true;
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Launch]);
}

#[test]
fn a_capital_ships_special_attack_fires_from_its_last_tag_point_once() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass { projectile: true, ..Default::default() });
    w.set(Field::UnitType, UNIT, W_TYPE_SP15_CAPITAL_SHIP).set(Field::SpecialAttack, UNIT, 1);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Special, Hit(w.drop_target), CanAttack, Idle, EndSpecial,]);
    // the last tag point (2) set; the mock keeps the read at 0, so the next is (0 + 1) % 3 = 1
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 2), Effect::WeaponTag(UNIT, 1)]);
    // a capital ship skips its last (special) tag point in the turn
    let mut w = shot_world(ShotClass { projectile: true, ..Default::default() });
    w.set(Field::UnitType, UNIT, W_TYPE_CAPITAL_SHIP_YAMATO).set(Field::WeaponTag, UNIT, 1);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Hit(w.drop_target)]);
    assert_eq!(w.acts, vec![Effect::WeaponTag(UNIT, 0)]);
}

#[test]
fn the_effects_follow_the_tag_points_and_a_low_tech_citizen_plays_no_shot() {
    let sim_world = &mut crate::World::new();
    let all = ShotClass { muzzle_flash: true, shot_effect: true, ..Default::default() };
    let mut w = shot_world(all);
    w.real(Field::Range, UNIT, 1.0);
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(&w.log[2..], &[Flash, Between]);
    w.drop_target = None;
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(&w.log[2..], &[Flash, At]);
    w.set(Field::Category, UNIT, W_CATEGORY_LAND_CITIZEN);
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(&w.log[2..], &[Flash]);
    w.set(Field::HighTechTools, UNIT, 1);
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(&w.log[2..], &[Flash, At]);
    // no tag points: no effect and the weapon tag point stays 0
    w.set(Field::TagCount, UNIT, 0);
    w.log.clear();
    w.acts.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log, vec![Drop, Hit(w.drop_target)]);
    assert!(w.acts.is_empty());
}

#[test]
fn trail_delivery_precedes_ammunition_and_tag_advance() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass { ammunition: true, shot_effect: true, ..Default::default() });
    w.ammunition = 2;
    // Reentry can replace the tag. Finish the shot using the new live tag.
    w.tag_during_trail = Some(1);
    fire_shot(&mut w, UNIT, sim_world);
    assert!(w.log.ends_with(&[Between, Ammo(1)]));
    assert_eq!(w.acts, [Effect::WeaponTag(UNIT, 2)]);
}

#[test]
fn the_ammunition_runs_down_and_the_last_round_ends_the_flight() {
    let sim_world = &mut crate::World::new();
    let mut w = shot_world(ShotClass { ammunition: true, ..Default::default() });
    w.ammunition = 4;
    fire_shot(&mut w, UNIT, sim_world);
    assert_eq!(w.log.last(), Some(&Ammo(3)));
    w.ammunition = 1;
    w.log.clear();
    fire_shot(&mut w, UNIT, sim_world);
    assert!(w.log.ends_with(&[Ammo(0), EndFlight]));
}

#[test]
fn stored_queries_distinguish_an_unset_tile_from_zero() {
    let sim_world = &mut crate::World::new();
    // Exercise the complete callback table with a world owned by this invocation.
    use crate::combat::cg_query::QueryContext;
    use std::cell::RefCell;
    fn fixture(ctx: Option<&RefCell<QueryContext>>) -> std::cell::RefMut<'_, World> {
        std::cell::RefMut::map(ctx.unwrap().borrow_mut(), |ctx| ctx.fixture.as_deref_mut().unwrap())
    }
    fn location(_: Option<&RefCell<QueryContext>>, _: Option<UnitHandle>) -> [f32; 16] {
        [0.0; 16]
    }
    fn footprint(_: Option<&RefCell<QueryContext>>, _: Option<UnitHandle>) -> [i32; 2] {
        [0, 0]
    }
    let ctx = RefCell::new(QueryContext { fixture: Some(Box::new(reachable_world())), ..Default::default() });
    let owner = crate::world::game_hooks::TestOwner::default();
    let host = EeCombatWorldHost {
        query: EeCombatQueryHost { owner: Some(&owner), ctx: Some(&ctx), location, footprint_tile: footprint },
        class: None,
    };
    let mut host = host;
    let h = &mut Stored::new(&mut host);
    assert_eq!(attack_reachable(h, UNIT, TARGET, sim_world), (false, Some((0, 0))));
    *fixture(Some(&ctx)) =
        World { reads: reachable_world().tile(TARGET, -10000, 0).reads.clone(), ..Default::default() };
    assert_eq!(attack_reachable(h, UNIT, TARGET, sim_world), (false, None));
}

#[test]
fn combat_uses_the_supplied_map_and_keeps_each_scan_order() {
    let sim_world = &mut crate::World::new();
    use crate::combat::query_views::QueryReads;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mTileX = 3;
    unit.rts.mTileY = 1;
    let (_, handle) = world.units_mut().insert(unit, false);
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 4;
    map.rts.mU19561C = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(3, 1, Some(index));
    let tile = map.tile_mut(3, 1).unwrap();
    tile.add_unit_raw(12);
    tile.add_unit_raw(13);
    map.init_unit_regions(2, 2);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(1, 0, UnitHandle::from_raw(12));
    regions.add(1, 0, UnitHandle::from_raw(13));
    world.install_map(map);

    let mut fallback = World::default();
    let mut stored = Stored::with_world(&mut fallback, &world);
    assert_eq!(stored.map_size(), 4);
    assert_eq!(
        crate::combat::reads::impact_region(&world, UnitHandle::from_u64(handle)),
        Some([12, 13].map(UnitHandle::from_raw).to_vec())
    );
    assert_eq!(crate::combat::damage::tile_occupants(&world, 3, 1), [13, 12].map(UnitHandle::fixture));
    assert!(crate::combat::damage::tile_occupants(&world, -1, 1).is_empty());
    // Disabled capture must not attempt to resolve fixture handles as live victims.
    stored.capture_area(
        UnitHandle::from_u64(handle),
        None,
        &[12, 13].map(UnitHandle::fixture),
        [3, 1],
        1.,
        false,
        sim_world,
    );
}

#[test]
fn a_failed_search_resets_the_tile_even_when_the_destination_was_the_origin() {
    let Approach::Search(path, range) = Approach::search((4, 5), (0, 0), 4., 1., 0, 16) else {
        panic!("expected search")
    };
    let (mut x, mut y) = (-2, 4);
    let unavailable = AttackRoute { target: TARGET, reachable: false, tile: None };
    assert_eq!(unavailable.write_tile(&mut x, &mut y), [(-2i32) as u32, 4, 0]);
    assert_eq!((x, y), (-2, 4));
    let failed = AttackRoute::from_search(TARGET, path, range, None);
    assert!(!failed.reachable);
    assert_eq!(failed.write_tile(&mut x, &mut y), [0; 3]);
    assert_eq!((x, y), (0, 0));
    let reached = AttackRoute::from_search(TARGET, path, range, Some((2, 0)));
    assert!(reached.reachable);
    assert_eq!(reached.write_tile(&mut x, &mut y), [2, 0, 0]);
}
