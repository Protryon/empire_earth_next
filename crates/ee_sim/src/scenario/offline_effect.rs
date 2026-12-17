//! Timed actions for a session with installed player slots and an explicit
//! manager. Reject unsupported data before selecting a player or drawing RNG.
use super::{daylight_hour, requested_attribute, trigger_changes};
use crate::ids::{PlayerId, ScenarioElementId};
use crate::scenario::condition::PlayerChoice;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::lists::ScenarioElementKind::{Effects, Triggers};
use crate::scenario::player::{Plan, SetAttribute};
use crate::scenario::player_effects::{add_points, change_trigger_in};
use crate::scenario::{round::PopulationRules, trigger_members::OfflineTrigger, world_views::ScenarioEdit};
use crate::units::game_over::OfflineVictory;
use crate::world::game_hooks::GameWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectError {
    MissingManager,
    MissingEffect,
    MissingObject(u32),
    UnsupportedObject(u32),
    MissingTrigger(u32),
    UnsupportedAttribute(u32),
    Unsupported { kind: u32, action: u32 },
}

enum PlayerAction {
    Result(bool),
    Attribute(SetAttribute, i32),
    Points(u32),
    Visibility(bool),
}

impl PlayerAction {
    fn read(e: &EeScenarioEffectFields, population: Option<PopulationRules>) -> Result<Self, EffectError> {
        Ok(match e.mPlayerAction {
            0 | 2 => Self::Result(e.mPlayerAction == 0),
            4 => {
                let limit = match e.mPlayerAttribute {
                    8 => population.ok_or(EffectError::UnsupportedAttribute(8))?.player_limit,
                    0..=6 | 10..=61 => 0, // These plans never consult the population limit.
                    other => return Err(EffectError::UnsupportedAttribute(other)),
                };
                Self::Attribute(requested_attribute(e), limit)
            }
            6 => Self::Points(e.mCivPoints),
            9 | 10 => Self::Visibility(e.mPlayerAction == 9),
            action => return Err(EffectError::Unsupported { kind: e.mType, action }),
        })
    }
}

/// Return the requested draw only for an existing seat. Re-read its values
/// on resumption since an RNG observer can replace the player.
fn attribute(
    world: &mut crate::World,
    slot: PlayerId,
    request: SetAttribute,
    limit: i32,
    trigger: OfflineTrigger,
    source: ScenarioElementId,
) -> Option<SetAttribute> {
    let player = world.player(slot)?;
    match request.for_player(player, limit) {
        Plan::RandomResource => return Some(request),
        Plan::AllResources => {
            for index in 2..=6 {
                if let Some(draw) =
                    attribute(world, slot, SetAttribute { attribute: index, ..request }, limit, trigger, source)
                {
                    return Some(draw);
                }
            }
        }
        Plan::Apply(change) => {
            let mut edit = ScenarioEdit::new(world, None);
            edit.offline = Some(trigger);
            edit.attribute(i32::from(slot.raw()), Some(source), change);
        }
        Plan::Skip => {}
    }
    None
}

