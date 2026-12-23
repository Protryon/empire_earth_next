//! The ground and sea classes' unit bodies over their C++ statements (the units' lane, round 7; were
//! EEUnitClassGround.cpp): `AmbientAddToTile`/`AmbientRemoveFromTile`, `ResourceAddToTile`,
//! `ResourceSimpleUnitCreated`, `LandUnitCreated`, `LandCallParatroopPlane` (its path cls_move.rs's, as `PathToward`
//! called it), `NavalUnitCreated`, `NavalHasArrived`, `UpdateResourceUnit`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::UnitClassHandle;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
#[cfg(test)]
use ee_base::math::um::floor;
#[cfg(test)]
pub(super) const UNIT_TYPE_RADIO_MAN: u32 = ee_data::known::unit::INF10_RADIO_MAN as u32;

const UNIT_TYPE_PARATROOPER_PLANE: u32 = ee_data::known::unit::A_PARATROOPER_PLANE as u32;
const ACTION_FLY: u32 = 1006;
#[cfg(test)]
const ACTION_RESOURCES_ROTTING: u32 = 6001;
#[cfg(test)]
const GOAL_LOCATION: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
/// `3.1415927f` (the paratroop plane's yaw)
const YAW_PI: f32 = std::f32::consts::PI;
/// a slow request's speed (`NavalHasArrived`)
#[cfg(test)]
const ARRIVED_SPEED: f32 = 0.05;

/// The position and collision data used to test for arrival.
#[derive(Clone, Copy, Default)]
#[cfg(test)]
pub struct Hull {
    pub sinking: bool,
    pub radius: f32,
}

pub trait ParatroopHost: UcHost + PathToward {
    fn create_plane(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: u64,
        t: &GeTransformation,
        sim_world: &mut crate::World,
    ) -> u64;
    fn unload_goal(&mut self, plane: u64, tile: [i32; 2], sim_world: &mut crate::World) -> crate::ids::GoalId;
}
#[cfg(test)]
pub trait TileHost: UcHost {
    fn tile_status(&self, unit: u64) -> ([i32; 2], bool);
    fn tile_membership(&mut self, tile: u64, unit: u64, add: bool);
}
#[cfg(test)]
pub trait UcgRust {
    fn initialize_health(&mut self, unit: u64);
    fn hull(&self, unit: u64) -> Hull;
    fn waypoints(&self, unit: u64) -> (usize, [f32; 3]);
}
pub trait PathToward {
    /// `ee_units_mv_path_toward(unit, from, to, snap)`
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool, sim_world: &mut crate::World);
}

/// Walk the footprint from its own tile, even for a size-zero class.
#[cfg(test)]
fn footprint<H: TileHost + ?Sized>(h: &mut H, unit: u64, add: bool, size: i32, [x, y]: [i32; 2]) {
    let (end_x, end_y) = (x.wrapping_add(size), y.wrapping_add(size));
    let tile = h.tile_at([x, y]);
    if tile != 0 {
        h.tile_membership(tile, unit, add);
    }
    for i in x..end_x {
        for j in y..end_y {
            if i == x && j == y {
                continue;
            }
            let tile = h.tile_at([i, j]);
            if tile != 0 {
                h.tile_membership(tile, unit, add);
            }
        }
    }
}

/// `AmbientAddToTile(unit)` (`add`) / `AmbientRemoveFromTile(unit)`: the unit on (off) every map tile of its
/// footprint, its own tile first.
#[cfg(test)]
pub fn ambient_tiles<H: TileHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    add: bool,
    sim_world: &mut crate::World,
) {
    let size = h.class_profile(class, sim_world).tile_size;
    let (tile, _) = h.tile_status(unit);
    footprint(h, unit, add, size, tile);
}

/// `ResourceAddToTile(unit)`: the resource on every tile of its footprint (its own tile first), unless it is queued
/// for deletion.
#[cfg(test)]
pub fn resource_add<H: TileHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    let size = h.class_profile(class, sim_world).tile_size;
    let (tile, queued) = h.tile_status(unit);
    if !queued {
        footprint(h, unit, true, size, tile);
    }
}

/// `ResourceSimpleUnitCreated(unit)`: a new resource unit with the class's resource type and amount.
#[cfg(test)]
pub fn resource_created<H: UcHost + UcgRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    UcgRust::initialize_health(h, unit);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
}

