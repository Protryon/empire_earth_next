//! Tests of the physics models (pm.rs, pm_ground.rs, pm_air.rs) over a mock host: the dispatch by kind, the
//! steps' arithmetic against the C++ statements written out, the clip steps, the push, the bob, the collapse's draws.

// the units are boxed for stable record addresses; `c_long` casts; the C++'s constants and `* -1` as written
#![allow(clippy::vec_box, clippy::unnecessary_cast, clippy::neg_multiply, clippy::approx_constant)]

use crate::game_ids::TerrainType;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use std::collections::BTreeMap;

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPlane, Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{um_arctan2, um_cos};
use std::ops::ControlFlow::{Break, Continue};

use crate::ids::{TileHandle, UnitHandle};
use crate::units::physics::{self, EeUnitsSpeedIn};
use crate::units::pm::*;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::world::unit_fields::TurnOrder;

#[derive(Default)]
struct MockUnit {
    rts: EeUnitsRtsUnitFields,
    unit: EeUnitsUnitFields,
    cx: EeUnitsComplexUnitFields,
    location: GeTransformation,
    class: EeUnitsPmClass,
    air_traffic_type: i32,
    stats: EeUnitsPmStats,
    waypoints: Vec<Ge3DPoint>,
    command: EEUnitActionID,
    goal_kind: Option<EEUnitGoalKind>,
    goal_location: Ge3DPoint,
    attack: Option<UnitHandle>,
    blocking: Option<UnitHandle>,
    arrived_within: f32,
    contacts: Vec<UnitHandle>,
    player: u32,
    transformations: u32,
    home: Option<UnitHandle>,
    tags: Option<Vec<Ge3DPoint>>,
}

#[derive(Default)]
struct World {
    units: Vec<Box<MockUnit>>,
    /// tiles that exist (x, y) -> (terrain, units on it)
    tiles: BTreeMap<(i32, i32), (TerrainType, Vec<UnitHandle>)>,
    blocked: Vec<UnitHandle>,
    notes: Vec<(u32, u32, usize)>,
    trampled: Vec<(UnitHandle, UnitHandle)>,
    gate_walk: Option<(UnitHandle, Vec<UnitHandle>)>,
    routed: Vec<UnitHandle>,
    ripples: Vec<(bool, Ge3DPoint)>,
    tick: EeUnitsPmTick,
}

fn ident() -> GeTransformation {
    GeTransformation::IDENTITY
}

fn at(x: f32, y: f32, z: f32, yaw: f32) -> GeTransformation {
    let mut t = ident();
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
    t
}

impl World {
    fn new() -> World {
        World {
            tick: EeUnitsPmTick {
                tick_seconds: 0.025,
                ticks_per_second: 40.0,
                tick_time: 25.0,
                game_time: 1000,
                collision_period: 1,
                detection_flags: 15,
                trample_min: 0.5,
                height_epsilon: 0.01,
            },
            ..Default::default()
        }
    }

    fn add(&mut self, location: GeTransformation, radius: f32) -> UnitHandle {
        let mut u = Box::<MockUnit>::default();
        u.location = location;
        u.cx.collision_radius = radius;
        u.cx.is_collidable = 1;
        u.unit.hit_points = 100;
        u.rts.unit_id = self.units.len() as _;
        u.rts.tile_xy = Some([location.x().floor() as _, location.y().floor() as _]);
        u.class.cruise_altitude = 1.0;
        u.class.max_velocity = 2.0;
        u.class.slope_penalty = 1.0;
        u.class.tile_size = 1;
        u.stats = EeUnitsPmStats {
            max_velocity: 2.0,
            acceleration: 1.0,
            angular_acceleration: 3.0,
            max_angular_velocity: 2.0,
            scale: 1.0,
        };
        self.units.push(u);
        UnitHandle::fixture(self.units.len())
    }

    fn tile_of(&self, obj: UnitHandle) -> TileHandle {
        let u = &self.units[obj.raw() - 1];
        tile_key(u.rts.tile_or_far()[0] as i32, u.rts.tile_or_far()[1] as i32)
    }
    fn tile(&self, x: i32, y: i32) -> Option<TileHandle> {
        self.tiles.contains_key(&(x, y)).then(|| tile_key(x, y))
    }
    fn tile_info(&mut self, tile: TileHandle) -> EeUnitsPmTile {
        let (x, y) = key_tile(tile);
        EeUnitsPmTile { terrain_type: self.tiles.get(&(x, y)).map_or(TerrainType::LAND, |t| t.0), height: 0.0 }
    }
    fn u(&mut self, obj: UnitHandle) -> &mut MockUnit {
        &mut self.units[obj.raw() - 1]
    }

    fn view_of(&mut self, obj: UnitHandle) -> EeUnitsPmUnit {
        let u = self.u(obj);
        let _ = u;
        EeUnitsPmUnit { obj }
    }

    fn floor_tiles(&mut self, x0: i32, x1: i32, y0: i32, y1: i32) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.tiles.insert((x, y), (TerrainType::LAND, Vec::new()));
            }
        }
    }

    fn ctx(&mut self) -> Ctx<'_> {
        let t = self.tick;
        Ctx { h: self, t }
    }
}

