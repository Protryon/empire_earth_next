use super::*;
use crate::game_ids::TerrainType;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitActionID;
use crate::units::cu_cargo::CuCargoHost;
use crate::units::cu_life::{GraphicComponents, LifeUpdate};
use crate::units::cu_records::{ClassField, Link, LinkedUnit, Query, Trace};
use crate::units::uc_produce::FindPlacement;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsOrbital, EeUnitsWheel};
use ee_data::known;
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b), its answer from `answers` keyed by (op, a) or `sequences`.
#[derive(Default)]
struct Mock {
    components: Option<GraphicComponents>,
    record: EeUnitsComplexUnitFields,
    log: Vec<(Trace, u64, i64)>,
    answers: BTreeMap<(Trace, u64), i64>,
    sequences: BTreeMap<(Trace, u64), Vec<i64>>,
}

impl Mock {
    fn answer(mut self, op: Trace, a: u64, value: i64) -> Self {
        self.answers.insert((op, a), value);
        self
    }
    fn sequence(mut self, op: Trace, a: u64, values: &[i64]) -> Self {
        self.sequences.insert((op, a), values.to_vec());
        self
    }
    fn count(&self, op: Trace) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
}

impl CuHost for Mock {
    fn graphic_components(&mut self, graphic: &crate::units::cu_body::AnimationModel) -> GraphicComponents {
        assert_eq!(graphic.handle, Some(crate::ids::GraphicObjectHandle::fixture(30)));
        assert_eq!(self.ops().last(), Some(&Trace::SetGraphicModel));
        self.components.take().expect("one media snapshot")
    }

    fn update_life(&mut self, unit: Option<UnitHandle>, change: LifeUpdate) {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        change.apply(&mut self.record);
    }

    fn record(
        &mut self,
        op: Trace,
        unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        _c: i64,
        f: &mut [f32; 4],
        _sim_world: &crate::World,
    ) -> i64 {
        assert_eq!(unit, op.subject(Some(UnitHandle::fixture(1))));
        let unit = UnitHandle::opt_u64(unit);
        self.log.push((op, a, b));
        if op == Trace::RandomPointAhead {
            f[0] = 3.0;
        }
        if op == Trace::FleeGoal {
            assert_eq!(f[0], 3.0, "the point ahead is the goal's");
        }
        if let Some(values) = self.sequences.get_mut(&(op, a)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
}

impl CuCargoHost for Mock {
    fn find_placement(&mut self, _p: &FindPlacement, _m: &mut [[f32; 4]; 4], _sim_world: &crate::World) -> bool {
        unreachable!()
    }
}

#[test]
fn taking_off_the_map_walks_the_parts_and_the_viewers() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::PeerLinked(LinkedUnit::NextPart), 1, 2)
        .answer(Trace::Read(Query::NumPlayers), 0, 3)
        .answer(Trace::SlotPlayer, 0, 70)
        .answer(Trace::PlayerViews, 2, 1)
        .answer(Trace::Read(Query::IdleOffMap), 0, 1);
    take_off_map(&mut h, Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.count(Trace::PartSetAway), 2);
    // players 1 and 2 of three, for each of the two parts
    assert_eq!(h.count(Trace::PlayerViews), 4);
    assert_eq!(h.count(Trace::PlayerUpdateSelection), 2, "the second part is viewed");
    assert!(h.log.contains(&(Trace::StartAction, 0, 5000)));
    assert_eq!(h.ops().last(), Some(&Trace::ReleaseFireEffect));
}

#[test]
fn refresh_rechecks_selection_before_advancing_the_player_scan() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .sequence(Trace::Read(Query::NumPlayers), 0, &[3, 1])
        .answer(Trace::SlotPlayer, 0, 70)
        .answer(Trace::PlayerViews, 1, 1)
        .answer(Trace::PlayerSelectedViews, 1, 1);
    take_off_map(&mut h, Some(UnitHandle::fixture(1)), sim_world);
    let changes: Vec<_> = h
        .log
        .into_iter()
        .filter(|(op, _, _)| {
            matches!(
                op,
                Trace::PlayerViews
                    | Trace::PlayerUpdateSelection
                    | Trace::PlayerSelectedViews
                    | Trace::PlayerClearSelectedViewed
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            (Trace::PlayerViews, 1, 70),
            (Trace::PlayerUpdateSelection, 1, 70),
            (Trace::PlayerSelectedViews, 1, 70),
            (Trace::PlayerClearSelectedViewed, 1, 70)
        ]
    );
}

