//! Unit creation, placement, launch and death. Allocation precedes the class
//! callback. The pending list takes ownership before the caller releases its reference.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::captured::FormulaTrace;
use crate::combat::launch::{launch, launch_index, EeCombatLaunchIn, EeCombatLaunchOut};
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
#[cfg(not(test))]
use crate::units::eu_more::UnitRecords;
use crate::units::uc_body::*;
use crate::units::uc_produce::*;
use crate::units::unit_queries::UnitQueries;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};
use ee_base::math::um::{floor, um_arctan2};
use std::f32::consts::{FRAC_PI_2, PI};

/// Construction inputs read together. Re-read after callbacks such as UnitCreated.
#[derive(Default, Clone, Copy)]
pub struct ClassProfile {
    pub handle: Option<UnitClassHandle>,
    pub land_building: bool,
    pub projectile: Option<UnitClassHandle>,
    pub complex: i32,
    pub category: i64,
    pub family: i64,
    pub tile_size: i32,
    pub weight: i32,
    pub traffic: i32,
    pub cruise: f32,
    pub horse: bool,
    pub special_attack: bool,
    pub physics: bool,
    pub unit_type: i64,
    pub domains: u8,
    pub pitch: bool,
    pub roll: bool,
    pub goal_queues: u32,
    pub attached_effect: u64,
    pub creation_effect: u64,
    pub death_effect: u64,
}

impl ClassProfile {
    pub fn in_world(world: &crate::World, class: impl Into<super::rec::ClassRef>) -> Option<Self> {
        let record = class.into().resolve(world)?;
        Some(Self::from_class(record, world.unit_classes()))
    }
    #[cfg(test)]
    pub(crate) fn read(class: impl Into<super::rec::ClassRef>) -> Option<Self> {
        let key = class.into();
        (super::unit_queries::UnitQueries { unit: 0, class: None })
            .inspect_target(|target| Self::in_world(target.world, key))
    }
    pub(super) fn from_class(record: &crate::world::UnitClass, classes: &crate::world::UnitClassTable) -> Self {
        let k = &record.fields;
        Self {
            handle: Some(record.as_handle()),
            land_building: k.mIsLandBuildingClass,
            projectile: record.links.mProjectileClass.and_then(|id| classes.get(id)).map(|k| k.as_handle()),
            complex: k.mIsComplex,
            category: i64::from(k.mCategory),
            family: i64::from(k.mFamily),
            tile_size: k.mTileSize,
            weight: k.mWeight,
            traffic: k.mAirTrafficType,
            cruise: k.mCruiseAltitude,
            horse: k.mIsHorse,
            special_attack: k.mHasSpecialAttack,
            physics: record.links.mPhysicsModel.is_some(),
            unit_type: i64::from(k.mUnitType),
            domains: k.mDomains,
            pitch: k.mPitchesWithTerrain,
            roll: k.mRollsWithTerrain,
            goal_queues: crate::units::cls_answers::num_goal_queues(k) as u32,
            attached_effect: record.links.mAttachedEffect.raw() as u64,
            creation_effect: record.links.mCreationEffect.raw() as u64,
            death_effect: record.links.mDeathEffect.raw() as u64,
        }
    }
    pub(super) fn needs_transform(self) -> bool {
        self.complex != 0 || self.unit_type == UNIT_TYPE_PATH_POINT
    }

    pub(super) fn reaches_planet(self) -> bool {
        reaches_planet(i64::from(self.domains), self.unit_type)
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
        check_player: Option<PlayerHandle>,
    },
    #[cfg(test)]
    ClassMedia {
        player: Option<PlayerHandle>,
        buttons: bool,
    },
    UnitMedia {
        unit: Option<UnitHandle>,
        foundation: bool,
    },
    #[cfg(test)]
    Attach {
        unit: Option<UnitHandle>,
        effect: u64,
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
                add_pending(world, player, unit, Some(UnitHandle::opt_u64(creator)));
                let record = world.unit_classes().by_handle(class)?;
                if i64::from(record.fields.mUnitType) == UNIT_TYPE_AIRPORT {
                    let player = world.player_by_handle(player)?.raw_id() as i32;
                    let plan = crate::units::cls_level::prepare_runways(world, class, UnitHandle::opt_u64(complex));
                    return Some(Airport { plan, player, foundation, unit, keep });
                }
                let effect = record.links.mAttachedEffect.raw() as u64;
                if effect != 0 {
                    use crate::world::effects::{EffectPlace, EffectRequest};
                    world.emit_effect(EffectRequest {
                        graphic_effect: effect,
                        place: EffectPlace::Unit {
                            unit: UnitHandle::opt_u64(unit),
                            keeps_unit: keep,
                            tag_point: 0,
                            goal_index: 0,
                        },
                    });
                }
                return None;
            }
        };
        if let Some(c) = world.unit_classes_mut().by_handle_mut(class) {
            c.fields.mNumUnits += 1;
        }
        if let Some(unit) = unlisted {
            crate::units::us_fill::insert(world, UnitHandle::opt_u64(unit), None);
        }
        None
    }
}

/// Each queue owns its own holder. Publish both before any class callback.
fn add_pending(
    world: &mut crate::World,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    place_after: Option<u64>,
) {
    let lists =
        world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
    lists[crate::units::player_lists::PlayerList::Pending].push(UnitHandle::opt_u64(unit));
    if let Some(id) = world.units().id_of_handle(unit) {
        world.units_mut().add_holder(id);
    }
    if let Some(creator) = place_after {
        crate::units::placement::Change::Queue(creator).apply_in(world, UnitHandle::opt_u64(unit));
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
                unit_created(host, class, UnitHandle::opt_u64(unit), sim_world);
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
                if effect != 0 {
                    host.attach_effect(unit, effect, keep, sim_world);
                }
            }
            Self::Settle { complex, orientation, check_player } => {
                records.records(
                    |world| {
                        // UnitCreated can replace the class. Re-read it before assigning
                        // the planet, applying tile orientation and checking preload.
                        if complex.is_some() {
                            settle_complex(world, class, complex, orientation);
                        }
                        if let Some(player) = check_player {
                            let Some(source) = world.unit_classes().by_handle(class) else { return };
                            let unit_type = source.fields.mUnitType as i32;
                            crate::units::player_rest::media_check(world, player, unit_type, false);
                        }
                    },
                    sim_world,
                );
            }
            Self::UnitMedia { unit, foundation } => crate::units::unit_calls::game::load_media(
                records.owner,
                UnitHandle::opt_u64(unit),
                foundation,
                sim_world,
            ),
            Self::Release(unit) => cu_fwd_view::release_unit_ref_in(records.owner, unit, sim_world),
        }
    }
}