impl World {
    fn inputs(
        &mut self,
        obj: UnitHandle,
        other: UnitHandle,
        source: PushSource,
        sim_world: &crate::World,
    ) -> Option<PushInputs> {
        if source == PushSource::Contact {
            if let Some((source, visited)) = &mut self.gate_walk {
                visited.push(other);
                let source = *source;
                self.u(source).contacts.clear();
                return None;
            }
        }
        let motion = |u: &MockUnit| CollisionMotion {
            location: u.location,
            radius: u.cx.collision_radius,
            velocity: u.cx.velocity,
            state: u.cx.collision_state,
            immune_until: u.cx.push_immune_until,
            max_velocity: u.stats.max_velocity,
            melee: u.class.is_melee != 0,
            goal_kind: u.goal_kind,
        };
        Some(PushInputs {
            motion: motion(self.u(obj)),
            other_reloading: self.u(other).cx.reload_timer != 0,
            other: motion(self.u(other)),
            final_waypoint: self.waypoint_leg(obj, sim_world).filter(|l| l.count == 1).map(|l| l.target),
            friendly: self.u(obj).player == self.u(other).player,
        })
    }
}
impl CollisionUnits for World {
    fn body(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsComplexUnitFields> {
        Some(&mut self.u(unit).cx)
    }
    fn priority(&mut self, unit: UnitHandle) -> (f32, u32) {
        let sim_world = &mut crate::World::new();
        (self.waypoint_leg(unit, sim_world).map_or(0., |l| l.remaining), self.rts_summary(unit, sim_world).0)
    }
    fn pose(&mut self, unit: UnitHandle) -> GeTransformation {
        let sim_world = &mut crate::World::new();
        self.location(unit, sim_world)
    }
    fn max_speed(&mut self, unit: UnitHandle) -> f32 {
        let sim_world = &mut crate::World::new();
        self.motion(unit, sim_world).linear.max
    }
    fn inspected_goal(&mut self, unit: UnitHandle) -> MotionGoal {
        let sim_world = &mut crate::World::new();
        self.motion_goal(unit, sim_world)
    }
    fn tile_size(&mut self, unit: UnitHandle) -> i32 {
        let sim_world = &mut crate::World::new();
        self.class(unit, sim_world).tile_size
    }
}

impl PmHost for World {
    fn noting(&mut self) -> bool {
        true
    }
    fn note(&mut self, kind: u32, id: u32, words: &[u32], _: &crate::World) {
        self.notes.push((kind, id, words.len()));
    }
    fn view(&mut self, obj: UnitHandle) -> EeUnitsPmUnit {
        self.view_of(obj)
    }
    fn with_cx(
        &mut self,
        obj: UnitHandle,
        f: &mut dyn FnMut(&crate::units::unit_fields::EeUnitsComplexUnitFields),
        _sim_world: &crate::World,
    ) {
        f(&self.u(obj).cx);
    }
    fn with_cx_mut(
        &mut self,
        obj: UnitHandle,
        f: &mut dyn FnMut(&mut crate::units::unit_fields::EeUnitsComplexUnitFields),
        _sim_world: &mut crate::World,
    ) {
        f(&mut self.u(obj).cx);
    }
    fn rts_summary(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> (u32, i32, i32) {
        let u = self.u(obj);
        (u.rts.unit_id as u32, u.rts.tile_or_far()[0] as i32, u.rts.tile_or_far()[1] as i32)
    }
    fn class(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> EeUnitsPmClass {
        self.u(obj).class
    }
    fn stats(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> EeUnitsPmStats {
        self.u(obj).stats
    }
    fn location(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> GeTransformation {
        self.u(obj).location
    }
    fn set_transformation(&mut self, obj: UnitHandle, t: &GeTransformation, _sim_world: &mut crate::World) {
        let u = self.u(obj);
        u.location = *t;
        u.transformations += 1;
    }
    fn refresh_transformation(&mut self, obj: UnitHandle, _sim_world: &mut crate::World) {
        self.u(obj).transformations += 1;
    }
    fn set_location(&mut self, obj: UnitHandle, t: &GeTransformation, _sim_world: &mut crate::World) {
        self.u(obj).location = *t;
    }
    fn set_location_point(&mut self, obj: UnitHandle, p: Ge3DPoint, _sim_world: &mut crate::World) {
        let u = self.u(obj);
        u.location.m[0][3] = p.x;
        u.location.m[1][3] = p.y;
        u.location.m[2][3] = p.z;
    }
    fn push_to(&mut self, obj: UnitHandle, push: PushMove, _sim_world: &mut crate::World) -> PushResult {
        let u = self.u(obj);
        u.location.m[0][3] = push.xy[0];
        u.location.m[1][3] = push.xy[1];
        let action = push.apply(&mut u.cx, u.command == EEUnitActionID::kActionIdle, u.class.inner_collision_sphere);
        let point = match push.kind {
            PushKind::Base { on_ground, .. } => {
                let frame = if action == PushAnimation::StartShuffle {
                    u.cx.animation = 0xd;
                    Some(400)
                } else {
                    None
                };
                finish_push(&mut u.cx, frame, push.elapsed);
                on_ground.then(|| position(&u.location))
            }
            PushKind::Helicopter => None,
            PushKind::Submerged => Some(position(&u.location)),
        };
        PushResult { point, stopped: action == PushAnimation::Stopped }
    }
    fn update_tile(&mut self, obj: UnitHandle, t: &GeTransformation, _sim_world: &mut crate::World) {
        self.u(obj).location = *t;
    }
    fn aircraft_start(&mut self, obj: UnitHandle, follow: bool, sim_world: &mut crate::World) -> AircraftStart {
        let unit = self.view_of(obj);
        let mut flight = if follow {
            crate::units::pm_air::follow_route(&mut self.ctx(), unit, sim_world)
        } else {
            AircraftStart::default()
        };
        flight.pose = self.u(obj).location;
        flight
    }
    fn motion(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> MotionSample {
        let u = self.u(obj);
        MotionSample {
            angular_velocity: u.cx.angular_velocity,
            speed: u.cx.velocity,
            linear: Rates {
                max: u.stats.max_velocity,
                accel: u.stats.acceleration,
                inverse_accel: 1. / u.stats.acceleration,
            },
            angular: Rates {
                max: u.stats.max_angular_velocity,
                accel: u.stats.angular_acceleration,
                inverse_accel: 1. / u.stats.angular_acceleration,
            },
            pitches: u.class.pitches_with_terrain != 0,
            rolls: u.class.rolls_with_terrain != 0,
            max_roll: u.class.max_roll,
            slope_penalty: u.class.slope_penalty,
        }
    }
    fn waypoint_leg(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> Option<RouteLeg> {
        let u = self.u(obj);
        let l = Ge3DPoint { x: u.location.x(), y: u.location.y(), z: 0.0 };
        Some(RouteLeg {
            location: u.location,
            target: *u.waypoints.first()?,
            count: u.waypoints.len() as i32,
            remaining: l.distance_to(*u.waypoints.last()?),
        })
    }
    fn command_type(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> EEUnitActionID {
        self.u(obj).command
    }
    fn sample_goal(&mut self, obj: UnitHandle, aim: MotionAim, _sim_world: &mut crate::World) -> MotionGoal {
        let mut goal = MotionGoal { kind: self.u(obj).goal_kind, ..Default::default() };
        let unit = self.u(obj).attack;
        if let Some(target) = unit {
            let u = self.u(target);
            goal.attack = AttackTarget {
                unit,
                point: Ge3DPoint::new(u.location.x(), u.location.y(), 0.),
                complex: true,
                planet: u.class.category == EEUnitCategory::kUnitCategoryPlanetSpaceship,
            };
        }
        if goal.location_action(aim) == Some(crate::units::rust_goal::GoalAction::Location) {
            goal.location = self.u(obj).goal_location;
        }
        goal
    }
    fn collision_candidate(&mut self, unit: UnitHandle, _sim_world: &crate::World) -> Option<CollisionCandidate> {
        let u = self.u(unit);
        (u.cx.is_collidable != 0 && u.unit.hit_points > 0).then_some(CollisionCandidate {
            body: unit,
            category: u.class.category,
            flies: false,
            radius: u.class.inner_collision_sphere,
        })
    }
    fn place_on_ground(&mut self, _obj: UnitHandle, _p: Ge3DPoint, _sim_world: &mut crate::World) {}
    fn movement_end(&mut self, obj: UnitHandle, end: MovementEnd, sim_world: &mut crate::World) {
        let row = self.u(obj);
        if matches!(end, MovementEnd::WaypointHeight) {
            if let Some(p) = row.waypoints.first() {
                row.cx.height = p.z;
            }
        } else {
            let pose = end.bob(row.location, &mut row.cx.f220, row.class.bob_height, row.class.bob_pitch);
            self.set_transformation(obj, &pose, sim_world);
        }
    }
    fn set_animation(&mut self, obj: UnitHandle, a: i32, _b: i32, paused: bool, _sim_world: &mut crate::World) {
        let u = self.u(obj);
        u.cx.animation = a as _;
        u.cx.is_animation_paused = paused;
    }
    fn blocked(&mut self, obj: UnitHandle, reason: Blocked, _sim_world: &mut crate::World) {
        let row = self.u(obj);
        row.blocking = reason.target();
        reason.stop(&mut row.cx);
        if matches!(reason, Blocked::GiveUp) {
            row.goal_kind = None;
            row.cx.collision_state = 0;
            row.command = EEUnitActionID::kActionIdle;
        }
    }
    fn can_stand_on(&mut self, _obj: UnitHandle, x: i32, y: i32, _sim_world: &crate::World) -> bool {
        self.tiles.get(&(x, y)).map(|t| t.1.is_empty()).unwrap_or(false)
    }
    fn resolve_contact(&mut self, pair: Contact, stage: ContactStage, sim_world: &mut crate::World) -> ContactResult {
        match pair.prepare(stage, |source| self.inputs(pair.u, pair.o, source, sim_world)) {
            Continue(edit) => pair.apply(self, edit),
            Break(result) => result,
        }
    }
    fn trample(&mut self, obj: UnitHandle, other: UnitHandle, _sim_world: &mut crate::World) {
        self.trampled.push((obj, other));
    }
    fn contact_snapshot(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> (f32, ContactList) {
        let u = self.u(obj);
        (u.cx.collision_radius, u.contacts[..].into())
    }
    fn step_tile(&mut self, obj: UnitHandle, [x, y]: [i32; 2], _sim_world: &crate::World) -> StepTile {
        let Some(tile) = self.tile(x, y) else { return StepTile::Missing };
        if tile == self.tile_of(obj) {
            StepTile::Current
        } else if self.tile_info(tile).terrain_type == TerrainType::LAND {
            StepTile::Open(0)
        } else {
            StepTile::Blocked
        }
    }
    fn occupants(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> Vec<UnitHandle> {
        self.tiles.get(&(x, y)).map(|t| t.1.clone()).unwrap_or_default()
    }
    fn passable_by(&mut self, unit: UnitHandle, _obj: UnitHandle, _sim_world: &crate::World) -> bool {
        !self.blocked.contains(&unit)
    }
    fn unbuilt_land_building(&mut self, _unit: UnitHandle, _sim_world: &crate::World) -> bool {
        false
    }
    fn ground_point(&mut self, p: Ge3DPoint, _surface: GroundSurface, _sim_world: &crate::World) -> Ge3DPoint {
        Ge3DPoint { z: 0.0, ..p }
    }
    fn terrain_slopes(
        &mut self,
        _t: &GeTransformation,
        _pitch: bool,
        _roll: bool,
        _sim_world: &crate::World,
    ) -> (f32, f32) {
        (0.0, 0.0)
    }
    fn fall_tile(&mut self, fall: AircraftFall, at: &mut Ge3DPoint, _sim_world: &crate::World) -> Option<TileHandle> {
        fall.resolve(at, |x, y| self.tile(x, y), |obj| Some(self.tile_of(obj)))
    }
    fn clip_to_map(&mut self, mv: GeVector, io: &mut Ge3DPoint, _sim_world: &crate::World) -> bool {
        clip_to_map(mv, io, |x, y| self.tile(x, y).is_some(), || [Ge3DPlane::default(); 4])
    }
    fn adjust_dive_depth(&mut self, _obj: UnitHandle, _io: &mut Ge3DPoint, _sim_world: &crate::World) {}
    fn aircraft_contact(&mut self, obj: UnitHandle, contact: AircraftContact, _sim_world: &mut crate::World) {
        if let SurfaceHit::Stop { .. } =
            contact.resolve(self.tile_info(contact.tile.expect("the mock's aircraft fall on tiles")))
        {
            apply_velocity(&mut self.u(obj).cx, 0.);
        }
    }
    fn record_arrival(
        &mut self,
        obj: UnitHandle,
        distance: f32,
        ripple: Option<Ge3DPoint>,
        _sim_world: &mut crate::World,
    ) {
        let arrived = distance < self.u(obj).arrived_within;
        self.u(obj).cx.has_arrived = arrived;
        if let Some(at) = ripple {
            self.ripples.push((arrived, at));
        }
    }
    fn air_route(&mut self, obj: UnitHandle, _sim_world: &crate::World) -> AirRoute {
        let unit = self.u(obj);
        let mut route = AirRoute {
            yaw_rate: unit.cx.angular_velocity.yaw,
            carrier: unit.home,
            location: unit.location,
            traffic: unit.air_traffic_type,
            command: unit.command,
            clearance: unit.cx.is_clearance_granted,
            waypoints: unit.waypoints.len() as i32,
            next: unit.waypoints.first().copied().unwrap_or_default(),
            max_velocity: unit.stats.max_velocity,
            ..AirRoute::default()
        };
        if let Some(carrier) = route.carrier {
            let carrier = self.u(carrier);
            route.carrier_pose = carrier.location;
            route.carrier_speed = carrier.cx.velocity;
        }
        route
    }
    fn carrier_deck(&mut self, carrier: UnitHandle, _sim_world: &crate::World) -> Option<CarrierDeck> {
        let tags = self.u(carrier).tags.as_ref()?;
        Some(CarrierDeck { deck: tags.get(2).copied().unwrap_or_default(), start: tags.first().copied() })
    }
    fn route_dock_waypoint(&mut self, obj: UnitHandle, orientation: GeOrientation, _sim_world: &mut crate::World) {
        self.u(obj).cx.orientation = orientation;
        self.routed.push(obj);
    }
}

/// A tile's handle in the mock
fn tile_key(x: i32, y: i32) -> TileHandle {
    TileHandle::fixture((((x + 1000) as usize) << 16) | (y + 1000) as usize)
}

fn key_tile(tile: TileHandle) -> (i32, i32) {
    let k = tile.raw();
    (((k >> 16) & 0xffff) as i32 - 1000, (k & 0xffff) as i32 - 1000)
}

#[test]
fn the_kinds_are_the_models_order() {
    assert_eq!(Kind::from_index(0), Some(Kind::Land));
    assert_eq!(Kind::from_index(3), Some(Kind::Hovercraft));
    assert_eq!(Kind::from_index(9), Some(Kind::SeaAnimal));
    assert_eq!(Kind::from_index(11), Some(Kind::Spaceship));
    assert_eq!(Kind::from_index(12), None);
    assert_eq!(Kind::from_index(-1), None);
    for index in 0..12 {
        assert_eq!(Kind::from_index(index).map(|k| k as i32), Some(index));
    }
    assert!(Kind::SeaAnimal.is_submerged() && Kind::SubmergedNaval.is_submerged() && !Kind::Naval.is_submerged());
}

#[test]
fn live_motion_reads_the_owner() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 13;
    unit.physical_model.location = at(9., 7., 1., 0.);
    unit.complex.velocity = 2.;
    unit.complex.push_velocity_x = 3.;
    unit.complex.push_velocity_y = -1.;
    unit.complex.roll = 0.25;
    let (id, handle) = world.units_mut().insert(unit, true);
    let tick = EeUnitsPmTick { tick_seconds: 0.025, collision_period: 2, ..Default::default() };
    let (input, push) = UnitStep::new(&mut world, handle, false).push_motion(PushLimit::Current, &tick);
    assert_eq!(input.max_velocity, 2.);
    assert_eq!([input.push_x, input.push_y, input.loc_x, input.loc_y], [3., -1., 9., 7.]);
    assert_eq!(push, crate::units::motion::push(3., -1., 2, 2., 0.025, 9., 7.));
    let roll = UnitStep::new(&mut world, handle, false).level_roll(0.25, tick.tick_seconds);
    assert_eq!(roll, crate::units::motion::roll_decay(0.25, tick.tick_seconds));
    assert_eq!(world.units().get(id).unwrap().complex.roll, roll);
    let seed = world.gameplay_seed();
    let (input, _) = UnitStep::new(&mut world, handle, false).push_motion(PushLimit::Maximum, &tick);
    assert_eq!(input.max_velocity, 0.);
    assert_eq!(world.gameplay_seed(), seed);
}

#[test]
fn idle_dispatch_keeps_pending_contacts_roll_and_collision_time() {
    let mut unit = crate::world::Unit::new(true);
    unit.unit.hit_points = 1;
    unit.complex.current_physics_action = 3;
    unit.complex.is_collidable = 1;
    unit.complex.velocity = -0.;
    let idle = StepInputs::from_unit(&unit);
    assert!(idle.alive && idle.stationary && !idle.after_step_pending);
    unit.add_contact_head(UnitHandle::fixture(9));
    assert!(StepInputs::from_unit(&unit).after_step_pending);
    unit.complex.is_collidable = 0;
    assert!(!StepInputs::from_unit(&unit).after_step_pending);
    unit.complex.roll = 0.3;
    assert!(StepInputs::from_unit(&unit).after_step_pending);
    unit.complex.roll = 0.;
    unit.complex.collision_resolution_count = 1.;
    unit.complex.angular_velocity.yaw = 0.01;
    let moving = StepInputs::from_unit(&unit);
    assert!(moving.after_step_pending && !moving.stationary);
}

#[test]
fn motionless_steps_finish_in_place_unless_a_bob_or_contact_can_move_them() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.velocity = 2.;
    unit.complex.angular_velocity.yaw = 1.;
    unit.complex.orientation.yaw = 0.2;
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut step = UnitStep::new(&mut world, handle, false);
    let falling = StepInputs { action: 2, ..Default::default() };
    assert!(!falling.work(Kind::Building).finish_in(&mut step));
    assert_eq!(step.world.units().get(id).unwrap().complex.velocity, 2.);
    assert!(falling.work(Kind::Hovercraft).finish_in(&mut step));
    let cx = &step.world.units().get(id).unwrap().complex;
    assert_eq!((cx.velocity, cx.angular_velocity.yaw, cx.orientation.yaw), (0., 0., 0.2));
    let mut idle = StepInputs { action: 3, stationary: true, ..Default::default() };
    assert!(idle.work(Kind::Land).finish_in(&mut step));
    assert_eq!(idle.work(Kind::Naval), ModelWork::Bob);
    assert_eq!(idle.work(Kind::Spaceship), ModelWork::Bob);
    assert_eq!(idle.work(Kind::Helicopter), ModelWork::Brake);
    idle.after_step_pending = true;
    assert_eq!(idle.work(Kind::Land), ModelWork::Contacts);
    idle.action = 6;
    assert_eq!(idle.work(Kind::Land), ModelWork::Done);
    idle.alive = true;
    assert_eq!(idle.work(Kind::Land), ModelWork::Contacts);
}

#[test]
fn only_step_zero_captures_flight_contact_before_dispatch() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    world.collision_period = 7;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.physical_model.location.m[0][3] = 4.;
    u.complex.flight_time = 123;
    let (id, handle) = world.units_mut().insert(u, false);
    let step = UnitStep::new(&mut world, handle, false);
    let StepStart::Movement(tick) = StepStart::prepare(step, Kind::Missile, 2) else { panic!("unexpected launch") };
    assert_eq!(tick.collision_period, 7);
    assert_eq!(tick.detection_flags, 15);
    assert_eq!(tick.trample_min, 0.5);
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.x, 0.);
    let start = StepStart::prepare(UnitStep::new(&mut world, handle, true), Kind::Projectile, 0);
    let StepStart::Query(crate::units::pm_flight::FlightQuery::Arc(arc)) = start else { panic!("expected launch") };
    assert_eq!(arc.flight_time_ms, 123);
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.x, 4.);
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = 5.;
    let start = StepStart::prepare(UnitStep::new(&mut world, handle, false), Kind::Missile, 0);
    assert!(matches!(start, StepStart::Flight(_)));
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.x, 5.);
}

#[test]
fn turning_and_speed_inputs_follow_the_live_class_and_waypoints() {
    use crate::units::pm_flight::{speed_input_in, turn_input_in};
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    let mut class = crate::world::UnitClass::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.acceleration = 1.25;
    stats.fields.max_angular_velocity = 1.5;
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.complex.angular_velocity.yaw = -0.125;
    unit.complex.velocity = 2.;
    class.fields.slope_speed_penalty = 0.25;
    class.fields.fires_broadside = true;
    class.fields.facing_offset = 0.5;
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([3., 4., 0.], [0.; 3]);
    let motion = MotionSample::read(&world, &unit, Some(&class));
    assert_eq!((motion.speed, motion.angular.max, motion.linear.accel), (2., 1.5, 1.25));
    let group = world.groups_mut().alloc(Default::default());
    unit.complex.active_group = Some(group);
    let fields = &mut world.groups_mut().get_mut(group).unwrap().fields;
    fields.moves_together = true;
    fields.acceleration = 3.;
    fields.inverse_acceleration = 0.33;
    let grouped = MotionSample::read(&world, &unit, Some(&class));
    assert_eq!((grouped.linear.accel, grouped.linear.inverse_accel), (3., 0.33));
    world.groups_mut().remove(group);
    let first = speed_input_in(&world, &unit, Some(&class), false);
    assert_eq!((first.speed, first.accel, first.slope_penalty), (2., 1.25, 0.25));
    assert_eq!((first.waypoints, first.path_length), (1, 0.));
    unit.waypoints.as_mut().unwrap().add([3., 4., 2.], [0.; 3]);
    let next = speed_input_in(&world, &unit, Some(&class), true);
    assert_eq!((next.waypoints, next.path_length, next.slope_penalty), (2, 7., 0.));
    let aim = turn_input_in(&world, &unit, Some(&class), true);
    assert_eq!((aim.max, aim.rate, aim.broadside, aim.facing_offset), (1.5, -0.125, 1, 0.5));
    let forward = turn_input_in(&world, &unit, Some(&class), false);
    assert_eq!((forward.broadside, forward.facing_offset), (0, 0.));
}

#[test]
fn only_fallback_turns_and_melee_attacks_require_a_goal_callback() {
    use crate::units::rust_goal::GoalAction;
    let mut goal = MotionGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), ..Default::default() };
    goal.attack.unit = Some(UnitHandle::fixture(17));
    let turn = |with_tile| MotionAim::Turn { with_tile, calamity: true };
    assert_eq!(goal.location_action(turn(true)), None);
    assert_eq!(goal.location_action(turn(false)), Some(GoalAction::Location));
    assert_eq!(goal.location_action(MotionAim::Melee), Some(GoalAction::Location));
    goal.kind = Some(crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity);
    goal.attack.unit = None;
    assert_eq!(goal.location_action(MotionAim::Melee), None);
    assert_eq!(goal.location_action(turn(true)), Some(GoalAction::CalamityTargetLocation));
    goal.kind = Some(EEUnitGoalKind::kGoalHealUnit);
    goal.heal = Some(Ge3DPoint::default());
    assert_eq!(goal.location_action(turn(true)), None);
}

#[test]
fn motion_goal_keeps_the_linked_targets_position_and_facing_from_one_generation() {
    use crate::combat::goal_heal::EeCombatHealGoal;
    use crate::units::unit_queries::UnitQueries;
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let mut patient = Box::new(crate::world::Unit::new(true));
    patient.physical_model.location.m[0][3] = 7.5;
    patient.physical_model.location.m[1][3] = 4.25;
    patient.physical_model.location.m[2][3] = 5.;
    let (patient, target) = world.units_mut().insert(patient, false);
    let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
    world
        .goals_mut()
        .set_kind_state(id, GoalKind::Heal(EeCombatHealGoal { target: Some(target), ..Default::default() }));
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.complex.goal_state = Some(id);
    actor.complex.velocity = 2.25;
    let (_, unit) = world.units_mut().insert(actor, false);
    let query = UnitQueries { unit, class: None };
    let (goal, call) = MotionGoal::read(query.resolve(&world), MotionAim::Turn { with_tile: false, calamity: false });
    assert!(call.is_none());
    world.units_mut().get_mut(patient).unwrap().physical_model.location.m[0][3] = 9.;
    let point = goal.heal.unwrap();
    assert_eq!((goal.kind, point.x, point.y, point.z), (Some(EEUnitGoalKind::kGoalHealUnit), 7.5, 4.25, 0.));
    assert_eq!(goal.facing, Some((0., 2.25)));
    assert_eq!(MotionGoal::read(query.resolve(&world), MotionAim::Inspect).0.heal.unwrap().x, 9.);
}

#[test]
fn turning_and_collisions_follow_the_parent_body_of_a_tile_occupant() {
    let mut world = crate::World::new();
    let mut occupant = Box::new(crate::world::Unit::new(false));
    occupant.rts.tile_xy = Some([4, 9]);
    let (part, handle) = world.units_mut().insert(occupant, false);
    let plain = AttackTarget::read(&world, Some(handle));
    assert!(!plain.complex);
    assert_eq!((plain.point.x, plain.point.y), (4.5, 9.5));
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryPlanetSpaceship;
    class.fields.inner_collision_sphere = 3.;
    let cid = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(cid, class);
    let mut body = Box::new(crate::world::Unit::new(true));
    body.physical_model.location.m[0][3] = 6.25;
    body.complex.is_collidable = 1;
    body.unit.hit_points = 5;
    body.unit.unit_class = Some(cid);
    let (id, obj) = world.units_mut().insert(body, false);
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(id);
    let target = AttackTarget::read(&world, Some(handle));
    assert!(target.complex && target.planet);
    assert_eq!((target.unit, target.point.x), (Some(handle), 6.25));
    let mut tile_class = crate::world::UnitClass::new();
    tile_class.fields.category = EEUnitCategory::kUnitCategorySeaAnimal;
    let read = |w: &crate::World| CollisionCandidate::read(w, w.units().get(part).unwrap(), Some(&tile_class));
    let collision = read(&world).unwrap();
    assert_eq!(
        (collision.body, collision.radius, collision.category),
        (obj, 3., EEUnitCategory::kUnitCategorySeaAnimal)
    );
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    assert!(read(&world).is_none());
}

#[test]
fn projectile_motion_reads_the_dispatch_unit_without_touching_contact_or_ground_above_zero() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.physical_model.location.m[2][3] = 1.5;
    unit.complex.initial_contact_location.z = 9.;
    unit.complex.velocity = 23.;
    let (id, handle) = world.units_mut().insert(unit, false);
    let start = StepStart::prepare(UnitStep::new(&mut world, handle, false), Kind::Projectile, 2);
    let StepStart::ProjectileMotion(input) = start else { panic!("expected motion") };
    assert_eq!(input.location[11], 1.5);
    assert_eq!(input.speed, 23.);
    assert_eq!(input.ground_read, 0);
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.z, 9.);
}