#[test]
fn the_water_state_by_level_or_kind() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (idx, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(0, 0, Some(idx));
    world.install_map(map);
    let id = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.tile = Some(crate::ids::TilePos::new(0, 0));
    unit.unit.unit_class = Some(id);
    let (key, handle) = world.units_mut().insert(unit, true);
    let mut update = |domains, kind, terrain, level, on_tile| {
        let cls = world.unit_classes_mut().get_mut(id).unwrap();
        cls.fields.domains = domains;
        cls.fields.water_kind = kind;
        let tile = world.map_mut().unwrap().tile_mut(0, 0).unwrap();
        tile.set_terrain_type(terrain);
        tile.set_ai_value(level);
        world.units_mut().get_mut(key).unwrap().complex.water_state = 7;
        crate::units::step::UnitStep::for_tick(&mut world, handle).update_water_state(on_tile);
        world.units().get(key).unwrap().complex.water_state
    };
    assert_eq!(update(Domains::SEA, 2, TerrainType::SHALLOW_WATER, 1, true), 2);
    assert_eq!(update(Domains::SEA, 2, TerrainType::SHALLOW_WATER, 0, true), 3);
    assert_eq!(update(Domains::SEA, 1, TerrainType::SHALLOW_WATER, -1, true), 0);
    assert_eq!(update(Domains::SEA, 1, TerrainType::new(3), 0, true), 7);
    assert_eq!(update(Domains::NONE, 1, TerrainType::SHALLOW_WATER, 0, true), 7);
    assert_eq!(update(Domains::SPACE, 2, TerrainType::SPACE, 1, true), 2);
    assert_eq!(update(Domains::SEA, 1, TerrainType::new(3), -1, false), 2);
    assert_eq!(update(Domains::NONE, 1, TerrainType::SHALLOW_WATER, 0, false), 0);
}

#[test]
fn load_media_copies_the_models_orbitals_and_wheels() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Model, 0, 30).answer(Trace::IsLandBuilding, 0, 1);
    h.components = Some(GraphicComponents {
        turrets: 2,
        orbitals: vec![EeUnitsOrbital { speed: 1.0, angle: 0.25, ..Default::default() }; 2],
        wheels: vec![EeUnitsWheel { radius: 3.0, angle: 0.75, ..Default::default() }],
    });
    h.record.turret_angles = vec![3.0];
    h.record.num_orbitals = 1;
    h.record.orbitals.push(EeUnitsOrbital { angle: 1.5, ..Default::default() });
    install_model(&mut h, Some(UnitHandle::fixture(1)), false, sim_world);
    assert_eq!(h.record.turret_angles, [0.0, 0.0]);
    assert_eq!((h.record.num_orbitals, h.record.num_wheels), (2, 1));
    assert_eq!((h.record.orbitals[0].angle, h.record.orbitals[1].speed), (0.25, 1.0));
    assert_eq!((h.record.wheels[0].angle, h.record.wheels[0].radius), (0.0, 3.0));
    h.components = Some(GraphicComponents::default());
    install_model(&mut h, Some(UnitHandle::fixture(1)), false, sim_world);
    assert_eq!((h.record.num_orbitals, h.record.num_wheels), (0, 0));
    assert!(h.record.orbitals.is_empty() && h.record.wheels.is_empty() && h.record.turret_angles.is_empty());
    let mut h = Mock::default();
    install_model(&mut h, Some(UnitHandle::fixture(1)), true, sim_world);
    assert_eq!(h.ops().last(), Some(&Trace::SetFoundationModel));
}

#[test]
fn repeating_a_disable_preserves_the_original_reason() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert_eq!(
        UnitStep::for_tick(&mut world, unit).disable(Some(known::calamity::MIND_CONTROL)),
        Some((Some(unit), 0))
    );
    assert_eq!(UnitStep::for_tick(&mut world, unit).disable(Some(known::calamity::LOGIC_BOMB)), None);
    let fields = &world.units().get(id).unwrap().complex;
    assert!(fields.is_disabled);
    assert_eq!(fields.disabled_reason, Some(known::calamity::MIND_CONTROL));
    UnitStep::for_tick(&mut world, unit).enable();
    assert!(!world.units().get(id).unwrap().complex.is_disabled);
}