const UNIT_TYPE_PATH_POINT: i64 = ee_data::known::unit::PATHPOINT as i64;
const UNIT_TYPE_SPACE_DOCK: i64 = ee_data::known::unit::B_SPACE_DOCK as i64;
const UNIT_TYPE_SPACE_TURRET: i64 = ee_data::known::unit::B_SPACE_TURRET as i64;
const UNIT_TYPE_ORBITAL_SPACE_STATION: i64 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as i64;
const UNIT_TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
const UNIT_TYPE_SP15_CAPITAL_SHIP: u32 = ee_data::known::unit::SP15_CAPITAL_SHIP as u32;
const UNIT_TYPE_CAPITAL_SHIP_YAMATO: u32 = ee_data::known::unit::X_CAPITAL_SHIP_YAMATO as u32;
const UNIT_TYPE_X04_ROMAN_LEGIONNAIRE: u32 = ee_data::known::unit::X04_ROMAN_LEGIONNAIRE as u32;
const UNIT_TYPE_CP_ICBM: u32 = ee_data::known::unit::CP_ICBM as u32;
const UNIT_TYPE_ROBOTIC_FARM: u32 = ee_data::known::unit::B_ROBOTIC_FARM as u32;
pub(super) const CATEGORY_BUILDING: i64 = 2;
const CATEGORY_MINING_BUILDING: i64 = 0x18;
const CATEGORY_GATE: i64 = 0x19;
const CATEGORY_FORTRESS: i64 = 0x1d;
pub(super) const CATEGORY_BOMB: i64 = 0xb;
const MOVEMENT_AIR: i64 = 1;
pub(super) const ACTION_IDLE: u32 = 5000;
const ACTION_PREPARE_TO_MOVE: u32 = 8000;
/// `EE_COMBAT_TAG('C', 'B', 'L', 'S')`, `EE_COMBAT_TAG('C', 'B', 'L', 'T')`
/// `EE_COMBAT_TAG('C', 'B', 'L', 'S')`: the first letter in the low byte
const TAG_CBLS: u64 = u32::from_le_bytes(*b"CBLS") as u64;
const TAG_CBLT: u64 = u32::from_le_bytes(*b"CBLT") as u64;
/// `EE_COMBAT_LAUNCH_KIND_SHOT`, `EE_COMBAT_LAUNCH_KIND_TURRET`
const LAUNCH_KIND_SHOT: i32 = crate::combat::launch::EE_COMBAT_LAUNCH_KIND_SHOT;
const LAUNCH_KIND_TURRET: i32 = crate::combat::launch::EE_COMBAT_LAUNCH_KIND_TURRET;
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
                kind: LAUNCH_KIND_TURRET,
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
        (u.physical_model.location, target.stats().map_or(0., |s| s.mScale), u.complex.mTurretAngles[part])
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

fn is_building_category(category: i64) -> bool {
    category == CATEGORY_BUILDING
        || category == CATEGORY_MINING_BUILDING
        || category == CATEGORY_GATE
        || category == CATEGORY_FORTRESS
}

