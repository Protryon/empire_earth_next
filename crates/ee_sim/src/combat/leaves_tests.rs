use super::*;
use crate::combat::captured::CaptureBytes;
use crate::combat::query_views::{Field, FixtureReads, ReadKey};
use crate::combat::reads::Link;
use crate::combat::reads::QueryHost;
use crate::combat::world::Obstruction;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Capture,
    OtherContinent,
    Line,
    Wall,
    Retarget(Option<UnitHandle>),
    Ring(i32),
    Model,
    Height,
    Goal,
}
use Event::*;
fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}
#[derive(Default)]
struct World {
    reads: HashMap<(Field, u64), u32>,
    links: HashMap<(Link, Option<UnitHandle>), Option<UnitHandle>>,
    players: HashMap<Option<UnitHandle>, Option<PlayerHandle>>,
    other_continent: bool,
    blocked: bool,
    wall: bool,
    ring: bool,
    model: Option<[f32; 3]>,
    height: Option<f32>,
    goal: [f32; 3],
    locations: HashMap<Option<UnitHandle>, [f32; 3]>,
    log: Vec<Event>,
    captures: Vec<(u32, Vec<u8>)>,
}

impl World {
    fn set(&mut self, code: Field, object: impl ReadKey, value: u32) -> &mut Self {
        self.reads.insert((code, object.number()), value);
        self
    }
    fn real(&mut self, code: Field, object: impl ReadKey, value: f32) -> &mut Self {
        self.set(code, object, value.to_bits())
    }
}

impl FixtureReads for World {
    fn sample(&mut self, code: Field, object: u64, _arg: i32) -> u32 {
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
    fn set_weapon_tag(&mut self, _object: Option<UnitHandle>, _tag: u32) {}
    fn ignore_target(&mut self, _object: Option<UnitHandle>) {}
    fn location(&mut self, object: Option<UnitHandle>) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        let p = self.locations.get(&object).copied().unwrap_or_default();
        t.m[0][3] = p[0];
        t.m[1][3] = p[1];
        t.m[2][3] = p[2];
        t
    }
    fn footprint_tile(&mut self, _object: Option<UnitHandle>) -> (i32, i32) {
        (0, 0)
    }
}

