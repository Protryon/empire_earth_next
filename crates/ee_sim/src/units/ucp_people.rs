//! Citizen research, priest conversion decisions, and unit step timers.
//! The live simulation reads owned records and releases borrows before
//! queuing effects or commands. Formula captures include the inputs used.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::decide::{can_convert as decide_can_convert, EeCombatCanConvertIn, EeCombatCanConvertOut};
use crate::combat::EeCombatConversionIn;
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;

const GOAL_ATTACK_UNIT: i64 = 2;
const GOAL_LOAD_TRANSPORT: i64 = 7;
const GOAL_EXPLORE: i64 = 10;
const ACTION_IDLE: i64 = 5000;
const ACTION_REPAIR_BUILDING: i64 = 4002;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const TECH_NONE: i64 = 100000;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
#[cfg(not(test))]
const CATEGORY_LAND_PRIEST: i64 = 0xd;
const UNIT_TYPE_TOWN_CENTER: i64 = 0x23;
#[cfg(not(test))]
const UNIT_TYPE_SETTLEMENT: i64 = 0x2b;
#[cfg(not(test))]
const TECH_EPOCH_COPPER: i64 = 2;
/// the temple's swirl and smoke effects (`kGraphicEffectPriestTowerSwirlEffect`, `...SmokeGenerator`)
const PRIEST_TOWER_EFFECTS: [u32; 2] = [0xd9, 0xda];
/// the step notes' kinds (`kUnitStep*`, ee/EEUnitStore.h)
const STEP_KIND_RELOAD: u32 = 1;
const STEP_KIND_TARGET_SEARCH: u32 = 2;
const STEP_KIND_HEAL_SEARCH: u32 = 3;
const STEP_KIND_ROTTING: u32 = 5;
const STEP_KIND_RESOURCES_ROTTING: u32 = 6;
/// The caller holds the unit and its goals in the same read. A stale goal
/// has kind zero, so the caller stops the unit as it would for a null goal.
pub(super) fn queued_kind(world: &crate::World, unit: &crate::world::Unit, index: usize) -> u8 {
    let Some(&goal) = unit.owned_goal_queue(0).and_then(|q| q.goals.get(index)) else {
        return 0;
    };
    crate::units::goal_obj::goal_kind_at_in(world, goal as usize)
}

trait CitizenHost: UcHost {
    fn queue_requires_idle(&self, unit: u64) -> bool;
    fn research(&mut self, unit: u64, technology: i64);
    fn removal_media(&mut self, unit: u64) -> ee_data::generated::rules_gen::EpochMedia;
    fn epoch_sound(&self, unit: u64, thunder: bool) -> u64;
    fn place_effect(&mut self, id: u32, at: [f32; 3]);
    fn sound_at(&self, at: [f32; 3]) -> [f32; 3];
    fn play_sound(&mut self, sound: u64, params: [f32; 3]);
    fn work_timer(&self, unit: u64) -> i32;
    fn work(&mut self, goal: u64, unit: u64);
    fn fanaticism(&mut self, unit: u64);
    fn current_research(&self, unit: u64) -> i64;
    fn due_research(&mut self, unit: u64) -> Option<(i64, bool)>;
}

fn idle_for_goal(kind: u8) -> bool {
    let kind = i64::from(kind);
    kind == 0 || (kind > GOAL_ATTACK_UNIT && kind != GOAL_LOAD_TRANSPORT && kind != GOAL_EXPLORE)
}

/// `EEPlayUnitEffect(unit, technology)`: the technology researched on the unit (idling it unless only attack, load
/// or explore goals are queued); if that kills it, the epoch's removal effects and thunder where it stood.
fn play_unit_effect<H: CitizenHost + ?Sized>(h: &mut H, class: u64, unit: u64, technology: i64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UC_HIT_POINTS) <= 0 {
        return;
    }
    let stop = s.h.queue_requires_idle(unit);
    s.h.edit_unit(unit, UnitEdit::ClearResourceAmount);
    if stop {
        s.b(EE_UNITS_UC_START_ACTION_SELF, ACTION_IDLE);
        s.s(EE_UNITS_UC_ACTION_CHANGED_SELF);
    }
    s.s(EE_UNITS_UC_PLAY_NO_EFFECT);
    s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
    s.h.research(unit, technology);
    if s.s(EE_UNITS_UC_HIT_POINTS) > 0 {
        return;
    }
    let mut position = [0.0f32; 3];
    s.point(EE_UNITS_UC_POSITION, unit, 0, 0, &mut position);
    let sound = s.h.epoch_sound(unit, false);
    let media = s.h.removal_media(unit);
    for effect in media.removal_effects {
        s.h.place_effect(effect as u32, position);
    }
    if sound == 0 {
        return;
    }
    let mut params = s.h.sound_at(position);
    if media.removal_pitch_offset != 0.0 {
        let pitch = params[2] + media.removal_pitch_offset;
        params[2] = if -1.0 < pitch { pitch } else { -1.0 };
    }
    s.h.play_sound(sound, params);
    let every = media.removal_thunder_every as u32;
    if every == 0 || !(s.s(EE_UNITS_UC_UNIT_ID) as u32).is_multiple_of(every) {
        return;
    }
    let thunder = s.h.epoch_sound(unit, true);
    if thunder != 0 {
        let params = s.h.sound_at(position);
        s.h.play_sound(thunder, params);
    }
}