#[test]
fn a_land_unit_without_a_waypoint_stays() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 20, 0, 20);
    let a = w.add(at(10.5, 10.5, 0.0, 0.0), 0.5);
    let view = w.view_of(a);
    step_action(&mut w.ctx(), Kind::Land, view, ModelWork::Advance, sim_world);
    assert_eq!(w.u(a).transformations, 0);
    assert_eq!(w.u(a).cx.velocity, 0.0);
}

#[test]
fn a_land_unit_drives_toward_its_waypoint() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 30, 0, 30);
    let a = w.add(at(10.5, 10.5, 0.0, 0.0), 0.5);
    w.u(a).waypoints = vec![Ge3DPoint { x: 10.5, y: 20.5, z: 0.0 }];
    w.u(a).cx.velocity = 1.0;
    let view = w.view_of(a);
    step0(&mut w.ctx(), Kind::Land, view, sim_world);
    // the speed: Accelerate's mode 3 (accelerate) from 1 by the acceleration times the tick
    let i = EeUnitsSpeedIn {
        tick_seconds: 0.025,
        speed: 1.0,
        max_speed: 2.0,
        accel: 1.0,
        waypoints: 1,
        ..Default::default()
    };
    let speed = physics::accelerate(&i, 10.0, MotionMode::Accelerate);
    assert_eq!(w.u(a).cx.velocity.to_bits(), speed.to_bits());
    // heading north (yaw 0), moved by speed * tick along +y, on the ground
    let l = w.u(a).location;
    let forward = l.apply_vector(GeVector { x: 0.0, y: speed * 0.025, z: 0.0 });
    assert_eq!(l.y().to_bits(), (10.5f32 + forward.y).to_bits());
    assert_eq!(l.z(), 0.0);
    assert_eq!(w.u(a).transformations, 1);
    // the turn and the speed noted (USST kinds 5, 9, 8)
    let kinds: Vec<u32> = w.notes.iter().map(|n| n.0).collect();
    assert_eq!(kinds, vec![5, 9, 8]);
    assert_eq!(w.notes[0].2, 14);
    assert_eq!(w.notes[1].2, 15);
    assert_eq!(w.notes[2].2, 8);
}

#[test]
fn a_blocker_on_the_waypoints_tile_blocks_the_land_step() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 30, 0, 30);
    let a = w.add(at(10.5, 10.98, 0.0, 0.0), 0.5);
    let b = w.add(at(10.5, 11.5, 0.0, 0.0), 0.5);
    w.tiles.get_mut(&(10, 11)).unwrap().1.push(b);
    w.blocked.push(b);
    w.u(a).waypoints = vec![Ge3DPoint { x: 10.5, y: 11.5, z: 0.0 }];
    let view = w.view_of(a);
    let mut io = Ge3DPoint { x: 10.5, y: 11.03, z: 0.0 };
    let mv = GeVector { x: 0.0, y: 0.05, z: 0.0 };
    let moved = clip_step(&mut w.ctx(), Kind::Land, view, mv, &mut io, sim_world);
    assert!(!moved);
    assert_eq!(w.u(a).blocking, Some(b));
    assert_eq!(w.u(a).cx.collision_state, 2);
    assert_eq!(io.y.to_bits(), (11.03f32 - 0.05).to_bits());
    // Retrying a completely blocked step must advance the detour timer.
    let elapsed = w.tick.tick_time;
    assert_eq!(w.u(a).cx.collision_resolution_count, elapsed);
}

#[test]
fn retry_charges_the_models_fraction_once_after_sliding_along_a_blocked_tile() {
    let sim_world = &mut crate::World::new();
    for kind in [Kind::Land, Kind::Hovercraft, Kind::Naval, Kind::SubmergedNaval, Kind::SeaAnimal, Kind::Spaceship] {
        let mut w = World::new();
        w.floor_tiles(0, 5, 0, 5);
        let actor = w.add(at(1.5, 1.5, 0., 0.), 0.5);
        w.u(actor).cx.collision_resolution_count = 1.;
        w.tiles.get_mut(&(2, 1)).unwrap().0 = TerrainType::DEEP_WATER;
        let mut io = Ge3DPoint::new(2.5, 1.5, 0.);
        let view = w.view_of(actor);
        assert!(clip_step(&mut w.ctx(), kind, view, GeVector { x: 1., y: 0., z: 0. }, &mut io, sim_world));
        assert_eq!(io.x, 1.5);
        let elapsed = if matches!(kind, Kind::Naval | Kind::Spaceship) { 25.0f32 * 0.33 } else { 25. };
        assert_eq!(w.u(actor).cx.collision_resolution_count, 1. + elapsed);
    }
}

