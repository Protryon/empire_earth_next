//! The graphics thread object's own bodies (was EEGraphics.cpp): the frame's start and end under the world lock of
//! the frame lock mode, the game's graphics messages and the screenshot's file. The object's
//! members are the graphics thread's own value (rts graphics.rs `GraphicsWorker`); the engine's
//! bodies are called directly; each other C++ call is a case of EEGraphics.cpp's `EEGraphicsOp`.
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

#![allow(clippy::unnecessary_cast)]

use crate::rts::graphics::GraphicsWorker;

use super::P;
use crate::rts::render_objects::{RenderObject, RenderPass};
use ee_render::gfx::game_scene::SceneChange;
use ee_render::renderer::system::System;

/// The engine's render objects' pass `which` (RTSGraphics::FrameStarting, FrameDone).
fn engine_pass(system: &mut System, g: &mut GraphicsWorker, which: RenderPass) {
    #[cfg(not(test))]
    crate::rts::graphics::objects_pass_direct(system, g, which);
    #[cfg(test)]
    let _ = (system, g, which);
}

/// EEGraphics::FrameStarting: the frame's data copied under the world lock
/// (the read lock and the UI's for modes 0 and 1, the write lock for 2 and 3; 1 and 3 keep it until FrameDone).
#[cfg(not(test))]
pub fn try_lock_frame(g: &GraphicsWorker) -> bool {
    let mode = g.lock_mode;
    if mode == 0 || mode == 1 {
        // UI commands can own the writer while updating the frame. Never
        // wait here with the other lock held. Return to the message pump.
        let Some(frame) = crate::frame::FrameGuard::try_hold() else { return false };
        if crate::sim_world::is_lock_ready() && !crate::sim_world::try_read_lock() {
            return false;
        }
        std::mem::forget(frame); // released in FrameStarting or FrameDone
    } else {
        super::world_write_lock(true);
    }
    true
}

pub fn ee_gamecpp_gfx_frame_starting(
    owner: &'static crate::sim_world::WorldCell,
    system: &mut System,
    g: &mut GraphicsWorker,
) {
    for change in g.scene_changes.drain(..) {
        system.renderer().game_scene_mut().change(change);
    }
    let camera = owner.shared().camera.clone();
    camera.set_scene_current(false);
    camera.set_lists_current(false);
    owner.inspect(std::panic::Location::caller(), |sim_world| {
        super::ro_views::take_render_snapshot(system, &mut g.frame, sim_world);
        // (a frame with a world in it is told of as its clocks go on)
        if !g.mRenderObjects.contains(&(RenderObject::GroundShadows as u8)) {
            crate::mods::presentation::menu_frame(sim_world);
        }
    });
    engine_pass(system, g, RenderPass::FrameStarting);
    let mode = g.lock_mode;
    if mode == 0 {
        super::world_read_lock(false);
        crate::frame::leave();
    } else if mode == 2 {
        super::world_write_lock(false);
    }
}

/// EEGraphics::FrameDone: the frame finished and the lock kept since FrameStarting released (modes 1 and 3).
pub fn ee_gamecpp_gfx_frame_done(system: &mut System, g: &mut GraphicsWorker) {
    engine_pass(system, g, RenderPass::FrameDone);
    let mode = g.lock_mode;
    if mode == 1 {
        super::world_read_lock(false);
        crate::frame::leave();
    } else if mode == 3 {
        super::world_write_lock(false);
    }
}

/// The message that makes the renderer's scene a new one.
pub(crate) const RESET_SCENE: u32 = 0x50c;

/// The scene released if the World is free now. False: ask again.
fn try_release_scene(owner: &crate::sim_world::WorldCell) -> bool {
    if !super::render_object::scene_initialised(owner) {
        return true;
    }
    let Some(_gate) = crate::sim_world::WorldScope::try_write_guard() else { return false };
    owner.command(|world| super::render_object::release_scene(owner, world));
    true
}

/// The graphics thread releases the scene between two frames, and is waited for. Call it with no World held: the
/// release takes it.
#[cfg(not(test))]
pub(crate) fn release_scene_and_wait(owner: &crate::sim_world::WorldCell) {
    let graphics = crate::rts::graphics::GraphicsId::current();
    let asked = graphics.is_some_and(|g| crate::rts::graphics::post_direct(g, 0x504, (0, 0)).is_ok());
    crate::rts::graphics::wait_for_queue();
    while asked && super::render_object::scene_initialised(owner) {
        ee_base::plat_core::time::sleep(1);
    }
}

