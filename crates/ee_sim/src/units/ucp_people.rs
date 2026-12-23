//! Citizen research, priest conversion decisions, and unit step timers.
//! Effects are queued under the world borrow. Sound playback, player warnings
//! and commands run after release. Captures include the formula inputs used.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::captured::FormulaTrace;
use crate::combat::decide::{can_convert as decide_can_convert, EeCombatCanConvertIn, EeCombatCanConvertOut};
use crate::combat::EeCombatConversionIn;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::cu_life::{PulseSample, PulseTint};
use crate::units::rec::UnitRef;
use crate::units::uc_body::*;
use crate::units::unit_queries::UnitQueries;
use ee_data::mod_events::{ScriptValue, SimEvent};

const GOAL_ATTACK_UNIT: i64 = 2;
const GOAL_LOAD_TRANSPORT: i64 = 7;
const GOAL_EXPLORE: i64 = 10;
const ACTION_IDLE: u32 = 5000;
const ACTION_REPAIR_BUILDING: u32 = 4002;
const ACTION_GATHER_RESOURCE: u32 = 4004;
const TECH_NONE: i64 = 100000;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
#[cfg(not(test))]
const CATEGORY_LAND_PRIEST: i64 = 0xd;
const UNIT_TYPE_TOWN_CENTER: i64 = ee_data::known::unit::B_TOWN_CENTER as i64;
#[cfg(not(test))]
const UNIT_TYPE_SETTLEMENT: i64 = ee_data::known::unit::B_SETTLEMENT as i64;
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
    crate::units::goal_obj::goal_kind_at_in(world, goal)
}

impl crate::units::step::UnitStep<'_> {
    // Only the preparation is atomic. Research may kill the unit, so its
    // later health check must resolve the record again after the callbacks.
    fn prepare_research(self) -> Option<bool> {
        let u = self.world.units().get(self.key?)?;
        if u.unit.mHitPoints <= 0 {
            return None;
        }
        let stop = u
            .owned_goal_queue(0)
            .is_some_and(|q| (0..q.goals.len()).rev().any(|index| idle_for_goal(queued_kind(self.world, u, index))));
        UnitEdit::ClearResourceAmount.apply_in(self.world, self.handle)?;
        Some(stop)
    }
}

use crate::world::graphic_effects::GraphicEffects;
use std::sync::Arc;

struct RemovalMedia {
    sound: crate::units::audio::Cue,
    media: ee_data::generated::rules_gen::EpochMedia,
    effects: Arc<GraphicEffects>,
}

trait CitizenHost: UcHost {
    #[cfg(test)]
    fn research(&mut self, unit: Option<UnitHandle>, technology: i64);
    fn removal_media(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World)
        -> Option<([f32; 3], RemovalMedia)>;
    fn thunder_sound(
        &mut self,
        unit: Option<UnitHandle>,
        every: u32,
        sim_world: &crate::World,
    ) -> Option<crate::units::audio::Cue>;
    fn place_effect(&mut self, effects: &GraphicEffects, id: u32, at: [f32; 3], sim_world: &mut crate::World);
    fn sound_at(&self, at: [f32; 3], sim_world: &crate::World) -> [f32; 3];
    fn play_sound(&mut self, sound: crate::units::audio::Cue, params: [f32; 3], sim_world: &mut crate::World) {
        sound.one_shot(self.action_owner(), params, sim_world);
    }
    fn citizen_stage(&mut self, unit: UnitRef, stage: CitizenStage, sim_world: &mut crate::World) -> CitizenAction;
    fn work(&mut self, goal: GoalId, unit: Option<UnitHandle>, sim_world: &mut crate::World);
}

fn idle_for_goal(kind: u8) -> bool {
    let kind = i64::from(kind);
    kind == 0 || (kind > GOAL_ATTACK_UNIT && kind != GOAL_LOAD_TRANSPORT && kind != GOAL_EXPLORE)
}

fn thunder_due(id: u32, every: u32) -> bool {
    every != 0 && id.is_multiple_of(every)
}

fn finish_citizen<H: CitizenHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: Option<i64>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::tech_cases::ResearchChange::FinishProduction { technology: technology.map(|id| id as i32) }.run(
            h.action_owner(),
            unit,
            sim_world,
        );
    }
    #[cfg(test)]
    {
        h.stop_unit_effect(unit, sim_world);
        h.edit_unit(unit, UnitEdit::ProductionTime(0), sim_world);
        if let Some(technology) = technology {
            h.research(unit, technology);
        }
    }
}

/// `EEPlayUnitEffect(unit, technology)`: the technology researched on the unit (idling it unless only attack, load
/// or explore goals are queued); if that kills it, the epoch's removal effects and thunder where it stood.
fn play_unit_effect<H: CitizenHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: i64,
    stop: bool,
    sim_world: &mut crate::World,
) {
    if stop {
        h.start_unit_action(unit, ACTION_IDLE, sim_world);
        h.unit_action_changed(unit, sim_world);
    }
    finish_citizen(h, unit, Some(technology), sim_world);
    let Some((position, RemovalMedia { sound, media, effects })) = h.removal_media(unit, sim_world) else { return };
    for effect in media.removal_effects {
        h.place_effect(&effects, effect as u32, position, sim_world);
    }
    if sound.handle == 0 {
        return;
    }
    let mut params = h.sound_at(position, sim_world);
    if media.removal_pitch_offset != 0.0 {
        let pitch = params[2] + media.removal_pitch_offset;
        params[2] = if -1.0 < pitch { pitch } else { -1.0 };
    }
    h.play_sound(sound, params, sim_world);
    let every = media.removal_thunder_every as u32;
    if every == 0 {
        return;
    }
    let Some(thunder) = h.thunder_sound(unit, every, sim_world) else { return };
    if thunder.handle != 0 {
        let params = h.sound_at(position, sim_world);
        h.play_sound(thunder, params, sim_world);
    }
}

/// A positive countdown is clamped in storage. Its signed remainder must be
/// carried past the goal callback, which can install the next work interval.
fn advance_work_timer(timer: i32, tick: i32, store: impl FnOnce(i32)) -> Option<i32> {
    match timer.cmp(&0) {
        std::cmp::Ordering::Less => None,
        std::cmp::Ordering::Equal => Some(0),
        std::cmp::Ordering::Greater => {
            let step = timer.wrapping_sub(if tick == 0 { 1 } else { tick });
            store(step.max(0));
            (step <= 0).then_some(step)
        }
    }
}

