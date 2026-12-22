use super::*;
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::units::cu_records::{ClassField, Link, LinkedUnit, Query, Trace};
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c, f), its answer from `answers` keyed by (op, a, b) (0 else);
/// `sequences` answer each ask of (op, a, b) in turn.
#[derive(Default)]
struct Mock {
    world: Option<Box<crate::World>>,
    templates: Vec<usize>,
    contacts_taken: Vec<u64>,
    log: Vec<(Trace, u64, i64, i64, [f32; 4])>,
    answers: BTreeMap<(Trace, u64, i64), i64>,
    sequences: BTreeMap<(Trace, u64, i64), Vec<i64>>,
}

impl Mock {
    fn answer(mut self, op: Trace, a: u64, b: i64, value: i64) -> Self {
        self.answers.insert((op, a, b), value);
        self
    }
    fn sequence(mut self, op: Trace, a: u64, b: i64, values: &[i64]) -> Self {
        self.sequences.insert((op, a, b), values.to_vec());
        self
    }
    fn count(&self, op: Trace) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
    fn asked(&self, op: Trace, a: u64, b: i64) -> bool {
        self.log.iter().any(|e| e.0 == op && e.1 == a && e.2 == b)
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
}

impl CuHost for Mock {
    fn read_record<Q: crate::units::cu_records::RecordQuery>(
        &mut self,
        unit: Option<UnitHandle>,
        query: Q,
        sim_world: &crate::World,
    ) -> Q::Value {
        if let Some(world) = &self.world {
            return query.resolve(world, unit);
        }
        query.recorded(None, |key, a, b| self.record(key, unit, a, b, 0, &mut [0.; 4], sim_world))
    }

    fn effect_origin(&mut self, _: Option<UnitHandle>) -> Option<[f32; 2]> {
        Some([2.0, -0.5])
    }
    fn affecting_graphic(
        &mut self,
        _unit: Option<UnitHandle>,
        kind: i64,
        _sim_world: &mut crate::World,
    ) -> Option<usize> {
        crate::units::cu_world::matching_graphic(
            (1..=3).filter_map(crate::ids::AreaEffectHandle::from_raw),
            kind,
            |effect| {
                self.templates.push(effect.raw());
                let (kind, graphic) = [(1, 42), (3, 0), (3, 99)][effect.raw() - 1];
                (kind, crate::ids::AreaGraphicHandle::from_raw(graphic))
            },
        )
    }

    fn take_contacts(&mut self, unit: Option<UnitHandle>) -> Vec<Option<UnitHandle>> {
        self.contacts_taken.push(UnitHandle::opt_u64(unit));
        Vec::new()
    }

    fn record(
        &mut self,
        op: Trace,
        _unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
        _sim_world: &crate::World,
    ) -> i64 {
        self.log.push((op, a, b, c, *f));
        if let Some(values) = self.sequences.get_mut(&(op, a, b)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a, b)).unwrap_or(&0)
    }
}

const U: u64 = 1;

#[test]
fn the_condition_target_is_kept_while_it_attacks_in_reach() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::LastAttacker), 0, 0, 20)
        .answer(Trace::AttackGoalOf, 20, 0, 21)
        .answer(Trace::AttackTargetIsThis, 21, 0, 1)
        .answer(Trace::InReachOf, 20, 0, 1);
    assert_eq!(condition_target(&mut h, UnitHandle::from_u64(U), sim_world), UnitHandle::from_raw(20));
    assert_eq!(h.count(Trace::LineFromBlocked), 1);
    // out of reach: forgotten
    let mut h = Mock::default()
        .sequence(Trace::Linked(LinkedUnit::LastAttacker), 0, 0, &[20, 20, 0])
        .answer(Trace::AttackGoalOf, 20, 0, 21)
        .answer(Trace::AttackTargetIsThis, 21, 0, 1);
    assert_eq!(condition_target(&mut h, UnitHandle::from_u64(U), sim_world), None);
    assert!(h.asked(Trace::Dereference, 20, 0));
    assert_eq!(h.count(Trace::Link(Link::LastAttacker)), 1);
}

#[test]
fn a_ground_attack_covering_the_unit_keeps_its_attacker() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::LastAttacker), 0, 0, 20)
        .answer(Trace::GroundGoalOf, 20, 0, 22)
        .answer(Trace::LocationX, 0, 0, bits(3.0))
        .answer(Trace::LocationY, 0, 0, bits(4.0))
        .answer(Trace::PeerFloat(FloatField::AreaEffect), 20, 0, bits(5.0));
    assert_eq!(condition_target(&mut h, UnitHandle::from_u64(U), sim_world), UnitHandle::from_raw(20));
}

#[test]
fn replace_unit_swaps_the_cargo_and_the_part() {
    let sim_world = &mut crate::World::new();
    let (old, new) = (30u64, 31u64);
    let mut h = Mock::default()
        .answer(Trace::Read(Query::CargoCount), 0, 0, 2)
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 1, old as i64)
        .answer(Trace::PeerLinked(LinkedUnit::Container), new, 0, 40)
        .answer(Trace::Linked(LinkedUnit::PreviousPart), 0, 0, old as i64);
    replace_unit(&mut h, UnitHandle::from_u64(U), UnitHandle::from_u64(old), UnitHandle::from_u64(new), sim_world);
    assert!(h.asked(Trace::CargoDereferenceAt, 0, 1));
    assert!(h.asked(Trace::Link(Link::CargoAt(0)), new, 1));
    assert!(h.asked(Trace::Dereference, 40, 0));
    assert_eq!(h.count(Trace::ReferenceUnit), 1);
    assert!(h.asked(Trace::LinkPartTo, new, 0));
    assert_eq!(h.count(Trace::DeactivateThis), 1);
}

#[test]
fn replace_units_skips_empty_swaps_and_stops_if_a_goal_changes() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::GoalQueueCount, 0, 0, 1)
        .answer(Trace::QueueGoalCount, 0, 0, 1)
        .answer(Trace::QueueGoalAt, 0, 0, 42)
        .sequence(Trace::GoalChanged, 42, 0, &[0, 1]);
    replace_units(&mut h, UnitHandle::from_u64(U), &[], sim_world);
    assert!(h.log.is_empty());
    let pairs = [(0, 10), (u64::MAX, 20), (30, 40)];
    let units = pairs.map(|(old, new)| (UnitHandle::from_u64(old), UnitHandle::from_u64(new)));
    replace_units(&mut h, UnitHandle::from_u64(U), &units, sim_world);
    let replaced: Vec<_> =
        h.log.iter().filter(|e| e.0 == Trace::GoalReplace).map(|e| (e.2 as u64, e.3 as u64)).collect();
    assert_eq!(replaced, pairs[..2]);
}

#[test]
fn replacement_walk_rechecks_the_live_slot_and_sees_appended_queues() {
    let mut unit = crate::world::Unit::new(true);
    crate::world::unit::Units::new().name(&mut unit);
    let pairs = [(1, 2), (3, 4)].map(|(old, new)| (UnitHandle::from_raw(old), UnitHandle::from_raw(new)));
    super::super::goals::grow_unit_goal_queues(&mut unit, 2);
    unit.owned_goal_queue_mut(1).unwrap().goals.extend([11, 12].map(GoalId::tagged));
    let mut walk = ReplacementWalk::default();
    assert_eq!(walk.next(Some(&unit), &pairs), Some((GoalId::tagged(11), pairs[0])));
    unit.owned_goal_queue_mut(1).unwrap().goals[0] = Some(GoalId::fixture(99));
    assert_eq!(walk.next(Some(&unit), &pairs), Some((GoalId::tagged(12), pairs[0])));
    super::super::goals::grow_unit_goal_queues(&mut unit, 3);
    unit.owned_goal_queue_mut(2).unwrap().goals.push(None);
    assert_eq!(walk.next(Some(&unit), &pairs), Some((GoalId::tagged(12), pairs[1])));
    assert_eq!(walk.next(Some(&unit), &pairs), Some((None, pairs[0])));
    // A null entry remains distinct from the end of the queue.
    unit.owned_goal_queue_mut(2).unwrap().goals.clear();
    assert_eq!(walk.next(Some(&unit), &pairs), None);
}

#[test]
fn replace_units_renames_the_build_targets_once_using_the_first_match() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .sequence(Trace::Read(Query::TargetCount), 0, 0, &[2, 1, 0])
        .sequence(Trace::Linked(LinkedUnit::BuildTarget(0)), 0, 0, &[60, 61])
        .answer(Trace::Peer(Query::Valid), 60, 0, 1)
        .answer(Trace::Peer(Query::Valid), 61, 0, 1);
    replace_units(
        &mut h,
        UnitHandle::from_u64(U),
        &[
            (UnitHandle::from_raw(60), UnitHandle::from_raw(70)),
            (UnitHandle::from_raw(60), UnitHandle::from_raw(71)),
            (UnitHandle::from_raw(70), UnitHandle::from_raw(72)),
        ],
        sim_world,
    );
    let added: Vec<u64> = h.log.iter().filter(|e| e.0 == Trace::AddBuildTargetUnit).map(|e| e.1).collect();
    assert_eq!(added, [70, 61]);
}

