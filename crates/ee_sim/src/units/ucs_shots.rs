//! Unit creation, launch, flight effects, and target footprints.
//! The simulation reads the launcher upgrade before applying the launch edits.
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeColor, GeTransformation, GeVector};
use ee_base::math::um::{um_arccos, um_arctan2, um_cos};

pub(crate) trait ShotHost: UcHost {
    fn unit_type(&mut self, unit: u64) -> i64;
    fn pitch(&mut self, unit: u64, from: [f32; 3], to: [f32; 3]) -> (bool, f32);
    fn launch_speed(&mut self, unit: u64) -> f32;
    fn launcher(&mut self, unit: u64) -> (u64, f32);
    fn trail(&mut self, class: u64) -> u64;
    fn ripple(&mut self, class: u64) -> u64;
    fn detailed(&mut self, effect: u64) -> bool;
    fn is_complex(&mut self, target: u64) -> bool;
    fn flight(&mut self, unit: u64) -> (i32, f32);
    fn update(&mut self, class: u64, unit: u64);
    fn find_drop(&mut self, unit: u64) -> (u64, [f32; 3]);
    fn first_cargo(&mut self, unit: u64) -> u64;
    fn unload(&mut self, unit: u64, cargo: u64);
    fn launch_cargo(&mut self, class: u64, unit: u64, target: u64, at: [f32; 3], cargo: u64);
    fn tile(&mut self, unit: u64) -> u64;
    fn previous(&mut self, unit: u64) -> u64;
    fn next(&mut self, unit: u64) -> u64;
    fn footprint(&mut self, unit: u64) -> ([i32; 2], i32);
}

const ACTION_ADVANCE: i64 = 10003;
const UNIT_TYPE_CP_ICBM: i64 = 0x2ee;
const UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT: i64 = 0x305;
const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
/// the flight animation
const ANIMATION_FLIGHT: i64 = 0xd;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

fn position(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

/// The new shot's start: `BaseUnitCreated`, its contact location
fn created<H: ShotHost + ?Sized>(s: &mut S<'_, H>) {
    let (class, unit) = (s.class, s.unit);
    base_unit_created(s.h, class, unit);
    let mut here = [0.0f32; 3];
    s.point(EE_UNITS_UC_LOCATION, unit, 0, 0, &mut here);
    let [x, y, z] = here;
    s.h.edit_unit(unit, UnitEdit::Contact(Ge3DPoint { x, y, z }));
}

/// The flight's start: the flight animation, advancing
fn advance<H: ShotHost + ?Sized>(s: &mut S<'_, H>) {
    s.b(EE_UNITS_UC_SET_ANIMATION, ANIMATION_FLIGHT);
    s.b(EE_UNITS_UC_START_ACTION_SELF, ACTION_ADVANCE);
    s.s(EE_UNITS_UC_CLASS_ACTION_CHANGED);
}

/// `ProjectileUnitCreated(unit)`: its start point recorded, full speed, advancing.
pub(crate) fn projectile_created<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    created(&mut s);
    s.h.edit_unit(unit, UnitEdit::FullSpeed);
    advance(&mut s);
}

/// `MissileUnitCreated(unit)`: its start point recorded, stopped; all but the ICBM advancing.
pub(crate) fn missile_created<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    created(&mut s);
    s.h.edit_unit(unit, UnitEdit::Velocity(0.));
    if s.h.unit_type(unit) == UNIT_TYPE_CP_ICBM {
        return;
    }
    advance(&mut s);
}

/// The launch's end: the flight time reset, the orientation, the start point, the speed, the turned placement
fn launch<H: ShotHost + ?Sized>(s: &mut S<'_, H>, t: &mut GeTransformation, yaw: f32, pitch: f32, velocity: f32) {
    let unit = s.unit;
    let start = position(t);
    s.h.edit_unit(unit, UnitEdit::FlightTime(0));
    s.h.edit_unit(unit, UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw, pitch, roll: 0.0 }));
    s.h.edit_unit(unit, UnitEdit::ProjectileStart(start));
    s.h.edit_unit(unit, UnitEdit::Velocity(velocity));
    t.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.0);
    s.update_tile(&t.m);
}

/// The unit's forward direction (its transformation's y axis) and the yaw it gives
fn forward(t: &GeTransformation) -> (GeVector, f32) {
    let direction = t.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    (direction, um_arctan2(-direction.x, direction.y))
}

/// `ProjectileLaunchProjectile(unit, location)`: the projectile launched at the ballistic pitch for its launcher's
/// stats; whether there is one.
pub(crate) fn projectile_launch<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64, location: [f32; 3]) -> bool {
    let mut s = S { h, class, unit };
    let mut t = GeTransformation::IDENTITY;
    s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
    let (result, angle) = s.h.pitch(unit, position(&t), location);
    let (_, yaw) = forward(&t);
    let speed = s.h.launch_speed(unit);
    launch(&mut s, &mut t, yaw, angle, um_cos(angle) * speed);
    result
}

