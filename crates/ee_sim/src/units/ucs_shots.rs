//! Unit creation, launch, flight effects, and target footprints.
//! The simulation reads the launcher upgrade before applying the launch edits.
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeColor, GeTransformation, GeVector};
use ee_base::math::um::{um_arccos, um_arctan2, um_cos};

pub(crate) struct CargoLaunch {
    class: Option<UnitClassHandle>,
    unit: u64,
    target: u64,
    at: [f32; 3],
    cargo: u64,
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct Footprint {
    pub origin: [i32; 2],
    pub size: i32,
    pub single_tile: u64,
}

/// Copy both the carrier parameters and the current placement from one
/// owner. A missing launcher leaves the placement intact.
struct LaunchSnapshot {
    transform: GeTransformation,
    launcher: crate::units::player_upgrades::Launcher,
}

impl LaunchSnapshot {
    fn read(world: &crate::World, unit: u64) -> Self {
        let transform =
            crate::units::rec::unit_in(world, unit).map_or(GeTransformation::IDENTITY, |u| u.physical_model.location);
        let launcher = UnitHandle::from_u64(unit)
            .and_then(|unit| crate::units::player_upgrades::launcher_in(world, unit))
            .unwrap_or_default();
        Self { transform, launcher }
    }
}

/// Read the dispatch class, then only the launch parameters for its kind.
/// Arc capture and movement are both deferred until the borrow ends.
enum Launch {
    Bomb(LaunchSnapshot),
    Missile(LaunchSnapshot),
    Projectile {
        transform: GeTransformation,
        arc: Option<(crate::combat::EeCombatBallisticIn, super::uu_line::CombatCapture)>,
    },
}

impl Launch {
    fn read(world: &crate::World, class: Option<UnitClassHandle>, unit: u64, to: [f32; 3]) -> Option<Self> {
        use super::kinds::*;
        let kinds = super::uck_dispatch::class_kinds(world, class);
        if kinds & EE_CLASS_KIND_BOMB != 0 {
            Some(Self::Bomb(LaunchSnapshot::read(world, unit)))
        } else if kinds & EE_CLASS_KIND_MISSILE != 0 {
            Some(Self::Missile(LaunchSnapshot::read(world, unit)))
        } else if kinds & EE_CLASS_KIND_PROJECTILE != 0 {
            let (transform, input) = projectile_input(world, unit, to);
            let arc = input.map(|i| (i, super::uu_line::CombatCapture::new(&world.shared.recording)));
            Some(Self::Projectile { transform, arc })
        } else {
            None
        }
    }

    fn begin(self, edit: impl FnMut(UnitEdit)) -> LaunchEvent {
        match self {
            Self::Missile(LaunchSnapshot { transform, launcher }) => {
                let mut rotation = GeTransformation::IDENTITY;
                rotation.set_orientation(RotationOrder::Ypr, 0., launcher.pitch, 0.);
                LaunchEvent::Missile(transform.compose(&rotation))
            }
            Self::Bomb(LaunchSnapshot { transform, launcher }) => {
                let (direction, yaw) = forward(&transform);
                let pitch = (um_arccos(-direction.z) - HALF_PI + launcher.pitch).clamp(-HALF_PI, 0.);
                LaunchStep::Flight { transform, yaw, pitch, speed: launcher.speed.unwrap_or_default(), reached: true }
                    .advance(edit)
            }
            Self::Projectile { transform, arc: Some((input, capture)) } => LaunchEvent::Arc(transform, input, capture),
            Self::Projectile { transform, arc: None } => {
                let (_, yaw) = forward(&transform);
                LaunchStep::Flight { transform, yaw, pitch: 0., speed: 0., reached: false }.advance(edit)
            }
        }
    }

    #[cfg(test)]
    fn apply<H: ShotHost + ?Sized>(self, h: &mut H, unit: u64, sim_world: &mut crate::World) -> bool {
        let mut event = self.begin(|edit| h.edit_unit(unit, edit, sim_world));
        loop {
            match event.deliver(h, unit, sim_world) {
                Ok(reached) => return reached,
                Err(step) => event = step.advance(|edit| h.edit_unit(unit, edit, sim_world)),
            }
        }
    }
}

enum LaunchStep {
    MissileTimers,
    Flight { transform: GeTransformation, yaw: f32, pitch: f32, speed: f32, reached: bool },
}

impl LaunchStep {
    fn advance(self, mut edit: impl FnMut(UnitEdit)) -> LaunchEvent {
        match self {
            Self::MissileTimers => {
                edit(UnitEdit::LaunchTimers);
                edit(UnitEdit::Velocity(0.));
                LaunchEvent::Done
            }
            Self::Flight { mut transform, yaw, pitch, speed, reached } => {
                let velocity = um_cos(pitch) * speed;
                edit(UnitEdit::FlightTime(0));
                edit(UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw, pitch, roll: 0. }));
                edit(UnitEdit::ProjectileStart(position(&transform)));
                edit(UnitEdit::Velocity(velocity));
                transform.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.);
                LaunchEvent::Move(transform, reached)
            }
        }
    }
}

