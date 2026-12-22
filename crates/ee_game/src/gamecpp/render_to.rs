//! EEGraphics::RenderTo (was EEGraphics.cpp): a capture of the current view, or of the whole map top-down tile by
//! tile into a new surface of the asked width (the post-game map), zooming out until a tile fits the window, the
//! camera restored afterwards. The GE math is ee_base's (the very functions the C++ inlines forward to: the line's
//! solve, the planes' intersection, the transformation's point apply and orientation, UMCos, UMRint); each C++ call
//! or member is a case of EEGraphics.cpp's `EECore10OpA`. The doubles and floats are the C++'s, in its order.
//!
//! Only a game with a window runs this (a screenshot, the post-game map); no gate reaches the post-game map.

use super::camera_io::CameraIoHost;
use crate::frame::FrameGuard;
use crate::rts::graphics::GraphicsId;
use crate::sim_world::{WorldCell, WorldScope};
use ee_base::ts::Event;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeRectangle, GeTransformation};
use ee_base::math::um::{lrintf, um_cos};
use ee_render::dx7::api::SurfaceDescription;
use ee_render::ge::cppobj::HeldSurface;
#[cfg(not(test))]
use ee_render::ge::cppobj::SurfaceShell;
use ee_sim::world::game_hooks::SharedWorld;

/// RenderTo's constants (the unit's .rdata: the free camera's capture rectangle, scaled by 0.64; the floats widened)
const RT_CAPTURE_LEFT: f32 = 0.0;
const RT_CAPTURE_RIGHT: f32 = 1600.0;
const RT_CAPTURE_TOP: f32 = 35.0;
const RT_CAPTURE_BOTTOM: f32 = 1085.0;
const RT_CAPTURE_SCALE: f32 = 0.64;
const RT_MINUS_ONE: f64 = -1.0;
const RT_EPSILON: f64 = 0.001f32 as f64;
const RT_MINUS_HALF: f64 = -0.5;
const RT_HALF: f64 = 0.5;
const RT_TILE_FACTOR: f64 = 0.707_106_77_f32 as f64;
const RT_ONE: f64 = 1.0;

/// `UMCeil`: rounds to nearest, then steps up when that went down.
fn um_ceil(value: f32) -> i32 {
    let mut result = lrintf(value) as i32;
    if (result as f32) < value {
        result += 1;
    }
    result
}

/// `GE3DLine::SolveForZ(z, t, point)`: the point written only when the line is not parallel.
fn solve_for_z(line: &Ge3DLine, z: f32, point: &mut Ge3DPoint) {
    if let Some((_, p)) = line.solve_for_z_point(z) {
        *point = p;
    }
}

fn world_transformation(owner: &WorldCell) -> GeTransformation {
    owner.inspect(std::panic::Location::caller(), |world| world.rts_record.mTransformation)
}

fn world_line(owner: &WorldCell) -> Ge3DLine {
    owner.inspect(std::panic::Location::caller(), |world| world.rts_record.mLine)
}

/// A viewport belongs to the rasterizer. A tiled capture instead receives one
/// new GE reference, shared by the request and any outstanding render snapshots.
#[derive(Clone, Default)]
#[cfg_attr(test, allow(dead_code))]
enum CaptureSurface {
    #[default]
    Empty,
    /// The render target of this screen.
    Viewport(u32),
    Created(Arc<CreatedSurface>),
}

/// A tiled capture's own surface: its one reference, given back when its last holder drops it.
struct CreatedSurface {
    held: Option<HeldSurface>,
    graphics: std::sync::Arc<ee_render::renderer::system::Graphics>,
    give_back: fn(&ee_render::renderer::system::Graphics, Option<HeldSurface>),
}

impl CreatedSurface {
    fn new(graphics: std::sync::Arc<ee_render::renderer::system::Graphics>, held: HeldSurface) -> Self {
        Self {
            graphics,
            held: Some(held),
            give_back: |graphics, held| {
                if let Some(held) = held {
                    super::release_surface(graphics, held);
                }
            },
        }
    }
}

