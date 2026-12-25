//! Tests of the game's actions (`game_actions.rs`): a scripted host answering each question by its original numbers
//! (`game_actions_numbers.rs`), the paths pinned one by one.

use ee_base::math::types::GeRectangle;
use ee_data::known;
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::{ClassId, TechnologyId, UnitHandle};
use ee_sim::message_ids::GameMessageKind;

use crate::commands::game_actions::*;
use crate::commands::game_actions_numbers::*;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::lle::nemsg::NetMessage;

/// A host answering from a closure and logging every question and record.
struct Script<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> {
    answer: F,
    log: Vec<String>,
    next_message: usize,
    view: Vec<ViewCommand>,
    pointed: Pointed,
    posted: Vec<GameAction>,
}

impl<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> Numbered for Script<F> {
    fn view(&mut self, command: ViewCommand) {
        self.view.push(command);
    }
    fn zoom(&mut self) -> f32 {
        0.5
    }
    fn select(&mut self, rect: GeRectangle, class: Option<ClassId>, kind: GameMessageKind) -> usize {
        let edges = [rect.left, rect.top, rect.right, rect.bottom];
        self.call(SELECT_UNITS, 0, &[kind as i64, class.map_or(0, |class| class.raw().into())], &edges).0 as usize
    }
    fn editor(&mut self, call: EditorCall) -> i64 {
        unreachable!("a game action asks the editor for {call:?}")
    }
    fn posted(&mut self, action: GameAction) {
        self.posted.push(action);
    }
    fn pointed(&mut self) -> &mut Pointed {
        &mut self.pointed
    }

    fn op(&mut self, op: u32, object: usize, i: &mut [i64; 8], f: &mut [f32; 8]) -> i64 {
        let args = format!("{op} {object:#x} {:?}", &i[..4]);
        let ret = (self.answer)(op, object, i, f);
        self.log.push(format!("{args} -> {ret}"));
        ret
    }
    fn message(&mut self, kind: u32, values: &[ActionValue]) -> usize {
        self.next_message += 0x10;
        let v: Vec<String> = values
            .iter()
            .map(|v| match v {
                ActionValue::Int(v) => format!("{v}"),
                ActionValue::Float(v) => format!("{v}f"),
                ActionValue::Point([x, y]) => format!("({x},{y})"),
            })
            .collect();
        self.log.push(format!("record {kind:#x} [{}] = {:#x}", v.join(" "), self.next_message));
        self.next_message
    }
}

fn script<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64>(answer: F) -> Script<F> {
    Script {
        answer,
        log: Vec::new(),
        next_message: 0x1000,
        view: Vec::new(),
        pointed: Pointed::default(),
        posted: Vec::new(),
    }
}

#[test]
fn the_constructors_defaults() {
    let made = |kind| {
        let mut fields = EeScreensGaFields::zeroed(kind);
        fields.set_defaults();
        fields
    };
    let calamity = made(ActionKind::Calamity);
    assert_eq!(calamity.technology, None);
    assert_eq!(calamity.cast_feedback, CastFeedback::Checked(ee_sim::tech::calamity_cast::CastDecision::Refused));
    assert_eq!(made(ActionKind::Build).technology, None);
    assert!(made(ActionKind::Scroll).accelerate);
    // a queued action is made with them
    let queued = GameAction::new(ActionKind::Build);
    assert_eq!(queued.technology, None);
}

#[test]
fn raising_an_improvement_of_a_deleted_unit_in_the_editor_does_nothing() {
    for (held, applied) in [(0, 0), (0x40, 1)] {
        let mut r = EeScreensGaFields::zeroed(ActionKind::Upgrade);
        r.unit = 9;
        r.raise = true;
        r.improvement = Some(EEImprovementKind::kImprovementAreaEffect);
        // (24: the unit the action holds by id)
        let mut h = script(|op, _, args, _| if (op, args[0]) == (UNIT, 24) { held } else { 0 });
        Ga::new(&mut r, &mut h).run(&mut ee_sim::World::new());
        let improve = format!("{EDITOR} 0x40 [1, 0,");
        assert_eq!(h.log.iter().filter(|line| line.starts_with(&improve)).count(), applied, "held {held:#x}");
    }
}

