//! Presentation inputs for placement. Screen queries use the position at
//! preview entry and only run when the simulation reaches the corresponding pick.

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_sim::app::ghosts::{GhostPreview, MediaStep};
use ee_sim::units::ghost_body::{fill_square, Class, GhostHost, Placement};
#[cfg(not(test))]
use ee_sim::units::ghost_body::{preview_gate, preview_placement};
use ee_sim::World;
use std::panic::Location;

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

/// Keep the preview section held while callbacks run without an arena borrow.
/// A callback can replace or append another ghost before we remove this one.
pub(super) fn clear_locked(owner: &crate::sim_world::WorldCell) {
    let mut finished = None;
    loop {
        let step = MediaStep::DestroyNext { finished };
        let Some(media) = owner.update(Location::caller(), |world| step.prepare(world)) else { break };
        finished = Some(media.id);
        media.unload(owner);
    }
}

impl GhostHost for Preview<'_> {
    type Records = World;
    fn read_ghosts<R>(&self, read: impl FnOnce(&World) -> R) -> R {
        self.owner.inspect(Location::caller(), read)
    }
    fn edit_ghosts<R>(&mut self, edit: impl FnOnce(&mut World) -> R) -> R {
        self.owner.update(Location::caller(), edit)
    }
    type Guard = ee_base::ts::ReentrantArcGuard;
    fn lock(&self) -> Self::Guard {
        self.preview.section.lock_arc()
    }
    fn changed(&mut self, on: bool) {
        self.preview.set_visible(on);
    }
    fn clear(&mut self) {
        // Creation holds the preview section across clearing and publication.
        clear_locked(self.owner);
    }
    fn create(&mut self, class: Class, player: u64, no_media: bool) -> u64 {
        if class.handle == 0 {
            return 0;
        }
        let step = MediaStep::Create { kind: class.kind as u32 as usize, player };
        self.edit_ghosts(|world| step.prepare(world))
            .expect("newly registered placement")
            .load(self.owner, class, player, no_media)
    }
    fn wall_piece(&mut self, index: i32) -> (usize, bool) {
        let mut flag = false;
        let part = ee_sim::units::ucb_release::game::ee_units_ucb_wall_piece_part(index, &mut flag);
        (part as usize, flag)
    }
    fn can_place(&mut self, p: Placement, at: [f32; 3], x: i32, y: i32) -> bool {
        ee_sim::units::uu_adapt::can_place_at(
            self.owner,
            p.free_camera,
            (p.player, p.class.kind as i32),
            at,
            [x, y],
            false,
            0,
        )
    }
    fn space_site_open(&self, p: Placement) -> bool {
        p.space_site_open(self.owner)
    }
    fn space_yaw(&self, [x, y]: [i32; 2]) -> f32 {
        self.read_ghosts(|mut world| ee_sim::units::uu_cloak::space_dock_yaw(&mut world, x, y))
    }
    fn facing(&self, tile: [i32; 2], airport: bool) -> usize {
        self.read_ghosts(|world| Placement::facing_in(world, tile, airport))
    }
    fn release(&mut self, unit: u64) {
        ee_sim::units::cu_fwd_view::release_unit_ref_in(self.owner, unit);
    }
    fn farm_slot(&mut self, tile: [i32; 2], direction: i32) -> [i32; 2] {
        ee_sim::units::uu_ffi::slot_tile(self.owner, tile[0], tile[1], direction)
    }
    fn in_view(&self) -> bool {
        let r = super::rast::game_viewport_ref().view_rectangle;
        let pt = self.screen;
        pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
    }

    fn ground(&mut self) -> (bool, [f32; 3]) {
        let mut tile = core::ptr::null_mut();
        let mut point = Ge3DPoint::default();
        let found = super::utilities::ee_gamecpp_point_unit_or_tile(
            core::ptr::from_ref(&self.screen).cast(),
            &mut tile,
            core::ptr::from_mut(&mut point).cast(),
            true,
        );
        (found, [point.x, point.y, point.z])
    }

    fn pick(&self) -> u64 {
        super::picker::pick_default_at(self.owner, [self.screen.x, self.screen.y], 0, true) as u64
    }

    fn cursor_tile(&self) -> [i32; 2] {
        let mut out = [0; 2];
        let [x, y] = &mut out;
        let mut tile = core::ptr::null_mut();
        super::utilities::ee_gamecpp_point_tile_xy(core::ptr::from_ref(&self.screen).cast(), &mut tile, x, y, true);
        out
    }
}

#[cfg(not(test))]
pub(crate) fn preview_at(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: Ge2DPoint,
) {
    preview_placement(&mut Preview { screen, owner, preview: &session.ghost_units });
}

#[cfg(not(test))]
pub(crate) fn preview_gate_at(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: Ge2DPoint,
    direction: &mut i32,
) {
    let mut d = i64::from(*direction);
    preview_gate(&mut Preview { screen, owner, preview: &session.ghost_units }, &mut d);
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
    ghost: u64,
) {
    fill_square(&mut footprint(owner, &session.ghost_units), ghost);
}
