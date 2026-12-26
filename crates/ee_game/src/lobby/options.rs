//! The lobby's game options (form 0x1a, `UI Events/EEUIELobbyEvents.cpp`): which boxes
//! `LobbyShowGameOptions` sets, what an option event
//! sends (`EEUIELEGame*`/`EEUIELEEpochEnd`: the `EEMGameOptions` messages and the values they store), and the start
//! check (`LobbyCheckStart`: the messages it shows and whether the game may start).
//!
//! The lobby controller owns the order of host calls.
//! These rules operate on values and return plans for the controller to apply.

#[cfg(test)]
use ee_data::player::PlayerKind;
use ee_sim::app::options_fields::LobbyOption;

use crate::lobby::lobby_form::EeScreensLobbyOptionsRecord;

/// What a game is made from: the game type box's lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameSource {
    #[default]
    RandomMap = 0,
    SavedGame = 1,
    Scenario = 2,
}

impl GameSource {
    /// The options' load type (0 a random map, 1 a scenario, 2 a saved game); none past them.
    pub fn of_load_type(load_type: u32) -> Option<Self> {
        Some(match load_type {
            0 => Self::RandomMap,
            1 => Self::Scenario,
            2 => Self::SavedGame,
            _ => return None,
        })
    }
}

/// What decides the boxes that `LobbyShowGameOptions` does not always set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyOptionsView {
    /// The shown options' load type, and the lobby's own (`gGameOptions`: the map type box follows it).
    pub load_type: u32,
    pub lobby_load_type: u32,
    pub server: bool,
    /// The game type box's selection.
    pub type_line: Option<u32>,
    /// The map generator's line; the first without one.
    pub map_line: Option<u32>,
    /// Whether the start epoch box has a selection.
    pub epoch_selected: bool,
}

/// The lines those boxes get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyOptionsPlan {
    /// The game type box's, when the server's differs.
    pub type_line: Option<GameSource>,
    /// The map type box's, of a new game.
    pub map_line: Option<u32>,
    /// Whether the start epoch box is set (it has no selection yet).
    pub set_epoch_start: bool,
}

/// The unit limit box's line of a limit: the last that is not above it. A limit below the least, or a whole step or
/// more above the most, has none: a line past the box's, as the first step gives it with the C++'s `unsigned long`
/// arithmetic, or as the last step goes on.
pub fn unit_limit_line(limit: u32, limits: &[u32]) -> u32 {
    let line = (limits.partition_point(|l| *l <= limit) as u32).wrapping_sub(1);
    match limits {
        [least, second, ..] if limit < *least => limit.wrapping_sub(*least) / (second - least).max(1),
        [.., before, most] if limit > *most => line + (limit - most) / (most - before).max(1),
        _ => line,
    }
}

pub fn show_options(v: &EeScreensLobbyOptionsView) -> EeScreensLobbyOptionsPlan {
    let source = GameSource::of_load_type(v.load_type).unwrap_or_default();
    EeScreensLobbyOptionsPlan {
        type_line: (v.server && v.type_line != Some(source as u32)).then_some(source),
        map_line: (v.lobby_load_type == 0).then_some(v.map_line.unwrap_or(0)),
        set_epoch_start: !v.epoch_selected,
    }
}

/// The variant box's line of a variant: the selectable variants before it, when it is selectable itself (else, and
/// past the list, the first line).
pub fn variant_line(selectable: &[bool], variant: u32) -> u32 {
    match usize::try_from(variant).ok().filter(|&v| v < selectable.len()) {
        Some(v) if selectable[v] => selectable[..v].iter().filter(|&&s| s).count() as u32,
        _ => 0,
    }
}

/// The variant a line of the variant box holds: the line-th selectable variant (none past them: the original
/// walked on past the list).
pub fn variant_of_line(selectable: &[bool], line: u32) -> Option<u32> {
    let mut count: u32 = 0;
    for (v, &s) in selectable.iter().enumerate() {
        if !s {
            continue;
        }
        if count == line {
            return Some(v as u32);
        }
        count += 1;
    }
    None
}

/// The lobby's options as the option events compare them, and what the unit limit and epoch events need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeScreensLobbyOptionState {
    pub current: EeScreensLobbyOptionsRecord,
    pub epoch_count: i32,
    /// The unit limit box's.
    pub unit_limits: Vec<u32>,
}

