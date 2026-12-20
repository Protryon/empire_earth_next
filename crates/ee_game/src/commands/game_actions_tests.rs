//! Tests of the game's actions (`game_actions.rs`): a scripted host answering each op, the paths pinned one by one.

use crate::commands::game_actions::*;

/// The scroll's velocity is one static: its tests one at a time.
static SCROLL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A host answering from a closure and logging every op and record.
struct Script<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> {
    answer: F,
    log: Vec<String>,
    next_message: usize,
    view: Vec<ViewCommand>,
}

impl<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64> GaHost for Script<F> {
    fn change_view(&mut self, command: ViewCommand, _: &mut ee_sim::World) {
        self.view.push(command);
    }
    fn camera_zoom(&mut self, _: &mut ee_sim::World) -> f32 {
        0.5
    }
    fn minimap_point(&mut self, _: &mut EeScreensGaFields, _: &mut ee_sim::World) -> (f32, f32) {
        unreachable!("script never asks for the minimap location")
    }
    fn select_units(
        &mut self,
        r: &mut EeScreensGaFields,
        rect: ee_base::math::types::GeRectangle,
        ty: i32,
        kind: u8,
        sim_world: &mut ee_sim::World,
    ) -> usize {
        let mut i = [i64::from(kind), i64::from(ty), 0, 0, 0, 0, 0, 0];
        let mut f = [rect.left, rect.top, rect.right, rect.bottom, 0., 0., 0., 0.];
        self.op(EE_SCREENS_GA_OP_SELECT_UNITS, r, 0, &mut i, &mut f, sim_world) as usize
    }

    fn op(
        &mut self,
        op: u32,
        _r: &mut EeScreensGaFields,
        p: usize,
        i: &mut [i64; 8],
        f: &mut [f32; 8],
        _sim_world: &mut ee_sim::World,
    ) -> i64 {
        let args = format!("{op} {p:#x} {:?}", &i[..4]);
        let ret = (self.answer)(op, p, i, f);
        self.log.push(format!("{args} -> {ret}"));
        ret
    }
    fn record(&mut self, kind: u32, values: &[EeScreensGaValue]) -> usize {
        self.next_message += 0x10;
        let v: Vec<String> = values
            .iter()
            .map(|v| match v.kind {
                EE_SCREENS_GA_VALUE_INT => format!("{}", v.i),
                EE_SCREENS_GA_VALUE_FLOAT => format!("{}f", v.f[0]),
                _ => format!("({},{})", v.f[0], v.f[1]),
            })
            .collect();
        self.log.push(format!("record {kind:#x} [{}] = {:#x}", v.join(" "), self.next_message));
        self.next_message
    }
}

fn script<F: FnMut(u32, usize, &mut [i64; 8], &mut [f32; 8]) -> i64>(answer: F) -> Script<F> {
    Script { answer, log: Vec::new(), next_message: 0x1000, view: Vec::new() }
}

#[test]
fn the_constructors_defaults() {
    let mut r = EeScreensGaFields::zeroed(ActionKind::Calamity);
    let mut h = script(|_, _, _, _| 0);
    Ga::new(&mut r, &mut h).init();
    assert_eq!((r.mTechnology, r.mValid), (EE_SCREENS_GA_TECH_NONE, 1));
    let mut r = EeScreensGaFields::zeroed(ActionKind::Scroll);
    Ga::new(&mut r, &mut h).init();
    assert!(r.mAccelerate);
    assert!(h.log.is_empty());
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
    assert!(h.log.last().unwrap().starts_with(&format!("{EE_SCREENS_GA_OP_POST} ")));
}

