//! effect.rs, effect_ai.rs and task.rs over a world that logs its calls.

use crate::scenario::effect_trace::Trace;
use crate::scenario::host::ScenarioRead;
use crate::scenario::placement::TileQuery;
use crate::unit_ids::EEUnitActionID;
use crate::world::graphic_effects::GraphicEffectId;
use ee_data::known;
use std::collections::BTreeMap;

use super::*;
use crate::scenario::fields::{effect_defaults, EeScenarioObjectFields};

fn execute(h: &mut World, fields: &EeScenarioEffectFields, cinematic: bool, sim_world: &mut crate::World) {
    super::execute(h, &Action::read(fields, &[], &[]), cinematic, sim_world);
}

#[derive(Clone, Default)]
struct Unit {
    player: i64,
    hp: i64,
    x: i64,
    y: i64,
    ty: i64,
    category: EEUnitCategory,
    complex: bool,
    command: EEUnitActionID,
    commandable: bool,
    container: i64,
    wall: bool,
}

fn living(player: i64, x: i64, y: i64) -> Unit {
    Unit {
        player,
        hp: 10,
        x,
        y,
        complex: true,
        commandable: true,
        container: -1,
        command: EEUnitActionID::kActionIdle,
        ..Default::default()
    }
}

#[derive(Default)]
struct World {
    log: Vec<String>,
    units: BTreeMap<i64, Unit>,
    objects: BTreeMap<i32, (EeScenarioObjectFields, Vec<i64>)>,
    players: i32,
    current: i64,
    draws: Vec<i64>,
    answers: BTreeMap<Trace, i64>,
    tiles: Vec<(i32, i32)>,
    occupants: BTreeMap<(i32, i32), Vec<UnitHandle>>,
    replace_on_explore: Option<(i32, Vec<i64>)>,
    refused_once: Option<u64>,
    group: Vec<i64>,
}

impl World {
    fn new(players: i32) -> World {
        World { players, current: 1, ..Default::default() }
    }
    fn object(mut self, index: i32, units: &[i64]) -> World {
        self.objects.insert(index, (EeScenarioObjectFields::default(), units.to_vec()));
        self
    }
    fn unit(mut self, id: i64, u: Unit) -> World {
        self.units.insert(id, u);
        self
    }
    fn calls(&self) -> Vec<&str> {
        self.log.iter().map(|s| s.as_str()).collect()
    }
}

impl Host for World {
    fn member_count(&self, object: u32, _world: &crate::World) -> usize {
        self.objects.get(&(object as i32)).map_or(0, |o| o.1.len())
    }
    fn member_at(&self, object: u32, index: usize, _world: &crate::World) -> Option<crate::ids::SavedUnitId> {
        self.objects.get(&(object as i32))?.1.get(index).map(|&id| crate::ids::SavedUnitId::new(id as u32))
    }
    fn selection_check(&self, index: u32, _world: &crate::World) -> Option<u32> {
        self.objects.get(&(index as i32)).map(|o| o.0.selected_by_check)
    }
    fn area_off_map(&mut self, index: u32, _world: &crate::World) -> bool {
        self.area_state(index).is_some_and(|s| s.1)
    }
    fn tile_exists(&self, [x, _]: [i32; 2], _world: &crate::World) -> bool {
        x >= 0
    }
    fn tile_units(&mut self, x: i32, y: i32) -> Vec<UnitHandle> {
        self.occupants.get(&(x, y)).cloned().unwrap_or_default()
    }

    fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
        match op {
            ScenarioRead::NumPlayers => self.players as i64,
            ScenarioRead::PlayerExists(a) => (i32::from(a.raw()) < self.players) as i64,
            ScenarioRead::PlayerHuman(a) => (a.raw() == 1) as i64,
            ScenarioRead::PlayerComputer(a) => (a.raw() >= 2) as i64,
            ScenarioRead::PlayerId(a) => a.raw().into(),
            ScenarioRead::Enemy(a, b) => (a != b) as i64,
            ScenarioRead::CaptureSeed => -1,
            ScenarioRead::Random(a, b) => {
                self.log.push(format!("random {a} {b}"));
                if self.draws.is_empty() {
                    a as i64
                } else {
                    self.draws.remove(0)
                }
            }
            _ => panic!("read {op:?}"),
        }
    }
    fn tiles(&mut self, op: TileQuery, _sim_world: &mut crate::World) -> Vec<(i32, i32)> {
        let TileQuery::Area(a) = op else { panic!("expected area tiles") };
        self.log.push(format!("tiles {a}"));
        self.tiles.clone()
    }
    fn set_player_attribute(
        &mut self,
        player: crate::ids::PlayerId,
        change: crate::scenario::player::SetAttribute,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!(
            "player {} SetAttribute({}, {}, {})",
            player.raw(),
            change.attribute,
            change.mode,
            change.amount
        ));
    }
    fn object(&mut self, index: i32) -> Option<EeScenarioObjectFields> {
        self.objects.get(&index).map(|o| o.0)
    }
    fn graphic_kind(&mut self, index: u32) -> Option<(GraphicEffectId, GraphicKind)> {
        self.log.push(format!("graphic {index}"));
        (index != 0).then_some((GraphicEffectId::from_handle(43).unwrap(), GraphicKind::Weather))
    }
    fn weather(&mut self, graphic: GraphicEffectId, tiles: &[[i32; 2]], _sim_world: &mut crate::World) {
        self.log.push(format!("weather {} {tiles:?}", graphic.handle()));
    }
    fn area_state(&mut self, index: u32) -> Option<(bool, bool)> {
        self.log.push(if index == 0 { "6".into() } else { format!("6 {index}") });
        Some((false, false))
    }
    fn effect_unit(&mut self, id: u32, _sim_world: &crate::World) -> Option<EffectUnit> {
        let u = self.units.get(&i64::from(id))?;
        Some(EffectUnit {
            id,
            complex_handle: if u.complex { Some(UnitHandle::fixture(2)) } else { None },
            hit_points: u.hp as i32,
            turns: true,
            tile: (u.x != -10000).then_some((u.x as i32, u.y as i32)),
            on_tile: u.x != -10000,
            player: crate::ids::PlayerId::from_index(u.player as usize),
            player_index: crate::ids::PlayerId::from_index(u.player as usize),
            unit_type: ClassId::new(u.ty as u16),
            category: Some(u.category),
            command: u.command,
            commandable: u.commandable,
            container: u32::try_from(u.container).ok(),
            wall: u.wall,
            ..Default::default()
        })
    }
    fn record(&mut self, op: Trace, a: &[i64]) -> i64 {
        match op {
            Trace::CurrentPlayer => return self.current,
            Trace::ObjectEvaluate => {
                self.log.push(format!("evaluate {}", a[0]));
                return self.objects.contains_key(&(a[0] as i32)) as i64;
            }
            Trace::StanceExplore => {
                if let Some((index, members)) = self.replace_on_explore.take() {
                    self.objects.get_mut(&index).unwrap().1 = members;
                }
            }
            Trace::GroupNew => self.group.clear(),
            Trace::GroupAdd | Trace::GroupAddTasked => self.group.push(a[0]),
            Trace::GroupCount => return self.group.len() as i64,
            Trace::GroupUnit => return self.group[a[0] as usize],
            Trace::GroupFirst => return self.group.first().copied().unwrap_or(-1),
            _ => {}
        }
        let args: Vec<String> = a.iter().rev().skip_while(|&&v| v == 0).map(|v| v.to_string()).collect();
        let args: Vec<String> = args.into_iter().rev().collect();
        self.log.push(format!("{op} {}", args.join(" ")).trim_end().to_string());
        if op == Trace::CalTryUnit && self.refused_once == Some(a[1] as u64) {
            self.refused_once = None;
            return 0;
        }
        self.answers.get(&op).copied().unwrap_or(0)
    }
}

fn effect(ty: u32) -> EeScenarioEffectFields {
    let mut e = effect_defaults();
    e.kind = ty;
    e
}

/// The log's world calls of `op` (as "op args").
fn of(w: &World, op: Trace) -> Vec<String> {
    let prefix = format!("{op}");
    w.log.iter().filter(|l| l.split(' ').next() == Some(&prefix)).cloned().collect()
}

#[test]
fn flare_follows_the_first_present_units_container_and_stops_at_a_missing_tile() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2)
        .object(0, &[9, 1, 2])
        .unit(1, Unit { container: 3, ..living(1, 1, 1) })
        .unit(2, living(1, 2, 2))
        .unit(3, living(1, 5, 6));
    let mut e = effect(2);
    e.player_action = 11;
    e.uses_location_area = false;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(of(&w, Trace::Flare), [format!("{} 1 5 6", Trace::Flare)]);
    w.log.clear();
    w.units.get_mut(&3).unwrap().x = -10000;
    execute(&mut w, &e, false, sim_world);
    assert!(of(&w, Trace::Flare).is_empty());
}