#[test]
fn a_plain_click_on_nothing_unselects_all_and_a_modified_one_does_nothing() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::MouseClick);
    let mut h = script(|_, _, _, _| 0);
    Ga::new(&mut r, &mut h).select_at_mouse(1, sim_world);
    assert!(r.message.is_none());
    Ga::new(&mut r, &mut h).select_at_mouse(0, sim_world);
    assert!(r.message.is_none(), "the message goes with the post");
    assert_eq!(h.posted[0].message.as_ref().map(number_of), Some(0x1010));
    assert!(h.log.iter().any(|l| l.starts_with("record 0x4b []")));
    assert!(h.log.last().unwrap().starts_with(&format!("{POST} ")));
}

/// The HUD has one click and one box for all its selections. The second of two in one pass took the first one's place.
#[test]
fn a_slot_posted_twice_before_the_queue_runs_sends_both_messages() {
    let world = &mut ee_sim::World::new();
    let mut click = GameAction::new(ActionKind::MouseClick);
    click.technology = Some(TechnologyId::new(7));
    let mut h = script(|_, _, _, _| 0);
    for _ in 0..2 {
        Ga::new(&mut click, &mut h).select_at_mouse(0, world);
    }
    let mut sent = Vec::new();
    for mut action in std::mem::take(&mut h.posted) {
        assert_eq!((action.kind, action.technology), (ActionKind::MouseClick, Some(TechnologyId::new(7))));
        let mut run = script(|op, message, _, _| {
            if op == SEND {
                sent.push(message);
            }
            0
        });
        Ga::new(&mut action, &mut run).run(world);
    }
    assert_eq!(sent, [0x1010, 0x1020]);
}

#[test]
fn an_enemy_building_in_fog_is_an_attack_target_only_if_the_player_remembers_it() {
    const VIEWER: i64 = 11;
    const ENEMY: i64 = 22;
    const BUILDING: i64 = 33;
    for (explored, viewer, expected) in [
        (true, VIEWER, GameMessageKind::AttackUnit),
        (true, ENEMY, GameMessageKind::PathTo),
        (false, VIEWER, GameMessageKind::PathTo),
    ] {
        let mut fields = EeScreensGaFields::zeroed(ActionKind::MouseClick);
        let mut host = script(|op, _, args, _| match (op, args[0]) {
            (PLAYER, P_HANDLE) => VIEWER,
            (PLAYER, P_ENEMY) => 1,
            (GROUP, G_COUNT) => 2,
            (PICK, _) => BUILDING,
            (UNIT, U_PLAYER) => ENEMY,
            (UNIT, U_PLAYER_ID) => 2,
            (UNIT, U_ID) => 123,
            (UNIT, U_HIT_POINTS) => 1500,
            (UNIT, U_FOOTPRINT_VISIBLE) => i64::from(explored),
            (UNIT, U_TILE) => 44,
            (TILE, T_REMEMBERED_COUNT) => 1,
            (TILE, T_REMEMBERED_BY) => viewer,
            (TILE, T_REMEMBERED_UNIT) => BUILDING,
            (CLASS, C_TARGETABLE) => 1,
            _ => 0,
        });
        let click = Click { at: [32., 65.], moves: true, ..Default::default() };
        Ga::new(&mut fields, &mut host).click_execute(click, &mut ee_sim::World::new());
        let record = host.log.iter().find(|l| l.starts_with("record ")).unwrap();
        assert!(record.starts_with(&format!("record {:#x} ", expected as u32)), "{record}");
        if expected == GameMessageKind::AttackUnit {
            assert!(record.contains("[123 "), "{record}");
        }
    }
}

