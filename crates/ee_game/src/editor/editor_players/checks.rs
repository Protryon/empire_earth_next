//! A row's check boxes, resources, name and colour, by the original's control numbers.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowChecks {
    pub(super) cpu_only: bool,
    pub(super) shared_los: bool,
    pub(super) ai: [bool; EE_SCREENS_SEPL_AI_COUNT],
    pub(super) show_cpu: bool,
    pub(super) show_los: bool,
    pub show_ai: bool,
    pub citizens: options::PlayerSlider,
}

/// What a check box of a player row switches: the row's computer-only slot, its shared line of sight, an AI flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayerFlag {
    CpuOnly,
    SharedLos,
    Ai(usize),
}

/// The final two logical slots of each row hold the citizen percentage and its label.
pub(crate) fn citizens_row(id: u32) -> Option<usize> {
    let offset = id.checked_sub(416)?;
    (offset <= 16 * 24 && offset.is_multiple_of(24)).then_some((offset / 24) as usize)
}

/// A slider of the player pages: the options page's two, or a row's percentage of citizens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SliderField {
    UnitLimit,
    Wonders,
    Citizens { row: usize },
}

impl SliderField {
    pub(crate) fn by_id(id: u32) -> Option<Self> {
        match id {
            options::UNIT_LIMIT => Some(Self::UnitLimit),
            options::WONDERS => Some(Self::Wonders),
            _ => citizens_row(id).map(|row| Self::Citizens { row }),
        }
    }
}

/// A player checkbox's logical address. Row zero supplies only the eight AI defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerCheck {
    pub row: usize,
    pub flag: PlayerFlag,
}

impl PlayerCheck {
    pub(crate) fn by_id(id: u32) -> Option<Self> {
        if (408..416).contains(&id) {
            return Some(Self { row: 0, flag: PlayerFlag::Ai((id - 408) as usize) });
        }
        let offset = id.checked_sub(418)?;
        if offset >= 16 * 24 {
            return None;
        }
        let flag = match offset % 24 {
            11 => PlayerFlag::CpuOnly,
            12 => PlayerFlag::SharedLos,
            k @ 14..=21 => PlayerFlag::Ai((k - 14) as usize),
            _ => return None,
        };
        Some(Self { row: 1 + (offset / 24) as usize, flag })
    }

    pub(crate) fn state(self, rows: &[RowChecks; 17]) -> (bool, bool) {
        let row = &rows[self.row];
        match self.flag {
            PlayerFlag::CpuOnly => (row.show_cpu, row.cpu_only),
            PlayerFlag::SharedLos => (row.show_los, row.shared_los),
            PlayerFlag::Ai(i) => (row.show_ai, row.ai[i]),
        }
    }

    pub(crate) fn value(self, rows: &mut [RowChecks; 17]) -> &mut bool {
        let row = &mut rows[self.row];
        match self.flag {
            PlayerFlag::CpuOnly => &mut row.cpu_only,
            PlayerFlag::SharedLos => &mut row.shared_los,
            PlayerFlag::Ai(i) => &mut row.ai[i],
        }
    }

    pub(crate) fn origin(self) -> (usize, usize) {
        let left = match self.flag {
            PlayerFlag::CpuOnly => 519,
            PlayerFlag::SharedLos => 574,
            PlayerFlag::Ai(k) => 182 + 50 * k,
        };
        (left, if self.row == 0 { 74 } else { 130 + (self.row - 1) * 26 })
    }
}

/// Cap edits stay as text until the page is applied, including empty and leading-zero drafts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowResources {
    pub(super) caps: [std::sync::Arc<str>; 5],
    pub(super) shown: bool,
}

impl Default for RowResources {
    fn default() -> Self {
        let initial = std::sync::Arc::<str>::from("1000");
        Self { caps: std::array::from_fn(|_| initial.clone()), shown: false }
    }
}

/// The cell of one resource's cap in a player row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerResource {
    pub row: usize,
    pub column: usize,
}

impl PlayerResource {
    // AddChar reads at most six input characters. Dropped non-digits still consume one position.
    pub(super) fn text(input: &str) -> std::sync::Arc<str> {
        input.chars().take_while(|&c| c != '\0').take(6).filter(char::is_ascii_digit).collect::<String>().into()
    }

    pub(crate) fn by_id(id: u32) -> Option<Self> {
        if (400..405).contains(&id) {
            return Some(Self { row: 0, column: (id - 400) as usize });
        }
        let offset = id.checked_sub(419)?;
        (offset < 16 * 24 && offset % 24 < 5)
            .then_some(Self { row: 1 + (offset / 24) as usize, column: (offset % 24) as usize })
    }

    pub(crate) fn read(self, rows: &[RowResources; 17]) -> (bool, &str) {
        let row = &rows[self.row];
        (row.shown, &row.caps[self.column])
    }

    pub(crate) fn edit(self, rows: &mut [RowResources; 17], text: &str) {
        rows[self.row].caps[self.column] = Self::text(text);
    }

    pub(crate) fn origin(self) -> (usize, usize) {
        (145 + 55 * self.column, if self.row == 0 { 74 } else { 130 + (self.row - 1) * 26 })
    }
}

/// The title is localized independently from the editable name saved with the scenario.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerIdentity {
    pub title_shown: bool,
    pub name_shown: bool,
    pub color: u32,
    pub(super) name: std::sync::Arc<[u8]>,
}

impl PlayerIdentity {
    pub(crate) fn color_row(id: u32) -> Option<usize> {
        let offset = id.checked_sub(428)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    pub(super) fn set_color(&mut self, index: i32) {
        self.color = match index {
            -1 => 15,
            0..16 => index as u32,
            _ => 0,
        };
    }

    pub(crate) fn cycle_color(&mut self, back: bool) {
        self.set_color(self.color as i32 + if back { -1 } else { 1 });
    }

    pub(crate) fn rgb(&self) -> [f32; 3] {
        crate::gamecpp::database::data().player_color(self.color as usize, 0)
    }

    pub(crate) fn name_row(id: u32) -> Option<usize> {
        let offset = id.checked_sub(427)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    /// Each title occupies its own logical slot but shares the ID 0x13d. The last title wins by ID.
    pub(crate) fn title_row(logical_id: u32) -> Option<usize> {
        let offset = logical_id.checked_sub(418)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    pub(crate) fn title(player: usize, mut string: impl FnMut(u32) -> String) -> String {
        if player == 1 {
            string(string_ids::IDS_SE_HUMAN)
        } else {
            format!("{} {player}", string(string_ids::IDS_SE_PLAYER))
        }
    }

    pub(crate) fn text(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.name)
    }

    pub(crate) fn edit(&mut self, name: &[u8]) {
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        let n = ee_base::plat_core::utf8::bytes_of_chars(name, 50);
        self.name = name[..n].into();
    }
}

/// A player row (`EESEPlayerRow`): row 0 edits all players (no title, name, colour, CPU-only or shared LOS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub(super) player: PlayerId,
}