#[test]
fn a_step_off_the_map_is_undone_along_the_whole_move() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 5, 0, 5);
    let mut io = Ge3DPoint { x: 6.2, y: 2.5, z: 0.5 };
    let mv = GeVector { x: 0.5, y: 0.25, z: 0.125 };
    assert!(!clip_step_base(&mut w.ctx(), mv, &mut io, sim_world));
    assert_eq!((io.x, io.y, io.z), (mv.x * -1.0 + 6.2, mv.y * -1.0 + 2.5, mv.z * -1.0 + 0.5));
    let mut io = Ge3DPoint { x: 2.2, y: 2.5, z: 0.0 };
    assert!(clip_step_base(&mut w.ctx(), mv, &mut io, sim_world));
}

#[test]
fn a_ship_bobs_with_game_time() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let s = w.add(at(4.5, 4.5, 0.0, 0.3), 1.0);
    w.u(s).class.bob_pitch = 0.1;
    w.u(s).class.bob_height = 0.2;
    w.u(s).cx.f220 = 3.1;
    let view = w.view_of(s);
    apply_bob(&mut w.ctx(), Kind::Naval, view, sim_world);
    let mut phase = 25.0f32 * 0.001_570_796_5 + 3.1;
    while phase > 3.141_592_7 {
        phase -= 6.283_185_5;
    }
    assert_eq!(w.u(s).cx.f220.to_bits(), phase.to_bits());
    let bob = (um_cos(1.570_796_4 - phase) + 1.0) * 0.5;
    assert_eq!(w.u(s).location.z().to_bits(), (-(0.2f32 * bob)).to_bits());
    // the heading kept
    let l = w.u(s).location;
    let f = l.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    assert!((um_arctan2(-f.x, f.y) - 0.3).abs() < 1e-3);
    // the land model has no bob
    apply_bob(&mut w.ctx(), Kind::Land, view, sim_world);
    assert_eq!(w.u(s).transformations, 1);
}

#[test]
fn overlapping_units_push_each_other_and_a_large_enemy_tramples() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let a = w.add(at(10.0, 10.0, 0.0, 0.0), 1.0);
    let b = w.add(at(10.6, 10.4, 0.0, 0.0), 0.5);
    w.u(b).player = 1;
    w.u(a).cx.velocity = 1.0;
    let (ua, ub) = (w.view_of(a), w.view_of(b));
    assert!(!push(&mut w.ctx(), ua, ub, sim_world));
    let (dx, dy) = (10.0f32 - 10.6, 10.0f32 - 10.4);
    let reach = (0.5f32 + 1.0) * 0.5;
    let reach_sq = reach * reach;
    let (xs, ys) = (dx * dx, dy * dy);
    let dist = ys + xs;
    let share = xs / dist;
    let p = (reach_sq - dist) * (1.0 / 0.5);
    // dx and dy below 0: the other is pushed +x, +y
    assert_eq!(w.u(b).cx.push_velocity_x.to_bits(), (0.0f32 + p * share).to_bits());
    assert_eq!(w.u(b).cx.push_velocity_y.to_bits(), (0.0f32 + (1.0 - share) * p).to_bits());
    // the other stands, is smaller and an enemy past the minimum distance: trampled
    assert_eq!(w.trampled, vec![(a, b)]);
    // a friend is not
    w.u(b).player = 0;
    w.trampled.clear();
    push(&mut w.ctx(), ua, ub, sim_world);
    assert!(w.trampled.is_empty());
}

#[test]
fn a_collapsing_building_draws_twice_and_sinks() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    world.set_standalone_rate(40, 1.);
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().physical_model.location = at(7.5, 8.5, 0.2, 0.);
    let mut expected = ee_base::random::RandomStream::default();
    expected.set_seed(world.gameplay_seed());
    let StepStart::Collapse(part) = StepStart::prepare(UnitStep::for_tick(&mut world, handle), Kind::Building, 2)
    else {
        panic!("expected collapse")
    };
    let [dx, dy] = [expected.generate(), expected.generate()];
    assert_eq!(world.gameplay_seed(), expected.seed());
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let part = (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| part.draw(&owner, world)).unwrap();
    let mut world = owner.0.lock().unwrap();
    assert!(part.commit(&mut world).is_none());
    assert_eq!(world.gameplay_seed(), expected.seed());
    let l = world.units().get(id).unwrap().physical_model.location;
    assert_eq!(l.x().to_bits(), (7.5f32 + (0.5 - dx) * 0.01).to_bits());
    assert_eq!(l.y().to_bits(), ((0.5f32 - dy) * 0.01 + 8.5).to_bits());
    assert_eq!(l.z().to_bits(), (0.2f32 - 0.025 * 0.13).to_bits());
}

#[test]
fn collapse_observer_can_reset_the_second_draw_or_cancel_on_session_replacement() {
    use crate::units::step::UnitStep;
    use std::sync::{Arc, Mutex};
    for replace in [false, true] {
        let mut world = crate::World::new();
        world.set_standalone_rate(40, 1.);
        let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().physical_model.location = at(7.5, 8.5, 0.2, 0.);
        world.restore_gameplay_seed(1);
        world.observe_draws(move |_, world| {
            world.ignore_draws();
            if replace {
                *world = crate::World::new();
            }
            world.restore_gameplay_seed(8000);
        });
        let owner = Arc::new(crate::world::game_hooks::TestOwner(Mutex::new(world)));
        let part = {
            let mut world = owner.0.lock().unwrap();
            let step = UnitStep::for_tick(&mut world, handle);
            let StepStart::Collapse(part) = StepStart::prepare(step, Kind::Building, 2) else {
                panic!("expected collapse");
            };
            assert_eq!(world.gameplay_seed(), 1);
            part
        };
        let result = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|world| part.draw(owner.as_ref(), world));
        let mut world = owner.0.lock().unwrap();
        if replace {
            assert!(result.is_none());
            assert_eq!(world.gameplay_seed(), 8000);
        } else {
            let mut expected = ee_base::random::URandom::new(8000);
            let dy = expected.generate();
            assert_eq!(world.gameplay_seed(), expected.seed);
            assert!(result.unwrap().commit(&mut world).is_none());
            let pose = world.units().get(id).unwrap().physical_model.location;
            assert_eq!(pose.y().to_bits(), ((0.5f32 - dy) * 0.01 + 8.5).to_bits());
        }
    }
}

#[test]
fn collapse_freezes_the_tick_but_reads_each_successive_gate_part_after_the_previous_draws() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    world.set_standalone_rate(40, 1.);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryGate;
    let key = crate::ids::ClassId::new(2);
    world.unit_classes_mut().insert(key, class);
    let [(first, handle), (middle, _), (last, _)] = [(); 3].map(|_| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.unit.unit_class = Some(key);
        u.physical_model.location = at(1.5, 1.5, 1., 0.);
        world.units_mut().insert(u, false)
    });
    world.units_mut().get_mut(first).unwrap().complex.next_part = Some(middle);
    world.units_mut().get_mut(middle).unwrap().complex.previous_part = Some(first);
    world.units_mut().get_mut(middle).unwrap().complex.next_part = Some(last);
    world.units_mut().get_mut(last).unwrap().complex.previous_part = Some(middle);
    let StepStart::Collapse(part) = StepStart::prepare(UnitStep::for_tick(&mut world, handle), Kind::Building, 2)
    else {
        panic!("expected collapse")
    };
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let head = (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| part.draw(&owner, world)).unwrap();
    // A draw observer can change the clock and the next part's position.
    let carrier = {
        let mut world = owner.0.lock().unwrap();
        world.set_standalone_rate(20, 1.);
        world.units_mut().get_mut(middle).unwrap().physical_model.location.m[2][3] = 2.;
        head.commit(&mut world).unwrap()
    };
    let carrier =
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| carrier.draw(&owner, world)).unwrap();
    let tail = {
        let mut world = owner.0.lock().unwrap();
        world.units_mut().get_mut(last).unwrap().physical_model.location.m[2][3] = 3.;
        carrier.commit(&mut world).unwrap()
    };
    let tail = (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| tail.draw(&owner, world)).unwrap();
    let mut world = owner.0.lock().unwrap();
    assert!(tail.commit(&mut world).is_none());
    for (id, z) in [(first, 1.), (middle, 2.), (last, 3.)] {
        assert_eq!(world.units().get(id).unwrap().physical_model.location.z(), z - 0.025 * 0.13);
    }
}

#[test]
fn the_bank_follows_the_turn_rate_beyond_a_tenth() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let a = w.add(ident(), 1.0);
    w.u(a).class.max_roll = 0.6;
    let view = w.view_of(a);
    assert_eq!(compute_roll(&mut w.ctx(), Kind::Airplane, view, 0.1, sim_world), 0.0);
    let r = compute_roll(&mut w.ctx(), Kind::SeaAnimal, view, 1.0, sim_world);
    let want = ((1.0f32 / 2.0 - 0.100_000_024) * 1.111_111_2) * 0.6;
    assert_eq!(r.to_bits(), want.to_bits());
    let r = compute_roll(&mut w.ctx(), Kind::AirAnimal, view, -1.0, sim_world);
    let want = ((-1.0f32 / 2.0 + 0.100_000_024) * 1.111_111_2) * 0.6;
    assert_eq!(r.to_bits(), want.to_bits());
    // the helicopter rolls only when its class does; the others never
    assert_eq!(compute_roll(&mut w.ctx(), Kind::Helicopter, view, 1.0, sim_world), 0.0);
    assert_eq!(compute_roll(&mut w.ctx(), Kind::Land, view, 1.0, sim_world), 0.0);
}

#[test]
fn sea_animal_dives_emit_once_at_the_surface_after_arrival() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let obj = w.add(at(3., 3., 0.01, 0.), 1.);
    let u = w.u(obj);
    u.arrived_within = 0.1;
    u.waypoints.push(Ge3DPoint { x: 3., y: 3., z: -0.01 });
    let view = w.view_of(obj);
    for _ in 0..2 {
        step0(&mut w.ctx(), Kind::SeaAnimal, view, sim_world);
    }
    assert_eq!(w.ripples.len(), 1);
    let (arrived, position) = w.ripples[0];
    assert!(arrived);
    assert_eq!(position.z, 0.);
}

#[test]
fn the_sea_animal_circles_until_order_five() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let a = w.add(at(3.0, 3.0, -0.5, 0.0), 1.0);
    w.u(a).cx.angular_velocity.yaw = 0.5;
    w.u(a).cx.current_physics_order = TurnOrder::Left;
    let view = w.view_of(a);
    let from = Ge3DPoint::default();
    let (left, rate, heading) = turn_toward(&mut w.ctx(), Kind::SeaAnimal, view, from, from, false, sim_world);
    assert_eq!(left, 0.0);
    assert_eq!(rate.to_bits(), (0.5f32 - 3.0 * 0.025).to_bits());
    assert_eq!(heading.to_bits(), (rate * 0.025 + 0.0).to_bits());
    w.u(a).cx.current_physics_order = TurnOrder::Right;
    let (_, rate, _) = turn_toward(&mut w.ctx(), Kind::AirAnimal, view, from, from, false, sim_world);
    assert_eq!(rate.to_bits(), (3.0f32 * 0.025 + 0.5).to_bits());
    // the airplane turns steadily (noted as kind 7), the spaceship too
    w.notes.clear();
    turn_toward(&mut w.ctx(), Kind::Airplane, view, from, from, false, sim_world);
    turn_toward(&mut w.ctx(), Kind::Spaceship, view, from, from, false, sim_world);
    assert_eq!(w.notes.iter().map(|n| n.0).collect::<Vec<_>>(), vec![7, 7]);
}

