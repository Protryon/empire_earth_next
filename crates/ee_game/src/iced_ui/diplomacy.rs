//! The in-game Diplomacy & Tribute dialog (form 27, `diplomacy_screen`) in iced: ornate silver panel
//! (`EEGenericBack`, opacity 0.5), column headers, local player row with live resource counts, up to 15 opponent rows
//! (custom chat toggle, player/civilization labels, their stance toward us, Ally toggle, and five resource tribute
//! buttons), and OK / Clear Tributes / Cancel buttons. All state changes and commands dispatch through
//! `menu::diplomacy`.

use super::ScreenId;
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids;
use ee_data::{ids::PlayerId, player::ComputerEngine};
use ee_iced::{Element, FlatButton, PanelSkin, SkinnedPanel, SkinnedToggle, ToggleSkin, UiRenderer};
use iced_core::{Color, ContentFit, Length, Rectangle, Size};
use iced_widget::{image, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, FontScale, TextLayout};
use super::ui_db::{ScreenFonts, UiDb};
use crate::computer_menu::{self, ComputerAi, ComputerChoice};
use crate::hud::resource::Resource;
#[cfg(not(target_os = "unknown"))]
use crate::menu::diplomacy::{opponents, DiplomacyHost};
use crate::menu::diplomacy::{Cell, Control, DiplomacyEvent, ROWS};

/// Snapshot reads can run while another dialog covers diplomacy.
#[cfg(not(target_os = "unknown"))]
fn model(nav: &mut super::nav::Nav) -> Option<&mut super::nav::Model> {
    nav.model_of(crate::iced_ui::ScreenId::Diplomacy)
}

#[cfg(not(any(test, target_os = "unknown")))]
pub(crate) fn with_model<R>(f: impl FnOnce(&mut super::nav::Model) -> R) -> Option<R> {
    super::mailbox(|m| model(&mut m.nav).map(f))
}

const DS_MAX_ROWS: usize = ROWS as usize;

/// Static probe keys for up to 15 opponent rows (custom chat, ally, and 5 tribute buttons).
const CHAT_KEYS: [&str; DS_MAX_ROWS] = [
    "chat_0", "chat_1", "chat_2", "chat_3", "chat_4", "chat_5", "chat_6", "chat_7", "chat_8", "chat_9", "chat_10",
    "chat_11", "chat_12", "chat_13", "chat_14",
];
/// port: the computer rows' menus (their name cells)
const COMPUTER_KEYS: [&str; DS_MAX_ROWS] = [
    "computer_0",
    "computer_1",
    "computer_2",
    "computer_3",
    "computer_4",
    "computer_5",
    "computer_6",
    "computer_7",
    "computer_8",
    "computer_9",
    "computer_10",
    "computer_11",
    "computer_12",
    "computer_13",
    "computer_14",
];
const ALLY_KEYS: [&str; DS_MAX_ROWS] = [
    "ally_0", "ally_1", "ally_2", "ally_3", "ally_4", "ally_5", "ally_6", "ally_7", "ally_8", "ally_9", "ally_10",
    "ally_11", "ally_12", "ally_13", "ally_14",
];
const TRIBUTE_KEYS: [[&str; 5]; DS_MAX_ROWS] = [
    ["tribute_0_0", "tribute_0_1", "tribute_0_2", "tribute_0_3", "tribute_0_4"],
    ["tribute_1_0", "tribute_1_1", "tribute_1_2", "tribute_1_3", "tribute_1_4"],
    ["tribute_2_0", "tribute_2_1", "tribute_2_2", "tribute_2_3", "tribute_2_4"],
    ["tribute_3_0", "tribute_3_1", "tribute_3_2", "tribute_3_3", "tribute_3_4"],
    ["tribute_4_0", "tribute_4_1", "tribute_4_2", "tribute_4_3", "tribute_4_4"],
    ["tribute_5_0", "tribute_5_1", "tribute_5_2", "tribute_5_3", "tribute_5_4"],
    ["tribute_6_0", "tribute_6_1", "tribute_6_2", "tribute_6_3", "tribute_6_4"],
    ["tribute_7_0", "tribute_7_1", "tribute_7_2", "tribute_7_3", "tribute_7_4"],
    ["tribute_8_0", "tribute_8_1", "tribute_8_2", "tribute_8_3", "tribute_8_4"],
    ["tribute_9_0", "tribute_9_1", "tribute_9_2", "tribute_9_3", "tribute_9_4"],
    ["tribute_10_0", "tribute_10_1", "tribute_10_2", "tribute_10_3", "tribute_10_4"],
    ["tribute_11_0", "tribute_11_1", "tribute_11_2", "tribute_11_3", "tribute_11_4"],
    ["tribute_12_0", "tribute_12_1", "tribute_12_2", "tribute_12_3", "tribute_12_4"],
    ["tribute_13_0", "tribute_13_1", "tribute_13_2", "tribute_13_3", "tribute_13_4"],
    ["tribute_14_0", "tribute_14_1", "tribute_14_2", "tribute_14_3", "tribute_14_4"],
];

