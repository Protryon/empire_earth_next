//! The single-player Random Map Setup screen (form 26, `multi_single_setup_screen_lobby` when `!multiplayer`)
//! in iced: the Caesar battle background, title, pages of player rows (name/type, team, color, citizens, AI engine),
//! the Game Options panel (Game Type, 10 option combo boxes, 5 checkboxes), and the Start Game / Cancel buttons.
//!
//! The graphics thread emits typed setup commands for the UI thread,
//! never touching the world directly. Layout coordinates follow `dbuicontrols.csv` and `ui_manager.rs`'s
//! `LOBBY_PLAYER_SHRINK` / engine column, designed at 1024 x 768 and scaled to the viewport.

pub mod selection;

use super::ScreenId;
use ee_base::string_ids;
use ee_iced::{BevelRect, Element, FlatButton, PanelSkin, PlacedText, ProbeWrap, SkinnedPanel, UiRenderer};
use iced_core::{alignment, Border, Color, ContentFit, Length, Rectangle, Size};
use iced_widget::{button, image, mouse_area, row, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout, ToggleBox};
use super::ui_db::{ScreenFonts, UiDb};
use crate::lobby::lobby_form;
#[cfg(not(target_os = "unknown"))]
use crate::lobby::lobby_form::{LobbyRule, LobbySource, SetupValues};
#[cfg(not(target_os = "unknown"))]
use crate::lobby::options::unit_limit_line;
use crate::lobby::players::TypeMenu;
pub use crate::lobby::setup::Command as Action;
use crate::lobby::setup::{Choice, Flag, Seat};
pub use ee_data::player::PlayerKind;

/// The same eight rows on both pages. A command always carries the absolute seat.
pub const VISIBLE_SLOTS: usize = 8;

const TITLE_COLOR: Color = Color::from_rgb8(130, 20, 0);
const BOX_BG: Color = Color::BLACK;
const BOX_READONLY_BG: Color = Color::from_rgba8(0, 0, 0, 0.5);
const BOX_HOVER_BORDER: Color = Color::from_rgb8(236, 201, 8);

/// Stable probe names even when a different set of seats occupies the same rows.
macro_rules! seat_keys {
    ($prefix:literal) => {
        [
            concat!($prefix, "_0"),
            concat!($prefix, "_1"),
            concat!($prefix, "_2"),
            concat!($prefix, "_3"),
            concat!($prefix, "_4"),
            concat!($prefix, "_5"),
            concat!($prefix, "_6"),
            concat!($prefix, "_7"),
            concat!($prefix, "_8"),
            concat!($prefix, "_9"),
            concat!($prefix, "_10"),
            concat!($prefix, "_11"),
            concat!($prefix, "_12"),
            concat!($prefix, "_13"),
            concat!($prefix, "_14"),
            concat!($prefix, "_15"),
        ]
    };
}
pub(super) use seat_keys;
const TYPE_KEYS: [&str; Seat::COUNT] = seat_keys!("player_type");
const TEAM_KEYS: [&str; Seat::COUNT] = seat_keys!("team");
const COLOR_KEYS: [&str; Seat::COUNT] = seat_keys!("color");
const CITIZENS_KEYS: [&str; Seat::COUNT] = seat_keys!("citizens");
const ENGINE_KEYS: [&str; Seat::COUNT] = seat_keys!("engine");

/// Metadata for one Game Options combo box (in toolkit control order).
#[derive(Clone, Copy, Debug)]
pub struct ComboSpec {
    pub key: &'static str,
    pub choice: Choice,
    pub label_str: u32,
    pub label_rect: [f32; 4],
    pub box_rect: [f32; 4],
}

pub const OPTION_COMBOS: [ComboSpec; 10] = [
    ComboSpec {
        key: "map_size",
        choice: Choice::MapSize,
        label_str: string_ids::IDS_LOBBY_MAP_SIZE,
        label_rect: [540.0, 140.0, 750.0, 160.0],
        box_rect: [540.0, 160.0, 749.0, 180.0],
    },
    ComboSpec {
        key: "map_type",
        choice: Choice::MapType,
        label_str: string_ids::IDS_LOBBY_MAP_TYPE,
        label_rect: [540.0, 200.0, 750.0, 220.0],
        box_rect: [540.0, 220.0, 749.0, 240.0],
    },
    ComboSpec {
        key: "resources",
        choice: Choice::Resources,
        label_str: string_ids::IDS_LOBBY_RESOURCES,
        label_rect: [540.0, 260.0, 750.0, 280.0],
        box_rect: [540.0, 280.0, 749.0, 300.0],
    },
    ComboSpec {
        key: "epoch_start",
        choice: Choice::EpochStart,
        label_str: string_ids::IDS_STARTING_EPOCH,
        label_rect: [540.0, 320.0, 750.0, 340.0],
        box_rect: [540.0, 340.0, 749.0, 360.0],
    },
    ComboSpec {
        key: "epoch_end",
        choice: Choice::EpochEnd,
        label_str: string_ids::IDS_ENDING_EPOCH,
        label_rect: [540.0, 380.0, 750.0, 400.0],
        box_rect: [540.0, 400.0, 749.0, 420.0],
    },
    ComboSpec {
        key: "unit_limit",
        choice: Choice::UnitLimit,
        label_str: string_ids::IDS_LOBBY_GAME_UNIT_LIMIT,
        label_rect: [540.0, 440.0, 750.0, 460.0],
        box_rect: [540.0, 460.0, 749.0, 480.0],
    },
    ComboSpec {
        key: "wonders",
        choice: Choice::Wonders,
        label_str: string_ids::IDS_OF_WONDERS_FOR_VICTORY,
        label_rect: [785.0, 260.0, 995.0, 280.0],
        box_rect: [785.0, 280.0, 994.0, 300.0],
    },
    ComboSpec {
        key: "game_variant",
        choice: Choice::Variant,
        label_str: string_ids::IDS_GAME_VARIANT,
        label_rect: [785.0, 80.0, 995.0, 100.0],
        box_rect: [785.0, 100.0, 994.0, 120.0],
    },
    ComboSpec {
        key: "difficulty",
        choice: Choice::Difficulty,
        label_str: string_ids::IDS_LOBBY_DIFFICULTY_LEVEL,
        label_rect: [785.0, 140.0, 995.0, 160.0],
        box_rect: [785.0, 160.0, 994.0, 180.0],
    },
    ComboSpec {
        key: "game_speed",
        choice: Choice::Speed,
        label_str: string_ids::IDS_SETUP_GAME_SPEED,
        label_rect: [785.0, 200.0, 995.0, 220.0],
        box_rect: [785.0, 220.0, 994.0, 240.0],
    },
];

