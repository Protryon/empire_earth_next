//! What a movement step reads: the unit, its class, its tile, its targets, and what they give.

use super::*;

/// A physics model's kind (its `gPhysicsModels[]` index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Kind {
    Land,
    Airplane,
    Helicopter,
    Hovercraft,
    Naval,
    SubmergedNaval,
    Projectile,
    Missile,
    Building,
    SeaAnimal,
    AirAnimal,
    Spaceship,
}

impl Kind {
    pub fn from_index(index: i32) -> Option<Kind> {
        MODELS.get(index as usize).copied()
    }

    /// The submarine's bodies (`EEPMSeaAnimal` derives from `EEPMSubmergedNaval`).
    pub(crate) fn is_submerged(self) -> bool {
        matches!(self, Kind::SubmergedNaval | Kind::SeaAnimal)
    }
}

/// A complex unit handle.
#[derive(Clone, Copy, Debug)]
pub struct EeUnitsPmUnit {
    /// the unit's handle
    pub obj: UnitHandle,
}

/// Clock, collision settings and movement constants for one simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmTick {
    /// `tick_seconds`, `ticks_per_game_second`, `GetTickTime()` (the tick in game ms, a float)
    pub tick_seconds: f32,
    pub ticks_per_second: f32,
    pub tick_time: f32,
    /// `game_time`
    pub game_time: i32,
    /// Session collision interval and flags.
    pub collision_period: u32,
    pub detection_flags: u32,
    /// `gPhysicsModelsF` (world table entry 79: the trample's minimum squared distance), `kHeightEpsilon`
    pub trample_min: f32,
    pub height_epsilon: f32,
}

/// The route's command and yaw precede any carrier move. Its pose and
/// scale belong to the aircraft that survives the tile and dock callbacks.
#[derive(Clone, Copy, Default)]
pub struct AircraftStart {
    pub command: EEUnitActionID,
    pub yaw_rate: f32,
    pub pose: GeTransformation,
}

impl AircraftStart {
    pub(in crate::units) fn from_route(route: &AirRoute) -> Self {
        Self { command: route.command, yaw_rate: route.yaw_rate, ..Self::default() }
    }
}

/// One aircraft and the home base linked at the time of a docking or speed decision.
#[derive(Default)]
pub struct AirRoute {
    pub carrier: Option<UnitHandle>,
    pub carrier_pose: GeTransformation,
    pub carrier_speed: f32,
    pub yaw_rate: f32,
    pub location: GeTransformation,
    pub traffic: i32,
    pub command: EEUnitActionID,
    pub clearance: bool,
    pub waypoints: i32,
    pub next: Ge3DPoint,
    pub max_velocity: f32,
}

impl AirRoute {
    pub(in crate::units) fn read(target: super::super::unit_queries::Target<'_>) -> Self {
        let Some(u) = target.unit() else { return Self::default() };
        let world = target.world;
        let class = u.unit.unit_class.and_then(|id| world.class(id));
        let carrier = u.complex.home_base.and_then(|home| world.units().get(home));
        let view = target.view();
        let path = u.waypoints.as_deref();
        Self {
            carrier: carrier.and_then(crate::world::Unit::key),
            carrier_pose: carrier.map_or_else(GeTransformation::default, |c| c.physical_model.location),
            carrier_speed: carrier.map_or(0., |c| c.complex.velocity),
            yaw_rate: u.complex.angular_velocity.yaw,
            location: u.physical_model.location,
            traffic: class.map_or(0, |c| c.fields.air_traffic_type),
            command: view.as_ref().map_or(EEUnitActionID::kActionInvalid, |u| u.command_type()),
            clearance: u.complex.is_clearance_granted,
            waypoints: path.map_or(0, |p| p.len() as i32),
            next: path.and_then(|p| p.front()).map_or_else(Ge3DPoint::default, |wp| {
                let [x, y, z] = wp.location;
                Ge3DPoint { x, y, z }
            }),
            max_velocity: view.and_then(|u| u.stats()).map_or(0., |s| s.upgrade().fields.max_velocity),
        }
    }
}

