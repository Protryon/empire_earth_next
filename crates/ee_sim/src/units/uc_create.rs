//! Unit creation, placement, launch and death. Allocation precedes the class
//! callback. The pending list takes ownership before the caller releases its reference.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod farms;
mod shots;

use crate::combat::captured::FormulaTrace;
use crate::combat::launch::{launch, launch_index, EeCombatLaunchIn, EeCombatLaunchOut, LaunchKind};
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{Domains, EEUnitCategory};
#[cfg(not(test))]
use crate::units::eu_more::UnitRecords;
use crate::units::uc_body::*;
use crate::units::uc_produce::*;
use crate::units::unit_queries::UnitQueries;
use crate::world::graphic_effects::GraphicEffectId;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};
use ee_base::math::um::{floor, um_arctan2};
use ee_data::known;
use std::f32::consts::{FRAC_PI_2, PI};

#[cfg(not(test))]
pub(super) use farms::farm_type_in;
#[cfg(not(test))]
use farms::plant_grid;
#[cfg(test)]
use farms::replant_farm;
pub use farms::FarmHost;
pub(crate) use farms::FarmPlot;
pub(super) use shots::Projectile;
#[cfg(test)]
use shots::{
    chained_launch, position_shot_in, ArmResult, ArmStage, Arming, ShotCall, ShotPass, ShotPlacement, ShotStage,
};
pub use shots::{launch_from_turret, launch_shot, LaunchSource, Shot, SpecialShot};

/// Construction inputs read together. Re-read after callbacks such as UnitCreated.
#[derive(Default, Clone, Copy)]
pub struct ClassProfile {
    pub handle: Option<UnitClassHandle>,
    pub land_building: bool,
    pub projectile: Option<UnitClassHandle>,
    pub complex: i32,
    pub category: EEUnitCategory,
    pub family: FamilyId,
    pub tile_size: i32,
    pub weight: i32,
    pub traffic: i32,
    pub cruise: f32,
    pub horse: bool,
    pub special_attack: bool,
    pub physics: bool,
    pub unit_type: ClassId,
    pub orbits_planet: bool,
    pub domains: Domains,
    pub pitch: bool,
    pub roll: bool,
    pub goal_queues: u32,
    pub attached_effect: Option<GraphicEffectId>,
    pub creation_effect: Option<GraphicEffectId>,
    pub death_effect: Option<GraphicEffectId>,
}

impl ClassProfile {
    pub fn in_world(world: &crate::World, class: impl Into<super::rec::ClassRef>) -> Option<Self> {
        let record = class.into().resolve(world)?;
        Some(Self::from_class(record, world.unit_classes()))
    }
    #[cfg(test)]
    pub(crate) fn read(class: impl Into<super::rec::ClassRef>) -> Option<Self> {
        let key = class.into();
        (super::unit_queries::UnitQueries { unit: None::<UnitHandle>, class: None })
            .inspect_target(|target| Self::in_world(target.world, key))
    }
    pub(super) fn from_class(record: &crate::world::UnitClass, classes: &crate::world::UnitClassTable) -> Self {
        let k = &record.fields;
        Self {
            handle: Some(record.as_handle()),
            land_building: k.is_land_building_class,
            projectile: record.links.projectile_class.and_then(|id| classes.get(id)).map(|k| k.as_handle()),
            complex: k.is_complex,
            category: k.category,
            family: k.family,
            tile_size: k.tile_size,
            weight: k.weight,
            traffic: k.air_traffic_type,
            cruise: k.cruise_altitude,
            horse: k.is_horse,
            special_attack: k.has_special_attack,
            physics: record.links.physics_model.is_some(),
            unit_type: k.unit_type,
            orbits_planet: k.has_role(ee_data::unit_roles::Role::OrbitsPlanet),
            domains: k.domains,
            pitch: k.pitches_with_terrain,
            roll: k.rolls_with_terrain,
            goal_queues: crate::units::cls_answers::num_goal_queues(k) as u32,
            attached_effect: record.links.attached_effect,
            creation_effect: record.links.creation_effect,
            death_effect: record.links.death_effect,
        }
    }
    pub(super) fn needs_transform(self) -> bool {
        self.complex != 0 || self.unit_type == known::unit::PATHPOINT
    }

