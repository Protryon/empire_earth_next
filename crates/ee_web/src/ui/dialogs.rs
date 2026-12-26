//! Translate the desktop forms' actions to calls into the browser host.
use super::{BrowserUi, Forms, Message};
use ee_base::string_ids;
use ee_game::iced_ui::{
    file_picker::{self, FilePickerKind},
    modal_dialog::{self as modal, DialogButton, DialogMode},
    pause_menu, save_game, ScreenId,
};
use ee_game::menu::{
    main_game_options::OptionsEvent,
    save_load::{PickerEvent, SaveLoadEvent},
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy)]
pub(super) enum Response {
    Message,
    Confirm,
    MatchQuestion,
    Game(OptionsEvent),
}

#[wasm_bindgen]
impl BrowserUi {
    pub fn pause(&mut self, paused: bool, duel: bool) {
        let text = |id| self.strings.get(&id).cloned().unwrap_or_default();
        if let Some(forms) = &mut self.forms {
            forms.pause.set_texts(if duel {
                pause_menu::Texts::duel(text, paused)
            } else {
                pause_menu::Texts::skirmish(text, paused)
            });
        }
        self.show(ScreenId::PauseMenu);
    }

    pub fn prompt(&mut self, message: String, confirm: bool, over_game: bool) {
        if over_game {
            self.show(ScreenId::Hud);
        }
        self.dialog(message, if confirm { Response::Confirm } else { Response::Message });
    }

    pub fn files(&mut self, names: Vec<String>, mode: &str, name: String) {
        let text = |id| self.strings.get(&id).cloned().unwrap_or_default();
        let Some(forms) = &mut self.forms else { return };
        if mode == "save" {
            let mut snapshot = save_game::Snapshot::localized(false, text);
            snapshot.files = names;
            snapshot.file_name = name;
            forms.save.set_snapshot(snapshot);
            self.show(ScreenId::SaveGame);
        } else {
            let kind = if mode == "load" { FilePickerKind::LoadGame } else { FilePickerKind::InGameLoad };
            let mut snapshot = file_picker::Snapshot::localized(kind, text);
            snapshot.selected = (!names.is_empty()).then_some(0);
            snapshot.files = names;
            forms.picker = file_picker::FilePicker::new(kind, forms.picker_assets.clone(), snapshot);
            forms.picker.set_render_scale(self.scale);
            self.show(kind.screen());
        }
    }

    pub fn selected_file(&self) -> Option<usize> {
        self.forms.as_ref().and_then(|forms| forms.selected(self.screen))
    }
}

impl Forms {
    fn selected(&self, screen: ScreenId) -> Option<usize> {
        match screen {
            ScreenId::SaveGame => self.save.selected(),
            ScreenId::LoadSave | ScreenId::InGameLoad => self.picker.selected(),
            _ => None,
        }
    }

    pub(super) fn file_action(&mut self, message: Message, screen: ScreenId) -> Option<Value> {
        let event = match message {
            Message::Save(message) => self.save.update(message).into_iter().find_map(|action| match action {
                save_game::Action::Event(event) => Some(event),
                _ => None,
            })?,
            Message::Load(message) => self.picker.update(message).into_iter().find_map(|action| match action {
                file_picker::Action::Press(control) => self.picker.kind().button_event(control, true, false),
                _ => None,
            })?,
            _ => return None,
        };
        Some(match event {
            SaveLoadEvent::Save(_) => json!({"write":self.save.file_name(), "click":true}),
            SaveLoadEvent::CancelSave | SaveLoadEvent::CancelLoad | SaveLoadEvent::SavedGames(PickerEvent::Cancel) => {
                json!({"open":"back", "click":true})
            }
            SaveLoadEvent::Delete | SaveLoadEvent::SavedGames(PickerEvent::Delete) => {
                json!({"delete":self.selected(screen), "click":true})
            }
            SaveLoadEvent::Load(_) | SaveLoadEvent::SavedGames(PickerEvent::Load) => {
                json!({"load":self.selected(screen), "click":true})
            }
            _ => return None,
        })
    }
}

