//! The post-game summary screen (form 25, `post_game_summary_screen`) in iced: the victory/defeat backdrop,
//! the seven tabs (Summary, Time Line, Military, Economy, Epoch, Society, Misc), the player roster with colour
//! badges and Time Line series checkboxes, proportional stat bars with gold-star leaders, Next Graph cycling,
//! and the Exit button (`PostGameEvent::Exit`).
//!
//! All tab switches, checkbox toggles, Next Graph presses, and Exit dispatch through `menu::post_game::dispatch`
//! over `PostGameHost`, keeping preferences (`last_open_post_game_stats_page`), campaign progression, and stats reports
//! identical to the toolkit form.

use super::ScreenId;
use ee_base::string_ids;
use ee_iced::{Element, FlatButton, PanelSkin, SkinnedPanel, SkinnedToggle, UiRenderer};
#[cfg(not(target_os = "unknown"))]
use ee_sim::units::player_stats::Statistic;
use iced_core::layout::{self, Layout};
use iced_core::widget::{tree, Widget};
use iced_core::{mouse, renderer, Background, Border, Color, ContentFit, Length, Rectangle, Size};
use iced_widget::{container, image, Space, Stack};

use super::theme::{self, ControlSkins, BEVEL_DARK, BEVEL_LIGHT, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout, ToggleBox};
use super::ui_db::{ScreenFonts, UiDb};
#[cfg(not(target_os = "unknown"))]
use crate::menu::post_game::{
    EeScreensPgsHistory, EeScreensPgsRecord, HistoryGraphs, PostGameHost, TIMELINE_GRAPH_IDS,
};
use crate::menu::post_game::{PostGameEvent, Tab, TIMELINE_GRAPH_COUNT};

/// The help banner's delay (`dbuiforms.csv` post_game_summary_screen: `mHelpTextTimeDelay` 800).
pub const HELP_DELAY: theme::HelpDelay = theme::HelpDelay::ms(800);

/// Panel rectangles (`dbuiback.csv`: `post_game_summary_graph_bg`) and control rectangles (`dbuicontrols.csv`).
const MAIN_PANEL_RECT: [f32; 4] = [0.029325513, 0.08604954, 0.9814272, 0.9322034];
const TITLE_RECT: [f32; 4] = [0.019550342, 0.09778357, 0.9814272, 0.14341591];
const GRAPH_RECT: [f32; 4] = [0.24437928, 0.15645371, 0.9237537, 0.85397655];
pub(crate) const EXIT_RECT: [f32; 4] = [0.40273705, 0.9387223, 0.5982405, 0.9713168];
pub(crate) const NEXT_GRAPH_RECT: [f32; 4] = [0.5102639, 0.85528034, 0.65786904, 0.88135594];

/// Maximum players listed on the post-game summary (`dbuicontrols.csv` controls 1..=16).
pub const MAX_PLAYERS: usize = 16;

/// Player checkbox probe keys in toolkit control order (controls 17..=32).
const PLAYER_CHECKBOX_KEYS: [&str; MAX_PLAYERS] = [
    "player_1",
    "player_2",
    "player_3",
    "player_4",
    "player_5",
    "player_6",
    "player_7",
    "player_8",
    "player_9",
    "player_10",
    "player_11",
    "player_12",
    "player_13",
    "player_14",
    "player_15",
    "player_16",
];

const GRAPH_GRID_DIVISIONS: (u32, u32) = (15, 10);
const GRAPH_TEXT_SPACING: f32 = 5.0;
const GRAPH_BG_COLOR: Color = Color::from_rgba8(100, 100, 20, 0.5);
const GRAPH_GRID_COLOR: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.25);
const BAR_OPACITY: f32 = 0.38;
const EPOCH_BAR_OPACITY_ODD: f32 = 0.19;

/// Tab metadata in exact toolkit control order (controls 34..=40).
pub struct TabDef {
    pub tab: Tab,
    pub key: &'static str,
    pub label_id: u32,
    pub help_id: u32,
    pub rect: [f32; 4],
}

pub const TABS: [TabDef; 7] = [
    TabDef {
        tab: Tab::Summary,
        key: "tab_summary",
        label_id: string_ids::IDS_SUMMARY,
        help_id: string_ids::IDS_GO_TO_STATISTICS_SUMMARY_PAGE,
        rect: [0.109481916, 0.01303781, 0.30400783, 0.04432855],
    },
    TabDef {
        tab: Tab::TimeLine,
        key: "tab_timeline",
        label_id: string_ids::IDS_TIMELINE,
        help_id: string_ids::IDS_GO_TO_TIMELINE_PAGE,
        rect: [0.20723362, 0.045632333, 0.40175954, 0.07692308],
    },
    TabDef {
        tab: Tab::Military,
        key: "tab_military",
        label_id: string_ids::IDS_MILITARY,
        help_id: string_ids::IDS_GO_TO_MILITARY_STATISTICS_PAGE,
        rect: [0.30498534, 0.01303781, 0.49951124, 0.04432855],
    },
    TabDef {
        tab: Tab::Economy,
        key: "tab_economy",
        label_id: string_ids::IDS_ECONOMY,
        help_id: string_ids::IDS_GO_TO_ECONOMY_STATISTICS_PAGE,
        rect: [0.50048876, 0.01303781, 0.69501466, 0.04432855],
    },
    TabDef {
        tab: Tab::Epoch,
        key: "tab_epoch",
        label_id: string_ids::IDS_STATS_EPOCH,
        help_id: string_ids::IDS_GO_TO_EPOCH_TIMES_PAGE,
        rect: [0.40273705, 0.045632333, 0.597263, 0.07692308],
    },
    TabDef {
        tab: Tab::Society,
        key: "tab_society",
        label_id: string_ids::IDS_SOCIETY,
        help_id: string_ids::IDS_GO_TO_SOCIETY_STATISTICS_PAGE,
        rect: [0.6959922, 0.01303781, 0.89051807, 0.04432855],
    },
    TabDef {
        tab: Tab::Misc,
        key: "tab_misc",
        label_id: string_ids::IDS_MISCELLANEOUS,
        help_id: string_ids::IDS_GO_TO_MISCELLANEOUS_STATISTICS_PAGE,
        rect: [0.5982405, 0.045632333, 0.7927664, 0.07692308],
    },
];

/// One Time Line graph's title and per-player `(time_ms, value)` point series.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TimelineGraph {
    pub title: String,
    pub series: Vec<Vec<(i32, i32)>>,
}

/// Messages produced by the post-game summary widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    SelectTab(Tab),
    TogglePlayer(usize),
    NextGraph,
    Exit,
    Hover(Option<String>),
}

/// One player's computed statistics row read from `PostGameHost`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlayerStats {
    pub name: String,
    pub human: bool,
    pub colour: [f32; 3],
    pub team: u32,
    pub result: i32,
    /// Summary scores: `[military, economy, epoch, society]`.
    pub summary: [i32; 4],
    /// Military: `[units_killed, units_lost, buildings_razed, buildings_lost, conversions, largest_army]`.
    pub military: [u32; 6],
    /// Economy: `[food, wood, gold, stone, iron, total_collected, total_spent]`.
    pub economy: [u32; 7],
    /// Highest epoch reached (`values[12]`).
    pub epoch_reached: u32,
    /// Milliseconds at which the player reached each displayed epoch (`epoch_first..=epoch_last`).
    pub epoch_times: Vec<Option<u32>>,
    /// Society: `[wonders, heroes, villager_high, tribute_sent, tribute_received, research_count]`.
    pub society: [u32; 6],
    /// Misc: `[map_explored_pct, hot_keys, mouse_clicks, speed_rating]`.
    pub misc: [u32; 4],
}

