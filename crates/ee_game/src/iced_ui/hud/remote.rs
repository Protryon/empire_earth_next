//! Input to a local form 11 read and its immutable presentation. A selection
//! or pointer change is local even when the simulation is in lockstep.

use super::{Action, Behavior, Control, HudScreen, IdleUnit, MainGameEvent, Snapshot};
use crate::hud::types::ClockMode;
use crate::iced_ui::{chat_log, hud};
use ee_hud::panel::Command;
pub(crate) mod map;
use ee_play::game::{Game, Modifiers};
use iced_core::Size;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Query {
    pub map_tick: u32,
    pub selected: Vec<u32>,
    pub marked: Vec<u32>,
    pub size: [f32; 2],
    pub targeting: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ee_play::placement::Cursor>,
    pub command: u32,
    pub toggle_hidden: bool,
    pub dialog: Option<super::dialogs::Command>,
    pub paused: bool,
    pub messages: u32,
    pub clock: ClockMode,
    pub fps: f32,
    pub panel: Option<Panel>,
    pub groups: [Option<u32>; 10],
    pub chat: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Behaviors,
    Formations,
}

/// These are the targets bound by the desktop model, in form control order.
/// Only the number of an upgrade, technology or button crosses the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Command(u32),
    Research(u32),
    Improvement(u32),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Presentation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<ee_play::placement::Preview>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ee_match_api::Model>,
    #[serde(skip)]
    pub model_bytes: Vec<u8>,
    pub map: Option<map::Image>,
    pub snapshot: Snapshot,
    pub targets: BTreeMap<Control, Target>,
    pub units: Vec<u32>,
    pub opacity: BTreeMap<u32, f32>,
    pub hidden_mode: u32,
    pub notice: Option<String>,
    pub dialog: Option<super::dialogs::Change>,
}

#[derive(Serialize, Deserialize)]
pub struct Envelope<T> {
    pub interface: T,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    Menu,
    Pause,
    QuickSave,
    QuickLoad,
    AutoLoad,
    Messages,
    Chat,
}

/// Count presented frames in the renderer, including frames between UI reads.
#[derive(Default)]
struct FrameRate {
    since: Option<u64>,
    count: u32,
    value: f32,
}

impl FrameRate {
    fn tick(&mut self, now: u64) {
        let elapsed = now.saturating_sub(*self.since.get_or_insert(now));
        self.count += 1;
        if elapsed >= 500 {
            self.value = self.count as f32 * 1000. / elapsed as f32;
            self.since = Some(now);
            self.count = 0;
        }
    }
}

pub struct Session {
    pub screen: HudScreen,
    map: map::Map,
    flare: Option<crate::iced_ui::minimap_flare::Sprite>,
    units: Vec<u32>,
    marked: Vec<u32>,
    targets: BTreeMap<Control, Target>,
    clock: ClockMode,
    frames: FrameRate,
    zoom_text: [String; 3],
    toggle_hidden: bool,
    open: Option<super::dialogs::Command>,
    menu: Option<Panel>,
    selection: Vec<u32>,
    pending: bool,
    last: Option<Query>,
    refreshed: u64,
    chat: Vec<(String, String)>,
    history: std::collections::VecDeque<String>,
}

impl Session {
    pub fn new(assets: hud::Assets, mut text: impl FnMut(u32) -> String) -> Self {
        Self {
            map: Default::default(),
            flare: crate::iced_ui::minimap_flare::Sprite::from_skin(),
            screen: HudScreen::new(assets, Snapshot::default()),
            units: Vec::new(),
            marked: Vec::new(),
            targets: Default::default(),
            clock: ClockMode::Hidden,
            frames: Default::default(),
            zoom_text: ee_base::math::camera::ZoomMode::ALL.map(|mode| text(crate::hud::types::zoom_message(mode))),
            toggle_hidden: false,
            open: None,
            menu: None,
            pending: false,
            last: None,
            refreshed: 0,
            selection: Vec::new(),
            chat: Vec::new(),
            history: Default::default(),
        }
    }

