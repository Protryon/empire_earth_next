//! Per-tick unit behavior, including the animation clock, turret movement, terrain effects,
//! garrison healing, regeneration and region membership. Combat captures are emitted in
//! execution order, after releasing the borrow that provided each input.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::animate::{animate as animate_clock, EeUnitsAnimateIn};
use crate::units::rec::UnitRef;
use crate::units::turret::{turn_turrets as turn, EeUnitsTurretsIn};
use crate::units::uc_body::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::um_arctan2;

const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
const GOAL_ATTACK_GROUND: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackGround as u8;
const GOAL_CAST_CALAMITY: u8 = crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity as u8;
const GOAL_HEAL_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
const TERRAIN_SNOW: i32 = 5;
const TERRAIN_DEEP_WATER: i32 = 1;
const TERRAIN_SHALLOW_WATER: i32 = 10;
/// the horse breath's tag point kind and the ripples'
#[cfg(not(test))]
pub(super) const TAGS_HORSE_BREATH: i32 = 0x16;

/// Sample after the graphics tag callback, releasing the unit and its tile
/// before asking the environment for the current storm coverage.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum BreathWeather {
    Cold,
    CheckStorm([i32; 2]),
    MissingUnit,
}

impl super::step::UnitStep<'_> {
    pub(super) fn breath_weather(self, time: f32) -> BreathWeather {
        if !(time < 0.45 && time > 0.075) {
            return BreathWeather::Cold;
        }
        let Some(unit) = self.key.and_then(|key| self.world.units().get(key)) else {
            return BreathWeather::MissingUnit;
        };
        let tile = unit.rts.mTile.and_then(|pos| self.world.map()?.tile_at_pos(pos));
        if tile.is_some_and(|t| t.terrain_type() == TERRAIN_SNOW) {
            BreathWeather::Cold
        } else {
            BreathWeather::CheckStorm([unit.rts.mTileX, unit.rts.mTileY])
        }
    }
}

/// Tick-local copy. No reference to a unit or class survives the graphics lookup.
pub(super) struct AnimationSnapshot {
    model: Option<u64>,
    fallback_model: u64,
    foundation: bool,
    input: EeUnitsAnimateIn,
}

impl AnimationSnapshot {
    pub(super) fn sample(world: &crate::World, class: Option<UnitClassHandle>, unit: impl Into<UnitRef>) -> Self {
        // A published header keeps its own timing even during startup.
        // Only an explicit standalone rate supplies an unpublished clock.
        let tick = match crate::world::WorldView::from_world(world) {
            Some(view) => Some(view.tick_ms() as u32),
            None => world.standalone_physics().map(|clock| clock.mTickTimeMs as u32),
        };
        Self::read(world, unit.into().get_in(world.units()), class, tick)
    }

    fn read(
        w: &crate::World,
        unit: Option<&crate::world::Unit>,
        class: Option<UnitClassHandle>,
        tick_ms: Option<u32>,
    ) -> Self {
        let fields = w.unit_classes().by_handle(class).map(|c| &c.fields);
        let graphic = unit.map(|u| UnitGraphic::read(w, u));
        let stats = graphic.as_ref().and_then(|g| g.stats);
        // Foundations use player-specific graphics. Keep their clock
        // sampling after the graphics lookup.
        let model = match (unit, fields, stats, tick_ms) {
            (Some(u), Some(_), Some(stats), Some(_)) if !u.complex.mIsFoundation => {
                Some(stats.links.mModel.raw() as u64)
            }
            _ => None,
        };
        let fallback_model = model.unwrap_or_else(|| graphic.as_ref().map_or(0, UnitGraphic::model));
        let foundation = unit.is_some_and(|u| {
            use crate::units::kinds::{object_kinds_of, EE_OBJECT_KIND_COMPLEX_UNIT};
            u.complex.mIsFoundation && object_kinds_of(u.rts.mObjectKind.mValue) & EE_OBJECT_KIND_COMPLEX_UNIT != 0
        });
        Self {
            model,
            fallback_model,
            foundation,
            input: EeUnitsAnimateIn {
                paused: unit.is_some_and(|u| u.complex.mIsAnimationPaused),
                state: unit.map_or(0, |u| u.complex.mAnimation),
                time: unit.map_or(0, |u| u.complex.mAnimationTime),
                frame: unit.map_or(0, |u| u.physical_model.frame),
                tick_ms: tick_ms.unwrap_or_default(),
                can_fire_over_walls: stats.is_some_and(|s| s.fields.mCanFireOverWalls),
                velocity: unit.map_or(0., |u| u.complex.mVelocity),
                yaw_velocity: unit.map_or(0., |u| u.complex.mAngularVelocity.yaw),
                max_velocity: fields.map_or(0., |c| c.mMaxVelocity),
                max_angular_velocity: fields.map_or(0., |c| c.mMaxAngularVelocity),
                ..Default::default()
            },
        }
    }

