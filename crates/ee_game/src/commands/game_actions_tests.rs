//! Tests of the game's actions (`game_actions.rs`): a scripted host answering each question by its original numbers
//! (`game_actions_numbers.rs`), the paths pinned one by one.

use ee_base::math::types::GeRectangle;
use ee_sim::ids::UnitHandle;
use ee_sim::message_ids::EEMessageID;
use ee_sim::tech_tree_ids::EETechTreeTechID;
use ee_sim::unit_ids::EEUnitTypeID;

use crate::commands::game_actions::*;
use crate::commands::game_actions_numbers::*;

/// The scroll's velocity is one static: its tests one at a time.
static SCROLL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A host answering from a closure and logging every question and record.
struct Script<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> {
    answer: F,
    log: Vec<String>,
    next_message: usize,
    view: Vec<ViewCommand>,
    pointed: Pointed,
}

impl<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> Numbered for Script<F> {
    fn view(&mut self, command: ViewCommand) {
        self.view.push(command);
    }
    fn zoom(&mut self) -> f32 {
        0.5
    }
    fn select(&mut self, rect: GeRectangle, unit_type: i32, kind: EEMessageID) -> usize {
        let edges = [rect.left, rect.top, rect.right, rect.bottom];
        self.call(SELECT_UNITS, 0, &[kind as i64, unit_type.into()], &edges).0 as usize
    }
    fn editor(&mut self, call: EditorCall) -> i64 {
        unreachable!("a game action asks the editor for {call:?}")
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
    Script { answer, log: Vec::new(), next_message: 0x1000, view: Vec::new(), pointed: Pointed::default() }
}

#[test]
fn the_constructors_defaults() {
    let made = |kind| {
        let mut fields = EeScreensGaFields::zeroed(kind);
        fields.set_defaults();
        fields
    };
    let none = EETechTreeTechID::kTechNone as i32;
    let calamity = made(ActionKind::Calamity);
    assert_eq!((calamity.mTechnology, calamity.mValid), (none, 1));
    assert_eq!(made(ActionKind::Build).mTechnology, none);
    assert!(made(ActionKind::Scroll).mAccelerate);
    // a queued action is made with them
    let queued = crate::gamecpp::game_actions_cpp_host::GameAction::new(ActionKind::Build);
    assert_eq!(queued.fields().mTechnology, none);
}

#[test]
fn raising_an_improvement_of_a_deleted_unit_in_the_editor_does_nothing() {
    for (held, applied) in [(0, 0), (0x40, 1)] {
        let mut r = EeScreensGaFields::zeroed(ActionKind::Upgrade);
        r.mUnit = 9;
        r.mRaise = true;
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
    assert!(r.mMessage.is_none());
    Ga::new(&mut r, &mut h).select_at_mouse(0, sim_world);
    assert_eq!(r.mMessage.unwrap().get(), 0x1010);
    assert!(h.log.iter().any(|l| l.starts_with("record 0x4b []")));
    assert!(h.log.last().unwrap().starts_with(&format!("{POST} ")));
}

#[test]
fn an_enemy_building_in_fog_is_an_attack_target_only_if_the_player_remembers_it() {
    const VIEWER: i64 = 11;
    const ENEMY: i64 = 22;
    const BUILDING: i64 = 33;
    for (explored, viewer, expected) in [
        (true, VIEWER, EEMessageID::kMessageAttackUnit),
        (true, ENEMY, EEMessageID::kMessagePathTo),
        (false, VIEWER, EEMessageID::kMessagePathTo),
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
        if expected == EEMessageID::kMessageAttackUnit {
            assert!(record.contains("[123 "), "{record}");
        }
    }
}

#[test]
fn the_lasso_picks_its_message_by_type_and_flags() {
    let sim_world = &mut ee_sim::World::new();
    assert_eq!(lasso_type(0xdf, 0xdf), None);
    assert_eq!(lasso_type(0xdf, 0xe0), Some(0xdf));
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
    for (flags, ty) in [(0, 5u32), (2, 5), (1, 5), (4, 5), (1, 0xffff_ffff), (0, 0xdf)] {
        Ga::new(&mut r, &mut h).lasso_select(
            GeRectangle { left: 11., top: 22., right: 33., bottom: 44. },
            flags,
            lasso_type(ty, 0x300),
            9,
            sim_world,
        );
    }
    drop(h);
    assert_eq!(seen, vec![(0x4e, 5), (0x50, 5), (0x4f, 5), (0x4e, 5), (0x4f, 0)]);
}

#[test]
fn lasso_sends_all_packets_in_order_or_releases_them_on_cancel() {
    let world = &mut ee_sim::World::new();
    for cancel in [false, true] {
        let mut fields = EeScreensGaFields::zeroed(ActionKind::Lasso);
        fields.mMessage = std::num::NonZeroUsize::new(101);
        fields.selection_tail = [102, 103, 104].into_iter().filter_map(std::num::NonZeroUsize::new).collect();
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
        let expected = if cancel { MESSAGE_RELEASE } else { SEND };
        assert_eq!(calls, (101..=104).map(|p| (expected, p)).collect::<Vec<_>>());
    }
}

#[test]
fn the_build_centres_its_footprint() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::Build);
    r.mTechnology = 12;
    r.mIsQueued = 1;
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
    fields.mUnitID = -1;
    fields.mLocation = [3.5, 6.5, 1.25];
    let mut h = script(|_, _, _, _| panic!("camera should use typed commands"));
    Ga::new(&mut fields, &mut h).run(world);
    assert_eq!(
        h.view,
        [ViewCommand::SetLocation(fields.mLocation), ViewCommand::PreserveZoom, ViewCommand::MarkChanged,]
    );
}