/// `BombLaunchProjectile(unit, location)`: the bomb dropped along its carrier's heading, pitched down by the
/// launcher's tilt (0 to -90 degrees), with the launch speed's horizontal part; true.
pub(crate) fn bomb_launch<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = S { h, class, unit };
    let mut t = GeTransformation::IDENTITY;
    s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
    let speed = s.h.launch_speed(unit);
    let (direction, yaw) = forward(&t);
    let tilt = s.h.launcher(unit).1;
    // held to 0..-90 degrees (a NaN stays one, as in the original's two tests)
    let pitch = (um_arccos(-direction.z) - HALF_PI + tilt).clamp(-HALF_PI, 0.0);
    launch(&mut s, &mut t, yaw, pitch, um_cos(pitch) * speed);
    true
}

/// `MissileLaunchProjectile(unit, location)`: the missile tilted to its launcher's launch pitch, its launch delay and
/// a 300 s lifetime started; true.
pub(crate) fn missile_launch<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = S { h, class, unit };
    let mut rotation = GeTransformation::IDENTITY;
    let pitch = s.h.launcher(unit).1;
    rotation.set_orientation(RotationOrder::Ypr, 0.0, pitch, 0.0);
    let mut here = GeTransformation::IDENTITY;
    s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut here.m);
    let t = here.compose(&rotation);
    s.update_tile(&t.m);
    s.h.edit_unit(unit, UnitEdit::LaunchTimers);
    s.h.edit_unit(unit, UnitEdit::Velocity(0.));
    true
}

/// `ProjectileUpdateEffects(unit)`: a living projectile's trail (when moving) and ripples, as the effect detail
/// allows them.
pub(crate) fn projectile_effects<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h: &mut *h, class, unit };
    if s.s(EE_UNITS_UC_HIT_POINTS) <= 0 {
        return;
    }
    let trail = s.h.trail(class);
    if trail != 0 && s.float(EE_UNITS_UC_VELOCITY_FIELD, 0, 0) != 0.0 && s.h.detailed(trail) {
        update_trail(s.h, class, unit);
    }
    let ripple = s.h.ripple(class);
    if ripple != 0 && s.h.detailed(ripple) {
        update_ripples(s.h, class, unit);
    }
}

/// `BombUpdate(unit)`: an SAS explosive's target blinks red every half second while it attacks; then the
/// projectile's update.
pub(crate) fn bomb_update<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    if s.h.unit_type(unit) == UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT {
        let goal = s.h.current_goal(s.unit);
        if goal != 0 && s.h.goal_type(goal) == GOAL_ATTACK_UNIT {
            let attacked = s.a(EE_UNITS_UC_ATTACK_TARGET, goal) as u64;
            if attacked != 0 && s.h.is_complex(attacked) {
                let target = attacked;
                let time = (s.h.flight(unit).0 as u32) % 1000;
                if time > 500 {
                    s.h.edit_unit(target, UnitEdit::Tinted(true));
                    s.h.edit_unit(target, UnitEdit::Color(GeColor { red: 0.9, green: 0., blue: 0.2 }));
                } else {
                    s.h.edit_unit(target, UnitEdit::Tinted(false));
                }
            }
        }
    }
    s.h.update(class, unit);
}

/// `LaunchStoredMissile(unit)`: a carrier's first cargo unit (a bomb) dropped at its target and set moving.
pub(crate) fn launch_stored<H: ShotHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UC_CARGO_COUNT) <= 0 {
        return;
    }
    let (target, location) = s.h.find_drop(unit);
    let cargo = s.h.first_cargo(unit);
    s.h.unload(unit, cargo);
    s.h.launch_cargo(class, unit, target, location, cargo);
    s.ab(EE_UNITS_UC_SET_ANIMATION_OF, cargo, ANIMATION_FLIGHT);
    s.ab(EE_UNITS_UC_START_ACTION, cargo, ACTION_ADVANCE);
    s.a(EE_UNITS_UC_ACTION_CHANGED, cargo);
}