#[test]
fn the_lasso_picks_its_message_by_type_and_flags() {
    let sim_world = &mut ee_sim::World::new();
    assert_eq!(lasso_type(ClassId::new(0xdf), 0xdf), None);
    assert_eq!(lasso_type(ClassId::new(0xdf), 0xe0), Some(ClassId::new(0xdf)));
    assert_eq!(lasso_type(ClassId::new(0), 0xe0), None);
    let mut r = EeScreensGaFields::zeroed(ActionKind::Lasso);
    let mut seen = Vec::new();
    let mut h = script(|op, _, i, f| match op {
        SELECT_UNITS => {
            assert_eq!(f[..4], [11., 22., 33., 44.]);
            seen.push((i[0], i[1]));
            0x77
        }
        _ => 0,
    });
    for (flags, ty) in [(0, 5), (2, 5), (1, 5), (4, 5), (1, 0xffff), (0, 0xdf)] {
        Ga::new(&mut r, &mut h).lasso_select(
            GeRectangle { left: 11., top: 22., right: 33., bottom: 44. },
            flags,
            lasso_type(ClassId::new(ty), 0x300),
            9,
            sim_world,
        );
    }
    drop(h);
    assert_eq!(seen, vec![(0x4e, 5), (0x50, 5), (0x4f, 5), (0x4e, 5), (0x4f, 0)]);
}

#[test]
fn lasso_sends_all_packets_in_order_or_drops_them_on_cancel() {
    let world = &mut ee_sim::World::new();
    for cancel in [false, true] {
        let mut fields = EeScreensGaFields::zeroed(ActionKind::Lasso);
        fields.message = numbered(101);
        fields.selection_tail = [102, 103, 104].into_iter().filter_map(numbered).collect();
        let held: Vec<_> = fields.message.iter().chain(&fields.selection_tail).map(NetMessage::watch).collect();
        let mut calls = Vec::new();
        let mut host = script(|op, p, _, _| {
            calls.push((op, p));
            0
        });
        let mut action = Ga::new(&mut fields, &mut host);
        if !cancel {
            action.run(world);
        }
        action.free(world);
        drop(host);
        drop(fields);
        assert!(held.iter().all(|held| !held()));
        let sent = if cancel { 0 } else { 4 };
        assert_eq!(calls, (101..=104).take(sent).map(|p| (SEND, p)).collect::<Vec<_>>());
    }
}

#[test]
fn the_build_centres_its_footprint() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::Build);
    r.technology = Some(TechnologyId::new(12));
    r.is_queued = 1;
    for (size, expect) in [(-1, "(10,20)"), (1, "(10,20)"), (2, "(9,19)"), (3, "(9,19)"), (4, "(8,18)")] {
        let mut h = script(|op, _, i, _| match (op, i[0]) {
            (TECH, K_CAN_PRODUCE) => 1,
            (TECH, K_TILE_SIZE) => size,
            _ => 0,
        });
        Ga::new(&mut r, &mut h).build(10.0, 20.0, sim_world);
        let record = h.log.iter().find(|l| l.starts_with("record")).unwrap();
        assert_eq!(record, &format!("record 0x56 [{expect} 12 1] = 0x1010"));
    }
}

#[test]
fn camera_repositions_before_reapplying_zoom() {
    let world = &mut ee_sim::World::new();
    let mut fields = EeScreensGaFields::zeroed(ActionKind::CenterCamera);
    fields.unit_id = -1;
    fields.location = [3.5, 6.5, 1.25];
    let mut h = script(|_, _, _, _| panic!("camera should use typed commands"));
    Ga::new(&mut fields, &mut h).run(world);
    assert_eq!(
        h.view,
        [ViewCommand::SetLocation(fields.location), ViewCommand::PreserveZoom, ViewCommand::MarkChanged,]
    );
}