#[test]
fn victory_ends_the_chosen_players_game_and_stops_their_ai() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4);
    w.answers.insert(Trace::PlayerObserver, 0);
    let mut e = effect(2);
    e.player_action = 0;
    e.player = 4; // every computer player
    execute(&mut w, &e, false, sim_world);
    let r = Trace::PlayerResult;
    let a = Trace::ComputerSetActive;
    assert_eq!(of(&w, r), vec![format!("{r} 2 1"), format!("{r} 3 1")]);
    assert_eq!(of(&w, a), vec![format!("{a} 2"), format!("{a} 3")]);
}

#[test]
fn diplomacy_skips_the_player_itself_and_notices_only_enemies() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4);
    let mut e = effect(2);
    e.player_action = 3;
    e.player = 8; // player 2
    e.diplomacy_player = 4; // every computer player: 2 and 3
    e.diplomacy = 0;
    execute(&mut w, &e, false, sim_world);
    let s = Trace::SetStance;
    let n = Trace::NoticeTarget;
    assert_eq!(of(&w, s), vec![format!("{s} 2 3")]);
    assert_eq!(of(&w, n), vec![format!("{n} 2 3")]);
}

#[test]
fn trigger_states_write_the_trigger() {
    let sim_world = &mut crate::World::new();
    for (state, want) in
        [(0, vec!["54 9", "54 9 1 1"]), (1, vec!["54 9 1"]), (2, vec!["54 9 2 1"]), (3, vec!["54 9 2"])]
    {
        let mut w = World::new(2);
        let mut e = effect(3);
        e.trigger = 9;
        e.trigger_state = state;
        execute(&mut w, &e, false, sim_world);
        assert_eq!(w.calls(), want);
    }
}

#[test]
fn daylight_hour_and_cinematic_speed_as_the_original_rounds_them() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    let mut e = effect(5);
    e.game_action = 0;
    e.daylight_hour = 9;
    execute(&mut w, &e, false, sim_world);
    let want = (3.0f32 * (1.0f32 / 24.0)).to_bits();
    assert_eq!(w.calls(), vec![format!("62 {want}")]);
    let mut w = World::new(2);
    e.game_action = 4;
    e.daylight_hour = 7;
    execute(&mut w, &e, false, sim_world);
    let speed = 7.0f32 * 0.1f32 + 0.1f32;
    assert_eq!(w.calls(), vec!["77".to_string(), format!("78 {}", speed.to_bits())]);
}

#[test]
fn end_cinematic_waits_for_the_dialogue() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    let mut e = effect(5);
    e.game_action = 5;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), vec!["9", "80"]);
    let mut w = World::new(2);
    w.answers.insert(Trace::DialogIdle, 1);
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), vec!["9", "79"]);
}

#[test]
fn explore_rechecks_members_after_each_order_and_keeps_the_original_bound() {
    let other = 0x8000_0007;
    for (replacement, expected) in [(vec![1], vec!["35 1"]), (vec![1, other, 2], vec!["35 1", "35 2147483655"])] {
        let mut w = World::new(2)
            .object(0, &[1, 2])
            .unit(1, living(1, 0, 0))
            .unit(2, living(1, 1, 0))
            .unit(other, living(1, 2, 0));
        w.replace_on_explore = Some((0, replacement));
        let mut e = effect(1);
        e.object = 0;
        e.stance = 0;
        super::set_units_stance(&mut w, &e, &mut crate::World::new());
        assert_eq!(of(&w, Trace::StanceExplore), expected);
    }
}

#[test]
fn kill_takes_only_living_units_and_evaluates_a_dynamic_object() {
    let sim_world = &mut crate::World::new();
    let mut w =
        World::new(2).object(3, &[10, 11, 12]).unit(10, living(1, 0, 0)).unit(11, Unit { hp: 0, ..living(1, 0, 0) });
    w.objects.get_mut(&3).unwrap().0.is_dynamic = true;
    let mut e = effect(1);
    e.object_action = 3;
    e.object = 3;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), vec!["evaluate 3", "21 10 1"]);
}

