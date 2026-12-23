//! The action queue against the real C++: a scratch driver (`build/sc13/act_driver.cpp`) ran the unmodified
//! `EEUserInterface.cpp`'s `PostAction`, `ProcessActions`, `Undo`, `Redo` and `ClearQueue` over fake actions, the UI
//! copy lock and the world's write lock, on 2,000 cases of one operation each. `golden_actions.txt` is the host log of
//! the 599 that remain without the undo and redo lists: per case the operation, then the host calls `op action answer`
//! (actions by the driver's numbers). Cut from it are the undo and redo cases, the clearing of those two lists, the
//! question whether an action can be undone, and every action whose answer was yes, as the lists held those and their
//! releases depended on them. The replay runs the operations on one `Actions` over a host that checks every call
//! against the log and gives its answer.

use super::*;

// Numeric calls are confined to the original trace format.
const EE_SCREENS_ACTION_REFERENCE: u32 = 0;
const EE_SCREENS_ACTION_DEREFERENCE: u32 = 1;
const EE_SCREENS_ACTION_RUN: u32 = 2;
const EE_SCREENS_ACTION_LOCK: u32 = 5;
const EE_SCREENS_ACTION_UNLOCK: u32 = 6;

const GOLDEN: &str = include_str!("../golden_actions.txt");

/// A case: its operation and the host calls.
type Case = (&'static str, Vec<[u32; 3]>);

struct Replay<'a> {
    calls: std::slice::Iter<'a, [u32; 3]>,
    case: &'a str,
}

impl ActionHost for Replay<'_> {
    fn lobby(&mut self, _: LobbyTransition, _sim_world: &ee_sim::World) {
        panic!("unexpected lobby transition in the toolkit replay");
    }
    fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _sim_world: &mut ee_sim::World) {
        panic!("unexpected HUD event in the toolkit replay");
    }
    fn run(&mut self, action: Action, _: &SharedWorld, _: &mut ee_sim::World) {
        self.call(EE_SCREENS_ACTION_RUN, action);
    }
    fn retain(&mut self, action: Action) {
        self.call(EE_SCREENS_ACTION_REFERENCE, action);
    }
    fn release(&mut self, action: Action, _: &mut ee_sim::World) {
        self.call(EE_SCREENS_ACTION_DEREFERENCE, action);
    }
    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        self.call(EE_SCREENS_ACTION_LOCK, 0);
        run(self);
        self.call(EE_SCREENS_ACTION_UNLOCK, 0);
    }
}

impl Replay<'_> {
    fn call(&mut self, op: u32, action: Action) -> u32 {
        let want = self.calls.next().unwrap_or_else(|| panic!("{}: an extra call {op} {action}", self.case));
        assert_eq!([op, action as u32], want[..2], "{}", self.case);
        want[2]
    }
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let mut cases: Vec<Case> = Vec::new();
    for line in GOLDEN.lines() {
        if let Some(call) = line.strip_prefix(' ') {
            let v: Vec<u32> = call.split(' ').map(|x| x.parse().unwrap()).collect();
            cases.last_mut().unwrap().1.push([v[0], v[1], v[2]]);
        } else {
            cases.push((line, Vec::new()));
        }
    }
    assert_eq!(cases.len(), 599);
    let actions = Actions::new();
    for (header, calls) in &cases {
        let words: Vec<&str> = header.split(' ').collect();
        let mut h = Replay { calls: calls.iter(), case: header };
        match words[2] {
            "post" => actions.post(&mut h, words[3].parse().unwrap()),
            "none" => {}
            "process" => actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released()),
            "clear" => actions.clear(&mut h, sim_world),
            other => panic!("{other}"),
        }
        assert!(h.calls.next().is_none(), "{header}: calls left");
    }
}

/// A host that records the calls.
#[derive(Default)]
struct Record(Vec<(u32, Action)>, Vec<(usize, MinimapAction)>, Vec<(usize, LobbyTransition)>, Vec<bool>);

impl ActionHost for Record {
    fn lobby(&mut self, action: LobbyTransition, _sim_world: &ee_sim::World) {
        self.2.push((self.0.len(), action));
    }
    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, _sim_world: &mut ee_sim::World) {
        self.3.push(session.camera.free());
        self.1.push((self.0.len(), action));
    }
    fn run(&mut self, action: Action, session: &SharedWorld, _: &mut ee_sim::World) {
        self.3.push(session.camera.free());
        self.call(EE_SCREENS_ACTION_RUN, action);
    }
    fn retain(&mut self, action: Action) {
        self.call(EE_SCREENS_ACTION_REFERENCE, action);
    }
    fn release(&mut self, action: Action, _: &mut ee_sim::World) {
        self.call(EE_SCREENS_ACTION_DEREFERENCE, action);
    }
    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        self.call(EE_SCREENS_ACTION_LOCK, 0);
        run(self);
        self.call(EE_SCREENS_ACTION_UNLOCK, 0);
    }
}