#[test]
fn an_enemy_building_in_fog_is_an_attack_target_only_if_the_player_remembers_it() {
    const PLAYER: i64 = 11;
    const ENEMY: i64 = 22;
    const BUILDING: i64 = 33;
    for (explored, viewer, expected) in [
        (true, PLAYER, EE_SCREENS_GA_MSG_ATTACK),
        (true, ENEMY, EE_SCREENS_GA_MSG_PATH_TO),
        (false, PLAYER, EE_SCREENS_GA_MSG_PATH_TO),
    ] {
        let mut fields = EeScreensGaFields::zeroed(ActionKind::MouseClick);
        let mut host = script(|op, _, args, _| match (op, args[0]) {
            (EE_SCREENS_GA_OP_PLAYER, EE_SCREENS_GA_P_PTR) => PLAYER,
            (EE_SCREENS_GA_OP_PLAYER, EE_SCREENS_GA_P_ENEMY) => 1,
            (EE_SCREENS_GA_OP_GROUP, EE_SCREENS_GA_G_COUNT) => 2,
            (EE_SCREENS_GA_OP_PICK, _) => BUILDING,
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PLAYER) => ENEMY,
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PLAYER_ID) => 2,
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_ID) => 123,
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_HIT_POINTS) => 1500,
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_FOOTPRINT_VISIBLE) => i64::from(explored),
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE) => 44,
            (EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_COUNT) => 1,
            (EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_PLAYER) => viewer,
            (EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_UNIT) => BUILDING,
            (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TARGETABLE) => 1,
            _ => 0,
        });
        Ga::new(&mut fields, &mut host).click_execute(32., 65., true, 0, false, 0., false, &mut ee_sim::World::new());
        let record = host.log.iter().find(|l| l.starts_with("record ")).unwrap();
        assert!(record.starts_with(&format!("record {expected:#x} ")), "{record}");
        if expected == EE_SCREENS_GA_MSG_ATTACK {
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
        EE_SCREENS_GA_OP_SELECT_UNITS => {
            assert_eq!(f[..4], [11., 22., 33., 44.]);
            seen.push((i[0], i[1]));
            0x77
        }
        _ => 0,
    });
    for (flags, ty) in [(0, 5u32), (2, 5), (1, 5), (4, 5), (1, 0xffff_ffff), (0, 0xdf)] {
        Ga::new(&mut r, &mut h).lasso_select(
            ee_base::math::types::GeRectangle { left: 11., top: 22., right: 33., bottom: 44. },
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
        fields.selection_tail = vec![102, 103, 104];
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
        let expected = if cancel { EE_SCREENS_GA_OP_MESSAGE_RELEASE } else { EE_SCREENS_GA_OP_SEND };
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
            (EE_SCREENS_GA_OP_TECH, EE_SCREENS_GA_K_CAN_PRODUCE) => 1,
            (EE_SCREENS_GA_OP_TECH, EE_SCREENS_GA_K_TILE_SIZE) => size,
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
        (EE_SCREENS_GA_OP_WORLD_UNIT, 0, 72) => 0,
        (EE_SCREENS_GA_OP_WORLD_UNIT, 0, 73) => 4,
        (EE_SCREENS_GA_OP_UNIT, 4, EE_SCREENS_GA_U_TILE_NODE) => 1,
        (EE_SCREENS_GA_OP_UNIT, 4, EE_SCREENS_GA_U_COMPLEX) => 5,
        (EE_SCREENS_GA_OP_CLASS, 5, EE_SCREENS_GA_C_TYPE) => EE_SCREENS_GA_TYPE_CAMERA_OBJECT,
        other => panic!("unexpected camera lookup {other:?}"),
    });
    Ga::new(&mut fields, &mut h).run(world);
    assert!(h.view.is_empty(), "an expired unit cannot become a camera target");
    fields.mUnitID = 73;
    Ga::new(&mut fields, &mut h).run(world);
    assert_eq!(h.view, [ViewCommand::Follow(core::num::NonZeroUsize::new(4).unwrap())]);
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
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_EDGES) => {
            f[..4].copy_from_slice(&[2.0, 2.0, 100.0, 100.0]);
            0
        }
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_RUNNING) => running as i64,
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_START) => {
            running = true;
            0
        }
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_STOP) => {
            running = false;
            0
        }
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL) => 3,
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_SPEED) => {
            f[0] = 1.5;
            0
        }
        _ => 0,
    });
    assert!(Ga::new(&mut r, &mut h).scroll_update((1.0, 50.0), sim_world));
    assert!(r.mScrollLeft && !r.mScrollRight && !r.mScrollUp && !r.mScrollDown);
    assert_eq!(r.mElapsed, 1);
    Ga::new(&mut r, &mut h).run(sim_world);
    assert!(Ga::new(&mut r, &mut h).scroll_update((1.0, 50.0), sim_world));
    assert_eq!(r.mElapsed, 3);
    assert!(!Ga::new(&mut r, &mut h).scroll_update((50.0, 50.0), sim_world));
    let stops = h
        .log
        .iter()
        .filter(|l| l.starts_with(&format!("{EE_SCREENS_GA_OP_SCROLL} 0x0 [{EE_SCREENS_GA_S_POLL_STOP},")))
        .count();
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

/// A host logging the editor kinds' calls besides the ops (the action answers 0xac7).
struct EditorScript {
    log: Vec<String>,
    calls: Vec<GaEditorCall>,
    queued: i64,
}

impl GaHost for EditorScript {
    fn change_view(&mut self, _: ViewCommand, _: &mut ee_sim::World) {
        unreachable!("editor script does not control the camera")
    }
    fn camera_zoom(&mut self, _: &mut ee_sim::World) -> f32 {
        unreachable!("editor script does not query zoom")
    }
    fn minimap_point(&mut self, _: &mut EeScreensGaFields, _: &mut ee_sim::World) -> (f32, f32) {
        unreachable!("editor script does not query the minimap")
    }

    fn select_units(
        &mut self,
        _: &mut EeScreensGaFields,
        _: ee_base::math::types::GeRectangle,
        _: i32,
        _: u8,
        _sim_world: &mut ee_sim::World,
    ) -> usize {
        unreachable!("editor uses its own selection messages")
    }

