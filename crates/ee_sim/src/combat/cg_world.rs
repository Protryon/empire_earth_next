//! Combat geometry, visibility and mobile target positions.
#[cfg(not(test))]
pub(super) use game::*;
#[cfg(not(test))]
mod game {
    use crate::combat::world::Obstruction;
    use crate::world::game_hooks::GameWorld;
    use crate::world::view::UnitView;
    use ee_base::math::types::Ge3DPoint;

    pub(crate) fn obstruction(
        owner: &dyn GameWorld,
        unit: u64,
        target: u64,
        sim_world: &crate::World,
    ) -> Option<Obstruction> {
        let (blocked, blocker, x, y) =
            crate::units::uu_line::game::line_blocked_with_blocker(owner, unit, target, sim_world);
        if !blocked {
            return None;
        }
        let blocker = blocker.unwrap_or(0);
        Some(if blocker == 0 { Obstruction::Terrain([x, y]) } else { Obstruction::Unit(blocker) })
    }
    pub(crate) fn wall_spot(
        owner: &dyn GameWorld,
        unit: u64,
        target: u64,
        point: &mut Ge3DPoint,
        sim_world: &crate::World,
    ) -> bool {
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::wall_spot_in(owner, unit, target, &mut p, sim_world);
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
    pub(crate) fn nearby_allies(world: &crate::World, unit: u64, radius: f32) -> Vec<u64> {
        let center = UnitView::from_world_handle(world, unit).map_or([0.; 3], |u| u.location_in(world));
        crate::units::uu_ffi::units_near_in(world, center, radius)
    }
    pub(crate) fn firing_ring(
        owner: &dyn GameWorld,
        unit: u64,
        target: u64,
        point: &mut Ge3DPoint,
        sim_world: &crate::World,
    ) -> bool {
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::pick_tile_near_in(
            owner,
            (unit, target),
            crate::units::uu_ffi::Approach::Firing,
            &mut p,
            sim_world,
        );
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
}
