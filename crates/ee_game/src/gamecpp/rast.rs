//! The 3D scene's draw state, the game's viewport and the maps' drawing resources, as the render objects and the
//! camera reach them.

use ee_render::renderer::scene_state::SceneState;
use ee_render::renderer::terrain_state::TerrainRender;
use ee_render::renderer::Renderer;
use ee_sim::geom::viewport::GeViewport;
use ee_sim::ids::{HandleKey, MapHandle};

/// `gScreenIndex` (a reference to the preferences' `mScreenID`: global_objects.rs).
pub(crate) fn screen_index() -> u32 {
    super::records::with_settings(|s| s.mScreenID) as u32
}

// ---- the 3D scene's draw state (the renderer's: R4 step 5 part 2)

/// The 3D scene's draw state, to read or set: the render states, ambient, fog, viewport and water clock the 3D draws
/// set (the lighting set-ups, the render objects' scenes, the command units' arrow) and the renderer's recorders read.
pub(crate) fn scene<R>(graphics: &ee_render::renderer::system::Graphics, f: impl FnOnce(&mut SceneState) -> R) -> R {
    graphics.access(|g| scene_in(g, f))
}

/// [`scene`] for a caller that holds the graphics system.
pub(crate) fn scene_in<R>(g: &mut ee_render::renderer::system::System, f: impl FnOnce(&mut SceneState) -> R) -> R {
    f(g.renderer().scene_state_mut())
}

/// A viewport set for the 3D scene (its view rectangle and depth range) and, its rectangle, for the frame's clears.
pub(crate) fn scene_viewport(g: &mut ee_render::renderer::system::System, viewport: &GeViewport) {
    g.set_view(viewport.view_rectangle);
    let (near, far) = (viewport.near_depth, viewport.far_depth);
    scene_in(g, |s| s.set_viewport(viewport.view_rectangle, near, far));
}

/// `Light(mesh)`: the lights the visible terrain's `visible_rows` tile rows are lit with (None with none).
pub(crate) fn light_terrain(
    r: &mut Renderer,
    visible_rows: usize,
) -> Option<ee_render::renderer::terrain::TerrainLights> {
    r.gather_terrain_lights(visible_rows)
}

/// `TransformToCamera(mesh, viewport, scale, water_only, orthographic)`: the water's ripple and its clock.
pub(crate) fn transform_to_camera(
    g: &mut ee_render::renderer::system::System,
    render: &TerrainRender,
    scale: f32,
    water_only: bool,
) -> (ee_render::renderer::terrain::Ripple, f32) {
    let (rows, water) = (render.visible_rows().len(), render.visible_water_percentage());
    scene_in(g, |s| s.transform_to_camera(rows, water, scale, water_only))
}

// ---- the viewports (GEViewport's inline members over its Rust record)

/// The game's viewport (`gViewport`): the main view's camera, clipping, projections and rectangles.
static GAME_VIEWPORT: std::sync::LazyLock<parking_lot::RwLock<GeViewport>> =
    std::sync::LazyLock::new(|| parking_lot::RwLock::new(GeViewport::default()));

/// A copy of the game's viewport.
pub(crate) fn game_viewport() -> GeViewport {
    *GAME_VIEWPORT.read()
}

/// The game's viewport changed by `change` (which must not read it again: the viewport is locked for the call).
pub(crate) fn update_game_viewport<R>(change: impl FnOnce(&mut GeViewport) -> R) -> R {
    change(&mut GAME_VIEWPORT.write())
}

/// Copy the frame's settings without holding its lock across draw calls.
pub(crate) fn frame_viewport(g: &mut ee_render::renderer::system::System) -> GeViewport {
    g.renderer().media().camera.frame.snapshot()
}

/// Publish the game viewport immediately after each change. The frame
/// viewport is separate and can have a different projection while drawing.
pub(crate) fn publish_projection(camera: &ee_render::camera::GameCamera, viewport: &GeViewport) {
    camera.set_projection(*viewport, super::orthographic());
}

/// The active and staged maps can coexist. Their drawing resources belong
/// to the game session, keyed by the map's stable handle until map deletion.
#[derive(Default)]
pub(crate) struct TerrainViews(parking_lot::RwLock<std::collections::BTreeMap<MapHandle, TerrainRender>>);

impl TerrainViews {
    pub(crate) fn attach(&self, map: MapHandle, render: TerrainRender) {
        use std::collections::btree_map::Entry;
        match self.0.write().entry(map) {
            Entry::Vacant(entry) => {
                entry.insert(render);
            }
            Entry::Occupied(_) => panic!("map already has terrain resources"),
        }
    }

    /// Detach before releasing textures. Media callbacks may use other maps.
    pub(crate) fn take(&self, map: MapHandle) -> TerrainRender {
        self.0.write().remove(&map).expect("map terrain resources")
    }

    pub(crate) fn read(&self, map: impl HandleKey<MapHandle>) -> parking_lot::MappedRwLockReadGuard<'_, TerrainRender> {
        let map = map.key().expect("installed map");
        parking_lot::RwLockReadGuard::map(self.0.read_recursive(), |views| &views[&map])
    }

    pub(crate) fn write(
        &self,
        map: impl HandleKey<MapHandle>,
    ) -> parking_lot::MappedRwLockWriteGuard<'_, TerrainRender> {
        let map = map.key().expect("installed map");
        parking_lot::RwLockWriteGuard::map(self.0.write(), |views| views.get_mut(&map).expect("map terrain resources"))
    }

    #[cfg(test)]
    pub(crate) fn contains(&self, map: MapHandle) -> bool {
        self.0.read().contains_key(&map)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn states_are_the_headers() {
        use ee_render::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
        assert_eq!((ZBufferMode::Disabled as u32, ZBufferMode::TestOnly as u32), (0, 2));
        assert_eq!(CompareFunction::LessEqual as u32, 2);
        assert_eq!(CullMode::None as u32, 0);
        assert_eq!((BlendFactor::SrcAlpha as u32, BlendFactor::InvSrcAlpha as u32), (4, 5));
    }
}
