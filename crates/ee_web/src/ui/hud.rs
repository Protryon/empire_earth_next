//! Present the shared Iced HUD on a transparent canvas. Keep viewport
//! drags outside the live form's hit rectangles.
use super::{theme, BrowserUi, Canvas, ScreenId};
use crate::page::Client;
use ee_game::iced_ui::{chat_input, hud, hud::remote};
use ee_iced::{Layer, Rgba};
use iced_core::{Point, Rectangle, Size};
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

#[wasm_bindgen]
impl BrowserUi {
    pub fn chat_input(&mut self, client: &Client, online: bool) {
        if let Some(forms) = &mut self.forms {
            forms.audience = online.then(|| chat_input::Audience::duel(&client.game.frame));
            forms.chat.set_snapshot(chat_input::Snapshot::localized(
                |id| self.strings.get(&id).cloned().unwrap_or_default(),
                forms.chat.recipient(),
            ));
            self.show(ScreenId::ChatInput);
        }
    }

    pub fn local_line(&self, client: &mut Client, text: &str) -> Vec<String> {
        chat_input::ChatInputDialog::local_line(&mut client.game, text, |id| {
            self.strings.get(&id).map(|s| s.as_bytes().to_vec()).unwrap_or_default()
        })
    }

    pub fn history(&mut self, hud: &HudCanvas) {
        if let Some(forms) = &mut self.forms {
            forms.history.set_texts(hud.hud.previous_messages(|id| self.strings.get(&id).cloned().unwrap_or_default()));
            self.show(ScreenId::ChatLog);
        }
    }

    pub fn match_dialog(&self) -> bool {
        self.forms.as_ref().and_then(|f| f.match_forms.as_ref()?.active).is_some()
    }

    pub fn close_match_dialog(&mut self) {
        if let Some(view) = self.forms.as_mut().and_then(|f| f.match_forms.as_mut()) {
            view.reset();
        }
    }

    /// Pictures arrive as compressed and verified assets, just like the menu skins.
    pub fn game_hud(
        &mut self,
        target: CanvasRenderingContext2d,
        backs: &str,
        controls: &str,
        buttons: &str,
    ) -> Result<HudCanvas, JsValue> {
        let (hud, view) = theme::with_pictures(std::mem::take(&mut self.pictures), || -> Result<_, String> {
            Ok((
                remote::Session::new(
                    hud::Assets::from_bytes(&self.db, backs.as_bytes(), controls.as_bytes(), buttons.as_bytes())?,
                    |id| self.strings.get(&id).cloned().unwrap_or_default(),
                ),
                hud::dialogs::View::new(&self.db)?,
            ))
        })?;
        self.forms.as_mut().ok_or("Missing menu skins")?.match_forms = Some(view);
        Ok(HudCanvas {
            hud,
            canvas: Canvas::new(target),
            scale: 1.,
            height: 1,
            gap: 0.,
            hit: Vec::new(),
            requested: HashSet::new(),
        })
    }
}

#[wasm_bindgen]
pub struct HudCanvas {
    canvas: Canvas,
    hud: remote::Session,
    scale: f32,
    height: u32,
    gap: f32,
    hit: Vec<Rectangle>,
    requested: HashSet<String>,
}

#[wasm_bindgen]
impl HudCanvas {
    pub fn reset(&mut self) {
        self.canvas.session = Default::default();
        self.canvas.position = Point::new(-1., -1.);
        self.canvas.dirty = true;
        self.hud.reset();
        self.hit.clear();
    }
    pub fn resize(&mut self, w: u32, h: u32, x: f32, y: f32, scale: u32) -> Result<(), JsValue> {
        // Preserve the desktop form's aspect at phone sizes. Vary only
        // the gap between the two panels, using the same inverse for input.
        let form = if x.min(y) < 600. { y.clamp(0.65 * x, 1.12 * x).min(1.25 * y) } else { y };
        self.height = h;
        self.gap = y - form;
        let pixels = (form * h as f32 / y).round().max(1.) as u32;
        self.scale = (scale.max(100) as f32 / 100.).min(x / 1000.).min(form / 700.);
        let size = Size::new(x / self.scale, form / self.scale);
        self.hud.screen.set_render_scale(pixels as f32 / size.height);
        self.canvas.resize(w, pixels, size)?;
        self.hit = self.hud.screen.hit_rects(size);
        Ok(())
    }
    pub fn icon(&mut self, name: String, width: u32, height: u32, pixels: Vec<u8>) -> Result<(), JsValue> {
        if u64::from(width) * u64::from(height) * 4 != pixels.len() as u64 || !self.requested.contains(&name) {
            return Err("Invalid HUD icon".into());
        }
        self.hud.screen.assets().supply_button_texture(name, Rgba { width, height, pixels, scale: 1 });
        self.canvas.dirty = true;
        Ok(())
    }
    pub fn message(&mut self, name: String, text: String, mine: bool, now: f64) {
        self.hud.receive(name, text, mine, now as u64);
        self.canvas.dirty = true;
    }
    pub fn hit(&self, x: f32, y: f32) -> bool {
        hud::is_point_in_rects(self.position(x, y), &self.hit)
    }
    pub fn pointer(&mut self, x: f32, y: f32, button: i8, down: bool, flags: u8) {
        let point = self.position(x, y);
        if button >= 0 {
            self.canvas.modifiers(flags);
        }
        self.canvas.mouse(point, button, down);
    }
    pub fn modifiers(&mut self, flags: u8) {
        self.canvas.modifiers(flags);
    }

