//! The scenario editor's main form whole in Rust (`EEUIFScenarioEditor`, once `Scenario Editor/EEUIFScenarioEditor.cpp`
//! 0x19cc39..0x1a0315): its constructor (the edge scroll, the backgrounds, the mini
//! map, the player combo box, the load status and help label, the brush group, the seven tab groups,
//! the toolbar and viewport model, the camera's events and the hot keys), the destructor, the
//! tabs (`SelectTab`, `LeaveTab`, the full view), `Open`, `CopyData`, `UpdateKeyboard`,
//! `UpdateMouse`, the load thread's posts, the selection (`SelectUnit`, `DeselectUnit`, `DeselectFirstUnit`,
//! `ClearSelection`), `SetGameView`, `SetLoadText`, and the trigger-only save's report (Ctrl+S, once
//! `EEUIESaveScenarioTriggersOnly`) over the scenario's records.
//!
//! The UI thread updates the editor model and graphics reads snapshots. The
//! selection stores unit ids resolved by the host on each read. Host calls can
//! synchronously change tabs, so release model locks before calling out.

use crate::editor::editor_events::QuickFile;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use ee_sim::scenario::fields::{
    EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields, EeScenarioTConditionWrapper,
    EeScenarioTEffectWrapper, EeScenarioTriggerFields,
};

use ee_sim::scenario::lists::ScenarioElementKind;
use ee_sim::scenario::store::{ScenarioElement, ScenarioLists};

// ---- Editor handles and model fields

pub const EE_SCREENS_SEFM_EDGE_SCROLL: u32 = 1;
pub(crate) const MINIMAP_INDEX: u32 = 0;
pub(crate) const MINIMAP_ID: u32 = 8;
pub(crate) const PLAYER_INDEX: u32 = 1;
pub(crate) const PLAYER_ID: u32 = 0x149;
/// Script row and ID of the status text that used to be a label.
pub(crate) const STATUS_INDEX: u32 = 2;
pub(crate) const STATUS_ID: u32 = 9;
pub(crate) const HELP_INDEX: u32 = 3;
pub(crate) const HELP_ID: u32 = 0x10;
/// The tab groups, by group (`kEditorTab*`): 12 .. 18.
pub const EE_SCREENS_SEFM_GROUP: u32 = 12;
pub const EE_SCREENS_SEFM_ZOOM_IN_EVENT: u32 = 36;
pub const EE_SCREENS_SEFM_ZOOM_OUT_EVENT: u32 = 37;
pub const EE_SCREENS_SEFM_REVOLVE_EVENT: u32 = 38;
pub const EE_SCREENS_SEFM_ROTATE_EVENT: u32 = 39;
pub const EE_SCREENS_SEFM_DISABLE_MOUSE_EVENT: u32 = 40;
pub const EE_SCREENS_SEFM_ENABLE_MOUSE_EVENT: u32 = 41;
pub const EE_SCREENS_SEFM_LOAD_THREAD: u32 = 43;
pub const EE_SCREENS_SEFM_CURRENT_TAB: u32 = 44;
pub const EE_SCREENS_SEFM_ENTITY_GROUP: u32 = 45;
pub const EE_SCREENS_SEFM_NUM_CARGO_UNITS: u32 = 46;
pub const EE_SCREENS_SEFM_ENTITY_GROUP_ENABLED: u32 = 47;
pub const EE_SCREENS_SEFM_B2B1: u32 = 48;
pub const EE_SCREENS_SEFM_B2B2: u32 = 49;
pub const EE_SCREENS_SEFM_SWITCHING: u32 = 50;
pub const EE_SCREENS_SEFM_SUSPENDED: u32 = 51;
pub const EE_SCREENS_SEFM_UI_HIDDEN: u32 = 52;
pub const EE_SCREENS_SEFM_WAS_UI_HIDDEN: u32 = 53;
pub const EE_SCREENS_SEFM_EXIT_AFTER_SAVE: u32 = 54;
/// The view rectangle saved by `Open` (left, top, right, bottom as `f32` bits): 55 .. 58.
pub const EE_SCREENS_SEFM_SAVED_VIEW: u32 = 55;
/// The bottom panel's rectangle (`mR1F0`, set by `CreateBackground`; `f32` bits): 59 .. 62.
pub const EE_SCREENS_SEFM_PANEL: u32 = 59;
const HANDLE_SLOTS: usize = EE_SCREENS_SEFM_CURRENT_TAB as usize;

mod hover;
mod model;
pub(crate) mod registry;
pub(crate) mod stage;
pub(crate) use model::{EditorBrush, EditorModel, SharedEditorModel};

/// Operations on the active editor. Only the selection and load operations
/// carry a handle. View changes always carry their rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FormCommand {
    Exit { test: bool },
    StoreGroup,
    ResumeGroup,
    PostLoad(usize),
    Select(usize),
    Deselect(usize),
    DeselectFirst,
    ClearSelection,
    SetView { rectangle: [f32; 4], hidden: bool },
}

/// `<NONE>`, the music file name the constructor gives the form.
pub const EE_SCREENS_SEFM_IDS_SE_MAP_NONE: u32 = 20009;

/// What the form asks of a tab group. Each tab answers the ones its class overrode (`editor_groups.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GroupCall {
    Update,
    Leave,
    Disable,
    Load,
    Enter,
    Store,
    Enable,
    MouseMove([f32; 2]),
    UpdateKeys,
}

/// What the form posts to its load thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadPost {
    /// The editor left and closed.
    Quit,
    /// The scenario tested, from the editor or from the game.
    TestFromEditor,
    TestFromGame,
    /// A UI event to post once the editor has suspended.
    Event(usize),
    /// A loaded object to show.
    LoadedObject(usize),
}

/// The keys the form reads or binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorKey {
    Semicolon,
    Slash,
    T,
    Shift,
    Alt,
    /// `1` to `8`.
    Digit(u8),
    RBracket,
    LBracket,
    Grave,
    Home,
    S,
    L,
    Tab,
    D,
    Control,
}

/// A key as the keyboard has it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyState {
    pub just_pressed: bool,
    pub held: bool,
}

/// One editor tab (0x4c46d0): its group, its order along the bottom, its help string, the normal and pressed corners
/// in the button texture, its control group, whether it is a full view and whether it paints with the brush.
#[derive(Clone, Copy, Debug)]
pub struct EditorTab {
    pub group: u32,
    pub order: u32,
    pub help: u32,
    pub normal: [f32; 2],
    pub pressed: [f32; 2],
    pub flag: u32,
    pub full_view: bool,
    pub brush: bool,
}