#[test]
fn the_sight_moves_or_is_added_and_removed() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut w = crate::World::new();
    let player = PlayerId::new(1).unwrap();
    let mut owner = Box::new(Player::new());
    owner.rts.mSaveVisMap = true;
    owner.rts.mPlayerID = 1;
    w.set_player(player, owner);
    let handle = w.player_handle(player);
    let class = ClassId::new(1);
    let mut fields = UnitClass::new();
    fields.fields.mTileSize = 1;
    w.unit_classes_mut().insert(class, fields);
    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mPlayer = Some(player);
    u.unit.mUnitClass = Some(class);
    u.unit.mHitPoints = 5;
    u.complex.mSight = 3.;
    let (key, unit) = w.units_mut().insert(u, true);
    let plan = |world: &crate::World, from, to| SightChange::Move { from, to }.plan(world, UnitHandle::from_u64(unit));
    assert_eq!(
        plan(&w, (2, 3), (4, 5)),
        Some(SightPlan::Circle { player: PlayerHandle::from_u64(handle), path: [2.5, 3.5, 4.5, 5.5, 3.] })
    );
    w.class_mut(class).unwrap().fields.mTileSize = 4;
    assert_eq!(
        plan(&w, (2, 3), (4, 5)),
        Some(SightPlan::Circle { player: PlayerHandle::from_u64(handle), path: [4., 5., 6., 7., 3.] })
    );
    assert_eq!(
        plan(&w, (OFF_MAP as i32, OFF_MAP as i32), (4, 5)),
        Some(SightPlan::Footprint { at: Some((4, 5)), on: true, remove: None })
    );
    assert_eq!(
        plan(&w, (2, 3), (OFF_MAP, OFF_MAP)),
        Some(SightPlan::Footprint { at: Some((2, 3)), on: false, remove: None })
    );
    w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0;
    assert_eq!(
        plan(&w, (2, 3), (4, 5)),
        Some(SightPlan::Footprint { at: Some((4, 5)), on: true, remove: Some((2, 3)) })
    );
    w.sight_updates_enabled = false;
    assert_eq!(plan(&w, (2, 3), (4, 5)), None);
    assert_eq!(
        SightChange::Toggle { at: Some((2, 3)), on: false }.plan(&w, UnitHandle::from_u64(unit)),
        Some(SightPlan::Footprint { at: Some((2, 3)), on: false, remove: None })
    );
}

#[test]
fn a_closed_gate_lets_only_friends_and_trojans_pass() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut add = |index: u8| {
        let player = PlayerId::new(index).unwrap();
        let mut owner = Box::new(Player::new());
        owner.rts.mPlayerID = u32::from(index);
        owner.saved.mEnemies[2] = 1;
        world.set_player(player, owner);
        let class = ClassId::new(u16::from(index));
        world.unit_classes_mut().insert(class, UnitClass::new());
        let mut record = Box::new(Unit::new(true));
        record.rts.mPlayer = Some(player);
        record.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        record.unit.mUnitClass = Some(class);
        record.unit.mHitPoints = 10;
        let (id, handle) = world.units_mut().insert(record, true);
        (id, handle, class)
    };
    let (gate, friend, gate_class) = add(1);
    let (_, enemy, other_class) = add(2);
    world.class_mut(gate_class).unwrap().fields.mCategory = CATEGORY_GATE as u32;
    let command = crate::units::script::fixture_command(&mut world, ACTION_CLOSED as u32);
    world.units_mut().get_mut(gate).unwrap().complex.mCommand = Some(command);
    let pass = |world: &crate::World, other| {
        is_passable_by(world, world.units().get(gate).unwrap(), world.class(gate_class), other)
    };
    assert!(pass(&world, UnitHandle::from_u64(friend)));
    assert!(!pass(&world, UnitHandle::from_u64(enemy)));
    assert!(!pass(&world, None));
    world.class_mut(other_class).unwrap().fields.mUnitType = UNIT_TYPE_X04_TROJAN_HORSE as u32;
    assert!(pass(&world, UnitHandle::from_u64(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.mIsLocked = true;
    assert!(!pass(&world, UnitHandle::from_u64(friend)));
    assert!(pass(&world, UnitHandle::from_u64(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.mIsDisabled = true;
    assert!(!pass(&world, UnitHandle::from_u64(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.mDisabledReason = 0x1a;
    assert!(pass(&world, UnitHandle::from_u64(enemy)));
    let class = world.class_mut(gate_class).unwrap();
    class.fields.mCategory = 0;
    class.fields.mBlocksTile = true;
    assert!(!pass(&world, UnitHandle::from_u64(friend)));
    world.units_mut().get_mut(gate).unwrap().complex.mIsFoundation = true;
    assert!(pass(&world, UnitHandle::from_u64(friend)));
}

#[test]
fn the_reach_of_a_ranged_unit_is_its_range_on_its_continent() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::ReadFloat(FloatField::Range), 0, 0, bits(3.0)).answer(
        Trace::DistanceSquaredToTile,
        0,
        4,
        bits(9.0),
    );
    assert!(can_reach_tile(&mut h, UnitHandle::from_u64(U), 4, 4, sim_world));
    let mut h = Mock::default().answer(Trace::ReadFloat(FloatField::Range), 0, 0, bits(3.0)).answer(
        Trace::DistanceSquaredToTile,
        0,
        4,
        bits(9.5),
    );
    assert!(!can_reach_tile(&mut h, UnitHandle::from_u64(U), 4, 4, sim_world));
    // a ballistic unit needs its pitch
    let mut h = Mock::default()
        .answer(Trace::Read(Query::ProjectileClass), 0, 0, 80)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::Category)), 80, 0, CATEGORY_BOMB)
        .answer(Trace::BallisticPitch, 0, 0, 1);
    assert!(can_reach_tile(&mut h, UnitHandle::from_u64(U), 4, 4, sim_world));
    assert!(h.log.iter().any(|e| e.0 == Trace::LineBlocked && e.2 == 4 && e.3 == 4));
}

#[test]
fn an_air_unit_is_on_another_continent_when_it_cannot_get_there() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::Class(ClassField::Domains)), 0, 0, MOVEMENT_AIR);
    assert!(is_on_other_continent(&mut h, UnitHandle::from_u64(U), 1, 2, sim_world));
    let mut h = Mock::default().answer(Trace::IsSpaceMap, 0, 0, 1).answer(Trace::ContinentNonSpace, 0, 0, 3).answer(
        Trace::TileContinentNonSpace,
        0,
        1,
        4,
    );
    assert!(is_on_other_continent(&mut h, UnitHandle::from_u64(U), 1, 2, sim_world));
}

#[test]
fn a_large_unit_looks_for_a_tile_of_its_kind() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::TileSize)), U, 0, 2)
        .answer(Trace::Peer(Query::TileX), U, 0, 10)
        .answer(Trace::Peer(Query::TileY), U, 0, 10)
        .answer(Trace::Read(Query::TileX), 0, 0, 10)
        .answer(Trace::Read(Query::TileY), 0, 0, 10)
        .answer(Trace::MapSize, 0, 0, 100)
        .answer(Trace::MapSize, 0, 1, 100)
        .answer(Trace::ContinentId, 0, 10, 7)
        .answer(Trace::ContinentById, 0, 7, 90)
        .answer(Trace::ContinentCategory, 90, 0, 1);
    // the first tile of x 10 (y from 9) on a land continent
    assert_eq!(find_area_tile(&mut h, UnitHandle::from_u64(U), true, 1, sim_world), (10, 9));
    // a one-tile unit keeps its tile
    let mut h = Mock::default().answer(Trace::Peer(Query::TileX), U, 0, 3).answer(Trace::Peer(Query::TileY), U, 0, 4);
    assert_eq!(find_area_tile(&mut h, UnitHandle::from_u64(U), true, 1, sim_world), (3, 4));
}

#[test]
fn the_nearest_town_is_the_containing_one_or_the_closest() {
    let sim_world = &mut crate::World::new();
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::hull::EeHullPoint;
    use crate::units::host::GameHost;
    use crate::units::player_lists::PlayerList;

    let mut world = Box::new(crate::World::new());
    let towns = [1, 9, 15].map(|x| {
        let (_, t) = world.areas_mut().alloc(EeAStarCmTable::RectangleAreas);
        let p = EeHullPoint::new;
        crate::astar::objects::with_area_in(&mut world, t, |area, _| {
            area.set_hull(&[p(x, 0), p(x + 4, 0), p(x + 4, 4), p(x, 4)])
        })
        .unwrap();
        t
    });
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap()[PlayerList::Towns].extend(towns.map(crate::ids::AreaHandle::raw_u64));
    world.set_player(id, player);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mPlayer = Some(id);
    source.rts.mTileY = 2;
    let (key, unit) = world.units_mut().insert(source, true);
    let mut h = Mock { world: Some(world), ..Default::default() };
    for (x, expected) in [(8, 1), (11, 1), (7, 0), (17, 2)] {
        h.world.as_mut().unwrap().units_mut().get_mut(key).unwrap().rts.mTileX = x;
        assert_eq!(
            find_nearest_town(&mut h, UnitHandle::from_u64(unit), sim_world),
            crate::ids::TownHandle::from_u64(towns[expected].raw_u64())
        );
        assert_eq!(
            find_nearest_town_with_capture(
                &mut h,
                UnitHandle::from_u64(unit),
                GameHost::for_sweep(()).town_capture,
                sim_world
            ),
            crate::ids::TownHandle::from_u64(towns[expected].raw_u64())
        );
    }
}

