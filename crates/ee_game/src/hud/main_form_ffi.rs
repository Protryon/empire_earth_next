//! The main game form's entry points over the running game: each opens a form call (its record holds the form, the
//! picked unit, the held text, the dialog message) and runs the form's work with its live host
//! (`main_form_calls.rs`).

use crate::hud::hud_direct::FormCallHead;
use crate::hud::main_form;
use crate::hud::main_form_calls::Host;
use crate::input::mouse_modes::MouseMode;
use crate::sim_world::WorldScope;
use crate::ui_host::game_cpp::Ffi;
use crate::ui_host::hud_controls::with_form_call;
use crate::ui_runtime::ui_helpers::WorldInput;
use crate::ui_runtime::world_form::{FormKey, Slot, WorldForm};
use ee_sim::World;

/// Runs `act` with the live host over `call`.
fn with_host<'scope, R>(call: &mut FormCallHead<'scope>, act: impl FnOnce(&mut Host<'_, 'scope, Ffi>) -> R) -> R {
    act(&mut Host { c: &mut Ffi, rec: call })
}

/// The world stack has already registered the HUD when these callbacks run.
pub(crate) fn lifecycle(form: &WorldForm, slot: Slot, world: &mut World) -> isize {
    if slot == Slot::Destroy {
        crate::hud::hud_bodies_ffi::main_form_destroy(Some(form.key()));
        return 0;
    }
    with_form_call(WorldScope::outputs(world), Some(form.key()), |call| {
        match slot {
            Slot::Activate => with_host(call, |host| main_form::activate(host, world)),
            Slot::Deactivate => with_host(call, |host| main_form::deactivate(host, world)),
            Slot::Open => {
                crate::hud::icon_bar_ops::sounds(&mut Ffi, true);
                with_host(call, |host| main_form::open(host, world));
            }
            Slot::Close => {
                with_host(call, |host| main_form::close(host));
                crate::hud::icon_bar_ops::sounds(&mut Ffi, false);
                crate::iced_ui::hud_model::close();
                if crate::lobby::shell::take_game_return() {
                    crate::lobby::shell::post_return_from_game();
                }
            }
            Slot::Frame => {
                let result = with_host(call, |host| main_form::copy_data(host, world));
                crate::hud::status_button_ffi::refresh_commands(call, world);
                return result as i32 as isize;
            }
            Slot::PointerMoved => with_host(call, |host| main_form::preview(host, world)),
            Slot::Destroy => unreachable!(),
        }
        0
    })
}

/// `EEUIFMainGame::ShowInformation` of the call's dialog message.
pub fn main_form_show_information(call: &mut FormCallHead, world: &mut World) {
    with_host(call, |host| main_form::show_information(host, world));
}

pub(crate) fn construct(form: FormKey, world: &mut World) {
    crate::input::camera_ffi::reset_grab(crate::input::camera::View::Game);
    with_form_call(WorldScope::outputs(world), Some(form), |call| {
        with_host(call, |host| main_form::construct(host, world))
    });
}

/// Read the live status and command panel without running a window input pass.
pub(crate) fn present(form: FormKey, paused: bool, messages: u32, fps: f32, world: &mut World) {
    with_form_call(WorldScope::outputs(world), Some(form), |call| {
        use main_form::FormHost;
        call.status = Some(crate::hud::hud_direct::FrameStatus {
            paused,
            messages,
            time: world.saved_physics().game_clock,
            fps,
            speed: ee_sim::netmsg::bodies::GameSpeed::current(world),
        });
        with_host(call, |host| {
            if host.has_player(world) && host.has_technologies(world) {
                host.hold_epoch_title(world);
                host.show_title();
            }
            main_form::refresh_status(host, world);
        });
        crate::hud::status_button_ffi::refresh_commands(call, world);
    });
}

/// Set the HUD's current interaction mode.
pub(crate) fn set_ui_state_of(form: Option<FormKey>, mode: MouseMode, world: &mut World) {
    with_form_call(WorldScope::outputs(world), form, |call| {
        with_host(call, |host| main_form::set_ui_state(host, mode, world))
    });
}

/// Each update gets an independent form call, including nested callbacks.
pub(crate) fn apply_update(form: Option<FormKey>, update: main_form::HudUpdate, world: &mut World) {
    with_form_call(WorldScope::outputs(world), form, |call| with_host(call, |host| update.apply(host, world)))
}

pub(crate) fn update_input(form: &WorldForm, pass: WorldInput, world: &mut World) {
    let form = Some(form.key());
    with_form_call(WorldScope::outputs(world), form, |call| match pass {
        WorldInput::Keyboard => {
            let mode = crate::hud::main_form_fields::with_fields(form, |record| record.ui_state).unwrap_or_default();
            with_host(call, |host| crate::input::mouse_modes::update_keyboard(host, mode, world))
        }
        WorldInput::Mouse => with_host(call, |host| crate::input::mouse_modes::update_mouse(host, world)),
    });
}

/// `EEUIFMainGame::SetEntityGroup(group)`.
pub fn main_form_entity_group(call: &mut FormCallHead, group: main_form::ControlGroup, world: &mut World) {
    with_host(call, |host| main_form::set_entity_group(host, group, world));
}

/// Keep the active wall placement alive through nested form callbacks.
pub(crate) fn wall_update(call: &mut FormCallHead, x: f32, y: f32, world: &mut World) {
    let wall = call.o.wall.clone().expect("active wall placement");
    with_host(call, |host| crate::input::mouse_modes::wall_update(host, &wall, [x, y], world));
}

/// Keep the active gate placement alive through nested form callbacks.
pub(crate) fn gate_update(call: &mut FormCallHead, x: f32, y: f32, world: &mut World) {
    let gate = call.o.gate.clone().expect("active gate placement");
    with_host(call, |host| crate::input::mouse_modes::gate_update(host, &gate, [x, y], world));
}