impl PlayerStats {
    /// The team after the name.
    fn team_label(&self) -> String {
        if self.team > 0 {
            format!(" (T{})", self.team)
        } else {
            String::new()
        }
    }

    /// Computes all tab statistics from a raw `EeScreensPgsRecord` and `EeScreensPgsHistory`, matching
    /// `menu::post_game::build_graphs` and `open`.
    #[cfg(not(target_os = "unknown"))]
    pub fn from_record(name: String, rec: &EeScreensPgsRecord, history: &EeScreensPgsHistory) -> Self {
        let value = |stat| rec.value(stat);
        let seconds = (rec.end_time as f32 * 0.001).max(0.001);
        let mut gathered: u32 = 0;
        let mut spent: u32 = 0;
        let mut produced: u32 = 0;
        for series in Statistic::ALL {
            if let Some(kind) = series.resource() {
                gathered = gathered.wrapping_add(value(series));
                spent = spent.wrapping_add(rec.resources[kind.index()]);
                produced = produced.wrapping_add(history.levels[kind.stock_index() as usize]);
            }
        }
        gathered = gathered.wrapping_add(value(Statistic::TributeReceived));
        let net_spent = (produced.wrapping_sub(spent).wrapping_add(gathered) as i32).max(0) as u32;
        let speed = ((value(Statistic::HotKeys) as f32 * 3.0 + value(Statistic::MouseClicks) as f32) * 1000.0 / seconds
            + 0.5)
            .max(0.0) as u32;
        let map_pct = if history.tile_count > 0 {
            ((rec.territory as f32 / history.tile_count as f32) * 100.0 + 0.5).clamp(0.0, 100.0) as u32
        } else {
            0
        };

        PlayerStats {
            name,
            human: rec.human,
            colour: rec.colour,
            team: rec.team,
            result: rec.result,
            summary: [rec.military_score, rec.economy_score, rec.epoch_score, rec.tech_score],
            military: [
                value(Statistic::UnitsKilled),
                value(Statistic::UnitsLost),
                value(Statistic::BuildingsRazed),
                value(Statistic::BuildingsLost),
                value(Statistic::Conversions),
                value(Statistic::ArmySize),
            ],
            economy: [
                value(Statistic::Food),
                value(Statistic::Wood),
                value(Statistic::Gold),
                value(Statistic::Stone),
                value(Statistic::Iron),
                gathered,
                net_spent,
            ],
            epoch_reached: value(Statistic::Epoch),
            epoch_times: Vec::new(),
            society: [
                value(Statistic::Wonders),
                rec.increases,
                value(Statistic::Citizens),
                value(Statistic::TributeSent),
                value(Statistic::TributeReceived),
                value(Statistic::Research),
            ],
            misc: [map_pct, value(Statistic::HotKeys), value(Statistic::MouseClicks), speed],
        }
    }
}

/// Snapshot of localized strings, victory/defeat state, initial tab, and player statistics read when form 25 opens.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Texts {
    pub victory: bool,
    pub is_scenario: bool,
    pub initial_tab: Tab,
    pub main_title_prefix: String,
    pub spaced_dash: String,
    pub exit_label: String,
    pub next_graph_label: String,
    pub checkbox_help: String,
    pub over_time: String,
    pub game_time_axis: String,
    pub na_label: String,
    pub tab_labels: [String; 7],
    pub tab_helps: [String; 7],
    /// The titles of each tab's table, by the tab's place.
    pub column_titles: [Vec<String>; 7],
    pub epoch_labels: Vec<String>,
    pub timeline_graphs: Vec<TimelineGraph>,
    pub players: Vec<PlayerStats>,
}

#[cfg(not(target_os = "unknown"))]
fn read_str(host: &mut impl PostGameHost, id: u32) -> String {
    String::from_utf8_lossy(&host.string(id)).into_owned()
}

#[derive(Clone, Copy)]
struct BarColumnRange {
    min: i64,
    max: i64,
    prefer_low: bool,
}

impl BarColumnRange {
    fn metrics(self, val: i64) -> (f32, bool) {
        let frac = if self.max > 0 && val > 0 { (val as f32 / self.max as f32).clamp(0.0, 1.0) } else { 0.0 };
        let is_best = if self.prefer_low { val == self.min } else { val == self.max && val > 0 };
        (frac, is_best)
    }
}

/// A player's value in a column of a tab's table.
#[derive(Clone, Debug, PartialEq)]
struct StatCell {
    text: String,
    /// How much of the bar is filled, 0 to 1.
    filled: f32,
    /// The column's best value gets the gold star.
    best: bool,
}

fn format_epoch_time(ms: u32) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    format!("{hours}:{minutes:02}:{seconds:02}")
}

fn format_graph_value(value: f32) -> String {
    ((value + 0.5) as i32).to_string()
}

fn format_graph_time(ms: f32) -> String {
    let total_secs = (ms.max(0.0) / 1_000.0) as u32;
    let minutes = total_secs / 60;
    let seconds = total_secs % 60;
    format!("{minutes}:{seconds:02}")
}

impl PlayerStats {
    /// The player's row in a tab's table; empty for a tab without one.
    fn row(&self, tab: Tab) -> Vec<i64> {
        let counts = |values: &[u32]| values.iter().map(|&v| i64::from(v)).collect();
        match tab {
            Tab::Summary => self.summary.iter().map(|&v| i64::from(v)).collect(),
            Tab::Military => counts(&self.military),
            Tab::Economy => counts(&self.economy),
            Tab::Society => counts(&self.society),
            Tab::Misc => counts(&self.misc),
            Tab::TimeLine | Tab::Epoch => Vec::new(),
        }
    }
}

impl Texts {
    /// A tab's table, one row per player.
    fn stat_rows(&self, tab: Tab) -> Vec<Vec<StatCell>> {
        let values: Vec<Vec<i64>> = self.players.iter().take(MAX_PLAYERS).map(|p| p.row(tab)).collect();
        let cell = |c: usize, value: i64| {
            let column = || values.iter().map(|row| row[c]);
            let range = BarColumnRange {
                min: column().min().unwrap_or(0),
                max: column().max().unwrap_or(0),
                // the units and the buildings lost
                prefer_low: tab == Tab::Military && matches!(c, 1 | 3),
            };
            let (filled, best) = range.metrics(value);
            // the part of the map seen
            let unit = if tab == Tab::Misc && c == 0 { "%" } else { "" };
            StatCell { text: format!("{value}{unit}"), filled, best }
        };
        values.iter().map(|row| row.iter().enumerate().map(|(c, &value)| cell(c, value)).collect()).collect()
    }

