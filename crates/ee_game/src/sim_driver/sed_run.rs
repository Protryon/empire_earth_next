//! Run scripted editor actions and completion events on the UI thread.
//!
//! A step: an action in the UI thread's action queue (under the world's write lock, as every
//! editor action runs), the clock pinned, the step's code, then the marker. The marker posts itself again three
//! times (an action run by a step's action, e.g. the blank map's terrain paint, is queued after it), then posts the
//! step's end to the UI thread's message queue (the events a step posted there, e.g. the hide-UI box's viewport
//! change, are processed first: one queue, in order). The end makes its rounds more trips through the action queue
//! first (a step makes one), then lets the clock run and wakes the driver. The round: a control's trigger event (a
//! list's selection, a question's Yes, a check box's change) is processed by a UI update, and what it posts reached
//! the queue after the first end, so the next step read the state before or after them depending on when the update
//! came (the gates' flakes under load). After the round every such event is processed before the end.

use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::Duration;

use super::editor::Step;
use super::sed_steps::Kept;

/// What a script keeps from step to step. It belongs to the thread that runs the script.
pub(crate) struct EditorScript {
    /// The time TMGetTime answered on the UI thread in the last step, in milliseconds. Each step is a second later.
    time: u32,
    kept: Kept,
}

/// A step's end, with what the script lent it.
#[derive(Debug)]
pub(crate) struct Answer {
    step: Step,
    kept: Kept,
}

/// The driver owns the receiver and a cancellation token. UI work never borrows
/// the driver's stack. A late completion can answer only its own request.
pub(crate) enum Act {
    Step {
        words: Vec<String>,
        time: u32,
        kept: Kept,
        reply: mpsc::Sender<Answer>,
        waiting: Weak<()>,
    },
    Marker {
        left: i64,
        rounds: i64,
        reply: mpsc::Sender<Answer>,
        result: Answer,
    },
    Call(Box<dyn FnOnce() + Send>),
    /// The driver's use of a screen ([`on_ui`]).
    Screen(Box<dyn FnOnce(&mut ee_sim::World) + Send>),
}

fn post(act: Act) {
    #[cfg(not(test))]
    crate::commands::runtime::post_sim(act);
    #[cfg(test)]
    drop(act);
}

/// The marker's run: one fewer left and true to repost it, else the end's rounds.
pub fn marker_step(left: &mut i64) -> bool {
    let repost = *left > 0;
    *left -= 1;
    repost
}

/// The end's run: true when the step is over (no round left), else the next marker's rounds.
pub fn done_step(rounds: i64) -> Option<i64> {
    if rounds > 0 {
        Some(rounds - 1)
    } else {
        None
    }
}

#[cfg(not(test))]
fn pin(time: Option<u32>) {
    ee_base::time::pin_time(time);
}
#[cfg(test)]
fn pin(_: Option<u32>) {}

impl Act {
    pub(crate) fn run(
        self,
        owner: &'static crate::sim_world::WorldCell,
        session: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        match self {
            Self::Step { words, time, mut kept, reply, waiting } => {
                if waiting.upgrade().is_none() {
                    return;
                }
                pin(Some(time));
                let step = super::sed_steps::execute(&words, owner, session, &mut kept, sim_world);
                let result = Answer { step, kept };
                post(Self::Marker { left: 3, rounds: 1, reply, result });
            }
            Self::Marker { mut left, rounds, reply, result } => {
                if marker_step(&mut left) {
                    post(Self::Marker { left, rounds, reply, result });
                    return;
                }
                let done = StepDone { rounds, outcome: Mutex::new(Some((reply, result))) };
                crate::gamecpp::msg_direct::ui_post_event(crate::ui_runtime::game_event::UiEvent::new(done));
            }
            Self::Call(run) => run(),
            Self::Screen(run) => run(sim_world),
        }
    }
}