    pub fn reset(&mut self) {
        self.map = Default::default();
        self.chat.clear();
        self.history.clear();
        self.selection.clear();
        self.units.clear();
        self.marked.clear();
        self.targets.clear();
        self.clock = ClockMode::Hidden;
        self.frames = Default::default();
        self.toggle_hidden = false;
        self.open = None;
        self.menu = None;
        self.last = None;
        self.pending = false;
        self.refreshed = 0;
        self.screen.set_snapshot(Default::default());
    }

    pub fn previous_messages(&self, string: impl FnMut(u32) -> String) -> chat_log::Texts {
        let mut texts = chat_log::Texts::localized(string, &[], true);
        texts.lines.extend(self.history.iter().cloned());
        texts
    }

    pub fn message(&mut self, name: String, text: String, now: u64) {
        self.receive(name, text, false, now);
    }

    pub fn receive(&mut self, name: String, text: String, mine: bool, _now: u64) {
        if text.is_empty() {
            return;
        }
        if self.history.len() >= 100 {
            self.history.pop_front();
        }
        let line = chat_log::line(name.as_bytes(), text.as_bytes(), mine);
        self.history.push_back(String::from_utf8_lossy(&line).into_owned());
        self.chat.push((name, text));
    }

    pub fn frame(&mut self, now: u64) {
        self.frames.tick(now);
    }

    /// Physical key adapters report the code and edge. Buttons and keys
    /// both dispatch the main form event, including the Shift variants.
    /// A consumed key may produce no host intents, e.g. a camera movement.
    pub fn key(
        &mut self,
        game: &mut Game,
        code: &str,
        mods: Modifiers,
        alt: bool,
        released: bool,
        online: bool,
    ) -> Option<Vec<Intent>> {
        if game.camera_input.key(code, mods, alt, released) {
            return Some(Vec::new());
        }
        let Some(binding) = crate::hud::types::bindings::lookup(code, mods.shift, mods.ctrl, alt) else {
            return (!released && game.key(code, mods, alt)).then(Vec::new);
        };
        // Reserve the press of a release binding before a host shortcut can take it.
        if binding.release != released {
            return (!released).then(Vec::new);
        }
        let event = binding.event;
        match event {
            MainGameEvent::Speed { .. } | MainGameEvent::Attack { .. } if online => return None,
            MainGameEvent::EnterEditor => return None,
            _ => {}
        }
        let mut events = Vec::new();
        self.apply(game, Action::MainGameEvent(event), mods.ctrl, &mut events);
        Some(events)
    }

    pub fn close_panel(&mut self) -> bool {
        self.menu.take().is_some()
    }

    /// Send only local viewer state, never a proposed turn or simulation mutation.
    /// Keep one request in flight. Clicks and resizes preempt the normal refresh rate.
    pub fn query(
        &mut self,
        game: &Game,
        dialogs: &mut super::dialogs::View,
        size: Size,
        paused: bool,
        now: u64,
    ) -> Option<Query> {
        if self.pending || !game.frame.result.is_empty() {
            return None;
        }
        if self.selection != game.selected || !game.intent.is_empty() {
            self.menu = None;
            self.marked.clear();
        }
        let query = Query {
            map_tick: game.frame.pt / 8,
            selected: game.selected.clone(),
            marked: self.marked.clone(),
            size: [size.width, size.height],
            targeting: game.intent.clone(),
            cursor: game.placement_cursor(),
            command: game.tech,
            dialog: self.open.take().or_else(|| dialogs.next()),
            toggle_hidden: std::mem::take(&mut self.toggle_hidden),
            paused,
            messages: self.history.len() as u32,
            clock: self.clock,
            fps: if self.clock == ClockMode::FrameRate { self.frames.value } else { 0. },
            panel: self.menu,
            groups: std::array::from_fn(|i| game.groups[i].first().copied()),
            chat: std::mem::take(&mut self.chat),
        };
        if query.dialog.is_none()
            && !query.toggle_hidden
            && query.chat.is_empty()
            && self.last.as_ref() == Some(&query)
            && now.saturating_sub(self.refreshed) < 90
        {
            return None;
        }
        self.last = Some(query.clone());
        self.refreshed = now;
        self.pending = true;
        Some(query)
    }

