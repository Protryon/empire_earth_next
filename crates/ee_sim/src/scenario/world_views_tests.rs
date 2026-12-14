//! The world channel's view answers over the world views' fake objects (world/view_tests.rs' fixture).

use std::ffi::c_void;

use super::*;
use crate::world::view_tests::{addr, fixture, Fixture};

/// The fixture's units by id; one effect record.
struct Look<'f> {
    f: &'f Fixture,
    effect: EeScenarioEffectFields,
}

impl Lookups for Look<'_> {
    fn unit(&self, id: i64) -> u64 {
        match id as u32 {
            0x0100_0001 => self.f.tree_addr as u64,
            0x0100_0002 => self.f.soldier_addr as u64,
            _ => 0,
        }
    }
    fn effect(&self, _: *mut c_void) -> Option<EeScenarioEffectFields> {
        Some(self.effect)
    }
    fn area_center(&self, index: i64) -> i64 {
        index + 1
    }
    fn area(&self, _: i64) -> Option<crate::ids::ScenarioElementId> {
        None
    }
    fn object(&self, _: i64) -> Option<crate::ids::ScenarioElementId> {
        None
    }
    fn trigger(&self, _: i64) -> Option<crate::ids::ScenarioElementId> {
        None
    }
    fn change_unit(&self, _: u32, _: bool, _: u64, _: i32, _: u32, _: bool, _: i32) {}
}

/// `answer(op, a)` over the fixture, on a context whose unit is `unit`.
fn ask(f: &Fixture, unit: usize, op: u32, a: [i64; 6]) -> Option<i64> {
    let look =
        Look { f, effect: EeScenarioEffectFields { mTechnology: -3, mTaskArea: 0xffff_fff0, ..Default::default() } };
    let mut ctx = crate::scenario::entry::EeScenarioHostContext { unit: unit as *mut c_void, ..Default::default() };
    let mut target = crate::scenario::host::ScenarioHostTarget::Host(&mut ctx);
    answer_from(Some(WorldView::fixture(&f.world)), (op, &a), &mut target, &look)
}

const SOLDIER: i64 = 0x0100_0002;
const TREE: i64 = 0x0100_0001;

/// Registers a live container unit matching `f.tree` in the global `World::units()` arena so `UnitView::container()`
/// resolves `f.soldier.complex.mContainer` through the real `UnitId` path; removes it on drop.
struct ArenaContainerGuard;

impl ArenaContainerGuard {
    fn install(f: &mut Fixture) -> Self {
        crate::scenario::world_views::write_world(|w| {
            w.units_mut().get_mut(f.soldier_id).unwrap().complex.mContainer = Some(f.tree_id);
        });
        Self
    }
}

#[test]
fn a_transport_is_identified_by_its_class() {
    let f = crate::world::view_tests::fixture_with_category(
        crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32,
    );
    assert_eq!(ask(&f, 0, EE_SCENARIO_WORLD_UNIT, [SOLDIER, EE_SCENARIO_UV_TRANSPORT, 0, 0, 0, 0]), Some(1));
}