    /// Reads all localized strings, victory/defeat result, initial tab, and player records from `host`.
    #[cfg(not(target_os = "unknown"))]
    pub fn read(host: &mut impl PostGameHost, sim_world: &mut ee_sim::World) -> Texts {
        let history = host.history(sim_world);
        Self::from_history(host, history)
    }

    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn from_history(host: &mut impl PostGameHost, history: EeScreensPgsHistory) -> Texts {
        let current_result =
            if history.current_record >= 0 { host.record(history.current_record as u32).result } else { 0 };
        let victory = current_result == 1;
        let page = host.page();
        let initial_tab = history.summary_page(page);

        let main_title_prefix = read_str(host, string_ids::IDS_POST_GAME_STATISTICS);
        let spaced_dash = read_str(host, string_ids::IDS_SPACED_DASH);
        let exit_label = read_str(host, string_ids::IDS_EXIT_GAME_SUMMARY);
        let next_graph_label = read_str(host, string_ids::IDS_NEXT_GRAPH);
        let checkbox_help = read_str(host, string_ids::IDS_CHECK_THIS_BOX_TO_DISPLAY);
        let over_time = read_str(host, string_ids::IDS_OVER_TIME);
        let game_time_axis = read_str(host, string_ids::IDS_GAME_TIME_MINUTES_SECONDS);
        let na_label = read_str(host, string_ids::IDS_N);

        let tab_labels = std::array::from_fn(|i| read_str(host, TABS[i].label_id));
        let tab_helps = std::array::from_fn(|i| read_str(host, TABS[i].help_id));
        let column_titles = Tab::ALL.map(|tab| {
            let columns = stat_table(tab).map_or(&[][..], |table| table.columns);
            columns.iter().map(|column| read_str(host, column.name)).collect()
        });

        let count = history.records.saturating_sub(1).min(MAX_PLAYERS as u32);
        let mut first_epoch = u32::MAX;
        let mut last_epoch = 0u32;
        let mut players = Vec::with_capacity(count as usize);
        for i in 1..=count {
            let rec = host.record(i);
            let max_ep = rec.value(Statistic::Epoch);
            if max_ep > last_epoch {
                last_epoch = max_ep;
            }
            let start_ep = if rec.epoch_points <= 1 { 0 } else { rec.epoch_second };
            if start_ep < first_epoch {
                first_epoch = start_ep;
            }
            let name = String::from_utf8_lossy(&host.player_name(i)).into_owned();
            players.push(PlayerStats::from_record(name, &rec, &history));
        }
        if count == 0 || first_epoch > last_epoch {
            first_epoch = 0;
            last_epoch = 0;
        }
        let epoch_count = (last_epoch - first_epoch + 1).min(15);
        let epoch_labels: Vec<String> = (first_epoch..first_epoch + epoch_count)
            .map(|place| match place {
                // the strings hold fifteen numerals
                0..15 => read_str(host, string_ids::IDS_I + place),
                _ => (place + 1).to_string(),
            })
            .collect();

        let graphs = HistoryGraphs::read(host, count);
        for (player, pts) in players.iter_mut().zip(graphs.epochs) {
            player.epoch_times = (0..epoch_count)
                .map(|i| {
                    let target = (first_epoch + i) as i32;
                    pts.iter().rev().find(|&&(_, ep)| ep == target).map(|&(t, _)| t.max(0) as u32)
                })
                .collect();
        }

        let timeline_graphs: Vec<TimelineGraph> = TIMELINE_GRAPH_IDS
            .into_iter()
            .zip(graphs.timeline)
            .map(|(gid, series)| {
                let name = read_str(host, string_ids::IDS_STATISTIC_SERIES_FIRST + gid as u32);
                let title = if over_time.is_empty() { name } else { format!("{name} {over_time}") };
                TimelineGraph { title, series }
            })
            .collect();

        Texts {
            victory,
            is_scenario: history.is_scenario,
            initial_tab,
            main_title_prefix,
            spaced_dash,
            exit_label,
            next_graph_label,
            checkbox_help,
            over_time,
            game_time_axis,
            na_label,
            tab_labels,
            tab_helps,
            column_titles,
            epoch_labels,
            timeline_graphs,
            players,
        }
    }
}

/// Where a tab's table stands: one column of values per statistic.
struct StatTable {
    /// The controls of the first column's title and of its first player's value (their fonts).
    first_title: u32,
    first_value: u32,
    columns: &'static [StatColumn],
}

struct StatColumn {
    /// The worker resolves this string when building the report.
    #[cfg_attr(target_os = "unknown", allow(dead_code))]
    name: u32,
    /// Where its title and its bars are, left and right, as fractions of the screen's width.
    title: (f32, f32),
    bar: (f32, f32),
}

const fn column(name: u32, title: (f32, f32), bar: (f32, f32)) -> StatColumn {
    StatColumn { name, title, bar }
}

const SUMMARY: StatTable = StatTable {
    first_title: 435,
    first_value: 440,
    columns: &[
        column(string_ids::IDS_MILITARY, (0.2444, 0.4135), (0.2521994, 0.4056696)),
        column(string_ids::IDS_ECONOMY, (0.4135, 0.5826), (0.42130986, 0.57478005)),
        column(string_ids::IDS_STATS_EPOCH, (0.5826, 0.7517), (0.5904203, 0.7438905)),
        column(string_ids::IDS_SOCIETY, (0.7517, 0.9208), (0.7595308, 0.913001)),
    ],
};

const MILITARY: StatTable = StatTable {
    first_title: 44,
    first_value: 50,
    columns: &[
        column(string_ids::IDS_UNITS_KILLED, (0.24437928, 0.35679373), (0.2512219, 0.34995112)),
        column(string_ids::IDS_UNITS_LOST, (0.35679373, 0.4692082), (0.36363637, 0.4623656)),
        column(string_ids::IDS_BUILDINGS_RAZED, (0.4692082, 0.58162266), (0.47605082, 0.56891495)),
        column(string_ids::IDS_BUILDINGS_LOST, (0.58162266, 0.69403714), (0.5884653, 0.6871945)),
        column(string_ids::IDS_STATISTIC_SERIES_CONVERSIONS, (0.69403714, 0.8064516), (0.70087975, 0.799609)),
        column(string_ids::IDS_ARMY_SIZE, (0.8064516, 0.9188661), (0.81329423, 0.9120235)),
    ],
};

const ECONOMY: StatTable = StatTable {
    first_title: 146,
    first_value: 153,
    columns: &[
        column(string_ids::IDS_STATISTIC_SERIES_FOOD, (0.23949169, 0.34408602), (0.24437928, 0.33919844)),
        column(string_ids::IDS_STATISTIC_SERIES_WOOD, (0.34408602, 0.44868034), (0.3489736, 0.44477028)),
        column(string_ids::IDS_STATISTIC_SERIES_GOLD, (0.44868034, 0.5532747), (0.45454547, 0.5483871)),
        column(string_ids::IDS_STATISTIC_SERIES_STONE, (0.5532747, 0.65786904), (0.5581623, 0.6529814)),
        column(string_ids::IDS_STATISTIC_SERIES_IRON, (0.65786904, 0.76246333), (0.6627566, 0.75757575)),
        column(string_ids::IDS_TOTAL_GATHERED, (0.76246333, 0.8670577), (0.7673509, 0.8621701)),
        column(string_ids::IDS_TOTAL_SPENT, (0.8670577, 0.97165203), (0.87194526, 0.9667644)),
    ],
};

const SOCIETY: StatTable = StatTable {
    first_title: 265,
    first_value: 271,
    columns: &[
        column(string_ids::IDS_WONDER_COUNT, (0.24437928, 0.35679373), (0.2512219, 0.34995112)),
        column(string_ids::IDS_HERO_COUNT, (0.35679373, 0.4692082), (0.36363637, 0.4623656)),
        column(string_ids::IDS_CITIZEN_COUNT, (0.4692082, 0.58162266), (0.47605082, 0.56891495)),
        column(string_ids::IDS_TRIBUTE_SENT, (0.58162266, 0.69403714), (0.5884653, 0.6871945)),
        column(string_ids::IDS_TRIBUTE_RECEIVED, (0.69403714, 0.8064516), (0.70087975, 0.799609)),
        column(string_ids::IDS_RESEARCH_COUNT, (0.8064516, 0.9188661), (0.81329423, 0.9120235)),
    ],
};