/// `UpdateCitizen(unit)`: the work timer (the gather or repair goal worked when it runs out), then a due unit
/// research finished (at once under instant build); a Bundeswehr technology goes through `EEPlayUnitEffect`.
fn update_citizen<H: CitizenHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h: &mut *h, class, unit };
    let timer = s.h.work_timer(unit);
    let mut step: i32 = 0;
    if timer > 0 {
        step = s.s(EE_UNITS_UC_TICK_MS) as i32;
        if step == 0 {
            step = 1;
        }
        step = timer.wrapping_sub(step);
        s.h.edit_unit(unit, UnitEdit::WorkTimer(step.max(0)));
    }
    if timer == 0 || (timer > 0 && step <= 0) {
        let action = s.s(EE_UNITS_UC_COMMAND_KIND);
        if action == ACTION_REPAIR_BUILDING || action == ACTION_GATHER_RESOURCE {
            let goal = s.s(EE_UNITS_UC_GOAL_STATE_SELF) as u64;
            if goal != 0 {
                s.h.work(goal, unit);
            }
            // Goal work may have restarted the timer.
            let work = s.h.work_timer(unit);
            if work > 0 {
                let value = if work > step.wrapping_neg() { work.wrapping_add(step) } else { 1 };
                s.h.edit_unit(unit, UnitEdit::WorkTimer(value));
            }
        }
    }
    s.h.fanaticism(unit);
    if s.h.current_research(unit) == TECH_NONE {
        return;
    }
    let mut frame = s.s(EE_UNITS_UC_TICK_MS) as i32;
    if frame == 0 {
        frame = 1;
    }
    let left = (s.s(EE_UNITS_UC_PRODUCTION_TIME) as i32).wrapping_sub(frame);
    // under instant build a due research finishes at once (the original's goto)
    if s.s(EE_UNITS_UC_INSTANT_BUILD) == 0 && left > 0 {
        return;
    }
    s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
    if let Some((technology, bundeswehr)) = s.h.due_research(unit) {
        if bundeswehr {
            play_unit_effect(s.h, class, unit, technology);
        }
        s.s(EE_UNITS_UC_PLAY_NO_EFFECT);
        s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
        if !bundeswehr {
            s.h.research(unit, technology);
        }
    }
}

/// `BasicPriestUpdateConversion(unit)`: a conversion worked with enough faith (stopped at an ally or own unit; the
/// effects shown and the owner warned; after the minimum time a try a second, converting on success).
fn update_conversion<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    convert: impl FnMut(&mut H, u64) -> u64,
) {
    let mut s = S { h: &mut *h, class, unit };
    if s.h.power(unit) < s.h.cost(unit) {
        return;
    }
    let target = s.h.target(unit);
    if !s.h.is_enemy(unit, target) {
        s.h.release(unit);
        s.h.clear_goals(unit);
        hide_conversion(s.h, class, unit);
        if s.s(EE_UNITS_UC_GOAL_STATE_SELF) == 0 {
            s.b(EE_UNITS_UC_START_ACTION_SELF, ACTION_IDLE);
        }
        s.s(EE_UNITS_UC_CLASS_ACTION_CHANGED);
        return;
    }
    if s.h.indicator(unit) == u32::MAX {
        let effect = crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32;
        let mut handle = 0;
        if s.h.create_effect(target, effect, &mut handle) && s.h.indicator(unit) != handle {
            s.h.edit_unit(unit, UnitEdit::ConversionEffect(handle));
        }
        show_conversion(s.h, class, unit);
        s.h.warn(unit, target);
    }
    if s.s(EE_UNITS_UC_WORLD_IN_CINEMATIC) != 0 || s.h.too_soon(unit, class) {
        return;
    }
    let work_timer = s.h.elapsed(unit);
    let tick_seconds = s.float(EE_UNITS_UC_TICK_SECONDS, 0, 0);
    let i = s.h.attempt(unit, target, work_timer, tick_seconds);
    let o = crate::combat::captured::ee_combat_conversion_captured(&i);
    let time = o.timer;
    if o.due != 0 {
        if s.h.random() <= o.threshold && (s.a(EE_UNITS_UC_TILE_NODE, target) == 0 || s.h.available(target)) {
            convert_target(s.h, class, unit, target, convert);
        } else {
            s.h.edit_unit(unit, UnitEdit::WorkTimer(o.miss_timer as i32));
        }
    } else {
        s.h.edit_unit(unit, UnitEdit::WorkTimer(time as i32));
    }
}

