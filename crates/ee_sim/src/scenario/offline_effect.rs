//! Timed actions for a session with installed player slots and an explicit
//! manager. Reject unsupported data before selecting a player or drawing RNG.
use super::{daylight_hour, requested_attribute, trigger_changes};
use crate::ids::{PlayerId, ScenarioElementId};
use crate::scenario::condition::PlayerChoice;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::lists::ScenarioElementKind::{Effects, Triggers};
use crate::scenario::player::{Plan, SetAttribute};
use crate::scenario::player_effects::{add_points, change_trigger_in};
use crate::scenario::world_views::ScenarioEdit;
use crate::units::game_over::OfflineVictory;
use crate::world::game_hooks::GameWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectError {
    MissingManager,
    MissingEffect,
    MissingTrigger(u32),
    UnsupportedAttribute(u32),
    Unsupported { kind: u32, action: u32 },
}

enum PlayerAction {
    Result(bool),
    Attribute(SetAttribute),
    Points(u32),
    Visibility(bool),
}

impl PlayerAction {
    fn read(e: &EeScenarioEffectFields) -> Result<Self, EffectError> {
        Ok(match e.mPlayerAction {
            0 | 2 => Self::Result(e.mPlayerAction == 0),
            4 => {
                // Population needs the map limit and a pending effect. Tribute
                // and statistic series require the published stats timeline.
                if !matches!(e.mPlayerAttribute, 0..=6 | 10..=20 | 61) {
                    return Err(EffectError::UnsupportedAttribute(e.mPlayerAttribute));
                }
                Self::Attribute(requested_attribute(e))
            }
            6 => Self::Points(e.mCivPoints),
            9 | 10 => Self::Visibility(e.mPlayerAction == 9),
            action => return Err(EffectError::Unsupported { kind: e.mType, action }),
        })
    }
}

/// Return the requested draw only for an existing seat. Re-read its values
/// on resumption since an RNG observer can replace the player.
fn attribute(world: &mut crate::World, slot: PlayerId, request: SetAttribute) -> Option<SetAttribute> {
    let player = world.player(slot)?;
    match request.for_player(player, 0) {
        Plan::RandomResource => return Some(request),
        Plan::AllResources => {
            for index in 2..=6 {
                if let Some(draw) = attribute(world, slot, SetAttribute { attribute: index, ..request }) {
                    return Some(draw);
                }
            }
        }
        Plan::Apply(change) => ScenarioEdit::new(world, None).attribute(i32::from(slot.raw()), None, change),
        Plan::Skip => {}
    }
    None
}

/// Execute a due effect in the specified manager. The queue has already
/// tested cinematic eligibility. Only media actions need that entry flag.
pub fn apply_offline(
    owner: &dyn GameWorld,
    victory: &mut OfflineVictory,
    id: ScenarioElementId,
    _cinematic: bool,
    time_of_day: &mut f32,
) -> Result<(), EffectError> {
    let manager = victory.manager;
    let work = owner.update(|world| {
        let store = world.scenario();
        let lists = &store.manager(manager).ok_or(EffectError::MissingManager)?.lists;
        if !lists.list(Effects).contains(&id) {
            return Err(EffectError::MissingEffect);
        }
        let e = store.element(id).and_then(|e| e.as_effect()).ok_or(EffectError::MissingEffect)?.mFields;
        match e.mType {
            2 => {
                let action = PlayerAction::read(&e)?;
                let count = world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1);
                let choice = PlayerChoice::read(e.mPlayer as i32, count, |slot, human| {
                    PlayerId::from_index(slot as usize).and_then(|id| world.player(id)).is_some_and(|p| {
                        if human {
                            p.is_human()
                        } else {
                            p.is_computer() || p.computer().is_some()
                        }
                    })
                });
                return Ok(Some((choice, action, world.shared.random.clone())));
            }
            3 if !trigger_changes(e.mTriggerState).is_empty() => {
                lists
                    .list(Triggers)
                    .get(e.mTrigger as usize)
                    .and_then(|id| store.element(*id))
                    .and_then(|e| e.as_trigger())
                    .ok_or(EffectError::MissingTrigger(e.mTrigger))?;
                for &change in trigger_changes(e.mTriggerState) {
                    change_trigger_in(world.scenario_mut(), manager, e.mTrigger, change);
                }
            }
            5 if e.mGameAction == 0 => *time_of_day = daylight_hour(&e),
            kind => {
                let action = match kind {
                    1 => e.mObjectAction,
                    3 => e.mTriggerState,
                    4 => e.mMediaAction,
                    5 => e.mGameAction,
                    6 => e.mAIAction,
                    _ => 0,
                };
                return Err(EffectError::Unsupported { kind, action });
            }
        }
        Ok(None)
    })?;
    let Some((choice, action, random)) = work else { return Ok(()) };
    let (_, players) = choice.resolve(true, |low, high| random.generate_int(low, high));
    let mut targets = players.into_iter().filter_map(|index| PlayerId::from_index(index as usize));
    let mut drawn = None;
    loop {
        let pending = owner.update(|world| {
            world.scenario().manager(manager).ok_or(EffectError::MissingManager)?;
            if let Some((slot, request)) = drawn.take() {
                let _ = attribute(world, slot, request);
            }
            for slot in targets.by_ref() {
                match action {
                    PlayerAction::Attribute(request) => {
                        if let Some(draw) = attribute(world, slot, request) {
                            return Ok(Some((slot, draw)));
                        }
                    }
                    PlayerAction::Result(won) => {
                        if slot.raw() == 0 {
                            continue;
                        }
                        if victory.player_result(world, slot, won) && victory.cinematic {
                            crate::scenario::cinematic::end_offline(world, manager);
                        }
                        if let Some(p) = world.player(slot).filter(|p| p.computer().is_some()) {
                            let handle = p.as_handle();
                            crate::cp::player_ops::set_active_in(world, handle, false);
                        }
                    }
                    PlayerAction::Points(points) => {
                        if let Some(p) = world.player_mut(slot) {
                            add_points(p, points);
                        }
                    }
                    PlayerAction::Visibility(enabled) => {
                        if let Some(p) = world.player_mut(slot) {
                            p.rts.mSeesAll = enabled;
                        }
                    }
                }
            }
            Ok::<_, EffectError>(None)
        })?;
        let Some((slot, request)) = pending else { return Ok(()) };
        drawn = Some((slot, SetAttribute { attribute: random.generate_int(2, 6) as u32, ..request }));
    }
}

#[cfg(test)]
#[path = "offline_effect_tests.rs"]
mod tests;