/// The Game Options check box's bitmap (`Checkbox`: the toolkit's 20 px column) on the 1024 x 768 form.
pub(crate) const CHECK_BOX_PX: f32 = 20.0;

/// Metadata for one Game Options checkbox (in toolkit control order).
#[derive(Clone, Copy, Debug)]
pub struct CheckSpec {
    pub key: &'static str,
    pub flag: Flag,
    pub label_str: u32,
    pub rect: [f32; 4],
}

pub const OPTION_CHECKS: [CheckSpec; 5] = [
    CheckSpec {
        key: "reveal_map",
        flag: Flag::RevealMap,
        label_str: string_ids::IDS_REVEAL_MAP,
        rect: [790.0, 340.0, 995.0, 360.0],
    },
    CheckSpec {
        key: "custom_civs",
        flag: Flag::CustomCivs,
        label_str: string_ids::IDS_USE_CUSTOM_CIVS,
        rect: [790.0, 380.0, 995.0, 400.0],
    },
    CheckSpec {
        key: "lock_teams",
        flag: Flag::LockTeams,
        label_str: string_ids::IDS_LOCK_TEAMS,
        rect: [790.0, 420.0, 995.0, 440.0],
    },
    CheckSpec {
        key: "lock_speed",
        flag: Flag::LockSpeed,
        label_str: string_ids::IDS_LOCK_SPEED,
        rect: [790.0, 460.0, 995.0, 480.0],
    },
    CheckSpec {
        key: "cheat_codes",
        flag: Flag::CheatCodes,
        label_str: string_ids::IDS_LOBBY_CHEAT_CODES,
        rect: [790.0, 500.0, 995.0, 520.0],
    },
];

/// Design rectangles for the two bottom buttons (in toolkit control order: 10, 11).
pub const START_GAME_RECT: [f32; 4] = [545.0, 710.0, 745.0, 750.0];
pub const CANCEL_RECT: [f32; 4] = [790.0, 710.0, 990.0, 750.0];

/// Top and bottom of a player row in the design.
pub fn row_y(seat: Seat) -> (f32, f32) {
    let top = 80.0 + (seat.place() % VISIBLE_SLOTS) as f32 * 30.0;
    let bottom = top + 20.0;
    (top, bottom)
}

pub fn player_type_rect(seat: Seat, size: Size) -> Rectangle {
    let (y0, y1) = row_y(seat);
    theme::scale_rect([60.0, y0, 236.0, y1], size)
}

pub fn team_rect(seat: Seat, size: Size) -> Rectangle {
    let (y0, y1) = row_y(seat);
    theme::scale_rect([247.0, y0, 286.0, y1], size)
}

pub fn color_rect(seat: Seat, size: Size) -> Rectangle {
    let (y0, y1) = row_y(seat);
    theme::scale_rect([297.0, y0, 317.0, y1], size)
}

pub fn citizens_rect(seat: Seat, size: Size) -> Rectangle {
    let (y0, y1) = row_y(seat);
    theme::scale_rect([347.0, y0, 406.0, y1], size)
}

pub fn engine_rect(seat: Seat, size: Size) -> Rectangle {
    let (y0, y1) = row_y(seat);
    theme::scale_rect([416.0, y0, 509.0, y1], size)
}

// The desktop setup snapshot crosses the boundary to the browser's Iced
// instance. Keep the checked seat constructor and the stored player numbers.
mod wire_seat {
    use super::Seat;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &Seat, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_u8(value.raw())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Seat, D::Error> {
        Seat::new(usize::from(u8::deserialize(input)?)).ok_or_else(|| serde::de::Error::custom("Invalid seat"))
    }
}

mod wire_kind {
    use super::PlayerKind;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &PlayerKind, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_u32(*value as u32)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<PlayerKind, D::Error> {
        Ok(PlayerKind::from_number(u32::deserialize(input)?))
    }
}

/// One player slot's snapshot.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerSlot {
    #[serde(with = "wire_seat")]
    pub seat: Seat,
    #[serde(with = "wire_kind")]
    pub kind: PlayerKind,
    pub is_local: bool,
    pub name: String,
    pub type_selected: usize,
    pub show_team: bool,
    pub team: usize,
    pub show_color: bool,
    pub color_rgb: [u8; 3],
    pub show_citizens: bool,
    pub citizens: usize,
    pub show_engine: bool,
    pub engine: usize,
}

impl PlayerSlot {
    fn set_kind(&mut self, kind: PlayerKind, options: &[String]) {
        self.kind = kind;
        self.type_selected = TypeMenu::Free.line_of(kind) as usize;
        if !self.is_local && kind != PlayerKind::Human {
            self.name = options.get(self.type_selected).cloned().unwrap_or_default();
        }
        self.show_team = matches!(kind, PlayerKind::Human | PlayerKind::Computer);
        self.show_color = kind == PlayerKind::Human;
        self.show_citizens = self.show_team;
        self.show_engine = kind == PlayerKind::Computer;
    }
}

/// One Game Options combo box's snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OptionCombo {
    pub label: String,
    pub options: Vec<String>,
    pub selected: usize,
}

/// One Game Options checkbox's snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OptionCheck {
    pub label: String,
    pub checked: bool,
}

/// Complete state snapshot read on the UI thread from [`SetupValues`].
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub title: String,
    pub header_players: String,
    pub header_team: String,
    pub header_citizens: String,
    pub header_ai: String,
    pub header_game_options: String,
    pub start_game_label: String,
    pub cancel_label: String,
    pub game_type_label: String,
    pub game_type_value: String,
    pub player_type_options: Vec<String>,
    pub team_options: Vec<String>,
    pub citizens_options: Vec<String>,
    pub engine_options: Vec<String>,
    pub slots: Vec<PlayerSlot>,
    pub combos: Vec<OptionCombo>,
    pub checks: Vec<OptionCheck>,
}