/// `BasicPriestConvertTarget(unit, target)`: the target converted to the priest's player (with area conversion,
/// every convertible seen unit nearby too), the faith spent, the creation sound for the two players involved.
fn convert_target<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    target: u64,
    mut convert: impl FnMut(&mut H, u64) -> u64,
) {
    let mut s = S { h: &mut *h, class, unit };
    let old_player = s.h.owner(target);
    s.h.release(unit);
    hide_conversion(s.h, class, unit);
    let converted = convert(s.h, target);
    let stats = s.h.stats(converted);
    if s.h.area_conversion(unit) {
        let mut location = [0.; 3];
        s.point(EE_UNITS_UC_LOCATION, converted, 0, 0, &mut location);
        let near = s.h.nearby(location);
        for &other in near.iter().rev() {
            if s.a(EE_UNITS_UC_COMPLEX_OF, other) != 0 && s.h.seen(unit, other) {
                let complex = s.a(EE_UNITS_UC_COMPLEX_OF, other) as u64;
                if can_convert(s.h, unit, complex).0 {
                    convert(s.h, other);
                }
            }
        }
    }
    let cost = s.h.cost(unit);
    s.h.edit_unit(unit, UnitEdit::SpendFaith(cost));
    if s.h.started(unit) {
        s.h.edit_unit(unit, UnitEdit::ClearConversionStart);
    }
    let sound = s.h.creation_sound(stats);
    if sound != 0 && s.h.involved(unit, old_player) {
        s.h.play_full(sound);
    }
}

trait ConversionHost: UcHost {
    fn power(&self, unit: u64) -> i64;
    fn cost(&mut self, unit: u64) -> i64;
    fn target(&self, unit: u64) -> u64;
    fn is_enemy(&self, unit: u64, target: u64) -> bool;
    fn release(&mut self, unit: u64);
    fn clear_goals(&mut self, unit: u64);
    fn indicator(&self, unit: u64) -> u32;
    fn create_effect(&mut self, unit: u64, effect: u32, handle: &mut u32) -> bool;
    fn warn(&mut self, unit: u64, target: u64);
    fn too_soon(&self, unit: u64, class: u64) -> bool;
    fn elapsed(&mut self, unit: u64) -> i32;
    fn attempt(&self, unit: u64, target: u64, work_timer: i32, tick_seconds: f32) -> EeCombatConversionIn;
    fn random(&mut self) -> f32;
    fn available(&self, target: u64) -> bool;
    fn owner(&self, unit: u64) -> u64;
    fn stats(&self, unit: u64) -> u64;
    fn area_conversion(&self, unit: u64) -> bool;
    fn nearby(&self, at: [f32; 3]) -> Vec<u64>;
    fn seen(&self, unit: u64, other: u64) -> bool;
    fn started(&self, unit: u64) -> bool;
    fn creation_sound(&self, stats: u64) -> u64;
    fn involved(&self, unit: u64, old_player: u64) -> bool;
    fn play_full(&mut self, sound: u64);
    fn temple(&self, class: u64) -> bool;
    fn swirl(&self, unit: u64) -> u32;
    fn smoke(&self, unit: u64) -> u32;
    fn play_tower(&mut self, at: [f32; 3]);
    fn destroy(&mut self, handle: u32);
    fn conversion_input(&mut self, priest: u64, target: u64) -> EeCombatCanConvertIn;
}

/// Missing ammunition skips the damage table, including its world access.
fn conversion_damage(ammo: i32, lookup: impl FnOnce(i32) -> f32) -> f32 {
    if ammo < 0 {
        0.
    } else {
        lookup(ammo)
    }
}

/// Record the same inputs that determined the answer, including when no flag is written.
fn can_convert<H: ConversionHost + ?Sized>(h: &mut H, priest: u64, target: u64) -> (bool, Option<bool>) {
    let i = h.conversion_input(priest, target);
    let o: EeCombatCanConvertOut = decide_can_convert(&i);
    let flag = (o.flag_written != 0).then_some(o.flag != 0);
    h.capture_formula(crate::combat::captured::UnitCapture::CanConvert { input: &i, output: &o });
    (o.result != 0, flag)
}

