//! The ground and sea classes' unit bodies over their C++ statements (the units' lane, round 7; were
//! EEUnitClassGround.cpp): `AmbientAddToTile`/`AmbientRemoveFromTile`, `ResourceAddToTile`,
//! `ResourceSimpleUnitCreated`, `LandUnitCreated`, `LandCallParatroopPlane` (its path cls_move.rs's, as `PathToward`
//! called it), `NavalUnitCreated`, `NavalHasArrived`, `UpdateResourceUnit`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::floor;

const UNIT_TYPE_RADIO_MAN: i64 = 0x2ef;
const UNIT_TYPE_PARATROOPER_PLANE: i64 = 0x2e1;
const ACTION_FLY: i64 = 1006;
const ACTION_RESOURCES_ROTTING: i64 = 6001;
const ACTION_UNIT_ROTTING: i64 = 6002;
const GOAL_LOCATION: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
/// `3.1415927f` (the paratroop plane's yaw)
const YAW_PI: f32 = std::f32::consts::PI;
/// a slow request's speed (`NavalHasArrived`)
const ARRIVED_SPEED: f32 = 0.05;

/// The position and collision data used to test for arrival.
#[derive(Clone, Copy, Default)]
pub struct Hull {
    pub sinking: bool,
    pub radius: f32,
}

pub trait UcgRust: PathToward {
    fn tile_status(&self, unit: u64) -> ([i32; 2], bool);
    fn tile_membership(&mut self, tile: u64, unit: u64, add: bool);
    fn initialize_health(&mut self, unit: u64);
    fn unit_type(&self, unit: u64) -> i64;
    fn create_plane(&mut self, class: u64, creator: u64, t: &GeTransformation) -> u64;
    fn carrier_aircraft(&mut self, caller: u64, plane: u64);
    fn unload_goal(&mut self, plane: u64, tile: [i32; 2]) -> u64;
    fn position_ship(&mut self, unit: u64, t: &GeTransformation);
    fn hull(&self, unit: u64) -> Hull;
    fn waypoints(&self, unit: u64) -> (usize, [f32; 3]);
}
pub trait PathToward {
    /// `ee_units_mv_path_toward(unit, from, to, snap)`
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool);
}

/// Walk the footprint from its own tile, even for a size-zero class.
fn footprint<H: UcHost + UcgRust + ?Sized>(s: &mut S<'_, H>, unit: u64, add: bool, size: i32, [x, y]: [i32; 2]) {
    let (end_x, end_y) = (x.wrapping_add(size), y.wrapping_add(size));
    let tile = s.abc(EE_UNITS_UC_GET_TILE, 0, i64::from(x), i64::from(y)) as u64;
    if tile != 0 {
        s.h.tile_membership(tile, unit, add);
    }
    for i in x..end_x {
        for j in y..end_y {
            if i == x && j == y {
                continue;
            }
            let tile = s.abc(EE_UNITS_UC_GET_TILE, 0, i64::from(i), i64::from(j)) as u64;
            if tile != 0 {
                s.h.tile_membership(tile, unit, add);
            }
        }
    }
}

/// `AmbientAddToTile(unit)` (`add`) / `AmbientRemoveFromTile(unit)`: the unit on (off) every map tile of its
/// footprint, its own tile first.
pub fn ambient_tiles<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64, add: bool) {
    let mut s = S { h, class, unit: 0 };
    let size = s.h.class_profile(class).tile_size;
    let (tile, _) = s.h.tile_status(unit);
    footprint(&mut s, unit, add, size, tile);
}

/// `ResourceAddToTile(unit)`: the resource on every tile of its footprint (its own tile first), unless it is queued
/// for deletion.
pub fn resource_add<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit: 0 };
    let size = s.h.class_profile(s.class).tile_size;
    let (tile, queued) = s.h.tile_status(unit);
    if !queued {
        footprint(&mut s, unit, true, size, tile);
    }
}

/// The class's resource on a new unit (its amount when it has one)
fn resource<H: UcHost + ?Sized>(s: &mut S<'_, H>, unit: u64) {
    s.h.edit_unit(unit, UnitEdit::ResourceFrom(s.class));
}

/// `ResourceSimpleUnitCreated(unit)`: a new resource unit with the class's resource type and amount.
pub fn resource_created<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit: 0 };
    s.h.initialize_health(unit);
    resource(&mut s, unit);
}