/// Resource icon header vertical span (`dbuicontrols.csv` controls 6..=10).
const RES_ICON_Y0: f32 = 0.10430248;
const RES_ICON_Y1: f32 = 0.14863104;
/// Resource icon horizontal spans (`dbuicontrols.csv` controls 6..=10: food, wood, stone, gold, iron).
const RES_ICON_COLS: [[f32; 2]; 5] = [
    [0.7028348, 0.75268817],
    [0.75171065, 0.80156404],
    [0.8005865, 0.8504399],
    [0.8494624, 0.8993157],
    [0.8983382, 0.9481916],
];
/// Resource icon UV cuts in `ingamebackground_01a.png` (256 x 256): `[left, top, right, bottom]`.
const RES_ICON_UVS: [[u32; 4]; 5] = [
    [95, 35, 147, 70],  // food
    [199, 0, 251, 34],  // wood
    [95, 0, 147, 34],   // stone
    [147, 0, 199, 35],  // gold
    [147, 35, 199, 70], // iron
];

/// Fractional rectangles from `dbuiforms.csv`, `dbuiback.csv`, and `dbuicontrols.csv` (form 27).
pub(super) const RECT_FORM: [f32; 4] = [0.04398827, 0.06518905, 0.95796674, 0.84745765];
const RECT_PANEL: [f32; 4] = [0.042033236, 0.06258149, 0.9599218, 0.84745765];
const RECT_TITLE: [f32; 4] = [0.05376344, 0.06518905, 0.9481916, 0.11734029];

const HDR_Y0: f32 = 0.11734029;
const HDR_Y1: f32 = 0.14863104;
const LOCAL_Y0: f32 = 0.15384616;
const LOCAL_Y1: f32 = 0.1851369;
const FIRST_ROW_Y0: f32 = 0.19295958;
const ROW_STEP_Y: f32 = 0.03911343;
const ROW_HEIGHT: f32 = 0.03129075;

const COL_STATUS: [f32; 2] = [0.05083089, 0.074291304];
const COL_CHAT: [f32; 2] = [0.08211144, 0.10068426];
const COL_NAME: [f32; 2] = [0.10752688, 0.30596286];
const COL_CIV: [f32; 2] = [0.3088954, 0.50635386];
const COL_STANCE: [f32; 2] = [0.5092864, 0.62463343];
const COL_ALLY: [f32; 2] = [0.65493643, 0.6735093];
const COL_RESOURCES: [[f32; 2]; 5] = [
    [0.7038123, 0.75171065],
    [0.75268817, 0.8005865],
    [0.80156404, 0.8494624],
    [0.8504399, 0.8983382],
    [0.8993157, 0.94721407],
];

const RECT_OK: [f32; 4] = [0.058651026, 0.7887875, 0.25317693, 0.82659715];
const RECT_CLEAR: [f32; 4] = [0.40273705, 0.7887875, 0.597263, 0.82659715];
const RECT_CANCEL: [f32; 4] = [0.7478006, 0.7887875, 0.9423265, 0.82659715];

/// One visible opponent row in the diplomacy table.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OpponentRow {
    /// Toolkit row index (0..15) used for layout & probe keys.
    pub row_index: usize,
    pub player_id: PlayerId,
    pub name: String,
    pub civilization: String,
    pub human: bool,
    /// Whether the opponent currently treats the local player as friendly.
    pub their_stance_friendly: bool,
    /// Whether the local player's Ally checkbox is checked for this opponent.
    pub allied: bool,
    /// Whether the local player's Custom Chat checkbox is checked for this opponent.
    pub custom_chat: bool,
    /// Pending tribute amounts `[Food, Wood, Stone, Gold, Iron]`.
    pub tributes: [u32; 5],
    /// port: a computer's AI and difficulty (the difficulty an index into [`Snapshot::difficulties`]); None for a
    /// human
    pub computer: Option<ComputerChoice>,
    /// port: the dialog's choice of them (OK sends it where it differs)
    pub chosen: Option<ComputerChoice>,
    /// The game named this computer: its AI is shown in place of the name.
    pub default_name: bool,
    /// Tint for the player's name.
    pub color: Option<[u8; 3]>,
}

impl OpponentRow {
    fn control(&self, cell: Cell) -> Control {
        Control::Row(self.row_index as u32, cell)
    }
}

/// Snapshot of the diplomacy dialog's labels, local player info, and opponent rows (read on the UI thread).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub title: String,
    pub chat_header: String,
    pub player_header: String,
    pub civ_header: String,
    pub stance_header: String,
    pub ally_header: String,
    pub ok_label: String,
    pub clear_label: String,
    pub cancel_label: String,
    pub friendly_label: String,
    pub hostile_label: String,
    pub local_name: String,
    pub local_civ: String,
    /// Tint for the local player's name.
    pub local_color: Option<[u8; 3]>,
    pub local_resources: [i32; 5],
    pub teams_locked: bool,
    pub rows: Vec<OpponentRow>,
    /// port: the difficulties' names (gameoptions.yaml `difficulties`)
    pub difficulties: Vec<String>,
    /// port: the AIs a computer's menu offers (the LAN lobby's player menu's)
    pub computer_ais: Vec<ComputerAi>,
    /// port: whether this player may change the computers' AI and difficulty (the host of a multiplayer game without
    /// Lock Difficulty, a single player)
    pub computer_changes: bool,
}