#[test]
fn waypoint_height_requires_a_new_tile_a_route_and_a_flying_unit() {
    let sim_world = &mut crate::World::new();
    let mut moved = |tile, points, domains, ty| {
        let mut h = Mock::default()
            .sequence(Trace::UnitTile, 0, 0, &[1, tile])
            .answer(Trace::WaypointCount, 0, 0, points)
            .answer(Trace::Read(Query::Class(ClassField::Domains)), 0, 0, domains)
            .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 0, ty);
        move_to_location(&mut h, U, 3.5, 0.0, true, sim_world);
        assert_eq!(h.count(Trace::NextWaypointPoint), h.count(Trace::SetHeightAtPoint));
        h.count(Trace::SetHeightAtPoint)
    };
    assert_eq!(moved(1, 1, MOVEMENT_AIR, 0), 0);
    assert_eq!(moved(2, 0, MOVEMENT_AIR, 0), 0);
    assert_eq!(moved(2, 1, 0, 0), 0);
    assert_eq!(moved(2, 1, MOVEMENT_AIR, 0), 1);
    assert_eq!(moved(2, 1, 0, UNIT_TYPE_SP15_SPACE_FIGHTER), 1);
}

#[test]
fn fast_moves_capture_contacts_before_the_position_write() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.mIsCollidable = 1;
    u.rts.mTileX = 3;
    u.rts.mTileY = 4;
    let (_, unit) = w.units_mut().insert(u, true);
    let (movement, origin) = ContactMove::start(&mut UnitStep::new(&mut w, unit, false), (5, 4), false);
    assert!(movement.moved);
    assert!(origin.is_none());
    assert_eq!(Query::TileX.get(&w, unit), 5);
    let (movement, origin) = ContactMove::start(&mut UnitStep::new(&mut w, unit, false), (5, 4), true);
    assert!(!movement.moved);
    assert!(origin.is_none());
}

#[test]
fn a_move_refreshes_the_contacts_and_the_swim_animation() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::FloorCoordinate, 0, bits(3.5), 3)
        .answer(Trace::Read(Query::Collidable), 0, 0, 1)
        .answer(Trace::HasSwimAnimation, 0, 0, 1)
        .answer(Trace::Read(Query::Animation), 0, 0, ANIMATION_WALK);
    move_to_location(&mut h, U, 3.5, 0.0, true, sim_world);
    assert!(h.asked(Trace::MoveToUpdate, 1, 3));
    assert_eq!(h.contacts_taken, [U]);
    assert!(h.asked(Trace::FindContacts, 0, 0));
    assert!(h.asked(Trace::SetAnimationState, 0, ANIMATION_SWIM));
}

#[test]
fn growth_scales_the_model_and_keeps_a_minimum_radius() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::ReadFloat(FloatField::Scale), 0, 0, bits(2.0))
        .answer(Trace::ReadFloat(FloatField::InnerSphere), 0, 0, bits(0.5))
        .answer(Trace::ReadFloat(FloatField::Growth), 0, 0, bits(0.05))
        .answer(Trace::ReadFloat(FloatField::Radius), 0, 0, bits(0.025));
    set_growth(&mut h, UnitHandle::from_u64(U), 0.05, sim_world);
    assert!(h.asked(Trace::SetModelScale, 0, bits(2.0 * 0.05)));
    assert!(h.asked(Trace::SetCollisionRadius, 0, bits(0.5 * 0.05)));
    assert!(h.asked(Trace::SetCollisionRadius, 0, bits(0.05)));
    let mut h = Mock::default().answer(Trace::ReadFloat(FloatField::Growth), 0, 0, bits(1.0));
    set_growth(&mut h, UnitHandle::from_u64(U), 1.0, sim_world);
    assert_eq!(h.count(Trace::SetGrowth), 0);
}

#[test]
fn the_squadron_goals_are_cloned_past_the_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::GoalClone, 9, 0, 10).answer(Trace::QueuedGoal, 0, 2, 1);
    queue_squadron_goals(&mut h, UnitHandle::from_u64(U), Some(GoalId::fixture(9)), false, sim_world);
    assert!(h.asked(Trace::SetGoal, 9, 0));
    assert!(h.asked(Trace::QueueGoal, 10, 2));
    assert_eq!(h.count(Trace::GoalClone), 2);
    let mut h = Mock::default().answer(Trace::HasParatroopers, 0, 0, 1);
    set_squadron_goals(&mut h, UnitHandle::from_u64(U), Some(GoalId::fixture(9)), true, sim_world);
    assert_eq!(h.count(Trace::ClearGoalQueue), 4);
    assert_eq!(h.count(Trace::GoalClone), 4);
}

#[test]
fn the_area_effects_use_the_largest_radius() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Built), 0, 0, 1)
        .answer(Trace::Read(Query::PlayerId), 0, 0, 3)
        .sequence(Trace::GeneratedCount, 0, 0, &[2, 2, 2, 2])
        .answer(Trace::AreaEffectRadius, 0, 0, bits(4.0))
        .answer(Trace::AreaEffectRadius, 0, 1, bits(6.0));
    assert_eq!(
        collection(&mut h, UnitHandle::from_u64(U), sim_world),
        Some(area_collect::Collection {
            source: UnitHandle::from_u64(U),
            radius: 6.,
            point: ee_base::math::types::Ge2DPoint { x: 2., y: -0.5 },
            player: 3,
        })
    );
}

#[test]
fn the_build_queue_pops_past_invalid_units() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .sequence(Trace::Read(Query::TargetCount), 0, 0, &[2, 1])
        .sequence(Trace::Linked(LinkedUnit::BuildTarget(0)), 0, 0, &[60, 61])
        .answer(Trace::Peer(Query::Valid), 61, 0, 1);
    assert_eq!(pop_build_target(&mut h, UnitHandle::from_u64(U), sim_world), UnitHandle::from_raw(61));
    assert_eq!(h.count(Trace::Dereference), 2);
}

#[test]
fn fanaticism_costs_hit_points_but_leaves_one_and_cannot_stack() {
    use ee_data::{tables::SimulationData, world_constants::EEWorldConstant};
    for (cost, remaining) in [(0.99, 1), (0.5, 25)] {
        let mut world = crate::World::new();
        let row = EEWorldConstant::kWorldFanaticism as usize;
        let mut data = SimulationData::default();
        data.world_entries.resize(row + 1, Default::default());
        data.world_entries[row].mFloatValue = cost;
        data.world_entries[row].mLongValue = 600;
        world.install_data(std::sync::Arc::new(data));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mHitPoints = 50;
        let (key, handle) = world.units_mut().insert(unit, true);
        assert!(go_fanatic(&mut world, UnitHandle::from_u64(handle)).is_none());
        let unit = world.units_mut().get_mut(key).unwrap();
        assert!(unit.complex.mIsTinted);
        assert_eq!(unit.complex.mCloaked, 600);
        assert_eq!(unit.unit.mHitPoints, remaining);
        unit.complex.mIsTinted = false;
        assert!(go_fanatic(&mut world, UnitHandle::from_u64(handle)).is_none());
        let unit = world.units().get(key).unwrap();
        assert!(!unit.complex.mIsTinted);
        assert_eq!(unit.unit.mHitPoints, remaining);
    }
}

#[test]
fn pending_links_never_publish_a_recycled_owner_or_peer() {
    use crate::units::step::UnitStep;
    for recycle_owner in [false, true] {
        let mut world = crate::World::new();
        let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let (source, unit) = add();
        let (old, previous) = add();
        let (target, next) = add();
        world.units_mut().get_mut(source).unwrap().complex.mHolder = Some(old);
        let (pending, last) = PendingLink::begin(
            UnitStep::new(&mut world, unit, false),
            LinkChange {
                previous: UnitHandle::from_u64(previous),
                next: UnitHandle::from_u64(next),
                link: Link::Holder,
            },
        )
        .unwrap();
        assert_eq!(last.unit, UnitHandle::from_u64(previous));
        assert_eq!(world.units().get(source).unwrap().complex.mHolder, Some(old));
        let removed = world.units_mut().remove(if recycle_owner { source } else { target }).unwrap().unit;
        let (replacement, handle) = world.units_mut().insert(removed, false);
        assert_eq!(handle, if recycle_owner { unit } else { next });
        pending.finish(UnitStep::new(&mut world, unit, false));
        if recycle_owner {
            assert_eq!(world.units().get(replacement).unwrap().complex.mHolder, Some(old));
            assert_eq!(world.units().holders(target), Some(1));
        } else {
            assert!(world.units().get(source).unwrap().complex.mHolder.is_none());
            assert_eq!(world.units().holders(replacement), Some(1));
        }
    }
}