/// A unit class's values the models read (`EEUnitClass`'s getters and members; the three effects: set or not).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmClass {
    pub category: EEUnitCategory,
    pub unit_type: ClassId,
    pub tile_size: i32,
    pub pitches_with_terrain: u8,
    pub rolls_with_terrain: u8,
    pub fires_broadside: u8,
    pub is_melee: u8,
    pub has_splash_effect: u8,
    pub has_death_effect: u8,
    pub has_shell_hole_effect: u8,
    /// `GetCruiseAltitude()`, `slope_speed_penalty`, `GetBobPitch()`, `GetBobHeight()`, `GetScale()`, `max_velocity`
    /// (`GetMaxVelocity()`), `max_roll`, `inner_collision_sphere`, `GetFacingOffset()`, `GetAngularAcceleration()`,
    /// `GetMaxAngularVelocity()`
    pub cruise_altitude: f32,
    pub slope_penalty: f32,
    pub bob_pitch: f32,
    pub bob_height: f32,
    pub scale: f32,
    pub max_velocity: f32,
    pub max_roll: f32,
    pub inner_collision_sphere: f32,
    pub facing_offset: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
}

/// A unit's statistics (`stats`: `EEUnitClassUpgrade`'s getters).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmStats {
    pub max_velocity: f32,
    pub acceleration: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
    pub scale: f32,
}

/// A tile's values (`RTSTile`'s; zeros for no tile).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmTile {
    pub terrain_type: TerrainType,
    pub height: f32,
}

/// Falling planes keep the unit's tile when sinking or moving off-map.
/// Helicopters use the tile under their starting pose instead.
pub struct AircraftFall {
    pub plane: Option<UnitHandle>,
    pub from: Ge3DPoint,
    pub moved: bool,
}

impl AircraftFall {
    pub(in crate::units) fn resolve(
        &self,
        at: &mut Ge3DPoint,
        mut tile: impl FnMut(i32, i32) -> Option<TileHandle>,
        unit_tile: impl FnOnce(UnitHandle) -> Option<TileHandle>,
    ) -> Option<TileHandle> {
        if self.moved {
            let dest = tile(floor(at.x), floor(at.y));
            if dest.is_some() {
                return dest;
            }
            at.x = self.from.x;
            at.y = self.from.y;
        }
        match self.plane {
            Some(obj) => unit_tile(obj),
            None => tile(floor(self.from.x), floor(self.from.y)),
        }
    }
}

/// The landing model decides when the aircraft crosses sea level. The
/// surface and velocity must then be resolved together on the live map.
#[derive(Clone, Copy, Debug, Default)]
pub struct AircraftContact {
    pub tile: Option<TileHandle>,
    pub at: Ge3DPoint,
    pub plane: bool,
    pub splash: bool,
    pub death: bool,
    pub decal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::units) enum SurfaceHit {
    Clear,
    Splash,
    Stop { death: bool, decal: bool },
}

impl AircraftContact {
    pub(in crate::units) fn resolve(self, tile: EeUnitsPmTile) -> SurfaceHit {
        if self.splash && tile.height < 0. {
            return SurfaceHit::Splash;
        }
        if self.at.z < tile.height && (!self.plane || tile.terrain_type != TerrainType::SPACE) {
            return SurfaceHit::Stop { death: tile.height >= 0. && self.death, decal: tile.height >= 0. && self.decal };
        }
        SurfaceHit::Clear
    }
}

/// A clipping attempt reads the position, terrain permissions and map
/// edge together. Each retry uses the updated coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepTile {
    #[default]
    Missing,
    Current,
    Blocked,
    Open(i8),
}

