//! Live class actions, tick order and the heal goal's work. A physics step,
//! effect, goal transition or shot may immediately change the unit.
#[cfg(not(test))]
use super::shot_view::Shot;
use crate::app::minimap::OFF_MAP;
use crate::combat::{heal, heal_step, EeCombatHealIn, EeCombatHealStepIn};
use crate::ids::UnitHandle;
use crate::unit_ids::{EEUnitActionID, EEUnitGoalKind};
use crate::world::graphic_effects::GraphicEffectId;
#[cfg(test)]
use tests::Shot;

const TYPE_PARACHUTE_BOMB: i32 = ee_data::known::unit::PARACHUTE_BOMB;
pub(super) const TYPE_FLAMING_ARROW: i32 = ee_data::known::unit::FLAMING_ARROW;
const TYPE_ICBM: i32 = ee_data::known::unit::CP_ICBM;
pub(super) const TYPE_BOMB_FOR_SAS: i32 = ee_data::known::unit::BOMB_FOR_SAS_EXPLOSIVE_EXPERT;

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
    pub command: Option<EEUnitActionID>,
    pub location: [f32; 3],
    pub goal: Option<EEUnitGoalKind>,
    pub unit_type: i32,
    pub health: i32,
    pub flight_time: i32,
    pub cloak: i32,
}
impl Flight {
    pub(super) fn untints_target(self) -> bool {
        self.unit_type == TYPE_BOMB_FOR_SAS && self.goal == Some(EEUnitGoalKind::kGoalAttackUnit)
    }

    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>) -> Self {
        crate::combat::store::unit_of_in(w, unit).map_or_else(Self::default, Self::from_record)
    }

    pub(super) fn from_unit(w: &crate::World, unit: &crate::world::Unit) -> Self {
        Self::from_record(super::store::unit_record(w, unit))
    }

    fn from_record(record: super::store::EeCombatStoredUnit) -> Self {
        Self {
            command: EEUnitActionID::from_id(record.command),
            location: record.location.map(f32::from_bits),
            goal: EEUnitGoalKind::from_id(record.goal_kind as u32),
            unit_type: record.unit_type.map_or(-1, |id| id as i32),
            health: record.hit_points,
            flight_time: record.flight_time,
            cloak: record.cloak_timer as i32,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Impact {
    pub tile_height: f32,
    pub splash: Option<GraphicEffectId>,
    pub death: Option<GraphicEffectId>,
    pub position: [f32; 3],
}

#[derive(Default, Clone, Copy)]
pub(super) struct AttackTarget {
    pub goal: Option<crate::ids::GoalId>,
    pub health: i32,
    pub tile: [f32; 3],
    pub container: Option<UnitHandle>,
}

/// Only the current command's inputs are sampled on entry. Callbacks may
/// replace the unit or goal, so later decisions always consult the live shot.
pub(super) struct ShotStart {
    pub flight: Flight,
    pub impact: Impact,
    pub target: AttackTarget,
}

#[derive(Clone, Copy)]
pub(super) enum ShotAnimation {
    Impact(Option<ImpactEffect>),
    Rotting,
}

impl ShotAnimation {
    pub(super) fn index(self) -> i32 {
        match self {
            Self::Impact(_) => 4,
            Self::Rotting => 5,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum ImpactEffect {
    Splash { graphic: GraphicEffectId, at: [f32; 3] },
    Death { graphic: GraphicEffectId, at: [f32; 3], project: bool },
}

/// Read the impact position before effects or animations run. A parachute
/// releases cargo at this original point even if it was projected onto land.
fn hit(shot: &mut Shot<'_>, flight: Flight, impact: Impact, sim_world: &mut crate::World) -> Flight {
    let z = flight.location[2];
    let on_water = z < 0.0 && impact.tile_height < 0.0 && flight.goal != Some(EEUnitGoalKind::kGoalAttackUnit);
    let effect = if let Some(graphic) = impact.splash.filter(|_| on_water) {
        let [x, y, _] = impact.position;
        Some(ImpactEffect::Splash { graphic, at: [x, y, 0.] })
    } else {
        let project = z < impact.tile_height;
        impact.death.map(|graphic| ImpactEffect::Death { graphic, at: impact.position, project })
    };
    shot.animate(ShotAnimation::Impact(effect), sim_world)
}

fn projectile_action(shot: &mut Shot<'_>, start: ShotStart, sim_world: &mut crate::World) -> ShotEnd {
    let initial = start.flight;
    match initial.command {
        Some(EEUnitActionID::kActionUnitRotting) => {
            shot.animate(ShotAnimation::Rotting, sim_world);
        }
        Some(EEUnitActionID::kActionHitTarget) => {
            let current = hit(shot, initial, start.impact, sim_world);
            if current.unit_type == TYPE_PARACHUTE_BOMB {
                let [x, y, _] = initial.location;
                shot.unload(x as i32, y as i32, sim_world);
                // CargoLoss reads the live tail after unloading and stops on an empty hold.
                shot.kill_cargo(sim_world);
            } else {
                shot.fire(sim_world);
            }
            shot.announce_hit(sim_world);
            let goal = shot.settle_projectile(sim_world);
            let action = if goal == Some(EEUnitGoalKind::kGoalAttackUnit) {
                EEUnitActionID::kActionDead
            } else {
                EEUnitActionID::kActionDying
            };
            shot.start_action(action, sim_world);
            shot.action_changed(sim_world);
            shot.create_remains(sim_world);
        }
        Some(EEUnitActionID::kActionSelectNewTarget) => {
            let target = start.target;
            if target.health < 1 {
                shot.attack_ground(target.tile, sim_world);
            } else {
                shot.retarget(target.goal, target.container, sim_world);
            }
        }
        _ => shot.base_action(sim_world),
    }
    ShotEnd::Action
}

fn missile_action(shot: &mut Shot<'_>, start: ShotStart, sim_world: &mut crate::World) -> ShotEnd {
    let initial = start.flight;
    match initial.command {
        Some(EEUnitActionID::kActionSwitchToAttackGround) => {
            shot.switch_to_ground(start.target.goal, sim_world);
            shot.start_action(EEUnitActionID::kActionAdvance, sim_world);
            shot.action_changed(sim_world);
        }
        Some(EEUnitActionID::kActionHitTarget) => {
            let mut current = hit(shot, initial, start.impact, sim_world);
            if current.health > 0 {
                shot.fire(sim_world);
                current = shot.flight(sim_world);
            }
            if current.goal == Some(EEUnitGoalKind::kGoalAttackUnit)
                || (current.unit_type == TYPE_ICBM && current.goal == Some(EEUnitGoalKind::kGoalAttackGround))
            {
                shot.start_action(EEUnitActionID::kActionDead, sim_world);
                shot.action_changed(sim_world);
                return ShotEnd::Retire;
            }
        }
        Some(EEUnitActionID::kActionSelectNewTarget) => {
            let target = start.target;
            if target.health < 1 {
                shot.start_action(EEUnitActionID::kActionDying, sim_world);
                shot.action_changed(sim_world);
            } else {
                shot.retarget(target.goal, target.container, sim_world);
            }
        }
        _ => shot.base_action(sim_world),
    }
    ShotEnd::Action
}

pub(super) enum ShotEnd {
    Action,
    Retire,
    Motion(FlightTimer),
}

fn advance(shot: &mut Shot<'_>, tile_x: i32, timer: FlightTimer, sim_world: &mut crate::World) -> ShotEnd {
    if tile_x != OFF_MAP {
        shot.step_physics(sim_world);
    }
    if matches!(timer, FlightTimer::Projectile) {
        shot.orbitals(sim_world);
    }
    shot.effects(sim_world);
    shot.refresh_sound(sim_world);
    ShotEnd::Motion(timer)
}

#[derive(Clone, Copy)]
pub(crate) enum FlightTimer {
    Missile,
    Torpedo,
    Projectile,
}

impl FlightTimer {
    pub(super) fn fade(self, command: Option<EEUnitActionID>, height: impl FnOnce() -> f32) -> Option<f32> {
        if matches!(self, Self::Projectile) && command == Some(EEUnitActionID::kActionFadingOutInSpace) {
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
    if i.command != EEUnitActionID::kActionHealUnit as u32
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

/// Shot actions sample only the selected command's inputs. Updates only
/// need the starting tile until physics and effects have run.
pub(crate) struct ShotAction {
    start: ShotStart,
    before: u32,
}

impl ShotAction {
    pub(crate) fn read(source: &crate::units::unit_queries::Target<'_>, capture: bool) -> Self {
        use super::shot_view::Shot;
        let w = source.world;
        let before = if capture { source.view().map_or(0, |u| u.command_type()) } else { 0 };
        let flight = source.unit().map_or_else(Flight::default, |u| Flight::from_unit(w, u));
        let impact = if flight.command == Some(EEUnitActionID::kActionHitTarget) {
            Shot::impact(source)
        } else {
            Impact::default()
        };
        let target = if flight.command == Some(EEUnitActionID::kActionSelectNewTarget) {
            Shot::target(source)
        } else if flight.command == Some(EEUnitActionID::kActionSwitchToAttackGround) {
            AttackTarget { goal: source.view().and_then(|u| u.goal_id()), ..Default::default() }
        } else {
            AttackTarget::default()
        };
        Self { start: ShotStart { flight, impact, target }, before }
    }
}

pub(crate) struct ShotTick {
    tile_x: i32,
    before: u32,
}

impl ShotTick {
    pub(crate) fn read(world: &crate::World, unit: &crate::world::Unit) -> Self {
        let before = if world.shared.recording.active() {
            crate::world::UnitView::from_world_handle(world, unit.key()).map_or(0, |u| u.command_type())
        } else {
            0
        };
        Self { tile_x: unit.rts.mTileX, before }
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::combat::cg_query::*;
    use crate::units::upd_entry::ActionEntry;
    use crate::world::game_hooks::GameWorld;

    pub(crate) enum Action {
        Missile,
        Projectile,
    }
    impl ShotAction {
        #[allow(clippy::too_many_arguments)]
        pub(crate) fn run(
            self,
            owner: &dyn GameWorld,
            scope: CaptureScope,
            class: Option<crate::ids::UnitClassHandle>,
            unit: Option<UnitHandle>,
            entry: &ActionEntry,
            kind: Action,
            sim_world: &mut crate::World,
        ) {
            let (capture, outer) = scope.shot(false);
            let mut shot = Shot { owner, unit, class, capture, action: Some(entry) };
            let (func, end) = match kind {
                Action::Missile => (ShotRecord::MissileAction, missile_action(&mut shot, self.start, sim_world)),
                Action::Projectile => {
                    (ShotRecord::ProjectileAction, projectile_action(&mut shot, self.start, sim_world))
                }
            };
            let recording = (outer && entry.capture).then(|| sim_world.shared.recording.clone());
            finish(&shot, end, recording.as_deref(), func, self.before, sim_world);
        }
    }

    impl ShotTick {
        pub(crate) fn run(
            self,
            owner: &dyn GameWorld,
            class: Option<crate::ids::UnitClassHandle>,
            unit: Option<UnitHandle>,
            recording: Option<&crate::app::capture::Recording>,
            timer: FlightTimer,
            sim_world: &mut crate::World,
        ) {
            let (capture, _) = CaptureScope::default().shot(true);
            let mut shot = Shot { owner, unit, class, capture, action: None };
            let end = advance(&mut shot, self.tile_x, timer, sim_world);
            let func = match timer {
                FlightTimer::Missile => ShotRecord::MissileUpdate,
                FlightTimer::Torpedo => ShotRecord::TorpedoUpdate,
                FlightTimer::Projectile => ShotRecord::ProjectileUpdate,
            };
            finish(&shot, end, recording, func, self.before, sim_world);
        }
    }

    fn finish(
        shot: &Shot<'_>,
        end: ShotEnd,
        recording: Option<&crate::app::capture::Recording>,
        func: ShotRecord,
        before: u32,
        sim_world: &mut crate::World,
    ) {
        use crate::combat::capture_units::game::ShotCapture;
        let sample = shot.finish(end, recording.is_some(), sim_world);
        if let Some(transform) = sample.water {
            shot.water_plane(transform, sim_world);
        }
        if let Some(recording) = recording {
            let capture = ShotCapture { func, unit: shot.unit, before };
            capture.commit(shot.owner, recording, sample.facts, sim_world);
        }
    }
}
#[cfg(test)]
#[path = "shots_tests.rs"]
mod tests;
