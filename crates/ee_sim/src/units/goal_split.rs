//! Goal decisions that need two or more records from the same simulation tick.
use crate::ids::{PlayerHandle, UnitHandle};
use crate::world::game_hooks::GameWorld;
use ee_base::math::types::Ge3DPoint;

/// `kResourceStone`
const RESOURCE_STONE: u64 = 4;
/// The carrier and destination belong to the same simulation tick. Release
/// both records before depositing, which can change the load and play audio.
pub(super) fn deposit_allowed(
    owner: &dyn GameWorld,
    unit: UnitHandle,
    container: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    super::rec::with_world_unit_in(
        owner,
        unit,
        |world, _, carrier| {
            carrier.unit.mResourceAmount > 0
                && world.units().get_by_handle(container).is_some_and(|target| {
                    let accepted = target.unit.mResourceType;
                    u64::from(accepted) == RESOURCE_ANY || accepted == carrier.unit.mResourceType
                })
        },
        sim_world,
    )
    .unwrap_or(false)
}

/// `kResourceAny`
pub(super) const RESOURCE_ANY: u64 = 1;

#[derive(Clone, Copy, Default)]
pub struct GatherTime {
    pub ticks: i32,
    /// Stone uses raw ticks and never reads the game variant table.
    work_factor: Option<f32>,
}

impl GatherTime {
    pub(super) fn read(world: &crate::World, unit: UnitHandle, resource: Option<UnitHandle>) -> Self {
        use crate::world::UnitView;
        let target = UnitView::from_world_handle(world, resource).expect("a resource handle");
        let land =
            target.class_in(world).is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.category() as usize));
        let kind = target.resource_type();
        let index = crate::units::uu_reads::resource_index(kind, target.has_tile_node(), land);
        let ticks = UnitView::from_world_handle(world, unit)
            .and_then(|u| u.stats())
            .and_then(|s| s.upgrade().fields.mGatherTimes.get(index as usize).copied())
            .unwrap_or_default();
        let work_factor = (kind != RESOURCE_STONE)
            .then(|| crate::world::view::game_variant(world).unwrap_or_default().mWorkTimeFactor);
        Self { ticks, work_factor }
    }

    pub(super) fn start(world: &mut crate::World, unit: UnitHandle, resource: Option<UnitHandle>) {
        let ticks = Self::read(world, unit, resource).work_ticks();
        let _ = super::uc_body::UnitEdit::WorkTimer(ticks).apply_in(world, unit);
    }

    fn work_ticks(self) -> i32 {
        self.work_factor.map_or(self.ticks, |factor| ee_base::math::um::lrintf(factor * self.ticks as f32))
    }
}

/// Contact uses full 3D positions, unlike planar work reach.
pub(crate) fn contact_distance(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> f32 {
    use super::unit_geom::{geometry_in, position, position_of_in};
    geometry_in(world, target, |world, other| {
        let [x, y, z] = position(other);
        let target = Ge3DPoint { x, y, z };
        let [x, y, z] = position_of_in(world, unit?);
        Some(Ge3DPoint { x, y, z }.distance_to_squared(target))
    })
    .expect("a live target")
}

/// Resolve the next live link again after each selected-unit UI post.
pub(super) fn next_part_health(world: &crate::World, current: UnitHandle) -> Option<(UnitHandle, Option<i64>)> {
    let id = world.units().get_by_handle(current)?.complex.mNextPart?;
    let part = crate::world::UnitView::from_world_id(world, id)?;
    Some((part.key(), part.stats().map(|stats| stats.max_hit_points())))
}

#[cfg(test)]
#[path = "goal_split_tests.rs"]
mod tests;
