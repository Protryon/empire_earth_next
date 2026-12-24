//! Random Map player row state. The model chooses which controls and labels are
//! visible, the player-type menu and its selection, and the text of each name label.

use ee_sim::app::options_fields::PlayerKind;

/// A slot of the lobby as the rows read it (`EEGameOptionsPlayer`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbySlot {
    pub kind: PlayerKind,
    /// `mSlot`: the slot's index (a row shows only under 8).
    pub slot: u32,
    pub is_local: bool,
    pub is_ready: bool,
    /// `mB36`: the slot was a player's in the scenario.
    pub b36: bool,
}

/// The lobby's state the rows depend on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyContext {
    /// `gCommunications->IsServer()`: this machine hosts.
    pub server: bool,
    /// `gGameOptions.mIsMultiplayer`.
    pub multiplayer: bool,
    /// `gGameOptions.mLoadType`: 0 a new random map, 1 a scenario, 2 a saved game.
    pub load_type: u32,
    /// The host's slot (0) is ready.
    pub host_ready: bool,
}

/// A line of a type menu, and what a row's name label says (`LobbyShowHostRow`, `LobbyShowClientRow`,
/// `LobbyFillPlayerTypes`).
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

/// How one of a row's values shows (`LobbyShowRowControls`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowControl {
    Label,
    Edit,
    Neither,
}

/// A row's choice: its type box's menu, its name label's text and how its values show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeScreensLobbyRow {
    pub menu: TypeMenu,
    pub text: SlotText,
    /// Ready, team, colour, citizens.
    pub controls: [RowControl; 4],
}

fn row_text(p: &EeScreensLobbySlot, c: &EeScreensLobbyContext) -> SlotText {
    match p.kind {
        PlayerKind::Computer => SlotText::Computer,
        PlayerKind::Human | PlayerKind::Observer => SlotText::Name,
        PlayerKind::Open if c.load_type == 1 && c.host_ready => SlotText::Computer,
        PlayerKind::Open if c.load_type == 2 => SlotText::Name,
        PlayerKind::Open => SlotText::Open,
        PlayerKind::Closed | PlayerKind::Unknown => SlotText::Closed,
    }
}

/// `LobbyShowHostRow`: a slot's row as the host sees it.
pub fn host_row(p: &EeScreensLobbySlot, c: &EeScreensLobbyContext) -> EeScreensLobbyRow {
    use RowControl::{Edit, Label, Neither};
    let menu = if c.load_type == 0 {
        if p.is_local {
            TypeMenu::Own
        } else if p.kind.is_person() {
            TypeMenu::Taken
        } else {
            TypeMenu::Free
        }
    } else if c.load_type == 1 && !p.b36 {
        if p.kind.is_person() {
            TypeMenu::ScenarioTaken
        } else {
            TypeMenu::ScenarioFree
        }
    } else {
        TypeMenu::Free
    };
    let scenario = c.load_type == 1;
    let controls = match p.kind {
        PlayerKind::Open | PlayerKind::Closed | PlayerKind::Unknown => [Neither; 4],
        _ if scenario => [Neither, Label, Neither, Label],
        PlayerKind::Computer => [Neither, Edit, Neither, Edit],
        PlayerKind::Human if p.is_local => [Edit; 4],
        PlayerKind::Human => [Label; 4],
        PlayerKind::Observer if p.is_local => [Edit, Neither, Neither, Neither],
        PlayerKind::Observer => [Label, Neither, Neither, Neither],
    };
    EeScreensLobbyRow { menu, text: row_text(p, c), controls }
}

