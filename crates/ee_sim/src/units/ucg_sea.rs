//! The sea and ambient classes' bodies over their C++ statements (the units' lane, round 9; were
//! EEUnitClassGround.cpp): `AmbientLocationToTile`, `SubmergedNavalGroundLocation`,
//! `SubmergedNavalLocationToTile`, `SubmergedNavalCreateUnitAt`, `SubmergedNavalCreateUnit`,
//! `SubmergedNavalAddToTile`, `SubmergedNavalHasArrived`, `SeaAnimalAdjustPath` and `EEComplexUnit::UpdateWheels`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use crate::units::ucg_ground::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::math::um::floor;

const UNIT_TYPE_AMB_CATTAILS_1: i64 = 0x234;
const UNIT_TYPE_RES_DOLPHIN: i64 = 0x295;
const UNIT_TYPE_DOCK: i64 = 0x24;
const UNIT_TYPE_NAVY_YARD: i64 = 0x41;
/// `kBuildingLift` (a building sits just above the ground)
const BUILDING_LIFT: f32 = 0.001;
const GOAL_LOCATION: i64 = 1;
/// `kSeaAnimalBottomClearance`
const SEA_ANIMAL_BOTTOM_CLEARANCE: f32 = 0.09;
/// `kSeaAnimalMaximumStep`
const SEA_ANIMAL_MAXIMUM_STEP: f32 = 0.48;
/// `kSeaAnimalMinimumDepth`
const SEA_ANIMAL_MINIMUM_DEPTH: f32 = -0.6;
/// `kSeaAnimalMaximumDepthFactor`
const SEA_ANIMAL_MAXIMUM_DEPTH_FACTOR: f32 = 0.81;

/// The unit utilities' Rust these bodies call (as the C++ called it).
pub trait UcgSeaRust {
    fn world_line(&mut self) -> Ge3DLine;
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3];
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
    fn place(&mut self, unit: u64, at: [f32; 3]);
    fn create_at(&mut self, class: u64, t: GeTransformation, player: i32, foundation: bool, creator: u64) -> u64;
    fn random(&mut self) -> f32;
    fn random_range(&mut self, low: f32, high: f32) -> f32;

    /// `ee_units_uu_seabed(0, unit, at)` (its UUTL note is the original call's)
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

/// The view line through `location` (`gWorld.mLine` started there)
fn line_from(h: &mut (impl UcgSeaRust + ?Sized), location: [f32; 3]) -> Ge3DLine {
    let mut line = h.world_line();
    line.start = Ge3DPoint { x: location[0], y: location[1], z: location[2] };
    line
}

/// The out tile of a `LocationToTile` body: its `long& outX`, `long& outY`
pub struct OutTile<'a> {
    pub x: &'a mut i32,
    pub y: &'a mut i32,
}

fn write_tile(out: OutTile<'_>, point: &Ge3DPoint) {
    *out.x = floor(point.x) as i32;
    *out.y = floor(point.y) as i32;
}

/// `AmbientLocationToTile(location, x, y)`: for cattails, the tile where the view line through `location` meets the
/// water plane; nothing for the others.
pub fn ambient_location_to_tile<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    location: [f32; 3],
    out: OutTile<'_>,
) {
    let mut point = Ge3DPoint::default();
    if h.class_profile(class).unit_type != UNIT_TYPE_AMB_CATTAILS_1 {
        return;
    }
    let line = line_from(h, location);
    solve_z(&line, 0.0, &mut point);
    write_tile(out, &point);
}

/// `NavalCitizenLocationToTile(location, x, y)` (`z` 0, the water plane) / `SpaceBuildingLocationToTile` (`z` the
/// class's cruise altitude): the tile where the view line through `location` meets that height.
pub fn location_to_tile_at<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    location: [f32; 3],
    out: OutTile<'_>,
    cruise: bool,
) {
    let mut point = Ge3DPoint::default();
    let line = line_from(h, location);
    let z = if cruise { h.class_profile(class).cruise } else { 0.0 };
    solve_z(&line, z, &mut point);
    write_tile(out, &point);
}

/// `NavalCitizenCreateUnit(x, y, player, foundation, creator)`: the unit at tile (`x`, `y`) on the water plane.
pub fn naval_citizen_create_unit<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    x: i32,
    y: i32,
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = 0.0;
    h.create_at(class, t, player as i32, foundation, creator)
}

