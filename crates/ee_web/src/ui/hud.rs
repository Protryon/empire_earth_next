//! Browser implementation of the Iced HUD host. The rendered layer is transparent
//! outside the live form's hit rectangles, preserving viewport drags across panels.
mod live;
mod panel;
use super::{theme, BrowserUi, Canvas, ScreenId};
use crate::{
    game::{Game, Modifiers},
    page::Client,
};
use ee_game::iced_ui::hud::{
    self, Action, Behavior, BoxControl, ChatLine, Control, HudScreen, IdleUnit, MainGameEvent, Snapshot,
};
use ee_iced::{hud_widgets::MinimapButton, Layer, Rgba};
use iced_core::{Point, Rectangle, Size};
use serde_json::{json, Value};
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

#[wasm_bindgen]
impl BrowserUi {
    /// Pictures arrive as compressed and verified assets, just like the menu skins.
    pub fn game_hud(
        &mut self,
        target: CanvasRenderingContext2d,
        backs: &str,
        controls: &str,
        buttons: &str,
    ) -> Result<BrowserHud, JsValue> {
        let assets = theme::with_pictures(std::mem::take(&mut self.pictures), || {
            hud::Assets::from_bytes(&self.db, backs.as_bytes(), controls.as_bytes(), buttons.as_bytes())
        })?;
        Ok(BrowserHud {
            screen: HudScreen::new(assets, Snapshot::default()),
            canvas: Canvas::new(target),
            scale: 1.,
            height: 1,
            gap: 0.,
            hit: Vec::new(),
            units: Vec::new(),
            marked: Vec::new(),
            buttons: Default::default(),
            clock: true,
            menu: "",
            selection: Vec::new(),
            requested: HashSet::new(),
            chat: Vec::new(),
        })
    }
}

#[wasm_bindgen]
pub struct BrowserHud {
    canvas: Canvas,
    screen: HudScreen,
    scale: f32,
    height: u32,
    gap: f32,
    hit: Vec<Rectangle>,
    units: Vec<u32>,
    marked: Vec<u32>,
    buttons: panel::Buttons,
    clock: bool,
    menu: &'static str,
    selection: Vec<u32>,
    requested: HashSet<String>,
    chat: Vec<ChatLine>,
}

#[wasm_bindgen]
impl BrowserHud {
    pub fn reset(&mut self) {
        self.canvas.session = Default::default();
        self.canvas.position = Point::new(-1., -1.);
        self.canvas.dirty = true;
        self.chat.clear();
        self.selection.clear();
        self.units.clear();
        self.marked.clear();
        self.buttons.clear();
        self.hit.clear();
        self.clock = true;
        self.menu = "";
        self.screen.set_snapshot(Default::default());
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
        self.screen.set_render_scale(pixels as f32 / size.height);
        self.canvas.resize(w, pixels, size)?;
        self.hit = self.screen.hit_rects(size);
        Ok(())
    }
    pub fn icon(&mut self, name: String, width: u32, height: u32, pixels: Vec<u8>) -> Result<(), JsValue> {
        if u64::from(width) * u64::from(height) * 4 != pixels.len() as u64 || !self.requested.contains(&name) {
            return Err("Invalid HUD icon".into());
        }
        self.screen.assets().supply_button_texture(name, Rgba { width, height, pixels, scale: 1 });
        self.canvas.dirty = true;
        Ok(())
    }
    pub fn message(&mut self, name: String, text: String, now: f64) {
        if text.is_empty() {
            return;
        }
        if self.chat.len() >= Control::CHAT_LINES as usize {
            self.chat.remove(0);
        }
        self.chat.push(ChatLine { name, text, color: [1., 0.87, 0.48], expires: now as u64 + 5000 });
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
        !std::mem::take(&mut self.menu).is_empty()
    }