/// Check every possible upgrade before picking a random owner or class.
/// A map selection uses each living member's actual owner and class. A
/// name edit on members instead changes the unit's own stats record.
#[cfg(not(test))]
fn installed_classes(
    world: &crate::World,
    object: &crate::scenario::elements::EESMObject,
    trigger: OfflineTrigger,
    geography: &mut crate::scenario::area::Geography<'_, '_>,
    e: &EeScenarioEffectFields,
) -> bool {
    use crate::scenario::{class_effects::installed_upgrade, object::ClassPick, world_views::ScenarioRecords};
    let records = ScenarioRecords::installed(world, trigger);
    let fields = &object.mFields;
    let rename = e.mObjectAction == 10;
    let selected = super::selects(fields);
    let rebuild = selected && !fields.mIsSelectOnMap && (fields.mIsDynamic || object.mUnits.items.is_empty());
    if selected || (rename && !object.mUnits.items.is_empty()) {
        let candidates;
        let (ids, nonempty) = if rebuild {
            let Some(rebuilt) = records.rebuild_candidates(e.mObject, geography) else { return false };
            candidates = rebuilt;
            (candidates.members.as_slice(), candidates.guaranteed_nonempty)
        } else {
            (object.mUnits.items.as_slice(), !object.mUnits.items.is_empty())
        };
        for &id in ids {
            let saved = crate::scenario::unit_views::SavedUnit::resolve(world, id);
            let Some(unit) = world.units().get_by_handle(saved.handle).filter(|u| u.unit.mHitPoints > 0) else {
                continue;
            };
            if rename {
                if world.upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats)).is_none() {
                    return false;
                }
            } else {
                let Some(class) = unit.unit.mUnitClass.and_then(|c| world.class(c)) else { return false };
                let Some(player) = unit.rts.mPlayer.and_then(|id| world.player(id)) else { return false };
                let Some(recipient) =
                    PlayerId::from_index(player.rts.mPlayerID as usize).and_then(|slot| world.player(slot))
                else {
                    return false;
                };
                if !installed_upgrade(world, recipient, class.fields.mUnitType, e.mAttribute) {
                    return false;
                }
            }
        }
        if !rename || nonempty {
            return true;
        }
    }
    // The final predicates may reject every candidate. Validate the class
    // name fallback as well, without making its optional random draw.
    let classes = match records.class_pick(&records.current_lists(), e.mObject) {
        ClassPick::Fixed(id) if id >= 0 => vec![id],
        ClassPick::Fixed(_) => return false,
        ClassPick::Draw(ids) => ids,
    };
    PlayerChoice::installed_players(world, (fields.mOwner as i32).into()).all(|player| {
        classes.iter().all(|&ty| {
            if rename {
                let Some(class) = u16::try_from(ty).ok().and_then(|id| world.class(crate::ids::ClassId::new(id)))
                else {
                    return false;
                };
                player
                    .objects
                    .upgrades
                    .get(class.fields.mUnitType as usize)
                    .is_some_and(|&h| world.upgrade(h).is_some())
            } else {
                installed_upgrade(world, player, ty as u32, e.mAttribute)
            }
        })
    })
}

/// Validate the complete selection before the first edit or random draw.
/// Explicit unit attributes bypass object evaluation, exactly as in the
/// live effect executor. Queued class changes carry their own type and seat.
#[cfg(not(test))]
fn check_object(
    world: &crate::World,
    trigger: OfflineTrigger,
    e: &EeScenarioEffectFields,
    inputs: crate::scenario::round::OfflineInputs<'_>,
) -> Result<(), EffectError> {
    use crate::scenario::{area::Geography, store::ScenarioLists, trigger_members::supported_object};
    let unsupported = EffectError::Unsupported { kind: e.mType, action: e.mObjectAction };
    match e.mObjectAction {
        1..=4 | 10 => {}
        7 => match e.mStance {
            2 | 3 => {}
            5..=10 if crate::world::unit_fields::behavior_id_from_index(world, (e.mStance - 5) as usize).is_some() => {}
            _ => return Err(unsupported),
        },
        8 | 12 if (super::ATTRIBUTE_CLASS_FIRST..=41).contains(&e.mAttribute) => {
            if e.mAttributeUnitType != 0 || e.mAttributeUnit != super::NONE {
                let player = usize::try_from(e.mAttributePlayer)
                    .ok()
                    .and_then(PlayerId::from_index)
                    .and_then(|id| world.player(id));
                return if e.mAttributeUnitType != 0
                    && player.is_some_and(|p| {
                        crate::scenario::class_effects::installed_upgrade(world, p, e.mAttributeUnitType, e.mAttribute)
                    }) {
                    Ok(())
                } else {
                    Err(unsupported)
                };
            }
        }
        8 | 12 => {
            if !matches!(e.mAttribute, 0..=7 | 10 | 12..=15 | 17..=19) {
                return Err(EffectError::UnsupportedAttribute(e.mAttribute));
            }
            if e.mAttributeUnit != super::NONE {
                return Ok(());
            }
            if e.mAttributeUnitType != 0 {
                return Err(unsupported);
            }
        }
        _ => return Err(unsupported),
    }
    let lists = ScenarioLists::new(world.scenario(), Some(trigger.manager));
    let object = lists.object(e.mObject as usize).ok_or(EffectError::MissingObject(e.mObject))?;
    // Freeze and kill use an existing map selection without re-evaluating
    // the predicate, even when an area is unavailable after a load.
    if matches!(e.mObjectAction, 1..=4)
        && (object.mFields.mIsSelectOnMap || (!object.mFields.mIsDynamic && !object.mUnits.items.is_empty()))
    {
        return Ok(());
    }
    let mut geography = Geography::new(world, None);
    geography.continents = inputs.continents;
    geography.capture = crate::astar::area_ops::GeometryCapture::Suppressed;
    if !supported_object(&lists, &geography, e.mObject) {
        return Err(EffectError::UnsupportedObject(e.mObject));
    }
    if (e.mObjectAction == 10 || (matches!(e.mObjectAction, 8 | 12) && e.mAttribute >= super::ATTRIBUTE_CLASS_FIRST))
        && !installed_classes(world, object, trigger, &mut geography, e)
    {
        return Err(unsupported);
    }
    Ok(())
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
    apply_offline_with_inputs(owner, victory, id, _cinematic, time_of_day, Default::default())
}