const fn tab(
    group: u32,
    help: u32,
    normal: [f32; 2],
    pressed: [f32; 2],
    flag: u32,
    full_view: bool,
    brush: bool,
) -> EditorTab {
    EditorTab { group, order: group, help, normal, pressed, flag, full_view, brush }
}

/// `sEditorTabs` (0x4c46d0): map, elevation, terrain, units, triggers, players, instructions.
pub const EDITOR_TABS: [EditorTab; 7] = [
    tab(0, 0x213a, [0.0, 50.0], [32.0, 50.0], 1, false, false),
    tab(1, 0x213b, [128.0, 50.0], [160.0, 50.0], 2, false, true),
    tab(2, 0x213c, [64.0, 50.0], [96.0, 50.0], 3, false, true),
    tab(3, 0x213d, [0.0, 82.0], [32.0, 82.0], 6, false, false),
    tab(4, 0x213e, [192.0, 50.0], [224.0, 50.0], 14, false, false),
    tab(5, 0x1b61, [64.0, 82.0], [96.0, 82.0], 4, true, false),
    tab(6, 0x2143, [128.0, 82.0], [160.0, 82.0], 7, true, false),
];

/// One tool bar button (0x4c47b0): its id, its location, the normal and pressed corners, its help string.
#[derive(Clone, Copy, Debug)]
pub struct ToolbarButton {
    pub id: u32,
    pub x: u32,
    pub y: u32,
    pub normal: [u32; 2],
    pub pressed: [u32; 2],
    pub help: u32,
}

const fn tool(id: u32, x: u32, normal: [u32; 2], pressed: [u32; 2], help: u32) -> ToolbarButton {
    ToolbarButton { id, x, y: 0x2e0, normal, pressed, help }
}

/// `sToolbarButtons`: quick load, quick save, save, load, test, exit.
pub const TOOLBAR_BUTTONS: [ToolbarButton; 6] = [
    tool(0xc, 0x287, [0x80, 0x72], [0xa0, 0x72], 0x2140),
    tool(0xd, 0x2aa, [0x00, 0xc4], [0x20, 0xc4], 0x2141),
    tool(0xb, 0x2cd, [0x40, 0x72], [0x60, 0x72], 0x1b59),
    tool(0xa, 0x2f0, [0x00, 0x72], [0x20, 0x72], 0x1b58),
    tool(0xe, 0x313, [0x40, 0xc4], [0x60, 0xc4], 0x2142),
    tool(0xf, 0x336, [0x80, 0xc4], [0xa0, 0xc4], 0x213f),
];

pub(crate) const TOOLBAR_QUICK_LOAD: u32 = 12;
pub(crate) const TOOLBAR_QUICK_SAVE: u32 = 13;
pub(crate) const TOOLBAR_ROWS: u32 = EDITOR_TABS.len() as u32 + TOOLBAR_BUTTONS.len() as u32 + 2;
pub(crate) const CIV_LEFT: u32 = 307;
pub(crate) const TAB_BASE: u32 = 220;
pub(crate) const HIDE_UI: u32 = crate::editor::editor_ids::EE_SCREENS_SE_SCENARIO_EDITOR_HIDE_UI_CHECK_BOX as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolbarRow {
    Tab(usize),
    CivBuilder,
    Button(usize),
    HideUi,
}

impl ToolbarRow {
    pub(crate) fn at(start: u32, index: u32) -> Option<Self> {
        let offset = index.checked_sub(start)? as usize;
        let tabs = EDITOR_TABS.len();
        Some(match offset {
            i if i < tabs => Self::Tab(i),
            i if i == tabs => Self::CivBuilder,
            i if i < tabs + 1 + TOOLBAR_BUTTONS.len() => Self::Button(i - tabs - 1),
            i if i == tabs + 1 + TOOLBAR_BUTTONS.len() => Self::HideUi,
            _ => return None,
        })
    }

    pub(crate) fn id(self) -> u32 {
        match self {
            Self::Tab(i) => TAB_BASE + i as u32,
            Self::CivBuilder => CIV_BUILDER_ID,
            Self::Button(i) => TOOLBAR_BUTTONS[i].id,
            Self::HideUi => HIDE_UI,
        }
    }

    pub(crate) fn visible(self, state: &EditorModel) -> bool {
        self != Self::HideUi || state.current_tab == 4
    }
}

/// The mini map's size and the screen height (0x444f88, 0x44507c).
pub(crate) const MINIMAP_SIZE: f32 = 169.84;
pub(crate) const MINIMAP_BORDER: f32 = 3.0;
pub(crate) const MINIMAP_RECT: [f32; 4] =
    [1024.0 - MINIMAP_SIZE, SCREEN_HEIGHT - MINIMAP_SIZE, 1023.0, SCREEN_HEIGHT - 1.0];
const SCREEN_HEIGHT: f32 = 768.0;
/// The bottom panel (`CreateBackground`).
pub const PANEL: [f32; 4] = [0.0, 606.0, 1023.0, 767.0];

/// The editor's width: the game window's (logical) width, at least the original's 1024 (issue #8). The original laid
/// the editor out for a 1024 x 768 screen; on a wider window its controls keep their places on the left while the
/// game view, the bottom panels and the paint areas reach the right edge (else that strip kept whatever was drawn
/// there before: the loading screen). The unit tests' hosts are 1024 wide.
pub(crate) fn editor_width() -> f32 {
    #[cfg(not(test))]
    let width = crate::ui_host::obj_direct::game_window_width() as f32;
    #[cfg(test)]
    let width = 1024.0f32;
    width.max(1024.0)
}

/// The civilization builder's button's id and help string, its normal and pressed sources.
pub(crate) const CIV_BUILDER_ID: u32 = 17;
pub const EE_SCREENS_SEFM_IDS_CIVILIZATION_BUILDER_TOOL: u32 = 8537;
/// Numbered groups from the shared toolbar (0) through the trigger tab (14).
pub(crate) const EDITOR_GROUP_COUNT: u32 = 15;

// the scenario's records (`ee_sim scenario::ids`; the host static_asserts them)
const CONDITION_OBJECT: u32 = 1;
const CONDITION_PLAYER_ATTRIBUTE: u32 = 2;
const EFFECT_NONE: u32 = 0;
const EFFECT_OBJECT: u32 = 1;
const EFFECT_PLAYER: u32 = 2;
const OBJECT_ACTION_CLASS_NAME: u32 = 10;
const OBJECT_ACTION_CLASS_ATTRIBUTE: u32 = 12;
const PLAYER_ACTION_MODIFY_TECH_TREE: u32 = 5;
const OPERATOR_AND: i32 = 1;
const OPERATOR_OR: i32 = 2;