#[test]
fn camera_follow_resolves_the_target_again_at_dispatch() {
    let world = &mut ee_sim::World::new();
    let mut fields = EeScreensGaFields::zeroed(ActionKind::CenterCamera);
    fields.mUnitID = 72;
    let mut h = script(|op, handle, i, _| match (op, handle, i[0]) {
        (WORLD_UNIT, 0, 72) => 0,
        (WORLD_UNIT, 0, 73) => 4,
        (UNIT, 4, U_TILE_NODE) => 1,
        (UNIT, 4, U_COMPLEX) => 5,
        (CLASS, 5, C_TYPE) => EEUnitTypeID::kUnitTypeCameraObject as i64,
        other => panic!("unexpected camera lookup {other:?}"),
    });
    Ga::new(&mut fields, &mut h).run(world);
    assert!(h.view.is_empty(), "an expired unit cannot become a camera target");
    fields.mUnitID = 73;
    Ga::new(&mut fields, &mut h).run(world);
    assert_eq!(h.view, [ViewCommand::Follow(UnitHandle::from_raw(4).unwrap())]);
}

#[test]
fn the_scroll_accelerates_toward_the_edge_and_stops_off_it() {
    let sim_world = &mut ee_sim::World::new();
    let _scroll = SCROLL_LOCK.lock().unwrap();
    scroll_velocity_reset();
    let mut r = EeScreensGaFields::zeroed(ActionKind::Scroll);
    r.mAccelerate = true;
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
    assert!(r.mScrollLeft && !r.mScrollRight && !r.mScrollUp && !r.mScrollDown);
    assert_eq!(r.mElapsed, 1);
    Ga::new(&mut r, &mut h).run(sim_world);
    assert!(Ga::new(&mut r, &mut h).scroll_update([1.0, 50.0]));
    assert_eq!(r.mElapsed, 3);
    assert!(!Ga::new(&mut r, &mut h).scroll_update([50.0, 50.0]));
    let stops = h.log.iter().filter(|l| l.starts_with(&format!("{SCROLL} 0x0 [{S_POLL_STOP},"))).count();
    assert_eq!(stops, 1);
    assert!(matches!(h.view.as_slice(), [ViewCommand::Scroll { dx, dy }] if *dx < 0.0 && *dy == 0.0));
    scroll_velocity_reset();
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let _scroll = SCROLL_LOCK.lock().unwrap();
    let calls = crate::commands::game_actions_golden::replay(crate::commands::game_actions_golden::GOLDEN, sim_world);
    assert!(calls > 2000, "{calls} calls");
}

/// A host logging what the editor's kinds ask of the editor besides the numbered questions.
#[derive(Default)]
struct EditorScript {
    log: Vec<String>,
    calls: Vec<EditorCall>,
    names: Vec<Vec<u8>>,
    /// The answer of a paint's area and a plain click.
    queued: i64,
    pointed: Pointed,
}

impl Numbered for EditorScript {
    fn view(&mut self, _: ViewCommand) {
        unreachable!("editor script does not control the camera")
    }
    fn zoom(&mut self) -> f32 {
        unreachable!("editor script does not query zoom")
    }
    fn select(&mut self, _: GeRectangle, _: i32, _: EEMessageID) -> usize {
        unreachable!("editor uses its own selection messages")
    }
    fn pointed(&mut self) -> &mut Pointed {
        &mut self.pointed
    }
    fn quick_name(&mut self, name: &[u8]) {
        self.names.push(name.to_vec());
    }