/// Apply a due effect with the same scenario data as its trigger.
pub fn apply_offline_with_inputs(
    owner: &dyn GameWorld,
    victory: &mut OfflineVictory,
    id: ScenarioElementId,
    _cinematic: bool,
    time_of_day: &mut f32,
    inputs: crate::scenario::round::OfflineInputs<'_>,
) -> Result<(), EffectError> {
    apply_timed(owner, victory, id, _cinematic, time_of_day, inputs, None)
}

pub(in crate::scenario) fn apply_timed(
    owner: &dyn GameWorld,
    victory: &mut OfflineVictory,
    id: ScenarioElementId,
    _cinematic: bool,
    time_of_day: &mut f32,
    inputs: crate::scenario::round::OfflineInputs<'_>,
    round: Option<(i32, f32)>,
) -> Result<(), EffectError> {
    enum Work {
        Finished,
        Players(PlayerChoice, PlayerAction, std::sync::Arc<ee_base::random::RandomStream>),
        #[cfg(not(test))]
        Gameplay(
            Box<crate::scenario::manager_compose::ScheduledEffect>,
            std::sync::Arc<crate::world::game_hooks::SharedWorld>,
        ),
    }
    let manager = victory.manager;
    // Snapshot the match options alongside the effect. Its RNG draws can
    // reenter the session and install different options for a later action.
    let mut options = inputs.game_options.copied();
    let mut trigger =
        OfflineTrigger { manager, difficulty: 0, time_of_day: *time_of_day, cinematic: victory.cinematic };
    let work = owner.update(|world| {
        options = options.or(world.standalone_options);
        trigger.difficulty =
            round.map_or_else(|| options.map_or(0, |options| options.mDifficulty as i32), |(difficulty, _)| difficulty);
        let store = world.scenario();
        let lists = &store.manager(manager).ok_or(EffectError::MissingManager)?.lists;
        if !lists.list(Effects).contains(&id) {
            return Err(EffectError::MissingEffect);
        }
        let e = store.element(id).and_then(|e| e.as_effect()).ok_or(EffectError::MissingEffect)?.mFields;
        match e.mType {
            #[cfg(not(test))]
            kind if matches!(kind, 1 | 6)
                || (kind == 2 && (e.mPlayerAction == 5 || (e.mPlayerAction == 3 && e.mDiplomacy <= 2)))
                || (kind == 5 && e.mGameAction == 6) =>
            {
                if e.mType == 1 {
                    check_object(world, trigger, &e, inputs)?;
                } else if e.mType == 5 {
                    if !world.shared.environment.has_manager() {
                        return Err(EffectError::Unsupported { kind, action: e.mGameAction });
                    }
                } else if e.mType == 2 && e.mPlayerAction == 5 {
                    if !crate::scenario::technology_effects::installed_technology(world, &e) {
                        return Err(EffectError::Unsupported { kind, action: e.mPlayerAction });
                    }
                } else if e.mType == 2 {
                    // Team reconciliation also recomputes share bonuses. Both
                    // scenario conditions and stance edits need the same rules.
                    let inconsistent = inputs.population.zip(world.population_rules).is_some_and(|(a, b)| a != b);
                    let missing_limit = inputs.population.or(world.population_rules).is_none()
                        && world.players().any(|(_, p)| p.fields.mWonderState.powers.contains(&4));
                    let sight = || world.players().filter(|(_, p)| p.rts.mSaveVisMap);
                    let missing_lists = sight().nth(1).is_some() && sight().any(|(_, p)| p.lists.is_none());
                    if inconsistent || missing_limit || missing_lists {
                        return Err(EffectError::Unsupported { kind, action: e.mPlayerAction });
                    }
                } else {
                    // Validate before any player selection or random draw.
                    let available = match e.mAIAction {
                        4 => e.mAIToggle <= 7,
                        5 => crate::scenario::aivar::supported_variable(&e, options.as_ref()),
                        // Classic AI scripts and MaintainObject are inert in the live executor.
                        0..=3 | 6 => true,
                        _ => false,
                    };
                    if !available {
                        return Err(EffectError::Unsupported { kind: e.mType, action: e.mAIAction });
                    }
                }
                let effect = crate::scenario::manager_compose::ScheduledEffect::read(store, id);
                if e.mType == 2 && e.mPlayerAction == 3 && world.population_rules.is_none() {
                    world.population_rules = inputs.population;
                }
                return Ok(Work::Gameplay(Box::new(effect), world.shared.clone()));
            }
            2 => {
                let action = PlayerAction::read(&e, inputs.population.or(world.population_rules))?;
                let count = world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1);
                let choice = PlayerChoice::read((e.mPlayer as i32).into(), count, |slot, human| {
                    PlayerId::from_index(slot as usize).and_then(|id| world.player(id)).is_some_and(|p| {
                        if human {
                            p.is_human()
                        } else {
                            p.is_computer() || p.computer().is_some()
                        }
                    })
                });
                return Ok(Work::Players(choice, action, world.shared.random.clone()));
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
            5 if e.mGameAction == 1 => world.shared.clock.update(|clock| clock.mTimeOfDayRuns = e.mCycleTime > 0),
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
        Ok(Work::Finished)
    })?;
    let (choice, action, random) = match work {
        Work::Finished => return Ok(()),
        Work::Players(choice, action, random) => (choice, action, random),
        #[cfg(not(test))]
        Work::Gameplay(effect, shared) => {
            use crate::scenario::{
                entry::{execute_effect, Offline},
                world_views::ScenarioContext,
            };
            let scene = ScenarioContext {
                inputs: crate::scenario::round::OfflineInputs { game_options: options.as_ref(), ..inputs },
                offline_speed: round.map(|(_, speed)| speed),
                offline: Some(trigger),
                owner: Some(owner),
                shared: Some(&shared),
                random: Some(&shared.random),
                recording: Some(&shared.recording),
                ..Default::default()
            };
            execute_effect::<Offline>(scene, *effect, _cinematic);
            return Ok(());
        }
    };
    let (_, players) = choice.resolve(true, |low, high| random.generate_int(low, high));
    let mut targets = players.into_iter().filter_map(|index| PlayerId::from_index(index as usize));
    let mut drawn = None;
    loop {
        let pending = owner.update(|world| {
            world.scenario().manager(manager).ok_or(EffectError::MissingManager)?;
            if let Some((slot, request)) = drawn.take() {
                let _ = attribute(world, slot, request, 0, trigger, id);
            }
            for slot in targets.by_ref() {
                match action {
                    PlayerAction::Attribute(request, limit) => {
                        if let Some(draw) = attribute(world, slot, request, limit, trigger, id) {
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