/// `BasicPriestShowConversionEffects(unit)`: a temple not already showing them starts the tower swirl and smoke
/// effects and plays the tower convert sound.
fn show_conversion<H: ConversionHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    if !h.temple(class) || h.swirl(unit) != 0 {
        return;
    }
    let mut handle = 0;
    if h.create_effect(unit, PRIEST_TOWER_EFFECTS[0], &mut handle) {
        h.edit_unit(unit, UnitEdit::Cloaked(handle));
    }
    if h.create_effect(unit, PRIEST_TOWER_EFFECTS[1], &mut handle) {
        h.edit_unit(unit, UnitEdit::GrowTime(handle));
    }
    let mut at = [0.; 3];
    S { h: &mut *h, class, unit }.point(EE_UNITS_UC_POSITION, unit, 0, 0, &mut at);
    h.play_tower(at);
}

/// The signed swirl handle and unsigned smoke handle have different sentinels.
fn hide_conversion<H: ConversionHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    if !h.temple(class) {
        return;
    }
    let swirl = h.swirl(unit);
    if swirl as i32 > 0 {
        h.destroy(swirl);
        h.edit_unit(unit, UnitEdit::Cloaked(0));
    }
    let smoke = h.smoke(unit);
    if smoke != 0 {
        h.destroy(smoke);
        h.edit_unit(unit, UnitEdit::GrowTime(0));
    }
}

/// Timer inputs, the store mirror and the USTM digest all belong to a single step.
#[derive(Clone, Copy)]
pub(super) enum TimerStep {
    Combat(i32),
    HealSearch(f32),
    Rotting(i32),
    ResourcesRotting(i32),
}

impl TimerStep {
    fn apply_in(self, w: &mut crate::World, handle: u64, capture: bool) -> Option<i32> {
        use crate::units::step;
        let key = w.units().id_of_handle(handle)?;
        let unit = w.units().get(key)?;
        let id = unit.rts.mUnitID;
        match self {
            Self::Combat(tick) => {
                // Both timers use the same physics tick. Resolve the unit once, then preserve
                // the individual store checks, conditional writes and USTM records in order.
                let timers = [
                    (step::EE_UNITS_STEP_RELOAD, STEP_KIND_RELOAD, unit.complex.mReloadTimer),
                    (step::EE_UNITS_STEP_TARGET_SEARCH, STEP_KIND_TARGET_SEARCH, unit.complex.mTargetSearchTimer),
                ];
                for (which, kind, before) in timers {
                    let written = w.with_unit_store_ctx(|s, d| {
                        step::step_countdown(s, &mut d.reads, id, handle, which, i64::from(before), i64::from(tick))
                    });
                    if let Some(time) = written {
                        let c = &mut w.units_mut().get_mut(key)?.complex;
                        if which == step::EE_UNITS_STEP_RELOAD {
                            c.mReloadTimer = time as i32;
                        } else {
                            c.mTargetSearchTimer = time as i32;
                        }
                    }
                    if capture {
                        let after = written.map_or(before, |n| n as i32);
                        w.unit_diagnostics.notes.step(
                            kind,
                            id,
                            &[before as u32, tick as u32, u32::from(written.is_some()), after as u32],
                        );
                    }
                }
            }
            Self::HealSearch(tick) => {
                let before = unit.complex.mHealSearchTimer;
                let written = w.with_unit_store_ctx(|s, d| step::step_heal(s, &mut d.reads, id, handle, before, tick));
                if let Some(time) = written {
                    w.units_mut().get_mut(key)?.complex.mHealSearchTimer = time;
                }
                if capture {
                    w.unit_diagnostics.notes.step(
                        STEP_KIND_HEAL_SEARCH,
                        id,
                        &[
                            before.to_bits(),
                            tick.to_bits(),
                            u32::from(written.is_some()),
                            written.unwrap_or(before).to_bits(),
                        ],
                    );
                }
            }
            Self::Rotting(tick) => {
                let before = unit.complex.mRottingAwayTime;
                let time = w.with_unit_store_ctx(|s, d| {
                    step::step_rotting(s, &mut d.reads, id, handle, i64::from(before), i64::from(tick))
                }) as i32;
                w.units_mut().get_mut(key)?.complex.mRottingAwayTime = time;
                if capture {
                    w.unit_diagnostics.notes.step(STEP_KIND_ROTTING, id, &[before as u32, tick as u32, time as u32]);
                }
                return Some(time);
            }
            Self::ResourcesRotting(tick) => {
                let before = unit.complex.mRottingAwayTime;
                let amount_before = unit.unit.mResourceAmount;
                let (time, amount) = w.with_unit_store_ctx(|s, d| {
                    step::step_resources_rotting(
                        s,
                        &mut d.reads,
                        id,
                        handle,
                        i64::from(before),
                        i64::from(amount_before),
                        i64::from(tick),
                    )
                });
                let dest = w.units_mut().get_mut(key)?;
                if let Some(amount) = amount {
                    dest.unit.mResourceAmount = amount as i32;
                }
                dest.complex.mRottingAwayTime = time as i32;
                if capture {
                    let after = dest.unit.mResourceAmount;
                    w.unit_diagnostics.notes.step(
                        STEP_KIND_RESOURCES_ROTTING,
                        id,
                        &[before as u32, amount_before as u32, tick as u32, time as u32, after as u32],
                    );
                }
            }
        }
        Some(0)
    }