/// `NavalPriestCreateUnitAt(t, player, foundation, creator)`: the unit at `t` on the water plane.
pub fn naval_priest_create_unit_at<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    t: &[[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut t = GeTransformation { m: *t };
    t.m[2][3] = 0.0;
    h.create_at(class, t, player as i32, foundation, creator)
}

/// `BuildingGroundLocation(location)`: docks and navy yards on the water plane, the others just above the ground.
pub fn building_ground_location<H: UcHost + ?Sized>(h: &mut H, class: u64, location: &mut [f32; 3]) {
    let unit_type = h.class_profile(class).unit_type;
    if unit_type == UNIT_TYPE_DOCK || unit_type == UNIT_TYPE_NAVY_YARD {
        location[2] = 0.0;
    } else {
        location[2] += BUILDING_LIFT;
    }
}

/// `SubmergedNavalGroundLocation(location)`: a submarine never goes below the sea floor.
pub fn submerged_ground_location<H: UcgSeaRust + ?Sized>(h: &mut H, location: &mut [f32; 3]) {
    let z = h.mesh_z(location[0], location[1]);
    if z >= location[2] {
        location[2] = z;
    }
}

/// `SubmergedNavalLocationToTile(location, x, y)`: the tile where the view line through `location` meets the cruise
/// depth, or the sea floor above it.
pub fn submerged_location_to_tile<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    location: [f32; 3],
    out: OutTile<'_>,
) {
    let mut point = Ge3DPoint::default();
    let z = -h.class_profile(class).cruise;
    let line = line_from(h, location);
    solve_z(&line, z, &mut point);
    let ground = h.ground_point([point.x, point.y, point.z]);
    if ground[2] > z {
        solve_z(&line, ground[2], &mut point);
    }
    write_tile(out, &point);
}

/// The unit's seabed placement after a creation: `unit->mComplexUnit->SetLocation(position at the seabed's depth)`
fn to_seabed<H: UcHost + UcgSeaRust + ?Sized>(h: &mut H, class: u64, unit: u64, mut position: [f32; 3]) {
    let complex = S { h: &mut *h, class, unit: 0 }.a(EE_UNITS_UC_COMPLEX_OF, unit) as u64;
    position[2] = h.seabed(complex, position);
    h.place(complex, position);
}

/// `SubmergedNavalCreateUnitAt(t, player, foundation, creator)`: the unit at the grounded point of `t`, then on the
/// seabed.
pub fn submerged_create_unit_at<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    t: &[[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut s = S { h: &mut *h, class, unit: 0 };
    let mut t = GeTransformation { m: *t };
    let mut position = [t.m[0][3], t.m[1][3], t.m[2][3]];
    s.point(EE_UNITS_UC_GROUND_LOCATION, 0, 0, 0, &mut position);
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    let unit = h.create_at(class, t, player as i32, foundation, creator);
    to_seabed(h, class, unit, position);
    unit
}

/// `SubmergedNavalCreateUnit(x, y, player, foundation, creator)`: the unit at tile (`x`, `y`)'s grounded height,
/// yaw pi, then on the seabed.
#[allow(clippy::too_many_arguments)]
pub fn submerged_create_unit<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    mut position: [f32; 3],
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut s = S { h: &mut *h, class, unit: 0 };
    s.point(EE_UNITS_UC_GROUND_LOCATION, 0, 0, 0, &mut position);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    t.set_orientation(RotationOrder::Ypr, 2.0 * 1.570_796_4, 0.0, 0.0);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    let unit = h.create_at(class, t, player as i32, foundation, creator);
    to_seabed(h, class, unit, position);
    unit
}

/// `SubmergedNavalAddToTile(unit)`: the unit's complex unit on its map tile.
pub fn submerged_add_to_tile<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit: 0 };
    let complex = s.a(EE_UNITS_UC_COMPLEX_OF, unit);
    let ([x, y], _) = s.h.tile_status(unit);
    let tile = s.abc(EE_UNITS_UC_GET_TILE, 0, i64::from(x), i64::from(y)) as u64;
    if tile != 0 {
        s.h.tile_membership(tile, complex as u64, true);
    }
}

/// `SubmergedNavalHasArrived(unit, value)`: whether the submarine may stop (sinking, at the path's end tile with
/// its speed reached, or slow enough).
// the original's `!(mCollisionRadius < inValue)` (a NaN arrives)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn submerged_has_arrived<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64, value: f32) -> bool {
    let mut s = S { h, class, unit };
    let hull = s.h.hull(unit);
    if hull.sinking {
        return true;
    }
    let (count, position) = s.h.waypoints(unit);
    if s.s(EE_UNITS_UC_PRODUCER_TILE_X) as i32 == floor(position[0]) as i32
        && s.s(EE_UNITS_UC_PRODUCER_TILE_Y) as i32 == floor(position[1]) as i32
        && (count > 1
            || (s.b(EE_UNITS_UC_QUEUE_LEN, 0) as u32 > 1 && {
                let goal = s.s(EE_UNITS_UC_GOAL_STATE_SELF) as u64;
                goal != 0 && s.a(EE_UNITS_UC_GOAL_KIND, goal) == GOAL_LOCATION
            }))
    {
        return !(hull.radius < value);
    }
    value <= 0.05
}

