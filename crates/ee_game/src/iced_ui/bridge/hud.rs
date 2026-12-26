//! Live model adapter for the in-game HUD (`form 11`), and the executor of the in-game screens' actions (the
//! HUD and its dialogs: `run_in_game_action`, lane P3-3).

#[cfg(not(test))]
use super::super::actions::InGameAction;
#[cfg(not(test))]
pub(super) use super::super::hud_model::live::{live_minimap, read_hud_snapshot};
#[cfg(not(test))]
use super::super::mailbox::mailbox;
#[cfg(not(test))]
use super::super::{chat_input, diplomacy, hud};

#[cfg(not(test))]
pub(crate) fn dispatch_hud_action(action: hud::Action, sim_world: &mut ee_sim::World) {
    match action {
        hud::Action::MainGameEvent(event) => {
            use crate::hud::main_game::MainGameEvent;
            use crate::menu::menus_ffi::Form;
            // Targeting still needs the world input form for mouse modes and placement previews.
            let mut host = match event {
                MainGameEvent::CancelMode | MainGameEvent::Flare => {
                    Form(crate::ui_runtime::ui_objects::main_game_form())
                }
                _ => Form::model(),
            };
            crate::hud::main_game_ffi::dispatch(&mut host, event, sim_world);
        }
        hud::Action::OptionsEvent(event) => {
            let mut host = crate::menu::menus_ffi::Form::model();
            crate::menu::main_game_options::dispatch(&mut host, event, sim_world);
        }
        hud::Action::Command { control, right_button, shift } => {
            super::super::hud_model::dispatch_command(control, right_button, shift, sim_world);
        }
        hud::Action::SelectIdle { unit, shift } => {
            let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
            crate::input::hot_keys_ffi::select_idle(manager.owner, unit, shift, &manager.owner.camera, sim_world);
        }
        hud::Action::SavedGroup { group, click } => {
            let Some(saved) = mailbox(|m| m.hud.saved_groups.get(group as usize).copied()) else { return };
            crate::menu::shells_saved::hud_saved_group_click(
                &mut crate::ui_host::game_cpp::Ffi,
                group,
                click,
                saved.occupied,
                super::super::hud_model::record_saved_group,
                sim_world,
            );
        }
        hud::Action::CancelPortrait { top } => {
            let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
            if let Some(id) = mailbox(|m| m.hud.portrait.unit_id) {
                crate::hud::portrait_ffi::cancel_hud(manager.owner, id, top, sim_world);
            }
        }
        hud::Action::Upgrade { control, right_button } => {
            let Some(mut improvement) = mailbox(|m| m.hud.improvement(control)) else { return };
            let last = improvement.last_message;
            let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
            crate::hud::upgrade::dispatch_hud(manager.owner, &mut improvement, right_button, sim_world);
            if improvement.last_message != last {
                mailbox(|m| m.hud.record_refusal(control, improvement.last_message));
            }
        }
        hud::Action::Minimap { event, size_fraction, border } => {
            use crate::hud::mini_map_calls::{hud_target, HudTarget};
            let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
            let map = manager.owner.minimap.latest();
            let Some(target) = hud_target(
                &mut crate::ui_host::game_cpp::Ffi,
                map.as_ref().map(|map| &map.pixel_to_map),
                &manager.owner.minimap.layout().bounds,
                event,
                size_fraction,
                border,
                sim_world,
            ) else {
                return;
            };
            match target {
                HudTarget::Queued(action) => crate::commands::runtime::post_minimap(action),
                HudTarget::Flare { x, y } => {
                    crate::ui_host::hud_controls::mm_send_flare(x, y);
                    manager.owner.mouse.set_pointer(crate::rts::mouse::PointerShape::Normal);
                    crate::hud::main_form_ffi::set_ui_state_of(
                        crate::ui_runtime::ui_objects::main_game_form(),
                        crate::input::mouse_modes::MouseMode::Normal,
                        sim_world,
                    );
                }
            }
        }
        hud::Action::UnitIconClick(click) => {
            // Game sends can re-enter the UI. Only collecting a mark mutates this input state.
            let (mut selection, count) = mailbox(|m| (m.hud.icon_selection.clone(), m.hud.icon_count));
            let before = selection.select_ids.len();
            selection.hud_click(&mut crate::hud::icon_bar::HudInput, count, click, sim_world);
            if selection.select_ids.len() != before {
                mailbox(|m| m.hud.icon_selection = selection);
            }
        }
        hud::Action::ModButton(at, did) => {
            use ee_mods::ui::screens::Did;
            let button = crate::mods::active().screens.line_buttons.get(at);
            if let Some(button) = button.filter(|b| did == Did::Press && !b.sound.is_empty()) {
                super::super::theme::play_ui_sound(&button.sound);
            }
            crate::mods::presentation::did_to_button(sim_world, at, &did);
        }
        hud::Action::FinishIconSelection => {
            let mut selection = mailbox(|m| {
                let selection = &mut m.hud.icon_selection;
                let show_cargo = selection.show_cargo;
                std::mem::replace(selection, crate::hud::icon_bar::IconSelection { show_cargo, ..Default::default() })
            });
            selection.finish(&mut crate::hud::icon_bar::HudInput);
        }
    }
}

