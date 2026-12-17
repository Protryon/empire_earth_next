//! Storm creation, route planning, intensity, movement and wind.
//! Rendering, effect lifetimes, and archive I/O remain with the game.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

#[path = "storm_creation.rs"]
mod creation;
pub use creation::{Precipitation, StormRoute};
use ee_base::math::um::lrintf;
use ee_base::random::RandomStream;
use std::ffi::CStr;

/// `EEStormType`'s kinds.
pub const STORM_UNKNOWN: i32 = 0;
pub const STORM_RAIN: i32 = 1;
pub const STORM_SNOW: i32 = 2;
pub const STORM_HURRICANE: i32 = 3;
pub const STORM_BLIZZARD: i32 = 4;
/// `kStormMaximumStay`.
const MAXIMUM_STAY: f32 = 45000.0;

/// The storm's plain members (names and order the C++ class's).
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppStormFields {
    /// = 1; clamped to [0, 2]
    pub mTargetIntensity: f32,
    /// = 1; the weather effect's intensity follows it
    pub mIntensity: f32,
    /// = 0.02: the fade's relative step
    pub mStep: f32,
    /// the kind (1..4)
    pub mType: i32,
    /// = 1; the step's state (2 routing, 3 moving, 4 pausing, 5 dying, 6 over, 7 lingering, 8 to route again)
    pub mState: i32,
    pub mNextMoveTime: u32,
    /// = -1
    pub mEndTime: u32,
    /// a hurricane or a blizzard
    pub mIsSevere: bool,
}

/// The C++ parts a step reaches.
pub trait StormHost {
    /// Take and reverse a finished route. Only a pending request blocks movement.
    fn take_ready_path(&mut self) -> bool;
    /// `RequestRoute`: the old request cancelled, a new one with the kind's planner
    fn request_route(&mut self);
    /// the path's length
    fn path_len(&mut self) -> usize;
    /// the effect's centre's squared distance to the path's last point (`goal` false) or to the goal
    fn distance_squared(&mut self, goal: bool) -> i32;
    /// `mPath.pop_back()`
    fn pop_path(&mut self);
    /// the effect moved to the path's last point (`goal` false) or to the goal, within the storm's area
    fn move_to(&mut self, goal: bool);
    /// the effect's tile count
    fn tile_count(&mut self) -> u32;
    /// the effect ended (its elapsed time its duration)
    fn end_effect(&mut self);
    /// the effect's intensity
    fn set_effect_intensity(&mut self, intensity: f32);
    /// `gWorld.GetGameSpeed()`
    fn game_speed(&mut self) -> f32;
    /// the environment manager's colour back to the storm colour (a rain storm's end)
    fn reset_color(&mut self);
}

/// `GetTypeName`.
pub fn type_name(kind: i32) -> &'static CStr {
    match kind {
        STORM_UNKNOWN => c"Unknown",
        STORM_RAIN => c"Rain",
        STORM_SNOW => c"Snow",
        STORM_HURRICANE => c"Hurricane",
        STORM_BLIZZARD => c"Blizzard",
        5 => c"PlaceHolder1",
        6 => c"PlaceHolder2",
        7 => c"PlaceHolder3",
        8 => c"PlaceHolder4",
        _ => c"Type Not defined",
    }
}

/// The constructor's members for a kind (a known kind then begins).
pub fn new_fields(kind: i32) -> EeAppStormFields {
    EeAppStormFields {
        mTargetIntensity: 1.0,
        mIntensity: 1.0,
        mStep: 0.02,
        mType: kind,
        mState: 1,
        mNextMoveTime: 0,
        mEndTime: 0xffff_ffff,
        mIsSevere: kind == STORM_HURRICANE || kind == STORM_BLIZZARD,
    }
}

/// `SetIntensity`: the storm's and its effect's.
pub fn set_intensity(s: &mut EeAppStormFields, h: &mut impl StormHost, intensity: f32) {
    s.mIntensity = intensity;
    h.set_effect_intensity(intensity);
}

/// `SetTargetIntensity`: clamped to [0, 2] (a NaN kept, as the C++'s tests).
pub fn set_target_intensity(s: &mut EeAppStormFields, intensity: f32) {
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    let v = if !(intensity > 2.0) {
        if intensity < 0.0 {
            0.0
        } else {
            intensity
        }
    } else {
        2.0
    };
    s.mTargetIntensity = v;
}