    pub(super) fn reaches_planet(self) -> bool {
        self.domains.has(Domains::AIR) || self.orbits_planet
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    Tile { tile: [i32; 2], initialize: bool },
    Complex { matrix: [[f32; 4]; 4], queues: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CreationEvent {
    ComplexCreated(Option<UnitHandle>),
    Publish(Publication),
    Settle {
        complex: Option<UnitHandle>,
        orientation: Option<GeOrientation>,
    },
    UnitMedia {
        unit: Option<UnitHandle>,
        foundation: bool,
    },
    #[cfg(test)]
    Attach {
        unit: Option<UnitHandle>,
        effect: GraphicEffectId,
        keep: bool,
    },
    Release(Option<UnitHandle>),
}

/// A pending-only creation is counted immediately. Placed units are counted
/// later, after any runway callbacks and the attached effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Publication {
    Pending {
        player: Option<PlayerHandle>,
        unit: Option<UnitHandle>,
    },
    Place {
        player: Option<PlayerHandle>,
        unit: Option<UnitHandle>,
        creator: Option<UnitHandle>,
        complex: Option<UnitHandle>,
        foundation: bool,
        keep: bool,
    },
    Count {
        unlisted: Option<Option<UnitHandle>>,
    },
}

struct Airport {
    plan: crate::units::cls_level::RunwayPlan,
    player: i32,
    foundation: bool,
    unit: Option<UnitHandle>,
    keep: bool,
}

impl Publication {
    fn publish(self, world: &mut crate::World, class: Option<UnitClassHandle>) -> Option<Airport> {
        let unlisted = match self {
            Self::Pending { player, unit } => {
                add_pending(world, player, unit, None);
                None
            }
            Self::Count { unlisted } => unlisted,
            Self::Place { player, unit, creator, complex, foundation, keep } => {
                add_pending(world, player, unit, Some(creator));
                let record = world.unit_classes().by_handle(class)?;
                if record.fields.unit_type == known::unit::B_AIRPORT {
                    let player = world.player_by_handle(player)?.raw_id() as i32;
                    let plan = crate::units::cls_level::prepare_runways(world, class, complex);
                    return Some(Airport { plan, player, foundation, unit, keep });
                }
                let effect = record.links.attached_effect;
                if effect.is_some() {
                    use crate::world::effects::{EffectPlace, EffectRequest};
                    world.emit_effect(EffectRequest {
                        graphic_effect: effect,
                        place: EffectPlace::Unit { unit, keeps_unit: keep, tag_point: 0, goal_index: 0 },
                    });
                }
                return None;
            }
        };
        if let Some(c) = world.unit_classes_mut().by_handle_mut(class) {
            c.fields.num_units += 1;
        }
        if let Some(unit) = unlisted.flatten() {
            crate::units::us_fill::insert(world, unit, None);
        }
        None
    }
}

/// Each queue owns its own holder. Publish both before any class callback.
fn add_pending(
    world: &mut crate::World,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    place_after: Option<Option<UnitHandle>>,
) {
    let lists =
        world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
    lists.pending.extend(unit);
    if let Some(id) = world.units().id_of_handle(unit) {
        world.units_mut().add_holder(id);
    }
    if let Some(creator) = place_after {
        crate::units::placement::Change::Queue(creator).apply_in(world, unit);
    }
}

#[cfg(not(test))]
impl CreationEvent {
    pub(super) fn apply(
        self,
        host: &mut crate::units::uc_body::game::SessionGame<'_>,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) {
        let records = &mut host.records;
        use crate::units::{cu_fwd_view, uck_dispatch::game::unit_created};
        match self {
            Self::ComplexCreated(unit) => {
                unit_created(host, class, unit, sim_world);
            }
            Self::Publish(publication) => {
                let Some(Airport { plan, player, foundation, unit, keep }) =
                    records.records(|world| publication.publish(world, class), sim_world)
                else {
                    return;
                };
                plan.create(
                    &mut crate::units::cls_host::ClsGame::new(records.owner),
                    i64::from(player),
                    foundation,
                    sim_world,
                );
                // Creating runways can change the airport's class effects.
                let effect = host.class_profile(class, sim_world).attached_effect;
                if let Some(effect) = effect {
                    host.attach_effect(unit, effect, keep, sim_world);
                }
            }
            // UnitCreated can replace the class. Re-read it before assigning
            // the planet and applying tile orientation.
            Self::Settle { complex, orientation } => {
                records.records(|world| settle_complex(world, class, complex, orientation), sim_world)
            }
            Self::UnitMedia { unit, foundation } => {
                if let Some(unit) = unit {
                    crate::units::unit_calls::game::install_model(records.owner, unit, foundation, sim_world)
                }
            }
            Self::Release(unit) => cu_fwd_view::release_unit_ref_in(records.owner, unit, sim_world),
        }
    }
}

/// `EE_COMBAT_TAG('C', 'B', 'L', 'S')`, `EE_COMBAT_TAG('C', 'B', 'L', 'T')`
/// `EE_COMBAT_TAG('C', 'B', 'L', 'S')`: the first letter in the low byte
const TAG_CBLS: u64 = u32::from_le_bytes(*b"CBLS") as u64;
const TAG_CBLT: u64 = u32::from_le_bytes(*b"CBLT") as u64;
/// the wall pieces' yaws (`kWallRotations`)
const WALL_ROTATIONS: [f32; 4] = [0.0, PI, -FRAC_PI_2, FRAC_PI_2];
/// `3.1415927f` (the created unit's yaw)
const YAW_PI: f32 = PI;

/// Owned per launch. Nested model queries cannot overwrite an earlier transform.
#[derive(Default)]
pub struct TagChain {
    pub point: [f32; 3],
    pub transforms: Vec<[f32; 16]>,
}

impl TagChain {
    /// Apply each transform separately, from the tagged part to its root.
    pub fn offset(&self) -> ee_base::math::types::Ge3DPoint {
        let [x, y, z] = self.point;
        let local = ee_base::math::types::Ge3DPoint::new(x, y, z);
        self.transforms.iter().fold(local, |point, rows| unflatten(rows).apply_point(point))
    }
}

/// Turret geometry can be refreshed during model access. Read the transform,
/// upgrade and angle together after selecting the part.
pub struct TurretLaunch {
    pub chain: Option<TagChain>,
    pub location: GeTransformation,
    pub scale: f32,
    pub yaw: f32,
    pub trace: FormulaTrace,
}

impl TurretLaunch {
    pub(super) fn into_source(self) -> LaunchSource {
        LaunchSource {
            input: EeCombatLaunchIn {
                kind: LaunchKind::Turret,
                location: flatten(&self.location),
                scale: self.scale,
                yaw: self.yaw,
                ..Default::default()
            },
            chain: self.chain,
            trace: self.trace,
        }
    }

    fn read(world: &crate::World, unit: Option<UnitHandle>, part: usize) -> (GeTransformation, f32, f32) {
        let target = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
        let Some(u) = target.unit() else { return (GeTransformation::IDENTITY, 0., 0.) };
        (u.physical_model.location, target.stats().map_or(0., |s| s.scale), u.complex.turret_angles[part])
    }
}

/// The unit utilities' Rust these bodies call (their FFI functions, as the C++ called them) and the launch chain.
pub trait UcCreateRust: UcHost {
    /// Resolve the model points and launcher fields from the same unit generation.
    fn prepare_launch(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        prefer_turret: bool,
        sim_world: &mut crate::World,
    ) -> LaunchSource;
    #[cfg(test)]
    fn inherit_motion(
        &mut self,
        unit: Option<UnitHandle>,
        shot: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
}

/// The unit and class passed to a group of related operations.
pub(crate) struct UnitContext<'h, H: UcHost + ?Sized> {
    pub(crate) h: &'h mut H,
    pub(crate) class: Option<UnitClassHandle>,
    pub(crate) unit: Option<UnitHandle>,
}

fn set_position(t: &mut GeTransformation, p: [f32; 3]) {
    t.m[0][3] = p[0];
    t.m[1][3] = p[1];
    t.m[2][3] = p[2];
}

fn position(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

fn is_building_category(category: EEUnitCategory) -> bool {
    category == EEUnitCategory::kUnitCategoryBuilding
        || category == EEUnitCategory::kUnitCategoryMiningBuilding
        || category == EEUnitCategory::kUnitCategoryGate
        || category == EEUnitCategory::kUnitCategoryFortress
}

/// `CreateUnitAtTile`'s and `CreateUnitAtPoint`'s body: a unit of `class` for `player` at `point` (tile `x`, `y`)
/// with `heading`, grounded and levelled on `map` when one is given, queued in the player's pending units.
#[allow(clippy::too_many_arguments)]
pub fn create_at_point<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    point: [f32; 3],
    x: i64,
    y: i64,
    map: Option<crate::ids::MapHandle>,
    heading: f32,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let kind = h.class_profile(class, sim_world);
    let unit = place_pending_unit(h, (class, kind), player, point, [x, y], map, heading, sim_world);
    h.created(class, CreationEvent::Release(unit), sim_world);
    unit
}

/// The caller resolved this class together with its placement profile.
/// Profile reads following game callbacks still use the current class.
/// The caller must release the creator reference after the pending list takes its holder.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_pending_unit<H: PlacementHost + ?Sized>(
    h: &mut H,
    (class, kind): (Option<UnitClassHandle>, ClassProfile),
    player: Option<PlayerHandle>,
    point: [f32; 3],
    [x, y]: [i64; 2],
    map: Option<crate::ids::MapHandle>,
    heading: f32,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let unit;
    if !kind.needs_transform() {
        unit = h.allocate_unit(
            class,
            player,
            Placement::Tile { tile: [x as i32, y as i32], initialize: map.is_some() },
            sim_world,
        );
    } else {
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, point);
        if map.is_some() {
            let mut ground = point;
            h.ground_location(class, map, &mut ground, sim_world);
            set_position(&mut t, ground);
            if !is_building_category(kind.category) {
                orient(h, kind, &mut t, map, heading, sim_world);
            }
        }
        let goal_count =
            if kind.pitch || kind.roll { h.class_profile(class, sim_world).goal_queues } else { kind.goal_queues };
        if map.is_some() {
            let mut f = [t.m[2][3], 0.0, 0.0, 0.0];
            h.level_ground(class, map, [x as i32, y as i32], &mut f[0], sim_world);
            t.m[2][3] = f[0];
        }
        let complex = h.allocate_unit(class, player, Placement::Complex { matrix: t.m, queues: goal_count }, sim_world);
        unit = complex;
        if map.is_some() {
            h.created(class, CreationEvent::ComplexCreated(complex), sim_world);
        }
    }
    h.created(class, CreationEvent::Publish(Publication::Pending { player, unit }), sim_world);
    unit
}

