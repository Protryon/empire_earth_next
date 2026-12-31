//! Browser host for ee_game's Iced screens. Only media delivery, input, and
//! carrying a request to browser storage or the simulation cross into JS.
mod canvas;
mod dialogs;
mod hud;
mod language;
mod lobby;
mod settings;

use canvas::Canvas;
use ee_game::iced_ui::{
    chat_input, chat_log, file_picker, main_menu, modal_dialog, pause_menu, post_game, random_map, save_game,
    single_player, theme, ui_db::UiDb, ScreenId,
};
use ee_game::lobby::setup::{Choice, Command};
use ee_game::menu::command::MenuCommand;
use ee_iced::{Layer, Rgba};
use iced_core::{mouse, Event, Point, Size};
use random_map::selection::{Defaults, DesktopSetup};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};
use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

#[derive(Deserialize)]
struct Catalog {
    #[serde(flatten)]
    language: language::Assets,
    tables: HashMap<String, String>,
}

#[derive(Clone, Debug)]
enum Message {
    Internet(ee_game::iced_ui::lobby_internet::Message),
    LobbyDialog(ee_game::iced_ui::lobby_dialogs::Message),
    Staging(ee_game::iced_ui::lobby_staging::Message),
    Settings(ee_game::iced_ui::settings::Message),
    Summary(post_game::Message),
    Diplomacy(ee_game::iced_ui::diplomacy::Message),
    Choice(ee_game::iced_ui::civ_choice::Message),
    Builder(ee_game::iced_ui::civ_builder::Message),
    Chat(chat_input::Message),
    History(chat_log::Message),
    Main(main_menu::Message),
    Single(single_player::Message),
    Setup(random_map::Message),
    Pause(pause_menu::Message),
    Load(file_picker::Message),
    Save(save_game::Message),
    Dialog(modal_dialog::Message),
}

struct Forms {
    lobby_button: ee_iced::ButtonSkin,
    chat: chat_input::ChatInputDialog,
    audience: Option<chat_input::Audience>,
    match_forms: Option<ee_game::iced_ui::hud::dialogs::View>,
    history: chat_log::ChatLogDialog,
    summary: Option<post_game::PostGameScreen>,
    result: String,
    main: main_menu::MainMenu,
    single: single_player::SinglePlayer,
    setup: random_map::RandomMap,
    settings: ee_game::iced_ui::settings::SettingsScreen,
    pause: pause_menu::PauseMenu,
    picker: file_picker::FilePicker,
    picker_assets: file_picker::Assets,
    save: save_game::SaveGameDialog,
    dialog: modal_dialog::ModalDialogScreen,
}

#[wasm_bindgen]
pub struct BrowserUi {
    canvas: Canvas,
    screen: ScreenId,
    settings_return: ScreenId,
    name: String,
    setup: Defaults,
    game_version: String,
    db: UiDb,
    pictures: HashMap<String, Rgba>,
    forms: Option<Forms>,
    lobby: Option<lobby::Lobby>,
    last_hover: Option<u64>,
    hover_since: f64,
    tip: bool,
    scale: f32,
    css_scale: f32,
    popup: Option<dialogs::Response>,
    pending: Vec<Value>,
}

#[wasm_bindgen]
impl BrowserUi {
    #[wasm_bindgen(constructor)]
    pub fn new(
        target: CanvasRenderingContext2d,
        display: &crate::gpu::Display,
        catalog: &str,
        defaults: &str,
        name: String,
    ) -> Result<BrowserUi, JsValue> {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
        theme::load_runtime_fonts_for_locale(None)?;
        let Catalog { language, tables } = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
        language.install()?;
        let db = UiDb::load(move |name| tables.get(name).map(|s| s.as_bytes().to_vec()))?;
        let DesktopSetup { defaults: setup, game_version } =
            serde_json::from_str(defaults).map_err(|e| e.to_string())?;
        if !setup.validate() {
            return Err("Invalid Random Map data".into());
        }
        let name = if name.trim().is_empty() { setup.snapshot.slots[0].name.clone() } else { name };
        Ok(Self {
            canvas: Canvas::new(target, display.iced()),
            screen: ScreenId::MainMenu,
            settings_return: ScreenId::MainMenu,
            name,
            setup,
            game_version,
            db,
            pictures: HashMap::new(),
            forms: None,
            lobby: None,
            last_hover: None,
            hover_since: 0.0,
            tip: false,
            scale: 1.0,
            css_scale: 1.0,
            popup: None,
            pending: Vec::new(),
        })
    }