/// `Grow`: one step up toward the target (from nothing straight to 0.15).
pub fn grow(s: &mut EeAppStormFields, h: &mut impl StormHost) {
    let mut v = (if s.mIntensity != 0.0 { s.mStep * s.mIntensity } else { 0.15 }) + s.mIntensity;
    if v > s.mTargetIntensity {
        v = s.mTargetIntensity;
    }
    set_intensity(s, h, v);
}

/// `Shrink`: one step down toward the target, nothing at 0.005 or below.
pub fn shrink(s: &mut EeAppStormFields, h: &mut impl StormHost) {
    let mut v = s.mIntensity - s.mStep * s.mIntensity;
    if v < s.mTargetIntensity {
        v = s.mTargetIntensity;
    }
    if v <= 0.005 {
        v = 0.0;
    }
    set_intensity(s, h, v);
}

/// `lrintf(speed * f) + time`, the C++'s unsigned sum.
fn later(h: &mut impl StormHost, f: f32, time: u32) -> u32 {
    let speed = h.game_speed();
    (lrintf(speed * f) as i32 as u32).wrapping_add(time)
}

/// `Step(time)`: follows the route to the goal, lingers, then dies away (also at the end time); the intensity fades
/// toward the target (always 0.4 while alive: the hour is fixed at 10).
pub fn step(s: &mut EeAppStormFields, h: &mut impl StormHost, time: u32, random: &RandomStream) {
    let hour = 10.0f32;
    let mut intensity = 0.4f32;
    let severe = s.mType == STORM_BLIZZARD || s.mType == STORM_HURRICANE;
    if hour > 12.0 {
        intensity = if hour < 24.0 {
            (if severe { 2.0 } else { 1.0 }) * (hour / 24.0)
        } else if severe {
            2.0
        } else {
            1.0
        };
    }
    match s.mState {
        2 if h.take_ready_path() => s.mState = 3,
        3 => {
            if s.mNextMoveTime <= time {
                if h.path_len() != 0 {
                    if h.distance_squared(false) <= 9 {
                        h.pop_path();
                    }
                    let goal = h.path_len() == 0;
                    h.move_to(goal);
                }
                if h.distance_squared(true) <= 9 {
                    s.mState = 7;
                    let stay = random.generate() * (MAXIMUM_STAY - 15000.0) + 15000.0;
                    s.mNextMoveTime = later(h, stay, time);
                } else {
                    if random.generate() <= 0.25 {
                        s.mState = 4;
                    }
                    s.mNextMoveTime = later(h, 15000.0, time);
                }
            }
            if h.tile_count() < 45 {
                s.mState = 5;
            }
        }
        4 => {
            if random.generate() <= 0.4 {
                s.mState = 3;
            }
            s.mNextMoveTime = later(h, 15000.0, time);
        }
        5 => {
            intensity = 0.0;
            s.mState = 6;
        }
        6 => {
            intensity = 0.0;
            h.end_effect();
        }
        7 => {
            if s.mNextMoveTime <= time {
                s.mState = 5;
            }
        }
        8 => {
            h.request_route();
            s.mState = 2;
        }
        _ => {}
    }
    if s.mEndTime <= time {
        if s.mType == STORM_RAIN || s.mType == STORM_HURRICANE {
            h.reset_color();
        }
        s.mState = 5;
    }
    set_target_intensity(s, intensity);
    if s.mIntensity < s.mTargetIntensity {
        grow(s, h);
    } else if s.mIntensity > s.mTargetIntensity {
        shrink(s, h);
    }
}

/// The AI's tile kinds (ee/EEAIKindIDs.h) the planners price.
const LAND: i32 = 1;
const WATER: i32 = 2;
const CLIFF: i32 = 3;
const FOREST: i32 = 4;
const MAP_EDGE: i32 = 6;
const SHALLOWS: i32 = 7;
const SHALLOWS_SHORE: i32 = 8;
const SHALLOWS_NEAR_SHORE: i32 = 9;
const SHORE: i32 = 10;
const NEAR_SHORE: i32 = 11;
const WALL: i32 = 0xd;
const GATE: i32 = 0xe;
const SPACE: i32 = 0xf;

/// A route step's base: 1 within a sector, else 10 straight or 14 diagonal between sector centres.
fn base_cost(other_sector: bool, straight: bool) -> i32 {
    if other_sector {
        if straight {
            10
        } else {
            14
        }
    } else {
        1
    }
}