/// A unit's yaw `heading` with the terrain's pitch and roll where the class follows them; the pitch and roll
fn orient<H: UcHost + ?Sized>(
    h: &mut H,
    kind: ClassProfile,
    t: &mut GeTransformation,
    map: Option<crate::ids::MapHandle>,
    heading: f32,
    sim_world: &crate::World,
) -> (f32, f32) {
    let mut pitch = 0.0f32;
    let mut roll = 0.0f32;
    t.set_orientation(RotationOrder::Ypr, heading, 0.0, 0.0);
    if kind.pitch {
        pitch = h.terrain_tilt(map, t, crate::terrain::ground::SlopeAxis::Pitch, sim_world);
    }
    if kind.roll {
        roll = h.terrain_tilt(map, t, crate::terrain::ground::SlopeAxis::Roll, sim_world);
    }
    t.set_orientation(RotationOrder::Ypr, heading, pitch, roll);
    (pitch, roll)
}

fn settle_complex(
    world: &mut crate::World,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    orientation: Option<GeOrientation>,
) {
    if ClassProfile::in_world(world, class).is_some_and(ClassProfile::reaches_planet) {
        if let Some(id) = world.units().id_of_handle(unit) {
            super::uu_cloak::assign_planet(world, id);
        }
    }
    if let Some(orientation) = orientation {
        UnitEdit::Orientation(orientation).apply_in(world, unit);
    }
}