#[test]
fn an_idle_unit_without_contacts_rests_and_the_roll_levels() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.roll = 0.3;
    unit.complex.collision_resolution_count = 1.;
    unit.complex.is_collidable = 0;
    let (key, handle) = world.units_mut().insert(unit, false);
    assert!(ModelWork::Contacts.checks_contacts(Kind::Naval));
    assert!(!ModelWork::Contacts.checks_contacts(Kind::Airplane));
    assert!(!ModelWork::Fall.checks_contacts(Kind::Naval));
    let outcome = UnitStep::for_tick(&mut world, handle).contacts(Some(0.025), false);
    assert_eq!(outcome, AfterMotion::Done);
    let cx = &world.units().get(key).unwrap().complex;
    let want = 0.3f32 - 0.025 * 0.5;
    assert_eq!(cx.roll.to_bits(), want.to_bits());
    assert_eq!(cx.collision_resolution_count, 0.);

    // Even with the recorder off, pending outputs must see the unreset
    // collision count and can change which contacts need resolving.
    world.units_mut().get_mut(key).unwrap().complex.collision_resolution_count = 3.;
    world.request_replant(7);
    let outcome = UnitStep::for_tick(&mut world, handle).contacts(Some(0.025), false);
    assert!(matches!(outcome, AfterMotion::Roll { .. }));
    assert_eq!(world.units().get(key).unwrap().complex.collision_resolution_count, 3.);
}

#[test]
fn a_stuck_unit_gives_up_to_idle() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let a = w.add(ident(), 1.0);
    w.u(a).cx.velocity = 1.0;
    w.u(a).cx.collision_state = 2;
    w.u(a).goal_kind = Some(EEUnitGoalKind::kGoalLocation);
    let view = w.view_of(a);
    let b = w.add(at(0., 0.5, 0., 0.), 1.);
    let peer = w.view_of(b);
    assert!(push_moving(&mut w.ctx(), Kind::Land, view, peer, sim_world));
    assert_eq!(w.u(a).cx.velocity, 0.0);
    assert_eq!(w.u(a).cx.current_physics_action, 6);
    assert_eq!(w.u(a).cx.collision_state, 0);
    assert_eq!(w.u(a).command, EEUnitActionID::kActionIdle);
    assert_eq!(w.u(a).goal_kind, None);
}

// ---- the carrier planes' deck walk (pm_air.rs docked, follow_carrier; EEPMAirplane::IsDocked, FollowCarrier,
// OrientOnCarrier written out)

fn deck_world() -> (World, UnitHandle, UnitHandle) {
    let mut w = World::new();
    w.floor_tiles(0, 20, 0, 20);
    let carrier = w.add(at(10.0, 10.0, 0.0, 0.5), 3.0);
    let plane = w.add(at(10.5, 10.5, 0.2, 0.0), 0.5);
    w.u(carrier).tags = Some(vec![
        Ge3DPoint { x: 9.0, y: 9.5, z: 0.4 },
        Ge3DPoint { x: 9.5, y: 10.0, z: 0.4 },
        Ge3DPoint { x: 11.0, y: 11.5, z: 0.4 },
    ]);
    let p = w.u(plane);
    p.home = Some(carrier);
    p.air_traffic_type = 2;
    p.command = EEUnitActionID::kActionTaxi;
    p.cx.is_clearance_granted = true;
    p.waypoints = vec![Ge3DPoint { x: 10.2, y: 10.7, z: 0.4 }];
    (w, carrier, plane)
}

#[test]
fn docked_needs_a_carrier_plane_taxiing_with_clearance_short_of_the_deck() {
    let sim_world = &mut crate::World::new();
    let (mut w, carrier, plane) = deck_world();
    let docked = |w: &mut World| {
        let route = w.air_route(plane, sim_world);
        crate::units::pm_air::docked(&mut w.ctx(), &route, sim_world).is_some()
    };
    assert!(docked(&mut w));
    w.u(plane).waypoints = vec![Ge3DPoint { x: 11.0, y: 11.5, z: 0.4 }];
    assert!(!docked(&mut w));
    // no tag list: the deck point is the carrier's position at height 1
    w.u(carrier).tags = None;
    w.u(plane).waypoints = vec![Ge3DPoint { x: 10.0, y: 10.0, z: 1.0 }];
    assert!(!docked(&mut w));
    w.u(plane).waypoints.clear();
    assert!(docked(&mut w));
    for (att, command, clearance) in [
        (1, EEUnitActionID::kActionTaxi, true),
        (2, EEUnitActionID::kActionContinueToBrake, true),
        (4, EEUnitActionID::kActionBrake, false),
    ] {
        let p = w.u(plane);
        p.air_traffic_type = att;
        p.command = command;
        p.cx.is_clearance_granted = clearance;
        assert!(!docked(&mut w));
    }
    let p = w.u(plane);
    p.air_traffic_type = 4;
    p.cx.is_clearance_granted = true;
    p.home = None;
    assert!(!docked(&mut w));
}

#[test]
fn aircraft_motion_uses_the_post_docking_pose_once() {
    let sim_world = &mut crate::World::new();
    let (mut host, _, plane) = deck_world();
    host.u(plane).cx.angular_velocity.yaw = 0.75;
    let start = host.aircraft_start(plane, true, sim_world);
    assert_eq!(start.command, EEUnitActionID::kActionTaxi);
    assert_eq!(start.yaw_rate, 0.75);
    assert_eq!(start.pose.m, host.u(plane).location.m);
    assert_ne!(start.pose.z(), 0.2);
    let turn = host.aircraft_start(plane, false, sim_world);
    assert_eq!(turn.pose.m, start.pose.m);
    assert_eq!(host.routed, [plane]);
}

#[test]
fn follow_carrier_places_the_plane_along_the_deck() {
    let sim_world = &mut crate::World::new();
    let (mut w, carrier, plane) = deck_world();
    let u = w.view_of(plane);
    let route = w.air_route(plane, sim_world);
    let tags = crate::units::pm_air::docked(&mut w.ctx(), &route, sim_world).unwrap();
    crate::units::pm_air::follow_carrier(&mut w.ctx(), u, &route, tags, sim_world);
    // the C++ statements: the walked distance, the deck's length less it, the carrier's axes at tag 0
    let here = Ge3DPoint { x: 10.5, y: 10.5, z: 0.2 };
    let next = Ge3DPoint { x: 10.2, y: 10.7, z: 0.4 };
    let start = Ge3DPoint { x: 9.0, y: 9.5, z: 0.4 };
    let deck = Ge3DPoint { x: 11.0, y: 11.5, z: 0.4 };
    let distance = start.distance_to(deck) - here.distance_to(next);
    let mut t = at(10.0, 10.0, 0.0, 0.5);
    t.m[0][3] = start.x;
    t.m[1][3] = start.y;
    t.m[2][3] = start.z;
    let p = t.apply_point(Ge3DPoint { x: 0.0, y: distance, z: 0.0 });
    let placed = w.u(plane).location;
    assert_eq!((placed.x(), placed.y(), placed.z()), (p.x, p.y, p.z));
    assert_eq!(w.u(plane).cx.orientation, at(0.0, 0.0, 0.0, 0.5).orientation());
    assert_eq!(w.routed, [plane]);
    // an empty or missing list: nothing
    w.u(carrier).tags = Some(Vec::new());
    let route = w.air_route(plane, sim_world);
    let tags = crate::units::pm_air::docked(&mut w.ctx(), &route, sim_world).unwrap();
    crate::units::pm_air::follow_carrier(&mut w.ctx(), u, &route, tags, sim_world);
    w.u(carrier).tags = None;
    let route = w.air_route(plane, sim_world);
    let tags = crate::units::pm_air::docked(&mut w.ctx(), &route, sim_world).unwrap();
    crate::units::pm_air::follow_carrier(&mut w.ctx(), u, &route, tags, sim_world);
    assert_eq!(w.routed.len(), 1);
}

#[test]
fn collision_walk_keeps_its_snapshot_when_a_gate_clears_the_list() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let source = w.add(ident(), 1.0);
    let a = w.add(ident(), 1.0);
    let b = w.add(ident(), 1.0);
    w.u(source).contacts = vec![b, a, b];
    w.gate_walk = Some((source, Vec::new()));
    let view = w.view_of(source);
    collide_base(&mut w.ctx(), Kind::Land, view, sim_world);
    assert!(w.u(source).contacts.is_empty());
    assert_eq!(w.gate_walk.unwrap().1, [b, a, b]);
}

#[test]
fn collision_motion_samples_live_fields_and_does_not_cache_contacts() {
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    let mut class = crate::world::UnitClass::new();
    class.fields.is_melee = true;
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_velocity = 3.;
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.complex.collision_radius = 0.75;
    unit.complex.velocity = 1.5;
    unit.physical_model.location.m[0][3] = 5.;
    let a = CollisionMotion::from_unit(&world, &unit, Some(&class));
    unit.complex.velocity = 0.;
    unit.complex.collision_state = 2;
    let b = CollisionMotion::from_unit(&world, &unit, None);
    assert_eq!((a.location.x(), a.radius, a.velocity, a.max_velocity), (5., 0.75, 1.5, 3.));
    assert!(a.melee && !b.melee);
    assert_eq!((b.velocity, b.state), (0., 2));
}

#[test]
fn contact_push_filters_workers_and_gates_but_direct_pushes_keep_the_selected_pair() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let mut peer = Box::new(crate::world::Unit::new(true));
    peer.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    peer.complex.is_citizen = true;
    peer.complex.goal_state = Some(goal);
    let (peer_key, other) = world.units_mut().insert(peer, false);
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mover = crate::units::unit_queries::UnitQueries { unit, class: None };
    let allowed = |world: &crate::World, source| PushInputs::read(mover.resolve(world), other, source).is_some();
    assert!(!allowed(&world, PushSource::Contact));
    assert!(allowed(&world, PushSource::Direct));
    let worker = &mut world.units_mut().get_mut(key).unwrap().complex;
    worker.is_citizen = true;
    worker.goal_state = Some(goal);
    assert!(allowed(&world, PushSource::Contact));

    let mut gate = crate::world::UnitClass::new();
    gate.fields.category = EEUnitCategory::kUnitCategoryGate;
    let gate_id = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(gate_id, gate);
    world.units_mut().get_mut(peer_key).unwrap().unit.unit_class = Some(gate_id);
    assert!(!allowed(&world, PushSource::Contact));
    assert!(allowed(&world, PushSource::Direct));
}

#[test]
fn a_contact_list_holds_any_number_of_contacts() {
    for count in [0, 1, 8, 9, 40] {
        let contacts: Vec<_> = (1..=count).map(UnitHandle::fixture).collect();
        assert_eq!(ContactList::from(&contacts[..])[..], contacts[..]);
    }
}

#[test]
fn a_walk_skips_small_units_out_of_reach_until_the_next_contact() {
    let mut world = crate::World::new();
    let mut add = |x: f32, radius: f32| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.collision_radius = radius;
        unit.physical_model.location.m[0][3] = x;
        world.units_mut().insert(unit, true)
    };
    let (own, _) = add(5., 0.5);
    let [(_, small), (moved, far), (gone, removed), (_, large)] =
        [add(5.4, 0.5), add(6., 0.5), add(9., 0.5), add(9., 1.)];
    let after = |world: &crate::World, contacts: &[UnitHandle]| {
        PushInputs::after_near_misses(world, world.units().get(own).unwrap(), contacts).to_vec()
    };
    assert_eq!(after(&world, &[far, removed, small, far]), [small, far]);
    assert_eq!(after(&world, &[far, large]), [large]);
    assert!(after(&world, &[far, far]).is_empty());
    // A pair that is gone, or that has come closer, is a contact again.
    world.units_mut().remove(gone);
    assert_eq!(after(&world, &[far, removed]), [removed]);
    world.units_mut().get_mut(moved).unwrap().physical_model.location.m[0][3] = 5.5;
    assert_eq!(after(&world, &[far]), [far]);
}