/// Execute one in-game action under the frame and world locks.
#[cfg(not(test))]
pub(super) fn run_in_game_action(action: InGameAction, sim_world: &mut ee_sim::World) {
    match action {
        InGameAction::PauseMenuEvent(event) => {
            let mut host = crate::menu::menus_ffi::Form::model();
            crate::menu::main_game_options::dispatch(&mut host, event, sim_world);
        }
        InGameAction::ChatLog(event) => {
            let mut host = crate::menu::menus_ffi::Form::model();
            crate::menu::chat::log_event(&mut host, event, sim_world);
        }
        InGameAction::Hud(act) => dispatch_hud_action(act, sim_world),
        InGameAction::Diplomacy(act) => match act {
            // the box set on the screen's model, which fires the event its open hung on the check or uncheck
            diplomacy::Action::ToggleCheckbox { control, checked } => {
                crate::menu::diplomacy_ffi::set_checked(control, checked);
            }
            // the clicked button is the event's entity (its index, the model's)
            diplomacy::Action::TributeClick { control, event } => {
                diplomacy::with_model(|m| m.set_entity(control.number()));
                let mut host = crate::menu::menus_ffi::Form::model();
                crate::menu::diplomacy::dispatch(&mut host, event, sim_world);
            }
            diplomacy::Action::Event(event) => {
                let mut host = crate::menu::menus_ffi::Form::model();
                crate::menu::diplomacy::dispatch(&mut host, event, sim_world);
            }
            // port: the changed computers sent (their AI and difficulty), then OK's event
            diplomacy::Action::Ok { computers } => {
                use crate::hud::hud_sends;
                for (player, c) in computers {
                    let Some(difficulty) = c.difficulty else { continue };
                    hud_sends::send(&hud_sends::computer_ai(player, c.engine, difficulty));
                }
                let mut host = crate::menu::menus_ffi::Form::model();
                crate::menu::diplomacy::dispatch(&mut host, crate::menu::diplomacy::DiplomacyEvent::Accept, sim_world);
            }
        },
        InGameAction::DebugSound(message) => crate::menu::debug_sound_ffi::run(message, sim_world),
        InGameAction::ModForm(action) => super::mod_form::act(action, sim_world),
        InGameAction::ChatInput(act) => match act {
            chat_input::Action::SetEditText(text) => {
                crate::iced_ui::nav_set_edit_text(chat_input::Control::Edit.number(), text.as_bytes());
            }
            // the radio checked on the screen's model, which fires the event its open hung on the radio's check
            // (the recipients' chat type), as the toolkit's radio did
            chat_input::Action::SelectRecipient(recipient) => {
                if let Some(screen) = crate::iced_ui::nav_top() {
                    crate::menu::menus_ffi::pick_on_model(screen, |m| m.check_radio(recipient.control()));
                }
            }
            chat_input::Action::Event(event) => {
                let mut host = crate::menu::menus_ffi::Form::model();
                crate::menu::chat::input_event(&mut host, event, sim_world);
            }
        },
    }
}