    fn for_tick(
        graphics: &crate::geom::graphic_store::GraphicTable,
        mut sample: impl FnMut() -> Self,
    ) -> EeUnitsAnimateIn {
        let mut before = sample();
        if let Some(model) = before.model {
            // Freeze the clock before the first lookup. A missing graphic
            // retries against the live model, state and pause flag.
            if let Some(input) = graphics.fields(model).map(|graphic| before.input(graphic)) {
                return input;
            }
            before = sample();
        }
        let mut input =
            EeUnitsAnimateIn { state: before.input.state, paused: before.input.paused, ..Default::default() };
        if let Some(graphic) = graphics.fields(before.fallback_model) {
            apply_animation_model(&mut input, graphic);
        }
        // Foundation and retry paths read the clock after graphics.
        sample().complete_late(&mut input);
        input
    }

    fn complete_late(self, input: &mut EeUnitsAnimateIn) {
        input.can_fire_over_walls = input.paused && input.loops && input.state == 8 && self.input.can_fire_over_walls;
        input.foundation = !input.paused && !input.loops && self.foundation;
        self.apply_clock(input);
    }

    pub(super) fn apply_clock(self, input: &mut EeUnitsAnimateIn) {
        input.tick_ms = self.input.tick_ms;
        input.time = self.input.time;
        input.frame = self.input.frame;
        if !input.paused && input.speed_scaled {
            input.velocity = self.input.velocity;
            input.max_velocity = self.input.max_velocity;
            input.yaw_velocity = self.input.yaw_velocity;
            input.max_angular_velocity = self.input.max_angular_velocity;
        }
    }

    pub(super) fn input(&self, graphic: &ee_data::tables::EeDataGraphicObjectFields) -> EeUnitsAnimateIn {
        let mut input = self.input;
        apply_animation_model(&mut input, graphic);
        input.can_fire_over_walls &= input.paused && input.loops && input.state == 8;
        if input.paused || !input.speed_scaled {
            input.velocity = 0.0;
            input.yaw_velocity = 0.0;
            input.max_velocity = 0.0;
            input.max_angular_velocity = 0.0;
        }
        input
    }
}

fn apply_animation_model(input: &mut EeUnitsAnimateIn, graphic: &ee_data::tables::EeDataGraphicObjectFields) {
    let i = input.state as usize;
    input.loops = graphic.mLoops[i];
    input.speed_scaled = graphic.mIsSpeedScaled[i];
    input.shares_frames = graphic.mSharesFrames[i];
    input.hold_time = graphic.mHoldTimes[i];
    input.start_frame = graphic.mStartFrames[i];
    input.last_frame = graphic.mLastFrames[i];
    input.frame_count = graphic.mFrameCounts[i];
    input.frame_time = graphic.mFrameTimes[i];
    input.sound1_frame = graphic.mSound1Frames[i];
    input.sound2_frame = graphic.mSound2Frames[i];
}

/// Resolve the unit's own graphic and scale from the same borrowed upgrade.
/// No renderer calls occur while these records are borrowed.
pub struct UnitGraphic<'w> {
    world: &'w crate::World,
    unit: &'w crate::world::Unit,
    stats: Option<&'w crate::world::UnitClassUpgrade>,
}

impl<'w> UnitGraphic<'w> {
    pub fn read(world: &'w crate::World, unit: &'w crate::world::Unit) -> Self {
        let stats = unit.unit.mStats.and_then(|id| world.upgrade(id.raw_u64()));
        Self { world, unit, stats }
    }

    pub fn scale(&self) -> Option<f32> {
        self.stats.map(|stats| stats.fields.mScale)
    }

    /// Foundation graphics use the actual unit class even when a different
    /// class dispatched Animate. The clock still uses the dispatching class.
    pub fn model(&self) -> u64 {
        let u = self.unit;
        if u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation {
            let class = u.unit.mUnitClass.and_then(|id| self.world.class(id));
            crate::units::uu_body::foundation_graphic(self.world, u.rts.mPlayer, class).raw() as u64
        } else {
            self.stats.map_or(0, |s| s.model_handle())
        }
    }