/// A screenshot; the parameter is the capture's width.
const MESSAGE_SCREENSHOT: u32 = 0x505;
const MESSAGE_SCREENSHOT_WITHOUT_INTERFACE: u32 = 0x503;

/// A message that could not be handled yet goes behind the others -> whether it did: not once the thread stops.
fn post_again(message: u32, first: P) -> bool {
    ee_base::plat_core::time::sleep(1);
    let graphics = crate::rts::graphics::GraphicsId::current();
    graphics.is_some_and(|graphics| crate::rts::graphics::post_direct(graphics, message, (first, 0)).is_ok())
}

/// EEGraphics::HandleMessage: the game's graphics messages (the fades, the letterbox, the scene's start and
/// release, the UI's redraw, a screenshot, the lock mode, the queue-done signal); the others RTSGraphics'.
pub fn ee_gamecpp_gfx_handle_message(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    g: &mut GraphicsWorker,
    message: u32,
    p1: P,
) {
    // The UI can be waiting for a pause or queue acknowledgement during
    // an edit: nothing here waits for the World while it is in the queue's
    // way.
    match message {
        0x506 => {
            g.scene_changes.push(SceneChange::LightFade { down: false, frames: p1 as u32 });
        }
        0x507 => {
            g.scene_changes.push(SceneChange::LightFade { down: true, frames: p1 as u32 });
        }
        0x508 => {
            g.scene_changes.push(SceneChange::Letterbox { out: false, frames: p1 as u32 });
        }
        0x509 => {
            g.scene_changes.push(SceneChange::Letterbox { out: true, frames: p1 as u32 });
        }
        0x504 => {
            if !try_release_scene(owner) {
                // Whoever has the World may wait for a message behind this one.
                post_again(message, p1);
            }
        }
        0x50b => crate::frame::request_redraw(),
        RESET_SCENE => g.scene_changes.push(SceneChange::Reset),
        MESSAGE_SCREENSHOT | MESSAGE_SCREENSHOT_WITHOUT_INTERFACE => {
            let interface = message == MESSAGE_SCREENSHOT;
            let capture = super::render_to::ScreenCapture { width: p1 as u32 as i32, interface };
            // Whoever has the World may wait for a message behind this one, as with the scene's release.
            if screenshot(owner, g, capture, session).is_ok() || !post_again(message, p1) {
                g.capture_done();
            }
        }
        0x501 => {}
        0x502 => g.lock_mode = p1 as i32,
        crate::rts::graphics::MESSAGE_MARK => g.signals.marks.reach(p1),
        _ => crate::rts::graphics::handle_message(g, message, p1),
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
    let jpg = super::global_objects::with_settings(|p| p.mTakeJPGScreenshots);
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
    let message = if interface { MESSAGE_SCREENSHOT } else { MESSAGE_SCREENSHOT_WITHOUT_INTERFACE };
    crate::rts::graphics::capture_and_wait(message, width);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    use crate::sim_world::{ready_on_this_thread, WorldCell, WorldScope};

    /// A thread that pauses the graphics may hold the World. The scene's release was ahead of the pause in the queue and
    /// waited for the World, so the answer never came.
    #[test]
    fn the_scenes_release_does_not_hold_up_the_queue_while_the_world_is_taken() {
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let session = owner.shared();
        let started = owner.graphics().media().scene_started.clone();
        started.store(true, Ordering::Relaxed);
        let mut g = GraphicsWorker::new(Default::default());
        let world = WorldScope::write_guard();
        let (done, finished) = std::sync::mpsc::channel();
        let other = session.clone();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            ee_gamecpp_gfx_handle_message(owner, &other, &mut GraphicsWorker::new(Default::default()), 0x504, 0);
            done.send(()).unwrap();
        });
        finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the release waits for the World");
        assert!(started.load(Ordering::Relaxed), "released without the World");
        drop(world);
        // Another test can have the gate for a moment.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while started.load(Ordering::Relaxed) && std::time::Instant::now() < end {
            ee_gamecpp_gfx_handle_message(owner, &session, &mut g, 0x504, 0);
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
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            let mut g = GraphicsWorker::new(Default::default());
            ee_gamecpp_gfx_handle_message(owner, &session, &mut g, MESSAGE_SCREENSHOT_WITHOUT_INTERFACE, 512);
            done.send(g.signals.captures.reached()).unwrap();
        });
        // no graphics thread runs that could take it up again, so whoever asked goes on without a picture
        let given_up =
            finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the capture waits for the World");
        assert_eq!(given_up, 1);
        drop(world);
    }
}