#[test]
fn landing_waits_for_the_previous_base_release_and_respects_keep() {
    use crate::units::step::UnitStep;
    for (link, expected) in [(Link::HomeBase, 25), (Link::LandAtHomeBase, 0)] {
        let mut world = crate::World::new();
        let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (aircraft, unit) = add();
        let (old, previous) = add();
        let (target, next) = add();
        let flight = &mut world.units_mut().get_mut(aircraft).unwrap().complex;
        flight.mHomeBase = Some(old);
        flight.mFlightTime = 25;
        let change = LinkChange { previous: UnitHandle::from_u64(previous), next: UnitHandle::from_u64(next), link };
        let (pending, last) = PendingLink::begin(UnitStep::new(&mut world, unit, false), change).unwrap();
        assert_eq!(last.unit, UnitHandle::from_u64(previous));
        assert_eq!(world.units().get(aircraft).unwrap().complex.mFlightTime, 25);
        pending.finish(UnitStep::new(&mut world, unit, false));
        let flight = &world.units().get(aircraft).unwrap().complex;
        assert_eq!(flight.mHomeBase, Some(target));
        assert_eq!(flight.mFlightTime, expected);
        assert_eq!(world.units().holders(target), Some(2));
    }
}

#[test]
fn attack_reset_only_pauses_for_a_final_blocker_release() {
    use crate::units::step::UnitStep;
    for last in [false, true] {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (blocker, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        if !last {
            world.units_mut().add_holder(blocker);
        }
        let actor = world.units_mut().get_mut(key).unwrap();
        actor.complex.mCollisionResolutionCount = 4.;
        actor.complex.mCollisionState = 3;
        actor.complex.mBlockingUnit = Some(blocker);
        actor.waypoints = Some(Box::default());
        UnitStep::for_tick(&mut world, unit).append_waypoint([2., 3., 1.], true);
        let pending = PendingLink::reset_attack_path(&mut world, UnitHandle::from_u64(unit), None);
        assert_eq!(pending.is_some(), last);
        if let Some((link, release)) = pending {
            assert_eq!(release.unit, UnitHandle::from_u64(other));
            let actor = world.units_mut().get_mut(key).unwrap();
            assert_eq!(actor.complex.mCollisionResolutionCount, 0.);
            assert_eq!(actor.complex.mCollisionState, 3);
            assert_eq!(actor.complex.mBlockingUnit, Some(blocker));
            assert!(!actor.waypoints.as_ref().unwrap().is_empty());
            actor.complex.mCollisionResolutionCount = 9.;
            assert!(PendingLink::reset_attack_path(&mut world, UnitHandle::from_u64(unit), Some(link)).is_none());
        }
        let actor = world.units().get(key).unwrap();
        assert_eq!(actor.complex.mCollisionResolutionCount, 0.);
        assert_eq!(actor.complex.mCollisionState, 0);
        assert_eq!(actor.complex.mBlockingUnit, None);
        assert!(actor.waypoints.as_ref().unwrap().is_empty());
    }
}

#[test]
fn surviving_holder_transfer_is_committed_in_one_step() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (source, unit) = add();
    let (old, previous) = add();
    let (target, next) = add();
    world.units_mut().add_holder(old);
    world.units_mut().get_mut(source).unwrap().complex.mHolder = Some(old);
    let change =
        LinkChange { previous: UnitHandle::from_u64(previous), next: UnitHandle::from_u64(next), link: Link::Holder };
    assert!(PendingLink::begin(UnitStep::new(&mut world, unit, false), change).is_none());
    assert_eq!(world.units().get(source).unwrap().complex.mHolder, Some(target));
    assert_eq!(world.units().holders(old), Some(1));
    assert_eq!(world.units().holders(target), Some(2));
}

#[test]
fn links_move_their_references() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Linked(LinkedUnit::Blocking), 0, 0, 5);
    set_link(
        &mut h,
        UnitHandle::from_u64(U),
        UnitHandle::from_raw(6),
        LinkedUnit::Blocking,
        Link::BlockingUnit,
        sim_world,
    );
    assert_eq!(
        h.ops(),
        [
            Trace::Linked(LinkedUnit::Blocking),
            Trace::Dereference,
            Trace::Link(Link::BlockingUnit),
            Trace::Link(Link::BlockingUnit),
            Trace::ReferenceOther
        ]
    );
    let mut h = Mock::default().answer(Trace::Linked(LinkedUnit::Holder), 0, 0, 6);
    set_holder(&mut h, UnitHandle::from_u64(U), UnitHandle::from_raw(6), sim_world);
    assert_eq!(h.log.len(), 1);
    let mut h = Mock::default().answer(Trace::Read(Query::FindHeld(None)), 7, 0, 2);
    assert!(release_held(&mut h, UnitHandle::from_u64(U), UnitHandle::from_raw(7), sim_world));
    assert!(h.asked(Trace::SetRemoveHeld, 0, 2));
}

#[test]
fn a_high_shot_uses_the_last_timer_and_does_not_write_to_a_replacement() {
    use crate::combat::world::ReloadSource;
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mReloadTime = 1250;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    unit.complex.mReloadTimer = 1;
    let (key, handle) = world.units_mut().insert(unit, false);
    assert!(Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::Expired, |_| panic!(
        "early table read"
    ))
    .is_none());
    world.units_mut().get_mut(key).unwrap().complex.mReloadTimer = 0;
    let first =
        Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::Expired, |_| (0.5, 1.5)).unwrap();
    assert_eq!(first.time, 1250);
    let seed = world.gameplay_seed();
    let timer = first.sampled(0.25);
    assert_eq!(timer.timer, 938);
    assert_eq!(world.gameplay_seed(), seed);
    Change::ReloadTimer { owner: timer.owner, timer: 1001 }.apply(&mut world, UnitHandle::from_u64(handle));
    let second =
        Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::HighShot, |_| panic!("cached"))
            .unwrap();
    assert_eq!(second.time, 1502);
    world.units_mut().remove(key);
    let (replacement, next) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    Change::ReloadTimer { owner: second.owner, timer: 888 }.apply(&mut world, UnitHandle::from_u64(next));
    assert_eq!(world.units().get(replacement).unwrap().complex.mReloadTimer, 0);
}

#[test]
fn reload_limits_come_from_the_acting_world() {
    use crate::combat::world::ReloadSource;
    use crate::units::step::UnitStep;
    use ee_data::{tables::SimulationData, world_constants::EEWorldConstant};

    fn world_with_limits(min: f32, max: f32) -> crate::World {
        let row = EEWorldConstant::kWorldReloadTimeRandomRange as usize;
        let mut data = SimulationData::default();
        data.world_entries.resize(row + 1, Default::default());
        data.world_entries[row].mFloatValue = min;
        data.world_entries[row].mFloatValue2 = max;
        let mut world = crate::World::new();
        world.install_data(std::sync::Arc::new(data));
        world
    }

    let mut first = world_with_limits(0.5, 1.5);
    let mut second = world_with_limits(0.75, 1.25);
    let read = |world: &mut crate::World| {
        Reload::prepare(&mut UnitStep::new(world, U, false), ReloadSource::Goal(100), Reload::range).unwrap().limits
    };
    assert_eq!(read(&mut first), (0.5, 1.5));
    assert_eq!(read(&mut second), (0.75, 1.25));
    assert_eq!(read(&mut first), (0.5, 1.5));
}

#[test]
fn the_reload_range_is_read_once() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    assert_eq!(world.reload_range, None);
    world.restore_gameplay_seed(37);
    let mut expected = ee_base::random::RandomStream::default();
    expected.set_seed(37);
    let mut h = Mock::default().answer(Trace::ReloadRange, 0, 0, bits(0.5)).answer(Trace::ReloadRange, 0, 1, bits(1.5));
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for _ in 0..2 {
        let timer = Reload::prepare(
            &mut crate::units::step::UnitStep::new(&mut world, handle, false),
            crate::combat::world::ReloadSource::Goal(100),
            |_| h.reload_range(UnitHandle::from_u64(U), sim_world),
        )
        .unwrap()
        .sampled(world.draw());
        assert!(timer.commit(&mut crate::units::step::UnitStep::retained(&mut world, key)).is_none());
        let expected_time = ee_base::math::um::lrintf((expected.generate() + 0.5) * 100.);
        assert_eq!(world.units().get(key).unwrap().complex.mReloadTimer, expected_time);
    }
    assert_eq!(h.count(Trace::ReloadRange), 2);
    assert_eq!(world.gameplay_seed(), expected.seed());
}

#[test]
fn absent_effect_is_distinct_from_an_invisible_matching_effect() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert_eq!(get_effect(&mut h, UnitHandle::from_u64(U), 2, sim_world), None);
    assert_eq!(get_effect(&mut h, UnitHandle::from_u64(U), 1, sim_world), Some(42));
    assert_eq!(get_effect(&mut h, UnitHandle::from_u64(U), 3, sim_world), Some(0));
    assert_eq!(h.templates, [1, 2, 3, 1, 1, 2]);
}

