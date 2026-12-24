//! Player and environment changes executed by scenario effects.
use super::effect_types::TriggerChange;
use super::fields::EeScenarioTriggerFields;
use crate::ids::PlayerId;
use crate::world::{view::Header, WorldView};

pub trait PlayerEffects {
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerId>;
    fn player_observer(&mut self, player: PlayerId, sim_world: &crate::World) -> bool;
    fn player_result(&mut self, player: PlayerId, won: bool, sim_world: &mut crate::World);
    fn set_computer_active(&mut self, player: PlayerId, active: bool, sim_world: &mut crate::World);
    fn set_stance(&mut self, players: [PlayerId; 2], stance: u32, sim_world: &mut crate::World);
    // The original's computer player overrode EEPlayer::NoticeTargetPlayer: its attack groups against `other` left the
    // fight. Nothing does that here yet (docs/progress/base-class-calls.md).
    fn notice_target(&mut self, _player: PlayerId, _other: PlayerId) {}
    fn fade_screen(&mut self, visible: bool, sim_world: &mut crate::World);
    fn change_roster(&mut self, players: &[PlayerId], change: RosterChange, sim_world: &mut crate::World);
    fn change_trigger(&mut self, trigger: u32, changes: &[TriggerChange], sim_world: &mut crate::World);
    fn set_time_of_day(&mut self, hour: f32, sim_world: &mut crate::World);
    fn set_time_of_day_running(&mut self, enabled: bool, sim_world: &mut crate::World);
    fn set_game_speed(&mut self, speed: f32, sim_world: &mut crate::World);
    fn set_ambient_weather(&mut self, enabled: bool, sim_world: &mut crate::World);
}

#[derive(Clone, Copy)]
pub enum RosterChange {
    Visibility(bool),
    CivPoints(u32),
}

impl RosterChange {
    /// Ordinary visibility changes share the roster edit. Consume the slot
    /// before yielding for a redraw or a civilization award, even when an
    /// offline session retains the output queue between edits.
    fn advance(
        self,
        mut edit: super::world_views::ScenarioEdit<'_, '_>,
        header: Option<Header>,
        players: &mut &[PlayerId],
    ) -> bool {
        while let Some((&player, rest)) = players.split_first() {
            *players = rest;
            if edit.roster_slot(player).is_none() {
                continue;
            }
            match self {
                Self::Visibility(enabled) => {
                    let current = header.is_some_and(|header| is_current(header.of(edit.world()), player));
                    edit.visibility(player, enabled, current);
                    if edit.has_outputs() {
                        break;
                    }
                }
                Self::CivPoints(points) => {
                    edit.award_points(player, points);
                    return true;
                }
            }
        }
        false
    }
}

pub(super) fn change_trigger_in(
    store: &mut super::store::ScenarioStore,
    manager: crate::ids::ScenarioManagerId,
    index: u32,
    changes: &[TriggerChange],
) -> bool {
    use super::lists::ScenarioElementKind::Triggers;
    let id = store.manager(manager).and_then(|m| m.lists.list(Triggers).get(index as usize)).copied();
    let Some(trigger) = id.and_then(|id| store.element_mut(id)).and_then(|e| e.as_trigger_mut()) else {
        return false;
    };
    for &change in changes {
        apply_trigger(&mut trigger.fields, change);
    }
    true
}

fn apply_trigger(fields: &mut EeScenarioTriggerFields, change: TriggerChange) {
    match change {
        TriggerChange::ResetTimer => fields.condition_start_time = 0,
        TriggerChange::SetOn(on) => fields.is_on = on,
        TriggerChange::SetFired(fired) => fields.has_fired = fired,
    }
}

fn finish_player(
    won: bool,
    commit: impl FnOnce(i32) -> Option<crate::ids::PlayerHandle>,
    notify: impl FnOnce(crate::ids::PlayerHandle),
) {
    if let Some(handle) = commit(if won { 1 } else { 2 }) {
        notify(handle);
    }
}

fn is_current(view: WorldView<'_>, player: PlayerId) -> bool {
    // The old comparison is by identity, including when both slots are empty.
    view.player_key(player.index()) == view.current_player_key()
}