#[test]
fn disabling_an_air_base_and_the_time_warp() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Class(ClassField::AirTrafficType)), 0, 2)
        .answer(Trace::IsAirBase, 0, 1)
        .sequence(Trace::Read(Query::Disabled), 0, &[0, 1]);
    set_disabled(&mut h, Some(UnitHandle::fixture(1)), true, Some(known::calamity::MIND_CONTROL), sim_world);
    assert!(h.log.contains(&(Trace::AtcRemoveAirport, 0, 2)));
    assert_eq!(h.count(Trace::SetTimeWarp), 1);
    let mut h = Mock::default();
    set_disabled(&mut h, Some(UnitHandle::fixture(1)), false, None, sim_world);
    assert_eq!(h.ops(), [Trace::Read(Query::Disabled)], "no change");
}

#[test]
fn revealing_a_unit_clears_both_cloak_flags_and_clocks() {
    let mut world = crate::World::new();
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let fields = &mut world.units_mut().get_mut(key).unwrap().complex;
    fields.is_cloakable = true;
    fields.is_cloaked = true;
    fields.camouflage_timer = 8;
    fields.u32c = 3;
    crate::units::step::UnitStep::for_tick(&mut world, handle).clear_camouflage();
    let fields = &world.units().get(key).unwrap().complex;
    assert!(!fields.is_cloakable && !fields.is_cloaked);
    assert_eq!((fields.camouflage_timer, fields.u32c), (0, 0));
}

#[test]
fn the_camouflage_clock() {
    let sim_world = &mut crate::World::new();
    let base = || {
        Mock::default()
            .answer(Trace::HasCamouflage, 0, 1)
            .answer(Trace::CamouflageSet, 0, 40)
            .answer(Trace::Read(Query::SetHasType(None)), 40, 1)
            .answer(Trace::Read(Query::VitalBuildings), 0, 1)
            .answer(Trace::CamouflageTiming, 0, 77)
    };
    let mut h = base();
    update_camouflage(
        &mut h,
        Some(UnitHandle::fixture(1)),
        CamouflageCommand::Requested(EEUnitActionID::kActionIdle),
        sim_world,
    );
    assert_eq!(h.count(Trace::CamouflageSet), 1);
    assert_eq!(h.count(Trace::CamouflageTiming), 1);
    assert_eq!(h.count(Trace::CamouflageTiming2), 0);
    assert!(h.log.contains(&(Trace::SetCamouflageTimer, 0, 77)), "going idle starts the clock");
    let mut h = base().answer(Trace::CommandType, 0, 5000).answer(Trace::ScriptAction, 0x77, 2001).answer(
        Trace::CamouflageTiming2,
        0,
        42,
    );
    update_camouflage(
        &mut h,
        Some(UnitHandle::fixture(1)),
        CamouflageCommand::Script(Some(crate::ids::ActionHandle::fixture(0x77))),
        sim_world,
    );
    assert_eq!(h.count(Trace::ScriptAction), 1);
    assert_eq!(h.count(Trace::CommandType), 1);
    assert_eq!(h.count(Trace::CamouflageTiming2), 1);
    assert_eq!(h.count(Trace::CamouflageTiming), 0);
    assert!(h.log.contains(&(Trace::SetU32C, 0, 42)));
    let mut h = base();
    update_camouflage(&mut h, Some(UnitHandle::fixture(1)), CamouflageCommand::Current, sim_world);
    assert_eq!(h.count(Trace::CamouflageTiming), 0);
    assert_eq!(h.count(Trace::CamouflageTiming2), 0);
    assert_eq!(h.count(Trace::SetCamouflageTimer), 0);
    let mut h = base().answer(Trace::Read(Query::VitalBuildings), 0, 0);
    update_camouflage(
        &mut h,
        Some(UnitHandle::fixture(1)),
        CamouflageCommand::Requested(EEUnitActionID::kActionIdle),
        sim_world,
    );
    assert_eq!(h.count(Trace::SetClearCloaked), 1);
    let mut h = Mock::default();
    update_camouflage(
        &mut h,
        Some(UnitHandle::fixture(1)),
        CamouflageCommand::Requested(EEUnitActionID::kActionIdle),
        sim_world,
    );
    assert_eq!(h.ops(), [Trace::HasCamouflage, Trace::SetCamouflageTimer, Trace::SetU32C]);
}

