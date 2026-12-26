use super::*;
use crate::ids::{AreaEffectId, GoalId, UnitHandle};
use crate::tech_consts::EEAreaEffectKind;
use crate::unit_ids::EEUnitActionID;
use crate::units::cu_records::{ClassField, Link, LinkedUnit, Query, Trace};
use ee_data::known;
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c, f), its answer from `answers` keyed by (op, a, b) (0 else);
/// `sequences` answer each ask of (op, a, b) in turn.
#[derive(Default)]
struct Mock {
    world: Option<Box<crate::World>>,
    templates: Vec<u64>,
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
        kind: EEAreaEffectKind,
        _sim_world: &mut crate::World,
    ) -> Option<Option<crate::world::graphic_effects::GraphicEffectId>> {
        crate::units::cu_world::matching_graphic(
            (1..=4).filter_map(crate::ids::AreaEffectHandle::from_raw),
            kind,
            |effect| {
                self.templates.push(effect.raw());
                use EEAreaEffectKind::{kAreaEffectCalamityImmunity, kAreaEffectHealing};
                let (kind, graphic) = [
                    (None, 77),
                    (Some(kAreaEffectHealing), 42),
                    (Some(kAreaEffectCalamityImmunity), 0),
                    (Some(kAreaEffectCalamityImmunity), 99),
                ][effect.fixture_tag() - 1];
                (kind, crate::world::graphic_effects::GraphicEffectId::from_handle(graphic))
            },
        )
    }

    fn take_contacts(&mut self, unit: Option<UnitHandle>) -> Vec<UnitHandle> {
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

const U: UnitHandle = UnitHandle::fixture(1);

#[test]
fn the_condition_target_is_kept_while_it_attacks_in_reach() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::LastAttacker), 0, 0, 20)
        .answer(Trace::AttackGoalOf, 20, 0, 21)
        .answer(Trace::AttackTargetIsThis, 21, 0, 1)
        .answer(Trace::InReachOf, 20, 0, 1);
    assert_eq!(condition_target(&mut h, Some(U), sim_world), Some(UnitHandle::fixture(20)));
    assert_eq!(h.count(Trace::LineFromBlocked), 1);
    // out of reach: forgotten
    let mut h = Mock::default()
        .sequence(Trace::Linked(LinkedUnit::LastAttacker), 0, 0, &[20, 20, 0])
        .answer(Trace::AttackGoalOf, 20, 0, 21)
        .answer(Trace::AttackTargetIsThis, 21, 0, 1);
    assert_eq!(condition_target(&mut h, Some(U), sim_world), None);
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
    assert_eq!(condition_target(&mut h, Some(U), sim_world), Some(UnitHandle::fixture(20)));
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
    replace_unit(&mut h, Some(U), UnitHandle::from_u64(old), UnitHandle::from_u64(new), sim_world);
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
    replace_units(&mut h, Some(U), &[], sim_world);
    assert!(h.log.is_empty());
    let pairs = [(0, 10), (u64::MAX, 20), (30, 40)];
    let units = pairs.map(|(old, new)| (UnitHandle::from_u64(old), UnitHandle::from_u64(new)));
    replace_units(&mut h, Some(U), &units, sim_world);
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
        Some(U),
        &[
            (Some(UnitHandle::fixture(60)), Some(UnitHandle::fixture(70))),
            (Some(UnitHandle::fixture(60)), Some(UnitHandle::fixture(71))),
            (Some(UnitHandle::fixture(70)), Some(UnitHandle::fixture(72))),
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
    owner.rts.save_vis_map = true;
    owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    w.set_player(player, owner);
    let handle = w.player_key(player);
    let class = ClassId::new(1);
    let mut fields = UnitClass::new();
    fields.fields.tile_size = 1;
    w.unit_classes_mut().insert(class, fields);
    let mut u = Box::new(Unit::new(true));
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.rts.player = Some(player);
    u.unit.unit_class = Some(class);
    u.unit.hit_points = 5;
    u.complex.sight = 3.;
    let (key, unit) = w.units_mut().insert(u, true);
    let plan = |world: &crate::World, from, to| SightChange::Move { from, to }.plan(world, Some(unit));
    assert_eq!(
        plan(&w, Some((2, 3)), Some((4, 5))),
        Some(SightPlan::Circle { player: handle, path: [2.5, 3.5, 4.5, 5.5, 3.] })
    );
    w.class_mut(class).unwrap().fields.tile_size = 4;
    assert_eq!(
        plan(&w, Some((2, 3)), Some((4, 5))),
        Some(SightPlan::Circle { player: handle, path: [4., 5., 6., 7., 3.] })
    );
    assert_eq!(plan(&w, None, Some((4, 5))), Some(SightPlan::Footprint { at: Some((4, 5)), on: true, remove: None }));
    assert_eq!(plan(&w, Some((2, 3)), None), Some(SightPlan::Footprint { at: Some((2, 3)), on: false, remove: None }));
    w.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    assert_eq!(
        plan(&w, Some((2, 3)), Some((4, 5))),
        Some(SightPlan::Footprint { at: Some((4, 5)), on: true, remove: Some((2, 3)) })
    );
    w.sight_updates_enabled = false;
    assert_eq!(plan(&w, Some((2, 3)), Some((4, 5))), None);
    assert_eq!(
        SightChange::Toggle { at: Some((2, 3)), on: false }.plan(&w, Some(unit)),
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
        owner.rts.player_id = crate::ids::PlayerId::new(index).unwrap();
        owner.saved.enemies[2] = 1;
        world.set_player(player, owner);
        let class = ClassId::new(u16::from(index));
        world.unit_classes_mut().insert(class, UnitClass::new());
        let mut record = Box::new(Unit::new(true));
        record.rts.player = Some(player);
        record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        record.unit.unit_class = Some(class);
        record.unit.hit_points = 10;
        let (id, handle) = world.units_mut().insert(record, true);
        (id, handle, class)
    };
    let (gate, friend, gate_class) = add(1);
    let (_, enemy, other_class) = add(2);
    world.class_mut(gate_class).unwrap().fields.category = EEUnitCategory::kUnitCategoryGate;
    let command = crate::units::script::fixture_command(&mut world, EEUnitActionID::kActionClosed);
    world.units_mut().get_mut(gate).unwrap().complex.command = Some(command);
    let pass = |world: &crate::World, other| {
        is_passable_by(world, world.units().get(gate).unwrap(), world.class(gate_class), other)
    };
    assert!(pass(&world, Some(friend)));
    assert!(!pass(&world, Some(enemy)));
    assert!(!pass(&world, None));
    world.class_mut(other_class).unwrap().fields.unit_type = known::unit::X04_TROJAN_HORSE;
    assert!(pass(&world, Some(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.is_locked = true;
    assert!(!pass(&world, Some(friend)));
    assert!(pass(&world, Some(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.is_disabled = true;
    assert!(!pass(&world, Some(enemy)));
    world.units_mut().get_mut(gate).unwrap().complex.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    assert!(pass(&world, Some(enemy)));
    let class = world.class_mut(gate_class).unwrap();
    class.fields.category = EEUnitCategory::kUnitCategoryAmbient;
    class.fields.blocks_tile = true;
    assert!(!pass(&world, Some(friend)));
    world.units_mut().get_mut(gate).unwrap().complex.is_foundation = true;
    assert!(pass(&world, Some(friend)));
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
    assert!(can_reach_tile(&mut h, Some(U), 4, 4, sim_world));
    let mut h = Mock::default().answer(Trace::ReadFloat(FloatField::Range), 0, 0, bits(3.0)).answer(
        Trace::DistanceSquaredToTile,
        0,
        4,
        bits(9.5),
    );
    assert!(!can_reach_tile(&mut h, Some(U), 4, 4, sim_world));
    // a ballistic unit needs its pitch
    let mut h = Mock::default()
        .answer(Trace::Read(Query::ProjectileClass), 0, 0, 80)
        .answer(
            Trace::Read(Query::SelectedClass(None, ClassField::Category)),
            80,
            0,
            EEUnitCategory::kUnitCategoryBomb as i64,
        )
        .answer(Trace::BallisticPitch, 0, 0, 1);
    assert!(can_reach_tile(&mut h, Some(U), 4, 4, sim_world));
    assert!(h.log.iter().any(|e| e.0 == Trace::LineBlocked && e.2 == 4 && e.3 == 4));
}

#[test]
fn an_air_unit_is_on_another_continent_when_it_cannot_get_there() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock::default().answer(Trace::Read(Query::Class(ClassField::Domains)), 0, 0, i64::from(Domains::AIR.bits()));
    assert!(is_on_other_continent(&mut h, Some(U), 1, 2, sim_world));
    let mut h = Mock::default().answer(Trace::IsSpaceMap, 0, 0, 1).answer(Trace::ContinentNonSpace, 0, 0, 3).answer(
        Trace::TileContinentNonSpace,
        0,
        1,
        4,
    );
    assert!(is_on_other_continent(&mut h, Some(U), 1, 2, sim_world));
}

#[test]
fn a_large_unit_looks_for_a_tile_of_its_kind() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::TileSize)), U.raw_u64(), 0, 2)
        .answer(Trace::Peer(Query::TileX), U.raw_u64(), 0, 10)
        .answer(Trace::Peer(Query::TileY), U.raw_u64(), 0, 10)
        .answer(Trace::Read(Query::TileX), 0, 0, 10)
        .answer(Trace::Read(Query::TileY), 0, 0, 10)
        .answer(Trace::MapSize, 0, 0, 100)
        .answer(Trace::MapSize, 0, 1, 100)
        .answer(Trace::ContinentId, 0, 10, 7)
        .answer(Trace::ContinentById, 0, 7, 90)
        .answer(Trace::ContinentCategory, 90, 0, 1);
    // the first tile of x 10 (y from 9) on a land continent
    assert_eq!(find_area_tile(&mut h, Some(U), true, 1, sim_world), (10, 9));
    // a one-tile unit keeps its tile
    let mut h = Mock::default().answer(Trace::Peer(Query::TileX), U.raw_u64(), 0, 3).answer(
        Trace::Peer(Query::TileY),
        U.raw_u64(),
        0,
        4,
    );
    assert_eq!(find_area_tile(&mut h, Some(U), true, 1, sim_world), (3, 4));
}

#[test]
fn the_nearest_town_is_the_containing_one_or_the_closest() {
    let sim_world = &mut crate::World::new();
    use crate::astar::continent_grid::TilePoint;
    use crate::units::host::GameHost;

    let mut world = Box::new(crate::World::new());
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    let towns = [1, 9, 15].map(|x| {
        let owner = world.name_player(&mut player);
        let town = world.towns_mut().alloc_town(owner).1;
        let p = TilePoint::new;
        let area = &mut world.towns_mut().get_mut(town).unwrap().area.area;
        area.set_hull(&[p(x, 0), p(x + 4, 0), p(x + 4, 4), p(x, 4)]);
        town
    });
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap().towns.extend(towns.map(Some));
    world.set_player(id, player);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.player = Some(id);
    source.rts.tile_xy.get_or_insert_default()[1] = 2;
    let (key, unit) = world.units_mut().insert(source, true);
    let mut h = Mock { world: Some(world), ..Default::default() };
    for (x, expected) in [(8, 1), (11, 1), (7, 0), (17, 2)] {
        h.world.as_mut().unwrap().units_mut().get_mut(key).unwrap().rts.tile_xy.get_or_insert_default()[0] = x;
        assert_eq!(find_nearest_town(&mut h, Some(unit), sim_world), Some(towns[expected]));
        assert_eq!(
            find_nearest_town_with_capture(&mut h, Some(unit), GameHost::for_sweep(()).town_capture, sim_world),
            Some(towns[expected])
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
            .answer(Trace::Read(Query::Class(ClassField::Domains)), 0, 0, i64::from(Domains::bits(domains)))
            .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 0, ty);
        move_to_location(&mut h, U, 3.5, 0.0, true, sim_world);
        assert_eq!(h.count(Trace::NextWaypointPoint), h.count(Trace::SetHeightAtPoint));
        h.count(Trace::SetHeightAtPoint)
    };
    assert_eq!(moved(1, 1, Domains::AIR, 0), 0);
    assert_eq!(moved(2, 0, Domains::AIR, 0), 0);
    assert_eq!(moved(2, 1, Domains::NONE, 0), 0);
    assert_eq!(moved(2, 1, Domains::AIR, 0), 1);
    assert_eq!(moved(2, 1, Domains::NONE, known::unit::SP15_SPACE_FIGHTER.raw().into()), 1);
}

#[test]
fn fast_moves_capture_contacts_before_the_position_write() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.is_collidable = 1;
    u.rts.tile_xy = Some([3, 4]);
    let (_, unit) = w.units_mut().insert(u, true);
    let (movement, origin) = ContactMove::start(&mut UnitStep::new(&mut w, unit, false), Some((5, 4)), false);
    assert!(movement.moved);
    assert!(origin.is_none());
    assert_eq!(Query::TileX.get(&w, unit), 5);
    let (movement, origin) = ContactMove::start(&mut UnitStep::new(&mut w, unit, false), Some((5, 4)), true);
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
    assert_eq!(h.contacts_taken, [U.raw_u64()]);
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
    set_growth(&mut h, Some(U), 0.05, sim_world);
    assert!(h.asked(Trace::SetModelScale, 0, bits(2.0 * 0.05)));
    assert!(h.asked(Trace::SetCollisionRadius, 0, bits(0.5 * 0.05)));
    assert!(h.asked(Trace::SetCollisionRadius, 0, bits(0.05)));
    let mut h = Mock::default().answer(Trace::ReadFloat(FloatField::Growth), 0, 0, bits(1.0));
    set_growth(&mut h, Some(U), 1.0, sim_world);
    assert_eq!(h.count(Trace::SetGrowth), 0);
}