/// Rotate the original light vectors in order, retaining the game's
/// single-precision constants at each step.
pub fn daylight(hour: f32) -> (ee_base::math::types::GeVector, ee_base::math::types::GeVector) {
    use ee_base::math::{
        transform::RotationOrder,
        types::{GeTransformation, GeVector},
    };
    let mut turn = GeTransformation::IDENTITY;
    turn.set_orientation(RotationOrder::Ypr, 0., 0., hour * std::f32::consts::TAU);
    let sun = turn.apply_vector(GeVector::new(-1., 0., 0.));
    let moon = GeVector::new(-sun.x, -sun.y, -sun.z);
    turn.set_orientation(RotationOrder::Ypr, 0., 0.62831855, 0.);
    let sun = turn.apply_vector(sun);
    let moon = turn.apply_vector(moon);
    turn.set_orientation(RotationOrder::Ypr, std::f32::consts::FRAC_PI_4, 0., 0.);
    (turn.apply_vector(sun), turn.apply_vector(moon))
}

#[cfg(test)]
#[test]
fn daylight_keeps_opposite_directions_across_the_full_day() {
    for hour in [0., 0.25, 0.5, 0.75, 1.] {
        let (sun, moon) = daylight(hour);
        assert_eq!([sun.x, sun.y, sun.z], [-moon.x, -moon.y, -moon.z]);
    }
}

#[test]
fn daylight_requires_the_scene_of_its_world_and_the_published_clock() {
    use super::world_views::ScenarioEdit;
    let mut world = crate::World::new();
    let mut other = crate::World::new();
    let session = world.shared.clone();
    let header = Some(crate::world::view_tests::FakeWorld::default().publish_in(&mut world));
    ScenarioEdit::new(&mut world, header).set_daylight_running(&session, true);
    assert!(!world.saved_physics().time_of_day_runs);
    world.publish_clock();
    other.publish_clock();
    ScenarioEdit::new(&mut world, header).set_daylight_running(&other.shared, true);
    ScenarioEdit::new(&mut world, None).set_daylight_running(&session, true);
    assert!(!world.saved_physics().time_of_day_runs);
    assert!(!other.saved_physics().time_of_day_runs);
    ScenarioEdit::new(&mut world, header).set_daylight_running(&session, true);
    assert!(world.saved_physics().time_of_day_runs);
    world.retire_clock();
    ScenarioEdit::new(&mut world, header).set_daylight_running(&session, false);
    assert!(world.saved_physics().time_of_day_runs);
}

#[test]
fn speed_changes_use_the_admitted_frequency_even_when_the_previous_clock_differs() {
    let mut world = crate::World::new();
    let clock = world.shared.clock.clone();
    world.set_physics_rate(16, 1.5);
    world.set_scenario_speed(1.5, None, 0.5);
    assert_eq!(world.saved_physics().ticks_per_game_second, 32.);
    world.set_scenario_speed(0.5, Some(20), 1.25);
    assert_eq!(world.saved_physics().ticks_per_game_second, 16.);
    let previous = world.saved_physics();
    world.set_scenario_speed(1.25, Some(0), 1.);
    assert_eq!(world.saved_physics(), previous);
}

#[cfg(not(test))]
impl super::world_views::ScenarioContext<'_> {
    pub(super) fn change_speed(self, speed: f32, sim_world: &mut crate::World) {
        let rate = self.physics.map(|p| p.ticks_per_second);
        self.edit(|edit| edit.set_speed(self, rate, speed), sim_world);
    }
}