    pub fn close_panel(&mut self) -> bool {
        self.hud.close_panel()
    }

    pub fn query(&mut self, ui: &mut BrowserUi, client: &Client, paused: bool, now: f64) -> String {
        let Some(forms) = ui.forms.as_mut() else { return String::new() };
        if ui.screen == ScreenId::ChatInput && forms.audience.is_some() {
            forms.audience = Some(chat_input::Audience::duel(&client.game.frame));
        }
        let Some(dialogs) = forms.match_forms.as_mut() else { return String::new() };
        self.hud
            .query(&client.game, dialogs, self.canvas.size, paused, now as u64)
            .map(|interface| serde_json::to_string(&remote::Envelope { interface }).unwrap())
            .unwrap_or_default()
    }

    pub fn key(&mut self, client: &mut Client, code: &str, flags: u8, released: bool, online: bool) -> String {
        let mut events = Vec::new();
        let mods = ee_play::game::Modifiers { shift: flags & 1 != 0, ctrl: flags & 2 != 0 };
        if self.hud.key(&mut client.game, code, mods, flags & 4 != 0, released, online, &mut events) {
            serde_json::to_string(&events).unwrap()
        } else {
            String::new()
        }
    }

    pub fn sync(&mut self, ui: &mut BrowserUi, client: &mut Client, reply: &str) -> Result<String, JsValue> {
        let shown = serde_json::from_str::<remote::Envelope<remote::Presentation>>(reply)
            .map_err(|e| format!("Invalid HUD response: {e}"))?;
        let dialogs = ui.forms.as_mut().and_then(|f| f.match_forms.as_mut()).ok_or("Missing game dialogs")?;
        let changed = shown.interface.dialog.is_some();
        let presented = self.hud.present(&mut client.game, dialogs, shown.interface);
        if changed {
            let screen = dialogs.active;
            let alert = dialogs.alert.take();
            let question = dialogs.question.take();
            if let Some(id) = screen.filter(|&id| ui.screen != id) {
                ui.show(id);
            }
            if let Some(message) = alert {
                ui.prompt(message, false, false);
            }
            if let Some(message) = question {
                ui.dialog(message, super::dialogs::Response::MatchQuestion);
            }
            ui.canvas.dirty = true;
        }
        if !presented {
            return Ok(String::new());
        }
        let size = self.canvas.size;
        let report = self.hud.describe(&client.game, size, self.scale, self.gap, &mut self.requested);
        self.hit = self.hud.screen.hit_rects(size);
        self.canvas.dirty = true;
        Ok(report)
    }

    pub fn frame(&mut self, client: &mut Client, now: f64) -> Result<String, JsValue> {
        let size = self.canvas.size;
        self.hud.frame(now as u64);
        let before = self.hud.screen.revision();
        self.hud.screen.set_pointer(self.canvas.position, true, size, now as u64);
        if !self.canvas.needs_draw() && before == self.hud.screen.revision() {
            return Ok(String::new());
        }
        let layer = Layer { key: ScreenId::Hud, initial_focus: None, element: self.hud.screen.view(size) };
        let messages = self.canvas.draw_to(vec![layer], Some(self.height))?;
        if messages.is_empty() {
            return Ok(String::new());
        }
        let mut events = Vec::new();
        for message in messages {
            self.hud.update(&mut client.game, message, &mut events);
        }
        Ok(serde_json::to_string(&events).unwrap())
    }
}

impl HudCanvas {
    fn position(&self, x: f32, y: f32) -> Point {
        let h = self.canvas.size.height * self.scale;
        let py = if y >= 0.5 * h + self.gap {
            y - self.gap
        } else if y <= 0.3 * h {
            y
        } else {
            -1.
        };
        Point::new(x / self.scale, py / self.scale)
    }
}
