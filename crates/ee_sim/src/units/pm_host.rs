//! The physics models' host over simulation records and effect outputs.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use super::cu_transition::{Pause, UnitTransition};
use super::pm::{Blocked, BlockerCall, BlockerChange, BlockerPhase, Contact, ContactResult, ContactStage};
use crate::units::unit_queries::UnitQueries;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation, GeVector};

use crate::app::capture_record;

use crate::units::eu_hit::game::run_take_hit;
use crate::units::pm::{
    AircraftContact, CarrierDeck, CollisionCandidate, EeUnitsPmClass, EeUnitsPmStats, EeUnitsPmTile, EeUnitsPmUnit,
    MotionGoal, PmHost, PushInputs, StepTile, SurfaceHit,
};
use crate::units::pm_flight::{self, FlightHost};
use crate::units::rec::{self, UnitRef};
use crate::units::uc_body::UnitEdit;
use crate::world::effects::{EffectPlace, EffectRequest};
use crate::world::game_hooks::GameWorld;
use crate::world::view::UnitView;

fn with_unit_and_class<R>(
    owner: &dyn GameWorld,
    unit: UnitRef,
    f: impl FnOnce(&crate::World, &crate::world::Unit, Option<&crate::world::UnitClass>) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    rec::with_unit_and_class_in(owner, unit, f, sim_world)
}

fn with_unit_class<R>(
    owner: &dyn GameWorld,
    unit: UnitRef,
    f: impl FnOnce(&crate::world::Unit, &crate::world::UnitClass) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    rec::with_unit_and_class_in(owner, unit, |_, u, class| class.map(|c| f(u, c)), sim_world)?
}

const GRAPHIC_EFFECT_LAND_RIPPLE: u32 = 13;

fn class_effect(step: &super::step::UnitStep<'_>, slot: usize) -> u64 {
    step.key
        .and_then(|id| step.world.units().get(id))
        .and_then(|unit| unit.unit.mUnitClass)
        .and_then(|id| step.world.class(id))
        .map_or(0, |class| class.effect_handle(slot))
}

pub(super) enum SurfaceImpact {
    Aircraft(AircraftContact),
    Decal(Ge3DPoint),
    Ground(Ge3DPoint),
    Arrival { distance: f32, ripple: Option<Ge3DPoint> },
}

impl SurfaceImpact {
    pub(super) fn apply(self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) {
        let mut pending = Some(self);
        while let Some(impact) = pending {
            pending = owner.update_in(sim_world, |world| impact.advance(world, unit));
        }
    }

    /// An effect may move or destroy the aircraft. Subsequent impact
    /// checks always resolve its tile and class after delivery.
    fn advance(self, world: &mut crate::World, unit: u64) -> Option<Self> {
        let step = super::step::UnitStep::for_tick(world, unit);
        let at = match self {
            Self::Ground(at) => {
                super::cu_more::place_on_ground(step.world, unit, [at.x, at.y, at.z]);
                return None;
            }
            Self::Arrival { distance, ripple } => {
                let arrived =
                    super::ucn_noted::has_arrived_in(step.world, crate::ids::UnitHandle::from_u64(unit), distance);
                if let Some(unit) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    unit.complex.mHasArrived = arrived;
                }
                if let Some(at) = ripple {
                    let graphic_effect = step.world.shared.graphic_effects.get(GRAPHIC_EFFECT_LAND_RIPPLE) as u64;
                    step.world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } });
                }
                return None;
            }
            Self::Decal(at) => at,
            Self::Aircraft(mut contact) => {
                let tile = rec::TileSource::Handle(contact.tile)
                    .in_world(step.world)
                    .map(|t| EeUnitsPmTile { height: t.height(), terrain_type: t.terrain_type() })
                    .unwrap_or_default();
                match contact.resolve(tile) {
                    SurfaceHit::Clear => return None,
                    SurfaceHit::Splash => {
                        let graphic_effect = class_effect(&step, CLASS_EFFECT_SPLASH);
                        let at = Ge3DPoint { z: 0., ..contact.at };
                        step.world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } });
                        // The effect can change the terrain under the aircraft.
                        contact.splash = false;
                        return Some(Self::Aircraft(contact));
                    }
                    SurfaceHit::Stop { death, decal } => {
                        if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                            super::pm::apply_velocity(&mut u.complex, 0.);
                        }
                        if death {
                            let graphic_effect = class_effect(&step, CLASS_EFFECT_DEATH);
                            step.world.emit_effect(super::host_fwd::unit_request(unit, graphic_effect, false));
                            // Resolve the class anew after the death effect.
                            return decal.then_some(Self::Decal(contact.at));
                        }
                        if !decal {
                            return None;
                        }
                        contact.at
                    }
                }
            }
        };
        let graphic_effect = class_effect(&step, CLASS_EFFECT_SHELL_HOLE);
        if graphic_effect != 0 {
            step.world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::ImpactDecal { at } });
        }
        None
    }
}

