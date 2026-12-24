//! The in-game HUD's model (form 11), read by the iced HUD (`bridge::hud::LiveHudHost`).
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

use crate::hud::main_form::{ControlGroup, UnitMenu};
use crate::hud::status_box::{BoxBar, BoxControl};
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::TechnologyId;
use std::collections::BTreeMap;

use super::hud::{CommandFace, PortraitFace, StatusBarDetail, UnitIconBarSnapshot};
use crate::hud::command_panel::Command;
use crate::hud::status_button::CommandTarget;

/// The status box's bars, icons and colours, cleared on a selection change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoxVisuals {
    /// Final range, value labels and enabled flag after the status box writes the bar.
    bars: BTreeMap<u32, StatusBarDetail>,
    /// Bar control (`30, 31, 50, 51`) -> unit-improvement icon index (`0..50`).
    pub(crate) bar_icons: BTreeMap<u32, usize>,
    /// Bar control -> bar colour code (`1` blue, `2` yellow, `3` green).
    pub(crate) bar_colors: BTreeMap<u32, u8>,
    /// The cost label bound to an improvement button for this selection.
    cost_labels: BTreeMap<u32, u32>,
    /// Current selection's improvement IDs, independent of the two sprite indices.
    improvements: [Option<EEImprovementKind>; IMPROVEMENT_COUNT],
    /// Improvement button (`69..=77`) -> `(normal icon, pressed icon)`.
    pub(crate) attr_icons: BTreeMap<u32, (Option<usize>, Option<usize>)>,
}

/// The last complete command panel while `ShowCommands` hides, rebinds and shows the buttons one by one.
/// Input uses the new bindings immediately. The next draw keeps the old panel until the faces are ready.
#[derive(Clone, Debug, PartialEq)]
struct PreviousCommands {
    faces: BTreeMap<u32, CommandFace>,
    sprites: BTreeMap<u32, u32>,
    targets: BTreeMap<u32, CommandTarget>,
    shown: BTreeMap<u32, bool>,
}

/// The HUD's model (see the module).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HudModel {
    pub(crate) command_drag: crate::input::command_units::gesture::Gesture,
    pub(crate) selection: crate::editor::editor_object::selection::Selection,
    /// Line zero by form slot. A missing entry uses the database initial value. An empty line is an explicit clear.
    labels: BTreeMap<u32, String>,
    /// F11 cycles through no clock, game time and FPS.
    clock_mode: crate::hud::main_form::ClockMode,
    pub(crate) blinking: BTreeMap<u32, u64>,
    pub(crate) player_colors: BTreeMap<u32, [f32; 3]>,
    pub(crate) covering_rects: Vec<[f32; 4]>,
    /// Bar help changes independently of the selection's icons and persists until the next write.
    pub(crate) help_ids: BTreeMap<u32, u32>,
    /// Visibility changes made after the form was loaded. Groups gate, but never erase, a control's own mode.
    shown: BTreeMap<u32, bool>,
    pub(super) groups: BTreeMap<u32, bool>,
    backgrounds: BTreeMap<u32, bool>,
    commands: BTreeMap<u32, CommandFace>,
    command_sprites: BTreeMap<u32, u32>,
    targets: BTreeMap<u32, CommandTarget>,
    previous_commands: Option<Box<PreviousCommands>>,
    pressed_commands: std::collections::BTreeSet<u32>,
    command_refusals: BTreeMap<u32, u32>,
    /// The research buttons' queued counts as the group's `Update` recounts them (every count reset, then each run
    /// added), published with the command faces at the end of the same frame's work: the HUD, which reads the model
    /// at any time from the UI thread, never sees the counts between the reset and the adds.
    staged_counts: BTreeMap<u32, i32>,
    /// The mods' numbers for the buttons, in the place of their counts.
    staged_numbers: BTreeMap<u32, i32>,
    /// Occupancy as of the latest refresh, hotkey or HUD click.
    pub(crate) saved_groups: [crate::menu::shells_saved::SavedGroup; super::hud::CTL_CONTROL_GROUP_COUNT],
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
pub(crate) fn record_blink(index: u32, blinking: bool) {
    let now = ee_base::plat_core::time::milliseconds64();
    super::mailbox::mailbox(|m| m.hud.set_blink(index, blinking, now));
}

