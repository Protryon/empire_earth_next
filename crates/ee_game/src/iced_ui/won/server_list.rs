//! Shared LAN, Direct Connect and Internet game browser column controls.
//! Sorting always carries the original row index alongside the displayed row.
use super::super::{
    lan_lobby::LanGameRow,
    won_internet::{GameStatus, WonGameRow},
};
use super::skin::WonSkinAssets;
use ee_iced::{Element, ProbeWrap, UiRenderer};
use iced_core::{Color, Length};
use iced_widget::{column, container, image, mouse_area, pick_list, row, text_input, Space, Stack};
use std::cmp::{Ordering, Reverse};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Column {
    Icon,
    Skill,
    Name,
    Address,
    Epoch,
    MapType,
    Players,
    Ping,
    Status,
}

use Column::*;
impl Column {
    fn keys(self) -> (&'static str, &'static str) {
        match self {
            Icon => ("won_sort_icon", ""),
            Skill => ("won_sort_skill", "won_filter_skill"),
            Name => ("won_sort_name", "won_filter_name"),
            Address => ("won_sort_address", "won_filter_address"),
            Epoch => ("won_sort_epoch", "won_filter_epoch"),
            MapType => ("won_sort_map", "won_filter_map"),
            Players => ("won_sort_players", "won_filter_players"),
            Ping => ("won_sort_ping", "won_filter_ping"),
            Status => ("won_sort_status", ""),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Labels {
    skill: String,
    players: String,
    ping: String,
    open: String,
    full: String,
    not_full: String,
    epochs: Vec<String>,
}

impl Labels {
    pub fn read(get: impl Fn(&str, &str) -> String) -> Self {
        Self {
            skill: get("ServerListCtrl", "SkillCombo"),
            players: get("ServerListCtrl", "NumPlayersCombo"),
            ping: get("ServerListCtrl", "PingCombo"),
            open: get("ServerListCtrl", "OpenFilter"),
            full: get("ServerListCtrl", "FullFilter"),
            not_full: get("ServerListCtrl", "NotFullFilter"),
            epochs: (1..=16).map(|id| get("GameOptionsCtrl", &format!("Epoch{id}"))).collect(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Edit {
    Sort(Column),
    Filter(Column, String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Filters {
    order: Option<(Column, bool)>,
    values: BTreeMap<Column, String>,
}

pub struct Game<'a> {
    name: &'a str,
    address: &'a str,
    epoch: &'a str,
    map: &'a str,
    players: u16,
    capacity: u16,
    skill: u8,
    ping: Option<u16>,
    joinable: bool,
    running: bool,
    protected: bool,
}

pub trait GameRow {
    fn game(&self) -> Game<'_>;
}

impl GameRow for LanGameRow {
    fn game(&self) -> Game<'_> {
        Game {
            name: &self.name,
            address: &self.address,
            epoch: &self.starting_epoch,
            map: &self.map_type,
            players: self.players,
            capacity: self.max_players,
            skill: self.skill,
            ping: self.ping,
            joinable: self.joinable,
            running: self.in_progress,
            protected: self.has_password,
        }
    }
}

impl GameRow for WonGameRow {
    fn game(&self) -> Game<'_> {
        Game {
            name: &self.name,
            address: "",
            epoch: &self.starting_epoch,
            map: &self.map_type,
            players: self.players.into(),
            capacity: self.max_players.into(),
            skill: self.skill_level,
            ping: self.ping_ms,
            joinable: self.is_joinable(),
            running: self.status == GameStatus::InProgress,
            protected: self.has_password,
        }
    }
}

impl<'a> Game<'a> {
    fn text(&self, col: Column) -> &'a str {
        match col {
            Name => self.name,
            Address => self.address,
            Epoch => self.epoch,
            MapType => self.map,
            _ => "",
        }
    }

    fn compare(&self, b: &Self, col: Column, labels: &Labels) -> Ordering {
        let address = |s: &str| {
            let (ip, port) = s.split_once(':').unwrap_or((s, "0"));
            (ip.parse::<Ipv4Addr>().ok(), port.parse::<u16>().ok())
        };
        let epoch = |s: &str| labels.epochs.iter().position(|e| e == s);
        let text_order = || self.text(col).to_lowercase().cmp(&b.text(col).to_lowercase());
        match col {
            Icon => (self.running, self.protected).cmp(&(b.running, b.protected)),
            Status => (self.running, !self.joinable).cmp(&(b.running, !b.joinable)),
            Skill => self.skill.cmp(&b.skill),
            Name | MapType => text_order(),
            Address => address(self.address).cmp(&address(b.address)).then_with(text_order),
            Epoch => epoch(self.epoch).cmp(&epoch(b.epoch)).then_with(text_order),
            Players => (self.players, Reverse(self.capacity)).cmp(&(b.players, Reverse(b.capacity))),
            Ping => self.ping.unwrap_or(u16::MAX).cmp(&b.ping.unwrap_or(u16::MAX)),
        }
    }
}

impl Filters {
    pub fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Sort(col) => self.order = Some((col, self.order == Some((col, false)))),
            Edit::Filter(col, text) => {
                if text.is_empty() {
                    self.values.remove(&col);
                } else {
                    self.values.insert(col, text);
                }
            }
        }
    }

    pub fn title(&self, col: Column, label: &str) -> String {
        match self.order {
            Some((key, reverse)) if key == col => format!("{} {label}", if reverse { ">" } else { "<" }),
            _ => label.to_owned(),
        }
    }

    pub fn matches(&self, item: &impl GameRow, labels: &Labels) -> bool {
        use ee_won_lobby::server_filter::numeric_matches;
        if self.values.is_empty() {
            return true;
        }
        let row = item.game();
        let value = |col: Column| self.values.get(&col).map(String::as_str).unwrap_or_default();
        let word = |s: &str| !s.is_empty() && value(Players).split(' ').any(|w| w.eq_ignore_ascii_case(s));
        let full = row.capacity > 0 && row.players >= row.capacity;
        (!word(&labels.open) || row.joinable)
            && (!word(&labels.full) || full)
            && (!word(&labels.not_full) || !full)
            && numeric_matches(value(Players), row.players.into())
            && numeric_matches(value(Skill), row.skill.into())
            // Ping presets refer to connection quality, while the sort uses milliseconds.
            && numeric_matches(value(Ping), 10 - i32::from(row.ping.unwrap_or(u16::MAX)) / 100)
            && [Name, Address, Epoch, MapType].into_iter().all(|col| {
                value(col).is_empty() || row.text(col).to_lowercase().contains(&value(col).to_lowercase())
            })
    }

    pub fn visible<'a, G: GameRow>(&self, games: &'a [G], labels: &Labels) -> Vec<(usize, &'a G)> {
        let mut rows: Vec<_> = games.iter().enumerate().filter(|(_, g)| self.matches(*g, labels)).collect();
        if let Some((col, reverse)) = self.order {
            rows.sort_by(|(_, a), (_, b)| {
                let order = a.game().compare(&b.game(), col, labels);
                if reverse {
                    order.reverse()
                } else {
                    order
                }
            });
        }
        rows
    }
}

pub struct Header<'a, G, M> {
    pub filters: &'a Filters,
    pub labels: &'a Labels,
    pub games: &'a [G],
    pub skin: &'a WonSkinAssets,
    pub scale: [f32; 2],
    pub message: fn(Edit) -> M,
}

impl<G: GameRow, M: Clone + 'static> Header<'_, G, M> {
    fn presets(&self, col: Column) -> Vec<String> {
        let mut choices = vec![String::new()];
        let list = match col {
            Skill => &self.labels.skill,
            Players => &self.labels.players,
            Ping => &self.labels.ping,
            _ => {
                for g in self.games {
                    let s = g.game().text(col);
                    if !choices.iter().any(|v| v.eq_ignore_ascii_case(s)) {
                        choices.push(s.to_owned());
                    }
                }
                return choices;
            }
        };
        choices.extend(list.split(',').map(|s| s.trim().to_owned()));
        choices
    }