#[test]
fn camera_follow_resolves_the_target_again_at_dispatch() {
    let world = &mut ee_sim::World::new();
    let mut fields = EeScreensGaFields::zeroed(ActionKind::CenterCamera);
    fields.unit_id = 72;
    let mut h = script(|op, handle, i, _| match (op, handle, i[0]) {
        (WORLD_UNIT, 0, 72) => 0,
        (WORLD_UNIT, 0, 73) => 4,
        (UNIT, 4, U_TILE_NODE) => 1,
        (UNIT, 4, U_COMPLEX) => 5,
        (CLASS, 5, C_TYPE) => known::unit::X_CAMERA_OBJECT.raw().into(),
        other => panic!("unexpected camera lookup {other:?}"),
    });
    Ga::new(&mut fields, &mut h).run(world);
    assert!(h.view.is_empty(), "an expired unit cannot become a camera target");
    fields.unit_id = 73;
    Ga::new(&mut fields, &mut h).run(world);
    assert_eq!(h.view, [ViewCommand::Follow(UnitHandle::from_raw(4).unwrap())]);
}

#[test]
fn the_scroll_accelerates_toward_the_edge_and_stops_off_it() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::Scroll);
    r.accelerate = true;
    let mut running = false;
    let mut h = script(|op, _, i, f| match (op, i[0]) {
        (SCROLL, S_EDGES) => {
            f[..4].copy_from_slice(&[2.0, 2.0, 100.0, 100.0]);
            0
        }
        (SCROLL, S_POLL_RUNNING) => running as i64,
        (SCROLL, S_POLL_START) => {
            running = true;
            0
        }
        (SCROLL, S_POLL_STOP) => {
            running = false;
            0
        }
        (SCROLL, S_POLL) => 3,
        (SCROLL, S_SPEED) => {
            f[0] = 1.5;
            0
        }
        _ => 0,
    });
    assert!(Ga::new(&mut r, &mut h).scroll_update([1.0, 50.0]));
    assert!(r.scroll_left && !r.scroll_right && !r.scroll_up && !r.scroll_down);
    assert_eq!(r.elapsed, 1);
    Ga::new(&mut r, &mut h).run(sim_world);
    assert!(Ga::new(&mut r, &mut h).scroll_update([1.0, 50.0]));
    assert_eq!(r.elapsed, 3);
    assert!(!Ga::new(&mut r, &mut h).scroll_update([50.0, 50.0]));
    let stops = h.log.iter().filter(|l| l.starts_with(&format!("{SCROLL} 0x0 [{S_POLL_STOP},"))).count();
    assert_eq!(stops, 1);
    assert!(matches!(h.view.as_slice(), [ViewCommand::Scroll { dx, dy }] if *dx < 0.0 && *dy == 0.0));
}

/// The copy that a scroll posts runs with the speed that the last copy reached. Another scroll has its own.
#[test]
fn a_scroll_goes_on_with_its_own_speed() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = script(|op, _, i, f| {
        match (op, i[0]) {
            (SCROLL, S_EDGES) => f[..4].copy_from_slice(&[2.0, 2.0, 100.0, 100.0]),
            (SCROLL, S_SPEED) => f[0] = 100.0,
            _ => {}
        }
        0
    });
    let scroll = || {
        let mut r = EeScreensGaFields::zeroed(ActionKind::Scroll);
        r.accelerate = true;
        r
    };
    let mut scrolls = [scroll(), scroll()];
    for which in [0, 0, 1] {
        let r = &mut scrolls[which];
        assert!(Ga::new(r, &mut h).scroll_update([100.0, 50.0]));
        let mut posted = EeScreensGaFields::zeroed(ActionKind::Scroll);
        *posted = GaState::clone(r);
        Ga::new(&mut posted, &mut h).run(sim_world);
    }
    let [ViewCommand::Scroll { dx: first, .. }, ViewCommand::Scroll { dx: second, .. }, ViewCommand::Scroll { dx: other, .. }] =
        h.view.as_slice()
    else {
        panic!("three scrolls")
    };
    assert!(*first > 0.0 && second > first && other == first, "{first} {second} {other}");
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let calls = crate::commands::game_actions_golden::replay(crate::commands::game_actions_golden::GOLDEN, sim_world);
    assert!(calls > 2000, "{calls} calls");
}