enum LaunchEvent {
    Arc(GeTransformation, crate::combat::EeCombatBallisticIn, super::uu_line::CombatCapture),
    Missile(GeTransformation),
    Move(GeTransformation, bool),
    Done,
}

impl LaunchEvent {
    fn deliver(
        self,
        h: &mut (impl ShotHost + ?Sized),
        unit: u64,
        sim_world: &mut crate::World,
    ) -> Result<bool, LaunchStep> {
        match self {
            Self::Arc(transform, input, capture) => {
                let (reached, pitch) = h.resolve_arc(input, capture);
                let (_, yaw) = forward(&transform);
                Err(LaunchStep::Flight { transform, yaw, pitch, speed: input.speed, reached })
            }
            Self::Missile(transform) => {
                h.update_unit_tile(UnitHandle::from_u64(unit), &transform.m, sim_world);
                Err(LaunchStep::MissileTimers)
            }
            Self::Move(transform, reached) => {
                h.update_unit_tile(UnitHandle::from_u64(unit), &transform.m, sim_world);
                Ok(reached)
            }
            Self::Done => Ok(true),
        }
    }
}

#[cfg(not(test))]
pub fn launch_projectile(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    location: [f32; 3],
    sim_world: &mut crate::World,
) -> bool {
    use super::eu_more::UnitRecords;
    let mut host = crate::units::uc_body::game::Game::for_owner(owner);
    // Bombs and unarmed projectiles need no callback before setting their
    // velocity. A missile instead moves before initializing the live timers.
    let mut resume: Option<LaunchStep> = None;
    loop {
        let event = host.records.records(
            |world| {
                let edit = |world: &mut crate::World, change: UnitEdit| {
                    change.apply_in(world, unit);
                };
                Some(match resume.take() {
                    None => Launch::read(world, class, unit, location)?.begin(|change| edit(world, change)),
                    Some(step) => step.advance(|change| edit(world, change)),
                })
            },
            sim_world,
        );
        let Some(event) = event else { return false };
        match event.deliver(&mut host, unit, sim_world) {
            Ok(reached) => return reached,
            Err(next) => resume = Some(next),
        }
    }
}

/// Resolve the source and its firing arc while the projectile placement is still borrowed.
/// The ballistic capture is committed after releasing the world.
fn projectile_input(
    world: &crate::World,
    unit: u64,
    to: [f32; 3],
) -> (GeTransformation, Option<crate::combat::EeCombatBallisticIn>) {
    let Some(u) = crate::units::rec::unit_in(world, unit) else { return (GeTransformation::IDENTITY, None) };
    let transform = u.physical_model.location;
    let Some(launcher) = u.complex.mLauncherClass.and_then(|id| world.class(id)) else { return (transform, None) };
    let player = crate::units::rec::player_handle_in(world, u.rts.mPlayer);
    let stats = world
        .player_by_handle(player)
        .and_then(|p| p.objects.upgrades.get(launcher.fields.mUnitType as usize))
        .copied()
        .unwrap_or(0);
    let source = world.units().handle_of_opt(u.complex.mOwner);
    (
        transform,
        Some(crate::units::uu_fill::ballistic_input(
            world,
            UnitHandle::from_u64(source),
            stats,
            position(&transform),
            to,
        )),
    )
}