/// A handle returned directly to the editor. Only creating a tab advances
/// the next logical row. No other request borrows that index.
pub(crate) enum EditorHandle<'a> {
    Tab { shell: usize, group: u32, index: &'a mut u32 },
    QuickAction,
    ScreenEvent(u32),
    SaveTriggers,
    Unit(u32),
}

/// Unmarking can precede release while cargo and status panels still need the unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SelectionChange {
    Select,
    Unmark,
    Release,
}

/// The active tab's group and the view it draws in.
pub(crate) trait TabHost {
    fn group_call(&mut self, group: usize, call: GroupCall, sim_world: &mut ee_sim::World);
    /// The game's render list: only its base object for a full view, else every object.
    fn set_full_view(&mut self, full: bool);
    /// Request the next editor frame.
    fn redraw(&mut self);
    /// `EESetGameViewRectangle` (left, top, right, bottom).
    fn set_game_view(&mut self, rectangle: [f32; 4]);
}

/// The main form can defer its first tab until the UI thread has installed it.
/// Keyboard shortcuts share the toolbar commands with the iced actions.
pub(crate) trait EditorFormHost: TabHost {
    fn release_event(&mut self, event: usize);
    fn release_action(&mut self, action: usize, sim_world: &mut ee_sim::World);
    fn delete_tab_group(&mut self, group: usize, sim_world: &mut ee_sim::World);
    /// The active player changed: the unit and technology tabs follow.
    fn player_changed(&mut self, sim_world: &mut ee_sim::World);

    /// The unit's saved id.
    fn unit_id(&mut self, unit: usize, sim_world: &ee_sim::World) -> u32;
    /// Whether the unit is placed and has cargo room or cargo.
    fn carries_cargo(&mut self, unit: usize, sim_world: &ee_sim::World) -> bool;
    /// The units tab's cargo panel, and its status panel for `unit` (0: none).
    fn show_cargo(&mut self, group: usize, shown: bool, sim_world: &mut ee_sim::World);
    fn show_status(&mut self, group: usize, unit: usize, sim_world: &mut ee_sim::World);

    fn post_to_loader(&mut self, thread: usize, post: LoadPost, sim_world: &mut ee_sim::World);
    /// Whether the user interface is in the scenario editor.
    fn in_editor(&mut self) -> bool;
    /// `Open`'s camera: the editor camera mode, the units refreshed, no sight updates, the editor's turn.
    fn open_camera(&mut self, sim_world: &mut ee_sim::World);
    /// `Open`'s end: the scenario's camera move off, the mini map redrawn, `UIForm::Open`.
    fn open_form(&mut self, shell: usize, sim_world: &mut ee_sim::World);
    /// The editor's exit action posted.
    fn post_exit(&mut self, sim_world: &mut ee_sim::World);

    /// The edge scroll updated at the mouse.
    fn edge_scroll(&mut self, scroll: usize, sim_world: &mut ee_sim::World);
    fn key(&mut self, key: EditorKey) -> KeyState;
    /// The terrain's grid mode stepped.
    fn step_grid(&mut self, back: bool);
    fn mouse(&mut self) -> [f32; 2];

    /// The scenario's triggers saved to ScenarioTriggers.scn; the open's result (0: saved).
    fn save_triggers(&mut self, sim_world: &mut ee_sim::World) -> i32;
    fn mark(&mut self, form: &EditorForm, unit: usize, change: SelectionChange, sim_world: &mut ee_sim::World);
    /// Create the editor's edge scroll action.
    fn new_scroll(&mut self, sim_world: &mut ee_sim::World) -> usize;
    fn preview_placement(
        &mut self,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        session: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    );
    fn open_world(
        &mut self,
        camera: &ee_sim::world::camera_targets::CameraTargets,
        players: usize,
        scroll: usize,
        sim_world: &mut ee_sim::World,
    ) -> [f32; 4];
    fn load_thread(
        &mut self,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        preview: std::sync::Arc<ee_sim::app::ghosts::GhostPreview>,
        sim_world: &mut ee_sim::World,
    ) -> usize;
    fn handle(&mut self, request: EditorHandle<'_>, sim_world: &mut ee_sim::World) -> usize;
    fn write_trigger_report(&mut self, text: &[u8]);
    fn post_initial_tab(&mut self, tab: &EditorTab) -> bool;
    fn quick_file(&mut self, command: QuickFile, sim_world: &mut ee_sim::World);
    /// Bind borrowed events in just-pressed, pressed, just-unpressed order.
    fn shortcut(
        &mut self,
        form: &EditorForm,
        group: u32,
        key: EditorKey,
        modifiers: [Option<EditorKey>; 2],
        events: [usize; 3],
    );
}

/// The editor form.
pub struct EditorForm {
    #[cfg(not(test))]
    pub(super) owner: &'static crate::sim_world::WorldCell,
    pub(super) session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    /// Stable key of the world form that owns this editor.
    shell: usize,
    handles: [AtomicUsize; HANDLE_SLOTS],
    /// The form owns one quick-save file action, shared by Quick Save and Quick Load.
    pub(crate) quick_action: AtomicUsize,
    pub(crate) model: SharedEditorModel,
    #[cfg(not(test))]
    pub(crate) shortcuts: Mutex<crate::input::hud_shortcuts::Groups>,
    /// the selected units' ids (`mSelectedUnits`, in its order)
    selected: Mutex<Vec<u32>>,
}

impl EditorForm {
    pub(crate) fn run<H: EditorFormHost + ?Sized>(&self, h: &mut H, command: FormCommand, world: &mut ee_sim::World) {
        match command {
            FormCommand::Exit { test } => self.exit_editor(h, test, world),
            FormCommand::StoreGroup => self.store_group(h, world),
            FormCommand::ResumeGroup => self.resume_group(h, world),
            FormCommand::PostLoad(event) => self.post_suspended(h, LoadPost::Event(event), world),
            FormCommand::Select(unit) => self.select_unit(h, unit, world),
            FormCommand::Deselect(unit) => self.deselect_unit(h, unit, world),
            FormCommand::DeselectFirst => self.deselect_first(h, world),
            FormCommand::ClearSelection => self.clear_selection(h, world),
            FormCommand::SetView { rectangle, hidden } => self.set_game_view(h, rectangle, hidden, world),
        }
    }