const MISC: StatTable = StatTable {
    first_title: 367,
    first_value: 371,
    columns: &[
        column(string_ids::IDS_MAP_EXPLORED, (0.2444, 0.4135), (0.2521994, 0.4056696)),
        column(string_ids::IDS_HOT_KEYS_PRESSED, (0.4135, 0.5826), (0.42130986, 0.57478005)),
        column(string_ids::IDS_MOUSE_CLICKS, (0.5826, 0.7517), (0.5904203, 0.7438905)),
        column(string_ids::IDS_PLAYER_SPEED, (0.7517, 0.9208), (0.7595308, 0.913001)),
    ],
};

/// The table of a tab; the time line and the epochs have none.
fn stat_table(tab: Tab) -> Option<&'static StatTable> {
    Some(match tab {
        Tab::Summary => &SUMMARY,
        Tab::Military => &MILITARY,
        Tab::Economy => &ECONOMY,
        Tab::Society => &SOCIETY,
        Tab::Misc => &MISC,
        Tab::TimeLine | Tab::Epoch => return None,
    })
}

/// Graphics assets for the post-game summary (`post game victory`/`post game defeat`, `EEGenericBack`, `uicontrols`, `gold star`).
#[derive(Clone)]
pub struct Assets {
    victory_bg: iced_core::image::Handle,
    defeat_bg: iced_core::image::Handle,
    gold_star: iced_core::image::Handle,
    panel: PanelSkin,
    controls: ControlSkins,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    /// The pictures the overlay uploads before the screen's first frame (the full-screen background: iced_wgpu
    /// would upload it on a worker and draw nothing in its place for a few frames).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        vec![self.victory_bg.clone(), self.defeat_bg.clone()]
    }

    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            victory_bg: theme::synthetic_background(90),
            defeat_bg: theme::synthetic_background(35),
            gold_star: theme::synthetic_background(220),
            panel: theme::synthetic_panel_skin(),
            controls: theme::synthetic_control_skins(),
            fonts: fonts(&UiDb::repo()).expect("form 25's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let victory_bg = theme::tiled_background("post game victory", 4, 3)?;
        let defeat_bg = theme::tiled_background("post game defeat", 4, 3)?;
        let gold_star = theme::texture("gold star")?.handle();
        let panel = theme::load_panel_skin()?;
        let controls = theme::load_control_skins()?;
        Ok(Assets { victory_bg, defeat_bg, gold_star, panel, controls, fonts: fonts(db)? })
    }
}

/// Post-game summary screen state on the graphics thread.
pub struct PostGameScreen {
    assets: Assets,
    texts: Texts,
    active_tab: Tab,
    player_enabled: [bool; MAX_PLAYERS],
    graph_index: usize,
    help: Option<String>,
    /// the pointer's rest (the help banner's delay)
    pointer_rest: std::time::Duration,
    /// where the help banner shows (the pointer when it matured)
    help_at: theme::HelpAnchor,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
}

/// The epoch tab's columns in the form.
const EPOCH_COLUMNS: usize = 15;

/// The form's controls that show text.
#[derive(Clone, Copy)]
enum Control {
    /// The line graph, for its texts.
    Graph,
    PlayerName(usize),
    Exit,
    /// A tab, by its place in [`TABS`].
    Tab(usize),
    NextGraph,
    Title,
    /// The title of a table's column and the first player's value in it.
    ColumnTitle(&'static StatTable, usize),
    ColumnValue(&'static StatTable, usize),
    EpochTitle(usize),
    EpochTime(usize),
}

impl Control {
    /// The number of its `dbuicontrols` row. A column of values has a row for each of the sixteen players.
    fn number(self) -> u32 {
        let (first, place) = match self {
            Self::Graph => (0, 0),
            Self::PlayerName(row) => (1, row),
            Self::Exit => (33, 0),
            Self::Tab(place) => (34, place),
            Self::NextGraph => (42, 0),
            Self::Title => (43, 0),
            Self::ColumnTitle(table, column) => (table.first_title, column),
            Self::ColumnValue(table, column) => (table.first_value, column * MAX_PLAYERS),
            Self::EpochTitle(column) => (520, column),
            Self::EpochTime(column) => (550, column * MAX_PLAYERS),
        };
        first + place as u32
    }
}

/// Fixture and simulator clicks use the same tab order as the rendered summary.
#[cfg(not(target_os = "unknown"))]
pub(super) fn control_event(control: u32) -> Option<PostGameEvent> {
    if control == Control::Exit.number() {
        Some(PostGameEvent::Exit)
    } else if control == Control::NextGraph.number() {
        Some(PostGameEvent::NextGraph)
    } else {
        let place = control.checked_sub(Control::Tab(0).number())?;
        TABS.get(place as usize).map(|def| PostGameEvent::Page(def.tab))
    }
}

/// The fonts of the form's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    let mut controls = vec![Control::Graph, Control::Exit, Control::NextGraph, Control::Title];
    controls.extend((0..MAX_PLAYERS).map(Control::PlayerName));
    controls.extend((0..TABS.len()).map(Control::Tab));
    for table in Tab::ALL.into_iter().filter_map(stat_table) {
        for column in 0..table.columns.len() {
            controls.extend([Control::ColumnTitle(table, column), Control::ColumnValue(table, column)]);
        }
    }
    controls.extend((0..EPOCH_COLUMNS).flat_map(|column| [Control::EpochTitle(column), Control::EpochTime(column)]));
    db.screen_fonts(&[(ScreenId::PostGame, &controls.into_iter().map(Control::number).collect::<Vec<_>>())])
}

/// Lightweight widget drawing a toolkit 1px bevel box (sunken: dark top/left + light bottom/right;
/// raised: light top/left + dark bottom/right), with optional interior background fill and proportional bar fill.
struct BevelBox {
    background: Option<Color>,
    fill: Option<(Color, f32)>,
    sunken: bool,
}

impl<R: UiRenderer> Widget<Message, iced_core::Theme, R> for BevelBox {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut tree::Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &tree::Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        if b.width < 2.0 || b.height < 2.0 {
            return;
        }
        let inner = Rectangle {
            x: b.x + 1.0,
            y: b.y + 1.0,
            width: (b.width - 2.0).max(0.0),
            height: (b.height - 2.0).max(0.0),
        };
        if let Some(bg) = self.background {
            renderer.fill_quad(
                renderer::Quad { bounds: inner, border: Border::default(), ..Default::default() },
                Background::Color(bg),
            );
        }
        if let Some((color, frac)) = self.fill {
            let fill_w = (inner.width * frac.clamp(0.0, 1.0)).round();
            if fill_w >= 1.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: inner.x, y: inner.y, width: fill_w, height: inner.height },
                        border: Border::default(),
                        ..Default::default()
                    },
                    Background::Color(color),
                );
            }
        }
        let (tl, br) = if self.sunken { (BEVEL_DARK, BEVEL_LIGHT) } else { (BEVEL_LIGHT, BEVEL_DARK) };
        renderer.fill_quad(
            renderer::Quad { bounds: Rectangle { x: b.x, y: b.y, width: b.width, height: 1.0 }, ..Default::default() },
            Background::Color(tl),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle { x: b.x, y: b.y + 1.0, width: 1.0, height: b.height - 1.0 },
                ..Default::default()
            },
            Background::Color(tl),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle { x: b.x + 1.0, y: b.y + b.height - 1.0, width: b.width - 1.0, height: 1.0 },
                ..Default::default()
            },
            Background::Color(br),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: b.x + b.width - 1.0,
                    y: b.y + 1.0,
                    width: 1.0,
                    height: (b.height - 2.0).max(0.0),
                },
                ..Default::default()
            },
            Background::Color(br),
        );
    }
}

