//! Time warp remembers the complex unit's actual location and facing on
//! departure. Return searches around the tile saved when the spell was cast.

#[cfg(not(test))]
use super::{
    calamity_class::ClassSnapshot,
    calamity_placement,
    calamity_record::{EeCalamityFields, EeCalamityTile},
    calamity_warp_fx,
};
use crate::units::{
    cls_move::k::{MV_MOVEMENT_AIR, MV_MOVEMENT_SEA},
    rec,
    step::{StepUnit, UnitStep},
    uck_dispatch, unit_geom,
};
use crate::world::{game_hooks::GameWorld, UnitClass};
use crate::World;
#[cfg(not(test))]
use ee_base::math::transform::RotationOrder;
use ee_base::math::{
    types::{Ge3DPoint, GeTransformation},
    um::floor,
};

/// Off the mesh, aircraft use height above zero and ships keep the
/// placement's Z. A standalone world can have a map before publication.
fn ground_at(world: &World, x: f32, y: f32) -> Option<f32> {
    let map = rec::MapSource::Published.select(world).or_else(|| world.map())?;
    let terrain = &map.terrain;
    terrain.is_valid_tile(floor(x) as u32, floor(y) as u32).then(|| terrain.mesh_z(x, y))
}

#[derive(Debug, PartialEq)]
pub(super) enum Departure {
    Absent,
    Finished,
    Away { complex: u64, position: Ge3DPoint, height: f32, yaw: f32 },
}

/// The caller publishes the saved values before taking the unit off the map.
/// Departure leaves an invalid target's tint untouched.
pub(super) fn depart(owner: &dyn GameWorld, target: u64) -> Departure {
    if target == 0 {
        return Departure::Absent;
    }
    UnitStep::for_owner(owner, StepUnit::ComplexOf(target), |step| {
        let Some(key) = step.key else { return Departure::Absent };
        let Some(unit) = step.world.units_mut().get_mut(key) else { return Departure::Absent };
        if unit.rts.mTileX == -10000 || unit.unit.mHitPoints <= 0 {
            return Departure::Finished;
        }
        unit.complex.mIsTinted = false;
        let yaw = unit.physical_model.location.orientation().yaw;
        let [x, y, z] = unit_geom::position_of_in(step.world, step.handle);
        let height = z - ground_at(step.world, x, y).unwrap_or_default();
        Departure::Away { complex: step.handle, position: Ge3DPoint::new(x, y, z), height, yaw }
    })
}

fn adjust_height(world: &World, class: &UnitClass, transform: &mut GeTransformation, height: f32) {
    let (x, y) = (transform.x(), transform.y());
    let ground = ground_at(world, x, y);
    let f = &class.fields;
    if f.mDomains & MV_MOVEMENT_AIR != 0 {
        transform.m[2][3] = height + ground.unwrap_or_default();
    } else if f.mDomains & MV_MOVEMENT_SEA != 0 {
        if let Some(z) = ground {
            let mut point = [x, y, transform.z()];
            uck_dispatch::project_ground(f.mCategory, f.mUnitType, f.mCruiseAltitude, &mut point, |_, _| z);
            transform.m[2][3] = point[2];
        }
    }
}

/// Arrival graphics and sound must run before restoring the unit's transform.
#[cfg(not(test))]
#[must_use]
pub(super) struct Arrival {
    pub(super) effect: Option<u32>,
    complex: u64,
    transform: GeTransformation,
    yaw: f32,
}

#[cfg(not(test))]
impl Arrival {
    pub(super) fn finish(mut self, owner: &dyn GameWorld) {
        self.transform.set_orientation(RotationOrder::Ypr, self.yaw, 0., 0.);
        calamity_placement::set_transformation(owner, self.complex, &self.transform);
    }
}