/// `LandUnitCreated(unit)`: a new land unit with its class's resource; the radio man's power.
pub fn land_created<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    base_unit_created(&mut *h, class, unit);
    let mut s = S { h, class, unit };
    resource(&mut s, unit);
    if s.h.unit_type(unit) == UNIT_TYPE_RADIO_MAN {
        s.h.edit_unit(unit, UnitEdit::PowerFromClass);
    }
}

/// The last contiguous tile in the +y direction from the calling unit.
pub(crate) fn approach_tile([x, mut y]: [i32; 2], mut exists: impl FnMut(i32, i32) -> bool) -> [i32; 2] {
    while exists(x, y) {
        y = y.wrapping_add(1);
    }
    [x, y.wrapping_sub(1)]
}

/// `LandCallParatroopPlane(unit)`: a paratroop plane over the last map tile beyond the unit in +y, flying to the
/// unit's goal location to unload its cargo.
pub fn call_paratroop_plane<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64, [x, y]: [i32; 2]) {
    let mut s = S { h: &mut *h, class, unit };
    let plane_class = s.b(EE_UNITS_UC_CLASS_AT, UNIT_TYPE_PARATROOPER_PLANE) as u64;
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = s.h.class_profile(plane_class).cruise;
    t.set_orientation(RotationOrder::Ypr, YAW_PI, 0.0, 0.0);
    let plane = s.h.create_plane(plane_class, unit, &t);
    s.h.carrier_aircraft(unit, plane);
    s.h.edit_unit(
        plane,
        UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw: YAW_PI, pitch: 0.0, roll: 0.0 }),
    );
    let mut target = [0.0f32; 3];
    let goal = s.h.current_goal(s.unit);
    s.point(EE_UNITS_UC_GOAL_LOCATION, goal, 0, 0, &mut target);
    let unload = s.h.unload_goal(plane, [target[0] as i32, target[1] as i32]);
    s.ab(EE_UNITS_UC_QUEUE_GOAL_ON, plane, unload as i64);
    s.h.edit_unit(plane, UnitEdit::FlightTime(1_000_000));
    let start = [t.m[0][3], t.m[1][3], t.m[2][3]];
    h.path_toward(plane, start, target, true);
    let mut s = S { h, class, unit };
    s.ab(EE_UNITS_UC_START_ACTION, plane, ACTION_FLY);
    s.a(EE_UNITS_UC_ACTION_CHANGED, plane);
}

/// `NavalUnitCreated(unit)`: a new ship at sea level (z 0), with the class's resource type and amount.
pub fn naval_created<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = GeTransformation::IDENTITY;
    h.uc_typed(UcTypedOp::LocationMatrix { op: EE_UNITS_UC_LOCATION_MATRIX, class, unit, target: unit, out: &mut t.m });
    base_unit_created(&mut *h, class, unit);
    let mut s = S { h, class, unit };
    t.m[2][3] = 0.0;
    s.h.position_ship(unit, &t);
    resource(&mut s, unit);
}

/// `NavalHasArrived(unit, value)`: whether the ship may stop (already sinking, a slow request, or at the path's end
/// tile with its speed reached).
// the original's `mCollisionRadius < inValue ? false : true` (a NaN arrives)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn naval_arrived<H: UcHost + UcgRust + ?Sized>(h: &mut H, class: u64, unit: u64, value: f32) -> bool {
    let mut s = S { h, class, unit };
    let hull = s.h.hull(unit);
    if hull.sinking || value <= ARRIVED_SPEED {
        return true;
    }
    let (count, position) = s.h.waypoints(unit);
    if s.s(EE_UNITS_UC_PRODUCER_TILE_X) as i32 == floor(position[0]) as i32
        && s.s(EE_UNITS_UC_PRODUCER_TILE_Y) as i32 == floor(position[1]) as i32
        && (count > 1
            || hull.radius >= 2.0
            || (s.b(EE_UNITS_UC_QUEUE_LEN, 0) as u32 > 1 && {
                let goal = s.h.current_goal(s.unit);
                goal != 0 && s.h.goal_type(goal) == GOAL_LOCATION
            }))
    {
        return !(hull.radius < value);
    }
    false
}