impl StepTile {
    pub(in crate::units) fn read(
        world: &crate::World,
        map: &crate::world::Map,
        obj: UnitHandle,
        [x, y]: [i32; 2],
    ) -> Self {
        let Some(tile) = map.tile(i64::from(x), i64::from(y)) else { return Self::Missing };
        let Some(unit) = world.units().get_by_handle(obj) else { return Self::Blocked };
        if unit.rts.tile.and_then(|pos| map.tile_at_pos(pos)).is_some_and(|old| old.key() == tile.key()) {
            return Self::Current;
        }
        let Some(class) = unit.unit.unit_class.and_then(|id| world.class(id)) else { return Self::Blocked };
        let stats = world.upgrade(unit.unit.stats);
        if !crate::units::cls_answers::can_move_on_terrain(&class.fields, stats.map(|s| &s.fields), tile.terrain_type())
            || crate::units::rec::MapSource::Order
                .select(world)
                .is_some_and(|selected| crate::terrain::ground::is_edge_tile(&selected.rts, x, y))
        {
            return Self::Blocked;
        }
        Self::Open(tile.ai_value())
    }
}

/// Land units use their cruise altitude while swimming. Descending aircraft
/// always test against the mesh itself.
pub enum GroundSurface {
    Land { unit: UnitHandle, cruise_altitude: f32 },
    Mesh,
}

/// A motion decision uses one generation of the pose and waypoint list.
#[derive(Clone, Copy)]
pub struct RouteLeg {
    pub location: GeTransformation,
    pub target: Ge3DPoint,
    pub count: i32,
    pub remaining: f32,
}

impl RouteLeg {
    pub(in crate::units) fn read(unit: &crate::world::Unit) -> Option<Self> {
        let path = unit.waypoints.as_deref()?;
        let ([x, y, z], remaining) = path.path_start()?;
        Some(Self {
            location: unit.physical_model.location,
            target: Ge3DPoint::new(x, y, z),
            count: path.len() as i32,
            remaining,
        })
    }
}

/// A carrier's animated deck and the start of the taxi path in world space.
pub struct CarrierDeck {
    pub deck: Ge3DPoint,
    pub start: Option<Ge3DPoint>,
}

/// Braking needs the linked model to decide between turning and spinning down.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TurnSource {
    Direction { facing: bool },
    Braking,
}

impl TurnSource {
    pub(in crate::units) fn facing(self) -> bool {
        !matches!(self, Self::Direction { facing: false })
    }
}

#[derive(Default)]
pub struct TurnSample {
    pub input: EeUnitsTurnIn,
    pub location: GeTransformation,
    pub has_parts: bool,
}

/// Steady turns use individual statistics, even in a group moving together.
#[derive(Clone, Copy, Debug, Default)]
pub struct SteadyTurnInputs {
    pub accel: f32,
    pub max: f32,
    pub rate: f32,
    pub order: TurnOrder,
    pub command: EEUnitActionID,
    pub location: GeTransformation,
}

/// Values used to decide how two contacting units push one another.
/// Sample each contact independently, after gate and citizen callbacks.
#[derive(Clone, Copy, Debug, Default)]
pub struct CollisionMotion {
    pub location: GeTransformation,
    pub radius: f32,
    pub velocity: f32,
    pub state: u16,
    pub immune_until: u32,
    pub max_velocity: f32,
    pub melee: bool,
    pub goal_kind: Option<EEUnitGoalKind>,
}

/// Turning follows the complex unit's position or the plain target's tile centre.
#[derive(Clone, Copy, Debug, Default)]
pub struct AttackTarget {
    pub unit: Option<UnitHandle>,
    pub point: Ge3DPoint,
    pub complex: bool,
    pub planet: bool,
}

impl AttackTarget {
    pub(in crate::units) fn read(world: &crate::World, unit: Option<UnitHandle>) -> Self {
        if let Some((_, body)) = crate::world::unit::UnitKey::ComplexOf(unit).resolve(world) {
            let t = &body.physical_model.location;
            let planet = body
                .unit
                .unit_class
                .and_then(|id| world.class(id))
                .is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryPlanetSpaceship);
            return Self { unit, point: Ge3DPoint::new(t.x(), t.y(), 0.), complex: true, planet };
        }
        let (x, y) = super::super::rec::unit_in(world, unit).map_or((0, 0), |u| u.rts.tile_or_far().into());
        Self { unit, point: Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, 0.), ..Default::default() }
    }
}