    /// Pull a coherent snapshot after receiving a worker frame or changing the selection.
    pub fn sync(&mut self, ui: &BrowserUi, client: &Client, paused: bool, online: bool, now: f64) -> String {
        let game = &client.game;
        if self.selection != game.selected {
            self.selection.clone_from(&game.selected);
            self.menu = "";
            self.marked.clear();
        }
        if !game.intent.is_empty() {
            self.menu = "";
        }
        self.units = live::units(game);
        self.chat.retain(|line| line.expires > now as u64);
        let assets = self.screen.assets();
        self.buttons = panel::buttons(game, assets, &ui.strings);
        let size = self.canvas.size;
        let mut live = live::Live {
            game,
            buttons: &self.buttons,
            strings: &ui.strings,
            size: (size.width - 1., size.height - 1.),
            paused,
            menu: self.menu,
            clock: self.clock,
            selected: &self.units,
            marked: &self.marked,
            chat: &self.chat,
            online,
        };
        let snapshot = Snapshot::read_with_db(&mut live, &assets.db, &mut ());
        let mut images = Vec::new();
        for id in snapshot
            .controls
            .iter()
            .filter_map(|c| c.button_icon_id)
            .chain(snapshot.unit_icon_bar.slots.iter().map(|c| c.button_id))
        {
            let Some(spec) = assets.button_specs.get(&id) else { continue };
            if game.assets.images.contains_key(&spec.texture) && self.requested.insert(spec.texture.clone()) {
                images.push(spec.texture.as_str());
            }
        }
        // Accessible names, shortcuts and CSS bounds are taken from the actual widgets.
        // This also lets the browser tests use real pointer events on the Iced form.
        let mut controls = Vec::new();
        for ctl in &snapshot.controls {
            let c = ctl.control;
            let binding = self.buttons.get(&c);
            let (name, value) = match c {
                Control::Options => ("menu", 0),
                Control::MiniMap => ("map", 0),
                Control::CancelMode => ("cancel", 0),
                Control::Chat => ("chat", 0),
                Control::Idle(IdleUnit::Citizen) => ("idle", 0),
                Control::Idle(IdleUnit::Military) => ("military", 0),
                Control::SavedGroup(n) => ("group", n),
                Control::Formation(f) => ("formation", f as u32),
                Control::Behavior(b) => ("behavior", stance(b)),
                Control::Box(BoxControl::Portrait) => ("portrait", 0),
                Control::Box(BoxControl::Icon(_) | BoxControl::Bar(_)) => {
                    let Some((id, _)) = live::improvement(game, c) else { continue };
                    ("upgrade", id)
                }
                Control::UnitIcons => ("units", 0),
                _ => {
                    if let Some(b) = binding {
                        (b.name, b.value)
                    } else {
                        continue;
                    }
                }
            };
            let [x, y, r, b] = ctl.rect_frac;
            let (w, h) = (size.width * self.scale, size.height * self.scale);
            controls.push(json!({"action":name,"value":value,"label":ctl.help,"key":binding.and_then(|b|b.key),
                "counts":binding.is_some_and(|b|b.counts),"disabled":ctl.disabled,"number":ctl.number,
                "bounds":[x*w,y*h+if y>=0.5{self.gap}else{0.},(r-x)*w,(b-y)*h]}));
        }
        let report = json!({"controls":controls,"images":images,"units":self.units}).to_string();
        self.screen.set_snapshot(snapshot);
        self.hit = self.screen.hit_rects(size);
        self.canvas.dirty = true;
        report
    }

    pub fn frame(&mut self, client: &mut Client, now: f64) -> Result<String, JsValue> {
        let size = self.canvas.size;
        let before = self.screen.revision();
        self.screen.set_pointer(self.canvas.position, true, size, now as u64);
        if !self.canvas.needs_draw() && before == self.screen.revision() {
            return Ok(String::new());
        }
        let layer = Layer { key: ScreenId::Hud, initial_focus: None, element: self.screen.view(size) };
        let messages = self.canvas.draw_to(vec![layer], Some(self.height))?;
        if messages.is_empty() {
            return Ok(String::new());
        }
        let mut events = Vec::new();
        for message in messages {
            let ctrl = matches!(&message, hud::Message::ControlClicked(_,click) if click.ctrl);
            if let Some(action) = self.screen.update(message) {
                self.apply(client, action, ctrl, &mut events);
            }
        }
        Ok(serde_json::to_string(&events).unwrap())
    }
}
fn stance(b: Behavior) -> u32 {
    match b {
        Behavior::Scout => 0,
        Behavior::StandGround => 1,
        Behavior::Guard => 2,
        Behavior::Aggressive => 5,
    }
}