impl Drop for CreatedSurface {
    fn drop(&mut self) {
        (self.give_back)(&self.graphics, self.held.take());
    }
}

impl CaptureSurface {
    fn created(graphics: std::sync::Arc<ee_render::renderer::system::Graphics>, held: Option<HeldSurface>) -> Self {
        held.map_or(Self::Empty, |held| Self::Created(Arc::new(CreatedSurface::new(graphics, held))))
    }

    /// The surface the capture reads.
    #[cfg(not(test))]
    fn surface(&self) -> Option<SurfaceShell> {
        match self {
            Self::Empty => None,
            Self::Viewport(screen) => super::rast::rast_on(*screen).render_target(),
            Self::Created(created) => created.held.as_ref().map(HeldSurface::shell),
        }
    }
}

/// Requests travel through the UI and graphics queues by ID. Rendering works
/// on a local copy so no queue lock is held while drawing or waiting.
#[derive(Clone)]
pub(crate) struct ScreenCapture {
    pub(crate) width: i32,
    surface: CaptureSurface,
    pub(crate) post_game: bool,
    done: Option<Arc<Event>>,
}

static CAPTURES: Mutex<BTreeMap<usize, ScreenCapture>> = Mutex::new(BTreeMap::new());

fn captures() -> std::sync::MutexGuard<'static, BTreeMap<usize, ScreenCapture>> {
    CAPTURES.lock().unwrap_or_else(|e| e.into_inner())
}

impl ScreenCapture {
    pub(crate) fn request(width: i32) -> usize {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        captures().insert(id, Self { width, surface: CaptureSurface::Empty, post_game: false, done: None });
        id
    }

    pub(crate) fn get(id: usize) -> Option<Self> {
        captures().get(&id).cloned()
    }

    pub(crate) fn prepare(id: usize) -> bool {
        let done = Event::new(true);
        let mut requests = captures();
        let Some(request) = requests.get_mut(&id) else { return false };
        request.done = Some(Arc::new(done));
        true
    }

    pub(crate) fn wait(id: usize) {
        if let Some(event) = Self::get(id).and_then(|request| request.done) {
            event.wait();
        }
    }

    pub(crate) fn complete(self, id: usize) {
        // Move the new surface to the queue, and destroy any old surface
        // outside its mutex. Cancellation leaves ownership with the renderer.
        let mut surface = self.surface;
        if let Some(request) = captures().get_mut(&id) {
            request.width = self.width;
            std::mem::swap(&mut request.surface, &mut surface);
        }
        drop(surface);
        if let Some(done) = self.done {
            done.set();
        }
    }

    pub(crate) fn release_event(id: usize) {
        if let Some(request) = captures().get_mut(&id) {
            request.done = None;
        }
    }

    #[cfg(not(test))]
    pub(crate) fn surface(&self) -> Option<SurfaceShell> {
        self.surface.surface()
    }

    pub(crate) fn release_surface(id: usize) {
        let removed = captures().get_mut(&id).map(|request| std::mem::take(&mut request.surface));
        drop(removed);
    }

    pub(crate) fn remove(id: usize) {
        let removed = captures().remove(&id);
        drop(removed);
    }
}

fn ortho_rectangle() -> GeRectangle {
    super::rast::game_viewport().orthographic_rectangle
}