impl Snapshot {
    /// port: a computer row's name cell: "<AI> (<difficulty>)" (the lobby's names), "<name> (<difficulty>)" for the
    /// classic with a name of its own; a human's name.
    fn name_label(&self, row: &OpponentRow) -> String {
        let Some(c) = row.chosen else { return row.name.clone() };
        let difficulty = c.difficulty.and_then(|d| self.difficulties.get(usize::from(d))).map_or("", String::as_str);
        let own_name = c.engine == ComputerEngine::Classic && !row.default_name;
        let ais = if own_name { &[][..] } else { &self.computer_ais };
        computer_menu::label(ais, c.engine, &row.name, difficulty)
    }

    /// port: the computers a computer row's menu offers (each AI at each of its difficulties)
    fn computer_menu(&self) -> Vec<ComputerChoice> {
        computer_menu::choices(&self.computer_ais)
    }

    #[cfg(not(target_os = "unknown"))]
    pub fn read(host: &mut impl DiplomacyHost, sim_world: &mut ee_sim::World) -> Snapshot {
        let mut string =
            |id: u32, sim_world: &mut ee_sim::World| String::from_utf8_lossy(&host.string(id, sim_world)).into_owned();
        let title = string(string_ids::IDS_ALLIANCES_TRIBUTES, sim_world);
        let chat_header = string(string_ids::IDS_MENU_CHAT, sim_world);
        let player_header = string(string_ids::IDS_GAME_PLAYER_NAME, sim_world);
        let civ_header = string(string_ids::IDS_CIVILIZATION_NAME, sim_world);
        let stance_header = string(string_ids::IDS_DISPOSITION, sim_world);
        let ally_header = string(string_ids::IDS_SETUP_ALLY, sim_world);
        let ok_label = string(string_ids::IDS_MENU_OK, sim_world);
        let clear_label = string(string_ids::IDS_CLEAR_TRIBUTES, sim_world);
        let cancel_label = string(string_ids::IDS_MENU_CANCEL, sim_world);
        let friendly_label = string(string_ids::IDS_FRIENDLY, sim_world);
        let hostile_label = string(string_ids::IDS_HOSTILE, sim_world);
        let name_ids: Vec<i32> =
            crate::gamecpp::database::data().rules.game_options.difficulties.iter().map(|d| d.name_id).collect();
        let difficulties: Vec<String> = name_ids.into_iter().map(|id| string(id as u32, sim_world)).collect();

        let current = host.current_player(sim_world);
        let teams_locked = host.teams_locked(sim_world);
        let multiplayer = host.is_multiplayer(sim_world);
        // the host's (or a single player's), and none under Lock Difficulty
        let computer_changes = (!multiplayer || host.is_server(sim_world)) && !host.difficulty_locked(sim_world);
        let computer_ais = host.computer_ais();
        let num_players = host.player_count(sim_world);

        let local = current.and_then(|player| Some((player, host.player(player, sim_world)?)));
        let Some((current, local)) = local else {
            return Snapshot {
                title,
                chat_header,
                player_header,
                civ_header,
                stance_header,
                ally_header,
                ok_label,
                clear_label,
                cancel_label,
                friendly_label,
                hostile_label,
                teams_locked,
                difficulties,
                computer_ais,
                computer_changes,
                ..Default::default()
            };
        };

        let local_name = String::from_utf8_lossy(&host.player_name(current, sim_world)).into_owned();
        let local_civ = String::from_utf8_lossy(&host.civilization_name(current, sim_world)).into_owned();
        let mut local_resources = local.resources;
        for (k, slot) in local_resources.iter_mut().enumerate() {
            let live = host.label_number(Control::Amount(Resource::ALL[k]));
            if live != 0 || local.resources[k] == 0 {
                *slot = live;
            }
        }

        let mut rows = Vec::new();
        for (row_index, opponent) in (0..DS_MAX_ROWS).zip(opponents(num_players, local.player_id)) {
            let cell = |cell| Control::Row(row_index as u32, cell);
            if let Some(p) = host.player(opponent, sim_world) {
                let hidden = p.observer || (p.human && !p.has_slot) || p.game_result == 2;
                if !hidden {
                    let name = String::from_utf8_lossy(&host.player_name(opponent, sim_world)).into_owned();
                    let civilization =
                        String::from_utf8_lossy(&host.civilization_name(opponent, sim_world)).into_owned();
                    let their_stance_friendly = p.enemies[local.player_id.index()] == 0;
                    let custom_chat = host.checked(cell(Cell::CustomChat));
                    let allied = host.checked(cell(Cell::Allied));
                    let mut tributes = [0u32; 5];
                    for (resource, amount) in Resource::ALL.into_iter().zip(&mut tributes) {
                        *amount = host.tribute(cell(Cell::Tribute(resource))) as u32;
                    }
                    rows.push(OpponentRow {
                        row_index,
                        player_id: opponent,
                        name,
                        civilization,
                        human: p.human,
                        their_stance_friendly,
                        allied,
                        custom_chat,
                        tributes,
                        computer: p.computer,
                        chosen: p.computer,
                        default_name: p.default_name,
                        color: host.player_color(opponent, sim_world).map(color_bytes),
                    });
                }
            }
        }

        Snapshot {
            title,
            chat_header,
            player_header,
            civ_header,
            stance_header,
            ally_header,
            ok_label,
            clear_label,
            cancel_label,
            friendly_label,
            hostile_label,
            local_name,
            local_civ,
            local_color: host.player_color(current, sim_world).map(color_bytes),
            local_resources,
            teams_locked,
            rows,
            difficulties,
            computer_ais,
            computer_changes,
        }
    }
}

