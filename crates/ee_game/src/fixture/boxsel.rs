//! The box selection (TEST ONLY). "<seq> boxselect <form> <mode> <x0> <y0> <x1> <y1>" drags a box in the game view
//! through the real input path, on a thread of its own (without the World): the pointer to (x0, y0), a left
//! button press as the platform delivers it, the pointer in 12 steps to (x1, y1), the release. Modes: 0 select (the
//! selected group becomes the box's units), 1 add (Shift held from before the press to after the release), 2 dead
//! (as 0, but one unit of the current selection is selected alone and deleted through the game's own messages,
//! posted by the box's own message as it is built: the box selection then holds a dead unit's id).
//!
//! Each stage waits for the state the UI thread must have reached, never for a time (PORT_LEARNINGS "Box selection:
//! the intermittent failure"): no Shift or Control seen (modes 0 and 2) or Shift seen (mode 1), the press taken (the
//! selection model records a press), the drag at its clamped endpoint, the release taken, and in mode 1 Shift's
//! release seen. A stage not reached within 20 s
//! gives "box-stalled" ("BOXSELECT seq <s> stalled at <stage>"); "BOXSELECT seq <s> waits (ms): <stage> <ms> ..."
//! says how long each took. The verdicts: "box-started" (or "box-busy", "box-no-candidate"), then "box-released".
//!
//! Every poll then writes, read under the world's read lock: "selection <n> <ids>" (the local player's active
//! group), for each of its units "selinfo <id> type <unit type> building <0|1> queue <training queue length>",
//! "view <l> <t> <r> <b>" (the game view's rectangle) and for the last box command "boxselect seq <s> mode
//! <m> phase <p> lasso <n> <ids> before <n> <ids> expected <n> <ids> match <0|1> dead <id|-1> dead_in_lasso <0|1>
//! dead_state <none|gone|invalid|dying|alive>" (phase 1 dragging, 2 released, 3 the message seen). expected is the
//! original's rule applied to the objects: of the box's ids, the local player's own units that are their own complex
//! unit, built, not a path point and valid, in mode 1 with the group before the box (those still valid).

use crate::iced_ui::ScreenId;
use ee_base::plat_ui::event::MouseButton;
use ee_data::known;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ee_base::math::types::Ge2DPoint;
use ee_sim::ids::PlayerHandle;
use ee_sim::world::UnitView;

use super::game::{self, Held, Message};
use super::host;
use super::text;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Select = 0,
    Add = 1,
    Delete = 2,
}

impl Mode {
    fn read(scan: &mut text::Scan<'_>) -> Option<Self> {
        match scan.long()? {
            0 => Some(Self::Select),
            1 => Some(Self::Add),
            2 => Some(Self::Delete),
            _ => None,
        }
    }
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (*self as u8).fmt(f)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Dragging,
    AwaitingMessage,
    Released,
    Recorded,
}

impl Phase {
    fn number(self) -> u8 {
        match self {
            Self::Dragging => 1,
            Self::AwaitingMessage | Self::Released => 2,
            Self::Recorded => 3,
        }
    }
}

/// The window reports signed positions. The game clamps only the end
/// of the drag to the view, after the mouse has passed through it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    start: Ge2DPoint,
    end: Ge2DPoint,
}

impl Drag {
    fn read(scan: &mut text::Scan<'_>) -> Option<Self> {
        let mut point = || Some(Ge2DPoint { x: scan.long()? as f32, y: scan.long()? as f32 });
        Some(Self { start: point()?, end: point()? })
    }

    /// Both forms of drag visit twelve positions, at different speeds.
    fn advance(self, worker: &crate::sim_world::WorldCell, interval_ms: u64) -> Ge2DPoint {
        let Ge2DPoint { x: x0, y: y0 } = self.start;
        let Ge2DPoint { x: x1, y: y1 } = self.end;
        for k in 1..=12 {
            worker.command(|_| {
                game::mouse_set(worker, x0 + (x1 - x0) * k as f32 / 12.0, y0 + (y1 - y0) * k as f32 / 12.0)
            });
            host::sleep_ms(interval_ms);
        }
        ee_render::view::select::drag_end(self.end, &game::view_rect(worker))
    }
}

