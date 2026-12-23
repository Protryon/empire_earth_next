//! The sea and ambient classes' bodies over their C++ statements (the units' lane, round 9; were
//! EEUnitClassGround.cpp): `AmbientLocationToTile`, `SubmergedNavalGroundLocation`,
//! `SubmergedNavalLocationToTile`, `SubmergedNavalCreateUnitAt`, `SubmergedNavalCreateUnit`,
//! `SubmergedNavalAddToTile`, `SubmergedNavalHasArrived`, `SeaAnimalAdjustPath` and `EEComplexUnit::UpdateWheels`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::UnitClassHandle;
use crate::units::uc_body::*;
#[cfg(test)]
use crate::units::ucg_ground::UcgRust;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::math::um::floor;

const UNIT_TYPE_AMB_CATTAILS_1: i64 = ee_data::known::unit::AMB_CATTAILS_1 as i64;
const UNIT_TYPE_RES_DOLPHIN: i64 = ee_data::known::unit::RES_DOLPHIN as i64;
const UNIT_TYPE_DOCK: i64 = ee_data::known::unit::B_DOCK as i64;
const UNIT_TYPE_NAVY_YARD: i64 = ee_data::known::unit::B_NAVY_YARD as i64;
/// `kBuildingLift` (a building sits just above the ground)
const BUILDING_LIFT: f32 = 0.001;
#[cfg(test)]
const GOAL_LOCATION: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
/// `kSeaAnimalBottomClearance`
const SEA_ANIMAL_BOTTOM_CLEARANCE: f32 = 0.09;
/// `kSeaAnimalMaximumStep`
const SEA_ANIMAL_MAXIMUM_STEP: f32 = 0.48;
/// `kSeaAnimalMinimumDepth`
const SEA_ANIMAL_MINIMUM_DEPTH: f32 = -0.6;
/// `kSeaAnimalMaximumDepthFactor`
const SEA_ANIMAL_MAXIMUM_DEPTH_FACTOR: f32 = 0.81;

/// The unit utilities' Rust these bodies call (as the C++ called it).
pub trait SeaPlacement: SeabedHost + crate::units::uc_body::PlacementHost {
    fn create_at(
        &mut self,
        class: Option<UnitClassHandle>,
        t: GeTransformation,
        player: i32,
        foundation: bool,
        creator: u64,
        sim_world: &mut crate::World,
    ) -> u64;
}
pub trait UcgSeaRust {
    #[cfg(test)]
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
    fn place(&mut self, unit: u64, at: [f32; 3], sim_world: &mut crate::World);
}

/// Submerged creation queries the same arena where the unit was installed.
pub trait SeabedHost: UcgSeaRust {
    /// `ee_units_uu_seabed(0, unit, at)` (its UUTL note is the original call's)
    #[cfg(test)]
    fn seabed(&mut self, unit: u64, at: [f32; 3]) -> f32;
}

/// `min(a, b)` (windows.h's: `a < b ? a : b`)
fn win_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

/// `theLine.SolveForZ(z, t, point)`: the point where it meets `z`, `point` unchanged when it runs parallel
fn solve_z(line: &Ge3DLine, z: f32, point: &mut Ge3DPoint) {
    if let Some((_, p)) = line.solve_for_z_point(z) {
        *point = p;
    }
}

/// Classes with a cursor projection, in the original LocationToTile precedence.
pub(crate) enum Projection {
    Plane(f32),
    Submerged(f32),
}