/// `LandUnitCreated(unit)`: a new land unit with its class's resource; the radio man's power.
pub fn land_created<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    base_unit_created(&mut *h, class, crate::ids::UnitHandle::from_u64(unit), sim_world);
    #[cfg(not(test))]
    h.edit_unit(unit, UnitEdit::LandResources(class), sim_world);
    #[cfg(test)]
    {
        h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
        if h.unit_type_id(crate::ids::UnitHandle::from_u64(unit), sim_world) == UNIT_TYPE_RADIO_MAN {
            h.edit_unit(unit, UnitEdit::PowerFromClass, sim_world);
        }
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
pub fn call_paratroop_plane<H: ParatroopHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: u64,
    [x, y]: [i32; 2],
    sim_world: &mut crate::World,
) {
    let (plane_class, plane_profile) = h.class_by_type(UNIT_TYPE_PARATROOPER_PLANE, sim_world);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = plane_profile.cruise;
    t.set_orientation(RotationOrder::Ypr, YAW_PI, 0.0, 0.0);
    let plane = h.create_plane(plane_class, unit, &t, sim_world);
    h.edit_unit(
        plane,
        UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw: YAW_PI, pitch: 0.0, roll: 0.0 }),
        sim_world,
    );
    let mut target = [0.0f32; 3];
    let goal = h.current_goal(crate::ids::UnitHandle::from_u64(unit), sim_world);
    h.read_goal_location(goal, &mut target, sim_world);
    let unload = h.unload_goal(plane, [target[0] as i32, target[1] as i32], sim_world);
    h.queue_goal(crate::ids::UnitHandle::from_u64(plane), Some(unload), sim_world);
    h.edit_unit(plane, UnitEdit::FlightTime(1_000_000), sim_world);
    let start = [t.m[0][3], t.m[1][3], t.m[2][3]];
    h.path_toward(plane, start, target, true, sim_world);
    h.start_unit_action(crate::ids::UnitHandle::from_u64(plane), ACTION_FLY, sim_world);
    h.unit_action_changed(crate::ids::UnitHandle::from_u64(plane), sim_world);
}

/// `NavalUnitCreated(unit)`: a new ship at sea level (z 0), with the class's resource type and amount.
pub fn naval_created<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: u64,
    mut t: GeTransformation,
    sim_world: &mut crate::World,
) {
    base_unit_created(&mut *h, class, crate::ids::UnitHandle::from_u64(unit), sim_world);
    t.m[2][3] = 0.0;
    h.apply_transform(crate::ids::UnitHandle::from_u64(unit), &t.m, sim_world);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
}

/// `NavalHasArrived(unit, value)`: whether the ship may stop (already sinking, a slow request, or at the path's end
/// tile with its speed reached).
// the original's `mCollisionRadius < inValue ? false : true` (a NaN arrives)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
#[cfg(test)]
pub fn naval_arrived<H: UcHost + UcgRust + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: u64,
    value: f32,
    sim_world: &mut crate::World,
) -> bool {
    let hull = h.hull(unit);
    if hull.sinking || value <= ARRIVED_SPEED {
        return true;
    }
    let (count, position) = h.waypoints(unit);
    if h.tile_coords(crate::ids::UnitHandle::from_u64(unit), sim_world)
        == [floor(position[0]) as i32, floor(position[1]) as i32]
        && (count > 1
            || hull.radius >= 2.0
            || (h.queued_goal_at(crate::ids::UnitHandle::from_u64(unit), (0, 1), sim_world).is_some() && {
                let goal = h.current_goal(crate::ids::UnitHandle::from_u64(unit), sim_world);
                goal.is_some() && h.goal_type(goal, sim_world) == GOAL_LOCATION
            }))
    {
        return !(hull.radius < value);
    }
    false
}

/// `UpdateResourceUnit(unit)`: a fish's orbitals; its resources rot, or a rotting unit counts its time down.
pub fn update_resource_unit<H: UcHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    h.advance_orbitals(crate::ids::UnitHandle::from_u64(unit), sim_world);
    h.finish_tick(unit.into(), None, Some(CommandTick::BodyOrResources), sim_world);
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::rec;
    use crate::world::UnitView;

    impl ParatroopHost for crate::units::uc_body::game::SessionGame<'_> {
        fn create_plane(
            &mut self,
            class: Option<UnitClassHandle>,
            creator: u64,
            t: &GeTransformation,
            sim_world: &mut crate::World,
        ) -> u64 {
            let unit = crate::units::uck_dispatch::game::create_unit_at(
                self.records.owner,
                class,
                creator,
                Some(t.m),
                0,
                0,
                sim_world,
            );
            let (plane, load) = self.map_records(
                |world| {
                    let plane = rec::complex_handle_in(world, unit as u64);
                    let load = UnitView::from_world_handle(world, creator)
                        .and_then(|u| u.player_in(world))
                        .map(|p| crate::units::uca_air::CarrierLoad::read(world, plane, p.id() as i32));
                    (plane, load)
                },
                sim_world,
            );
            if let Some(plan) = load {
                crate::units::uca_air::carrier_aircraft(self, plane, plan, sim_world);
            }
            plane
        }
        fn unload_goal(&mut self, plane: u64, tile: [i32; 2], sim_world: &mut crate::World) -> crate::ids::GoalId {
            crate::units::uc_host_fwd::new_unload(
                self.records.owner,
                crate::ids::UnitHandle::from_u64(plane),
                tile,
                sim_world,
            )
        }
    }
}

#[cfg(test)]
#[path = "ucg_ground_tests.rs"]
pub(crate) mod tests;