impl WorldHost for World {
    fn wall_spot(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        _: &mut Ge3DPoint,
        _sim_world: &crate::World,
    ) -> bool {
        self.log.push(Wall);
        self.wall
    }
    fn retarget_nearby(&mut self, _: Option<UnitHandle>, target: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(Retarget(target))
    }
    fn firing_ring(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, range: i32, _: &mut Ge3DPoint) -> bool {
        self.log.push(Ring(range));
        self.ring
    }
    fn goal_location(&mut self, _: Option<crate::ids::GoalId>, _sim_world: &mut crate::World) -> Ge3DPoint {
        self.log.push(Goal);
        point(self.goal)
    }
    fn other_continent(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        self.log.push(OtherContinent);
        self.other_continent
    }
    fn obstruction(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<Obstruction> {
        self.log.push(Line);
        self.blocked.then_some(Obstruction::Unit(TARGET.unwrap()))
    }
    fn capture_bytes(&mut self, tag: u32, input: &dyn CaptureBytes, output: &dyn CaptureBytes) {
        self.log.push(Capture);
        let mut bytes = Vec::new();
        input.write_capture_bytes(&mut bytes);
        output.write_capture_bytes(&mut bytes);
        self.captures.push((tag, bytes));
    }
}

const UNIT: Option<UnitHandle> = UnitHandle::from_raw(0x10);
const TARGET: Option<UnitHandle> = UnitHandle::from_raw(0x20);

fn ranged() -> World {
    let mut w = World::default();
    w.real(Field::Range, UNIT, 5.0).real(Field::HitDistanceSquared, TARGET, 16.0);
    w
}

#[test]
fn reach_and_firing_position_use_their_own_radii_and_liveness_checks() {
    let mut world = crate::World::new();
    let source_id = crate::ids::ClassId::new(1);
    let target_id = crate::ids::ClassId::new(2);
    let mut source = crate::world::UnitClass::new();
    source.fields.mUnitType = TYPE_ROMAN_LEGIONNAIRE;
    source.fields.mIsMelee = true;
    source.fields.mHealRange = 5.;
    source.fields.mInnerCollisionSphere = 2.;
    source.fields.mShootsHigh = true;
    source.links.mProjectileClass = Some(target_id);
    world.unit_classes_mut().insert(source_id, source);
    let mut target = crate::world::UnitClass::new();
    target.fields.mCategory = EEUnitCategory::kUnitCategoryProjectile;
    target.fields.mIsWall = true;
    target.fields.mIsLandBuildingClass = true;
    target.fields.mInnerCollisionSphere = 8.;
    world.unit_classes_mut().insert(target_id, target);
    let make = |id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(id);
        unit.unit.mHitPoints = 10;
        unit
    };
    let mut actor = make(source_id);
    actor.complex.mIsSpecialAttack = true;
    actor.complex.mCollisionRadius = 3.;
    let (actor_key, unit) = world.units_mut().insert(actor, false);
    let (key, target) = world.units_mut().insert(make(target_id), false);
    assert_eq!(
        ReachKind::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::Check),
        ReachKind::Ballistic { radius: 3., reach: 5. }
    );
    let firing = ReachKind::Ballistic { radius: 2., reach: 5. };
    assert_eq!(
        ReachKind::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::FiringPosition),
        firing
    );
    assert!(through_walls(&world, UnitHandle::from_u64(unit)));
    let input = range_input(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target));
    assert_eq!((input.building, input.inner_sphere), (1, 8.));
    let contact =
        contact_input(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), 3., input.inner_sphere);
    assert_eq!((contact.radius, contact.other_radius), (2., 1.));
    world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0;
    assert_eq!(
        ReachKind::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::Check),
        ReachKind::Unavailable
    );
    assert_eq!(
        ReachKind::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::FiringPosition),
        firing
    );
    let ReachSample::Ballistic { radius, reach, positions } =
        ReachSample::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::FiringPosition)
    else {
        panic!("expected ballistic")
    };
    assert_eq!((radius, reach), (2., 5.));
    assert!(matches!(positions.1, HitAim::Melee(_)));
    world.class_mut(source_id).unwrap().links.mProjectileClass = None;
    let ReachSample::Direct(direct) =
        ReachSample::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::FiringPosition)
    else {
        panic!("expected direct")
    };
    assert_eq!(direct.input.inner_sphere, 8.);
    assert!(matches!(direct.positions.1, HitAim::Melee(_)));
    world.units_mut().get_mut(actor_key).unwrap().complex.mIsSpecialAttack = false;
    let ReachSample::Contact(input, positions) =
        ReachSample::read(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), ReachUse::FiringPosition)
    else {
        panic!("expected contact")
    };
    assert_eq!(input.other_radius, 1.);
    assert!(matches!(positions.1, HitAim::Melee(_)));
}

