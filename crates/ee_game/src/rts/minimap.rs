//! The minimap between the simulation and the screen.
//!
//! The simulation only says what changed ([`ee_sim::app::minimap::Changes`] in its World). The simulation's
//! thread owns the working map, takes the changes after each tick (or, with no tick running, as soon as it can
//! have the World) and publishes a finished [`Snapshot`]. Graphics and the UI read the latest one: neither waits
//! for the other, and a map one tick old is fine.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::app::minimap::{EeAppMiniMap, Pixels};
use ee_base::math::types::{Ge2DPoint, GeRectangle, GeTransformation};
use ee_render::view::minimap::{transforms, MapExtent};
use ee_sim::app::minimap::Change;

/// What the minimap shows, complete and never changed again. The pixels are shared with the working map until it
/// changes them.
#[derive(Clone)]
pub struct Snapshot {
    /// Different for every snapshot of a session.
    pub revision: u64,
    pub pixels: Pixels,
    pub map_to_pixel: GeTransformation,
    pub pixel_to_map: GeTransformation,
    /// The tile of the active flare.
    pub flare: Option<[f32; 2]>,
}

/// How the interface last laid the minimap out.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    /// Screen to map; the identity until a minimap is laid out.
    pub(crate) pixel_to_map: GeTransformation,
    /// The map's edges on the screen: a click past them counts as one on the edge.
    pub(crate) bounds: GeRectangle,
}

impl Layout {
    const NONE: Self = Self {
        pixel_to_map: GeTransformation::IDENTITY,
        bounds: GeRectangle { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
    };
}

/// The session's latest snapshot. Its lock guards only the exchange of the pointer.
#[derive(Default)]
pub struct Published {
    latest: Mutex<Option<Arc<Snapshot>>>,
    revision: std::sync::atomic::AtomicU64,
    /// The World may hold changes: a hint for the thread's idle loop, which has no World to ask.
    pending: AtomicBool,
    /// A click queued before the map was replaced or removed still uses the layout, so it belongs to no snapshot.
    layout: Mutex<Option<Layout>>,
}

impl Published {
    pub(crate) fn set_layout(&self, layout: Layout) {
        *self.layout.lock().unwrap() = Some(layout);
    }
    pub(crate) fn layout(&self) -> Layout {
        self.layout.lock().unwrap().unwrap_or(Layout::NONE)
    }
    pub fn latest(&self) -> Option<Arc<Snapshot>> {
        self.latest.lock().unwrap().clone()
    }
    fn publish(&self, snapshot: Snapshot) {
        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let next = Some(Arc::new(Snapshot { revision, ..snapshot }));
        let previous = std::mem::replace(&mut *self.latest.lock().unwrap(), next);
        drop(previous);
    }
    fn clear(&self) {
        let previous = self.latest.lock().unwrap().take();
        drop(previous);
    }
    /// A World edit ended. An edit that went past the host shows at the next one.
    pub(crate) fn note(&self, world: &ee_sim::World) {
        if world.minimap.pending() {
            self.pending.store(true, Ordering::Release);
        }
    }
    pub(crate) fn pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }
}

/// Whether anything can see the map of this world. In the headless simulation only a recording and an editor script do;
/// without a map the simulation keeps no changes for it.
#[cfg(not(test))]
pub(crate) fn watched(world: &ee_sim::World) -> bool {
    !ee_base::plat_core::sim::SIM_MODE.get()
        || world.shared.recording.active()
        || crate::sim_driver::driver::driver().is_some_and(|driver| driver.edits_scenario())
}

/// A new, empty map for the world. The one before disappears with the World borrowed, so none of its snapshots
/// can follow.
#[cfg(not(test))]
pub(crate) fn install(published: &Published, world: &mut ee_sim::World) {
    world.minimap.install();
    published.clear();
}

pub(crate) fn remove(published: &Published, world: &mut ee_sim::World) {
    world.minimap.remove();
    published.clear();
}

pub(crate) fn installed(world: &ee_sim::World) -> bool {
    world.minimap.installed()
}

const FLAGS_SIDE: usize = 64;

/// The map of the simulation's thread. Nothing else sees it, except the capture between two ticks.
#[derive(Default)]
pub struct WorkingMap {
    /// Which of the World's maps this is.
    map: u32,
    layers: Box<EeAppMiniMap>,
    /// The 64 x 64 battle-flag grid.
    battles: Vec<u8>,
    flare: Option<[f32; 2]>,
    /// The world's map has given it its transformations: there is something to show.
    placed: bool,
    /// The storage of the changes taken last.
    edits: Vec<Change>,
}

