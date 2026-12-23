//! Device polling and dispatch for the active world, under the game frame guard.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]

use ee_base::input::bindings::MouseButton;
use ee_base::input::entity::Entity;
use ee_base::input::hotkey::{HotKeyEvent, ScanCode};
use ee_base::input::system;

use crate::gamecpp::msg_direct;

/// `kKeyControl`, `kKeyShift` (the either-side keys' scan codes).
const KEY_CONTROL: u32 = 0xe0;
const KEY_SHIFT: u32 = 0xe1;

/// The system keyboard's key (`None` for a code without one, or before initialization).
pub(crate) fn key(code: u32) -> Option<Entity> {
    Entity::key(ScanCode(code)).ok().flatten()
}

// ---- the mouse buttons and the keys

pub(crate) fn mouse_left_just_pressed() -> bool {
    MouseButton::Left.test(HotKeyEvent::JustPressed)
}
pub(crate) fn mouse_left_down() -> bool {
    MouseButton::Left.value() != 0
}
/// `UIManager::GetLMouseButton()->JustDoublePressed()`.
pub(crate) fn mouse_left_just_double_pressed() -> bool {
    MouseButton::Left.test(HotKeyEvent::DoublePressed)
}
pub(crate) fn mouse_left_just_unpressed() -> bool {
    MouseButton::Left.test(HotKeyEvent::JustUnpressed)
}
pub(crate) fn mouse_right_just_pressed() -> bool {
    MouseButton::Right.test(HotKeyEvent::JustPressed)
}
pub(crate) fn mouse_right_down() -> bool {
    MouseButton::Right.value() != 0
}
pub(crate) fn mouse_right_just_unpressed() -> bool {
    MouseButton::Right.test(HotKeyEvent::JustUnpressed)
}
pub(crate) fn key_shift_value() -> i32 {
    key(KEY_SHIFT).map_or(0, Entity::value)
}

/// A fast click can outlive the Shift key even within a single input poll.
pub(crate) fn map_shift_value() -> i32 {
    key_shift_value() | i32::from(MouseButton::Left.shifted_click() || MouseButton::Right.shifted_click())
}

pub(crate) fn map_modifiers(button: MouseButton) -> u32 {
    system::keyboard_modifiers() | u32::from(button.shifted_click())
}
pub(crate) fn uh_control_value() -> i32 {
    key(KEY_CONTROL).map_or(0, Entity::value)
}
pub(crate) fn key_exists(code: u32) -> bool {
    key(code).is_some()
}
pub(crate) fn key_value(code: u32) -> bool {
    key(code).is_some_and(|e| e.value() != 0)
}
pub(crate) fn key_just_pressed(code: u32) -> bool {
    key(code).is_some_and(|e| e.test(HotKeyEvent::JustPressed))
}
/// `gISKeyboard->GetModifierState()`.
pub(crate) fn mm_modifiers() -> u32 {
    system::keyboard_modifiers()
}

// ---- the devices

pub(crate) fn ui_has_keyboard() -> bool {
    system::keyboard().is_some()
}
pub(crate) fn ui_has_mouse() -> bool {
    system::mouse().is_some()
}
pub(crate) fn ui_has_window_and_mouse() -> bool {
    crate::gamecpp::game_window().is_some() && crate::rts::mouse::present()
}
pub(crate) fn keyboard_refresh() {
    system::keyboard().inspect(|k| k.refresh());
}
pub(crate) fn keyboard_resume() {
    system::keyboard().inspect(|k| k.resume());
}
pub(crate) fn keyboard_suspend() {
    system::keyboard().inspect(|k| k.suspend());
}
pub(crate) fn mouse_resume() {
    system::mouse().inspect(|m| m.resume());
}
pub(crate) fn mouse_suspend() {
    system::mouse().inspect(|m| m.suspend());
}

// ---- the game's mouse