    pub fn present(&mut self, game: &mut Game, dialogs: &mut super::dialogs::View, mut shown: Presentation) -> bool {
        self.pending = false;
        // Consume geometry even if a new selection superseded this response.
        // A model travels just once per simulation.
        if let Err(error) = ee_play::assets::unpack(shown.models, &shown.model_bytes, &mut game.meshes) {
            self.message(String::new(), error.to_owned(), 0);
            return false;
        }
        if let Some(image) = shown.map.take() {
            self.map.replace(image);
        }
        if let Some(change) = shown.dialog.take() {
            dialogs.receive(change, game);
        }
        if let Some(text) = shown.notice.take() {
            self.message(String::new(), text, 0);
        }
        let opacity = shown.opacity.into_iter().collect();
        if game.opacity != opacity || game.hidden_mode != shown.hidden_mode {
            game.opacity = opacity;
            game.hidden_mode = shown.hidden_mode;
            game.dirty = true;
        }
        let Some(last) = self.last.as_ref() else { return false };
        if last.selected != game.selected || last.targeting != game.intent {
            self.last = None;
            return false;
        }
        game.show_preview(shown.placement);
        self.selection.clone_from(&last.selected);
        self.units = shown.units;
        self.targets = shown.targets;
        shown.snapshot.minimap = self.map.snapshot(game, self.flare.as_mut());
        self.screen.set_snapshot(shown.snapshot);
        true
    }

    // Resolve an already bound desktop command into a client input.
    // Availability, layout, labels, prices and hotkey help belong to the form.
    fn binding(&self, game: &Game, control: Control) -> Option<(&'static str, u32)> {
        Some(match *self.targets.get(&control)? {
            Target::Improvement(attribute) => ("upgrade", attribute),
            Target::Research(technology) => ("tech", technology),
            Target::Command(id) => {
                let name = match Command::from_button(id) {
                    Command::Trade(_) => "exchange",
                    Command::Behaviors => "behaviors",
                    Command::Formations => "formations",
                    command => ee_play::input::command_name(command, game.mine().is_some_and(|actor| actor.locked))?,
                };
                (name, id)
            }
        })
    }