/// `LobbyShowClientRow`: a slot's row as a joined player sees it.
pub fn client_row(p: &EeScreensLobbySlot, c: &EeScreensLobbyContext) -> EeScreensLobbyRow {
    use RowControl::{Edit, Label, Neither};
    let menu = if c.load_type == 0 && p.is_local { TypeMenu::Own } else { TypeMenu::Free };
    let controls = match p.kind {
        PlayerKind::Computer => [Neither, Label, Neither, Label],
        PlayerKind::Human if p.is_local && c.multiplayer => [Edit, Edit, Edit, Label],
        PlayerKind::Human if p.is_local => [Edit; 4],
        PlayerKind::Human => [Label; 4],
        PlayerKind::Observer if p.is_local => [Edit, Neither, Neither, Neither],
        PlayerKind::Observer => [Label, Neither, Neither, Neither],
        PlayerKind::Open | PlayerKind::Closed | PlayerKind::Unknown => [Neither; 4],
    };
    EeScreensLobbyRow { menu, text: row_text(p, c), controls }
}

/// Which of a player's type box and name label shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyName {
    pub box_shown: bool,
    pub label_shown: bool,
}

pub fn name_plan(p: &EeScreensLobbySlot, c: &EeScreensLobbyContext) -> EeScreensLobbyName {
    let shown = p.slot < 8;
    let editable = c.load_type != 2
        && (c.server || p.is_local)
        && (!p.is_ready && p.is_local && c.multiplayer || c.server && !c.host_ready && !p.is_local)
        && (c.load_type != 1 || !p.b36 && !p.is_local && p.kind != PlayerKind::Closed);
    EeScreensLobbyName { box_shown: shown && editable, label_shown: shown && !editable }
}

/// Which of the control that changes a value and its label shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub edit: bool,
    pub label: bool,
}

impl Shown {
    pub const NEITHER: Self = Self { edit: false, label: false };
    pub const EDIT: Self = Self { edit: true, label: false };
    pub const LABEL: Self = Self { edit: false, label: true };
}

/// `LobbyShowPlayer`'s parts of a row: the ready check box and its bitmap, the colour button and label, the team box
/// and label, the citizens box and label, the engine box and label (`LobbyShowEngine`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyPlayer {
    pub ready: Shown,
    pub colour: Shown,
    pub team: Shown,
    pub citizens: Shown,
    pub engine: Shown,
}

pub fn player_plan(p: &EeScreensLobbySlot, c: &EeScreensLobbyContext) -> EeScreensLobbyPlayer {
    if p.slot >= 8 {
        return EeScreensLobbyPlayer::default();
    }
    let edit_or_label = |edit: bool| if edit { Shown::EDIT } else { Shown::LABEL };
    let ready = if p.is_local {
        if c.multiplayer {
            Shown::EDIT
        } else {
            Shown::NEITHER
        }
    } else if p.kind.is_person() {
        Shown::LABEL
    } else {
        Shown::NEITHER
    };
    let colour = if p.kind == PlayerKind::Human {
        edit_or_label(p.is_local && !p.is_ready && c.load_type == 0)
    } else {
        Shown::NEITHER
    };
    // a team and citizens: only on a human's or a computer's row, or an open one a scenario's ready host fills
    let plays = match p.kind {
        PlayerKind::Human | PlayerKind::Computer => true,
        PlayerKind::Open => c.load_type == 1 && c.host_ready,
        _ => false,
    };
    let computer = p.kind == PlayerKind::Computer;
    let host_editing = c.server && !c.host_ready && c.load_type == 0;
    let (mut team, mut citizens, mut engine) = (Shown::NEITHER, Shown::NEITHER, Shown::NEITHER);
    if plays {
        team = edit_or_label(c.load_type == 0 && !p.is_ready && (p.is_local || c.server && computer));
        citizens = edit_or_label(host_editing);
    }
    if computer {
        engine = edit_or_label(host_editing);
    }
    EeScreensLobbyPlayer { ready, colour, team, citizens, engine }
}

/// A saved choice's menu line. A legacy Classic alias or an unavailable engine shows Classic.
pub fn engine_line(engine: u32, choices: &[u32]) -> u32 {
    choices.iter().position(|&c| c == engine).unwrap_or(0) as u32
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;
