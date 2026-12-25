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
    dead: Option<i64>,
    lasso: Vec<i64>,
    before: Vec<i64>,
}

#[derive(Default)]
struct Shared {
    boxed: Option<BoxState>,
    /// The last poll's selection and a living unit the next box can delete.
    group: Vec<i64>,
    candidate: Option<i64>,
    /// Active until the worker has released the button. Retain every command
    /// waiting for that release, including a request that races with it.
    releases: Option<Vec<u64>>,
}

impl Shared {
    fn selecting(&mut self, seq: u64, mode: Mode) -> Result<Option<i64>, &'static str> {
        if self.releases.is_some() {
            return Err("box-busy");
        }
        let dead = match mode {
            Mode::Delete => Some(self.candidate.ok_or("box-no-candidate")?),
            Mode::Select | Mode::Add => None,
        };
        self.boxed =
            Some(BoxState { seq, mode, phase: Phase::Dragging, dead, lasso: Vec::new(), before: self.group.clone() });
        self.releases = Some(Vec::new());
        Ok(dead)
    }

    fn begin_hold(&mut self) -> bool {
        if self.releases.is_some() {
            return false;
        }
        self.releases = Some(Vec::new());
        true
    }

    fn arm(&mut self, reached: bool) {
        let Some(boxed) = &mut self.boxed else { return };
        boxed.phase = if reached { Phase::AwaitingMessage } else { Phase::Released };
    }

    /// Only the first eligible message after the drag supplies the lasso.
    fn record(&mut self, ids: impl Iterator<Item = i64>) -> Option<i64> {
        let boxed = self.boxed.as_mut()?;
        if boxed.phase != Phase::AwaitingMessage {
            return None;
        }
        boxed.lasso = ids.collect();
        boxed.phase = Phase::Recorded;
        boxed.dead
    }

    fn finish(&mut self) -> Vec<u64> {
        if let Some(b) = &mut self.boxed {
            if b.phase == Phase::AwaitingMessage {
                b.phase = Phase::Released;
            }
        }
        self.releases.take().unwrap_or_default()
    }
}

#[derive(Default)]
pub(super) struct Drags(Mutex<Shared>);

impl Drags {
    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn lasso(&self, ids: impl Iterator<Item = i64>) {
        let dead = self.lock().record(ids);
        // These messages can re-enter the hook. The box is already disarmed
        // and no lock is held when they are posted.
        if let Some(dead) = dead {
            game::send(Message::Select(&[dead]));
            game::send(Message::Kill);
        }
    }