#[test]
fn in_range_to_hit_tests_range_continent_and_line_in_order() {
    let sim_world = &mut crate::World::new();
    // in range, same continent, a clear line: true; CBRH recorded before the continent test
    let mut w = ranged();
    assert!(in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    assert_eq!(w.log, [Capture, OtherContinent, Line]);
    assert_eq!(w.captures[0].0, u32::from_le_bytes(*b"CBRH"));
    assert_eq!(w.captures[0].1.len(), <EeCombatRangeIn as crate::combat::capture::Plain>::WIRE_SIZE + 4);
    assert_eq!(&w.captures[0].1[24..], &1i32.to_le_bytes());
    // out of range: nothing after the capture
    let mut w = ranged();
    w.real(Field::HitDistanceSquared, TARGET, 26.0);
    assert!(!in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    assert_eq!(w.log, [Capture]);
    // a land building's half inner sphere comes off the distance
    w.set(Field::LandBuilding, TARGET, 1).real(Field::InnerSphere, TARGET, 4.0);
    assert!(in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    // a crusader's heal range
    let mut w = ranged();
    w.set(Field::Crusader, UNIT, 1).real(Field::HealRange, UNIT, 3.0);
    assert!(!in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    // another continent; a blocked line; shooting high skips the line
    let mut w = ranged();
    w.other_continent = true;
    assert!(!in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    assert_eq!(w.log, [Capture, OtherContinent]);
    let mut w = ranged();
    w.blocked = true;
    assert!(!in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    w.set(Field::ShootsHigh, UNIT, 1);
    assert!(in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
    let mut w = ranged();
    w.blocked = true;
    w.set(Field::FireOverWalls, UNIT, 1);
    assert!(in_range_to_hit(&mut w, UNIT, TARGET, sim_world));
}

#[test]
fn contact_range_reads_the_hit_distance_only_when_negative_and_walls_count_as_one() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    w.real(Field::InnerSphere, UNIT, 1.0).real(Field::InnerSphere, TARGET, 3.0);
    // reach (1.42 * 0.05 + 1 + 3) * 1.42 = 5.781; d * 4 < reach^2 (33.42): d 8.3 in, 8.4 out
    assert!(in_contact_range(&mut w, UNIT, TARGET, 8.3, sim_world));
    assert!(!in_contact_range(&mut w, UNIT, TARGET, 8.4, sim_world));
    // a wall: (0.071 + 2) * 1.42 = 2.941; 2.941^2 / 4 = 2.162
    w.set(Field::Wall, TARGET, 1);
    assert!(in_contact_range(&mut w, UNIT, TARGET, 2.1, sim_world));
    assert!(!in_contact_range(&mut w, UNIT, TARGET, 2.2, sim_world));
    // negative: the hit distance
    w.real(Field::HitDistanceSquared, TARGET, 2.0);
    assert!(in_contact_range(&mut w, UNIT, TARGET, -1.0, sim_world));
    assert!(w.captures.iter().all(|c| c.0 == u32::from_le_bytes(*b"CBRC")));
    let last = &w.captures.last().unwrap().1;
    assert_eq!(&last[..4], &2.0f32.to_le_bytes());
    assert_eq!(&last[12..16], &CONTACT_MARGIN.to_le_bytes());
}

fn moving(speed: f32, next: [f32; 3], second: bool) -> (crate::World, Option<UnitHandle>, Option<UnitHandle>) {
    let mut w = crate::World::new();
    let mut insert = |speed, x| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.physical_model.location = GeTransformation::IDENTITY;
        unit.physical_model.location.m[0][3] = x;
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = speed;
        unit.unit.mStats = Some(w.register_upgrade(stats));
        w.units_mut().insert(unit, false).1
    };
    let attacker = insert(2., 0.);
    let target = insert(speed, 10.);
    let path = w.units_mut().get_by_handle_mut(target).unwrap().waypoints.insert(Box::default());
    path.add(next, [10., 0., 0.]);
    if second {
        path.add([10., 8., 0.], next);
    }
    (w, UnitHandle::from_u64(attacker), UnitHandle::from_u64(target))
}

fn install_lead_tile(w: &mut crate::World, y: usize) {
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 16;
    map.reserve_tiles(1);
    map.reset_grid(16 * 16);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(10, y, Some(index));
    w.install_map(map);
}

#[test]
fn lead_position_intercepts_a_moving_target_only_on_the_issuing_map() {
    let (mut w, attacker, target) = moving(1., [10., 5., 0.], true);
    let mut out = Ge3DPoint::default();
    lead_position(&w, attacker, target, &mut out);
    assert_eq!(out, Ge3DPoint::new(10., 0., 0.));
    let (first, _) = um_quadratic(3.0, 0.0, -100.0).unwrap();
    install_lead_tile(&mut w, first as usize);
    lead_position(&w, attacker, target, &mut out);
    assert_eq!(out, Ge3DPoint::new(10., first, 0.));
}

#[test]
fn lead_position_falls_back_for_one_waypoint_or_no_forward_root() {
    let (first, _) = um_quadratic(3.0, 0.0, -100.0).unwrap();
    for (mut w, attacker, target) in [moving(1., [10., 5., 0.], false), moving(2., [20., 0., 0.], true)] {
        install_lead_tile(&mut w, first as usize);
        let mut out = Ge3DPoint::new(10., first, 0.);
        lead_position(&w, attacker, target, &mut out);
        assert_eq!(out, Ge3DPoint::new(10., 0., 0.));
    }
}

fn class(category: EEUnitCategory, unit_type: u32) -> EeCombatTargetableIn {
    EeCombatTargetableIn { category, unit_type, anti_air_damage: 1.0, can_be_attacked: 1, ..Default::default() }
}

#[test]
fn targetable_excludes_shots_storms_and_markers() {
    assert!(targetable(&class(EEUnitCategory::kUnitCategoryResource, 0x10)));
    for category in [
        EEUnitCategory::kUnitCategoryProjectile,
        EEUnitCategory::kUnitCategoryBomb,
        EEUnitCategory::kUnitCategoryMissile,
        EEUnitCategory::kUnitCategoryTorpedo,
    ] {
        assert!(!targetable(&class(category, 0x10)));
    }
    for t in [0xb6, 0x104, 0x148, 0x16e, 0x1dc, 0x1dd, 0x294] {
        assert!(!targetable(&class(EEUnitCategory::kUnitCategoryResource, t)));
    }
    for t in [0x1db, 0x1de, 0x293, 0x295] {
        assert!(targetable(&class(EEUnitCategory::kUnitCategoryResource, t)));
    }
    // an attacker without anti-air ammunition: the shot categories still out
    let mut i = class(EEUnitCategory::kUnitCategoryProjectile, 0x10);
    i.attacker = 1;
    i.ammo_type = 3;
    assert!(!targetable(&i));
    // anti-air ammunition: a flare class never; else by the damage table (a row past any table: factor 0)
    i.ammo_type = AMMO_ANTI_AIR;
    i.can_be_attacked = 0;
    assert!(!targetable(&i));
    i.can_be_attacked = 1;
    assert!(targetable(&i));
    i.anti_air_damage = 0.0;
    assert!(!targetable(&i));
    i.anti_air_damage = f32::NAN;
    assert!(targetable(&i), "the original rejection test is <= 0");
}

#[test]
fn can_target_class_keeps_balloons_for_buildings_and_computers() {
    let mut i = class(EEUnitCategory::kUnitCategoryResource, TYPE_BALLOON_HOT_AIR);
    assert!(can_target_class(&i));
    i.attacker = 1;
    assert!(!can_target_class(&i));
    i.computer = 1;
    assert!(can_target_class(&i));
    i.computer = 0;
    i.land_building = 1;
    i.unit_type = TYPE_BALLOON_OBSERVATION;
    assert!(can_target_class(&i));
    i.land_building = 0;
    assert!(!can_target_class(&i));
    i.unit_type = 0x10;
    assert!(can_target_class(&i));
    assert!(!can_target_class(&class(EEUnitCategory::kUnitCategoryProjectile, 0x10)));
}

#[test]
fn firing_position_stays_put_when_in_reach() {
    let sim_world = &mut crate::World::new();
    // a ranged unit in range: its own location; nothing past the range test's operations
    let mut w = ranged();
    w.locations.insert(UNIT, [1.0, 2.0, 3.0]);
    let mut out = Ge3DPoint { x: 9.0, y: 9.0, z: 9.0 };
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert_eq!(out, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    assert_eq!(w.log, [Capture, OtherContinent, Line]);
    // a launcher of projectiles: the ballistic reach (inner sphere + range)^2 and the ballistic test
    let mut w = World::default();
    w.locations.insert(UNIT, [1.0, 2.0, 3.0]);
    w.set(Field::ProjectileCategory, UNIT, 9).real(Field::Range, UNIT, 4.0);
    w.real(Field::InnerSphere, UNIT, 1.0).real(Field::HitDistanceSquared, TARGET, 25.0);
    w.set(Field::BallisticHit, TARGET, 1);
    let mut out = Ge3DPoint::default();
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert_eq!(out, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    assert!(w.log.is_empty());
}

#[test]
fn firing_position_of_melee_contact_wall_spot_and_new_target() {
    let sim_world = &mut crate::World::new();
    const COMPLEX: Option<UnitHandle> = UnitHandle::from_raw(0x30);
    let mut w = World::default();
    w.links.insert((Link::Complex, TARGET), COMPLEX);
    w.set(Field::Melee, UNIT, 1);
    w.real(Field::InnerSphere, UNIT, 1.0).real(Field::InnerSphere, TARGET, 1.0);
    w.real(Field::HitDistanceSquared, TARGET, 100.0);
    // out of contact, no wall spot: the point back as the host left it, then a new target near the old one
    let mut out = Ge3DPoint { x: 5.0, y: 6.0, z: 7.0 };
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert_eq!(out, Ge3DPoint { x: 5.0, y: 6.0, z: 7.0 });
    assert_eq!(w.log, [Capture, Wall, Retarget(COMPLEX)]);

    // a found wall spot: no new target
    w.log.clear();
    w.wall = true;
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert_eq!(w.log, [Capture, Wall]);
    // the Roman legionnaire's special attack is no melee: it goes on to the range test
    w.log.clear();
    w.set(Field::UnitType, UNIT, TYPE_ROMAN_LEGIONNAIRE).set(Field::SpecialAttack, UNIT, 1);
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert!(matches!(w.log[..2], [Capture, Ring(_)]));
}

#[test]
fn firing_ring_reads_origin_and_fallback_refreshes_position_without_losing_tile_height() {
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    actor.physical_model.location.m[0][3] = 4.;
    actor.physical_model.location.m[2][3] = 8.;
    actor.rts.mTileX = 12;
    actor.rts.mTileY = 7;
    let (key, unit) = world.units_mut().insert(actor, false);
    assert_eq!(firing_ring_in(&world, UnitHandle::from_u64(unit), None), ([4., 0., 8.], 0));
    let source = FiringPoint::Model(UnitHandle::from_u64(unit));
    let tile = FiringPoint::Tile(UnitHandle::from_u64(unit));
    world.units_mut().get_mut(key).unwrap().physical_model.location.m[0][3] = 9.;
    let out = source.resolve(&world, [0; 3]);
    assert_eq!(out.map(f32::from_bits), [9., 0., 8.]);
    assert_eq!(tile.resolve(&world, out).map(f32::from_bits), [12.5, 7.5, 8.]);
}

#[test]
fn firing_position_ring_at_half_the_range_then_the_target() {
    let sim_world = &mut crate::World::new();
    const COMPLEX: Option<UnitHandle> = UnitHandle::from_raw(0x30);
    let mut w = World::default();
    w.real(Field::Range, UNIT, 7.9).set(Field::TileSize, TARGET, 2);
    w.real(Field::HitDistanceSquared, TARGET, 1000.0);
    w.set(Field::TileX, TARGET, 12).set(Field::TileY, TARGET, 20);
    // no ring tile, no complex unit: the tile's centre, z as it was
    let mut out = Ge3DPoint { x: 0.0, y: 0.0, z: 4.0 };
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert!(w.log.contains(&Ring(2)));
    assert_eq!(out, Ge3DPoint { x: 12.5, y: 20.5, z: 4.0 });
    // a complex target: its position
    w.links.insert((Link::Complex, TARGET), COMPLEX);
    w.locations.insert(COMPLEX, [3.0, 4.0, 5.0]);
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert_eq!(out, Ge3DPoint { x: 3.0, y: 4.0, z: 5.0 });
    // a range under the tile size: 0
    w.log.clear();
    w.real(Field::Range, UNIT, 1.0);
    w.ring = true;
    let before = out;
    firing_position(&mut w, UNIT, TARGET, &mut out, sim_world);
    assert!(w.log.contains(&Ring(0)));
    assert_eq!(out, before);
}

#[test]
fn sight_resolves_cloak_and_visibility_against_the_published_viewer() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut w = crate::World::new();
    let viewer = PlayerId::new(1).unwrap();
    let owner = PlayerId::new(3).unwrap();
    for slot in [viewer, owner] {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = slot.index() as u32;
        player.rts.mSaveVisMap = true;
        w.set_player(slot, player);
    }
    let player = w.player_key(viewer).unwrap();
    header.fields.mCurrentPlayer = 1;
    header.rts.mPlayers[1] = Some(w.player(viewer).unwrap().handle());
    let records = crate::world::WorldView::fixture(&header).fixture_records();
    crate::world::game_hooks::GameSession::publish(&mut w, records);
    let class = ClassId::new(1);
    w.unit_classes_mut().insert(class, UnitClass::new());
    let mut target = Box::new(Unit::new(true));
    target.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    target.rts.mTileX = 10;
    target.rts.mTileY = 5;
    target.rts.mPlayer = Some(owner);
    target.unit.mUnitClass = Some(class);
    let (id, unit) = w.units_mut().insert(target, false);
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), Some(Some(player)), true), Sight::Visible(true));
    install_lead_tile(&mut w, 5);
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), None, false), Sight::Visible(false));
    let tile = w.map_mut().unwrap().tile_mut(10, 5).unwrap();
    tile.resize_visibility(1);
    tile.set_visibility_word(0, 2 << 16);
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), None, false), Sight::Visible(true));
    let u = w.units_mut().get_mut(id).unwrap();
    u.unit.mComplexUnit = Some(id);
    u.complex.mIsCloakable = true;
    u.complex.mIsCloaked = true;
    w.player_mut(viewer).unwrap().saved.mEnemies[3] = 1;
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), None, true), Sight::Visible(false));
    w.player_mut(viewer).unwrap().saved.mEnemies[3] = 0;
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), Some(Some(player)), false), Sight::Visible(true));
    w.unit_classes_mut().get_mut(class).unwrap().fields.mTileSize = 2;
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), None, true), Sight::Footprint(player));
    let fields = &mut w.unit_classes_mut().get_mut(class).unwrap().fields;
    fields.mTileSize = 1;
    fields.mCategory = EEUnitCategory::kUnitCategoryGate;
    assert_eq!(sight_in(&w, UnitHandle::from_u64(unit), None, true), Sight::Footprint(player));
    assert!(footprint_seen(&w, player, [[0, 0], [10, 5]], true));
    assert!(!footprint_seen(&w, player, [[0, 0], [10, 4]], false));
}