/// Messages produced by the Diplomacy dialog widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    ToggleChat(usize, bool),
    ToggleAlly(usize, bool),
    RaiseTribute {
        row: usize,
        resource: usize,
    },
    LowerTribute {
        row: usize,
        resource: usize,
    },
    /// port: a computer row's menu opened (closed when open)
    ToggleComputerMenu(usize),
    /// port: a computer row's menu's line chosen (row, line)
    ChooseComputer(usize, usize),
    Ok,
    ClearTributes,
    Cancel,
}

// Only row controls appear in actions. Use the form's own checked
// numbering for the wire representation.
mod row_control {
    use super::Control;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(control: &Control, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(control.number())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Control, D::Error> {
        Control::in_rows(u32::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("Invalid diplomacy cell"))
    }
}

/// Actions sent from the graphics thread back to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// A check box (custom chat or allied) set on the screen's model (its check fires the diplomacy
    /// event the open hung on it).
    ToggleCheckbox {
        #[serde(with = "row_control")]
        control: Control,
        checked: bool,
    },
    /// Dispatch a tribute raise/lower event with the target button control as the event entity.
    TributeClick {
        #[serde(with = "row_control")]
        control: Control,
        event: DiplomacyEvent,
    },
    /// Dispatch a form-level diplomacy event (`Clear`, `Cancel`).
    Event(DiplomacyEvent),
    /// OK: port: each changed computer sent (player, AI and difficulty), then the
    /// `DiplomacyEvent::Accept` event.
    Ok { computers: Vec<(PlayerId, ComputerChoice)> },
}

/// Graphics assets (`EEGenericBack` panel skin, `uicontrols` checkbox skin, resource icons, and network status icon).
#[derive(Clone)]
pub struct Assets {
    panel: PanelSkin,
    checkbox: ToggleSkin,
    resource_icons: [iced_core::image::Handle; 5],
    status_icon: iced_core::image::Handle,
    /// port: the combo box arrow (`uicontrols`) a computer's name cell shows its menu by
    combo_arrow: iced_core::image::Handle,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        let swatch = |r: u8, g: u8, b: u8| -> iced_core::image::Handle {
            let mut pixels = Vec::with_capacity(16 * 16 * 4);
            for _ in 0..(16 * 16) {
                pixels.extend_from_slice(&[r, g, b, 255]);
            }
            ee_iced::Rgba { width: 16, height: 16, pixels, scale: 1 }.handle()
        };
        Assets {
            panel: theme::synthetic_panel_skin(),
            checkbox: theme::synthetic_control_skins().checkbox,
            resource_icons: [
                swatch(200, 60, 40),
                swatch(140, 95, 50),
                swatch(150, 150, 160),
                swatch(220, 185, 45),
                swatch(120, 135, 155),
            ],
            status_icon: swatch(180, 180, 180),
            combo_arrow: swatch(160, 160, 170),
            fonts: fonts(&UiDb::repo()).expect("form 27's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let panel = theme::load_panel_skin()?;
        let checkbox = theme::load_control_skins()?.checkbox;
        let hud_sheet = theme::texture("ingamebackground_01a")?;
        let resource_icons = std::array::from_fn(|k| {
            let [l, t, r, b] = RES_ICON_UVS[k];
            hud_sheet.cut(l..r, t..b).handle()
        });
        let net_sheet = theme::texture("network")?;
        let status_icon = net_sheet.cut(0..24, 0..24).handle();
        // the combo box arrow, as Random Map Setup's boxes cut it (logical pixels: a pack picture keeps its own)
        let controls = theme::texture("uicontrols")?;
        let combo_arrow = controls.cut(100..120, 20..40).handle();
        Ok(Assets { panel, checkbox, resource_icons, status_icon, combo_arrow, fonts: fonts(db)? })
    }
}

/// Diplomacy & Tribute dialog state on the graphics thread.
pub struct DiplomacyDialog {
    assets: Assets,
    snapshot: Snapshot,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
    /// port: the computer row whose menu is open
    open_menu: Option<usize>,
}

/// The columns that have a heading.
const HEADINGS: [Cell; 5] = [Cell::CustomChat, Cell::Name, Cell::Civilization, Cell::Stance, Cell::Allied];

/// The fonts of the dialog's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    let mut controls =
        vec![Control::Title, Control::Name, Control::Civilization, Control::Ok, Control::Clear, Control::Cancel];
    controls.extend(HEADINGS.map(Control::Heading));
    controls.extend(Resource::ALL.map(Control::Amount));
    for row in 0..ROWS {
        controls.extend([Cell::Name, Cell::Civilization, Cell::Stance].map(|cell| Control::Row(row, cell)));
        controls.extend(Resource::ALL.map(|resource| Control::Row(row, Cell::Tribute(resource))));
    }
    let controls: Vec<u32> = controls.into_iter().map(Control::number).collect();
    db.screen_fonts(&[(ScreenId::Diplomacy, &controls)])
}
/// The local player's resource amounts (`d_players_*_label`, number labels): rows 120 to 139, under the icons.
const LOCAL_RES_Y0: f32 = 0.15645372;
const LOCAL_RES_Y1: f32 = 0.18122555;

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => iced_widget::Space::new().into(),
    }
}