/// A game options message: the option and its value (the value the lobby then stores).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeScreensLobbyMessage {
    pub option: LobbyOption,
    pub value: i32,
}

/// What an option event does: the messages to send in order (each one then stored), whether the end epoch box is
/// trimmed first (`LobbyUpdateEpochEnd`: the start epoch's) and whether the global difficulty levels take the
/// first message's value before it is sent (the difficulty's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyOptionChange {
    pub messages: Vec<EeScreensLobbyMessage>,
    pub update_epoch_end: bool,
    pub set_difficulty: bool,
}

impl EeScreensLobbyOptionChange {
    fn send(&mut self, option: LobbyOption, value: i32) {
        self.messages.push(EeScreensLobbyMessage { option, value });
    }
}

/// An option event's change for the box's selection (a check box: 0 or 1). `selectable` is the variants' flags
/// (the variant event's). The load type, the map type and the victory flag have events of their own.
pub fn option_change(
    option: LobbyOption,
    selection: u32,
    s: &EeScreensLobbyOptionState,
    selectable: &[bool],
) -> EeScreensLobbyOptionChange {
    use LobbyOption as O;
    let mut c = EeScreensLobbyOptionChange::default();
    let o = &s.current;
    // the option's value when the selection differs from the one it has
    let chosen = |current: u32| (selection != current).then_some(selection);
    let checked = |current: bool| (current != (selection != 0)).then_some(u32::from(!current));
    let value = match option {
        O::MapSize => chosen(o.map_size),
        O::Resources => chosen(o.resources),
        O::Wonders => chosen(o.wonders),
        O::Difficulty => chosen(o.difficulty),
        O::Speed => chosen(o.speed),
        O::UnitLimit if selection == unit_limit_line(o.unit_limit, &s.unit_limits) => None,
        O::UnitLimit => s.unit_limits.get(selection as usize).copied(),
        O::EpochStart => chosen(o.epoch_start as u32),
        O::EpochEnd => {
            let first = if o.epoch_start != s.epoch_count { o.epoch_start as u32 } else { 0 };
            Some(selection.wrapping_add(first)).filter(|&epoch| epoch != o.epoch_end as u32)
        }
        O::Variant => variant_of_line(selectable, selection).filter(|&variant| variant != o.variant),
        O::RecordGames => checked(o.record_games),
        O::CustomCivs => checked(o.custom_civs),
        O::RevealMap => checked(o.reveal_map),
        O::LockTeams => checked(o.lock_teams),
        O::LockSpeed => checked(o.lock_speed),
        O::CheatCodes => checked(o.cheat_codes),
        O::LoadType | O::MapType | O::Victory | O::LockDifficulty => None,
    };
    let Some(value) = value else { return c };
    c.send(option, value as i32);
    c.set_difficulty = option == O::Difficulty;
    if option == O::EpochStart {
        c.update_epoch_end = true;
        // a random start (the epoch count) counts from the first epoch
        let first = super::setup::first_end_epoch(selection, s.epoch_count as u32);
        if (o.epoch_end as u32) < first {
            c.send(O::EpochEnd, first as i32);
        }
    }
    c
}

pub use super::start::{start_check, EeScreensLobbyStart, EeScreensLobbyStartSlot, StartProblem};

/// The game type box's event (`EEUIELEGameType`): what its line loads (the load screen for a saved game or a
/// scenario), or the way back to a random map (the loaded game's options cleared, sent and shown again); `None`:
/// nothing to do. A random map does something only when a game or scenario was loaded.
pub fn game_type_action(selection: u32, load_type: u32) -> Option<GameSource> {
    match selection {
        2 => Some(GameSource::Scenario),
        1 => Some(GameSource::SavedGame),
        0 if load_type != 0 => Some(GameSource::RandomMap),
        _ => None,
    }
}

/// The map type box's event (`EEUIELEGameMapType`): the line's generator name differs from the options' map type
/// (`operator!=`'s multibyte compare of two C strings: their bytes), so the change is sent (option 2, the line and
/// the name) and stored.
pub fn map_type_changed(name: &[u8], current: &[u8]) -> bool {
    name != current
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden3;
#[cfg(test)]
mod tests;