#[test]
fn drop_inputs_read_health_and_model_from_the_issuing_world() {
    let mut w = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.physical_model.location = GeTransformation::IDENTITY;
    unit.physical_model.location.m[1][3] = 18.;
    unit.physical_model.scale = 3.;
    unit.unit.mHitPoints = 27;
    unit.complex.mIsBuilt = true;
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 42;
    unit.unit.mStats = Some(w.register_upgrade(stats));
    let (_, target) = w.units_mut().insert(unit, false);
    let input = drop_input_in(&w, UnitHandle::from_u64(target), UnitHandle::from_u64(target), Some([1., 2., 3.]));
    assert_eq!((input.kind, input.scale, input.built), (DropKind::Model, 3., 1));
    assert_eq!((input.hit_points, input.max_hit_points), (27, 42));
    assert_eq!(input.transformation[1][3], 18.);
    assert_eq!(
        drop_input_in(&w, UnitHandle::from_u64(target), UnitHandle::from_u64(target), None).kind,
        DropKind::None
    );
}

const DROP_COMPLEX: Option<UnitHandle> = UnitHandle::from_raw(0x40);

fn fixture_plan(w: &mut World, target: Option<UnitHandle>, sim_world: &mut crate::World) -> DropPlan {
    use crate::combat::query_views::QueryReads;
    let complex = w.complex_unit(target, sim_world);
    let input = if let Some(offset) = w.model.filter(|_| complex.is_some()) {
        w.log.push(Model);
        EeCombatDropIn {
            kind: DropKind::Model,
            offset,
            scale: w.model_scale(sim_world, complex),
            built: i32::from(w.built(complex)),
            hit_points: w.hit_points(target),
            max_hit_points: w.max_hit_points(target),
            transformation: w.location(complex).m,
            ..Default::default()
        }
    } else if let Some(tile_height) = w.height {
        w.log.push(Height);
        EeCombatDropIn {
            kind: DropKind::Tile,
            tile_x: w.tile_x(target),
            tile_y: w.tile_y(target),
            tile_height,
            ..Default::default()
        }
    } else {
        EeCombatDropIn { kind: DropKind::None, ..Default::default() }
    };
    DropPlan::Target { target, id: w.unit_id(target) as i32, input }
}