    pub fn picture(
        &mut self,
        name: String,
        width: u32,
        height: u32,
        scale: u32,
        pixels: Vec<u8>,
    ) -> Result<(), JsValue> {
        if !matches!(scale, 1 | 4) || u64::from(width) * u64::from(height) * 4 != pixels.len() as u64 {
            return Err("Invalid menu image".into());
        }
        self.pictures.insert(name, Rgba { width, height, scale, pixels });
        Ok(())
    }

    pub fn ready(&mut self) -> Result<(), JsValue> {
        use language::text;
        let forms = theme::with_pictures(std::mem::take(&mut self.pictures), || -> Result<Forms, String> {
            let picker_assets = file_picker::Assets::load(&self.db)?;
            let kind = file_picker::FilePickerKind::LoadGame;
            Ok(Forms {
                lobby_button: theme::load_gold_button_skin()?,
                summary: None,
                result: String::new(),
                audience: None,
                match_forms: None,
                chat: chat_input::ChatInputDialog::new(chat_input::Assets::load(&self.db)?, Default::default()),
                history: chat_log::ChatLogDialog::new(chat_log::Assets::load(&self.db)?, Default::default()),
                pause: pause_menu::PauseMenu::new(
                    pause_menu::Assets::load(&self.db)?,
                    pause_menu::Texts::skirmish(text, false),
                ),
                dialog: modal_dialog::ModalDialogScreen::new(modal_dialog::Assets::load(&self.db)?, Default::default()),
                picker: file_picker::FilePicker::new(
                    kind,
                    picker_assets.clone(),
                    file_picker::Snapshot::localized(kind, text),
                ),
                picker_assets,
                save: save_game::SaveGameDialog::new(
                    save_game::Assets::load()?,
                    save_game::Snapshot::localized(false, text),
                ),
                settings: ee_game::iced_ui::settings::SettingsScreen::new(
                    ee_game::iced_ui::settings::Assets::load(&self.db)?,
                    settings::texts(Default::default()),
                ),
                main: main_menu::MainMenu::new(
                    main_menu::Assets::load()?,
                    main_menu::Texts::from_strings(text, self.game_version.clone()),
                ),
                single: single_player::SinglePlayer::new(
                    single_player::Assets::load()?,
                    single_player::Texts::from_strings(text, self.name.clone()),
                ),
                setup: random_map::RandomMap::new(random_map::Assets::load(&self.db)?, self.setup.snapshot.clone()),
            })
        })?;
        self.forms = Some(forms);
        self.canvas.dirty = true;
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32, x: f32, y: f32, scale: u32) -> Result<(), JsValue> {
        // Forms have bitmap borders, fixed-size checkboxes and a minimum row height.
        // Lay out the complete form before fitting it onto a small browser viewport.
        self.css_scale = (scale.max(100) as f32 / 100.).min(x / 900.0).min(y / 640.0);
        let logical = Size::new(x / self.css_scale, y / self.css_scale);
        if let Some(forms) = &mut self.forms {
            self.scale = height as f32 / logical.height;
            if let Some(lobby) = &mut self.lobby {
                lobby.scale(self.scale);
            }
            forms.chat.set_render_scale(self.scale);
            forms.history.set_render_scale(self.scale);
            if let Some(view) = &mut forms.match_forms {
                view.scale(self.scale);
            }
            forms.setup.set_render_scale(self.scale);
            forms.settings.set_render_scale(self.scale);
            forms.pause.set_render_scale(self.scale);
            if let Some(screen) = &mut forms.summary {
                screen.set_render_scale(self.scale);
            }
            forms.picker.set_render_scale(self.scale);
            forms.dialog.set_render_scale(self.scale);
        }
        self.canvas.resize(width, height, logical)
    }

    pub fn pointer(&mut self, x: f32, y: f32, button: i8, down: bool, shift: bool) {
        self.canvas.shift = shift;
        self.canvas.mouse(Point::new(x / self.css_scale, y / self.css_scale), button, down);
    }