#[test]
fn clearing_contacts_survives_recursive_releases_on_both_sides() {
    let sim_world = &mut crate::World::new();
    use crate::world::unit::Unit;
    struct Contacts {
        units: BTreeMap<u64, Unit>,
        released: Vec<(u64, u64)>,
    }

    impl CuHost for Contacts {
        fn take_contacts(&mut self, unit: Option<UnitHandle>) -> Vec<Option<UnitHandle>> {
            let contacts = self.units.get_mut(&UnitHandle::opt_u64(unit)).unwrap().take_contacts();
            contacts.into_iter().map(UnitHandle::from_u64).collect()
        }

        fn record(
            &mut self,
            op: Trace,
            unit: Option<UnitHandle>,
            other: u64,
            _: i64,
            _: i64,
            _: &mut [f32; 4],
            _sim_world: &crate::World,
        ) -> i64 {
            let unit = UnitHandle::opt_u64(unit);
            match op {
                Trace::SetRemoveContact => return i64::from(self.units.get_mut(&unit).unwrap().remove_contact(other)),
                Trace::Dereference => {
                    self.released.push((unit, other));
                    if self.released.len() == 1 {
                        // The reciprocal release re-enters this unit and then clears a pending peer.
                        let sim_world = &mut crate::World::new();
                        clear_contacts(self, UnitHandle::from_u64(U), sim_world);
                        clear_contacts(self, UnitHandle::from_raw(3), sim_world);
                        self.units.get_mut(&U).unwrap().add_contact_head(4);
                    }
                }
                _ => panic!("unexpected contact operation {op:?}"),
            }
            0
        }
    }

    let mut h = Contacts { units: (1..=4).map(|id| (id, Unit::new(true))).collect(), released: Vec::new() };
    for peer in [3, 2] {
        h.units.get_mut(&U).unwrap().add_contact_head(peer);
        h.units.get_mut(&peer).unwrap().add_contact_head(U);
    }
    clear_contacts(&mut h, UnitHandle::from_u64(U), sim_world);
    assert_eq!(h.released, [(2, U), (3, U), (U, 2), (U, 3)]);
    assert!(h.units[&2].contacts().is_empty());
    assert!(h.units[&3].contacts().is_empty());
    assert_eq!(h.units[&U].contacts(), &[4]);
    // A one-sided contact only releases its own reference.
    clear_contacts(&mut h, UnitHandle::from_u64(U), sim_world);
    assert_eq!(&h.released[4..], &[(U, 4)]);
}

#[test]
fn detaching_contacts_unlinks_only_the_first_peer_before_releases() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (id, handle) = insert();
    let (a, first) = insert();
    let (b, next) = insert();
    for (key, peer) in [(b, next), (a, first)] {
        world.units_mut().get_mut(id).unwrap().add_contact_head(peer);
        world.units_mut().get_mut(key).unwrap().add_contact_head(handle);
    }
    world.units_mut().get_mut(id).unwrap().add_contact_head(0);
    // It is allocated but not linked in a player ID bucket. A stale
    // saved contact must leave both sides intact for the normal drain.
    assert!(UnitStep::new(&mut world, handle, false).detach_loaded_contacts(42).is_none());
    let mut batch = UnitStep::new(&mut world, handle, false).detach_contacts().unwrap();
    assert_eq!((batch.first, batch.reciprocal), (UnitHandle::from_u64(first), true));
    assert_eq!(batch.pending.as_slice(), &[UnitHandle::from_u64(next)]);
    assert!(world.units().get(a).unwrap().contacts().is_empty());
    assert_eq!(world.units().get(b).unwrap().contacts(), &[handle]);
    assert!(UnitStep::new(&mut world, handle, false).detach_contacts().is_none());
    world.units_mut().set_holders(id, 2);
    world.units_mut().set_holders(a, 1);
    world.units_mut().set_holders(b, 2);
    assert_eq!(batch.advance(&mut world, UnitHandle::from_u64(handle)).unwrap().unit, UnitHandle::from_u64(first));
    assert_eq!(world.units().get(b).unwrap().contacts(), &[handle]);
    // The first destructor removes the reciprocal link to the second peer.
    assert!(world.units_mut().get_mut(b).unwrap().remove_contact(handle));
    assert!(batch.advance(&mut world, UnitHandle::from_u64(handle)).is_none());
    assert_eq!(world.units().holders(id), Some(1));
    assert_eq!(world.units().holders(b), Some(1));
}

#[test]
fn production_reset_releases_before_removal_and_checks_again() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().sequence(Trace::Read(Query::TargetCount), 0, 0, &[2, 1, 0]);
    clear_production(&mut h, UnitHandle::from_u64(U), sim_world);
    assert_eq!(
        h.ops(),
        [
            Trace::SetClearQueue,
            Trace::Read(Query::TargetCount),
            Trace::CitizenFrontDereference,
            Trace::SetRemoveTarget,
            Trace::Read(Query::TargetCount),
            Trace::CitizenFrontDereference,
            Trace::SetRemoveTarget,
            Trace::Read(Query::TargetCount),
            Trace::SetClearShiftQueued
        ]
    );
}

#[test]
fn build_target_drain_preserves_production_unless_reset_and_skips_retired_links() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let (target, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.complex.mBuildQueue.push(Default::default());
    builder.complex.mCitizenBuildQueue.extend([Some(target), Some(target)]);
    builder.complex.mHasShiftQueuedBuild = true;
    let (id, b) = w.units_mut().insert(builder, true);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::Start), Some(UnitHandle::from_u64(handle)));
    let cx = &w.units().get(id).unwrap().complex;
    assert_eq!(cx.mBuildQueue.len(), 1);
    assert_eq!(cx.mCitizenBuildQueue.len(), 2);
    assert!(cx.mHasShiftQueuedBuild);
    w.units_mut().remove(target);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::RemoveFront), Some(None));
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::RemoveFront), None);
    assert!(!w.units().get(id).unwrap().complex.mHasShiftQueuedBuild);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::ResetProduction), None);
    assert!(w.units().get(id).unwrap().complex.mBuildQueue.is_empty());
}

#[test]
fn borrowed_growth_caps_a_small_sphere_but_preserves_nan_and_missing_spheres() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let key = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mInnerCollisionSphere = 0.25;
    world.unit_classes_mut().insert(key, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mCollisionRadius = 3.;
    let (id, handle) = world.units_mut().insert(unit, true);
    UnitStep::new(&mut world, handle, false).grow(0.1);
    assert_eq!(world.units().get(id).unwrap().complex.mCollisionRadius, 3.);
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(key);
    UnitStep::new(&mut world, handle, false).grow(0.1);
    assert_eq!(world.units().get(id).unwrap().complex.mCollisionRadius, 0.05);
    UnitStep::new(&mut world, handle, false).grow(f32::NAN);
    assert!(world.units().get(id).unwrap().complex.mCollisionRadius.is_nan());
    UnitStep::new(&mut world, handle, false).grow(1.25);
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.mGrowth, cx.mCollisionRadius), (1.25, 0.25));
}