/// A host logging what the editor's kinds ask of the editor besides the numbered questions.
#[derive(Default)]
struct EditorScript {
    log: Vec<String>,
    calls: Vec<EditorCall>,
    names: Vec<Vec<u8>>,
    /// The answer of a plain click.
    queued: i64,
    pointed: Pointed,
    posted: Vec<GameAction>,
}

impl Numbered for EditorScript {
    fn view(&mut self, _: ViewCommand) {
        unreachable!("editor script does not control the camera")
    }
    fn zoom(&mut self) -> f32 {
        unreachable!("editor script does not query zoom")
    }
    fn select(&mut self, _: GeRectangle, _: Option<ClassId>, _: GameMessageKind) -> usize {
        unreachable!("editor uses its own selection messages")
    }
    fn pointed(&mut self) -> &mut Pointed {
        &mut self.pointed
    }
    fn quick_name(&mut self, name: &[u8]) {
        self.names.push(name.to_vec());
    }
    fn posted(&mut self, action: GameAction) {
        self.posted.push(action);
    }

    fn op(&mut self, op: u32, object: usize, i: &mut [i64; 8], _: &mut [f32; 8]) -> i64 {
        self.log.push(format!("{op} {object:#x} {:?}", &i[..2]));
        0
    }
    fn message(&mut self, _: u32, _: &[ActionValue]) -> usize {
        panic!("the editor kinds make no record message")
    }
    fn editor(&mut self, call: EditorCall) -> i64 {
        let returns_result = matches!(call, EditorCall::ClickExecute { rotating: false });
        self.calls.push(call);
        if returns_result {
            self.queued
        } else {
            0
        }
    }
}

fn editor_script() -> EditorScript {
    EditorScript::default()
}

#[test]
fn quick_save_sets_the_destination_for_named_and_toolbar_actions() {
    let world = &mut ee_sim::World::new();
    for (name, expected) in [("gate", "EEQuickSavegate"), (".scn", "EEQuickSave.scn")] {
        for load in [false, true] {
            let mut fields = EeScreensGaFields::zeroed(ActionKind::EditorQuick);
            fields.data.name = name.as_bytes().to_vec();
            fields.is_load = load;
            let mut h = editor_script();
            let quick_load = QuickLoad::of(&fields);
            assert_eq!(quick_load.is_some(), load);
            if let Some(quick_load) = quick_load {
                quick_load.run(&mut h, &mut crate::sim_world::ReleasedWorld::new(crate::sim_world::cell()));
            }
            Ga::new(&mut fields, &mut h).run(world);
            assert_eq!(h.names, [expected.as_bytes()]);
        }
    }
}