#[cfg(not(target_os = "unknown"))]
fn utf8(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(not(target_os = "unknown"))]
pub(crate) fn player_rgb(color_index: u32) -> [u8; 3] {
    #[cfg(not(test))]
    {
        let rgb = crate::gamecpp::database::data().player_color(color_index as usize, 0);
        [
            (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }
    #[cfg(test)]
    {
        let palette: [[u8; 3]; Seat::COUNT] = [
            [0, 0, 255],
            [255, 0, 0],
            [255, 255, 0],
            [225, 0, 225],
            [255, 153, 17],
            [0, 170, 0],
            [0, 255, 255],
            [156, 0, 0],
            [80, 80, 80],
            [111, 0, 111],
            [170, 170, 170],
            [210, 210, 210],
            [255, 255, 128],
            [158, 226, 0],
            [128, 128, 255],
            [255, 145, 200],
        ];
        palette[(color_index as usize) % palette.len()]
    }
}

/// The place of a game option in [`OPTION_COMBOS`]; none for the players' menus.
fn option_place(choice: Choice) -> Option<usize> {
    OPTION_COMBOS.iter().position(|spec| spec.choice == choice)
}

impl Snapshot {
    /// As in gamecpp::state::create_new, reserve human colors first, then assign
    /// the remaining colors to occupied seats in order. Closed rows use none.
    pub fn assign_computer_colors(&mut self, colors: [[u8; 3]; Seat::COUNT]) {
        if self.slots.len() <= VISIBLE_SLOTS {
            return;
        }
        let mut palette = colors.map(Some);
        for slot in self.slots.iter().filter(|slot| slot.kind == PlayerKind::Human) {
            if let Some(color) = palette.iter_mut().find(|color| **color == Some(slot.color_rgb)) {
                *color = None;
            }
        }
        let assigned =
            self.slots.iter_mut().filter(|slot| matches!(slot.kind, PlayerKind::Computer | PlayerKind::Observer));
        for (slot, rgb) in assigned.zip(palette.into_iter().flatten()) {
            slot.color_rgb = rgb;
        }
    }

    /// The line a combo box shows.
    pub fn selected(&self, choice: Choice) -> Option<usize> {
        let slot = |seat: Seat| self.slots.get(seat.place());
        match choice {
            Choice::PlayerType(seat) => slot(seat).map(|slot| slot.type_selected),
            Choice::Team(seat) => slot(seat).map(|slot| slot.team),
            Choice::Citizens(seat) => slot(seat).map(|slot| slot.citizens),
            Choice::Engine(seat) => slot(seat).map(|slot| slot.engine),
            option => self.combos.get(option_place(option)?).map(|combo| combo.selected),
        }
    }

    fn selected_mut(&mut self, choice: Choice) -> Option<&mut usize> {
        let slots = &mut self.slots;
        match choice {
            Choice::PlayerType(seat) => slots.get_mut(seat.place()).map(|slot| &mut slot.type_selected),
            Choice::Team(seat) => slots.get_mut(seat.place()).map(|slot| &mut slot.team),
            Choice::Citizens(seat) => slots.get_mut(seat.place()).map(|slot| &mut slot.citizens),
            Choice::Engine(seat) => slots.get_mut(seat.place()).map(|slot| &mut slot.engine),
            option => self.combos.get_mut(option_place(option)?).map(|combo| &mut combo.selected),
        }
    }

    pub fn option(&self, choice: Choice) -> Option<&OptionCombo> {
        self.combos.get(option_place(choice)?)
    }

    /// Keep dependent fields in sync until the host sends its next snapshot.
    /// The final start entry is Random and has every epoch as a valid end.
    pub(crate) fn select_line(&mut self, choice: Choice, line: u32) -> Option<()> {
        let index = line as usize;
        let available = match choice {
            Choice::PlayerType(_) => &self.player_type_options,
            Choice::Team(_) => &self.team_options,
            Choice::Citizens(_) => &self.citizens_options,
            Choice::Engine(_) => &self.engine_options,
            option => &self.option(option)?.options,
        };
        available.get(index)?;
        match choice {
            Choice::EpochStart => {
                let starts = self.option(choice)?;
                let count = starts.options.len().checked_sub(1)?;
                let first = crate::lobby::setup::first_end_epoch(line, count as u32) as usize;
                let lines = starts.options[first..count].to_vec();
                let end = self.combos.get_mut(option_place(Choice::EpochEnd)?)?;
                let old = count.saturating_sub(end.options.len()) + end.selected;
                end.selected = old.saturating_sub(first);
                end.options = lines;
            }
            Choice::PlayerType(seat) => {
                let row = self.slots.get_mut(seat.place())?;
                if row.is_local {
                    return None;
                }
                row.set_kind(TypeMenu::Free.kind_of(line)?, &self.player_type_options);
                #[cfg(not(target_os = "unknown"))]
                self.assign_computer_colors(std::array::from_fn(|i| player_rgb(i as u32)));
            }
            _ => {}
        }
        *self.selected_mut(choice)? = index;
        Some(())
    }

    pub fn player_types(mut string: impl FnMut(u32) -> String) -> Vec<String> {
        let open_s = string(string_ids::IDS_OPEN);
        let computer_s = string(string_ids::IDS_COMPUTER);
        let closed_s = string(string_ids::IDS_CLOSED);
        vec![open_s, computer_s, closed_s]
    }

    /// The two hosts supply the available game settings. The screen owns their
    /// layout, labels, selection limits, player fields and command bindings.
    pub fn from_options(
        mut string: impl FnMut(u32) -> String,
        slots: Vec<PlayerSlot>,
        engine_options: Vec<String>,
        combo_data: [(Vec<String>, usize); 10],
        check_values: [bool; 5],
    ) -> Snapshot {
        let title = string(string_ids::IDS_GAME_SETUP);
        let header_players = string(string_ids::IDS_MENU_PLAYERS);
        let header_team = string(string_ids::IDS_SE_TEAM);
        let header_citizens = string(string_ids::IDS_CITIZENS);
        let header_ai = string(string_ids::IDS_LOBBY_AI);
        let header_game_options = string(string_ids::IDS_GAME_OPTIONS);
        let start_game_label = string(string_ids::IDS_START_GAME);
        let cancel_label = string(string_ids::IDS_MENU_CANCEL);
        let game_type_label = string(string_ids::IDS_GAME_TYPE);
        let game_type_value = string(string_ids::IDS_GAMETYPE_RANDOM_MAP);

        let player_type_options = Self::player_types(&mut string);
        let team_options: Vec<String> = ["-".to_string(), "1".into(), "2".into(), "3".into(), "4".into()].into();
        let citizens_options: Vec<String> = (1..=20).map(|n| n.to_string()).collect();

        let combos: Vec<OptionCombo> = OPTION_COMBOS
            .iter()
            .zip(combo_data)
            .map(|(spec, (options, selected))| {
                let sel = if options.is_empty() { 0 } else { selected.min(options.len() - 1) };
                OptionCombo { label: string(spec.label_str), options, selected: sel }
            })
            .collect();

        let checks: Vec<OptionCheck> = OPTION_CHECKS
            .iter()
            .zip(check_values)
            .map(|(spec, checked)| OptionCheck { label: string(spec.label_str), checked })
            .collect();

        Snapshot {
            title,
            header_players,
            header_team,
            header_citizens,
            header_ai,
            header_game_options,
            start_game_label,
            cancel_label,
            game_type_label,
            game_type_value,
            player_type_options,
            team_options,
            citizens_options,
            engine_options,
            slots,
            combos,
            checks,
        }
    }

    /// Reads all localized strings, option lists, current option values, and both pages of seats from `host`.
    #[cfg(not(target_os = "unknown"))]
    pub fn read(host: &mut impl SetupValues, sim_world: &ee_sim::World) -> Snapshot {
        Self::read_with_engines(host, sim_world, host.engine_choices())
    }

    /// EE-SIM exposes hidden benchmark engines by number to its driver.
    /// An exported menu uses the same public list as the desktop game.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn read_with_engines(
        host: &mut impl SetupValues,
        sim_world: &ee_sim::World,
        engines: &[ee_data::player::ComputerEngine],
    ) -> Snapshot {
        let player_type_options = Self::player_types(|id| utf8(host.string(id)));
        let engine_options: Vec<String> = engines.iter().map(|&choice| utf8(host.engine_name(choice))).collect();

        let mut slots = Vec::with_capacity(Seat::COUNT);
        for seat in Seat::all() {
            let p = host.player(LobbySource::Lobby, seat.into(), sim_world);
            let kind = p.r.kind;
            let mut row = PlayerSlot {
                seat,
                kind,
                is_local: p.r.is_local,
                name: utf8(p.name),
                type_selected: 0,
                show_team: false,
                team: (p.r.team as usize).min(4),
                show_color: false,
                color_rgb: player_rgb(p.r.color),
                show_citizens: false,
                citizens: (p.r.citizens.saturating_sub(1) as usize).min(19),
                show_engine: false,
                engine: crate::lobby::players::engine_line(p.r.engine, engines) as usize,
            };
            row.set_kind(kind, &player_type_options);
            slots.push(row);
        }

        let o = host.options(LobbySource::Lobby, sim_world);
        let map_sizes: Vec<String> = (0..host.rule(LobbyRule::MapSizes))
            .map(|i| {
                let id = host.rule(LobbyRule::MapSizeName(i));
                utf8(host.string(id))
            })
            .collect();

        let map_types: Vec<String> =
            (0..host.rule(LobbyRule::Generators)).map(|i| utf8(host.generator_display(i))).collect();
        let map_type_sel = host.find_generator(LobbySource::Lobby, sim_world).unwrap_or(0) as usize;

        let resources: Vec<String> = (0..host.rule(LobbyRule::ResourceLevels))
            .map(|i| {
                let id = host.rule(LobbyRule::ResourceLevelName(i));
                utf8(host.string(id))
            })
            .collect();

        let titles = host.epoch_titles(sim_world);
        let epoch_count = titles.count;
        let epoch_starts: Vec<String> =
            (0..=epoch_count).map(|i| utf8(host.string(titles.title_id(i) as u32))).collect();
        // lobby_form::update_epoch_end trims earlier epochs. The lobby adds the start back to the
        // selected line, except for a random start (the final start-only entry).
        let epoch_start = o.epoch_start.max(0) as usize;
        let first_end = crate::lobby::setup::first_end_epoch(epoch_start as u32, epoch_count as u32) as usize;
        let epoch_ends = epoch_starts[first_end..epoch_count as usize].to_vec();
        let epoch_end = (o.epoch_end.max(0) as usize).saturating_sub(first_end);

        let limits = crate::lobby::lobby_form::unit_limits(host);
        let unit_limits: Vec<String> = limits.iter().map(u32::to_string).collect();
        let unit_sel = match unit_limit_line(o.unit_limit, &limits) as usize {
            line if line < limits.len() => line,
            _ => 0,
        };

        let wonders_max = host.rule(LobbyRule::WondersMaximum);
        let mut wonders = vec![utf8(host.string(string_ids::IDS_LOBBY_OFF))];
        for n in 1..=wonders_max {
            wonders.push(n.to_string());
        }

        let variant_count = host.rule(LobbyRule::Variants);
        let mut variants = Vec::new();
        let mut variant_sel = 0usize;
        for i in 0..variant_count {
            if host.rule(LobbyRule::VariantSelectable(i)) != 0 {
                if i == o.variant {
                    variant_sel = variants.len();
                }
                let id = host.rule(LobbyRule::VariantName(i));
                variants.push(utf8(host.string(id)));
            }
        }

        let difficulties: Vec<String> = (0..host.rule(LobbyRule::Difficulties))
            .map(|i| {
                let id = host.rule(LobbyRule::DifficultyName(i));
                utf8(host.string(id))
            })
            .collect();

        let speeds: Vec<String> = (0..host.rule(LobbyRule::Speeds))
            .map(|i| {
                let id = host.rule(LobbyRule::SpeedName(i));
                utf8(host.string(id))
            })
            .collect();

        let combo_data: [(Vec<String>, usize); 10] = [
            (map_sizes, o.map_size as usize),
            (map_types, map_type_sel),
            (resources, o.resources as usize),
            (epoch_starts, epoch_start),
            (epoch_ends, epoch_end),
            (unit_limits, unit_sel),
            (wonders, o.wonders as usize),
            (variants, variant_sel),
            (difficulties, o.difficulty as usize),
            (speeds, o.speed as usize),
        ];
        let check_values = [o.reveal_map, o.custom_civs, o.lock_teams, o.lock_speed, o.cheat_codes];
        let mut snapshot =
            Self::from_options(|id| utf8(host.string(id)), slots, engine_options, combo_data, check_values);
        snapshot.assign_computer_colors(std::array::from_fn(|i| player_rgb(i as u32)));
        snapshot
    }
}

/// Pictures for the Random Map Setup screen (`bkg_caesar_battle` 4x3 + `EEGenericBack` + `uicontrols` sprites).
#[derive(Clone)]
pub struct Assets {
    background: iced_core::image::Handle,
    panel: Box<PanelSkin>,
    check_on: iced_core::image::Handle,
    check_off: iced_core::image::Handle,
    combo_arrow: iced_core::image::Handle,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    /// The pictures the overlay uploads before the screen's first frame (the full-screen background: iced_wgpu
    /// would upload it on a worker and draw nothing in its place for a few frames).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        vec![self.background.clone()]
    }

    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        let solid = |r: u8, g: u8, b: u8| {
            ee_iced::Rgba { width: 20, height: 20, pixels: [r, g, b, 255].repeat(400), scale: 1 }.handle()
        };
        Assets {
            background: theme::synthetic_background(60),
            panel: Box::new(theme::synthetic_panel_skin()),
            check_on: solid(40, 200, 40),
            check_off: solid(30, 30, 30),
            combo_arrow: solid(160, 160, 170),
            fonts: fonts(&UiDb::repo()).expect("form 26's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let background = theme::tiled_background("bkg_caesar_battle", 4, 3)?;
        let panel = Box::new(theme::load_panel_skin()?);
        let controls = theme::texture("uicontrols")?;
        let check_on = controls.cut(0..20, 0..20).handle();
        let check_off = controls.cut(40..60, 0..20).handle();
        let combo_arrow = controls.cut(100..120, 20..40).handle();
        Ok(Assets { background, panel, check_on, check_off, combo_arrow, fonts: fonts(db)? })
    }
}

/// Messages produced by Random Map Setup widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Display a different page without touching any of the seat assignments.
    PlayerPage(usize),
    /// Start Game button clicked (control 10).
    StartGame,
    /// Cancel button clicked (control 11).
    Cancel,
    /// Player color swatch clicked (left advances, right goes back).
    CycleColor { seat: Seat, back: bool },
    /// Open or close a combo box dropdown.
    ToggleCombo(Choice),
    /// Select item `index` in a combo box dropdown.
    SelectCombo(Choice, usize),
    /// Toggle a Game Options checkbox.
    ToggleCheck(Flag),
}