impl Projection {
    pub(crate) fn for_class(kinds: u64, unit_type: i64, cruise: f32) -> Option<Self> {
        use super::kinds::*;
        if kinds & (super::uck_dispatch::SURFACE_SHIPS | EE_CLASS_KIND_NAVAL_BUILDING) != 0 {
            Some(Self::Plane(0.0))
        } else if kinds & EE_CLASS_KIND_SPACE_BUILDING != 0 {
            Some(Self::Plane(cruise))
        } else if kinds & EE_CLASS_KIND_AMBIENT != 0 {
            (unit_type == UNIT_TYPE_AMB_CATTAILS_1).then_some(Self::Plane(0.0))
        } else if kinds & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
            Some(Self::Submerged(-cruise))
        } else {
            None
        }
    }

    /// Intersect the view line with the chosen plane. Submarines must
    /// also clear the sea floor underneath that first intersection.
    pub(crate) fn tile(
        self,
        mut line: Ge3DLine,
        [x, y, z]: [f32; 3],
        ground: impl FnOnce(&Ge3DPoint) -> f32,
    ) -> [i32; 2] {
        line.start = Ge3DPoint { x, y, z };
        let height = match self {
            Self::Plane(h) | Self::Submerged(h) => h,
        };
        let mut point = Ge3DPoint::default();
        solve_z(&line, height, &mut point);
        if let Self::Submerged(_) = self {
            let bottom = ground(&point);
            if bottom > height {
                solve_z(&line, bottom, &mut point);
            }
        }
        [floor(point.x), floor(point.y)]
    }
}

/// `NavalCitizenCreateUnit(x, y, player, foundation, creator)`: the unit at tile (`x`, `y`) on the water plane.
#[allow(clippy::too_many_arguments)]
pub fn naval_citizen_create_unit<H: SeaPlacement + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    x: i32,
    y: i32,
    player: i64,
    foundation: bool,
    creator: u64,
    sim_world: &mut crate::World,
) -> u64 {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = 0.0;
    h.create_at(class, t, player as i32, foundation, creator, sim_world)
}

/// `NavalPriestCreateUnitAt(t, player, foundation, creator)`: the unit at `t` on the water plane.
pub fn naval_priest_create_unit_at<H: SeaPlacement + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    t: &[[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
    sim_world: &mut crate::World,
) -> u64 {
    let mut t = GeTransformation { m: *t };
    t.m[2][3] = 0.0;
    h.create_at(class, t, player as i32, foundation, creator, sim_world)
}

/// `BuildingGroundLocation(location)`: docks and navy yards on the water plane, the others just above the ground.
pub fn building_ground_location<H: UcHost + ?Sized>(
    h: &mut H,
    class: UnitClassHandle,
    location: &mut [f32; 3],
    sim_world: &mut crate::World,
) {
    let unit_type = h.class_profile(Some(class), sim_world).unit_type;
    if unit_type == UNIT_TYPE_DOCK || unit_type == UNIT_TYPE_NAVY_YARD {
        location[2] = 0.0;
    } else {
        location[2] += BUILDING_LIFT;
    }
}

/// `SubmergedNavalGroundLocation(location)`: a submarine never goes below the sea floor.
#[cfg(test)]
pub fn submerged_ground_location<H: UcgSeaRust + ?Sized>(h: &mut H, location: &mut [f32; 3]) {
    let z = h.mesh_z(location[0], location[1]);
    if z >= location[2] {
        location[2] = z;
    }
}

/// The unit's seabed placement after a creation: `unit->mComplexUnit->SetLocation(position at the seabed's depth)`
fn to_seabed<H: UcHost + SeabedHost + ?Sized>(
    h: &mut H,
    unit: u64,
    mut position: [f32; 3],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let (complex, depth) = crate::units::uu_world::Dive::Placement(crate::ids::UnitHandle::from_u64(unit)).sample(
        h.action_owner(),
        position,
        sim_world,
    );
    #[cfg(test)]
    let (complex, depth) = {
        let complex = h.complex_handle(crate::ids::UnitHandle::from_u64(unit), sim_world);
        (complex, h.seabed(crate::ids::UnitHandle::opt_u64(complex), position))
    };
    position[2] = depth;
    h.place(crate::ids::UnitHandle::opt_u64(complex), position, sim_world);
}

/// `SubmergedNavalCreateUnitAt(t, player, foundation, creator)`: the unit at the grounded point of `t`, then on the
/// seabed.
pub fn submerged_create_unit_at<H: SeaPlacement + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    t: &[[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
    sim_world: &mut crate::World,
) -> u64 {
    let mut t = GeTransformation { m: *t };
    let mut position = [t.m[0][3], t.m[1][3], t.m[2][3]];
    h.ground_location(class, None, &mut position, sim_world);
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    let unit = h.create_at(class, t, player as i32, foundation, creator, sim_world);
    to_seabed(h, unit, position, sim_world);
    unit
}

/// `SubmergedNavalCreateUnit(x, y, player, foundation, creator)`: the unit at tile (`x`, `y`)'s grounded height,
/// yaw pi, then on the seabed.
#[allow(clippy::too_many_arguments)]
pub fn submerged_create_unit<H: SeaPlacement + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    mut position: [f32; 3],
    player: i64,
    foundation: bool,
    creator: u64,
    sim_world: &mut crate::World,
) -> u64 {
    h.ground_location(class, None, &mut position, sim_world);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    t.set_orientation(RotationOrder::Ypr, 2.0 * 1.570_796_4, 0.0, 0.0);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    let unit = h.create_at(class, t, player as i32, foundation, creator, sim_world);
    to_seabed(h, unit, position, sim_world);
    unit
}

/// `SubmergedNavalAddToTile(unit)`: the unit's complex unit on its map tile.
#[cfg(test)]
pub fn submerged_add_to_tile<H: crate::units::ucg_ground::TileHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &crate::World,
) {
    let complex = h.complex_handle(crate::ids::UnitHandle::from_u64(unit), sim_world);
    let ([x, y], _) = h.tile_status(unit);
    let tile = h.tile_at([x as i32, y as i32]);
    if tile != 0 {
        h.tile_membership(tile, crate::ids::UnitHandle::opt_u64(complex), true);
    }
}