pub(crate) fn mouse_x() -> f32 {
    msg_direct::mouse_position().x
}
pub(crate) fn mouse_y() -> f32 {
    msg_direct::mouse_position().y
}
pub(crate) fn mf_mouse_position(x: f32, y: f32) {
    msg_direct::mouse_set_position(ee_base::math::types::Ge2DPoint { x, y })
}

// ---- the UI manager, the world's lock, the rasterizer

pub(crate) fn manager_update_ui(sim_world: &mut ee_sim::World) {
    use crate::frame::FrameGuard;
    use crate::ui_runtime::ui_helpers::WorldInput::{Keyboard, Mouse};
    use crate::ui_runtime::world_stack;
    use ee_base::plat_ui::rect::UiPoint;

    if let Some(manager) = crate::ui_runtime::ui_objects::manager() {
        let p = msg_direct::mouse_position();
        let mut pointer_moved = false;
        // A model-owned drag has no captured toolkit control. Keep sampling it even on
        // frames without a device notification so movement and release are delivered.
        if crate::iced_ui::hud_model::world_capture() {
            world_stack::request_input_update();
        }
        // F9 may synchronously request a frame. Keep it outside the frame lock.
        let screenshot = world_stack::current().is_some()
            && crate::ui_runtime::ui_helpers::screenshot_shortcut(&mut crate::ui_host::game_cpp::Ffi, sim_world);
        // Keyboard callbacks can switch forms or open a dialog. Reacquire the frame
        // and read the active form again before offering the pointer.
        for pass in [Keyboard, Mouse] {
            if screenshot && pass == Keyboard {
                continue;
            }
            let _frame = FrameGuard::hold();
            let Some(world) = world_stack::current() else { continue };
            let changed = match pass {
                Keyboard => system::keyboard().is_some_and(|k| k.should_update()),
                Mouse => system::mouse().is_some_and(|m| m.should_update()),
            };
            pointer_moved |= pass == Mouse && changed;
            if !pass.due(world_stack::top_covered(), world_stack::input_requested(), changed) {
                continue;
            }
            if pass == Mouse {
                world.update_mouse_location(UiPoint { x: p.x, y: p.y });
            }
            match world.id() {
                crate::iced_ui::FORM_MAIN_GAME => crate::hud::main_form_ffi::update_input(&world, pass, sim_world),
                crate::iced_ui::FORM_SCENARIO_EDITOR => {
                    crate::editor::editor_form_ffi::update_input(&world, pass, sim_world)
                }
                _ => {}
            }
        }
        world_stack::finish_input();
        {
            let _frame = FrameGuard::hold();
            crate::iced_ui::dispatch_nav_events(|event| {
                crate::ui_runtime::cpp_events::dispatch_nav_event(event, sim_world)
            });
        }
        // The forms' clocks, buttons and edge scroll once a frame. What is placed follows the pointer at once.
        #[cfg(not(test))]
        {
            use crate::ui_runtime::world_form::Slot;
            let slot = if manager.owner.ui.take_frame() { Some(Slot::Frame) } else { None };
            if let Some(slot) = slot.or(pointer_moved.then_some(Slot::PointerMoved)) {
                let _frame = FrameGuard::hold();
                crate::ui_runtime::ui_objects::call_visible_forms(slot, sim_world);
            }
        }
        #[cfg(test)]
        let _ = (manager, pointer_moved);
        if let Some(m) = ee_audio::sound::managerobj::current() {
            ee_audio::sound::menu_music::update(m);
        }
    }
}
pub(crate) fn manager_relayout_all() {
    let (width, height) = crate::ui_runtime::world_form::window_size();
    // A covered form must also fit the window when it becomes visible again.
    for form in crate::ui_runtime::world_stack::stacked_forms() {
        form.relayout_at(width, height);
    }
}

pub(crate) fn world_write_lock() {
    crate::gamecpp::world_write_lock(true)
}
pub(crate) fn world_write_unlock() {
    crate::gamecpp::world_write_lock(false)
}
pub(crate) fn world_read_lock() {
    crate::gamecpp::world_read_lock(true)
}
pub(crate) fn world_read_unlock() {
    crate::gamecpp::world_read_lock(false)
}
