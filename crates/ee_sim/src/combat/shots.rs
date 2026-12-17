//! Live class actions, tick order and the heal goal's work. A physics step,
//! effect, goal transition or shot may immediately change the unit.
#[cfg(not(test))]
use super::shot_view::Shot;
use crate::combat::{heal, heal_step, EeCombatHealIn, EeCombatHealStepIn};
#[cfg(test)]
use tests::Shot;

// the original's constants (ee/EEUnitAction.h, ee/EEUnitGoal.h, ee/EEUnitClassIDs.h)
const A_SWITCH_TO_ATTACK_GROUND: u32 = 2033;
const A_DYING: i32 = 6000;
pub(super) const A_UNIT_ROTTING: u32 = 6002;
const A_DEAD: i32 = 6003;
const A_HIT_TARGET: u32 = 6007;
const A_FADING_OUT_IN_SPACE: u32 = 6009;
const A_ADVANCE: i32 = 10003;
const A_SELECT_NEW_TARGET: u32 = 14000;
const A_HEAL_UNIT: u32 = 16001;
pub(super) const GOAL_ATTACK_UNIT: i32 = 2;
const GOAL_ATTACK_GROUND: i32 = 3;
const TYPE_PARACHUTE_BOMB: i32 = 0xd5;
pub(super) const TYPE_FLAMING_ARROW: i32 = 0x2d5;
const TYPE_ICBM: i32 = 0x2ee;
pub(super) const TYPE_BOMB_FOR_SAS: i32 = 0x305;
const OFF_MAP: i32 = -10000;

/// The draw is made once, before looking up the power's current chance.
pub(super) struct IgnitionRoll(f32);

impl IgnitionRoll {
    pub(super) fn from_draw(value: f32) -> Self {
        Self(value * 100.)
    }

    pub(super) fn succeeds(self, chance: f32) -> bool {
        self.0 <= chance
    }
}

/// One consistent read of the shot's live unit state. Re-read after callbacks
/// that can change its order, target, contents, model or health.
#[derive(Clone, Copy, Default)]
pub(super) struct Flight {
    pub command: u32,
    pub location: [f32; 3],
    pub goal: i32,
    pub unit_type: i32,
    pub health: i32,
    pub tile_x: i32,
    pub flight_time: i32,
    pub cloak: i32,
}
impl Flight {
    pub(super) fn untints_target(self) -> bool {
        self.unit_type == TYPE_BOMB_FOR_SAS && self.goal == GOAL_ATTACK_UNIT
    }

    pub(super) fn read(w: &crate::World, unit: u64) -> Self {
        crate::combat::store::unit_of_in(w, unit).map_or_else(Self::default, Self::from_record)
    }

    pub(super) fn from_unit(w: &crate::World, unit: &crate::world::Unit) -> Self {
        Self::from_record(super::store::unit_record(w, unit))
    }

