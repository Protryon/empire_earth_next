//! The in-game HUD's model (form 11), read by the iced HUD (`live::LiveHudHost`).
//!
//! It holds the status box's bars, icons and colours, the selected units' icon bar and the main form's dynamic labels.
//! The command buttons publish their icon, dither and queue count together. The portrait publishes its icon and
//! both progress bars. HudScreen handles hover help from each control's current snapshot.
//!
//! The model belongs to the UI thread's screen state (the mailbox), like the other screens' models, and is dropped
//! when the HUD closes.

#[path = "hud_chat.rs"]
pub(crate) mod chat;
#[path = "hud_dialog.rs"]
pub(crate) mod dialog;
#[cfg(not(test))]
pub(crate) mod live;

use crate::hud::main_form::{ControlGroup, UnitMenu};
use crate::hud::status_box::{BoxBar, BoxControl};
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::TechnologyId;
use std::collections::BTreeMap;

use super::hud::{Background, CommandFace, Control, PortraitFace, StatusBarDetail, UnitIconBarSnapshot};
use crate::hud::command_panel::Command;
use crate::hud::status_button::CommandTarget;

/// The status box's bars, icons and colours, cleared on a selection change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoxVisuals {
    /// Final range, value labels and enabled flag after the status box writes the bar.
    bars: BTreeMap<Control, StatusBarDetail>,
    /// A bar's unit-improvement icon (`0..50`).
    pub(crate) bar_icons: BTreeMap<Control, usize>,
    /// A bar's colour code (`1` blue, `2` yellow, `3` green).
    pub(crate) bar_colors: BTreeMap<Control, u8>,
    /// The cost label bound to an improvement button for this selection.
    cost_labels: BTreeMap<Control, Control>,
    /// Current selection's improvement IDs, independent of the two sprite indices.
    improvements: [Option<EEImprovementKind>; IMPROVEMENT_COUNT],
    /// Improvement button -> `(normal icon, pressed icon)`.
    pub(crate) attr_icons: BTreeMap<Control, (Option<usize>, Option<usize>)>,
}

/// The last complete command panel while `ShowCommands` hides, rebinds and shows the buttons one by one.
/// Input uses the new bindings immediately. The next draw keeps the old panel until the faces are ready.
#[derive(Clone, Debug, PartialEq)]
struct PreviousCommands {
    faces: BTreeMap<Control, CommandFace>,
    sprites: BTreeMap<Control, Control>,
    targets: BTreeMap<Control, CommandTarget>,
    shown: BTreeMap<Control, bool>,
}

/// The HUD's model (see the module).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HudModel {
    /// The logical viewport supplied by a renderer in another process.
    pub(crate) viewport: Option<(f32, f32)>,
    pub(crate) command_drag: crate::input::command_units::gesture::Gesture,
    pub(crate) selection: crate::editor::editor_object::selection::Selection,
    /// Line zero of each label. A missing entry uses the database initial value. An empty line is an explicit clear.
    labels: BTreeMap<Control, String>,
    /// F11 cycles through no clock, game time and FPS.
    clock_mode: crate::hud::main_form::ClockMode,
    pub(crate) blinking: BTreeMap<Control, u64>,
    pub(crate) player_colors: BTreeMap<Control, [f32; 3]>,
    pub(crate) covering_rects: Vec<[f32; 4]>,
    /// Bar help changes independently of the selection's icons and persists until the next write.
    pub(crate) help_ids: BTreeMap<Control, u32>,
    /// Visibility changes made after the form was loaded. Groups gate, but never erase, a control's own mode.
    shown: BTreeMap<Control, bool>,
    pub(super) groups: BTreeMap<u32, bool>,
    backgrounds: BTreeMap<Background, bool>,
    commands: BTreeMap<Control, CommandFace>,
    command_sprites: BTreeMap<Control, Control>,
    targets: BTreeMap<Control, CommandTarget>,
    previous_commands: Option<Box<PreviousCommands>>,
    pressed_commands: std::collections::BTreeSet<Control>,
    command_refusals: BTreeMap<Control, u32>,
    /// The research buttons' queued counts as the group's `Update` recounts them (every count reset, then each run
    /// added), published with the command faces at the end of the same frame's work: the HUD, which reads the model
    /// at any time from the UI thread, never sees the counts between the reset and the adds.
    staged_counts: BTreeMap<Control, i32>,
    /// The mods' numbers for the buttons, in the place of their counts.
    staged_numbers: BTreeMap<Control, i32>,
    /// Occupancy as of the latest refresh, hotkey or HUD click.
    pub(crate) saved_groups: [crate::menu::shells_saved::SavedGroup; Control::SAVED_GROUPS as usize],
    pub(crate) chat: chat::Chat,
    pub(crate) portrait: SelectedPortrait,
    /// The scenario narrator is independent of selection changes.
    dialog_portrait: Option<i32>,
    pub(crate) dialog: dialog::Dialog,
    pub(crate) box_visuals: BoxVisuals,
    /// The refusal message is throttled by button, across selection changes.
    refusal_times: [u32; IMPROVEMENT_COUNT],
    pub(crate) icon_bar: UnitIconBarSnapshot,
    /// Ctrl selects across the whole group, including icons beyond the visible strip.
    pub(crate) icon_count: usize,
    pub(crate) icon_selection: crate::hud::icon_bar::IconSelection,
    pub(crate) icon_cards: crate::hud::icon_bar::CardsAsked,
}

