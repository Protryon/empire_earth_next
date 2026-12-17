//! Player and environment changes executed by scenario effects.
use super::effect_types::TriggerChange;
use super::fields::EeScenarioTriggerFields;
use crate::world::WorldView;

pub trait PlayerEffects {
    fn current_player(&mut self) -> i32;
    fn player_observer(&mut self, player: i32) -> bool;
    fn player_result(&mut self, player: i32, won: bool);
    fn set_computer_active(&mut self, player: i32, active: bool);
    fn set_stance(&mut self, players: [i32; 2], stance: u32);
    // EEPlayer::NoticeTargetPlayer is empty and never overridden.
    fn notice_target(&mut self, _player: i32, _other: i32) {}
    fn fade_screen(&mut self, visible: bool);
    fn set_sees_all(&mut self, player: i32, enabled: bool);
    fn award_civ_points(&mut self, player: i32, points: u32);
    fn change_trigger(&mut self, trigger: u32, change: TriggerChange);
    fn set_time_of_day(&mut self, hour: f32);
    fn set_time_of_day_running(&mut self, enabled: bool);
    fn set_game_speed(&mut self, speed: f32);
    fn set_ambient_weather(&mut self, enabled: bool);
}

pub(super) fn change_trigger_in(
    store: &mut super::store::ScenarioStore,
    manager: crate::ids::ScenarioManagerId,
    index: u32,
    change: TriggerChange,
) {
    use super::lists::ScenarioElementKind::Triggers;
    let id = store.manager(manager).and_then(|m| m.lists.list(Triggers).get(index as usize)).copied();
    if let Some(trigger) = id.and_then(|id| store.element_mut(id)).and_then(|e| e.as_trigger_mut()) {
        apply_trigger(&mut trigger.mFields, change);
    }
}

fn apply_trigger(fields: &mut EeScenarioTriggerFields, change: TriggerChange) {
    match change {
        TriggerChange::ResetTimer => fields.mConditionStartTime = 0,
        TriggerChange::SetOn(on) => fields.mIsOn = on,
        TriggerChange::SetFired(fired) => fields.mHasFired = fired,
    }
}

fn finish_player(player: i32, won: bool, commit: impl FnOnce(i32) -> Option<u64>, notify: impl FnOnce(u64, u32)) {
    if let Some(handle) = commit(if won { 1 } else { 2 }) {
        notify(handle, player as u32);
    }
}

pub(super) fn add_points(player: &mut crate::world::Player, points: u32) {
    let civ = &mut player.civilization;
    civ.mAvailablePoints = civ.mAvailablePoints.wrapping_add(points);
    civ.mMaxPoints = civ.mMaxPoints.wrapping_add(points);
    civ.mNoPointsAdded = false;
}

fn award_points(player: i32, points: u32, add: impl FnOnce(u32, i32), blink: impl FnOnce(), trumpets: impl FnOnce()) {
    add(player as u32, points as i32);
    blink();
    trumpets();
}

fn is_current(view: WorldView<'_>, player: i32) -> bool {
    // The old comparison is by identity, including when both slots are empty.
    view.player(player as u32 as usize).map(|p| p.handle()) == view.current_player().map(|p| p.handle())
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

fn base_tick_rate(admitted: Option<u32>, clock: &crate::units::physics_save::SessionClock, previous_speed: f32) -> u32 {
    admitted.unwrap_or_else(|| (clock.saved().mTicksPerGameSecond * previous_speed).round() as u32)
}

#[test]
fn speed_changes_use_the_admitted_frequency_even_when_the_previous_clock_differs() {
    let clock = crate::units::physics_save::SessionClock::default();
    clock.set_rate(16, 1.5);
    assert_eq!(base_tick_rate(None, &clock, 1.5), 16);
    assert_eq!(base_tick_rate(Some(20), &clock, 1.5), 20);
    assert_eq!(base_tick_rate(Some(0), &clock, 1.5), 0);
}

#[cfg(not(test))]
impl super::world_views::ScenarioContext<'_> {
    pub(super) fn change_speed(self, speed: f32) {
        let view = self.view.expect("active scenario");
        let clock = &self.session().shared.clock;
        let rate = base_tick_rate(self.physics.map(|p| p.ticks_per_second), clock, view.game_speed());
        super::world_views::put_rec(view.rts(), |rts| rts.mGameSpeed = speed);
        if rate != 0 {
            clock.set_rate(rate, speed);
        }
    }
}