/// `SubmergedNavalHasArrived(unit, value)`: whether the submarine may stop (sinking, at the path's end tile with
/// its speed reached, or slow enough).
// the original's `!(mCollisionRadius < inValue)` (a NaN arrives)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
#[cfg(test)]
pub fn submerged_has_arrived<H: UcHost + UcgRust + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: u64,
    value: f32,
    sim_world: &mut crate::World,
) -> bool {
    let hull = h.hull(unit);
    if hull.sinking {
        return true;
    }
    let (count, position) = h.waypoints(unit);
    if h.tile_coords(crate::ids::UnitHandle::from_u64(unit), sim_world)
        == [floor(position[0]) as i32, floor(position[1]) as i32]
        && (count > 1
            || (h.queued_goal_at(crate::ids::UnitHandle::from_u64(unit), (0, 1), sim_world).is_some() && {
                let goal = h.current_goal(crate::ids::UnitHandle::from_u64(unit), sim_world);
                goal.is_some() && h.goal_type(goal, sim_world) == GOAL_LOCATION
            }))
    {
        return !(hull.radius < value);
    }
    value <= 0.05
}

use crate::world::game_hooks::PendingDraw;

trait DepthSource {
    fn ground(&mut self, x: f32, y: f32) -> f32;
    fn sample(&mut self, low: f32, high: f32) -> Result<f32, PendingDraw>;

    fn next_sample(&mut self, resumed: &mut Option<f32>, low: f32, high: f32) -> Result<f32, PendingDraw> {
        match resumed.take() {
            Some(value) => Ok(value * (high - low) + low),
            None => self.sample(low, high),
        }
    }
}

impl DepthSource for crate::World {
    fn ground(&mut self, x: f32, y: f32) -> f32 {
        super::rec::MapSource::Order.select(self).expect("terrain map").terrain.mesh_z(x, y)
    }
    fn sample(&mut self, low: f32, high: f32) -> Result<f32, PendingDraw> {
        self.try_gameplay_draw().map(|draw| draw * (high - low) + low)
    }
}

#[derive(Clone, Copy)]
enum DepthPhase {
    Ground,
    Dive(f32),
    Target { ground: f32, dive: bool },
    Step { ground: f32, target: f32 },
}

/// Sea animals swim the route in reverse. A draw observer may reenter,
/// so keep the seabed for the current point and sample the next one later.
pub(super) struct SeaDepth {
    depth: f32,
    dolphin: bool,
    remaining: usize,
    phase: DepthPhase,
}

