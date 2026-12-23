//! Presentation inputs for placement. Screen queries use the position at
//! preview entry and only run when the simulation reaches the corresponding pick.

use ee_base::math::types::Ge2DPoint;
use ee_sim::app::ghosts::{self, GhostPreview};
use ee_sim::ids::{GhostId, PlayerHandle, UnitHandle};
use ee_sim::units::ghost_body::{fill_square, Class, GhostHost, Placement};
#[cfg(not(test))]
use ee_sim::units::ghost_body::{preview_gate, preview_placement};
use ee_sim::World;

/// An editor action can run after its originating tab has gone away.
/// Keep its placement section paired with the arena that owns those ghosts.
#[derive(Clone)]
pub(crate) struct PlacementOwner {
    pub(crate) world: &'static crate::sim_world::WorldCell,
    pub(crate) preview: std::sync::Arc<ee_sim::app::ghosts::GhostPreview>,
}
impl PlacementOwner {
    pub(crate) fn new(
        world: &'static crate::sim_world::WorldCell,
        session: &ee_sim::world::game_hooks::SharedWorld,
    ) -> Self {
        Self { world, preview: session.ghost_units.clone() }
    }
}

struct Preview<'a> {
    screen: Ge2DPoint,
    owner: &'a crate::sim_world::WorldCell,
    preview: &'a GhostPreview,
}

impl GhostHost for Preview<'_> {
    type Records = World;
    fn read_ghosts<R>(&self, read: impl FnOnce(&World) -> R, sim_world: &ee_sim::World) -> R {
        read(sim_world)
    }
    fn edit_ghosts<R>(&mut self, edit: impl FnOnce(&mut World) -> R, sim_world: &mut ee_sim::World) -> R {
        edit(sim_world)
    }
    type Guard = ee_base::ts::ReentrantArcGuard;
    fn lock(&self) -> Self::Guard {
        self.owner.ghost_section.lock_arc()
    }
    fn changed(&mut self, on: bool) {
        self.preview.set_visible(on);
    }
    fn clear(&mut self, sim_world: &mut ee_sim::World) {
        // Creation holds the preview section across clearing and publication.
        ghosts::clear_in(sim_world);
    }
    fn create(&mut self, class: Class, player: Option<PlayerHandle>, sim_world: &mut ee_sim::World) -> Option<GhostId> {
        class.handle?;
        Some(ghosts::create_in(sim_world, class.kind as u32 as usize, player))
    }
    fn wall_piece(&mut self, index: i32) -> (usize, bool) {
        let (part, corner) = ee_sim::units::ucb_release::wall_piece_part(i64::from(index));
        (part as usize, corner)
    }
    fn can_place(&mut self, p: Placement, at: [f32; 3], x: i32, y: i32, sim_world: &ee_sim::World) -> bool {
        self.read_ghosts(
            |world| {
                ee_sim::units::uu_adapt::can_place_at(
                    world,
                    p.free_camera,
                    (p.player, p.class.kind as i32),
                    at,
                    [x, y],
                    false,
                    0,
                )
            },
            sim_world,
        )
    }
    fn space_site_open(&self, p: Placement, sim_world: &ee_sim::World) -> bool {
        self.read_ghosts(|world| p.space_site_open(world), sim_world)
    }
    fn space_yaw(&self, [x, y]: [i32; 2], sim_world: &ee_sim::World) -> f32 {
        self.read_ghosts(|mut world| ee_sim::units::uu_cloak::space_dock_yaw(&mut world, x, y), sim_world)
    }
    fn facing(&self, tile: [i32; 2], airport: bool, sim_world: &ee_sim::World) -> usize {
        self.read_ghosts(|world| Placement::facing_in(world, tile, airport), sim_world)
    }
    fn release(&mut self, unit: UnitHandle, sim_world: &mut ee_sim::World) {
        ee_sim::units::cu_fwd_view::release_unit_ref_in(self.owner, Some(unit), sim_world);
    }
    fn in_view(&self) -> bool {
        let r = super::rast::game_viewport().view_rectangle;
        let pt = self.screen;
        pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
    }

    fn ground(&mut self, sim_world: &ee_sim::World) -> (bool, [f32; 3]) {
        let pick = super::utilities::point_unit_or_tile_on(sim_world.rts_record.mMap, self.screen, true, sim_world);
        let point = pick.position;
        (pick.hit, [point.x, point.y, point.z])
    }

    fn pick(&self, sim_world: &mut ee_sim::World) -> Option<UnitHandle> {
        super::picker::pick_default_at(self.owner, [self.screen.x, self.screen.y], 0, true, sim_world)
    }

    fn cursor_tile(&self, sim_world: &ee_sim::World) -> [i32; 2] {
        super::utilities::point_tile_xy_on(sim_world.rts_record.mMap, self.screen, true, sim_world).position
    }

    #[cfg(not(test))]
    fn has_judge(&self, sim_world: &ee_sim::World) -> bool {
        crate::mods::editor::asks_can_place(sim_world)
    }
    #[cfg(not(test))]
    fn judge(&mut self, p: Placement, sim_world: &ee_sim::World) -> bool {
        let player = sim_world.script_player(p.player);
        crate::mods::editor::can_place(sim_world, p.class.kind as i32, player, p.tile, p.placeable)
    }
}

#[cfg(not(test))]
pub(crate) fn preview_at(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: Ge2DPoint,
    sim_world: &mut ee_sim::World,
) {
    preview_placement(&mut Preview { screen, owner, preview: &session.ghost_units }, sim_world);
}

#[cfg(not(test))]
pub(crate) fn preview_gate_at(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: Ge2DPoint,
    direction: &mut i32,
    sim_world: &mut ee_sim::World,
) {
    let mut d = i64::from(*direction);
    preview_gate(&mut Preview { screen, owner, preview: &session.ghost_units }, &mut d, sim_world);
    *direction = d as i32;
}

/// Wall construction and the headless editor only require footprint queries.
/// Building this host must not read the viewport or the mouse.
pub(crate) fn footprint<'a>(
    owner: &'a crate::sim_world::WorldCell,
    preview: &'a ee_sim::app::ghosts::GhostPreview,
) -> impl ee_sim::units::ghost_body::GhostHost + 'a {
    Preview { screen: Ge2DPoint::default(), owner, preview }
}

pub(crate) fn fill_ghost_square(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    ghost: GhostId,
    sim_world: &mut ee_sim::World,
) {
    fill_square(&mut footprint(owner, &session.ghost_units), ghost, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::units::{ghost_body::GhostRecords, ghost_make};

    #[test]
    fn a_class_the_world_does_not_have_gets_no_ghost() {
        let owner = crate::sim_world::WorldCell::isolated();
        let preview = GhostPreview::default();
        let world = &mut World::new();
        let host = &mut footprint(&owner, &preview);
        let count = |world: &World| world.parts::<0>(0).0;
        ghost_make::create(host, i64::from(ee_data::known::unit::B_AIRPORT), None, 0., false, world);
        assert_eq!(count(world), 0);
        ghost_make::create_gate(host, 0., None, None, world);
        assert_eq!(count(world), 0);
    }
}