enum CreatedAt {
    Matrix,
    Tile(GeOrientation),
}

/// Matrix placement retains the unit for its attached effect. Tile
/// placement supplies its own orientation before requesting media.
#[allow(clippy::too_many_arguments)]
fn add_created<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    foundation: bool,
    creator: Option<UnitHandle>,
    site: CreatedAt,
    sim_world: &mut crate::World,
) {
    let (orientation, keep) = match site {
        CreatedAt::Matrix => (None, true),
        CreatedAt::Tile(angles) => (Some(angles), false),
    };
    if complex.is_some() {
        h.created(class, CreationEvent::Settle { complex, orientation }, sim_world);
    }
    h.created(class, CreationEvent::UnitMedia { unit, foundation }, sim_world);
    h.created(
        class,
        CreationEvent::Publish(Publication::Place { player, unit, creator, complex, foundation, keep }),
        sim_world,
    );
}

/// `BaseCreateUnitAt(transformation, player, foundation, creator)`: a unit of the class at a transformation for a
/// player, added to the world (an airport gets its runways).
pub fn base_create_unit_at<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    transformation: [[f32; 4]; 4],
    player_id: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let placement = h.placement_world(class, player_id as usize, PlacementSite::Matrix, sim_world);
    create_placed(h, class, GeTransformation { m: transformation }, placement, foundation, creator, sim_world)
}

