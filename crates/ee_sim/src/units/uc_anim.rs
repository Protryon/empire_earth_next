//! Per-tick unit behavior, including the animation clock, turret movement, terrain effects,
//! garrison healing, regeneration and region membership. Combat captures are emitted in
//! execution order, after releasing the borrow that provided each input.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::captured::{ee_combat_heal_captured, ee_combat_regenerate_captured, ee_combat_timer_captured};
use crate::units::animate::{animate as animate_clock, EeUnitsAnimateIn};
use crate::units::turret::{turn_turrets as turn, EeUnitsTurretPart, EeUnitsTurretsIn};
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor, um_arctan2};

/// `EEGetAttackFrameSet(unit)`
pub const EE_UNITS_UC_ATTACK_FRAME_SET: i32 = 461;
/// `class->FireShot(unit)`
pub const EE_UNITS_UC_FIRE_SHOT: i32 = 462;
/// `f[0] = unit->mStats->mTurretMaxAngularVelocity`
pub const EE_UNITS_UC_TURRET_RATE: i32 = 463;
/// `unit->GetModel()->mTurretParts.size()`
pub const EE_UNITS_UC_TURRET_PART_COUNT: i32 = 465;
/// `f[0..3] = unit->GetModel()->mTurretParts[b]->mPosition`
pub const EE_UNITS_UC_TURRET_PART_POSITION: i32 = 466;
/// Copy the transformation of the turret part at b.
pub const EE_UNITS_UC_TURRET_PART_TRANSFORM: i32 = 467;
/// `unit->mTrailEffectTimer`
pub const EE_UNITS_UC_TRAIL_TIMER: i32 = 469;
/// `gEffectManager->CreateUnitEffect(unit, class->mTrailEffect, NULL, 0, 0, 0)`
pub const EE_UNITS_UC_TRAIL_EFFECT_ON: i32 = 471;
/// `unit->SetTrailEffectTimer(class->mTrailEffect->mTime1)`
pub const EE_UNITS_UC_RESET_TRAIL_TIMER: i32 = 472;
/// `unit->mWakeTimer`
pub const EE_UNITS_UC_WAKE_TIMER: i32 = 473;
/// `f[0] = unit->GetInverseMaxVelocity()`
pub const EE_UNITS_UC_INVERSE_MAX_VELOCITY: i32 = 475;
/// `class->mRippleEffect->mTime1`
pub const EE_UNITS_UC_RIPPLE_TIME1: i32 = 476;
/// `class->mRippleEffect->mTime2`
pub const EE_UNITS_UC_RIPPLE_TIME2: i32 = 477;
/// `unit->GetModel()->GetTagPoints(unit->GetAnimation(), 0x22)`
pub const EE_UNITS_UC_RIPPLE_TAGS: i32 = 478;
/// tag point list `a`'s `mPoints.size()`
pub const EE_UNITS_UC_TAGS_SIZE: i32 = 479;
/// tag point list `a`'s `Scale(the transformation at b, unit->mPhysicalModel.GetScale())`
pub const EE_UNITS_UC_TAGS_SCALE: i32 = 481;
/// tag point list `a`'s `GetTagPoint(b)->GetPoint(unit->mPhysicalModel.GetFrame(), the transformation at c, f[0..3])`
pub const EE_UNITS_UC_TAG_POINT_AT: i32 = 482;
/// `gEffectManager->CreateTransformationEffect(the supplied transformation, class->mRippleEffect, NULL)`
pub const EE_UNITS_UC_RIPPLE_EFFECT_AT: i32 = 484;
/// `unit->mStats->mHealingPoints`
pub const EE_UNITS_UC_HEALING_POINTS: i32 = 485;
/// `unit->GetCargo(b)`
pub const EE_UNITS_UC_CARGO_AT: i32 = 491;
/// simple unit `a`'s `IsPathMarker()`
pub const EE_UNITS_UC_IS_PATH_MARKER: i32 = 505;
/// `gWorld.mMap->mUnitRegions`
pub const EE_UNITS_UC_UNIT_REGIONS: i32 = 506;
/// `EEUnitClassCount()`
pub const EE_UNITS_UC_CLASS_COUNT: i32 = 508;

const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
const GOAL_ATTACK_GROUND: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackGround as u8;
const GOAL_CAST_CALAMITY: u8 = crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity as u8;
const GOAL_HEAL_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
const TERRAIN_SNOW: i64 = 5;
const TERRAIN_DEEP_WATER: i64 = 1;
const TERRAIN_SHALLOW_WATER: i64 = 10;
/// the horse breath's tag point kind and the ripples'
pub(super) const TAGS_HORSE_BREATH: i32 = 0x16;

