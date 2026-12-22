//! What the graphics thread and the mouse ask of the renderer, the input system and the window (rts graphics.rs
//! `GraphicsCpp`): the scene's start, the frame shown, the mouse and its input lock.

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// The scene begins; false when there is no frame to draw into.
pub fn begin_scene(g: &mut ee_render::renderer::system::System) -> bool {
    g.begin_scene()
}
/// The frame shown in the window.
pub fn show_frame(g: &mut ee_render::renderer::system::System) {
    g.show();
}
/// The alpha reference 0 before the render objects' scenes: the 3D scene's.
pub fn reset_alpha_reference(g: &mut ee_render::renderer::system::System) {
    crate::gamecpp::rast::scene_in(g, |s| s.alpha_ref = 0.0);
}

// ---- the mouse (its record and input lock, made and deleted here)

static MOUSE: std::sync::Mutex<Option<std::sync::Arc<MouseOwner>>> = std::sync::Mutex::new(None);
fn mouse_slot() -> std::sync::MutexGuard<'static, Option<std::sync::Arc<MouseOwner>>> {
    MOUSE.lock().unwrap_or_else(|e| e.into_inner())
}
/// A caller keeps the mouse it found: deleting the mouse cannot free it under a held input lock.
fn live_mouse_owner() -> Option<std::sync::Arc<MouseOwner>> {
    mouse_slot().clone()
}
pub(crate) fn mouse_signals() -> Option<std::sync::Arc<ee_render::gfx::input_views::MouseSignals>> {
    live_mouse_owner().map(|m| m.fields.signals.clone())
}
/// `gMouse->Update()`.
pub fn mouse_update() {
    if let Some(mouse) = live_mouse_owner() {
        super::mouse::update_live(&mouse.fields);
    }
}
/// `gMouse->mInputLock->Enter()`.
pub fn mouse_input_enter() {
    live_mouse_owner().expect("a live mouse").input.enter();
}
/// `gMouse->mInputLock->Leave()`.
pub fn mouse_input_leave() {
    live_mouse_owner().expect("a live mouse").input.leave();
}

pub(crate) fn graphics_thread_name_str() -> &'static str {
    "Graphics"
}
/// `SIM_MODE != 0`.
pub fn sim_mode() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get() != 0
}

// ---- the input system, the display and the window (their Rust objects)

/// `gISMouse->RefreshXY()`.
pub fn mouse_refresh_xy() {
    if let Some(m) = ee_base::input::system::mouse() {
        m.refresh_xy();
    }
}
// ---- the game's mouse, Rust-made (EEMouse is its record alone; was its C++ constructor and destructor)

/// The mouse's record and its input lock, in one allocation that lives from `mouse_new` to `mouse_delete`.
struct MouseOwner {
    fields: super::mouse::EeRtsMouseFields,
    input: ee_base::ts::ReentrantMutex,
}

pub(crate) fn mouse_new() {
    use ee_base::ts::ReentrantMutex;
    let desktop = ee_base::plat_winit::primary_display_size().unwrap_or_default();
    let owner = MouseOwner { fields: super::mouse::initial_fields(desktop), input: ReentrantMutex::new() };
    *mouse_slot() = Some(std::sync::Arc::new(owner));
}

pub(crate) fn mouse_delete() {
    mouse_slot().take();
}