#[test]
fn push_inputs_track_the_last_waypoint_and_directional_relations() {
    let mut world = crate::World::new();
    let mine = crate::ids::PlayerId::new(1).unwrap();
    let theirs = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = 1;
    player.saved.enemies[2] = 1;
    world.set_player(mine, player);
    let mut other = Box::new(crate::world::Player::new());
    other.rts.player_id = 2;
    world.set_player(theirs, other);
    let mut unit = crate::world::Unit::new(true);
    unit.rts.player = Some(mine);
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([3., 4., 0.], [0.; 3]);
    let mut other = Box::new(crate::world::Unit::new(true));
    other.rts.player = Some(theirs);
    other.complex.velocity = 2.;
    let (key, peer) = world.units_mut().insert(other, true);
    let (actor, handle) = world.units_mut().insert(Box::new(unit), true);
    let mover = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let a = PushInputs::read(mover.resolve(&world), peer, PushSource::Contact).unwrap();
    assert!(!a.friendly);
    assert_eq!(a.final_waypoint.unwrap().x, 3.);
    world.player_mut(mine).unwrap().saved.enemies[2] = 0;
    world.units_mut().get_mut(key).unwrap().complex.velocity = 4.;
    world.units_mut().get_mut(actor).unwrap().waypoints.as_mut().unwrap().add([8., 5., 0.], [0.; 3]);
    let b = PushInputs::read(mover.resolve(&world), peer, PushSource::Contact).unwrap();
    assert_eq!((a.other.velocity, b.other.velocity), (2., 4.));
    assert!(b.friendly && b.final_waypoint.is_none());
}

#[test]
fn push_axes_are_mutated_together_and_unchanged_zero_keeps_its_sign() {
    let mut w = World::new();
    let obj = w.add(ident(), 0.5);
    let u = w.view_of(obj);
    w.u(obj).cx.push_velocity_x = 3.;
    w.u(obj).cx.push_velocity_y = -4.;
    add_push(&mut w.u(obj).cx, -2., 1.);
    assert_eq!((w.u(obj).cx.push_velocity_x, w.u(obj).cx.push_velocity_y), (1., -3.));
    w.u(obj).cx.push_velocity_x = -0.;
    clear_push(&mut w.u(u.obj).cx);
    assert_eq!(w.u(obj).cx.push_velocity_x.to_bits(), (-0.0f32).to_bits());
    assert_eq!(w.u(obj).cx.push_velocity_y, 0.);
}

#[test]
fn collision_rest_threshold_is_strict_for_mobile_units() {
    let mut cx = EeUnitsComplexUnitFields { push_velocity_x: -TURN_EPSILON, ..Default::default() };
    assert!(!linear_rest(&cx, 1.));
    assert!(linear_rest(&cx, 0.));
    cx.push_velocity_x *= 0.5;
    assert!(linear_rest(&cx, 1.));
    cx.velocity = 0.5;
    assert!(!linear_rest(&cx, 0.));
}

#[test]
fn step_snapshot_uses_the_selected_model_and_the_live_units_action() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.links.physics_model = Some(Kind::Naval);
    let selected = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.current_physics_action = 3;
    let (id, handle) = world.units_mut().insert(unit, false);
    let (kind, input) = StepInputs::for_class(&world, Some(selected), handle).unwrap();
    assert_eq!(kind, Kind::Naval);
    assert_eq!(input.action, 3);
    assert!(input.stationary);
    assert!(StepInputs::for_class(&world, None, handle).is_none());
    world.units_mut().remove(id);
    assert_eq!(StepInputs::for_class(&world, Some(selected), handle).unwrap().1.action, 0);
}

#[test]
fn collapse_publishes_each_transform_but_only_the_head_schedules_the_gate_parts() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (head, gate) = insert();
    let (middle, carrier) = insert();
    let (end, tail) = insert();
    world.units_mut().get_mut(head).unwrap().complex.next_part = Some(middle);
    world.units_mut().get_mut(middle).unwrap().complex.previous_part = Some(head);
    world.units_mut().get_mut(middle).unwrap().complex.next_part = Some(end);
    world.units_mut().get_mut(end).unwrap().complex.previous_part = Some(middle);
    let mut transform = GeTransformation::default();
    transform.m[2][3] = -0.25;
    assert_eq!(UnitStep::new(&mut world, gate, false).collapse(&transform, true), Some([Some(carrier), Some(tail)]));
    assert_eq!(UnitStep::new(&mut world, carrier, false).collapse(&transform, true), None);
    for id in [head, middle] {
        assert_eq!(world.units().get(id).unwrap().physical_model.location.m[2][3], -0.25);
    }
    world.units_mut().remove(middle);
    assert_eq!(UnitStep::new(&mut world, gate, false).collapse(&transform, true), None);
}

#[test]
fn boarding_reads_live_carrier_motion_and_applies_the_orientation_to_the_plane() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    carrier.complex.velocity = 2.125;
    carrier.physical_model.location.m[0][3] = 5.;
    let (id, handle) = world.units_mut().insert(carrier, true);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.complex.home_base = Some(id);
    plane.waypoints = Some(Box::default());
    plane.complex.is_clearance_granted = true;
    plane.physical_model.location.m[1][3] = 17.;
    let class = crate::ids::ClassId::new(4);
    plane.unit.unit_class = Some(class);
    let receiver = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (pid, object) = world.units_mut().insert(plane, true);
    let base = AirRoute::read(crate::units::unit_queries::UnitQueries { unit: object, class: None }.resolve(&world));
    assert!(base.clearance);
    assert_eq!(base.location.y(), 17.);
    assert_eq!((base.carrier, base.carrier_pose.x(), base.carrier_speed), (Some(handle), 5., 2.125));
    world.units_mut().remove(id);
    assert_eq!(
        AirRoute::read(crate::units::unit_queries::UnitQueries { unit: object, class: None }.resolve(&world)).carrier,
        None
    );
    let orientation = GeOrientation { yaw: 0.5, pitch: 0., roll: 0. };
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (tile, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(5, 0, Some(tile));
    world.install_map(map);
    let seed = world.gameplay_seed();
    let mut step = UnitStep::new(&mut world, object, false);
    assert_eq!(step.orient_on_deck(orientation), Some(receiver));
    step.drop_path();
    let to = crate::units::cls_carrier::dock_point(&base.carrier_pose, None);
    crate::units::cls_move::RouteEdit::Flight { from: None, to, snap: true }.install(&mut step);
    let plane = world.units().get(pid).unwrap();
    assert_eq!(plane.waypoints.as_deref().unwrap().locations()[0][0], 5.);
    assert_eq!(world.gameplay_seed(), seed);
    assert_eq!(world.units().get(pid).unwrap().complex.orientation.yaw, 0.5);
}

#[test]
fn docking_keeps_the_original_yaw_rate_but_reads_the_new_pose() {
    use crate::units::{step::UnitStep, unit_queries::UnitQueries};
    let mut world = crate::World::new();
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.complex.angular_velocity = GeOrientation { yaw: 1., pitch: 2., roll: 3. };
    plane.physical_model.location.m[2][3] = 6.;
    let (key, unit) = world.units_mut().insert(plane, false);
    let route = AirRoute::read(UnitQueries { unit, class: None }.resolve(&world));
    let plane = world.units_mut().get_mut(key).unwrap();
    plane.complex.angular_velocity.yaw = 4.;
    plane.physical_model.location.m[2][3] = 1.;
    let pose = UnitStep::for_tick(&mut world, unit).carrier_pose(false);
    let motion = MotionSample::read(&world, world.units().get(key).unwrap(), None);
    assert_eq!((route.yaw_rate, route.location.z()), (1., 6.));
    assert_eq!((motion.angular_velocity.yaw, motion.angular_velocity.pitch, pose.z()), (4., 2., 1.));
}

#[test]
fn carrier_scaling_keeps_animal_and_plane_altitude_rules_and_stopping_preserves_bank() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut c = crate::world::UnitClass::new();
    c.fields.air_traffic_type = 2;
    c.fields.cruise_altitude = 10.;
    w.unit_classes_mut().insert(class, c);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.scale = 4.;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.stats = Some(w.register_upgrade(stats));
    u.unit.unit_class = Some(class);
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (id, obj) = w.units_mut().insert(u, true);
    for (z, animal, expected) in [(5., true, 3.), (-5., false, 2.), (-5., true, 1.), (20., false, 4.)] {
        w.units_mut().get_mut(id).unwrap().physical_model.location.m[2][3] = z;
        let pose = UnitStep::new(&mut w, obj, false).carrier_pose(animal);
        assert_eq!(pose.z(), z);
        assert_eq!(w.units().get(id).unwrap().physical_model.scale, expected);
    }
    let facing = GeOrientation { yaw: 1., pitch: 2., roll: 3. };
    let cx = &mut w.units_mut().get_mut(id).unwrap().complex;
    cx.orientation = facing;
    cx.angular_velocity = facing;
    cx.velocity = -0.;
    stop_motion(cx);
    assert_eq!(cx.velocity.to_bits(), (-0_f32).to_bits());
    assert_eq!((cx.orientation.roll, cx.angular_velocity.pitch), (3., 0.));
}

#[test]
fn step_tile_uses_active_map_and_preserves_the_current_tile_exception() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(2);
    map.reset_grid(4);
    map.set_grid_slot(0, 0, Some(0));
    map.set_grid_slot(1, 0, Some(1));
    world.install_map(map);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.tile = Some(crate::ids::TilePos::new(0, 0));
    let (id, handle) = world.units_mut().insert(unit, false);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [0, 0]), StepTile::Current);
    assert_eq!(StepTile::read(&world, map, handle, [-1, 0]), StepTile::Missing);
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Blocked);
    let terrain = map.tile(1, 0).unwrap().terrain_type();
    let mut class = crate::world::UnitClass::new();
    class.fields.terrain_types[terrain.index()] = true;
    let cid = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(cid, class);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(cid);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Open(map.tile(1, 0).unwrap().ai_value()));
    world.map_mut().unwrap().rts.l195608 = 1;
    world.set_standalone_rate(2, 1.);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Blocked);
    assert_eq!(StepTile::read(&world, map, handle, [0, 0]), StepTile::Current);
}

#[test]
fn pushes_sample_the_post_move_radius_and_pause_for_shuffle_only_on_idle() {
    let mut cx = EeUnitsComplexUnitFields {
        current_physics_action: 5,
        angular_velocity: GeOrientation { yaw: 3., ..Default::default() },
        collision_radius: 0.5,
        ..Default::default()
    };
    let mut movement = PushMove { xy: [4., 5.], elapsed: 0.5, kind: PushKind::Submerged };
    movement.apply(&mut cx, false, 2.);
    assert_eq!((cx.angular_velocity.yaw, cx.collision_resolution_count), (3., 0.5));
    movement.kind = PushKind::Helicopter;
    movement.apply(&mut cx, false, 2.);
    assert_eq!((cx.angular_velocity.yaw, cx.collision_resolution_count), (0., 1.));
    movement.kind = PushKind::Base { time: 2., past_move: true, on_ground: true };
    cx.current_physics_action = 1;
    cx.animation = 7;
    assert_eq!(movement.apply(&mut cx, false, 0.), PushAnimation::Continue);
    assert_eq!(movement.apply(&mut cx, true, 0.), PushAnimation::StartShuffle);
    assert_eq!(cx.collision_resolution_count, 2.);
    cx.animation = 0xd;
    cx.is_animation_paused = true;
    assert_eq!(movement.apply(&mut cx, true, 0.), PushAnimation::Continue);
    assert!(!cx.is_animation_paused);
}

#[test]
fn collision_time_uses_post_animation_state_only_when_shuffle_started() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.collision_resolution_count = 2.25;
    unit.complex.animation_time = 91;
    unit.complex.is_animation_paused = true;
    let (id, handle) = world.units_mut().insert(unit, true);
    assert!(UnitStep::new(&mut world, handle, false).finish_push(false, 0.5, false).is_none());
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.is_animation_paused, cx.animation_time, cx.collision_resolution_count), (true, 91, 2.75));
    assert!(UnitStep::new(&mut world, handle, false).finish_push(true, 0.25, true).is_some());
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.is_animation_paused, cx.animation_time, cx.collision_resolution_count), (false, 0, 3.0));
}

