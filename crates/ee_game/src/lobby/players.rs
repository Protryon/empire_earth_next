//! A player's row of the setup: the menu of its type box and the line of it, and whether its team can be changed.

#[cfg(not(target_os = "unknown"))]
use crate::lobby::lobby_form::EeScreensLobbyPlayerRecord;
use ee_data::player::{ComputerEngine, PlayerKind};

/// A line of a type menu (`LobbyFillPlayerTypes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotText {
    /// The player's name.
    Name,
    Open,
    Computer,
    Closed,
    Observe,
}

/// What a slot's type box offers: a slot with a player in it (`Taken`) has the player's name first. The numbers are
/// the original's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeMenu {
    Free = 1,
    Taken = 2,
    /// The local player's: to play or to observe.
    Own = 3,
    ScenarioFree = 4,
    ScenarioTaken = 5,
}

impl TypeMenu {
    /// The menu's lines, each with the kind it gives the slot (`LobbyFillPlayerTypes`, `PlayerTypeFromMenu`).
    pub fn lines(self) -> &'static [(SlotText, PlayerKind)] {
        const PLAYER: (SlotText, PlayerKind) = (SlotText::Name, PlayerKind::Human);
        const OPEN: (SlotText, PlayerKind) = (SlotText::Open, PlayerKind::Open);
        const COMPUTER: (SlotText, PlayerKind) = (SlotText::Computer, PlayerKind::Computer);
        const CLOSED: (SlotText, PlayerKind) = (SlotText::Closed, PlayerKind::Closed);
        const OBSERVE: (SlotText, PlayerKind) = (SlotText::Observe, PlayerKind::Observer);
        match self {
            Self::Free => &[OPEN, COMPUTER, CLOSED],
            Self::Taken => &[PLAYER, OPEN, COMPUTER, CLOSED],
            Self::Own => &[PLAYER, OBSERVE],
            Self::ScenarioFree => &[OPEN, COMPUTER],
            Self::ScenarioTaken => &[PLAYER, OPEN, COMPUTER],
        }
    }

    /// The kind a line gives the slot; none past the lines.
    pub fn kind_of(self, line: u32) -> Option<PlayerKind> {
        self.lines().get(line as usize).map(|&(_, kind)| kind)
    }

    /// The line a slot of this kind selects (`LobbySelectPlayerType`).
    pub fn line_of(self, kind: PlayerKind) -> u32 {
        let of_a_free_slot = |kind| match kind {
            PlayerKind::Open => 0,
            PlayerKind::Computer => 1,
            _ => 2,
        };
        match self {
            Self::Free => of_a_free_slot(kind),
            Self::Taken if kind.is_person() => 0,
            Self::Taken => 1 + of_a_free_slot(kind),
            Self::Own => (kind != PlayerKind::Human) as u32,
            Self::ScenarioFree => (kind != PlayerKind::Open) as u32,
            Self::ScenarioTaken => match kind {
                PlayerKind::Open => 1,
                PlayerKind::Computer => 2,
                _ => 0,
            },
        }
    }

    /// The same menu for a slot whose player goes: without the name; none for a menu that has none, or that the
    /// player keeps.
    pub fn without_name(self) -> Option<Self> {
        match self {
            Self::Taken => Some(Self::Free),
            Self::ScenarioTaken => Some(Self::ScenarioFree),
            Self::Free | Self::Own | Self::ScenarioFree => None,
        }
    }
}

/// A row's choice: its type box's menu, and whether its team box takes a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub menu: TypeMenu,
    pub edits_team: bool,
}

/// A slot's row as the host sees it (`LobbyShowHostRow`). `load_type`: 0 a new random map, 1 a scenario, 2 a saved
/// game.
#[cfg(not(target_os = "unknown"))]
pub fn host_row(p: &EeScreensLobbyPlayerRecord, load_type: u32) -> Row {
    let person = p.kind.is_person();
    let menu = match load_type {
        0 if p.is_local => TypeMenu::Own,
        0 if person => TypeMenu::Taken,
        1 if !p.b36 && person => TypeMenu::ScenarioTaken,
        1 if !p.b36 => TypeMenu::ScenarioFree,
        _ => TypeMenu::Free,
    };
    let edits_team = load_type != 1
        && match p.kind {
            PlayerKind::Computer => true,
            PlayerKind::Human => p.is_local,
            _ => false,
        };
    Row { menu, edits_team }
}

/// A slot's row as a joined player sees it (`LobbyShowClientRow`).
#[cfg(not(target_os = "unknown"))]
pub fn client_row(p: &EeScreensLobbyPlayerRecord, load_type: u32) -> Row {
    let menu = if load_type == 0 && p.is_local { TypeMenu::Own } else { TypeMenu::Free };
    Row { menu, edits_team: p.kind == PlayerKind::Human && p.is_local }
}

/// A saved choice's menu line. A legacy Classic alias or an unavailable engine shows Classic.
pub fn engine_line(engine: ComputerEngine, choices: &[ComputerEngine]) -> u32 {
    choices.iter().position(|&c| c == engine).unwrap_or(0) as u32
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;