    pub(super) fn release(&self, seq: u64) -> &'static str {
        let mut s = self.lock();
        let Some(waiting) = &mut s.releases else { return "drag-released" };
        waiting.push(seq);
        "drag-releasing"
    }

    fn holding(&self) -> bool {
        self.lock().releases.as_ref().is_some_and(Vec::is_empty)
    }

    fn finish(&self) {
        let replies = self.lock().finish();
        for seq in replies {
            host::stderr(&format!(
                "TEST UI drag-released dragrelease control 0 value 0 on form 0 (seq {seq}, top form 0)\n"
            ));
        }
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
        let (mut candidate, mut fallback) = (None, None); // a living unit it may delete; else any living one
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
            if candidate.is_none() && living && id >= 0 && game::can_delete(h, sim_world) {
                candidate = Some(id);
            }
            if fallback.is_none() && living && id >= 0 {
                fallback = Some(id);
            }
        }
        let boxed = {
            let mut s = fixture_owner.fixture.boxes().lock();
            s.group.clone_from(&group);
            s.candidate = candidate.or(fallback);
            s.boxed.clone()
        };
        let mut out = format!("selection {}\n", text::ids(group.clone()));
        out.push_str(&kinds);
        if let Some(boxed) = boxed.filter(|b| b.seq != 0) {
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
            if let Some(id) = boxed.dead {
                let dead = game::player_unit(player, id, sim_world);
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
            let dead_in_lasso = boxed.dead.is_some_and(|id| boxed.lasso.contains(&id));
            out.push_str(&format!(
                "boxselect seq {} mode {} phase {} lasso {} before {} expected {} match {} dead {} dead_in_lasso {} dead_state {}\n",
                boxed.seq,
                boxed.mode,
                boxed.phase.number(),
                text::ids(boxed.lasso.clone()),
                text::ids(boxed.before.clone()),
                text::ids(expected),
                i32::from(matched),
                boxed.dead.unwrap_or(-1),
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

fn drag(seq: u64, mode: Mode, path: Drag, dead: Option<i64>, screen: ScreenId, worker: &crate::sim_world::WorldCell) {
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
    worker.fixture.boxes().lock().arm(reached);
    host::game_button(MouseButton::Left, false);
    if reached {
        reached = wait(seq, "release", || !drag_state(screen).0, &mut waits);
    }
    if mode == Mode::Add {
        host::left_shift(false);
        let released = wait(seq, "shift-released", || Held::now() == Held::Nothing, &mut waits);
        reached = reached && released;
    }
    worker.fixture.boxes().finish();
    let dead = dead.unwrap_or(-1);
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
    let dead = match worker.fixture.boxes().lock().selecting(seq, mode) {
        Ok(id) => id,
        Err(reason) => return reason,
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
        while worker.fixture.boxes().holding() && hold_start.elapsed() < Duration::from_secs(60) {
            worker.command(|_| game::mouse_fix(worker, (end.x, end.y)));
            host::sleep_ms(10);
        }
    }
    host::game_button(MouseButton::Left, false);
    if reached {
        let _ = wait(seq, "release", || !drag_state(screen).0, &mut waits);
    }
    host::stderr(&format!("DRAGHOLD seq {seq} waits (ms):{waits}\n"));
    worker.fixture.boxes().finish();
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
    if !worker.fixture.boxes().lock().begin_hold() {
        return "box-busy";
    }
    std::thread::spawn(move || drag_hold(seq, path, screen, worker));
    "drag-started"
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
    fn a_lasso_is_armed_only_after_the_drag_and_can_delete_once() {
        let mut s = Shared::default();
        assert_eq!(s.selecting(1, Mode::Delete), Err("box-no-candidate"));
        s.group = vec![9, 10];
        s.candidate = Some(9);
        assert_eq!(s.selecting(2, Mode::Delete), Ok(Some(9)));
        s.group.clear();
        assert_eq!(s.selecting(3, Mode::Select), Err("box-busy"));
        assert!(!s.begin_hold());
        assert_eq!(s.record([97].into_iter()), None);
        s.arm(true);
        assert_eq!(s.record([9, 22].into_iter()), Some(9));
        assert_eq!(s.record([57].into_iter()), None);
        assert!(s.finish().is_empty());
        let b = s.boxed.as_ref().unwrap();
        assert_eq!(b.phase, Phase::Recorded);
        assert_eq!(b.before, [9, 10]);
        assert_eq!(b.lasso, [9, 22]);
        assert_eq!(s.selecting(4, Mode::Add), Ok(None));
        s.arm(true);
        s.finish();
        assert_eq!(s.record([1].into_iter()), None);
        assert_eq!(s.boxed.unwrap().phase, Phase::Released);
    }

    #[test]
    fn releases_belong_to_the_drag_they_reach() {
        let a = Drags::default();
        let b = Drags::default();
        assert_eq!(a.release(3), "drag-released");
        assert!(a.lock().begin_hold());
        assert!(!a.lock().begin_hold());
        assert!(b.lock().begin_hold());
        assert!(a.holding());
        assert_eq!(a.release(4), "drag-releasing");
        assert_eq!(a.release(5), "drag-releasing");
        assert!(!a.holding());
        assert!(b.holding());
        assert_eq!(a.lock().finish(), [4, 5]);
        assert_eq!(a.release(6), "drag-released");
        assert!(a.lock().begin_hold());
        assert!(a.holding());
        assert!(a.lock().finish().is_empty());
    }

    #[test]
    fn normal_play_and_an_unarmed_drag_never_decode_the_selection_a_second_time() {
        let session = crate::fixture::Session::default();
        let decode = || std::iter::from_fn(|| -> Option<i64> { panic!("unneeded decode") });
        session.lasso(decode());
        assert!(session.boxes.get().is_none());
        session.boxes().lock().selecting(1, Mode::Select).unwrap();
        session.lasso(decode());
        session.boxes().lock().arm(false);
        session.lasso(decode());
    }

    #[test]
    fn ui_state_reports_both_release_states_as_two() {
        use Phase::*;
        assert_eq!([Dragging, AwaitingMessage, Released, Recorded].map(Phase::number), [1, 2, 2, 3]);
    }
}