#[test]
fn the_squadron_goals_are_cloned_past_the_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::GoalClone, 9, 0, 10).answer(Trace::QueuedGoal, 0, 2, 1);
    queue_squadron_goals(&mut h, Some(U), Some(GoalId::fixture(9)), false, sim_world);
    assert!(h.asked(Trace::SetGoal, 9, 0));
    assert!(h.asked(Trace::QueueGoal, 10, 2));
    assert_eq!(h.count(Trace::GoalClone), 2);
    let mut h = Mock::default().answer(Trace::HasParatroopers, 0, 0, 1);
    set_squadron_goals(&mut h, Some(U), Some(GoalId::fixture(9)), true, sim_world);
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
        collection(&mut h, Some(U), sim_world),
        Some(area_collect::Collection {
            source: Some(U),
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
    assert_eq!(pop_build_target(&mut h, Some(U), sim_world), Some(UnitHandle::fixture(61)));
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
        data.world_entries[row].float_value = cost;
        data.world_entries[row].long_value = 600;
        world.install_data(std::sync::Arc::new(data));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.hit_points = 50;
        let (key, handle) = world.units_mut().insert(unit, true);
        assert!(go_fanatic(&mut world, Some(handle)).is_none());
        let unit = world.units_mut().get_mut(key).unwrap();
        assert!(unit.complex.is_tinted);
        assert_eq!(unit.complex.cloaked, 600);
        assert_eq!(unit.unit.hit_points, remaining);
        unit.complex.is_tinted = false;
        assert!(go_fanatic(&mut world, Some(handle)).is_none());
        let unit = world.units().get(key).unwrap();
        assert!(!unit.complex.is_tinted);
        assert_eq!(unit.unit.hit_points, remaining);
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
        world.units_mut().get_mut(source).unwrap().complex.holder = Some(old);
        let (pending, last) = PendingLink::begin(
            UnitStep::new(&mut world, unit, false),
            LinkChange { previous: Some(previous), next: Some(next), link: Link::Holder },
        )
        .unwrap();
        assert_eq!(last.unit, Some(previous));
        assert_eq!(world.units().get(source).unwrap().complex.holder, Some(old));
        let removed = world.units_mut().remove(if recycle_owner { source } else { target }).unwrap().unit;
        let (replacement, handle) = world.units_mut().insert(removed, false);
        assert_eq!(handle, if recycle_owner { unit } else { next });
        pending.finish(UnitStep::new(&mut world, unit, false));
        if recycle_owner {
            assert_eq!(world.units().get(replacement).unwrap().complex.holder, Some(old));
            assert_eq!(world.units().holders(target), Some(1));
        } else {
            assert!(world.units().get(source).unwrap().complex.holder.is_none());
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
        flight.home_base = Some(old);
        flight.flight_time = 25;
        let change = LinkChange { previous: Some(previous), next: Some(next), link };
        let (pending, last) = PendingLink::begin(UnitStep::new(&mut world, unit, false), change).unwrap();
        assert_eq!(last.unit, Some(previous));
        assert_eq!(world.units().get(aircraft).unwrap().complex.flight_time, 25);
        pending.finish(UnitStep::new(&mut world, unit, false));
        let flight = &world.units().get(aircraft).unwrap().complex;
        assert_eq!(flight.home_base, Some(target));
        assert_eq!(flight.flight_time, expected);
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
        actor.complex.collision_resolution_count = 4.;
        actor.complex.collision_state = 3;
        actor.complex.blocking_unit = Some(blocker);
        actor.waypoints = Some(Box::default());
        UnitStep::for_tick(&mut world, unit).append_waypoint([2., 3., 1.], true);
        let pending = PendingLink::reset_attack_path(&mut world, Some(unit), None);
        assert_eq!(pending.is_some(), last);
        if let Some((link, release)) = pending {
            assert_eq!(release.unit, Some(other));
            let actor = world.units_mut().get_mut(key).unwrap();
            assert_eq!(actor.complex.collision_resolution_count, 0.);
            assert_eq!(actor.complex.collision_state, 3);
            assert_eq!(actor.complex.blocking_unit, Some(blocker));
            assert!(!actor.waypoints.as_ref().unwrap().is_empty());
            actor.complex.collision_resolution_count = 9.;
            assert!(PendingLink::reset_attack_path(&mut world, Some(unit), Some(link)).is_none());
        }
        let actor = world.units().get(key).unwrap();
        assert_eq!(actor.complex.collision_resolution_count, 0.);
        assert_eq!(actor.complex.collision_state, 0);
        assert_eq!(actor.complex.blocking_unit, None);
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
    world.units_mut().get_mut(source).unwrap().complex.holder = Some(old);
    let change = LinkChange { previous: Some(previous), next: Some(next), link: Link::Holder };
    assert!(PendingLink::begin(UnitStep::new(&mut world, unit, false), change).is_none());
    assert_eq!(world.units().get(source).unwrap().complex.holder, Some(target));
    assert_eq!(world.units().holders(old), Some(1));
    assert_eq!(world.units().holders(target), Some(2));
}

#[test]
fn links_move_their_references() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Linked(LinkedUnit::Blocking), 0, 0, 5);
    set_link(&mut h, Some(U), Some(UnitHandle::fixture(6)), LinkedUnit::Blocking, Link::BlockingUnit, sim_world);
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
    set_holder(&mut h, Some(U), Some(UnitHandle::fixture(6)), sim_world);
    assert_eq!(h.log.len(), 1);
    let mut h = Mock::default().answer(Trace::Read(Query::FindHeld(None)), 7, 0, 2);
    assert!(release_held(&mut h, Some(U), Some(UnitHandle::fixture(7)), sim_world));
    assert!(h.asked(Trace::SetRemoveHeld, 0, 2));
}