/// The game can temporarily leave the drawn stack while behind a toolkit dialog.
#[cfg(not(test))]
pub(crate) fn close() {
    // Dropping the last arrow can take the graphics lock. Frames read the mailbox while holding it.
    drop(super::mailbox::mailbox(|m| std::mem::take(&mut m.hud)));
}

#[cfg(not(test))]
pub(crate) fn record_blink(control: Control, blinking: bool) {
    let now = ee_base::plat_core::time::milliseconds64();
    super::mailbox::mailbox(|m| m.hud.set_blink(control, blinking, now));
}

pub(crate) fn record_visible(control: Control, shown: bool) {
    super::mailbox::mailbox(|m| m.hud.shown.insert(control, shown));
}

pub(crate) fn record_group(group: ControlGroup, enabled: bool) {
    super::mailbox::mailbox(|m| m.hud.groups.insert(group as u32, enabled));
}

#[cfg(not(test))]
pub(crate) fn group_enabled(group: ControlGroup) -> bool {
    super::mailbox::mailbox(|m| m.hud.group_enabled(group as u32))
}

pub(crate) fn record_background(id: Background, shown: bool) {
    super::mailbox::mailbox(|m| m.hud.backgrounds.insert(id, shown));
}

pub(crate) fn close_menu(menu: UnitMenu) {
    record_group(menu.controls(), false);
    record_background(menu.background(), false);
}