#[cfg(not(test))]
impl<G: super::entry::ScenarioGame> PlayerEffects for super::host::EeScenarioHost<'_, G> {
    fn current_player(&mut self) -> i32 {
        if self.scene.offline.is_some() {
            return self.scene.offline_local.map_or(-1, |slot| i32::from(slot.raw()));
        }
        self.scene.view.map_or(0, |view| view.fields().get().mCurrentPlayer)
    }

    fn player_observer(&mut self, player: i32) -> bool {
        self.scene
            .view
            .and_then(|view| view.player(player as u32 as usize))
            .is_some_and(|p| p.rts().get().mObserverMode)
    }

    fn player_result(&mut self, player: i32, won: bool) {
        finish_player(
            player,
            won,
            |state| {
                let mut posted = None;
                loop {
                    match self.scene.edit(|edit| edit.player_result(player as usize, state, posted)) {
                        std::ops::ControlFlow::Continue(message) => {
                            posted = Some(crate::units::player_rest::ResultChange::Announced(message))
                        }
                        std::ops::ControlFlow::Break(departed) => break departed,
                    }
                }
            },
            |handle, slot| {
                G::mark_options_out(slot);
                super::cinematic::end_cinematic(&mut self.scene.round::<G>());
                if self.scene.view.and_then(|view| view.current_player()).is_some_and(|p| p.handle() == handle) {
                    G::local_player_out();
                }
            },
        );
    }

    fn set_computer_active(&mut self, player: i32, active: bool) {
        let computer = self
            .scene
            .view
            .and_then(|view| view.player(player as u32 as usize))
            .map_or(0, |p| p.computer_player_handle());
        self.scene.edit(|mut edit| edit.activate_computer(computer, active));
    }

    fn set_stance(&mut self, [player, other]: [i32; 2], stance: u32) {
        let ids = [player as u32, other as u32];
        if self.scene.offline.is_some() {
            if let Some(order) = self.scene.records(|records| records.installed_stance(ids, stance)) {
                order.apply_with_redraw(self.scene.owner(), G::redraw_minimap);
            }
            return;
        }
        let (players, map) = self
            .scene
            .view
            .map(|view| (ids.map(|id| view.player(id as usize).map_or(0, |p| p.handle())), view.map().is_some()))
            .unwrap_or_default();
        crate::units::player_diplomacy::WorldStance { ids, players, stance, map }
            .apply_with_redraw(self.scene.owner(), G::redraw_minimap);
    }

    fn fade_screen(&mut self, visible: bool) {
        crate::world::outputs::MediaRequest::scenario_fade(visible, 3000).submit(self.scene.owner());
    }

    fn set_sees_all(&mut self, player: i32, enabled: bool) {
        self.scene.edit(|mut edit| {
            if let Some(p) = edit.player(player.into()) {
                p.rts.mSeesAll = enabled;
            }
        });
        if self.scene.view.is_some_and(|view| is_current(view, player)) {
            G::redraw_minimap();
        }
    }

    fn award_civ_points(&mut self, player: i32, points: u32) {
        award_points(
            player,
            points,
            |slot, amount| {
                self.scene.edit(|mut edit| {
                    if let Some(player) = edit.player(slot.into()) {
                        add_points(player, amount as u32);
                    }
                })
            },
            G::blink_civilization,
            || super::media_effects::trumpets(self.scene.owner(), &self.scene.session().shared.sounds),
        );
    }

    fn change_trigger(&mut self, trigger: u32, change: TriggerChange) {
        self.scene.edit(|edit| {
            let Some((store, manager)) = edit.current() else { return };
            change_trigger_in(store, manager, trigger, change);
        });
    }

    fn set_time_of_day(&mut self, hour: f32) {
        let view = self.scene.view.expect("active scenario");
        let (sun, moon) = daylight(hour);
        super::world_views::put_rec(view.fields(), |fields| {
            fields.mTimeOfDay = hour;
            fields.mSunDirection = sun;
            fields.mMoonDirection = moon;
        });
    }

    fn set_time_of_day_running(&mut self, enabled: bool) {
        if let Some(view) = self.scene.view {
            view.set_time_of_day_running(enabled);
        }
    }

    fn set_game_speed(&mut self, speed: f32) {
        self.scene.change_speed(speed);
    }

    fn set_ambient_weather(&mut self, enabled: bool) {
        let session = self.scene.session();
        if let Some(change) = session.shared.environment.set_weather(session.owner, enabled) {
            G::project_weather(change);
        }
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> PlayerEffects for T {
    fn current_player(&mut self) -> i32 {
        self.record(Trace::CurrentPlayer, &[]) as i32
    }
    fn player_observer(&mut self, player: i32) -> bool {
        self.record(Trace::PlayerObserver, &[i64::from(player)]) != 0
    }
    fn player_result(&mut self, player: i32, won: bool) {
        self.record(Trace::PlayerResult, &[i64::from(player), i64::from(won)]);
    }
    fn set_computer_active(&mut self, player: i32, active: bool) {
        self.record(Trace::ComputerSetActive, &[i64::from(player), i64::from(active)]);
    }
    fn set_stance(&mut self, [player, other]: [i32; 2], stance: u32) {
        self.record(Trace::SetStance, &[i64::from(player), i64::from(other), i64::from(stance)]);
    }
    fn notice_target(&mut self, player: i32, other: i32) {
        self.record(Trace::NoticeTarget, &[i64::from(player), i64::from(other)]);
    }
    fn fade_screen(&mut self, visible: bool) {
        self.record(if visible { Trace::FadeIn } else { Trace::FadeOut }, &[]);
    }
    fn set_sees_all(&mut self, player: i32, enabled: bool) {
        self.record(Trace::SeesAll, &[i64::from(player), i64::from(enabled)]);
    }
    fn award_civ_points(&mut self, player: i32, points: u32) {
        self.record(Trace::CivPoints, &[i64::from(player), i64::from(points)]);
    }
    fn change_trigger(&mut self, trigger: u32, change: TriggerChange) {
        let (field, value) = match change {
            TriggerChange::ResetTimer => (0, 0),
            TriggerChange::SetOn(v) => (1, i64::from(v)),
            TriggerChange::SetFired(v) => (2, i64::from(v)),
        };
        self.record(Trace::TriggerSet, &[i64::from(trigger), field, value]);
    }
    fn set_time_of_day(&mut self, hour: f32) {
        self.record(Trace::SetTimeOfDay, &[i64::from(hour.to_bits())]);
    }
    fn set_time_of_day_running(&mut self, enabled: bool) {
        self.record(Trace::TimeOfDayRuns, &[i64::from(enabled)]);
    }
    fn set_game_speed(&mut self, speed: f32) {
        self.record(Trace::SetGameSpeed, &[i64::from(speed.to_bits())]);
    }
    fn set_ambient_weather(&mut self, enabled: bool) {
        self.record(Trace::Weather, &[i64::from(enabled)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn result_is_announced_before_removal() {
        for (won, expected) in [(true, 1), (false, 2)] {
            let result = Cell::new(None);
            let removed = Cell::new(false);
            finish_player(
                7,
                won,
                |value| {
                    result.set(Some(value));
                    Some(23)
                },
                |handle, player| {
                    assert_eq!(result.get(), Some(expected));
                    assert_eq!((handle, player), (23, 7));
                    removed.set(true);
                },
            );
            assert!(removed.get());
        }
        finish_player(7, false, |_| None, |_, _| panic!("guarded loss notified the game"));
    }

    #[test]
    fn sees_all_redraw_compares_player_identity() {
        let mut f = crate::world::view_tests::fixture();
        let view = WorldView::fixture(&f.world);
        assert!(is_current(view, 1));
        assert!(!is_current(view, 2));
        f.world.rts.mPlayers[2] = f.world.rts.mPlayers[1];
        assert!(is_current(WorldView::fixture(&f.world), 2));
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
            let calls = RefCell::new(Vec::new());
            award_points(
                7,
                u32::MAX,
                |player, points| {
                    assert_eq!((player, points), (7, -1));
                    calls.borrow_mut().push("add");
                },
                || {
                    calls.borrow_mut().push("blink");
                    // Install only at blink. The playback must use this catalog.
                    if available {
                        sounds.replace(
                            (0..=crate::game_ids::EESoundID::kSoundTrumpets as usize)
                                .map(|i| (i + 1, Arc::downgrade(&row), b"horn.wav".as_slice())),
                        );
                    }
                },
                || super::super::media_effects::trumpets(&owner, &sounds),
            );
            assert_eq!(calls.into_inner(), ["add", "blink"]);
            let outputs = owner.0.lock().unwrap().take_outputs();
            let handle = crate::game_ids::EESoundID::kSoundTrumpets as usize + 1;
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
        change_trigger_in(&mut store, first, 0, TriggerChange::SetFired(true));
        change_trigger_in(&mut store, second, 1, TriggerChange::SetFired(true));
        assert!(!store.element(live).unwrap().as_trigger().unwrap().mFields.mHasFired);
        change_trigger_in(&mut store, second, 0, TriggerChange::SetFired(true));
        assert!(store.element(live).unwrap().as_trigger().unwrap().mFields.mHasFired);
    }

    #[test]
    fn trigger_edits_preserve_unrelated_fields() {
        let mut fields = EeScenarioTriggerFields {
            mConditionStartTime: 31,
            mConditionDuration: 12,
            mHasFired: true,
            ..Default::default()
        };
        let mut expected = fields;
        apply_trigger(&mut fields, TriggerChange::ResetTimer);
        expected.mConditionStartTime = 0;
        assert_eq!(fields, expected);
        apply_trigger(&mut fields, TriggerChange::SetOn(true));
        expected.mIsOn = true;
        assert_eq!(fields, expected);
        apply_trigger(&mut fields, TriggerChange::SetFired(false));
        expected.mHasFired = false;
        assert_eq!(fields, expected);
    }
}