#[test]
fn a_high_shot_uses_the_last_timer_and_does_not_write_to_a_replacement() {
    use crate::combat::world::ReloadSource;
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.reload_time = 1250;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.complex.reload_timer = 1;
    let (key, handle) = world.units_mut().insert(unit, false);
    assert!(Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::Expired, |_| panic!(
        "early table read"
    ))
    .is_none());
    world.units_mut().get_mut(key).unwrap().complex.reload_timer = 0;
    let first =
        Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::Expired, |_| (0.5, 1.5)).unwrap();
    assert_eq!(first.time, 1250);
    let seed = world.gameplay_seed();
    let timer = first.sampled(0.25);
    assert_eq!(timer.timer, 938);
    assert_eq!(world.gameplay_seed(), seed);
    Change::ReloadTimer { owner: timer.owner, timer: 1001 }.apply(&mut world, Some(handle));
    let second =
        Reload::prepare(&mut UnitStep::new(&mut world, handle, false), ReloadSource::HighShot, |_| panic!("cached"))
            .unwrap();
    assert_eq!(second.time, 1502);
    world.units_mut().remove(key);
    let (replacement, next) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    Change::ReloadTimer { owner: second.owner, timer: 888 }.apply(&mut world, Some(next));
    assert_eq!(world.units().get(replacement).unwrap().complex.reload_timer, 0);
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
        data.world_entries[row].float_value = min;
        data.world_entries[row].float_value2 = max;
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
            |_| h.reload_range(Some(U), sim_world),
        )
        .unwrap()
        .sampled(world.draw());
        assert!(timer.commit(&mut crate::units::step::UnitStep::retained(&mut world, key)).is_none());
        let expected_time = ee_base::math::um::lrintf((expected.generate() + 0.5) * 100.);
        assert_eq!(world.units().get(key).unwrap().complex.reload_timer, expected_time);
    }
    assert_eq!(h.count(Trace::ReloadRange), 2);
    assert_eq!(world.gameplay_seed(), expected.seed());
}