#[test]
fn the_editor_clicks_and_lassos_apply_their_message_and_the_trigger_tabs_refresh() {
    let sim_world = &mut ee_sim::World::new();
    let refresh = format!("{EDITOR} 0x0 [{E_OBJECT_SELECTION}, 0]");
    for (kind, trigger) in [
        (ActionKind::EditorClick, false),
        (ActionKind::TriggerClick, true),
        (ActionKind::EditorLasso, false),
        (ActionKind::TriggerLasso, true),
    ] {
        let click = kind == ActionKind::EditorClick || kind == ActionKind::TriggerClick;
        // no message: nothing applied (the trigger tab's still refresh)
        let mut r = EeScreensGaFields::zeroed(kind);
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).run(sim_world);
        assert!(h.calls.is_empty(), "kind {kind:?}");
        assert_eq!(h.log, if trigger { vec![refresh.clone()] } else { vec![] }, "kind {kind:?}");
        // a message: applied once, dropped, then the refresh
        r.message = numbered(0x4400);
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).run(sim_world);
        let want = if click { EditorCall::Click(0x4400) } else { EditorCall::Lasso(0x4400) };
        assert_eq!(h.calls, vec![want], "kind {kind:?}");
        assert!(r.message.is_none());
        assert_eq!(h.log, if trigger { vec![refresh.clone()] } else { vec![] }, "kind {kind:?}");
        // the game's click and lasso never reach the editor
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).select_in_rectangle(GeRectangle { top: 99.0, ..Default::default() }, sim_world);
        if click {
            assert!(h.calls.is_empty() && h.posted.is_empty());
        } else {
            let rectangle = GeRectangle { top: 99.0, ..Default::default() };
            assert_eq!(h.calls, vec![EditorCall::LassoInRectangle { rectangle }]);
            assert_eq!(h.posted.iter().map(|action| action.kind).collect::<Vec<_>>(), [kind]);
        }
    }
    let mut r = EeScreensGaFields::zeroed(ActionKind::Lasso);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).select_in_rectangle(GeRectangle { top: 99.0, ..Default::default() }, sim_world);
    assert!(h.calls.is_empty() && h.log.is_empty());
}

#[test]
fn the_editor_clicks_execute_is_the_editors_deselection() {
    let sim_world = &mut ee_sim::World::new();
    for (kind, rotating) in [(ActionKind::EditorClick, false), (ActionKind::TriggerClick, true)] {
        let mut r = EeScreensGaFields::zeroed(kind);
        let mut h = editor_script();
        h.queued = 0x765;
        let click = Click { at: [1.0, 2.0], moves: true, modifiers: 1, rotating, facing: 0.5, force: false };
        Ga::new(&mut r, &mut h).click_execute(click, sim_world);
        assert_eq!(h.calls, vec![EditorCall::ClickExecute { rotating }]);
        if rotating {
            assert!(h.posted.is_empty() && h.log.is_empty());
        } else {
            assert_eq!(h.posted[0].message.as_ref().map(number_of), Some(0x765));
            assert_eq!(h.log, vec![format!("{POST} 0x0 [0, 0]")]);
        }
    }
}

#[test]
fn the_load_text_the_paint_and_the_whole_action_run_their_parts() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::LoadText);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).run(sim_world);
    assert_eq!(h.log, vec![format!("{EDITOR} 0x0 [{E_LOAD_TEXT}, 0]")]);
    // the paint: its record run
    let paint = crate::editor::editor_actions::PaintRef::new(crate::editor::editor_actions::SePaintKind::Bulldozer);
    let mut r = EeScreensGaFields::zeroed(ActionKind::EditorPaint);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).run(sim_world);
    assert!(h.calls.is_empty());
    r.paint = Some(paint.clone());
    Ga::new(&mut r, &mut h).run(sim_world);
    Ga::new(&mut r, &mut h).free(sim_world);
    assert_eq!(h.calls, vec![EditorCall::PaintRun(paint)]);
    // the whole action
    let action = crate::editor::editor_whole::SewActionRef::empty_for_test();
    let mut r = EeScreensGaFields::zeroed(ActionKind::EditorWhole);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).run(sim_world);
    r.action = Some(action.clone());
    Ga::new(&mut r, &mut h).run(sim_world);
    Ga::new(&mut r, &mut h).free(sim_world);
    assert_eq!(h.calls, vec![EditorCall::WholeRun(action)]);
    assert!(h.log.is_empty());
}

#[test]
fn the_pointer_can_ignore_an_unknown_reply_without_losing_its_record() {
    for raw in [-1, 0, 1, 2, 3, i32::MAX] {
        let value = CastFeedback::from_record(raw);
        assert_eq!(value.number(), raw);
        assert_eq!(matches!(value, CastFeedback::Recorded(_)), !(0..=2).contains(&raw));
    }
}
