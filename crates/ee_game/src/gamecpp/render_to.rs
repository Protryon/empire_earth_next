//! EEGraphics::RenderTo (was EEGraphics.cpp): a capture of the current view, or of the whole map top-down tile by
//! tile into a picture of the asked width, zooming out until a tile fits the window, the
//! camera restored afterwards. The GE math is ee_base's (the very functions the C++ inlines forward to: the line's
//! solve, the planes' intersection, the transformation's point apply and orientation, UMCos, UMRint); each C++ call
//! or member is a case of EEGraphics.cpp's `EECore10OpA`. The doubles and floats are the C++'s, in its order.
//!
//! Only a game with a window runs this, for a screenshot; no gate reaches the whole map.

use super::camera_io::CameraIoHost;
use crate::frame::FrameGuard;
use crate::rts::graphics::GraphicsWorker;
use crate::sim_world::{WorldCell, WorldScope};

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeRectangle, GeTransformation};
use ee_base::math::um::{lrintf, um_cos};
use ee_render::renderer::settings::FrameImage;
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

/// A picture the UI asks the graphics thread for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScreenCapture {
    /// The whole map's width in pixels; -1 for the view as it is.
    pub(crate) width: i32,
    /// Whether the picture shows the user interface; its own frames are drawn accordingly, no others.
    pub(crate) interface: bool,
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

/// The game window's pixels as a view.
fn whole_window() -> GeRectangle {
    let (width, height) = super::records::with_settings(|s| (s.mGameWindowWidth, s.mGameWindowHeight));
    GeRectangle { bottom: height as f32, left: 0.0, right: width as f32, top: 0.0 }
}

/// The World's gate and the frame's lock held together while a capture has a view of its own: over the tiles of a map
/// nothing moves between them, and no other frame is drawn with that view.
/// The gate alone keeps the other threads out: the World itself is not borrowed, and every frame and camera move
/// enters it.
struct ViewGuards {
    _gate: WorldScope<'static>,
    _frame: FrameGuard,
}

impl ViewGuards {
    /// Both locks, or `None` when another thread has one: it may wait for the graphics thread, so that never waits.
    fn try_hold() -> Option<Self> {
        let gate = WorldScope::try_write_guard()?;
        let frame = FrameGuard::try_hold()?;
        Some(Self { _gate: gate, _frame: frame })
    }
}

fn width_of(r: &GeRectangle) -> f32 {
    r.right - r.left
}

fn height_of(r: &GeRectangle) -> f32 {
    r.bottom - r.top
}

/// A rectangle's whole pixels: left, top, right, bottom, the fractions cut.
fn pixels(r: &GeRectangle) -> [i32; 4] {
    [r.left as i32, r.top as i32, r.right as i32, r.bottom as i32]
}

/// `Render(false, false)`: one frame without the mouse pointer or the flip, with or without the `interface` -> whether
/// it was drawn: not while another thread has the World or the frame's lock.
pub(crate) fn render_frame(g: &mut GraphicsWorker, interface: bool) -> bool {
    #[cfg(not(test))]
    return crate::rts::graphics::render_direct(g, false, false, interface);
    #[cfg(test)]
    {
        let _ = (g, interface);
        true
    }
}

/// Another thread has the World or the frame's lock: ask for the capture again after the messages behind it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Busy;