enum CitizenStage {
    Start,
    AfterWork(i32),
    AfterPalette(PulseTint),
    ExplicitEffect(i64),
}

enum CitizenAction {
    Work { goal: GoalId, step: i32 },
    Sample(PulseSample),
    Research(i64),
    Effect { technology: i64, stop: Option<bool> },
    Done,
}

impl CitizenAction {
    fn effect(world: &mut crate::World, unit: UnitRef, technology: i64) -> Self {
        let stop = crate::units::step::UnitStep::for_tick(world, unit).prepare_research();
        Self::Effect { technology, stop }
    }
}

fn due_work(world: &mut crate::World, unit: UnitRef) -> Option<(GoalId, i32)> {
    let id = unit.id_in(world.units())?;
    let timer = world.units().get(id)?.complex.mWorkTimer;
    let tick = if timer > 0 { world.simulation_clock().map_or(0, |p| p.mTickTimeMs) } else { 0 };
    let fields = &mut world.units_mut().get_mut(id)?.complex;
    let step = advance_work_timer(timer, tick, |value| fields.mWorkTimer = value)?;
    let goal = fields.mGoalState?;
    let action = crate::world::UnitView::from_world_id(world, id)?.command_type();
    is_work(action).then_some((goal, step))
}

impl CitizenStage {
    /// Work may restart the timer. Sampling the palette takes its own table
    /// lock. Carry only the data needed across those two boundaries.
    fn advance(self, world: &mut crate::World, unit: UnitRef) -> CitizenAction {
        use crate::units::step::UnitStep;
        match self {
            Self::ExplicitEffect(technology) => return CitizenAction::effect(world, unit, technology),
            Self::Start => {
                if let Some((goal, step)) = due_work(world, unit) {
                    return CitizenAction::Work { goal, step };
                }
            }
            Self::AfterWork(step) => {
                let id = unit.id_in(world.units());
                if let Some(worker) = id.and_then(|id| world.units_mut().get_mut(id)) {
                    let timer = &mut worker.complex.mWorkTimer;
                    if let Some(value) = restarted_timer(*timer, step) {
                        *timer = value;
                    }
                }
            }
            Self::AfterPalette(tint) => {
                tint.apply(UnitStep::for_tick(world, unit));
                return research_action(world, unit);
            }
        }
        if let Some(sample) = PulseSample::live(UnitStep::for_tick(world, unit)) {
            return CitizenAction::Sample(sample);
        }
        research_action(world, unit)
    }
}

fn research_action(world: &mut crate::World, unit: UnitRef) -> CitizenAction {
    match take_due_research(world, unit) {
        None => CitizenAction::Done,
        Some((technology, false)) => CitizenAction::Research(technology),
        Some((technology, true)) => CitizenAction::effect(world, unit, technology),
    }
}

fn is_work(action: u32) -> bool {
    action == ACTION_REPAIR_BUILDING || action == ACTION_GATHER_RESOURCE
}

fn restarted_timer(work: i32, step: i32) -> Option<i32> {
    (work > 0).then(|| if work > step.wrapping_neg() { work.wrapping_add(step) } else { 1 })
}

fn research_due(production_time: i32, frame: i32, instant: bool) -> bool {
    instant || production_time.wrapping_sub(if frame == 0 { 1 } else { frame }) <= 0
}

/// The expired timer is cleared even when the node is missing or produces
/// a unit. Effects and research callbacks run after this edit returns.
fn take_due_research(world: &mut crate::World, unit: UnitRef) -> Option<(i64, bool)> {
    let source = crate::units::unit_queries::UnitQueries { unit, class: None }.resolve(world);
    let fields = &source.unit()?.complex;
    if i64::from(fields.mCurrentResearch) == TECH_NONE {
        return None;
    }
    let frame = world.simulation_clock().map_or(0, |p| p.mTickTimeMs);
    if !research_due(fields.mProductionTime, frame, source.owner().is_some_and(|p| p.fields.mInstantBuild)) {
        return None;
    }
    UnitEdit::ProductionTime(0).apply_in(world, unit)?;
    crate::units::tech_cases::due_research(world, UnitHandle::from_u64(unit.handle)?)
}

/// `UpdateCitizen(unit)`: the work timer (the gather or repair goal worked when it runs out), then a due unit
/// research finished (at once under instant build); a Bundeswehr technology goes through `EEPlayUnitEffect`.
fn update_citizen<H: CitizenHost + ?Sized>(
    h: &mut H,
    unit: UnitRef,
    mut stage: CitizenStage,
    sim_world: &mut crate::World,
) {
    let queued = matches!(stage, CitizenStage::Start);
    loop {
        stage = match h.citizen_stage(unit, stage, sim_world) {
            CitizenAction::Work { goal, step } => {
                h.work(goal, UnitHandle::from_u64(unit.handle), sim_world);
                CitizenStage::AfterWork(step)
            }
            CitizenAction::Sample(sample) => CitizenStage::AfterPalette(sample.tint()),
            CitizenAction::Research(technology) => {
                return finish_citizen(h, UnitHandle::from_u64(unit.handle), Some(technology), sim_world)
            }
            CitizenAction::Effect { technology, stop } => {
                if let Some(stop) = stop {
                    play_unit_effect(h, UnitHandle::from_u64(unit.handle), technology, stop, sim_world);
                }
                // The normal citizen path always clears the production effect,
                // even if the technology found a dead unit or killed it.
                if queued {
                    finish_citizen(h, UnitHandle::from_u64(unit.handle), None, sim_world);
                }
                return;
            }
            CitizenAction::Done => return,
        }
    }
}

