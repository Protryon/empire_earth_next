//! The shell's tabs, lists and toolbar buttons, and what each toolbar button calls.

use super::*;

/// One of the terrain tab's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TerrainList {
    Types,
    Colours,
}

/// A list of the shell's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditorList {
    Units,
    Cargo,
    Terrain(TerrainList),
}

/// A drop-down list of the shell's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorCombo {
    /// The units tab's player.
    Player,
    Map(MapChoice),
    /// A mod's, by its place among the mods' controls.
    Mod(usize),
}

/// Top-level tabs exposed by the Scenario Editor main shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTab {
    Map,
    Terrain,
    Elevation,
    Players,
    Units,
    Triggers,
    Areas,
    Instructions,
    Groups,
    Tech,
}

impl EditorTab {
    /// All tabs shown in the Scenario Editor top bar, in display order.
    pub const ALL: [EditorTab; 10] = [
        EditorTab::Map,
        EditorTab::Terrain,
        EditorTab::Elevation,
        EditorTab::Players,
        EditorTab::Units,
        EditorTab::Triggers,
        EditorTab::Areas,
        EditorTab::Instructions,
        EditorTab::Groups,
        EditorTab::Tech,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            EditorTab::Map => "Map",
            EditorTab::Terrain => "Terrain",
            EditorTab::Elevation => "Elevation",
            EditorTab::Players => "Players",
            EditorTab::Units => "Units",
            EditorTab::Triggers => "Triggers",
            EditorTab::Areas => "Areas",
            EditorTab::Instructions => "Instr",
            EditorTab::Groups => "Groups",
            EditorTab::Tech => "Tech",
        }
    }

    pub const fn probe_key(self) -> &'static str {
        match self {
            EditorTab::Map => "se_tab_map",
            EditorTab::Terrain => "se_tab_terrain",
            EditorTab::Elevation => "se_tab_elevation",
            EditorTab::Players => "se_tab_players",
            EditorTab::Units => "se_tab_units",
            EditorTab::Triggers => "se_tab_triggers",
            EditorTab::Areas => "se_tab_areas",
            EditorTab::Instructions => "se_tab_instructions",
            EditorTab::Groups => "se_tab_groups",
            EditorTab::Tech => "se_tab_tech",
        }
    }

    /// The editor page the tab shows, or `None` for Tech (Civ Builder).
    pub const fn form_page(self) -> Option<EditorPage> {
        match self {
            EditorTab::Map => Some(EditorPage::Map),
            EditorTab::Elevation => Some(EditorPage::Elevation),
            EditorTab::Terrain => Some(EditorPage::Terrain),
            EditorTab::Units | EditorTab::Groups => Some(EditorPage::Units),
            EditorTab::Triggers | EditorTab::Areas => Some(EditorPage::Triggers),
            EditorTab::Players => Some(EditorPage::Players),
            EditorTab::Instructions => Some(EditorPage::Instructions),
            EditorTab::Tech => None,
        }
    }

    /// The primary [`EditorTab`] of an editor page.
    pub const fn from_form_page(page: EditorPage) -> Self {
        match page {
            EditorPage::Map => EditorTab::Map,
            EditorPage::Elevation => EditorTab::Elevation,
            EditorPage::Terrain => EditorTab::Terrain,
            EditorPage::Units => EditorTab::Units,
            EditorPage::Triggers => EditorTab::Triggers,
            EditorPage::Players => EditorTab::Players,
            EditorPage::Instructions => EditorTab::Instructions,
        }
    }

    /// Whether this tab uses the shared brush size selector (`editor_form.rs`: Elevation & Terrain).
    pub const fn has_brush(self) -> bool {
        matches!(self, EditorTab::Terrain | EditorTab::Elevation)
    }

    /// Help string id from `editor::editor_form::EDITOR_TABS` (when backed by a form tab).
    pub const fn help_string_id(self) -> u32 {
        match self.form_page() {
            Some(page) => EDITOR_TABS[page.index()].help,
            None => string_ids::IDS_CIVILIZATION_BUILDER_TOOL,
        }
    }
}

/// Toolbar buttons in the Scenario Editor top-right strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarAction {
    HomeCamera,
    QuickLoad,
    QuickSave,
    Load,
    Save,
    Test,
    MenuExit,
}

impl ToolbarAction {
    pub const fn probe_key(self) -> &'static str {
        match self {
            ToolbarAction::HomeCamera => "se_btn_home_cam",
            ToolbarAction::QuickLoad => "se_btn_quick_load",
            ToolbarAction::QuickSave => "se_btn_quick_save",
            ToolbarAction::Load => "se_btn_load",
            ToolbarAction::Save => "se_btn_save",
            ToolbarAction::Test => "se_btn_test",
            ToolbarAction::MenuExit => "se_btn_exit",
        }
    }
}

/// Commands shared by the main editor, trigger panel and secondary panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarCommand {
    Tab(EditorPage),
    TogglePanels,
    QuickFile(QuickFile),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarCall {
    Event(ScenarioEvent),
    Command(ToolbarCommand),
}

pub const fn toolbar_call(act: ToolbarAction) -> ToolbarCall {
    match act {
        ToolbarAction::HomeCamera => ToolbarCall::Event(ScenarioEvent::HomeRotation),
        ToolbarAction::QuickLoad => ToolbarCall::Command(ToolbarCommand::QuickFile(QuickFile::Load)),
        ToolbarAction::QuickSave => ToolbarCall::Command(ToolbarCommand::QuickFile(QuickFile::Save)),
        ToolbarAction::Load => ToolbarCall::Event(ScenarioEvent::LoadScenario),
        ToolbarAction::Save => ToolbarCall::Event(ScenarioEvent::SaveScenario),
        ToolbarAction::Test => ToolbarCall::Event(ScenarioEvent::TestScenario),
        ToolbarAction::MenuExit => ToolbarCall::Event(ScenarioEvent::ExitScenario),
    }
}