pub(crate) fn ok_button_rect(size: Size) -> Rectangle {
    theme::scale_frac_rect(RECT_OK, size)
}

pub(crate) fn clear_button_rect(size: Size) -> Rectangle {
    theme::scale_frac_rect(RECT_CLEAR, size)
}

pub(crate) fn cancel_button_rect(size: Size) -> Rectangle {
    theme::scale_frac_rect(RECT_CANCEL, size)
}

impl DiplomacyDialog {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        DiplomacyDialog { assets, snapshot, fonts: FontCache::default(), open_menu: None }
    }

    /// Replaces the snapshot when form 27 opens or refreshes after a tribute/clear action.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.open_menu = None;
    }

    /// Tribute replies can arrive while the user is choosing an AI.
    /// Preserve local choices and the open drop-down until OK or Cancel.
    pub fn refresh_snapshot(&mut self, mut snapshot: Snapshot) {
        for row in &mut snapshot.rows {
            if let Some(old) =
                self.snapshot.rows.iter().find(|r| r.player_id == row.player_id && r.computer == row.computer)
            {
                row.chosen = old.chosen;
            }
        }
        self.snapshot = snapshot;
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Processes a widget message; returns an [`Action`] for the UI thread.
    pub fn update(&mut self, message: Message) -> Option<Action> {
        // port: any other press closes a computer's open menu
        let open_menu = self.open_menu.take();
        match message {
            Message::ToggleChat(idx, checked) => {
                let row = self.snapshot.rows.get_mut(idx)?;
                row.custom_chat = checked;
                Some(Action::ToggleCheckbox { control: row.control(Cell::CustomChat), checked })
            }
            Message::ToggleAlly(idx, checked) => {
                if self.snapshot.teams_locked {
                    return None;
                }
                let row = self.snapshot.rows.get_mut(idx)?;
                row.allied = checked;
                Some(Action::ToggleCheckbox { control: row.control(Cell::Allied), checked })
            }
            Message::RaiseTribute { row, resource } => {
                let resource = *Resource::ALL.get(resource)?;
                let r = self.snapshot.rows.get(row)?;
                Some(Action::TributeClick {
                    control: r.control(Cell::Tribute(resource)),
                    event: DiplomacyEvent::TributeRaise,
                })
            }
            Message::LowerTribute { row, resource } => {
                let resource = *Resource::ALL.get(resource)?;
                let r = self.snapshot.rows.get(row)?;
                Some(Action::TributeClick {
                    control: r.control(Cell::Tribute(resource)),
                    event: DiplomacyEvent::TributeLower,
                })
            }
            Message::ToggleComputerMenu(idx) => {
                let row = self.snapshot.rows.get(idx)?;
                let offered = self.snapshot.computer_changes && !self.snapshot.computer_ais.is_empty();
                if offered && row.computer.is_some() && open_menu != Some(idx) {
                    self.open_menu = Some(idx);
                }
                None
            }
            Message::ChooseComputer(idx, line) => {
                let choice = *self.snapshot.computer_menu().get(line)?;
                let row = self.snapshot.rows.get_mut(idx)?;
                if row.computer.is_some() {
                    row.chosen = Some(choice);
                }
                None
            }
            Message::Ok => {
                let changed = self.snapshot.rows.iter().filter(|r| r.chosen != r.computer);
                let computers = changed.filter_map(|r| Some((r.player_id, r.chosen?))).collect();
                Some(Action::Ok { computers })
            }
            Message::ClearTributes => {
                for row in &mut self.snapshot.rows {
                    row.tributes = [0; 5];
                }
                Some(Action::Event(DiplomacyEvent::Clear))
            }
            Message::Cancel => Some(Action::Event(DiplomacyEvent::Cancel)),
        }
    }

    /// Lays out form 27 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        // Silver-framed panel (`diplomacy_background`, row 18: `attr=(1,0,0)` small corners, opacity 0.5),
        // clipped to form 27's `dbuiforms.csv` bounds (`RECT_FORM`) so its 2px overhang matches the toolkit.
        let pr = theme::scale_frac_rect(RECT_PANEL, size);
        let fr = theme::scale_frac_rect(RECT_FORM, size);
        layers.push(theme::place(
            SkinnedPanel::new(self.assets.panel.clone(), 0.5, false, sx, sy).clip_to(fr),
            pr.x,
            pr.y,
            Length::Fixed(pr.width),
            Length::Fixed(pr.height),
        ));

        // Title (`d_diplomacy_title_label`, control 0: `times_new_roman24_bold`, white)
        let tr = theme::scale_frac_rect(RECT_TITLE, size);
        let fonts = &self.assets.fonts;
        let font = |control: Control| fonts.of(ScreenId::Diplomacy, control.number());
        let designed_height = fonts.designed_height(ScreenId::Diplomacy);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        let title =
            placed(tk.label(&self.snapshot.title, tr, font(Control::Title), 0.0, Align::Center, false, Color::WHITE));
        layers.push(theme::place(title, tr.x, tr.y, Length::Fixed(tr.width), Length::Fixed(tr.height)));

        // Column headers (controls 1..=10)
        let place_hdr = |label: &str, control: Control, cols: [f32; 2], align: Align| -> Element<'_, Message, R> {
            let r = theme::scale_frac_rect([cols[0], HDR_Y0, cols[1], HDR_Y1], size);
            let w = placed(tk.label(label, r, font(control), 0.0, align, false, Color::WHITE));
            theme::place(w, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
        };
        // the Chat heading is right-aligned (`d_chat_label`), the others centred
        layers.push(place_hdr(
            &self.snapshot.chat_header,
            Control::Heading(HEADINGS[0]),
            [0.058651026, 0.10654937],
            Align::Right,
        ));
        layers.push(place_hdr(&self.snapshot.player_header, Control::Heading(HEADINGS[1]), COL_NAME, Align::Center));
        layers.push(place_hdr(&self.snapshot.civ_header, Control::Heading(HEADINGS[2]), COL_CIV, Align::Center));
        layers.push(place_hdr(&self.snapshot.stance_header, Control::Heading(HEADINGS[3]), COL_STANCE, Align::Center));
        layers.push(place_hdr(
            &self.snapshot.ally_header,
            Control::Heading(HEADINGS[4]),
            [0.62561095, 0.70185727],
            Align::Center,
        ));
        for (k, cols) in RES_ICON_COLS.iter().enumerate() {
            let r = theme::scale_frac_rect([cols[0], RES_ICON_Y0, cols[1], RES_ICON_Y1], size);
            let icon = image(self.assets.resource_icons[k].clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill);
            layers.push(theme::place(icon, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Local player row (controls 11..=18: `tahoma_14`, white, centered, `mBackgroundOpacity = 0.3`)
        let row_font = theme::sans(iced_core::font::Weight::Normal);
        let cell_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.3);
        // Keep one size for every row. Only an editable computer has an arrow beside its name.
        let name_rect = theme::scale_frac_rect([COL_NAME[0], LOCAL_Y0, COL_NAME[1], LOCAL_Y1], size);
        let arrow_w = if self.menu_offered() { (20.0 * sy).round() } else { 0.0 };
        let name_text_rect = Rectangle { width: name_rect.width - arrow_w, ..name_rect };
        let names: Vec<_> = self.snapshot.rows.iter().map(|row| self.snapshot.name_label(row)).collect();
        let name_font = tk.table_name_font(
            self.snapshot
                .rows
                .iter()
                .zip(&names)
                .filter(|(row, _)| row.computer.is_some())
                .map(|(_, name)| name.as_str()),
            name_text_rect,
            cell_font(&tk, font(Control::Name), name_rect),
        );
        let place_name = |label: &str, color: Option<[u8; 3]>, y0: f32, y1: f32| -> Element<'_, Message, R> {
            let r = theme::scale_frac_rect([COL_NAME[0], y0, COL_NAME[1], y1], size);
            let label = tk.ellipsized_name(label, r, name_font);
            let text = tk.label(&label, r, name_font, 0.0, Align::Center, false, readable_name_color(color));
            let c = iced_widget::container(placed(text)).width(Length::Fill).height(Length::Fill).style(move |_| {
                iced_widget::container::Style { background: Some(cell_bg.into()), ..Default::default() }
            });
            theme::place(c, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
        };
        let place_cell =
            |label: String, control: Control, cols: [f32; 2], y0: f32, y1: f32| -> Element<'_, Message, R> {
                let r = theme::scale_frac_rect([cols[0], y0, cols[1], y1], size);
                let c = iced_widget::container(placed(tk.label(
                    &label,
                    r,
                    font(control),
                    0.0,
                    Align::Center,
                    false,
                    Color::WHITE,
                )))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| iced_widget::container::Style {
                    background: Some(cell_bg.into()),
                    ..Default::default()
                });
                theme::place(c, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
            };

        // Status icon helper (`menu::diplomacy`: `HUMAN_COLOUR` / `COMPUTER_COLOUR` behind `network.sst`)
        let human_bg = Color::from_rgb(0.667, 0.616, 0.0);
        let computer_bg = Color::from_rgb(0.85, 0.85, 0.85);
        let place_status = |y0: f32, y1: f32, bg_color: Color| -> Element<'_, Message, R> {
            let sr = theme::scale_frac_rect([COL_STATUS[0], y0, COL_STATUS[1], y1], size);
            let icon = iced_widget::container(
                image(self.assets.status_icon.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| iced_widget::container::Style { background: Some(bg_color.into()), ..Default::default() });
            theme::place(icon, sr.x, sr.y, Length::Fixed(sr.width), Length::Fixed(sr.height))
        };

        // Local status indicator (`textures\Network.sst`, control 11)
        layers.push(place_status(LOCAL_Y0, LOCAL_Y1, human_bg));

        layers.push(place_name(&self.snapshot.local_name, self.snapshot.local_color, LOCAL_Y0, LOCAL_Y1));
        layers.push(place_cell(self.snapshot.local_civ.clone(), Control::Civilization, COL_CIV, LOCAL_Y0, LOCAL_Y1));
        for (k, amount) in self.snapshot.local_resources.iter().enumerate() {
            layers.push(place_cell(
                amount.to_string(),
                Control::Amount(Resource::ALL[k]),
                COL_RESOURCES[k],
                LOCAL_RES_Y0,
                LOCAL_RES_Y1,
            ));
        }

        // Opponent rows (controls 19..=183)
        let mut cb_skin = self.assets.checkbox.clone();
        cb_skin.icon_size = 19.0;
        let mut tribute_skin = theme::flat_button_skin(0.0, 15.0 * sy);
        tribute_skin.font = row_font;

        for (idx, row) in self.snapshot.rows.iter().enumerate() {
            let y0 = FIRST_ROW_Y0 + (row.row_index as f32) * ROW_STEP_Y;
            let y1 = y0 + ROW_HEIGHT;

            // Status indicator (`textures\Network.sst`)
            layers.push(place_status(y0, y1, if row.human { human_bg } else { computer_bg }));

            // Custom chat checkbox
            let cr = theme::scale_frac_rect([COL_CHAT[0], y0, COL_CHAT[1], y1], size);
            let chat_key = CHAT_KEYS.get(row.row_index).copied().unwrap_or("chat");
            let chat_cb = SkinnedToggle::new(cb_skin.clone(), chat_key, String::new(), row.custom_chat)
                .on_press(Message::ToggleChat(idx, !row.custom_chat));
            layers.push(theme::place(chat_cb, cr.x, cr.y, Length::Fixed(cr.width), Length::Fixed(cr.height)));

            // Name, Civilization, and Stance (`tahoma_14`, white, centered); port: a computer's name with its AI and
            // difficulty, for a player who may change them a box with the combo arrow that opens their menu
            // (highlighted when changed)
            let name = &names[idx];
            if row.computer.is_some() && self.menu_offered() {
                let nr = theme::scale_frac_rect([COL_NAME[0], y0, COL_NAME[1], y1], size);
                let mut skin = tribute_skin.clone();
                if row.chosen != row.computer {
                    skin.text_color = theme::BUTTON_FOCUS_COLOR;
                    skin.border_color = theme::BUTTON_FOCUS_COLOR;
                }
                let key = COMPUTER_KEYS.get(row.row_index).copied().unwrap_or("computer");
                let text_rect = Rectangle { width: nr.width - arrow_w, ..nr };
                let color = if row.chosen != row.computer { skin.text_color } else { readable_name_color(row.color) };
                let shown = tk.ellipsized_name(name, text_rect, name_font);
                let label = tk.label(&shown, text_rect, name_font, 0.0, Align::Center, false, color);
                let button = FlatButton::new(skin, key, name.clone())
                    .placed_label(label)
                    .on_press(Message::ToggleComputerMenu(idx));
                layers.push(theme::place(button, nr.x, nr.y, Length::Fixed(nr.width), Length::Fixed(nr.height)));
                let arrow = image(self.assets.combo_arrow.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill);
                let ax = nr.x + nr.width - arrow_w;
                layers.push(theme::place(arrow, ax, nr.y, Length::Fixed(arrow_w), Length::Fixed(nr.height)));
            } else {
                layers.push(place_name(name, row.color, y0, y1));
            }
            layers.push(place_cell(row.civilization.clone(), row.control(Cell::Civilization), COL_CIV, y0, y1));
            let stance_text = if row.their_stance_friendly {
                self.snapshot.friendly_label.clone()
            } else {
                self.snapshot.hostile_label.clone()
            };
            layers.push(place_cell(stance_text, row.control(Cell::Stance), COL_STANCE, y0, y1));

            // Ally checkbox (disabled when teams are locked)
            let ar = theme::scale_frac_rect([COL_ALLY[0], y0, COL_ALLY[1], y1], size);
            let ally_key = ALLY_KEYS.get(row.row_index).copied().unwrap_or("ally");
            let mut ally_cb = SkinnedToggle::new(cb_skin.clone(), ally_key, String::new(), row.allied);
            if !self.snapshot.teams_locked {
                ally_cb = ally_cb.on_press(Message::ToggleAlly(idx, !row.allied));
            }
            layers.push(theme::place(ally_cb, ar.x, ar.y, Length::Fixed(ar.width), Length::Fixed(ar.height)));

            // Five tribute buttons
            for (res, &amount) in row.tributes.iter().enumerate() {
                let tr = theme::scale_frac_rect([COL_RESOURCES[res][0], y0, COL_RESOURCES[res][1], y1], size);
                let mut skin = tribute_skin.clone();
                if amount > 0 {
                    skin.text_color = theme::BUTTON_FOCUS_COLOR;
                    skin.border_color = theme::BUTTON_FOCUS_COLOR;
                }
                let tkey = TRIBUTE_KEYS.get(row.row_index).and_then(|r| r.get(res)).copied().unwrap_or("tribute");
                let placed_amount = tk.button(
                    &amount.to_string(),
                    tr,
                    font(row.control(Cell::Tribute(Resource::ALL[res]))),
                    2.0,
                    skin.text_color,
                );
                let btn = FlatButton::new(skin, tkey, amount.to_string())
                    .placed_label(placed_amount)
                    .on_press(Message::RaiseTribute { row: idx, resource: res });
                let btn =
                    iced_widget::mouse_area(btn).on_right_release(Message::LowerTribute { row: idx, resource: res });
                layers.push(theme::place(btn, tr.x, tr.y, Length::Fixed(tr.width), Length::Fixed(tr.height)));
            }
        }

        // Bottom buttons (controls 184, 185, 186: `bgOp=0.5`, `tahoma_14`): OK, Clear Tributes, Cancel
        let mut btn_skin = theme::flat_button_skin(0.5, 15.0 * sy);
        btn_skin.font = row_font;

        let okr = ok_button_rect(size);
        layers.push(theme::place(
            FlatButton::new(btn_skin.clone(), "ok", self.snapshot.ok_label.clone())
                .placed_label(tk.button(&self.snapshot.ok_label, okr, font(Control::Ok), 2.0, Color::WHITE))
                .on_press(Message::Ok),
            okr.x,
            okr.y,
            Length::Fixed(okr.width),
            Length::Fixed(okr.height),
        ));

        let clr = clear_button_rect(size);
        layers.push(theme::place(
            FlatButton::new(btn_skin.clone(), "clear_tributes", self.snapshot.clear_label.clone())
                .placed_label(tk.button(&self.snapshot.clear_label, clr, font(Control::Clear), 2.0, Color::WHITE))
                .on_press(Message::ClearTributes),
            clr.x,
            clr.y,
            Length::Fixed(clr.width),
            Length::Fixed(clr.height),
        ));

        let canr = cancel_button_rect(size);
        layers.push(theme::place(
            FlatButton::new(btn_skin, "cancel", self.snapshot.cancel_label.clone())
                .placed_label(tk.button(&self.snapshot.cancel_label, canr, font(Control::Cancel), 2.0, Color::WHITE))
                .on_press(Message::Cancel),
            canr.x,
            canr.y,
            Length::Fixed(canr.width),
            Length::Fixed(canr.height),
        ));

        // port: a computer's open menu over everything (the toolkit's drop-down under its name cell)
        if let Some(popup) = self.open_menu.and_then(|idx| self.computer_menu_popup(idx, size, &tk)) {
            layers.push(popup);
        }

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }

    /// port: whether the computers' name cells open their menu (a player who may change them, AIs to offer).
    fn menu_offered(&self) -> bool {
        self.snapshot.computer_changes && !self.snapshot.computer_ais.is_empty()
    }

    /// port: computer row `idx`'s open menu: the lobby's computers ("<AI> (<difficulty>)"), its choice selected.
    fn computer_menu_popup<'a, R: UiRenderer + 'static>(
        &self,
        idx: usize,
        size: Size,
        tk: &TextLayout<'_>,
    ) -> Option<Element<'a, Message, R>> {
        let row = self.snapshot.rows.get(idx)?;
        let menu = self.snapshot.computer_menu();
        let lines: Vec<String> =
            menu.iter().map(|&c| self.snapshot.name_label(&OpponentRow { chosen: Some(c), ..row.clone() })).collect();
        let selected = row.chosen.and_then(|c| menu.iter().position(|&m| m == c));
        let y0 = FIRST_ROW_Y0 + (row.row_index as f32) * ROW_STEP_Y;
        let rect = theme::scale_frac_rect([COL_NAME[0], y0, COL_NAME[1], y0 + ROW_HEIGHT], size);
        // port: the names' font at their size, a line as high as a name cell
        let font = cell_font(tk, self.assets.fonts.of(ScreenId::Diplomacy, row.control(Cell::Name).number()), rect);
        super::drop_list::drop_list_pitched(
            rect,
            size,
            &lines,
            selected,
            tk,
            font,
            rect.height,
            "computer_menu",
            move |line| Message::ChooseComputer(idx, line),
        )
    }
}