#[derive(Clone, Debug)]
struct BoxState {
    seq: u64,
    mode: Mode,
    phase: Phase,
    dead: i64,
    lasso: Vec<i64>,
    before: Vec<i64>,
}

struct Shared {
    boxed: BoxState,
    /// the last poll's selection
    group: Vec<i64>,
    /// the last poll's dead candidate
    candidate: i64,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    boxed: BoxState {
        seq: 0,
        mode: Mode::Select,
        phase: Phase::Dragging,
        dead: -1,
        lasso: Vec::new(),
        before: Vec::new(),
    },
    group: Vec::new(),
    candidate: -1,
});
static DRAGGING: AtomicBool = AtomicBool::new(false);
static DRAG_HOLD_RELEASE: AtomicBool = AtomicBool::new(false);
static DRAG_RELEASE_SEQ: AtomicU64 = AtomicU64::new(0);

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The box selections' ids go to [`lasso`] (the fixture's install with the hooks; was EETestFixture.cpp's LassoHook in
/// EEMessage.cpp's gEESelectUnitsTestHook).
pub static LASSO_ON: AtomicBool = AtomicBool::new(false);

/// The box selection message's ids (EEMSelectUnits' ctor, the UI thread, before the lasso posts its action); in
/// mode 2 the dead unit's selection and deletion are posted here, after the pick.
pub fn lasso(ids: &[i64]) {
    let dead = {
        let mut s = shared();
        if s.boxed.phase != Phase::AwaitingMessage {
            return;
        }
        s.boxed.lasso = ids.to_vec();
        s.boxed.phase = Phase::Recorded;
        if s.boxed.mode == Mode::Delete {
            s.boxed.dead
        } else {
            -1
        }
    };
    if dead >= 0 {
        // (the lock is released: these messages' ctors reach this hook too, disarmed now)
        game::send(Message::Select(&[dead]));
        game::send(Message::Kill);
    }
}

/// Runs `f` on the unit `id` of `player`'s list when it is its own complex unit.
fn with_own_complex<R>(
    player: PlayerHandle,
    id: i64,
    f: impl FnOnce(&UnitView) -> R,
    sim_world: &ee_sim::World,
) -> Option<R> {
    let u = UnitView::from_world_handle(sim_world, game::player_unit(player, id, sim_world))?;
    (u.complex_key() == Some(u.key())).then(|| f(&u))
}