fn reaches_planet(domains: i64, unit_type: i64) -> bool {
    domains & MOVEMENT_AIR != 0
        || unit_type == UNIT_TYPE_SPACE_DOCK
        || unit_type == UNIT_TYPE_SPACE_TURRET
        || unit_type == UNIT_TYPE_ORBITAL_SPACE_STATION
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
    map: u64,
    heading: f32,
    sim_world: &mut crate::World,
) -> u64 {
    let kind = h.class_profile(class, sim_world);
    let unit = place_pending_unit(h, (class, kind), player, point, [x, y], map, heading, sim_world);
    h.created(class, CreationEvent::Release(unit), sim_world);
    UnitHandle::opt_u64(unit)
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
    map: u64,
    heading: f32,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let unit;
    if !kind.needs_transform() {
        unit = h.allocate_unit(
            class,
            player,
            Placement::Tile { tile: [x as i32, y as i32], initialize: map != 0 },
            sim_world,
        );
    } else {
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, point);
        if map != 0 {
            let mut ground = point;
            h.ground_location(class, Some(map), &mut ground, sim_world);
            set_position(&mut t, ground);
            if !is_building_category(kind.category) {
                orient(h, kind, &mut t, map, heading, sim_world);
            }
        }
        let goal_count =
            if kind.pitch || kind.roll { h.class_profile(class, sim_world).goal_queues } else { kind.goal_queues };
        if map != 0 {
            let mut f = [t.m[2][3], 0.0, 0.0, 0.0];
            h.level_ground(class, map, [x as i32, y as i32], &mut f[0], sim_world);
            t.m[2][3] = f[0];
        }
        let complex = h.allocate_unit(class, player, Placement::Complex { matrix: t.m, queues: goal_count }, sim_world);
        unit = complex;
        if map != 0 {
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
    map: u64,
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
    if complex.is_some() || !foundation {
        h.created(
            class,
            CreationEvent::Settle { complex, orientation, check_player: player.filter(|_| !foundation) },
            sim_world,
        );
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
    if kind.complex != 1 && kind.unit_type != UNIT_TYPE_PATH_POINT {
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
        h.level_ground(class, 0, [x as i32, y as i32], &mut f[0], sim_world);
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

/// Resolve the robotic farm upgrade in the session that owns the placement.
pub(super) fn farm_type_in(world: &crate::World, player: Option<PlayerHandle>) -> u32 {
    let robotic = crate::tech_tree_ids::EETechTreeTechID::kTechRoboticFarmUpgrade as i32;
    // (without the upgrade in the tables a farm stays a farm)
    let researched = || {
        let tree = world.player_by_handle(player)?.objects.mTechnologies?;
        Some(world.tech().tree_get(tree, robotic).is_some_and(|node| world.tech().fields(node).mIsResearched))
    };
    match researched() {
        Some(true) => ee_data::known::unit::B_ROBOTIC_FARM as _,
        Some(false) => ee_data::known::unit::B_FARM as _,
        None => 0,
    }
}

/// Read the dispatch class and original plot before production checks can
/// change the player's upgrades or move the unit.
pub(crate) struct FarmPlot {
    kind: u32,
    class: Option<UnitClassHandle>,
    center: [i32; 2],
    size: i32,
    owner: u32,
    technology: i32,
}

impl FarmPlot {
    #[cfg(not(test))]
    pub(crate) fn approved(&self, world: &mut crate::World, player: PlayerHandle) -> bool {
        super::player_kind::can_produce_in(
            world,
            player,
            (self.technology, ee_data::known::unit::CITIZEN as _, 1),
            false,
            3,
            None,
        )
    }

    /// Keep the original 3x3 indices for robotic farm orientations, even
    /// when an edge or a previous building prevents some placements.
    fn positions(&self) -> impl Iterator<Item = (i64, [i32; 2])> {
        let [cx, cy] = self.center.map(i64::from);
        let size = i64::from(self.size);
        let offset = match size {
            1..=4 => size,
            5 => 10,
            _ => 0,
        };
        let left = i64::from((cx - offset) as i32);
        let top = i64::from((cy + offset) as i32);
        (0..9).filter_map(move |index| {
            let x = left + (index % 3) * size;
            let y = top - (index / 3) * size;
            (x != cx || y != cy).then_some((index, [x as i32, y as i32]))
        })
    }

    /// Each cell of a farm needs all four neighbours (uu_place::check_site).
    /// Count even occupied and currently unbuildable plots, since an earlier
    /// spawn can change their eligibility but cannot grow the tile grid.
    #[cfg(not(test))]
    fn registration_bound(&self, map: &crate::world::Map) -> u32 {
        self.positions()
            .filter(|&(_, [x, y])| {
                (0..self.size).all(|dx| {
                    (0..self.size).all(|dy| {
                        let x = i64::from(x) + i64::from(dx);
                        let y = i64::from(y) + i64::from(dy);
                        [(x, y), (x + 1, y), (x - 1, y), (x, y - 1), (x, y + 1)]
                            .into_iter()
                            .all(|(tx, ty)| map.tile(tx, ty).is_some())
                    })
                })
            })
            .count() as u32
    }

    /// Check the complete registration budget before admitting an installed order.
    #[cfg(not(test))]
    pub(crate) fn installed(world: &crate::World, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
        use crate::scenario::create::{installed_class, installed_roster};
        let Some(plot) = Self::resolve(world, unit, player) else { return false };
        let Some(seat) = crate::ids::PlayerId::from_index(plot.owner as usize) else { return false };
        let Some(owner) = world.player(seat).filter(|p| Some(p.handle()) == player) else {
            return false;
        };
        let Some(class) = world.unit_classes().by_handle(plot.class) else { return false };
        let Some(map) = super::rec::MapSource::Order.select(world) else { return false };
        matches!(plot.kind, 42 | 0x33a)
            && (1..=5).contains(&plot.size)
            && map.terrain.is_valid_tile(plot.center[0] as u32, plot.center[1] as u32)
            && owner.objects.mTechnologies.and_then(|tree| world.tech().tree_get(tree, plot.technology)).is_some()
            && installed_class(world, owner, class)
            && (installed_roster(world, seat, owner, 8)
                || installed_roster(world, seat, owner, plot.registration_bound(map)))
    }

    pub(crate) fn resolve(
        world: &crate::World,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        Self::read(world, (unit, player), farm_type_in(world, player))
    }

    fn read(
        world: &crate::World,
        (unit, player): (Option<UnitHandle>, Option<PlayerHandle>),
        kind: u32,
    ) -> Option<Self> {
        let center = super::rec::unit_in(world, unit).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
        Self::at(world, player, kind, center)
    }

    fn at(world: &crate::World, player: Option<PlayerHandle>, kind: u32, center: [i32; 2]) -> Option<Self> {
        let class = super::rec::ClassRef::at(kind as usize)?.resolve(world)?;
        let owner = crate::world::PlayerView::from_world_handle(world, player).map_or(0, |p| p.id());
        Some(Self {
            kind,
            class: Some(class.as_handle()),
            center,
            size: class.fields.mTileSize,
            owner,
            technology: class.fields.mTechnology,
        })
    }

    /// Preview the same farm footprints and occupancy checks as plant_grid.
    /// Never probe an unexplored plot to infer whether it is clear.
    #[cfg(not(test))]
    pub(crate) fn available(
        world: &crate::World,
        player: Option<PlayerHandle>,
        center: [i32; 2],
        explored: impl Fn(i32, i32) -> bool,
    ) -> usize {
        let kind = farm_type_in(world, player);
        if kind == 0 {
            return 0;
        }
        let Some(plot) = Self::at(world, player, kind, center) else { return 0 };
        plot.count_available(explored, |at| {
            super::uu_ffi::block_takes_at(world, player, kind as i32, at, [plot.size; 2])
        })
    }

    fn count_available(&self, explored: impl Fn(i32, i32) -> bool, mut clear: impl FnMut([i32; 2]) -> bool) -> usize {
        if !(1..=5).contains(&self.size) {
            return 0;
        }
        self.positions()
            .filter(|&(_, [x, y])| {
                (0..self.size).all(|dy| (0..self.size).all(|dx| explored(x + dx, y + dy))) && clear([x, y])
            })
            .count()
    }
}

pub trait FarmHost: UcCreateRust + PlacementHost {
    #[cfg(test)]
    fn farm_type(&mut self, player: Option<PlayerHandle>) -> u32;
    fn block_takes(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: i32,
        at: [i32; 2],
        size: i32,
        sim_world: &crate::World,
    ) -> bool;
    #[cfg(test)]
    fn farm_owner(&mut self, player: Option<PlayerHandle>, class: Option<UnitClassHandle>) -> Option<u32>;
}

/// `ReplantFarm(unit, player)`: the player's farms planted on the free plots of the 3x3 grid around the unit, each
/// with one hit point (a wall farm's pieces turned to their places).
#[cfg(test)]
fn replant_farm<H: FarmHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    let kind = h.farm_type(player);
    let (class, farm) = h.class_by_type(kind, sim_world);
    let center = h.tile_coords(unit, sim_world);
    let Some(owner) = h.farm_owner(player, class) else { return };
    plant_grid(h, player, FarmPlot { kind, class, center, size: farm.tile_size, owner, technology: 0 }, sim_world);
}

fn plant_grid<H: FarmHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    plot: FarmPlot,
    sim_world: &mut crate::World,
) {
    let mut planted = 0;
    for (index, at) in plot.positions() {
        if !h.block_takes(player, plot.kind as i32, at, plot.size, sim_world) {
            continue;
        }
        let wall = h.spawn_on_tile(plot.class, None, at, plot.owner as i32, sim_world);
        planted += 1;
        h.set_unit_hit_points(wall, 1, sim_world);
        h.move_unit_to(wall, at, sim_world);
        if plot.kind == UNIT_TYPE_ROBOTIC_FARM {
            let (piece, corner) = crate::units::ucb_release::wall_piece_part(index);
            if corner {
                let complex = h.complex_handle(wall, sim_world);
                h.play_animation(complex, 0xb, sim_world);
            }
            let yaw = WALL_ROTATIONS[piece as usize];
            #[cfg(not(test))]
            h.edit_unit(wall, UnitEdit::TurnFarmPiece(yaw), sim_world);
            #[cfg(test)]
            {
                let mut t = GeTransformation::IDENTITY;
                let complex = h.complex_handle(wall, sim_world);
                h.read_transform(complex, &mut t.m, sim_world);
                t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
                h.edit_unit(complex, UnitEdit::Transform(t.m), sim_world);
            }
        }
    }
    if sim_world.shared.log.is_open() {
        let time = sim_world.game_time_ms();
        let [x, y] = plot.center;
        let owner = plot.owner;
        sim_world
            .shared
            .log
            .line(format!("EE-GAME {time} p{owner} granary x={x} y={y} planted={planted}\n").as_bytes());
    }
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
        let class = self.world.class(self.class.links.mDeathSpawnClass?)?.as_handle();
        let owner = self
            .unit
            .and_then(|u| crate::world::view::UnitView::from_world_handle(self.world, u.as_handle()))
            .and_then(|u| u.player_in(self.world))
            .map(|p| p.id());
        let origin = self.unit.map(|u| u.complex.mContainer.and_then(|id| self.world.units().get(id)).unwrap_or(u));
        let position = origin.map_or([0.; 3], |u| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        });
        let tile = origin.map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]);
        Some(DeathSpawn { class, owner, position, tile })
    }

    pub(super) fn remains(self) -> Option<RemainsSite> {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        let class = self.world.class(self.class.links.mRemainsClass?)?.as_handle();
        let owner = self
            .unit
            .and_then(|u| u.rts.mPlayer)
            .and_then(|id| self.world.player_by_handle(self.world.player_handle(id)));
        Some(RemainsSite {
            class,
            transform: self
                .unit
                .map_or(GeTransformation::IDENTITY, |u| GeTransformation { m: u.physical_model.location.m }),
            tile: self.unit.map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]),
            size: self.class.fields.mTileSize,
            human: owner.is_some_and(|p| p.kind.mKind == EeUnitsPlayerKindTag::Human),
        })
    }

    pub(super) fn immediate(self) -> Option<(UnitClassHandle, i32, [i32; 2])> {
        let unit = self.unit?;
        let class = self.world.class(self.class.links.mDeathClass?)?.as_handle();
        self.world.map()?.tile_at_pos(unit.rts.mTile?)?;
        let owner = super::rec::order_player(self.world, 0)?.id() as i32;
        Some((class, owner, [unit.rts.mTileX, unit.rts.mTileY]))
    }
}

