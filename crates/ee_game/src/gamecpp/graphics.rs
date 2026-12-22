//! The graphics thread object's own bodies (was EEGraphics.cpp): the frame's start and end under the world lock of
//! the frame lock mode, the game's graphics messages, the surfaces' restore and the screenshot's file. The object's
//! members are its record (rts graphics.rs `EeRtsGraphicsFields`, the class folded in LLE/UI round 8); the engine's
//! bodies are called directly; each other C++ call is a case of EEGraphics.cpp's `EEGraphicsOp`.
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

#![allow(clippy::unnecessary_cast)]

use crate::rts::graphics::{signals, GraphicsId};
use std::sync::atomic::Ordering;

use super::P;
use crate::rts::render_objects::RenderPass;
use ee_render::renderer::system::System;

/// The graphics thread reads only the shared frame lock mode.
fn lock_mode(g: GraphicsId) -> i32 {
    signals(g).map_or(0, |state| state.lock_mode.load(Ordering::Acquire))
}

/// The engine's render objects' pass `which` (RTSGraphics::FrameStarting, FrameDone).
fn engine_pass(system: &mut System, g: GraphicsId, which: RenderPass) {
    #[cfg(not(test))]
    crate::rts::graphics::objects_pass_direct(system, g, which);
    #[cfg(test)]
    let _ = (system, g, which);
}

/// A message posted to the graphics object's thread.
fn post(g: GraphicsId, message: u32) {
    #[cfg(not(test))]
    let _ = crate::rts::graphics::post_direct(g, message, (0, 0));
    #[cfg(test)]
    let _ = (g, message);
}