/// `BasicPriestUpdateConversion(unit)`: a conversion worked with enough faith (stopped at an ally or own unit; the
/// effects shown and the owner warned; after the minimum time a try a second, converting on success).
fn update_conversion<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    convert: impl FnMut(&mut H, Option<UnitHandle>, &mut crate::World) -> Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let Some(begin) = h.begin_conversion(class, unit, sim_world) else { return };
    let ConversionStart::Work { target, warn, tower } = begin else {
        h.release(unit, sim_world);
        h.clear_goals(unit, sim_world);
        h.finish_conversion(UnitQueries { unit, class }, None, sim_world);
        if h.current_goal(unit, sim_world).is_none() {
            h.start_unit_action(unit, ACTION_IDLE, sim_world);
        }
        h.class_action_changed(class, unit, sim_world);
        return;
    };
    if let Some((at, catalog)) = tower {
        h.play_tower(at, &catalog, sim_world);
    }
    let Some(attempt) = h.conversion_step(unit, class, target, warn, sim_world) else { return };
    if attempt.success && convert_target(h, class, unit, target, convert, sim_world) {
        return;
    }
    h.edit_unit(unit, UnitEdit::WorkTimer(attempt.timer), sim_world);
}

/// `BasicPriestConvertTarget(unit, target)`: the target converted to the priest's player (with area conversion,
/// every convertible seen unit nearby too), the faith spent, the creation sound for the two players involved.
fn convert_target<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    mut convert: impl FnMut(&mut H, Option<UnitHandle>, &mut crate::World) -> Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    // The random trace can reenter. Resolve the victim and its old player
    // together after the draw and before delivering the release.
    let Some(old_player) = h.finish_conversion(UnitQueries { unit, class }, Some(target), sim_world) else {
        return false;
    };
    let converted = convert(h, target, sim_world);
    let mut area = ConversionArea { converted, old_player, stats: None, near: Vec::new() };
    loop {
        match h.conversion_input(unit, ConversionQuery::Area(&mut area), sim_world) {
            ConversionProgress::Continue(check) => {
                let other = check.other;
                if check.evaluate(h, sim_world).0 {
                    convert(h, other, sim_world);
                }
            }
            ConversionProgress::Break(sound) => {
                if let Some(sound) = sound {
                    h.play_full(sound, sim_world);
                }
                break;
            }
        }
    }
    true
}

struct ConversionArea {
    converted: Option<UnitHandle>,
    old_player: Option<PlayerHandle>,
    stats: Option<u64>,
    near: Vec<UnitHandle>,
}

enum ConversionQuery<'a> {
    Direct(Option<UnitHandle>),
    Area(&'a mut ConversionArea),
}

#[cfg(not(test))]
impl ConversionQuery<'_> {
    /// Snapshot the area once, but resolve each complex part and its visibility
    /// after all previous conversions. Missing parts must not emit formula records.
    fn resolve(
        self,
        source: &crate::units::unit_queries::Target<'_>,
    ) -> std::ops::ControlFlow<ConversionSource, (Option<UnitHandle>, Option<UnitHandle>)> {
        use crate::units::rec;
        use ee_data::world_constants::EEWorldConstant;
        use std::ops::ControlFlow::{Break, Continue};
        let area = match self {
            Self::Direct(target) => return Continue((target, target)),
            Self::Area(area) => area,
        };
        let world = source.world;
        let player = source.view().and_then(|u| u.player_in(world));
        let stats = if let Some(saved) = area.stats {
            saved
        } else {
            let converted = rec::unit_in(world, area.converted);
            let stats = crate::ids::StatsHandle::opt_u64(converted.and_then(|u| u.unit.mStats));
            area.stats = Some(stats);
            if player.as_ref().is_some_and(|p| p.player().fields.mAreaConversion) {
                let radius = world.data.entry(EEWorldConstant::kWorldAreaConversionRadius as u32).mFloatValue;
                let location = converted.map_or([0.; 3], |u| {
                    let m = &u.physical_model.location.m;
                    [m[0][3], m[1][3], m[2][3]]
                });
                area.near = UnitHandle::list(crate::units::uu_ffi::units_near_in(world, location, radius));
            }
            stats
        };
        match area.next_visible(world, player.as_ref()) {
            Some(pair) => Continue(pair),
            None => Break(ConversionSource { stats, old_player: area.old_player }),
        }
    }
}

impl ConversionArea {
    fn next_visible(
        &mut self,
        world: &crate::World,
        player: Option<&crate::world::PlayerView<'_>>,
    ) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
        use crate::units::rec;
        let pid = player.map_or(0, |p| p.id() as usize);
        while let Some(other) = self.near.pop() {
            let other = Some(other);
            let complex = rec::complex_of(world, other);
            if complex.is_none() {
                continue;
            }
            let visible = crate::world::UnitView::from_world_handle(world, other)
                .and_then(|u| u.tile_in(world))
                .is_some_and(|tile| tile.visibility(pid) > 1)
                || player.is_some_and(|p| p.sees_all());
            if visible {
                return Some((other, complex));
            }
        }
        None
    }
}

fn spend_conversion_faith(world: &mut crate::World, unit: Option<UnitHandle>, cost: i32) {
    UnitEdit::SpendFaith(cost).apply_in(world, unit);
    if world.units().get_by_handle(unit).is_some_and(|u| u.complex.mConversionStartTime != 0) {
        UnitEdit::ClearConversionStart.apply_in(world, unit);
    }
}

fn claim_target(
    world: &mut crate::World,
    priest: Option<UnitHandle>,
    target: Option<UnitHandle>,
) -> Option<(Option<PlayerHandle>, bool)> {
    let other = crate::units::rec::unit_in(world, target);
    let linked = other.filter(|u| u.rts.mTileNode.is_some()).and_then(|u| world.units().get(u.unit.mComplexUnit?));
    if linked.is_some_and(|u| u.complex.mIsDisabled && !matches!(u.complex.mDisabledReason, 0x1a | 0x1c)) {
        return None;
    }
    let player = crate::units::rec::player_handle_in(world, other.and_then(|u| u.rts.mPlayer));
    let released = crate::units::cu_world::AttachedEffect::Conversion.enqueue_release(world, priest);
    Some((PlayerHandle::from_u64(player), released))
}

#[cfg(not(test))]
struct ConversionSource {
    stats: u64,
    old_player: Option<PlayerHandle>,
}

type TowerSound = ([f32; 3], Arc<crate::units::audio::Sounds>);

enum ConversionStart {
    Stop,
    Work { target: Option<UnitHandle>, warn: bool, tower: Option<TowerSound> },
}

struct ConversionEffects {
    indicator: u32,
    effects: Arc<GraphicEffects>,
}