    pub fn cell<'a, R: UiRenderer + 'static>(
        &self,
        col: Column,
        label: &str,
        width: Length,
        button: Element<'a, M, R>,
    ) -> Element<'a, M, R> {
        let [sx, sy] = self.scale;
        let message = self.message;
        let (sort_key, filter_key) = col.keys();
        let top = ProbeWrap::new(sort_key, label.to_owned(), mouse_area(button).on_press(message(Edit::Sort(col))));
        let height = Length::Fixed(22.0 * sy);
        let bottom: Element<'a, M, R> = if filter_key.is_empty() {
            Space::new().width(Length::Fill).height(height).into()
        } else {
            let value = self.filters.values.get(&col).cloned().unwrap_or_default();
            let input = text_input("", &value)
                .on_input(move |v| message(Edit::Filter(col, v)))
                .padding([2.0 * sy, 3.0 * sx])
                .size(13.0 * sy)
                .width(Length::Fill)
                .style(|_, status| text_input::Style {
                    background: if matches!(status, text_input::Status::Focused { .. }) {
                        Color::BLACK
                    } else {
                        Color::TRANSPARENT
                    }
                    .into(),
                    border: Default::default(),
                    icon: Color::WHITE,
                    value: Color::WHITE,
                    placeholder: Color::TRANSPARENT,
                    selection: Color::from_rgb(0.18, 0.3, 0.6),
                });
            let arrow = image(self.skin.combo_button.baked_18x21[0].clone())
                .width(Length::Fixed(18.0 * sx))
                .height(Length::Fixed(21.0 * sy))
                .filter_method(iced_core::image::FilterMethod::Nearest)
                .content_fit(iced_core::ContentFit::Fill);
            // The full-width menu sits behind the editable area. The exposed arrow opens it.
            let menu = pick_list(self.presets(col), Some(value.clone()), move |v| message(Edit::Filter(col, v)))
                .width(Length::Fill)
                .padding([3.0 * sy, 2.0 * sx])
                .text_size(13.0 * sy)
                .handle(pick_list::Handle::None)
                .style(|_, _| pick_list::Style {
                    background: Color::TRANSPARENT.into(),
                    border: Default::default(),
                    text_color: Color::TRANSPARENT,
                    placeholder_color: Color::TRANSPARENT,
                    handle_color: Color::TRANSPARENT,
                });
            Stack::new()
                .width(Length::Fill)
                .height(height)
                .push(menu)
                .push(row![ProbeWrap::new(filter_key, value, input), arrow].width(Length::Fill).height(height))
                .into()
        };
        container(column![top, bottom].width(Length::Fill)).width(width).height(Length::Fill).into()
    }
}