impl<'a, R: UiRenderer + 'static> From<BevelBox> for Element<'a, Message, R> {
    fn from(w: BevelBox) -> Self {
        Element::new(w)
    }
}

/// Lightweight custom widget that draws the toolkit `UILineGraph` plot background, 15x10 grid lines, and
/// coloured per-player polylines using `fill_quad` (works on both `iced_wgpu` and `iced_tiny_skia`).
struct LineGraphPlot {
    divisions: (u32, u32),
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    series: Vec<(Color, Vec<(i32, i32)>)>,
}

impl<R: UiRenderer> Widget<Message, iced_core::Theme, R> for LineGraphPlot {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut tree::Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &tree::Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width <= 1.0 || bounds.height <= 1.0 {
            return;
        }
        // Plot area background (`pgs_line_graph`: rgb(100, 100, 20), opacity 0.5)
        renderer.fill_quad(
            renderer::Quad { bounds, border: Border::default(), ..Default::default() },
            Background::Color(GRAPH_BG_COLOR),
        );

        // The original 15×10 grid uses white at 25% opacity over inclusive bounds.
        let ui_w = (bounds.width - 1.0).max(1.0);
        let ui_h = (bounds.height - 1.0).max(1.0);
        let (cols, rows) = self.divisions;
        if cols > 0 {
            for x in ee_iced::graph::grid_positions(bounds.x, ui_w, cols) {
                let x = x.round();
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x, y: bounds.y, width: 1.0, height: bounds.height },
                        border: Border::default(),
                        ..Default::default()
                    },
                    Background::Color(GRAPH_GRID_COLOR),
                );
            }
        }
        if rows > 0 {
            for y in ee_iced::graph::grid_positions(bounds.y, ui_h, rows) {
                let y = y.round();
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x, y, width: bounds.width, height: 1.0 },
                        border: Border::default(),
                        ..Default::default()
                    },
                    Background::Color(GRAPH_GRID_COLOR),
                );
            }
        }

        // Coloured per-player polyline segments (`UILineGraph::DrawSeries`)
        let span_x = (self.max_x - self.min_x).max(1.0);
        let span_y = (self.max_y - self.min_y).max(1.0);
        let map_pt = |(px, py): (i32, i32)| -> (f32, f32) {
            let fx = ((px as f32 - self.min_x) / span_x).clamp(0.0, 1.0);
            let fy = ((py as f32 - self.min_y) / span_y).clamp(0.0, 1.0);
            (bounds.x + fx * ui_w, bounds.y + (1.0 - fy) * ui_h)
        };
        for (color, pts) in &self.series {
            for win in pts.windows(2) {
                let (x0, y0) = map_pt(win[0]);
                let (x1, y1) = map_pt(win[1]);
                let dx = x1 - x0;
                let dy = y1 - y0;
                let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
                let inv = 1.0 / steps as f32;
                for s in 0..=steps {
                    let t = s as f32 * inv;
                    let x = (x0 + dx * t).round();
                    let y = (y0 + dy * t).round();
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle { x, y, width: 1.0, height: 1.0 },
                            border: Border::default(),
                            ..Default::default()
                        },
                        Background::Color(*color),
                    );
                }
            }
        }
    }
}

impl<'a, R: UiRenderer + 'static> From<LineGraphPlot> for Element<'a, Message, R> {
    fn from(w: LineGraphPlot) -> Self {
        Element::new(w)
    }
}

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

/// Player row `i` (0..16) fractional `[top, bottom]`.
fn player_row_y(i: usize) -> (f32, f32) {
    let top = 0.1864 + i as f32 * 0.0391;
    (top, top + 0.0261)
}

/// The scenario layout in the original `HideTabs` moves the top row over the three bottom tabs.
fn tab_rect(def: &TabDef, size: Size, is_scenario: bool) -> Option<Rectangle> {
    let mut rect = def.rect;
    if is_scenario {
        let column = match def.tab {
            Tab::Economy => return None,
            Tab::Summary => Tab::TimeLine,
            Tab::Military => Tab::Epoch,
            Tab::Society => Tab::Misc,
            other => other,
        };
        rect[0] = TABS[column.index()].rect[0];
        rect[2] = TABS[column.index()].rect[2];
    }
    Some(theme::scale_frac_rect(rect, size))
}

pub(crate) fn player_checkbox_rect(i: usize, size: Size) -> Rectangle {
    let (top, bottom) = player_row_y(i);
    theme::scale_frac_rect([0.0440, top, 0.0626, bottom], size)
}

impl PostGameScreen {
    /// How long the game's pointer has rested and where it is (the runtime's, each frame): the help banner waits
    /// for [`HELP_DELAY`] and shows at the pointer of that frame ([`theme::HelpAnchor`]).
    pub fn set_pointer_rest(&mut self, rested: std::time::Duration, pointer: iced_core::Point) {
        self.pointer_rest = rested;
        self.help_at.frame(HELP_DELAY.shown(self.help_key(), rested), pointer);
    }