/// The selection lines (under the world's read lock) -> the text for the ui-state file.
pub fn snapshot(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> String {
    if !host::state(fixture_owner, sim_world).can_select() {
        return String::new();
    }
    let text = (|| {
        let player = ee_sim::world::WorldView::from_world(sim_world)?.current_player()?.key();
        let handles = game::active_group(sim_world)?;
        let mut group = Vec::new();
        let mut kinds = String::new();
        let (mut candidate, mut fallback) = (-1i64, -1i64); // a living unit it may delete; else any living one
        for &h in &handles {
            // what each selected unit is: its class's unit type, a building or not, its training queue's length
            let Some(u) = UnitView::from_world_handle(sim_world, h) else { continue };
            let class = u.class();
            let unit_type = class.as_ref().map_or(0, |c| c.unit_type().raw());
            let building = class.as_ref().is_some_and(|c| c.land_building());
            let queue = if u.is_complex() { u.build_queue_len() } else { 0 };
            let id = i64::from(u.id());
            kinds.push_str(&format!("selinfo {id} type {unit_type} building {} queue {queue}\n", i32::from(building)));
            let living = u.valid() && u.hit_points() > 0;
            group.push(id);
            if candidate < 0 && living && game::can_delete(h, sim_world) {
                candidate = id;
            }
            if fallback < 0 && living {
                fallback = id;
            }
        }
        if candidate < 0 {
            candidate = fallback;
        }
        let boxed = {
            let mut s = shared();
            s.group = group.clone();
            s.candidate = candidate;
            s.boxed.clone()
        };
        let mut out = format!("selection {}\n", text::ids(group.clone()));
        out.push_str(&kinds);
        if boxed.seq != 0 {
            let mut expected = Vec::new();
            if boxed.mode == Mode::Add {
                for &id in &boxed.before {
                    if with_own_complex(player, id, |u| u.valid(), sim_world).unwrap_or(false) {
                        expected.push(id);
                    }
                }
            }
            if boxed.phase == Phase::Recorded {
                for &id in &boxed.lasso {
                    let keep = with_own_complex(
                        player,
                        id,
                        |u| {
                            u.is_built()
                                && u.class().is_none_or(|c| c.unit_type() != known::unit::PATHPOINT)
                                && u.valid()
                        },
                        sim_world,
                    )
                    .unwrap_or(false);
                    if keep && !expected.contains(&id) {
                        expected.push(id);
                    }
                }
            }
            let mut sorted_group = group.clone();
            let mut sorted_expected = expected.clone();
            sorted_group.sort_unstable();
            sorted_expected.sort_unstable();
            let matched = boxed.phase == Phase::Recorded && sorted_group == sorted_expected;
            let mut dead_state = "none";
            if boxed.dead >= 0 {
                let dead = game::player_unit(player, boxed.dead, sim_world);
                dead_state = UnitView::from_world_handle(sim_world, dead)
                    .map(|u| {
                        if !u.valid() {
                            "invalid"
                        } else if u.hit_points() <= 0 {
                            "dying"
                        } else {
                            "alive"
                        }
                    })
                    .unwrap_or("gone");
            }
            let dead_in_lasso = boxed.dead >= 0 && boxed.lasso.contains(&boxed.dead);
            out.push_str(&format!(
                "boxselect seq {} mode {} phase {} lasso {} before {} expected {} match {} dead {} dead_in_lasso {} dead_state {}\n",
                boxed.seq,
                boxed.mode,
                boxed.phase.number(),
                text::ids(boxed.lasso.clone()),
                text::ids(boxed.before.clone()),
                text::ids(expected),
                i32::from(matched),
                boxed.dead,
                i32::from(dead_in_lasso),
                dead_state
            ));
        }
        Some(out)
    })();
    let Some(mut out) = text else { return String::new() };
    let v = game::view_rect(fixture_owner);
    out.push_str(&format!("view {} {} {} {}\n", v.left as i64, v.top as i64, v.right as i64, v.bottom as i64));
    out
}

pub(super) fn supports(screen: ScreenId) -> bool {
    matches!(screen, ScreenId::Hud | ScreenId::ScenarioEditor)
}

/// The box of the screen, as its thread last showed it.
fn selection(screen: ScreenId) -> Option<crate::editor::editor_object::selection::Selection> {
    match screen {
        ScreenId::Hud => Some(crate::iced_ui::hud_model::world_selection()),
        #[cfg(not(test))]
        ScreenId::ScenarioEditor => crate::iced_ui::editor_view().map(|view| view.selection),
        _ => None,
    }
}

fn drag_state(screen: ScreenId) -> (bool, bool, Ge2DPoint) {
    let state = selection(screen).unwrap_or_default();
    (state.active(), state.outline().is_some(), state.end)
}

/// Polls `reached` until it holds -> true; false (and a note on stderr) when it does not within 20 s. `waits` gets
/// " <stage> <ms>".
fn wait(seq: u64, stage: &str, mut reached: impl FnMut() -> bool, waits: &mut String) -> bool {
    let start = Instant::now();
    let mut ok;
    loop {
        ok = reached();
        if ok || start.elapsed() >= Duration::from_secs(20) {
            break;
        }
        host::sleep_ms(5);
    }
    waits.push_str(&format!(" {stage} {}", start.elapsed().as_millis()));
    if !ok {
        host::stderr(&format!("BOXSELECT seq {seq} stalled at {stage}\n"));
    }
    ok
}

fn drag(seq: u64, mode: Mode, path: Drag, dead: i64, screen: ScreenId, worker: &crate::sim_world::WorldCell) {
    let mut waits = String::new();
    let mut reached = if mode == Mode::Add {
        host::left_shift(true);
        wait(seq, "shift-held", || Held::now() == Held::Shift, &mut waits)
    } else {
        wait(seq, "no-modifier", || Held::now() == Held::Nothing, &mut waits)
    };
    if reached {
        worker.command(|_| game::mouse_set(worker, path.start.x, path.start.y));
        host::ui_update();
        host::game_button(MouseButton::Left, true);
        reached = wait(seq, "press", || drag_state(screen).0, &mut waits);
    }
    if reached {
        let end = path.advance(worker, 50);
        reached = wait(
            seq,
            "drag-end",
            || {
                let (_, dragging, at) = drag_state(screen);
                dragging && at == end
            },
            &mut waits,
        );
        if !reached {
            let (active, dragging, at) = drag_state(screen);
            host::stderr(&format!(
                "BOXSELECT seq {seq} active {active} dragging {dragging} at {at:?}, expected {end:?}\n"
            ));
        }
    }
    shared().boxed.phase = if reached { Phase::AwaitingMessage } else { Phase::Released };
    host::game_button(MouseButton::Left, false);
    if reached {
        reached = wait(seq, "release", || !drag_state(screen).0, &mut waits);
    }
    if mode == Mode::Add {
        host::left_shift(false);
        let released = wait(seq, "shift-released", || Held::now() == Held::Nothing, &mut waits);
        reached = reached && released;
    }
    {
        let mut s = shared();
        if s.boxed.phase == Phase::AwaitingMessage {
            s.boxed.phase = Phase::Released;
        }
    }
    DRAGGING.store(false, Ordering::SeqCst);
    host::stderr(&format!("BOXSELECT seq {seq} waits (ms):{waits}\n"));
    host::stderr(&format!(
        "TEST UI {} boxselect control {mode} value {dead} on form 0 (seq {seq}, top form 0)\n",
        if reached { "box-released" } else { "box-stalled" }
    ));
}

/// The boxselect command (from the poll) -> its verdict.
pub fn start(
    seq: u64,
    line: &[u8],
    screen: ScreenId,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> &'static str {
    let mut s = text::Scan::new(line);
    let (_, _, _) = (s.ulong(), s.word(31), s.ulong());
    let Some(mode) = Mode::read(&mut s) else { return "rejected" };
    let Some(path) = Drag::read(&mut s) else { return "rejected" };
    if s.fields != 8 || !host::state(worker, sim_world).can_drag() {
        return "rejected";
    }
    if selection(screen).is_none() {
        return "rejected";
    }
    if DRAGGING.swap(true, Ordering::SeqCst) {
        return "box-busy";
    }
    let dead = {
        let mut s = shared();
        if mode == Mode::Delete && s.candidate < 0 {
            DRAGGING.store(false, Ordering::SeqCst);
            return "box-no-candidate";
        }
        let dead = if mode == Mode::Delete { s.candidate } else { -1 };
        let before = s.group.clone();
        s.boxed = BoxState { seq, mode, phase: Phase::Dragging, dead, lasso: Vec::new(), before };
        dead
    };
    std::thread::spawn(move || drag(seq, mode, path, dead, screen, worker));
    "box-started"
}

fn drag_hold(seq: u64, path: Drag, screen: ScreenId, worker: &crate::sim_world::WorldCell) {
    let mut waits = String::new();
    let mut reached = wait(seq, "no-modifier", || Held::now() == Held::Nothing, &mut waits);
    if reached {
        worker.command(|_| game::mouse_set(worker, path.start.x, path.start.y));
        host::ui_update();
        host::game_button(MouseButton::Left, true);
        reached = wait(seq, "press", || drag_state(screen).0, &mut waits);
    }
    let mut end = path.end;
    if reached {
        end = path.advance(worker, 30);
        reached = wait(
            seq,
            "drag-end",
            || {
                let (_, dragging, at) = drag_state(screen);
                dragging && at == end
            },
            &mut waits,
        );
    }
    host::stderr(&format!(
        "TEST UI {} draghold control 0 value 0 on form 0 (seq {seq}, top form 0)\n",
        if reached { "drag-held" } else { "drag-stalled" }
    ));
    if reached {
        let hold_start = Instant::now();
        while !DRAG_HOLD_RELEASE.load(Ordering::SeqCst) && hold_start.elapsed() < Duration::from_secs(60) {
            worker.command(|_| game::mouse_fix(worker, (end.x, end.y)));
            host::sleep_ms(10);
        }
    }
    host::game_button(MouseButton::Left, false);
    if reached {
        let _ = wait(seq, "release", || !drag_state(screen).0, &mut waits);
    }
    DRAGGING.store(false, Ordering::SeqCst);
    let release_seq = DRAG_RELEASE_SEQ.swap(0, Ordering::SeqCst);
    host::stderr(&format!("DRAGHOLD seq {seq} waits (ms):{waits}\n"));
    if release_seq != 0 {
        host::stderr(&format!(
            "TEST UI drag-released dragrelease control 0 value 0 on form 0 (seq {release_seq}, top form 0)\n"
        ));
    }
}

/// The draghold command (`<seq> draghold <form> <x0> <y0> <x1> <y1>`): presses and drags the selection box through
/// the real input path and holds button 1 down until `dragrelease` (TEST ONLY; cross-platform scene capture).
pub fn start_hold(
    seq: u64,
    line: &[u8],
    screen: ScreenId,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> &'static str {
    let mut s = text::Scan::new(line);
    let (_, _, _) = (s.ulong(), s.word(31), s.ulong());
    let Some(path) = Drag::read(&mut s) else { return "rejected" };
    if s.fields != 7 || !host::state(worker, sim_world).can_drag() {
        return "rejected";
    }
    if selection(screen).is_none() {
        return "rejected";
    }
    if DRAGGING.swap(true, Ordering::SeqCst) {
        return "box-busy";
    }
    DRAG_RELEASE_SEQ.store(0, Ordering::SeqCst);
    DRAG_HOLD_RELEASE.store(false, Ordering::SeqCst);
    std::thread::spawn(move || drag_hold(seq, path, screen, worker));
    "drag-started"
}

/// The dragrelease command (`<seq> dragrelease <form> 0`): ends an active `draghold` and waits for mouse release.
pub fn release_hold(seq: u64) -> &'static str {
    DRAG_RELEASE_SEQ.store(seq, Ordering::SeqCst);
    DRAG_HOLD_RELEASE.store(true, Ordering::SeqCst);
    if !DRAGGING.load(Ordering::SeqCst) && DRAG_RELEASE_SEQ.swap(0, Ordering::SeqCst) != 0 {
        return "drag-released";
    }
    "drag-releasing"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_drags_preserve_signed_endpoints_and_reject_incomplete_pairs() {
        let mut scan = text::Scan::new(b"2 -5 6 +7 -8");
        let mode = Mode::read(&mut scan).unwrap();
        assert_eq!(mode, Mode::Delete);
        assert_eq!(mode.to_string(), "2");
        let expected = Drag { start: Ge2DPoint { x: -5.0, y: 6.0 }, end: Ge2DPoint { x: 7.0, y: -8.0 } };
        assert_eq!(Drag::read(&mut scan), Some(expected));
        assert_eq!(scan.fields, 5);
        assert_eq!(Drag::read(&mut text::Scan::new(b"-5 6 +7 -8")), Some(expected));
        assert_eq!(Drag::read(&mut text::Scan::new(b"-5 6 +7")), None);
        assert_eq!(Drag::read(&mut text::Scan::new(b"-5 6 bad 8")), None);
        assert_eq!(Mode::read(&mut text::Scan::new(b"-1")), None);
        assert_eq!(Mode::read(&mut text::Scan::new(b"3")), None);
        assert_eq!(Mode::read(&mut text::Scan::new(b"0")), Some(Mode::Select));
        assert_eq!(Mode::read(&mut text::Scan::new(b"1")), Some(Mode::Add));
    }

    #[test]
    fn ui_state_reports_both_release_states_as_two() {
        use Phase::*;
        assert_eq!([Dragging, AwaitingMessage, Released, Recorded].map(Phase::number), [1, 2, 2, 3]);
    }
}