#[test]
fn detach_held_removes_one_slot_and_releases_only_on_a_match() {
    use crate::units::step::UnitStep;
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (owner, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (held, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.mHeldUnits = vec![Some(held), None, Some(held)];
    w.units_mut().get_mut(held).unwrap().complex.mHolder = Some(owner);
    w.units_mut().set_holders(held, 3);
    let (removed, pending) = UnitStep::new(&mut w, unit, false).detach_held(None);
    assert!(removed && pending.is_none());
    assert_eq!(w.units().get(owner).unwrap().complex.mHeldUnits, vec![None, Some(held)]);
    assert!(UnitStep::new(&mut w, unit, false).detach_held(Some(UnitHandle::from_u64(handle))).0);
    assert!(!UnitStep::new(&mut w, unit, false).detach_held(None).0);
    assert_eq!(w.units().get(held).unwrap().reference_count, 1);
}

#[test]
fn held_units_recheck_the_slot_after_clearing_a_reciprocal_link() {
    use crate::world::Unit;
    let mut w = crate::World::new();
    let mut insert = || w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (owner, holder) = insert();
    let (a, first) = insert();
    let (b, _) = insert();
    let (c, replacement) = insert();
    let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
    cx.mHeldUnits = vec![Some(a), None, Some(b)];
    cx.mFireEffect.mValue = 23;
    w.units_mut().get_mut(b).unwrap().complex.mHolder = Some(owner);
    let pending = HeldRelease::next(&mut w, owner, usize::MAX, true).unwrap();
    assert_eq!((pending.before, pending.release.unit, pending.reciprocal), (2, UnitHandle::from_u64(holder), Some(b)));
    w.units_mut().get_mut(owner).unwrap().complex.mHeldUnits[2] = Some(c);
    let pending = HeldRelease::advance(&mut w, owner, pending.before, pending.reciprocal, true).unwrap();
    assert_eq!(pending.release.unit, UnitHandle::from_u64(replacement));
    assert_eq!(pending.reciprocal, None);
    assert!(w.units().get(b).unwrap().complex.mHolder.is_none());
    let pending = HeldRelease::next(&mut w, owner, pending.before, true).unwrap();
    assert_eq!((pending.before, pending.release.unit, pending.reciprocal), (0, UnitHandle::from_u64(first), None));
    assert_eq!(w.units().get(owner).unwrap().complex.mFireEffect.mValue, 23);
    assert!(HeldRelease::next(&mut w, owner, pending.before, true).is_none());
    let cx = &w.units().get(owner).unwrap().complex;
    assert!(cx.mHeldUnits.is_empty());
    assert_eq!(cx.mFireEffect.mValue, 0);
}

#[test]
fn a_replacement_unit_in_the_same_slot_is_never_released() {
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (owner, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (held, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.mHeldUnits.push(Some(held));
    w.units_mut().get_mut(held).unwrap().complex.mHolder = Some(owner);
    let pending = HeldRelease::next(&mut w, owner, usize::MAX, false).unwrap();
    w.units_mut().remove(held);
    let mut u = Box::new(Unit::new(true));
    u.complex.mHolder = Some(owner);
    let (next, _) = w.units_mut().insert(u, true);
    assert_ne!(next, held);
    assert!(HeldRelease::advance(&mut w, owner, pending.before, pending.reciprocal, false).is_none());
    assert_eq!(w.units().get(next).unwrap().complex.mHolder, Some(owner));
    w.units_mut().remove(owner);
    let mut replacement = Box::new(Unit::new(true));
    replacement.complex.mHeldUnits = vec![Some(next)];
    let (id, _) = w.units_mut().insert(replacement, true);
    assert!(HeldRelease::next(&mut w, owner, 0, true).is_none());
    assert_eq!(w.units().get(id).unwrap().complex.mHeldUnits, [Some(next)]);
}

#[test]
fn held_and_build_drains_only_suspend_at_destructors() {
    use crate::world::Unit;
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let (owner, builder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (held, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (last, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().set_holders(owner, 2);
    w.units_mut().set_holders(held, 3);
    w.units_mut().get_mut(held).unwrap().complex.mHolder = Some(owner);
    let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
    cx.mHeldUnits = vec![None, Some(held)];
    cx.mCitizenBuildQueue = vec![Some(held), None, Some(last)];
    cx.mHasShiftQueuedBuild = true;
    assert!(HeldRelease::next(&mut w, owner, usize::MAX, false).is_none());
    assert_eq!(w.units().get(owner).unwrap().reference_count, 1);
    assert!(w.units().get(owner).unwrap().complex.mHeldUnits.is_empty());
    assert!(w.units().get(held).unwrap().complex.mHolder.is_none());
    assert_eq!(w.units().get(held).unwrap().reference_count, 2);
    let mut drain =
        BuildDrain { builder: Some(builder.into()), action: TargetDrain::Clear(BuildQueueStep::Start), original: None };
    let Continue(Pause::Release(pending)) = drain.advance(&mut w) else { panic!() };
    assert_eq!(pending.unit, UnitHandle::from_u64(handle));
    assert_eq!(w.units().get(held).unwrap().reference_count, 1);
    assert_eq!(w.units().get(owner).unwrap().complex.mCitizenBuildQueue, [Some(last)]);
    // A recursive clear may empty the queue during destruction.
    w.units_mut().get_mut(owner).unwrap().complex.mCitizenBuildQueue.clear();
    assert!(matches!(drain.advance(&mut w),Break(result) if result==UnitHandle::from_u64(builder)));
    assert!(!w.units().get(owner).unwrap().complex.mHasShiftQueuedBuild);
}

#[test]
fn nearest_town_reads_the_owners_hulls_in_order_and_preserves_missing_areas() {
    use super::super::{cu_records::RecordQuery, player_lists::PlayerList};
    use crate::astar::{area_ops::GeometryCapture, hull::EeHullPoint};
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    let mut town = |x| {
        let owner_handle = world.name_player(&mut player);
        let handle = world.towns_mut().alloc_town(owner_handle).1;
        let p = EeHullPoint::new;
        world.towns_mut().get_mut(handle).unwrap().area.area.set_hull(&[p(x, 0), p(x + 4, 0), p(x + 4, 4), p(x, 4)]);
        handle
    };
    let (first, second) = (town(1).raw_u64(), town(9).raw_u64());
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap()[PlayerList::Towns].extend([first, second, 999]);
    world.set_player(id, player);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mPlayer = Some(id);
    let (key, handle) = world.units_mut().insert(source, true);
    use crate::units::{patrol_group::EeUnitsPatrolGroup, unit_queries::UnitQueries};
    let mut point = Box::new(crate::world::Unit::new(true));
    point.rts.mUnitID = 77;
    let point = world.units_mut().insert(point, false).1;
    let route = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    world.towns_mut().get_mut(first).unwrap().town.mPatrolGroup = Some(route);
    world.unit_ids.register(5, handle as usize);
    for (x, y, expected) in [(7, 2, first), (8, 2, second), (11, 2, second), (0, 0, 999)] {
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.mTileX = x;
        unit.rts.mTileY = y;
        for capture in [GeometryCapture::Suppressed, GeometryCapture::TopLevel] {
            assert_eq!(
                NearestTown(capture).resolve(&world, UnitHandle::from_u64(handle)),
                crate::ids::TownHandle::from_u64(expected)
            );
            assert_eq!(
                UnitQueries::order(5).resolve(&world).town_patrol_point(capture),
                (expected == first).then_some(77)
            );
        }
    }
}

#[test]
fn popping_targets_observes_stale_links_and_does_not_clear_the_shift_flag() {
    use super::super::step::UnitStep;
    let mut world = crate::World::new();
    let (dead, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (live, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(live).unwrap().rts.mIsValid = true;
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.complex.mCitizenBuildQueue.extend([Some(dead), Some(live)]);
    builder.complex.mHasShiftQueuedBuild = true;
    let (key, source) = world.units_mut().insert(builder, true);
    world.units_mut().remove(dead);
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), Some((None, false)));
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), Some((UnitHandle::from_u64(target), true)));
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), None);
    assert!(world.units().get(key).unwrap().complex.mHasShiftQueuedBuild);
}

#[test]
fn effect_rebuild_uses_the_current_upgrade_after_each_installation() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mAreaEffectTemplates = [-1, 4, 1, 2];
    let first = world.register_upgrade(stats);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.unit.mStats = crate::ids::StatsHandle::from_raw(first as usize);
    source.complex.mNumAreaEffects = 99;
    let (id, unit) = world.units_mut().insert(source, true);
    let mut slots = 0..4;
    assert_eq!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 4);
    assert_eq!(world.units().get(id).unwrap().complex.mNumAreaEffects, 0);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mAreaEffectTemplates = [10, 11, 0, 9];
    let replacement = world.register_upgrade(stats);
    world.units_mut().get_mut(id).unwrap().unit.mStats = crate::ids::StatsHandle::from_raw(replacement as usize);
    assert_eq!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 9);
    assert_eq!(world.units().get(id).unwrap().complex.mNumAreaEffects, 1);
    assert!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).is_none());
    assert_eq!(world.units().get(id).unwrap().complex.mNumAreaEffects, 2);
}

#[test]
fn effect_count_updates_follow_each_install_before_resuming_the_scan() {
    let sim_world = &mut crate::World::new();
    let mut host = Mock::default().answer(Trace::StatsAreaTemplate, 0, 2, 8);
    make_area_effects(&mut host, UnitHandle::from_u64(U), sim_world);
    assert_eq!(
        host.ops(),
        [
            Trace::ClearGenerated,
            Trace::SetResetEffectCount,
            Trace::StatsAreaTemplate,
            Trace::StatsAreaTemplate,
            Trace::StatsAreaTemplate,
            Trace::CreateAreaEffect,
            Trace::AddGeneratedEffect,
            Trace::EffectDereference,
            Trace::SetCountEffect,
            Trace::StatsAreaTemplate,
        ]
    );
}

#[test]
fn effect_destruction_is_queued_before_the_handle_is_cleared() {
    use crate::world::{effects::EffectHandle, outputs::Output};
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.mHealEffect.mValue = 17;
    u.complex.mFireEffect.mValue = 0;
    let (_, unit) = world.units_mut().insert(u, false);
    assert!(!AttachedEffect::Fire.enqueue_release(&mut world, UnitHandle::from_u64(unit)));
    assert!(AttachedEffect::Heal.enqueue_release(&mut world, UnitHandle::from_u64(unit)));
    assert_eq!(world.take_outputs().unwrap(), [Output::DestroyEffect(EffectHandle(17))]);
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.mHealEffect.mValue, 17);
}

#[test]
fn attached_graphics_use_distinct_empty_handles() {
    use crate::world::effects::EffectHandle;
    let mut unit = crate::world::Unit::new(true);
    for (value, fire, other) in [
        (0, None, Some(EffectHandle(0))),
        (u32::MAX, Some(EffectHandle(u32::MAX)), None),
        (17, Some(EffectHandle(17)), Some(EffectHandle(17))),
    ] {
        unit.complex.mHealEffect.mValue = value;
        unit.complex.mConversionEffect.mValue = value;
        unit.complex.mFireEffect.mValue = value;
        assert_eq!(AttachedEffect::Heal.handle(&unit), other);
        assert_eq!(AttachedEffect::Conversion.handle(&unit), other);
        assert_eq!(AttachedEffect::Fire.handle(&unit), fire);
    }
}

#[test]
fn continent_checks_defer_flight_with_the_targets_current_tile() {
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    w.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.mUnitClass = Some(class);
    let (_, actor) = w.units_mut().insert(u, true);
    let mut target = Box::new(crate::world::Unit::new(true));
    target.rts.mTileX = 5;
    target.rts.mTileY = 7;
    let (_, other) = w.units_mut().insert(target, true);
    w.class_mut(class).unwrap().fields.mDomains = MOVEMENT_AIR as u8;
    assert_eq!(
        Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(other)),
        Continent::Flight((5, 7))
    );
    w.class_mut(class).unwrap().fields.mDomains = 0;
    assert_eq!(
        Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(other)),
        Continent::Different(false)
    );
    assert!(different_planet(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(other)));
}