    pub fn wheel(&mut self, lines: f32) {
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: lines };
        self.canvas.session.push(Event::Mouse(mouse::Event::WheelScrolled { delta }));
    }

    pub fn key(&mut self, virtual_key: u32, text: &str, flags: u8, down: bool, repeat: bool) {
        if down && virtual_key == 27 {
            if let Some(event) = self.escape() {
                self.pending.push(event);
                self.canvas.dirty = true;
            }
            return;
        }
        if down && self.popup.is_some() && virtual_key == 13 {
            if let Some(event) = self.answer(true) {
                self.pending.push(event);
                self.canvas.dirty = true;
            }
            return;
        }
        if down && virtual_key == 9 && self.screen == ScreenId::ChatInput && self.popup.is_none() {
            if let Some(forms) = &mut self.forms {
                let next = forms.chat.recipient().cycled(flags & 1 != 0);
                forms.chat.update(chat_input::Message::SelectRecipient(next));
                self.canvas.dirty = true;
            }
            return;
        }
        self.canvas.key(virtual_key, text, flags, down, repeat);
    }

    pub fn single(&mut self) {
        self.show(ScreenId::SinglePlayer);
    }

    pub fn home(&mut self) {
        self.show(ScreenId::MainMenu);
    }

    pub fn summary(&mut self, client: &mut crate::page::Client, page: u32) -> Result<(), JsValue> {
        use ee_game::menu::post_game::Tab;
        let forms = self.forms.as_mut().ok_or("UI is not ready")?;
        let frame = &mut client.game.frame;
        let value = frame.summary.take().ok_or("Missing final match statistics")?;
        let mut texts: post_game::Texts = serde_json::from_value(value).map_err(|e| e.to_string())?;
        texts.initial_tab = Tab::saved(page, texts.is_scenario);
        if let Some(summary) = &mut forms.summary {
            summary.set_texts(texts);
        } else {
            let assets =
                theme::with_pictures(std::mem::take(&mut self.pictures), || post_game::Assets::load(&self.db))?;
            let mut summary = post_game::PostGameScreen::new(assets, texts);
            summary.set_render_scale(self.scale);
            forms.summary = Some(summary);
        }
        forms.result.clone_from(&frame.result);
        self.show(ScreenId::PostGame);
        Ok(())
    }

    pub fn frame(&mut self, now: f64) -> Result<String, JsValue> {
        let Some(forms) = self.forms.as_mut() else { return Ok(String::new()) };
        let help = match self.screen {
            ScreenId::CivBuilder => forms.match_forms.as_ref().and_then(|v| v.builder.help_key()),
            ScreenId::PostGame => forms.summary.as_ref().and_then(|screen| screen.help_key()),
            ScreenId::PauseMenu => forms.pause.help_key(),
            ScreenId::MainMenu => forms.main.help_key(),
            ScreenId::SinglePlayer => forms.single.help_key(),
            _ => None,
        };
        if self.last_hover != help {
            self.last_hover = help;
            self.hover_since = now;
            self.tip = false;
            self.canvas.dirty = true;
        }
        let elapsed = Duration::from_millis((now - self.hover_since) as u64);
        let delay = match self.screen {
            ScreenId::CivBuilder => ee_game::iced_ui::civ_builder::HELP_DELAY,
            ScreenId::PostGame => post_game::HELP_DELAY,
            ScreenId::PauseMenu => pause_menu::HELP_DELAY,
            ScreenId::MainMenu => main_menu::HELP_DELAY,
            _ => single_player::HELP_DELAY,
        };
        if delay.shown(help, elapsed).is_some() && !self.tip {
            self.tip = true;
            self.canvas.dirty = true;
        }
        if !self.canvas.needs_draw() {
            return Ok(String::new());
        }
        let size = self.canvas.size;
        let mut layers = Vec::new();
        if self.screen != ScreenId::Hud {
            let element = match self.screen {
                ScreenId::PostGame => {
                    let screen = forms.summary.as_mut().ok_or("Missing summary screen")?;
                    screen.set_pointer_rest(elapsed, self.canvas.position);
                    screen.view(size).map(Message::Summary)
                }
                ScreenId::Diplomacy => forms
                    .match_forms
                    .as_ref()
                    .ok_or("Missing game dialogs")?
                    .diplomacy
                    .view(size)
                    .map(Message::Diplomacy),
                ScreenId::CivBuilder => {
                    let builder = &mut forms.match_forms.as_mut().ok_or("Missing game dialogs")?.builder;
                    builder.set_pointer_rest(elapsed, self.canvas.position);
                    builder.view(size).map(Message::Builder)
                }
                ScreenId::CivChoice => {
                    forms.match_forms.as_ref().ok_or("Missing game dialogs")?.choice.view(size).map(Message::Choice)
                }
                ScreenId::ChatInput => forms.chat.view(size).map(Message::Chat),
                ScreenId::ChatLog => forms.history.view(size).map(Message::History),
                ScreenId::PauseMenu => {
                    forms.pause.set_pointer_rest(elapsed, self.canvas.position);
                    forms.pause.view(size).map(Message::Pause)
                }
                ScreenId::LoadSave | ScreenId::InGameLoad => forms.picker.view(size).map(Message::Load),
                ScreenId::SaveGame => forms.save.view(size).map(Message::Save),
                ScreenId::MainMenu => {
                    forms.main.set_pointer_rest(elapsed, self.canvas.position);
                    forms.main.view(size).map(Message::Main)
                }
                ScreenId::SinglePlayer => {
                    forms.single.set_pointer_rest(elapsed, self.canvas.position);
                    forms.single.view(size).map(Message::Single)
                }
                ScreenId::LobbyInternet => {
                    self.lobby.as_ref().ok_or("Missing lobby")?.internet.view(size).map(Message::Internet)
                }
                ScreenId::LobbyDialogs => self
                    .lobby
                    .as_ref()
                    .and_then(|lobby| lobby.dialogs.as_ref())
                    .ok_or("Missing lobby dialog")?
                    .view(size)
                    .map(Message::LobbyDialog),
                ScreenId::LobbyStaging => {
                    self.lobby.as_ref().ok_or("Missing room")?.room.view(size).map(Message::Staging)
                }
                ScreenId::Settings => forms.settings.view(size).map(Message::Settings),
                ScreenId::RandomMap => forms.setup.view(size).map(Message::Setup),
                _ => return Err("Unknown menu".into()),
            };
            let initial_focus = (self.screen == ScreenId::ChatInput).then_some(chat_input::INPUT_ID);
            layers.push(Layer { key: self.screen, initial_focus, element });
        }
        if self.popup.is_some() {
            layers.push(Layer {
                key: ScreenId::ModalDialog,
                initial_focus: None,
                element: forms.dialog.view(size).map(Message::Dialog),
            });
        }
        let messages = if layers.is_empty() {
            drop(layers);
            Vec::new()
        } else {
            self.canvas.draw(layers)?
        };
        let mut events = std::mem::take(&mut self.pending);
        for message in messages {
            self.canvas.dirty = true;
            if let Some(action) = self.update(message) {
                events.push(action);
            }
        }
        Ok(serde_json::to_string(&events).unwrap())
    }

    /// The game's own Iced fixture report. Bounds are in CSS pixels, matching pointer events on the canvas.
    pub fn widgets(&self) -> String {
        let widgets: Vec<_> = self
            .canvas
            .session
            .probed()
            .iter()
            .map(|p| {
                let r = p.bounds * self.css_scale;
                json!([p.key, p.label, r.x, r.y, r.width, r.height])
            })
            .collect();
        let screen = if self.popup.is_some() { ScreenId::ModalDialog } else { self.screen };
        let mut report =
            json!({"screen":screen.name(), "widgets":widgets,"focused":self.canvas.session.text_focused()});
        if let Some(forms) = &self.forms {
            match screen {
                ScreenId::PostGame => {
                    if let Some(summary) = &forms.summary {
                        report["message"] = json!(forms.result);
                        report["players"] = json!(summary.texts().players.len());
                        report["page"] = json!(summary.active_tab().page());
                        report["graph"] = json!(summary.graph_index());
                    }
                }
                ScreenId::CivChoice => {
                    report["selected"] = json!(forms.match_forms.as_ref().and_then(|v| v.choice.selected()))
                }
                ScreenId::ModalDialog => report["message"] = json!(forms.dialog.message()),
                ScreenId::InGameLoad | ScreenId::LoadSave => report["count"] = json!(forms.picker.files().len()),
                _ => {}
            }
        }
        report.to_string()
    }
}