#[cfg(not(target_os = "unknown"))]
fn color_bytes(color: [f32; 3]) -> [u8; 3] {
    color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// port: a name's text in its player's colour, lifted toward white (the hue kept) until its weighted sRGB brightness is at
/// least [`NAME_BRIGHTNESS`]: dark blue, red or purple text stays readable on the dialog's near-black cells. White
/// when the colour is not known.
fn readable_name_color(color: Option<[u8; 3]>) -> Color {
    let Some(rgb) = color else { return Color::WHITE };
    let c = rgb.map(|v| f32::from(v) / 255.0);
    let brightness = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let mix = if brightness < NAME_BRIGHTNESS { (NAME_BRIGHTNESS - brightness) / (1.0 - brightness) } else { 0.0 };
    Color::from_rgb(c[0] + (1.0 - c[0]) * mix, c[1] + (1.0 - c[1]) * mix, c[2] + (1.0 - c[2]) * mix)
}

/// The least weighted sRGB brightness of a player's name in the dialog (white is 1).
const NAME_BRIGHTNESS: f32 = 0.6;

/// port: `font` fixed at the size a name cell `rect` (no border) gives it, so a computer's menu box and its list draw
/// as large as the players' names whatever their own boxes' heights.
fn cell_font(tk: &TextLayout<'_>, font: ControlFont, rect: Rectangle) -> ControlFont {
    match tk.fonts.control_px(font, rect, 0.0, tk.window_height, tk.designed_height) {
        Some(px) => ControlFont { px, scale: FontScale::Table, ..font },
        None => font,
    }
}

#[cfg(test)]
#[path = "diplomacy_tests.rs"]
mod tests;