fn find_drop_location(
    w: &mut World,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> (Option<UnitHandle>, Ge3DPoint) {
    fixture_plan(w, target, sim_world).resolve(w, sim_world)
}

fn dropping() -> World {
    let mut w = World::default();
    w.links.insert((Link::Complex, TARGET), DROP_COMPLEX);
    w.model = Some([1., 2., 4.]);
    w.real(Field::Scale, DROP_COMPLEX, 2.0).set(Field::Built, DROP_COMPLEX, 1);
    w.set(Field::HitPoints, TARGET, 50).set(Field::MaxHitPoints, TARGET, 100);
    w.set(Field::Id, TARGET, 77);
    w.locations.insert(DROP_COMPLEX, [10.0, 20.0, 30.0]);
    w
}

fn drop_record(w: &World) -> (EeCombatDropIn, [f32; 3], i32) {
    let (tag, bytes) = w.captures.iter().find(|c| c.0 == u32::from_le_bytes(*b"CBDP")).unwrap();
    assert_eq!(*tag, u32::from_le_bytes(*b"CBDP"));
    let n = <EeCombatDropIn as crate::combat::capture::Plain>::WIRE_SIZE;
    assert_eq!(bytes.len(), n + 16);
    let input: EeCombatDropIn = crate::combat::capture::Plain::read_le(&mut &bytes[..n]);
    let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    (input, [f(n), f(n + 4), f(n + 8)], i32::from_le_bytes(bytes[n + 12..n + 16].try_into().unwrap()))
}

#[test]
fn the_drop_location_is_the_models_drop_point_through_its_location() {
    let sim_world = &mut crate::World::new();
    let mut w = dropping();
    let (target, p) = find_drop_location(&mut w, TARGET, sim_world);
    let expected = drop_point(&EeCombatDropIn {
        kind: DropKind::Model,
        offset: [1.0, 2.0, 4.0],
        scale: 2.0,
        built: 1,
        hit_points: 50,
        max_hit_points: 100,
        transformation: w.location(DROP_COMPLEX).m,
        ..Default::default()
    });
    assert_eq!(target, TARGET);
    assert_eq!((p.x, p.y, p.z), (expected.x, expected.y, expected.z));
    let (input, out, id) = drop_record(&w);
    assert_eq!((input.kind, input.scale, input.built, input.hit_points), (DropKind::Model, 2.0, 1, 50));
    assert_eq!((out, id), ([p.x, p.y, p.z], 77));
    // an unbuilt unit's point is lowered by its health
    let mut w = dropping();
    w.set(Field::Built, DROP_COMPLEX, 0);
    let (_, q) = find_drop_location(&mut w, TARGET, sim_world);
    assert_eq!(drop_record(&w).0.built, 0);
    assert!(q.z != p.z);
}

#[test]
fn the_drop_location_falls_back_to_the_tile_then_to_none() {
    let sim_world = &mut crate::World::new();
    // no model: the tile's centre at its height
    let mut w = dropping();
    w.model = None;
    w.height = Some(3.5);
    w.set(Field::TileX, TARGET, 4).set(Field::TileY, TARGET, 6);
    let (target, p) = find_drop_location(&mut w, TARGET, sim_world);
    assert_eq!((target, p.x, p.y, p.z), (TARGET, 4.5, 6.5, 3.5));
    assert_eq!(drop_record(&w).0.kind, DropKind::Tile);
    // no complex unit: the model is never asked
    let mut w = dropping();
    w.links.clear();
    w.height = Some(0.);
    find_drop_location(&mut w, TARGET, sim_world);
    assert!(!w.log.contains(&Model));
    // neither: no target, the point 0, the record's id -1
    let mut w = dropping();
    w.model = None;
    let (target, p) = find_drop_location(&mut w, TARGET, sim_world);
    assert_eq!((target, p.x, p.y, p.z), (None, 0.0, 0.0, 0.0));
    let (input, out, id) = drop_record(&w);
    assert_eq!((input.kind, out, id), (DropKind::None, [0.0; 3], -1));
}

#[test]
fn the_drop_location_without_a_target_asks_the_active_goal() {
    let sim_world = &mut crate::World::new();
    let mut arena = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    arena.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let goal = arena.goals_mut().alloc(2, false, 0);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    source.unit.mUnitClass = Some(class);
    source.complex.mActiveGoal = Some(goal);
    let (_, unit) = arena.units_mut().insert(source, false);
    let mut victim = Box::new(crate::world::Unit::new(false));
    victim.rts.mUnitID = 83;
    let (_, target) = arena.units_mut().insert(victim, false);
    arena.goals_mut().set_kind_state(
        goal,
        crate::world::goal::GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: UnitHandle::from_u64(target),
            ..Default::default()
        }),
    );
    assert!(
        matches!(DropPlan::read(&arena,UnitHandle::from_u64(unit),None),DropPlan::Target {target:t,id:83,..} if t==UnitHandle::from_u64(target))
    );
    let mut host = World::default();
    let mut stored = |world: &crate::World, host: &mut World| {
        DropPlan::stored_missile(&mut Stored::with_world(host, world), UnitHandle::from_u64(unit), sim_world)
    };
    assert_eq!(stored(&arena, &mut host), None);
    assert!(host.log.is_empty());
    // A nonempty slot list admits the drop query even for a stale first
    // passenger. Resolving that passenger belongs to the later unload.
    arena.units_mut().get_by_handle_mut(unit).unwrap().complex.mCargo.push(None);
    assert!(stored(&arena, &mut host).is_some());
    assert_eq!(host.log, [Capture]);
    assert_eq!(host.captures[0].0, u32::from_le_bytes(*b"CBDP"));
    arena.goals_mut().get_mut(goal).unwrap().kind = 1;
    let plan = DropPlan::read(&arena, UnitHandle::from_u64(unit), None);
    assert!(matches!(plan,DropPlan::Goal(g) if g==Some(goal)));
    let mut w = dropping();
    w.goal = [5., 6., 7.];
    let (none, p) = plan.resolve(&mut w, sim_world);
    assert_eq!((none, p.x, p.y, p.z), (None, 5.0, 6.0, 7.0));
    assert_eq!(w.log, [Goal, Capture]);
    let (input, out, id) = drop_record(&w);
    assert_eq!((input, out, id), (EeCombatDropIn::default(), [5.0, 6.0, 7.0], -1));
    assert!(
        matches!(DropPlan::read(&arena,UnitHandle::from_u64(unit),UnitHandle::from_u64(target)),DropPlan::Target {target:t,id:83,..} if t==UnitHandle::from_u64(target))
    );
    let expected =
        DropPlan::read(&arena, UnitHandle::from_u64(unit), UnitHandle::from_u64(target)).resolve(&mut w, sim_world);
    assert_eq!(DropPlan::explicit_in(&arena, UnitHandle::from_u64(target).unwrap()), expected);
}