    pub fn describe(
        &self,
        game: &Game,
        size: Size,
        scale: f32,
        gap: f32,
        requested: &mut std::collections::HashSet<String>,
    ) -> String {
        use super::BoxControl;
        let snapshot = self.screen.snapshot();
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
            let binding = self.binding(game, c);
            let (name, value) = match c {
                Control::Options => ("menu", 0),
                Control::Diplomacy => ("diplomacy", 0),
                Control::CivBuilder | Control::CivBuilderAlert => ("civilization", 0),
                Control::Clock => ("clock", 0),
                Control::Population => ("population", 0),
                Control::MiniMap => ("map", u32::from(snapshot.minimap.flare.is_some())),
                Control::CancelMode => ("cancel", 0),
                Control::Chat => ("chat", 0),
                Control::PreviousMessages => ("messages", 0),
                Control::Flare => ("flare", 0),
                Control::HiddenUnits => ("hidden", game.hidden_mode),
                Control::Rally(timer) => ("rally-timer", timer as u32),
                Control::Idle(IdleUnit::Citizen) => ("idle", 0),
                Control::Idle(IdleUnit::Military) => ("military", 0),
                Control::SavedGroup(n) => ("group", n),
                Control::Formation(f) => ("formation", f as u32),
                Control::Behavior(b) => ("behavior", stance(b)),
                Control::Box(BoxControl::Portrait) => ("portrait", u32::from(snapshot.portrait_progress.active())),
                Control::UnitIcons => ("units", 0),
                _ => {
                    let Some(b) = binding else { continue };
                    b
                }
            };
            let mut counts = false;
            let key = match binding {
                Some(("tech", id)) => {
                    counts = game.mine().is_some_and(|a| {
                        game.frame.choices.iter().any(|s| s.producer == a.class && s.tech == id && s.counts)
                    });
                    game.assets.tech.get(&id).map(|s| s.hotkey).filter(|&k| game.product(k) == Some(id))
                }
                Some(("upgrade", _)) | None => None,
                Some((_, id)) => game.assets.buttons.get(&id).copied().filter(|&k| game.product(k).is_none()),
            }
            .and_then(ee_play::input::label);
            let [x, y, r, b] = ctl.rect_frac;
            let (w, h) = (size.width * scale, size.height * scale);
            controls.push(json!({"action":name,"value":value,"label":ctl.help,"text":ctl.text,"key":key,
                "counts":counts,"disabled":ctl.disabled,"number":ctl.number,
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
                if self.selection != game.selected {
                    return;
                }
                let Some((name, mut value)) = self.binding(game, control) else {
                    return;
                };
                let Some(button) = self.screen.snapshot().controls.iter().find(|c| c.control == control) else {
                    return;
                };
                self.menu = None;
                let command = match name {
                    "tech" if right_button => {
                        let Some(a) = game.mine() else { return };
                        if a.queue.contains(&value) {
                            "cancel-queued"
                        } else if let Some(active) =
                            a.current.filter(|&id| crate::hud::panel_layout::production_button(id) == value)
                        {
                            value = active;
                            "cancel-current"
                        } else {
                            return;
                        }
                    }
                    _ if button.disabled => return,
                    "formations" | "behaviors" => {
                        self.menu = Some(if name == "formations" { Panel::Formations } else { Panel::Behaviors });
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
                if event == MainGameEvent::Escape {
                    if game.drag.is_some() || !game.intent.is_empty() {
                        game.cancel()
                    } else if !self.close_panel() {
                        events.push(Intent::Menu)
                    }
                    return;
                }
                self.menu = None;
                match event {
                    MainGameEvent::QuickSave => events.push(Intent::QuickSave),
                    MainGameEvent::QuickLoad(crate::hud::types::QuickSave::Last) => events.push(Intent::QuickLoad),
                    MainGameEvent::QuickLoad(crate::hud::types::QuickSave::Auto) => events.push(Intent::AutoLoad),
                    MainGameEvent::Pause => events.push(Intent::Pause),
                    MainGameEvent::Speed { faster } => {
                        game.action(if faster { "speed-up" } else { "speed-down" }, 0, plain)
                    }
                    MainGameEvent::Kill { all } => {
                        if game.mine().and_then(|a| game.frame.abilities.get(&a.class)).is_some_and(|a| a.delete) {
                            game.action(if all { "delete" } else { "delete-one" }, 0, plain)
                        }
                    }
                    MainGameEvent::Attack { allies } => {
                        game.action(if allies { "attack-all" } else { "attack-enemies" }, 0, plain)
                    }
                    MainGameEvent::Perspective => {
                        let next = game.camera.mode().next();
                        game.camera.set_mode(next);
                        game.dirty = true;
                        self.message(String::new(), self.zoom_text[next as usize].clone(), 0);
                    }
                    MainGameEvent::Follow => game.action("follow", 0, plain),
                    MainGameEvent::CancelMode => game.cancel(),
                    MainGameEvent::Options => events.push(Intent::Menu),
                    MainGameEvent::Diplomacy => self.open = Some(super::dialogs::Command::Diplomacy),
                    MainGameEvent::CivBuilder => self.open = Some(super::dialogs::Command::Civilization),
                    MainGameEvent::ToggleClock => self.clock = self.clock.next(),
                    MainGameEvent::PreviousMessages => events.push(Intent::Messages),
                    MainGameEvent::Chat => events.push(Intent::Chat),
                    MainGameEvent::Flare => game.action("flare", 0, plain),
                    MainGameEvent::Rally(timer) => game.action("rally-timer", timer as u32, plain),
                    MainGameEvent::Behavior(b) => game.action("behavior", stance(b), plain),
                    MainGameEvent::Formation(f) => game.action("formation", f as u32, plain),
                    MainGameEvent::ToggleHidden => self.toggle_hidden = true,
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
                let Some(&Target::Improvement(kind)) = self.targets.get(&control) else { return };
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
            Action::Minimap { event, .. } => self.map.target(game, event),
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