/// The Random Map Setup screen state.
pub struct RandomMap {
    assets: Assets,
    snapshot: Snapshot,
    player_page: usize,
    open_combo: Option<Choice>,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
}

/// The form's text controls (`dbuicontrols` form 26; none scaled).
#[derive(Clone, Copy)]
enum Control {
    /// `times_new_roman36_bold`.
    Title,
    /// The headings of the columns (`tahoma_16_bold`).
    Players,
    Teams,
    Citizens,
    /// The heading of the port's column of AIs: the original's ping label.
    Ais,
    /// `tahoma_20_bold_shadow`.
    GameOptions,
    StartGame,
    Cancel,
    /// The name of a seat's player where it is no menu.
    Name(Seat),
    GameTypeLabel,
    /// The read-only game type.
    GameType,
    /// A combo box, and the label of a game option's.
    Choice(Choice),
    Label(Choice),
    Flag(Flag),
}

impl Control {
    /// The number of its `dbuicontrols` row.
    fn number(self) -> u32 {
        match self {
            Self::Title => 0,
            Self::Players => 2,
            Self::Teams => 3,
            Self::Citizens => 4,
            Self::Ais => 6,
            Self::GameOptions => 7,
            Self::StartGame => 10,
            Self::Cancel => 11,
            Self::Name(seat) => 46 + seat.index(),
            Self::GameTypeLabel => 174,
            Self::GameType => 194,
            // the port's menu of AIs is a copy of the menu of citizens, and not in the database
            Self::Choice(Choice::Engine(seat)) => lobby_form::Control::from(Choice::Citizens(seat)).number(),
            Self::Choice(choice) => lobby_form::Control::from(choice).number(),
            // the control before its combo box
            Self::Label(option) => lobby_form::Control::from(option).number() - 1,
            Self::Flag(flag) => lobby_form::Control::from(flag).number(),
        }
    }
}