#[test]
fn a_released_resource_calls_its_waiting_gatherer() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::Gathered), 0, 9)
        .answer(Trace::Read(Query::GatheredValid), 0, 1)
        .answer(Trace::Read(Query::HasCommand), 0, 1)
        .answer(Trace::WaitingGatherer, 0, 8);
    set_gathered_resource(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(7)), sim_world);
    assert!(h.log.contains(&(Trace::UnitStartAction, 8, 8008)));
    assert!(h.log.contains(&(Trace::Dereference, 9, 0)));
    assert!(h.ops().ends_with(&[Trace::Link(Link::GatheredResource), Trace::ReferenceOther, Trace::SetGathering]));
}

#[test]
fn play_effect_switches_the_research_media() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock::default().answer(Trace::Read(Query::Research), 0, 300).answer(Trace::Read(Query::WorldClearing), 0, 1);
    play_effect(&mut h, Some(UnitHandle::fixture(1)), None, sim_world);
    assert_eq!(h.count(Trace::UnloadResearchMedia), 1);
    assert_eq!(h.count(Trace::PostLoadTechnology), 0);
    assert!(h.log.contains(&(Trace::SetResearch, 0, 100000)));
}

#[test]
fn halt_flee_link_and_clear() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::Class(ClassField::Circles)), 0, 1);
    halt(&mut h, Some(UnitHandle::fixture(1)), sim_world);
    assert!(h.log.contains(&(Trace::StartAction, 0, 1008)));
    let mut h = Mock::default().answer(Trace::RandomPointAhead, 0, 1);
    flee_after_calamity(&mut h, Some(UnitHandle::fixture(1)), 0, sim_world);
    assert!(h.log.contains(&(Trace::StartAction, 0, 8000)));
    let mut h = Mock::default().answer(Trace::Linked(LinkedUnit::PreviousPart), 0, 4).answer(
        Trace::Linked(LinkedUnit::PreviousNext),
        0,
        1,
    );
    link_part(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(6)), sim_world);
    assert_eq!(h.count(Trace::Dereference), 2);
    assert!(h.log.contains(&(Trace::Link(Link::PreviousPart), 6, 0)));
    let mut h =
        Mock::default().sequence(Trace::FirstQueueLen, 0, &[2, 2, 2]).answer(Trace::Read(Query::HasClass), 0, 1);
    clear_goal_queue(&mut h, Some(UnitHandle::fixture(1)), 0, sim_world);
    assert_eq!(h.count(Trace::AbandonGoal), 2);
    assert_eq!(h.ops().last(), Some(&Trace::RefreshActiveGoal));
}

#[test]
fn releasing_a_resource_counts_down_before_search_and_rejects_recycled_links() {
    use crate::units::{
        script::{Action, Script},
        step::UnitStep,
    };
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut script = Box::<Script>::default();
    for kind in [EEUnitActionID::kActionWaitForOpenPosition, EEUnitActionID::kActionIdle] {
        script.actions.insert(kind, Box::new(Action::new(kind)));
    }
    let mut class = crate::world::UnitClass::new();
    class.links.ai_script = Some(script.install(&mut world, b"worker"));
    let [wait, idle] = [EEUnitActionID::kActionWaitForOpenPosition, EEUnitActionID::kActionIdle]
        .map(|kind| crate::units::script::class_action(&world, &class, kind));
    let mut resource = Box::new(Unit::new(false));
    resource.rts.unit_id = 24;
    resource.rts.is_valid = true;
    let (id, target) = world.units_mut().insert(resource, false);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.gathered_resource = Some(id);
    let (worker, handle) = world.units_mut().insert(unit, true);
    for (command, search) in [(None, None), (wait, None), (idle, Some(target))] {
        world.units_mut().get_mut(worker).unwrap().complex.command = command;
        world.units_mut().set_gathering(handle, true);
        assert_eq!(world.units_mut().resource_users(target), 1);
        assert_eq!(UnitStep::new(&mut world, handle, false).release_resource(), Some(search));
        assert_eq!(world.units_mut().resource_users(target), 0);
    }
    world.units_mut().get_mut(id).unwrap().rts.is_valid = false;
    assert_eq!(UnitStep::new(&mut world, handle, false).release_resource(), Some(None));
    world.units_mut().remove(id);
    world.units_mut().insert(Box::new(Unit::new(false)), false);
    assert_eq!(UnitStep::new(&mut world, handle, false).release_resource(), None);
}

