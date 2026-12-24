//! The rows' headings, by the original's control numbers.

use super::*;

/// Iced draws the player and technology headings. Preserve their logical form positions
/// for scripts that address controls by index. Group changes leave the last player page intact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerHeadings {
    pub(super) players: Option<u32>,
    pub(super) tech: Option<u32>,
    pub(super) game: Option<u32>,
    pub(super) page: PlayerPage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerHeading {
    pub id: u32,
    pub string: u32,
    pub group: i32,
    pub shown: bool,
    pub rect: [u32; 4],
    pub font_height: u32,
}

impl PlayerHeadings {
    pub(super) const PLAYERS: u32 = 25;
    pub(super) const ROW_SLOTS: u32 = 18 + 16 * 24;
    pub(super) const TECH: u32 = 4;

    /// Row controls reserve an index for each ID, including the reused player title.
    pub(crate) fn player_row_id(self, slot: u32) -> Option<u32> {
        let offset = slot.checked_sub(self.players? + Self::PLAYERS + 2)?;
        (offset < Self::ROW_SLOTS).then(|| 400 + offset)
    }

    pub(crate) fn is_max_players(self, slot: u32) -> bool {
        self.players.is_some_and(|first| slot.checked_sub(first) == Some(Self::PLAYERS))
    }

    pub(crate) fn is_set_all(self, slot: u32) -> bool {
        self.players.is_some_and(|first| slot.checked_sub(first) == Some(Self::PLAYERS + 1))
    }

    pub(crate) fn is_display_epochs(self, slot: u32) -> bool {
        let offset = Self::TECH + TechFilter::ALL.len() as u32 + 2 + TechArrow::ALL.len() as u32;
        self.tech.is_some_and(|first| slot.checked_sub(first) == Some(offset))
    }

    pub(crate) fn tech_side_at(self, slot: u32) -> Option<tech::Side> {
        let first = self.tech? + Self::TECH + TechFilter::ALL.len() as u32;
        if first == slot {
            Some(tech::Side::Enabled)
        } else if first + 1 + TechArrow::ALL.len() as u32 == slot {
            Some(tech::Side::Disabled)
        } else {
            None
        }
    }

    pub(crate) fn tech_arrow_at(self, slot: u32) -> Option<TechArrow> {
        // The enabling list follows the four headings and four filters.
        let first = self.tech? + Self::TECH + TechFilter::ALL.len() as u32 + 1;
        TechArrow::ALL.get(slot.checked_sub(first)? as usize).copied()
    }

    pub(crate) fn tech_filter_at(self, slot: u32) -> Option<TechFilter> {
        let index = slot.checked_sub(self.tech?)?.checked_sub(Self::TECH)?;
        TechFilter::ALL.get(index as usize).copied()
    }

    pub(crate) fn tab_at(self, slot: u32) -> Option<PlayerPage> {
        let first = self.tech?.checked_sub(PlayerPage::ALL.len() as u32)?;
        PlayerPage::ALL.get(slot.checked_sub(first)? as usize).copied()
    }

    pub(crate) fn at(self, slot: u32) -> Option<PlayerHeading> {
        if let Some(offset @ 0..=1) = self.game.and_then(|first| slot.checked_sub(first)) {
            let (id, string, rect) = if offset == 0 {
                (0x17a, string_ids::IDS_MUTUAL_DIPLOMACY_SETTINGS, [7, 50, 561, 74])
            } else {
                (0x17b, string_ids::IDS_GAME_OPTIONS, [600, 50, 774, 74])
            };
            return Some(PlayerHeading { id, string, rect, group: 8, shown: true, font_height: 20 });
        }
        let (id, string, x, y, width, group, shown) = match slot.checked_sub(self.players?)? {
            0 => (0x12e, string_ids::IDS_LOBBY_RESOURCES, 145, 25, 290, 4, self.page == PlayerPage::Resources),
            1 => (0x15b, string_ids::IDS_MAX_PLAYERS, 5, 25, 125, 4, true),
            n @ 2..=6 => {
                let i = n - 2;
                (
                    0x12f + i,
                    string_ids::IDS_RESOURCE_NAME_FIRST + i,
                    145 + i * 55,
                    50,
                    55,
                    4,
                    self.page == PlayerPage::Resources,
                )
            }
            7 => (0x13b, string_ids::IDS_START_EPOCH, 440, 50, 175, 4, self.page == PlayerPage::Resources),
            8 => (0x16b, string_ids::IDS_END_EPOCH, 620, 50, 175, 4, self.page == PlayerPage::Resources),
            n @ 9..=12 => {
                let i = n - 9;
                (
                    0x16c + i,
                    string_ids::IDS_CPU + i,
                    505 + i / 2 * 55,
                    25 + i % 2 * 25,
                    48,
                    4,
                    self.page == PlayerPage::Players,
                )
            }
            13 => (0x13e, string_ids::IDS_SE_CIVILIZATION, 325, 50, 175, 4, self.page == PlayerPage::Players),
            14 => (0x13f, string_ids::IDS_SE_PLAYER, 145, 50, 175, 4, self.page == PlayerPage::Players),
            n @ 15..=23 => {
                let i = n - 15;
                let (x, y, width) = if i == 8 { (570, 50, 175) } else { (158 + 50 * i, 50 - i % 2 * 25, 75) };
                (0x171 + i, string_ids::IDS_SE_ACTIVE + i, x, y, width, 4, self.page == PlayerPage::Ai)
            }
            24 => (0x143, string_ids::IDS_ALL_PLAYERS, 5, 74, 100, 4, true),
            _ => match slot.checked_sub(self.tech?)? {
                0 => (0x145, string_ids::IDS_SE_PLAYER, 5, 50, 140, 5, true),
                1 => (0x146, string_ids::IDS_UNIT_TYPES, 5, 200, 140, 5, true),
                2 => (0x147, string_ids::IDS_ENABLE_TECHNOLOGIES, 245, 50, 250, 5, true),
                3 => (0x148, string_ids::IDS_DISABLE_TECHNOLOGIES, 545, 50, 250, 5, true),
                _ => return None,
            },
        };
        // Build/Repair uses the small font inside the same 16px row.
        let font_height = if id == 0x175 { 11 } else { 16 };
        Some(PlayerHeading { id, string, group, shown, rect: [x, y, x + width - 1, y + 15], font_height })
    }

    pub(crate) fn by_id(self, id: u32) -> Option<PlayerHeading> {
        let first = self.players?;
        let tech = self.tech?;
        (first..first + Self::PLAYERS)
            .chain(tech..tech + Self::TECH)
            .chain(self.game.into_iter().flat_map(|i| i..i + 2))
            .filter_map(|slot| self.at(slot))
            .find(|h| h.id == id)
    }
}

/// The first diplomacy button of a player (the upper triangle packed row by row; `PairIndex`).
pub(super) fn pair_index(player: u32) -> u32 {
    let remaining = 16u32.wrapping_sub(player);
    120u32.wrapping_sub((remaining.wrapping_add(1).wrapping_mul(remaining) as f32 * 0.5f32) as u32)
}