#[test]
fn aircraft_checks_the_live_surface_after_a_splash_and_planes_ignore_space() {
    let mut contact = AircraftContact {
        at: Ge3DPoint::new(1., 2., -3.),
        plane: true,
        splash: true,
        death: true,
        decal: true,
        tile: Some(TileHandle::fixture(7)),
    };
    let water = EeUnitsPmTile { height: -2., terrain_type: TerrainType::LAND };
    assert_eq!(contact.resolve(water), SurfaceHit::Splash);
    contact.splash = false;
    assert_eq!(contact.resolve(water), SurfaceHit::Stop { death: false, decal: false });
    assert_eq!(contact.resolve(EeUnitsPmTile::default()), SurfaceHit::Stop { death: true, decal: true });
    let decal_only = AircraftContact { death: false, ..contact };
    assert_eq!(decal_only.resolve(EeUnitsPmTile::default()), SurfaceHit::Stop { death: false, decal: true });
    let space = EeUnitsPmTile { height: 0., terrain_type: TerrainType::SPACE };
    assert_eq!(contact.resolve(space), SurfaceHit::Clear);
    contact.plane = false;
    contact.decal = false;
    assert_eq!(contact.resolve(space), SurfaceHit::Stop { death: true, decal: false });
    contact.at.z = 0.;
    assert_eq!(contact.resolve(space), SurfaceHit::Clear);
}

#[test]
fn contact_push_reads_the_unit_after_collision_and_moves_once() {
    let sim_world = &mut crate::World::new();
    let mut host = World::new();
    let actor = host.add(ident(), 1.);
    let view = host.view_of(actor);
    let CollisionResume::Push(limit) = AfterMotion::Resolve.apply(&mut host.ctx(), Kind::Naval, view, sim_world) else {
        panic!("naval push")
    };
    assert!(matches!(limit, PushLimit::Maximum));
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.push_velocity_x = 2.;
    let (_, handle) = world.units_mut().insert(unit, false);
    let tick = EeUnitsPmTick::default();
    let push = crate::units::step::UnitStep::for_tick(&mut world, handle).push_motion(limit, &tick);
    assert_eq!(push.0.push_x, 2.);
    move_unit(&mut host.ctx(), Kind::Naval, view, push, sim_world);
    assert_eq!(host.notes.iter().filter(|note| note.0 == 4).count(), 1);
}

#[test]
fn after_motion_rechecks_the_unit_after_roll_delivery_without_repeating_the_roll() {
    let sim_world = &mut crate::World::new();
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.roll = 0.25;
    unit.complex.collision_resolution_count = 3.;
    unit.complex.is_collidable = 1;
    let (id, handle) = world.units_mut().insert(unit, false);
    let action = UnitStep::new(&mut world, handle, false).contacts(Some(0.025), true);
    assert!(matches!(action, AfterMotion::Roll { before: 0.25, .. }));
    let mut host = World::new();
    let actor = host.add(ident(), 1.);
    let view = host.view_of(actor);
    assert!(matches!(action.apply(&mut host.ctx(), Kind::Naval, view, sim_world), CollisionResume::Recheck));
    assert_eq!(host.notes.len(), 1);
    assert_eq!(host.notes[0].0, 3);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(cx.collision_resolution_count, 3.);
    cx.roll = 0.125;
    cx.velocity = 2.;
    assert_eq!(UnitStep::new(&mut world, handle, false).after_motion(None), AfterMotion::Resolve);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!((cx.collision_resolution_count, cx.roll), (3., 0.125));
    cx.is_collidable = 0;
    assert_eq!(UnitStep::new(&mut world, handle, false).after_motion(None), AfterMotion::Done);
    assert_eq!(world.units().get(id).unwrap().complex.collision_resolution_count, 0.);
}

#[test]
fn waypoint_leg_keeps_the_height_and_length_from_the_same_route() {
    let mut unit = crate::world::Unit::new(true);
    assert!(RouteLeg::read(&unit).is_none());
    unit.waypoints = Some(Box::default());
    assert!(RouteLeg::read(&unit).is_none());
    let route = unit.waypoints.as_mut().unwrap();
    route.add([3., 4., 0.], [0.; 3]);
    route.add([3., 4., 2.], [0.; 3]);
    let leg = RouteLeg::read(&unit).unwrap();
    unit.waypoints = None;
    assert_eq!((leg.count, leg.target.z, leg.remaining), (2, 0., 7.));
    assert!(RouteLeg::read(&unit).is_none());
}

#[test]
fn falling_aircraft_keep_their_own_fallback_tile_and_descent_off_map() {
    for (plane, expected) in [(Some(UnitHandle::fixture(9)), 9), (None, 7)] {
        let mut at = Ge3DPoint::new(-0.5, 0.25, -0.2);
        let fall = AircraftFall { plane, from: Ge3DPoint::new(0.25, 0.5, 0.1), moved: true };
        let on_map = |x, y| ((x, y) == (0, 0)).then(|| TileHandle::fixture(7));
        let tile = fall.resolve(&mut at, on_map, |obj| Some(TileHandle::fixture(obj.raw())));
        assert_eq!(tile, Some(TileHandle::fixture(expected)));
        assert_eq!((at.x, at.y, at.z), (0.25, 0.5, -0.2));
    }
}

#[test]
fn changing_rates_after_steering_preserves_heading() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let obj = w.add(ident(), 0.5);
    let u = w.view_of(obj);
    w.ctx().set_heading(u, 2., 3., 4., 5., sim_world);
    w.ctx().set_angular(u, 6., 7., 8., sim_world);
    let cx = &w.u(obj).cx;
    assert_eq!((cx.orientation.yaw, cx.orientation.pitch, cx.angular_velocity.roll), (4., 5., 8.));
}

#[test]
fn movement_uses_the_installed_sessions_tick_without_a_published_game() {
    let mut world = crate::World::new();
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 1234,
        ..world.saved_physics()
    });
    assert_eq!(EeUnitsPmTick::from_world(&world).game_time, 0);
    world.set_standalone_rate(4, 2.);
    let tick = EeUnitsPmTick::from_world(&world);
    assert_eq!(tick.game_time, 1234);
    assert_eq!(tick.tick_seconds, 0.5);
    assert_eq!(tick.ticks_per_second, 2.);
    assert_eq!(tick.tick_time, 500.);
}

#[test]
fn giving_up_stops_after_blocker_release_and_resets_collision_after_goal_clear() {
    use super::cu_transition::Pause;

    let mut world = crate::World::new();
    let (blocker, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let mut walker = Box::new(crate::world::Unit::new(true));
    walker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    walker.complex.blocking_unit = Some(blocker);
    walker.complex.collision_resolution_count = 5.;
    walker.complex.velocity = 3.;
    walker.complex.collision_state = 2;
    let (key, unit) = world.units_mut().insert(walker, true);
    let mut blocked = BlockerChange { unit, reason: Blocked::GiveUp, phase: BlockerPhase::Begin };
    let Continue(Pause::Release(last)) = blocked.advance(&mut world) else { panic!("missing last release") };
    assert_eq!(last.unit, Some(other));
    let row = &world.units().get(key).unwrap().complex;
    assert_eq!(row.blocking_unit, Some(blocker));
    assert_eq!((row.collision_resolution_count, row.velocity), (5., 3.));
    assert!(matches!(blocked.advance(&mut world), Continue(Pause::Call(BlockerCall::ClearGoals))));
    let row = &world.units().get(key).unwrap().complex;
    assert_eq!(row.blocking_unit, None);
    assert_eq!(
        (row.collision_resolution_count, row.velocity, row.collision_state, row.current_physics_action),
        (0., 0., 2, 6)
    );
    assert!(matches!(blocked.advance(&mut world), Break(Some(action)) if action == EEUnitActionID::kActionIdle));
    assert_eq!(world.units().get(key).unwrap().complex.collision_state, 0);
}

#[test]
fn ships_resume_after_a_blocker_with_the_current_motion_and_queued_outputs() {
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.physical_model.location = ident();
    actor.complex.collision_radius = 1.;
    actor.complex.velocity = 1.;
    actor.complex.collision_state = 2;
    let (key, u) = world.units_mut().insert(actor, true);
    let mut peer = Box::new(crate::world::Unit::new(true));
    peer.physical_model.location = at(0.625, 0.5, 0., 0.);
    peer.complex.collision_radius = 1.;
    let (_, o) = world.units_mut().insert(peer, true);
    let pair = Contact { u, o, tick: EeUnitsPmTick { game_time: 40, ..Default::default() } };
    let inspect =
        |source| PushInputs::read(super::unit_queries::UnitQueries { unit: u, class: None }.resolve(&world), o, source);
    // Outside the ground corridor but inside the wider naval corridor.
    assert!(matches!(pair.prepare(ContactStage::Moving(Kind::Land), inspect), Break(ContactResult::Done(false))));
    let Break(ContactResult::Block(Blocked::GiveUp, next)) = pair.prepare(ContactStage::Moving(Kind::Naval), inspect)
    else {
        panic!("naval contact did not give up")
    };
    assert_eq!(world.units().get(key).unwrap().complex.velocity, 1.);
    // The callback stopped the mover. Standalone worlds retain their outputs.
    world.units_mut().get_mut(key).unwrap().complex.velocity = 0.;
    world.request_replant(7);
    let Continue(edit) = pair.prepare(ContactStage::Yield(next), |_| panic!("retried contact")) else {
        panic!("missing yield")
    };
    let units =
        [u, o].map(|unit| crate::units::rec::UnitRef { id: world.units().id_of_handle(unit), handle: Some(unit) });
    let mut contact = ContactUnits { world: &mut world, pair: units };
    assert!(matches!(pair.apply(&mut contact, edit), ContactResult::Done(true)));
    let cx = &world.units().get(key).unwrap().complex;
    assert_eq!((cx.push_velocity_x, cx.push_velocity_y, cx.push_immune_until), (TURN_EPSILON, TURN_EPSILON, 5040));
    assert!(world.has_outputs());
}

#[test]
fn equal_ground_contacts_break_a_route_tie_by_unit_id_before_pushing_the_peer() {
    let sim_world = &mut crate::World::new();
    let mut world = World::new();
    let mut across = at(-0.5, 0.5, 0., 0.);
    across.m[0][1] = 1.;
    across.m[1][1] = 0.;
    let peer = world.add(across, 1.);
    let actor = world.add(ident(), 1.);
    world.u(actor).cx.velocity = 2.;
    world.u(actor).cx.collision_resolution_count = 11.;
    world.u(peer).cx.velocity = 1.;
    let own = world.view_of(actor);
    let other = world.view_of(peer);
    assert!(!push_moving(&mut world.ctx(), Kind::Land, own, other, sim_world));
    let row = &world.u(actor).cx;
    assert_eq!((row.velocity, row.collision_resolution_count), (0.5, 0.));
    assert_eq!(world.u(peer).cx.push_velocity_x, -1.5);
}

#[test]
fn melee_contact_resamples_speed_and_attack_target_after_aiming() {
    let sim_world = &mut crate::World::new();
    let mut world = World::new();
    let u = world.add(ident(), 1.);
    let o = world.add(at(0., 0.5, 0., 0.), 1.);
    world.u(u).cx.velocity = 1.;
    world.u(u).class.is_melee = 1;
    world.u(o).goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
    world.u(o).cx.reload_timer = 1;
    let pair = Contact { u, o, tick: world.tick };
    let ContactResult::Aim(geometry) = world.resolve_contact(pair, ContactStage::Direct, sim_world) else {
        panic!("missing melee aim")
    };
    assert_eq!(world.u(o).cx.push_velocity_y, 0.);
    world.u(u).cx.velocity = 3.;
    world.u(u).goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
    world.u(u).attack = Some(o);
    let result =
        world.resolve_contact(pair, ContactStage::Melee(geometry, Some(Ge3DPoint::new(0., 1., 0.))), sim_world);
    assert!(matches!(result, ContactResult::Done(false)));
    assert!((world.u(u).cx.push_velocity_y + 6.).abs() < 0.001);
    assert_eq!(world.u(o).cx.push_velocity_y, 0.75 * 0.25);
}

#[test]
fn routing_land_slide_does_not_blame_a_blocker_from_the_diagonal() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 6, 0, 6);
    let a = w.add(at(2.98, 2.98, 0., 0.), 0.5);
    let b = w.add(at(3.5, 3.5, 0., 0.), 0.5);
    w.tiles.get_mut(&(3, 3)).unwrap().1.push(b);
    w.blocked.push(b);
    w.tiles.get_mut(&(2, 3)).unwrap().0 = TerrainType::DEEP_WATER;
    w.u(a).waypoints.push(Ge3DPoint::new(2.5, 3.5, 0.));
    let actor = w.view_of(a);
    let mut io = Ge3DPoint::new(3.02, 3.02, 0.);
    let mv = GeVector { x: 0.04, y: 0.04, z: 0. };
    assert!(clip_step(&mut w.ctx(), Kind::Land, actor, mv, &mut io, &mut sim));
    assert_eq!(w.u(a).blocking, None);
    assert!(io.x > 3. && io.y < 3.);
}