    /// The hovered control whose help waits (the runtime's help delay): its help text names it.
    pub fn help_key(&self) -> Option<theme::HelpKey> {
        use std::hash::{Hash, Hasher};
        self.help.as_ref().map(|h| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            h.hash(&mut hasher);
            hasher.finish()
        })
    }

    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The screen's pictures to upload before its first frame ([`Assets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.preload_images()
    }

    pub fn new(assets: Assets, texts: Texts) -> PostGameScreen {
        let active_tab = texts.initial_tab;
        PostGameScreen {
            assets,
            texts,
            active_tab,
            player_enabled: [true; MAX_PLAYERS],
            graph_index: 0,
            help: None,
            pointer_rest: std::time::Duration::ZERO,
            help_at: theme::HelpAnchor::default(),
            fonts: FontCache::default(),
        }
    }

    /// Refreshes texts and resets transient state when form 25 (re)opens.
    pub fn set_texts(&mut self, texts: Texts) {
        self.active_tab = texts.initial_tab;
        self.texts = texts;
        self.player_enabled = [true; MAX_PLAYERS];
        self.graph_index = 0;
        self.help = None;
    }

    /// The report shown by the table and graphs.
    pub fn texts(&self) -> &Texts {
        &self.texts
    }

    /// Currently active tab.
    pub fn active_tab(&self) -> Tab {
        self.active_tab
    }

    /// Currently shown Time Line graph index (0..30).
    pub fn graph_index(&self) -> usize {
        self.graph_index
    }

    /// Processes a widget message; returns the event to dispatch on the UI thread.
    pub fn update(&mut self, message: Message) -> Option<PostGameEvent> {
        match message {
            Message::SelectTab(Tab::Economy) if self.texts.is_scenario => None,
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.help = None;
                Some(PostGameEvent::Page(tab))
            }
            Message::TogglePlayer(i) => {
                if i < MAX_PLAYERS {
                    self.player_enabled[i] = !self.player_enabled[i];
                    self.help = None;
                    Some(PostGameEvent::Player { row: i, shown: self.player_enabled[i] })
                } else {
                    None
                }
            }
            Message::NextGraph => {
                self.graph_index = (self.graph_index + 1) % TIMELINE_GRAPH_COUNT;
                self.help = None;
                Some(PostGameEvent::NextGraph)
            }
            Message::Exit => Some(PostGameEvent::Exit),
            Message::Hover(text) => {
                self.help = text;
                None
            }
        }
    }

    /// Draws a table of proportional stat bars with column headers and gold-star leaders.
    fn push_stat_columns<'a, R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        tab: Tab,
        table: &'static StatTable,
    ) {
        let tk = self.text_layout(size);
        let rows = self.texts.stat_rows(tab);
        for (c, (header, column)) in self.texts.column_titles[tab.index()].iter().zip(table.columns).enumerate() {
            let ((x0, x1), (bx0, bx1)) = (column.title, column.bar);
            // Column header (`tahoma_12`)
            let hr = theme::scale_frac_rect([x0, 0.1473, x1, 0.1734], size);
            let font = self.font(Control::ColumnTitle(table, c));
            let hdr = placed(tk.label(header, hr, font, 0.0, Align::Center, false, Color::WHITE));
            layers.push(theme::place(hdr, hr.x, hr.y, Length::Fixed(hr.width), Length::Fixed(hr.height)));
            let value_font = self.font(Control::ColumnValue(table, c));

            for (p, (player, cells)) in self.texts.players.iter().zip(&rows).enumerate() {
                let StatCell { text, filled, best } = &cells[c];
                let (top, bottom) = player_row_y(p);
                let br = theme::scale_frac_rect([bx0, top, bx1, bottom], size);
                let bar_color = Color::from_rgba(player.colour[0], player.colour[1], player.colour[2], BAR_OPACITY);

                // Bar background + proportional fill inside 1px sunken bevel (`UIBar`)
                let bar_box = BevelBox {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, BAR_OPACITY)),
                    fill: (*filled > 0.0).then_some((bar_color, *filled)),
                    sunken: true,
                };
                layers.push(theme::place(bar_box, br.x, br.y, Length::Fixed(br.width), Length::Fixed(br.height)));

                // Gold star icon on the left of winning bars (`menu::post_game`: square `br.height x br.height`)
                if *best {
                    let star_size = br.height;
                    let star = image(self.assets.gold_star.clone())
                        .width(Length::Fixed(star_size))
                        .height(Length::Fixed(star_size))
                        .content_fit(ContentFit::Fill);
                    layers.push(theme::place(star, br.x, br.y, Length::Fixed(star_size), Length::Fixed(star_size)));
                }

                // Value label centered inside bar (`tahoma_12_bold`)
                let lbl = placed(tk.label(text, br, value_font, 1.0, Align::Center, false, Color::WHITE));
                layers.push(theme::place(lbl, br.x, br.y, Length::Fixed(br.width), Length::Fixed(br.height)));
            }
        }
    }

    /// Draws the Epoch tab's columns (`menu::post_game::show_epochs`): Roman numeral headers spread evenly across
    /// `250..945` (1024-design), full-width player-coloured bars, and `H:MM:SS` / `N/A` labels.
    fn push_epoch_columns<'a, R: UiRenderer + 'static>(&self, layers: &mut Vec<Element<'a, Message, R>>, size: Size) {
        let player_count = self.texts.players.len().min(MAX_PLAYERS);
        let tk = self.text_layout(size);
        let fallback = [self.texts.tab_labels[Tab::Epoch.index()].clone()];
        let headers: &[String] = if self.texts.epoch_labels.is_empty() { &fallback } else { &self.texts.epoch_labels };
        let count = headers.len().max(1);
        let left = 250.0 / DESIGN.width;
        let right = 945.0 / DESIGN.width;
        let step = (right - left) / count as f32;

        for (c, header) in headers.iter().enumerate() {
            let x0 = left + c as f32 * step;
            let x1 = left + (c + 1) as f32 * step;
            let hr = theme::scale_frac_rect([x0, 0.1473, x1, 0.1734], size);
            let column = c.min(EPOCH_COLUMNS - 1);
            let hdr = placed(tk.label(
                header,
                hr,
                self.font(Control::EpochTitle(column)),
                0.0,
                Align::Center,
                false,
                Color::WHITE,
            ));
            layers.push(theme::place(hdr, hr.x, hr.y, Length::Fixed(hr.width), Length::Fixed(hr.height)));
            let value_font = self.font(Control::EpochTime(column));

            for (p, player) in self.texts.players.iter().take(player_count).enumerate() {
                let (top, bottom) = player_row_y(p);
                let br = theme::scale_frac_rect([x0, top, x1, bottom], size);
                let opacity = if c % 2 == 0 { EPOCH_BAR_OPACITY_ODD } else { BAR_OPACITY };
                // `UIBar` draws a dark background + full-width player-colour fill inside a 1px sunken bevel.
                let bar_color = Color::from_rgba(player.colour[0], player.colour[1], player.colour[2], opacity);
                let bar_box = BevelBox {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, opacity)),
                    fill: Some((bar_color, 1.0)),
                    sunken: true,
                };
                layers.push(theme::place(bar_box, br.x, br.y, Length::Fixed(br.width), Length::Fixed(br.height)));

                let label = match player.epoch_times.get(c).copied().flatten() {
                    Some(ms) => format_epoch_time(ms),
                    None => self.texts.na_label.clone(),
                };
                let lbl = placed(tk.label(&label, br, value_font, 1.0, Align::Center, false, Color::WHITE));
                layers.push(theme::place(lbl, br.x, br.y, Length::Fixed(br.width), Length::Fixed(br.height)));
            }
        }
    }

    /// Draws the Time Line tab's 2D line graph and `Next Graph` button.
    fn push_timeline_graph<'a, R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sy: f32,
    ) {
        let tk = self.text_layout(size);
        let gr = theme::scale_frac_rect(GRAPH_RECT, size);
        let graph = self.texts.timeline_graphs.get(self.graph_index);
        let title_str = graph.map(|g| g.title.as_str()).unwrap_or("");
        let x_axis_str = self.texts.game_time_axis.as_str();

        let player_count = self.texts.players.len().min(MAX_PLAYERS);
        let mut min_x = i32::MAX;
        let mut max_x = i32::MIN;
        let mut min_y = i32::MAX;
        let mut max_y = i32::MIN;
        let mut active_series: Vec<(Color, Vec<(i32, i32)>)> = Vec::new();
        if let Some(g) = graph {
            for (i, player) in self.texts.players.iter().take(player_count).enumerate() {
                if !self.player_enabled[i] {
                    continue;
                }
                if let Some(pts) = g.series.get(i) {
                    for &(px, py) in pts {
                        min_x = min_x.min(px);
                        max_x = max_x.max(px);
                        min_y = min_y.min(py);
                        max_y = max_y.max(py);
                    }
                    let color = Color::from_rgb(player.colour[0], player.colour[1], player.colour[2]);
                    active_series.push((color, pts.clone()));
                }
            }
        }
        if min_x > max_x {
            min_x = 0;
            max_x = 10;
        }
        if min_y > max_y {
            min_y = 0;
            max_y = 10;
        }
        if max_x == min_x {
            max_x = min_x + 1;
        }
        if max_y == min_y {
            max_y = min_y + 1;
        }

        // The original graph uses Tahoma 10 and a five-pixel text gap inside GRAPH_RECT.
        let graph_font = {
            let f = self.font(Control::Graph);
            self.fonts.get(f.face, f.px, f.bold)
        };
        let font_h = graph_font.as_ref().map(|f| f.line_height() as f32).unwrap_or(11.0 * sy);
        let max_y_str = format!("{max_y}");
        let max_y_w = graph_font
            .as_ref()
            .map(|f| f.measure(&max_y_str) as f32)
            .unwrap_or_else(|| (max_y_str.len().max(1) as f32) * 6.0);
        let title_h = if title_str.is_empty() { 0.0 } else { font_h };
        let val_h = font_h;
        let x_lbl_h = if x_axis_str.is_empty() { 0.0 } else { font_h };
        let val_w = max_y_w + GRAPH_TEXT_SPACING * 2.0;

        // Inclusive `UiRect` of `GRAPH_RECT`: `right = gr.x + gr.width - 1.0`, `bottom = gr.y + gr.height - 1.0`.
        let ui_right = gr.x + gr.width - 1.0;
        let ui_bottom = gr.y + gr.height - 1.0;
        let plot_left = gr.x + GRAPH_TEXT_SPACING * 2.0 + val_w;
        let plot_top = gr.y + title_h + GRAPH_TEXT_SPACING * 2.0;
        let plot_right = ui_right - (GRAPH_TEXT_SPACING * 2.0 + val_w);
        let plot_bottom = ui_bottom - (x_lbl_h + GRAPH_TEXT_SPACING * 2.0 + val_h);
        let plot = Rectangle {
            x: plot_left,
            y: plot_top,
            width: (plot_right - plot_left + 1.0).max(1.0),
            height: (plot_bottom - plot_top + 1.0).max(1.0),
        };

        // Graph title centered at top of `GRAPH_RECT` (`title.top = rect.top + TEXT_SPACING`)
        if let Some(font) = graph_font.as_ref() {
            if !title_str.is_empty() {
                let tw = font.measure(title_str) as f32;
                let tx = (gr.x + (gr.width - 1.0) * 0.5 - tw * 0.5).floor();
                let ty = (gr.y + GRAPH_TEXT_SPACING).floor();
                let mut glyphs = Vec::new();
                font.place(title_str, 0.0, font.ascent() as f32, &mut glyphs);
                layers.push(theme::place(
                    font.text(glyphs, Color::WHITE),
                    tx,
                    ty,
                    Length::Fixed(tw.max(1.0)),
                    Length::Fixed(font_h),
                ));
            }
        }

        // Plot area background, 15x10 grid lines, and player polylines
        let plot_widget = LineGraphPlot {
            divisions: GRAPH_GRID_DIVISIONS,
            min_x: min_x as f32,
            max_x: max_x as f32,
            min_y: min_y as f32,
            max_y: max_y as f32,
            series: active_series,
        };
        layers.push(theme::place(plot_widget, plot.x, plot.y, Length::Fixed(plot.width), Length::Fixed(plot.height)));

        // X-axis and Y-axis grid values
        let (cols, rows) = GRAPH_GRID_DIVISIONS;
        let plot_ui_w = (plot.width - 1.0).max(1.0);
        let plot_ui_h = (plot.height - 1.0).max(1.0);
        if let Some(font) = graph_font.as_ref() {
            let step_x = plot_ui_w / cols as f32;
            let x_val_step = (max_x - min_x) as f32 / cols as f32;
            for c in 0..=cols {
                let x_val = (min_x as f32 + c as f32 * x_val_step).min(max_x as f32);
                let lbl = format_graph_time(x_val);
                let lw = font.measure(&lbl) as f32;
                let lx = (plot_left + c as f32 * step_x).floor();
                let ly = plot_bottom.floor();
                let mut glyphs = Vec::new();
                font.place(&lbl, 0.0, font.ascent() as f32, &mut glyphs);
                layers.push(theme::place(
                    font.text(glyphs, Color::WHITE),
                    lx,
                    ly,
                    Length::Fixed(lw.max(1.0)),
                    Length::Fixed(font_h),
                ));
            }

            let step_y = plot_ui_h / rows as f32;
            let y_val_step = (max_y - min_y) as f32 / rows as f32;
            for r_idx in 0..rows {
                let y_val = (max_y as f32 - r_idx as f32 * y_val_step).max(min_y as f32);
                let lbl = format_graph_value(y_val);
                let lw = font.measure(&lbl) as f32;
                let lx = (plot_left - lw).floor();
                let ly = (plot_top + r_idx as f32 * step_y).floor();
                let mut glyphs = Vec::new();
                font.place(&lbl, 0.0, font.ascent() as f32, &mut glyphs);
                layers.push(theme::place(
                    font.text(glyphs, Color::WHITE),
                    lx,
                    ly,
                    Length::Fixed(lw.max(1.0)),
                    Length::Fixed(font_h),
                ));
            }

            // X-axis label ("Game Time (minutes:seconds)") centered at bottom (`bottom = rect.bottom - TEXT_SPACING`)
            if !x_axis_str.is_empty() {
                let xw = font.measure(x_axis_str) as f32;
                let xx = (gr.x + (gr.width - 1.0) * 0.5 - xw * 0.5).floor();
                let xy = (ui_bottom - GRAPH_TEXT_SPACING - font_h).floor();
                let mut glyphs = Vec::new();
                font.place(x_axis_str, 0.0, font.ascent() as f32, &mut glyphs);
                layers.push(theme::place(
                    font.text(glyphs, Color::WHITE),
                    xx,
                    xy,
                    Length::Fixed(xw.max(1.0)),
                    Length::Fixed(font_h),
                ));
            }
        }

        // Next Graph button (`pgs_next_graph`, control 42: rgb(100, 100, 20), opacity 0.5, border 1, `tahoma_10`)
        let ngr = theme::scale_frac_rect(NEXT_GRAPH_RECT, size);
        let mut ng_skin = theme::flat_button_skin(0.5, 11.0 * sy);
        ng_skin.background = GRAPH_BG_COLOR;
        ng_skin.font = theme::sans(iced_core::font::Weight::Normal);
        let ng_btn = FlatButton::new(ng_skin, "next_graph", self.texts.next_graph_label.clone())
            .placed_label(tk.button(
                &self.texts.next_graph_label,
                ngr,
                self.font(Control::NextGraph),
                1.0,
                Color::WHITE,
            ))
            .on_press(Message::NextGraph);
        layers.push(theme::place(ng_btn, ngr.x, ngr.y, Length::Fixed(ngr.width), Length::Fixed(ngr.height)));
    }

    /// The screen's text laid out the toolkit's way at the window's `size` (the form is designed 1024 x 768).
    fn text_layout(&self, size: Size) -> TextLayout<'_> {
        let designed_height = self.assets.fonts.designed_height(ScreenId::PostGame);
        TextLayout { fonts: &self.fonts, window_height: size.height, designed_height }
    }

    /// The font of the form's control `control` (its `dbuicontrols` record).
    fn font(&self, control: Control) -> ControlFont {
        self.assets.fonts.of(ScreenId::PostGame, control.number())
    }

    /// One font for every player's name, small enough for the computers' "<AI> (<difficulty>) #<n>" and their teams.
    fn name_font(&self, tk: &TextLayout<'_>, size: Size) -> ControlFont {
        let players = self.texts.players.iter().take(MAX_PLAYERS);
        let labels: Vec<_> = players.filter(|p| !p.human).map(|p| p.name.clone() + &p.team_label()).collect();
        let (top, bottom) = player_row_y(0);
        let rect = theme::scale_frac_rect([0.0929, top, 0.2385, bottom], size);
        tk.table_name_font(labels.iter().map(String::as_str), rect, self.font(Control::PlayerName(0)))
    }

    /// Lays out form 25 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let bg_handle = if self.texts.victory { self.assets.victory_bg.clone() } else { self.assets.defeat_bg.clone() };
        let mut layers: Vec<Element<'_, Message, R>> = vec![iced_widget::image(bg_handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into()];

        // Main content panel (`post_game_summary_graph_bg`; `post_game_summary_tab_bg` has `mVisible = 0`)
        let mpr = theme::scale_frac_rect(MAIN_PANEL_RECT, size);
        layers.push(theme::place(
            SkinnedPanel::new(self.assets.panel.clone(), 0.6, true, sx, sy),
            mpr.x,
            mpr.y,
            Length::Fixed(mpr.width),
            Length::Fixed(mpr.height),
        ));

        // Main title (`pgs_main_title`, control 43): "<Post Game Statistics> <spaced_dash> <Tab>"
        let tab_label = &self.texts.tab_labels[self.active_tab.index()];
        let full_title = format!("{} {} {}", self.texts.main_title_prefix, self.texts.spaced_dash, tab_label);
        let title_r = theme::scale_frac_rect(TITLE_RECT, size);
        let tk = self.text_layout(size);
        let title_el =
            placed(tk.label(&full_title, title_r, self.font(Control::Title), 0.0, Align::Center, false, Color::WHITE));
        layers.push(theme::place(
            title_el,
            title_r.x,
            title_r.y,
            Length::Fixed(title_r.width),
            Length::Fixed(title_r.height),
        ));

        // Player checkboxes (Time Line tab only, controls 17..=32 in toolkit order)
        let player_count = self.texts.players.len().min(MAX_PLAYERS);
        if self.active_tab == Tab::TimeLine {
            let mut cb_skin = self.assets.controls.checkbox.clone();
            cb_skin.icon_size = 20.0 * sy;
            let cb_help = self.texts.checkbox_help.clone();
            for (i, &key) in PLAYER_CHECKBOX_KEYS.iter().enumerate().take(player_count) {
                let r = player_checkbox_rect(i, size);
                let h = cb_help.clone();
                let cb = SkinnedToggle::new(cb_skin.clone(), key, "", self.player_enabled[i])
                    .on_press(Message::TogglePlayer(i))
                    .on_hover(move |over| Message::Hover(if over { Some(h.clone()) } else { None }));
                layers.push(theme::place(cb, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
            }
        }

        // Player name rows (controls 1..=16: tinted by player colour on Time Line tab, transparent elsewhere)
        let name_font = self.name_font(&tk, size);
        for (i, player) in self.texts.players.iter().take(player_count).enumerate() {
            let (top, bottom) = player_row_y(i);
            let nr = theme::scale_frac_rect([0.0929, top, 0.2385, bottom], size);
            if self.active_tab == Tab::TimeLine {
                let tint = Color::from_rgba(player.colour[0], player.colour[1], player.colour[2], BAR_OPACITY);
                let bg = container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style { background: Some(tint.into()), ..Default::default() });
                layers.push(theme::place(bg, nr.x, nr.y, Length::Fixed(nr.width), Length::Fixed(nr.height)));
            }
            // Keep the team visible even when a long name needs an ellipsis.
            let mut name_rect = nr;
            let team = player.team_label();
            if let Some(face) = tk.font(name_font, nr, 0.0) {
                name_rect.width -= face.measure(&team) as f32;
            }
            let mut display_name = tk.ellipsized_name(&player.name, name_rect, name_font);
            display_name.push_str(&team);
            let name_el = placed(tk.label(&display_name, nr, name_font, 0.0, Align::Left, false, Color::WHITE));
            layers.push(theme::place(name_el, nr.x, nr.y, Length::Fixed(nr.width), Length::Fixed(nr.height)));
        }

        // Exit button (`pgs_exit_button`, control 33: `mBackgroundOpacity: 1.0`, `tahoma_14`)
        let er = theme::scale_frac_rect(EXIT_RECT, size);
        let mut btn_skin = theme::flat_button_skin(1.0, 13.0 * sy);
        btn_skin.font = theme::sans(iced_core::font::Weight::Normal);
        let exit_btn = FlatButton::new(btn_skin.clone(), "exit", self.texts.exit_label.clone())
            .placed_label(tk.button(&self.texts.exit_label, er, self.font(Control::Exit), 2.0, Color::WHITE))
            .on_press(Message::Exit);
        layers.push(theme::place(exit_btn, er.x, er.y, Length::Fixed(er.width), Length::Fixed(er.height)));

        // Tab radio buttons (`pgs_tab_*`, controls 34..=40 in exact toolkit control order)
        let mut tab_skin = self.assets.controls.radio.clone();
        tab_skin.text_size = 15.0 * sy;
        tab_skin.icon_size = 23.0 * sy;
        tab_skin.gap = 6.0 * sx;
        for (idx, def) in TABS.iter().enumerate() {
            let Some(r) = tab_rect(def, size, self.texts.is_scenario) else { continue };
            let selected = self.active_tab == def.tab;
            let tab_fill =
                container(Space::new()).width(Length::Fill).height(Length::Fill).style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 20.0 / 255.0, 0.6).into()),
                    ..Default::default()
                });
            layers.push(theme::place(
                tab_fill,
                r.x + 1.0,
                r.y + 1.0,
                Length::Fixed((r.width - 2.0).max(0.0)),
                Length::Fixed((r.height - 2.0).max(0.0)),
            ));
            let label = self.texts.tab_labels[idx].clone();
            let help = self.texts.tab_helps[idx].clone();
            let placed_tab = tk.toggle(&label, r, self.font(Control::Tab(idx)), 1.0, ToggleBox::Scaled, Color::WHITE);
            let toggle = SkinnedToggle::new(tab_skin.clone(), def.key, label, selected)
                .placed_label(placed_tab)
                .on_press(Message::SelectTab(def.tab))
                .on_hover(move |over| Message::Hover(if over { Some(help.clone()) } else { None }));
            layers.push(theme::place(toggle, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
            // 1px bevel perimeter drawn cleanly on top (sunken for active tab, raised for inactive tabs).
            let tab_border = BevelBox { background: None, fill: None, sunken: selected };
            layers.push(theme::place(tab_border, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Tab-specific content (bar bounds exact from `dbuicontrols.csv`)
        match self.active_tab {
            Tab::TimeLine => self.push_timeline_graph(&mut layers, size, sy),
            Tab::Epoch => self.push_epoch_columns(&mut layers, size),
            tab => {
                if let Some(table) = stat_table(tab) {
                    self.push_stat_columns(&mut layers, size, tab, table);
                }
            }
        }

        // The hovered control's tool tip at the pointer (the form's mUseToolTips)
        if let Some(help) = HELP_DELAY.shown(self.help.as_deref(), self.pointer_rest).filter(|h| !h.is_empty()) {
            if let Some(at) = self.help_at.at(self.help_key()) {
                layers.push(theme::help_popup(help, sx, sy, at));
            }
        }

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "post_game_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "post_game_recording_tests.rs"]
mod recording_tests;