/// `run` by the UI thread as an action of its own (the UI fixture's: was EETestFixture.cpp's FixtureAction).
pub fn post_call(run: impl FnOnce() + Send + 'static) {
    post(Act::Call(Box::new(run)));
}

fn on_ui_with<R: Send + 'static>(
    timeout: Duration,
    run: impl FnOnce(&mut ee_sim::World) -> R + Send + 'static,
    submit: impl FnOnce(Act),
) -> Option<R> {
    let waiting = Arc::new(());
    let still_waiting = Arc::downgrade(&waiting);
    let (reply, result) = mpsc::channel();
    submit(Act::Screen(Box::new(move |sim_world| {
        if still_waiting.upgrade().is_some() {
            let _ = reply.send(run(sim_world));
        }
    })));
    result.recv_timeout(timeout).ok()
}

/// `run` on the UI thread, as an action of its own, and its answer: the screens' state belongs to that thread. The
/// action needs the World, so the caller waits without it. None: the UI thread did not run it in time.
pub(super) fn on_ui<R: Send + 'static>(
    _released: &mut crate::sim_world::ReleasedWorld<'_>,
    run: impl FnOnce(&mut ee_sim::World) -> R + Send + 'static,
) -> Option<R> {
    on_ui_with(Duration::from_secs(300), run, post)
}

/// Wait until the editor's load thread did what it was given, for a step that reads loaded names and tech trees. Only
/// the UI thread finds the editor; the wait is the driver's, since the load thread's work can need the UI thread.
#[cfg(not(test))]
pub(super) fn drain_load_thread() {
    let loader = on_ui_with(Duration::from_secs(60), |_| crate::editor::editor_form_ffi::shown_load_thread(), post);
    if let Some(loader) = loader.flatten() {
        loader.drain();
    }
}

/// Take the result once, releasing the mutex before posting another marker.
#[derive(Debug)]
struct StepDone {
    rounds: i64,
    outcome: Mutex<Option<(mpsc::Sender<Answer>, Answer)>>,
}

impl crate::ui_runtime::game_event::Event for StepDone {
    fn process(
        &self,
        _: Option<crate::ui_runtime::world_form::FormKey>,
        _: Option<crate::input::hotkeyobj::HotKey>,
        _sim_world: &mut ee_sim::World,
    ) -> i32 {
        let outcome = self.outcome.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some((reply, result)) = outcome else { return 0 };
        match done_step(self.rounds) {
            Some(rounds) => post(Act::Marker { left: 3, rounds, reply, result }),
            None => {
                pin(None);
                let _ = reply.send(result);
            }
        }
        0
    }
}

impl Default for EditorScript {
    fn default() -> Self {
        Self { time: 1000, kept: Kept::default() }
    }
}

impl EditorScript {
    /// One script line's step ([`super::sed_steps::step`]).
    pub(crate) fn step(&mut self, words: &[String]) -> Step {
        super::sed_steps::step(words, self)
    }

    pub(super) fn run(&mut self, words: &[String]) -> Step {
        self.run_with(words, Duration::from_secs(60), post)
    }