/// One camera move in its own edit of the World: `change`, SetChanged, Update(0).
fn move_camera(
    owner: &WorldCell,
    session: &SharedWorld,
    change: impl FnOnce(&mut CameraIoHost<'_>, &mut ee_sim::World),
) {
    owner.command(|sim_world| {
        let mut camera = CameraIoHost::new(sim_world, owner, &owner.camera);
        change(&mut camera, sim_world);
        camera.set_changed();
        super::camera_host::update(owner, session, 0., sim_world);
    });
}

/// SetLocation(location, false, true), SetChanged, Update(0).
fn camera_to(owner: &WorldCell, session: &SharedWorld, location: Ge3DPoint) {
    move_camera(owner, session, |camera, sim_world| camera.set_location(location, false, true, sim_world));
}

/// The World's gate and the frame's lock held together over the tiles of a map, so that nothing moves between them.
/// The gate alone keeps the other threads out: the World itself is not borrowed, and every frame and camera move
/// enters it. Another thread may hold either lock while it waits for the other, so this one never does.
struct TileGuards {
    _gate: WorldScope<'static>,
    _frame: FrameGuard,
}

impl TileGuards {
    fn hold() -> Self {
        loop {
            let gate = WorldScope::write_guard();
            if let Some(frame) = FrameGuard::try_hold() {
                return Self { _gate: gate, _frame: frame };
            }
            drop(gate);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

fn width_of(r: &GeRectangle) -> f32 {
    r.right - r.left
}

fn height_of(r: &GeRectangle) -> f32 {
    r.bottom - r.top
}

/// Post the queue barrier, waiting only when the graphics worker accepted it.
pub fn post_queue_barrier_and_wait(g: Option<GraphicsId>) {
    #[cfg(not(test))]
    {
        let Some(state) = g.and_then(crate::rts::graphics::signals) else { return };
        let Some(done) = &state.queue_done else { return };
        if g.is_some_and(|g| crate::rts::graphics::post_direct(g, 0x50a, (0, 0)).is_ok()) {
            done.wait();
        }
    }
    #[cfg(test)]
    let _ = g;
}

/// `Render(false, false)`: one frame without the mouse pointer or the flip, tried again while another thread has the
/// World or the frame's lock.
pub(crate) fn render_frame(g: GraphicsId) {
    #[cfg(not(test))]
    while !crate::rts::graphics::render_direct(g, false, false) {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    #[cfg(test)]
    let _ = g;
}

/// EEGraphics::RenderTo (its member forwards here); `frame` draws one ([`render_frame`]). Call it with no World held.
#[cfg_attr(test, allow(unused_assignments))]
pub(crate) fn render_to(
    owner: &WorldCell,
    capture: &mut ScreenCapture,
    session: &SharedWorld,
    mut frame: impl FnMut(),
) {
    let targets = &owner.camera;
    let tiles = (capture.width != -1).then(TileGuards::hold);
    let the_zoom = targets.zoom();
    let screen = super::global_objects::with_settings(|p| p.mScreenID) as i64;
    let saved_orthographic_view = super::orthographic();
    let mut row: i32 = 0;
    let mut column: i32 = 0;
    let counted_own_frames = targets.counts_own_frames();

    targets.set_counts_own_frames(true);
    if capture.width == -1 {
        frame();
        capture.surface = CaptureSurface::Viewport(screen as u32);
    } else {
        let saved_location = owner.command(|sim_world| CameraIoHost::new(sim_world, owner, targets).location());
        let saved_view = super::rast::game_viewport().view_rectangle;
        let saved_orthographic = ortho_rectangle();
        let mut source = GeRectangle::default();
        let (window_width, window_height): (u32, u32);
        if !targets.free() {
            window_width = (super::records::with_settings(|s| s.mGameWindowWidth) as i64) as u32;
            window_height = (super::records::with_settings(|s| s.mGameWindowHeight) as i64) as u32;
        } else {
            window_width = 1024;
            window_height = 768;
            source.left = RT_CAPTURE_SCALE * RT_CAPTURE_LEFT;
            source.right = RT_CAPTURE_SCALE * RT_CAPTURE_RIGHT;
            source.top = RT_CAPTURE_SCALE * RT_CAPTURE_TOP;
            source.bottom = RT_CAPTURE_SCALE * RT_CAPTURE_BOTTOM;
            super::viewport_set_view_rect(targets, &source);
        }
        super::global_objects::with_settings_mut(|p| p.mB5D6 = true);
        super::rast::publish_projection(targets, &super::rast::game_viewport());
        move_camera(owner, session, |camera, sim_world| camera.set_zoom(1.0, sim_world));
        let mut transformation = world_transformation(owner);
        let orientation = transformation.orientation();
        let cos = um_cos(1.570_796_4_f32 - orientation.pitch * -1.0f32) as f64;
        let (map_width, map_height) = owner.command(|sim_world| {
            let map = super::map::rts(super::map::map_in(sim_world), sim_world);
            (map.mL195610, map.mL195614)
        });
        let aspect = map_width as f64 / map_height as f64;
        if aspect > RT_ONE {
            capture.width = (capture.width as f64 / (aspect * cos)) as i32;
        }
        let view = ortho_rectangle();
        let mut view_width = width_of(&view) as f64;
        let mut view_height = height_of(&view) as f64;
        let the_map_height = map_height as f64;
        let mut ratio = capture.width as f64 / the_map_height;
        let mut tile_width = ratio * view_width * RT_TILE_FACTOR;
        let mut tile_height = tile_width * cos;
        while tile_width > window_width as f64 || (window_height as f64) < tile_height {
            let zoom = if targets.zoom() <= 0.0 {
                capture.width /= 2;
                ratio = capture.width as f64 / the_map_height;
                1.0
            } else {
                targets.zoom() - 0.1f32
            };
            move_camera(owner, session, |camera, sim_world| camera.set_zoom(zoom, sim_world));
            let view = ortho_rectangle();
            view_width = width_of(&view) as f64;
            view_height = height_of(&view) as f64;
            tile_width = ratio * view_width * RT_TILE_FACTOR;
            tile_height = tile_width * cos;
        }

        let capture_width = capture.width;
        let mut description = SurfaceDescription {
            mType: ee_render::gestate::SurfaceType::SystemMemory,
            mPixelFormat: super::target_pixel_format(screen as u32),
            mSurfaceVolatility: 0,
            mWidth: capture_width as u32,
            mHeight: (capture_width as f64 * aspect * cos) as u32,
            m14: 0,
            mMipLevelCount: 0,
            mPixelDepth: super::target_pixel_depth(screen as u32) as u32,
            mIs3DRenderable: false,
            mIsTransparencyEnabled: false,
            mNoAlpha: false,
        };
        let (result, held) =
            super::gfxops_direct::create_surface(&owner.graphics(), Some(screen as u32), &mut description);
        let result = result as i64;
        capture.surface = CaptureSurface::created(owner.graphics(), held);
        crate::gamecpp::gameops_direct::verify(result == 0, 810);

        let fraction_x =
            description.mWidth as f64 / tile_width - (description.mWidth as f64 / tile_width) as i32 as f64;
        let fraction_y =
            description.mHeight as f64 / tile_height - (description.mHeight as f64 / tile_height) as i32 as f64;
        let tile_height_f = tile_height as f32;
        source.bottom = tile_height_f;
        source.top = 0.0;
        let tile_width_f = tile_width as f32;
        source.right = tile_width_f;
        source.left = 0.0;
        super::viewport_set_view_rect(targets, &source);
        let mut destination = GeRectangle { bottom: tile_height_f, left: 0.0, right: tile_width_f, top: 0.0 };

        let (front, left) = owner.command(|sim_world| {
            let planes = crate::gamecpp::map::terrain_in(sim_world).planes();
            (planes[0], planes[2])
        });
        // GE3DLine's default: the origin, along +x (kept when the planes are parallel)
        let corner = left.intersects(&front).unwrap_or(Ge3DLine {
            start: Ge3DPoint::default(),
            direction: ee_base::math::types::GeVector { x: 1.0, y: 0.0, z: 0.0 },
        });
        let mut location = Ge3DPoint { x: corner.start.x, y: corner.start.y, z: 0.0 };
        camera_to(owner, session, location);

        transformation = world_transformation(owner);
        let mut row_step = Ge3DPoint {
            x: (view_width * RT_HALF) as f32,
            y: 0.0,
            z: (super::rast::game_viewport().y_clipping_plane as f64 * view_height * RT_MINUS_HALF) as f32,
        };
        location = transformation.apply_point(row_step);
        let mut line = world_line(owner);
        line.start = location;
        solve_for_z(&line, 0.0, &mut location);
        camera_to(owner, session, location);

        let columns = um_ceil(description.mWidth as f32 / tile_width_f) as f32 as i32;
        let rows = um_ceil(description.mHeight as f32 / tile_height_f) as f32 as i32;
        let column_step = Ge3DPoint { x: view_width as f32, y: 0.0, z: 0.0 };
        loop {
            loop {
                targets.set_scene_current(false);
                targets.set_following(false);
                targets.set_lists_current(false);
                frame();
                if destination.bottom > description.mHeight as f32 {
                    destination.bottom = description.mHeight as f32;
                }
                if destination.right > description.mWidth as f32 {
                    destination.right = description.mWidth as f32;
                }
                #[cfg(not(test))]
                owner.graphics().with_gx(|gx| {
                    crate::rts::ge_direct::surf_copy(
                        gx,
                        super::rast::rast_on(screen as u32).render_target().expect("a render target"),
                        capture.surface.surface().expect("the capture's surface"),
                        source,
                        destination,
                    )
                });
                column += 1;
                destination.left = (column as f64 * tile_width) as f32;
                destination.right = ((column + 1) as f64 * tile_width) as f32;
                transformation = world_transformation(owner);
                location = transformation.apply_point(column_step);
                line = world_line(owner);
                line.start = location;
                solve_for_z(&line, 0.0, &mut location);
                camera_to(owner, session, location);
                if column + 1 == columns && fraction_x > RT_EPSILON {
                    source.right = (fraction_x * tile_width) as f32;
                }
                if column >= columns {
                    break;
                }
            }
            row += 1;
            destination.top = (row as f64 * tile_height) as f32;
            destination.bottom = ((row + 1) as f64 * tile_height) as f32;
            column = 0;
            destination.right = tile_width_f;
            destination.left = 0.0;
            source.right = tile_width_f;
            source.left = 0.0;
            if row + 1 == rows && fraction_y > RT_EPSILON {
                source.bottom = (fraction_y * tile_height) as f32;
            }
            line = world_line(owner);
            line.start = corner.start;
            solve_for_z(&line, 0.0, &mut location);
            camera_to(owner, session, location);
            row_step.z = (super::rast::game_viewport().y_clipping_plane as f64
                * (row as f64 + RT_HALF)
                * view_height
                * RT_MINUS_ONE) as f32;
            transformation = world_transformation(owner);
            location = transformation.apply_point(row_step);
            line = world_line(owner);
            line.start = location;
            solve_for_z(&line, 0.0, &mut location);
            camera_to(owner, session, location);
            if row >= rows {
                break;
            }
        }

        super::viewport_set_view_rect(targets, &saved_view);
        super::gfxops_direct::set_viewport_ortho_rect(targets, &saved_orthographic);
        super::global_objects::with_settings_mut(|p| p.mB5D6 = saved_orthographic_view);
        super::rast::publish_projection(targets, &super::rast::game_viewport());
        move_camera(owner, session, |camera, sim_world| {
            camera.set_zoom(the_zoom, sim_world);
            camera.set_location(saved_location, false, true, sim_world);
        });
    }
    targets.set_scene_current(false);
    targets.set_following(false);
    targets.set_lists_current(false);
    targets.set_counts_own_frames(counted_own_frames);
    drop(tiles);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_publishes_its_result_before_waking_the_requester() {
        let id = ScreenCapture::request(1024);
        assert!(ScreenCapture::prepare(id));
        let mut render = ScreenCapture::get(id).unwrap();
        let event = Arc::downgrade(render.done.as_ref().unwrap());
        let worker = std::thread::spawn(move || {
            render.width = 512;
            render.surface = CaptureSurface::Created(Arc::new(CreatedSurface {
                graphics: crate::graphics_owner::start(),
                held: None,
                give_back: |_, _| {},
            }));
            render.complete(id);
        });
        ScreenCapture::wait(id);
        ScreenCapture::release_event(id);
        let result = ScreenCapture::get(id).unwrap();
        assert_eq!(result.width, 512);
        assert!(matches!(result.surface, CaptureSurface::Created(_)));
        ScreenCapture::remove(id);
        worker.join().unwrap();
        assert!(ScreenCapture::get(id).is_none());
        assert!(event.upgrade().is_none());
    }

    #[test]
    fn a_capture_draws_with_the_world_free() {
        let owner = WorldCell::isolated();
        let id = ScreenCapture::request(-1);
        let mut capture = ScreenCapture::get(id).unwrap();
        let mut frames = 0;
        render_to(&owner, &mut capture, &owner.shared(), || {
            // a frame's start reads the World: an outer borrow or a held gate here would panic or shut others out
            owner.inspect(std::panic::Location::caller(), |_| ());
            assert!(!crate::sim_world::is_locked_on_current_thread());
            frames += 1;
        });
        assert_eq!(frames, 1);
        assert!(matches!(capture.surface, CaptureSurface::Viewport(_)));
        ScreenCapture::remove(id);
    }

    #[test]
    fn a_maps_tiles_keep_the_locks_but_leave_the_world_unborrowed() {
        let _alone = crate::frame::LOCK_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let owner = WorldCell::isolated();
        let guards = TileGuards::hold();
        assert!(!std::thread::spawn(|| FrameGuard::try_hold().is_some()).join().unwrap());
        owner.command(|_| ());
        owner.inspect(std::panic::Location::caller(), |_| ());
        // a frame takes and gives back both locks inside
        let frame = FrameGuard::try_hold().unwrap();
        drop(frame);
        drop(guards);
        assert!(!crate::sim_world::is_locked_on_current_thread());
    }

    #[test]
    fn capture_releases_a_created_surface_once_after_the_last_reader() {
        static FREES: AtomicUsize = AtomicUsize::new(0);
        fn release(_: &ee_render::renderer::system::Graphics, _: Option<HeldSurface>) {
            FREES.fetch_add(1, Ordering::Relaxed);
        }
        for cancel in [false, true] {
            let id = ScreenCapture::request(512);
            let mut render = ScreenCapture::get(id).unwrap();
            render.surface = CaptureSurface::Created(Arc::new(CreatedSurface {
                graphics: crate::graphics_owner::start(),
                held: None,
                give_back: release,
            }));
            if cancel {
                ScreenCapture::remove(id);
            }
            render.complete(id);
            let retained = ScreenCapture::get(id);
            ScreenCapture::release_surface(id);
            ScreenCapture::release_surface(id);
            ScreenCapture::remove(id);
            assert_eq!(FREES.load(Ordering::Relaxed), if cancel { 2 } else { 0 });
            drop(retained);
        }
        assert_eq!(FREES.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn the_ceiling_rounds_to_nearest_then_steps_up() {
        assert_eq!(um_ceil(2.0), 2);
        assert_eq!(um_ceil(2.2), 3);
        assert_eq!(um_ceil(2.5), 3);
        assert_eq!(um_ceil(2.7), 3);
        assert_eq!(um_ceil(-0.5), 0);
        assert_eq!(RT_EPSILON, 0.0010000000474974513);
        assert_eq!(RT_TILE_FACTOR as f32, 0.707_106_77_f32);
    }

    #[test]
    fn a_parallel_line_keeps_the_point() {
        let line = Ge3DLine { start: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, direction: Default::default() };
        let mut p = Ge3DPoint { x: 9.0, y: 9.0, z: 9.0 };
        solve_for_z(&line, 0.0, &mut p);
        assert_eq!(p, Ge3DPoint { x: 9.0, y: 9.0, z: 9.0 });
        let line = Ge3DLine {
            start: Ge3DPoint { x: 1.0, y: 2.0, z: 4.0 },
            direction: ee_base::math::types::GeVector { x: 1.0, y: 0.0, z: -2.0 },
        };
        solve_for_z(&line, 0.0, &mut p);
        assert_eq!(p, Ge3DPoint { x: 3.0, y: 2.0, z: 0.0 });
    }
}