/// `SeaAnimalAdjustPath(unit, path)`: each point's depth, last first: a random depth under the surface over the
/// sea floor, stepped from the last one (a dolphin dives now and then and steps further).
pub fn sea_animal_adjust_path<H: UcHost + UcgSeaRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    path: &mut [[f32; 3]],
) {
    let mut s = S { h, class, unit };
    let mut t = GeTransformation::IDENTITY;
    s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
    let mut depth = t.m[2][3];
    let mut surfaced = true;
    for i in (0..path.len()).rev() {
        let ground = s.h.mesh_z(path[i][0], path[i][1]);
        let mut dive = s.h.class_profile(s.class).unit_type == UNIT_TYPE_RES_DOLPHIN;
        if dive {
            dive = i != 0;
            if dive {
                dive = !surfaced;
                if dive {
                    dive = s.h.random() < 0.35;
                }
            }
        }
        let target = if !dive {
            win_min(SEA_ANIMAL_MINIMUM_DEPTH, s.h.random_range(0.1, SEA_ANIMAL_MAXIMUM_DEPTH_FACTOR) * ground)
        } else {
            surfaced = true;
            s.h.random_range(0.45, 0.85) * ground
        };
        if surfaced {
            surfaced = false;
        }
        let dolphin = s.h.class_profile(s.class).unit_type == UNIT_TYPE_RES_DOLPHIN;
        let step = s.h.random_range(0.2, if dolphin { 1.2 } else { SEA_ANIMAL_MAXIMUM_STEP });
        if depth < target {
            depth += step;
        } else {
            depth -= step;
        }
        let limit = if dolphin { -0.1 } else { SEA_ANIMAL_MINIMUM_DEPTH };
        depth = win_min(limit, depth);
        if depth <= ground + SEA_ANIMAL_BOTTOM_CLEARANCE {
            depth = ground + SEA_ANIMAL_BOTTOM_CLEARANCE;
        }
        path[i][2] = depth;
    }
}

/// `EEComplexUnit::UpdateWheels()`: each wheel's update.
pub fn update_wheels<H: UcHost + ?Sized>(h: &mut H, unit: u64) {
    let mut s = S { h, class: 0, unit };
    let tick_seconds = s.float(crate::units::uc_anim::EE_UNITS_UC_TICK_SECONDS, 0, 0);
    s.h.edit_unit(unit, UnitEdit::AdvanceWheels(tick_seconds));
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::uc_body::game::Game;
    impl UcgSeaRust for Game {
        fn world_line(&mut self) -> Ge3DLine {
            crate::units::rec::with_read(|token| {
                crate::world::WorldView::global(token).expect("active world").rts().get().mLine
            })
        }
        fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
            crate::terrain::ground::project(0, point)
        }
        fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
            crate::terrain::ground::mesh_z(x, y)
        }
        fn place(&mut self, unit: u64, [x, y, z]: [f32; 3]) {
            crate::units::u12a_small::game::cu_set_location(unit, x, y, z, true);
        }
        fn create_at(&mut self, class: u64, t: GeTransformation, player: i32, foundation: bool, creator: u64) -> u64 {
            base_create_unit_at(&mut Game::default(), class, t.m, i64::from(player), foundation, creator)
        }
        fn random(&mut self) -> f32 {
            crate::units::uc_view::physics_generate()
        }
        fn random_range(&mut self, low: f32, high: f32) -> f32 {
            self.random() * (high - low) + low
        }

        fn seabed(&mut self, unit: u64, at: [f32; 3]) -> f32 {
            crate::units::uu_ffi::seabed(0, unit, at)
        }
    }

    /// `SeaAnimalAdjustPath(unit, path)` of `class` (the waypoints' class `AdjustPath` body 4).
    pub fn sea_animal_path(class: u64, unit: u64, path: &mut [[f32; 3]]) {
        sea_animal_adjust_path(&mut Game::default(), class, unit, path);
    }
}

#[cfg(not(test))]
pub use game::sea_animal_path;

#[cfg(test)]
#[path = "ucg_sea_tests.rs"]
pub(crate) mod tests;