#[test]
fn face_skips_dead_units_and_selects_the_requested_turn() {
    let sim_world = &mut crate::World::new();
    let mut e = effect(1);
    e.object_action = 11;
    e.attribute_amount = 90;
    for (immediate, step) in [(false, Trace::FaceGoal), (true, Trace::FaceSet)] {
        let mut w = World::new(2).object(0, &[1, 2]).unit(1, Unit::default()).unit(2, living(1, 0, 0));
        w.answers.insert(Trace::FaceTest, 1);
        e.uses_percent = immediate;
        execute(&mut w, &e, false, sim_world);
        let yaw = (90. * DEGREE).to_bits();
        assert_eq!(w.log, ["evaluate 0".to_owned(), format!("{} 2 {yaw}", Trace::FaceTest), format!("{step} 2 {yaw}")]);
    }
}

#[test]
fn freeze_circles_aircraft_closes_gates_and_leaves_walls() {
    let sim_world = &mut crate::World::new();
    let mut wall = living(1, 0, 0);
    wall.wall = true;
    let mut w = World::new(2)
        .object(0, &[1, 2, 3])
        .unit(
            1,
            Unit {
                category: EEUnitCategory::kUnitCategoryAirplane,
                command: EEUnitActionID::kActionTakeoff,
                ..living(1, 0, 0)
            },
        )
        .unit(2, Unit { category: EEUnitCategory::kUnitCategoryGate, ..living(1, 0, 0) })
        .unit(3, wall);
    let mut e = effect(1);
    e.object_action = 1;
    execute(&mut w, &e, false, sim_world);
    let actions = of(&w, Trace::Action);
    assert_eq!(actions, vec!["24 1 1008", "24 2 15003"]);
    assert_eq!(of(&w, Trace::SetDisabled), vec!["26 1 1", "26 2 1", "26 3 1"]);
    assert_eq!(of(&w, Trace::SetCommandable), vec!["27 1", "27 2", "27 3"]);
}

#[test]
fn owner_converts_farms_last_and_the_newest_first() {
    let sim_world = &mut crate::World::new();
    let farm = |id| Unit { ty: known::unit::B_FARM.raw().into(), ..living(1, id, 0) };
    let mut w = World::new(4)
        .object(0, &[5, 9, 7, 8])
        .unit(5, farm(5))
        .unit(9, farm(9))
        .unit(7, living(1, 0, 0))
        .unit(8, living(1, 0, 0));
    let mut e = effect(1);
    e.object_action = 9;
    e.new_owner = 8; // player 2
    execute(&mut w, &e, false, sim_world);
    let c = Trace::Convert;
    assert_eq!(of(&w, c), vec![format!("{c} 8 2"), format!("{c} 7 2"), format!("{c} 9 2"), format!("{c} 5 2")]);
}

#[test]
fn unit_attribute_distinguishes_absent_and_high_bit_ids() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    let mut e = effect(1);
    e.object_action = 12;
    e.attribute = 3;
    e.uses_percent = true;
    e.attribute_amount = (-7i32) as u32;
    e.attribute_mode = 2;
    e.attribute_unit = u32::MAX;
    change_attribute(&mut w, &e, sim_world);
    e.attribute_unit = 0x80000001;
    change_attribute(&mut w, &e, sim_world);
    let action = Trace::ChangeUnit;
    assert_eq!(of(&w, action), [format!("{action} -1 3 1 -7 2"), format!("{action} 2147483649 3 1 -7 2")]);
}

#[test]
fn class_attributes_go_once_to_each_type_and_player() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4)
        .object(0, &[1, 2, 3])
        .unit(1, Unit { ty: 40, ..living(2, 0, 0) })
        .unit(2, Unit { ty: 40, ..living(2, 0, 0) })
        .unit(3, Unit { ty: 41, ..living(3, 0, 0) });
    w.objects.get_mut(&0).unwrap().0.near_check = 1;
    let mut e = effect(1);
    e.object_action = 12;
    e.attribute = 25;
    e.attribute_amount = 5;
    w.answers.insert(Trace::CaModify, 1);
    execute(&mut w, &e, false, sim_world);
    let m = Trace::CaPending;
    assert_eq!(of(&w, m), vec![format!("{m} 2 40 25 0 5"), format!("{m} 3 41 25 0 5")]);
}

#[test]
fn weather_uses_area_order_and_releases_the_loaded_effect_after_creation() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    w.tiles = vec![(7, 4), (1, 9), (7, 4)];
    let mut e = effect(5);
    e.game_action = 3;
    e.placed_effect = 4;
    e.uses_place_area = true;
    e.place_area = 6;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), ["graphic 4", "6 6", "tiles 6", "weather 43 [[7, 4], [1, 9], [7, 4]]"]);
    w.log.clear();
    e.placed_effect = 0;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), ["graphic 0"]);
    assert_eq!(GraphicKind::from_id(0x21), GraphicKind::Pair);
    assert_eq!(GraphicKind::from_id(0x2d), GraphicKind::Marching);
}