impl ConversionEffects {
    fn read(world: &crate::World, priest: Option<&crate::world::Unit>) -> Self {
        Self {
            indicator: priest.map_or(0, |u| u.complex.mConversionEffect.mValue),
            effects: world.shared.graphic_effects.clone(),
        }
    }

    fn enemy_target(source: super::unit_queries::Target<'_>) -> Option<(Option<UnitHandle>, Self)> {
        let world = source.world;
        let priest = source.unit()?;
        let goal = world.goals().get(priest.complex.mGoalState?)?;
        if goal.kind != crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8 {
            return None;
        }
        let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return None };
        let owner = source.view()?.player_in(world)?;
        let other = crate::world::UnitView::from_world_handle(world, attack.target)?.player_in(world)?;
        (owner.handle() != other.handle() && owner.enemy(other.id() as usize) != 0)
            .then(|| (attack.target, Self::read(world, Some(priest))))
    }
}

/// Everything needed to run and trace one attempt after releasing the world.
struct ConversionStep {
    input: EeCombatConversionIn,
    trace: FormulaTrace,
}

fn has_adaptation(world: &crate::World, player: &crate::world::Player) -> bool {
    let power = crate::tech_consts::EECivPowerID::kCivPowerAdaptation as i32;
    crate::tech::civ::has_power(&world.data.rules, player.civilization.mPurchasedUpgrades.as_slice(), power)
}

struct ConversionAttempt {
    success: bool,
    // Applied on a miss, when no draw is due, or when the target disappears after a hit.
    timer: i32,
}

impl ConversionStep {
    /// `draw` is given the chance and draws against it (None: the draw went away).
    fn resolve(self, draw: impl FnOnce(f32) -> Option<bool>) -> Option<ConversionAttempt> {
        let o = self.trace.conversion(&self.input);
        Some(if o.due == 0 {
            ConversionAttempt { success: false, timer: o.timer }
        } else {
            ConversionAttempt { success: draw(o.threshold)?, timer: o.miss_timer }
        })
    }

    fn prepare(source: super::unit_queries::Target<'_>, target: Option<UnitHandle>) -> Option<Self> {
        use crate::units::cu_records::{FloatField, RecordQuery};
        use crate::units::unit_queries::UnitQueries;

        let world = source.world;
        if world.in_cinematic() {
            return None;
        }
        let priest = source.unit()?;
        let tick = world.simulation_clock();
        let now = tick.as_ref().map_or(0, |p| p.mGameTime as u32);
        let min = source.dispatch().map_or(0, |d| d.class.fields.mMinConversionTime as u32);
        if now.wrapping_sub(priest.complex.mConversionStartTime) < min {
            return None;
        }
        let other = (UnitQueries { unit: target, class: None }).resolve(world);
        let resistance = FloatField::ConversionResistance.resolve(world, target);
        let eligible = resistance == 1.
            && !priest
                .unit
                .mUnitClass
                .and_then(|id| world.class(id))
                .is_some_and(|c| c.fields.is_crusader() || c.fields.mCategory as i64 == CATEGORY_BUILDING_PRIEST)
            && other
                .unit()
                .and_then(|u| world.class(u.unit.mUnitClass?))
                .is_some_and(|c| c.fields.mUnitType as i64 == UNIT_TYPE_TOWN_CENTER);
        let adaptation = eligible
            && priest
                .rts
                .mPlayer
                .and_then(|id| world.player_by_handle(world.player_handle(id)))
                .is_some_and(|p| has_adaptation(world, p));
        let input = EeCombatConversionIn {
            work_timer: priest.complex.mWorkTimer,
            tick_seconds: tick.map_or(0., |p| p.mTickSeconds),
            resistance,
            adaptation: i32::from(adaptation),
            rate: source.stats().map_or(0., |s| s.mConversionRate),
            factor: other.view().and_then(|u| u.player_in(world)).map_or(0., |p| p.player().fields.mConversionFactor),
        };
        Some(Self { input, trace: FormulaTrace::for_session(&world.shared) })
    }
}

#[derive(Clone, Copy)]
enum TowerEffect {
    Swirl,
    Smoke,
}

impl TowerEffect {
    fn handle(self, swirl: u32, smoke: u32) -> Option<u32> {
        match self {
            Self::Swirl => (swirl as i32 > 0).then_some(swirl),
            Self::Smoke => (smoke != 0).then_some(smoke),
        }
    }
}