    /// A step that does not end in time keeps the actions it was lent; the next makes its own.
    fn run_with(&mut self, words: &[String], timeout: Duration, submit: impl FnOnce(Act)) -> Step {
        let waiting = Arc::new(());
        let (reply, result) = mpsc::channel();
        self.time += 1000;
        submit(Act::Step {
            words: words.to_vec(),
            time: self.time,
            kept: std::mem::take(&mut self.kept),
            reply,
            waiting: Arc::downgrade(&waiting),
        });
        match result.recv_timeout(timeout) {
            Ok(Answer { step, kept }) => {
                self.kept = kept;
                step
            }
            Err(_) => Step::Unfinished,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timed_out_step_is_skipped_if_the_ui_has_not_started_it() {
        let sim_world = &mut ee_sim::World::new();
        let mut pending = None;
        assert_eq!(EditorScript::default().run_with(&[], Duration::ZERO, |a| pending = Some(a)), Step::Unfinished);
        // Executing the empty command would index a missing first word.
        pending.unwrap().run(crate::sim_world::cell(), &Default::default(), sim_world);
    }

    #[test]
    fn a_late_completion_cannot_finish_the_next_request() {
        let sim_world = &mut ee_sim::World::new();
        use crate::ui_runtime::game_event::Event;
        let mut old = None;
        let mut script = EditorScript::default();
        assert_eq!(script.run_with(&["first".into()], Duration::ZERO, |a| old = Some(a)), Step::Unfinished);
        let Act::Step { reply: late, .. } = old.unwrap() else { unreachable!() };
        let result = script.run_with(&["second".into()], Duration::ZERO, |action| {
            assert!(late.send(Answer { step: Step::Unknown, kept: Kept::default() }).is_err());
            let Act::Step { reply, words, .. } = action else { unreachable!() };
            let done = StepDone {
                rounds: 0,
                outcome: Mutex::new(Some((reply, Answer { step: Step::Done(words), kept: Kept::default() }))),
            };
            done.process(None, None, sim_world);
            done.process(None, None, sim_world);
        });
        assert_eq!(result, Step::Done(vec!["second".into()]));
    }

    /// What a step made, and the time, reach the next one, whatever thread runs it.
    #[test]
    fn a_script_keeps_its_actions_and_its_time_between_steps() {
        let sim_world = &mut ee_sim::World::new();
        use crate::ui_runtime::game_event::Event;
        let mut script = EditorScript::default();
        let mut times = Vec::new();
        for held in [false, true, true] {
            let result = script.run_with(&[], Duration::ZERO, |action| {
                let Act::Step { reply, time, mut kept, .. } = action else { unreachable!() };
                times.push(time);
                assert_eq!(kept.is_moving(), held);
                kept.pick_up();
                let done = StepDone {
                    rounds: 0,
                    outcome: Mutex::new(Some((reply, Answer { step: Step::Done(Vec::new()), kept }))),
                };
                done.process(None, None, sim_world);
            });
            assert_eq!(result, Step::Done(Vec::new()));
        }
        assert_eq!(times, [2000, 3000, 4000]);
    }

    #[test]
    fn a_screen_is_used_on_the_ui_thread_and_answers_the_driver() {
        let (queue, actions) = mpsc::channel::<Act>();
        let ui = std::thread::spawn(move || {
            let sim_world = &mut ee_sim::World::new();
            actions.recv().unwrap().run(crate::sim_world::cell(), &Default::default(), sim_world);
        });
        let ui_thread = ui.thread().id();
        let used_on = on_ui_with(
            Duration::from_secs(60),
            |_| std::thread::current().id(),
            |act| {
                queue.send(act).unwrap();
            },
        );
        assert_eq!(used_on, Some(ui_thread));
        ui.join().unwrap();
    }

    #[test]
    fn a_screen_the_driver_no_longer_waits_for_is_left_alone() {
        let sim_world = &mut ee_sim::World::new();
        let mut pending = None;
        assert_eq!(on_ui_with(Duration::ZERO, |_| panic!("used"), |act| pending = Some(act)), None::<()>);
        pending.unwrap().run(crate::sim_world::cell(), &Default::default(), sim_world);
        // the UI thread ended with the action in its queue
        assert_eq!(on_ui_with(Duration::from_secs(60), |_| (), drop), None);
    }

    #[test]
    fn the_marker_reposts_three_times() {
        let mut left = 3;
        let runs: Vec<bool> = (0..4).map(|_| marker_step(&mut left)).collect();
        assert_eq!(runs, [true, true, true, false]);
    }

    #[test]
    fn the_end_makes_its_rounds() {
        assert_eq!(done_step(1), Some(0));
        assert_eq!(done_step(0), None);
    }
}