#[test]
fn stale_waiting_candidates_leave_the_current_resource_ready_to_detach() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (id, resource) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (worker, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    UnitStep::new(&mut world, handle, false).acquire_resource(Some(resource));
    world.units_mut().set_gathering(handle, false);
    let search = WaitingSearch {
        old: Some(resource),
        units: vec![UnitHandle::fixture(1), UnitHandle::from_u64(u64::MAX).unwrap()],
        sample: 0.7,
    };
    match UnitStep::new(&mut world, handle, false).detach_after_search(None, Some(search)) {
        None => {}
        Some(ResourcePause::Wake(other)) => panic!("stale waiting candidate {other:?}"),
        Some(ResourcePause::Release(last)) => panic!("unexpected last release of {:?}", last.unit),
    }
    assert_eq!(world.units().holders(id), Some(1));
    assert!(world.units().get(worker).unwrap().complex.gathered_resource.is_none());
}

#[test]
fn gathering_acquires_one_holder_and_one_user_for_the_linked_resource() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (id, resource) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (worker, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    UnitStep::new(&mut world, handle, false).acquire_resource(Some(resource));
    assert_eq!(world.units().get(worker).unwrap().complex.gathered_resource, Some(id));
    assert_eq!(world.units().holders(id), Some(2));
    assert_eq!(world.units_mut().resource_users(resource), 1);
    UnitStep::new(&mut world, handle, false).acquire_resource(UnitHandle::from_u64(u64::MAX));
    assert!(world.units().get(worker).unwrap().complex.gathered_resource.is_none());
    assert_eq!(world.units().holders(id), Some(2));
    assert_eq!(world.units_mut().resource_users(resource), 1);
}

#[test]
fn relinking_parts_preserves_links_until_their_last_release() {
    use crate::units::step::UnitStep;
    for last in [false, true] {
        let mut world = crate::World::new();
        let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (a, old) = insert();
        let (b, new) = insert();
        let (piece, unit) = insert();
        attach_part(&mut UnitStep::for_tick(&mut world, unit), Some(old));
        let mut link = PartLink::Detach;
        if last {
            world.units_mut().release_holder(a).unwrap();
            world.units_mut().release_holder(piece).unwrap();
            let next = link.advance(UnitStep::for_tick(&mut world, unit), Some(new), false).unwrap();
            assert_eq!(next.unit, Some(unit));
            assert_eq!(world.units().get(a).unwrap().complex.next_part, Some(piece));
            let prev = link.advance(UnitStep::for_tick(&mut world, unit), Some(new), false).unwrap();
            assert_eq!(prev.unit, Some(old));
            assert_eq!(world.units().get(a).unwrap().complex.next_part, None);
            assert_eq!(world.units().get(piece).unwrap().complex.previous_part, Some(a));
        }
        assert!(link.advance(UnitStep::for_tick(&mut world, unit), Some(new), false).is_none());
        assert_eq!(world.units().get(a).unwrap().complex.next_part, None);
        assert_eq!(world.units().get(piece).unwrap().complex.previous_part, Some(b));
        assert_eq!(world.units().get(b).unwrap().complex.next_part, Some(piece));
        assert_eq!(world.units().holders(b), Some(2));
    }
}

#[test]
fn linked_parts_retain_both_generations_before_the_first_deactivation() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (previous_id, previous) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut piece = crate::world::Unit::new(true);
    piece.unit.unit_class = Some(class);
    piece.rts.unit_id = 77;
    let (id, unit) = world.units_mut().insert(Box::new(piece), false);
    let step = crate::units::step::UnitStep::new(&mut world, unit, false);
    assert!(PartLink::Detach.advance(step, Some(previous), true).is_none());
    assert_eq!(world.units().get(id).unwrap().complex.previous_part, Some(previous_id));
    assert_eq!(world.units().get(previous_id).unwrap().complex.next_part, Some(id));
    assert_eq!(world.units().holders(previous_id), Some(2));
    assert_eq!(world.units().holders(id), Some(3));
    assert_eq!(crate::app::active_ffi::active_list_in(&world, crate::app::active::StepList::Deactivate), [77]);
}

