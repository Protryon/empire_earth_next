//! The graphics thread object's own bodies (was EEGraphics.cpp): the frame's start under the World's read lock and its
//! end, the game's graphics messages and the screenshot's file. The object's
//! members are the graphics thread's own value (rts graphics.rs `GraphicsWorker`); the engine's
//! bodies are called directly; each other C++ call is a case of EEGraphics.cpp's `EEGraphicsOp`.
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

#![allow(clippy::unnecessary_cast)]

use crate::rts::graphics::{GraphicsWorker, Request};

use crate::rts::render_objects::{RenderObject, RenderPass};
use ee_render::renderer::system::System;

/// The engine's render objects' pass `which` (RTSGraphics::FrameStarting, FrameDone).
fn engine_pass(system: &mut System, g: &mut GraphicsWorker, which: RenderPass) {
    #[cfg(not(test))]
    crate::rts::graphics::objects_pass_direct(system, g, which);
    #[cfg(test)]
    let _ = (system, g, which);
}

/// The World's read lock for a frame's start, which gives it back ([`gfx_frame_starting`]). False: another
/// thread has the World. It may wait for the graphics thread, so never wait here: return to the message pump.
#[cfg(not(test))]
pub fn try_lock_frame() -> bool {
    !crate::sim_world::is_lock_ready() || crate::sim_world::try_read_lock()
}

/// EEGraphics::FrameStarting: the frame's data copied under the World's read lock, which ends here.
pub fn gfx_frame_starting(owner: &'static crate::sim_world::WorldCell, system: &mut System, g: &mut GraphicsWorker) {
    for change in g.scene_changes.drain(..) {
        system.renderer().game_scene_mut().change(change);
    }
    let camera = owner.shared().camera.clone();
    camera.set_scene_current(false);
    camera.set_lists_current(false);
    owner.inspect(std::panic::Location::caller(), |sim_world| {
        super::ro_views::take_render_snapshot(system, &mut g.frame, sim_world);
        // (a frame with a world in it is told of as its clocks go on)
        if !g.render_objects.contains(&RenderObject::GroundShadows) {
            crate::mods::presentation::menu_frame(sim_world);
        }
    });
    engine_pass(system, g, RenderPass::FrameStarting);
    if crate::sim_world::is_lock_ready() {
        crate::sim_world::read_unlock();
    }
}

/// EEGraphics::FrameDone: the frame finished.
pub fn gfx_frame_done(system: &mut System, g: &mut GraphicsWorker) {
    engine_pass(system, g, RenderPass::FrameDone);
}

/// The scene released if the World is free now. False: ask again.
fn try_release_scene(owner: &crate::sim_world::WorldCell) -> bool {
    if !super::render_object::scene_initialised(owner) {
        return true;
    }
    let Some(_gate) = crate::sim_world::WorldScope::try_write_guard() else { return false };
    owner.command(|world| super::render_object::release_scene(owner, world));
    true
}

/// EEGraphics::HandleMessage: the game's requests of the graphics thread (the scene's fades, letterbox and release, a
/// screenshot, the ambient sounds, the grid); the others are RTSGraphics'.
pub(crate) fn handle(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    g: &mut GraphicsWorker,
    request: Request,
) {
    // Whoever has the World may wait for a request behind this one, such as a pause. So nothing here waits for the
    // World: what needs it is put off while another thread has it.
    match request {
        Request::Scene(change) => g.scene_changes.push(change),
        Request::AmbientSounds(switch) => g.fill.ambient.change(switch),
        Request::StepGrid { backwards } => g.frame.step_grid(backwards),
        Request::ReleaseScene(released) => {
            if !try_release_scene(owner) {
                g.put_off(Request::ReleaseScene(released));
            }
        }
        Request::Screenshot { capture, saved } => {
            if screenshot(owner, g, capture, session).is_err() {
                g.put_off(Request::Screenshot { capture, saved });
            }
        }
        Request::Reached(reached) => drop(reached),
        request => crate::rts::graphics::handle(g, request),
    }
}