    pub(crate) fn new(
        shell: usize,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> Self {
        EditorForm {
            #[cfg(not(test))]
            owner,
            shell,
            session,
            model: SharedEditorModel::default(),
            #[cfg(not(test))]
            shortcuts: Mutex::default(),
            quick_action: AtomicUsize::default(),
            handles: core::array::from_fn(|_| AtomicUsize::new(0)),
            selected: Mutex::new(Vec::new()),
        }
    }

    /// The form registered with the editor shortcut owner.
    pub fn shell(&self) -> usize {
        self.shell
    }

    pub fn get(&self, slot: u32) -> usize {
        match self.handles.get(slot as usize) {
            Some(handle) => handle.load(Ordering::Relaxed),
            None => self.model().slot(slot),
        }
    }

    pub fn set(&self, slot: u32, value: usize) {
        match self.handles.get(slot as usize) {
            Some(handle) => handle.store(value, Ordering::Relaxed),
            None => self.model().set_slot(slot, value),
        }
    }

    // Host operations can reenter the form. Drop each guard before calling out.
    fn model(&self) -> std::sync::MutexGuard<'_, EditorModel> {
        self.model.lock()
    }

    pub(crate) fn snapshot(&self) -> EditorModel {
        self.model().clone()
    }

    fn current_tab(&self) -> &'static EditorTab {
        &EDITOR_TABS[self.model().current_tab.min(6)]
    }

    /// The current tab's group.
    fn group(&self) -> usize {
        self.get(EE_SCREENS_SEFM_GROUP + self.current_tab().group)
    }

    fn group_call<H: TabHost + ?Sized>(&self, h: &mut H, call: GroupCall, sim_world: &mut ee_sim::World) {
        h.group_call(self.group(), call, sim_world);
    }

    fn unit_screen(&self) -> usize {
        self.get(EE_SCREENS_SEFM_GROUP + 3)
    }

    /// The saved view rectangle (`mR1E0`).
    pub fn saved_view(&self) -> [f32; 4] {
        self.model().saved_view
    }

    pub fn selected_count(&self) -> usize {
        self.selected.lock().map_or(0, |s| s.len())
    }

    /// The selected unit `index`'s id (`EEUnitHandle`'s `kNone` past the end).
    pub fn selected_id(&self, index: usize) -> u32 {
        self.selected.lock().ok().and_then(|s| s.get(index).copied()).unwrap_or(u32::MAX)
    }

    fn resolve<H: EditorFormHost + ?Sized>(h: &mut H, id: u32, sim_world: &mut ee_sim::World) -> usize {
        h.handle(EditorHandle::Unit(id), sim_world)
    }

