//! Browser host for ee_game's Iced screens. Only media delivery, input, and
//! carrying a request to browser storage or the simulation cross into JS.
mod canvas;
mod setup;

use canvas::Canvas;
use ee_game::iced_ui::{main_menu, random_map, single_player, theme, ui_db::UiDb, ScreenId};
use ee_game::lobby::setup::Command;
use ee_game::menu::command::MenuCommand;
use ee_iced::{Layer, Rgba};
use iced_core::{mouse, Event, Point, Size};
use serde::Deserialize;
use serde_json::{json, Value};
use setup::Setup;
use std::{collections::HashMap, time::Duration};
use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

#[derive(Deserialize)]
struct Catalog {
    strings: HashMap<u32, String>,
    tables: HashMap<String, String>,
}

#[derive(Clone, Debug)]
enum Message {
    Main(main_menu::Message),
    Single(single_player::Message),
    Setup(random_map::Message),
}

struct Forms {
    main: main_menu::MainMenu,
    single: single_player::SinglePlayer,
    setup: random_map::RandomMap,
}

#[wasm_bindgen]
pub struct BrowserUi {
    canvas: Canvas,
    screen: ScreenId,
    strings: HashMap<u32, String>,
    name: String,
    setup: Setup,
    db: UiDb,
    pictures: HashMap<String, Rgba>,
    forms: Option<Forms>,
    last_hover: Option<u64>,
    hover_since: f64,
    tip: bool,
}

#[wasm_bindgen]
impl BrowserUi {
    #[wasm_bindgen(constructor)]
    pub fn new(
        target: CanvasRenderingContext2d,
        catalog: &str,
        games: &str,
        name: String,
    ) -> Result<BrowserUi, JsValue> {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
        theme::load_runtime_fonts_for_locale(None)?;
        let Catalog { strings, tables } = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
        let db = UiDb::load(move |name| tables.get(name).map(|s| s.as_bytes().to_vec()))?;
        let setup = Setup::new(games)?;
        Ok(Self {
            canvas: Canvas::new(target),
            screen: ScreenId::MainMenu,
            strings,
            name,
            setup,
            db,
            pictures: HashMap::new(),
            forms: None,
            last_hover: None,
            hover_since: 0.0,
            tip: false,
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
        let text = |id| self.strings.get(&id).cloned().unwrap_or_default();
        let forms = theme::with_pictures(std::mem::take(&mut self.pictures), || -> Result<Forms, String> {
            Ok(Forms {
                main: main_menu::MainMenu::new(
                    main_menu::Assets::load()?,
                    main_menu::Texts::from_strings(text, ee_game::menu::command::BUILD_VERSION.to_owned()),
                ),
                single: single_player::SinglePlayer::new(
                    single_player::Assets::load()?,
                    single_player::Texts::from_strings(text, self.name.clone()),
                ),
                setup: random_map::RandomMap::new(
                    random_map::Assets::load(&self.db)?,
                    self.setup.snapshot(&self.name, text),
                ),
            })
        })?;
        self.forms = Some(forms);
        self.canvas.dirty = true;
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32, x: f32, y: f32) -> Result<(), JsValue> {
        if let Some(forms) = &mut self.forms {
            forms.setup.set_render_scale(height as f32 / y);
        }
        self.canvas.resize(width, height, Size::new(x, y))
    }

    pub fn pointer(&mut self, x: f32, y: f32, button: i8, down: bool) {
        self.canvas.mouse(Point::new(x, y), button, down);
    }

    pub fn wheel(&mut self, lines: f32) {
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: lines };
        self.canvas.session.push(Event::Mouse(mouse::Event::WheelScrolled { delta }));
    }

    pub fn key(&mut self, virtual_key: u32, text: &str, flags: u8, down: bool, repeat: bool) {
        if down && virtual_key == 27 {
            match self.screen {
                ScreenId::SinglePlayer => self.show(ScreenId::MainMenu),
                ScreenId::RandomMap => {
                    let Some(forms) = &mut self.forms else { return };
                    if let Some(choice) = forms.setup.open_combo() {
                        forms.setup.update(random_map::Message::ToggleCombo(choice));
                        self.canvas.dirty = true;
                    } else {
                        self.show(ScreenId::SinglePlayer);
                    }
                }
                _ => {}
            }
            return;
        }
        self.canvas.key(virtual_key, text, flags, down, repeat);
    }

    pub fn home(&mut self) {
        self.show(ScreenId::MainMenu);
    }

    pub fn frame(&mut self, now: f64) -> Result<String, JsValue> {
        let Some(forms) = self.forms.as_mut() else { return Ok(String::new()) };
        let help = match self.screen {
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
        let element = match self.screen {
            ScreenId::MainMenu => {
                forms.main.set_pointer_rest(elapsed, self.canvas.position);
                forms.main.view(size).map(Message::Main)
            }
            ScreenId::SinglePlayer => {
                forms.single.set_pointer_rest(elapsed, self.canvas.position);
                forms.single.view(size).map(Message::Single)
            }
            ScreenId::RandomMap => forms.setup.view(size).map(Message::Setup),
            _ => return Err("Unknown menu".into()),
        };
        let layer = Layer { key: self.screen, initial_focus: None, element };
        let messages = self.canvas.draw(vec![layer])?;
        let mut events = Vec::new();
        for message in messages {
            self.canvas.dirty = true;
            if let Some(action) = self.update(message) {
                events.push(action);
            }
        }
        Ok(serde_json::to_string(&events).unwrap())
    }

    /// The game's own Iced fixture report. Bounds are in game pixels.
    pub fn widgets(&self) -> String {
        let widgets: Vec<_> = self
            .canvas
            .session
            .probed()
            .iter()
            .map(|p| {
                let r = p.bounds;
                json!([p.key, p.label, r.x, r.y, r.width, r.height])
            })
            .collect();
        json!({"screen":self.screen.name(),"widgets":widgets,"focused":self.canvas.session.text_focused()}).to_string()
    }
}

impl BrowserUi {
    fn show(&mut self, screen: ScreenId) {
        self.screen = screen;
        self.canvas.session.reset();
        self.canvas.dirty = true;
        self.last_hover = None;
        self.tip = false;
        if screen == ScreenId::RandomMap {
            self.refresh_setup();
        }
    }

    fn refresh_setup(&mut self) {
        let text = |id| self.strings.get(&id).cloned().unwrap_or_default();
        if let Some(forms) = &mut self.forms {
            forms.setup.set_snapshot(self.setup.snapshot(&self.name, text));
        }
    }

    fn update(&mut self, message: Message) -> Option<Value> {
        let forms = self.forms.as_mut()?;
        let command = match message {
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
                    Command::Start => {
                        return Some(match self.setup.start() {
                            Some((key, speed)) => json!({"start":key, "speed":speed, "click":true}),
                            None => json!({"notice":"This opening is not in the installed data."}),
                        })
                    }
                    Command::Select { choice, line } if self.setup.select(choice, line as usize) => {}
                    _ => {
                        self.refresh_setup();
                        return Some(json!({"notice":"This setting is fixed for the installed openings."}));
                    }
                }
                return Some(json!({"click":command.plays_click_sound()}));
            }
        };
        match command {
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