#[test]
fn area_calamity_preserves_tile_order_and_retries_only_refused_casts() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    w.tiles = vec![(1, 1), (2, 1), (3, 1)];
    w.occupants.insert((1, 1), UnitHandle::list(vec![21, 19]));
    w.occupants.insert((2, 1), UnitHandle::list(vec![19, 21, 9]));
    w.occupants.insert((3, 1), UnitHandle::list(vec![19, 9]));
    w.refused_once = Some(19);
    w.answers.insert(Trace::CalClass, 1);
    w.answers.insert(Trace::CalType, 3);
    w.answers.insert(Trace::CalTryUnit, 1);
    let mut e = effect(5);
    e.game_action = 2;
    e.placed_effect = 4;
    e.uses_place_area = true;
    e.place_area = 6;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(of(&w, Trace::CalTryUnit), ["70 4 21", "70 4 19", "70 4 19", "70 4 9"]);
}

#[test]
fn a_location_calamity_strikes_the_first_shuffled_tile() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2);
    w.tiles = vec![(1, 1), (2, 2), (3, 3)];
    w.draws = vec![0, 2]; // the shuffle: (2,2) to the front, then (3,3) stays
    w.answers.insert(Trace::CalClass, 1);
    w.answers.insert(Trace::CalType, 2);
    w.answers.insert(Trace::CalCanCast, 1);
    let mut e = effect(5);
    e.game_action = 2;
    e.placed_effect = 4;
    e.uses_place_area = true;
    e.place_area = 6;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(of(&w, Trace::CalLocation), vec!["68 4 2 2"]);
}

#[test]
fn task_object_deals_units_round_robin_and_moves_each_player_group() {
    let sim_world = &mut crate::World::new();
    // three sources of players 2, 2, 3 and two targets of players 2 and 3 (ENEMY: any other player)
    let mut w = World::new(4)
        .object(0, &[1, 2, 3])
        .object(1, &[20, 21])
        .unit(1, living(2, 0, 0))
        .unit(2, living(2, 0, 0))
        .unit(3, living(3, 0, 0))
        .unit(20, living(2, 5, 6))
        .unit(21, living(3, 7, 8));
    let mut e = effect(1);
    e.object_action = 5;
    e.task_object = 1;
    e.task_action = 0;
    execute(&mut w, &e, false, sim_world);
    // target 20 takes sources 1 and 3 (players 2 and 3), target 21 takes source 2 (player 2)
    assert_eq!(of(&w, Trace::GroupNew), vec!["141 2", "141 3", "141 2"]);
    // another player's target is attacked, an own unit moved to
    assert_eq!(of(&w, Trace::GroupAttack), vec!["150 20", "150 21"]);
    let (x5, y6) = (5.0f32.to_bits(), 6.0f32.to_bits());
    assert_eq!(of(&w, Trace::GroupMove), vec![format!("174 {x5} {y6} 1")]);
}

#[test]
fn task_area_places_off_map_units_and_groups_the_rest() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4).object(0, &[1, 2]).unit(1, living(2, 4, 4)).unit(2, living(2, -10000, -10000));
    w.tiles = vec![(9, 9), (10, 11)];
    w.draws = vec![1];
    let mut e = effect(1);
    e.object_action = 6;
    e.task_area = 2;
    e.task_action = 1;
    execute(&mut w, &e, false, sim_world);
    let (x, y) = (10.0f32.to_bits(), 11.0f32.to_bits());
    assert_eq!(of(&w, Trace::AreaLocation), vec![format!("184 {x} {y}")]);
    assert_eq!(of(&w, Trace::AreaPlace), vec!["181 2"]);
    assert_eq!(of(&w, Trace::GroupPatrolTo), vec![format!("171 2 {x} {y} 1")]);
    assert_eq!(w.log.last().unwrap(), "183");
}

#[test]
fn task_area_with_no_tiles_does_nothing_more() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4).object(0, &[1]).unit(1, living(2, 4, 4));
    let mut e = effect(1);
    e.object_action = 6;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), vec!["6", "tiles 0"]);
}