/// EEGraphics::FrameStarting: the frame's data copied under the world lock
/// (the read lock and the UI's for modes 0 and 1, the write lock for 2 and 3; 1 and 3 keep it until FrameDone).
#[cfg(not(test))]
pub fn try_lock_frame(g: GraphicsId) -> bool {
    let mode = lock_mode(g);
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

pub fn ee_gamecpp_gfx_frame_starting(owner: &'static crate::sim_world::WorldCell, system: &mut System, g: GraphicsId) {
    let camera = owner.shared().camera.clone();
    camera.set_scene_current(false);
    camera.set_lists_current(false);
    owner.inspect(std::panic::Location::caller(), |sim_world| {
        super::ro_views::take_render_snapshot(
            crate::sim_world::WorldScope::session(owner).view().expect("graphics world"),
            sim_world,
        )
    });
    engine_pass(system, g, RenderPass::FrameStarting);
    let mode = lock_mode(g);
    if mode == 0 {
        super::world_read_lock(false);
        crate::frame::leave();
    } else if mode == 2 {
        super::world_write_lock(false);
    }
}

/// EEGraphics::FrameDone: the frame finished and the lock kept since FrameStarting released (modes 1 and 3).
pub fn ee_gamecpp_gfx_frame_done(system: &mut System, g: GraphicsId) {
    engine_pass(system, g, RenderPass::FrameDone);
    let mode = lock_mode(g);
    if mode == 1 {
        super::world_read_lock(false);
        crate::frame::leave();
    } else if mode == 3 {
        super::world_write_lock(false);
    }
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

/// The graphics thread releases the scene between two frames, and is waited for. Call it with no World held: the
/// release takes it.
#[cfg(not(test))]
pub(crate) fn release_scene_and_wait(owner: &crate::sim_world::WorldCell) {
    let graphics = GraphicsId::current();
    let asked = graphics.is_some_and(|g| crate::rts::graphics::post_direct(g, 0x504, (0, 0)).is_ok());
    super::render_to::post_queue_barrier_and_wait(graphics);
    while asked && super::render_object::scene_initialised(owner) {
        ee_base::plat_core::time::sleep(1);
    }
}

/// EEGraphics::HandleMessage: the game's graphics messages (the fades, the letterbox, the scene's start and
/// release, the UI's redraw, a screenshot, the lock mode, the queue-done signal); the others RTSGraphics'.
pub fn ee_gamecpp_gfx_handle_message(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    g: GraphicsId,
    message: u32,
    p1: P,
    p2: P,
) {
    // The UI can be waiting for a pause or queue acknowledgement during
    // an edit: nothing here waits for the World while it is in the queue's
    // way. A screenshot enters it for each camera move and each frame.
    match message {
        0x506 => {
            super::render_object::light_fade(owner, false, p1 as u32);
        }
        0x507 => {
            super::render_object::light_fade(owner, true, p1 as u32);
        }
        0x508 => {
            super::render_object::letterbox(owner, false, p1 as u32);
        }
        0x509 => {
            super::render_object::letterbox(owner, true, p1 as u32);
        }
        0x504 => {
            if !try_release_scene(owner) {
                // Whoever has the World may wait for a message behind this one.
                ee_base::plat_core::time::sleep(1);
                let _ = crate::rts::graphics::post_direct(g, message, (p1, p2));
            }
        }
        0x50b => crate::frame::request_redraw(),
        0x505 => screenshot(owner, g, p1, session),
        0x501 => {}
        0x502 => {
            if let Some(state) = signals(g) {
                state.lock_mode.store(p1 as i32, Ordering::Release);
            }
        }
        0x50a => {
            if let Some(state) = signals(g) {
                if let Some(done) = &state.queue_done {
                    done.set();
                }
            }
        }
        _ => {
            #[cfg(not(test))]
            crate::rts::graphics::handle_message_direct(g, message, p1, p2);
            #[cfg(test)]
            let _ = p2;
        }
    }
}

/// EEGraphics::RestoreSurfaces: the lost surfaces restored, then the UI redrawn (two more redraws posted); the
/// restore's result. (The renderer draws the pointer each frame: nothing of it to reload.)
pub fn ee_gamecpp_gfx_restore_surfaces(g: GraphicsId) -> i32 {
    #[cfg(not(test))]
    let result = crate::rts::graphics::restore_surfaces_direct(g);
    #[cfg(test)]
    let result: i32 = 0;
    if result == 0 {
        crate::frame::request_redraw();
        post(g, 0x50b);
        post(g, 0x50b);
    }
    result
}

/// EEGraphics::SaveScreenShot: the capture rendered into the first free file EE###.bmp (or .jpg), or
/// EEPostGame-M-D-Y-###.jpg for the post-game map, then the capture signalled done. Call it with no World held: each
/// frame's start reads it.
fn screenshot(
    owner: &crate::sim_world::WorldCell,
    g: GraphicsId,
    id: usize,
    session: &ee_sim::world::game_hooks::SharedWorld,
) {
    let Some(mut capture) = super::render_to::ScreenCapture::get(id) else { return };
    let file = super::OwnedSpec::new();
    let t = super::time_of_day();
    let now = [t.month, t.day, t.year, t.hour, t.minute, t.second];
    let post_game = capture.post_game;
    let jpg = super::global_objects::with_settings(|p| p.mTakeJPGScreenshots) || post_game;
    let extension = if jpg { "jpg" } else { "bmp" };
    let mut index: i32 = 0;
    loop {
        let name = if post_game {
            // TMTime: the month (0-based), the day, the year, ...
            format!("EEPostGame-{}-{}-{}-{:03}.{}", now[0] + 1, now[1], now[2], index, extension)
        } else {
            format!("EE{:03}.{}", index, extension)
        };
        super::spec_set_file(file.handle(), name.as_bytes());
        index += 1;
        if file.handle().create() != Err(ee_base::fs::Error::AlreadyExists) {
            break;
        }
    }
    super::render_to::render_to(owner, &mut capture, session, || super::render_to::render_frame(g));
    #[cfg(not(test))]
    {
        let jpg = super::global_objects::with_settings(|p| p.mTakeJPGScreenshots) || capture.post_game;
        file.handle().with(|file| {
            owner.graphics().with_gx(|gx| crate::rts::ge_direct::save_capture(gx, &mut capture, file, jpg))
        });
    }
    capture.complete(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim_world::{ready_on_this_thread, WorldCell, WorldScope};

    /// A thread that pauses the graphics may hold the World. The scene's release was ahead of the pause in the queue and
    /// waited for the World, so the answer never came.
    #[test]
    fn the_scenes_release_does_not_hold_up_the_queue_while_the_world_is_taken() {
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let session = owner.shared();
        let scene = owner.graphics().media().scene.clone();
        scene.set_started(true);
        let g = GraphicsId::from_raw(1).unwrap();
        let world = WorldScope::write_guard();
        let (done, finished) = std::sync::mpsc::channel();
        let other = session.clone();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            ee_gamecpp_gfx_handle_message(owner, &other, g, 0x504, 0, 0);
            done.send(()).unwrap();
        });
        finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the release waits for the World");
        assert!(scene.started(), "released without the World");
        drop(world);
        // Another test can have the gate for a moment.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while scene.started() && std::time::Instant::now() < end {
            ee_gamecpp_gfx_handle_message(owner, &session, g, 0x504, 0, 0);
        }
        assert!(!scene.started());
    }
}