/// `EEAIGPGModifierStormRoutePlannerSnow::GetCost`: cheap over cliffs and hills, dear over forest, shallows and the
/// map edge (`hill`: the step's tile is on a hill; asked only for land, walls and gates).
pub fn snow_cost(other_sector: bool, straight: bool, kind: i32, hill: &mut impl FnMut() -> bool) -> i32 {
    let cost = base_cost(other_sector, straight);
    match kind {
        LAND => {
            if hill() {
                1
            } else {
                cost + 2
            }
        }
        CLIFF => 1,
        FOREST | SHALLOWS => cost + 20,
        MAP_EDGE => cost + 500,
        WALL | GATE => {
            if hill() {
                1
            } else {
                cost + 5
            }
        }
        _ => cost + 100,
    }
}

/// `EEAIGPGModifierStormRoutePlannerRain::GetCost`: cheap along shores, dear over water, cliffs and the map edge.
pub fn rain_cost(other_sector: bool, straight: bool, kind: i32) -> i32 {
    let cost = base_cost(other_sector, straight);
    match kind {
        WATER | SHALLOWS | CLIFF => cost + 20,
        MAP_EDGE | SPACE => cost + 500,
        SHALLOWS_SHORE | SHALLOWS_NEAR_SHORE | SHORE | NEAR_SHORE => 1,
        _ => cost + 100,
    }
}

pub fn is_rain(storm_type: i32) -> bool {
    storm_type == STORM_RAIN || storm_type == STORM_HURRICANE
}

pub fn is_snow(storm_type: i32) -> bool {
    storm_type == STORM_SNOW || storm_type == STORM_BLIZZARD
}

/// the wind's limits (EEEnvironmentManager.cpp's .rdata)
const WIND_STEP_MAXIMUM: f32 = 1.3333333e-06;
const WIND_MINIMUM: f32 = 1.25e-06;
const WIND_MAXIMUM: f32 = 1.4285714e-06;
const WIND_STEP_MINIMUM: f32 = 1e-08;

/// The wind's step toward `target` by `rate`: the new wind.
fn wind_toward(wind: f32, target: f32, rate: f32) -> f32 {
    if wind < target {
        let w = wind + rate;
        if w > target {
            target
        } else {
            w
        }
    } else {
        let w = wind - rate;
        if w < target {
            target
        } else {
            w
        }
    }
}

/// The rate that reaches `target` from `wind` in about fifteen steps (the C++'s `/ 15.0` in double), clamped.
fn wind_rate(wind: f32, target: f32) -> f32 {
    let delta = target - wind;
    let step = ((if delta < 0.0 { -delta } else { delta }) as f64 / 15.0) as f32;
    let at_least = if step > WIND_STEP_MINIMUM { step } else { WIND_STEP_MINIMUM };
    if at_least < WIND_STEP_MAXIMUM {
        at_least
    } else {
        WIND_STEP_MAXIMUM
    }
}

/// The original successful roll consumes one further draw and looks up
/// rain media. It does not create a storm.
pub fn roll_for_rain(random: &RandomStream, remaining: usize, max: u32) -> bool {
    if remaining < max as usize && random.generate() * (1.0 - 0.0001) + 0.0001 <= 0.2 {
        random.generate();
        true
    } else {
        false
    }
}

/// Only write the fields changed by this tick. A draw can run an observer.
pub enum WindChange {
    Step(f32),
    Target { target: f32, rate: Option<f32> },
}

pub fn advance_wind(random: &RandomStream, wind: f32, target: f32, rate: f32) -> WindChange {
    if wind != target {
        return WindChange::Step(wind_toward(wind, target, rate));
    }
    let target = random.generate() * (WIND_MAXIMUM - WIND_MINIMUM) + WIND_MINIMUM;
    WindChange::Target { target, rate: (wind != target).then(|| wind_rate(wind, target)) }
}

#[cfg(test)]
mod wind_tests {
    use super::*;
    #[test]
    fn the_wind_steps_and_its_rate_clamps() {
        assert_eq!(wind_toward(1.0, 2.0, 0.5), 1.5);
        assert_eq!(wind_toward(1.0, 1.2, 0.5), 1.2);
        assert_eq!(wind_toward(2.0, 1.0, 0.5), 1.5);
        assert_eq!(wind_toward(2.0, 1.9, 0.5), 1.9);
        assert_eq!(wind_rate(WIND_MINIMUM, WIND_MINIMUM + 1e-12), WIND_STEP_MINIMUM);
        assert_eq!(wind_rate(0.0, 1.0), WIND_STEP_MAXIMUM);
        let d = WIND_MAXIMUM - WIND_MINIMUM;
        assert_eq!(wind_rate(WIND_MINIMUM, WIND_MAXIMUM), (d as f64 / 15.0) as f32);
    }
}