/// The unit-region table's Rust (ee_combat's FFI functions, as the C++ called them).
pub trait UcRegions {
    fn regions_size(&mut self, table: u64) -> i64;
    fn regions_add(&mut self, table: u64, x: u32, y: u32, unit: u64);
    fn regions_remove(&mut self, table: u64, x: u32, y: u32, unit: u64);
}

/// Tick-local copy. No reference to a unit or class survives the graphics lookup.
pub(super) struct AnimationSnapshot {
    pub(super) model: u64,
    input: EeUnitsAnimateIn,
}

impl AnimationSnapshot {
    pub(super) fn read(w: &crate::World, unit: &crate::world::Unit, class: u64, tick_ms: u32) -> Option<Self> {
        let cx = &unit.complex;
        // Foundations select a player-specific model through a callback. Keep
        // that lookup on the ordered statement path, as for unregistered data.
        if cx.mIsFoundation {
            return None;
        }
        let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats))?;
        let fields = &w.unit_classes().by_handle(class)?.fields;
        Some(Self {
            model: stats.links.mModel.raw() as u64,
            input: EeUnitsAnimateIn {
                paused: cx.mIsAnimationPaused,
                state: cx.mAnimation,
                time: cx.mAnimationTime,
                frame: unit.physical_model.frame,
                tick_ms,
                can_fire_over_walls: stats.fields.mCanFireOverWalls,
                velocity: cx.mVelocity,
                yaw_velocity: cx.mAngularVelocity.yaw,
                max_velocity: fields.mMaxVelocity,
                max_angular_velocity: fields.mMaxAngularVelocity,
                ..Default::default()
            },
        })
    }

    pub(super) fn input(self, graphic: &ee_data::tables::EeDataGraphicObjectFields) -> EeUnitsAnimateIn {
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

#[cfg(not(test))]
pub(super) fn animation_model(unit: u64, input: &mut EeUnitsAnimateIn) {
    // Only a foundation uses the player-specific graphic. Release the unit borrow
    // before looking up the player graphic, which can re-enter the simulation.
    enum Source {
        Foundation(u64, u64),
        Model(u64),
    }
    let source = crate::world::game_hooks::with_world(|w| {
        let view = crate::world::view::UnitView::from_world_handle(w, unit)?;
        let u = crate::units::rec::unit_in(w, unit)?;
        if view.is_complex() && u.complex.mIsFoundation {
            let player = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
            let class = u.unit.mUnitClass.and_then(|cid| w.class(cid)).map_or(0, crate::world::UnitClass::as_handle);
            Some(Source::Foundation(player, class))
        } else {
            let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?;
            Some(Source::Model(stats.links.mModel.raw() as u64))
        }
    });
    let model = match source {
        None => return,
        Some(Source::Model(handle)) => handle,
        Some(Source::Foundation(player, class)) => {
            crate::units::uu_body::player_class_graphic(&mut crate::units::uu_body::game::host(), player, class)
        }
    };
    crate::units::rec::with_graphic_fields(model, |graphic| apply_animation_model(input, graphic));
}

fn animation_fields<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) -> EeUnitsAnimateIn {
    let mut i = EeUnitsAnimateIn {
        state: h.animation_state(unit),
        paused: h.animation_paused(unit),
        ..Default::default()
    };
    h.animation_model(unit, &mut i);
    i.can_fire_over_walls = i.paused && i.loops && i.state == 8 && h.fires_over_walls(unit);
    i.foundation = !i.paused && !i.loops && h.foundation(unit);
    i.tick_ms = h.tick_ms() as u32;
    i.time = h.animation_time(unit);
    i.frame = h.animation_frame(unit) as u32;
    if !i.paused && i.speed_scaled {
        i.velocity = h.unit_velocity(unit);
        (i.max_velocity, i.yaw_velocity, i.max_angular_velocity) = h.animation_speeds(class, unit);
    }
    i
}