    #[cfg(not(test))]
    fn apply(handle: u64, step: impl FnOnce(i32, f32) -> Self) -> i32 {
        crate::world::game_hooks::with_world_mut(|w| {
            let capture = w.recording.active();
            // Both addresses come from the installed world and physics records.
            // The address getters perform no simulation work or registration.
            let (ms, seconds) = crate::world::WorldView::from_world(w)
                .and_then(|view| view.physics())
                .map(|p| (p.get().mTickTimeMs as i32, p.get().mTickTime))
                .unwrap_or_default();
            step(ms, seconds).apply_in(w, handle, capture).unwrap_or(0)
        })
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use std::os::raw::c_void;

    use crate::units::uc_body::game::Game;
    use crate::units::{audio, cu_body, host_fwd, rec};

    impl CitizenHost for Game {
        fn queue_requires_idle(&self, unit: u64) -> bool {
            crate::units::rec::with_world_unit(unit, |world, u| {
                u.owned_goal_queue(0)
                    .is_some_and(|q| (0..q.goals.len()).rev().any(|index| idle_for_goal(queued_kind(world, u, index))))
            })
            .unwrap_or(false)
        }
        fn research(&mut self, unit: u64, technology: i64) {
            crate::units::tech_cases::research_unit(unit, technology);
        }
        fn removal_media(&mut self, unit: u64) -> ee_data::generated::rules_gen::EpochMedia {
            let epoch = crate::units::rec::with_read(|t| {
                Some(crate::units::rec::unit_view(t, unit)?.player()?.tech_tree()?.current_epoch())
            });
            let Some(epoch) = epoch else { return Default::default() };
            let epochs = &crate::tech::civ::rules().epochs;
            epochs.get((epoch.max(0) as usize).min(epochs.len().saturating_sub(1))).cloned().unwrap_or_default()
        }
        fn epoch_sound(&self, unit: u64, thunder: bool) -> u64 {
            let epoch = crate::units::host_fwd::player_epoch(crate::units::rec::unit_player_handle(unit));
            crate::units::host_fwd::epoch_sound(epoch, thunder)
        }
        fn place_effect(&mut self, id: u32, [x, y, z]: [f32; 3]) {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            effects().create(&EffectRequest {
                graphic_effect: crate::units::host_fwd::graphic_effect(id),
                place: EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint { x, y, z } },
            });
        }
        fn sound_at(&self, at: [f32; 3]) -> [f32; 3] {
            crate::units::uu_ffi::compute_sound(1., at)
        }
        fn play_sound(&mut self, sound: u64, params: [f32; 3]) {
            crate::units::audio::one_shot(sound as usize, params);
        }
        fn work_timer(&self, unit: u64) -> i32 {
            crate::units::rec::with_unit(unit, |u| u.complex.mWorkTimer).unwrap_or_default()
        }
        fn work(&mut self, goal: u64, unit: u64) {
            crate::units::goal_obj::invoke(goal, crate::units::rust_goal::EE_UNITS_GOAL_WORK, (unit, 0));
        }
        fn fanaticism(&mut self, unit: u64) {
            crate::units::cu_life::pulse_live_colors(&mut crate::units::cu_body::game::Game::default(), unit);
        }
        fn current_research(&self, unit: u64) -> i64 {
            crate::units::rec::with_unit(unit, |u| i64::from(u.complex.mCurrentResearch)).unwrap_or_default()
        }
        fn due_research(&mut self, unit: u64) -> Option<(i64, bool)> {
            crate::units::tech_cases::due_research(unit)
        }
    }