#[test]
fn replacing_a_resource_keeps_the_link_through_the_last_release() {
    use crate::units::step::UnitStep;
    use crate::world::Unit;
    for last in [false, true] {
        let mut world = crate::World::new();
        let (old, previous) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (new, next) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        // Resource users are keyed by the saved unit ID, independently of arena slots.
        world.units_mut().get_mut(old).unwrap().rts.unit_id = 7;
        world.units_mut().get_mut(new).unwrap().rts.unit_id = 8;
        let (worker, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        UnitStep::new(&mut world, handle, false).acquire_resource(Some(previous));
        if last {
            assert_eq!(world.units_mut().release_holder(old), Some(1));
        }
        let mut step = UnitStep::new(&mut world, handle, false);
        assert_eq!(step.release_resource(), Some(None));
        let release = step.detach_resource(Some(next));
        assert_eq!(release.is_some(), last);
        assert_eq!(world.units_mut().resource_users(previous), 0);
        if last {
            assert_eq!(world.units().get(worker).unwrap().complex.gathered_resource, Some(old));
            assert_eq!(world.units().holders(new), Some(1));
            world.units_mut().remove(old);
            UnitStep::new(&mut world, handle, false).install_resource(Some(next));
        } else {
            assert_eq!(world.units().holders(old), Some(1));
        }
        assert_eq!(world.units().get(worker).unwrap().complex.gathered_resource, Some(new));
        assert_eq!(world.units().holders(new), Some(2));
        assert_eq!(world.units_mut().resource_users(next), 1);
    }
}

#[test]
fn departure_rechecks_effects_after_each_destructor_before_stowing() {
    use crate::units::step::UnitStep;
    use crate::world::{effects::EffectHandle, outputs::Output, Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut row = UnitClass::new();
    row.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    world.unit_classes_mut().insert(class, row);
    let mut piece = Box::new(Unit::new(true));
    piece.unit.unit_class = Some(class);
    piece.complex.collision_state = 5;
    piece.complex.conversion_effect.value = 11;
    piece.complex.heal_effect.value = 12;
    piece.complex.fire_effect.value = 13;
    piece.complex.is_tinted = true;
    let (id, unit) = world.units_mut().insert(piece, true);
    let mut departure = Cleanup::Begin;
    let next = |stage: &mut Cleanup, world: &mut crate::World| {
        stage.advance(UnitStep::for_tick(world, unit), CleanupEnd::Detached)
    };
    assert!(matches!(next(&mut departure,&mut world),CleanupCall::Deselect(part) if part==Some(unit)));
    assert_eq!(world.units().get(id).unwrap().complex.collision_state, 0);
    // Deselect can move the part. The retained height is the new one.
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[2][3] = 10.;
    assert!(matches!(next(&mut departure,&mut world),CleanupCall::Move(part,z) if part==Some(unit) && z==10.));
    assert!(matches!(next(&mut departure, &mut world), CleanupCall::Commit));
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(11))]));
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(cx.conversion_effect.value, 11);
    cx.heal_effect.value = 22;
    assert!(matches!(next(&mut departure, &mut world), CleanupCall::Commit));
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(22))]));
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(cx.conversion_effect.value, u32::MAX);
    assert!(cx.is_tinted);
    cx.fire_effect.value = 23;
    assert!(matches!(next(&mut departure, &mut world), CleanupCall::Commit));
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(23))]));
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!(cx.heal_effect.value, u32::MAX);
    assert!(!cx.is_tinted);
    assert_eq!(cx.fire_effect.value, 23);
    assert!(matches!(next(&mut departure, &mut world), CleanupCall::Done(None)));
    assert_eq!(world.units().get(id).unwrap().complex.fire_effect.value, 0);
}