impl BrowserHud {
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
    fn apply(&mut self, client: &mut Client, action: Action, ctrl: bool, events: &mut Vec<Value>) {
        let game = &mut client.game;
        let plain = Modifiers::default();
        match action {
            Action::Command { control, right_button, shift } => {
                let Some(button) = self.buttons.get(&control) else { return };
                self.menu = "";
                let mut value = button.value;
                let command = match button.name {
                    "tech" if right_button => {
                        let Some(a) = game.mine() else { return };
                        if a.queue.contains(&value) {
                            "cancel-queued"
                        } else if let Some(active) = a.current.filter(|&id| panel::production_button(id) == value) {
                            value = active;
                            "cancel-current"
                        } else {
                            return;
                        }
                    }
                    _ if right_button || button.face.disabled => return,
                    "formations" | "behaviors" => {
                        self.menu = button.name;
                        return;
                    }
                    "disband" => {
                        events.push(json!("disband"));
                        return;
                    }
                    other => other,
                };
                game.action(command, value, Modifiers { shift, ctrl: false });
            }
            Action::SelectIdle { unit, shift } => {
                let action = match unit {
                    IdleUnit::Citizen => "idle",
                    IdleUnit::Military => "military",
                };
                game.action(action, 0, Modifiers { shift, ctrl });
            }
            Action::MainGameEvent(event) => {
                self.menu = "";
                match event {
                    MainGameEvent::CancelMode => game.cancel(),
                    MainGameEvent::Options => events.push(json!("menu")),
                    MainGameEvent::ToggleClock => self.clock = !self.clock,
                    MainGameEvent::PreviousMessages => events.push(json!("messages")),
                    MainGameEvent::Chat => events.push(json!("chat")),
                    MainGameEvent::Flare => events.push(json!("flare")),
                    MainGameEvent::Behavior(b) => game.action("behavior", stance(b), plain),
                    MainGameEvent::Formation(f) => game.action("formation", f as u32, plain),
                    MainGameEvent::ToggleHidden => game.action("health", 0, plain),
                    _ => {}
                }
            }
            Action::SavedGroup { group, click } => {
                let name = if click.alt { "add-group" } else { "group" };
                let ctrl = click.ctrl || click.right_button;
                game.action(name, group, Modifiers { ctrl, shift: click.shift });
                if click.double {
                    game.action("center", 0, plain)
                }
            }
            Action::Upgrade { control, right_button } => {
                let Some((kind, _)) = live::improvement(game, control) else { return };
                let Some(class) = game.mine().map(|a| a.class) else { return };
                let Some(u) = game.frame.upgrades.get(&class).and_then(|us| us.iter().find(|u| u.kind == kind)) else {
                    return;
                };
                if right_button && u.pending > 0 {
                    game.action("cancel-upgrade", kind, plain)
                } else if !right_button && !u.maxed {
                    game.action("upgrade", kind, plain)
                }
            }
            Action::CancelPortrait { top } => {
                let Some(a) = game.mine() else { return };
                let upgrade = game.frame.upgrades.get(&a.class).and_then(|list| list.iter().find(|u| u.running));
                if let Some(u) = upgrade.filter(|_| !top || a.current.is_none()) {
                    game.action("cancel-upgrade", u.kind, plain)
                } else if let Some(id) = a.current {
                    game.action("cancel-current", id, plain)
                }
            }
            Action::Minimap { event, .. } => {
                client.mini(event.u, event.v, event.button == MinimapButton::Right, event.shift)
            }
            Action::UnitIconClick(click) => {
                let Some(&id) = self.units.get(click.slot) else { return };
                if game.frame.cargo.iter().any(|p| p.actor.id == id && game.selected.as_slice() == [p.carrier]) {
                    game.action("release", id, plain);
                } else {
                    self.pick(game, id, click.right_button, click.ctrl, click.shift)
                }
            }
            Action::FinishIconSelection => {
                if !self.marked.is_empty() {
                    game.pick_units(std::mem::take(&mut self.marked), false)
                }
            }
            Action::OptionsEvent(_) => {}
        }
    }
    fn pick(&mut self, game: &mut Game, id: u32, right: bool, kind: bool, shift: bool) {
        let class = game.get(id).map(|a| a.class);
        let mut ids = game
            .selected
            .iter()
            .copied()
            .filter(|&other| {
                let same = if kind { game.get(other).map(|a| a.class) == class } else { other == id };
                same != right
            })
            .collect::<Vec<_>>();
        if shift && !right {
            for id in ids.drain(..) {
                if let Some(at) = self.marked.iter().position(|&i| i == id) {
                    self.marked.remove(at);
                } else {
                    self.marked.push(id);
                }
            }
        } else {
            game.pick_units(ids, false)
        }
    }
}