    fn first_unit<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) -> usize {
        match self.selected.lock().ok().and_then(|s| s.first().copied()) {
            Some(id) => Self::resolve(h, id, sim_world),
            None => 0,
        }
    }

    // ---- the constructor

    /// The constructor's controls and events (after `SetRectangle`; the civilization and the music name are the
    /// shell's), the map tab checked last.
    pub(crate) fn build<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.set(EE_SCREENS_SEFM_EDGE_SCROLL, h.new_scroll(sim_world));
        {
            let mut state = self.model();
            state.entity_group_enabled = false;
            state.entity_group = 0;
            state.b2b1 = false;
            state.b2b2 = false;
            state.panel = PANEL;
        }
        self.set(EE_SCREENS_SEFM_LOAD_THREAD, 0);

        // The first four logical rows belong to the minimap, player, status and help.
        let mut index = HELP_INDEX + 1;
        self.create_panels(h, &mut index, sim_world);
        self.quick_action.store(h.handle(EditorHandle::QuickAction, sim_world), Ordering::Relaxed);
        {
            let mut state = self.model();
            state.toolbar_start = Some(index);
            state.entity_group = EDITOR_TABS[0].flag;
            state.current_tab = 0;
        }

        self.create_camera_keys(h, sim_world);

        {
            let mut state = self.model();
            state.switching = false;
            state.suspended = false;
            state.ui_hidden = false;
            state.cargo_units = 0;
            state.exit_after_save = false;
        }
        if !h.post_initial_tab(&EDITOR_TABS[0]) {
            self.select_tab(h, EDITOR_TABS[0].flag, 0, sim_world);
        }
    }

    fn screen_event<H: EditorFormHost + ?Sized>(h: &mut H, code: u32, sim_world: &mut ee_sim::World) -> usize {
        h.handle(EditorHandle::ScreenEvent(code), sim_world)
    }

    /// Camera keys, trigger-only save and load, and debug shortcuts.
    fn create_camera_keys<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        use crate::editor::scenario_editor::{EE_SCREENS_SE_HOME_ROTATION, EE_SCREENS_SE_LOAD_TRIGGERS_ONLY};
        use crate::hud::main_game::{
            EE_SCREENS_MG_DUMP_MEDIA_EDITOR, EE_SCREENS_MG_DUMP_MEDIA_EDITOR_ALL, EE_SCREENS_MG_TOGGLE_HIDDEN,
        };
        use crate::input::camera::*;
        let zoom_in = Self::screen_event(h, EE_SCREENS_CAM_ZOOM_IN, sim_world);
        self.set(EE_SCREENS_SEFM_ZOOM_IN_EVENT, zoom_in);
        let hot = |h: &mut H, key: EditorKey, events: [usize; 3]| {
            h.shortcut(self, 0, key, [None; 2], events);
        };
        hot(h, EditorKey::RBracket, [0, zoom_in, 0]);
        let zoom_out = Self::screen_event(h, EE_SCREENS_CAM_ZOOM_OUT, sim_world);
        self.set(EE_SCREENS_SEFM_ZOOM_OUT_EVENT, zoom_out);
        hot(h, EditorKey::LBracket, [0, zoom_out, 0]);
        let disable = Self::screen_event(h, EE_SCREENS_CAM_DISABLE_MOUSE_MOVE, sim_world);
        let enable = Self::screen_event(h, EE_SCREENS_CAM_ENABLE_MOUSE_MOVE, sim_world);
        let revolve = Self::screen_event(h, EE_SCREENS_CAM_REVOLVE, sim_world);
        let rotate = Self::screen_event(h, EE_SCREENS_CAM_ROTATE, sim_world);
        self.set(EE_SCREENS_SEFM_DISABLE_MOUSE_EVENT, disable);
        self.set(EE_SCREENS_SEFM_ENABLE_MOUSE_EVENT, enable);
        self.set(EE_SCREENS_SEFM_REVOLVE_EVENT, revolve);
        self.set(EE_SCREENS_SEFM_ROTATE_EVENT, rotate);
        hot(h, EditorKey::Grave, [disable, rotate, enable]);
        let home = Self::screen_event(h, EE_SCREENS_SE_HOME_ROTATION, sim_world);
        hot(h, EditorKey::Home, [home, 0, 0]);
        h.release_event(home);

        let add = |h: &mut H, key: EditorKey, mods: [Option<EditorKey>; 2], slot: usize, group: u32, event: usize| {
            let mut events = [0; 3];
            events[slot] = event;
            h.shortcut(self, group, key, mods, events);
            if event != 0 {
                h.release_event(event);
            }
        };
        let ctrl = [Some(EditorKey::Control), None];
        let save = h.handle(EditorHandle::SaveTriggers, sim_world);
        add(h, EditorKey::S, ctrl, 2, 0, save);
        let load = Self::screen_event(h, EE_SCREENS_SE_LOAD_TRIGGERS_ONLY, sim_world);
        add(h, EditorKey::L, ctrl, 2, 0, load);
        let toggle = Self::screen_event(h, EE_SCREENS_MG_TOGGLE_HIDDEN, sim_world);
        add(h, EditorKey::Tab, [None; 2], 0, 0, toggle);
        let dump = Self::screen_event(h, EE_SCREENS_MG_DUMP_MEDIA_EDITOR, sim_world);
        add(h, EditorKey::D, ctrl, 2, 1, dump);
        let dump_all = Self::screen_event(h, EE_SCREENS_MG_DUMP_MEDIA_EDITOR_ALL, sim_world);
        add(h, EditorKey::D, [Some(EditorKey::Control), Some(EditorKey::Shift)], 2, 1, dump_all);
    }

    /// `CreatePanels`: the brush group and the seven tab groups.
    fn create_panels<H: EditorFormHost + ?Sized>(&self, h: &mut H, index: &mut u32, sim_world: &mut ee_sim::World) {
        let shell = self.shell;
        // Brush rows share the form's logical index space with the remaining toolkit controls.
        self.model().brush_start = Some(*index);
        *index += 1 + crate::editor::editor_brush::BrushRow::PRESETS;
        // The old form allocated Undo and Redo without adding them to the form or a group.
        // Their two holes remain part of the script's stable index space.
        *index += 2;
        for t in &EDITOR_TABS {
            let g = h.handle(EditorHandle::Tab { shell, group: t.group, index }, sim_world);
            self.set(EE_SCREENS_SEFM_GROUP + t.group, g);
        }
    }

    /// The destructor's releases and deletes, in the original's order.
    pub(crate) fn destroy<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        for slot in [
            EE_SCREENS_SEFM_REVOLVE_EVENT,
            EE_SCREENS_SEFM_ROTATE_EVENT,
            EE_SCREENS_SEFM_ENABLE_MOUSE_EVENT,
            EE_SCREENS_SEFM_DISABLE_MOUSE_EVENT,
        ] {
            h.release_event(self.get(slot));
        }
        h.release_action(self.get(EE_SCREENS_SEFM_EDGE_SCROLL), sim_world);
        for i in 0..7 {
            let group = self.get(EE_SCREENS_SEFM_GROUP + i);
            if group != 0 {
                h.delete_tab_group(group, sim_world);
            }
        }
        h.release_action(self.quick_action.swap(0, Ordering::Relaxed), sim_world);
        h.release_event(self.get(EE_SCREENS_SEFM_ZOOM_IN_EVENT));
        h.release_event(self.get(EE_SCREENS_SEFM_ZOOM_OUT_EVENT));
    }

    // ---- the tabs

    /// `LeaveTab`: the brush highlight off, the group left (unless switching), its controls disabled.
    pub(crate) fn leave_tab<H: TabHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model().brush.shown = false;
        if !self.model().switching {
            self.group_call(h, GroupCall::Leave, sim_world);
        }
        self.model().entity_group_enabled = false;
    }

    /// `SelectTab(flag, tab)`: the full view entered or left, the tab's controls enabled, its group entered and
    /// loaded, the brush highlight on for a painting tab.
    pub(crate) fn select_tab<H: TabHost + ?Sized>(
        &self,
        h: &mut H,
        flag: u32,
        tab: usize,
        sim_world: &mut ee_sim::World,
    ) {
        let Some(next) = EDITOR_TABS.get(tab) else { return };
        let (from, to) = (self.current_tab().full_view, next.full_view);
        if from && !to {
            self.leave_full_view(h);
        } else if !from && to {
            self.enter_full_view(h);
        }
        self.leave_tab(h, sim_world);
        {
            let mut state = self.model();
            state.current_tab = tab;
            state.enable_group(flag);
            if tab == 4 {
                state.viewport.enter_triggers(editor_width());
            }
        }
        self.group_call(h, GroupCall::Enter, sim_world);
        self.group_call(h, GroupCall::Load, sim_world);
        if self.current_tab().brush {
            self.model().brush.shown = true;
        }
    }

    /// `EnterFullView` / `LeaveFullView`: the game's render list, the mini map hidden or shown, everything redrawn.
    pub(crate) fn enter_full_view<H: TabHost + ?Sized>(&self, h: &mut H) {
        h.set_full_view(true);
        self.model().minimap_visible = false;
        h.redraw();
    }

    pub(crate) fn leave_full_view<H: TabHost + ?Sized>(&self, h: &mut H) {
        h.set_full_view(false);
        self.model().minimap_visible = true;
        h.redraw();
    }

    /// `ExitEditor(test)`: back on the map tab, the load thread asked to test the scenario (from the editor or the
    /// game) or to quit; the form suspended.
    pub(crate) fn exit_editor<H: EditorFormHost + ?Sized>(&self, h: &mut H, test: bool, sim_world: &mut ee_sim::World) {
        self.select_tab(h, EDITOR_TABS[0].flag, 0, sim_world);
        self.model().switching = true;
        let post = if test {
            #[cfg(not(test))]
            crate::gamecpp::world::rebuild_active(self.owner, sim_world);
            if h.in_editor() {
                LoadPost::TestFromEditor
            } else {
                LoadPost::TestFromGame
            }
        } else {
            LoadPost::Quit
        };
        self.post(h, post, sim_world);
        self.set(EE_SCREENS_SEFM_LOAD_THREAD, 0);
        {
            let mut state = self.model();
            state.switching = false;
            state.suspended = true;
        }
    }

    fn post<H: EditorFormHost + ?Sized>(&self, h: &mut H, post: LoadPost, sim_world: &mut ee_sim::World) {
        h.post_to_loader(self.get(EE_SCREENS_SEFM_LOAD_THREAD), post, sim_world);
    }

    /// `PostLoadEvent` / `PostShowLoadedObject`: the form suspended, the object passed on.
    pub(crate) fn post_suspended<H: EditorFormHost + ?Sized>(
        &self,
        h: &mut H,
        post: LoadPost,
        sim_world: &mut ee_sim::World,
    ) {
        self.model().suspended = true;
        self.post(h, post, sim_world);
    }

    /// `ResumeCurrentGroup`: the form resumed, the group loaded again.
    pub(crate) fn resume_group<H: TabHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model().suspended = false;
        self.group_call(h, GroupCall::Load, sim_world);
    }

    /// `RefreshCurrentGroup`: the group stores its settings.
    pub(crate) fn store_group<H: TabHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.group_call(h, GroupCall::Store, sim_world);
    }

    /// `SetGameView(rectangle, hidden)`: the game view set, the group disabled while the UI is hidden.
    pub(crate) fn set_game_view<H: TabHost + ?Sized>(
        &self,
        h: &mut H,
        r: [f32; 4],
        hidden: bool,
        sim_world: &mut ee_sim::World,
    ) {
        h.set_game_view(r);
        self.model().ui_hidden = hidden;
        self.group_call(h, if hidden { GroupCall::Disable } else { GroupCall::Enable }, sim_world);
    }

    /// `Open`: the editor camera, the load thread, the backgrounds, the full view, the paused music and ambient
    /// sounds, the editor's game view and mini map, the current tab entered and loaded; the exit action posted if a
    /// save asked to exit afterwards.
    pub(crate) fn open<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        {
            let mut state = self.model();
            state.switching = true;
            state.suspended = false;
        }
        h.open_camera(sim_world);
        if self.get(EE_SCREENS_SEFM_LOAD_THREAD) == 0 {
            let t = h.load_thread(
                #[cfg(not(test))]
                self.owner,
                self.session.ghost_units.clone(),
                sim_world,
            );
            self.set(EE_SCREENS_SEFM_LOAD_THREAD, t);
        }
        if self.current_tab().full_view {
            self.enter_full_view(h);
        } else {
            self.leave_full_view(h);
        }
        let (players, scroll) = (self.get(EE_SCREENS_SEFM_GROUP + 5), self.get(EE_SCREENS_SEFM_EDGE_SCROLL));
        let saved = h.open_world(&self.session.camera, players, scroll, sim_world);
        self.model().saved_view = saved;
        self.group_call(h, GroupCall::Enter, sim_world);
        self.group_call(h, GroupCall::Load, sim_world);
        h.open_form(self.shell, sim_world);
        {
            let mut state = self.model();
            state.help = Default::default();
            state.switching = false;
            if !state.exit_after_save {
                return;
            }
        }
        h.post_exit(sim_world);
        self.model().exit_after_save = false;
    }

    /// Keep edge scrolling active throughout a brush stroke, except in full-view tabs.
    pub(crate) fn copy_data<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        {
            let mut state = self.model();
            state.was_ui_hidden = state.ui_hidden;
        }
        h.preview_placement(
            #[cfg(not(test))]
            self.owner,
            &self.session,
            sim_world,
        );
        self.group_call(h, GroupCall::Update, sim_world);
        if !self.current_tab().full_view {
            h.edge_scroll(self.get(EE_SCREENS_SEFM_EDGE_SCROLL), sim_world);
        }
    }

    /// `UpdateKeyboard` before the form's own: `;` quick saves, `/` quick loads, T / Shift+T step the grid, 1-8 and
    /// Alt+1-8 pick a player while the player combo box is shown; else the group's keys. Returns whether the form's
    /// own runs (nothing handled, not suspended).
    pub(crate) fn update_keyboard<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) -> bool {
        if self.model().suspended {
            return false;
        }
        let mut handled = false;
        if h.key(EditorKey::Semicolon).just_pressed {
            h.quick_file(QuickFile::Save, sim_world);
            handled = true;
        }
        if h.key(EditorKey::Slash).just_pressed {
            h.quick_file(QuickFile::Load, sim_world);
            handled = true;
        }
        if h.key(EditorKey::T).just_pressed {
            let shift = h.key(EditorKey::Shift).held;
            h.step_grid(shift);
            handled = true;
        }
        if self.model().player_selector.visible {
            let alt = h.key(EditorKey::Alt).held;
            let mut player = 0;
            for digit in 1..=8 {
                if h.key(EditorKey::Digit(digit)).just_pressed {
                    player = digit as usize;
                }
            }
            if player > 0 {
                if alt {
                    player += 8;
                }
                if self.model().player_selector.select(player - 1) {
                    h.player_changed(sim_world);
                }
                handled = true;
            }
        }
        if !handled {
            self.group_call(h, GroupCall::UpdateKeys, sim_world);
        }
        !handled
    }

    /// Deliver the current pointer to the active tab before processing camera gestures.
    pub(crate) fn update_mouse<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) -> bool {
        if self.model().suspended {
            return false;
        }
        let at = h.mouse();
        self.group_call(h, GroupCall::MouseMove(at), sim_world);
        true
    }

    // ---- the selection

    fn cargo_add(&self, delta: isize) -> isize {
        let mut state = self.model();
        state.cargo_units = state.cargo_units.wrapping_add(delta);
        state.cargo_units
    }

    fn show_cargo<H: EditorFormHost + ?Sized>(&self, h: &mut H, shown: bool, sim_world: &mut ee_sim::World) {
        h.show_cargo(self.unit_screen(), shown, sim_world);
    }

    fn show_status<H: EditorFormHost + ?Sized>(&self, h: &mut H, unit: usize, sim_world: &mut ee_sim::World) {
        h.show_status(self.unit_screen(), unit, sim_world);
    }

    /// `SelectUnit(unit)`: referenced and added; a placed carrier counts and shows the cargo panel; a lone unit's
    /// status shown.
    pub(crate) fn select_unit<H: EditorFormHost + ?Sized>(
        &self,
        h: &mut H,
        unit: usize,
        sim_world: &mut ee_sim::World,
    ) {
        let id = h.unit_id(unit, sim_world);
        h.mark(self, unit, SelectionChange::Select, sim_world);
        let count = {
            let mut s = self.selected.lock().unwrap_or_else(|e| e.into_inner());
            s.push(id);
            s.len()
        };
        if h.carries_cargo(unit, sim_world) {
            self.cargo_add(1);
            self.show_cargo(h, true, sim_world);
        }
        if count == 1 {
            self.show_status(h, unit, sim_world);
        }
    }

    /// The selection's entry `k` removed.
    fn remove(&self, k: usize) {
        let mut s = self.selected.lock().unwrap_or_else(|e| e.into_inner());
        if k < s.len() {
            s.remove(k);
        }
    }

    /// `DeselectFirstUnit`: the first unit taken out (the cargo panel hidden with the last carrier), dereferenced,
    /// the next one's status shown.
    pub(crate) fn deselect_first<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        if self.selected_count() == 0 {
            return;
        }
        let unit = self.first_unit(h, sim_world);
        h.mark(self, unit, SelectionChange::Unmark, sim_world);
        self.remove(0);
        if unit != 0 && h.carries_cargo(unit, sim_world) && self.cargo_add(-1) == 0 {
            self.show_cargo(h, false, sim_world);
        }
        h.mark(self, unit, SelectionChange::Release, sim_world);
        let first = self.first_unit(h, sim_world);
        self.show_status(h, first, sim_world);
    }

    /// `DeselectUnit(unit)`: its entry (the first resolving to it) taken out as `DeselectFirstUnit`; the status
    /// shown again only if it was the first.
    pub(crate) fn deselect_unit<H: EditorFormHost + ?Sized>(
        &self,
        h: &mut H,
        unit: usize,
        sim_world: &mut ee_sim::World,
    ) {
        let ids: Vec<u32> = self.selected.lock().map(|s| s.clone()).unwrap_or_default();
        let Some(k) = ids.iter().position(|&id| Self::resolve(h, id, sim_world) == unit) else {
            return;
        };
        let found = Self::resolve(h, ids[k], sim_world);
        h.mark(self, found, SelectionChange::Unmark, sim_world);
        let first = found == Self::resolve(h, ids[0], sim_world);
        if found != 0 && h.carries_cargo(found, sim_world) && self.cargo_add(-1) == 0 {
            self.show_cargo(h, false, sim_world);
        }
        self.remove(k);
        h.mark(self, found, SelectionChange::Release, sim_world);
        if first {
            let next = self.first_unit(h, sim_world);
            self.show_status(h, next, sim_world);
        }
    }

    /// `ClearSelection`: every unit (from the last) unmarked and dereferenced, the cargo panel and the status
    /// hidden.
    pub(crate) fn clear_selection<H: EditorFormHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        loop {
            let last = self.selected.lock().ok().and_then(|s| s.last().copied());
            let Some(id) = last else { break };
            let unit = Self::resolve(h, id, sim_world);
            h.mark(self, unit, SelectionChange::Release, sim_world);
            let mut s = self.selected.lock().unwrap_or_else(|e| e.into_inner());
            s.pop();
        }
        self.model().cargo_units = 0;
        self.show_cargo(h, false, sim_world);
        self.show_status(h, 0, sim_world);
    }

    // ---- the trigger-only save (Ctrl+S)

    /// The scenario's triggers saved to ScenarioTriggers.scn and, if it opened, ScenarioTriggers.txt written with
    /// the report ([`trigger_report`]); the open's result.
    pub(crate) fn save_triggers<H: EditorFormHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
        let result = h.save_triggers(sim_world);
        if result == 0 {
            let text = trigger_report(&ScenarioLists::current(sim_world));
            h.write_trigger_report(&text);
        }
        result
    }
}