impl super::unit_queries::Target<'_> {
    /// Projectile eligibility and placement inputs must refer to the same
    /// class after the death action. Ordinary dying units bypass this gate.
    pub(crate) fn projectile_remains(&self) -> Option<RemainsSite> {
        let source = self.dispatch()?;
        if source.class.links.mRemainsClass.is_none()
            || !source.class.fields.mIsProjectile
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

/// A death spawn reserves its ground goal before replacing the owner.
/// A weapon resolves the target and inherits motion after the transfer.
#[derive(Clone, Copy)]
pub(super) enum Projectile {
    Weapon { class: Option<UnitClassHandle>, target: Option<UnitHandle> },
    Death,
}

enum ArmStage {
    Launcher,
    Owner(super::cu_world::PendingLink),
    Motion,
}

enum ArmResult {
    Release(super::cu_world::PendingLink, super::step::FinalRelease),
    Order(super::goals::PendingCombatOrder),
    Armed(Option<UnitHandle>),
}

struct Arming {
    projectile: Projectile,
    source: Option<UnitHandle>,
    shot: Option<UnitHandle>,
    point: [f32; 3],
    ground: Option<GoalId>,
}

impl Arming {
    fn advance(&mut self, step: super::step::UnitStep<'_>, stage: ArmStage) -> ArmResult {
        use super::cu_world::PendingLink;
        use super::goals::{CombatOrder, PendingCombatOrder};
        use super::step::UnitStep;

        let complex = step.handle;
        let world = step.world;
        let point = self.point;
        match stage {
            ArmStage::Launcher => {
                match self.projectile {
                    Projectile::Weapon { class, .. } => {
                        UnitEdit::Launcher(class).apply_in(world, complex);
                    }
                    Projectile::Death => {
                        self.ground = super::goal_obj::GoalSeed::Ground(point).insert_in(world, false);
                        UnitEdit::Velocity(0.).apply_in(world, complex);
                        UnitEdit::OwnLauncher.apply_in(world, complex);
                    }
                }
                if let Some((link, last)) = PendingLink::projectile(UnitStep::for_tick(world, complex), self.source) {
                    return ArmResult::Release(link, last);
                }
            }
            ArmStage::Owner(link) => link.finish(UnitStep::for_tick(world, complex)),
            ArmStage::Motion => return self.motion(world),
        }
        let order = match self.projectile {
            Projectile::Weapon { target, .. } => CombatOrder::Launch { target, point }.begin(world, self.shot),
            Projectile::Death => {
                UnitEdit::ProjectileStart(point).apply_in(world, complex);
                let goal = self.ground.expect("a ground point needs no targets");
                PendingCombatOrder::install(world, complex, goal, false)
            }
        };
        if order.needs_callback() {
            ArmResult::Order(order)
        } else if matches!(self.projectile, Projectile::Death) {
            ArmResult::Armed(complex)
        } else {
            self.motion(world)
        }
    }

    fn motion(&self, world: &mut crate::World) -> ArmResult {
        ArmResult::Armed(super::step::UnitStep::for_tick(world, self.source).inherit_motion(self.shot))
    }
}

impl Projectile {
    pub(super) fn arm(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: Option<UnitHandle>,
        shot: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let mut arming = Arming { projectile: self, source, shot, point, ground: None };
        let mut stage = ArmStage::Launcher;
        let mut recipient = None;
        loop {
            // Resolve the launcher's complex link only at entry. Keep the
            // original recipient across order and final-release callbacks.
            let (complex, next) = owner.update_in(sim_world, |world| {
                let complex = *recipient.get_or_insert_with(|| super::rec::complex_of(world, shot));
                (complex, arming.advance(super::step::UnitStep::for_tick(world, complex), stage))
            });
            stage = match next {
                ArmResult::Release(link, last) => {
                    #[cfg(not(test))]
                    {
                        last.finish(owner, sim_world);
                        ArmStage::Owner(link)
                    }
                    #[cfg(test)]
                    {
                        let _ = link;
                        panic!("unexpected final release of projectile owner {:?}", last.unit)
                    }
                }
                ArmResult::Order(order) => {
                    order.finish(owner, sim_world);
                    if matches!(self, Self::Death) {
                        return complex;
                    }
                    ArmStage::Motion
                }
                ArmResult::Armed(handle) => return handle,
            };
        }
    }
}

/// A bomber hands off its passengers before the transform is written.
/// Keep the original projectile class across that callback, but re-resolve
/// the recipient and the launcher's creation effect after it returns.
enum ShotPlacement {
    Transfer { recipient: Option<UnitHandle>, projectile: Option<UnitClassHandle> },
    Ready { projectile: Option<UnitClassHandle>, effect: u64 },
}

fn position_shot_in(
    world: &mut crate::World,
    source: UnitQueries,
    shot: Option<UnitHandle>,
    carried_class: Option<Option<UnitClassHandle>>,
    launch: GeTransformation,
    transferred: Option<Option<UnitClassHandle>>,
) -> ShotPlacement {
    let profile = ClassProfile::in_world(world, source.class).unwrap_or_default();
    let projectile = transferred.or(carried_class).unwrap_or(profile.projectile);
    let recipient = super::rec::complex_of(world, shot);
    if transferred.is_none()
        && super::rec::unit_and_class_in(world, UnitHandle::opt_u64(source.unit))
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.mIsParatrooperBomber)
    {
        return ShotPlacement::Transfer { recipient, projectile };
    }
    UnitEdit::Transform(launch.m).apply_in(world, recipient);
    ShotPlacement::Ready { projectile, effect: profile.creation_effect }
}