pub(super) fn create_placed<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    mut t: GeTransformation,
    placement: PlacementWorld,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let mut complex = None;
    let player = placement.player;
    let unit;
    let kind = placement.profile;
    if kind.complex != 1 && kind.unit_type != known::unit::PATHPOINT {
        let x = floor(t.m[0][3]);
        let y = floor(t.m[1][3]);
        unit = h.allocate_unit(class, player, Placement::Tile { tile: [x, y], initialize: true }, sim_world);
    } else {
        let id = kind.goal_queues;
        let x = floor(t.m[0][3]);
        let y = floor(t.m[1][3]);
        let map = placement.map;
        let mut f = [t.m[2][3], 0.0, 0.0, 0.0];
        h.level_ground(class, map, [x, y], &mut f[0], sim_world);
        t.m[2][3] = f[0];
        complex = h.allocate_unit(class, player, Placement::Complex { matrix: t.m, queues: id }, sim_world);
        unit = complex;
        h.created(class, CreationEvent::ComplexCreated(complex), sim_world);
    }
    add_created(h, class, player, unit, complex, foundation, creator, CreatedAt::Matrix, sim_world);
    h.created(class, CreationEvent::Publish(Publication::Count { unlisted: None }), sim_world);
    h.created(class, CreationEvent::Release(unit), sim_world);
    unit
}

/// `BaseCreateUnit(x, y, player, foundation, creator)`: a unit of the class at a tile for a player (yaw pi), added
/// to the world (an airport gets its runways).
#[allow(clippy::too_many_arguments)]
pub fn base_create_unit<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    x: i64,
    y: i64,
    player_id: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let mut point = [x as i32 as f32, y as i32 as f32, 0.0f32];
    let mut complex = None;
    let mut orientation = GeOrientation { yaw: YAW_PI, ..Default::default() };
    if x != -10000 && y != -10000 {
        point[0] += 0.5;
        point[1] += 0.5;
    }
    let placement = h.placement_world(class, player_id as usize, PlacementSite::TileCenter(&mut point), sim_world);
    let player = placement.player;
    let map = placement.map;
    let unit;
    let kind = placement.profile;
    if !kind.needs_transform() {
        unit =
            h.allocate_unit(class, player, Placement::Tile { tile: [x as i32, y as i32], initialize: true }, sim_world);
    } else {
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, point);
        if !is_building_category(kind.category) {
            (orientation.pitch, orientation.roll) = orient(h, kind, &mut t, map, YAW_PI, sim_world);
        }
        let goal_count =
            if kind.pitch || kind.roll { h.class_profile(class, sim_world).goal_queues } else { kind.goal_queues };
        let mut f = [t.m[2][3], 0.0, 0.0, 0.0];
        h.level_ground(class, None, [x as i32, y as i32], &mut f[0], sim_world);
        t.m[2][3] = f[0];
        complex = h.allocate_unit(class, player, Placement::Complex { matrix: t.m, queues: goal_count }, sim_world);
        unit = complex;
        h.created(class, CreationEvent::ComplexCreated(complex), sim_world);
    }
    add_created(h, class, player, unit, complex, foundation, creator, CreatedAt::Tile(orientation), sim_world);
    h.created(class, CreationEvent::Publish(Publication::Count { unlisted: Some(unit) }), sim_world);
    h.created(class, CreationEvent::Release(unit), sim_world);
    unit
}

pub struct RemainsSite {
    pub class: UnitClassHandle,
    pub transform: GeTransformation,
    pub tile: [i32; 2],
    pub size: i32,
    pub human: bool,
}

