//! Apply queued editor paint and selection actions to the live world.

use ee_base::math::types::GeRectangle;

use crate::editor::editor_actions::{apply_lasso, AmbientUnits, ElevationChange, PaintRef, SeaHost, SeaRect, SeuHost};
use crate::editor::editor_seax;
use crate::editor::editor_seax_ffi::{self, Seax};

use crate::sim_world::WorldCell;
struct Host<'a> {
    owner: Option<&'a WorldCell>,
    camera: Option<&'a ee_sim::world::camera_targets::CameraTargets>,
}

fn map(world: &ee_sim::World) -> usize {
    crate::gamecpp::records::world_rts(&world.shared).mMap as usize
}
impl SeaHost for Host<'_> {
    fn has_tile(&self, [x, y]: [i32; 2], world: &ee_sim::World) -> bool {
        crate::gamecpp::map::map_tile(map(world), x as i64, y as i64, world) != 0
    }
    fn point_height(&mut self, point: [i32; 2], world: &mut ee_sim::World) -> Option<f32> {
        editor_seax::point_height(&mut Seax(self.owner), point, world)
    }
    fn ambient(&mut self, terrain: i32, world: &mut ee_sim::World) -> AmbientUnits {
        editor_seax::ambient(&mut Seax(self.owner), terrain, world)
    }
    fn ambient_class(&self, terrain: i32, index: i32) -> i32 {
        crate::gamecpp::db_media::editor_terrain(terrain).and_then(|t| t.class(index)).unwrap_or(0) as i32
    }
    fn seed(&self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn elevation_tool(&self) -> crate::editor::editor_elevation::ElevationTool {
        use editor_seax::SeaxHost;
        Seax(self.owner).elevation_tool()
    }
    fn raise(&mut self, r: SeaRect, c: ElevationChange, world: &mut ee_sim::World) -> SeaRect {
        editor_seax::raise(&mut Seax(self.owner), r, c, world)
    }
    fn stop_follow(&mut self, world: &mut ee_sim::World) {
        editor_seax::stop_following(&mut Seax(self.owner), self.camera.expect("queued paint camera"), world)
    }
    fn paint(&mut self, r: SeaRect, t: i32, x: i32, world: &mut ee_sim::World) {
        crate::gamecpp::map_more::paint_rect(
            self.owner.expect("queued paint owner"),
            map(world),
            [r.left, r.right, r.top, r.bottom],
            t,
            x,
            world,
        );
    }
    fn plant(&mut self, class: i32, tile: [i32; 2], world: &mut ee_sim::World) {
        editor_seax::plant(&mut Seax(self.owner), class, tile, world)
    }
    fn cliffs(&mut self, r: SeaRect, world: &mut ee_sim::World) {
        crate::gamecpp::map_more::update_cliffs(
            self.owner.expect("queued paint owner"),
            map(world),
            [r.left, r.right, r.bottom, r.top],
            world,
        );
    }
    fn remove_flat(&mut self, r: SeaRect, world: &mut ee_sim::World) {
        crate::gamecpp::map_more::remove_flat_cliffs(
            self.owner.expect("queued paint owner"),
            map(world),
            [r.left, r.right, r.bottom, r.top].map(|v| v as u32),
            world,
        );
    }
    fn redraw(&mut self, r: SeaRect, world: &mut ee_sim::World) {
        crate::gamecpp::minimap::ee_gamecpp_minimap_redraw_rect([r.left, r.right, r.top, r.bottom], world);
    }
    fn refresh(&mut self, world: &mut ee_sim::World) {
        crate::gamecpp::minimap::ee_gamecpp_minimap_refresh(world);
    }
    fn store_tile(&mut self, world: &mut ee_sim::World) {
        crate::editor::editor_groups_ffi::store_mouse_tile(world);
    }
    fn elevation_changed(&mut self, r: SeaRect, world: &mut ee_sim::World) {
        if let Some(fx) = crate::gamecpp::fx_world::current(world) {
            crate::sim_world::WorldScope::outputs(world).apply(|scope| {
                fx.elevation_changed(scope.token(), r.left.into(), r.top.into(), r.right.into(), r.bottom.into(), world)
            });
        }
    }
    fn tile_units(&mut self, x: i32, y: i32, sim_world: &mut ee_sim::World) -> Vec<(usize, bool)> {
        editor_seax::tile_units(&mut Seax(self.owner), x, y, sim_world)
    }
    fn remove_unit(&mut self, unit: usize, sim_world: &mut ee_sim::World) {
        editor_seax::remove_unit(&mut Seax(self.owner), unit, sim_world)
    }
}

impl PaintRef {
    pub(crate) fn queue_area(&self, [left, top, right, bottom]: [i32; 4], world: &mut ee_sim::World) -> bool {
        self.with(|paint| {
            paint.set_area(&mut Host { owner: None, camera: None }, SeaRect { left, top, right, bottom }, world)
        })
        .unwrap_or(false)
    }
    pub(crate) fn run(
        &self,
        owner: &WorldCell,
        camera: &ee_sim::world::camera_targets::CameraTargets,
        world: &mut ee_sim::World,
    ) {
        self.with(|paint| paint.run(&mut Host { owner: Some(owner), camera: Some(camera) }, world));
    }
}

pub(crate) struct Selection<'a>(pub &'a WorldCell);

impl SeuHost for Selection<'_> {
    fn op(&mut self, op: u32, unit: usize, a: isize, f: f32, sim_world: &mut ee_sim::World) -> usize {
        if let Some(r) = editor_seax::seu(&mut Seax(Some(self.0)), op, unit, a, f, sim_world) {
            return r;
        }
        let (i, mut f) = ([0i32; 8], [f, 0.0, 0.0, 0.0]);
        let op = editor_seax::EE_SCREENS_SEAX_SEU + op;
        editor_seax_ffi::host(Some(self.0), op, unit, a as usize, None, &i, &mut f, sim_world) as usize
    }
    fn pick(&mut self, rectangle: GeRectangle, unit_type: i32, sim_world: &ee_sim::World) -> Vec<u32> {
        crate::gamecpp::picker::pick_ids(&rectangle, crate::gamecpp::picker::PickScope::Pickable, unit_type, sim_world)
    }
}

impl Selection<'_> {
    pub(crate) fn lasso(&mut self, message: usize, world: &mut ee_sim::World) {
        if message != 0 {
            let rectangle = crate::gamecpp::mrecord::rectangle(message);
            apply_lasso(self, message, rectangle, world);
        }
    }
}