#[test]
fn a_unit_s_values_by_id() {
    let mut f = fixture();
    write_world(|world| world.units_mut().get_mut(f.soldier_id).unwrap().complex.mContainer = None);
    // A complex unit without a container reports -1. A plain unit has no
    // complex record and follows the missing-field fallback instead.
    assert_eq!(ask(&f, 0, EE_SCENARIO_WORLD_UNIT, [SOLDIER, EE_SCENARIO_UV_CONTAINER, 0, 0, 0, 0]), Some(-1));
    let _container = ArenaContainerGuard::install(&mut f);
    let v = |field| ask(&f, 0, EE_SCENARIO_WORLD_UNIT, [SOLDIER, field, 0, 0, 0, 0]);
    assert_eq!(v(EE_SCENARIO_UV_EXISTS), Some(1));
    assert_eq!(ask(&f, 0, EE_SCENARIO_WORLD_UNIT, [7, EE_SCENARIO_UV_EXISTS, 0, 0, 0, 0]), Some(0));
    assert_eq!(v(EE_SCENARIO_UV_COMPLEX), Some(1));
    assert_eq!(v(EE_SCENARIO_UV_HIT_POINTS), Some(90));
    assert_eq!(v(EE_SCENARIO_UV_DAMAGED), Some(1));
    assert_eq!((v(EE_SCENARIO_UV_TILE_X), v(EE_SCENARIO_UV_TILE_Y)), (Some(1), Some(1)));
    assert_eq!(v(EE_SCENARIO_UV_ON_TILE), Some(1));
    assert_eq!((v(EE_SCENARIO_UV_PLAYER), v(EE_SCENARIO_UV_PLAYER_INDEX)), (Some(1), Some(1)));
    assert_eq!((v(EE_SCENARIO_UV_TYPE), v(EE_SCENARIO_UV_CATEGORY)), (Some(0x2e7), Some(6)));
    assert_eq!(v(EE_SCENARIO_UV_COMMAND), Some(5000));
    assert_eq!((v(EE_SCENARIO_UV_WALL), v(EE_SCENARIO_UV_HAS_GOAL)), (Some(1), Some(1)));
    assert_eq!(v(EE_SCENARIO_UV_ID), Some(SOLDIER));
    assert_eq!(v(EE_SCENARIO_UV_CONTAINER), Some(TREE));
    assert_eq!(v(EE_SCENARIO_UV_CARGO), Some(2));
    assert_eq!(v(EE_SCENARIO_UV_TRANSPORT), Some(0));
    // the tree is an EEUnit without a class: the class's values are 0, as no read reached them
    let tree = |field| ask(&f, 0, EE_SCENARIO_WORLD_UNIT, [TREE, field, 0, 0, 0, 0]);
    assert_eq!(tree(EE_SCENARIO_UV_CONTAINER), Some(0));
    assert_eq!(
        (tree(EE_SCENARIO_UV_COMPLEX), tree(EE_SCENARIO_UV_TYPE), tree(EE_SCENARIO_UV_HIT_POINTS)),
        (Some(0), Some(0), Some(40))
    );
}

#[test]
fn the_effect_run_s_reads_of_units_tiles_and_the_effect() {
    let mut f = fixture();
    let _container = ArenaContainerGuard::install(&mut f);
    let x = |op, a0| ask(&f, 0, op, [a0, 0, 0, 0, 0, 0]);
    assert_eq!((x(EE_SCENARIO_WX_UNIT_TILE_X, SOLDIER), x(EE_SCENARIO_WX_UNIT_ON_TILE, SOLDIER)), (Some(1), Some(1)));
    assert_eq!(x(EE_SCENARIO_WX_UNIT_IN_CONTAINER, SOLDIER), Some(1));
    assert_eq!(x(EE_SCENARIO_WX_CONTAINER_NULL, SOLDIER), Some(0));
    assert_eq!(x(EE_SCENARIO_WX_CONTAINER_ON_TILE, SOLDIER), Some(1));
    assert_eq!(x(EE_SCENARIO_WX_CATEGORY, SOLDIER), Some(6));
    assert_eq!(x(EE_SCENARIO_WX_GOAL_KIND, SOLDIER), Some(11));
    assert_eq!(x(EE_SCENARIO_WX_UNIT_Z, SOLDIER), Some(bits(30.0)));
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_LOCATION_AT, [SOLDIER, 1, 3, 0, 0, 0]), Some(bits(20.0)));
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_LOCATION_AT, [SOLDIER, 4, 0, 0, 0, 0]), None);
    // the map: tile (1, 0) missing, (0, 0) deep water (terrain 1)
    let tile = |op, x, y| ask(&f, 0, op, [x, y, 0, 0, 0, 0]);
    assert_eq!((tile(EE_SCENARIO_WX_TILE_EXISTS, 0, 0), tile(EE_SCENARIO_WX_TILE_EXISTS, 1, 0)), (Some(1), Some(0)));
    assert_eq!(tile(EE_SCENARIO_WX_TILE_WATER, 0, 0), Some(1));
    assert_eq!(tile(EE_SCENARIO_WX_TILE_HEIGHT, 1, 1), Some(bits(1.0)));
    assert_eq!(x(EE_SCENARIO_WX_EFFECT_TECH, 0), Some(-3));
    assert_eq!(x(EE_SCENARIO_WX_EFFECT_TASK_AREA, 0), Some(0xffff_fff0));
    assert_eq!(x(EE_SCENARIO_WX_PLAYER_IS_CURRENT, 1), Some(1));
    assert_eq!(x(EE_SCENARIO_WX_PLAYER_IS_CURRENT, 0), Some(0));
    assert_eq!(x(EE_SCENARIO_WX_CLASS_COUNT, 0), Some(1));
    // a statement on C++ objects stays the C++ host's
    assert_eq!(x(EE_SCENARIO_WX_DETACH, SOLDIER), None);
}