/// Both launch paths install the effect before setting the launcher and attack goal.
#[allow(clippy::too_many_arguments)]
fn arm_shot<H: UcCreateRust + ?Sized>(
    h: &mut H,
    UnitQueries { class, unit }: UnitQueries,
    shot: Option<UnitHandle>,
    shot_class: Option<UnitClassHandle>,
    effect: u64,
    target: Option<UnitHandle>,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    if effect != 0 {
        h.attach_effect(shot, effect, false, sim_world);
    }
    #[cfg(not(test))]
    let complex = Projectile::Weapon { class, target }.arm(h.action_owner(), unit, shot, location, sim_world);
    #[cfg(test)]
    let complex = {
        let complex = h.complex_handle(shot, sim_world);
        h.edit_unit(complex, UnitEdit::Launcher(class), sim_world);
        h.set_projectile_owner(complex, unit);
        h.assign_projectile_goal(shot, target, location, sim_world);
        h.inherit_motion(unit, shot, sim_world)
    };
    h.launch_projectile(shot_class, complex, location, sim_world);
}

/// Launch and capture the same owned chain, from the local tag to its parents.
fn chained_launch<H: UcCreateRust + ?Sized>(
    h: &mut H,
    input: &mut EeCombatLaunchIn,
    point: Option<TagChain>,
    tag: u64,
    trace: FormulaTrace,
) -> EeCombatLaunchOut {
    let chain = if let Some(tag) = point {
        input.point = tag.point;
        tag.transforms
    } else {
        Vec::new()
    };
    input.chain = chain.len() as i32;
    let out = launch(input, &chain);
    h.capture_formula(
        trace,
        crate::combat::captured::UnitCapture::Launch { tag: tag as u32, input, chain: &chain, output: &out },
    );
    out
}