    #[cfg(not(test))]
    pub(crate) fn attack_set(world: &'w crate::World, unit: Option<&'w crate::world::Unit>) -> u32 {
        unit.filter(|u| u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT)
            .map_or(0, |u| Self::read(world, u).attack_state())
    }

    pub(super) fn attack_state(&self) -> u32 {
        let Some(class) = self.unit.unit.mUnitClass.and_then(|id| self.world.class(id)) else { return 0 };
        let Some(stats) = self.stats else { return 0 };
        let cx = &self.unit.complex;
        crate::units::cu_wheel::attack_frame_set(
            cx.mIsSpecialAttack,
            class.fields.mUnitType,
            stats.fields.mCanFireOverWalls,
            cx.mIsFiringHigh,
        ) as u32
    }
    fn attack_progress(&self) -> Option<(u32, u32)> {
        let state = self.attack_state();
        let cx = &self.unit.complex;
        (state == cx.mAnimation && !cx.mIsAnimationPaused).then_some((state, self.unit.physical_model.frame))
    }
}

#[cfg(not(test))]
fn attack_model(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<(EeUnitsAnimateIn, u32)> {
    let query = crate::units::unit_queries::UnitQueries { unit, class: None };
    let (graphics, model, state, frame) = query.inspect_target_for(
        owner,
        |target| {
            let graphic = UnitGraphic::read(target.world, target.unit()?);
            let (state, frame) = graphic.attack_progress()?;
            Some((target.world.graphics().clone(), graphic.model(), state, frame))
        },
        sim_world,
    )?;
    let mut input = EeUnitsAnimateIn { state, ..Default::default() };
    if let Some(graphic) = graphics.fields(model) {
        apply_animation_model(&mut input, graphic);
    }
    Some((input, frame))
}

#[cfg(test)]
fn animation_fields<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> EeUnitsAnimateIn {
    let (state, paused, _) = h.animation_progress(unit);
    let mut i = EeUnitsAnimateIn { state, paused, ..Default::default() };
    h.animation_model(unit, &mut i);
    i.can_fire_over_walls = i.paused && i.loops && i.state == 8 && h.fires_over_walls(unit, sim_world);
    i.foundation = !i.paused && !i.loops && h.foundation(unit, sim_world);
    h.animation_clock(class, unit, &mut i, sim_world);
    i
}

/// `Animate(unit)`: the unit's animation advanced by this tick (the clock animate.rs's), the idle pick and the
/// horse's breath, the frame sounds; the number of frames stepped.
pub fn animate<H: UnitActionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) -> u32 {
    // The records are read and written by id. Everything that calls out takes the handle.
    let row = unit.into();
    let unit = row.handle;
    #[cfg(not(test))]
    let (i, idle) = {
        let world = &*sim_world;
        let mut idle = None;
        let i = AnimationSnapshot::for_tick(world.graphics(), || {
            let sample = AnimationSnapshot::sample(world, class, row);
            // Only a paused idle loop can require a draw. The model
            // lookup may retry with a different animation.
            if idle.is_none() && sample.input.paused && matches!(sample.input.state, 7 | 8) {
                idle = Some(world.defer_gameplay_draw());
            }
            sample
        });
        (i, idle)
    };
    #[cfg(test)]
    let i = animation_fields(h, class, UnitHandle::from_u64(unit), sim_world);
    let o = animate_clock(&i);
    if o.set_paused {
        h.edit_unit(row, UnitEdit::AnimationPaused(o.paused), sim_world);
    }
    if o.set_frame {
        h.set_model_frame(UnitHandle::from_u64(unit), o.frame, sim_world);
    }
    if o.set_time {
        h.edit_unit(row, UnitEdit::AnimationTime(o.time), sim_world);
    }
    if o.stop_sound {
        #[cfg(not(test))]
        super::audio::VoiceChange::StopAndClear { unless_looping: true }.apply(h.action_owner(), unit, sim_world);
        #[cfg(test)]
        assert!(h.unit_audio(UnitHandle::from_u64(unit)).current.is_none(), "unexpected sound stop on {unit}");
    }
    if o.idle_pick {
        #[cfg(not(test))]
        let Some(random) = idle.expect("paused idle loop").finish(h.action_owner(), sim_world) else {
            return o.steps;
        };
        #[cfg(test)]
        let random = h.idle_draw();
        if random < 0.5 || random.is_nan() || h.fires_over_walls(UnitHandle::from_u64(unit), sim_world) {
            h.play_animation(UnitHandle::from_u64(unit), 7, sim_world);
        } else {
            h.play_animation(UnitHandle::from_u64(unit), 8, sim_world);
        }
        h.update_horse_breath((class, UnitHandle::from_u64(unit)), i.state, sim_world);
    }
    let steps = o.steps;
    let Some((sound, audio)) = h.finish_animation(row, &i, &o, sim_world) else { return steps };
    let same = h.sample_id(&audio.catalog, sound) == h.playing_sample(&audio);
    if !same && audio.current.is_some() {
        super::audio::VoiceChange::StopAndClear { unless_looping: true }.apply(h.action_owner(), unit, sim_world);
    }
    let params = h.sound_parameters(UnitSound { class, unit: UnitHandle::from_u64(unit), sound }, sim_world);
    audio.animation(same, sound as usize, params).apply(h.action_owner(), unit, sim_world);
    steps
}