/// Missing swim support differs from an available animation on dry ground.
pub(super) fn swim_state(w: &crate::World, u: &crate::world::Unit) -> Option<bool> {
    let c = w.class(u.unit.mUnitClass?)?;
    let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    if !crate::units::cls_answers::can_move_on_terrain(&c.fields, stats.map(|s| &s.fields), 1) {
        return None;
    }
    let model = crate::units::host_fwd::UnitModel::linked(w, Some(u));
    if model.graphics.fields(model.handle)?.mFrameCounts[2] <= 1 {
        return None;
    }
    const TERRAIN_DEEP_WATER: i64 = 1;
    let deep = u
        .rts
        .mTile
        .and_then(|pos| w.map()?.tile_at_pos(pos))
        .is_some_and(|t| i64::from(t.terrain_type()) == TERRAIN_DEEP_WATER);
    if !deep {
        return Some(false);
    }
    let m = &u.physical_model.location.m;
    let z = rec::MapSource::Order.select(w).expect("terrain map").terrain.mesh_z(m[0][3], m[1][3]);
    Some(c.fields.mCruiseAltitude > z)
}

pub(crate) fn is_swimming_in(w: &crate::World, obj: impl Into<UnitRef>) -> bool {
    obj.into().get_in(w.units()).and_then(|u| swim_state(w, u)).unwrap_or(false)
}

/// The class's effects (`GetEffects()` indexes): the death, splash and shell hole effects
const CLASS_EFFECT_DEATH: usize = 1;
const CLASS_EFFECT_SPLASH: usize = 8;
const CLASS_EFFECT_SHELL_HOLE: usize = 26;

/// `f` over the view of the live unit `obj` (the physics model's caller holds the world).
fn with_unit<R: Default>(
    owner: &dyn GameWorld,
    obj: UnitRef,
    f: impl FnOnce(&UnitView<'_>) -> R,
    sim_world: &crate::World,
) -> R {
    UnitQueries { unit: obj, class: None }
        .inspect_target_for(owner, |target| target.view().as_ref().map(f), sim_world)
        .unwrap_or_default()
}

/// The unit's `mUnitClass` (0: none).
fn class_of(owner: &dyn GameWorld, obj: u64, sim_world: &crate::World) -> Option<crate::ids::UnitClassHandle> {
    with_unit_class(owner, obj.into(), |_, class| class.as_handle(), sim_world)
}

/// The game's host: the C++ functions.
pub struct Game<'a> {
    /// The unit being stepped. Callbacks name it, or another unit, by handle.
    pub(super) unit: UnitRef,
    pub(super) ending: Option<super::pm::MovementEnd>,
    pub(super) aircraft: Option<super::pm::AircraftStart>,
    pub(super) owner: &'a dyn GameWorld,
    pub(super) recording: Option<&'a std::sync::Arc<crate::app::capture::Recording>>,
}

impl UnitTransition for BlockerChange {
    type Output = Option<i32>;
    type Call = BlockerCall;
    fn advance(
        &mut self,
        world: &mut crate::World,
    ) -> std::ops::ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        self.advance(world)
    }
    fn deliver(
        &mut self,
        owner: &dyn GameWorld,
        call: BlockerCall,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        if matches!(call, BlockerCall::ClearGoals) {
            super::cu_misc::clear_goal_queue(
                &mut super::cu_body::game::Game::for_owner(owner),
                self.unit,
                0,
                sim_world,
            );
        }
        None
    }
}

impl Game<'_> {
    /// The stepped unit's own id when `obj` names it.
    fn row(&self, obj: u64) -> UnitRef {
        if obj == self.unit.handle {
            self.unit
        } else {
            obj.into()
        }
    }
}