#[test]
fn the_hit_distance_measures_to_the_drop_point_or_a_melee_targets_position() {
    let sim_world = &mut crate::World::new();
    // ranged: from the unit's position to the drop point, on the ground; CBDP then CBHD
    let mut w = dropping();
    w.locations.insert(UNIT, [0.0, 0.0, 9.0]);
    let (_, p) = find_drop_location(&mut w, TARGET, sim_world);
    w.captures.clear();
    let unit = translation(&w.location(UNIT));
    let aim = HitAim::Ranged(fixture_plan(&mut w, TARGET, sim_world));
    let d = hit_distance_squared(&mut w, -10000., -10000., (unit, aim), sim_world);
    let input = EeCombatHitDistanceIn { from: [unit.x, unit.y, unit.z], to: [p.x, p.y, p.z], x: -10000.0, y: -10000.0 };
    assert_eq!(d, screen_hit_distance(&input));
    let tags: Vec<u32> = w.captures.iter().map(|c| c.0).collect();
    assert_eq!(tags, [u32::from_le_bytes(*b"CBDP"), u32::from_le_bytes(*b"CBHD")]);
    // melee: the target's position (the virtual), no drop record; a given point replaces the unit's
    let mut w = dropping();
    let (mut arena, attacker, target) = moving(1., [10., 5., 0.], true);
    assert!(matches!(hit_positions(&arena, attacker, target).1, HitAim::Ranged(_)));
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mIsMelee = true;
    arena.unit_classes_mut().insert(id, class);
    arena.units_mut().get_by_handle_mut(attacker).unwrap().unit.mUnitClass = Some(id);
    let m = &mut arena.units_mut().get_by_handle_mut(target).unwrap().physical_model.location.m;
    m[0][3] = 3.;
    m[1][3] = 4.;
    m[2][3] = 100.;
    let positions = hit_positions(&arena, attacker, target);
    assert_eq!(hit_distance_squared(&mut w, -10000.0, -10000.0, positions, sim_world), 25.0);
    assert_eq!(hit_distance_squared(&mut w, 3.0, 0.0, positions, sim_world), 16.0);
    assert!(w.captures.iter().all(|c| c.0 == u32::from_le_bytes(*b"CBHD")));
}

#[test]
fn shot_prediction_defers_the_shooter_read_only_for_a_goal_callback() {
    let sim_world = &mut crate::World::new();
    let world = crate::World::new();
    let mut host = World::default();
    let mut h = Stored::with_world(&mut host, &world);
    let (plan, sample) = DropPlan::predict(
        &mut h,
        UNIT,
        DropRequest::Target(None),
        |_| panic!("location goal must resolve first"),
        sim_world,
    )
    .unwrap();
    assert!(matches!(plan, DropPlan::Goal(_)));
    assert!(sample.is_none());
    let (_, _, sample) = DropPlan::aim(&mut h, UNIT, TARGET, |_| 12, sim_world);
    assert_eq!(sample, 12);
    assert_eq!(host.log, vec![Capture]);
}