    impl ConversionHost for Game {
        fn power(&self, unit: u64) -> i64 {
            rec::with_unit(unit, |u| i64::from(u.complex.mPower)).unwrap_or_default()
        }
        fn cost(&mut self, unit: u64) -> i64 {
            crate::units::uc_host_fwd::conversion_cost(unit)
        }
        fn target(&self, unit: u64) -> u64 {
            let goal = rec::with_unit(unit, |u| u.complex.mGoalState).flatten().map_or(0, crate::ids::GoalId::to_raw);
            if goal == 0
                || crate::units::goal_obj::goal_kind_at(goal as usize)
                    != crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8
            {
                return 0;
            }
            crate::combat::goal_attack::attack_of(goal).target
        }
        fn is_enemy(&self, unit: u64, target: u64) -> bool {
            rec::with_read(|t| {
                let owner = rec::unit_view(t, unit)?.player()?;
                let other = rec::unit_view(t, target)?.player()?;
                Some(owner.handle() != other.handle() && owner.enemy(other.id() as usize) != 0)
            })
            .unwrap_or(false)
        }
        fn release(&mut self, unit: u64) {
            crate::units::cu_world::release_conversion_effect(&mut cu_body::game::Game::default(), unit);
        }
        fn clear_goals(&mut self, unit: u64) {
            crate::units::cu_life::clear_goals(&mut cu_body::game::Game::default(), unit, 0);
        }
        fn indicator(&self, unit: u64) -> u32 {
            rec::with_unit(unit, |u| u.complex.mConversionEffect.mValue).unwrap_or_default()
        }
        fn create_effect(&mut self, unit: u64, effect: u32, handle: &mut u32) -> bool {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            let created = effects().create(&EffectRequest {
                graphic_effect: host_fwd::graphic_effect(effect),
                place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
            });
            if !created.handle.is_none() {
                *handle = created.handle.0;
            }
            created.result == 0
        }
        fn warn(&mut self, unit: u64, target: u64) {
            let pos = |u: &crate::world::Unit| (u.rts.mTileX, u.rts.mTileY);
            if let (Some((x, y)), Some(from)) = (rec::with_unit(target, pos), rec::with_unit(unit, pos)) {
                host_fwd::add_event(rec::unit_player_handle(target), x, y, from, 1, -1);
            }
        }
        fn too_soon(&self, unit: u64, class: u64) -> bool {
            let now = crate::units::cu_view::game_time() as u32;
            let start = rec::with_unit(unit, |u| u.complex.mConversionStartTime).unwrap_or_default();
            let min = rec::with_class(class, |c| c.unit_class().fields.mMinConversionTime as u32).unwrap_or_default();
            now.wrapping_sub(start) < min
        }
        fn elapsed(&mut self, unit: u64) -> i32 {
            self.work_timer(unit)
        }
        fn attempt(&self, unit: u64, target: u64, work_timer: i32, tick_seconds: f32) -> EeCombatConversionIn {
            let resistance = rec::with_unit_stats(target, |s| s.mConversionResistance).unwrap_or_default();
            let adaptation = resistance == 1.
                && host_fwd::has_power(unit, crate::tech_consts::EECivPowerID::kCivPowerAdaptation as i32) != 0
                && !crate::units::uc_is::ee_units_uc_is(
                    rec::unit_class_handle(unit),
                    crate::units::uc_is::EE_UNITS_UC_IS_CRUSADER,
                )
                && !rec::with_unit_class(unit, |_, c| c.fields.mCategory as i64 == CATEGORY_BUILDING_PRIEST)
                    .unwrap_or(false)
                && rec::with_unit_class(target, |_, c| c.fields.mUnitType as i64 == UNIT_TYPE_TOWN_CENTER)
                    .unwrap_or(false);
            let rate = rec::with_unit_stats(unit, |s| s.mConversionRate).unwrap_or_default();
            let factor =
                rec::with_read(|t| Some(rec::unit_view(t, target)?.player()?.player().fields.mConversionFactor))
                    .unwrap_or_default();
            EeCombatConversionIn {
                work_timer,
                tick_seconds,
                resistance,
                adaptation: i32::from(adaptation),
                rate,
                factor,
            }
        }
        fn random(&mut self) -> f32 {
            crate::units::uc_view::physics_generate()
        }
        fn available(&self, target: u64) -> bool {
            rec::with_unit(rec::complex_handle(target), |u| {
                !u.complex.mIsDisabled || matches!(u.complex.mDisabledReason, 0x1a | 0x1c)
            })
            .unwrap_or(true)
        }
        fn owner(&self, unit: u64) -> u64 {
            rec::unit_player_handle(unit)
        }
        fn stats(&self, unit: u64) -> u64 {
            rec::with_unit(unit, |u| crate::ids::StatsHandle::opt_u64(u.unit.mStats)).unwrap_or_default()
        }
        fn area_conversion(&self, unit: u64) -> bool {
            rec::with_read(|t| Some(rec::unit_view(t, unit)?.player()?.player().fields.mAreaConversion))
                .unwrap_or(false)
        }
        fn nearby(&self, at: [f32; 3]) -> Vec<u64> {
            let radius = ee_data::tables::ee_data_world_entry(35).mFloatValue;
            crate::units::uu_ffi::units_near(at, radius)
        }
        fn seen(&self, unit: u64, other: u64) -> bool {
            rec::with_read(|t| {
                let player = rec::unit_view(t, unit).and_then(|u| u.player());
                let pid = player.as_ref().map_or(0, |p| p.id() as usize);
                rec::unit_view(t, other).and_then(|u| u.tile()).is_some_and(|tile| tile.visibility(pid) > 1)
                    || player.is_some_and(|p| p.sees_all())
            })
        }
        fn started(&self, unit: u64) -> bool {
            rec::with_unit(unit, |u| u.complex.mConversionStartTime != 0).unwrap_or(false)
        }
        fn creation_sound(&self, stats: u64) -> u64 {
            rec::with_read(|t| rec::stats_view(t, stats).map_or(0, |s| s.links().mCreationSound.raw() as u64))
        }
        fn involved(&self, unit: u64, old_player: u64) -> bool {
            let owner = self.owner(unit);
            let current = crate::units::cu_view::current_player().unwrap_or_default();
            owner == current || old_player == current
        }
        fn play_full(&mut self, sound: u64) {
            audio::play(sound, audio::Playback::Once([1., 0., 1.]));
        }
        fn temple(&self, class: u64) -> bool {
            rec::with_class(class, |c| c.category() as i64 == CATEGORY_BUILDING_PRIEST).unwrap_or(false)
        }
        fn swirl(&self, unit: u64) -> u32 {
            rec::with_unit(unit, |u| u.complex.mCloaked).unwrap_or_default()
        }
        fn smoke(&self, unit: u64) -> u32 {
            rec::with_unit(unit, |u| u.complex.mGrowTime).unwrap_or_default()
        }
        fn play_tower(&mut self, at: [f32; 3]) {
            let sound = crate::world::game_hooks::shared()
                .sounds
                .handle(crate::game_ids::EESoundID::kSoundPriestTowerConvert as u32) as u64;
            let params = crate::units::uu_ffi::compute_sound(audio::volume(sound), at);
            audio::play(sound, audio::Playback::Once(params));
        }
        fn destroy(&mut self, handle: u32) {
            host_fwd::destroy_effect(handle);
        }
        fn conversion_input(&mut self, priest: u64, target: u64) -> EeCombatCanConvertIn {
            use crate::units::{host_fwd, rec, uc_host_fwd, uc_is};
            let cost = uc_host_fwd::conversion_cost(priest) as i32;
            let mut i = EeCombatCanConvertIn { cost, same_category: 1, ..Default::default() };
            // The class and player queries may call other simulation bodies. Keep
            // their order and never hold a mutable world borrow across them.
            rec::with_read(|t| {
                let p = rec::unit_view(t, priest);
                let u = rec::unit_view(t, target);
                if let Some(p) = &p {
                    [i.priest_x, i.priest_y, i.priest_z] = p.location();
                }
                if let Some(u) = &u {
                    [i.target_x, i.target_y, i.target_z] = u.location();
                }
                let (Some(p), Some(u)) = (p, u) else { return };
                let pc = p.class();
                let tc = u.class();
                let category = pc.as_ref().map_or(0, |c| c.category() as i64);
                i.crusader = i32::from(
                    pc.as_ref().is_some_and(|c| uc_is::ee_units_uc_is(c.handle(), uc_is::EE_UNITS_UC_IS_CRUSADER)),
                );
                i.building_priest = i32::from(category == CATEGORY_BUILDING_PRIEST);
                i.adaptation =
                    host_fwd::has_power(priest, crate::tech_consts::EECivPowerID::kCivPowerAdaptation as i32) as i32;
                let (owner, other) = (p.player(), u.player());
                i.same_player =
                    i32::from(owner.as_ref().map_or(0, |x| x.handle()) == other.as_ref().map_or(0, |x| x.handle()));
                if let (Some(owner), Some(other)) = (&owner, &other) {
                    i.enemy = i32::from(owner.enemy(other.id() as usize) != 0);
                }
                if let Some(stats) = p.stats() {
                    let fields = &stats.upgrade().fields;
                    i.conversion_rate = fields.mConversionRate;
                    i.converts_priests = i32::from(fields.mConvertsPriests);
                    i.converts_buildings = i32::from(fields.mConvertsBuildings);
                    i.range = stats.range();
                }
                let fields = u.complex_fields();
                i.target_disabled = i32::from(fields.mIsDisabled);
                i.target_protected = i32::from(fields.mIsDisabled && matches!(fields.mDisabledReason, 0x1a | 0x1c));
                i.resistance = u.stats().map_or(0., |stats| stats.upgrade().fields.mConversionResistance);
                i.target_hit_points = u.hit_points() as i32;
                if let Some(c) = &tc {
                    let ty = c.unit_type() as i64;
                    i.target_town_center = i32::from(ty == UNIT_TYPE_TOWN_CENTER);
                    i.target_settlement = i32::from(ty == UNIT_TYPE_SETTLEMENT);
                    i.attackable = i32::from(!c.unit_class().fields.mIsFlare);
                    i.target_cyber = i32::from(c.unit_class().fields.mIsCyber);
                    let cat = c.category();
                    i.target_land_priest = i32::from(cat as i64 == CATEGORY_LAND_PRIEST);
                    i.target_land_building = i32::from(
                        cat < 256
                            && matches!(
                                crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES
                                    [crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING]
                                    [cat as usize],
                                1 | 3
                            ),
                    );
                    if let Some(pc) = &pc {
                        i.damage = conversion_damage(pc.unit_class().fields.mAmmoType, |ammo| {
                            crate::combat::damage_table::ee_combat_damage_factor(c.family() as i32, ammo)
                        });
                    }
                }
                i.same_category = i32::from(category == tc.as_ref().map_or(0, |c| c.category() as i64));
                i.power = p.power() as i32;
                i.at_copper = i32::from(
                    owner.and_then(|x| x.tech_tree()).is_some_and(|tree| tree.current_epoch() >= TECH_EPOCH_COPPER),
                );
                i.priest_cyber = i32::from(pc.is_some_and(|c| c.unit_class().fields.mIsCyber));
                i.shielded = i32::from(
                    crate::units::u12a_small::game::call(
                        crate::units::u12a_small::EE_UNITS_CU_T_DO_HAS_EFFECT,
                        [target, 0],
                        [4, 0],
                        [0.; 3],
                    ) != 0,
                );
            });
            i
        }
    }