#[test]
fn absent_effect_is_distinct_from_an_invisible_matching_effect() {
    use EEAreaEffectKind::*;
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert_eq!(get_effect(&mut h, Some(U), kAreaEffectMorale, sim_world), None);
    assert_eq!(
        get_effect(&mut h, Some(U), kAreaEffectHealing, sim_world),
        Some(crate::world::graphic_effects::GraphicEffectId::from_handle(42))
    );
    assert_eq!(get_effect(&mut h, Some(U), kAreaEffectCalamityImmunity, sim_world), Some(None));
    assert_eq!(h.templates, [1, 2, 3, 4, 1, 2, 1, 2, 3]);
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
        fn take_contacts(&mut self, unit: Option<UnitHandle>) -> Vec<UnitHandle> {
            self.units.get_mut(&UnitHandle::opt_u64(unit)).unwrap().take_contacts()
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
                Trace::SetRemoveContact => {
                    let other = UnitHandle::from_u64(other).unwrap();
                    return i64::from(self.units.get_mut(&unit).unwrap().remove_contact(other));
                }
                Trace::Dereference => {
                    self.released.push((unit, other));
                    if self.released.len() == 1 {
                        // The reciprocal release re-enters this unit and then clears a pending peer.
                        let sim_world = &mut crate::World::new();
                        clear_contacts(self, Some(U), sim_world);
                        clear_contacts(self, Some(UnitHandle::fixture(3)), sim_world);
                        self.units.get_mut(&U.raw_u64()).unwrap().add_contact_head(UnitHandle::fixture(4));
                    }
                }
                _ => panic!("unexpected contact operation {op:?}"),
            }
            0
        }
    }

    let mut h = Contacts { units: (1..=4).map(|id| (id, Unit::new(true))).collect(), released: Vec::new() };
    for peer in [3, 2] {
        h.units.get_mut(&U.raw_u64()).unwrap().add_contact_head(UnitHandle::from_u64(peer).unwrap());
        h.units.get_mut(&peer).unwrap().add_contact_head(U);
    }
    clear_contacts(&mut h, Some(U), sim_world);
    let unit = U.raw_u64();
    assert_eq!(h.released, [(2, unit), (3, unit), (unit, 2), (unit, 3)]);
    assert!(h.units[&2].contacts().is_empty());
    assert!(h.units[&3].contacts().is_empty());
    assert_eq!(h.units[&U.raw_u64()].contacts(), &[UnitHandle::fixture(4)]);
    // A one-sided contact only releases its own reference.
    clear_contacts(&mut h, Some(U), sim_world);
    assert_eq!(&h.released[4..], &[(unit, 4)]);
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
    // It is allocated but not linked in a player ID bucket. A stale
    // saved contact must leave both sides intact for the normal drain.
    assert!(UnitStep::new(&mut world, handle, false).detach_loaded_contacts(42).is_none());
    let mut batch = UnitStep::new(&mut world, handle, false).detach_contacts().unwrap();
    assert_eq!((batch.first, batch.reciprocal), (Some(first), true));
    assert_eq!(batch.pending.as_slice(), &[next]);
    assert!(world.units().get(a).unwrap().contacts().is_empty());
    assert_eq!(world.units().get(b).unwrap().contacts(), &[handle]);
    assert!(UnitStep::new(&mut world, handle, false).detach_contacts().is_none());
    world.units_mut().set_holders(id, 2);
    world.units_mut().set_holders(a, 1);
    world.units_mut().set_holders(b, 2);
    assert_eq!(batch.advance(&mut world, Some(handle)).unwrap().unit, Some(first));
    assert_eq!(world.units().get(b).unwrap().contacts(), &[handle]);
    // The first destructor removes the reciprocal link to the second peer.
    assert!(world.units_mut().get_mut(b).unwrap().remove_contact(handle));
    assert!(batch.advance(&mut world, Some(handle)).is_none());
    assert_eq!(world.units().holders(id), Some(1));
    assert_eq!(world.units().holders(b), Some(1));
}