// ---- the trigger-only save's report over the scenario's records

/// The scenario's records as the report reads them, by their place in their list.
pub(crate) trait ScenarioRecords {
    fn count(&self, list: ScenarioElementKind) -> usize;
    fn trigger(&self, index: usize) -> Option<EeScenarioTriggerFields>;
    fn condition(&self, index: usize) -> Option<EeScenarioConditionFields>;
    fn effect(&self, index: usize) -> Option<EeScenarioEffectFields>;
    fn object(&self, index: usize) -> Option<EeScenarioObjectFields>;
    fn name(&self, list: ScenarioElementKind, index: usize) -> Vec<u8>;
    fn trigger_description(&self, index: usize) -> Vec<u8>;
    fn trigger_conditions(&self, index: usize) -> Vec<EeScenarioTConditionWrapper>;
    fn trigger_effects(&self, index: usize) -> Vec<EeScenarioTEffectWrapper>;
    /// The effect's own objects' indices.
    fn effect_objects(&self, index: usize) -> Vec<u32>;
}

impl ScenarioRecords for ScenarioLists<'_> {
    fn count(&self, list: ScenarioElementKind) -> usize {
        self.list(list).len()
    }
    fn trigger(&self, index: usize) -> Option<EeScenarioTriggerFields> {
        Some(ScenarioLists::trigger(self, index)?.mFields)
    }
    fn condition(&self, index: usize) -> Option<EeScenarioConditionFields> {
        Some(self.element(ScenarioElementKind::Conditions, index)?.as_condition()?.mFields)
    }
    fn effect(&self, index: usize) -> Option<EeScenarioEffectFields> {
        Some(self.element(ScenarioElementKind::Effects, index)?.as_effect()?.mFields)
    }
    fn object(&self, index: usize) -> Option<EeScenarioObjectFields> {
        Some(ScenarioLists::object(self, index)?.mFields)
    }
    fn name(&self, list: ScenarioElementKind, index: usize) -> Vec<u8> {
        self.element(list, index).map(|element| element.name().bytes_vec()).unwrap_or_default()
    }
    fn trigger_description(&self, index: usize) -> Vec<u8> {
        ScenarioLists::trigger(self, index).map(|trigger| trigger.mText.bytes_vec()).unwrap_or_default()
    }
    fn trigger_conditions(&self, index: usize) -> Vec<EeScenarioTConditionWrapper> {
        let entries = ScenarioLists::trigger(self, index).map_or(&[][..], |trigger| &trigger.mConditions.items);
        entries.iter().map(|&entry| self.condition_entry(entry).copied().unwrap_or_default()).collect()
    }
    fn trigger_effects(&self, index: usize) -> Vec<EeScenarioTEffectWrapper> {
        let entries = ScenarioLists::trigger(self, index).map_or(&[][..], |trigger| &trigger.mEffects.items);
        entries.iter().map(|&entry| self.effect_entry(entry).copied().unwrap_or_default()).collect()
    }
    fn effect_objects(&self, index: usize) -> Vec<u32> {
        let effect = self.element(ScenarioElementKind::Effects, index).and_then(ScenarioElement::as_effect);
        effect.map(|effect| effect.mObjects.items.to_vec()).unwrap_or_default()
    }
}