/// `Animate(unit)`: the unit's animation advanced by this tick (the clock animate.rs's), the idle pick and the
/// horse's breath, the frame sounds; the number of frames stepped.
pub fn animate<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) -> i64 {
    let i = h.animation_input(class, unit).unwrap_or_else(|| animation_fields(h, class, unit));
    let o = animate_clock(&i);
    if o.set_paused {
        h.edit_unit(unit, UnitEdit::AnimationPaused(o.paused));
    }
    if o.set_frame {
        h.set_model_frame(unit, o.frame);
    }
    if o.set_time {
        h.edit_unit(unit, UnitEdit::AnimationTime(o.time));
    }
    if o.stop_sound {
        if let Some(id) = h.unit_sound(unit) {
            h.stop_unit_sound(unit, id);
        }
    }
    if o.idle_pick {
        let random = h.idle_random();
        if random < 0.5 || random.is_nan() || h.fires_over_walls(unit) {
            h.play_animation(unit, 7);
        } else {
            h.play_animation(unit, 8);
        }
        if h.class_profile(class).horse && h.has_breath_tag(unit, i.state) {
            let mut allowed = true;
            let tile = h.unit_tile(unit);
            let time_of_day = h.time_of_day();
            if time_of_day < 0.45
                && time_of_day > 0.075
                && (tile == 0 || h.tile_terrain(tile) != TERRAIN_SNOW)
            {
                allowed = h.in_snow(unit);
            }
            if allowed && h.seen_by_current(unit) {
                h.horse_breath(unit);
            }
        }
    }
    let sound = match o.sound {
        1 | 2 => h.model_sounds(unit, Some(i.state as usize))[o.sound as usize - 1],
        _ => 0,
    };
    if !i.paused {
        h.edit_unit(unit, UnitEdit::AnimationFrame { next: o.next_frame as i32, fraction: o.fraction });
    }
    let steps = i64::from(o.steps);
    if sound == 0 {
        return steps;
    }
    let instance = h.unit_sound(unit);
    let same = h.sample_id(sound) == h.playing_sample(unit);
    if !same {
        if let Some(id) = instance {
            h.stop_unit_sound(unit, id);
        }
    }
    let params = h.sound_parameters(UnitSound { class, unit, sound });
    if same && instance.and_then(|id| crate::world::game_hooks::shared().sounds.voice(id)).is_some_and(|n| n.looping())
    {
        h.adjust_sound(unit, params);
    } else {
        h.play_animation_sound(unit, sound, params);
    }
    steps
}

/// `FireOnAttackFrame(unit, arg, frame)`: a shot fired when an attacking unit's animation steps across one of its
/// attack set's sound frames.
pub fn fire_on_attack_frame<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64, arg: i64, frame: i64) {
    let mut s = S { h, class, unit };
    let index = s.s(EE_UNITS_UC_ATTACK_FRAME_SET);
    let mut frames = EeUnitsAnimateIn { state: index as u32, ..Default::default() };
    s.h.animation_model(unit, &mut frames);
    let (first, last) = (frames.sound1_frame, frames.sound2_frame);
    let old = s.h.animation_frame(s.unit) as u32;
    let frame = frame as u32;
    if s.s(EE_UNITS_UC_ANIMATION) as u32 == index as u32
        && arg != 0
        && s.s(EE_UNITS_UC_PAUSED) == 0
        && ((first > frame && (old >= first || old <= frame))
            || (frame > first && (old <= frame && old >= first))
            || (last > frame && (old >= last || old <= frame))
            || (frame > last && (old <= frame && old >= last)))
    {
        s.s(EE_UNITS_UC_FIRE_SHOT);
    }
}

/// The turrets' turn for one tick (turret.rs): aim at (`x`, `y`) or turn back; each angle stored back where it
/// differs.
fn turn_turrets_toward<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64, aim: bool, x: f32, y: f32) {
    let mut s = S { h, class, unit };
    let mut i = EeUnitsTurretsIn {
        aim,
        alive: s.h.living(unit),
        turn_rate: s.float(EE_UNITS_UC_TURRET_RATE, 0, 0),
        tick_seconds: s.h.tick_seconds(),
        scale: s.h.unit_stats_scale(s.unit),
        ..Default::default()
    };
    s.h.read_transform(unit, &mut i.location);
    i.target_x = x;
    i.target_y = y;
    let count = s.s(EE_UNITS_UC_TURRET_PART_COUNT) as u32 as usize;
    if count == 0 || (!aim && !i.alive) {
        return;
    }
    let mut parts = vec![EeUnitsTurretPart::default(); count];
    for (k, part) in parts.iter_mut().enumerate() {
        let k = k as i64;
        s.point(EE_UNITS_UC_TURRET_PART_POSITION, 0, k, 0, &mut part.position);
        s.h.uc_typed(UcTypedOp::TurretTransform {
            class: s.class,
            unit: s.unit,
            index: k as usize,
            out: &mut part.transform,
        });
        part.angle = s.h.turret_yaw(s.unit, k as usize);
    }
    turn(&i, &mut parts);
    for (k, part) in parts.iter().enumerate() {
        if s.h.turret_yaw(s.unit, k as usize) != part.angle {
            s.h.edit_unit(s.unit, UnitEdit::TurretAngle(k, part.angle));
        }
    }
}