#[test]
fn the_ai_military_effects_do_nothing() {
    let sim_world = &mut crate::World::new();
    // main's stage 5 deleted the C++ attack groups these effects raised and aimed
    for action in 0..3 {
        let mut w = World::new(4).object(5, &[30]).unit(30, living(1, 3, 3));
        let mut e = effect(6);
        e.ai_action = action;
        e.player = 4;
        e.target_object = 5;
        execute(&mut w, &e, false, sim_world);
        assert!(w.calls().is_empty(), "action {action}: {:?}", w.calls());
    }
}

#[test]
fn script_camera_follows_camera_objects() {
    let sim_world = &mut crate::World::new();
    let cam = |x| Unit { ty: known::unit::X_CAMERA_OBJECT.raw().into(), ..living(0, x, 0) };
    let mut w = World::new(2).object(4, &[1, 2]).unit(1, cam(1)).unit(2, cam(2));
    w.current = 1;
    let mut e = effect(2);
    e.player_action = 1;
    e.player = 7; // player 1
    e.target_object = 4;
    e.location_object = 4;
    e.int_value1 = 500;
    e.int_value2 = 3;
    e.uses_target_area = false;
    e.uses_location_area = false;
    execute(&mut w, &e, false, sim_world);
    // (zoom 3: level 2 * 0.02 - 1 is below 0, so the zoom's argument is 0)
    let keys = of(&w, Trace::CameraKey);
    assert_eq!(keys, vec!["89 1".to_string(), "89 2 500".to_string()]);
    assert_eq!(of(&w, Trace::CameraZoom), vec!["88"]);
    assert_eq!(w.log.last().unwrap(), "90");
}

#[test]
fn script_camera_moves_between_units_without_camera_objects() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2).object(4, &[1]).object(5, &[2]).unit(1, living(1, 0, 0)).unit(2, living(1, 0, 0));
    let mut e = effect(2);
    e.player_action = 1;
    e.player = 7;
    e.target_object = 4;
    e.location_object = 5;
    e.int_value1 = 100;
    e.uses_target_area = false;
    e.uses_location_area = false;
    execute(&mut w, &e, false, sim_world);
    let level = (-1.1f32).to_bits();
    assert_eq!(of(&w, Trace::CameraMove), vec![format!("93 2 1 0 100 {level}")]);
}

#[test]
fn ai_toggle_visits_computers_in_choice_order_and_excludes_humans() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4);
    let mut e = effect(6);
    e.ai_action = 4;
    e.player = 4;
    e.ai_toggle = 2;
    e.is_on = true;
    execute(&mut w, &e, false, sim_world);
    let tag = Trace::AiToggle;
    assert_eq!(of(&w, tag), [format!("{tag} 2 2 1"), format!("{tag} 3 2 1")]);
    w.log.clear();
    w.answers.insert(Trace::PlayerIsHuman, 1);
    execute(&mut w, &e, false, sim_world);
    assert!(of(&w, tag).is_empty());
}

#[test]
fn set_ai_variable_stores_on_computers_and_defers_per_player() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4);
    let mut e = effect(6);
    e.ai_action = 5;
    e.player = 4;
    e.ai_attribute = 0;
    execute(&mut w, &e, false, sim_world);
    let stores = of(&w, Trace::AiStore);
    let mut writes = Vec::new();
    let deferred = crate::scenario::aivar::ai_variable(&e, &mut writes);
    assert_eq!(stores.len(), writes.len() * 2);
    assert_eq!(of(&w, Trace::AddPendingPlayer).len(), if deferred { 2 } else { 0 });
}

#[test]
fn dialogue_goes_to_the_current_player_and_an_empty_box_to_the_others() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(4);
    w.current = 2;
    let mut e = effect(4);
    e.media_action = 2;
    e.message_player = 4;
    execute(&mut w, &e, true, sim_world);
    assert_eq!(w.calls(), vec!["57", "58 1", "59"]);
}

#[test]
fn missing_task_destination_does_not_evaluate_the_source() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2).object(0, &[4]);
    let mut e = effect(1);
    e.object_action = 5;
    e.task_object = 1;
    execute(&mut w, &e, false, sim_world);
    assert!(w.calls().is_empty());
}

#[test]
fn member_effect_reuses_fixed_selection_and_rebuilds_when_empty() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(2).object(3, &[10]).unit(10, living(1, 0, 0));
    let mut e = effect(1);
    e.object_action = 3;
    e.object = 3;
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), ["21 10 1"]);
    w.objects.get_mut(&3).unwrap().1.clear();
    execute(&mut w, &e, false, sim_world);
    assert_eq!(w.calls(), ["21 10 1", "evaluate 3"]);
}