/// EEGraphics::RenderTo: the picture drawn (None when no frame could be read back); `frame` draws one with or without
/// the interface ([`render_frame`]). Call it with no World held.
pub(crate) fn render_to(
    owner: &WorldCell,
    mut capture: ScreenCapture,
    session: &SharedWorld,
    mut frame: impl FnMut(bool) -> bool,
) -> Result<Option<FrameImage>, Busy> {
    let targets = &owner.camera;
    // a capture with a view of its own keeps every other thread's frames and camera moves out
    let own_view = capture.width != -1 || !capture.interface;
    let guards = if own_view { Some(ViewGuards::try_hold().ok_or(Busy)?) } else { None };
    let the_zoom = targets.zoom();
    let saved_orthographic_view = super::orthographic();
    let mut row: i32 = 0;
    let mut column: i32 = 0;
    let counted_own_frames = targets.counts_own_frames();

    targets.set_counts_own_frames(true);
    let picture = if capture.width == -1 {
        // The game's view is the part between the interface's bars. Without the interface it fills the window: the
        // picture would show the last frame's bars outside it.
        let view = super::rast::game_viewport().view_rectangle;
        if !capture.interface {
            super::viewport_set_view_rect(targets, &whole_window());
            targets.set_scene_current(false);
            targets.set_following(false);
            targets.set_lists_current(false);
        }
        let drawn = frame(capture.interface);
        let picture = if drawn { Ok(owner.graphics().access(|g| g.read_frame())) } else { Err(Busy) };
        super::viewport_set_view_rect(targets, &view);
        picture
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

        let width = capture.width as u32;
        let height = (capture.width as f64 * aspect * cos) as u32;
        let mut picture = FrameImage::black(width, height);

        let fraction_x = width as f64 / tile_width - (width as f64 / tile_width) as i32 as f64;
        let fraction_y = height as f64 / tile_height - (height as f64 / tile_height) as i32 as f64;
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

        let columns = um_ceil(width as f32 / tile_width_f) as f32 as i32;
        let rows = um_ceil(height as f32 / tile_height_f) as f32 as i32;
        let column_step = Ge3DPoint { x: view_width as f32, y: 0.0, z: 0.0 };
        loop {
            loop {
                targets.set_scene_current(false);
                targets.set_following(false);
                targets.set_lists_current(false);
                // the locks are ours, so no other thread is in the way
                while !frame(capture.interface) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                if destination.bottom > height as f32 {
                    destination.bottom = height as f32;
                }
                if destination.right > width as f32 {
                    destination.right = width as f32;
                }
                if let Some(frame) = owner.graphics().access(|g| g.read_frame()) {
                    picture.stretch_from(&frame, pixels(&source), pixels(&destination));
                }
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
        Ok(Some(picture))
    };
    targets.set_scene_current(false);
    targets.set_following(false);
    targets.set_lists_current(false);
    targets.set_counts_own_frames(counted_own_frames);
    drop(guards);
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The locks of a capture work in a test only with the World's lock ready on its thread, and one capture at a time.
    fn capturing() -> (std::sync::MutexGuard<'static, ()>, impl Drop) {
        let alone = crate::frame::LOCK_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        (alone, crate::sim_world::ready_on_this_thread())
    }

    /// Tries again while another test has the World's gate, as the graphics thread does.
    fn when_free<T>(mut attempt: impl FnMut() -> Option<T>) -> T {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(done) = attempt() {
                return done;
            }
            assert!(std::time::Instant::now() < end, "the locks stay taken");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn a_capture_draws_with_the_world_free() {
        let owner = WorldCell::isolated();
        let capture = ScreenCapture { width: -1, interface: true };
        let mut frames = 0;
        let picture = render_to(&owner, capture, &owner.shared(), |_| {
            // a frame's start reads the World: an outer borrow or a held gate here would panic or shut others out
            owner.inspect(std::panic::Location::caller(), |_| ());
            assert!(!crate::sim_world::is_locked_on_current_thread());
            frames += 1;
            true
        });
        assert_eq!(frames, 1);
        assert!(matches!(picture, Ok(None)), "no display, so no frame to read back");
    }

    #[test]
    fn a_capture_is_put_off_while_another_thread_has_the_frame() {
        let _capturing = capturing();
        let owner = WorldCell::isolated();
        let view = || super::super::rast::game_viewport().view_rectangle;
        let before = view();
        // its one frame was not drawn
        let shown = ScreenCapture { width: -1, interface: true };
        assert!(matches!(render_to(&owner, shown, &owner.shared(), |_| false), Err(Busy)));
        // the locks it keeps for a view of its own are taken
        let (held, taken) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let other = std::thread::spawn(move || {
            let _frame = FrameGuard::try_hold().unwrap();
            held.send(()).unwrap();
            let _ = released.recv();
        });
        taken.recv().unwrap();
        for width in [-1, 512] {
            let capture = ScreenCapture { width, interface: false };
            let picture = render_to(&owner, capture, &owner.shared(), |_| panic!("drawn without the locks"));
            assert!(matches!(picture, Err(Busy)));
        }
        assert_eq!(view(), before);
        drop(release);
        other.join().unwrap();
        // the frame's lock was the reason
        let capture = ScreenCapture { width: -1, interface: false };
        when_free(|| render_to(&owner, capture, &owner.shared(), |_| true).ok());
    }

    #[test]
    fn a_captures_frames_are_drawn_as_it_was_asked_for() {
        let _capturing = capturing();
        let owner = WorldCell::isolated();
        for interface in [true, false] {
            let mut frames = Vec::new();
            when_free(|| {
                let capture = ScreenCapture { width: -1, interface };
                render_to(&owner, capture, &owner.shared(), |shown| {
                    frames.push(shown);
                    true
                })
                .ok()
            });
            assert_eq!(frames, [interface]);
        }
    }

    #[test]
    fn only_a_capture_without_the_interface_is_drawn_over_the_whole_window() {
        let _capturing = capturing();
        let owner = WorldCell::isolated();
        let view = || super::super::rast::game_viewport().view_rectangle;
        let before = view();
        let game = GeRectangle { bottom: 694.0, left: 0.0, right: 1024.0, top: 22.0 };
        super::super::viewport_set_view_rect(&owner.camera, &game);
        assert_ne!(whole_window(), game);
        for (interface, drawn) in [(true, game), (false, whole_window())] {
            let mut views = Vec::new();
            when_free(|| {
                let capture = ScreenCapture { width: -1, interface };
                render_to(&owner, capture, &owner.shared(), |_| {
                    views.push(view());
                    true
                })
                .ok()
            });
            assert_eq!((views, view()), (vec![drawn], game));
        }
        super::super::viewport_set_view_rect(&owner.camera, &before);
    }

    #[test]
    fn a_maps_tiles_keep_the_locks_but_leave_the_world_unborrowed() {
        let _capturing = capturing();
        let owner = WorldCell::isolated();
        let guards = when_free(ViewGuards::try_hold);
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
    fn a_tiles_rectangle_is_cut_to_whole_pixels() {
        assert_eq!(pixels(&GeRectangle { bottom: 767.9, left: 0.5, right: 1024.0, top: 1.0 }), [0, 1, 1024, 767]);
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