/// A location callback is needed only for turns without a direct target
/// and for melee pushes against another attacker.
#[derive(Clone, Copy)]
pub enum MotionAim {
    Inspect,
    Turn { with_tile: bool, calamity: bool },
    Melee,
    AfterClear,
}

/// One goal generation supplies both the kind and its linked target.
/// Location handlers that can reenter still run after the read.
#[derive(Clone, Copy, Default)]
pub struct MotionGoal {
    pub kind: Option<EEUnitGoalKind>,
    pub attack: AttackTarget,
    pub heal: Option<Ge3DPoint>,
    pub facing: Option<(f32, f32)>,
    pub work_target: Option<UnitHandle>,
    pub location: Ge3DPoint,
    pub wood: bool,
}

impl MotionGoal {
    pub(in crate::units) fn location_action(&self, aim: MotionAim) -> Option<super::super::rust_goal::GoalAction> {
        use super::super::rust_goal::GoalAction;
        match aim {
            MotionAim::Turn { with_tile, calamity } => {
                if self.attack.unit.is_some() && (self.attack.complex || with_tile) {
                    None
                } else if calamity && self.kind == Some(EEUnitGoalKind::kGoalCastCalamity) {
                    Some(GoalAction::CalamityTargetLocation)
                } else {
                    self.heal.is_none().then_some(GoalAction::Location)
                }
            }
            MotionAim::Melee if self.kind == Some(EEUnitGoalKind::kGoalAttackUnit) => Some(GoalAction::Location),
            _ => None,
        }
    }

    pub(in crate::units) fn read(
        target: super::super::unit_queries::Target<'_>,
        aim: MotionAim,
    ) -> (Self, Option<super::super::goal_obj::GoalCall>) {
        let link = target.current_goal();
        let mut goal = Self::linked(&target, &link);
        if matches!(aim, MotionAim::AfterClear)
            && goal.kind == Some(EEUnitGoalKind::kGoalGather)
            && goal.work_target.is_some()
        {
            goal.wood = crate::world::UnitView::from_world_handle(target.world, goal.work_target)
                .is_some_and(|u| u.resource_type() == ResourceType::WOOD);
        }
        let call = match goal.location_action(aim).filter(|_| link.id.is_some()) {
            Some(super::super::rust_goal::GoalAction::Location) => match link.stored_location() {
                Some([x, y, z]) => {
                    goal.location = Ge3DPoint::new(x, y, z);
                    None
                }
                None => Some(link.prepare(super::super::rust_goal::GoalAction::Location)),
            },
            Some(action) => Some(link.prepare(action)),
            None => None,
        };
        (goal, call)
    }
    fn linked(target: &super::super::unit_queries::Target<'_>, goal: &super::super::goal_obj::GoalLink<'_>) -> Self {
        use crate::unit_ids::EEUnitGoalKind;
        use crate::world::GoalKind;
        let Some(record) = goal.record else { return Self::default() };
        let mut out = Self { kind: Some(record.kind), ..Self::default() };
        match &record.state {
            GoalKind::AttackUnit(attack) if record.kind == EEUnitGoalKind::kGoalAttackUnit => {
                out.attack = AttackTarget::read(target.world, attack.target);
            }
            GoalKind::Heal(heal) if goal.is_kind(EEUnitGoalKind::kGoalHealUnit) && heal.target.is_some() => {
                let pose = super::super::rec::unit_in(target.world, heal.target)
                    .map(|u| u.physical_model.location)
                    .unwrap_or_default();
                out.heal = Some(Ge3DPoint::new(pose.x(), pose.y(), 0.));
            }
            GoalKind::Gather(_) if record.kind == EEUnitGoalKind::kGoalGather => {
                out.work_target = goal.gather_resource()
            }
            GoalKind::Build(build) if record.kind == EEUnitGoalKind::kGoalBuildRepair => {
                out.work_target = build.target()
            }
            _ => {}
        }
        if record.kind == EEUnitGoalKind::kGoalLocation || goal.is_kind(EEUnitGoalKind::kGoalHealUnit) {
            out.facing =
                goal.movement().map(|movement| (movement.yaw, target.unit().map_or(0., |u| u.complex.velocity)));
        }
        out
    }
}

