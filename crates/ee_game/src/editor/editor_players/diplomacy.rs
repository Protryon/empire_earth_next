//! Who is whose enemy: the grid of the players' pairs.

use super::*;

/// The players in `slots`, up to the last a world can have.
pub(super) fn players(slots: std::ops::Range<u32>) -> impl Iterator<Item = PlayerId> {
    slots.filter_map(|slot| PlayerId::from_index(slot as usize))
}

/// One shared stance per unordered pair. A cell stays blank until loaded or clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PairStance {
    pub allies: bool,
    pub drawn: bool,
}

impl PairStance {
    pub(crate) fn help(self) -> u32 {
        if self.allies {
            string_ids::IDS_PLAYERS_CURRENTLY_ALLIES
        } else {
            string_ids::IDS_PLAYERS_CURRENTLY_ENEMIES
        }
    }
}

const LAST_PLAYER: u32 = PlayerId::MAX_SLOTS as u32 - 1;
pub(super) const PAIRS: usize = (LAST_PLAYER * (LAST_PLAYER - 1) / 2) as usize;

const LEFT: u32 = 274;
const TOP: u32 = 125;
const PITCH: u32 = 25;

/// The two players of a button of the diplomacy grid, from 1: the button's row and its column, a later player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerPair {
    pub(super) row: u32,
    pub(super) col: u32,
}

impl PlayerPair {
    /// The first button's control id. The others follow in the order of [`Self::all`].
    const FIRST_ID: u32 = 1245;

    /// The pairs of 16 players in the order of their buttons.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..LAST_PLAYER).flat_map(|row| (row + 1..=LAST_PLAYER).map(move |col| Self { row, col }))
    }

    /// The pair of a player and one that comes after it.
    pub(super) fn of(player: PlayerId, other: PlayerId) -> Self {
        Self { row: player.raw().into(), col: other.raw().into() }
    }

    pub fn row(self) -> u32 {
        self.row
    }

    pub fn col(self) -> u32 {
        self.col
    }

    pub(crate) fn index(self) -> usize {
        (pair_index(self.row) + self.col - self.row - 1) as usize
    }

    pub(crate) fn id(self) -> u32 {
        Self::FIRST_ID + self.index() as u32
    }

    pub(crate) fn by_id(id: u32) -> Option<Self> {
        Self::all().nth(id.checked_sub(Self::FIRST_ID)? as usize)
    }

    /// The top left of the pair's 23 x 23 button on the options page.
    pub(crate) fn origin(self) -> [u32; 2] {
        [DiplomacyGrid::column_x(self.col), DiplomacyGrid::row_y(self.row)]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiplomacyGrid {
    pub(crate) first_slot: Option<u32>,
    pub(crate) names: std::sync::Arc<[String; 15]>,
    pub(super) pairs: [PairStance; PAIRS],
    pub(crate) hovered: Option<PlayerPair>,
}

impl Default for DiplomacyGrid {
    fn default() -> Self {
        Self { first_slot: None, names: Default::default(), pairs: [PairStance::default(); PAIRS], hovered: None }
    }
}

impl DiplomacyGrid {
    pub(crate) const SIDE: u32 = 23;
    pub(crate) const ROW_LABEL_X: u32 = LEFT - PITCH;
    pub(crate) const COLUMN_LABEL_Y: u32 = TOP - PITCH;

    pub(crate) fn column_x(player: u32) -> u32 {
        LEFT + (player - 1) * PITCH
    }

    pub(crate) fn row_y(player: u32) -> u32 {
        TOP + (player - 1) * PITCH
    }

    pub(crate) fn label_at(&self, slot: u32) -> Option<u32> {
        let index = slot.checked_sub(self.first_slot?.checked_sub(45)?)?;
        (index < 45).then(|| 1200 + index)
    }

    pub(crate) fn label(&self, id: u32, count: u32) -> Option<(String, bool, [u32; 4])> {
        match id {
            1200..=1214 => {
                let column = id - 1200;
                let x = Self::column_x(column + 2);
                let y = Self::COLUMN_LABEL_Y;
                Some(((column + 2).to_string(), column + 1 < count, [x, y, x + Self::SIDE - 1, y + Self::SIDE - 1]))
            }
            1215..=1244 => {
                let row = (id - 1215) / 2;
                let y = Self::row_y(row + 1);
                let x = Self::ROW_LABEL_X;
                let shown = row + 1 < count;
                Some(if id % 2 == 1 {
                    ((row + 1).to_string(), shown, [x, y, x + Self::SIDE - 1, y + Self::SIDE - 1])
                } else {
                    (self.names[row as usize].clone(), shown, [7, y, 131, y + Self::SIDE - 1])
                })
            }
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn hide_sprites_for_test(&mut self) {
        for pair in &mut self.pairs {
            pair.drawn = false;
        }
    }

    pub(crate) fn pair_at(&self, slot: u32) -> Option<PlayerPair> {
        PlayerPair::all().nth(slot.checked_sub(self.first_slot?)? as usize)
    }

    pub(crate) fn stance(&self, pair: PlayerPair) -> PairStance {
        self.pairs[pair.index()]
    }

    pub(crate) fn toggle(&mut self, pair: PlayerPair) -> PairStance {
        let stance = &mut self.pairs[pair.index()];
        stance.allies = !stance.allies;
        stance.drawn = true;
        *stance
    }

    pub(crate) fn hit([x, y]: [i32; 2], count: u32) -> Option<PlayerPair> {
        let player = |cursor, start| {
            let offset = u32::try_from(cursor).ok()?.checked_sub(start)?;
            (offset % PITCH < Self::SIDE).then_some(1 + offset / PITCH)
        };
        let row = player(y, TOP)?;
        let col = player(x, LEFT)?;
        (row < col && col <= count.min(LAST_PLAYER)).then_some(PlayerPair { row, col })
    }
}