#[cfg(not(test))]
pub(super) fn return_target(
    owner: &dyn GameWorld,
    class: &ClassSnapshot,
    target: u64,
    tile: EeCalamityTile,
    fields: &EeCalamityFields,
) -> Option<Arrival> {
    if target == 0 {
        return None;
    }
    let (key, complex, placement) = UnitStep::for_owner(owner, StepUnit::ComplexOf(target), |step| {
        let key = step.key?;
        step.world.units_mut().get_mut(key)?.complex.mIsTinted = true;
        let unit = step.world.units().get(key)?;
        let placement = calamity_placement::search(step.world, class, unit, [tile.mX, tile.mY]);
        Some((key, step.handle, placement))
    })?;
    let Some(mut transform) = placement.and_then(|request| calamity_placement::find_placement(owner, &request)) else {
        crate::units::unit_calls::game::kill_for(owner, complex, true, false, false);
        return None;
    };
    // Placement can run unit callbacks. Read the live class on resumption.
    let pose = rec::with_world_unit_in(owner, key, |world, id, unit| {
        let class = world.class(unit.unit.mUnitClass?)?;
        adjust_height(world, class, &mut transform, fields.mFloatPlaceHolder1);
        let at = Ge3DPoint::new(transform.x(), transform.y(), transform.z());
        Some(calamity_warp_fx::Pose::read(world, id, unit, Some(at)))
    })??;
    let effect = calamity_warp_fx::arrival(owner, pose, class);
    Some(Arrival { effect, complex, transform, yaw: fields.mFloatPlaceHolder2 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_ids::EEUnitCategory;
    use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use crate::world::{game_hooks::TestOwner, Map, Unit};
    use ee_base::math::transform::RotationOrder;

    fn terrain() -> World {
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.terrain.create_flat_mesh(8, 8);
        for x in 4..=5 {
            for y in 4..=5 {
                map.terrain.set_z(x, y, 2.);
            }
        }
        world.install_map(map);
        world
    }

    fn placement(z: f32) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 4.5;
        t.m[1][3] = 4.5;
        t.m[2][3] = z;
        t
    }

    #[test]
    fn departure_remembers_the_parent_and_invalid_departures_leave_tint_alone() {
        let mut world = terrain();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = 4;
        unit.unit.mHitPoints = 1;
        unit.complex.mIsTinted = true;
        let mut t = placement(5.);
        t.set_orientation(RotationOrder::Ypr, 1., 0., 0.);
        unit.physical_model.location = t;
        let (id, complex) = world.units_mut().insert(unit, false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, target) = world.units_mut().insert(part, false);
        let owner = TestOwner(std::sync::Mutex::new(world));
        assert_eq!(depart(&owner, 0), Departure::Absent);
        assert_eq!(
            depart(&owner, target),
            Departure::Away { complex, position: Ge3DPoint::new(4.5, 4.5, 5.), height: 3., yaw: t.yaw() }
        );
        assert!(!owner.0.lock().unwrap().units().get(id).unwrap().complex.mIsTinted);
        for (tile, hp) in [(-10000, 1), (4, 0)] {
            {
                let mut world = owner.0.lock().unwrap();
                let unit = world.units_mut().get_mut(id).unwrap();
                unit.rts.mTileX = tile;
                unit.unit.mHitPoints = hp;
                unit.complex.mIsTinted = true;
            }
            assert_eq!(depart(&owner, target), Departure::Finished);
            assert!(owner.0.lock().unwrap().units().get(id).unwrap().complex.mIsTinted);
        }
    }

    #[test]
    fn return_applies_aircraft_clearance_before_sea_rules_and_skips_off_mesh_ship_projection() {
        let world = terrain();
        let mut class = UnitClass::new();
        class.fields.mCategory = EEUnitCategory::kUnitCategoryNaval as u32;
        let mut at = placement(-1.);
        class.fields.mDomains = MV_MOVEMENT_AIR | MV_MOVEMENT_SEA;
        adjust_height(&world, &class, &mut at, 6.);
        assert_eq!(at.z(), 8.);
        at = placement(-1.);
        class.fields.mDomains = MV_MOVEMENT_SEA;
        adjust_height(&world, &class, &mut at, 6.);
        assert_eq!(at.z(), 0.);
        at = placement(-1.);
        at.m[0][3] = -0.25;
        adjust_height(&world, &class, &mut at, 6.);
        assert_eq!(at.z(), -1.);
        class.fields.mDomains = MV_MOVEMENT_AIR;
        adjust_height(&world, &class, &mut at, 6.);
        assert_eq!(at.z(), 6.);
    }
}
