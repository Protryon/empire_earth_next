//! The action queue against the real C++: a scratch driver (`build/sc13/act_driver.cpp`) ran the unmodified
//! `EEUserInterface.cpp`'s `PostAction`, `ProcessActions`, `Undo`, `Redo` and `ClearQueue` over fake actions, the UI
//! copy lock and the world's write lock, on 2,000 cases of one operation each. `golden_actions.txt` is the host log of
//! the 599 that remain without the undo and redo lists: per case the operation, then the host calls `op action answer`
//! (actions by the driver's numbers). Cut from it are the undo and redo cases, the clearing of those two lists, the
//! question whether an action can be undone, and every action whose answer was yes, as the lists held those and their
//! releases depended on them. The replay runs the operations on one `Actions` over a host that checks every call
//! against the log and gives its answer.

use super::*;
use crate::commands::game_actions::ActionKind;
use crate::editor::editor_actions::{PaintRef, SePaintKind};
use crate::gamecpp::game_actions_cpp_host::GameAction;
use ee_sim::ids::TechnologyId;

/// The trace names the actions by number: here one stands for the action. Its poster's reference is the number given
/// to the queue, and its release the queue's end of it.
type Action = usize;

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
    type Action = Action;
    fn lobby(&mut self, _: LobbyTransition, _sim_world: &ee_sim::World) {
        panic!("unexpected lobby transition in the toolkit replay");
    }
    fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _sim_world: &mut ee_sim::World) {
        panic!("unexpected HUD event in the toolkit replay");
    }
    fn run(&mut self, action: &mut Action, _: &SharedWorld, _: &mut ee_sim::World) {
        self.call(EE_SCREENS_ACTION_RUN, *action);
    }
    fn finish(&mut self, action: Action, _: &mut ee_sim::World) {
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
            "post" => {
                let action = words[3].parse().unwrap();
                h.call(EE_SCREENS_ACTION_REFERENCE, action);
                actions.post(action);
            }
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
    type Action = Action;
    fn lobby(&mut self, action: LobbyTransition, _sim_world: &ee_sim::World) {
        self.2.push((self.0.len(), action));
    }
    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, _sim_world: &mut ee_sim::World) {
        self.3.push(session.camera.free());
        self.1.push((self.0.len(), action));
    }
    fn run(&mut self, action: &mut Action, session: &SharedWorld, _: &mut ee_sim::World) {
        self.3.push(session.camera.free());
        self.call(EE_SCREENS_ACTION_RUN, *action);
    }
    fn finish(&mut self, action: Action, _: &mut ee_sim::World) {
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
        actions.post(5);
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
    actions.post(9);
    actions.post_minimap(drag);
    assert_eq!(actions.queue.lock().unwrap().len(), 3);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(
        h.0,
        [
            (EE_SCREENS_ACTION_LOCK, 0),
            (EE_SCREENS_ACTION_RUN, 9),
            (EE_SCREENS_ACTION_DEREFERENCE, 9),
            (EE_SCREENS_ACTION_UNLOCK, 0)
        ]
    );
    assert_eq!(h.1, [(1, order), (3, drag)]);
    actions.post_minimap(order);
    actions.clear(&mut h, sim_world);
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(h.1.len(), 2);
    assert_eq!(h.0.len(), 4);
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
struct Kinds(Vec<ActionKind>);
impl ActionHost for Kinds {
    type Action = GameAction;
    fn lobby(&mut self, _: LobbyTransition, _sim_world: &ee_sim::World) {
        unreachable!()
    }
    fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _sim_world: &mut ee_sim::World) {
        unreachable!()
    }
    fn run(&mut self, action: &mut GameAction, _: &SharedWorld, _: &mut ee_sim::World) {
        self.0.push(action.kind);
    }
    fn finish(&mut self, action: GameAction, sim_world: &mut ee_sim::World) {
        action.finish(sim_world);
    }
    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        run(self);
    }
}

/// The queue alone has what was posted, and it is gone after its run or when the queue is cleared.
#[test]
fn a_posted_action_is_the_queues_until_run_or_cancellation() {
    let sim_world = &mut ee_sim::World::new();
    for run in [false, true] {
        let actions = Actions::new();
        let mut host = Kinds::default();
        let paint = PaintRef::new(SePaintKind::Bulldozer);
        actions.post(GameAction::paint(&paint));
        assert_eq!(paint.holders(), 2);
        if run {
            actions.process(&mut host, crate::sim_world::cell(), &Default::default(), &mut released());
        } else {
            actions.clear(&mut host, sim_world);
        }
        assert_eq!(host.0, vec![ActionKind::EditorPaint; usize::from(run)]);
        assert_eq!(paint.holders(), 1);
    }
}

/// Any thread may post. The action is complete when it is posted, and its maker cannot reach it any more.
#[test]
fn an_action_from_another_thread_runs_as_it_was_posted() {
    let actions = Actions::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            actions
                .post(GameAction::new_with(ActionKind::Build, |build| build.technology = Some(TechnologyId::new(37))))
        });
    });
    let Some(Pending::Action(build)) = actions.pop() else { panic!() };
    assert_eq!((build.kind, build.technology), (ActionKind::Build, Some(TechnologyId::new(37))));
}

/// The largest batch of the full record had 13 actions, one of them queued twice.
#[test]
fn a_large_batch_runs_in_order_and_releases_each_action_after_its_run() {
    let actions = Actions::new();
    let mut h = Record::default();
    let queued: Vec<Action> = (1..=12).chain([4]).collect();
    queued.iter().for_each(|&action| actions.post(action));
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
        type Action = Action;
        fn lobby(&mut self, _: LobbyTransition, _: &ee_sim::World) {}
        fn minimap(&mut self, _: MinimapAction, _: &SharedWorld, _: &mut ee_sim::World) {}
        fn run(&mut self, action: &mut Action, _: &SharedWorld, _: &mut ee_sim::World) {
            self.0.push(("run", *action));
        }
        fn finish(&mut self, action: Action, _: &mut ee_sim::World) {
            self.0.push(("finish", action));
        }
        fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
            self.0.push(("lock", 0));
            run(self);
            self.0.push(("unlock", 0));
        }
        fn needs_preparation(&mut self, action: &Action) -> bool {
            *action == WAITS
        }
        fn prepare(&mut self, action: &Action, world: &mut ReleasedWorld<'_>) {
            // The nested access was a panic.
            world.command(|_| self.0.push(("prepare", *action)));
        }
    }
    let actions = Actions::new();
    let mut h = Host::default();
    for action in [5, WAITS, 7] {
        actions.post(action);
    }
    actions.process(&mut h, crate::sim_world::cell(), &Default::default(), &mut released());
    assert_eq!(
        h.0,
        [
            ("lock", 0),
            ("run", 5),
            ("finish", 5),
            ("unlock", 0),
            ("prepare", WAITS),
            ("lock", 0),
            ("run", WAITS),
            ("finish", WAITS),
            ("run", 7),
            ("finish", 7),
            ("unlock", 0)
        ]
    );
}

fn released() -> ReleasedWorld<'static> {
    ReleasedWorld::new(crate::sim_world::cell())
}