    pub fn play_effect(unit: u64, technology: i32) {
        play_unit_effect(&mut Game::default(), 0, unit, i64::from(technology));
    }

    pub(crate) fn citizen(class: u64, unit: u64) {
        update_citizen(&mut Game::default(), class, unit);
    }

    pub(crate) fn hide_effects(class: u64, unit: u64) {
        hide_conversion(&mut Game::default(), class, unit);
    }

    pub(crate) fn heal_search(unit: u64) {
        TimerStep::apply(unit, |_, seconds| TimerStep::HealSearch(seconds));
    }
    pub(crate) fn rotting_time(unit: u64) -> i32 {
        TimerStep::apply(unit, |ms, _| TimerStep::Rotting(ms))
    }
    pub(crate) fn resources_rotting(unit: u64) {
        TimerStep::apply(unit, |ms, _| TimerStep::ResourcesRotting(ms));
    }

    /// Both temple and basic priest updates end with this action. Each target
    /// observes the current owner after any effects from earlier conversions.
    pub(crate) fn convert_due(class: u64, unit: u64, mut commands: impl FnMut(crate::units::uu_body::UnitAction)) {
        update_conversion(&mut Game::default(), class, unit, |h, target| {
            // Resolve the same live or staged owner as creation and use the
            // player's actual ID, which can differ from its staging slot.
            let id = S { h, class, unit }.s(EE_UNITS_UC_UNIT_PLAYER_ID);
            crate::units::uu_body::game::convert(target, id, true, &mut commands)
        });
    }

    /// No host statement can intervene between a unit's reload and target-search countdowns.
    pub(crate) fn combat_timers(unit: u64) {
        TimerStep::apply(unit, |ms, _| TimerStep::Combat(ms));
    }

    /// The shield status belongs to this query. Cyber units skip the shield check.
    pub(crate) fn conversion(priest: u64, target: u64) -> (bool, Option<bool>) {
        can_convert(&mut Game::default(), priest, target)
    }

    /// `EECanConvert(priest, target, flag)`: whether the priest can convert the target now; `flag` written when the
    /// decision writes it.
    pub fn ee_units_ucp_can_convert(priest: *mut c_void, target: *mut c_void, flag: &mut bool) -> bool {
        let (result, written) = conversion(priest as usize as u64, target as usize as u64);
        if let Some(value) = written {
            *flag = value;
        }
        result
    }
}

#[cfg(test)]
#[path = "ucp_people_tests.rs"]
mod tests;