impl PmHost for Game<'_> {
    fn noting(&mut self) -> bool {
        self.recording.is_some()
    }
    fn note(&mut self, kind: u32, id: u32, words: &[u32], sim_world: &crate::World) {
        if self.recording.is_some() {
            sim_world.unit_notes().state(kind, id, words);
        }
    }
    fn view(&mut self, obj: u64) -> EeUnitsPmUnit {
        EeUnitsPmUnit { obj }
    }
    fn with_cx(
        &mut self,
        obj: u64,
        f: &mut dyn FnMut(&crate::units::unit_fields::EeUnitsComplexUnitFields),
        sim_world: &crate::World,
    ) {
        read_unit(self.owner, self.row(obj), |u| f(&u.complex), sim_world);
    }
    fn with_cx_mut(
        &mut self,
        obj: u64,
        f: &mut dyn FnMut(&mut crate::units::unit_fields::EeUnitsComplexUnitFields),
        sim_world: &mut crate::World,
    ) {
        if obj == 0 {
            return;
        }
        // The movement algorithm can edit either participant after a
        // collision or a capture callback. Resolve it only at this write.
        self.owner.update_in(sim_world, |world| {
            let id = self.row(obj).id_in(world.units());
            if let Some(unit) = id.and_then(|id| world.units_mut().get_mut(id)) {
                f(&mut unit.complex);
            }
        });
    }
    fn rts_summary(&mut self, obj: u64, sim_world: &crate::World) -> (u32, i32, i32) {
        read_unit(
            self.owner,
            self.row(obj),
            |u| (u.rts.mUnitID as u32, u.rts.mTileX as i32, u.rts.mTileY as i32),
            sim_world,
        )
        .unwrap_or((0, 0, 0))
    }
    fn class(&mut self, obj: u64, sim_world: &crate::World) -> EeUnitsPmClass {
        with_unit_class(
            self.owner,
            self.row(obj),
            |_, class| {
                let f = &class.fields;
                let b = |v: bool| u8::from(v);
                EeUnitsPmClass {
                    category: f.mCategory,
                    unit_type: f.mUnitType,
                    tile_size: f.mTileSize as i32,
                    pitches_with_terrain: b(f.mPitchesWithTerrain),
                    rolls_with_terrain: b(f.mRollsWithTerrain),
                    fires_broadside: b(f.mFiresBroadside),
                    is_melee: b(f.mIsMelee),
                    has_splash_effect: b(class.effect_handle(CLASS_EFFECT_SPLASH) != 0),
                    has_death_effect: b(class.effect_handle(CLASS_EFFECT_DEATH) != 0),
                    has_shell_hole_effect: b(class.effect_handle(CLASS_EFFECT_SHELL_HOLE) != 0),
                    cruise_altitude: f.mCruiseAltitude,
                    slope_penalty: f.mSlopeSpeedPenalty,
                    bob_pitch: f.mBobPitch,
                    bob_height: f.mBobHeight,
                    scale: f.mScale,
                    max_velocity: f.mMaxVelocity,
                    max_roll: f.mMaxRoll,
                    inner_collision_sphere: f.mInnerCollisionSphere,
                    facing_offset: f.mFacingOffset,
                    angular_acceleration: f.mAngularAcceleration,
                    max_angular_velocity: f.mMaxAngularVelocity,
                }
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    fn stats(&mut self, obj: u64, sim_world: &crate::World) -> EeUnitsPmStats {
        with_unit(
            self.owner,
            self.row(obj),
            |u| {
                let Some(stats) = u.stats() else { return EeUnitsPmStats::default() };
                let f = &stats.upgrade().fields;
                EeUnitsPmStats {
                    max_velocity: f.mMaxVelocity,
                    acceleration: f.mAcceleration,
                    angular_acceleration: f.mAngularAcceleration,
                    max_angular_velocity: f.mMaxAngularVelocity,
                    scale: f.mScale,
                }
            },
            sim_world,
        )
    }
    fn location(&mut self, obj: u64, sim_world: &crate::World) -> GeTransformation {
        read_unit(self.owner, self.row(obj), |u| u.physical_model.location, sim_world).unwrap_or_default()
    }
    fn set_transformation(&mut self, obj: u64, t: &GeTransformation, sim_world: &mut crate::World) {
        let unit = self.row(obj);
        crate::units::cu_world::move_to_location(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            t.m[0][3],
            t.m[1][3],
            true,
            sim_world,
        );
        UnitEdit::Transform(t.m).apply_in(sim_world, unit);
    }
    fn refresh_transformation(&mut self, obj: u64, sim_world: &mut crate::World) {
        // `SetTransformation(mPhysicalModel.GetLocation(), true)`: the member itself (the body reads it after moving)
        let t = PmHost::location(self, obj, sim_world);
        self.set_transformation(obj, &t, sim_world)
    }
    fn set_location(&mut self, obj: u64, t: &GeTransformation, sim_world: &mut crate::World) {
        // `mPhysicalModel.SetLocation(transformation)`
        UnitEdit::Transform(t.m).apply_in(sim_world, self.row(obj));
    }
    fn set_location_point(&mut self, obj: u64, p: Ge3DPoint, sim_world: &mut crate::World) {
        // `SetLocation(GE3DPoint(x, y, z), true)`
        crate::units::u12a_small::set_location(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            obj,
            [p.x, p.y, p.z],
            true,
            sim_world,
        );
    }
    fn push_to(&mut self, obj: u64, push: super::pm::PushMove, sim_world: &mut crate::World) -> super::pm::PushResult {
        super::u12a_small::push_to(&mut super::cu_body::game::Game::for_owner(self.owner), obj, push, sim_world)
    }
    fn update_tile(&mut self, obj: u64, t: &GeTransformation, sim_world: &mut crate::World) {
        crate::units::uu_body::game::update_tile(self.owner, crate::ids::UnitHandle::from_u64(obj), &t.m, sim_world);
    }
    fn aircraft_start(&mut self, _: u64, _: bool, _sim_world: &mut crate::World) -> super::pm::AircraftStart {
        self.aircraft.take().expect("prepared aircraft motion")
    }
    fn motion(&mut self, obj: u64, sim_world: &crate::World) -> crate::units::pm::MotionSample {
        with_unit_and_class(self.owner, self.row(obj), crate::units::pm::MotionSample::read, sim_world)
            .unwrap_or_default()
    }
    fn steady_turn_inputs(&mut self, obj: u64, sim_world: &crate::World) -> crate::units::pm::SteadyTurnInputs {
        with_unit(
            self.owner,
            self.row(obj),
            |u| {
                let (accel, max) = u.stats().map_or((0., 0.), |s| {
                    let f = &s.upgrade().fields;
                    (f.mAngularAcceleration, f.mMaxAngularVelocity)
                });
                let cx = u.complex_fields();
                crate::units::pm::SteadyTurnInputs {
                    accel,
                    max,
                    rate: cx.mAngularVelocity.yaw,
                    order: cx.mCurrentPhysicsOrder,
                    command: u.command_type(),
                    location: GeTransformation { m: u.transform() },
                }
            },
            sim_world,
        )
    }
    fn turn_input(
        &mut self,
        obj: u64,
        source: super::pm::TurnSource,
        sim_world: &crate::World,
    ) -> super::pm::TurnSample {
        let facing = source.facing();
        with_unit_and_class(
            self.owner,
            self.row(obj),
            |world, unit, class| {
                let has_parts = source == super::pm::TurnSource::Braking && {
                    let model = super::uu_body::linked_graphic(world, unit, class);
                    world.graphics().turret_count(model.raw() as u64) > 0
                };
                super::pm::TurnSample {
                    input: pm_flight::turn_input_in(world, unit, class, facing),
                    location: unit.physical_model.location,
                    has_parts,
                }
            },
            sim_world,
        )
        .unwrap_or_else(|| super::pm::TurnSample {
            input: crate::units::physics::EeUnitsTurnIn { use_facing: u8::from(facing), ..Default::default() },
            ..Default::default()
        })
    }
    fn speed_input(
        &mut self,
        obj: u64,
        helicopter: bool,
        sim_world: &crate::World,
    ) -> crate::units::physics::EeUnitsSpeedIn {
        with_unit_and_class(
            self.owner,
            self.row(obj),
            |w, u, cls| pm_flight::speed_input_in(w, u, cls, helicopter),
            sim_world,
        )
        .unwrap_or_default()
    }
    fn waypoint_leg(&mut self, obj: u64, sim_world: &crate::World) -> Option<super::pm::RouteLeg> {
        read_unit(self.owner, self.row(obj), super::pm::RouteLeg::read, sim_world).flatten()
    }
    fn command_type(&mut self, obj: u64, sim_world: &crate::World) -> u32 {
        with_unit(self.owner, self.row(obj), |u| u.command_type(), sim_world)
    }
    fn fall_tile(&mut self, fall: super::pm::AircraftFall, at: &mut Ge3DPoint, sim_world: &crate::World) -> u64 {
        rec::MapSource::Active(0)
            .read(
                self.owner,
                |w, map| {
                    fall.resolve(
                        at,
                        |x, y| map.tile(i64::from(x), i64::from(y)).map_or(0, crate::world::Tile::as_handle),
                        |unit| rec::TileSource::Unit(unit).in_world(w).map_or(0, crate::world::Tile::as_handle),
                    )
                },
                sim_world,
            )
            .unwrap_or_else(|| fall.resolve(at, |_, _| 0, |_| 0))
    }
    fn sample_goal(&mut self, unit: u64, aim: super::pm::MotionAim, sim_world: &mut crate::World) -> MotionGoal {
        let (mut goal, call) = UnitQueries { unit: self.row(unit), class: None }.inspect_target_for(
            self.owner,
            |target| MotionGoal::read(target, aim),
            sim_world,
        );
        // The handler can replace the goal or release its unit.
        if let Some(call) = call {
            let [x, y, z] = call.location_for_owner(self.owner, sim_world);
            goal.location = Ge3DPoint::new(x, y, z);
        }
        goal
    }
    fn collision_candidate(&mut self, unit: u64, sim_world: &crate::World) -> Option<CollisionCandidate> {
        with_unit_and_class(self.owner, self.row(unit), CollisionCandidate::read, sim_world).flatten()
    }
    fn place_on_ground(&mut self, obj: u64, p: Ge3DPoint, sim_world: &mut crate::World) {
        SurfaceImpact::Ground(p).apply(self.owner, obj, sim_world);
    }
    fn movement_end(&mut self, _: u64, end: super::pm::MovementEnd, _sim_world: &mut crate::World) {
        debug_assert!(self.ending.is_none());
        self.ending = Some(end);
    }
    fn set_animation(&mut self, obj: u64, a: i32, b: i32, paused: bool, sim_world: &mut crate::World) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(obj),
            a as i64,
            b as i64,
            paused,
            sim_world,
        );
    }
    fn blocked(&mut self, obj: u64, reason: Blocked, sim_world: &mut crate::World) {
        let change = BlockerChange { unit: obj, reason, phase: BlockerPhase::Begin };
        if let Some(action) = change.run(self.owner, sim_world) {
            super::cu_body::start_action(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                crate::ids::UnitHandle::from_u64(obj),
                i64::from(action),
                sim_world,
            );
            let class = class_of(self.owner, obj, sim_world);
            super::uck_kinds::game::action_changed_in(
                self.owner,
                class,
                crate::ids::UnitHandle::from_u64(obj),
                sim_world,
            );
        }
    }
    fn can_stand_on(&mut self, obj: u64, x: i32, y: i32, sim_world: &crate::World) -> bool {
        crate::units::uu_ffi::can_stand_on_in(self.owner, [x, y], crate::ids::UnitHandle::from_u64(obj), sim_world)
    }
    fn resolve_contact(&mut self, pair: Contact, stage: ContactStage, sim_world: &mut crate::World) -> ContactResult {
        use std::ops::ControlFlow::Continue;
        // Nothing leaves the world between reading the pair and pushing it.
        let units = [self.row(pair.u), pair.o.into()].map(|u| UnitRef { id: u.id_in(sim_world.units()), ..u });
        sim_world.prepare_update(|world| {
            let [mover, peer] = units;
            let inputs =
                |source| PushInputs::read(UnitQueries { unit: mover, class: None }.resolve(world), peer, source);
            let edit = pair.prepare(stage, inputs)?;
            Continue(move |world: &mut crate::World| {
                pair.apply(&mut super::pm::ContactUnits { world, pair: units }, edit)
            })
        })
    }
    fn trample(&mut self, obj: u64, other: u64, sim_world: &mut crate::World) {
        // Snapshot both participants before TakeHit can reenter the simulation.
        let hit = UnitQueries { unit: self.row(obj), class: None }.inspect_target_for(
            self.owner,
            |source| {
                let attack = source.stats().map_or(0., |s| s.mAttack);
                let class = source.unit().and_then(|u| source.world.class(u.unit.mUnitClass?));
                let amount = crate::combat::damage::trample_in(
                    source.world,
                    crate::ids::UnitHandle::from_u64(obj),
                    crate::ids::UnitHandle::from_u64(other),
                    class,
                    attack,
                )?;
                let player = source.view().and_then(|u| u.player_in(source.world)).map_or(0, |p| p.id());
                Some((amount, player))
            },
            sim_world,
        );
        if let Some((amount, player)) = hit {
            run_take_hit(self.owner, (other, obj), i64::from(amount), player, 1, sim_world);
        }
    }
    fn idle_shuffle(&mut self, obj: u64, sim_world: &crate::World) -> bool {
        with_unit(
            self.owner,
            self.row(obj),
            |u| u.command_type() == crate::units::pm::ACTION_IDLE && u.complex_fields().mAnimation == 0xd,
            sim_world,
        )
    }
    fn contact_snapshot(&mut self, obj: u64, sim_world: &crate::World) -> (f32, Vec<u64>) {
        let Some(unit) = self.row(obj).get_in(sim_world.units()) else { return Default::default() };
        let contacts = PushInputs::after_near_misses(sim_world, unit, unit.contacts());
        (unit.complex.mCollisionRadius, contacts.to_vec())
    }
    fn next_contacts<'c>(&mut self, obj: u64, contacts: &'c [u64], sim_world: &crate::World) -> &'c [u64] {
        match self.row(obj).get_in(sim_world.units()) {
            Some(unit) if !contacts.is_empty() => PushInputs::after_near_misses(sim_world, unit, contacts),
            _ => contacts,
        }
    }
    fn occupants(&mut self, x: i32, y: i32, sim_world: &crate::World) -> Vec<u64> {
        rec::MapSource::Active(0)
            .read(
                self.owner,
                |_, map| {
                    map.tile(i64::from(x), i64::from(y))
                        .map(|t| t.units().iter().map(|unit| unit.raw_u64()).collect())
                        .unwrap_or_default()
                },
                sim_world,
            )
            .unwrap_or_default()
    }
    fn step_tile(&mut self, obj: u64, tile: [i32; 2], sim_world: &crate::World) -> StepTile {
        rec::MapSource::Active(0)
            .read(self.owner, |world, map| StepTile::read(world, map, obj, tile), sim_world)
            .unwrap_or_default()
    }
    fn passable_by(&mut self, unit: u64, obj: u64, sim_world: &crate::World) -> bool {
        // SAFETY: the live units
        super::unit_calls::game::is_passable_by(self.owner, unit, obj, sim_world)
    }
    fn unbuilt_land_building(&mut self, unit: u64, sim_world: &crate::World) -> bool {
        // `mUnitClass->IsLandBuilding() && !mComplexUnit->mIsBuilt`
        with_unit_and_class(
            self.owner,
            self.row(unit),
            |w, u, cls| {
                cls.is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize))
                    && !u
                        .unit
                        .mComplexUnit
                        .and_then(|id| w.units().get(id))
                        .is_some_and(|linked| linked.complex.mIsBuilt)
            },
            sim_world,
        )
        .unwrap_or(false)
    }
    fn ground_point(&mut self, p: Ge3DPoint, surface: super::pm::GroundSurface, sim_world: &crate::World) -> Ge3DPoint {
        rec::MapSource::Order
            .read(
                self.owner,
                |w, m| {
                    let mut ground = crate::terrain::ground::ground_point(&m.terrain, &p);
                    if let super::pm::GroundSurface::Land { unit, cruise_altitude } = surface {
                        if is_swimming_in(w, unit) {
                            ground.z = cruise_altitude;
                        }
                    }
                    ground
                },
                sim_world,
            )
            .expect("terrain map")
    }
    fn terrain_slopes(
        &mut self,
        t: &GeTransformation,
        pitch: bool,
        roll: bool,
        sim_world: &crate::World,
    ) -> (f32, f32) {
        crate::terrain::ground::sample_slopes(rec::MapSource::Order, self.owner, t, pitch, roll, sim_world)
    }
    fn clip_to_map(&mut self, mv: GeVector, io: &mut Ge3DPoint, sim_world: &crate::World) -> bool {
        rec::MapSource::Active(0)
            .read(
                self.owner,
                |w, map| {
                    super::pm::clip_to_map(
                        mv,
                        io,
                        |x, y| map.tile(i64::from(x), i64::from(y)).is_some(),
                        || {
                            let selected = rec::MapSource::Order.select(w).expect("terrain map");
                            let [front, back, left, right] = *selected.terrain.planes();
                            [left, right, front, back]
                        },
                    )
                },
                sim_world,
            )
            .unwrap_or_else(|| super::pm::undo_step(mv, io))
    }
    fn adjust_dive_depth(&mut self, obj: u64, io: &mut Ge3DPoint, sim_world: &crate::World) {
        let p = [io.x, io.y, io.z];
        io.z = crate::units::uu_world::Dive::Motion(crate::ids::UnitHandle::from_u64(obj))
            .sample(self.owner, p, sim_world)
            .1;
    }
    fn aircraft_contact(&mut self, obj: u64, contact: AircraftContact, sim_world: &mut crate::World) {
        SurfaceImpact::Aircraft(contact).apply(self.owner, obj, sim_world);
    }
    fn record_arrival(&mut self, obj: u64, distance: f32, ripple: Option<Ge3DPoint>, sim_world: &mut crate::World) {
        SurfaceImpact::Arrival { distance, ripple }.apply(self.owner, obj, sim_world);
    }
    fn carrier_deck(&mut self, carrier: u64, sim_world: &crate::World) -> Option<CarrierDeck> {
        // Read the linked animation and pose from one carrier generation.
        let (m, mut location, scale) = rec::with_world_unit_in(
            self.owner,
            carrier,
            |world, _, unit| {
                let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
                let scale = world.upgrade(stats).map_or(0.0, |s| s.fields.mScale);
                (crate::units::host_fwd::UnitModel::linked(world, Some(unit)), unit.physical_model.location, scale)
            },
            sim_world,
        )?;
        let mounts = m.graphics.weapons(m.handle, m.animation);
        if !mounts.list_present() {
            return None;
        }
        crate::geom::graphic::scale(&mut location, scale);
        let point =
            |index| mounts.chain(index, m.frame).map(|tag| location.apply_point(tag.offset())).unwrap_or_default();
        Some(CarrierDeck { deck: point(2), start: (!mounts.is_empty()).then(|| point(0)) })
    }
    fn route_dock_waypoint(&mut self, obj: u64, orientation: GeOrientation, sim_world: &mut crate::World) {
        super::cls_move_host::RoutePlan::OrientAndDock(orientation).apply(
            self.owner,
            crate::ids::UnitHandle::from_u64(obj),
            sim_world,
        );
    }
    fn air_route(&mut self, obj: u64, sim_world: &crate::World) -> crate::units::pm::AirRoute {
        UnitQueries { unit: self.row(obj), class: None }.inspect_target_for(
            self.owner,
            crate::units::pm::AirRoute::read,
            sim_world,
        )
    }
}