#[test]
fn production_reset_releases_before_removal_and_checks_again() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().sequence(Trace::Read(Query::TargetCount), 0, 0, &[2, 1, 0]);
    clear_production(&mut h, Some(U), sim_world);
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
    builder.complex.build_queue.push(Default::default());
    builder.complex.citizen_build_queue.extend([Some(target), Some(target)]);
    builder.complex.has_shift_queued_build = true;
    let (id, b) = w.units_mut().insert(builder, true);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::Start), Some(Some(handle)));
    let cx = &w.units().get(id).unwrap().complex;
    assert_eq!(cx.build_queue.len(), 1);
    assert_eq!(cx.citizen_build_queue.len(), 2);
    assert!(cx.has_shift_queued_build);
    w.units_mut().remove(target);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::RemoveFront), Some(None));
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::RemoveFront), None);
    assert!(!w.units().get(id).unwrap().complex.has_shift_queued_build);
    assert_eq!(UnitStep::new(&mut w, b, false).build_queue(BuildQueueStep::ResetProduction), None);
    assert!(w.units().get(id).unwrap().complex.build_queue.is_empty());
}

#[test]
fn borrowed_growth_caps_a_small_sphere_but_preserves_nan_and_missing_spheres() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let key = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.inner_collision_sphere = 0.25;
    world.unit_classes_mut().insert(key, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.collision_radius = 3.;
    let (id, handle) = world.units_mut().insert(unit, true);
    UnitStep::new(&mut world, handle, false).grow(0.1);
    assert_eq!(world.units().get(id).unwrap().complex.collision_radius, 3.);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(key);
    UnitStep::new(&mut world, handle, false).grow(0.1);
    assert_eq!(world.units().get(id).unwrap().complex.collision_radius, 0.05);
    UnitStep::new(&mut world, handle, false).grow(f32::NAN);
    assert!(world.units().get(id).unwrap().complex.collision_radius.is_nan());
    UnitStep::new(&mut world, handle, false).grow(1.25);
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.growth, cx.collision_radius), (1.25, 0.25));
}

#[test]
fn detach_held_removes_one_slot_and_releases_only_on_a_match() {
    use crate::units::step::UnitStep;
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (owner, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (held, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.held_units = vec![Some(held), None, Some(held)];
    w.units_mut().get_mut(held).unwrap().complex.holder = Some(owner);
    w.units_mut().set_holders(held, 3);
    let (removed, pending) = UnitStep::new(&mut w, unit, false).detach_held(None);
    assert!(removed && pending.is_none());
    assert_eq!(w.units().get(owner).unwrap().complex.held_units, vec![None, Some(held)]);
    assert!(UnitStep::new(&mut w, unit, false).detach_held(Some(Some(handle))).0);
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
    cx.held_units = vec![Some(a), None, Some(b)];
    cx.fire_effect.value = 23;
    w.units_mut().get_mut(b).unwrap().complex.holder = Some(owner);
    let pending = HeldRelease::next(&mut w, owner, usize::MAX, true).unwrap();
    assert_eq!((pending.before, pending.release.unit, pending.reciprocal), (2, Some(holder), Some(b)));
    w.units_mut().get_mut(owner).unwrap().complex.held_units[2] = Some(c);
    let pending = HeldRelease::advance(&mut w, owner, pending.before, pending.reciprocal, true).unwrap();
    assert_eq!(pending.release.unit, Some(replacement));
    assert_eq!(pending.reciprocal, None);
    assert!(w.units().get(b).unwrap().complex.holder.is_none());
    let pending = HeldRelease::next(&mut w, owner, pending.before, true).unwrap();
    assert_eq!((pending.before, pending.release.unit, pending.reciprocal), (0, Some(first), None));
    assert_eq!(w.units().get(owner).unwrap().complex.fire_effect.value, 23);
    assert!(HeldRelease::next(&mut w, owner, pending.before, true).is_none());
    let cx = &w.units().get(owner).unwrap().complex;
    assert!(cx.held_units.is_empty());
    assert_eq!(cx.fire_effect.value, 0);
}

#[test]
fn a_replacement_unit_in_the_same_slot_is_never_released() {
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (owner, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (held, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.held_units.push(Some(held));
    w.units_mut().get_mut(held).unwrap().complex.holder = Some(owner);
    let pending = HeldRelease::next(&mut w, owner, usize::MAX, false).unwrap();
    w.units_mut().remove(held);
    let mut u = Box::new(Unit::new(true));
    u.complex.holder = Some(owner);
    let (next, _) = w.units_mut().insert(u, true);
    assert_ne!(next, held);
    assert!(HeldRelease::advance(&mut w, owner, pending.before, pending.reciprocal, false).is_none());
    assert_eq!(w.units().get(next).unwrap().complex.holder, Some(owner));
    w.units_mut().remove(owner);
    let mut replacement = Box::new(Unit::new(true));
    replacement.complex.held_units = vec![Some(next)];
    let (id, _) = w.units_mut().insert(replacement, true);
    assert!(HeldRelease::next(&mut w, owner, 0, true).is_none());
    assert_eq!(w.units().get(id).unwrap().complex.held_units, [Some(next)]);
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
    w.units_mut().get_mut(held).unwrap().complex.holder = Some(owner);
    let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
    cx.held_units = vec![None, Some(held)];
    cx.citizen_build_queue = vec![Some(held), None, Some(last)];
    cx.has_shift_queued_build = true;
    assert!(HeldRelease::next(&mut w, owner, usize::MAX, false).is_none());
    assert_eq!(w.units().get(owner).unwrap().reference_count, 1);
    assert!(w.units().get(owner).unwrap().complex.held_units.is_empty());
    assert!(w.units().get(held).unwrap().complex.holder.is_none());
    assert_eq!(w.units().get(held).unwrap().reference_count, 2);
    let mut drain =
        BuildDrain { builder: Some(builder.into()), action: TargetDrain::Clear(BuildQueueStep::Start), original: None };
    let Continue(Pause::Release(pending)) = drain.advance(&mut w) else { panic!() };
    assert_eq!(pending.unit, Some(handle));
    assert_eq!(w.units().get(held).unwrap().reference_count, 1);
    assert_eq!(w.units().get(owner).unwrap().complex.citizen_build_queue, [Some(last)]);
    // A recursive clear may empty the queue during destruction.
    w.units_mut().get_mut(owner).unwrap().complex.citizen_build_queue.clear();
    assert!(matches!(drain.advance(&mut w),Break(result) if result==Some(builder)));
    assert!(!w.units().get(owner).unwrap().complex.has_shift_queued_build);
}

#[test]
fn nearest_town_reads_the_owners_hulls_in_order_and_preserves_missing_areas() {
    use super::super::cu_records::RecordQuery;
    use crate::astar::{area_ops::GeometryCapture, continent_grid::TilePoint};
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut town = |x| {
        let owner_handle = world.name_player(&mut player);
        let handle = world.towns_mut().alloc_town(owner_handle).1;
        let p = TilePoint::new;
        world.towns_mut().get_mut(handle).unwrap().area.area.set_hull(&[p(x, 0), p(x + 4, 0), p(x + 4, 4), p(x, 4)]);
        handle
    };
    let (first, second, stale) = (town(1), town(9), crate::ids::TownHandle::fixture(999));
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap().towns.extend([first, second, stale].map(Some));
    world.set_player(id, player);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.player = Some(id);
    let (key, handle) = world.units_mut().insert(source, true);
    use crate::units::{patrol_group::EeUnitsPatrolGroup, unit_queries::UnitQueries};
    let mut point = Box::new(crate::world::Unit::new(true));
    point.rts.unit_id = 77;
    let point = world.units_mut().insert(point, false).1;
    let route = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    world.towns_mut().get_mut(first).unwrap().town.patrol_group = Some(route);
    world.unit_ids.register(5, Some(handle));
    for (x, y, expected) in [(7, 2, first), (8, 2, second), (11, 2, second), (0, 0, stale)] {
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.tile_xy = Some([x, y]);
        for capture in [GeometryCapture::Suppressed, GeometryCapture::TopLevel] {
            assert_eq!(NearestTown(capture).resolve(&world, Some(handle)), Some(expected));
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
    world.units_mut().get_mut(live).unwrap().rts.is_valid = true;
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.complex.citizen_build_queue.extend([Some(dead), Some(live)]);
    builder.complex.has_shift_queued_build = true;
    let (key, source) = world.units_mut().insert(builder, true);
    world.units_mut().remove(dead);
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), Some((None, false)));
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), Some((Some(target), true)));
    assert_eq!(UnitStep::new(&mut world, source, false).pop_target(), None);
    assert!(world.units().get(key).unwrap().complex.has_shift_queued_build);
}

#[test]
fn effect_rebuild_uses_the_current_upgrade_after_each_installation() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.area_effect_templates = [-1, 4, 1, 2].map(AreaEffectId::new);
    let first = world.register_upgrade(stats);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.unit.stats = Some(first);
    source.complex.num_area_effects = 99;
    let (id, unit) = world.units_mut().insert(source, true);
    let mut slots = 0..4;
    assert_eq!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 4);
    assert_eq!(world.units().get(id).unwrap().complex.num_area_effects, 0);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.area_effect_templates = [10, 11, 0, 9].map(AreaEffectId::new);
    let replacement = world.register_upgrade(stats);
    world.units_mut().get_mut(id).unwrap().unit.stats = Some(replacement);
    assert_eq!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 9);
    assert_eq!(world.units().get(id).unwrap().complex.num_area_effects, 1);
    assert!(next_effect(UnitStep::new(&mut world, unit, false), &mut slots).is_none());
    assert_eq!(world.units().get(id).unwrap().complex.num_area_effects, 2);
}

