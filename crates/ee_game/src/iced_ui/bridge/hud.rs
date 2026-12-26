//! Live model adapter for the in-game HUD (`form 11`), and the executor of the in-game screens' actions (the
//! HUD and its dialogs: `run_in_game_action`, lane P3-3).

#[cfg(not(test))]
use super::super::actions::InGameAction;
#[cfg(not(test))]
use super::super::mailbox::mailbox;
#[cfg(not(test))]
use super::super::{chat_input, diplomacy, hud};
#[cfg(not(test))]
use hud::Control;

#[cfg(not(test))]
struct LiveHudHost<'a> {
    db: &'a hud::Form11Db,
    model: super::super::hud_model::HudModel,
    size: (f32, f32),
    /// What the mods made of the panels.
    mods: Option<std::sync::Arc<ee_mods::ui::hud::HudNow>>,
}

#[cfg(not(test))]
impl LiveHudHost<'_> {
    /// How a mod's button is, if the control is one.
    fn button(&self, control: Control) -> Option<ee_mods::ui::hud::ButtonNow> {
        let Control::Mod(button) = control else { return None };
        self.mods.as_ref()?.buttons.get(button).copied()
    }
}

#[cfg(not(test))]
impl hud::HudHost<ee_sim::World> for LiveHudHost<'_> {
    fn form_size(&mut self) -> (f32, f32) {
        self.size
    }

    fn background_state(&mut self, bg: &hud::BgDef) -> Option<(bool, [f32; 4])> {
        Some((self.model.background_visible(bg), hud::layout_pixels(bg.rect_frac, self.form_size())))
    }

    fn string(&mut self, id: u32) -> String {
        crate::hud::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: Control) -> String {
        if let Some(line) = self.model.label(control) {
            return line.to_owned();
        }
        self.db.initial_label(control, |id| self.string(id))
    }

    fn is_visible(&mut self, ctl: &hud::ControlDef) -> bool {
        match self.button(ctl.control) {
            Some(button) => self.model.button_visible(ctl, button.shown),
            None => self.model.visible(ctl),
        }
    }

    fn control_rect(&mut self, ctl: &hud::ControlDef) -> Option<[f32; 4]> {
        let mut rect = ctl.layout_pixels(self.form_size());
        if super::super::hud_model::chat::slot(ctl.control).is_some() {
            let offset = self.model.chat.offset as f32;
            rect[1] += offset;
            rect[3] += offset;
        }
        Some(rect)
    }

    fn player_color(&self, control: Control) -> Option<[f32; 3]> {
        self.model.player_colors.get(&control).copied()
    }

    fn status_bar(&mut self, control: Control) -> Option<(i32, i32)> {
        self.status_bar_detail(control).map(|d| (d.cur, d.max))
    }

    fn status_bar_detail(&mut self, control: Control) -> Option<hud::StatusBarDetail> {
        // Fill sets the range and current value before showing any bar, including garrisons.
        self.model.bar(control)
    }

    fn blink_start(&self, control: Control) -> Option<u64> {
        let of_mod = self.button(control).filter(|button| button.blinking).map(|_| 0);
        of_mod.or_else(|| self.model.blinking.get(&control).copied())
    }

    fn command_sprite(&self, control: Control) -> Option<Control> {
        self.model.command_sprite(control)
    }

    fn command_face(&mut self, control: Control) -> hud::CommandFace {
        self.model.command(control).unwrap_or_default()
    }

    fn attr_icon_indices(&mut self, control: Control) -> (Option<usize>, Option<usize>) {
        self.model.attr_icons(control)
    }

    fn upgrade_available(&mut self, control: Control, sim_world: &mut ee_sim::World) -> bool {
        self.model.improvement(control).is_some_and(|i| crate::hud::upgrade::hud_available(i, sim_world))
    }

    fn unit_icon_bar(&mut self) -> hud::UnitIconBarSnapshot {
        let mut bar = std::mem::take(&mut self.model.icon_bar);
        for &index in &self.model.icon_selection.select_icons {
            if let Some(slot) = bar.slots.get_mut(index as usize) {
                slot.marked = true;
            }
        }
        bar
    }

    fn portrait(&mut self, width: f32) -> hud::PortraitFace {
        let mut portrait = self.model.portrait.face;
        if let Some(progress) = &mut portrait.progress.improvement {
            *progress = (*progress + 1.0 / width.max(1.0)).clamp(0.0, 1.0);
        }
        portrait
    }

    fn portrait_help(&mut self) -> [String; 2] {
        self.model.portrait.help.clone()
    }

    fn dialog(&mut self) -> hud::DialogFrame {
        std::mem::take(&mut self.model.dialog.frame)
    }

    fn chat_line(&mut self, control: Control) -> Option<hud::ChatLine> {
        let slot = super::super::hud_model::chat::slot(control)?;
        let line = &self.model.chat.lines[slot];
        (line.expires > ee_base::plat_core::time::milliseconds64()).then(|| line.clone())
    }

    fn improvement_help(&mut self, ctl: &hud::ControlDef, sim_world: &mut ee_sim::World) -> Option<String> {
        let improvement = self.model.improvement(ctl.control);
        let command = self.model.command_input(ctl.control);
        if improvement.is_none() && command.is_none() {
            return None;
        }
        let [left, top, right, bottom] = ctl.layout_pixels(self.size);
        let point = crate::ui_runtime::ui_objects::mouse()?.position();
        if point.x < left || point.x > right || point.y < top || point.y > bottom {
            return None;
        }
        if let Some((target, _)) = command {
            return Some(crate::hud::status_button::hud_command_help(target, sim_world));
        }
        crate::hud::upgrade::hud_help(improvement?, sim_world)
    }

    fn control_help_id(&mut self, control: Control) -> u32 {
        self.model.help_ids.get(&control).copied().unwrap_or_default()
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        live_minimap(self.size, rect_w, rect_h)
    }

    fn covering_rects(&mut self) -> Vec<[f32; 4]> {
        std::mem::take(&mut self.model.covering_rects)
    }
}

#[cfg(not(test))]
pub(super) fn live_minimap((fw, fh): (f32, f32), rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
    let (w, h) = (fw.round().max(1.0) as u32, fh.round().max(1.0) as u32);
    let point = crate::ui_runtime::ui_objects::manager().and_then(|manager| {
        let map = manager.owner.minimap.latest()?;
        crate::hud::mini_map::signal_point(&map.map_to_pixel, map.flare, manager.session.camera.free())
    });
    let flare = super::super::minimap_flare::current(point, w, h, rect_w, rect_h);
    // The renderer composites the pixels and the camera's outline.
    hud::MinimapSnapshot { flare, ..Default::default() }
}

#[cfg(not(test))]
pub(crate) fn read_hud_snapshot(sim_world: &mut ee_sim::World) -> hud::Snapshot {
    // Take a consistent copy of the model in one lock. Localized strings and the minimap
    // resolve outside the lock, and the immutable layout is shared across frames.
    let db = super::super::hud_model::layout();
    let model = mailbox(|m| m.hud.draw_snapshot());
    let size = super::super::hud_model::form_size();
    let mods = crate::mods::presentation::hud();
    let mut host = LiveHudHost { db: &db, model, size, mods: mods.clone() };
    let mut snapshot = hud::Snapshot::read_with_db(&mut host, &db, sim_world);
    if let Some(now) = mods {
        snapshot.hide_resources(&now, &db, size);
    }
    snapshot
}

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