/// Resolve eligibility, launch class and origin from the same dying unit.
/// The remains check must wait until after the spawn runs its scripts.
pub(super) fn death_spawn(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> Option<DeathSpawn> {
    use super::cu_records::RecordQuery;
    if !super::cu_body::DeathObject::Spawn.resolve(world, unit.key()) {
        return None;
    }
    super::rec::ClassUnit { world, class: class?, unit: Some(unit) }.spawn()
}

/// Placement can replace records. Each spawn consults its current
/// source unit, class and owner before the next placement runs.
impl super::rec::ClassUnit<'_> {
    pub(super) fn spawn(self) -> Option<DeathSpawn> {
        let class = self.world.class(self.class.links.death_spawn_class?)?.as_handle();
        let owner = self
            .unit
            .and_then(|u| crate::world::view::UnitView::from_world_handle(self.world, u.key()))
            .and_then(|u| u.player_in(self.world))
            .map(|p| p.id());
        let origin = self.unit.map(|u| u.complex.container.and_then(|id| self.world.units().get(id)).unwrap_or(u));
        let position = origin.map_or([0.; 3], |u| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        });
        let tile = origin.map_or([0; 2], |u| u.rts.tile_or_far());
        Some(DeathSpawn { class, owner, position, tile })
    }

    pub(super) fn remains(self) -> Option<RemainsSite> {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        let class = self.world.class(self.class.links.remains_class?)?.as_handle();
        let owner =
            self.unit.and_then(|u| u.rts.player).and_then(|id| self.world.player_by_handle(self.world.player_key(id)));
        Some(RemainsSite {
            class,
            transform: self
                .unit
                .map_or(GeTransformation::IDENTITY, |u| GeTransformation { m: u.physical_model.location.m }),
            tile: self.unit.map_or([0; 2], |u| u.rts.tile_or_far()),
            size: self.class.fields.tile_size,
            human: owner.is_some_and(|p| p.kind.kind == EeUnitsPlayerKindTag::Human),
        })
    }

    pub(super) fn immediate(self) -> Option<(UnitClassHandle, i32, [i32; 2])> {
        let unit = self.unit?;
        let class = self.world.class(self.class.links.death_class?)?.as_handle();
        self.world.map()?.tile_at_pos(unit.rts.tile?)?;
        let owner = super::rec::order_player(self.world, crate::ids::PlayerId::GAIA)?.id() as i32;
        Some((class, owner, unit.rts.tile_or_far()))
    }
}

impl super::unit_queries::Target<'_> {
    /// Projectile eligibility and placement inputs must refer to the same
    /// class after the death action. Ordinary dying units bypass this gate.
    pub(crate) fn projectile_remains(&self) -> Option<RemainsSite> {
        let source = self.dispatch()?;
        if source.class.links.remains_class.is_none()
            || !source.class.fields.is_projectile
            || crate::world::WorldView::from_world(self.world).is_some_and(|view| view.clearing())
            || self.world.shared.camera.free()
        {
            return None;
        }
        source.remains()
    }
}

/// Both death paths resolve eligibility after the action callbacks, at
/// the start of the placement search. Projectiles retain the dispatch class.
#[derive(Clone, Copy)]
pub(crate) enum RemainsSource {
    Dying(Option<UnitHandle>),
    Projectile(UnitQueries),
}

impl RemainsSource {
    pub(crate) fn placement(self, world: &crate::World) -> Option<(FindPlacement, GeTransformation)> {
        use super::cu_records::RecordQuery;
        let (unit, site) = match self {
            Self::Dying(unit) => {
                let (u, class) = super::rec::unit_and_class_in(world, unit)?;
                if !super::cu_body::DeathObject::Remains.resolve(world, unit) {
                    return None;
                }
                (unit, super::rec::ClassUnit { world, class: class?, unit: Some(u) }.remains()?)
            }
            Self::Projectile(query) => (query.unit, query.resolve(world).projectile_remains()?),
        };
        Some(site.placement(unit))
    }

    #[cfg(not(test))]
    pub(crate) fn spawn(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Some((true, p, t)) = super::uu_ffi::PlacementSource::Remains(self).place(owner, sim_world) else { return };
        spawn_placed_remains(&mut super::uc_body::game::Game::for_owner(owner), p, t, sim_world);
    }
}

impl RemainsSite {
    fn placement(self, unit: Option<UnitHandle>) -> (FindPlacement, GeTransformation) {
        let request = FindPlacement {
            point: position(&self.transform),
            unit: None,
            class: Some(self.class),
            x: self.tile[0] as u32,
            y: self.tile[1] as u32,
            size: self.size,
            rings: 1,
            flags: [!self.human, false, false, false],
            target: unit,
        };
        (request, self.transform)
    }
}