/// `TurnTurretsBack(unit)`: each turret of a living unit turned back toward straight ahead.
pub fn turn_turrets_back<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    turn_turrets_toward(h, class, unit, false, 0.0, 0.0);
}

/// `TurnTurrets(unit)`: each turret turned toward the unit's attack, heal or calamity target; else back.
pub fn turn_turrets<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let s = S { h: &mut *h, class, unit };
    let goal = s.h.current_goal(s.unit);
    let kind = if goal != 0 { s.h.goal_type(goal) } else { 0 };
    if goal == 0
        || (kind != GOAL_ATTACK_UNIT
            && kind != GOAL_ATTACK_GROUND
            && kind != GOAL_CAST_CALAMITY
            && kind != GOAL_HEAL_UNIT)
    {
        turn_turrets_back(h, class, unit);
        return;
    }
    let mut target = [0.0f32; 3];
    if kind == GOAL_ATTACK_UNIT {
        let attacked = s.h.attack_unit_target(goal);
        let complex = s.h.complex_handle(attacked);
        if complex != 0 {
            target = s.h.physical_position(complex);
        } else {
            let [x, y] = s.h.tile_coords(attacked);
            target[0] = x as f32;
            target[1] = y as f32;
        }
    } else {
        s.h.read_goal_location(goal, &mut target);
    }
    turn_turrets_toward(h, class, unit, true, target[0], target[1]);
}

/// `UpdateTrail(unit)`: the trail timer counted down; the class's trail effect each time it runs out.
pub fn update_trail<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    let time = s.s(EE_UNITS_UC_TRAIL_TIMER) as i32;
    if time > 0 {
        let mut left = time.wrapping_sub(s.h.tick_ms());
        if left < 0 {
            left = 0;
        }
        s.h.edit_unit(s.unit, UnitEdit::TrailTimer(left));
    } else {
        s.s(EE_UNITS_UC_TRAIL_EFFECT_ON);
        s.s(EE_UNITS_UC_RESET_TRAIL_TIMER);
    }
}

/// `UpdateRipples(unit)`: ripples behind a unit on water at a rate that grows with its speed.
pub fn update_ripples<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h: &mut *h, class, unit };
    let tile = s.h.unit_tile(unit);
    if tile == 0 {
        return;
    }
    let terrain = s.a(EE_UNITS_UC_TILE_TERRAIN, tile);
    if terrain != TERRAIN_DEEP_WATER && terrain != TERRAIN_SHALLOW_WATER {
        return;
    }
    let time = s.s(EE_UNITS_UC_WAKE_TIMER) as i32;
    let progress = s.h.unit_velocity(s.unit);
    let rate = s.float(EE_UNITS_UC_INVERSE_MAX_VELOCITY, 0, 0) * progress;
    let maximum = s.s(EE_UNITS_UC_RIPPLE_TIME2) as u32;
    let time1 = s.s(EE_UNITS_UC_RIPPLE_TIME1) as u32;
    if (time as f32) < maximum as f32 - maximum.wrapping_sub(time1) as f32 * rate {
        let new_time = time.wrapping_add(s.h.tick_ms());
        if s.s(EE_UNITS_UC_WAKE_TIMER) as i32 != new_time {
            s.h.edit_unit(unit, UnitEdit::WakeTimer(new_time));
        }
    } else {
        create_ripples(h, class, unit);
        let mut s = S { h, class, unit };
        if s.s(EE_UNITS_UC_WAKE_TIMER) != 0 {
            s.h.edit_unit(unit, UnitEdit::WakeTimer(0));
        }
    }
}

/// `CreateRipples(unit)`: the class's ripple effect at the model's ripple tag points under water, when the player
/// sees the unit.
// the original's `!(a < 0.0f)` tests (a NaN height passes them)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn create_ripples<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    let mut effect = GeTransformation::IDENTITY;
    let mut model = GeTransformation::IDENTITY;
    let tags = s.s(EE_UNITS_UC_RIPPLE_TAGS) as u64;
    if tags == 0 || s.a(EE_UNITS_UC_TAGS_SIZE, tags) == 0 || !s.h.seen_by_current(unit) {
        return;
    }
    s.h.read_transform(unit, &mut model.m);
    s.h.uc_typed(UcTypedOp::ScaleTags { class, unit, list: tags, matrix: &mut model });
    let mut i = 0i64;
    while (i as u64) < s.a(EE_UNITS_UC_TAGS_SIZE, tags) as u64 {
        let mut location = [0.0f32; 3];
        s.h.uc_typed(UcTypedOp::ProjectedTag {
            class,
            unit,
            list: tags,
            index: i as usize,
            matrix: &model,
            out: &mut location,
        });
        let y = floor(location[1]);
        let x = floor(location[0]);
        let tile = s.h.tile_at([x as i32, y as i32]);
        i += 1;
        if tile == 0 || !(s.h.ground_height(tile) < 0.0) || !(location[2] < 0.0) {
            continue;
        }
        effect.set_orientation(RotationOrder::Ypr, um_arctan2(model.m[1][0], model.m[0][0]), 0.0, 0.0);
        effect.m[0][3] = location[0];
        effect.m[1][3] = location[1];
        effect.m[2][3] = location[2];
        s.h.uc_typed(UcTypedOp::Ripple { class: s.class, unit: s.unit, matrix: &effect.m });
    }
}