#[cfg(not(test))]
impl PlayerEffects for super::host::EeScenarioHost<'_> {
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerId> {
        if self.scene.offline.is_some() {
            return self.scene.offline_local;
        }
        self.scene.view(world).map_or(Some(PlayerId::GAIA), |view| {
            usize::try_from(view.fields().get().current_player).ok().and_then(PlayerId::from_index)
        })
    }

    fn player_observer(&mut self, player: PlayerId, sim_world: &crate::World) -> bool {
        self.scene
            .view(sim_world)
            .and_then(|view| view.in_arena(sim_world).player(player.index()))
            .is_some_and(|p| p.rts().get().observer_mode)
    }

    fn player_result(&mut self, player: PlayerId, won: bool, sim_world: &mut crate::World) {
        let mut departure = None;
        finish_player(
            won,
            |state| {
                let mut posted = None;
                loop {
                    match self.scene.edit(|edit| edit.player_result(player, state, posted), sim_world) {
                        std::ops::ControlFlow::Continue(message) => {
                            posted = Some(crate::units::player_rest::ResultChange::Announced(message))
                        }
                        std::ops::ControlFlow::Break(departed) => break departed,
                    }
                }
            },
            |handle| departure = Some(handle),
        );
        if let Some(handle) = departure {
            super::cinematic::end_cinematic(&mut self.scene.round(sim_world), sim_world);
            if self.scene.view(sim_world).and_then(|view| view.current_player_key()) == Some(handle) {
                use crate::world::outputs::{MediaRequest, ScenarioNotice};
                MediaRequest::scenario_notice(ScenarioNotice::LocalPlayerOut).submit(self.scene.owner(), sim_world);
            }
        }
    }

    fn set_computer_active(&mut self, player: PlayerId, active: bool, sim_world: &mut crate::World) {
        let computer = self
            .scene
            .view(sim_world)
            .and_then(|view| view.in_arena(sim_world).player(player.index()))
            .and_then(|p| p.computer_player_key())
            .expect("a computer player's seat");
        self.scene.edit(|mut edit| edit.activate_computer(computer, active), sim_world);
    }

    fn set_stance(&mut self, [player, other]: [PlayerId; 2], stance: u32, sim_world: &mut crate::World) {
        let ids = [player, other].map(|player| u32::from(player.raw()));
        use crate::world::outputs::{MediaRequest, ScenarioNotice};
        let order = if self.scene.offline.is_some() {
            let Some(order) = self.scene.records(|records| records.installed_stance(ids, stance), sim_world) else {
                return;
            };
            order
        } else {
            let Some(view) = self.scene.view(sim_world) else { return };
            // A slot without a player has no stance.
            let [Some(sender), Some(target)] = ids.map(|id| view.player_key(id as usize)) else { return };
            let map = view.map_handle().is_some();
            crate::units::player_diplomacy::WorldStance { ids, players: [sender, target], stance, map }
        };
        let owner = self.scene.owner();
        order.apply_with_redraw(
            owner,
            |sim_world| MediaRequest::scenario_notice(ScenarioNotice::RedrawMinimap).submit(owner, sim_world),
            sim_world,
        );
    }

    fn fade_screen(&mut self, visible: bool, sim_world: &mut crate::World) {
        crate::world::outputs::MediaRequest::scenario_fade(visible, 3000).submit(self.scene.owner(), sim_world);
    }

    fn change_roster(&mut self, mut players: &[PlayerId], change: RosterChange, sim_world: &mut crate::World) {
        while !players.is_empty() {
            if self.scene.edit(|edit| change.advance(edit, self.scene.header, &mut players), sim_world) {
                // Delivery of the blink can change the installed sound catalog.
                super::media_effects::trumpets(self.scene.owner(), &self.scene.session().shared.sounds, sim_world);
            }
        }
    }

    fn change_trigger(&mut self, trigger: u32, changes: &[TriggerChange], sim_world: &mut crate::World) {
        self.scene.edit(
            |edit| {
                let Some((store, manager)) = edit.current() else { return };
                change_trigger_in(store, manager, trigger, changes);
            },
            sim_world,
        );
    }

    fn set_time_of_day(&mut self, hour: f32, sim_world: &mut crate::World) {
        sim_world.project_header(crate::world::game_hooks::ScenarioHeader::Daylight(hour));
    }

    fn set_time_of_day_running(&mut self, enabled: bool, sim_world: &mut crate::World) {
        if self.scene.header.is_some() {
            self.scene.edit(|edit| edit.set_daylight_running(self.scene.session().shared, enabled), sim_world);
        }
    }

    fn set_game_speed(&mut self, speed: f32, sim_world: &mut crate::World) {
        self.scene.change_speed(speed, sim_world);
    }

    fn set_ambient_weather(&mut self, enabled: bool, sim_world: &mut crate::World) {
        let owner = self.scene.owner();
        if let Some(change) = self.scene.edit(|edit| edit.change_weather(enabled), sim_world) {
            finish_weather(owner, change, sim_world);
        }
    }
}