/// Only living, collidable bodies participate in air and underwater pushes.
/// Domain and category come from the tile occupant, radius from its body.
#[derive(Clone, Copy, Debug)]
pub struct CollisionCandidate {
    pub body: UnitHandle,
    pub category: EEUnitCategory,
    pub flies: bool,
    pub radius: f32,
}

impl CollisionCandidate {
    pub(in crate::units) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: Option<&crate::world::UnitClass>,
    ) -> Option<Self> {
        let body = world.units().get(unit.unit.complex_unit?)?;
        if body.complex.is_collidable == 0 || body.unit.hit_points <= 0 {
            return None;
        }
        let class = class?;
        Some(Self {
            body: body.key()?,
            category: class.fields.category,
            flies: super::super::cls_dispatch::flies_over(class.fields.category, class.fields.domains),
            radius: body.unit.unit_class.and_then(|id| world.class(id)).map_or(0., |c| c.fields.inner_collision_sphere),
        })
    }
}

/// A contact walk filters gates and workers. A direct push
/// has already selected the pair.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PushSource {
    Contact,
    Direct,
}

/// Read both participants after any preceding push. Their motion, final
/// waypoint and player relationship must describe the same pair.
#[derive(Clone, Copy, Debug, Default)]
pub struct PushInputs {
    pub other_reloading: bool,
    pub motion: CollisionMotion,
    pub other: CollisionMotion,
    pub final_waypoint: Option<Ge3DPoint>,
    pub friendly: bool,
}

impl PushInputs {
    /// Whether the contact ends without an effect: a small peer can only be pushed, and only when it overlaps.
    fn near_miss(own: &crate::world::Unit, peer: &crate::world::Unit) -> bool {
        let [radius, other_radius] = [own, peer].map(|u| u.complex.collision_radius);
        let [at, other_at] = [own, peer].map(|u| &u.physical_model.location);
        other_radius < MINIMUM_SPEED && Overlap::apart(at, other_at, (other_radius + radius) * 0.5)
    }