#[test]
fn off_map_finish_uses_the_latest_reason_after_effect_cleanup() {
    use crate::units::{cu_cargo::Stow, obj_fields::ImageLink, player_lists::EeUnitsOffMapInfo, step::UnitStep};
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut piece = Box::new(crate::world::Unit::new(true));
    piece.rts.player = Some(owner);
    let (_, unit) = world.units_mut().insert(piece, true);
    let mut player = Box::new(crate::world::Player::new());
    player
        .lists
        .get_or_insert_with(Default::default)
        .off_map
        .push(EeUnitsOffMapInfo { unit: ImageLink::to(Some(unit)), ..Default::default() });
    world.set_player(owner, player);
    for (destination, reason) in [
        (CleanupEnd::Spell(crate::units::player_lists::SpellDeparture::TimeWarp), 3),
        (CleanupEnd::Cargo { carrier: None, method: Stow::Garrison }, 7),
    ] {
        let result = Cleanup::Finish.advance(UnitStep::for_tick(&mut world, unit), destination);
        assert!(matches!(result, CleanupCall::Done(None)));
        assert_eq!(world.player(owner).unwrap().lists.as_ref().unwrap().off_map[0].reason, reason);
    }
}

#[test]
fn killing_preserves_motion_and_keeps_goals_until_effect_callbacks_return() {
    use crate::units::step::UnitStep;
    use crate::world::{effects::EffectHandle, outputs::Output, Unit};
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation, true, 12);
    let mut piece = Box::new(Unit::new(true));
    piece.complex.conversion_effect.value = u32::MAX;
    piece.complex.heal_effect.value = 22;
    piece.complex.is_tinted = true;
    piece.complex.velocity = 5.;
    piece.complex.goal_state = Some(goal);
    piece.complex.active_goal = Some(goal);
    let (id, unit) = world.units_mut().insert(piece, true);
    let mut departure = Cleanup::Release(AttachedEffect::Conversion);
    let mut next = |world: &mut crate::World| departure.advance(UnitStep::for_tick(world, unit), CleanupEnd::Killed);
    assert!(matches!(next(&mut world), CleanupCall::Commit));
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(22))]));
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!(cx.heal_effect.value, 22);
    assert_eq!(cx.goal_state, Some(goal));
    assert_eq!(cx.active_goal, Some(goal));
    assert!(cx.is_tinted);
    assert!(matches!(next(&mut world), CleanupCall::Done(None)));
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!(cx.heal_effect.value, u32::MAX);
    assert!(!cx.is_tinted);
    assert_eq!(cx.velocity, 5.);
    assert_eq!(cx.goal_state, None);
    assert_eq!(cx.active_goal, None);
}

#[test]
fn reactivation_retains_the_airport_once_and_preserves_cloak_tint() {
    use crate::units::step::UnitStep;
    use crate::world::{Player, Unit, UnitClass};
    for cloaked in [true, false] {
        let mut world = crate::World::new();
        let control = world.atcs_mut().insert(Default::default());
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.objects.air_traffic[0] = Some(control);
        world.set_player(owner, player);
        let class_id = crate::ids::ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
        class.fields.air_traffic_type = 1;
        world.unit_classes_mut().insert(class_id, class);
        let mut piece = Box::new(Unit::new(true));
        piece.unit.unit_class = Some(class_id);
        piece.rts.player = Some(owner);
        piece.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        piece.complex.is_disabled = true;
        piece.complex.disabled_reason = Some(known::calamity::TELEPORT);
        piece.complex.is_tinted = true;
        piece.complex.cloaked = if cloaked { 10 } else { 0 };
        let (key, unit) = world.units_mut().insert(piece, true);
        UnitStep::for_tick(&mut world, unit).enable();
        assert_eq!(world.units().get(key).unwrap().complex.disabled_reason, None);
        // an enabled unit is left alone
        world.units_mut().get_mut(key).unwrap().complex.disabled_reason = Some(known::calamity::TELEPORT);
        UnitStep::for_tick(&mut world, unit).enable();
        let cx = &world.units().get(key).unwrap().complex;
        assert!(!cx.is_disabled);
        assert_eq!(cx.disabled_reason, Some(known::calamity::TELEPORT));
        assert_eq!(cx.is_tinted, cloaked);
        assert_eq!(world.atcs().get(control).unwrap().slots.len(), 1);
        assert_eq!(world.units().holders(key), Some(2));
    }
}