impl Record {
    fn call(&mut self, op: u32, action: Action) {
        self.0.push((op, action));
    }
}

#[test]
fn minimap_and_game_actions_read_the_dispatch_session() {
    let actions = Actions::new();
    let mut host = Record::default();
    let first = SharedWorld::default();
    let second = SharedWorld::default();
    second.camera.set_free(true);
    for session in [&first, &second] {
        actions.post_minimap(MinimapAction::Camera(Ge2DPoint { x: 1., y: 2. }));
        actions.post(&mut host, 5);
        actions.process(&mut host, crate::sim_world::cell(), session, &mut released());
    }
    assert_eq!(host.3, [false, false, true, true]);
}

#[test]
fn nothing_queued_takes_no_lock() {
    let sim_world = &mut ee_sim::World::new();
    let actions = Actions::new();
    let mut h = Record::default();
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert!(h.0.is_empty());
}

#[test]
fn minimap_input_keeps_each_point_in_queue_order_under_the_game_lock() {
    let sim_world = &mut ee_sim::World::new();
    let actions = Actions::new();
    let mut h = Record::default();
    let order = MinimapAction::Order { point: Ge2DPoint { x: 5.0, y: 7.0 }, modifiers: 3 };
    let drag = MinimapAction::Camera(Ge2DPoint { x: 11.0, y: 19.0 });
    actions.post_minimap(order);
    actions.post(&mut h, 9);
    actions.post_minimap(drag);
    assert_eq!(actions.queue.lock().unwrap().len(), 3);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(
        h.0,
        [
            (EE_SCREENS_ACTION_REFERENCE, 9),
            (EE_SCREENS_ACTION_LOCK, 0),
            (EE_SCREENS_ACTION_RUN, 9),
            (EE_SCREENS_ACTION_DEREFERENCE, 9),
            (EE_SCREENS_ACTION_UNLOCK, 0)
        ]
    );
    assert_eq!(h.1, [(2, order), (4, drag)]);
    actions.post_minimap(order);
    actions.clear(&mut h, sim_world);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(h.1.len(), 2);
    assert_eq!(h.0.len(), 5);
}

#[test]
fn transferred_save_action_is_released_once_even_if_never_run() {
    let sim_world = &mut ee_sim::World::new();
    use crate::gamecpp::game_actions_cpp_host::{with_fields, GameAction};
    let actions = Actions::new();
    let mut host = Record::default();
    let save = || GameAction::new(crate::commands::game_actions::ActionKind::SaveGame);
    let canceled = save();
    let canceled_id = canceled.handle();
    actions.post_owned(canceled);
    actions.clear(&mut host, sim_world);
    assert!(host.0.is_empty());
    assert!(with_fields(canceled_id, |_| ()).is_none());
    let accepted = save();
    let accepted_id = accepted.handle();
    actions.post_owned(accepted);
    actions.process(&mut host, crate::sim_world::cell(), &Default::default(), &mut released());
    assert!(with_fields(accepted_id, |_| ()).is_none());
    assert!(host.0.contains(&(EE_SCREENS_ACTION_RUN, accepted_id)));
    assert!(!host.0.iter().any(|(op, _)| matches!(*op, EE_SCREENS_ACTION_REFERENCE | EE_SCREENS_ACTION_DEREFERENCE)));
}

#[test]
fn lobby_transitions_run_in_order_and_are_cancellable_without_reference_counts() {
    let sim_world = &mut ee_sim::World::new();
    let actions = Actions::new();
    let mut h = Record::default();
    actions.post_lobby(LobbyTransition::Open);
    actions.post_lobby(LobbyTransition::StartHostedGame);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(h.0, [(EE_SCREENS_ACTION_LOCK, 0), (EE_SCREENS_ACTION_UNLOCK, 0)]);
    assert_eq!(h.2, [(1, LobbyTransition::Open), (1, LobbyTransition::StartHostedGame)]);
    actions.post_lobby(LobbyTransition::ReturnFromGame);
    actions.clear(&mut h, sim_world);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(h.2.len(), 2);
    assert_eq!(h.0.len(), 2);
}

#[test]
fn clearing_a_pending_editor_step_disconnects_its_reply_without_dispatch() {
    let sim_world = &mut ee_sim::World::new();
    use crate::sim_driver::sed_run::Act;
    use std::sync::{mpsc, Arc};
    let actions = Actions::new();
    let waiting = Arc::new(());
    let (reply, result) = mpsc::channel();
    actions.post_sim(Act::Step { words: vec!["form".into()], reply, waiting: Arc::downgrade(&waiting) });
    let mut h = Record::default();
    actions.clear(&mut h, sim_world);
    assert_eq!(result.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert!(h.0.is_empty());
}

/// A host over the game's own actions, which records the kind of each that ran.
#[derive(Default)]
struct Registered {
    runs: Vec<crate::commands::game_actions::ActionKind>,
}
impl ActionHost for Registered {
    fn lobby(&mut self, _: LobbyTransition, _sim_world: &ee_sim::World) {
        unreachable!()
    }
    fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _sim_world: &mut ee_sim::World) {
        unreachable!()
    }
    fn run(&mut self, action: Action, _: &SharedWorld, _: &mut ee_sim::World) {
        let kind = crate::gamecpp::game_actions_cpp_host::with_fields(action, |f| f.mKind);
        self.runs.push(kind.expect("a live action"));
    }
    fn retain(&mut self, action: Action) {
        crate::gamecpp::game_actions_cpp_host::retain(action);
    }
    fn release(&mut self, action: Action, sim_world: &mut ee_sim::World) {
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
    }
    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        run(self);
    }
}