pub(crate) fn record_visible(index: u32, shown: bool) {
    super::mailbox::mailbox(|m| m.hud.shown.insert(index, shown));
}

pub(crate) fn record_group(group: ControlGroup, enabled: bool) {
    super::mailbox::mailbox(|m| m.hud.groups.insert(group as u32, enabled));
}

#[cfg(not(test))]
pub(crate) fn group_enabled(group: ControlGroup) -> bool {
    super::mailbox::mailbox(|m| m.hud.group_enabled(group as u32))
}

pub(crate) fn record_background(id: u32, shown: bool) {
    super::mailbox::mailbox(|m| m.hud.backgrounds.insert(id, shown));
}

pub(crate) fn close_menu(menu: UnitMenu) {
    record_group(menu.controls(), false);
    record_background(menu.background(), false);
}

/// The box's controls differ from both the form indices and the order in which the panel binds them.
pub(crate) fn box_index(control: BoxControl) -> Option<u32> {
    use super::hud::*;
    match control {
        BoxControl::Icon(i) => (i < CTL_UPGRADE_COUNT as u32).then_some(CTL_UPGRADE_FIRST + i),
        BoxControl::Label(i) => (i < CTL_STAT_COUNT as u32).then_some(CTL_STAT_FIRST + i),
        BoxControl::Bar(bar) => Some(bar_index(bar)),
        BoxControl::Portrait => Some(CTL_PORTRAIT),
        BoxControl::Name => Some(CTL_UNIT_NAME),
        BoxControl::Civilization => Some(CTL_CIV_NAME),
        BoxControl::ArmorTitle => Some(CTL_ARMOR_TITLE),
    }
}