/// C's `%ld` of a number (`long`: 32 bits on Windows).
fn ld(v: i32) -> String {
    v.to_string()
}

fn operator(out: &mut Vec<u8>, op: i32) {
    if op == OPERATOR_AND {
        out.extend_from_slice(b" AND");
    } else if op == OPERATOR_OR {
        out.extend_from_slice(b" OR");
    }
}

/// ScenarioTriggers.txt (`EEUIESaveScenarioTriggersOnly::ProcessEvent` 0x19ccc0): every trigger (name, description,
/// off, timed, looping, its conditions and effects), then the effects, conditions, objects and areas no trigger,
/// condition, effect or object uses, then the looping triggers' effects that set a name, a class attribute or the
/// tech tree each time.
pub(crate) fn trigger_report<R: ScenarioRecords + ?Sized>(r: &R) -> Vec<u8> {
    use ScenarioElementKind::*;
    let mut out = Vec::new();
    let n_triggers = r.count(Triggers);
    let n_conditions = r.count(Conditions);
    let n_effects = r.count(Effects);
    let n_objects = r.count(Objects);
    let n_areas = r.count(Areas);
    let conditions_of: Vec<_> = (0..n_triggers).map(|t| r.trigger_conditions(t)).collect();
    let effects_of: Vec<_> = (0..n_triggers).map(|t| r.trigger_effects(t)).collect();
    let line = |out: &mut Vec<u8>, parts: &[&[u8]]| {
        for p in parts {
            out.extend_from_slice(p);
        }
    };

    for t in 0..n_triggers {
        let Some(fields) = r.trigger(t) else { continue };
        let name = r.name(Triggers, t);
        line(&mut out, &[&name, b"\n"]);
        let text = r.trigger_description(t);
        if !text.is_empty() {
            line(&mut out, &[b"Description:\n\"", &text, b"\"\n"]);
        }
        if !fields.mIsOn {
            out.extend_from_slice(b"\tTrigger starts OFF\n");
        }
        if fields.mConditionDuration != 0 {
            line(&mut out, &[b"\tConditions True for ", ld(fields.mConditionDuration as i32).as_bytes(), b"\n"]);
        }
        if fields.mIsLooping {
            out.extend_from_slice(b"\tLooping\n");
        }
        out.extend_from_slice(b"\tIf ");
        for entry in &conditions_of[t] {
            let condition = entry.mValue as usize;
            if entry.mIsNot {
                out.extend_from_slice(b" NOT");
            }
            if r.condition(condition).is_some() && condition < n_conditions {
                let name = r.name(Conditions, condition);
                line(&mut out, &[b" (", &name, b") "]);
            } else {
                out.extend_from_slice(b" (BAD CONDITION) ");
            }
            operator(&mut out, entry.mOperator);
        }
        out.extend_from_slice(b"\n\tThen ");
        for entry in &effects_of[t] {
            let effect = entry.mEffectIndex as usize;
            if entry.mDelay != 0 {
                line(&mut out, &[b" (Delay ", ld(entry.mDelay as i32).as_bytes(), b" sec) "]);
            }
            if r.effect(effect).is_some() && effect < n_effects {
                let name = r.name(Effects, effect);
                line(&mut out, &[b" (", &name, b") "]);
            } else {
                out.extend_from_slice(b" (BAD EFFECT) ");
            }
            operator(&mut out, entry.mOperator);
        }
        out.extend_from_slice(b"\n\n");
    }

    let effects: Vec<Option<EeScenarioEffectFields>> = (0..n_effects).map(|e| r.effect(e)).collect();
    let effect_objects: Vec<_> = (0..n_effects).map(|e| r.effect_objects(e)).collect();
    for (i, e) in effects.iter().enumerate().skip(1) {
        let Some(e) = e else { continue };
        let mut unused = e.mType != EFFECT_NONE;
        for list in effects_of.iter() {
            if !unused {
                break;
            }
            if list.iter().any(|entry| entry.mEffectIndex as usize == i) {
                unused = false;
            }
        }
        if unused {
            let name = r.name(Effects, i);
            line(&mut out, &[b"Effect: (", &name, b") is not used in any trigger\n"]);
        }
    }

    let conditions: Vec<Option<EeScenarioConditionFields>> = (0..n_conditions).map(|c| r.condition(c)).collect();
    let used_condition = |c: usize| conditions_of.iter().any(|l| l.iter().any(|entry| entry.mValue as usize == c));
    for (i, c) in conditions.iter().enumerate().skip(1) {
        let Some(c) = c else { continue };
        let unused = c.mType >= CONDITION_PLAYER_ATTRIBUTE && !used_condition(i);
        if unused {
            let name = r.name(Conditions, i);
            line(&mut out, &[b"Condition: (", &name, b") is not used in any trigger\n"]);
        }
    }

    let objects: Vec<Option<EeScenarioObjectFields>> = (0..n_objects).map(|o| r.object(o)).collect();
    for i in 1..n_objects {
        if objects[i].is_none() {
            continue;
        }
        let iv = i as u32;
        let mut unused = true;
        for (j, e) in effects.iter().enumerate().skip(1) {
            if !unused {
                break;
            }
            let Some(e) = e else { continue };
            if effect_objects[j].contains(&iv) {
                unused = false;
            }
            if unused
                && (e.mTargetObject == iv
                    || e.mPlaceObject == iv
                    || e.mTextObject == iv
                    || e.mObject == iv
                    || e.mTaskObject == iv
                    || e.mLocationObject == iv)
            {
                unused = false;
            }
        }
        for (j, c) in conditions.iter().enumerate().skip(1) {
            if !unused {
                break;
            }
            let Some(c) = c else { continue };
            if c.mType != CONDITION_OBJECT || c.mObjectIndex != iv {
                continue;
            }
            if used_condition(j) {
                unused = false;
            }
        }
        for o in objects.iter().skip(1).flatten() {
            if !unused {
                break;
            }
            if o.mParent == iv || o.mNearObject == iv {
                unused = false;
            }
        }
        if unused {
            let name = r.name(Objects, i);
            line(&mut out, &[b"Object: (", &name, b") is not used in any condition, effect or other object\n"]);
        }
    }

    for i in 2..n_areas {
        let iv = i as u32;
        let mut unused = !effects
            .iter()
            .skip(1)
            .flatten()
            .any(|e| e.mTargetArea == iv || e.mPlaceArea == iv || e.mTaskArea == iv || e.mLocationArea == iv);
        if unused && objects.iter().skip(1).flatten().any(|o| o.mArea == iv) {
            unused = false;
        }
        if unused {
            let name = r.name(Areas, i);
            line(&mut out, &[b"Area: (", &name, b") is not used in any condition, effect or Object\n"]);
        }
    }

    for (t, effects_of_t) in effects_of.iter().enumerate() {
        let Some(fields) = r.trigger(t) else { continue };
        if !fields.mIsLooping {
            continue;
        }
        for entry in effects_of_t {
            let k = entry.mEffectIndex as usize;
            // a missing effect is listed as BAD EFFECT above
            let Some(e) = effects.get(k).copied().flatten() else { continue };
            if (e.mType == EFFECT_OBJECT
                && (e.mObjectAction == OBJECT_ACTION_CLASS_NAME || e.mObjectAction == OBJECT_ACTION_CLASS_ATTRIBUTE))
                || (e.mType == EFFECT_PLAYER && e.mPlayerAction == PLAYER_ACTION_MODIFY_TECH_TREE)
            {
                let tn = r.name(Triggers, t);
                let en = r.name(Effects, k);
                line(
                    &mut out,
                    &[
                        b"WARNING: Potential performance issue with looping Trigger (",
                        &tn,
                        b") calling effect (",
                        &en,
                        b") which repeatedly sets the objects name, class attribute or player tech\n",
                    ],
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