/// `EEIsOnTargetTiles(unit, target)`: whether the unit stands on one of the target's tiles (every part of a
/// multi-part target, its whole footprint).
pub(crate) fn on_target_tiles<H: ShotHost + ?Sized>(h: &mut H, unit: u64, target: u64) -> bool {
    let mut s = S { h, class: 0, unit: 0 };
    let mut part = s.h.complex_handle(target);
    let tile = s.h.tile(unit);
    let mut result = false;
    if part == 0 {
        return tile == s.h.tile(target);
    }
    loop {
        let previous = s.h.previous(part);
        if previous == 0 {
            break;
        }
        part = previous;
    }
    while part != 0 && !result {
        let ([tx, ty], size) = s.h.footprint(part);
        if size == 1 {
            result = tile == s.h.tile(part);
        } else {
            let mut x = tx as u32;
            let end_x = x.wrapping_add(size as u32);
            while x < end_x && !result {
                let mut y = ty as u32;
                let end_y = y.wrapping_add(size as u32);
                while y < end_y && !result {
                    result = tile == s.abc(EE_UNITS_UC_GET_TILE, 0, i64::from(x as i32), i64::from(y as i32)) as u64;
                    y = y.wrapping_add(1);
                }
                x = x.wrapping_add(1);
            }
        }
        part = s.h.next(part);
    }
    result
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::{rec, uc_body::game::Game};
    impl ShotHost for Game {
        fn unit_type(&mut self, unit: u64) -> i64 {
            rec::with_unit_class(unit, |_, c| i64::from(c.fields.mUnitType)).unwrap_or_default()
        }
        fn pitch(&mut self, unit: u64, from: [f32; 3], to: [f32; 3]) -> (bool, f32) {
            let mut pitch = 0.;
            let ok = crate::units::uc_host_fwd::ballistic(unit, from, to, &mut pitch).unwrap_or(0) != 0;
            (ok, pitch)
        }
        fn launch_speed(&mut self, unit: u64) -> f32 {
            crate::world::game_hooks::with_world(|w| crate::units::player_upgrades::launch_speed_in(w, unit))
                .unwrap_or_default()
        }
        fn launcher(&mut self, unit: u64) -> (u64, f32) {
            rec::with_read(|t| {
                let class = rec::unit_view(t, unit)?.launcher_class_handle();
                let launcher = rec::class_view(t, class)?;
                Some((launcher.unit_type(), launcher.unit_class().fields.mLaunchPitch))
            })
            .unwrap_or_default()
        }
        fn trail(&mut self, class: u64) -> u64 {
            rec::with_class(class, |c| c.links().mTrailEffect.raw() as u64).unwrap_or_default()
        }
        fn ripple(&mut self, class: u64) -> u64 {
            rec::with_class(class, |c| c.links().mRippleEffect.raw() as u64).unwrap_or_default()
        }
        fn detailed(&mut self, effect: u64) -> bool {
            crate::units::uc_view::effect_detailed(effect)
        }
        fn is_complex(&mut self, target: u64) -> bool {
            rec::with_read(|t| rec::unit_view(t, target).is_some_and(|v| v.is_complex()))
        }
        fn flight(&mut self, unit: u64) -> (i32, f32) {
            rec::with_unit(unit, |u| (u.complex.mFlightTime, u.complex.mProjectileStart.z)).unwrap_or_default()
        }
        fn update(&mut self, class: u64, unit: u64) {
            crate::combat::shots::shot_step_of(
                self.scratch.capture,
                crate::combat::shots::EE_COMBAT_SHOT_PROJECTILE,
                true,
                crate::combat::cg_query::EE_COMBAT_SO_PROJECTILE_UPDATE,
                class,
                unit,
            );
        }
        fn find_drop(&mut self, unit: u64) -> (u64, [f32; 3]) {
            let mut at = [0.; 3];
            let target = crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, 0, &mut at);
            (target, at)
        }
        fn first_cargo(&mut self, unit: u64) -> u64 {
            rec::with_read(|t| rec::unit_view(t, unit).map_or(0, |u| u.cargo_handle(0)))
        }
        fn unload(&mut self, unit: u64, cargo: u64) {
            crate::units::cu_cargo::unload_cargo_now(&mut crate::units::cu_body::game::Game::default(), unit, cargo);
        }
        fn launch_cargo(&mut self, class: u64, unit: u64, target: u64, at: [f32; 3], cargo: u64) {
            launch_shot(&mut Game::default(), class, unit, target, at, cargo);
        }
        fn tile(&mut self, unit: u64) -> u64 {
            rec::unit_tile_handle(unit)
        }
        fn previous(&mut self, unit: u64) -> u64 {
            rec::with_read(|t| rec::unit_view(t, unit).map_or(0, |u| u.previous_part_handle()))
        }
        fn next(&mut self, unit: u64) -> u64 {
            rec::with_read(|t| rec::unit_view(t, unit).map_or(0, |u| u.next_part_handle()))
        }
        fn footprint(&mut self, unit: u64) -> ([i32; 2], i32) {
            rec::with_unit_and_class(unit, |_, u, c| {
                ([u.rts.mTileX, u.rts.mTileY], c.map_or(0, |c| c.fields.mTileSize as i32))
            })
            .unwrap_or_default()
        }
    }
}

#[cfg(test)]
#[path = "ucs_shots_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ucs_fixture.rs"]
pub(crate) mod fixture;