trait ConversionHost: UcHost {
    fn begin_conversion(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<ConversionStart>;
    fn release(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn finish_conversion(
        &mut self,
        priest: UnitQueries,
        target: Option<Option<UnitHandle>>,
        sim_world: &mut crate::World,
    ) -> Option<Option<PlayerHandle>>;
    fn conversion_step(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        target: Option<UnitHandle>,
        warn: bool,
        sim_world: &mut crate::World,
    ) -> Option<ConversionAttempt>;
    fn play_full(&mut self, sound: crate::units::audio::Cue, sim_world: &mut crate::World);
    fn play_tower(&mut self, at: [f32; 3], catalog: &crate::units::audio::Sounds, sim_world: &mut crate::World);
    fn conversion_input(
        &mut self,
        priest: Option<UnitHandle>,
        query: ConversionQuery<'_>,
        sim_world: &mut crate::World,
    ) -> ConversionProgress;
}

/// Missing ammunition skips the damage table.
fn conversion_damage(ammo: i32, lookup: impl FnOnce(i32) -> f32) -> f32 {
    if ammo < 0 {
        0.
    } else {
        lookup(ammo)
    }
}

type ConversionProgress = std::ops::ControlFlow<Option<crate::units::audio::Cue>, ConversionCheck>;

struct ConversionCheck {
    /// The priest and the target as the mods have them.
    units: [ScriptValue; 2],
    other: Option<UnitHandle>,
    input: EeCombatCanConvertIn,
    trace: FormulaTrace,
}
impl ConversionCheck {
    /// Record the same inputs that determined the answer, including when no flag is written.
    fn evaluate(self, h: &mut (impl ConversionHost + ?Sized), sim_world: &crate::World) -> (bool, Option<bool>) {
        let o: EeCombatCanConvertOut = decide_can_convert(&self.input);
        let flag = (o.flag_written != 0).then_some(o.flag != 0);
        h.capture_formula(
            self.trace,
            crate::combat::captured::UnitCapture::CanConvert { input: &self.input, output: &o },
        );
        // A mod is only asked of a target that a priest may take at all.
        let i = &self.input;
        let possible = i.same_player == 0
            && i.enemy != 0
            && i.conversion_rate > 0.
            && (i.target_disabled == 0 || i.target_protected != 0);
        let result = o.result != 0;
        (if possible { sim_world.inquire_yes(SimEvent::CanConvert, &self.units, result) } else { result }, flag)
    }
}

/// The chance of a conversion after the mods' word on it.
#[cfg(not(test))]
fn conversion_chance(world: &mut crate::World, units: [Option<UnitHandle>; 2], chance: f32) -> f32 {
    if !world.hears(SimEvent::ConversionChance) {
        return chance;
    }
    let units = units.map(|unit| world.script_unit(unit));
    match world.ask_mods(SimEvent::ConversionChance, &units, ScriptValue::Number(chance.into())) {
        ScriptValue::Number(chance) => chance as f32,
        _ => chance,
    }
}

fn can_convert<H: ConversionHost + ?Sized>(
    h: &mut H,
    priest: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> (bool, Option<bool>) {
    h.conversion_input(priest, ConversionQuery::Direct(target), sim_world)
        .continue_value()
        .expect("a direct query always records its result")
        .evaluate(h, sim_world)
}

fn temple(world: &crate::World, class: Option<UnitClassHandle>) -> bool {
    crate::world::ClassView::from_world_handle(world, class)
        .is_some_and(|c| c.category() as i64 == CATEGORY_BUILDING_PRIEST)
}

impl ConversionEffects {
    fn create(&self, world: &mut crate::World, unit: Option<UnitHandle>, effect: u32, handle: &mut u32) -> bool {
        use crate::world::effects::{EffectPlace, EffectRequest};
        let created = world.create_effect(EffectRequest {
            graphic_effect: self.effects.get(effect) as u64,
            place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
        });
        if !created.handle.is_none() {
            *handle = created.handle.0;
        }
        created.result == 0
    }

    fn indicator(&self, world: &mut crate::World, target: Option<UnitHandle>) -> Option<u32> {
        let mut handle = 0;
        let effect = crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32;
        self.create(world, target, effect, &mut handle).then_some(handle)
    }
}

/// Publish the last handle only after its creation has been delivered. Each
/// stage advances even when the standalone world keeps its outputs buffered.
enum TowerStage {
    Indicator,
    Swirl(Option<u32>),
    Smoke(bool),
    Sound(bool),
}

struct TowerSetup {
    target: Option<UnitHandle>,
    effects: ConversionEffects,
    stage: TowerStage,
    handle: u32,
}

impl TowerSetup {
    fn new(target: Option<UnitHandle>, effects: ConversionEffects) -> Self {
        Self { target, effects, stage: TowerStage::Indicator, handle: 0 }
    }

    fn advance(&mut self, world: &mut crate::World, priest: UnitQueries) -> std::ops::ControlFlow<Option<TowerSound>> {
        use std::ops::ControlFlow::{Break, Continue};
        let UnitQueries { unit, class } = priest;
        loop {
            self.stage = match self.stage {
                TowerStage::Indicator => TowerStage::Swirl(self.effects.indicator(world, self.target)),
                TowerStage::Swirl(indicator) => {
                    let current = world.units().get_by_handle(unit).map_or(0, |u| u.complex.mConversionEffect.mValue);
                    if let Some(indicator) = indicator.filter(|&id| current != id) {
                        UnitEdit::ConversionEffect(indicator).apply_in(world, unit);
                    }
                    if !temple(world, class)
                        || world.units().get_by_handle(unit).is_some_and(|u| u.complex.mCloaked != 0)
                    {
                        return Break(None);
                    }
                    TowerStage::Smoke(self.effects.create(world, unit, PRIEST_TOWER_EFFECTS[0], &mut self.handle))
                }
                TowerStage::Smoke(created) => {
                    if created {
                        UnitEdit::Cloaked(self.handle).apply_in(world, unit);
                    }
                    TowerStage::Sound(self.effects.create(world, unit, PRIEST_TOWER_EFFECTS[1], &mut self.handle))
                }
                TowerStage::Sound(created) => {
                    if created {
                        UnitEdit::GrowTime(self.handle).apply_in(world, unit);
                    }
                    return Break(Some((
                        crate::units::unit_geom::position_of_in(world, unit),
                        world.shared.sounds.clone(),
                    )));
                }
            };
            if world.has_outputs() {
                return Continue(());
            }
        }
    }
}

/// Claim the victim before hiding the tower. When stopping without a
/// target, the caller already released the indicator and cleared the goals.
/// Keep each handle visible until its destruction has been delivered.
fn finish_conversion(
    records: &mut impl crate::units::eu_more::UnitRecords,
    UnitQueries { unit, class }: UnitQueries,
    mut target: Option<Option<UnitHandle>>,
    sim_world: &mut crate::World,
) -> Option<Option<PlayerHandle>> {
    let mut slots =
        [(TowerEffect::Swirl, UnitEdit::Cloaked(0)), (TowerEffect::Smoke, UnitEdit::GrowTime(0))].into_iter();
    let mut pending = None;
    let mut old_player = None;
    let mut check_temple = true;
    loop {
        let done = records.records(
            |world| {
                if let Some(victim) = target.take() {
                    let Some((player, released)) = claim_target(world, unit, victim) else {
                        return true;
                    };
                    old_player = Some(player);
                    if released {
                        pending = Some(UnitEdit::ConversionEffect(u32::MAX));
                        return false;
                    }
                }
                if let Some(clear) = pending.take() {
                    clear.apply_in(world, unit);
                }
                if check_temple {
                    if !temple(world, class) {
                        return true;
                    }
                    check_temple = false;
                }
                for (slot, clear) in slots.by_ref() {
                    let Some(u) = world.units().get_by_handle(unit) else { return true };
                    if let Some(handle) = slot.handle(u.complex.mCloaked, u.complex.mGrowTime) {
                        world.destroy_effect(crate::world::effects::EffectHandle(handle));
                        pending = Some(clear);
                        return false;
                    }
                }
                true
            },
            sim_world,
        );
        if done {
            return old_player;
        }
    }
}

/// The timers and their USTM digest belong to a single step.
#[derive(Clone, Copy)]
pub(super) enum TimerStep {
    Combat(i32),
    HealSearch(f32),
    Rotting(i32),
    ResourcesRotting(i32),
}

impl TimerStep {
    #[cfg(test)]
    fn apply_in(self, w: &mut crate::World, handle: Option<UnitHandle>, capture: bool) -> Option<i32> {
        self.advance(crate::units::step::UnitStep::new(w, handle, capture))
    }

    fn advance(self, frame: crate::units::step::UnitStep<'_>) -> Option<i32> {
        use crate::units::step;
        let step::UnitStep { world: w, key, id, capture, .. } = frame;
        let key = key?;
        let unit = w.units().get(key)?;
        match self {
            Self::Combat(tick) => {
                let reload = unit.complex.mReloadTimer;
                let search = unit.complex.mTargetSearchTimer;
                // Both timers are read before either is written.
                let [reload_left, search_left] =
                    [reload, search].map(|timer| step::countdown(i64::from(timer), i64::from(tick)));
                if reload_left.is_some() || search_left.is_some() {
                    let c = &mut w.units_mut().get_mut(key)?.complex;
                    if let Some(time) = reload_left {
                        c.mReloadTimer = time as i32;
                    }
                    if let Some(time) = search_left {
                        c.mTargetSearchTimer = time as i32;
                    }
                }
                if capture {
                    // USTM records both timers in order, including skipped writes.
                    for (kind, before, written) in
                        [(STEP_KIND_RELOAD, reload, reload_left), (STEP_KIND_TARGET_SEARCH, search, search_left)]
                    {
                        let after = written.map_or(before, |n| n as i32);
                        w.unit_notes().step(
                            kind,
                            id,
                            &[before as u32, tick as u32, u32::from(written.is_some()), after as u32],
                        );
                    }
                }
            }
            Self::HealSearch(tick) => {
                let before = unit.complex.mHealSearchTimer;
                let written = step::heal_countdown(before, tick);
                if let Some(time) = written {
                    w.units_mut().get_mut(key)?.complex.mHealSearchTimer = time;
                }
                if capture {
                    w.unit_notes().step(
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
                let time = step::rot_countdown(i64::from(before), i64::from(tick)) as i32;
                w.units_mut().get_mut(key)?.complex.mRottingAwayTime = time;
                if capture {
                    w.unit_notes().step(STEP_KIND_ROTTING, id, &[before as u32, tick as u32, time as u32]);
                }
                return Some(time);
            }
            Self::ResourcesRotting(tick) => {
                let before = unit.complex.mRottingAwayTime;
                let amount_before = unit.unit.mResourceAmount;
                let (time, amount) = step::resources_rot(i64::from(before), i64::from(amount_before), i64::from(tick));
                let dest = w.units_mut().get_mut(key)?;
                if let Some(amount) = amount {
                    dest.unit.mResourceAmount = amount as i32;
                }
                dest.complex.mRottingAwayTime = time as i32;
                if capture {
                    let after = dest.unit.mResourceAmount;
                    w.unit_notes().step(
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
    fn apply(world: &mut crate::World, unit: impl Into<UnitRef>, step: impl FnOnce(i32, f32) -> Self) -> i32 {
        let frame = crate::units::step::UnitStep::for_tick(world, unit);
        // The session clock is published even when no game records are attached.
        let (ms, seconds) = frame.world.simulation_clock().map(|p| (p.mTickTimeMs, p.mTickTime)).unwrap_or_default();
        step(ms, seconds).advance(frame).unwrap_or(0)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    use crate::units::eu_more::UnitRecords;
    use crate::units::uc_body::game::Game;
    use crate::units::{audio, cu_body, rec};

    struct RemovalSource {
        epoch: Option<i32>,
        id: u32,
        data: Arc<ee_data::tables::SimulationData>,
        assets: Arc<crate::tech::area_records::AreaRecords>,
    }

    impl RemovalSource {
        fn read(world: &crate::World, unit: Option<UnitHandle>) -> Self {
            let view = crate::world::UnitView::from_world_handle(world, unit);
            let epoch = view
                .as_ref()
                .and_then(|u| u.player_in(world))
                .and_then(|p| p.player().objects.mTechnologies)
                .map(|id| world.tech().tree_fields(id).mCurrentEpoch);
            Self { epoch, id: view.map_or(0, |u| u.id()), data: world.data.clone(), assets: world.shared.areas.clone() }
        }

        /// A missing tree uses epoch zero for audio, but does not play that epoch's effects.
        fn sound(&self, select: impl FnOnce(&ee_data::generated::rules_gen::EpochMedia) -> i32) -> audio::Cue {
            let epoch = self.data.rules.epoch(self.epoch.unwrap_or_default());
            let id = select(epoch.unwrap_or(&Default::default()));
            let catalog = self.assets.sounds.clone();
            let handle = catalog.handle(id as u32) as u64;
            audio::Cue { catalog, handle }
        }
    }

    impl ConversionSource {
        fn sound(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<audio::Cue> {
            // Use the stats saved before area conversions. The target itself
            // may no longer exist by the time the priest has spent faith.
            let link = world.upgrade(self.stats)?.links.mCreationSound.raw() as u64;
            if link == 0 {
                return None;
            }
            let owner = rec::player_handle_in(world, rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer));
            let current =
                crate::world::WorldView::from_world(world).and_then(|v| v.current_player()).map_or(0, |p| p.handle());
            (owner == current || PlayerHandle::opt_u64(self.old_player) == current)
                .then(|| audio::Cue::new(world, link))
        }
    }

    impl CitizenHost for crate::units::uc_body::game::SessionGame<'_> {
        fn removal_media(
            &mut self,
            unit: Option<UnitHandle>,
            sim_world: &crate::World,
        ) -> Option<([f32; 3], RemovalMedia)> {
            let (position, source) = self.map_records(
                |world| {
                    if rec::unit_in(world, unit).is_some_and(|u| u.unit.mHitPoints > 0) {
                        return None;
                    }
                    Some((crate::units::unit_geom::position_of_in(world, unit), RemovalSource::read(world, unit)))
                },
                sim_world,
            )?;
            let sound = source.sound(|media| media.removal_sound);
            let media = source.epoch.and_then(|epoch| source.data.rules.epoch(epoch)).cloned().unwrap_or_default();
            Some((position, RemovalMedia { sound, media, effects: source.assets.graphic_effects.clone() }))
        }
        fn thunder_sound(
            &mut self,
            unit: Option<UnitHandle>,
            every: u32,
            sim_world: &crate::World,
        ) -> Option<audio::Cue> {
            // Sound playback can change the source. Check eligibility against
            // the same record as the epoch, before looking up the cue.
            let source = self.map_records(
                |world| {
                    let source = RemovalSource::read(world, unit);
                    thunder_due(source.id, every).then_some(source)
                },
                sim_world,
            )?;
            Some(source.sound(|media| media.removal_thunder))
        }
        fn place_effect(
            &mut self,
            effects: &GraphicEffects,
            id: u32,
            [x, y, z]: [f32; 3],
            sim_world: &mut crate::World,
        ) {
            use crate::world::effects::{EffectPlace, EffectRequest};
            crate::world::outputs::MediaRequest::effect(EffectRequest {
                graphic_effect: effects.get(id) as u64,
                place: EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint { x, y, z } },
            })
            .submit(self.records.owner, sim_world);
        }
        fn sound_at(&self, at: [f32; 3], sim_world: &crate::World) -> [f32; 3] {
            crate::units::uu_ffi::compute_sound_in(1., at, sim_world)
        }
        fn citizen_stage(&mut self, unit: UnitRef, stage: CitizenStage, sim_world: &mut crate::World) -> CitizenAction {
            self.records.records(|world| stage.advance(world, unit), sim_world)
        }
        fn work(&mut self, goal: GoalId, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::goal_obj::invoke_in(
                self.records.owner,
                goal,
                crate::units::rust_goal::GoalAction::Work,
                crate::units::rust_goal::GoalArgs::Unit(unit),
                sim_world,
            );
        }
    }

    impl ConversionHost for crate::units::uc_body::game::SessionGame<'_> {
        fn begin_conversion(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> Option<ConversionStart> {
            use std::ops::ControlFlow::Break;
            let mut setup = None;
            loop {
                let result = self.records.owner.update_in(sim_world, |world| {
                    let setup = match setup.as_mut() {
                        Some(started) => started,
                        None => {
                            let source = UnitQueries { unit, class: None }.resolve(world);
                            let power = source.unit().map_or(0, |u| u.complex.mPower);
                            if power < crate::units::uc_host_fwd::conversion_cost_in(&source).0 {
                                return Break(None);
                            }
                            let Some((target, effects)) = ConversionEffects::enemy_target(source) else {
                                return Break(Some(ConversionStart::Stop));
                            };
                            if effects.indicator != u32::MAX {
                                return Break(Some(ConversionStart::Work { target, warn: false, tower: None }));
                            }
                            setup.insert(TowerSetup::new(target, effects))
                        }
                    };
                    setup
                        .advance(world, UnitQueries { unit, class })
                        .map_break(|tower| Some(ConversionStart::Work { target: setup.target, warn: true, tower }))
                });
                if let Break(start) = result {
                    return start;
                }
            }
        }
        fn release(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            let mut host = cu_body::game::Game::for_owner(self.records.owner);
            crate::units::cu_world::release_conversion_effect(&mut host, unit, sim_world);
        }
        fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            let mut host = cu_body::game::Game::for_owner(self.records.owner);
            crate::units::cu_life::clear_goals(&mut host, unit, 0, sim_world);
        }
        fn finish_conversion(
            &mut self,
            priest: UnitQueries,
            target: Option<Option<UnitHandle>>,
            sim_world: &mut crate::World,
        ) -> Option<Option<PlayerHandle>> {
            finish_conversion(&mut self.records, priest, target, sim_world)
        }
        fn conversion_step(
            &mut self,
            unit: Option<UnitHandle>,
            class: Option<UnitClassHandle>,
            target: Option<UnitHandle>,
            warn: bool,
            sim_world: &mut crate::World,
        ) -> Option<ConversionAttempt> {
            use crate::units::player_events::{EventBatch, UnitAlert};
            use std::ops::ControlFlow::{Break, Continue};
            let queries = crate::units::unit_queries::UnitQueries { unit, class };
            // The final warning callback may change the timer or the priest.
            let mut events = None;
            loop {
                let result = self.records.records(
                    |world| {
                        if warn {
                            let batch = events.get_or_insert_with(|| {
                                target.zip(unit).map_or_else(Default::default, |(target, unit)| {
                                    EventBatch::unit(world, target, UnitAlert::Conversion(unit))
                                })
                            });
                            if let Some(boundary) = batch.advance(world) {
                                return Continue(boundary);
                            }
                        }
                        Break(
                            ConversionStep::prepare(queries.resolve(world), target)
                                .map(|step| (step, world.defer_gameplay_draw())),
                        )
                    },
                    sim_world,
                );
                match result {
                    Continue(boundary) => boundary.deliver(self.records.owner, sim_world),
                    Break(step) => {
                        let (step, wait) = step?;
                        return step.resolve(|chance| {
                            let chance = conversion_chance(sim_world, [unit, target], chance);
                            Some(wait.finish(self.records.owner, sim_world)? <= chance)
                        });
                    }
                }
            }
        }
        fn play_full(&mut self, sound: audio::Cue, sim_world: &mut crate::World) {
            sound.play(self.records.owner, audio::Playback::Once([1., 0., 1.]), sim_world);
        }
        fn play_tower(&mut self, at: [f32; 3], catalog: &audio::Sounds, sim_world: &mut crate::World) {
            let sound = catalog.handle(crate::game_ids::EESoundID::kSoundPriestTowerConvert as u32);
            let params = crate::units::uu_ffi::compute_sound_in(catalog.volume(sound as u64), at, sim_world);
            catalog.play(self.records.owner, sound, audio::Playback::Once(params), sim_world);
        }
        fn conversion_input(
            &mut self,
            priest: Option<UnitHandle>,
            query: ConversionQuery<'_>,
            sim_world: &mut crate::World,
        ) -> ConversionProgress {
            let mut i = EeCombatCanConvertIn { same_category: 1, ..Default::default() };
            self.records.records(
                |world| {
                    let source = crate::units::unit_queries::UnitQueries { unit: priest, class: None }.resolve(world);
                    let candidate = query.resolve(&source);
                    // Each visible candidate has a cost record, followed by the
                    // final charge even when there were no nearby units.
                    let (cost, trace) = crate::units::uc_host_fwd::conversion_cost_in(&source);
                    let (other, target) = match candidate {
                        std::ops::ControlFlow::Continue(pair) => pair,
                        std::ops::ControlFlow::Break(saved) => {
                            spend_conversion_faith(world, priest, cost);
                            return ConversionProgress::Break(saved.sound(world, priest));
                        }
                    };
                    i.cost = cost;
                    let p = crate::world::UnitView::from_world_handle(world, priest);
                    let u = crate::world::UnitView::from_world_handle(world, target);
                    let pc = p.as_ref().and_then(|v| v.class_in(world));
                    let tc = u.as_ref().and_then(|v| v.class_in(world));
                    if let (Some(source), Some(dest)) = (&pc, &tc) {
                        i.damage = conversion_damage(source.unit_class().fields.mAmmoType, |ammo| {
                            world.unit_classes().damage_factor(dest.family() as i32, ammo)
                        });
                    }

                    if let Some(p) = &p {
                        [i.priest_x, i.priest_y, i.priest_z] = p.location();
                    }
                    if let Some(u) = &u {
                        [i.target_x, i.target_y, i.target_z] = u.location();
                    }
                    let units = if world.hears(SimEvent::CanConvert) {
                        [priest, target].map(|unit| world.script_unit(unit))
                    } else {
                        [ScriptValue::Nil; 2]
                    };
                    let (Some(p), Some(u)) = (p, u) else {
                        return ConversionProgress::Continue(ConversionCheck { units, other, input: i, trace });
                    };
                    let category = pc.as_ref().map_or(0, |c| c.category() as i64);
                    i.crusader = i32::from(pc.as_ref().is_some_and(|c| c.unit_class().fields.is_crusader()));
                    i.building_priest = i32::from(category == CATEGORY_BUILDING_PRIEST);
                    let (owner, victim) = (p.player_in(world), u.player_in(world));
                    i.adaptation = i32::from(owner.as_ref().is_some_and(|p| has_adaptation(world, p.player())));
                    i.same_player = i32::from(
                        owner.as_ref().map_or(0, |x| x.handle()) == victim.as_ref().map_or(0, |x| x.handle()),
                    );
                    if let (Some(owner), Some(other)) = (&owner, &victim) {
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
                        i.target_land_building = i32::from(crate::units::cls_dispatch::is_land_building(cat as usize));
                    }
                    i.same_category = i32::from(category == tc.as_ref().map_or(0, |c| c.category() as i64));
                    i.power = p.power() as i32;
                    i.at_copper = i32::from(owner.and_then(|x| x.tech_tree_in(world)).is_some_and(|tree| {
                        world.tech().era(tree.current_epoch() as i32) >= Some(ee_data::era::Era::Copper)
                    }));
                    i.priest_cyber = i32::from(pc.is_some_and(|c| c.unit_class().fields.mIsCyber));
                    i.shielded = i32::from(fields.mAffectingAreaEffects.items.iter().any(|&effect| {
                        world.area_effects.affecting_template(effect).0
                            == crate::tech::area_effect::EE_AREA_EFFECT_CONVERSION_IMMUNITY
                    }));
                    ConversionProgress::Continue(ConversionCheck { units, other, input: i, trace })
                },
                sim_world,
            )
        }
    }

    pub fn play_effect(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        technology: i32,
        sim_world: &mut crate::World,
    ) {
        update_citizen(
            &mut Game::for_owner(owner),
            unit.into(),
            CitizenStage::ExplicitEffect(i64::from(technology)),
            sim_world,
        );
    }

    pub(crate) fn citizen(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl Into<UnitRef>,
        sim_world: &mut crate::World,
    ) {
        update_citizen(&mut Game::for_owner(owner), unit.into(), CitizenStage::Start, sim_world);
    }

    pub(in crate::units) fn hide_effects(
        host: &mut crate::units::uc_body::game::SessionGame<'_>,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        host.finish_conversion(UnitQueries { unit, class }, None, sim_world);
    }

    pub(crate) fn heal_search(world: &mut crate::World, unit: impl Into<UnitRef>) {
        TimerStep::apply(world, unit, |_, seconds| TimerStep::HealSearch(seconds));
    }
    pub(crate) fn rotting_time(world: &mut crate::World, unit: impl Into<UnitRef>) -> i32 {
        TimerStep::apply(world, unit, |ms, _| TimerStep::Rotting(ms))
    }
    pub(crate) fn resources_rotting(world: &mut crate::World, unit: impl Into<UnitRef>) {
        TimerStep::apply(world, unit, |ms, _| TimerStep::ResourcesRotting(ms));
    }

    /// Both temple and basic priest updates end with this action. Each target
    /// observes the current owner after any effects from earlier conversions.
    pub(crate) fn convert_due(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        update_conversion(
            &mut Game::for_owner(owner),
            class,
            unit,
            |h, target, sim_world| {
                // Resolve the same live or staged owner as creation and use the
                // player's actual ID, which can differ from its staging slot.
                let id = i64::from(h.unit_player_id(unit, sim_world));
                crate::units::uu_body::convert_unit(
                    &mut crate::units::uu_body::game::Game::for_owner(owner),
                    target,
                    id,
                    true,
                    sim_world,
                )
            },
            sim_world,
        );
    }

    /// No host statement can intervene between a unit's reload and target-search countdowns.
    pub(crate) fn combat_timers(world: &mut crate::World, unit: impl Into<UnitRef>) {
        TimerStep::apply(world, unit, |ms, _| TimerStep::Combat(ms));
    }

    /// The shield status belongs to this query and uses the same unit records.
    pub fn conversion(
        owner: &dyn crate::world::game_hooks::GameWorld,
        priest: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (bool, Option<bool>) {
        can_convert(&mut Game::for_owner(owner), priest, target, sim_world)
    }
}

#[cfg(test)]
#[path = "ucp_people_tests.rs"]
mod tests;