/// `FireOnAttackFrame(unit, steps, frame)`: a shot fired when an attacking unit's animation steps across one of its
/// attack set's sound frames.
pub fn fire_on_attack_frame<H: crate::units::uc_body::TickHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    steps: u32,
    frame: u32,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let Some((frames, old)) = attack_model(h.action_owner(), unit, sim_world) else {
        return;
    };
    #[cfg(test)]
    let (frames, old) = {
        let frames = h.attack_animation(unit);
        let (state, paused, frame) = h.animation_progress(unit);
        if state != frames.state || paused {
            return;
        }
        (frames, frame)
    };
    if steps == 0 {
        return;
    }
    let (first, last) = (frames.sound1_frame, frames.sound2_frame);
    if (first > frame && (old >= first || old <= frame))
        || (frame > first && (old <= frame && old >= first))
        || (last > frame && (old >= last || old <= frame))
        || (frame > last && (old <= frame && old >= last))
    {
        h.fire_shot(class, unit, sim_world);
    }
}

impl super::step::UnitStep<'_> {
    /// The goal is never called under this borrow.
    pub(super) fn aim_turrets(self, point: Option<[f32; 2]>) -> Option<GoalId> {
        let unit = self.world.units().get(self.key?)?;
        let class = unit.unit.mUnitClass.and_then(|id| self.world.class(id));
        let handle = super::uu_body::linked_graphic(self.world, unit, class).raw();
        let row = self.world.graphics().lookup(handle)?;
        let mounts = row.turret_mounts();
        if mounts.is_empty() {
            return None;
        }
        let aim = point.map_or_else(|| TurretAim::read(self.world, Some(unit)), TurretAim::Point);
        let mut input = match aim.input() {
            Ok(input) => input,
            Err(goal) => return Some(goal),
        };
        input.alive = unit.unit.mHitPoints > 0;
        if !input.aim && !input.alive {
            return None;
        }
        if let Some(stats) = unit.unit.mStats.and_then(|id| self.world.upgrade(id.raw_u64())) {
            input.scale = stats.fields.mScale;
            input.turn_rate = stats.fields.mTurretMaxAngularVelocity;
        }
        input.tick_seconds = self.world.simulation_clock().map_or(0., |p| p.mTickSeconds);
        input.location = unit.physical_model.location.m;
        let mut parts: Vec<_> = mounts
            .iter()
            .map(|part| super::turret::EeUnitsTurretPart {
                position: part.position,
                transform: part.transform,
                angle: 0.,
            })
            .collect();
        self.turn_mounts(&input, &mut parts);
        None
    }

    pub(super) fn turn_mounts(self, input: &EeUnitsTurretsIn, parts: &mut [super::turret::EeUnitsTurretPart]) {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return };
        let angles = &mut unit.complex.mTurretAngles;
        for (index, part) in parts.iter_mut().enumerate() {
            part.angle = angles[index];
        }
        turn(input, parts);
        for (angle, part) in angles.iter_mut().zip(parts) {
            if *angle != part.angle {
                *angle = part.angle;
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum TurretAim {
    Rest,
    Point([f32; 2]),
    Location(GoalId),
}

impl TurretAim {
    pub(super) fn read(world: &crate::World, unit: Option<&crate::world::Unit>) -> Self {
        let Some(id) = unit.and_then(|u| u.complex.mGoalState) else {
            return Self::Rest;
        };
        let Some(goal) = world.goals().get(id) else {
            return Self::Rest;
        };
        match goal.kind {
            GOAL_ATTACK_UNIT => {
                let crate::world::GoalKind::AttackUnit(attack) = &goal.state else {
                    return Self::Point([0.; 2]);
                };
                let target = UnitHandle::opt_u64(attack.target);
                let complex = crate::units::rec::complex_handle_in(world, target);
                if let Some(target) = crate::units::rec::unit_in(world, complex) {
                    let matrix = &target.physical_model.location.m;
                    Self::Point([matrix[0][3], matrix[1][3]])
                } else {
                    Self::Point(
                        crate::units::rec::unit_in(world, target)
                            .map_or([0.; 2], |u| [u.rts.mTileX as f32, u.rts.mTileY as f32]),
                    )
                }
            }
            GOAL_ATTACK_GROUND | GOAL_CAST_CALAMITY | GOAL_HEAL_UNIT => Self::Location(id),
            _ => Self::Rest,
        }
    }

    fn input(self) -> Result<EeUnitsTurretsIn, GoalId> {
        match self {
            Self::Rest => Ok(EeUnitsTurretsIn::default()),
            Self::Point([target_x, target_y]) => {
                Ok(EeUnitsTurretsIn { aim: true, target_x, target_y, ..Default::default() })
            }
            Self::Location(goal) => Err(goal),
        }
    }

    #[cfg(test)]
    pub(super) fn turn<H: UnitActionHost + ?Sized>(
        self,
        h: &mut H,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let input = self.input().unwrap_or_else(|goal| {
            let mut target = [0.; 3];
            h.read_goal_location(Some(goal), &mut target, sim_world);
            Self::Point([target[0], target[1]]).input().unwrap()
        });
        h.turn_mounts(unit, input, sim_world);
    }
}

/// `UpdateTrail(unit)`: the trail timer counted down; the class's trail effect each time it runs out.
pub fn update_trail<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if let Some(reset) = h.trail_reset(class, unit, sim_world) {
        h.edit_unit(unit, reset, sim_world);
    }
}

pub struct RippleStep {
    pub(super) timer: i32,
    pub(super) rate: f32,
    pub(super) interval: [u32; 2],
    pub(super) tick: i32,
    #[cfg(not(test))]
    model: super::host_fwd::UnitModel,
    #[cfg(not(test))]
    pose: GeTransformation,
    #[cfg(not(test))]
    scale: f32,
}

impl RippleStep {
    pub(super) fn water(terrain: i32) -> bool {
        matches!(terrain, TERRAIN_DEEP_WATER | TERRAIN_SHALLOW_WATER)
    }

    /// Only a unit standing on water leaves ripples.
    #[cfg(not(test))]
    pub(super) fn on_water(world: &crate::World, unit: &crate::world::Unit) -> bool {
        let tile = unit.rts.mTile.and_then(|at| world.map()?.tile_at_pos(at));
        tile.is_some_and(|tile| Self::water(tile.terrain_type()))
    }

    #[cfg(not(test))]
    pub(super) fn read(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: UnitRef,
        projectile: bool,
        sim_world: &crate::World,
    ) -> Option<Self> {
        use crate::units::uc_view::ClassEffect;
        let queries = crate::units::unit_queries::UnitQueries { class, unit };
        let (timer, rate, tick, effect, model, pose, scale) = queries.inspect_target_for(
            owner,
            |target| {
                let world = target.world;
                let unit = target.unit()?;
                if !Self::on_water(world, unit) {
                    return None;
                }
                let rate = crate::units::uc_rest::inverse_max_velocity(world, unit) * unit.complex.mVelocity;
                let tick = world.simulation_clock().map_or(0, |p| p.mTickTimeMs);
                let effect = target.dispatch().map(|ctx| ClassEffect::new(world, ctx.class.links.mRippleEffect));
                let model = super::host_fwd::UnitModel::linked(world, Some(unit));
                Some((
                    unit.complex.mWakeTimer,
                    rate,
                    tick,
                    effect,
                    model,
                    unit.physical_model.location,
                    unit.physical_model.scale,
                ))
            },
            sim_world,
        )?;
        // Lock the effect catalog only after releasing the world.
        if projectile && !effect.as_ref().is_some_and(|r| r.linked() && r.detailed()) {
            return None;
        }
        let interval = effect.map_or([0; 2], |r| {
            let fx = r.fields();
            [fx.mTime1, fx.mTime2 as u32]
        });
        Some(Self { timer, rate, tick, interval, model, pose, scale })
    }

    fn source(
        self,
        h: &mut (impl UnitActionHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<RippleSource> {
        #[cfg(not(test))]
        {
            let Self { model, mut pose, scale, .. } = self;
            let part = model.graphics.part(
                model.handle,
                model.animation as u8 as usize,
                crate::geom::graphic::Tags::Kind(0x22),
            );
            if part.points.is_empty() || !h.seen_by_current(unit, sim_world) {
                return None;
            }
            crate::geom::graphic::scale(&mut pose, scale);
            Some(RippleSource { model: pose, tags: part.points })
        }
        #[cfg(test)]
        h.ripple_source(unit, sim_world)
    }
}

/// The interval between ripples shrinks as a unit approaches its maximum speed.
pub fn update_ripples<H: UnitActionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) {
    let unit = unit.into();
    if let Some(step) = h.ripple_step(class, unit, false, sim_world) {
        step.advance(h, class, UnitHandle::from_u64(unit.handle), sim_world);
    }
}

impl RippleStep {
    pub(super) fn advance(
        self,
        h: &mut (impl UnitActionHost + ?Sized),
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let RippleStep { timer, rate, interval: [min, max], tick, .. } = self;
        if (timer as f32) < max as f32 - max.wrapping_sub(min) as f32 * rate {
            if tick != 0 {
                h.edit_unit(unit, UnitEdit::WakeTimer(timer.wrapping_add(tick)), sim_world);
            }
        } else {
            if let Some(source) = self.source(h, unit, sim_world) {
                create_ripples(h, class, unit, source, sim_world);
            }
            // The edit compares the live timer after all emission callbacks.
            h.edit_unit(unit, UnitEdit::WakeTimer(0), sim_world);
        }
    }
}

/// The pose and tag list stay fixed during emission. Each point resolves
/// its frame and terrain again after any previous effect callback.
pub struct RippleSource {
    pub model: GeTransformation,
    pub tags: Vec<crate::geom::graphic::Tag>,
}

/// Only visible units leave ripples, at model tags below the water surface.
fn create_ripples<H: UnitActionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    RippleSource { model, tags }: RippleSource,
    sim_world: &mut crate::World,
) {
    let ripple = |location: ee_base::math::types::Ge3DPoint, ground: f32| {
        if !(ground < 0. && location.z < 0.) {
            return None;
        }
        let mut effect = GeTransformation::IDENTITY;
        effect.set_orientation(RotationOrder::Ypr, um_arctan2(model.m[1][0], model.m[0][0]), 0.0, 0.0);
        effect.m[0][3] = location.x;
        effect.m[1][3] = location.y;
        effect.m[2][3] = location.z;
        Some(effect)
    };
    #[cfg(test)]
    for tag in tags {
        let Some((location, ground, graphic)) = h.ripple_sample(class, unit, &model, tag) else { continue };
        if let Some(at) = ripple(location, ground) {
            h.emit_ripple(graphic, &at);
        }
    }
    #[cfg(not(test))]
    {
        use crate::world::effects::{EffectPlace, EffectRequest};
        use ee_base::math::um::floor;
        let mut remaining = tags.into_iter();
        // Only an emitted effect can change the live frame. Batch dry tags
        // and queue one effect per borrow, then let its consumer run.
        while !remaining.as_slice().is_empty() {
            h.action_owner().update_in(sim_world, |world| {
                let frame = world.units().get_by_handle(unit).map_or(0, |u| u.physical_model.frame);
                let models = world.graphics().models();
                for tag in remaining.by_ref() {
                    let location = model.apply_point(models.tag_chain(tag, frame).offset());
                    let xy = [floor(location.x) as i32, floor(location.y) as i32];
                    let ground = super::uc_body::placement_tile(world, xy).map_or(0., |(_, tile)| tile.height());
                    let Some(at) = ripple(location, ground) else { continue };
                    let Some(row) = world.unit_classes().by_handle(class) else { continue };
                    world.emit_effect(EffectRequest {
                        graphic_effect: row.links.mRippleEffect.raw() as u64,
                        place: EffectPlace::Transformation(at),
                    });
                    break;
                }
            });
        }
    }
}

impl super::step::UnitStep<'_> {
    /// Resolve the healer, upgrade and cargo eligibility together. The actual
    /// cargo slots must be read after the timer capture, one passenger at a time.
    pub(super) fn regeneration(
        self,
        garrison: bool,
        tick_ms: Option<i32>,
    ) -> Option<crate::combat::EeCombatRegenerateIn> {
        let unit = self.key.and_then(|key| self.world.units().get(key));
        let stats = unit.and_then(|u| self.world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        if garrison
            && (stats.is_none_or(|s| s.fields.mHealingPoints == 0) || unit.is_none_or(|u| u.complex.mCargo.is_empty()))
        {
            return None;
        }
        let (Some(u), Some(stats), Some(tick_ms)) = (unit, stats, tick_ms) else {
            // Even a missing record produces the base regeneration capture.
            return Some(Default::default());
        };
        Some(crate::combat::EeCombatRegenerateIn {
            timer: u.complex.mRegenerationTimer,
            tick_ms,
            hit_points: u.unit.mHitPoints,
            regeneration: stats.fields.mRegeneration,
            max_hit_points: stats.fields.mMaxHitPoints,
            interval: 0,
        })
    }
}

/// A temple performs its medic work before checking its own regeneration.
pub enum Healing {
    Body,
    Garrison,
    #[cfg(not(test))]
    Priest(Option<UnitClassHandle>),
}

enum HealingStage {
    Begin(Healing),
    #[cfg(not(test))]
    AfterWork(Option<UnitClassHandle>),
    Passengers(GarrisonScan),
    Finish,
}

pub(super) enum HealingFormula {
    Body(crate::combat::EeCombatRegenerateIn),
    Garrison(crate::combat::EeCombatRegenerateIn),
    Passenger(Option<UnitHandle>, crate::combat::EeCombatHealIn),
}

pub(super) enum HealingPause {
    #[cfg(not(test))]
    Work(super::goal_obj::GoalCall),
    Record(HealingFormula),
    Refresh(crate::world::ui_posts::IconRefresh),
}

/// A capture or selected-unit notification may change the next passenger.
/// Keep the slot range and the original timer, never the passenger list.
pub(super) struct HealingPass {
    stage: HealingStage,
    trace: Option<crate::combat::captured::FormulaTrace>,
    timer: i32,
    pending: Option<(Option<UnitHandle>, i32)>,
    healed: bool,
}

impl HealingPass {
    pub(super) fn new(kind: Healing) -> Self {
        Self { stage: HealingStage::Begin(kind), trace: None, timer: 0, pending: None, healed: false }
    }

    pub(super) fn calculate(&mut self, unit: Option<UnitHandle>, formula: HealingFormula) {
        let silent = crate::combat::captured::FormulaTrace::default();
        let trace = self.trace.as_ref().unwrap_or(&silent);
        match formula {
            HealingFormula::Body(input) => {
                let change = trace.regenerate(&input);
                self.timer = change.timer;
                self.pending = (change.set != 0).then_some((unit, change.hit_points));
                self.stage = HealingStage::Finish;
            }
            HealingFormula::Garrison(input) => {
                let timer = trace.timer(&crate::combat::EeCombatTimerIn {
                    timer: input.timer,
                    tick_ms: input.tick_ms,
                    interval: input.interval,
                });
                self.timer = timer.timer;
                self.stage = if timer.due != 0 && input.hit_points > 0 {
                    HealingStage::Passengers(GarrisonScan::new(unit))
                } else {
                    HealingStage::Finish
                };
            }
            HealingFormula::Passenger(target, input) => {
                let change = trace.heal(&input);
                self.pending = (change.set != 0).then_some((target, change.hit_points));
            }
        }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World, unit: Option<UnitHandle>) -> Option<HealingPause> {
        loop {
            if let Some((target, hp)) = self.pending.take() {
                self.healed = true;
                if let Some(panel) = super::eu_body::set_points_in(world, UnitHandle::opt_u64(target), i64::from(hp)) {
                    return Some(HealingPause::Refresh(panel));
                }
            }
            let formula = match &mut self.stage {
                #[cfg(not(test))]
                HealingStage::Begin(Healing::Priest(class)) => {
                    let class = *class;
                    self.stage = HealingStage::AfterWork(class);
                    if crate::world::ClassView::from_world_handle(world, class)
                        .is_some_and(|c| c.unit_class().fields.mIsMedic)
                    {
                        super::ucp_people::game::heal_search(world, unit);
                        let goal = super::unit_queries::UnitQueries { class, unit }.resolve(world).current_goal();
                        if goal.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalHealUnit) {
                            return Some(HealingPause::Work(goal.prepare(super::rust_goal::GoalAction::Work)));
                        }
                    }
                    continue;
                }
                #[cfg(not(test))]
                HealingStage::AfterWork(class) => {
                    let query = super::unit_queries::UnitQueries { class: *class, unit };
                    if query.resolve(world).stats().is_none_or(|stats| stats.mRegeneration <= 0) {
                        return None;
                    }
                    self.stage = HealingStage::Begin(Healing::Body);
                    continue;
                }
                HealingStage::Begin(kind) => {
                    if world.in_cinematic() {
                        return None;
                    }
                    let garrison = matches!(kind, Healing::Garrison);
                    let tick = world.unit_clock().map(|p| p.mTickTimeMs);
                    let mut input = super::step::UnitStep::for_tick(world, unit).regeneration(garrison, tick)?;
                    input.interval = world.data.rules.combat.regeneration_interval;
                    self.trace = world
                        .shared
                        .recording
                        .active()
                        .then(|| crate::combat::captured::FormulaTrace::for_session(&world.shared));
                    if garrison {
                        HealingFormula::Garrison(input)
                    } else {
                        HealingFormula::Body(input)
                    }
                }
                HealingStage::Passengers(scan) => {
                    let next = if scan.finished() { None } else { scan.next_in(world, scan.carrier) };
                    let Some((target, input)) = next else {
                        self.stage = HealingStage::Finish;
                        continue;
                    };
                    HealingFormula::Passenger(target, input)
                }
                HealingStage::Finish => {
                    // Recheck selection after the last hit-point notification.
                    if self.healed
                        && super::player_units::selected_panel_in(world, UnitHandle::opt_u64(unit), 0).is_some()
                    {
                        crate::world::ui_posts::UiPost::ResetPanel.queue(world);
                    }
                    UnitEdit::RegenerationTimer(self.timer).apply_in(world, unit);
                    return None;
                }
            };
            if self.trace.is_some() {
                return Some(HealingPause::Record(formula));
            }
            self.calculate(unit, formula);
        }
    }
}