/// EEGraphics::SaveScreenShot: the capture rendered into the first free file EE###.bmp (or .jpg). Call it with no World
/// held: each frame's start reads it.
fn screenshot(
    owner: &crate::sim_world::WorldCell,
    g: &mut GraphicsWorker,
    capture: super::render_to::ScreenCapture,
    session: &ee_sim::world::game_hooks::SharedWorld,
) -> Result<(), super::render_to::Busy> {
    let frame = |interface| super::render_to::render_frame(g, interface);
    let picture = super::render_to::render_to(owner, capture, session, frame)?;
    let mut file = ee_base::fs::spec::TempSpec::startup();
    let jpg = super::global_objects::with_settings(|p| p.take_jpg_screenshots);
    let extension = if jpg { "jpg" } else { "bmp" };
    let mut index: i32 = 0;
    loop {
        file.0.file.assign_bytes(format!("EE{index:03}.{extension}").as_bytes());
        index += 1;
        if file.0.create() != Err(ee_base::fs::Error::AlreadyExists) {
            break;
        }
    }
    if let Some(picture) = picture {
        use ee_render::openformats::screenshot::{save_screenshot, ScreenshotFormat};
        let format = if jpg { ScreenshotFormat::Jpeg } else { ScreenshotFormat::Bmp };
        // a screenshot that cannot be written is skipped, as the original's
        let _ = save_screenshot(&picture, ee_base::fs::GameFile::of_temp(&mut file), format);
    }
    Ok(())
}

/// The screen drawn once more and saved by the graphics thread, waited for. Call it with no World held.
#[cfg(not(test))]
pub(crate) fn save_screenshot_and_wait(width: i32, interface: bool) {
    crate::rts::graphics::capture_and_wait(super::render_to::ScreenCapture { width, interface });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    use crate::gamecpp::render_to::ScreenCapture;
    use crate::rts::graphics::Answer;
    use crate::sim_world::{ready_on_this_thread, WorldCell, WorldScope};

    /// A worker with no thread that runs it: what it puts off is dropped.
    fn worker() -> GraphicsWorker {
        GraphicsWorker::new(Default::default(), std::sync::mpsc::channel().0)
    }

    /// A thread that pauses the graphics may hold the World. The scene's release was ahead of the pause in the queue and
    /// waited for the World, so the answer never came.
    #[test]
    fn the_scenes_release_does_not_hold_up_the_queue_while_the_world_is_taken() {
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let session = owner.shared();
        let started = owner.graphics().media().scene_started.clone();
        started.store(true, Ordering::Relaxed);
        let world = WorldScope::write_guard();
        let (done, finished) = std::sync::mpsc::channel();
        let other = session.clone();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            handle(owner, &other, &mut worker(), Request::ReleaseScene(Answer::new().0));
            done.send(()).unwrap();
        });
        finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the release waits for the World");
        assert!(started.load(Ordering::Relaxed), "released without the World");
        drop(world);
        // Another test can have the gate for a moment.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while started.load(Ordering::Relaxed) && std::time::Instant::now() < end {
            handle(owner, &session, &mut worker(), Request::ReleaseScene(Answer::new().0));
        }
        assert!(!started.load(Ordering::Relaxed));
    }

    /// A screenshot ahead of a pause in the queue waited for the World too.
    #[test]
    fn a_screenshot_does_not_hold_up_the_queue_while_the_world_is_taken() {
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let session = owner.shared();
        let world = WorldScope::write_guard();
        let (saved, given_up) = Answer::new();
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            let capture = ScreenCapture { width: 512, interface: false };
            handle(owner, &session, &mut worker(), Request::Screenshot { capture, saved });
            // no graphics thread runs that could take it up again, so whoever asked goes on without a picture
            given_up.wait();
            done.send(()).unwrap();
        });
        finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the capture waits for the World");
        drop(world);
    }
}
