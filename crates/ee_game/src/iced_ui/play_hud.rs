//! Adapt a local match frame to the existing Iced HUD. Both clients use the
//! same player commands, grouped selections, minimap and context panels.
mod live;
mod panel;

use super::hud::{self, Action, Behavior, ChatLine, Control, HudScreen, IdleUnit, MainGameEvent, Snapshot};
use ee_iced::hud_widgets::MinimapButton;
use ee_play::game::{Game, Modifiers};
use iced_core::Size;
use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    Menu,
    Disband,
    Messages,
    Chat,
    Flare,
}

pub struct PlayHud {
    pub screen: HudScreen,
    units: Vec<u32>,
    marked: Vec<u32>,
    buttons: panel::Buttons,
    clock: bool,
    menu: &'static str,
    selection: Vec<u32>,
    chat: Vec<ChatLine>,
    history: std::collections::VecDeque<String>,
}

impl PlayHud {
    pub fn new(assets: hud::Assets) -> Self {
        Self {
            screen: HudScreen::new(assets, Snapshot::default()),
            units: Vec::new(),
            marked: Vec::new(),
            buttons: Default::default(),
            clock: true,
            menu: "",
            selection: Vec::new(),
            chat: Vec::new(),
            history: Default::default(),
        }
    }

    pub fn reset(&mut self) {
        self.chat.clear();
        self.history.clear();
        self.selection.clear();
        self.units.clear();
        self.marked.clear();
        self.buttons.clear();
        self.clock = true;
        self.menu = "";
        self.screen.set_snapshot(Default::default());
    }

    pub fn previous_messages(&self, string: impl FnMut(u32) -> String) -> super::chat_log::Texts {
        let mut texts = super::chat_log::Texts::localized(string, &[], true);
        texts.lines.extend(self.history.iter().cloned());
        texts
    }

    pub fn message(&mut self, name: String, text: String, now: u64) {
        self.receive(name, text, false, now);
    }

    pub fn receive(&mut self, name: String, text: String, mine: bool, now: u64) {
        if text.is_empty() {
            return;
        }
        if self.history.len() >= 100 {
            self.history.pop_front();
        }
        let line = super::chat_log::line(name.as_bytes(), text.as_bytes(), mine);
        self.history.push_back(String::from_utf8_lossy(&line).into_owned());
        if self.chat.len() >= Control::CHAT_LINES as usize {
            self.chat.remove(0);
        }
        self.chat.push(ChatLine { name, text, color: [1., 0.87, 0.48], expires: now + 5000 });
    }
    pub fn close_panel(&mut self) -> bool {
        !std::mem::take(&mut self.menu).is_empty()
    }

    pub fn snapshot(
        &mut self,
        strings: &HashMap<u32, String>,
        game: &Game,
        size: Size,
        paused: bool,
        online: bool,
        now: u64,
    ) -> Snapshot {
        if self.selection != game.selected {
            self.selection.clone_from(&game.selected);
            self.menu = "";
            self.marked.clear();
        }
        if !game.intent.is_empty() {
            self.menu = "";
        }
        self.units = live::units(game);
        self.chat.retain(|line| line.expires > now);
        let assets = self.screen.assets();
        self.buttons = panel::buttons(game, assets, strings);
        let mut live = live::Live {
            game,
            buttons: &self.buttons,
            strings,
            size: (size.width - 1., size.height - 1.),
            paused,
            menu: self.menu,
            clock: self.clock,
            selected: &self.units,
            marked: &self.marked,
            chat: &self.chat,
            online,
        };
        Snapshot::read_with_db(&mut live, &assets.db, &mut ())
    }

    /// Control bounds and shortcuts for the browser and native test harnesses.
    pub fn describe(
        &self,
        game: &Game,
        snapshot: &Snapshot,
        size: Size,
        scale: f32,
        gap: f32,
        requested: &mut std::collections::HashSet<String>,
    ) -> String {
        use super::hud::BoxControl;
        use serde_json::json;
        let assets = self.screen.assets();
        let mut images = Vec::new();
        for id in snapshot
            .controls
            .iter()
            .filter_map(|c| c.button_icon_id)
            .chain(snapshot.unit_icon_bar.slots.iter().map(|c| c.button_id))
        {
            let Some(spec) = assets.button_specs.get(&id) else { continue };
            if game.assets.images.contains_key(&spec.texture) && requested.insert(spec.texture.clone()) {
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
                Control::PreviousMessages => ("messages", 0),
                Control::Flare => ("flare", 0),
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
            let (w, h) = (size.width * scale, size.height * scale);
            controls.push(json!({"action":name,"value":value,"label":ctl.help,"key":binding.and_then(|b|b.key),
                "counts":binding.is_some_and(|b|b.counts),"disabled":ctl.disabled,"number":ctl.number,
                "bounds":[x*w,y*h+if y>=0.5{gap}else{0.},(r-x)*w,(b-y)*h]}));
        }
        json!({"controls":controls,"images":images,"units":self.units}).to_string()
    }

    pub fn update(&mut self, game: &mut Game, message: hud::Message, events: &mut Vec<Intent>) {
        let ctrl = matches!(&message, hud::Message::ControlClicked(_, click) if click.ctrl);
        if let Some(action) = self.screen.update(message) {
            self.apply(game, action, ctrl, events);
        }
    }

    fn apply(&mut self, game: &mut Game, action: Action, ctrl: bool, events: &mut Vec<Intent>) {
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
                        events.push(Intent::Disband);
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
                    MainGameEvent::Options => events.push(Intent::Menu),
                    MainGameEvent::ToggleClock => self.clock = !self.clock,
                    MainGameEvent::PreviousMessages => events.push(Intent::Messages),
                    MainGameEvent::Chat => events.push(Intent::Chat),
                    MainGameEvent::Flare => events.push(Intent::Flare),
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
                game.mini(event.u, event.v, event.button == MinimapButton::Right, event.shift)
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
            #[cfg(not(target_os = "unknown"))]
            Action::ModButton(_, _) => {}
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
fn stance(b: Behavior) -> u32 {
    match b {
        Behavior::Scout => 0,
        Behavior::StandGround => 1,
        Behavior::Guard => 2,
        Behavior::Aggressive => 5,
    }
}
