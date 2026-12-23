//! The cinematics and the round's dialog statements as streams over a recording round.

use super::*;
use crate::ids::UnitHandle;
use crate::scenario::fields::EeScenarioTriggerFields;
use crate::scenario::{lists::ScenarioElementKind, store::ScenarioManager};
struct Fixture {
    world: crate::World,
    id: crate::ids::ScenarioManagerId,
}
impl Default for Fixture {
    fn default() -> Self {
        let mut world = crate::World::new();
        let id = world.scenario_mut().new_manager();
        Self { world, id }
    }
}
#[derive(Default)]
struct Log {
    fixture: Fixture,
    log: Vec<Action>,
    cinematic: bool,
    mode: i32,
    players: u32,
    reenter: bool,
}
#[derive(Debug, PartialEq)]
enum Action {
    Check,
    Output(crate::world::outputs::Output),
    Restore(i32, f32),
    Unselect(u32),
    CopySelection(u32),
}
use crate::world::outputs::Output::{Cinematic as Cue, ScenarioFade};
use Action::*;
use CinematicCue::*;
impl Log {
    fn manager(&mut self) -> &mut ScenarioManager {
        self.fixture.world.scenario_mut().manager_mut(self.fixture.id).unwrap()
    }
}
impl Cinematic for Log {
    fn in_cinematic(&mut self, _: &crate::World) -> bool {
        self.log.push(Check);
        self.cinematic
    }
    fn set_in_cinematic(&mut self, enabled: bool, _: &mut crate::World) {
        self.cinematic = enabled
    }
    fn transition<R>(&mut self, step: impl FnOnce(&mut Transition<'_>) -> R, _sim_world: &mut crate::World) -> R {
        let result = step(
            &mut crate::scenario::world_views::ScenarioEdit::new(&mut self.fixture.world, None)
                .transition(self.fixture.id),
        );
        // Observe each batch exactly when the corresponding borrow ends.
        if let Some(outputs) = self.fixture.world.take_outputs() {
            for output in outputs {
                if self.reenter {
                    match &output {
                        Cue(AudioLatency(300)) => self.manager().fields.mTime = 94.,
                        Cue(HideMessages) => {
                            let cinematic = self.cinematic;
                            let manager = self.manager();
                            manager.messages.resize(2);
                            manager.messages.items[1].mFields.mIsCinematic = cinematic;
                        }
                        _ => {}
                    }
                }
                self.log.push(Action::Output(output));
            }
        }
        result
    }
    fn num_players(&mut self, _: &crate::World) -> u32 {
        self.players
    }
    fn restore_camera(&mut self, _sim_world: &mut crate::World) {
        let f = self.manager().fields;
        self.log.push(Restore(f.mSavedCameraMode, f.mSavedZoom))
    }
    fn restore_game_speed(&mut self, _sim_world: &mut crate::World) {}
    fn save_game_speed(&mut self, _: &mut crate::World) {}
    fn save_camera(&mut self, _sim_world: &mut crate::World) {
        let mode = self.mode;
        self.manager().fields.mSavedCameraMode = mode
    }
    fn unselect(&mut self, index: u32, _sim_world: &mut crate::World) {
        self.log.push(Unselect(index))
    }
    fn copy_selection(&mut self, index: u32, _sim_world: &mut crate::World) {
        self.log.push(CopySelection(index))
    }
}
#[test]
fn an_end_outside_a_cinematic_changes_nothing() {
    let sim_world = &mut crate::World::new();
    let mut l = Log::default();
    end_cinematic(&mut l, sim_world);
    assert_eq!(l.log, vec![Check]);
}

#[test]
fn the_end_delays_the_other_triggers_and_restores_the_camera() {
    let sim_world = &mut crate::World::new();
    let mut l = Log::default();
    l.manager().fields.mTime = 10_500.0;
    l.manager().fields.mCinematicStartTime = 2_000.0;
    l.manager().fields.mSavedCameraMode = 2;
    l.manager().fields.mSavedZoom = 0.5;
    l.cinematic = true;
    let mut mk = |f: EeScenarioTriggerFields| {
        let store = l.fixture.world.scenario_mut();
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
    end_cinematic(&mut l, sim_world);
    assert_eq!(
        triggers
            .iter()
            .map(|&id| l
                .fixture
                .world
                .scenario()
                .element(id)
                .unwrap()
                .as_trigger()
                .unwrap()
                .mFields
                .mConditionStartTime)
            .collect::<Vec<_>>(),
        vec![100 + 8_500 + 3_000, 100, 100]
    );
    assert!(l.manager().fields.mIsEndingCinematic);
    assert_eq!(l.manager().fields.mCinematicStartTime, 0.0);
    assert_eq!(
        l.log,
        [
            Check,
            Output(Cue(AudioLatency(100))),
            Output(Cue(HideMessages)),
            Output(Cue(Letterbox { enabled: false, duration_ms: 3000 })),
            Restore(2, 0.5)
        ]
    );
    l.log.clear();
    // A second request in the same round cannot shift timers again.
    end_cinematic(&mut l, sim_world);
    assert!(l.manager().fields.mIsEndingCinematic);
    assert_eq!(l.log, [Check]);
}
#[test]
fn dropped_messages_go_from_the_last() {
    let sim_world = &mut crate::World::new();
    let mut l = Log::default();
    l.manager().messages.resize(4);
    for (i, msg) in l.manager().messages.items.iter_mut().enumerate() {
        msg.mFields.mIsCinematic = i % 2 == 0;
        msg.mFields.mUnitID = i as u32;
    }
    start_cinematic(&mut l, sim_world);
    assert_eq!(l.manager().messages.items.iter().map(|msg| msg.mFields.mUnitID).collect::<Vec<_>>(), [0, 2]);
    let fields = l.manager().fields;
    assert_eq!(fields.mCinematicStartTime, fields.mTime);
}

#[test]
fn presentation_reentry_precedes_the_start_clock_and_message_filters() {
    let sim_world = &mut crate::World::new();
    let mut l = Log { reenter: true, ..Default::default() };
    start_cinematic(&mut l, sim_world);
    assert_eq!(l.manager().fields.mCinematicStartTime, 94.);
    assert_eq!(l.manager().messages.items.len(), 1);
    assert!(l.manager().messages.items[0].mFields.mIsCinematic);
    end_cinematic(&mut l, sim_world);
    assert!(l.manager().messages.items.is_empty());
}

#[test]
fn a_start_unselects_every_player_but_nature() {
    let sim_world = &mut crate::World::new();
    let mut l = Log { players: 3, mode: 4, ..Default::default() };
    start_cinematic(&mut l, sim_world);
    assert_eq!(
        l.log,
        [
            Check,
            Output(Cue(AudioLatency(300))),
            Output(Cue(CloseMainForm)),
            Output(Cue(StopOneShots)),
            Output(Cue(EnterControls)),
            Unselect(1),
            CopySelection(1),
            Unselect(2),
            CopySelection(2),
            Output(Cue(HideMessages)),
            Output(Cue(Letterbox { enabled: true, duration_ms: 3000 }))
        ]
    );
    l.log.clear();
    exit_cinematic(&mut l, sim_world);
    assert_eq!(
        l.log,
        [
            Output(Cue(RestoreControls)),
            Output(ScenarioFade { visible: true, duration_ms: 0 }),
            Output(Cue(StopOneShots))
        ]
    );
    assert_eq!(l.manager().fields.mSavedCameraMode, 4);
}

fn published_player(
    world: &mut crate::World,
    player: &mut crate::world::Player,
) -> crate::world::view_tests::FakeWorld {
    let mut scene = crate::world::view_tests::FakeWorld::default();
    scene.rts.mPlayers[1] = world.name_player(player).raw();
    scene.rts.mNumPlayers = 2;
    scene
}

#[test]
fn a_human_plays_unless_observing() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
    let id = crate::ids::PlayerId::new(1).unwrap();
    let scene = published_player(&mut world, &mut player);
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

#[test]
fn deferred_end_rearms_the_effect_without_starting_the_transition() {
    let sim_world = &mut crate::World::new();
    let mut log = Log { cinematic: true, ..Default::default() };
    let id = log.fixture.world.scenario_mut().new_element(ScenarioElementKind::Effects);
    let m = log.manager();
    m.lists.list_mut(ScenarioElementKind::Effects).push(id);
    m.timed.add(0, 10, true);
    m.timed.entries[0].mHasRun = true;
    end_after_dialogue(&mut log, Some(id), sim_world);
    assert!(!log.manager().timed.entries[0].mHasRun);
    assert!(log.log.is_empty());
}

#[test]
fn cinematic_cleanup_uses_published_wonders_and_preserves_other_messages() {
    let mut fixture = Fixture::default();
    let world = &mut fixture.world;
    let (unit, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut player = Box::new(crate::world::Player::new());
    player.lists.get_or_insert_with(Default::default).wonders.push(crate::ids::UnitHandle::from_u64(handle).unwrap());
    let scene = published_player(world, &mut player);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let (other, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut unpublished = Box::new(crate::world::Player::new());
    unpublished
        .lists
        .get_or_insert_with(Default::default)
        .wonders
        .push(crate::ids::UnitHandle::from_u64(second).unwrap());
    world.set_player(crate::ids::PlayerId::new(16).unwrap(), unpublished);
    let m = world.scenario_mut().manager_mut(fixture.id).unwrap();
    m.fields.mCinematicStartTime = 50.;
    m.messages.resize(2);
    m.messages.items[1].mFields.mIsCinematic = true;
    let header = scene.publish_in(world);
    crate::scenario::world_views::ScenarioEdit::new(world, Some(header)).transition(fixture.id).finish_messages(13);
    let m = world.scenario().manager(fixture.id).unwrap();
    assert_eq!(m.fields.mCinematicStartTime, 0.);
    assert_eq!(m.messages.items.len(), 1);
    assert_eq!(world.units().get(unit).unwrap().complex.mCloaked, 13);
    assert_eq!(world.units().get(other).unwrap().complex.mCloaked, 0);

    world.scenario_mut().manager_mut(fixture.id).unwrap().fields.mTime = 7.;
    end_offline(world, fixture.id);
    end_offline(world, fixture.id);
    assert_eq!(world.units().get(unit).unwrap().complex.mCloaked, 20);
    assert_eq!(world.units().get(other).unwrap().complex.mCloaked, 7);
}

#[test]
fn selection_copy_resumes_the_original_pair_and_reads_fresh_members() {
    use crate::world::{Player, Unit};
    let Fixture { mut world, id } = Fixture::default();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    world.initialize_player_groups(slot);
    let links = &world.player(slot).unwrap().objects;
    let (active, selected) = (
        links.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw),
        links.mSelectedGroup.map_or(0, crate::ids::GroupId::to_raw),
    );
    let (old, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    world.groups_mut().get_raw_mut(selected).unwrap().units.push(UnitHandle::from_u64(handle).unwrap());
    let mut pending = None;
    assert!(Transition::new(&mut world, id, None).copy_selection(1, &mut pending).is_some());
    assert!(pending.is_some());
    // The last holder stays readable until the deferred destructor removes it.
    assert_eq!(world.units().holders(old), Some(1));

    // The final release retired the unit and replaced the seat. Finish
    // the already selected pair, reading the source after that callback.
    world.units_mut().remove(old);
    let (added, member) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    world.groups_mut().get_raw_mut(active).unwrap().units.push(UnitHandle::from_u64(member).unwrap());
    let _previous = world.set_player(slot, Box::new(Player::new()));
    world.initialize_player_groups(slot);
    assert!(Transition::new(&mut world, id, None).copy_selection(1, &mut pending).is_none());
    assert!(pending.is_none());
    assert_eq!(world.groups().get_raw(selected).unwrap().units, UnitHandle::known([member]));
    assert_eq!(world.units().holders(added), Some(2));
    let next = world.player(slot).unwrap().objects.mSelectedGroup.map_or(0, crate::ids::GroupId::to_raw);
    assert!(world.groups().get_raw(next).unwrap().units.is_empty());
}