#[test]
fn the_class_attribute_reads_on_handles_and_the_world_s() {
    let f = fixture();
    let k = |op, a0: usize| ask(&f, 0, op, [a0 as i64, 0, 0, 0, 0, 0]);
    assert_eq!(k(EE_SCENARIO_WK_PLAYER, 1), Some(f.player_addr as i64));
    assert_eq!(k(EE_SCENARIO_WK_PLAYER_ID, f.player_addr), Some(1));
    assert_eq!(k(EE_SCENARIO_WK_FIRST_UNIT, f.player_addr), Some(f.tree_addr as i64));
    assert_eq!(k(EE_SCENARIO_WK_NEXT_UNIT, f.tree_addr), Some(f.soldier_addr as i64));
    assert_eq!(k(EE_SCENARIO_WK_UNIT_CLASS, f.soldier_addr), Some(f.class_addr as i64));
    assert_eq!(k(EE_SCENARIO_WK_UNIT_COMPLEX, f.tree_addr), Some(0));
    assert_eq!(k(EE_SCENARIO_WK_CLASS_FIELDS, f.class_addr), Some(f.class_fields_addr as i64));
    assert_eq!(k(EE_SCENARIO_WK_UPGRADE_FIELDS, addr(&*f.stats)), Some(addr(&f.stats.fields) as i64));
    assert_eq!(k(EE_SCENARIO_WORLD_CURRENT_PLAYER, 0), Some(1));
    assert_eq!(k(EE_SCENARIO_WC_MAP_SIZE, 0), Some(2));
    assert_eq!(k(EE_SCENARIO_WY_UNIT_ID, f.soldier_addr), Some(SOLDIER));
    assert_eq!(k(EE_SCENARIO_WORLD_AREA_CENTER, 4), Some(5));
}

#[test]
fn the_unit_change_reads_the_context_s_unit() {
    let f = fixture();
    let soldier = f.soldier_addr;
    let cu = |unit, field| ask(&f, unit, EE_SCENARIO_WORLD_CU_VALUE, [field, 0, 0, 0, 0, 0]);
    assert_eq!(cu(soldier, EE_SCENARIO_CU_EXISTS), Some(1));
    assert_eq!(cu(0, EE_SCENARIO_CU_EXISTS), Some(0));
    assert_eq!(
        (cu(soldier, EE_SCENARIO_CU_HIT_POINTS), cu(soldier, EE_SCENARIO_CU_MAX_HIT_POINTS)),
        (Some(90), Some(150))
    );
    assert_eq!(cu(soldier, EE_SCENARIO_CU_POWER), Some(-2));
    assert_eq!(cu(soldier, EE_SCENARIO_CU_CATEGORY), Some(6));
}

#[test]
fn the_camera_statements_of_the_rounds_and_the_effects() {
    use crate::scenario::cinematic::*;
    use crate::scenario::manager_compose::EE_SCENARIO_ROUND_CAMERA_ZOOM_FIELD;
    assert_eq!(camera_op(EE_SCENARIO_ROUND_CAMERA_SET_MODE, 2, true), Some((EE_SCENARIO_CAMERA_SET_MODE, 2)));
    assert_eq!(camera_op(EE_SCENARIO_ROUND_CAMERA_ZOOM_FIELD, 0, true), Some((EE_SCENARIO_CAMERA_ZOOM, 0)));
    assert_eq!(camera_op(EE_SCENARIO_WORLD_CAMERA_MODE, 0, false), Some((EE_SCENARIO_CAMERA_SET_MODE, 3)));
    assert_eq!(camera_op(EE_SCENARIO_WX_CAMERA_SET_ZOOM, 7, false), Some((EE_SCENARIO_CAMERA_SET_ZOOM, 7)));
    assert_eq!(camera_op(EE_SCENARIO_ROUND_NUM_PLAYERS, 0, true), None);
    assert_eq!(camera_op(EE_SCENARIO_WX_DETACH, 0, false), None);
}