#[test]
fn installed_space_targets_follow_surface_regions_and_the_docks_assigned_planet() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
    use crate::ids::ClassId;
    use crate::world::{Map, Unit, UnitClass};
    let mut w = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 8;
    map.terrain.create_flat_mesh(4, 4);
    map.terrain.set_is_space(4, 3, true);
    map.reserve_tiles(2);
    map.reset_grid(64);
    for y in [2, 4] {
        let (idx, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(4, y, Some(idx));
    }
    w.install_map(map);
    let mut cm = EeAStarCmRecord::new();
    cm.width = 8;
    cm.height = 8;
    let mut ids = vec![0; 64];
    let mut areas = vec![None];
    let mut subs = vec![None];
    for (index, y) in [(1, 2), (2, 4)] {
        let (id, area) = w.areas_mut().alloc(Table::PathAreas);
        let rec = &mut w.areas_mut().path_area_mut(id).unwrap().rec;
        rec.id = index;
        rec.surface_region = index + 4;
        let (_, sub) = w.areas_mut().alloc(Table::PathSubSectors);
        let rec = &mut w.areas_mut().sub_mut(sub).unwrap().rec;
        rec.path_area_id = index;
        rec.is_stale = false;
        ids[4 * 8 + y] = index;
        areas.push(Some(area));
        subs.push(Some(sub));
    }
    cm.sub_sector_ids = Some(ids.into());
    cm.tables_mut().tables[Table::PathAreas as usize] = areas;
    cm.tables_mut().tables[Table::PathSubSectors as usize] = subs;
    let mut add = |id, y| {
        let class = ClassId::new(id);
        w.unit_classes_mut().insert(class, UnitClass::new());
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = 4;
        unit.rts.mTileY = y;
        unit.unit.mUnitClass = Some(class);
        let (key, h) = w.units_mut().insert(unit, false);
        w.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        (key, h)
    };
    let (_, actor) = add(1, 2);
    let (key, target) = add(2, 4);
    w.set_standalone_rate(2, 1.);
    assert_eq!(
        Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(target)),
        Continent::Different(false)
    );
    crate::astar::pm::install_standalone(&mut w, cm);
    assert_eq!(
        Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(target)),
        Continent::Different(true)
    );
    w.class_mut(ClassId::new(2)).unwrap().fields.mUnitType = UNIT_TYPE_SPACE_DOCK as u32;
    for planet in [5, 6] {
        w.units_mut().get_mut(key).unwrap().complex.mPlanetID = planet;
        assert_eq!(
            Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(target)),
            Continent::Different(planet != 5)
        );
    }
    w.class_mut(ClassId::new(1)).unwrap().fields.mDomains = MOVEMENT_SPACE as u8;
    assert_eq!(
        Continent::target(&w, UnitHandle::from_u64(actor), UnitHandle::from_u64(target)),
        Continent::Different(false)
    );
}

#[test]
fn tile_reach_uses_the_current_class_and_tile_before_attachment() {
    use crate::ids::ClassId;
    let mut world = crate::World::new();
    let key = ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mIsMelee = true;
    class.fields.mTileSize = 2;
    world.unit_classes_mut().insert(key, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(key);
    unit.rts.mTileX = 0;
    unit.rts.mTileY = 0;
    unit.physical_model.location.m[0][3] = 3.;
    unit.physical_model.location.m[1][3] = 4.;
    let (_, unit) = world.units_mut().insert(unit, true);
    let actor = crate::units::unit_queries::UnitQueries { unit, class: None };
    for at in [[0, 0], [2, 1], [2, 2]] {
        assert_eq!(TileReach::read(&actor.resolve(&world), at), TileReach::Melee(true));
    }
    for at in [[3, 1], [1_i64 << 32, 0]] {
        assert_eq!(TileReach::read(&actor.resolve(&world), at), TileReach::Melee(false));
    }
    world.class_mut(key).unwrap().fields.mIsMelee = false;
    assert_eq!(TileReach::read(&actor.resolve(&world), [0, 0]), TileReach::Ranged { range: 0., distance_squared: 25. });
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mSize = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(1.25).unwrap();
    map.set_grid_slot(1, 0, Some(index));
    world.install_map(map);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = CATEGORY_BOMB as u32;
    world.unit_classes_mut().insert(ClassId::new(2), class);
    world.class_mut(key).unwrap().links.mProjectileClass = Some(ClassId::new(2));
    assert_eq!(TileReach::read(&actor.resolve(&world), [1, 0]), TileReach::Ballistic([1., 0., 1.25]));
    assert_eq!(TileReach::read(&actor.resolve(&world), [-1, 0]), TileReach::Ballistic([0.; 3]));
    world.units_mut().remove_by_handle(unit);
    assert_eq!(TileReach::read(&actor.resolve(&world), [3, 4]), TileReach::Ranged { range: 0., distance_squared: 25. });
}

#[test]
fn squadron_queues_use_the_current_unit_owner_at_the_start_of_each_order() {
    use crate::units::cu_records::RecordQuery;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::default());
    let player = world.player_handle(slot);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mPlayer = Some(slot);
    let (id, handle) = world.units_mut().insert(unit, false);
    assert_eq!(SquadronQueues.resolve(&world, UnitHandle::from_u64(handle)), 1..=3);
    let power = crate::tech_consts::EECivPowerID::kCivPowerParatroopers as i32;
    crate::units::player_civ::grant_for_test(&mut world, PlayerHandle::from_u64(player).unwrap(), power);
    let queues = SquadronQueues.resolve(&world, UnitHandle::from_u64(handle));
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = None;
    assert_eq!(queues, 1..=4);
    assert_eq!(SquadronQueues.resolve(&world, UnitHandle::from_u64(handle)), 1..=3);
}

#[test]
fn last_attack_reads_the_current_goal_and_keeps_the_ground_radius_boundary() {
    use crate::unit_ids::EEUnitGoalKind as K;
    use crate::units::cu_records::{LastAttack, RecordQuery, Threat};
    use crate::world::{GoalKind, Unit, UnitClassUpgrade};

    let mut world = crate::World::new();
    let ground = world.goals_mut().alloc(K::kGoalAttackGround as u8, true, 0);
    world.goals_mut().set_kind_state(
        ground,
        GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal {
            target: [1.0_f32, 2.0, 99.0].map(f32::to_bits),
        }),
    );
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mAreaEffect = 5.0;
    let mut attacker = Box::new(Unit::new(true));
    attacker.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    attacker.complex.mGoalState = Some(ground);
    let (key, last) = world.units_mut().insert(attacker, false);
    let mut defender = Box::new(Unit::new(true));
    defender.complex.mLastAttacker = Some(key);
    defender.physical_model.location.m[0][3] = 4.0;
    defender.physical_model.location.m[1][3] = 6.0;
    let (id, unit) = world.units_mut().insert(defender, false);
    assert_eq!(
        LastAttack.resolve(&world, UnitHandle::from_u64(unit)),
        Threat::Ground(UnitHandle::fixture(last as usize))
    );
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[1][3] = 6.1;
    assert_eq!(LastAttack.resolve(&world, UnitHandle::from_u64(unit)), Threat::Forget);

    world.goals_mut().remove(ground);
    let direct = world.goals_mut().alloc(K::kGoalAttackUnit as u8, true, 0);
    world.goals_mut().set_kind_state(
        direct,
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: UnitHandle::from_u64(unit),
            ..Default::default()
        }),
    );
    assert_eq!(LastAttack.resolve(&world, UnitHandle::from_u64(unit)), Threat::Forget);
    world.units_mut().get_mut(key).unwrap().complex.mGoalState = Some(direct);
    assert_eq!(
        LastAttack.resolve(&world, UnitHandle::from_u64(unit)),
        Threat::Direct(UnitHandle::fixture(last as usize))
    );
    world.units_mut().get_mut(id).unwrap().complex.mLastAttacker = None;
    assert_eq!(LastAttack.resolve(&world, UnitHandle::from_u64(unit)), Threat::None);
}

#[test]
fn delete_permission_uses_the_live_flag_without_a_citizen_tree() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert!(!can_delete(&world, None));
    world.units_mut().get_mut(key).unwrap().complex.mIsDeletable = true;
    assert!(can_delete(&world, UnitHandle::from_u64(unit)));
    world.units_mut().get_mut(key).unwrap().complex.mIsDeletable = false;
    assert!(!can_delete(&world, UnitHandle::from_u64(unit)));
}