    /// The contacts of `own` from the first one that is not a near miss. Most of a walk's contacts are near misses.
    pub(in crate::units) fn after_near_misses<'c>(
        world: &crate::World,
        own: &crate::world::Unit,
        contacts: &'c [UnitHandle],
    ) -> &'c [UnitHandle] {
        let units = world.units();
        let near = |&peer: &UnitHandle| units.get_by_handle(peer).is_some_and(|peer| Self::near_miss(own, peer));
        &contacts[contacts.iter().take_while(|&peer| near(peer)).count()..]
    }

    /// Small soldiers can push a neighbour long after it reached the right
    /// place. Let the last ranks file through the first ones only where the
    /// two final slots leave room for both units.
    fn crossing_line_slots(
        world: &crate::World,
        own: &crate::world::Unit,
        peer: &crate::world::Unit,
        spacing: f32,
    ) -> bool {
        use crate::formations::{preset, units::formation_fields_in, Preset};
        use crate::world::GoalKind;
        let Some(group_id) = own.complex.active_group else { return false };
        if own.rts.player != peer.rts.player
            || own.unit.unit_class != peer.unit.unit_class
            || peer.complex.collision_radius >= MINIMUM_SPEED
            || Self::near_miss(own, peer)
            || !own.rts.player.and_then(|id| world.player(id)).is_some_and(|p| p.is_human())
        {
            return false;
        }
        let Some(group) = world.groups().get(group_id) else { return false };
        let Some(formation) = group.formation else { return false };
        let formation = formation_fields_in(world, formation);
        if !matches!(preset(formation.kind), Preset::Line(..))
            || !matches!(world.goals().kind_state(group.goal), Some(GoalKind::Location(_)))
        {
            return false;
        }
        let destination = |u: &crate::world::Unit| match world.goals().kind_state(u.complex.goal_state) {
            Some(GoalKind::Location(g)) if !g.auto_waypoint && g.group_path_state != 0 => Some(g.location),
            _ => None,
        };
        let Some(goal) = destination(own) else { return false };
        let distance = |u: &crate::world::Unit, target: [f32; 3]| {
            let at = &u.physical_model.location;
            let (dx, dy) = (at.x() - target[0], at.y() - target[1]);
            dx * dx + dy * dy
        };
        let reach = (own.complex.collision_radius + peer.complex.collision_radius) * 0.5;
        let other_goal = if peer.complex.active_group == Some(group_id) {
            let Some(other) = destination(peer) else { return false };
            let near = reach * 2.;
            if distance(own, goal).min(distance(peer, other)) > near * near {
                return false;
            }
            other
        } else {
            // Arriving removes a member from its active group. Its slot
            // number survives. Accept it only at that slot of this line.
            if peer.complex.active_group.is_some() || peer.complex.goal_state.is_some() {
                return false;
            }
            let Some(other) = formation.human_line_slot(peer.complex.formation_slot, spacing) else { return false };
            let tolerance = reach * 0.25;
            if distance(peer, other) > tolerance * tolerance {
                return false;
            }
            other
        };
        let (dx, dy) = (goal[0] - other_goal[0], goal[1] - other_goal[1]);
        dx * dx + dy * dy >= reach * reach
    }

    fn contact_allowed(
        mover: &super::super::unit_queries::Target<'_>,
        peer: &super::super::unit_queries::Target<'_>,
    ) -> bool {
        let mut allowed = true;
        if peer.unit().is_some_and(|u| u.complex.is_citizen) {
            let goal = MotionGoal::linked(peer, &peer.current_goal());
            if matches!(goal.kind, Some(EEUnitGoalKind::kGoalGather | EEUnitGoalKind::kGoalBuildRepair)) {
                allowed = mover.unit().is_some_and(|u| u.complex.is_citizen) && {
                    let own = MotionGoal::linked(mover, &mover.current_goal());
                    own.kind == goal.kind && own.work_target == goal.work_target
                };
            }
        }
        let Some(class) = peer.unit().and_then(|u| peer.world.class(u.unit.unit_class?)) else { return allowed };
        if class.fields.category == EEUnitCategory::kUnitCategoryLand {
            if let (Some(own), Some(other)) = (mover.unit(), peer.unit()) {
                if Self::crossing_line_slots(mover.world, own, other, class.fields.outer_collision_sphere) {
                    return false;
                }
            }
        }
        if class.fields.category != EEUnitCategory::kUnitCategoryGate {
            return allowed;
        }
        let gate = super::super::cls_condition::class_kinds(&class.fields).is(super::super::kinds::ClassKinds::GATE);
        !gate || peer.view().is_some_and(|view| view.command_type() == EEUnitActionID::kActionClosed)
    }

    pub(in crate::units) fn read(
        mover: super::super::unit_queries::Target<'_>,
        other: impl Into<UnitRef>,
        source: PushSource,
    ) -> Option<Self> {
        let world = mover.world;
        let peer = super::super::unit_queries::UnitQueries { unit: other.into(), class: None }.resolve(world);
        if source == PushSource::Contact && !Self::contact_allowed(&mover, &peer) {
            return None;
        }
        let motion = |unit: &crate::world::Unit| {
            CollisionMotion::from_unit(world, unit, unit.unit.unit_class.and_then(|id| world.class(id)))
        };
        let other = peer.unit().map(motion).unwrap_or_default();
        let other_reloading = peer.unit().is_some_and(|u| u.complex.reload_timer != 0);
        let Some(unit) = mover.unit() else { return Some(Self { other, ..Self::default() }) };
        let mine = unit.rts.player;
        let theirs = peer.unit().and_then(|u| u.rts.player);
        let friendly = mine == theirs
            || mine
                .and_then(|id| world.player(id))
                .zip(theirs.and_then(|id| world.player(id)))
                .is_some_and(|(me, them)| me.saved.enemies.get(them.player_id().index()) == Some(&0));
        let final_waypoint = unit
            .waypoints
            .as_deref()
            .filter(|p| p.len() == 1)
            .and_then(|p| p.path_start())
            .map(|([x, y, z], _)| Ge3DPoint::new(x, y, z));
        Some(Self { motion: motion(unit), other, final_waypoint, friendly, other_reloading })
    }
}