/// The source's class supplies the unit type. The launcher, which may be
/// another class, supplies the projectile and the building and special flags.
pub struct Shot {
    pub projectile: Option<UnitClassHandle>,
    pub unit_type: u32,
    pub special: bool,
    pub has_special: bool,
    pub building: bool,
    pub bomb: bool,
    pub tag: u32,
    pub location: GeTransformation,
    pub scale: f32,
}

pub struct LaunchSource {
    input: EeCombatLaunchIn,
    chain: Option<TagChain>,
    trace: FormulaTrace,
}

impl Shot {
    pub(super) fn prepare(
        self,
        count: usize,
        trace: FormulaTrace,
        select: impl FnOnce(usize) -> Option<TagChain>,
    ) -> LaunchSource {
        let input = EeCombatLaunchIn {
            kind: LAUNCH_KIND_SHOT,
            special: i32::from(self.special),
            has_special: i32::from(self.has_special),
            capital: i32::from(
                self.unit_type == UNIT_TYPE_SP15_CAPITAL_SHIP || self.unit_type == UNIT_TYPE_CAPITAL_SHIP_YAMATO,
            ),
            legionnaire: i32::from(self.unit_type == UNIT_TYPE_X04_ROMAN_LEGIONNAIRE),
            point_count: count as i32,
            weapon_index: self.tag as i32,
            building: i32::from(self.building),
            turn: i32::from(!self.bomb),
            location: flatten(&self.location),
            scale: self.scale,
            ..Default::default()
        };
        let chain = usize::try_from(launch_index(&input)).ok().and_then(select);
        LaunchSource { input, chain, trace }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SpecialShot {
    Ordinary,
    Special,
    Flaming { class: Option<UnitClassHandle>, player: i32 },
}

impl super::step::UnitStep<'_> {
    /// Goal assignment may have changed either unit. No callbacks intervene
    /// between copying the launcher's speed and its current height.
    fn inherit_motion(self, shot: Option<UnitHandle>) -> Option<UnitHandle> {
        let complex = super::rec::complex_of(self.world, shot);
        let velocity = self.key.and_then(|id| self.world.units().get(id)).map_or(0., |u| u.complex.mVelocity);
        UnitEdit::Velocity(velocity).apply_in(self.world, complex);
        let height =
            self.key.and_then(|id| self.world.units().get(id)).map_or(0., |u| u.physical_model.location.m[2][3]);
        UnitEdit::Height(height).apply_in(self.world, complex);
        complex
    }

    pub(super) fn shot(self, class: Option<UnitClassHandle>) -> Shot {
        let unit = self.key.and_then(|id| self.world.units().get(id));
        let launcher = self.world.unit_classes().by_handle(class);
        let projectile = launcher.and_then(|c| self.world.class(c.links.mProjectileClass?));
        let stats = unit.and_then(|u| self.world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        Shot {
            projectile: projectile.map(|c| c.as_handle()),
            unit_type: unit.and_then(|u| self.world.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mUnitType),
            special: unit.is_some_and(|u| u.complex.mIsSpecialAttack),
            has_special: launcher.is_some_and(|c| c.fields.mHasSpecialAttack),
            building: launcher.is_some_and(|c| i64::from(c.fields.mCategory) == CATEGORY_BUILDING),
            bomb: projectile.is_some_and(|c| i64::from(c.fields.mCategory) == CATEGORY_BOMB),
            tag: unit.map_or(0, |u| u.complex.mWeaponTagPoint),
            location: unit.map_or(GeTransformation::IDENTITY, |u| u.physical_model.location),
            scale: stats.map_or(0., |s| s.fields.mScale),
        }
    }

    /// Re-check after tag projection and combat capture, before spawning.
    pub(super) fn special_shot(self, flaming: bool) -> SpecialShot {
        let Some(id) = self.key else { return SpecialShot::Ordinary };
        if !self.world.units().get(id).is_some_and(|u| u.complex.mIsSpecialAttack) {
            return SpecialShot::Ordinary;
        }
        if !flaming {
            return SpecialShot::Special;
        }
        let power = crate::tech_consts::EECivPowerID::kCivPowerFlamingArrows as i32;
        let ty = self.world.tech().civ.power(power).map_or(0, |p| p.mUnitType);
        let class = self.world.unit_classes().handle_at(ty as usize);
        let player = crate::world::view::UnitView::from_world_id(self.world, id)
            .and_then(|u| u.player_in(self.world))
            .map_or(0, |p| p.id() as i32);
        SpecialShot::Flaming { class, player }
    }
}

/// `LaunchShot(unit, target, location, cargo)`: a projectile (or the carried cargo) launched from the unit's weapon
/// tag point toward the target or ground point (the launch, its tile and the special attack's choices ee_combat's).
pub fn launch_shot<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    location: [f32; 3],
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let prepared = h.prepare_launch(class, unit, false, sim_world);
    fire(h, UnitQueries { class, unit }, prepared, target, location, cargo, sim_world);
}

/// `LaunchFromTurret(unit, target, location)`: the class's projectile fired from the unit's turret weapon point
/// (ee_combat's launch_from_turret); without a turret part, a plain `LaunchShot`.
pub fn launch_from_turret<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    let prepared = h.prepare_launch(class, unit, true, sim_world);
    fire(h, UnitQueries { class, unit }, prepared, target, location, None, sim_world);
}