#[test]
fn routing_land_corner_does_not_mark_a_passable_occupant_as_blocking() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 6, 0, 6);
    let a = w.add(at(2.98, 2.98, 0., 0.), 0.5);
    let friend = w.add(at(3.5, 3.5, 0., 0.), 0.5);
    w.tiles.get_mut(&(3, 3)).unwrap().1.push(friend);
    for tile in [(2, 3), (3, 2)] {
        let wall = w.add(at(tile.0 as f32, tile.1 as f32, 0., 0.), 0.5);
        w.tiles.get_mut(&tile).unwrap().1.push(wall);
        w.blocked.push(wall);
    }
    w.u(a).waypoints.push(Ge3DPoint::new(3.5, 3.5, 0.));
    let actor = w.view_of(a);
    let mut io = Ge3DPoint::new(3.02, 3.02, 0.);
    assert!(!clip_step(&mut w.ctx(), Kind::Land, actor, GeVector { x: 0.04, y: 0.04, z: 0. }, &mut io, &mut sim));
    assert_eq!(w.u(a).blocking, None);
    assert!(io.x < 3. && io.y < 3.);
}

// Advance a fleet along supplied lanes. The fixture owns tile
// membership and waypoint consumption, the models handle steering and pushes.
fn fleet_tick(w: &mut World, sim: &mut crate::World, kind: Kind, ships: &[UnitHandle]) {
    w.tick.game_time += 25;
    for &id in ships {
        w.u(id).goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        if kind == Kind::Spaceship {
            w.u(id).cx.current_physics_order = TurnOrder::Ahead;
        }
        let ship = w.view_of(id);
        step0(&mut w.ctx(), kind, ship, sim);
    }
    for &id in ships {
        let ship = w.view_of(id);
        let here = position(&w.u(id).location);
        let contacts = ships
            .iter()
            .copied()
            .filter(|&peer| peer != id && here.distance_to_squared(position(&w.u(peer).location)) < 4.)
            .collect();
        w.u(id).contacts = contacts;
        collide_base(&mut w.ctx(), kind, ship, sim);
    }
    for &id in ships {
        let ship = w.view_of(id);
        let tick = w.tick;
        let u = w.u(id);
        let push = crate::units::motion::push(
            u.cx.push_velocity_x,
            u.cx.push_velocity_y,
            tick.collision_period,
            u.stats.max_velocity,
            tick.tick_seconds,
            u.location.x(),
            u.location.y(),
        );
        move_unit(&mut w.ctx(), kind, ship, (Default::default(), push), sim);
        let u = w.u(id);
        u.rts.tile_xy = Some([u.location.x().floor() as _, u.location.y().floor() as _]);
        if u.cx.has_arrived && !u.waypoints.is_empty() {
            u.waypoints.remove(0);
            u.cx.has_arrived = false;
        }
    }
}

#[test]
fn routing_fleet_convoy_does_not_push_the_follower_into_the_leader() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for reverse in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(0, 32, 0, 32);
            let rear = w.add(at(10., 5., 0., 0.), 1.);
            let front = w.add(at(10., 6.25, 0., 0.), 1.);
            let ships = if reverse { [front, rear] } else { [rear, front] };
            for id in ships {
                let u = w.u(id);
                u.cx.velocity = 2.;
                u.arrived_within = 0.25;
                u.waypoints.push(Ge3DPoint::new(10., u.location.y() + 8., 0.));
            }
            for tick in 0..320 {
                fleet_tick(&mut w, &mut sim, kind, &ships);
                let gap = w.u(front).location.y() - w.u(rear).location.y();
                assert!(gap >= 1., "tick {tick}, reversed {reverse}, gap {gap}");
            }
            assert!(ships.iter().all(|&id| w.u(id).waypoints.is_empty()));
        }
    }
}

#[test]
fn routing_fleet_turn_keeps_parallel_lanes_and_reaches_each_slot() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let mut ships = Vec::new();
        for lane in 0..3 {
            let offset = lane as f32 * 1.25;
            let id = w.add(at(6. + offset, 6. - offset, 0., 0.), 1.);
            let u = w.u(id);
            u.arrived_within = 0.4;
            u.waypoints =
                vec![Ge3DPoint::new(6. + offset, 13. - offset, 0.), Ge3DPoint::new(15. + offset, 13. - offset, 0.)];
            ships.push(id);
        }
        for tick in 0..640 {
            fleet_tick(&mut w, &mut sim, kind, &ships);
            for pair in ships.windows(2) {
                let a = position(&w.u(pair[0]).location);
                let b = position(&w.u(pair[1]).location);
                assert!(b.x > a.x && b.y < a.y && a.distance_to_squared(b) >= 1., "tick {tick}: {a:?} {b:?}");
            }
        }
        assert!(ships.iter().all(|&id| w.u(id).waypoints.is_empty()));
    }
}

#[test]
fn routing_fleet_slows_behind_a_teammate_and_resumes_when_clear() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let rear = w.add(at(10., 5., 0., 0.), 1.);
        let front = w.add(at(10., 6.5, 0., 0.), 1.);
        for id in [front, rear] {
            w.u(id).waypoints.push(Ge3DPoint::new(10., 24., 0.));
            w.u(id).cx.velocity = 2.;
        }
        w.u(front).stats.max_velocity = 1.;
        w.u(front).cx.velocity = 1.;
        for tick in 0..80 {
            fleet_tick(&mut w, &mut sim, kind, &[rear, front]);
            let gap = w.u(front).location.y() - w.u(rear).location.y();
            assert!((1. ..=1.51).contains(&gap), "tick {tick}: gap {gap}");
            assert!(w.u(rear).cx.velocity <= 1.);
        }
        w.u(front).stats.max_velocity = 2.;
        for _ in 0..60 {
            fleet_tick(&mut w, &mut sim, kind, &[rear, front]);
        }
        assert!(w.u(rear).cx.velocity > 1.9);
    }
}

#[test]
fn routing_fleet_close_turn_reaches_distinct_slots_without_swapping_sides() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let left = w.add(at(8., 5., 0., 0.), 1.);
        let right = w.add(at(9.1, 5., 0., 0.), 1.);
        for (id, x, y) in [(left, 8., 12.1), (right, 9.1, 11.)] {
            let u = w.u(id);
            u.arrived_within = 0.4;
            u.waypoints = vec![Ge3DPoint::new(x, y, 0.), Ge3DPoint::new(18., y, 0.)];
        }
        for tick in 0..640 {
            fleet_tick(&mut w, &mut sim, kind, &[left, right]);
            let a = position(&w.u(left).location);
            let b = position(&w.u(right).location);
            assert!(b.x - a.x + a.y - b.y > 0. && a.distance_to_squared(b) >= 1., "tick {tick}: {a:?} {b:?}");
        }
        for id in [left, right] {
            assert!(w.u(id).waypoints.is_empty(), "ship {id}: {:?}", position(&w.u(id).location));
        }
    }
}

#[test]
fn routing_friendly_ships_pass_head_on_without_losing_their_orders() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for reverse in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(0, 32, 0, 32);
            let a = w.add(at(12., 8., 0., 0.), 1.);
            let b = w.add(at(12., 16., 0., PI), 1.);
            for (id, y) in [(a, 20.), (b, 4.)] {
                w.u(id).waypoints.push(Ge3DPoint::new(12., y, 0.));
                w.u(id).arrived_within = 0.35;
            }
            let order = if reverse { [a, b] } else { [b, a] };
            for tick in 0..440 {
                fleet_tick(&mut w, &mut sim, kind, &order);
                let pa = position(&w.u(a).location);
                let pb = position(&w.u(b).location);
                assert!(pa.distance_to_squared(pb) >= 1., "tick {tick} {pa:?} {pb:?}");
            }
            assert!(w.u(a).location.y() > 19.5 && w.u(b).location.y() < 4.5);
            assert!(w.u(a).waypoints.is_empty() && w.u(b).waypoints.is_empty());
        }
    }
}

#[test]
fn routing_ship_passes_a_stopped_friendly_without_pushing_it() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let a = w.add(at(10., 5., 0., 0.), 1.);
        let b = w.add(at(10., 8., 0., 0.), 1.);
        w.u(a).waypoints.push(Ge3DPoint::new(10., 13., 0.));
        w.u(a).arrived_within = 0.35;
        for tick in 0..340 {
            fleet_tick(&mut w, &mut sim, kind, &[a, b]);
            let pa = position(&w.u(a).location);
            let pb = position(&w.u(b).location);
            assert_eq!((pb.x, pb.y), (10., 8.));
            assert!(pa.distance_to_squared(pb) >= 1., "tick {tick} {pa:?} {pb:?}");
        }
        assert!(w.u(a).location.y() > 12.5 && w.u(a).waypoints.is_empty());
    }
}

#[test]
fn routing_blocked_wait_survives_rest_only_while_moving_on_a_route() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([3., 4., 0.], [0.; 3]);
    unit.complex.collision_state = 1;
    unit.complex.current_physics_action = 0;
    unit.complex.collision_resolution_count = 1200.;
    unit.complex.is_collidable = 1;
    let (id, h) = w.units_mut().insert(unit, false);
    UnitStep::new(&mut w, h, false).after_motion(None);
    assert_eq!(w.units().get(id).unwrap().complex.collision_resolution_count, 1200.);
    w.units_mut().get_mut(id).unwrap().waypoints = None;
    UnitStep::new(&mut w, h, false).after_motion(None);
    assert_eq!(w.units().get(id).unwrap().complex.collision_resolution_count, 0.);
}

#[test]
fn routing_submarines_pass_on_opposite_sides_in_a_head_on_contact() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    let a = w.add(at(10., 8., -1., 0.), 1.);
    let b = w.add(at(10., 9.4, -1., PI), 1.);
    for id in [a, b] {
        w.u(id).goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        w.u(id).cx.velocity = 0.65;
    }
    let (first, second) = (w.view_of(a), w.view_of(b));
    assert!(!push_moving(&mut w.ctx(), Kind::SubmergedNaval, first, second, &mut sim));
    assert!(!push_moving(&mut w.ctx(), Kind::SubmergedNaval, second, first, &mut sim));
    assert!(w.u(a).cx.push_velocity_x * w.u(b).cx.push_velocity_x < 0.);
    for id in [a, b] {
        assert!(w.u(id).cx.push_velocity_y.abs() < 0.001);
        assert!(w.u(id).cx.velocity > 0.);
    }
}

#[test]
fn routing_prolonged_naval_clipping_counts_full_ticks_after_the_initial_slide() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 5, 0, 5);
        let actor = w.add(at(1.5, 1.5, 0., 0.), 0.5);
        w.tiles.get_mut(&(2, 1)).unwrap().0 = TerrainType::DEEP_WATER;
        let view = w.view_of(actor);
        w.u(actor).cx.collision_resolution_count = 500.;
        for _ in 0..40 {
            let mut io = Ge3DPoint::new(2.5, 1.5, 0.);
            clip_step(&mut w.ctx(), kind, view, GeVector { x: 1., y: 0., z: 0. }, &mut io, &mut sim);
            assert_eq!(io.x, 1.5);
        }
        assert_eq!(w.u(actor).cx.collision_resolution_count, 1500.);
    }
}

#[test]
fn routing_friendly_ship_pass_charges_one_tick_even_when_pinned() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for pinned in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(if pinned { 10 } else { 0 }, 20, 0, 20);
            let ship = w.add(at(10.01, 5., 0., 0.), 1.);
            let near = w.add(at(10.35, 5.8, 0., 0.), 1.);
            let far = w.add(at(10.35, 6.85, 0., 0.), 1.);
            w.u(ship).cx.velocity = 1.;
            w.u(ship).cx.collision_resolution_count = 500.;
            w.u(ship).waypoints.push(Ge3DPoint::new(10.01, 12., 0.));
            fleet_tick(&mut w, &mut sim, kind, &[ship, near, far]);
            assert_eq!(w.u(ship).location.x() < 10., !pinned);
            assert_eq!(w.u(ship).cx.collision_resolution_count, 525.);
        }
    }
}