    fn op(
        &mut self,
        op: u32,
        _r: &mut EeScreensGaFields,
        p: usize,
        i: &mut [i64; 8],
        _f: &mut [f32; 8],
        _sim_world: &mut ee_sim::World,
    ) -> i64 {
        self.log.push(format!("{op} {p:#x} {:?}", &i[..2]));
        if op == EE_SCREENS_GA_OP_ACTION {
            0xac7
        } else {
            0
        }
    }
    fn record(&mut self, _kind: u32, _values: &[EeScreensGaValue]) -> usize {
        panic!("the editor kinds make no record message")
    }
    fn editor_call(&mut self, call: GaEditorCall, _sim_world: &mut ee_sim::World) -> i64 {
        let returns_result =
            matches!(call, GaEditorCall::PaintSetArea(..) | GaEditorCall::ClickExecute { rotating: false });
        self.calls.push(call);
        if returns_result {
            self.queued
        } else {
            0
        }
    }
}

fn editor_script() -> EditorScript {
    EditorScript { log: Vec::new(), calls: Vec::new(), queued: 0 }
}

#[test]
fn the_editor_clicks_and_lassos_apply_their_message_and_the_trigger_tabs_refresh() {
    let sim_world = &mut ee_sim::World::new();
    let refresh = format!("{EE_SCREENS_GA_OP_EDITOR} 0x0 [{EE_SCREENS_GA_E_OBJECT_SELECTION}, 0]");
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
        let want = if click { GaEditorCall::Click(0x4400) } else { GaEditorCall::Lasso(0x4400) };
        assert_eq!(h.calls, vec![want], "kind {kind:?}");
        assert!(r.mMessage.is_none());
        assert_eq!(h.log, if trigger { vec![refresh.clone()] } else { vec![] }, "kind {kind:?}");
        // the game's click and lasso never reach the editor
        let mut h = editor_script();
        Ga::new(&mut r, &mut h)
            .select_in_rectangle(ee_base::math::types::GeRectangle { top: 99.0, ..Default::default() }, sim_world);
        if click {
            assert!(h.calls.is_empty());
        } else {
            assert_eq!(
                h.calls,
                vec![GaEditorCall::LassoInRectangle {
                    action: 0xac7,
                    rectangle: ee_base::math::types::GeRectangle { top: 99.0, ..Default::default() }
                }]
            );
        }
    }
    let mut r = EeScreensGaFields::zeroed(ActionKind::Lasso);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h)
        .select_in_rectangle(ee_base::math::types::GeRectangle { top: 99.0, ..Default::default() }, sim_world);
    assert!(h.calls.is_empty() && h.log.is_empty());
}

#[test]
fn the_editor_clicks_execute_is_the_editors_deselection() {
    let sim_world = &mut ee_sim::World::new();
    for (kind, rotating) in [(ActionKind::EditorClick, false), (ActionKind::TriggerClick, true)] {
        let mut r = EeScreensGaFields::zeroed(kind);
        let mut h = editor_script();
        h.queued = 0x765;
        Ga::new(&mut r, &mut h).click_execute(1.0, 2.0, true, 1, rotating, 0.5, false, sim_world);
        assert_eq!(h.calls, vec![GaEditorCall::ClickExecute { rotating }]);
        if rotating {
            assert!(r.mMessage.is_none() && h.log.is_empty());
        } else {
            assert_eq!(r.mMessage.unwrap().get(), 0x765);
            assert_eq!(h.log, vec![format!("{EE_SCREENS_GA_OP_POST} 0x0 [0, 0]")]);
        }
    }
}

#[test]
fn the_load_text_the_paint_and_the_whole_action_run_their_parts() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = EeScreensGaFields::zeroed(ActionKind::LoadText);
    let mut h = editor_script();
    Ga::new(&mut r, &mut h).run(sim_world);
    assert_eq!(h.log, vec![format!("{EE_SCREENS_GA_OP_EDITOR} 0x0 [{EE_SCREENS_GA_E_LOAD_TEXT}, 0]")]);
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
            GaEditorCall::PaintSetArea(paint.clone(), [1, 2, 3, 4]),
            GaEditorCall::PaintSetArea(paint.clone(), [0, 0, 0, 0]),
            GaEditorCall::PaintRun(paint.clone()),
            GaEditorCall::PaintFree(paint),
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
    assert_eq!(h.calls, vec![GaEditorCall::WholeRun(action.clone()), GaEditorCall::WholeFree(action)]);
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
        assert_eq!(h.calls, vec![GaEditorCall::UndoRedo(undo)]);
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
    assert_eq!(host.calls, vec![GaEditorCall::PaintSetArea(paint, area)]);
    release(owner, sim_world);
    assert!(with_fields(owner, |_| ()).is_none());
}