/// Capture the formula before looking up the projectile. A missing turret
/// uses the normal weapon tag and ordinary tile placement.
fn fire<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    source: UnitQueries,
    LaunchSource { mut input, chain, trace }: LaunchSource,
    target: Option<UnitHandle>,
    location: [f32; 3],
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let turret = input.kind == LAUNCH_KIND_TURRET;
    let tag = if turret {
        TAG_CBLT
    } else {
        input.target = location;
        TAG_CBLS
    };
    let out = chained_launch(h, &mut input, chain, tag, trace);
    let mut pass = ShotPass {
        source,
        target,
        cargo,
        launch: unflatten(&out.launch),
        tile: out.tile,
        created: None,
        carried: None,
    };
    let mut stage = if turret { ShotStage::Mount } else { ShotStage::Tile(out.flaming != 0) };
    loop {
        #[cfg(not(test))]
        let call = h.action_owner().update_in(sim_world, |world| pass.advance(world, stage));
        #[cfg(test)]
        let call = pass.recorded(h, stage, sim_world);
        let unit = source.unit;
        stage = match call {
            ShotCall::Flaming(class, player) => {
                pass.carried = Some(class);
                pass.created = h.spawn_on_tile(class, unit, pass.tile, player, sim_world);
                ShotStage::Attack
            }
            ShotCall::Idle => {
                h.start_unit_action(unit, ACTION_IDLE, sim_world);
                ShotStage::Clear
            }
            ShotCall::Publish(next) => next,
            ShotCall::Move => {
                pass.created = cargo;
                pass.carried = Some(h.move_unit_to(cargo, pass.tile, sim_world));
                ShotStage::Position(None)
            }
            ShotCall::Spawn(class, player) => {
                pass.carried = None;
                if turret {
                    pass.created = h.spawn_at(class, unit, pass.launch.m, player, sim_world);
                    // The mounted projectile already has its transform.
                    // Spawn callbacks can change both the class and effect.
                    let profile = h.class_profile(source.class, sim_world);
                    #[cfg(not(test))]
                    let class = profile.projectile;
                    #[cfg(test)]
                    let class = h.projectile_class(source.class, sim_world);
                    arm_shot(h, source, pass.created, class, profile.creation_effect, target, location, sim_world);
                    break;
                } else {
                    pass.created = h.spawn_on_tile(class, unit, pass.tile, player, sim_world);
                    ShotStage::Position(None)
                }
            }
            ShotCall::Place(ShotPlacement::Transfer { recipient, projectile }) => {
                #[cfg(not(test))]
                crate::units::uu_body::game::transfer_passengers(h.action_owner(), recipient, unit, sim_world);
                #[cfg(test)]
                h.transfer_passengers(unit, recipient);
                ShotStage::Position(Some(projectile))
            }
            ShotCall::Place(ShotPlacement::Ready { projectile, effect }) => {
                arm_shot(h, source, pass.created, projectile, effect, target, location, sim_world);
                break;
            }
        };
    }
}

struct ShotPass {
    source: UnitQueries,
    target: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    launch: GeTransformation,
    tile: [i32; 2],
    created: Option<UnitHandle>,
    carried: Option<Option<UnitClassHandle>>,
}

enum ShotStage {
    Mount,
    Tile(bool),
    Attack,
    Clear,
    Choose,
    Position(Option<Option<UnitClassHandle>>),
}

enum ShotCall {
    Flaming(Option<UnitClassHandle>, i32),
    Idle,
    Publish(ShotStage),
    Move,
    Spawn(Option<UnitClassHandle>, i32),
    Place(ShotPlacement),
}

impl ShotPass {
    /// A flaming arrow runs creation callbacks before checking the target.
    /// Ordinary shots can read the site, class and player in one phase.
    fn advance(&mut self, world: &mut crate::World, mut stage: ShotStage) -> ShotCall {
        let UnitQueries { class, unit } = self.source;
        loop {
            stage = match stage {
                ShotStage::Tile(flaming) => {
                    self.tile = launch_tile_in(world, self.tile, position(&self.launch));
                    let next = match super::step::UnitStep::for_tick(world, unit).special_shot(flaming) {
                        SpecialShot::Ordinary => ShotStage::Choose,
                        SpecialShot::Special => ShotStage::Attack,
                        SpecialShot::Flaming { class, player } => return ShotCall::Flaming(class, player),
                    };
                    // The selected tile is stable, but queued callbacks can
                    // replace the target or player. Never retry this phase.
                    if world.has_outputs() {
                        return ShotCall::Publish(next);
                    }
                    next
                }
                ShotStage::Attack => {
                    let target = super::rec::unit_class_handle_in(world, self.target);
                    if !super::uh_body::attack_class(world, UnitHandle::opt_u64(unit), target) {
                        return ShotCall::Idle;
                    }
                    ShotStage::Clear
                }
                ShotStage::Clear => {
                    UnitEdit::SpecialAttack(false).apply_in(world, unit);
                    if world.has_outputs() {
                        return ShotCall::Publish(ShotStage::Choose);
                    }
                    ShotStage::Choose
                }
                ShotStage::Choose if self.cargo.is_some() => return ShotCall::Move,
                ShotStage::Choose if self.created.is_some() => ShotStage::Position(None),
                ShotStage::Choose | ShotStage::Mount => {
                    let projectile = ClassProfile::in_world(world, class).and_then(|p| p.projectile);
                    return ShotCall::Spawn(projectile, spawn_owner_in(world, unit).unwrap_or_default() as i32);
                }
                ShotStage::Position(transferred) => {
                    return ShotCall::Place(position_shot_in(
                        world,
                        self.source,
                        self.created,
                        self.carried,
                        self.launch,
                        transferred,
                    ))
                }
            }
        }
    }

