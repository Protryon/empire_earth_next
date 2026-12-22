//! Combat geometry, visibility and mobile target positions.
#[cfg(not(test))]
pub(super) use game::*;
#[cfg(not(test))]
mod game {
    use crate::combat::world::Obstruction;
    use crate::ids::UnitHandle;
    use crate::world::game_hooks::GameWorld;
    use crate::world::view::UnitView;
    use ee_base::math::types::Ge3DPoint;

    pub(crate) fn obstruction(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<Obstruction> {
        let (blocked, blocker, x, y) = crate::units::uu_line::game::line_blocked_with_blocker(
            owner,
            UnitHandle::opt_u64(unit),
            UnitHandle::opt_u64(target),
            sim_world,
        );
        if !blocked {
            return None;
        }
        let blocker = blocker.and_then(UnitHandle::from_u64);
        Some(blocker.map_or(Obstruction::Terrain([x, y]), Obstruction::Unit))
    }
    pub(crate) fn wall_spot(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: &mut Ge3DPoint,
        sim_world: &crate::World,
    ) -> bool {
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::wall_spot_in(
            owner,
            UnitHandle::opt_u64(unit),
            UnitHandle::opt_u64(target),
            &mut p,
            sim_world,
        );
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
    pub(crate) fn nearby_allies(world: &crate::World, unit: Option<UnitHandle>, radius: f32) -> Vec<UnitHandle> {
        let center = UnitView::from_world_handle(world, unit).map_or([0.; 3], |u| u.location_in(world));
        let near = crate::units::uu_ffi::units_near_in(world, center, radius);
        near.into_iter().filter_map(UnitHandle::from_u64).collect()
    }
    pub(crate) fn firing_ring(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: &mut Ge3DPoint,
        sim_world: &crate::World,
    ) -> bool {
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::pick_tile_near_in(
            owner,
            (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target)),
            crate::units::uu_ffi::Approach::Firing,
            &mut p,
            sim_world,
        );
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
}