#[cfg(not(test))]
pub(super) fn finish_weather(
    owner: &dyn crate::world::game_hooks::GameWorld,
    change: crate::world::environment::WeatherChange,
    sim_world: &mut crate::World,
) {
    let projection = change.finish(owner, sim_world);
    crate::world::outputs::MediaRequest::scenario_weather(projection).submit(owner, sim_world);
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> PlayerEffects for T {
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerId> {
        PlayerId::from_index(self.record(Trace::CurrentPlayer, &[]) as usize)
    }
    fn player_observer(&mut self, player: PlayerId, _world: &crate::World) -> bool {
        self.record(Trace::PlayerObserver, &[player.raw().into()]) != 0
    }
    fn player_result(&mut self, player: PlayerId, won: bool, _sim_world: &mut crate::World) {
        self.record(Trace::PlayerResult, &[player.raw().into(), i64::from(won)]);
    }
    fn set_computer_active(&mut self, player: PlayerId, active: bool, _sim_world: &mut crate::World) {
        self.record(Trace::ComputerSetActive, &[player.raw().into(), i64::from(active)]);
    }
    fn set_stance(&mut self, [player, other]: [PlayerId; 2], stance: u32, _sim_world: &mut crate::World) {
        self.record(Trace::SetStance, &[player.raw().into(), other.raw().into(), i64::from(stance)]);
    }
    fn notice_target(&mut self, player: PlayerId, other: PlayerId) {
        self.record(Trace::NoticeTarget, &[player.raw().into(), other.raw().into()]);
    }
    fn fade_screen(&mut self, visible: bool, _sim_world: &mut crate::World) {
        self.record(if visible { Trace::FadeIn } else { Trace::FadeOut }, &[]);
    }
    fn change_roster(&mut self, players: &[PlayerId], change: RosterChange, sim_world: &mut crate::World) {
        for &player in players {
            if self.read(super::host::ScenarioRead::PlayerExists(player), sim_world) == 0 {
                continue;
            }
            match change {
                RosterChange::Visibility(enabled) => {
                    self.record(Trace::SeesAll, &[player.raw().into(), i64::from(enabled)])
                }
                RosterChange::CivPoints(points) => {
                    self.record(Trace::CivPoints, &[player.raw().into(), i64::from(points)])
                }
            };
        }
    }
    fn change_trigger(&mut self, trigger: u32, changes: &[TriggerChange], _sim_world: &mut crate::World) {
        for &change in changes {
            let (field, value) = match change {
                TriggerChange::ResetTimer => (0, 0),
                TriggerChange::SetOn(v) => (1, i64::from(v)),
                TriggerChange::SetFired(v) => (2, i64::from(v)),
            };
            self.record(Trace::TriggerSet, &[i64::from(trigger), field, value]);
        }
    }
    fn set_time_of_day(&mut self, hour: f32, _: &mut crate::World) {
        self.record(Trace::SetTimeOfDay, &[i64::from(hour.to_bits())]);
    }
    fn set_time_of_day_running(&mut self, enabled: bool, _sim_world: &mut crate::World) {
        self.record(Trace::TimeOfDayRuns, &[i64::from(enabled)]);
    }
    fn set_game_speed(&mut self, speed: f32, _sim_world: &mut crate::World) {
        self.record(Trace::SetGameSpeed, &[i64::from(speed.to_bits())]);
    }
    fn set_ambient_weather(&mut self, enabled: bool, _sim_world: &mut crate::World) {
        self.record(Trace::Weather, &[i64::from(enabled)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn retained_outputs_do_not_repeat_roster_slots() {
        use crate::scenario::{trigger_members::OfflineTrigger, world_views::ScenarioEdit};
        use crate::world::outputs::{MediaRequest, ScenarioNotice};
        let mut world = crate::World::new();
        let manager = world.scenario_mut().new_manager();
        let slot = crate::ids::PlayerId::new(2).unwrap();
        world.set_player(slot, Box::new(crate::world::Player::new()));
        MediaRequest::scenario_notice(ScenarioNotice::RedrawMinimap).queue(&mut world);
        let mut players = &[2, 4, 2].map(|slot| PlayerId::new(slot).unwrap())[..];
        for left in [2, 0] {
            let mut edit = ScenarioEdit::new(&mut world, None);
            edit.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
            assert!(!RosterChange::Visibility(true).advance(edit, None, &mut players));
            assert_eq!(players.len(), left);
            assert!(world.player(slot).unwrap().rts.sees_all);
            assert!(world.has_outputs());
        }
    }

    #[test]
    fn result_is_announced_before_removal() {
        for (won, expected) in [(true, 1), (false, 2)] {
            let result = Cell::new(None);
            let removed = Cell::new(false);
            finish_player(
                won,
                |value| {
                    result.set(Some(value));
                    Some(crate::ids::PlayerHandle::fixture(23))
                },
                |handle| {
                    assert_eq!(result.get(), Some(expected));
                    assert_eq!(handle.raw(), 23);
                    removed.set(true);
                },
            );
            assert!(removed.get());
        }
        finish_player(false, |_| None, |_| panic!("guarded loss notified the game"));
    }

    #[test]
    fn sees_all_redraw_compares_player_identity() {
        let sim_world = &mut crate::World::new();
        let mut f = crate::world::view_tests::fixture(sim_world);
        let view = WorldView::fixture(&f.world);
        let [one, two] = [1, 2].map(|slot| PlayerId::new(slot).unwrap());
        assert!(is_current(view, one));
        assert!(!is_current(view, two));
        f.world.rts.players[2] = f.world.rts.players[1];
        assert!(is_current(WorldView::fixture(&f.world), two));
    }

    #[test]
    fn civilization_points_blink_then_play_only_available_trumpets() {
        use crate::{
            units::audio::{Audio, SoundRecord},
            world::{game_hooks::TestOwner, outputs::Output},
        };
        use std::sync::Arc;
        for available in [true, false] {
            let owner = TestOwner::default();
            let sounds = owner.0.lock().unwrap().shared.sounds.clone();
            let row = Arc::new(SoundRecord::new(Default::default()));
            let mut world = owner.0.lock().unwrap();
            let slot = crate::ids::PlayerId::new(7).unwrap();
            world.set_player(slot, Box::new(crate::world::Player::new()));
            let manager = world.scenario_mut().new_manager();
            let mut edit = crate::scenario::world_views::ScenarioEdit::new(&mut world, None);
            edit.offline = Some(crate::scenario::trigger_members::OfflineTrigger {
                manager,
                difficulty: 1,
                time_of_day: 0.,
                cinematic: false,
            });
            let mut players = &[9, 7, 7].map(|slot| PlayerId::new(slot).unwrap())[..];
            assert!(RosterChange::CivPoints(u32::MAX).advance(edit, None, &mut players));
            assert_eq!(players, &[slot]);
            assert_eq!(world.player(slot).unwrap().civilization.available_points, u32::MAX);
            assert_eq!(
                world.take_outputs(),
                Some(vec![Output::ScenarioNotice(crate::world::outputs::ScenarioNotice::BlinkCivilization)])
            );
            drop(world);
            if available {
                sounds.replace((0..=crate::game_ids::EESoundID::kSoundTrumpets as usize).map(|i| {
                    (crate::ids::SoundObjectHandle::fixture(i + 1), Arc::downgrade(&row), b"horn.wav".as_slice())
                }));
            }
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| super::super::media_effects::trumpets(&owner, &sounds, sim_world));
            let outputs = owner.0.lock().unwrap().take_outputs();
            let handle =
                crate::ids::SoundObjectHandle::fixture(crate::game_ids::EESoundID::kSoundTrumpets as usize + 1);
            assert_eq!(
                outputs,
                available.then(|| vec![Output::Audio(Audio::OneShot { handle, params: [1., 0., 1.] })])
            );
        }
    }

    #[test]
    fn trigger_edit_uses_the_current_list_and_skips_retired_ids() {
        use crate::scenario::{lists::ScenarioElementKind::Triggers, store::ScenarioStore};
        let mut store = ScenarioStore::new();
        let first = store.new_manager();
        let second = store.new_manager();
        let old = store.new_element(Triggers);
        store.manager_mut(first).unwrap().lists.list_mut(Triggers).push(old);
        store.remove_element(old);
        let live = store.new_element(Triggers);
        store.manager_mut(second).unwrap().lists.list_mut(Triggers).push(live);
        change_trigger_in(&mut store, first, 0, &[TriggerChange::SetFired(true)]);
        change_trigger_in(&mut store, second, 1, &[TriggerChange::SetFired(true)]);
        assert!(!store.element(live).unwrap().as_trigger().unwrap().fields.has_fired);
        change_trigger_in(&mut store, second, 0, &[TriggerChange::SetFired(true)]);
        assert!(store.element(live).unwrap().as_trigger().unwrap().fields.has_fired);
    }

    #[test]
    fn trigger_edits_preserve_unrelated_fields() {
        let mut fields = EeScenarioTriggerFields {
            condition_start_time: 31,
            condition_duration: 12,
            has_fired: true,
            ..Default::default()
        };
        let mut expected = fields;
        apply_trigger(&mut fields, TriggerChange::ResetTimer);
        expected.condition_start_time = 0;
        assert_eq!(fields, expected);
        apply_trigger(&mut fields, TriggerChange::SetOn(true));
        expected.is_on = true;
        assert_eq!(fields, expected);
        apply_trigger(&mut fields, TriggerChange::SetFired(false));
        expected.has_fired = false;
        assert_eq!(fields, expected);
    }
}