/// `UpdateResourceUnit(unit)`: a fish's orbitals; its resources rot, or a rotting unit counts its time down.
pub fn update_resource_unit<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    s.s(EE_UNITS_UC_UPDATE_ORBITALS);
    let command = s.s(EE_UNITS_UC_COMMAND_KIND);
    if command == ACTION_RESOURCES_ROTTING {
        s.s(EE_UNITS_UC_UPDATE_RESOURCES_ROTTING);
    } else if command == ACTION_UNIT_ROTTING {
        s.s(EE_UNITS_UC_UPDATE_ROTTING);
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::uc_body::game::uc_host;

    /// The ground classes' host (`ee_units_uc_host`; the class host's statements pass through it).
    #[derive(Default)]
    pub(crate) struct GameG {
        pub(crate) scratch: crate::units::uc_scratch_view::Scratch,
    }

    impl UcHost for GameG {
        #[allow(clippy::too_many_arguments)]
        fn uc(&mut self, op: i32, class: u64, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
            if let Some(v) = crate::units::tech_cases::uc(op, unit, a) {
                return v;
            }
            if let Some(v) = crate::units::uc_view::uc_view(
                &mut self.scratch,
                crate::units::uc_view::Kind::Ground,
                op,
                class,
                unit,
                a,
                b,
                c,
                f,
            ) {
                return v;
            }
            uc_host(op, [class, unit, a], [b, c], f)
        }
        fn uc_typed(&mut self, op: UcTypedOp<'_>) -> i64 {
            crate::units::uc_scratch_view::run_typed(&mut self.scratch, op)
        }
    }

    use crate::units::{rec, unit_geom::with_unit};
    /// Refcount changes must run after releasing the mutable tile borrow.
    pub(crate) fn tile_membership(tile: u64, unit: u64, add: bool) {
        use crate::units::unit_calls::shims;
        let changed = rec::with_tile_mut(tile, |t| {
            if add {
                t.add_unit_raw(unit);
                true
            } else {
                t.remove_unit_raw(unit)
            }
        })
        .unwrap_or(false);
        if changed && unit != 0 {
            if add {
                shims::reference(unit as usize);
            } else {
                shims::dereference(unit as usize);
            }
        }
    }
    impl UcgRust for GameG {
        fn tile_status(&self, unit: u64) -> ([i32; 2], bool) {
            with_unit(unit, |u| {
                let (x, y) = u.tile_xy();
                ([x as i32, y as i32], u.queued_for_delete())
            })
            .unwrap_or_default()
        }
        fn tile_membership(&mut self, tile: u64, unit: u64, add: bool) {
            tile_membership(tile, unit, add)
        }
        fn initialize_health(&mut self, unit: u64) {
            if let Some(max) = with_unit(unit, |u| Some(u.stats()?.max_hit_points())).flatten() {
                crate::units::eu_body::game::set_hit_points(unit, max);
            }
        }
        fn unit_type(&self, unit: u64) -> i64 {
            rec::with_unit_class(unit, |_, class| i64::from(class.fields.mUnitType)).unwrap_or_default()
        }
        fn create_plane(&mut self, class: u64, creator: u64, t: &GeTransformation) -> u64 {
            let unit = crate::units::uck_dispatch::game::create_unit_at(class, creator, Some(t.m), 0, 0);
            rec::complex_handle(unit as u64)
        }
        fn carrier_aircraft(&mut self, caller: u64, plane: u64) {
            if let Some(id) = with_unit(caller, |u| u.player().map(|p| p.id() as i32)).flatten() {
                crate::units::uca_air::carrier_aircraft(&mut crate::units::uc_body::game::Game::default(), plane, id);
            }
        }
        fn unload_goal(&mut self, plane: u64, tile: [i32; 2]) -> u64 {
            crate::units::uc_host_fwd::new_unload(plane, tile)
        }
        fn position_ship(&mut self, unit: u64, t: &GeTransformation) {
            crate::units::u12a_small::game::set_transformation_of(unit, &t.m, true)
        }
        fn hull(&self, unit: u64) -> Hull {
            rec::with_unit(unit, |u| Hull {
                sinking: u.complex.mCollisionState == 8,
                radius: u.complex.mCollisionRadius,
            })
            .unwrap_or_default()
        }
        fn waypoints(&self, unit: u64) -> (usize, [f32; 3]) {
            crate::units::waypoints::with_list(unit, |l| (l.len(), l.path_start().map(|(p, _)| p).unwrap_or_default()))
                .unwrap_or_default()
        }
    }
    impl PathToward for GameG {
        fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
            crate::units::cls_move_host::ee_units_mv_path_toward(
                unit,
                from[0],
                from[1],
                from[2],
                to[0],
                to[1],
                to[2],
                u8::from(snap),
            );
        }
    }
}

#[cfg(not(test))]
pub(crate) use game::{tile_membership, GameG};

#[cfg(test)]
#[path = "ucg_ground_tests.rs"]
pub(crate) mod tests;