#[test]
fn releasing_one_graphic_leaves_the_other_effects_and_tint_alone() {
    use crate::units::step::UnitStep;
    use crate::world::{effects::EffectHandle, outputs::Output, Unit};
    let mut world = crate::World::new();
    let mut piece = Box::new(Unit::new(true));
    piece.complex.conversion_effect.value = 11;
    piece.complex.heal_effect.value = 12;
    piece.complex.fire_effect.value = 13;
    piece.complex.is_tinted = true;
    let (id, unit) = world.units_mut().insert(piece, true);
    let mut cleanup = Cleanup::Release(AttachedEffect::Conversion);
    let mut next = |world: &mut crate::World| cleanup.advance(UnitStep::for_tick(world, unit), CleanupEnd::Single);
    assert!(matches!(next(&mut world), CleanupCall::Commit));
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(11))]));
    assert_eq!(world.units().get(id).unwrap().complex.conversion_effect.value, 11);
    assert!(matches!(next(&mut world), CleanupCall::Done(None)));
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!(cx.conversion_effect.value, u32::MAX);
    assert_eq!(cx.heal_effect.value, 12);
    assert_eq!(cx.fire_effect.value, 13);
    assert!(cx.is_tinted);
}

#[test]
fn cloak_removal_keeps_the_owner_and_ignores_negative_handles() {
    use crate::units::step::UnitStep;
    use crate::world::{effects::EffectHandle, outputs::Output, Unit};
    for recycle in [false, true] {
        let mut world = crate::World::new();
        let mut piece = Box::new(Unit::new(true));
        piece.complex.cloaked = u32::MAX;
        let (key, unit) = world.units_mut().insert(piece, true);
        let next = |cleanup: &mut Cleanup, world: &mut crate::World| {
            cleanup.advance(UnitStep::for_tick(world, unit), CleanupEnd::Single)
        };
        assert!(matches!(next(&mut Cleanup::ReleaseCloak, &mut world), CleanupCall::Done(None)));
        assert_eq!(world.units().get(key).unwrap().complex.cloaked, u32::MAX);
        world.units_mut().get_mut(key).unwrap().complex.cloaked = 8;
        let mut cleanup = Cleanup::ReleaseCloak;
        assert!(matches!(next(&mut cleanup, &mut world), CleanupCall::Commit));
        assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(8))]));
        assert_eq!(world.units().get(key).unwrap().complex.cloaked, 8);
        if recycle {
            let mut replacement = world.units_mut().remove(key).unwrap().unit;
            replacement.complex.cloaked = 12;
            assert_eq!(world.units_mut().insert(replacement, true).1, unit);
        }
        assert!(matches!(next(&mut cleanup, &mut world), CleanupCall::Done(None)));
        assert_eq!(world.units().get_by_handle(unit).unwrap().complex.cloaked, if recycle { 12 } else { 0 });
        if !recycle {
            assert!(matches!(next(&mut Cleanup::ReleaseCloak, &mut world), CleanupCall::Done(None)));
            assert!(world.take_outputs().is_none());
        }
    }
}

#[test]
fn claim_refresh_waits_for_airport_queues_and_preserves_classless_units() {
    use crate::units::step::UnitStep;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut airport = UnitClass::new();
    airport.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
    airport.fields.air_traffic_type = 1;
    world.unit_classes_mut().insert(class, airport);
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let mut piece = Box::new(Unit::new(true));
    piece.complex.goal_state = Some(goal);
    let (key, _) = world.units_mut().insert(piece, false);
    assert!(!UnitStep::retained(&mut world, key).refresh_after_claim());
    assert_eq!(world.units().get(key).unwrap().complex.goal_state, Some(goal));
    world.units_mut().get_mut(key).unwrap().unit.unit_class = Some(class);
    assert!(UnitStep::retained(&mut world, key).refresh_after_claim());
    assert_eq!(world.units().get(key).unwrap().complex.goal_state, Some(goal));
    world.unit_classes_mut().get_mut(class).unwrap().fields.air_traffic_type = 0;
    assert!(!UnitStep::retained(&mut world, key).refresh_after_claim());
    assert!(world.units().get(key).unwrap().complex.goal_state.is_none());
}
