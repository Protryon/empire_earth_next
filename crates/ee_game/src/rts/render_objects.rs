//! The render objects the graphics thread draws, as kinds (LLE/UI round 8; were the C++ family under
//! RTSRenderObject: EERenderObject and its six classes EEROEffects, EEROTerrain, EEROGroundShadows, EEROUnits,
//! EEROWater and EEROUserInterface, each overriding the four frame slots).
//!
//! The graphics object's list ([`super::graphics::GraphicsWorker`]'s `mRenderObjects`) holds kinds; each pass
//! ([`pass`]: FrameStarting 0, SceneStarting 1, RenderScene 2, FrameDone 3) is a match on the kind over the game's
//! bodies (gamecpp ro_views.rs, ro_units.rs, render_object.rs, ro_misc.rs); the slots a class left empty match
//! nothing. Only the terrain's grid mode is owned by a render object. The screens provide
//! their live form data for the UI passes.

use core::sync::atomic::{AtomicI32, Ordering};

use crate::gamecpp::{render_object, ro_misc, ro_units, ro_views};
use ee_render::renderer::system::System;

/// A render object, by the byte the graphics object's list holds (in the order the game posts them).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderObject {
    /// EEROEffects (the original's gU565360): the effects' render queues and the z buffer under them.
    Effects = 0,
    /// EEROTerrain (gU56535C): the sky, the terrain, its highlights and grid.
    Terrain = 1,
    /// EEROGroundShadows (gU565358): the shadows and the effects' ground pass.
    GroundShadows = 2,
    /// EEROUnits (gU565354): the units' models, rings, bars and labels.
    Units = 3,
    /// EEROWater (gU565350): the water's animation and draw.
    Water = 4,
    /// EEROUserInterface (gU56534C): frame data and the depth clears under HUD panels.
    UserInterface = 5,
}

impl RenderObject {
    /// Every render object, in the order `EEPostGraphicsAll` posts them (`ALL[n] as u8 == n`).
    pub const ALL: [Self; 6] =
        [Self::Effects, Self::Terrain, Self::GroundShadows, Self::Units, Self::Water, Self::UserInterface];

    /// The render object a list byte names, if any.
    pub fn from_u8(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value)).copied()
    }
}

/// The four frame slots each render object fills (`RTSRenderObject`'s virtuals), in the order a frame runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderPass {
    FrameStarting,
    SceneStarting,
    RenderScene,
    FrameDone,
}

/// EEROTerrain's `mGridMode` (0 off; non-zero: RenderScene draws the terrain grid).
static GRID_MODE: AtomicI32 = AtomicI32::new(0);
/// The terrain object made (EEROTerrain's ctor): the grid off.
pub fn new_terrain() {
    GRID_MODE.store(0, Ordering::Relaxed);
}

/// EEROTerrain::StepGridMode: the grid mode one step forwards or backwards through 0..17, wrapping around.
pub fn step_grid_mode(backwards: bool) {
    let mode = GRID_MODE.load(Ordering::Relaxed);
    GRID_MODE.store(ee_render::gfx::terrain::grid_mode_step(mode, backwards), Ordering::Relaxed);
}

/// The terrain's grid mode (`mGridMode`).
pub fn grid_mode() -> i32 {
    GRID_MODE.load(Ordering::Relaxed) as i32
}

/// The render object `kind`'s pass `which`.
pub(crate) fn pass(
    g: &mut System,
    frame: &mut ro_views::Snapshot,
    ambient: &mut crate::gamecpp::ambient_io::AmbientSounds,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    kind: RenderObject,
    which: RenderPass,
) {
    use RenderObject::*;
    use RenderPass::*;
    if which == RenderScene && kind == Terrain {
        #[cfg(not(test))]
        {
            ro_views::te_place_sky(g);
            ro_views::te_place_terrain(g, owner);
            super::frame::run_pass(g, ee_render::renderer::Pass::Sky);
        }
    }
    match (kind, which) {
        (Effects, FrameStarting) => {
            owner.command(|sim_world| render_object::queue_effects(g, owner, session, sim_world))
        }
        (Effects, SceneStarting) => ro_misc::ee_gamecpp_ov_effects_scene_starting(g),
        (Terrain, FrameStarting) => {
            owner.command(|sim_world| ro_views::terrain_frame_starting(g, frame, owner, sim_world))
        }
        (Terrain, RenderScene) => ro_views::terrain_render_scene(g),
        (GroundShadows, FrameStarting) => {
            owner.command(|sim_world| render_object::frame_clocks_and_camera(g, owner, &owner.camera, sim_world));
            owner.command(|sim_world| render_object::fill_render_lists(g, ambient, owner, session, sim_world));
        }
        (GroundShadows, RenderScene) => {
            let quad = ee_render::gfx::shadows::shadow_model(g);
            ro_views::ground_shadows_render_scene(g, owner, frame, session.graphics.active(), quad);
        }
        (Units, FrameStarting) => {
            owner.command(|sim_world| render_object::fill_render_lists(g, ambient, owner, session, sim_world))
        }
        (Units, RenderScene) => ro_units::ee_gamecpp_ru_draw(g, owner, frame, session, false),
        (Units, FrameDone) => ro_units::ee_gamecpp_ru_frame_done(g, owner, frame, session),
        (Water, FrameStarting) => {
            // the world map's terrain (the graphics thread's frame), at the clock's time (`TMGetTime`), on the scene's
            // water clock. Keep the scene borrow separate from the terrain update.
            let mut clock = crate::gamecpp::rast::scene_in(g, |s| s.terrain_water);
            let now = ee_base::time::current_time();
            owner.terrain_views.write(frame.map).update_water_animation(&mut clock, now);
            crate::gamecpp::rast::scene_in(g, |s| s.terrain_water = clock);
        }
        (Water, RenderScene) => ro_views::water_render_scene(g, frame, owner),
        (UserInterface, FrameStarting) => owner.inspect(std::panic::Location::caller(), |sim_world| {
            ro_views::ui_frame_starting(frame, &owner.ui, sim_world)
        }),
        (UserInterface, SceneStarting) => ro_views::ui_scene_starting(g, frame, &owner.camera),
        _ => {}
    }
}

/// `gGraphics->PostClearRenderObjects()` (message 0x406).
pub fn post_clear() {
    post(0x406, 0);
}

/// `gGraphics->PostPushRenderObject(kind's object)` (message 0x404).
pub fn post_push(kind: RenderObject) {
    post(0x404, kind as usize);
}

/// `gGraphics->PostFadeIn(value)` (message 0x506).
pub fn post_fade_in(value: u32) {
    post(0x506, value as usize);
}

/// A message to the graphics thread of gGraphics (`mThread->Post(message, first, NULL, true)`).
pub fn post(message: u32, first: usize) {
    #[cfg(not(test))]
    {
        if let Some(graphics) = super::graphics::GraphicsId::current() {
            let _ = super::graphics::post_direct(graphics, message, (first, 0));
        }
    }
    #[cfg(test)]
    let _ = (message, first);
}