    #[cfg(test)]
    fn recorded(
        &mut self,
        h: &mut (impl PlacementHost + UcCreateRust + ?Sized),
        stage: ShotStage,
        sim_world: &mut crate::World,
    ) -> ShotCall {
        let UnitQueries { unit, class } = self.source;
        let mut projectile = self.carried.unwrap_or_else(|| h.projectile_class(class, sim_world));
        match stage {
            ShotStage::Tile(flaming) => {
                let (tile, special) = h.launch_site(unit, self.tile, position(&self.launch), flaming);
                assert_eq!(special, SpecialShot::Ordinary);
                self.tile = tile;
                if self.cargo.is_some() {
                    return ShotCall::Move;
                }
                return ShotCall::Spawn(projectile, h.unit_player_id(unit, sim_world) as i32);
            }
            ShotStage::Mount => return ShotCall::Spawn(projectile, h.unit_player_id(unit, sim_world) as i32),
            ShotStage::Position(transferred) => {
                if let Some(saved) = transferred {
                    projectile = saved;
                } else if h.paratrooper_bomber(unit, sim_world) {
                    return ShotCall::Place(ShotPlacement::Transfer {
                        recipient: h.complex_handle(self.created, sim_world),
                        projectile,
                    });
                }
                let recipient = h.complex_handle(self.created, sim_world);
                h.edit_unit(recipient, UnitEdit::Transform(self.launch.m), sim_world);
            }
            _ => panic!("unexpected special shot in ordinary launch fixture"),
        }
        ShotCall::Place(ShotPlacement::Ready { projectile, effect: h.class_profile(class, sim_world).creation_effect })
    }
}

enum DeathMedia {
    Effect(u64),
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
                .is_some_and(|c| c.fields.mUnitType == UNIT_TYPE_CP_ICBM)
            {
                return Self::Done;
            }
            let effect = world.unit_classes().by_handle(class).map_or(0, |c| c.links.mDeathEffect.raw() as u64);
            if effect != 0 {
                return Self::Effect(effect);
            }
        }
        let sound = super::audio::UnitCue::Death.handle(world, UnitHandle::opt_u64(unit));
        if sound == 0 {
            return Self::Done;
        }
        let params = super::uck_dispatch::SpatialSound::read(
            world,
            UnitHandle::opt_u64(unit),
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
    super::uck_dispatch::game::create_death_class(h.placement_owner(), class, UnitHandle::opt_u64(unit), sim_world);
    #[cfg(test)]
    h.place_death_class(class, unit);
    let mut after_effect = false;
    loop {
        #[cfg(not(test))]
        let media = h.map_records(|world| DeathMedia::read(world, class, unit, after_effect), sim_world);
        #[cfg(test)]
        let media = if !after_effect && h.unit_type_id(unit, sim_world) == UNIT_TYPE_CP_ICBM {
            DeathMedia::Done
        } else if !after_effect && h.class_profile(class, sim_world).death_effect != 0 {
            DeathMedia::Effect(h.class_profile(class, sim_world).death_effect)
        } else {
            let cue = h.death_sound(unit);
            let sound = cue.handle;
            if sound == 0 {
                DeathMedia::Done
            } else {
                DeathMedia::Sound(cue, h.sound_parameters(UnitSound { class, unit, sound }, sim_world))
            }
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
    h.start_unit_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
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
        let Some(u) = unit.filter(|u| u.complex.mGoalState.is_some()) else {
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
            .mFloatValue;
        let (edit, pose) = centre_pose([u.rts.mTileX, u.rts.mTileY], position(&u.physical_model.location), stray);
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
        let z = if u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| c.fields.mCanFly) {
            u.complex.mHeight
        } else {
            super::rec::TileSource::Unit(UnitHandle::opt_u64(self.0)).in_world(world).map_or(0., |t| t.height())
        };
        [u.rts.mTileX as f32 + 0.5, u.rts.mTileY as f32 + 0.5, z]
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
    super::cls_move_host::RoutePlan::Centre.apply(h.action_owner(), UnitHandle::opt_u64(unit), sim_world);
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
        h.start_unit_action(unit, ACTION_IDLE, sim_world);
    }
    h.class_action_changed(class, unit, sim_world);
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::uc_body::game::Game;

    impl UcCreateRust for crate::units::uc_body::game::SessionGame<'_> {
        fn prepare_launch(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            prefer_turret: bool,
            sim_world: &mut crate::World,
        ) -> LaunchSource {
            use std::ops::ControlFlow::{Break, Continue};
            enum Mount {
                Turret(TurretLaunch),
                Weapon(Shot, crate::units::host_fwd::UnitModel, FormulaTrace),
            }
            // A mounted shot is a pure lookup. The ordinary path publishes
            // any pending outputs before reading the model's weapon chain.
            let source = sim_world.prepare_update(|world| {
                let model = crate::units::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
                let trace = FormulaTrace::for_session(&world.shared);
                if prefer_turret {
                    let mounts = model.graphics.weapons(model.handle, model.animation);
                    if let Some(part) = mounts.turret_for(model.weapon_tag) {
                        let (location, scale, yaw) = TurretLaunch::read(world, unit, part as usize);
                        let chain = mounts.chain(model.weapon_tag, model.frame);
                        return Break(Mount::Turret(TurretLaunch { chain, location, scale, yaw, trace }));
                    }
                }
                Continue(move |world: &mut crate::World| {
                    let shot = crate::units::step::UnitStep::for_tick(world, unit).shot(class);
                    Mount::Weapon(shot, model, trace)
                })
            });
            match source {
                Mount::Turret(turret) => turret.into_source(),
                Mount::Weapon(shot, model, trace) => {
                    let mounts = model.graphics.weapons(model.handle, model.animation);
                    shot.prepare(mounts.len(), trace, |index| mounts.chain(index, model.frame))
                }
            }
        }
    }

    impl FarmHost for crate::units::uc_body::game::SessionGame<'_> {
        fn block_takes(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: i32,
            at: [i32; 2],
            size: i32,
            sim_world: &crate::World,
        ) -> bool {
            crate::units::uu_ffi::block_takes_in(self.records.owner, player, unit_type, at, [size; 2], sim_world)
        }
    }
    pub(crate) fn replant(
        owner: &dyn crate::world::game_hooks::GameWorld,
        plot: FarmPlot,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        plant_grid(&mut Game::for_owner(owner), player, plot, sim_world);
    }
}

#[cfg(test)]
#[path = "uc_create_tests.rs"]
mod tests;