    fn op(&mut self, op: u32, object: usize, i: &mut [i64; 8], _: &mut [f32; 8]) -> i64 {
        self.log.push(format!("{op} {object:#x} {:?}", &i[..2]));
        0
    }
    fn message(&mut self, _: u32, _: &[ActionValue]) -> usize {
        panic!("the editor kinds make no record message")
    }
    fn editor(&mut self, call: EditorCall) -> i64 {
        let returns_result =
            matches!(call, EditorCall::PaintSetArea(..) | EditorCall::ClickExecute { rotating: false });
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
            fields.mIsLoad = load;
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
        r.mMessage = core::num::NonZeroUsize::new(0x4400);
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).run(sim_world);
        let want = if click { EditorCall::Click(0x4400) } else { EditorCall::Lasso(0x4400) };
        assert_eq!(h.calls, vec![want], "kind {kind:?}");
        assert!(r.mMessage.is_none());
        assert_eq!(h.log, if trigger { vec![refresh.clone()] } else { vec![] }, "kind {kind:?}");
        // the game's click and lasso never reach the editor
        r.data.owner = 0xac7;
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).select_in_rectangle(GeRectangle { top: 99.0, ..Default::default() }, sim_world);
        if click {
            assert!(h.calls.is_empty());
        } else {
            assert_eq!(
                h.calls,
                vec![EditorCall::LassoInRectangle {
                    action: 0xac7,
                    rectangle: GeRectangle { top: 99.0, ..Default::default() }
                }]
            );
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
            assert!(r.mMessage.is_none() && h.log.is_empty());
        } else {
            assert_eq!(r.mMessage.unwrap().get(), 0x765);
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
    // the paint: its record run, its area asked, freed once
    let paint = crate::editor::editor_actions::PaintRef::new(crate::editor::editor_actions::SePaintKind::Bulldozer);
    let mut r = EeScreensGaFields::zeroed(ActionKind::EditorPaint);
    let mut h = editor_script();
    assert!(!Ga::new(&mut r, &mut h).paint_set_area([1, 2, 3, 4], sim_world), "no record, no area");
    Ga::new(&mut r, &mut h).run(sim_world);
    assert!(h.calls.is_empty());
    r.mPaint = Some(paint.clone());
    h.queued = 1;
    assert!(Ga::new(&mut r, &mut h).paint_set_area([1, 2, 3, 4], sim_world));
    h.queued = 0;
    assert!(!Ga::new(&mut r, &mut h).paint_set_area([0, 0, 0, 0], sim_world));
    Ga::new(&mut r, &mut h).run(sim_world);
    Ga::new(&mut r, &mut h).free(sim_world);
    Ga::new(&mut r, &mut h).free(sim_world);
    assert_eq!(
        h.calls,
        vec![
            EditorCall::PaintSetArea(paint.clone(), [1, 2, 3, 4]),
            EditorCall::PaintSetArea(paint.clone(), [0, 0, 0, 0]),
            EditorCall::PaintRun(paint.clone()),
            EditorCall::PaintFree(paint),
        ]
    );
    assert!(r.mPaint.is_none());
    // the whole action
    let action = crate::editor::editor_whole::SewActionRef::empty_for_test();
    let mut r = EeScreensGaFields::zeroed(ActionKind::EditorWhole);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).run(sim_world);
    r.mAction = Some(action.clone());
    Ga::new(&mut r, &mut h).run(sim_world);
    Ga::new(&mut r, &mut h).free(sim_world);
    assert_eq!(h.calls, vec![EditorCall::WholeRun(action.clone()), EditorCall::WholeFree(action)]);
    assert!(r.mAction.is_none() && h.log.is_empty());
}

#[test]
fn the_editor_undo_and_redo_run_the_lists_and_free_nothing() {
    let sim_world = &mut ee_sim::World::new();
    for (kind, undo) in [(ActionKind::EditorUndo, true), (ActionKind::EditorRedo, false)] {
        let mut r = EeScreensGaFields::zeroed(kind);
        let mut h = editor_script();
        Ga::new(&mut r, &mut h).run(sim_world);
        Ga::new(&mut r, &mut h).free(sim_world);
        assert_eq!(h.calls, vec![if undo { EditorCall::Undo } else { EditorCall::Redo }]);
        assert!(h.log.is_empty());
    }
}

#[test]
fn ambient_area_uses_the_registered_paint_record() {
    let sim_world = &mut ee_sim::World::new();
    use crate::editor::editor_actions::{PaintRef, SePaintKind};
    use crate::gamecpp::game_actions_cpp_host::{ga_new_with, release, with_fields};

    let paint = PaintRef::new(SePaintKind::Terrain { terrain: 3, texture: 7 });
    let owner = ga_new_with(ActionKind::EditorPaint, |fields| fields.mPaint = Some(paint.clone()));
    let mut host = editor_script();
    host.queued = 1;
    let area = [0, 127, 127, 0];
    assert_eq!(with_fields(owner, |fields| Ga::new(fields, &mut host).paint_set_area(area, sim_world)), Some(true));
    assert_eq!(host.calls, vec![EditorCall::PaintSetArea(paint, area)]);
    release(owner, sim_world);
    assert!(with_fields(owner, |_| ()).is_none());
}