/// `HealGarrison(unit)`: the living units garrisoned in a living unit healed by its healing points each second.
pub fn heal_garrison<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UC_HEALING_POINTS) == 0 || s.h.passenger_count(unit) == 0 || s.h.cinematic() {
        return;
    }
    let state = s.h.regeneration_input(unit);
    let timer = ee_combat_timer_captured(&crate::combat::EeCombatTimerIn {
        timer: state.timer,
        tick_ms: state.tick_ms,
        interval: state.interval,
    });
    if timer.due != 0 && state.hit_points > 0 {
        let mut healed = false;
        let count = s.h.passenger_count(unit);
        for i in 0..count {
            let cargo = s.b(EE_UNITS_UC_CARGO_AT, i64::from(i)) as u64;
            // The previous hit-point update can change the next cargo's state.
            let Some(input) = s.h.healing_input(unit, cargo) else { continue };
            let change = ee_combat_heal_captured(&input);
            if change.set != 0 {
                s.h.set_unit_hit_points(cargo, change.hit_points);
                healed = true;
            }
        }
        if healed {
            s.h.refresh_active_group(unit);
        }
    }
    s.h.edit_unit(s.unit, UnitEdit::RegenerationTimer(timer.timer));
}

/// `Regenerate(unit)`: a living unit's hit points regenerated each second up to its maximum (not in cinematics).
pub fn regenerate<H: UcHost + ?Sized>(h: &mut H, _class: u64, unit: u64) {
    if h.cinematic() {
        return;
    }
    let change = ee_combat_regenerate_captured(&h.regeneration_input(unit));
    if change.set != 0 {
        h.set_unit_hit_points(unit, change.hit_points);
        h.refresh_active_group(unit);
    }
    h.edit_unit(unit, UnitEdit::RegenerationTimer(change.timer));
}

/// `BaseAddToRegion(unit)` (`add`) / `BaseRemoveFromRegion(unit)`: a placed unit (not a path marker) added to or
/// removed from the map's unit region of its tile.
pub fn region<H: UcHost + UcRegions + ?Sized>(h: &mut H, class: u64, simple: u64, add: bool) {
    let table;
    let tile;
    let complex;
    {
        let mut s = S { h: &mut *h, class, unit: 0 };
        if !s.h.has_tile_node(simple) || s.a(EE_UNITS_UC_IS_PATH_MARKER, simple) != 0 {
            return;
        }
        table = s.s(EE_UNITS_UC_UNIT_REGIONS) as u64;
        tile = s.h.tile_coords(simple);
        complex = s.h.complex_handle(simple);
    }
    let size = h.regions_size(table) as i32;
    let [x, y] = tile.map(|axis| axis.wrapping_div(size) as u32);
    if add {
        h.regions_add(table, x, y, complex);
    } else {
        h.regions_remove(table, x, y, complex);
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::combat::regions::EeCombatUnitRegions;
    use crate::units::uc_body::game::Game;

    pub(crate) fn with_table<R>(table: u64, f: impl FnOnce(&mut EeCombatUnitRegions) -> R) -> R {
        // SAFETY: a live, unaliased record (host contract, unverified: census-laundering.md)
        f(unsafe { crate::world::unit_arrays::mut_at(table as usize) })
    }

    impl UcRegions for Game {
        fn regions_size(&mut self, table: u64) -> i64 {
            i64::from(with_table(table, |t| t.size()))
        }
        fn regions_add(&mut self, table: u64, x: u32, y: u32, unit: u64) {
            with_table(table, |t| t.add(x, y, unit))
        }
        fn regions_remove(&mut self, table: u64, x: u32, y: u32, unit: u64) {
            with_table(table, |t| t.remove(x, y, unit))
        }
    }
}

#[cfg(test)]
#[path = "uc_anim_tests.rs"]
mod tests;