#[test]
fn pop_suspends_after_unlinking_a_dead_target_and_rechecks_the_front() {
    use crate::world::Unit;
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let (owner, builder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (dead, first) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(dead).unwrap().rts.mIsValid = false;
    let (live, second) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(live).unwrap().rts.mIsValid = true;
    w.units_mut().set_holders(live, 2);
    let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
    cx.mCitizenBuildQueue = vec![None, Some(dead)];
    cx.mHasShiftQueuedBuild = true;
    let mut drain = BuildDrain { builder: Some(builder.into()), action: TargetDrain::Pop, original: None };
    let Continue(Pause::Release(last)) = drain.advance(&mut w) else { panic!() };
    assert_eq!(last.unit, UnitHandle::from_u64(first));
    let queue = &mut w.units_mut().get_mut(owner).unwrap().complex.mCitizenBuildQueue;
    assert!(queue.is_empty());
    queue.push(Some(live));
    assert!(matches!(drain.advance(&mut w),Break(result) if result==UnitHandle::from_u64(second)));
    assert_eq!(w.units().get(live).unwrap().reference_count, 1);
    assert!(w.units().get(owner).unwrap().complex.mHasShiftQueuedBuild);
}

#[test]
fn invalidate_releases_child_then_parent_before_clearing_the_link() {
    use crate::{units::step::UnitStep, world::Unit};
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let (owner, parent) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (child, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.mHeldUnits.push(Some(child));
    w.units_mut().get_mut(child).unwrap().complex.mHolder = Some(owner);
    let cleanup = HolderCleanup::Invalidate;
    let Continue((key, phase, last)) = cleanup.advance(UnitStep::for_tick(&mut w, unit), HolderPhase::Start) else {
        panic!("child release")
    };
    assert_eq!(last.unit, UnitHandle::from_u64(unit));
    assert!(w.units().get(owner).unwrap().complex.mHeldUnits.is_empty());
    assert_eq!(w.units().get(child).unwrap().complex.mHolder, Some(owner));
    let Continue((key, phase, last)) = cleanup.advance(UnitStep::retained(&mut w, key), phase) else {
        panic!("parent release")
    };
    assert_eq!(last.unit, UnitHandle::from_u64(parent));
    assert_eq!(w.units().get(child).unwrap().complex.mHolder, Some(owner));
    assert!(matches!(cleanup.advance(UnitStep::retained(&mut w, key), phase), Break(false)));
    assert!(w.units().get(child).unwrap().complex.mHolder.is_none());
}

#[test]
fn ordinary_holder_cleanup_runs_to_completion_in_one_borrow() {
    use crate::{units::step::UnitStep, world::Unit};
    use std::ops::ControlFlow::Break;
    let mut w = crate::World::new();
    let (owner, parent) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (child, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().set_holders(owner, 2);
    w.units_mut().set_holders(child, 2);
    w.units_mut().get_mut(owner).unwrap().complex.mHeldUnits.push(Some(child));
    let cx = &mut w.units_mut().get_mut(child).unwrap().complex;
    cx.mHolder = Some(owner);
    cx.mGarrisonCount = 3;
    assert!(matches!(HolderCleanup::Death.advance(UnitStep::for_tick(&mut w, unit), HolderPhase::Start), Break(false)));
    let row = w.units().get(child).unwrap();
    assert_eq!(row.complex.mGarrisonCount, 0);
    assert!(row.complex.mHolder.is_none());
    assert_eq!(row.reference_count, 1);
    assert_eq!(w.units().get(owner).unwrap().reference_count, 1);
    w.units_mut().get_mut(owner).unwrap().complex.mFireEffect.mValue = 42;
    let phase = HolderPhase::Children { before: usize::MAX, reciprocal: None };
    assert!(matches!(HolderCleanup::Reset.advance(UnitStep::for_tick(&mut w, parent), phase), Break(false)));
    assert_eq!(w.units().get(owner).unwrap().complex.mFireEffect.mValue, 0);
}

#[test]
fn growth_transfer_waits_for_destruction_and_never_adopts_reused_endpoints() {
    use crate::units::step::UnitStep;
    for recycle in [None, Some(false), Some(true)] {
        let mut world = crate::World::new();
        let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (child, young) = add();
        let (old, previous) = add();
        let (parent, next) = add();
        world.units_mut().get_mut(child).unwrap().complex.mHolder = Some(old);
        let (pending, last) =
            PendingLink::hold(UnitStep::new(&mut world, young, false), UnitHandle::from_u64(next)).unwrap();
        assert_eq!(last.unit, UnitHandle::from_u64(previous));
        assert_eq!(world.units().get(child).unwrap().complex.mHolder, Some(old));
        assert_eq!(world.units().holders(child), Some(2));
        assert!(world.units().get(parent).unwrap().complex.mHeldUnits.is_empty());
        world.units_mut().remove(old).unwrap();
        if let Some(recycle_child) = recycle {
            let id = if recycle_child { child } else { parent };
            let removed = world.units_mut().remove(id).unwrap();
            let (replacement, handle) = world.units_mut().insert(removed.unit, false);
            assert_ne!(replacement, id);
            assert_eq!(handle, if recycle_child { young } else { next });
        }
        pending.finish(UnitStep::new(&mut world, young, false));
        let holder = world.units().get_by_handle(next).unwrap();
        let linked = world.units().get_by_handle(young).unwrap().complex.mHolder;
        if recycle.is_some() {
            assert_eq!(linked, Some(old));
            assert!(holder.complex.mHeldUnits.is_empty());
            assert_eq!(holder.reference_count, 1);
        } else {
            assert_eq!(linked, Some(parent));
            assert_eq!(holder.complex.mHeldUnits, [Some(child)]);
            assert_eq!(holder.reference_count, 2);
        }
    }
}

#[test]
fn holding_again_adds_a_growth_reference_without_releasing_the_parent() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (child, young) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (parent, holder) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for _ in 0..2 {
        assert!(PendingLink::hold(UnitStep::for_tick(&mut world, young), UnitHandle::from_u64(holder)).is_none());
    }
    assert_eq!(world.units().holders(parent), Some(2));
    assert_eq!(world.units().holders(child), Some(3));
    assert_eq!(world.units().get(parent).unwrap().complex.mHeldUnits, [Some(child), Some(child)]);
}

#[test]
fn effect_cleanup_keeps_each_list_visible_until_its_release_returns() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let generated = world.area_effects.fixture_healing(1);
    let affecting = world.area_effects.fixture_healing(2);
    world.units_mut().get_mut(id).unwrap().complex.mAreaEffects.items.push(generated);
    let mut copy = UnitEffects::copy_source(UnitHandle::from_u64(unit));
    let Some(EffectWork::Release(links)) = copy.advance(&mut world) else { panic!("generated first") };
    assert_eq!(links.items, [generated]);
    let fields = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(fields.mAreaEffects.items, [generated]);
    // Releasing the generated effect changed the affecting list.
    fields.mAffectingAreaEffects.items.push(affecting);
    let Some(EffectWork::Release(links)) = copy.advance(&mut world) else { panic!("affecting second") };
    assert_eq!(links.items, [affecting]);
    let fields = &world.units().get(id).unwrap().complex;
    assert!(fields.mAreaEffects.items.is_empty());
    assert_eq!(fields.mAffectingAreaEffects.items, [affecting]);
    assert!(copy.advance(&mut world).is_none());
    assert!(world.units().get(id).unwrap().complex.mAffectingAreaEffects.items.is_empty());

    // A death with no affecting entries reaches the generated list in this edit.
    world.units_mut().get_mut(id).unwrap().complex.mAreaEffects.items.push(generated);
    let mut death = UnitEffects::death(UnitHandle::from_u64(unit));
    let Some(EffectWork::Release(links)) = death.advance(&mut world) else { panic!("generated after strongest") };
    assert_eq!(links.items, [generated]);
    assert!(death.advance(&mut world).is_none());
    assert!(world.units().get(id).unwrap().complex.mAreaEffects.items.is_empty());
}

#[test]
fn final_upgrade_slot_counts_the_install_attempt_even_when_the_template_is_missing() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mAreaEffectTemplates = [0, 0, 0, 4];
    let mut source = Box::new(crate::world::Unit::new(true));
    source.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    let (id, unit) = world.units_mut().insert(source, false);
    let session = TestOwner(std::sync::Mutex::new(world));
    let owner: &dyn GameWorld = &session;
    let mut pass = UnitEffects::rebuild(UnitHandle::from_u64(unit));
    let install = owner.update(|w| pass.advance(w)).unwrap();
    install.deliver(owner, sim_world);
    assert!(owner.update(|w| pass.advance(w)).is_none());
    assert_eq!(owner.inspect(|w| w.units().get(id).unwrap().complex.mNumAreaEffects), 1);
}

#[test]
fn area_icon_retirement_requires_the_same_live_count_and_generation() {
    use super::PendingAreaIcon;
    let mut world = crate::World::new();
    let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for count in [0, u32::MAX, 1 << 31] {
        world.units_mut().get_mut(id).unwrap().complex.mNumAreaEffects = count;
        assert!(PendingAreaIcon::read(&world, id).is_none());
    }
    world.units_mut().get_mut(id).unwrap().complex.mNumAreaEffects = 2;
    let pending = PendingAreaIcon::read(&world, id).unwrap();
    let stale = PendingAreaIcon::read(&world, id).unwrap();
    pending.consume(&mut world);
    stale.consume(&mut world);
    assert_eq!(world.units().get(id).unwrap().complex.mNumAreaEffects, 1);
    let retired = PendingAreaIcon::read(&world, id).unwrap();
    let unit = world.units_mut().remove(id).unwrap().unit;
    let (next, _) = world.units_mut().insert(unit, false);
    retired.consume(&mut world);
    assert_eq!(world.units().get(next).unwrap().complex.mNumAreaEffects, 1);
    PendingAreaIcon::read(&world, next).unwrap().consume(&mut world);
    assert_eq!(world.units().get(next).unwrap().complex.mNumAreaEffects, 0);
}