/// Search callbacks can replace the unit or change its player. Resolve the
/// owner only after placement succeeds.
fn spawn_placed_remains(
    h: &mut impl PlacementHost,
    p: FindPlacement,
    mut t: GeTransformation,
    sim_world: &mut crate::World,
) {
    if t.m[2][3] <= 0.0 || t.m[2][3].is_nan() {
        t.m[2][3] = 0.3;
    }
    let id = h.unit_player_id(p.target, sim_world) as i32;
    h.spawn_at(p.class, None, t.m, id, sim_world);
}

fn flatten(t: &GeTransformation) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for (r, row) in t.m.iter().enumerate() {
        out[r * 4..r * 4 + 4].copy_from_slice(row);
    }
    out
}

fn unflatten(rows: &[f32; 16]) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    for (r, row) in t.m.iter_mut().enumerate() {
        row.copy_from_slice(&rows[r * 4..r * 4 + 4]);
    }
    t
}

enum DeathMedia {
    Effect(GraphicEffectId),
    Sound(super::audio::Cue, [f32; 3]),
    Done,
}

impl DeathMedia {
    /// A death effect may replace the unit's stats. Choose the sound with
    /// its spatial parameters after delivery, or immediately if there is no effect.
    fn read(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        after_effect: bool,
    ) -> Self {
        if !after_effect {
            if super::rec::unit_and_class_in(world, unit)
                .and_then(|(_, c)| c)
                .is_some_and(|c| c.fields.has_role(ee_data::unit_roles::Role::DiesWithoutEffects))
            {
                return Self::Done;
            }
            if let Some(effect) = world.unit_classes().by_handle(class).and_then(|c| c.links.death_effect) {
                return Self::Effect(effect);
            }
        }
        let Some(sound) = super::audio::UnitCue::Death.handle(world, unit) else { return Self::Done };
        let params = super::uck_dispatch::SpatialSound::read(
            world,
            unit,
            crate::units::unit_queries::DispatchClass::Given(class),
        )
        .parameters(world, sound);
        Self::Sound(super::audio::Cue::new(world, sound), params)
    }
}

/// `UnitDied(unit)`: the death class spawned, the death effect and sound (not for ICBMs), the dying animation (not
/// for walls); the unit uncommandable, its path dropped.
pub fn unit_died<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::uck_dispatch::game::create_death_class(h.placement_owner(), class, unit, sim_world);
    #[cfg(test)]
    h.place_death_class(class, unit);
    let mut after_effect = false;
    loop {
        #[cfg(not(test))]
        let media = h.map_records(|world| DeathMedia::read(world, class, unit, after_effect), sim_world);
        #[cfg(test)]
        let media = if !after_effect && h.unit_type_id(unit, sim_world) == known::unit::CP_ICBM {
            DeathMedia::Done
        } else if let Some(effect) = h.class_profile(class, sim_world).death_effect.filter(|_| !after_effect) {
            DeathMedia::Effect(effect)
        } else if let Some(cue) = h.death_sound(unit) {
            let sound = cue.handle;
            DeathMedia::Sound(cue, h.sound_parameters(UnitSound { class, unit, sound }, sim_world))
        } else {
            DeathMedia::Done
        };
        match media {
            DeathMedia::Effect(effect) => {
                h.attach_effect(unit, effect, false, sim_world);
                after_effect = true;
            }
            DeathMedia::Sound(cue, params) => {
                h.play_death_sound(cue, params, sim_world);
                break;
            }
            DeathMedia::Done => break,
        }
    }
    #[cfg(not(test))]
    super::cu_body::ActionAnimation::Dying.play(h.action_owner(), unit, sim_world);
    #[cfg(test)]
    {
        if h.begin_dying_animation(unit, sim_world) {
            h.play_animation(unit, 4, sim_world);
        }
        h.edit_unit(unit, UnitEdit::DisableCommands, sim_world);
        h.drop_unit_path(unit);
    }
}

#[cfg(test)]
pub trait EscapeHost: PlacementHost {
    fn escape_point(&mut self, unit: Option<UnitHandle>) -> Option<[f32; 2]>;
}

/// `FindSafeLocation(unit)`: a computer player's unit sent to an escape point, when one is found.
#[cfg(test)]
pub fn find_safe_location<H: EscapeHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let Some(point) = h.escape_point(unit) else {
        return;
    };
    h.drop_unit_path(unit);
    let goal = h.new_location_2d(point, sim_world);
    start_escape(h, unit, goal, sim_world);
}