#[test]
fn effect_count_updates_follow_each_install_before_resuming_the_scan() {
    let sim_world = &mut crate::World::new();
    let mut host = Mock::default().answer(Trace::StatsAreaTemplate, 0, 2, 8);
    make_area_effects(&mut host, Some(U), sim_world);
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
    u.complex.heal_effect.value = 17;
    u.complex.fire_effect.value = 0;
    let (_, unit) = world.units_mut().insert(u, false);
    assert!(!AttachedEffect::Fire.enqueue_release(&mut world, Some(unit)));
    assert!(AttachedEffect::Heal.enqueue_release(&mut world, Some(unit)));
    assert_eq!(world.take_outputs().unwrap(), [Output::DestroyEffect(EffectHandle(17))]);
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.heal_effect.value, 17);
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
        unit.complex.heal_effect.value = value;
        unit.complex.conversion_effect.value = value;
        unit.complex.fire_effect.value = value;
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
    u.unit.unit_class = Some(class);
    let (_, actor) = w.units_mut().insert(u, true);
    let mut target = Box::new(crate::world::Unit::new(true));
    target.rts.tile_xy = Some([5, 7]);
    let (_, other) = w.units_mut().insert(target, true);
    w.class_mut(class).unwrap().fields.domains = Domains::AIR;
    assert_eq!(Continent::target(&w, Some(actor), Some(other)), Continent::Flight((5, 7)));
    w.class_mut(class).unwrap().fields.domains = Domains::NONE;
    assert_eq!(Continent::target(&w, Some(actor), Some(other)), Continent::Different(false));
    assert!(different_planet(&w, Some(actor), Some(other)));
}

#[test]
fn installed_space_targets_follow_surface_regions_and_the_docks_assigned_planet() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
    use crate::ids::ClassId;
    use crate::world::{Map, Unit, UnitClass};
    let mut w = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 8;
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
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.tile_xy = Some([4, y]);
        unit.unit.unit_class = Some(class);
        let (key, h) = w.units_mut().insert(unit, false);
        w.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        (key, h)
    };
    let (_, actor) = add(1, 2);
    let (key, target) = add(2, 4);
    w.set_standalone_rate(2, 1.);
    assert_eq!(Continent::target(&w, Some(actor), Some(target)), Continent::Different(false));
    crate::astar::pm::install_standalone(&mut w, cm);
    assert_eq!(Continent::target(&w, Some(actor), Some(target)), Continent::Different(true));
    w.class_mut(ClassId::new(2)).unwrap().fields.unit_type = known::unit::B_SPACE_DOCK;
    for planet in [5, 6] {
        w.units_mut().get_mut(key).unwrap().complex.planet_id = planet;
        assert_eq!(Continent::target(&w, Some(actor), Some(target)), Continent::Different(planet != 5));
    }
    w.class_mut(ClassId::new(1)).unwrap().fields.domains = Domains::SPACE;
    assert_eq!(Continent::target(&w, Some(actor), Some(target)), Continent::Different(false));
}