#[test]
fn a_player_s_index_is_the_last_slot_holding_it() {
    let mut f = fixture();
    let p = f.player_addr as u64;
    f.world.rts.mPlayers[0] = p as *mut _;
    let w = WorldView::fixture(&f.world);
    assert_eq!(player_index(&w, p), 1);
    assert_eq!(player_index(&w, 0x10), -1);
}

#[test]
fn the_events_rounds_and_host_reads_from_the_views() {
    let f = fixture();
    let world = Some(WorldView::fixture(&f.world));
    let (player, tree, soldier) = (f.player_addr as i64, f.tree_addr as i64, f.soldier_addr as i64);
    let ev = |op, a0, a1| event_from(world, (op, &[a0, a1, 0, 0]));
    let round = |op, a| round_from(world, (op, a));
    assert_eq!(ev(EE_SCENARIO_EV_PLAYER, 1, 0), Some(player));
    assert_eq!(ev(EE_SCENARIO_EV_PLAYER_ID, player, 0), Some(1));
    assert_eq!(ev(EE_SCENARIO_EV_FIRST_UNIT, player, 0), Some(tree));
    assert_eq!(ev(EE_SCENARIO_EV_NEXT_UNIT, tree, 0), Some(soldier));
    assert_eq!(ev(EE_SCENARIO_EV_UNIT_TYPE, soldier, 0), Some(0x2e7));
    assert_eq!(ev(EE_SCENARIO_EV_UNIT_COMPLEX, tree, 0), Some(0));
    assert_eq!(ev(EE_SCENARIO_EV_COMPLEX_AS_UNIT, soldier, 0), Some(soldier));
    assert_eq!(ev(EE_SCENARIO_EV_SOUND, 3, 0), None);
    assert_eq!(round(EE_SCENARIO_ROUND_NUM_PLAYERS, 0), Some(2));
    assert_eq!(
        (round(EE_SCENARIO_ROUND_PLAYER_EXISTS, 1), round(EE_SCENARIO_ROUND_PLAYER_EXISTS, 0)),
        (Some(1), Some(0))
    );
    assert_eq!(round(EE_SCENARIO_ROUND_GAME_SPEED, 0), Some(bits(1.5)));
    // A unit resolver may itself enter the simulation. Resolve before borrowing to inspect the unit.
    let mut unit = |id: i64| read_world(|w| if id == SOLDIER { w.units().handle_of(f.soldier_id).unwrap() } else { 0 });
    let none = |_: i32| None;
    let mut rd = |op, a, b| read_from(world, (op, a, b), &mut unit, &none);
    crate::app::unit_sets::replace_records(&[
        Default::default(),
        Default::default(),
        crate::app::unit_sets::DbUnitSet { mID: 2, mUnitTypes: [9, 0, 0, 0, 0, 0, 0, 0], ..Default::default() },
    ]);
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_SET_COUNT, 0, 0), Some(3));
    assert_eq!(rd(EE_SCENARIO_READ_CATEGORY_IN_SET, 9, 2), Some(1));
    assert_eq!(rd(EE_SCENARIO_READ_CATEGORY_IN_SET, 8, 2), Some(0));
    write_world(|w| w.player_by_handle_mut(f.player_addr as u64).unwrap().stats_store.raise(5, 19, 1, 0));
    assert_eq!(rd(EE_SCENARIO_READ_STATISTIC, 1, 5), Some(19));
    assert_eq!(rd(EE_SCENARIO_READ_STATISTIC, 0, 5), Some(0));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_SET_HAS, 1, 9), Some(-1));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_SET_HAS, 2, 9), Some(1));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_SET_HAS, 2, 8), Some(0));
    assert_eq!(rd(EE_SCENARIO_READ_NUM_PLAYERS, 0, 0), Some(2));
    assert_eq!(rd(EE_SCENARIO_READ_PLAYER_EXISTS, -1, 0), Some(0));
    assert_eq!(rd(EE_SCENARIO_READ_PLAYER_HUMAN, -1, 0), Some(0));
    assert_eq!(rd(EE_SCENARIO_READ_PLAYER_ID, 1, 0), Some(1));
    assert_eq!(rd(EE_SCENARIO_READ_RESOURCE, 1, 3), Some(500));
    assert_eq!(rd(EE_SCENARIO_READ_RESOURCE, 1, -1), None);
    assert_eq!(rd(EE_SCENARIO_READ_RESOURCE, 1, 7), None);
    assert_eq!(rd(EE_SCENARIO_READ_MAP_SIZE, 0, 0), Some(7 | (8 << 32)));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_TILE_OF, SOLDIER as i32, 0), Some(1 | (1 << 32)));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_CLASS_TYPE, SOLDIER as i32, 0), Some(0x2e7));
    assert_eq!(rd(EE_SCENARIO_READ_UNIT_RANGE, SOLDIER as i32, 0), Some(bits(5.5)));
    assert_eq!(rd(EE_SCENARIO_READ_OBJECT_EXISTS, 4, 0), Some(0));
    assert_eq!(
        (rd(EE_SCENARIO_READ_MAP_TILE_EXISTS, 0, 0), rd(EE_SCENARIO_READ_MAP_TILE_EXISTS, -1, 0)),
        (Some(1), Some(0))
    );
    assert_eq!(rd(EE_SCENARIO_READ_RANDOM, 0, 9), None);
}