pub(crate) trait ShotHost: PlacementHost {
    #[cfg(not(test))]
    fn initialize_flight(&mut self, unit: u64, missile: bool, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn initialize_flight(&mut self, unit: u64, missile: bool, sim_world: &mut crate::World) -> bool {
        let [x, y, z] = self.physical_position(UnitHandle::from_u64(unit), sim_world);
        self.edit_unit(unit, UnitEdit::Contact(Ge3DPoint { x, y, z }), sim_world);
        self.edit_unit(unit, if missile { UnitEdit::Velocity(0.) } else { UnitEdit::FullSpeed }, sim_world);
        !missile || self.unit_type_id(UnitHandle::from_u64(unit), sim_world) != UNIT_TYPE_CP_ICBM
    }

    fn resolve_arc(
        &mut self,
        input: crate::combat::EeCombatBallisticIn,
        capture: super::uu_line::CombatCapture,
    ) -> (bool, f32);
    #[cfg(test)]
    fn find_drop(&mut self, unit: u64) -> (u64, [f32; 3]);
    fn unload_first(&mut self, unit: u64, sim_world: &mut crate::World) -> u64;
    fn launch_cargo(&mut self, launch: CargoLaunch, sim_world: &mut crate::World);
    #[cfg(test)]
    fn tile(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn footprint(&mut self, unit: u64) -> Footprint;
}

const ACTION_ADVANCE: u32 = 10003;
const UNIT_TYPE_CP_ICBM: u32 = ee_data::known::unit::CP_ICBM as u32;
const UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT: u32 = ee_data::known::unit::BOMB_FOR_SAS_EXPLOSIVE_EXPERT as u32;
const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
/// the flight animation
const ANIMATION_FLIGHT: u32 = 0xd;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

fn position(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

/// Action startup may change the model and the live class. Sample both
/// after it returns, before flight animation can re-enter the simulation.
fn initialize_flight_in(world: &mut crate::World, unit: u64, missile: bool) -> bool {
    let Some(row) = world.units().get_by_handle(unit) else { return true };
    let [x, y, z] = position(&row.physical_model.location);
    UnitEdit::Contact(Ge3DPoint { x, y, z }).apply_in(world, unit);
    let speed = if missile { UnitEdit::Velocity(0.) } else { UnitEdit::FullSpeed };
    speed.apply_in(world, unit);
    !missile
        || !super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, class)| class)
            .is_some_and(|class| class.fields.mUnitType == UNIT_TYPE_CP_ICBM)
}

/// The flight's start: the flight animation, advancing
fn advance<H: UcHost + ?Sized>(s: &mut UnitContext<'_, H>, sim_world: &mut crate::World) {
    s.h.play_animation(s.unit, ANIMATION_FLIGHT, sim_world);
    s.h.start_unit_action(s.unit, ACTION_ADVANCE, sim_world);
    s.h.class_action_changed(s.class, s.unit, sim_world);
}

/// `ProjectileUnitCreated(unit)`: its start point recorded, full speed, advancing.
pub(crate) fn projectile_created<H: ShotHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    let mut s = UnitContext { h, class, unit: UnitHandle::from_u64(unit) };
    base_unit_created(s.h, class, UnitHandle::from_u64(unit), sim_world);
    s.h.initialize_flight(unit, false, sim_world);
    advance(&mut s, sim_world);
}

/// `MissileUnitCreated(unit)`: its start point recorded, stopped; all but the ICBM advancing.
pub(crate) fn missile_created<H: ShotHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    let mut s = UnitContext { h, class, unit: UnitHandle::from_u64(unit) };
    base_unit_created(s.h, class, UnitHandle::from_u64(unit), sim_world);
    if !s.h.initialize_flight(unit, true, sim_world) {
        return;
    }
    advance(&mut s, sim_world);
}

/// The unit's forward direction (its transformation's y axis) and the yaw it gives
fn forward(t: &GeTransformation) -> (GeVector, f32) {
    let direction = t.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    (direction, um_arctan2(-direction.x, direction.y))
}

/// A dead projectile suppresses both effects. A stationary one can still
/// make ripples. Check detail only after releasing the class records.
pub(super) struct ProjectileEffects {
    trail: Option<super::uc_view::ClassEffect>,
}

impl ProjectileEffects {
    pub(super) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: &crate::world::UnitClass,
    ) -> Option<Self> {
        if unit.unit.mHitPoints <= 0 {
            return None;
        }
        let trail = class.links.mTrailEffect;
        let trail =
            (!trail.is_null() && unit.complex.mVelocity != 0.).then(|| super::uc_view::ClassEffect::new(world, trail));
        Some(Self { trail })
    }

    pub(super) fn emit(
        self,
        h: &mut (impl UnitActionHost + ?Sized),
        class: Option<UnitClassHandle>,
        unit: u64,
        sim_world: &mut crate::World,
    ) {
        if self.trail.is_some_and(|link| link.detailed()) {
            update_trail(h, class, UnitHandle::from_u64(unit), sim_world);
        }
        // A trail emission may have changed the unit or its ripple timer.
        if let Some(step) = h.ripple_step(class, unit.into(), true, sim_world) {
            step.advance(h, class, UnitHandle::from_u64(unit), sim_world);
        }
    }
}

/// The SAS bomb flashes the attacked unit before the projectile step.
/// Resolve the goal generation and the current unit class together.
pub(super) struct BombBlink {
    target: u64,
    tinted: bool,
}

impl BombBlink {
    pub(super) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: &crate::world::UnitClass,
    ) -> Option<Self> {
        if class.fields.mUnitType != UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT {
            return None;
        }
        let goal = world.goals().get(unit.complex.mGoalState?)?;
        if goal.kind != GOAL_ATTACK_UNIT {
            return None;
        }
        let crate::world::GoalKind::AttackUnit(attack) = &goal.state else {
            return None;
        };
        let target = UnitHandle::opt_u64(attack.target);
        let victim = world.units().get_by_handle(target)?;
        if victim.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        Some(Self { target, tinted: (unit.complex.mFlightTime as u32) % 1000 > 500 })
    }

    pub(super) fn apply(self, world: &mut crate::World) {
        UnitEdit::Tinted(self.tinted).apply_in(world, self.target);
        if self.tinted {
            UnitEdit::Color(GeColor { red: 0.9, green: 0., blue: 0.2 }).apply_in(world, self.target);
        }
    }
}