/// Velocity and acceleration limits along a linear or angular axis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rates {
    pub accel: f32,
    pub max: f32,
    pub inverse_accel: f32,
}

/// Sample speed, group limits and class modifiers together for a movement decision.
/// A callback may change the active group before the next decision.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionSample {
    pub angular_velocity: GeOrientation,
    pub speed: f32,
    pub linear: Rates,
    pub angular: Rates,
    pub pitches: bool,
    pub rolls: bool,
    pub max_roll: f32,
    pub slope_penalty: f32,
}

impl MotionSample {
    /// The linear values shared by the speed decision and the acceleration step.
    pub(in crate::units) fn acceleration_input(&self) -> EeUnitsSpeedIn {
        EeUnitsSpeedIn { speed: self.speed, max_speed: self.linear.max, accel: self.linear.accel, ..Default::default() }
    }

    pub(in crate::units) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: Option<&crate::world::UnitClass>,
    ) -> Self {
        let rates = crate::units::pm_flight::rates_in(world, unit);
        Self {
            angular_velocity: unit.complex.angular_velocity,
            speed: unit.complex.velocity,
            linear: rates.linear,
            angular: rates.angular,
            pitches: class.is_some_and(|class| class.fields.pitches_with_terrain),
            rolls: class.is_some_and(|class| class.fields.rolls_with_terrain),
            max_roll: class.map_or(0., |class| class.fields.max_roll),
            slope_penalty: class.map_or(0., |class| class.fields.slope_speed_penalty),
        }
    }
}

impl CollisionMotion {
    pub(in crate::units) fn from_unit(
        w: &crate::World,
        u: &crate::world::Unit,
        cls: Option<&crate::world::UnitClass>,
    ) -> Self {
        let cx = &u.complex;
        let max_velocity = crate::units::pm_flight::rates_in(w, u).linear.max;
        Self {
            location: u.physical_model.location,
            radius: cx.collision_radius,
            velocity: cx.velocity,
            state: cx.collision_state,
            immune_until: cx.push_immune_until,
            max_velocity,
            melee: cls.is_some_and(|c| c.fields.is_melee),
            goal_kind: w.goals().kind(cx.goal_state),
        }
    }
}

/// Dispatch-only facts, sampled before a step begins. A moving step or
/// any bob callback invalidates the initial collision state.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepInputs {
    pub action: u32,
    pub stationary: bool,
    pub alive: bool,
    pub after_step_pending: bool,
}

impl StepInputs {
    /// Class dispatch can specify an override. Resolve that exact class in the
    /// same world as the unit and leave the unit's own class untouched.
    pub(in crate::units) fn for_class(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: impl Into<UnitRef>,
    ) -> Option<(Kind, Self)> {
        let kind = world.unit_classes().by_handle(class)?.links.physics_model?;
        let input = unit.into().get_in(world.units()).map(Self::from_unit).unwrap_or_default();
        Some((kind, input))
    }

    pub(in crate::units) fn from_unit(u: &crate::world::Unit) -> Self {
        let cx = &u.complex;
        let action = cx.current_physics_action;
        Self {
            action,
            stationary: action == 3 && cx.velocity == 0. && cx.angular_velocity.yaw == 0.,
            alive: u.unit.hit_points > 0,
            after_step_pending: cx.roll != 0.
                || cx.collision_resolution_count != 0.
                || (cx.is_collidable != 0 && !u.contacts().is_empty()),
        }
    }
}