/// `HealGarrison(unit)`: the living units garrisoned in a living unit healed by its healing points each second.
pub fn heal_garrison<H: UcHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    h.heal(unit, Healing::Garrison, sim_world);
    #[cfg(test)]
    {
        let Some((state, trace)) = h.regeneration_input(unit, true, sim_world) else { return };
        let timer = trace.timer(&crate::combat::EeCombatTimerIn {
            timer: state.timer,
            tick_ms: state.tick_ms,
            interval: state.interval,
        });
        let mut healed = false;
        if timer.due != 0 && state.hit_points > 0 {
            let mut scan = GarrisonScan::new(unit);
            while !scan.finished() {
                let Some((cargo, input)) = h.healing_input(&mut scan, sim_world) else { break };
                let change = trace.heal(&input);
                if change.set != 0 {
                    h.set_unit_hit_points(cargo, change.hit_points, sim_world);
                    healed = true;
                }
            }
        }
        h.finish_regeneration(unit, timer.timer, healed, sim_world);
    }
}

/// `Regenerate(unit)`: a living unit's hit points regenerated each second up to its maximum (not in cinematics).
pub fn regenerate<H: UcHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    h.heal(unit, Healing::Body, sim_world);
    #[cfg(test)]
    {
        let Some((state, trace)) = h.regeneration_input(unit, false, sim_world) else { return };
        let change = trace.regenerate(&state);
        if change.set != 0 {
            h.set_unit_hit_points(unit, change.hit_points, sim_world);
        }
        h.finish_regeneration(unit, change.timer, change.set != 0, sim_world);
    }
}

/// `BaseAddToRegion(unit)` (`add`) / `BaseRemoveFromRegion(unit)`: a placed unit (not a path marker) added to or
/// removed from the map's unit region of its tile.
pub(super) fn region(world: &mut crate::World, simple: Option<UnitHandle>, add: bool) {
    let Some(u) = crate::units::rec::unit_in(world, simple) else { return };
    if u.rts.mTileNode.is_none()
        || u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| {
            [ee_data::known::unit::WAYPOINT, ee_data::known::unit::PATHPOINT].contains(&(c.fields.mUnitType as i32))
        })
    {
        return;
    }
    let complex = world.units().handle_of_opt(u.unit.mComplexUnit);
    let tile = [u.rts.mTileX, u.rts.mTileY];
    let Some(table) = world.map_mut().and_then(|map| map.unit_regions_mut()) else { return };
    let [x, y] = tile.map(|axis| axis.wrapping_div(table.size()) as u32);
    if add {
        table.add(x, y, UnitHandle::from_u64(complex))
    } else {
        table.remove(x, y, UnitHandle::from_u64(complex))
    }
}

#[cfg(test)]
#[path = "uc_anim_tests.rs"]
mod tests;