/// `LaunchStoredMissile(unit)`: a carrier's first cargo unit (a bomb) dropped at its target and set moving.
pub(crate) fn launch_stored<H: ShotHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    let s = UnitContext { h, class, unit: UnitHandle::from_u64(unit) };
    #[cfg(not(test))]
    let Some((target, location)) = crate::combat::cg_context::with_stored_query_for(
        s.h.action_owner(),
        UnitHandle::from_u64(unit),
        None,
        |query| crate::combat::leaves::DropPlan::stored_missile(query, UnitHandle::from_u64(unit), sim_world),
    ) else {
        return;
    };
    #[cfg(not(test))]
    let target = UnitHandle::opt_u64(target);
    #[cfg(test)]
    let (target, location) = {
        if s.h.passenger_count(UnitHandle::from_u64(unit), sim_world) == 0 {
            return;
        }
        s.h.find_drop(unit)
    };
    let cargo = s.h.unload_first(unit, sim_world);
    s.h.launch_cargo(CargoLaunch { class, unit, target, at: location, cargo }, sim_world);
    s.h.play_animation(UnitHandle::from_u64(cargo), ANIMATION_FLIGHT, sim_world);
    s.h.start_unit_action(UnitHandle::from_u64(cargo), ACTION_ADVANCE, sim_world);
    s.h.unit_action_changed(UnitHandle::from_u64(cargo), sim_world);
}

/// `EEIsOnTargetTiles(unit, target)`: whether the unit stands on one of the target's tiles (every part of a
/// multi-part target, its whole footprint).
#[cfg(test)]
pub(crate) fn on_target_tiles<H: ShotHost + ?Sized>(
    h: &mut H,
    unit: u64,
    target: u64,
    sim_world: &crate::World,
) -> bool {
    let s = UnitContext { h, class: None, unit: None };
    let mut part = s.h.complex_handle(UnitHandle::from_u64(target), sim_world);
    let tile = s.h.tile(unit);
    let mut result = false;
    if part.is_none() {
        return tile == s.h.tile(target);
    }
    loop {
        let previous = s.h.previous_part(part);
        if previous.is_none() {
            break;
        }
        part = previous;
    }
    while part.is_some() && !result {
        let Footprint { origin: [tx, ty], size, single_tile } = s.h.footprint(UnitHandle::opt_u64(part));
        if size == 1 {
            result = tile == single_tile;
        } else {
            let mut x = tx as u32;
            let end_x = x.wrapping_add(size as u32);
            while x < end_x && !result {
                let mut y = ty as u32;
                let end_y = y.wrapping_add(size as u32);
                while y < end_y && !result {
                    result = tile == s.h.tile_at([x as i32, y as i32]);
                    y = y.wrapping_add(1);
                }
                x = x.wrapping_add(1);
            }
        }
        part = s.h.next_part(part);
    }
    result
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::uc_body::game::SessionGame;
    impl ShotHost for SessionGame<'_> {
        fn initialize_flight(&mut self, unit: u64, missile: bool, sim_world: &mut crate::World) -> bool {
            use crate::units::eu_more::UnitRecords;
            self.records.records(|world| initialize_flight_in(world, unit, missile), sim_world)
        }
        fn resolve_arc(
            &mut self,
            input: crate::combat::EeCombatBallisticIn,
            capture: crate::units::uu_line::CombatCapture,
        ) -> (bool, f32) {
            let mut line = crate::units::uu_line::game::Game::for_owner(self.records.owner);
            crate::units::uu_fill::resolve_ballistic(&mut line, input, capture)
        }
        fn unload_first(&mut self, unit: u64, sim_world: &mut crate::World) -> u64 {
            UnitHandle::opt_u64(crate::units::cu_cargo::unload_stored(
                self.records.owner,
                UnitHandle::from_u64(unit),
                sim_world,
            ))
        }
        fn launch_cargo(&mut self, launch: CargoLaunch, sim_world: &mut crate::World) {
            let CargoLaunch { class, unit, target, at, cargo } = launch;
            launch_shot(
                self,
                class,
                UnitHandle::from_u64(unit),
                UnitHandle::from_u64(target),
                at,
                UnitHandle::from_u64(cargo),
                sim_world,
            );
        }
    }
}

#[cfg(test)]
#[path = "ucs_shots_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ucs_fixture.rs"]
pub(crate) mod fixture;