impl WorkingMap {
    pub fn layers(&self) -> &EeAppMiniMap {
        &self.layers
    }

    /// An unpublished game does not collect map changes between ticks.
    /// Use the live terrain, sight, palette, unit and building passes with
    /// its temporary viewer. Keep the static terrain across reads.
    #[cfg(not(test))]
    pub(crate) fn sample(&mut self, extent: MapExtent, world: &ee_sim::World) -> &EeAppMiniMap {
        if !self.placed {
            let MapExtent { width, height, size } = extent;
            self.apply(Change::Extent { width, height, size }, world);
            self.apply(Change::Terrain(None), world);
        }
        crate::gamecpp::minimap::redraw_layers(&mut self.layers, world);
        crate::gamecpp::minimap::settle(&mut self.layers, world);
        &self.layers
    }

    /// Bring the map up to date with `world` and publish it if it looks different.
    pub(crate) fn draw(&mut self, published: &Published, world: &mut ee_sim::World) {
        published.pending.store(false, Ordering::Release);
        let Some(taken) = world.minimap.take(&mut self.edits) else { return };
        let mut edits = std::mem::take(&mut self.edits);
        if taken.map != self.map {
            *self = Self { map: taken.map, ..Self::default() };
        }
        let mut changed = false;
        for edit in edits.drain(..) {
            changed |= self.apply(edit, world);
        }
        self.edits = edits;
        if taken.redraw {
            crate::gamecpp::minimap::redraw_layers(&mut self.layers, world);
        }
        changed |= crate::gamecpp::minimap::settle(&mut self.layers, world);
        if changed && self.placed {
            published.publish(Snapshot {
                revision: 0,
                pixels: self.layers.pixels.clone(),
                map_to_pixel: self.layers.map_to_pixel,
                pixel_to_map: self.layers.pixel_to_map,
                flare: self.flare,
            });
        }
    }

    /// One change. Whether it shows by itself: a cell shows once it has settled.
    fn apply(&mut self, edit: Change, world: &ee_sim::World) -> bool {
        let layers = &mut *self.layers;
        match edit {
            Change::Extent { height, width, size } => {
                let t = transforms(MapExtent { height, width, size });
                layers.map_to_pixel = t.map_to_pixel;
                layers.pixel_to_map = t.pixel_to_map;
                layers.map_to_cell = t.map_to_cell;
                layers.pixel_width = t.pixel_width as i32;
                layers.pixel_height = t.pixel_height as i32;
                self.placed = true;
                return true;
            }
            Change::Sight { tile: [x, y], on } => layers.count_cell(x, y, on),
            Change::Unit { item, from, to } => layers.move_unit(&item, from, to),
            Change::Building { item, at: [x, y], add } => layers.building(&item, x, y, add),
            Change::Colors(colors) => layers.recolor(&colors.units, &colors.buildings),
            Change::Terrain(tiles) => {
                let rect = tiles.map_or([0, 128, 0, 128], |tiles| layers.pixel_rect(tiles));
                crate::gamecpp::minimap::redraw_terrain(layers, rect, world);
                return true;
            }
            Change::Battle([x, y]) => self.battle(Ge2DPoint { x, y }),
            Change::Flare(flare) => return std::mem::replace(&mut self.flare, flare) != flare,
        }
        false
    }

    /// `RTSMiniMap::Ping`: the cell under a map point (its centre through the map-to-cell transformation, truncated)
    /// flagged as a fresh battle (8). (The original also queued a newly flagged cell in a list nothing read; the
    /// list is gone.)
    fn battle(&mut self, point: Ge2DPoint) {
        let center = ee_base::math::types::Ge3DPoint { x: point.x + 0.5, y: point.y + 0.5, z: 0.0 };
        let cell = self.layers.map_to_cell.apply_point(center);
        // Check both coordinates before flattening. Off-map pings must not
        // wrap into the next row.
        let side = 0.0..FLAGS_SIDE as f32;
        if !side.contains(&cell.x) || !side.contains(&cell.y) {
            return;
        }
        if self.battles.is_empty() {
            self.battles = vec![0; FLAGS_SIDE * FLAGS_SIDE];
        }
        self.battles[cell.y as usize * FLAGS_SIDE + cell.x as usize] = 8;
    }
}

#[cfg(test)]
#[path = "minimap_tests.rs"]
mod tests;
