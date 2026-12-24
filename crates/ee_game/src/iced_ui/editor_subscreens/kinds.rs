//! The controls of the players, instructions and technology tabs.

use super::*;

/// A drop-down list of the two pages. Row 0 of a player's boxes is the All Players row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Combo {
    MaxPlayers,
    Epoch(EpochField),
    Civilization {
        row: usize,
    },
    Engine {
        row: usize,
    },
    Media(MediaFile),
    /// The tech page's player.
    Player,
}

/// A box to type in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cell {
    Resource(PlayerResource),
    Name { row: usize },
    Text(TextField),
}

/// A check box of the player pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    Rule(Rule),
    Player(PlayerCheck),
}

impl Check {
    pub(super) fn ai(row: usize, flag: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::Ai(flag) })
    }

    pub(super) fn cpu_only(row: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::CpuOnly })
    }

    pub(super) fn shared_los(row: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::SharedLos })
    }
}

/// The Instructions tab's text boxes, from the top. Enter in one runs its `///` text lookup.
pub const TEXT_BOXES: [TextField; 3] = [TextField::Instructions, TextField::Hints, TextField::History];

/// The tech page's lists, filter and order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TechPage {
    pub lists: Lists,
    pub filter: TechFilter,
    pub display_epochs: bool,
}

/// Whether the editor's page is a full-view sub-screen (`editor_form.rs`: only Players and Instructions have
/// `full_view: true`).
pub const fn is_subscreen_tab(page: EditorPage) -> bool {
    matches!(page, EditorPage::Players | EditorPage::Instructions)
}

/// A page of [`EditorSubscreensScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subscreen {
    Players(PlayerPage),
    Instructions,
}

impl Subscreen {
    /// The editor page the sub-screen shows on.
    pub const fn form_page(self) -> EditorPage {
        match self {
            Subscreen::Players(_) => EditorPage::Players,
            Subscreen::Instructions => EditorPage::Instructions,
        }
    }
}

/// The player pages' buttons as the live tests know them.
pub(super) const fn page_key(page: PlayerPage) -> &'static str {
    match page {
        PlayerPage::Resources => "esub_players_general",
        PlayerPage::Players => "esub_players_diplomacy",
        PlayerPage::Ai => "esub_players_ai",
        PlayerPage::Tech => "esub_tab_tech",
        PlayerPage::Options => "esub_players_options",
    }
}