fn read_unit<R>(
    owner: &dyn GameWorld,
    obj: UnitRef,
    f: impl FnOnce(&crate::world::unit::Unit) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    rec::with_unit_in(owner, obj, f, sim_world)
}

/// The projectile's and the missile's reads and writes (pm_flight.rs).
impl FlightHost for Game<'_> {
    fn drop_target(&mut self, obj: u64, sim_world: &mut crate::World) -> [f32; 3] {
        let mut p = [0.0f32; 3];
        // `EECombatFindDropLocation(unit, NULL, p)`
        // SAFETY: the live unit; this side's point
        // SAFETY: live unit on the simulation thread
        crate::combat::cg_query::find_drop_location_for(
            self.owner,
            crate::ids::UnitHandle::from_u64(obj),
            None,
            &mut p,
            sim_world,
        );
        p
    }
    fn update_tile(&mut self, obj: u64, m: &[f32; 16], sim_world: &mut crate::World) {
        let matrix = std::array::from_fn(|r| std::array::from_fn(|c| m[4 * r + c]));
        crate::units::uu_body::game::update_tile(self.owner, crate::ids::UnitHandle::from_u64(obj), &matrix, sim_world);
    }
    fn capture(&mut self, tag: u32, input: &[u8], output: &[u8]) {
        let Some(owner) = self.recording else { return };
        let mut r = capture_record::Record::for_recording(tag, owner.clone());
        r.bytes(input);
        r.bytes(output);
        r.commit();
    }
}