#[test]
fn posted_pause_survives_the_poster_until_run_or_cancellation() {
    let sim_world = &mut ee_sim::World::new();
    use crate::commands::game_actions::ActionKind;
    use crate::gamecpp::game_actions_cpp_host::{ga_new, release, with_fields};
    for run in [false, true] {
        let actions = Actions::new();
        let mut host = Registered::default();
        let pause = ga_new(ActionKind::Pause);
        actions.post(&mut host, pause);
        release(pause, sim_world);
        assert!(with_fields(pause, |_| ()).is_some());
        if run {
            actions.process(&mut host, crate::sim_world::cell(), &Default::default(), &mut released());
        } else {
            actions.clear(&mut host, sim_world);
        }
        assert_eq!(host.runs, vec![ActionKind::Pause; usize::from(run)]);
        assert!(with_fields(pause, |_| ()).is_none());
    }
}

/// The edge scroll of the editor's form: one action, kept by its owner and posted again each time.
#[test]
fn an_action_its_owner_keeps_runs_each_time_it_is_posted() {
    use crate::commands::game_actions::ActionKind;
    use crate::gamecpp::game_actions_cpp_host::{ga_new, release, with_fields};
    let sim_world = &mut ee_sim::World::new();
    let actions = Actions::new();
    let mut host = Registered::default();
    let scroll = ga_new(ActionKind::Scroll);
    for runs in 1..=3 {
        actions.post(&mut host, scroll);
        actions.process(&mut host, crate::sim_world::cell(), &Default::default(), &mut released());
        assert_eq!(host.runs, vec![ActionKind::Scroll; runs]);
        assert!(with_fields(scroll, |_| ()).is_some());
    }
    release(scroll, sim_world);
    assert!(with_fields(scroll, |_| ()).is_none());
}

/// The largest batch of the full record had 13 actions, one of them queued twice.
#[test]
fn a_large_batch_runs_in_order_and_releases_each_action_after_its_run() {
    let actions = Actions::new();
    let mut h = Record::default();
    let queued: Vec<Action> = (1..=12).chain([4]).collect();
    queued.iter().for_each(|&action| actions.post(&mut h, action));
    h.0.clear();
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    let mut want = vec![(EE_SCREENS_ACTION_LOCK, 0)];
    want.extend(queued.iter().flat_map(|&a| [(EE_SCREENS_ACTION_RUN, a), (EE_SCREENS_ACTION_DEREFERENCE, a)]));
    want.push((EE_SCREENS_ACTION_UNLOCK, 0));
    assert_eq!(h.0, want);
}

/// A finished migration plays the ticks that are owed before it chooses a host, and each tick takes the World. It
/// aborted the game while the whole batch held it.
#[test]
fn an_action_is_prepared_with_the_world_let_go_and_keeps_its_place() {
    const WAITS: Action = 6;
    #[derive(Default)]
    struct Host(Vec<(&'static str, Action)>);
    impl ActionHost for Host {
        fn lobby(&mut self, _: LobbyTransition, _: &ee_sim::World) {}
        fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _: &mut ee_sim::World) {}
        fn run(&mut self, action: Action, _: &SharedWorld, _: &mut ee_sim::World) {
            self.0.push(("run", action));
        }
        fn retain(&mut self, _: Action) {}
        fn release(&mut self, action: Action, _: &mut ee_sim::World) {
            self.0.push(("release", action));
        }
        fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
            self.0.push(("lock", 0));
            run(self);
            self.0.push(("unlock", 0));
        }
        fn needs_preparation(&mut self, action: Action) -> bool {
            action == WAITS
        }
        fn prepare(&mut self, action: Action, world: &mut ReleasedWorld<'_>) {
            // The nested access was a panic.
            world.command(|_| self.0.push(("prepare", action)));
        }
    }
    let actions = Actions::new();
    let mut h = Host::default();
    for action in [5, WAITS, 7] {
        actions.post(&mut h, action);
    }
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(
        h.0,
        [
            ("lock", 0),
            ("run", 5),
            ("release", 5),
            ("unlock", 0),
            ("prepare", WAITS),
            ("lock", 0),
            ("run", WAITS),
            ("release", WAITS),
            ("run", 7),
            ("release", 7),
            ("unlock", 0)
        ]
    );
}

fn released() -> ReleasedWorld<'static> {
    ReleasedWorld::new(crate::sim_world::cell())
}
