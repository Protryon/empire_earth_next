//! The cinematics and the round's dialog statements as streams over a recording round.

use super::*;
use crate::scenario::fields::EeScenarioTriggerFields;
use crate::scenario::{
    lists::ScenarioElementKind,
    store::{ScenarioManager, ScenarioStore},
};
struct Fixture {
    store: ScenarioStore,
    id: crate::ids::ScenarioManagerId,
}
impl Default for Fixture {
    fn default() -> Self {
        let mut store = ScenarioStore::new();
        let id = store.new_manager();
        Self { store, id }
    }
}
#[derive(Default)]
struct Log {
    fixture: Fixture,
    log: Vec<Action>,
    cinematic: bool,
    mode: i32,
    players: u32,
}
#[derive(Debug, PartialEq)]
enum Action {
    Check,
    Latency(u32),
    Restore(i32, f32),
    Unselect(u32),
    CopySelection(u32),
    Stop,
}
use Action::*;
impl Log {
    fn manager(&mut self) -> &mut ScenarioManager {
        self.fixture.store.manager_mut(self.fixture.id).unwrap()
    }
}
impl Cinematic for Log {
    fn in_cinematic(&mut self) -> bool {
        self.log.push(Check);
        self.cinematic
    }
    fn set_in_cinematic(&mut self, enabled: bool) {
        self.cinematic = enabled
    }
    fn latency(&mut self, ms: u32) {
        self.log.push(Latency(ms))
    }
    fn delay_timers(&mut self, shift: i32) {
        delay_timers(&mut self.fixture.store, self.fixture.id, shift);
    }
    fn post_hide(&mut self) {}
    fn num_players(&mut self) -> u32 {
        self.players
    }
    fn delay_wonders(&mut self, _index: u32, _elapsed: i32) {}
    fn letterbox_out(&mut self) {}
    fn restore_camera(&mut self) {
        let f = self.manager().fields;
        self.log.push(Restore(f.mSavedCameraMode, f.mSavedZoom))
    }
    fn restore_game_speed(&mut self) {}
    fn form_ui_state(&mut self, _state: u32) {}
    fn form_cursor_lock(&mut self, _lock: bool) {}
    fn mouse_pointer(&mut self, _cursor: i32) {}
    fn mouse_center(&mut self) {}
    fn fade_in(&mut self) {}
    fn stop_sounds(&mut self) {
        self.log.push(Stop)
    }
    fn save_game_speed(&mut self) {}
    fn close_main_form(&mut self) {}
    fn save_camera(&mut self) {
        let mode = self.mode;
        self.manager().fields.mSavedCameraMode = mode
    }
    fn unselect(&mut self, index: u32) {
        self.log.push(Unselect(index))
    }
    fn copy_selection(&mut self, index: u32) {
        self.log.push(CopySelection(index))
    }
    fn letterbox_in(&mut self) {}
}
impl ManagerState for Log {
    fn edit_manager<R>(&mut self, edit: impl FnOnce(&mut ScenarioManager) -> R) -> R {
        edit(self.manager())
    }
}

#[test]
fn an_end_outside_a_cinematic_changes_nothing() {
    let mut l = Log::default();
    end_cinematic(&mut l);
    assert_eq!(l.log, vec![Check]);
}

#[test]
fn the_end_delays_the_other_triggers_and_restores_the_camera() {
    let mut l = Log::default();
    l.manager().fields.mTime = 10_500.0;
    l.manager().fields.mCinematicStartTime = 2_000.0;
    l.manager().fields.mSavedCameraMode = 2;
    l.manager().fields.mSavedZoom = 0.5;
    l.cinematic = true;
    let mut mk = |f: EeScenarioTriggerFields| {
        let store = &mut l.fixture.store;
        let id = store.new_element(ScenarioElementKind::Triggers);
        store.element_mut(id).unwrap().as_trigger_mut().unwrap().mFields = f;
        id
    };
    let triggers = vec![
        mk(EeScenarioTriggerFields { mConditionDuration: 5, mConditionStartTime: 100, ..Default::default() }),
        mk(EeScenarioTriggerFields {
            mConditionDuration: 5,
            mConditionStartTime: 100,
            mIsInCinematic: true,
            ..Default::default()
        }),
        mk(EeScenarioTriggerFields { mConditionDuration: 0, mConditionStartTime: 100, ..Default::default() }),
    ];
    l.manager().lists.list_mut(ScenarioElementKind::Triggers).extend_from_slice(&triggers);
    l.manager().timed.add(0, 9_000, false);
    l.manager().timed.add(1, 9_000, true);
    end_cinematic(&mut l);
    assert_eq!(
        triggers
            .iter()
            .map(|&id| l.fixture.store.element(id).unwrap().as_trigger().unwrap().mFields.mConditionStartTime)
            .collect::<Vec<_>>(),
        vec![100 + 8_500 + 3_000, 100, 100]
    );
    assert!(l.manager().fields.mIsEndingCinematic);
    assert_eq!(l.manager().fields.mCinematicStartTime, 0.0);
    assert_eq!(l.log, [Check, Latency(100), Restore(2, 0.5)]);
}
#[test]
fn dropped_messages_go_from_the_last() {
    let mut l = Log::default();
    l.manager().messages.resize(4);
    for (i, msg) in l.manager().messages.items.iter_mut().enumerate() {
        msg.mFields.mIsCinematic = i % 2 == 0;
        msg.mFields.mUnitID = i as u32;
    }
    start_cinematic(&mut l);
    assert_eq!(l.manager().messages.items.iter().map(|msg| msg.mFields.mUnitID).collect::<Vec<_>>(), [0, 2]);
    let fields = l.manager().fields;
    assert_eq!(fields.mCinematicStartTime, fields.mTime);
}

#[test]
fn a_start_unselects_every_player_but_nature() {
    let mut l = Log { players: 3, mode: 4, ..Default::default() };
    start_cinematic(&mut l);
    assert!(l.log.ends_with(&[Unselect(1), CopySelection(1), Unselect(2), CopySelection(2)]));
    assert_eq!(l.manager().fields.mSavedCameraMode, 4);
}

#[test]
fn a_human_plays_unless_observing() {
    let mut world = crate::World::new();
    let mut scene = crate::world::view_tests::FakeWorld::default();
    let mut player = Box::new(crate::world::Player::new());
    player.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
    let id = crate::ids::PlayerId::new(1).unwrap();
    scene.rts.mPlayers[1] = player.as_handle() as *mut _;
    scene.rts.mNumPlayers = 2;
    let view = crate::world::WorldView::fixture(&scene);
    assert!(!human_playing(&world, view));
    world.set_player(id, player);
    assert!(human_playing(&world, view));
    world.player_mut(id).unwrap().rts.mObserverMode = true;
    assert!(!human_playing(&world, view));
    world.player_mut(id).unwrap().rts.mObserverMode = false;
    let _removed = world.take_player(id);
    assert!(!human_playing(&world, view));
}