/// The fonts of the form's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    let mut controls = vec![
        Control::Title,
        Control::Players,
        Control::Teams,
        Control::Citizens,
        Control::Ais,
        Control::GameOptions,
        Control::StartGame,
        Control::Cancel,
        Control::GameTypeLabel,
        Control::GameType,
    ];
    controls.extend(Seat::all().flat_map(|seat| {
        let menus = [Choice::PlayerType(seat), Choice::Team(seat), Choice::Citizens(seat)];
        menus.map(Control::Choice).into_iter().chain([Control::Name(seat)])
    }));
    controls.extend(OPTION_COMBOS.iter().flat_map(|spec| [Control::Choice(spec.choice), Control::Label(spec.choice)]));
    controls.extend(OPTION_CHECKS.iter().map(|spec| Control::Flag(spec.flag)));
    db.screen_fonts(&[(ScreenId::RandomMap, &controls.into_iter().map(Control::number).collect::<Vec<_>>())])
}

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

impl RandomMap {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The screen's pictures to upload before its first frame ([`Assets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.preload_images()
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> RandomMap {
        RandomMap { assets, snapshot, player_page: 0, open_combo: None, fonts: FontCache::default() }
    }

    /// Resets the screen with a fresh snapshot when (re)opened.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.player_page = 0;
        self.open_combo = None;
    }

    /// Updates live lobby data without disturbing an open dropdown.
    pub fn refresh_snapshot(&mut self, snapshot: Snapshot) {
        if self.player_page >= snapshot.slots.len().div_ceil(VISIBLE_SLOTS) {
            self.set_snapshot(snapshot);
            return;
        }
        self.snapshot = snapshot;
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn open_combo(&self) -> Option<Choice> {
        self.open_combo
    }

    pub fn update(&mut self, message: Message) -> Option<Action> {
        match message {
            Message::PlayerPage(page) => {
                if page < self.snapshot.slots.len().div_ceil(VISIBLE_SLOTS) {
                    self.open_combo = None;
                    self.player_page = page;
                }
                None
            }
            Message::StartGame => {
                self.open_combo = None;
                Some(Action::Start)
            }
            Message::Cancel => {
                self.open_combo = None;
                Some(Action::Cancel)
            }
            Message::CycleColor { seat, back } => {
                self.open_combo = None;
                Some(Action::CycleColor { seat, back })
            }
            Message::ToggleCombo(choice) => {
                self.open_combo = if self.open_combo == Some(choice) { None } else { Some(choice) };
                None
            }
            Message::SelectCombo(choice, index) => {
                self.open_combo = None;
                let line = u32::try_from(index).ok()?;
                self.snapshot.select_line(choice, line)?;
                Some(Action::Select { choice, line })
            }
            Message::ToggleCheck(flag) => {
                self.open_combo = None;
                let place = OPTION_CHECKS.iter().position(|spec| spec.flag == flag)?;
                let check = self.snapshot.checks.get_mut(place)?;
                check.checked = !check.checked;
                Some(Action::Set { flag, checked: check.checked })
            }
        }
    }

    fn combo_box<'a, R: UiRenderer + 'static>(
        &self,
        choice: Choice,
        key: &'static str,
        value: String,
        rect: Rectangle,
        size: Size,
    ) -> Element<'a, Message, R> {
        let arrow_scale = (size.height / DESIGN.height).min(size.width / DESIGN.width);
        let is_open = self.open_combo == Some(choice);
        let arrow = image(self.assets.combo_arrow.clone())
            .width(Length::Fixed((20.0 * arrow_scale).round()))
            .height(Length::Fill)
            .content_fit(ContentFit::Fill);
        // the text box: a left-aligned one-line label with the combo box's 2 px border
        let font = self.font(Control::Choice(choice));
        let label = placed(self.text_layout(size).combo(&value, rect, font, 2.0, Color::WHITE));
        let text_bar =
            Stack::new().push(BevelRect::new(BOX_BG, 2.0, false)).push(label).width(Length::Fill).height(Length::Fill);
        let content =
            row![text_bar, arrow].width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center);

        let btn = button(content)
            .on_press(Message::ToggleCombo(choice))
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_theme, status| {
                let border = match status {
                    button::Status::Hovered | button::Status::Pressed => {
                        Border { color: BOX_HOVER_BORDER, width: 1.0, radius: 0.0.into() }
                    }
                    _ if is_open => Border { color: BOX_HOVER_BORDER, width: 1.0, radius: 0.0.into() },
                    _ => Border::default(),
                };
                button::Style { background: None, text_color: Color::WHITE, border, ..Default::default() }
            });
        ProbeWrap::new(key, value, btn).into()
    }

    fn open_combo_popup<'a, R: UiRenderer + 'static>(
        &self,
        choice: Choice,
        size: Size,
    ) -> Option<Element<'a, Message, R>> {
        let (rect, options): (Rectangle, &[String]) = match choice {
            Choice::PlayerType(seat) => (player_type_rect(seat, size), &self.snapshot.player_type_options),
            Choice::Team(seat) => (team_rect(seat, size), &self.snapshot.team_options),
            Choice::Citizens(seat) => (citizens_rect(seat, size), &self.snapshot.citizens_options),
            Choice::Engine(seat) => (engine_rect(seat, size), &self.snapshot.engine_options),
            option => {
                let place = option_place(option)?;
                (theme::scale_rect(OPTION_COMBOS[place].box_rect, size), &self.snapshot.combos.get(place)?.options)
            }
        };
        let selected = self.snapshot.selected(choice).unwrap_or(0);
        let layout = self.text_layout(size);
        super::drop_list::drop_list(
            rect,
            size,
            options,
            Some(selected),
            &layout,
            self.font(Control::Choice(choice)),
            "combo_popup",
            |line| Message::SelectCombo(choice, line),
        )
    }

    /// The screen's text laid out the toolkit's way at the window's `size` (the form is designed 1024 x 768).
    fn text_layout(&self, size: Size) -> TextLayout<'_> {
        let designed_height = self.assets.fonts.designed_height(ScreenId::RandomMap);
        TextLayout { fonts: &self.fonts, window_height: size.height, designed_height }
    }

    /// The font of the form's control `control` (its `dbuicontrols` record).
    fn font(&self, control: Control) -> ControlFont {
        self.assets.fonts.of(ScreenId::RandomMap, control.number())
    }

    /// Game Options check box `i`'s label at `size`: beside the box as the screen draws it (`CHECK_BOX_PX` scaled by
    /// the window's width), so a window wider than the form's 1024 px does not draw the box under the label.
    pub(crate) fn check_label(&self, tk: &TextLayout<'_>, i: usize, size: Size) -> Option<ee_iced::PlacedText> {
        let (spec, check) = (OPTION_CHECKS.get(i)?, self.snapshot.checks.get(i)?);
        let sx = size.width / DESIGN.width;
        let rect = theme::scale_rect(spec.rect, size);
        tk.toggle(&check.label, rect, self.font(Control::Flag(spec.flag)), 0.0, ToggleBox::column(sx), Color::WHITE)
    }

    /// The screen laid out at `size` (`R`: the game's renderer, or a test's).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let mut layers: Vec<Element<'_, Message, R>> = vec![image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Fill)
            .into()];

        // Game Options panel background (`m_ss_options_background`, `EEGenericBack`, opacity 0.5, ornate corners)
        let panel_rect = theme::scale_rect([520.0, 46.0, 1016.0, 700.0], size);
        layers.push(theme::place(
            SkinnedPanel::new((*self.assets.panel).clone(), 0.5, true, sx, sy),
            panel_rect.x,
            panel_rect.y,
            Length::Fixed(panel_rect.width),
            Length::Fixed(panel_rect.height),
        ));

        // Title (`m_ss_screen_title_label`, `times_new_roman36_bold`)
        let tk = self.text_layout(size);
        let title_rect = theme::scale_rect([310.0, 1.0, 710.0, 45.0], size);
        let title = placed(tk.label(
            &self.snapshot.title,
            title_rect,
            self.font(Control::Title),
            0.0,
            Align::Center,
            false,
            TITLE_COLOR,
        ));
        layers.push(theme::place(
            title,
            title_rect.x,
            title_rect.y,
            Length::Fixed(title_rect.width),
            Length::Fixed(title_rect.height),
        ));

        // Column headers: Players, Team, Citizens, AI, Game Options
        let headers: [(&str, [f32; 4], Color, ControlFont); 5] = [
            (&self.snapshot.header_players, [75.0, 45.0, 219.0, 80.0], Color::BLACK, self.font(Control::Players)),
            (&self.snapshot.header_team, [202.0, 45.0, 327.0, 80.0], Color::BLACK, self.font(Control::Teams)),
            (&self.snapshot.header_citizens, [327.0, 45.0, 427.0, 80.0], Color::BLACK, self.font(Control::Citizens)),
            (&self.snapshot.header_ai, [416.0, 45.0, 510.0, 80.0], Color::BLACK, self.font(Control::Ais)),
            (
                &self.snapshot.header_game_options,
                [512.0, 49.0, 1024.0, 80.0],
                Color::WHITE,
                self.font(Control::GameOptions),
            ),
        ];
        for (label, rect, color, font) in headers {
            let r = theme::scale_rect(rect, size);
            let w = placed(tk.label(label, r, font, 0.0, Align::Center, false, color));
            layers.push(theme::place(w, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // ---- Probed controls in toolkit control order ----

        // Controls 10 & 11: Start Game, Cancel (framed bevel buttons, opacity 0.5, `tahoma_16_bold`)
        let mut btn_skin = theme::flat_button_skin(0.50, 16.0 * sy);
        btn_skin.font = theme::sans(iced_core::font::Weight::Bold);
        let start_r = theme::scale_rect(START_GAME_RECT, size);
        layers.push(theme::place(
            FlatButton::new(btn_skin.clone(), "start_game", self.snapshot.start_game_label.clone())
                .placed_label(tk.button(
                    &self.snapshot.start_game_label,
                    start_r,
                    self.font(Control::StartGame),
                    2.0,
                    Color::WHITE,
                ))
                .on_press(Message::StartGame),
            start_r.x,
            start_r.y,
            Length::Fixed(start_r.width),
            Length::Fixed(start_r.height),
        ));
        let cancel_r = theme::scale_rect(CANCEL_RECT, size);
        layers.push(theme::place(
            FlatButton::new(btn_skin.clone(), "cancel", self.snapshot.cancel_label.clone())
                .placed_label(tk.button(
                    &self.snapshot.cancel_label,
                    cancel_r,
                    self.font(Control::Cancel),
                    2.0,
                    Color::WHITE,
                ))
                .on_press(Message::Cancel),
            cancel_r.x,
            cancel_r.y,
            Length::Fixed(cancel_r.width),
            Length::Fixed(cancel_r.height),
        ));

        let slots = self.snapshot.slots.chunks(VISIBLE_SLOTS).nth(self.player_page).unwrap_or_default();
        let paged = self.snapshot.slots.len() > VISIBLE_SLOTS;
        // Controls 30..45: Player Name / Type combos (slot 0 is read-only name box in SP)
        for slot in slots {
            if paged {
                let (top, bottom) = row_y(slot.seat);
                let number = theme::scale_rect([24.0, top, 54.0, bottom], size);
                let text = (slot.seat.index() + 1).to_string();
                let label =
                    tk.label(&text, number, self.font(Control::Players), 0.0, Align::Center, false, Color::WHITE);
                let badge = Stack::new().push(BevelRect::new(BOX_READONLY_BG, 1.0, false)).push(placed(label));
                layers.push(theme::place(
                    badge,
                    number.x,
                    number.y,
                    Length::Fixed(number.width),
                    Length::Fixed(number.height),
                ));
            }
            let r = player_type_rect(slot.seat, size);
            if slot.is_local {
                let box_el = Stack::new()
                    .push(BevelRect::new(BOX_READONLY_BG, 1.0, false))
                    .push(placed(tk.combo(&slot.name, r, self.font(Control::Name(slot.seat)), 2.0, Color::WHITE)))
                    .width(Length::Fill)
                    .height(Length::Fill);
                layers.push(theme::place(box_el, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
            } else {
                let val = self.snapshot.player_type_options.get(slot.type_selected).cloned().unwrap_or_default();
                let combo = self.combo_box(Choice::PlayerType(slot.seat), TYPE_KEYS[slot.seat.place()], val, r, size);
                layers.push(theme::place(combo, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
            }
        }

        // Controls 62..77: Team combos
        for slot in slots {
            if !slot.show_team {
                continue;
            }
            let r = team_rect(slot.seat, size);
            let val = self.snapshot.team_options.get(slot.team).cloned().unwrap_or_else(|| "-".into());
            let combo = self.combo_box(Choice::Team(slot.seat), TEAM_KEYS[slot.seat.place()], val, r, size);
            layers.push(theme::place(combo, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Controls 78..93: only the human can change color. Computer swatches
        // show the game's automatic assignments without providing a button.
        for slot in slots {
            let r = color_rect(slot.seat, size);
            let [cr, cg, cb] = slot.color_rgb;
            if !slot.show_color {
                if paged && slot.kind == PlayerKind::Computer {
                    let swatch = BevelRect::new(Color::from_rgb8(cr, cg, cb), 1.0, false);
                    layers.push(theme::place(swatch, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
                }
                continue;
            }
            let swatch = button(BevelRect::new(Color::from_rgb8(cr, cg, cb), 2.0, true))
                .on_press(Message::CycleColor { seat: slot.seat, back: false })
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_theme, status| {
                    let border = match status {
                        button::Status::Hovered | button::Status::Pressed => {
                            Border { color: BOX_HOVER_BORDER, width: 1.0, radius: 0.0.into() }
                        }
                        _ => Border::default(),
                    };
                    button::Style { background: None, border, ..Default::default() }
                });
            let swatch = mouse_area(swatch).on_right_release(Message::CycleColor { seat: slot.seat, back: true });
            let probed =
                ProbeWrap::new(COLOR_KEYS[slot.seat.place()], format!("Color {}", slot.seat.index() + 1), swatch);
            layers.push(theme::place(probed, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Controls 126..141: Citizens combos
        for slot in slots {
            if !slot.show_citizens {
                continue;
            }
            let r = citizens_rect(slot.seat, size);
            let val = self.snapshot.citizens_options.get(slot.citizens).cloned().unwrap_or_else(|| "5".into());
            let combo = self.combo_box(Choice::Citizens(slot.seat), CITIZENS_KEYS[slot.seat.place()], val, r, size);
            layers.push(theme::place(combo, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Read-only Game Type row (controls 174 & 194)
        let gt_label_r = theme::scale_rect([540.0, 80.0, 750.0, 100.0], size);
        layers.push(theme::place(
            placed(tk.label(
                &self.snapshot.game_type_label,
                gt_label_r,
                self.font(Control::GameTypeLabel),
                0.0,
                Align::Left,
                false,
                Color::WHITE,
            )),
            gt_label_r.x,
            gt_label_r.y,
            Length::Fixed(gt_label_r.width),
            Length::Fixed(gt_label_r.height),
        ));
        let gt_val_r = theme::scale_rect([540.0, 100.0, 750.0, 120.0], size);
        let gt_box = Stack::new()
            .push(BevelRect::new(BOX_READONLY_BG, 1.0, false))
            .push(placed(tk.combo(
                &self.snapshot.game_type_value,
                gt_val_r,
                self.font(Control::GameType),
                2.0,
                Color::WHITE,
            )))
            .width(Length::Fill)
            .height(Length::Fill);
        layers.push(theme::place(
            gt_box,
            gt_val_r.x,
            gt_val_r.y,
            Length::Fixed(gt_val_r.width),
            Length::Fixed(gt_val_r.height),
        ));

        // Controls 177..209: 10 Game Options combo boxes
        for (spec, combo) in OPTION_COMBOS.iter().zip(&self.snapshot.combos) {
            let lr = theme::scale_rect(spec.label_rect, size);
            layers.push(theme::place(
                placed(tk.label(
                    &combo.label,
                    lr,
                    self.font(Control::Label(spec.choice)),
                    0.0,
                    Align::Left,
                    false,
                    Color::WHITE,
                )),
                lr.x,
                lr.y,
                Length::Fixed(lr.width),
                Length::Fixed(lr.height),
            ));
            let br = theme::scale_rect(spec.box_rect, size);
            let val = combo.options.get(combo.selected).cloned().unwrap_or_default();
            let widget = self.combo_box(spec.choice, spec.key, val, br, size);
            layers.push(theme::place(widget, br.x, br.y, Length::Fixed(br.width), Length::Fixed(br.height)));
        }

        // Controls 215..219: 5 Game Options checkboxes
        for (i, (spec, check)) in OPTION_CHECKS.iter().zip(&self.snapshot.checks).enumerate() {
            let r = theme::scale_rect(spec.rect, size);
            let icon = if check.checked { self.assets.check_on.clone() } else { self.assets.check_off.clone() };
            let content = Stack::new()
                .push(
                    image(icon)
                        .width(Length::Fixed(CHECK_BOX_PX * sx))
                        .height(Length::Fixed(CHECK_BOX_PX * sy))
                        .content_fit(ContentFit::Fill),
                )
                .push(placed(self.check_label(&tk, i, size)));
            let btn = button(content)
                .on_press(Message::ToggleCheck(spec.flag))
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_theme, _status| button::Style {
                    background: None,
                    text_color: Color::WHITE,
                    ..Default::default()
                });
            let probed = ProbeWrap::new(spec.key, check.label.clone(), btn);
            layers.push(theme::place(probed, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Controls 275..290: AI Engine combos
        for slot in slots {
            if !slot.show_engine {
                continue;
            }
            let r = engine_rect(slot.seat, size);
            let val = self.snapshot.engine_options.get(slot.engine).cloned().unwrap_or_default();
            let combo = self.combo_box(Choice::Engine(slot.seat), ENGINE_KEYS[slot.seat.place()], val, r, size);
            layers.push(theme::place(combo, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        if paged {
            let pages = [("players_1_8", [60.0, 326.0, 279.0, 362.0]), ("players_9_16", [290.0, 326.0, 509.0, 362.0])];
            for (page, (key, rect)) in pages.into_iter().enumerate() {
                let r = theme::scale_rect(rect, size);
                let first = page * VISIBLE_SLOTS;
                let last = (first + VISIBLE_SLOTS).min(self.snapshot.slots.len());
                let label = format!("{} {}–{}", self.snapshot.header_players, first + 1, last);
                let mut skin = btn_skin.clone();
                if page == self.player_page {
                    skin.text_color = BOX_HOVER_BORDER;
                    skin.background = Color::from_rgba(0.0, 0.0, 0.0, 0.8);
                }
                let text = tk.button(&label, r, self.font(Control::StartGame), 2.0, skin.text_color);
                let mut tab = FlatButton::new(skin, key, label).placed_label(text);
                if page != self.player_page {
                    tab = tab.on_press(Message::PlayerPage(page));
                }
                layers.push(theme::place(tab, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
            }
        }

        // Floating dropdown popup on top of everything when a combo box is open
        if let Some(popup) = self.open_combo.and_then(|choice| self.open_combo_popup(choice, size)) {
            layers.push(popup);
        }

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "random_map_tests.rs"]
mod tests;