impl BrowserUi {
    pub(super) fn dialog(&mut self, message: String, response: Response) {
        let text = |id| self.strings.get(&id).cloned().unwrap_or_default();
        let yes_no = !matches!(response, Response::Message);
        let snapshot = modal::Snapshot {
            message,
            mode: if yes_no { DialogMode::Question } else { DialogMode::default() },
            ok_label: text(if yes_no { string_ids::IDS_YES } else { string_ids::IDS_MENU_OK }),
            no_label: text(string_ids::IDS_NO),
            cancel_label: text(string_ids::IDS_MENU_CANCEL),
            ..modal::Snapshot::default()
        };
        if let Some(forms) = &mut self.forms {
            forms.dialog.set_snapshot(snapshot);
        }
        self.popup = Some(response);
        self.canvas.session.reset_layer(ScreenId::ModalDialog);
        self.canvas.dirty = true;
    }

    pub(super) fn answer(&mut self, yes: bool) -> Option<Value> {
        let result = self.popup.take()?;
        self.canvas.session.reset_layer(ScreenId::ModalDialog);
        self.canvas.dirty = true;
        match result {
            Response::MatchQuestion => {
                self.forms.as_mut()?.match_forms.as_mut()?.answer(yes);
                Some(json!({"click":true}))
            }
            Response::Game(command) if yes => self.options(command),
            Response::Game(_) => Some(json!({"click":true})),
            _ => Some(json!({"answer":yes, "click":true})),
        }
    }

    pub(super) fn modal(&mut self, message: modal::Message) -> Option<Value> {
        let actions = self.forms.as_mut()?.dialog.update(message);
        actions.into_iter().find_map(|action| match action {
            modal::Action::TriggerButton(button) => self.answer(button == DialogButton::Ok),
            _ => None,
        })
    }

    pub(super) fn options(&mut self, command: OptionsEvent) -> Option<Value> {
        if let Some((id, yes)) = command.confirmation() {
            self.dialog(self.strings.get(&id).cloned().unwrap_or_default(), Response::Game(yes));
            return Some(json!({"click":true}));
        }
        let open = match command {
            OptionsEvent::ReturnToGame => "resume",
            OptionsEvent::Pause => "toggle",
            OptionsEvent::ResignYes => "resign",
            OptionsEvent::RestartYes => "restart",
            OptionsEvent::ExitYes => "home",
            OptionsEvent::LoadSavedGame => "restore",
            OptionsEvent::SaveGame => "save",
            OptionsEvent::Settings => "settings",
            OptionsEvent::PreviousMessages => "messages",
            _ => {
                self.dialog("This mode requires the desktop game.".to_owned(), Response::Message);
                return Some(json!({"click":true}));
            }
        };
        Some(json!({"open":open,"click":true}))
    }

    pub(super) fn escape(&mut self) -> Option<Value> {
        if self.popup.is_some() {
            return self.answer(false);
        }
        match self.screen {
            ScreenId::Settings => self.change_settings(ee_game::iced_ui::settings::Message::Cancel),
            ScreenId::LobbyInternet | ScreenId::LobbyDialogs | ScreenId::LobbyStaging => self.lobby_escape(),
            ScreenId::Diplomacy | ScreenId::CivChoice | ScreenId::CivBuilder => {
                self.forms.as_mut()?.match_forms.as_mut()?.cancel();
                Some(json!({"click":true}))
            }
            ScreenId::ChatInput | ScreenId::ChatLog => Some(json!({"open":"resume"})),
            ScreenId::PostGame => Some(json!({"open":"home"})),
            ScreenId::PauseMenu => self.options(OptionsEvent::ReturnToGame),
            ScreenId::LoadSave | ScreenId::InGameLoad | ScreenId::SaveGame => Some(json!({"open":"back"})),
            ScreenId::SinglePlayer => {
                self.show(ScreenId::MainMenu);
                None
            }
            ScreenId::RandomMap => {
                let setup = &mut self.forms.as_mut()?.setup;
                if let Some(choice) = setup.open_combo() {
                    setup.update(super::random_map::Message::ToggleCombo(choice));
                    self.canvas.dirty = true;
                } else {
                    self.show(ScreenId::SinglePlayer);
                }
                None
            }
            _ => None,
        }
    }
}