    fn from_record(record: super::store::EeCombatStoredUnit) -> Self {
        Self {
            command: record.command,
            location: record.location.map(f32::from_bits),
            goal: record.goal_kind,
            unit_type: record.unit_type.map_or(-1, |id| id as i32),
            health: record.hit_points,
            tile_x: record.tile_x,
            flight_time: record.flight_time,
            cloak: record.cloak_timer as i32,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Impact {
    pub tile_height: f32,
    pub splash: u64,
    pub death: u64,
    pub position: [f32; 3],
}

#[derive(Default, Clone, Copy)]
pub(super) struct AttackTarget {
    pub goal: u64,
    pub health: i32,
    pub tile: [f32; 3],
    pub container: u64,
}

/// Only the current command's inputs are sampled on entry. Callbacks may
/// replace the unit or goal, so later decisions always consult the live shot.
pub(super) struct ShotStart {
    pub flight: Flight,
    pub impact: Impact,
    pub target: AttackTarget,
}

pub(super) enum ImpactEffect {
    Splash { graphic: u64, at: [f32; 3] },
    Death { graphic: u64, at: [f32; 3], project: bool },
}

/// Read the impact position before effects or animations run. A parachute
/// releases cargo at this original point even if it was projected onto land.
fn hit(shot: &mut Shot<'_>, flight: Flight, impact: Impact) -> Flight {
    let z = flight.location[2];
    let effect = if z < 0.0 && impact.tile_height < 0.0 && flight.goal != GOAL_ATTACK_UNIT && impact.splash != 0 {
        let [x, y, _] = impact.position;
        Some(ImpactEffect::Splash { graphic: impact.splash, at: [x, y, 0.] })
    } else if impact.death != 0 {
        Some(ImpactEffect::Death { graphic: impact.death, at: impact.position, project: z < impact.tile_height })
    } else {
        None
    };
    shot.begin_impact(effect);
    shot.set_animation(4);
    shot.drop_path()
}

fn projectile_action(shot: &mut Shot<'_>, start: ShotStart) {
    let initial = start.flight;
    match initial.command {
        A_UNIT_ROTTING => {
            shot.set_animation(5);
            shot.begin_rotting();
        }
        A_HIT_TARGET => {
            let current = hit(shot, initial, start.impact);
            if current.unit_type == TYPE_PARACHUTE_BOMB {
                let [x, y, _] = initial.location;
                shot.unload(x as i32, y as i32);
                if shot.has_cargo() {
                    shot.kill_cargo();
                }
            } else {
                shot.fire();
            }
            let sight = shot.after_fire() > 0.;
            if sight {
                shot.sight_here(false);
            }
            shot.clear_health();
            if sight {
                shot.sight_here(true);
            }
            let (mut goal, roll) = shot.ignition();
            if let Some(roll) = roll {
                shot.try_fire(roll);
                goal = shot.flight().goal;
            }
            let action = if goal == GOAL_ATTACK_UNIT { A_DEAD } else { A_DYING };
            shot.start_action(action);
            shot.action_changed();
            if shot.leaves_remains() {
                shot.create_remains();
            }
        }
        A_SELECT_NEW_TARGET => {
            let target = start.target;
            if target.health < 1 {
                shot.attack_ground(target.tile, false);
            } else {
                shot.retarget(target.goal, target.container);
            }
        }
        _ => shot.base_action(),
    }
}

fn missile_action(shot: &mut Shot<'_>, start: ShotStart) {
    let initial = start.flight;
    match initial.command {
        A_SWITCH_TO_ATTACK_GROUND => {
            let (location, flag) = shot.goal_location(start.target.goal);
            shot.attack_ground(location, flag);
            shot.start_action(A_ADVANCE);
            shot.action_changed();
        }
        A_HIT_TARGET => {
            let mut current = hit(shot, initial, start.impact);
            if current.health > 0 {
                shot.fire();
                current = shot.flight();
            }
            if current.goal == GOAL_ATTACK_UNIT
                || (current.unit_type == TYPE_ICBM && current.goal == GOAL_ATTACK_GROUND)
            {
                shot.start_action(A_DEAD);
                shot.action_changed();
                shot.retire_missile();
            }
        }
        A_SELECT_NEW_TARGET => {
            let target = start.target;
            if target.health < 1 {
                shot.start_action(A_DYING);
                shot.action_changed();
            } else {
                shot.retarget(target.goal, target.container);
            }
        }
        _ => shot.base_action(),
    }
}

fn advance(shot: &mut Shot<'_>, initial: Flight, timer: FlightTimer) {
    if initial.tile_x != OFF_MAP {
        shot.step_physics();
    }
    if matches!(timer, FlightTimer::Projectile) {
        shot.orbitals();
    }
    shot.effects();
    shot.refresh_sound();
    if let Some(transform) = shot.finish_motion(timer) {
        shot.water_plane(transform);
    }
}

#[derive(Clone, Copy)]
pub(super) enum FlightTimer {
    Missile,
    Torpedo,
    Projectile,
}

impl FlightTimer {
    pub(super) fn fade(self, command: u32, height: impl FnOnce() -> f32) -> Option<f32> {
        if matches!(self, Self::Projectile) && command == A_FADING_OUT_IN_SPACE {
            let z = height();
            return (z < 0.).then_some(1.0 - z * -0.16666667);
        }
        None
    }
    /// Missiles count down both clocks, projectiles accumulate flight time.
    /// Preserve the signed comparison on the original unsigned cloak field.
    pub(super) fn changes(self, flight: Flight, elapsed: i32) -> (Option<i32>, Option<i32>) {
        match self {
            Self::Missile | Self::Torpedo => (
                (flight.flight_time != 0).then(|| flight.flight_time.wrapping_sub(elapsed).max(0)),
                (flight.cloak > 0).then(|| flight.cloak.wrapping_sub(elapsed).max(0)),
            ),
            Self::Projectile => (Some(flight.flight_time.wrapping_add(elapsed)), None),
        }
    }
}

fn missile_update(shot: &mut Shot<'_>, start: ShotStart) {
    advance(shot, start.flight, FlightTimer::Missile);
}
fn projectile_update(shot: &mut Shot<'_>, start: ShotStart) {
    advance(shot, start.flight, FlightTimer::Projectile);
}
fn torpedo_update(shot: &mut Shot<'_>, start: ShotStart) {
    advance(shot, start.flight, FlightTimer::Torpedo);
}
/// `EEUGHealUnit::Work`'s reads (plain; the target's fields 0 without one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatHealWorkIn {
    /// the healer's command's `mType` (0 without one)
    pub command: u32,
    pub has_target: i32,
    /// `gWorld.mInCinematic`
    pub cinematic: i32,
    pub target_hp: i32,
    /// the target's player is the healer's; at war with the healer's (`mEnemies[healer's player] != 0`)
    pub same_player: i32,
    pub target_enemy_of: i32,
    /// the goal's `mElapsedTime`, `gPhysics->mTickTimeMs`
    pub elapsed: u32,
    pub tick_ms: i32,
    /// the healer's `mStats->mHealingPoints`, the target's `mStats->mMaxHitPoints`
    pub healing: i32,
    pub max_hp: i32,
}

/// What the work does: the goal's new elapsed time (`work`), and the target's new hit points (`heal`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatHealWorkOut {
    pub work: i32,
    pub elapsed: u32,
    pub heal: i32,
    pub hit_points: i32,
}

/// `EEUGHealUnit::Work`: while healing a living target that is not an enemy (not in cinematics), the healing points
/// each full second, up to the target's maximum.
pub fn heal_work(i: &EeCombatHealWorkIn) -> EeCombatHealWorkOut {
    let mut out = EeCombatHealWorkOut::default();
    if i.command != A_HEAL_UNIT
        || i.has_target == 0
        || i.cinematic != 0
        || i.target_hp <= 0
        || (i.same_player == 0 && i.target_enemy_of != 0)
    {
        return out;
    }
    let step = heal_step(&EeCombatHealStepIn { elapsed: i.elapsed, tick_ms: i.tick_ms });
    out.work = 1;
    out.elapsed = step.elapsed;
    if step.due != 0 {
        out.heal = 1;
        out.hit_points =
            heal(&EeCombatHealIn { hit_points: i.target_hp, healing: i.healing, max_hit_points: i.max_hp }).hit_points;
    }
    out
}

/// Nested action changes stay in the caller's CBSO record. Updates have
/// independent records, even when an update triggers a change of action.
#[cfg(not(test))]
fn captured(
    owner: &dyn crate::world::game_hooks::GameWorld,
    scope: crate::combat::cg_query::CaptureScope,
    do_update: bool,
    func: u32,
    class: u64,
    unit: u64,
    run: impl FnOnce(&mut Shot<'_>, ShotStart),
) {
    let (capture, outer) = scope.shot(do_update);
    let mut shot = Shot { owner, unit, class, capture };
    let (start, before) = shot.source().inspect_target_for(owner, |source| {
        let w = source.world;
        let before = (outer && w.shared.recording.active())
            .then(|| (w.shared.recording.clone(), source.view().map_or(0, |u| u.command_type())));
        let flight = source.unit().map_or_else(Flight::default, |u| Flight::from_unit(w, u));
        let impact =
            if !do_update && flight.command == A_HIT_TARGET { shot.impact(&source) } else { Impact::default() };
        let target = if !do_update && flight.command == A_SELECT_NEW_TARGET {
            Shot::target(&source)
        } else if !do_update && flight.command == A_SWITCH_TO_ATTACK_GROUND {
            AttackTarget { goal: source.view().map_or(0, |u| u.goal_handle()), ..Default::default() }
        } else {
            AttackTarget::default()
        };
        (ShotStart { flight, impact, target }, before)
    });
    run(&mut shot, start);
    if let Some((recording, before)) = before {
        use crate::combat::capture_units::game::{capture_shot_for, ShotCapture};
        capture_shot_for(owner, &recording, ShotCapture { func, unit, before });
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::combat::cg_query::*;
    use crate::world::game_hooks::GameWorld;
    pub(crate) fn missile_action_for_owner(owner: &dyn GameWorld, scope: CaptureScope, class: u64, unit: u64) {
        captured(owner, scope, false, EE_COMBAT_SO_MISSILE_ACTION, class, unit, super::missile_action);
    }
    pub(crate) fn projectile_action_for_owner(owner: &dyn GameWorld, scope: CaptureScope, class: u64, unit: u64) {
        captured(owner, scope, false, EE_COMBAT_SO_PROJECTILE_ACTION, class, unit, super::projectile_action);
    }
    pub(crate) fn missile_update_for_owner(owner: &dyn GameWorld, scope: CaptureScope, class: u64, unit: u64) {
        captured(owner, scope, true, EE_COMBAT_SO_MISSILE_UPDATE, class, unit, super::missile_update);
    }
    pub(crate) fn torpedo_update_for_owner(owner: &dyn GameWorld, scope: CaptureScope, class: u64, unit: u64) {
        captured(owner, scope, true, EE_COMBAT_SO_TORPEDO_UPDATE, class, unit, super::torpedo_update);
    }
    pub(crate) fn projectile_update_for_owner(owner: &dyn GameWorld, scope: CaptureScope, class: u64, unit: u64) {
        captured(owner, scope, true, EE_COMBAT_SO_PROJECTILE_UPDATE, class, unit, super::projectile_update);
    }
}
#[cfg(test)]
#[path = "shots_tests.rs"]
mod tests;