/// The path and escape goal were prepared together. Assignment and action
/// changes can invoke other systems and run after releasing the world.
pub(super) fn start_escape(
    h: &mut (impl UcHost + ?Sized),
    unit: Option<UnitHandle>,
    goal: GoalId,
    sim_world: &mut crate::World,
) {
    h.assign_unit_goal(unit, goal, sim_world);
    h.start_unit_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
    h.unit_action_changed(unit, sim_world);
}

pub(super) fn centre_pose(tile: [i32; 2], here: [f32; 3], stray: f32) -> (UnitEdit, GeTransformation) {
    let [x, y] = tile.map(|v| v as f32 + 0.5);
    let heading = um_arctan2(-(x - here[0]), y - here[1]);
    let mut t = GeTransformation::IDENTITY;
    set_position(&mut t, [x, y, here[2]]);
    t.set_orientation(RotationOrder::Ypr, heading, 0.0, 0.0);
    let p = t.apply_point(Ge3DPoint { x: 0.0, y: 1.0 - stray, z: 0.0 });
    set_position(&mut t, [p.x, p.y, p.z]);
    (UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw: heading, pitch: 0.0, roll: 0.0 }), t)
}

pub enum CentreMove {
    Step(GeTransformation),
    Assign(GoalId),
}

impl super::step::UnitStep<'_> {
    pub(super) fn centre_move(mut self) -> CentreMove {
        use super::goal_obj::GoalMutation;
        let unit = self.key.and_then(|id| self.world.units().get(id));
        let Some(u) = unit.filter(|u| u.complex.goal_state.is_some()) else {
            if unit.is_some() {
                UnitEdit::PhysicsAction(0).apply_in(self.world, self.handle);
            }
            self.drop_path();
            return CentreMove::Assign(TileCentre(self.handle).prepare_in(self.world));
        };
        let stray = self
            .world
            .data
            .entry(ee_data::world_constants::EEWorldConstant::kWorldTileStrayDistance as u32)
            .float_value;
        let (edit, pose) = centre_pose(u.rts.tile_or_far(), position(&u.physical_model.location), stray);
        edit.apply_in(self.world, self.handle);
        CentreMove::Step(pose)
    }
}

/// Path release can move the unit. Allocate the destination goal from the
/// new tile and altitude in the same world that receives the goal.
pub(super) struct TileCentre(pub Option<UnitHandle>);

impl TileCentre {
    pub(super) fn point(&self, world: &crate::World) -> [f32; 3] {
        let Some(u) = world.units().get_by_handle(self.0) else { return [0.5, 0.5, 0.] };
        let z = if u.unit.unit_class.and_then(|id| world.class(id)).is_some_and(|c| c.fields.can_fly) {
            u.complex.height
        } else {
            super::rec::TileSource::Unit(self.0).in_world(world).map_or(0., |t| t.height())
        };
        let [x, y] = u.rts.tile_or_far().map(|v| v as f32 + 0.5);
        [x, y, z]
    }
}

impl super::goal_obj::GoalMutation for TileCentre {
    type Pending = GoalId;
    fn prepare_in(self, world: &mut crate::World) -> GoalId {
        super::goal_obj::GoalSeed::Location(super::location::EeUnitsLocationGoal {
            location: self.point(world),
            forced_move: true,
            ..Default::default()
        })
        .insert_in(world, false)
        .expect("a location needs no targets")
    }
}

/// Move goalless units by path, otherwise face and step toward the centre.
pub fn move_to_tile_centre<H: PlacementHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::cls_move_host::RoutePlan::Centre.apply(h.action_owner(), unit, sim_world);
    #[cfg(test)]
    match h.centre_move(unit, sim_world) {
        CentreMove::Step(t) => h.update_unit_tile(unit, &t.m, sim_world),
        CentreMove::Assign(goal) => h.assign_unit_goal(unit, goal, sim_world),
    }
}

/// `BaseUnitCreated(unit)`: full hit points, ammunition, behaviour, heal timer, standing still and idle.
pub fn base_unit_created<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::cu_body::CommandChange::Created { unit, class }.run(h.action_owner(), sim_world);
    #[cfg(test)]
    {
        h.initialize_health(class, unit, sim_world);
        h.initialize_loadout(class, unit, sim_world);
        h.start_unit_action(unit, EEUnitActionID::kActionIdle, sim_world);
    }
    h.class_action_changed(class, unit, sim_world);
}

#[cfg(not(test))]
pub mod game;

#[cfg(test)]
#[path = "uc_create_tests.rs"]
mod tests;