#[test]
fn a_gate_part_s_lock_and_a_graphic_effect_s_kind_on_the_handles_the_run_answered() {
    let f = fixture();
    let soldier = f.soldier_addr as i64;
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_PART_LOCKED, [soldier, 0, 0, 0, 0, 0]), Some(0));
    crate::scenario::world_views::write_world(|w| {
        w.units_mut().get_mut(f.soldier_id).unwrap().complex.mIsLocked = true;
    });
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_PART_LOCKED, [soldier, 0, 0, 0, 0, 0]), Some(1));
    // Detached effects remain usable by their owners but cease to be scenario rows.
    let shared = crate::world::game_hooks::shared();
    let records = &shared.graphic_effects;
    records.replace(vec![Some(crate::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 23, ..Default::default() },
        object: 0,
        linked: [u32::MAX; 3],
    })]);
    let row = records.get(0);
    records.retain(row);
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_GFX_KIND, [row as i64, 0, 0, 0, 0, 0]), Some(23));
    records.replace(Vec::new());
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_GFX_KIND, [row as i64, 0, 0, 0, 0, 0]), Some(0));
    assert_eq!(records.read(row, |r| r.fields.mKind), Some(23));
    records.release(row);
    assert_eq!(ask(&f, 0, EE_SCENARIO_WX_GFX_KIND, [0, 0, 0, 0, 0, 0]), Some(0));
}

#[test]
fn capture_reads_owned_queues_tile_links_and_player_points() {
    use crate::scenario::sm_capture::*;
    let f = fixture();
    let soldier = f.soldier_addr as u64;
    let player = f.player_addr as u64;
    write_world(|world| {
        let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
        civ.mAvailablePoints = 13;
        civ.mMaxPoints = 27;
        let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
        unit.tile_node = Some(crate::world::unit::RtsUnitLink { next: f.tree_addr, prev: 0 });
        unit.push_owned_goal_queue(Box::default());
        unit.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![0, 99],
            ..Default::default()
        }));
    });
    assert_eq!(capture(EE_SCENARIO_CAP_PLAYER_CIV_AVAILABLE, player, [0, 0]), Some(13));
    assert_eq!(capture(EE_SCENARIO_CAP_PLAYER_CIV_MAX, player, [0, 0]), Some(27));
    assert_eq!(capture(EE_SCENARIO_CAP_PLAYER_CIV_MAX, 0, [0, 0]), Some(0));
    assert_eq!(capture(EE_SCENARIO_CAP_NEXT_UNIT, soldier, [0, 0]), Some(f.tree_addr as i64));
    assert_eq!(capture(EE_SCENARIO_CAP_QUEUE_LEN, soldier, [1, 0]), Some(2));
    assert_eq!(capture(EE_SCENARIO_CAP_QUEUE_GOAL, soldier, [1, 1]), Some(99));
    assert_eq!(capture(EE_SCENARIO_CAP_QUEUE_GOAL, soldier, [1, 2]), Some(0));
    assert_eq!(capture(EE_SCENARIO_CAP_QUEUE_LEN, soldier, [2, 0]), Some(0));
}