/// A saved group's presence decides whether a left click saves the selection or recalls it.
pub(crate) fn record_saved_group(group: u32, value: crate::menu::shells_saved::SavedGroup) {
    super::mailbox::mailbox(|m| {
        if let Some(slot) = m.hud.saved_groups.get_mut(group as usize) {
            *slot = value;
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Improvement {
    pub(crate) attribute: EEImprovementKind,
    pub(crate) last_message: u32,
}

/// The same range, value, enabled flag and formatted lines the status box supplied to the bar.
pub(crate) enum BarWrite {
    Range(i32),
    Value(i32),
    Enabled(bool),
    Line { top: bool, text: String },
}

/// The editor and the game share a status-box implementation. Only the game's writes
/// can affect the HUD, including resets and icon changes that target no individual control.
pub(crate) enum BoxWrite {
    Reset,
    Improvement(EEImprovementKind),
    /// The label that shows the icon's cost.
    CostLabel(Option<u32>),
    Cost(String),
    Icon {
        pressed: bool,
        cell: usize,
    },
    Bar(BarWrite),
    BarIcon(usize),
    BarColor(u8),
    Help(u32),
    Visible(bool),
}

/// Status boxes share the main HUD's slot mapping. The editor writes to its own model for
/// the duration of a selection refresh. The live HUD borrows its model only for each write,
/// so reading a portrait or text never holds the mailbox across another UI operation.
#[cfg(not(test))]
pub(crate) fn with_status_model<R>(editor: Option<&mut HudModel>, f: impl FnOnce(&mut HudModel) -> R) -> R {
    match editor {
        Some(model) => f(model),
        None => super::mailbox::mailbox(|m| f(&mut m.hud)),
    }
}

// Nine icon buttons and four status bars each keep their own refusal timer.
const IMPROVEMENT_COUNT: usize = Control::ICONS as usize + 4;
fn improvement_slot(control: Control) -> Option<usize> {
    match control {
        Control::Box(BoxControl::Icon(icon)) => Some(icon as usize).filter(|&icon| icon < Control::ICONS as usize),
        Control::Box(BoxControl::Bar(bar)) => Some(Control::ICONS as usize + bar as usize),
        _ => None,
    }
}

/// The colour code a bar has before the status box set one (green).
const DEFAULT_BAR_COLOR: u8 = 3;

/// A label of the status box.
pub(crate) fn status_label(control: Control) -> bool {
    use BoxControl::{ArmorTitle, Civilization, Label, Name};
    matches!(control, Control::Box(Label(_) | ArmorTitle | Name | Civilization))
}

#[cfg(not(test))]
pub(crate) fn record_player_color(control: Control, rgb: [f32; 3]) {
    super::mailbox::mailbox(|m| m.hud.player_colors.insert(control, rgb));
}

pub(crate) fn has_control(control: Control) -> bool {
    #[cfg(not(test))]
    let db = Some(layout());
    #[cfg(test)]
    let db = super::mailbox::mailbox(|m| m.hud_db.clone());
    db.is_some_and(|db| db.controls.iter().any(|c| c.control == control))
}

pub(crate) fn record_dialog_portrait(id: i64) {
    super::mailbox::mailbox(|m| m.hud.set_dialog_portrait(id));
}

#[cfg(not(test))]
pub(crate) fn with_selection<R>(f: impl FnOnce(&mut crate::editor::editor_object::selection::Selection) -> R) -> R {
    super::mailbox::mailbox(|m| f(&mut m.hud.selection))
}

pub(crate) fn world_capture() -> bool {
    super::mailbox::mailbox(|m| m.hud.world_capture())
}

#[cfg(not(test))]
pub(crate) fn command_drag() -> crate::input::command_units::gesture::Gesture {
    super::mailbox::mailbox(|m| m.hud.command_drag.clone())
}

#[cfg(not(test))]
pub(crate) fn publish_drag(drag: crate::input::command_units::gesture::Gesture) {
    drop(super::mailbox::mailbox(|m| std::mem::replace(&mut m.hud.command_drag, drag)));
}

pub(crate) fn world_selection() -> crate::editor::editor_object::selection::Selection {
    super::mailbox::mailbox(|m| m.hud.selection)
}

pub(crate) fn owns_control(control: Control) -> bool {
    // Unused statistics, the developer lists and hidden debug overlays have no runtime widgets.
    matches!(
        control,
        Control::CommandUnits
            | Control::SelectUnits
            | Control::MiniMap
            | Control::ErrorLog
            | Control::Conversions
            | Control::WondersToWin
            | Control::WondersAvailable
            | Control::Unused(1 | 98 | 99 | 224 | 254)
            | Control::DialogPortrait
            | Control::DialogMessage
            | Control::UnitIcons
            | Control::ChatLine(_)
            | Control::LagIcon(_)
    ) || fixed_label(control)
        || super::hud::fits_text(control)
        || super::hud::model_button(control)
}

/// The HUD hotkey and the periodic label refresh share this mode, even behind a dialog.
pub(crate) fn clock_mode(set: Option<crate::hud::main_form::ClockMode>) -> crate::hud::main_form::ClockMode {
    super::mailbox::mailbox(|m| {
        if let Some(mode) = set {
            m.hud.clock_mode = mode;
        }
        m.hud.clock_mode
    })
}

/// Command generation is suppressed while targeting. The cancel button starts hidden.
#[cfg(not(test))]
pub(crate) fn cancel_hidden() -> bool {
    super::mailbox::mailbox(|m| !m.hud.shown.get(&Control::CancelMode).copied().unwrap_or(false))
}

/// Resource counters, population, epoch and status labels have fixed bounds.
pub(crate) fn fixed_label(control: Control) -> bool {
    matches!(control, Control::Resource(_) | Control::Unused(11) | Control::Population | Control::Title)
        || status_label(control)
}

/// RefreshStatus compares the last rendered counter before writing. All counters start at zero.
pub(crate) fn resource_count(control: Control) -> i32 {
    super::mailbox::mailbox(|m| m.hud.label(control).and_then(|s| s.parse().ok()).unwrap_or_default())
}

pub(crate) fn label_changed(control: Control, text: &[u8]) -> bool {
    super::mailbox::mailbox(|m| m.hud.label(control).unwrap_or_default().as_bytes() != text)
}

pub(crate) fn record_label(control: Control, line: &[u8]) {
    let text = String::from_utf8_lossy(line).into_owned();
    super::mailbox::mailbox(|m| m.hud.set_label(control, text));
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SelectedPortrait {
    pub(crate) unit_id: Option<u32>,
    pub(crate) face: PortraitFace,
    pub(crate) help: [String; 2],
}

#[cfg(not(test))]
pub(crate) fn set_chat_offset(offset: i32) {
    super::mailbox::mailbox(|m| m.hud.chat.offset = offset);
}

/// Applied both while building a command card and on choosing a new behavior or formation.
pub(crate) fn copy_command_sprites(slot: Control, source: Control) {
    super::mailbox::mailbox(|m| m.hud.copy_command_sprites(slot, source));
}

/// ShowCommands releases the old buttons before binding the selection's commands.
pub(crate) fn clear_commands() {
    super::mailbox::mailbox(|m| m.hud.clear_commands());
}

/// Bind on ShowCommands, before the first frame's work. A copied icon alone cannot identify its action.
pub(crate) fn bind_command(slot: Control, target: CommandTarget) {
    super::mailbox::mailbox(|m| m.hud.bind_command(slot, target));
}

#[cfg(not(test))]
pub(crate) fn command_snapshot() -> Vec<(Control, CommandTarget, CommandFace)> {
    super::mailbox::mailbox(|m| {
        let face =
            |slot| CommandFace { queue_count: m.hud.queue_count(slot), ..m.hud.command(slot).unwrap_or_default() };
        m.hud.targets.iter().map(|(&slot, &target)| (slot, target, face(slot))).collect()
    })
}

#[cfg(not(test))]
pub(crate) fn publish_commands(commands: Vec<(Control, CommandTarget, CommandFace)>) {
    super::mailbox::mailbox(|m| {
        for (slot, target, face) in commands {
            m.hud.publish_command(slot, target, face);
        }
        m.hud.finish_commands();
    });
}

/// The technology a slot researches, `None` for a command.
pub(crate) fn research_technology(slot: Control) -> Option<TechnologyId> {
    super::mailbox::mailbox(|m| m.hud.research_technology(slot))
}

pub(crate) fn reset_queued(slot: Control) {
    super::mailbox::mailbox(|m| m.hud.reset_queued(slot));
}

pub(crate) fn add_queued(slot: Control, count: i32) {
    super::mailbox::mailbox(|m| m.hud.add_queued(slot, count));
}

/// The queued count of a slot as counted so far.
#[cfg(not(test))]
pub(crate) fn queued(slot: Control) -> i32 {
    super::mailbox::mailbox(|m| m.hud.queue_count(slot))
}

#[cfg(not(test))]
pub(crate) fn number_command(slot: Control, number: i32) {
    super::mailbox::mailbox(|m| m.hud.staged_numbers.insert(slot, number));
}

/// Whether any button is laid out for the shown unit.
#[cfg(not(test))]
pub(crate) fn has_commands() -> bool {
    super::mailbox::mailbox(|m| !m.hud.targets.is_empty())
}

/// Key releases for a different selection must not invoke its new command.
pub(crate) fn command_hot_key(slot: Control, down: bool) -> bool {
    super::mailbox::mailbox(|m| m.hud.command_key(slot, down))
}

#[cfg(not(test))]
pub(crate) fn dispatch_command(control: Control, right_button: bool, shift: bool, sim_world: &mut ee_sim::World) {
    let Some((target, mut last)) = super::mailbox::mailbox(|m| m.hud.command_input(control)) else { return };
    let previous = last;
    crate::hud::status_button::dispatch_live_click(
        crate::ui_runtime::ui_objects::main_game_form(),
        target,
        &mut last,
        right_button,
        shift,
        sim_world,
    );
    if last != previous {
        super::mailbox::mailbox(|m| m.hud.command_refused(control, last));
    }
}

/// Input may arrive before the first snapshot. Both paths share one immutable layout. The first call reads its files,
/// without the mailbox: the graphics thread needs that in every frame.
#[cfg(not(test))]
pub(super) fn layout() -> std::sync::Arc<super::hud::Form11Db> {
    use super::mailbox::mailbox;
    if let Some(db) = mailbox(|m| m.hud_db.clone()) {
        return db;
    }
    let mut db = super::hud::Form11Db::load_from_root(std::path::Path::new("."))
        .unwrap_or_else(|e| panic!("failed to load form 11 UI tables: {e}"));
    if let Ok(tables) = super::ui_db::UiDb::load_game() {
        db.resolve_fonts(&tables);
    }
    // (another thread may have been first)
    mailbox(|m| m.hud_db.get_or_insert_with(|| db.into()).clone())
}

/// During a worker read, all form helpers must use the renderer's logical
/// viewport. A window object can already exist without a native client
/// area, or report the physical size before UI scaling.
#[cfg(not(test))]
pub(super) struct Viewport(Option<(f32, f32)>);

#[cfg(not(test))]
impl Viewport {
    pub(super) fn enter(size: (f32, f32)) -> Self {
        Self(super::mailbox::mailbox(|m| m.hud.viewport.replace(size)))
    }
}

#[cfg(not(test))]
impl Drop for Viewport {
    fn drop(&mut self) {
        super::mailbox::mailbox(|m| m.hud.viewport = self.0);
    }
}

/// Form 11 fills the window and uses inclusive right and bottom edges.
pub(super) fn form_size() -> (f32, f32) {
    if let Some(viewport) = super::mailbox::mailbox(|m| m.hud.viewport) {
        return viewport;
    }
    (
        crate::ui_host::obj_direct::window_size(false).saturating_sub(1) as f32,
        crate::ui_host::obj_direct::window_size(true).saturating_sub(1) as f32,
    )
}

/// The panel group and posted icon-update message share this path. Read the
/// world outside the mailbox lock and publish only the resolved visual data.
#[cfg(not(test))]
pub(crate) fn refresh_icons(sim_world: &ee_sim::World) -> bool {
    use super::mailbox::mailbox;
    use crate::hud::icon_bar::{Bar, IconBar};
    let size = form_size();
    let Some([left, top, right, bottom]) = layout()
        .controls
        .iter()
        .find(|c| c.control == Control::UnitIcons)
        .map(|c| super::hud::layout_pixels(c.rect_frac, size))
    else {
        return false;
    };
    let mut bar = IconBar::new(right - left, bottom - top);
    bar.asked = mailbox(|m| std::mem::take(&mut m.hud.icon_cards));
    bar.update(&mut Bar::Refresh(right - left), sim_world);
    let snapshot = bar.snapshot(|button| crate::ui_runtime::uit_direct::mg_object_id(Some(button)) as i32);
    mailbox(|m| {
        m.hud.icon_count = bar.buttons.len();
        m.hud.icon_selection = bar.selection;
        m.hud.icon_bar = snapshot;
        m.hud.icon_cards = bar.asked;
    });
    true
}

#[cfg(not(test))]
pub(crate) fn unit_info_contains(x: f32, y: f32) -> bool {
    let size = form_size();
    let db = layout();
    super::mailbox::mailbox(|m| m.hud.unit_info_contains(&db, size, x, y))
}

impl HudModel {
    pub(super) fn world_capture(&self) -> bool {
        self.selection.active() || self.command_drag.active
    }

    fn unit_info_contains(&self, db: &super::hud::Form11Db, size: (f32, f32), x: f32, y: f32) -> bool {
        let Some(bg) = db.backgrounds.iter().find(|bg| bg.id == Background::UnitInfo) else {
            return false;
        };
        let [left, top, right, bottom] = super::hud::layout_pixels(bg.rect_frac, size);
        self.background_visible(bg) && x >= left && x <= right && y >= top && y <= bottom
    }

    /// Turning blinking on shows the button. Turning it off preserves its explicit display mode.
    fn set_blink(&mut self, control: Control, blinking: bool, now: u64) {
        if !blinking {
            self.blinking.remove(&control);
        } else if let std::collections::btree_map::Entry::Vacant(entry) = self.blinking.entry(control) {
            entry.insert(now);
            self.shown.insert(control, true);
        }
    }

    fn group_enabled(&self, group: u32) -> bool {
        self.groups.get(&group).copied().unwrap_or(!matches!(group, 2 | 8 | 9))
    }

    /// Whether a mod's button that is `shown` is on the screen: the panels go in a cinematic.
    pub(crate) fn button_visible(&self, ctl: &super::hud::ControlDef, shown: bool) -> bool {
        shown && self.group_enabled(ctl.group)
    }

    pub(crate) fn visible(&self, ctl: &super::hud::ControlDef) -> bool {
        if let Some(slot) = chat::slot(ctl.control) {
            return self.chat.lines[slot].expires > ee_base::plat_core::time::milliseconds64()
                && self.groups.get(&ctl.group).copied().unwrap_or(true);
        }
        if ctl.control == Control::Help {
            // The hover strip is inserted by HudScreen only while resting on a button.
            return false;
        }
        let own = self.shown.get(&ctl.control).copied().unwrap_or(ctl.default_visible);
        (own || self.drawn_by_its_button(ctl.control)) && self.group_enabled(ctl.group)
    }

    /// An improvement button draws its cost label with itself (`EEUICUpgradeButton::CopyData`), whatever the
    /// label's own mode: `Fill` hides the nine attribute labels and shows only the buttons, so a bound label is
    /// shown while its button is.
    fn drawn_by_its_button(&self, label: Control) -> bool {
        self.box_visuals
            .cost_labels
            .iter()
            .any(|(button, &bound)| bound == label && self.shown.get(button).copied().unwrap_or(false))
    }

    pub(crate) fn background_visible(&self, bg: &super::hud::BgDef) -> bool {
        self.backgrounds.get(&bg.id).copied().unwrap_or(bg.default_visible)
    }

    fn copy_command_sprites(&mut self, slot: Control, source: Control) {
        if matches!(slot, Control::Action(_)) && super::hud::command_sprite_source(source) {
            self.command_sprites.insert(slot, source);
        }
    }

    pub(crate) fn command_sprite(&self, slot: Control) -> Option<Control> {
        self.command_sprites.get(&slot).copied()
    }

    fn clear_commands(&mut self) {
        let faces = std::mem::take(&mut self.commands);
        let sprites = std::mem::take(&mut self.command_sprites);
        let targets = std::mem::take(&mut self.targets);
        self.previous_commands.get_or_insert_with(|| {
            let shown = self
                .shown
                .iter()
                .filter(|(control, _)| control.is_command())
                .map(|(&control, &shown)| (control, shown))
                .collect();
            Box::new(PreviousCommands { faces, sprites, targets, shown })
        });
        self.pressed_commands.clear();
        self.staged_counts.clear();
        self.staged_numbers.clear();
    }

    pub(super) fn draw_snapshot(&self) -> Self {
        let mut model = self.clone();
        if let Some(previous) = model.previous_commands.take() {
            model.commands = previous.faces;
            model.command_sprites = previous.sprites;
            model.targets = previous.targets;
            model.shown.retain(|control, _| !control.is_command());
            model.shown.extend(previous.shown);
        }
        model
    }

    fn bind_command(&mut self, slot: Control, target: CommandTarget) {
        if slot.is_command() {
            self.staged_counts.remove(&slot);
            self.targets.insert(slot, target);
            self.commands.insert(slot, CommandFace::default());
        }
    }

    pub(crate) fn command_input(&self, slot: Control) -> Option<(CommandTarget, u32)> {
        Some((*self.targets.get(&slot)?, self.command_refusals.get(&slot).copied().unwrap_or_default()))
    }

    pub(crate) fn fixture_command_center(&self, command: Command, probes: &[ee_iced::Probed]) -> Option<(f32, f32)> {
        use super::hud::COMMAND_KEYS;
        COMMAND_KEYS.iter().enumerate().find_map(|(index, key)| {
            let slot = Control::Action(index as u32);
            if self.command_input(slot)?.0 != CommandTarget::Command(command) {
                return None;
            }
            let point = probes.iter().find(|p| p.key == *key)?.bounds.center();
            Some((point.x, point.y))
        })
    }

    pub(crate) fn command_refused(&mut self, slot: Control, time: u32) {
        self.command_refusals.insert(slot, time);
    }

    fn publish_command(&mut self, slot: Control, target: CommandTarget, face: CommandFace) {
        if self.targets.get(&slot) == Some(&target) {
            // the count is the group's (staged until `finish_commands`), never the copy's
            let (queue_count, number) =
                self.commands.get(&slot).map_or((0, None), |face| (face.queue_count, face.number));
            self.commands.insert(slot, CommandFace { queue_count, number, ..face });
        }
    }

    fn command_key(&mut self, slot: Control, down: bool) -> bool {
        if down {
            if self.targets.contains_key(&slot) {
                self.pressed_commands.insert(slot);
            }
            false
        } else {
            self.pressed_commands.remove(&slot)
        }
    }

    fn research_technology(&self, slot: Control) -> Option<TechnologyId> {
        match self.targets.get(&slot) {
            Some(CommandTarget::Research(research)) => Some(research.technology),
            _ => None,
        }
    }

    /// Only a research slot counts what is queued.
    fn reset_queued(&mut self, slot: Control) {
        if self.research_technology(slot).is_some() {
            self.staged_counts.insert(slot, 0);
        }
    }

    fn add_queued(&mut self, slot: Control, count: i32) {
        if self.research_technology(slot).is_some() {
            self.staged_counts.insert(slot, self.queue_count(slot).wrapping_add(count));
        }
    }

    /// A command's queued count as the group last counted it, staged or published.
    fn queue_count(&self, slot: Control) -> i32 {
        self.staged_counts
            .get(&slot)
            .copied()
            .unwrap_or_else(|| self.commands.get(&slot).map_or(0, |face| face.queue_count))
    }

    /// The staged counts and any rebuilt command panel made visible together under the mailbox lock.
    fn finish_commands(&mut self) {
        self.previous_commands = None;
        for (slot, count) in std::mem::take(&mut self.staged_counts) {
            if let Some(face) = self.commands.get_mut(&slot) {
                face.queue_count = count;
                face.number = self.staged_numbers.get(&slot).copied();
            }
        }
        self.staged_numbers.clear();
    }

    fn set_dialog_portrait(&mut self, id: i64) {
        self.dialog_portrait = i32::try_from(id).ok().filter(|id| *id >= 0);
        self.shown.insert(Control::DialogPortrait, self.dialog_portrait.is_some());
    }

    pub(crate) fn command(&self, slot: Control) -> Option<CommandFace> {
        let icon_id = match slot {
            Control::DialogPortrait => self.dialog_portrait,
            Control::SavedGroup(group) => self.saved_groups[group as usize].icon_id,
            _ => return self.commands.get(&slot).copied(),
        };
        Some(CommandFace { icon_id, ..Default::default() })
    }

    pub(crate) fn set_label(&mut self, control: Control, text: String) {
        self.labels.insert(control, text);
    }

    pub(crate) fn label(&self, control: Control) -> Option<&str> {
        self.labels.get(&control).map(String::as_str)
    }

    #[cfg(not(test))]
    pub(crate) fn box_attribute(&self, control: BoxControl) -> Option<EEImprovementKind> {
        improvement_slot(Control::Box(control)).and_then(|slot| self.box_visuals.improvements[slot])
    }

    pub(crate) fn box_shown(&self, control: BoxControl) -> bool {
        self.shown.get(&Control::Box(control)).copied().unwrap_or(false)
    }

    pub(crate) fn write_box(&mut self, control: BoxControl, write: BoxWrite) {
        if matches!(control, BoxControl::Icon(at) | BoxControl::Label(at) if at >= Control::ICONS) {
            return;
        }
        let control = Control::Box(control);
        match write {
            BoxWrite::Reset => self.box_visuals = BoxVisuals::default(),
            BoxWrite::CostLabel(Some(label)) if label < Control::ICONS => {
                self.box_visuals.cost_labels.insert(control, Control::Box(BoxControl::Label(label)));
            }
            BoxWrite::CostLabel(_) => {
                self.box_visuals.cost_labels.remove(&control);
            }
            BoxWrite::Cost(text) => {
                if let Some(label) = self.box_visuals.cost_labels.get(&control) {
                    self.set_label(*label, text);
                }
            }
            BoxWrite::Improvement(id) => {
                if let Some(slot) = improvement_slot(control) {
                    self.box_visuals.improvements[slot] = Some(id);
                }
            }
            BoxWrite::Icon { pressed, cell } => self.set_attr_icon(control, pressed, cell),
            BoxWrite::Bar(update) => self.write_bar(control, update),
            BoxWrite::BarIcon(cell) => {
                self.box_visuals.bar_icons.insert(control, cell);
            }
            BoxWrite::BarColor(color) => {
                self.box_visuals.bar_colors.insert(control, color);
            }
            BoxWrite::Help(id) => {
                self.help_ids.insert(control, id);
            }
            BoxWrite::Visible(shown) => {
                self.shown.insert(control, shown);
            }
        }
    }

    fn write_bar(&mut self, control: Control, update: BarWrite) {
        let bar = self
            .box_visuals
            .bars
            .entry(control)
            .or_insert_with(|| StatusBarDetail { enabled: true, ..Default::default() });
        match update {
            BarWrite::Range(max) => bar.max = max,
            BarWrite::Value(value) => bar.cur = if value < 0 { 0 } else { value.min(bar.max) },
            BarWrite::Enabled(enabled) => bar.enabled = enabled,
            BarWrite::Line { top: true, text } => bar.value_top = text,
            BarWrite::Line { top: false, text } => bar.value_bottom = text,
        }
    }

    pub(crate) fn bar(&self, control: Control) -> Option<StatusBarDetail> {
        let mut detail = self.box_visuals.bars.get(&control)?.clone();
        self.bar_visuals(control, &mut detail);
        Some(detail)
    }

    /// The status box can change an icon or colour independently of a value write.
    fn bar_visuals(&self, control: Control, detail: &mut StatusBarDetail) {
        detail.icon_index = self.box_visuals.bar_icons.get(&control).copied();
        detail.color_code = self.box_visuals.bar_colors.get(&control).copied().unwrap_or(DEFAULT_BAR_COLOR);
    }

    pub(crate) fn bar_line_changed(&self, bar: BoxBar, top: bool, text: &[u8]) -> bool {
        let Some(bar) = self.box_visuals.bars.get(&Control::Box(BoxControl::Bar(bar))) else { return true };
        let held = if top { &bar.value_top } else { &bar.value_bottom };
        held.as_bytes() != text
    }

    pub(crate) fn improvement(&self, control: Control) -> Option<Improvement> {
        let slot = improvement_slot(control)?;
        if self.box_visuals.bars.get(&control).is_some_and(|bar| !bar.enabled) {
            return None;
        }
        let attribute = self.box_visuals.improvements[slot]?;
        Some(Improvement { attribute, last_message: self.refusal_times[slot] })
    }

    pub(crate) fn record_refusal(&mut self, control: Control, time: u32) {
        if let Some(slot) = improvement_slot(control) {
            self.refusal_times[slot] = time;
        }
    }

    /// Improvement button `control`'s `(normal, pressed)` icons.
    pub(crate) fn attr_icons(&self, control: Control) -> (Option<usize>, Option<usize>) {
        self.box_visuals.attr_icons.get(&control).copied().unwrap_or((None, None))
    }

    /// The status box set an improvement button's icon (`pressed`: its pressed face).
    pub(crate) fn set_attr_icon(&mut self, control: Control, pressed: bool, icon: usize) {
        let entry = self.box_visuals.attr_icons.entry(control).or_insert((None, None));
        if pressed {
            entry.1 = Some(icon);
        } else {
            entry.0 = Some(icon);
        }
    }
}

#[cfg(test)]
#[path = "hud_model_tests.rs"]
mod tests;