pub(crate) fn bar_index(bar: BoxBar) -> u32 {
    match bar {
        BoxBar::HitPoints => 30,
        BoxBar::Middle => 31,
        BoxBar::Third => 51,
        BoxBar::Fourth => 50,
    }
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
const IMPROVEMENT_COUNT: usize = super::hud::CTL_UPGRADE_COUNT + 4;
fn improvement_slot(index: u32) -> Option<usize> {
    use super::hud::{status_bar_slot, CTL_UPGRADE_COUNT, CTL_UPGRADE_FIRST};
    if let Some(slot) = status_bar_slot(index) {
        return Some(CTL_UPGRADE_COUNT + slot);
    }
    let slot = index.checked_sub(CTL_UPGRADE_FIRST)? as usize;
    (slot < CTL_UPGRADE_COUNT).then_some(slot)
}

/// The colour code a bar has before the status box set one (green).
const DEFAULT_BAR_COLOR: u8 = 3;

/// The editor owns its separate status box labels. Form 11 has both unit and civilization names.
pub(crate) fn box_label_index(form_id: u32, control: BoxControl) -> Option<u32> {
    if form_id != super::hud::FORM_MAIN_GAME {
        return None;
    }
    box_index(control).filter(|&index| status_label(index))
}

pub(crate) fn status_label(index: u32) -> bool {
    use super::hud::{CTL_ARMOR_TITLE, CTL_CIV_NAME, CTL_STAT_FIRST, CTL_UNIT_NAME};
    matches!(index, CTL_STAT_FIRST..=CTL_ARMOR_TITLE | CTL_UNIT_NAME | CTL_CIV_NAME)
}

#[cfg(not(test))]
pub(crate) fn record_player_color(index: u32, rgb: [f32; 3]) {
    super::mailbox::mailbox(|m| m.hud.player_colors.insert(index, rgb));
}

pub(crate) fn has_control(index: u32) -> bool {
    #[cfg(not(test))]
    let db = Some(layout());
    #[cfg(test)]
    let db = super::mailbox::mailbox(|m| m.hud_db.clone());
    db.is_some_and(|db| db.controls.iter().any(|c| c.index == index))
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

pub(crate) fn owns_control(index: u32) -> bool {
    // Unused statistics, the developer lists and hidden debug overlays have no runtime widgets.
    matches!(
        index,
        super::hud::CTL_COMMAND_UNITS
            | super::hud::CTL_SELECT_UNITS
            | super::hud::CTL_MINIMAP
            | super::hud::CTL_ERROR_LOG
            | 95..=99 | 224 | 254
    ) || matches!(
        index,
        super::hud::CTL_DIALOG_PORTRAIT | super::hud::CTL_DIALOG_MESSAGE | super::hud::CTL_UNIT_ICON_BAR
    ) || chat::slot(index).is_some()
        || fixed_label(index)
        || super::hud::fits_text(index)
        || super::hud::is_lag_icon(index)
        || super::hud::model_button(index)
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
    super::mailbox::mailbox(|m| !m.hud.shown.get(&super::hud::CTL_CANCEL_UI_MODE).copied().unwrap_or(false))
}

/// Resource counters, population, epoch and status labels have fixed bounds.
pub(crate) fn fixed_label(index: u32) -> bool {
    use super::hud::{CTL_FOOD, CTL_POPULATION, CTL_TITLE};
    matches!(index, CTL_FOOD..=11 | CTL_POPULATION | CTL_TITLE) || status_label(index)
}

/// RefreshStatus compares the last rendered counter before writing. All counters start at zero.
pub(crate) fn resource_count(index: u32) -> i32 {
    super::mailbox::mailbox(|m| m.hud.label(index).and_then(|s| s.parse().ok()).unwrap_or_default())
}

pub(crate) fn label_changed(index: u32, text: &[u8]) -> bool {
    super::mailbox::mailbox(|m| m.hud.label(index).unwrap_or_default().as_bytes() != text)
}

/// The writer knows the form slot. A control's index can differ.
pub(crate) fn record_label(index: u32, line: &[u8]) {
    let text = String::from_utf8_lossy(line).into_owned();
    super::mailbox::mailbox(|m| m.hud.set_label(index, text));
}

/// The form table has separate ranges for actions and research. Other buttons have different records.
pub(crate) fn command_slot(form: u32, index: u32) -> Option<u32> {
    use super::hud::{CTL_ACTION_COUNT, CTL_ACTION_FIRST, FORM_MAIN_GAME};
    let action = (CTL_ACTION_FIRST..CTL_ACTION_FIRST + CTL_ACTION_COUNT as u32).contains(&index);
    (form == FORM_MAIN_GAME && (action || (110..=205).contains(&index))).then_some(index)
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
pub(crate) fn copy_command_sprites(slot: u32, source: u32) {
    super::mailbox::mailbox(|m| m.hud.copy_command_sprites(slot, source));
}

/// ShowCommands releases the old buttons before binding the selection's commands.
pub(crate) fn clear_commands() {
    super::mailbox::mailbox(|m| m.hud.clear_commands());
}

/// Bind on ShowCommands, before the first frame's work. A copied icon alone cannot identify its action.
pub(crate) fn bind_command(slot: u32, target: CommandTarget) {
    super::mailbox::mailbox(|m| m.hud.bind_command(slot, target));
}

#[cfg(not(test))]
pub(crate) fn command_snapshot() -> Vec<(u32, CommandTarget, CommandFace)> {
    super::mailbox::mailbox(|m| {
        let face =
            |slot| CommandFace { queue_count: m.hud.queue_count(slot), ..m.hud.command(slot).unwrap_or_default() };
        m.hud.targets.iter().map(|(&slot, &target)| (slot, target, face(slot))).collect()
    })
}

#[cfg(not(test))]
pub(crate) fn publish_commands(commands: Vec<(u32, CommandTarget, CommandFace)>) {
    super::mailbox::mailbox(|m| {
        for (slot, target, face) in commands {
            m.hud.publish_command(slot, target, face);
        }
        m.hud.finish_commands();
    });
}

/// The technology a slot researches, `None` for a command.
pub(crate) fn research_technology(slot: u32) -> Option<TechnologyId> {
    super::mailbox::mailbox(|m| m.hud.research_technology(slot))
}

pub(crate) fn reset_queued(slot: u32) {
    super::mailbox::mailbox(|m| m.hud.reset_queued(slot));
}

pub(crate) fn add_queued(slot: u32, count: i32) {
    super::mailbox::mailbox(|m| m.hud.add_queued(slot, count));
}

/// The queued count of a slot as counted so far.
#[cfg(not(test))]
pub(crate) fn queued(slot: u32) -> i32 {
    super::mailbox::mailbox(|m| m.hud.queue_count(slot))
}

#[cfg(not(test))]
pub(crate) fn number_command(slot: u32, number: i32) {
    super::mailbox::mailbox(|m| m.hud.staged_numbers.insert(slot, number));
}

/// Whether any button is laid out for the shown unit.
#[cfg(not(test))]
pub(crate) fn has_commands() -> bool {
    super::mailbox::mailbox(|m| !m.hud.targets.is_empty())
}

/// Key releases for a different selection must not invoke its new command.
pub(crate) fn command_hot_key(slot: u32, down: bool) -> bool {
    super::mailbox::mailbox(|m| m.hud.command_key(slot, down))
}

#[cfg(not(test))]
pub(crate) fn dispatch_command(control: u32, right_button: bool, shift: bool, sim_world: &mut ee_sim::World) {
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

/// Form 11 fills the window and uses inclusive right and bottom edges.
pub(super) fn form_size() -> (f32, f32) {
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
        .find(|c| c.index == super::hud::CTL_UNIT_ICON_BAR)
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
        let Some(bg) = db.backgrounds.iter().find(|bg| bg.id == super::hud::BG_UNIT_INFO_TRANSLUCENT) else {
            return false;
        };
        let [left, top, right, bottom] = super::hud::layout_pixels(bg.rect_frac, size);
        self.background_visible(bg) && x >= left && x <= right && y >= top && y <= bottom
    }

    /// Turning blinking on shows the button. Turning it off preserves its explicit display mode.
    fn set_blink(&mut self, index: u32, blinking: bool, now: u64) {
        if !blinking {
            self.blinking.remove(&index);
        } else if let std::collections::btree_map::Entry::Vacant(entry) = self.blinking.entry(index) {
            entry.insert(now);
            self.shown.insert(index, true);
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
        if let Some(slot) = chat::slot(ctl.index) {
            return self.chat.lines[slot].expires > ee_base::plat_core::time::milliseconds64()
                && self.groups.get(&ctl.group).copied().unwrap_or(true);
        }
        if ctl.index == super::hud::CTL_HELP_INFO {
            // The hover strip is inserted by HudScreen only while resting on a button.
            return false;
        }
        let own = self.shown.get(&ctl.index).copied().unwrap_or(ctl.default_visible);
        (own || self.drawn_by_its_button(ctl.index)) && self.group_enabled(ctl.group)
    }

    /// An improvement button draws its cost label with itself (`EEUICUpgradeButton::CopyData`), whatever the
    /// label's own mode: `Fill` hides the nine attribute labels and shows only the buttons, so a bound label is
    /// shown while its button is.
    fn drawn_by_its_button(&self, label: u32) -> bool {
        self.box_visuals
            .cost_labels
            .iter()
            .any(|(button, &bound)| bound == label && self.shown.get(button).copied().unwrap_or(false))
    }

    pub(crate) fn background_visible(&self, bg: &super::hud::BgDef) -> bool {
        self.backgrounds.get(&bg.id).copied().unwrap_or(bg.default_visible)
    }

    fn copy_command_sprites(&mut self, slot: u32, source: u32) {
        use super::hud::{command_sprite_source, CTL_ACTION_COUNT, CTL_ACTION_FIRST};
        if (CTL_ACTION_FIRST..CTL_ACTION_FIRST + CTL_ACTION_COUNT as u32).contains(&slot)
            && command_sprite_source(source)
        {
            self.command_sprites.insert(slot, source);
        }
    }

    pub(crate) fn command_sprite(&self, slot: u32) -> Option<u32> {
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
                .filter_map(|(&index, &shown)| {
                    command_slot(super::hud::FORM_MAIN_GAME, index).map(|slot| (slot, shown))
                })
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
            model.shown.retain(|&index, _| command_slot(super::hud::FORM_MAIN_GAME, index).is_none());
            model.shown.extend(previous.shown);
        }
        model
    }

    fn bind_command(&mut self, slot: u32, target: CommandTarget) {
        if let Some(slot) = command_slot(super::hud::FORM_MAIN_GAME, slot) {
            self.staged_counts.remove(&slot);
            self.targets.insert(slot, target);
            self.commands.insert(slot, CommandFace::default());
        }
    }

    pub(crate) fn command_input(&self, slot: u32) -> Option<(CommandTarget, u32)> {
        Some((*self.targets.get(&slot)?, self.command_refusals.get(&slot).copied().unwrap_or_default()))
    }

    pub(crate) fn fixture_command_center(&self, button: u32, probes: &[ee_iced::Probed]) -> Option<(f32, f32)> {
        use super::hud::{COMMAND_SLOT_KEYS, CTL_ACTION_FIRST};
        COMMAND_SLOT_KEYS.iter().enumerate().find_map(|(index, key)| {
            let slot = CTL_ACTION_FIRST + index as u32;
            if self.command_input(slot)?.0 != CommandTarget::Command(Command::from_button(button)) {
                return None;
            }
            let point = probes.iter().find(|p| p.key == *key)?.bounds.center();
            Some((point.x, point.y))
        })
    }

    pub(crate) fn command_refused(&mut self, slot: u32, time: u32) {
        self.command_refusals.insert(slot, time);
    }

    fn publish_command(&mut self, slot: u32, target: CommandTarget, face: CommandFace) {
        if self.targets.get(&slot) == Some(&target) {
            // the count is the group's (staged until `finish_commands`), never the copy's
            let (queue_count, number) =
                self.commands.get(&slot).map_or((0, None), |face| (face.queue_count, face.number));
            self.commands.insert(slot, CommandFace { queue_count, number, ..face });
        }
    }

    fn command_key(&mut self, slot: u32, down: bool) -> bool {
        if down {
            if self.targets.contains_key(&slot) {
                self.pressed_commands.insert(slot);
            }
            false
        } else {
            self.pressed_commands.remove(&slot)
        }
    }

    fn research_technology(&self, slot: u32) -> Option<TechnologyId> {
        match self.targets.get(&slot) {
            Some(CommandTarget::Research(research)) => Some(research.technology),
            _ => None,
        }
    }

    /// Only a research slot counts what is queued.
    fn reset_queued(&mut self, slot: u32) {
        if self.research_technology(slot).is_some() {
            self.staged_counts.insert(slot, 0);
        }
    }

    fn add_queued(&mut self, slot: u32, count: i32) {
        if self.research_technology(slot).is_some() {
            self.staged_counts.insert(slot, self.queue_count(slot).wrapping_add(count));
        }
    }

    /// A command's queued count as the group last counted it, staged or published.
    fn queue_count(&self, slot: u32) -> i32 {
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
        self.shown.insert(super::hud::CTL_DIALOG_PORTRAIT, self.dialog_portrait.is_some());
    }

    pub(crate) fn command(&self, slot: u32) -> Option<CommandFace> {
        if slot == super::hud::CTL_DIALOG_PORTRAIT {
            return Some(CommandFace { icon_id: self.dialog_portrait, ..Default::default() });
        }
        if let Some(group) =
            slot.checked_sub(super::hud::CTL_CONTROL_GROUP_FIRST).and_then(|g| self.saved_groups.get(g as usize))
        {
            return Some(CommandFace { icon_id: group.icon_id, ..Default::default() });
        }
        self.commands.get(&slot).copied()
    }

    pub(crate) fn set_label(&mut self, index: u32, text: String) {
        self.labels.insert(index, text);
    }

    pub(crate) fn label(&self, index: u32) -> Option<&str> {
        self.labels.get(&index).map(String::as_str)
    }

    #[cfg(not(test))]
    pub(crate) fn box_attribute(&self, index: u32) -> Option<EEImprovementKind> {
        improvement_slot(index).and_then(|slot| self.box_visuals.improvements[slot])
    }

    pub(crate) fn box_shown(&self, index: u32) -> bool {
        self.shown.get(&index).copied().unwrap_or(false)
    }

    pub(crate) fn write_box(&mut self, form: u32, control: BoxControl, write: BoxWrite) {
        if form != super::hud::FORM_MAIN_GAME {
            return;
        }
        let Some(index) = box_index(control) else { return };
        match write {
            BoxWrite::Reset => self.box_visuals = BoxVisuals::default(),
            BoxWrite::CostLabel(label) => {
                let label = label.and_then(|label| box_label_index(form, BoxControl::Label(label)));
                if let Some(label) = label {
                    self.box_visuals.cost_labels.insert(index, label);
                } else {
                    self.box_visuals.cost_labels.remove(&index);
                }
            }
            BoxWrite::Cost(text) => {
                if let Some(label) = self.box_visuals.cost_labels.get(&index) {
                    self.set_label(*label, text);
                }
            }
            BoxWrite::Improvement(id) => {
                if let Some(binding) = self.improvement_slot_mut(form, control) {
                    *binding = Some(id);
                }
            }
            BoxWrite::Icon { pressed, cell } => self.set_attr_icon(index, pressed, cell),
            BoxWrite::Bar(update) => self.write_bar(index, update),
            BoxWrite::BarIcon(cell) => {
                self.box_visuals.bar_icons.insert(index, cell);
            }
            BoxWrite::BarColor(color) => {
                self.box_visuals.bar_colors.insert(index, color);
            }
            BoxWrite::Help(id) => {
                self.help_ids.insert(index, id);
            }
            BoxWrite::Visible(shown) => {
                self.shown.insert(index, shown);
            }
        }
    }

    fn write_bar(&mut self, control: u32, update: BarWrite) {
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

    pub(crate) fn bar(&self, control: u32) -> Option<StatusBarDetail> {
        let mut detail = self.box_visuals.bars.get(&control)?.clone();
        self.bar_visuals(control, &mut detail);
        Some(detail)
    }

    /// The status box can change an icon or colour independently of a value write.
    fn bar_visuals(&self, control: u32, detail: &mut StatusBarDetail) {
        detail.icon_index = self.box_visuals.bar_icons.get(&control).copied();
        detail.color_code = self.box_visuals.bar_colors.get(&control).copied().unwrap_or(DEFAULT_BAR_COLOR);
    }

    pub(crate) fn bar_line_changed(&self, control: u32, top: bool, text: &[u8]) -> bool {
        let Some(bar) = self.box_visuals.bars.get(&control) else { return true };
        let held = if top { &bar.value_top } else { &bar.value_bottom };
        held.as_bytes() != text
    }

    fn improvement_slot_mut(&mut self, form: u32, control: BoxControl) -> Option<&mut Option<EEImprovementKind>> {
        if form != super::hud::FORM_MAIN_GAME {
            return None;
        }
        self.box_visuals.improvements.get_mut(improvement_slot(box_index(control)?)?)
    }

    pub(crate) fn improvement(&self, control: u32) -> Option<Improvement> {
        let slot = improvement_slot(control)?;
        if self.box_visuals.bars.get(&control).is_some_and(|bar| !bar.enabled) {
            return None;
        }
        let attribute = self.box_visuals.improvements[slot]?;
        Some(Improvement { attribute, last_message: self.refusal_times[slot] })
    }

    pub(crate) fn record_refusal(&mut self, control: u32, time: u32) {
        if let Some(slot) = improvement_slot(control) {
            self.refusal_times[slot] = time;
        }
    }

    /// Improvement button `control`'s `(normal, pressed)` icons.
    pub(crate) fn attr_icons(&self, control: u32) -> (Option<usize>, Option<usize>) {
        self.box_visuals.attr_icons.get(&control).copied().unwrap_or((None, None))
    }

    /// The status box set an improvement button's icon (`pressed`: its pressed face).
    pub(crate) fn set_attr_icon(&mut self, control: u32, pressed: bool, icon: usize) {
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