#[test]
fn tile_reach_uses_the_current_class_and_tile_before_attachment() {
    use crate::ids::ClassId;
    let mut world = crate::World::new();
    let key = ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.is_melee = true;
    class.fields.tile_size = 2;
    world.unit_classes_mut().insert(key, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.unit_class = Some(key);
    unit.rts.tile_xy = Some([0, 0]);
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
    world.class_mut(key).unwrap().fields.is_melee = false;
    assert_eq!(TileReach::read(&actor.resolve(&world), [0, 0]), TileReach::Ranged { range: 0., distance_squared: 25. });
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(1.25).unwrap();
    map.set_grid_slot(1, 0, Some(index));
    world.install_map(map);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryBomb;
    world.unit_classes_mut().insert(ClassId::new(2), class);
    world.class_mut(key).unwrap().links.projectile_class = Some(ClassId::new(2));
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
    let player = world.player_key(slot).unwrap();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.player = Some(slot);
    let (id, handle) = world.units_mut().insert(unit, false);
    assert_eq!(SquadronQueues.resolve(&world, Some(handle)), 1..=3);
    let power = known::civ_power::PARATROOPERS;
    crate::units::player_civ::grant_for_test(&mut world, player, power);
    let queues = SquadronQueues.resolve(&world, Some(handle));
    world.units_mut().get_mut(id).unwrap().rts.player = None;
    assert_eq!(queues, 1..=4);
    assert_eq!(SquadronQueues.resolve(&world, Some(handle)), 1..=3);
}

#[test]
fn last_attack_reads_the_current_goal_and_keeps_the_ground_radius_boundary() {
    use crate::unit_ids::EEUnitGoalKind as K;
    use crate::units::cu_records::{LastAttack, RecordQuery, Threat};
    use crate::world::{GoalKind, Unit, UnitClassUpgrade};

    let mut world = crate::World::new();
    let ground = world.goals_mut().alloc(K::kGoalAttackGround, true, 0);
    world.goals_mut().set_kind_state(
        ground,
        GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal {
            target: [1.0_f32, 2.0, 99.0].map(f32::to_bits),
        }),
    );
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.area_effect = 5.0;
    let mut attacker = Box::new(Unit::new(true));
    attacker.unit.stats = Some(world.register_upgrade(stats));
    attacker.complex.goal_state = Some(ground);
    let (key, last) = world.units_mut().insert(attacker, false);
    let mut defender = Box::new(Unit::new(true));
    defender.complex.last_attacker = Some(key);
    defender.physical_model.location.m[0][3] = 4.0;
    defender.physical_model.location.m[1][3] = 6.0;
    let (id, unit) = world.units_mut().insert(defender, false);
    assert_eq!(LastAttack.resolve(&world, Some(unit)), Threat::Ground(last));
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[1][3] = 6.1;
    assert_eq!(LastAttack.resolve(&world, Some(unit)), Threat::Forget);

    world.goals_mut().remove(ground);
    let direct = world.goals_mut().alloc(K::kGoalAttackUnit, true, 0);
    world.goals_mut().set_kind_state(
        direct,
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(unit),
            ..Default::default()
        }),
    );
    assert_eq!(LastAttack.resolve(&world, Some(unit)), Threat::Forget);
    world.units_mut().get_mut(key).unwrap().complex.goal_state = Some(direct);
    assert_eq!(LastAttack.resolve(&world, Some(unit)), Threat::Direct(last));
    world.units_mut().get_mut(id).unwrap().complex.last_attacker = None;
    assert_eq!(LastAttack.resolve(&world, Some(unit)), Threat::None);
}

#[test]
fn delete_permission_uses_the_live_flag_without_a_citizen_tree() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert!(!can_delete(&world, None));
    world.units_mut().get_mut(key).unwrap().complex.is_deletable = true;
    assert!(can_delete(&world, Some(unit)));
    world.units_mut().get_mut(key).unwrap().complex.is_deletable = false;
    assert!(!can_delete(&world, Some(unit)));
}