impl SeaDepth {
    pub(super) fn new(depth: f32, unit_type: u32, count: usize) -> Self {
        Self {
            depth,
            dolphin: i64::from(unit_type) == UNIT_TYPE_RES_DOLPHIN,
            remaining: count,
            phase: DepthPhase::Ground,
        }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        path: &mut [[f32; 3]],
        resumed: Option<f32>,
    ) -> Result<(), PendingDraw> {
        self.adjust(world, path, resumed)
    }

    fn adjust(
        &mut self,
        world: &mut impl DepthSource,
        path: &mut [[f32; 3]],
        mut resumed: Option<f32>,
    ) -> Result<(), PendingDraw> {
        while self.remaining > 0 {
            let i = self.remaining - 1;
            self.phase = match self.phase {
                DepthPhase::Ground => {
                    let ground = world.ground(path[i][0], path[i][1]);
                    if self.dolphin && i != 0 && i + 1 < path.len() {
                        DepthPhase::Dive(ground)
                    } else {
                        DepthPhase::Target { ground, dive: false }
                    }
                }
                DepthPhase::Dive(ground) => {
                    DepthPhase::Target { ground, dive: world.next_sample(&mut resumed, 0., 1.)? < 0.35 }
                }
                DepthPhase::Target { ground, dive } => {
                    let target = if dive {
                        world.next_sample(&mut resumed, 0.45, 0.85)? * ground
                    } else {
                        win_min(
                            SEA_ANIMAL_MINIMUM_DEPTH,
                            world.next_sample(&mut resumed, 0.1, SEA_ANIMAL_MAXIMUM_DEPTH_FACTOR)? * ground,
                        )
                    };
                    DepthPhase::Step { ground, target }
                }
                DepthPhase::Step { ground, target } => {
                    let step = world.next_sample(
                        &mut resumed,
                        0.2,
                        if self.dolphin { 1.2 } else { SEA_ANIMAL_MAXIMUM_STEP },
                    )?;
                    if self.depth < target {
                        self.depth += step;
                    } else {
                        self.depth -= step;
                    }
                    let limit = if self.dolphin { -0.1 } else { SEA_ANIMAL_MINIMUM_DEPTH };
                    self.depth = win_min(limit, self.depth);
                    if self.depth <= ground + SEA_ANIMAL_BOTTOM_CLEARANCE {
                        self.depth = ground + SEA_ANIMAL_BOTTOM_CLEARANCE;
                    }
                    path[i][2] = self.depth;
                    self.remaining -= 1;
                    DepthPhase::Ground
                }
            };
        }
        Ok(())
    }
}

/// `EEComplexUnit::UpdateWheels()`: each wheel's update.
pub fn update_wheels<H: UcHost + ?Sized>(h: &mut H, unit: u64, sim_world: &mut crate::World) {
    h.edit_unit(unit, UnitEdit::AdvanceWheels, sim_world);
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::ids::UnitHandle;

    impl SeaPlacement for crate::units::uc_body::game::SessionGame<'_> {
        fn create_at(
            &mut self,
            class: Option<UnitClassHandle>,
            t: GeTransformation,
            player: i32,
            foundation: bool,
            creator: u64,
            sim_world: &mut crate::World,
        ) -> u64 {
            crate::ids::UnitHandle::opt_u64(crate::units::uc_create::base_create_unit_at(
                self,
                class,
                t.m,
                i64::from(player),
                foundation,
                crate::ids::UnitHandle::from_u64(creator),
                sim_world,
            ))
        }
    }
    impl UcgSeaRust for crate::units::uc_body::game::SessionGame<'_> {
        fn place(&mut self, unit: u64, [x, y, z]: [f32; 3], sim_world: &mut crate::World) {
            crate::units::u12a_small::game::cu_set_location(
                self.records.owner,
                UnitHandle::from_u64(unit),
                x,
                y,
                z,
                true,
                sim_world,
            );
        }
    }

    impl SeabedHost for crate::units::uc_body::game::SessionGame<'_> {}
}

#[cfg(test)]
#[path = "ucg_sea_tests.rs"]
pub(crate) mod tests;
