//! The summary's tabs and actions are also used by the browser's Iced host.
pub const TIMELINE_GRAPH_COUNT: usize = 3;

/// A page of the summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tab {
    #[default]
    Summary,
    TimeLine,
    Military,
    Economy,
    Epoch,
    Society,
    Misc,
}

impl Tab {
    pub const ALL: [Tab; 7] =
        [Tab::Summary, Tab::TimeLine, Tab::Military, Tab::Economy, Tab::Epoch, Tab::Society, Tab::Misc];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Its number in the preferences, from 1.
    /// Scenarios omit Economy. Restore the nearest legal preference on every host.
    pub fn saved(page: u32, scenario: bool) -> Self {
        match Self::ALL[page.clamp(1, Self::ALL.len() as u32) as usize - 1] {
            Self::Economy if scenario => Self::Summary,
            tab => tab,
        }
    }

    pub const fn page(self) -> u32 {
        self as u32 + 1
    }
}

/// An event of the summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostGameEvent {
    Page(Tab),
    /// A player's check box in the graphs, by row (0 to 15).
    Player {
        row: usize,
        shown: bool,
    },
    Exit,
    Open,
    Close,
    NextGraph,
}

#[cfg(not(target_os = "unknown"))]
impl PostGameEvent {
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0x1901..=0x1907 => Self::Page(Tab::ALL[(number - 0x1901) as usize]),
            0x1908 => Self::Exit,
            0x1910..=0x191f => Self::Player { row: (number - 0x1910) as usize, shown: true },
            0x1920..=0x192f => Self::Player { row: (number - 0x1920) as usize, shown: false },
            0x1930 => Self::Open,
            0x1931 => Self::Close,
            0x1932 => Self::NextGraph,
            _ => return None,
        })
    }

    /// Its number, for the recorded cases.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Page(tab) => 0x1900 + tab.page(),
            Self::Exit => 0x1908,
            Self::Player { row, shown: true } => 0x1910 + row as u32,
            Self::Player { row, shown: false } => 0x1920 + row as u32,
            Self::Open => 0x1930,
            Self::Close => 0x1931,
            Self::NextGraph => 0x1932,
        }
    }

    /// The event of a row of `dbuicontrolevents`.
    #[cfg(test)]
    pub(crate) fn of_control(id: u32) -> Option<Self> {
        Some(match id {
            144..=150 => Self::Page(Tab::ALL[(id - 144) as usize]),
            151 => Self::Exit,
            152..=167 => Self::Player { row: (id - 152) as usize, shown: true },
            168..=183 => Self::Player { row: (id - 168) as usize, shown: false },
            184 => Self::NextGraph,
            _ => return None,
        })
    }
}