#[test]
fn pop_suspends_after_unlinking_a_dead_target_and_rechecks_the_front() {
    use crate::world::Unit;
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let (owner, builder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (dead, first) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(dead).unwrap().rts.is_valid = false;
    let (live, second) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(live).unwrap().rts.is_valid = true;
    w.units_mut().set_holders(live, 2);
    let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
    cx.citizen_build_queue = vec![None, Some(dead)];
    cx.has_shift_queued_build = true;
    let mut drain = BuildDrain { builder: Some(builder.into()), action: TargetDrain::Pop, original: None };
    let Continue(Pause::Release(last)) = drain.advance(&mut w) else { panic!() };
    assert_eq!(last.unit, Some(first));
    let queue = &mut w.units_mut().get_mut(owner).unwrap().complex.citizen_build_queue;
    assert!(queue.is_empty());
    queue.push(Some(live));
    assert!(matches!(drain.advance(&mut w),Break(result) if result==Some(second)));
    assert_eq!(w.units().get(live).unwrap().reference_count, 1);
    assert!(w.units().get(owner).unwrap().complex.has_shift_queued_build);
}

#[test]
fn invalidate_releases_child_then_parent_before_clearing_the_link() {
    use crate::{units::step::UnitStep, world::Unit};
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let (owner, parent) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (child, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(owner).unwrap().complex.held_units.push(Some(child));
    w.units_mut().get_mut(child).unwrap().complex.holder = Some(owner);
    let cleanup = HolderCleanup::Invalidate;
    let Continue((key, phase, last)) = cleanup.advance(UnitStep::for_tick(&mut w, unit), HolderPhase::Start) else {
        panic!("child release")
    };
    assert_eq!(last.unit, Some(unit));
    assert!(w.units().get(owner).unwrap().complex.held_units.is_empty());
    assert_eq!(w.units().get(child).unwrap().complex.holder, Some(owner));
    let Continue((key, phase, last)) = cleanup.advance(UnitStep::retained(&mut w, key), phase) else {
        panic!("parent release")
    };
    assert_eq!(last.unit, Some(parent));
    assert_eq!(w.units().get(child).unwrap().complex.holder, Some(owner));
    assert!(matches!(cleanup.advance(UnitStep::retained(&mut w, key), phase), Break(false)));
    assert!(w.units().get(child).unwrap().complex.holder.is_none());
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
    w.units_mut().get_mut(owner).unwrap().complex.held_units.push(Some(child));
    let cx = &mut w.units_mut().get_mut(child).unwrap().complex;
    cx.holder = Some(owner);
    cx.garrison_count = 3;
    assert!(matches!(HolderCleanup::Death.advance(UnitStep::for_tick(&mut w, unit), HolderPhase::Start), Break(false)));
    let row = w.units().get(child).unwrap();
    assert_eq!(row.complex.garrison_count, 0);
    assert!(row.complex.holder.is_none());
    assert_eq!(row.reference_count, 1);
    assert_eq!(w.units().get(owner).unwrap().reference_count, 1);
    w.units_mut().get_mut(owner).unwrap().complex.fire_effect.value = 42;
    let phase = HolderPhase::Children { before: usize::MAX, reciprocal: None };
    assert!(matches!(HolderCleanup::Reset.advance(UnitStep::for_tick(&mut w, parent), phase), Break(false)));
    assert_eq!(w.units().get(owner).unwrap().complex.fire_effect.value, 0);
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
        world.units_mut().get_mut(child).unwrap().complex.holder = Some(old);
        let (pending, last) = PendingLink::hold(UnitStep::new(&mut world, young, false), Some(next)).unwrap();
        assert_eq!(last.unit, Some(previous));
        assert_eq!(world.units().get(child).unwrap().complex.holder, Some(old));
        assert_eq!(world.units().holders(child), Some(2));
        assert!(world.units().get(parent).unwrap().complex.held_units.is_empty());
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
        let linked = world.units().get_by_handle(young).unwrap().complex.holder;
        if recycle.is_some() {
            assert_eq!(linked, Some(old));
            assert!(holder.complex.held_units.is_empty());
            assert_eq!(holder.reference_count, 1);
        } else {
            assert_eq!(linked, Some(parent));
            assert_eq!(holder.complex.held_units, [Some(child)]);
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
        assert!(PendingLink::hold(UnitStep::for_tick(&mut world, young), Some(holder)).is_none());
    }
    assert_eq!(world.units().holders(parent), Some(2));
    assert_eq!(world.units().holders(child), Some(3));
    assert_eq!(world.units().get(parent).unwrap().complex.held_units, [Some(child), Some(child)]);
}

#[test]
fn effect_cleanup_keeps_each_list_visible_until_its_release_returns() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let generated = world.area_effects.fixture_healing(1);
    let affecting = world.area_effects.fixture_healing(2);
    world.units_mut().get_mut(id).unwrap().complex.area_effects.items.push(generated);
    let mut copy = UnitEffects::copy_source(Some(unit));
    let Some(EffectWork::Release(links)) = copy.advance(&mut world) else { panic!("generated first") };
    assert_eq!(links.items, [generated]);
    let fields = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(fields.area_effects.items, [generated]);
    // Releasing the generated effect changed the affecting list.
    fields.affecting_area_effects.items.push(affecting);
    let Some(EffectWork::Release(links)) = copy.advance(&mut world) else { panic!("affecting second") };
    assert_eq!(links.items, [affecting]);
    let fields = &world.units().get(id).unwrap().complex;
    assert!(fields.area_effects.items.is_empty());
    assert_eq!(fields.affecting_area_effects.items, [affecting]);
    assert!(copy.advance(&mut world).is_none());
    assert!(world.units().get(id).unwrap().complex.affecting_area_effects.items.is_empty());

    // A death with no affecting entries reaches the generated list in this edit.
    world.units_mut().get_mut(id).unwrap().complex.area_effects.items.push(generated);
    let mut death = UnitEffects::death(Some(unit));
    let Some(EffectWork::Release(links)) = death.advance(&mut world) else { panic!("generated after strongest") };
    assert_eq!(links.items, [generated]);
    assert!(death.advance(&mut world).is_none());
    assert!(world.units().get(id).unwrap().complex.area_effects.items.is_empty());
}

#[test]
fn final_upgrade_slot_counts_the_install_attempt_even_when_the_template_is_missing() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.area_effect_templates = [0, 0, 0, 4].map(AreaEffectId::new);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.unit.stats = Some(world.register_upgrade(stats));
    let (id, unit) = world.units_mut().insert(source, false);
    let session = TestOwner(std::sync::Mutex::new(world));
    let owner: &dyn GameWorld = &session;
    let mut pass = UnitEffects::rebuild(Some(unit));
    let install = owner.update(|w| pass.advance(w)).unwrap();
    install.deliver(owner, sim_world);
    assert!(owner.update(|w| pass.advance(w)).is_none());
    assert_eq!(owner.inspect(|w| w.units().get(id).unwrap().complex.num_area_effects), 1);
}

#[test]
fn area_icon_retirement_requires_the_same_live_count_and_generation() {
    use super::PendingAreaIcon;
    let mut world = crate::World::new();
    let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for count in [0, u32::MAX, 1 << 31] {
        world.units_mut().get_mut(id).unwrap().complex.num_area_effects = count;
        assert!(PendingAreaIcon::read(&world, id).is_none());
    }
    world.units_mut().get_mut(id).unwrap().complex.num_area_effects = 2;
    let pending = PendingAreaIcon::read(&world, id).unwrap();
    let stale = PendingAreaIcon::read(&world, id).unwrap();
    pending.consume(&mut world);
    stale.consume(&mut world);
    assert_eq!(world.units().get(id).unwrap().complex.num_area_effects, 1);
    let retired = PendingAreaIcon::read(&world, id).unwrap();
    let unit = world.units_mut().remove(id).unwrap().unit;
    let (next, _) = world.units_mut().insert(unit, false);
    retired.consume(&mut world);
    assert_eq!(world.units().get(next).unwrap().complex.num_area_effects, 1);
    PendingAreaIcon::read(&world, next).unwrap().consume(&mut world);
    assert_eq!(world.units().get(next).unwrap().complex.num_area_effects, 0);
}