#[test]
fn the_capture_reads_a_goal_s_kind_from_its_head() {
    let f = fixture();
    let world = Some(WorldView::fixture(&f.world));
    let goal = crate::units::goal_obj::goal_new(0x2a, false);
    let kind = capture_from(world, (crate::scenario::sm_capture::EE_SCENARIO_CAP_GOAL_KIND, goal, [0, 0]));
    crate::units::goal_obj::dealloc(goal);
    assert_eq!(kind, Some(0x2a));
}

#[test]
fn the_capture_answers_no_element_record_by_address() {
    // the retired record reads (manager 50, condition 60, trigger 62, object 65, effect 68) handed the element's id
    // back as if it were its record's address; sm_capture.rs reads the records in the scenario store by id now
    let f = fixture();
    let world = Some(WorldView::fixture(&f.world));
    let oid = crate::scenario::store::new_element(crate::scenario::lists::EE_SCENARIO_LIST_OBJECTS).unwrap();
    for op in [50, 60, 62, 65, 68] {
        assert_eq!(capture_from(world, (op, oid.to_raw(), [0, 0])), None, "op {op}");
    }
    crate::scenario::store::remove_element(oid);
}

#[test]
fn cinematic_commands_read_and_write_the_matching_key_fields() {
    use ScenarioCameraCommand as Cmd;
    let mut key = crate::scenario::store::ScenarioCameraKey::default();
    let Cmd::GetLocation(pt) = key_command(0.0, &mut key, EE_SCENARIO_ROUND_CAMERA_GET_LOCATION).unwrap() else {
        panic!("expected a focus destination")
    };
    pt.x = 37.0;
    let Cmd::GetOffsetTurn(turn) = key_command(0.0, &mut key, EE_SCENARIO_ROUND_CAMERA_GET_OFFSET_TURN).unwrap() else {
        panic!("expected an offset turn destination")
    };
    turn.m[0][1] = 0.75;
    assert_eq!(key.focus.x, 37.0);
    assert_eq!(key.offset.x, 0.0);
    assert_eq!(key.view_turn.m[0][1], 0.0);
    let Cmd::SetOffsetTurn(turn) = key_command(0.0, &mut key, EE_SCENARIO_ROUND_CAMERA_SET_OFFSET_TURN).unwrap() else {
        panic!("expected the saved offset turn")
    };
    assert_eq!(turn.m[0][1], 0.75);
}

#[test]
fn change_unit_keeps_resource_writes_on_the_part_and_complex_writes_on_its_owner() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Unit::new(true));
    owner.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    owner.complex.mUnitVariables = vec![8, 7];
    let (cid, _) = world.units_mut().insert(owner, false);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    part.unit.mComplexUnit = Some(cid);
    let (uid, handle) = world.units_mut().insert(part, false);
    for (field, value, expected) in [
        (EE_SCENARIO_CU_RESOURCE_AMOUNT, -5, -5),
        (EE_SCENARIO_CU_FLIGHT_TIME, 4000, 4000),
        (EE_SCENARIO_CU_VARIABLE + 1, -12, -12),
        (EE_SCENARIO_CU_VARIABLE + 2, 17, 0),
        (EE_SCENARIO_CU_AMMUNITION, -1, i64::from(u32::MAX)),
        (EE_SCENARIO_CU_POWER, 8, 8),
        (EE_SCENARIO_CU_ROTTING, 91, 91),
        (EE_SCENARIO_CU_RELOAD_TIMER, 7, 7),
    ] {
        assert_eq!(UnitEdit::from_field(field, value).unwrap().apply(&mut world, handle), Some(0));
        assert_eq!(change_unit_value(&world, handle, field), expected);
    }
    UnitEdit::from_field(EE_SCENARIO_CU_RESOURCE_TYPE, 5).unwrap().apply(&mut world, handle).unwrap();
    assert_eq!(world.units().get(uid).unwrap().unit.mResourceType, 5);
    assert_eq!(world.units().get(cid).unwrap().complex.mUnitVariables, [8, -12]);
    assert_eq!(UnitEdit::Power(0).apply(&mut world, 0), None);
    assert_eq!(UnitEdit::FlightTime(0).apply(&mut world, 0), Some(0));
    for field in [EE_SCENARIO_CU_GARRISON, EE_SCENARIO_CU_BUILT, EE_SCENARIO_CU_HIT_POINTS, EE_SCENARIO_CU_KILL] {
        assert!(UnitEdit::from_field(field, 0).is_none());
    }
}