impl BrowserUi {
    fn show(&mut self, screen: ScreenId) {
        self.screen = screen;
        self.popup = None;
        self.pending.clear();
        self.canvas.session.reset();
        self.canvas.dirty = true;
        self.last_hover = None;
        self.tip = false;
        if screen == ScreenId::RandomMap {
            self.refresh_setup();
        }
    }

    fn refresh_setup(&mut self) {
        if let Some(forms) = &mut self.forms {
            self.setup.snapshot.slots[0].name.clone_from(&self.name);
            forms.setup.set_snapshot(self.setup.snapshot.clone());
        }
    }

    fn new_game(&self) -> Value {
        let view = &self.setup.snapshot;
        if let Err(problem) = view.check_start() {
            return json!({"notice":language::text(problem.message())});
        }
        let selected = view.selection(self.setup.color());
        let opponent = view.slots.iter().find(|p| p.show_engine).and_then(|p| view.engine_options.get(p.engine));
        json!({
            "start":{
                "selection":selected,
                "title":view.option_text(Choice::MapType),
                "opponent":opponent,
                "difficulty":view.option_text(Choice::Difficulty),
                "speed":self.setup.speeds[selected.option(Choice::Speed) as usize],
            },
            "click":true,
        })
    }

    fn update(&mut self, message: Message) -> Option<Value> {
        let forms = self.forms.as_mut()?;
        let command = match message {
            Message::Internet(_) | Message::LobbyDialog(_) | Message::Staging(_) => return self.lobby_message(message),
            Message::Summary(msg) => {
                use ee_game::menu::post_game::PostGameEvent;
                return Some(match forms.summary.as_mut()?.update(msg)? {
                    PostGameEvent::Exit => json!({"open":"home","click":true}),
                    PostGameEvent::Page(tab) => json!({"summaryPage":tab.page(),"click":true}),
                    _ => json!({"click":true}),
                });
            }
            Message::Builder(msg) => {
                return forms.match_forms.as_mut()?.build(msg).then(|| json!({"click":true}));
            }
            Message::Diplomacy(msg) => {
                forms.match_forms.as_mut()?.negotiate(msg, self.canvas.shift);
                return Some(json!({"click":true}));
            }
            Message::Choice(msg) => {
                forms.match_forms.as_mut()?.choose(msg);
                return Some(json!({"click":true}));
            }
            Message::Chat(msg) => return self.chat_message(msg),
            Message::History(msg) => {
                forms.history.update(msg)?;
                return Some(json!({"open":"resume","click":true}));
            }
            Message::Pause(msg) => {
                let command = forms.pause.update(msg)?;
                return self.options(command);
            }
            Message::Load(_) | Message::Save(_) => return forms.file_action(message, self.screen),
            Message::Settings(msg) => return self.change_settings(msg),
            Message::Dialog(msg) => return self.modal(msg),
            Message::Main(msg) => forms.main.update(msg)?,
            Message::Single(msg) => match forms.single.update(msg)? {
                single_player::Action::Command(cmd) => cmd,
                single_player::Action::SetEditText { text, .. } => {
                    self.name.clone_from(&text);
                    return Some(json!({"name":text}));
                }
            },
            Message::Setup(msg) => {
                let command = forms.setup.update(msg)?;
                match command {
                    Command::Cancel => self.show(ScreenId::SinglePlayer),
                    Command::Start => return Some(self.new_game()),
                    Command::Select { .. } | Command::Set { .. } => {
                        self.setup.snapshot.clone_from(forms.setup.snapshot());
                        self.setup.snapshot.assign_computer_colors(self.setup.colors);
                        forms.setup.refresh_snapshot(self.setup.snapshot.clone());
                    }
                    Command::CycleColor { seat, back } => {
                        if seat.place() == 0 {
                            self.setup.cycle(back);
                            forms.setup.refresh_snapshot(self.setup.snapshot.clone());
                        }
                    }
                }
                return Some(json!({"click":command.plays_click_sound()}));
            }
        };
        match command {
            MenuCommand::Multiplayer => return Some(json!({"open":"multiplayer", "click":true})),
            MenuCommand::SinglePlayer => self.show(ScreenId::SinglePlayer),
            MenuCommand::LeaveSinglePlayer => self.show(ScreenId::MainMenu),
            MenuCommand::RandomMap => self.show(ScreenId::RandomMap),
            MenuCommand::LoadGame => return Some(json!({"open":"load", "click":true})),
            MenuCommand::Settings => return Some(json!({"open":"settings", "click":true})),
            MenuCommand::Quit => return Some(json!({"open":"exit", "click":true})),
            _ => return Some(json!({"notice":"This mode requires the desktop game.", "click":true})),
        }
        Some(json!({"click":true}))
    }
}
