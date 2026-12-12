//! Scenario editor player rows, resources, AI, technology lists and game options.
//! The form model owns page navigation and player counts. Other controls use the player host.
//! Host calls can reenter the tab, so drop model locks before invoking them.

use core::cell::Cell;

// ---- the control kinds the host makes (`EeScreensSeplCtl::kind`)

/// `UITextLabel`.
pub const EE_SCREENS_SEPL_LABEL: u32 = 1;
/// `UIEditBox` (extra: max characters, numeric).
pub const EE_SCREENS_SEPL_EDIT: u32 = 2;
/// `UIComboBox` (extra: the lines (`EE_SCREENS_SEPL_LINES_*`), the first selection or -1).
pub const EE_SCREENS_SEPL_COMBO: u32 = 3;
/// `UICheckBox`.
pub const EE_SCREENS_SEPL_CHECK: u32 = 5;
/// `UISlider` (extra: the range's low and high, the page size, the value).
pub const EE_SCREENS_SEPL_SLIDER: u32 = 6;
/// `EESEUITechListBox`.
pub const EE_SCREENS_SEPL_TECH_LIST: u32 = 8;
/// `EEUIBColor` (extra: the player).
pub const EE_SCREENS_SEPL_COLOR: u32 = 12;
/// `UIRadioButton` (extra: checked).
pub const EE_SCREENS_SEPL_RADIO: u32 = 14;
/// A combo box of the trigger screens (extra: the class, the lines, the border, always dirty): its text box's
/// opacity, always dirty, the text colour, the selected line's colour, its opacity, in that order.
pub const EE_SCREENS_SEPL_LIST_COMBO: u32 = 17;
/// `EESETSOUnitList` (the object screen's picked units).
pub const EE_SCREENS_SEPL_UNIT_LIST: u32 = 18;
/// `UIButton` with a text (extra: the border): its opacity, text in the font, text colour.
pub const EE_SCREENS_SEPL_BUTTON: u32 = 19;

/// A combo box's first lines: none, the epochs' titles.
pub const EE_SCREENS_SEPL_LINES_NONE: i32 = 0;
pub const EE_SCREENS_SEPL_LINES_EPOCHS: i32 = 1;

/// The texts (`EeScreensSeplCtl::text`): none (""), a resource string, the number printed ("%ld"), the resource
/// string then the number ("%s %ld").
pub const EE_SCREENS_SEPL_TEXT_NONE: u32 = 0;
pub const EE_SCREENS_SEPL_TEXT_STRING: u32 = 1;
pub const EE_SCREENS_SEPL_TEXT_NUMBER: u32 = 2;
pub const EE_SCREENS_SEPL_TEXT_STRING_NUMBER: u32 = 3;
/// An engine choice's text (Classic, Random, or the AI's manifest name): `string` is the choice.
pub const EE_SCREENS_SEPL_TEXT_ENGINE: u32 = 6;

/// The screen font and its small, medium and large variants.
pub const EE_SCREENS_SEPL_FONT_SCREEN: u32 = 0;
pub const EE_SCREENS_SEPL_FONT_530: u32 = 1;
pub const EE_SCREENS_SEPL_FONT_534: u32 = 2;
pub const EE_SCREENS_SEPL_FONT_538: u32 = 3;

/// `EeScreensSeplCtl::flags`: the text yellow and transparent;
/// the height the font's (`h` added).
pub const EE_SCREENS_SEPL_FG: u32 = 1;
pub const EE_SCREENS_SEPL_FONT_HEIGHT: u32 = 4;
/// A slider's range set before its page size (else the page size first); its value set unless `i32::MIN`.
pub const EE_SCREENS_SEPL_RANGE_FIRST: u32 = 8;

/// No alignment set; no opacity set.
pub const EE_SCREENS_SEPL_NONE: i32 = -1;

/// One control as the host makes it: `new` of the kind's class at the index, the alignment, the opacities, the
/// text colour, then `AddControl` to each control group of `groups` (a bit per group).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeScreensSeplCtl {
    pub kind: u32,
    pub id: u32,
    pub index: u32,
    pub font: u32,
    pub text: u32,
    pub string: u32,
    pub number: i32,
    pub flags: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub align: i32,
    /// the background opacity (`SetBgOpacity`), the text box's or scroll bar's (`SetTextBoxBgOpacity`,
    /// `SetScrollBarBgOpacity`); negative: not set
    pub bg: f32,
    pub bg2: f32,
    pub groups: u32,
    pub extra: [i32; 4],
    /// a combo box's list's height and its text's characters (400 and 0 unless set)
    pub list_height: i32,
    pub max_chars: i32,
}

impl EeScreensSeplCtl {
    pub(crate) fn new(kind: u32, id: u32, x: f32, y: f32, w: f32, h: f32) -> Self {
        EeScreensSeplCtl {
            kind,
            id,
            index: 0,
            font: EE_SCREENS_SEPL_FONT_SCREEN,
            text: EE_SCREENS_SEPL_TEXT_NONE,
            string: 0,
            number: 0,
            flags: 0,
            x,
            y,
            w,
            h,
            align: EE_SCREENS_SEPL_NONE,
            bg: -1.0,
            bg2: -1.0,
            groups: 0,
            extra: [0; 4],
            list_height: 400,
            max_chars: 0,
        }
    }
    pub(crate) fn font(mut self, f: u32) -> Self {
        self.font = f;
        self
    }
    pub(crate) fn string(mut self, id: u32) -> Self {
        self.text = EE_SCREENS_SEPL_TEXT_STRING;
        self.string = id;
        self
    }
    pub(crate) fn text(mut self, kind: u32, id: u32, n: i32) -> Self {
        self.text = kind;
        self.string = id;
        self.number = n;
        self
    }
    pub(crate) fn flags(mut self, f: u32) -> Self {
        self.flags |= f;
        self
    }
    pub(crate) fn align(mut self, a: i32) -> Self {
        self.align = a;
        self
    }
    pub(crate) fn bg(mut self, bg: f32) -> Self {
        self.bg = bg;
        self
    }
    pub(crate) fn bg2(mut self, bg: f32) -> Self {
        self.bg2 = bg;
        self
    }
    pub(crate) fn group(mut self, g: u32) -> Self {
        self.groups |= 1 << g;
        self
    }
    pub(crate) fn extra(mut self, e: [i32; 4]) -> Self {
        self.extra = e;
        self
    }
}

// ---- the host's ops (`ee_screenscpp_sepl`: `p` three handles, `i` four integers, `f` four floats)

/// p0 made from the control record p1 (an `EeScreensSeplCtl`) on the form p2 -> the handle in p0.
pub const EE_SCREENS_SEPL_OP_MAKE: u32 = 1;
/// The control p0 deleted (none: nothing).
pub const EE_SCREENS_SEPL_OP_DELETE: u32 = 2;
/// The control p0's rectangle -> f0..f3 (left, top, right, bottom).
pub const EE_SCREENS_SEPL_OP_RECT: u32 = 3;
/// The control p0's display mode set to i0 / -> its display mode.
pub const EE_SCREENS_SEPL_OP_SET_DISPLAY: u32 = 4;
pub const EE_SCREENS_SEPL_OP_DISPLAY: u32 = 5;
/// The check box p0 checked (i0) / -> whether it is.
pub const EE_SCREENS_SEPL_OP_SET_CHECKED: u32 = 6;
pub const EE_SCREENS_SEPL_OP_CHECKED: u32 = 7;
/// The combo box p0 emptied / given a line (text i0, string i1, number i2 as `EE_SCREENS_SEPL_TEXT_*`).
pub const EE_SCREENS_SEPL_OP_COMBO_CLEAR: u32 = 8;
pub const EE_SCREENS_SEPL_OP_COMBO_APPEND: u32 = 9;
/// -> the combo box p0's selection (`GetCurrentSelection`; -1 left when it has none).
pub const EE_SCREENS_SEPL_OP_COMBO_SELECTION: u32 = 10;
/// The combo box p0's selection set to i0.
pub const EE_SCREENS_SEPL_OP_SET_SELECTION: u32 = 12;
/// The edit box p0's text set to the number i0 ("%lu") / to the edit box p1's first line / -> its first line as
/// an integer (`GetTextAsInt`).
/// -> the slider p0's value / its value set to i0.
pub const EE_SCREENS_SEPL_OP_SLIDER: u32 = 16;
pub const EE_SCREENS_SEPL_OP_SET_SLIDER: u32 = 17;
/// The label p0's text set to the number i0 (`SetText(long)`; i1: `SetText(unsigned long)`).
pub const EE_SCREENS_SEPL_OP_LABEL_NUMBER: u32 = 18;
/// The colour button p0's colour -> / set to i0.
pub const EE_SCREENS_SEPL_OP_COLOR: u32 = 19;
pub const EE_SCREENS_SEPL_OP_SET_COLOR: u32 = 20;
/// The control group i0 of the form of the control p0 enabled (i1) or disabled.
pub const EE_SCREENS_SEPL_OP_GROUP: u32 = 21;
/// The trigger event i0 of the control p0 set: i1 the event (`EE_SCREENS_SEPL_EVENT_*`) over the control p1.
pub const EE_SCREENS_SEPL_OP_EVENT: u32 = 25;
/// The game options' rules: -> f-less i0 minimum, i1 maximum, i2 default of the unit limit.
pub const EE_SCREENS_SEPL_OP_UNIT_LIMIT_RULES: u32 = 30;
/// -> `gWorld.GetNumPlayers()` / whether player i0 exists / `gMaxPlayers`.
pub const EE_SCREENS_SEPL_OP_NUM_PLAYERS: u32 = 31;
pub const EE_SCREENS_SEPL_OP_PLAYER_EXISTS: u32 = 32;
pub const EE_SCREENS_SEPL_OP_MAX_PLAYERS: u32 = 33;
/// An `EESEAChangeWorldPlayerCount(i0)` posted.
pub const EE_SCREENS_SEPL_OP_POST_PLAYER_COUNT: u32 = 34;
/// -> whether player i0 has a computer player.
pub const EE_SCREENS_SEPL_OP_IS_COMPUTER: u32 = 35;
/// The tech type lists rebuilt from the tech tree (`BuildTechTypeLists`' sort into `EESEPSSetPlayers`' lists).
pub const EE_SCREENS_SEPL_OP_TECH_TYPES: u32 = 36;
/// The tech lists p0 (enabled) and p1 (disabled) refilled for player i1 from list i0
/// (`kSETechList*`) / both rebuilt.
pub const EE_SCREENS_SEPL_OP_FILL_TECHS: u32 = 37;
pub const EE_SCREENS_SEPL_OP_REBUILD_TECHS: u32 = 38;
/// -> player i0's: resource cap i1 / tech tree's current epoch / end epoch / start epoch / shared line of sight /
/// the game options' colour / CPU-only flag; the computer player's flag i1 (`EE_SCREENS_SEPL_AI_*`); f0 its
/// citizen percentage.
pub const EE_SCREENS_SEPL_OP_PLAYER_GET: u32 = 39;
/// Player i0's value i1 (as above) set to i2 (the citizen percentage f0).
pub const EE_SCREENS_SEPL_OP_PLAYER_SET: u32 = 40;
/// The combo box p0 filled with the civilizations (none, the built-ins, the custom files), the first picked.
pub const EE_SCREENS_SEPL_OP_CIV_FILL: u32 = 41;
/// The combo box p0's civilization picked for player i0 (unknown: none, titled "unknown").
pub const EE_SCREENS_SEPL_OP_CIV_SELECT: u32 = 42;
/// Player i0's civilization from the combo box p0 -> whether it changed.
pub const EE_SCREENS_SEPL_OP_CIV_APPLY: u32 = 43;
/// The combo box p0 emptied and given the epochs' titles from i0 on.
pub const EE_SCREENS_SEPL_OP_FILL_EPOCHS: u32 = 44;
/// The edit box p0's text set to player i0's name / player i0's name set from it.
pub const EE_SCREENS_SEPL_OP_NAME_TO_EDIT: u32 = 45;
pub const EE_SCREENS_SEPL_OP_NAME_FROM_EDIT: u32 = 46;
/// Trace identifier for reading a player name into the diplomacy grid.
pub const EE_SCREENS_SEPL_OP_DIPLOMACY_NAME: u32 = 47;
/// Player i0's tech tree's epoch range reset to i1..i2 (`ResetEpochRange`).
pub const EE_SCREENS_SEPL_OP_EPOCH_RANGE: u32 = 48;
/// Player i0's colour set from the colour button p0 -> whether it differed.
pub const EE_SCREENS_SEPL_OP_APPLY_COLOR: u32 = 49;
/// -> player i0's `mEnemies[i1]`.
pub const EE_SCREENS_SEPL_OP_ENEMY: u32 = 50;
/// The stance of players i0 and i1 set to i2 (`SetDiplomaticStance`).
pub const EE_SCREENS_SEPL_OP_SET_STANCE: u32 = 51;
/// -> / set to i1 the world's value i0 (`EE_SCREENS_SEPL_WORLD_*`).
pub const EE_SCREENS_SEPL_OP_WORLD_GET: u32 = 52;
pub const EE_SCREENS_SEPL_OP_WORLD_SET: u32 = 53;
/// The load thread's message i0 (406, 403, 407) posted for player i1 with i2 (406, 407: the player's tech tree's
/// start epoch, read by the host).
pub const EE_SCREENS_SEPL_OP_LOAD_THREAD: u32 = 54;
/// The mini-map redrawn (if any) / recoloured.
pub const EE_SCREENS_SEPL_OP_MINIMAP_REDRAW: u32 = 55;
pub const EE_SCREENS_SEPL_OP_MINIMAP_RECOLOR: u32 = 56;
/// The list box p0 emptied.
pub const EE_SCREENS_SEPL_OP_LIST_CLEAR: u32 = 60;
/// -> the combo box p0's line count.
pub const EE_SCREENS_SEPL_OP_LINE_COUNT: u32 = 61;
/// -> the edit box p0's first line as `atoi` reads it.
pub const EE_SCREENS_SEPL_OP_EDIT_ATOI: u32 = 62;
/// The control p0 given one screen event (`EECreateScreenEvent(i0)`) on the triggers of the bits i1 (checked,
/// unchecked, selection changed).
pub const EE_SCREENS_SEPL_OP_SCREEN_EVENT: u32 = 63;
/// The label p0's text set to a text (i0 as `EE_SCREENS_SEPL_TEXT_*`, i1 the string, i2 the number).
pub const EE_SCREENS_SEPL_OP_LABEL_TEXT: u32 = 64;
/// Player i0's engine choice i1 applied to its computer player (resolved from the seed and the slot when random;
/// its old state dropped).
pub const EE_SCREENS_SEPL_OP_APPLY_ENGINE: u32 = 65;

/// The trigger events: the start epoch's (`EESEERust` start epoch over the end epoch combo box p1), a slider's
/// label (`UIESliderChange(p1, 1, 0)`), the unit limit's (`EESEENewUnitLimit(p1, 1, 0)`), the display epochs box's
/// screen event.
pub const EE_SCREENS_SEPL_EVENT_START_EPOCH: i32 = 1;
pub const EE_SCREENS_SEPL_EVENT_SLIDER: i32 = 2;
pub const EE_SCREENS_SEPL_EVENT_UNIT_LIMIT: i32 = 3;

/// Player values (`EE_SCREENS_SEPL_OP_PLAYER_GET`/`SET`).
pub const EE_SCREENS_SEPL_PV_CAP: i32 = 1;
pub const EE_SCREENS_SEPL_PV_CURRENT_EPOCH: i32 = 2;
pub const EE_SCREENS_SEPL_PV_END_EPOCH: i32 = 3;
pub const EE_SCREENS_SEPL_PV_START_EPOCH: i32 = 4;
pub const EE_SCREENS_SEPL_PV_SHARED_LOS: i32 = 5;
pub const EE_SCREENS_SEPL_PV_OPTIONS_COLOR: i32 = 6;
pub const EE_SCREENS_SEPL_PV_OPTIONS_CPU: i32 = 7;
pub const EE_SCREENS_SEPL_PV_AI: i32 = 8;
pub const EE_SCREENS_SEPL_PV_CITIZENS: i32 = 9;
pub const EE_SCREENS_SEPL_PV_ID: i32 = 10;
/// the game options' engine choice (`EEGameOptionsPlayer::mEngine`)
pub const EE_SCREENS_SEPL_PV_OPTIONS_ENGINE: i32 = 11;

/// The computer player's flags (`EE_SCREENS_SEPL_PV_AI`'s third integer): active, cheating, attack, defend,
/// build, explore, ignore others, gather.
pub const EE_SCREENS_SEPL_AI_COUNT: usize = 8;

/// The world's values: the population limit, the wonders to win, victory, teams locked, cheats, unit
/// improvements, carbon; the game options' unit limit, wonders, victory, lock teams, cheat codes.
pub const EE_SCREENS_SEPL_WORLD_POPULATION: i32 = 1;
pub const EE_SCREENS_SEPL_WORLD_WONDERS: i32 = 2;
pub const EE_SCREENS_SEPL_WORLD_VICTORY: i32 = 3;
pub const EE_SCREENS_SEPL_WORLD_TEAMS: i32 = 4;
pub const EE_SCREENS_SEPL_WORLD_CHEATS: i32 = 5;
pub const EE_SCREENS_SEPL_WORLD_IMPROVEMENTS: i32 = 6;
pub const EE_SCREENS_SEPL_WORLD_CARBON: i32 = 7;
pub const EE_SCREENS_SEPL_WORLD_OPT_UNIT_LIMIT: i32 = 8;
pub const EE_SCREENS_SEPL_WORLD_OPT_WONDERS: i32 = 9;
pub const EE_SCREENS_SEPL_WORLD_OPT_VICTORY: i32 = 10;
pub const EE_SCREENS_SEPL_WORLD_OPT_TEAMS: i32 = 11;
pub const EE_SCREENS_SEPL_WORLD_OPT_CHEATS: i32 = 12;

/// `kDisplayModeShown` / `kDisplayModeHidden`.
pub const EE_SCREENS_SEPL_SHOWN: i32 = 1;
pub const EE_SCREENS_SEPL_HIDDEN: i32 = 0;
/// `kTextAlignLeft` / `kTextAlignCenter`.
pub const EE_SCREENS_SEPL_ALIGN_LEFT: i32 = 0;
pub const EE_SCREENS_SEPL_ALIGN_CENTER: i32 = 1;

/// The pages (`kPlayerScreen*`).
pub const EE_SCREENS_SEPL_PAGE1: u32 = 0;
pub const EE_SCREENS_SEPL_PAGE2: u32 = 1;
pub const EE_SCREENS_SEPL_AI_SETTINGS: u32 = 2;
pub const EE_SCREENS_SEPL_TECH_TREE: u32 = 3;
pub const EE_SCREENS_SEPL_OPTIONS: u32 = 4;

/// The editing player is shared by the Units tab and the Players technology page.
/// Human is the default owner. A freshly populated list has no highlighted row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlayerSelector {
    count: usize,
    pub selected: Option<usize>,
    pub visible: bool,
    pub origin: [i32; 2],
}

impl PlayerSelector {
    pub(crate) fn reset(&mut self, count: u32) {
        self.count = count.min(16) as usize;
        self.selected = None;
    }

    pub(crate) fn select(&mut self, line: usize) -> bool {
        if line >= self.count {
            return false;
        }
        // Re-selecting Human before any other player keeps the initial list unhighlighted.
        if line != self.index() {
            self.selected = Some(line);
        }
        true
    }

    pub(crate) fn index(self) -> usize {
        self.selected.unwrap_or(0)
    }

    pub(crate) fn labels(self, mut string: impl FnMut(u32) -> String) -> Vec<String> {
        let prefix = string(EE_SCREENS_SEPL_IDS_SE_PLAYER);
        (1..=self.count)
            .map(|n| if n == 1 { string(EE_SCREENS_SEPL_IDS_SE_HUMAN) } else { format!("{prefix} {n}") })
            .collect()
    }
}

/// Player limits exclude Gaia. An untouched selector displays its first line without a highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCounts {
    limit: u32,
    selected: Option<usize>,
}

impl Default for PlayerCounts {
    fn default() -> Self {
        Self { limit: 16, selected: None }
    }
}

impl PlayerCounts {
    pub(crate) fn labels(self, players: &str) -> Vec<String> {
        (2..=self.limit).map(|n| format!("{n} {players}")).collect()
    }

    pub(crate) fn selection(self) -> Option<usize> {
        self.selected
    }

    pub(crate) fn count(self) -> u32 {
        2 + self.selected.unwrap_or(0) as u32
    }
}

/// Source and range for a transfer between the two technology lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechArrow {
    Right,
    Left,
    AllRight,
    AllLeft,
}

impl TechArrow {
    pub const ALL: [Self; 4] = [Self::Right, Self::Left, Self::AllRight, Self::AllLeft];

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x156)? as usize).copied()
    }

    pub(crate) fn caption(self) -> &'static str {
        [">", "<", ">>", "<<"][self as usize]
    }

    pub(crate) fn single(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }

    pub(crate) fn moves_from_enabled(self) -> bool {
        matches!(self, Self::Right | Self::AllRight)
    }

    /// The action's line range is inclusive. A stale selection must never move another entry.
    pub(crate) fn range(self, len: i32, selected: i32) -> Option<[i32; 2]> {
        if self.single() {
            (0..len).contains(&selected).then_some([selected, selected])
        } else if len > 0 {
            Some([0, len - 1])
        } else {
            None
        }
    }
}

/// Filter for both lists on the technology page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum TechFilter {
    #[default]
    Units,
    Buildings,
    Heroes,
    Technologies,
}

impl TechFilter {
    pub const ALL: [Self; 4] = [Self::Units, Self::Buildings, Self::Heroes, Self::Technologies];

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x14a)? as usize).copied()
    }

    pub(crate) fn string(self) -> u32 {
        EE_SCREENS_SEPL_IDS_SE_UNIT_GROUP_FIRST + self as u32
    }
}

/// The player pages in visual order, including the technology sub-screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PlayerPage {
    #[default]
    Resources = EE_SCREENS_SEPL_PAGE1,
    Players = EE_SCREENS_SEPL_PAGE2,
    Ai = EE_SCREENS_SEPL_AI_SETTINGS,
    Tech = EE_SCREENS_SEPL_TECH_TREE,
    Options = EE_SCREENS_SEPL_OPTIONS,
}

impl PlayerPage {
    pub const ALL: [Self; 5] = [Self::Resources, Self::Players, Self::Ai, Self::Tech, Self::Options];

    pub(crate) fn id(self) -> u32 {
        [0x12c, 0x15d, 0x170, 0x12d, 0x15a][self as usize]
    }

    pub(crate) fn string(self) -> u32 {
        [20519, 20520, 20565, 20521, 20546][self as usize]
    }

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.id() == id)
    }
}

/// The form, its controls and the world.
pub trait SeplHost {
    /// The two hosts that change the active player notify the unit and technology tabs.
    fn player_changed(&mut self) {}

    fn player_name(&mut self, _player: u32) -> Vec<u8> {
        Vec::new()
    }

    fn set_player_name(&mut self, _player: u32, _name: &[u8]) {}

    fn diplomacy_name(&mut self, _player: u32) -> String {
        String::new()
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32;
}

// ---- the language's strings (`ee/EEStringIDs.h`; the host `static_assert`s them)

pub const EE_SCREENS_SEPL_IDS_MAX_PLAYERS: u32 = 20512;
pub const EE_SCREENS_SEPL_IDS_START_EPOCH: u32 = 20515;
pub const EE_SCREENS_SEPL_IDS_ALL_PLAYERS: u32 = 20517;
pub const EE_SCREENS_SEPL_IDS_SE_PLAYERS: u32 = 20518;
pub const EE_SCREENS_SEPL_IDS_SE_PLAYER: u32 = 20523;
pub const EE_SCREENS_SEPL_IDS_SE_CIVILIZATION: u32 = 20524;
pub const EE_SCREENS_SEPL_IDS_ENABLE_TECHNOLOGIES: u32 = 20528;
pub const EE_SCREENS_SEPL_IDS_DISABLE_TECHNOLOGIES: u32 = 20529;
pub const EE_SCREENS_SEPL_IDS_UNIT_TYPES: u32 = 20530;
pub const EE_SCREENS_SEPL_IDS_SE_UNIT_GROUP_FIRST: u32 = 20531;
pub const EE_SCREENS_SEPL_IDS_DISPLAY_EPOCHS: u32 = 20547;
pub const EE_SCREENS_SEPL_IDS_END_EPOCH: u32 = 20548;
pub const EE_SCREENS_SEPL_IDS_SE_HUMAN: u32 = 20552;
/// Active, Cheat, Attack, Defend, Build/Repair, Explore, Ignore, Gather, Citizen Percentage: 20556..20564.
pub const EE_SCREENS_SEPL_IDS_SE_ACTIVE: u32 = 20556;
pub const EE_SCREENS_SEPL_IDS_RESOURCE_NAME_FIRST: u32 = 30116;
pub const EE_SCREENS_SEPL_IDS_GAME_OPTIONS: u32 = 30237;
pub const EE_SCREENS_SEPL_IDS_LOBBY_RESOURCES: u32 = 30252;
/// Game Unit Limit, Per Player, Wonders For Victory, Victory Allowed, Teams Locked, Cheat Codes, Unit Improvements,
/// CPU, Only, Shared, LOS: 30448..30458.
pub const EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT: u32 = 30448;
pub const EE_SCREENS_SEPL_IDS_MUTUAL_DIPLOMACY_SETTINGS: u32 = 30480;
pub const EE_SCREENS_SEPL_IDS_USE_CARBON_RESOURCE: u32 = 30493;

const IDS_PER_PLAYER: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 1;
const IDS_WONDERS_FOR_VICTORY: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 2;
const IDS_GAME_VICTORY_ALLOWED: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 3;
const IDS_TEAMS_LOCKED: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 4;
const IDS_GAME_CHEAT_CODES: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 5;
const IDS_UNIT_IMPROVEMENTS: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 6;
const IDS_CPU: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 7;

/// The yellow texts' background opacity.
pub(crate) const YELLOW_BG: f32 = 0.4;

/// `kControlTriggerRangeChanged`, `kControlTriggerChecked`, `kControlTriggerUnchecked`,
/// `kControlTriggerSelectionChanged`.
pub const EE_SCREENS_SEPL_TRIGGER_RANGE: i32 = 0x3e8;
pub const EE_SCREENS_SEPL_TRIGGER_CHECKED: i32 = 0x3e9;
pub const EE_SCREENS_SEPL_TRIGGER_UNCHECKED: i32 = 0x3ea;
pub const EE_SCREENS_SEPL_TRIGGER_SELECTION: i32 = 0x3eb;

// ---- the object

use crate::screens::editor_form::SharedEditorModel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowChecks {
    cpu_only: bool,
    shared_los: bool,
    ai: [bool; EE_SCREENS_SEPL_AI_COUNT],
    show_cpu: bool,
    show_los: bool,
    show_ai: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerFlag {
    CpuOnly,
    SharedLos,
    Ai(usize),
}

/// A player checkbox's logical address. Row zero supplies only the eight AI defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerCheck {
    row: usize,
    flag: PlayerFlag,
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
    caps: [std::sync::Arc<str>; 5],
    shown: bool,
}

impl Default for RowResources {
    fn default() -> Self {
        let initial = std::sync::Arc::<str>::from("1000");
        Self { caps: std::array::from_fn(|_| initial.clone()), shown: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerResource {
    row: usize,
    column: usize,
}

impl PlayerResource {
    // AddChar reads at most six input characters. Dropped non-digits still consume one position.
    fn text(input: &str) -> std::sync::Arc<str> {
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
    name: std::sync::Arc<[u8]>,
}

impl PlayerIdentity {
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
            string(EE_SCREENS_SEPL_IDS_SE_HUMAN)
        } else {
            format!("{} {player}", string(EE_SCREENS_SEPL_IDS_SE_PLAYER))
        }
    }

    pub(crate) fn text(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.name)
    }

    pub(crate) fn edit(&mut self, name: &[u8]) {
        let n = ee_ui::text::offset(&ee_ui::text::Platform, name, 50);
        self.name = name[..n].into();
    }
}

/// A player row (`EESEPlayerRow`): row 0 edits all players (no title, name, colour, CPU-only or shared LOS).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    player: usize,
    pub start_epoch: usize,
    pub end_epoch: usize,
    pub color: usize,
    pub control: usize,
    /// the computer player's AI (Classic, Random, the manifest's AIs; none on the all-players row)
    pub engine: usize,
    pub slider: usize,
    pub slider_label: usize,
}

/// One shared stance per unordered pair. A cell stays blank until loaded or clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PairStance {
    pub allies: bool,
    pub drawn: bool,
}

impl PairStance {
    pub(crate) fn help(self) -> i32 {
        use crate::screens::editor_seplx::*;
        if self.allies {
            EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ALLIES
        } else {
            EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ENEMIES
        }
    }
}

pub(crate) const DIPLOMACY_FIRST: u32 = 1245;
const PAIRS: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiplomacyGrid {
    pub(crate) first_slot: Option<u32>,
    pub(crate) names: std::sync::Arc<[String; 15]>,
    pairs: [PairStance; PAIRS],
    pub(crate) hovered: Option<u32>,
}

impl Default for DiplomacyGrid {
    fn default() -> Self {
        Self { first_slot: None, names: Default::default(), pairs: [PairStance::default(); PAIRS], hovered: None }
    }
}

impl DiplomacyGrid {
    pub(crate) fn label_at(&self, slot: u32) -> Option<u32> {
        let index = slot.checked_sub(self.first_slot?.checked_sub(45)?)?;
        (index < 45).then(|| 1200 + index)
    }

    pub(crate) fn label(&self, id: u32, count: u32) -> Option<(String, bool, [u32; 4])> {
        match id {
            1200..=1214 => {
                let column = id - 1200;
                let x = 299 + 25 * column;
                Some(((column + 2).to_string(), column + 1 < count, [x, 100, x + 22, 122]))
            }
            1215..=1244 => {
                let row = (id - 1215) / 2;
                let y = 125 + 25 * row;
                let shown = row + 1 < count;
                Some(if id % 2 == 1 {
                    ((row + 1).to_string(), shown, [249, y, 271, y + 22])
                } else {
                    (self.names[row as usize].clone(), shown, [7, y, 131, y + 22])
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

    pub(crate) fn control_at(&self, slot: u32) -> Option<u32> {
        let index = slot.checked_sub(self.first_slot?)?;
        (index < PAIRS as u32).then(|| DIPLOMACY_FIRST + index)
    }

    pub(crate) fn stance(&self, control: u32) -> Option<PairStance> {
        self.pairs.get(control.checked_sub(DIPLOMACY_FIRST)? as usize).copied()
    }

    pub(crate) fn toggle(&mut self, control: u32) -> Option<PairStance> {
        let pair = self.pairs.get_mut(control.checked_sub(DIPLOMACY_FIRST)? as usize)?;
        pair.allies = !pair.allies;
        pair.drawn = true;
        Some(*pair)
    }

    pub(crate) fn position(control: u32) -> Option<(u32, u32)> {
        let k = control.checked_sub(DIPLOMACY_FIRST)?;
        let row = (1..16).find(|&r| k < pair_index(r + 1))?;
        Some((row, row + 1 + k - pair_index(row)))
    }

    pub(crate) fn hit(x: i32, y: i32, count: u32) -> Option<u32> {
        let x = (x as u32).checked_sub(274)?;
        let y = (y as u32).checked_sub(125)?;
        let (row, col) = (1 + y / 25, 1 + x / 25);
        (x % 25 < 23 && y % 25 < 23 && row < col && col <= count.min(16))
            .then(|| DIPLOMACY_FIRST + pair_index(row) + col - row - 1)
    }
}

/// The game options page (`EESEGamePage`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamePage {
    pub unit_limit_label: usize,
    pub unit_limit_count: usize,
    pub per_player_label: usize,
    pub per_player_count: usize,
    pub wonders_label: usize,
    pub wonders_count: usize,
    pub unit_limit: usize,
    pub wonders: usize,
    /// victory, teams locked, cheat codes, unit improvements, carbon
    pub checks: [usize; 5],
}

/// The player tab (`EESEPlayerScreen`).
#[derive(Debug, Default)]
pub struct Players {
    model: crate::screens::editor_form::SharedEditorModel,
    pub rows: [Row; 17],
    pub tech_list: usize,
    pub other_tech_list: usize,
    pub game: GamePage,
    /// per player: changed, and a full tech tree reload
    pub changes: [Cell<(bool, bool)>; 17],
    pub dirty: Cell<bool>,
}

pub(crate) fn call<H: SeplHost + ?Sized>(h: &mut H, op: u32, p: [usize; 3], ints: [i32; 4]) -> i32 {
    let (mut i, mut f) = (ints, [0.0f32; 4]);
    h.op(op, p, &mut i, &mut f)
}

pub(crate) fn display<H: SeplHost + ?Sized>(h: &mut H, control: usize, shown: bool) {
    let mode = if shown { EE_SCREENS_SEPL_SHOWN } else { EE_SCREENS_SEPL_HIDDEN };
    call(h, EE_SCREENS_SEPL_OP_SET_DISPLAY, [control, 0, 0], [mode, 0, 0, 0]);
}

pub(crate) fn is_shown<H: SeplHost + ?Sized>(h: &mut H, control: usize) -> bool {
    call(h, EE_SCREENS_SEPL_OP_DISPLAY, [control, 0, 0], [0; 4]) == EE_SCREENS_SEPL_SHOWN
}

pub(crate) fn checked<H: SeplHost + ?Sized>(h: &mut H, control: usize) -> bool {
    call(h, EE_SCREENS_SEPL_OP_CHECKED, [control, 0, 0], [0; 4]) != 0
}

pub(crate) fn set_checked<H: SeplHost + ?Sized>(h: &mut H, control: usize, on: bool) {
    call(h, EE_SCREENS_SEPL_OP_SET_CHECKED, [control, 0, 0], [on as i32, 0, 0, 0]);
}

/// A combo box's selection (`GetCurrentSelection`), u32::MAX for none.
pub(crate) fn selection<H: SeplHost + ?Sized>(h: &mut H, control: usize) -> u32 {
    call(h, EE_SCREENS_SEPL_OP_COMBO_SELECTION, [control, 0, 0], [0; 4]) as u32
}

pub(crate) fn set_selection<H: SeplHost + ?Sized>(h: &mut H, control: usize, line: u32) {
    call(h, EE_SCREENS_SEPL_OP_SET_SELECTION, [control, 0, 0], [line as i32, 0, 0, 0]);
}

pub(crate) fn slider<H: SeplHost + ?Sized>(h: &mut H, control: usize) -> i32 {
    call(h, EE_SCREENS_SEPL_OP_SLIDER, [control, 0, 0], [0; 4])
}

pub(crate) fn set_slider<H: SeplHost + ?Sized>(h: &mut H, control: usize, value: i32) {
    call(h, EE_SCREENS_SEPL_OP_SET_SLIDER, [control, 0, 0], [value, 0, 0, 0]);
}

pub(crate) fn label_number<H: SeplHost + ?Sized>(h: &mut H, control: usize, value: i32, unsigned: bool) {
    call(h, EE_SCREENS_SEPL_OP_LABEL_NUMBER, [control, 0, 0], [value, unsigned as i32, 0, 0]);
}

pub(crate) fn group<H: SeplHost + ?Sized>(h: &mut H, control: usize, group: i32, enable: bool) {
    call(h, EE_SCREENS_SEPL_OP_GROUP, [control, 0, 0], [group, enable as i32, 0, 0]);
}

pub(crate) fn rect<H: SeplHost + ?Sized>(h: &mut H, control: usize) -> [f32; 4] {
    let (mut i, mut f) = ([0i32; 4], [0.0f32; 4]);
    h.op(EE_SCREENS_SEPL_OP_RECT, [control, 0, 0], &mut i, &mut f);
    f
}

pub(crate) fn event<H: SeplHost + ?Sized>(h: &mut H, control: usize, trigger: i32, kind: i32, over: usize) {
    call(h, EE_SCREENS_SEPL_OP_EVENT, [control, over, 0], [trigger, kind, 0, 0]);
}

pub(crate) fn player_get<H: SeplHost + ?Sized>(h: &mut H, player: u32, value: i32, arg: i32) -> i32 {
    call(h, EE_SCREENS_SEPL_OP_PLAYER_GET, [0; 3], [player as i32, value, arg, 0])
}

pub(crate) fn player_set<H: SeplHost + ?Sized>(h: &mut H, player: u32, value: i32, arg: i32, to: i32) {
    call(h, EE_SCREENS_SEPL_OP_PLAYER_SET, [0; 3], [player as i32, value, arg, to]);
}

pub(crate) fn num_players<H: SeplHost + ?Sized>(h: &mut H) -> u32 {
    call(h, EE_SCREENS_SEPL_OP_NUM_PLAYERS, [0; 3], [0; 4]) as u32
}

pub(crate) fn player_exists<H: SeplHost + ?Sized>(h: &mut H, player: u32) -> bool {
    call(h, EE_SCREENS_SEPL_OP_PLAYER_EXISTS, [0; 3], [player as i32, 0, 0, 0]) != 0
}

pub(crate) fn delete<H: SeplHost + ?Sized>(h: &mut H, control: usize) {
    if control != 0 {
        call(h, EE_SCREENS_SEPL_OP_DELETE, [control, 0, 0], [0; 4]);
    }
}

/// The controls' maker: the host, the form, the next control index.
pub(crate) struct Maker<'a, H: SeplHost + ?Sized> {
    pub(crate) h: &'a mut H,
    pub(crate) form: usize,
    pub(crate) index: u32,
}

impl<H: SeplHost + ?Sized> Maker<'_, H> {
    /// One control made at the next index; the host answers its handle in p0.
    pub(crate) fn make(&mut self, mut c: EeScreensSeplCtl) -> usize {
        c.index = self.index;
        self.index += 1;
        let (mut i, mut f) = ([0i32; 4], [0.0f32; 4]);
        let mut out = 0usize;
        let p = [&mut out as *mut usize as usize, &c as *const EeScreensSeplCtl as usize, self.form];
        self.h.op(EE_SCREENS_SEPL_OP_MAKE, p, &mut i, &mut f);
        out
    }
}

/// Iced draws the player and technology headings. Preserve their logical form positions
/// for scripts that address controls by index. Group changes leave the last player page intact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerHeadings {
    players: Option<u32>,
    tech: Option<u32>,
    game: Option<u32>,
    page: u32,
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
    const PLAYERS: u32 = 25;
    const TECH: u32 = 4;

    /// Row controls reserve an index for each ID, including the reused player title.
    pub(crate) fn player_row_id(self, slot: u32) -> Option<u32> {
        let offset = slot.checked_sub(self.players? + Self::PLAYERS + 2)?;
        (offset < 18 + 16 * 24).then(|| 400 + offset)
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
                (0x17a, EE_SCREENS_SEPL_IDS_MUTUAL_DIPLOMACY_SETTINGS, [7, 50, 561, 74])
            } else {
                (0x17b, EE_SCREENS_SEPL_IDS_GAME_OPTIONS, [600, 50, 774, 74])
            };
            return Some(PlayerHeading { id, string, rect, group: 8, shown: true, font_height: 20 });
        }
        let (id, string, x, y, width, group, shown) = match slot.checked_sub(self.players?)? {
            0 => (0x12e, EE_SCREENS_SEPL_IDS_LOBBY_RESOURCES, 145, 25, 290, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            1 => (0x15b, EE_SCREENS_SEPL_IDS_MAX_PLAYERS, 5, 25, 125, 4, true),
            n @ 2..=6 => {
                let i = n - 2;
                (
                    0x12f + i,
                    EE_SCREENS_SEPL_IDS_RESOURCE_NAME_FIRST + i,
                    145 + i * 55,
                    50,
                    55,
                    4,
                    self.page == EE_SCREENS_SEPL_PAGE1,
                )
            }
            7 => (0x13b, EE_SCREENS_SEPL_IDS_START_EPOCH, 440, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            8 => (0x16b, EE_SCREENS_SEPL_IDS_END_EPOCH, 620, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            n @ 9..=12 => {
                let i = n - 9;
                (0x16c + i, IDS_CPU + i, 505 + i / 2 * 55, 25 + i % 2 * 25, 48, 4, self.page == EE_SCREENS_SEPL_PAGE2)
            }
            13 => (0x13e, EE_SCREENS_SEPL_IDS_SE_CIVILIZATION, 325, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE2),
            14 => (0x13f, EE_SCREENS_SEPL_IDS_SE_PLAYER, 145, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE2),
            n @ 15..=23 => {
                let i = n - 15;
                let (x, y, width) = if i == 8 { (570, 50, 175) } else { (158 + 50 * i, 50 - i % 2 * 25, 75) };
                (0x171 + i, EE_SCREENS_SEPL_IDS_SE_ACTIVE + i, x, y, width, 4, self.page == EE_SCREENS_SEPL_AI_SETTINGS)
            }
            24 => (0x143, EE_SCREENS_SEPL_IDS_ALL_PLAYERS, 5, 74, 100, 4, true),
            _ => match slot.checked_sub(self.tech?)? {
                0 => (0x145, EE_SCREENS_SEPL_IDS_SE_PLAYER, 5, 50, 140, 5, true),
                1 => (0x146, EE_SCREENS_SEPL_IDS_UNIT_TYPES, 5, 200, 140, 5, true),
                2 => (0x147, EE_SCREENS_SEPL_IDS_ENABLE_TECHNOLOGIES, 245, 50, 250, 5, true),
                3 => (0x148, EE_SCREENS_SEPL_IDS_DISABLE_TECHNOLOGIES, 545, 50, 250, 5, true),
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
pub fn pair_index(player: u32) -> u32 {
    let remaining = 16u32.wrapping_sub(player);
    120u32.wrapping_sub((remaining.wrapping_add(1).wrapping_mul(remaining) as f32 * 0.5f32) as u32)
}

impl Players {
    /// `EESEPlayerScreen`'s constructor on the form: the player pages' controls, the tech tree page's, the game
    /// options page's (ids from 1200); `index` is the form's next control index (advanced).
    pub(crate) fn new<H: SeplHost + ?Sized>(
        h: &mut H,
        form: usize,
        index: &mut u32,
        model: crate::screens::editor_form::SharedEditorModel,
    ) -> Players {
        let mut m = Maker { h, form, index: *index };
        let mut p = Players { model, ..Default::default() };
        p.make_player_controls(&mut m);
        p.make_tech_controls(&mut m);
        p.make_game_page(&mut m);
        *index = m.index;
        p
    }

    fn make_player_controls<H: SeplHost + ?Sized>(&mut self, m: &mut Maker<'_, H>) {
        self.model.lock().player_page = PlayerPage::Resources;
        self.model.lock().player_headings = PlayerHeadings { players: Some(m.index), ..Default::default() };
        m.index += PlayerHeadings::PLAYERS;
        m.index += 2; // Max players and Set All Players are iced controls.
        let mut id = 400u32;
        self.rows[0] = make_row(m, &mut id, 74.0, 0, true);
        for i in 1..=16u32 {
            self.rows[i as usize] = make_row(m, &mut id, (i - 1) as f32 * 26.0 + 130.0, i, false);
        }
        // Preserve the five page slots for the scripted editor.
        m.index += PlayerPage::ALL.len() as u32;
    }

    fn make_tech_controls<H: SeplHost + ?Sized>(&mut self, m: &mut Maker<'_, H>) {
        self.model.lock().player_headings.tech = Some(m.index);
        m.index += PlayerHeadings::TECH + TechFilter::ALL.len() as u32;
        let list = |id: u32, x: f32| {
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_TECH_LIST, id, x, 74.0, 250.0, 450.0)
                .flags(EE_SCREENS_SEPL_FG)
                .bg(YELLOW_BG)
                .bg2(YELLOW_BG)
                .group(5)
        };
        self.tech_list = m.make(list(0x154, 245.0));
        m.index += TechArrow::ALL.len() as u32;
        self.other_tech_list = m.make(list(0x155, 545.0));
        m.index += 1; // Display Epochs
    }

    fn make_game_page<H: SeplHost + ?Sized>(&mut self, m: &mut Maker<'_, H>) {
        const S: u32 = EE_SCREENS_SEPL_TEXT_STRING;
        const N: u32 = EE_SCREENS_SEPL_TEXT_NUMBER;
        let g = &mut self.game;
        m.index += 45; // 15 column numbers, 15 row numbers and 15 names
        {
            let mut model = self.model.lock();
            model.diplomacy.first_slot = Some(m.index);
            model.player_headings.game = Some(m.index + PAIRS as u32);
        }
        m.index += PAIRS as u32 + 2; // diplomacy pairs and the two column titles

        // Game options use the medium font and 125 x 20 sliders.
        let label = |id: u32, text: u32, string: u32, x: f32, y: f32, w: f32| {
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_LABEL, id, x, y, w, 0.0)
                .font(EE_SCREENS_SEPL_FONT_534)
                .text(text, string, 0)
                .flags(EE_SCREENS_SEPL_FG | EE_SCREENS_SEPL_FONT_HEIGHT)
                .bg(YELLOW_BG)
                .group(8)
        };
        let slider = |id: u32, x: f32, y: f32, range: [i32; 3]| {
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_SLIDER, id, x, y, 125.0, 20.0)
                .bg(YELLOW_BG)
                .group(8)
                .extra([range[0], range[1], 1, range[2]])
        };
        let unit_limit = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT;
        g.unit_limit_label = m.make(label(0x15f, S, unit_limit, 600.0, 100.0, 175.0));
        let mut rules = [0i32; 4];
        m.h.op(EE_SCREENS_SEPL_OP_UNIT_LIMIT_RULES, [0; 3], &mut rules, &mut [0.0; 4]);
        let r = rect(m.h, g.unit_limit_label);
        g.unit_limit = m.make(slider(0x160, 600.0, r[3] + 1.0, [rules[0], rules[1], rules[2]]));
        let r = rect(m.h, g.unit_limit);
        g.unit_limit_count = m.make(label(0x16a, N, 0, r[2] + 1.0, r[1], 50.0));
        label_number(m.h, g.unit_limit_count, rules[2], false);
        let (t, e) = (EE_SCREENS_SEPL_TRIGGER_RANGE, EE_SCREENS_SEPL_EVENT_UNIT_LIMIT);
        event(m.h, g.unit_limit, t, e, g.unit_limit_count);
        let r = rect(m.h, g.unit_limit);
        g.per_player_label = m.make(label(0x161, S, IDS_PER_PLAYER, r[0], r[3] + 1.0, 125.0));
        let pr = rect(m.h, g.per_player_label);
        g.per_player_count = m.make(label(0x162, N, 0, pr[2] + 1.0, pr[1], 50.0));
        label_number(m.h, g.per_player_count, rules[2] / 2, false);
        g.wonders_label = m.make(label(0x163, S, IDS_WONDERS_FOR_VICTORY, pr[0], pr[3] + 5.0, 175.0));
        let r = rect(m.h, g.wonders_label);
        g.wonders = m.make(slider(0x164, pr[0], r[3] + 1.0, [0, 6, 3]));
        let r = rect(m.h, g.wonders);
        g.wonders_count = m.make(label(0x165, N, 0, r[2] + 1.0, r[1], 50.0));
        label_number(m.h, g.wonders_count, 3, false);
        event(m.h, g.wonders, EE_SCREENS_SEPL_TRIGGER_RANGE, EE_SCREENS_SEPL_EVENT_SLIDER, g.wonders_count);
        // the five option boxes, each 5 below the one before
        let boxes = [
            (0x166, IDS_GAME_VICTORY_ALLOWED),
            (0x167, IDS_TEAMS_LOCKED),
            (0x168, IDS_GAME_CHEAT_CODES),
            (0x169, IDS_UNIT_IMPROVEMENTS),
            (0x17c, EE_SCREENS_SEPL_IDS_USE_CARBON_RESOURCE),
        ];
        let mut r = rect(m.h, g.wonders);
        for (k, (id, string)) in boxes.into_iter().enumerate() {
            let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_CHECK, id, r[0], r[3] + 5.0, 175.0, 20.0)
                .font(EE_SCREENS_SEPL_FONT_534)
                .string(string)
                .flags(EE_SCREENS_SEPL_FG)
                .bg(YELLOW_BG)
                .group(8);
            g.checks[k] = m.make(c);
            r = rect(m.h, g.checks[k]);
        }
    }
}

/// `EESEPlayerRow`'s constructor: row `player` at `y`, its controls' ids from `id` (advanced).
fn make_row<H: SeplHost + ?Sized>(m: &mut Maker<'_, H>, id: &mut u32, y: f32, player: u32, global: bool) -> Row {
    let mut row = Row { player: player as usize, ..Default::default() };
    let next = |m: &mut Maker<'_, H>, id: &mut u32, mut c: EeScreensSeplCtl| {
        c.id = *id;
        *id += 1;
        m.make(c.group(4))
    };
    if !global {
        // The shared title ID still reserves a logical row position.
        *id += 1;
        m.index += 1;
    }
    // Model-backed resource caps retain the original five IDs and form positions.
    *id += 5;
    m.index += 5;
    let combo = |x: f32, lines: i32, first: i32| {
        EeScreensSeplCtl::new(EE_SCREENS_SEPL_COMBO, 0, x, y, 175.0, 20.0)
            .flags(EE_SCREENS_SEPL_FG)
            .bg(YELLOW_BG)
            .bg2(YELLOW_BG)
            .extra([lines, first, 0, 0])
    };
    row.end_epoch = next(m, id, combo(620.0, EE_SCREENS_SEPL_LINES_EPOCHS, if global { 14 } else { 0 }));
    row.start_epoch = next(m, id, combo(440.0, EE_SCREENS_SEPL_LINES_EPOCHS, 0));
    let (t, e) = (EE_SCREENS_SEPL_TRIGGER_SELECTION, EE_SCREENS_SEPL_EVENT_START_EPOCH);
    event(m.h, row.start_epoch, t, e, row.end_epoch);
    row.control = next(m, id, combo(325.0, EE_SCREENS_SEPL_LINES_NONE, -1));
    if !global {
        // Name edit.
        *id += 1;
        m.index += 1;
        let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_COLOR, 0, 110.0, y, 0.0, 0.0).extra([player as i32, 0, 0, 0]);
        row.color = next(m, id, c);
        // CPU only and Shared LOS are model-backed.
        *id += 2;
        m.index += 2;
        // the computer player's AI, on the page with the civilization, the name and the CPU-only box
        row.engine = next(m, id, combo(605.0, EE_SCREENS_SEPL_LINES_NONE, -1));
    }
    *id += EE_SCREENS_SEPL_AI_COUNT as u32;
    m.index += EE_SCREENS_SEPL_AI_COUNT as u32;
    let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_SLIDER, 0, 570.0, y, 116.0, 20.0)
        .flags(EE_SCREENS_SEPL_RANGE_FIRST)
        .extra([0, 100, 1, i32::MIN]);
    row.slider = next(m, id, c);
    let x = rect(m.h, row.slider)[2] + 5.0;
    let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_LABEL, 0, x, y, 50.0, 20.0).flags(EE_SCREENS_SEPL_FG).bg(0.5);
    row.slider_label = next(m, id, c);
    event(m.h, row.slider, EE_SCREENS_SEPL_TRIGGER_RANGE, EE_SCREENS_SEPL_EVENT_SLIDER, row.slider_label);
    label_number(m.h, row.slider_label, 0, false);
    row
}

/// A combo box line or a label text: `EE_SCREENS_SEPL_TEXT_*`, the resource string, the number.
fn append<H: SeplHost + ?Sized>(h: &mut H, combo: usize, text: u32, string: u32, number: i32) {
    call(h, EE_SCREENS_SEPL_OP_COMBO_APPEND, [combo, 0, 0], [text as i32, string as i32, number, 0]);
}

fn color<H: SeplHost + ?Sized>(h: &mut H, button: usize) -> i32 {
    call(h, EE_SCREENS_SEPL_OP_COLOR, [button, 0, 0], [0; 4])
}

fn is_computer<H: SeplHost + ?Sized>(h: &mut H, player: u32) -> bool {
    call(h, EE_SCREENS_SEPL_OP_IS_COMPUTER, [0; 3], [player as i32, 0, 0, 0]) != 0
}

fn world_get<H: SeplHost + ?Sized>(h: &mut H, what: i32) -> i32 {
    call(h, EE_SCREENS_SEPL_OP_WORLD_GET, [0; 3], [what, 0, 0, 0])
}

fn world_set<H: SeplHost + ?Sized>(h: &mut H, what: i32, to: i32) {
    call(h, EE_SCREENS_SEPL_OP_WORLD_SET, [0; 3], [what, to, 0, 0]);
}

/// u32::MAX: a combo box with no selection (`UIsNone32`).
pub(crate) const NONE: u32 = u32::MAX;

impl Row {
    /// `Hide`: every control hidden.
    fn hide<H: SeplHost + ?Sized>(&self, h: &mut H, model: &SharedEditorModel) {
        {
            let mut state = model.lock();
            state.player_resources[self.player].shown = false;
            state.player_identities[self.player].title_shown = false;
            state.player_identities[self.player].name_shown = false;
            let flags = &mut state.player_checks[self.player];
            flags.show_cpu = false;
            flags.show_los = false;
            flags.show_ai = false;
        }
        let optional = [self.start_epoch, self.end_epoch, self.color, self.control];
        for c in optional.into_iter().chain([self.engine]) {
            if c != 0 {
                display(h, c, false);
            }
        }
        for c in [self.slider, self.slider_label] {
            display(h, c, false);
        }
    }

    /// `Show`: the controls of a page (epochs, colour, resource caps; civilization, name, shared LOS and computer
    /// players' CPU-only; computer players' AI settings).
    fn show<H: SeplHost + ?Sized>(&self, h: &mut H, page: u32, model: &SharedEditorModel) {
        let player = self.player as u32;
        let exists = player > 0 && player_exists(h, player);
        self.hide(h, model);
        if player > 0 {
            let identity = &mut model.lock().player_identities[self.player];
            identity.title_shown =
                matches!(page, EE_SCREENS_SEPL_PAGE1 | EE_SCREENS_SEPL_PAGE2 | EE_SCREENS_SEPL_AI_SETTINGS);
            identity.name_shown = page == EE_SCREENS_SEPL_PAGE2;
        }
        let maybe = |h: &mut H, c: usize| {
            if c != 0 {
                display(h, c, true);
            }
        };
        match page {
            EE_SCREENS_SEPL_PAGE1 => {
                display(h, self.start_epoch, true);
                display(h, self.end_epoch, true);
                maybe(h, self.color);
                model.lock().player_resources[self.player].shown = true;
            }
            EE_SCREENS_SEPL_PAGE2 => {
                maybe(h, self.color);
                display(h, self.control, true);
                if !exists {
                    return;
                }
                model.lock().player_checks[self.player].show_los = true;
                if !is_computer(h, player) {
                    return;
                }
                model.lock().player_checks[self.player].show_cpu = true;
                maybe(h, self.engine);
            }
            EE_SCREENS_SEPL_AI_SETTINGS => {
                maybe(h, self.color);
                if exists && !is_computer(h, player) {
                    return;
                }
                model.lock().player_checks[self.player].show_ai = true;
                for c in [self.slider, self.slider_label] {
                    display(h, c, true);
                }
            }
            _ => {}
        }
    }

    /// `CopyFrom`: another row's settings into this row's shown controls.
    fn copy_from<H: SeplHost + ?Sized>(&self, h: &mut H, from: &Row, model: &SharedEditorModel) {
        if from.color != 0 && self.color != 0 && is_shown(h, self.color) {
            let c = color(h, from.color);
            call(h, EE_SCREENS_SEPL_OP_SET_COLOR, [self.color, 0, 0], [c, 0, 0, 0]);
        }
        let to_epoch = selection(h, self.start_epoch);
        let from_epoch = selection(h, from.start_epoch);
        if from_epoch != NONE && is_shown(h, self.start_epoch) {
            set_selection(h, self.start_epoch, from_epoch);
        }
        let from_end = selection(h, from.end_epoch);
        if from_end != NONE && is_shown(h, self.end_epoch) {
            set_selection(h, self.end_epoch, from_end.wrapping_sub(to_epoch).wrapping_add(from_epoch));
        }
        let from_control = selection(h, from.control);
        if from_control != NONE && is_shown(h, self.control) {
            set_selection(h, self.control, from_control);
        }
        if from.engine != 0 && self.engine != 0 && is_shown(h, self.engine) {
            let engine = selection(h, from.engine);
            if engine != NONE {
                set_selection(h, self.engine, engine);
            }
        }
        {
            let mut state = model.lock();
            if self.player != 0 && from.player != 0 {
                state.player_identities[self.player].name = state.player_identities[from.player].name.clone();
            }
            if state.player_resources[self.player].shown {
                state.player_resources[self.player].caps = state.player_resources[from.player].caps.clone();
            }
            let rows = &mut state.player_checks;
            let source = rows[from.player];
            let target = &mut rows[self.player];
            if from.player != 0 && target.show_cpu {
                target.cpu_only = source.cpu_only;
            }
            if from.player != 0 && target.show_los {
                target.shared_los = source.shared_los;
            }
            if target.show_ai {
                target.ai = source.ai;
            }
        }
        if is_shown(h, self.slider) {
            let v = slider(h, from.slider);
            set_slider(h, self.slider, v);
        }
    }

    /// `Load`: the civilizations; for a player its caps, colour, flags, epochs, name, civilization and AI.
    fn load<H: SeplHost + ?Sized>(&self, h: &mut H, model: &SharedEditorModel) {
        let player = self.player as u32;
        call(h, EE_SCREENS_SEPL_OP_CIV_FILL, [self.control, 0, 0], [0; 4]);
        if player == 0 {
            return;
        }
        let caps = std::array::from_fn(|i| {
            let cap = player_get(h, player, EE_SCREENS_SEPL_PV_CAP, i as i32 + 2);
            PlayerResource::text(&(cap as u32).to_string())
        });
        model.lock().player_resources[self.player].caps = caps;
        let c = player_get(h, player, EE_SCREENS_SEPL_PV_OPTIONS_COLOR, 0);
        call(h, EE_SCREENS_SEPL_OP_SET_COLOR, [self.color, 0, 0], [c, 0, 0, 0]);
        let cpu = player_get(h, player, EE_SCREENS_SEPL_PV_OPTIONS_CPU, 0) != 0;
        model.lock().player_checks[self.player].cpu_only = cpu;
        let los = player_get(h, player, EE_SCREENS_SEPL_PV_SHARED_LOS, 0) != 0;
        model.lock().player_checks[self.player].shared_los = los;
        let start = player_get(h, player, EE_SCREENS_SEPL_PV_CURRENT_EPOCH, 0);
        set_selection(h, self.start_epoch, start as u32);
        call(h, EE_SCREENS_SEPL_OP_FILL_EPOCHS, [self.end_epoch, 0, 0], [start, 0, 0, 0]);
        let end = player_get(h, player, EE_SCREENS_SEPL_PV_END_EPOCH, 0);
        set_selection(h, self.end_epoch, if start > end { 0 } else { end.wrapping_sub(start) as u32 });
        let name = h.player_name(player);
        model.lock().player_identities[self.player].edit(&name);
        call(h, EE_SCREENS_SEPL_OP_CIV_SELECT, [self.control, 0, 0], [player as i32, 0, 0, 0]);
        if self.engine != 0 {
            let count = crate::cp_engine::ee_cp_engine_choice_count() as u32;
            call(h, EE_SCREENS_SEPL_OP_COMBO_CLEAR, [self.engine, 0, 0], [0; 4]);
            for choice in 0..count {
                append(h, self.engine, EE_SCREENS_SEPL_TEXT_ENGINE, choice, 0);
            }
            let engine = player_get(h, player, EE_SCREENS_SEPL_PV_OPTIONS_ENGINE, 0) as u32;
            set_selection(h, self.engine, if engine < count { engine } else { 0 });
        }
        if !is_computer(h, player) {
            return;
        }
        for k in 0..EE_SCREENS_SEPL_AI_COUNT {
            let on = player_get(h, player, EE_SCREENS_SEPL_PV_AI, k as i32) != 0;
            model.lock().player_checks[self.player].ai[k] = on;
        }
        let (mut i, mut f) = ([player as i32, EE_SCREENS_SEPL_PV_CITIZENS, 0, 0], [0.0f32; 4]);
        h.op(EE_SCREENS_SEPL_OP_PLAYER_GET, [0; 3], &mut i, &mut f);
        // (long)(percentage * 100 + 0.0001): two f32 operations, truncated
        set_slider(h, self.slider, (f[0] * 100.0f32 + 0.0001f32) as i32);
        let v = slider(h, self.slider);
        label_number(h, self.slider_label, v, false);
    }
}

impl GamePage {
    /// Recompute the displayed unit limit per player after the count changes.
    pub fn set_player_count<H: SeplHost + ?Sized>(&self, h: &mut H, count: u32) {
        // (unsigned long)GetCurrentRangeValue() / count (the original divided by zero for none)
        let per = (slider(h, self.unit_limit) as u32).checked_div(count).unwrap_or(0);
        label_number(h, self.per_player_count, per as i32, true);
    }

    /// `Load`: the players' names and pairs' stances (enemies if either side is), the options.
    fn load<H: SeplHost + ?Sized>(&self, h: &mut H, model: &crate::screens::editor_form::SharedEditorModel) {
        let n = num_players(h).min(17);
        let mut pairs = [PairStance::default(); PAIRS];
        let mut names = core::array::from_fn(|_| String::new());
        for i in 1..n {
            let start = pair_index(i);
            if i + 1 < n {
                names[i as usize - 1] = h.diplomacy_name(i);
            }
            for j in i + 1..n {
                let index = start.wrapping_add(j).wrapping_sub(i).wrapping_sub(1) as usize;
                let a = call(h, EE_SCREENS_SEPL_OP_ENEMY, [0; 3], [i as i32, j as i32, 0, 0]);
                let b = call(h, EE_SCREENS_SEPL_OP_ENEMY, [0; 3], [j as i32, i as i32, 0, 0]);
                pairs[index] = PairStance { allies: a == 0 && b == 0, drawn: true };
            }
        }
        {
            let mut model = model.lock();
            model.diplomacy.pairs = pairs;
            model.diplomacy.names = std::sync::Arc::new(names);
        }
        let v = world_get(h, EE_SCREENS_SEPL_WORLD_POPULATION);
        set_slider(h, self.unit_limit, v);
        let v = world_get(h, EE_SCREENS_SEPL_WORLD_WONDERS);
        set_slider(h, self.wonders, v);
        for (k, what) in [
            EE_SCREENS_SEPL_WORLD_VICTORY,
            EE_SCREENS_SEPL_WORLD_TEAMS,
            EE_SCREENS_SEPL_WORLD_CHEATS,
            EE_SCREENS_SEPL_WORLD_IMPROVEMENTS,
            EE_SCREENS_SEPL_WORLD_CARBON,
        ]
        .into_iter()
        .enumerate()
        {
            let on = world_get(h, what) != 0;
            set_checked(h, self.checks[k], on);
        }
    }

    /// `Save`: each existing pair's stance both ways; with a player 0, the options to the world (most also to its
    /// game options).
    fn save<H: SeplHost + ?Sized>(&self, h: &mut H, grid: DiplomacyGrid) {
        for i in 1..=16u32 {
            if !player_exists(h, i) {
                continue;
            }
            let start = pair_index(i);
            for j in i + 1..=16u32 {
                if !player_exists(h, j) {
                    continue;
                }
                let state = i32::from(!grid.pairs[(start + j - i - 1) as usize].allies);
                call(h, EE_SCREENS_SEPL_OP_SET_STANCE, [0; 3], [i as i32, j as i32, state, 0]);
                call(h, EE_SCREENS_SEPL_OP_SET_STANCE, [0; 3], [j as i32, i as i32, state, 0]);
            }
        }
        if !player_exists(h, 0) {
            return;
        }
        let v = slider(h, self.unit_limit);
        world_set(h, EE_SCREENS_SEPL_WORLD_POPULATION, v);
        world_set(h, EE_SCREENS_SEPL_WORLD_OPT_UNIT_LIMIT, v);
        let v = slider(h, self.wonders);
        world_set(h, EE_SCREENS_SEPL_WORLD_WONDERS, v);
        world_set(h, EE_SCREENS_SEPL_WORLD_OPT_WONDERS, v);
        let pairs = [
            (EE_SCREENS_SEPL_WORLD_VICTORY, EE_SCREENS_SEPL_WORLD_OPT_VICTORY),
            (EE_SCREENS_SEPL_WORLD_TEAMS, EE_SCREENS_SEPL_WORLD_OPT_TEAMS),
            (EE_SCREENS_SEPL_WORLD_CHEATS, EE_SCREENS_SEPL_WORLD_OPT_CHEATS),
            (EE_SCREENS_SEPL_WORLD_IMPROVEMENTS, 0),
            (EE_SCREENS_SEPL_WORLD_CARBON, 0),
        ];
        for (k, (world, option)) in pairs.into_iter().enumerate() {
            let on = checked(h, self.checks[k]) as i32;
            world_set(h, world, on);
            if option != 0 {
                world_set(h, option, on);
            }
        }
    }

    /// The destructor's deletes, in its order.
    fn destroy<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let rest = [
            self.unit_limit_label,
            self.unit_limit_count,
            self.per_player_label,
            self.per_player_count,
            self.wonders_label,
            self.wonders_count,
            self.unit_limit,
            self.wonders,
            self.checks[0],
            self.checks[1],
            self.checks[2],
            self.checks[3],
            self.checks[4],
        ];
        for c in rest {
            delete(h, c);
        }
    }
}

impl Players {
    /// `SetPlayerCount`: rows 1..count shown on the page and the rest hidden, the player combo refilled (Human,
    /// Player 2, ...), the diplomacy grid, and the world's player count posted as count + 1.
    pub fn set_player_count<H: SeplHost + ?Sized>(&self, h: &mut H, count: u32) {
        let page = self.model.lock().player_page as u32;
        for i in 1..=count.min(16) {
            self.rows[i as usize].show(h, page, &self.model);
        }
        self.model.lock().player_selector.reset(count);
        h.player_changed();
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(h, &self.model);
        }
        self.game.set_player_count(h, count);
        call(h, EE_SCREENS_SEPL_OP_POST_PLAYER_COUNT, [0; 3], [count.wrapping_add(1) as i32, 0, 0, 0]);
    }

    /// The rows 0..=count shown on a page, the rest hidden.
    fn show_rows<H: SeplHost + ?Sized>(&self, h: &mut H, page: u32, count: u32) {
        let mut i = 0u32;
        loop {
            self.rows[i as usize].show(h, page, &self.model);
            i += 1;
            if i > count || i > 16 {
                break;
            }
        }
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(h, &self.model);
        }
    }

    /// Refresh the first page, the player limit and the current number of active
    /// players, the tech type lists.
    pub fn refresh<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.model.lock().player_headings.page = EE_SCREENS_SEPL_PAGE1;
        let limit = num_players(h).saturating_sub(1).clamp(2, 16);
        let max = call(h, EE_SCREENS_SEPL_OP_MAX_PLAYERS, [0; 3], [0; 4]) as u32;
        let count = max.saturating_sub(1).clamp(2, limit);
        self.model.lock().player_counts = PlayerCounts { limit, selected: (count > 2).then_some((count - 2) as usize) };
        self.show_rows(h, EE_SCREENS_SEPL_PAGE1, 2);
        self.set_player_count(h, count);
        self.build_tech_type_lists(h);
    }

    /// `Load`: refreshed, every player's row and the game options page loaded from the world.
    pub fn load<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.refresh(h);
        let n = num_players(h);
        for i in 0..n.min(17) {
            self.rows[i as usize].load(h, &self.model);
        }
        self.game.load(h, &self.model);
    }

    /// Reenter on the resources page, even when the previous visit ended on another page.
    pub fn enter<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.model.lock().player_page == PlayerPage::Resources {
            group(h, self.tech_list, 5, false);
            group(h, self.tech_list, 4, true);
            group(h, self.tech_list, 8, false);
        } else {
            self.select_page(h, PlayerPage::Resources);
        }
        self.model.lock().player_selector.origin = [5, 74];
    }

    /// `Leave`: the tech tree and options pages' controls disabled, the player combo hidden, the edits stored.
    pub fn leave<H: SeplHost + ?Sized>(&self, h: &mut H) {
        group(h, self.tech_list, 5, false);
        group(h, self.tech_list, 8, false);
        self.model.lock().player_selector.visible = false;
        self.store(h);
    }

    pub(crate) fn choose_count<H: SeplHost + ?Sized>(&self, h: &mut H, count: u32) {
        {
            let mut model = self.model.lock();
            if !(2..=model.player_counts.limit).contains(&count) {
                return;
            }
            model.player_counts.selected = Some((count - 2) as usize);
        }
        self.set_player_count(h, count);
    }

    /// Current player count, excluding Gaia.
    pub fn player_count(&self) -> u32 {
        self.model.lock().player_counts.count()
    }

    /// `MarkPlayerChanged`: changed, and needing a full tech tree reload when `refresh`.
    pub fn mark_changed(&self, player: u32, refresh: bool) {
        if let Some(c) = self.changes.get(player as usize) {
            let (_, r) = c.get();
            c.set((true, r || refresh));
        }
    }

    /// `Store`: the rows' epochs saved, all settings applied, each changed player's epoch media and tech tree
    /// reloaded by the load thread, the mini-map redrawn after a colour change.
    pub fn store<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let count = self.player_count() + 1;
        for i in 1..count.min(17) {
            self.save_row(h, i);
        }
        self.apply_player_settings(h);
        let post = |h: &mut H, message: i32, player: usize, value: i32| {
            call(h, EE_SCREENS_SEPL_OP_LOAD_THREAD, [0; 3], [message, player as i32, value, 0]);
        };
        for i in 0..17 {
            if self.changes[i].get().0 {
                post(h, 406, i, 0);
            }
        }
        for i in 0..17 {
            let (changed, refresh) = self.changes[i].get();
            if changed {
                post(h, 403, i, refresh as i32);
            }
        }
        for i in 0..17 {
            if self.changes[i].get().0 {
                post(h, 407, i, 0);
                self.changes[i].set((false, false));
            }
        }
        if self.dirty.get() {
            call(h, EE_SCREENS_SEPL_OP_MINIMAP_REDRAW, [0; 3], [0; 4]);
            self.dirty.set(false);
        }
    }

    /// `EESEPlayerRow::Save`: row `player`'s epochs to its tech tree, the player marked changed if the start moved.
    fn save_row<H: SeplHost + ?Sized>(&self, h: &mut H, player: u32) {
        let row = &self.rows[player as usize];
        let start = selection(h, row.start_epoch);
        let end = selection(h, row.end_epoch).wrapping_add(start);
        if start != player_get(h, player, EE_SCREENS_SEPL_PV_CURRENT_EPOCH, 0) as u32 {
            self.mark_changed(player, true);
        }
        call(h, EE_SCREENS_SEPL_OP_EPOCH_RANGE, [0; 3], [player as i32, start as i32, end as i32, 0]);
    }

    /// `EESEPlayerRow::ApplySettings`: row `player` to its player.
    fn apply_row<H: SeplHost + ?Sized>(&self, h: &mut H, player: u32) {
        let row = &self.rows[player as usize];
        let caps = self.model.lock().player_resources[row.player]
            .caps
            .each_ref()
            .map(|text| crate::screens::hud_direct::atoi(text.as_bytes()));
        for (i, v) in caps.into_iter().enumerate() {
            player_set(h, player, EE_SCREENS_SEPL_PV_CAP, i as i32 + 2, v);
        }
        if call(h, EE_SCREENS_SEPL_OP_APPLY_COLOR, [row.color, 0, 0], [player as i32, 0, 0, 0]) != 0 {
            self.dirty.set(true);
        }
        let c = color(h, row.color);
        player_set(h, player, EE_SCREENS_SEPL_PV_OPTIONS_COLOR, 0, c);
        let flags = self.model.lock().player_checks[row.player];
        let cpu = i32::from(flags.cpu_only);
        player_set(h, player, EE_SCREENS_SEPL_PV_OPTIONS_CPU, 0, cpu);
        let engine = if row.engine != 0 {
            let choice = selection(h, row.engine);
            let count = crate::cp_engine::ee_cp_engine_choice_count() as u32;
            if choice == NONE || choice >= count {
                0
            } else {
                choice
            }
        } else {
            0
        };
        if row.engine != 0 {
            player_set(h, player, EE_SCREENS_SEPL_PV_OPTIONS_ENGINE, 0, engine as i32);
        }
        let name = self.model.lock().player_identities[row.player].name.clone();
        h.set_player_name(player, &name);
        let los = i32::from(flags.shared_los);
        player_set(h, player, EE_SCREENS_SEPL_PV_SHARED_LOS, 0, los);
        let changed = call(h, EE_SCREENS_SEPL_OP_CIV_APPLY, [row.control, 0, 0], [player as i32, 0, 0, 0]) != 0;
        if is_computer(h, player) {
            for k in 0..EE_SCREENS_SEPL_AI_COUNT {
                let on = i32::from(flags.ai[k]);
                player_set(h, player, EE_SCREENS_SEPL_PV_AI, k as i32, on);
            }
            let v = slider(h, row.slider);
            player_set(h, player, EE_SCREENS_SEPL_PV_CITIZENS, 0, v);
            if row.engine != 0 {
                call(h, EE_SCREENS_SEPL_OP_APPLY_ENGINE, [0; 3], [player as i32, engine as i32, 0, 0]);
            }
        }
        if changed {
            let id = player_get(h, player, EE_SCREENS_SEPL_PV_ID, 0);
            self.mark_changed(id as u32, false);
        }
    }

    /// `CopyFirstPlayerToAll`: the all-players row into every player's row.
    pub fn copy_first_to_all<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let n = num_players(h);
        for i in 1..n.min(17) {
            self.rows[i as usize].copy_from(h, &self.rows[0], &self.model);
        }
    }

    /// `ApplyPlayerSettings`: every existing player's row and the game options page to the world, the mini-map
    /// recoloured.
    pub fn apply_player_settings<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let n = num_players(h);
        for i in 1..n.min(17) {
            if player_exists(h, i) {
                self.apply_row(h, i);
            }
        }
        let grid = self.model.lock().diplomacy.clone();
        self.game.save(h, grid);
        call(h, EE_SCREENS_SEPL_OP_MINIMAP_RECOLOR, [0; 3], [0; 4]);
    }

    /// `BuildTechTypeLists`: the tech tree sorted into the four lists, the tech lists refilled.
    pub fn build_tech_type_lists<H: SeplHost + ?Sized>(&self, h: &mut H) {
        call(h, EE_SCREENS_SEPL_OP_TECH_TYPES, [0; 3], [0; 4]);
        self.fill_tech_lists(h);
    }

    /// `FillTechLists`: both tech lists for the chosen player and the checked unit type (units, buildings, heroes,
    /// else technologies).
    pub fn fill_tech_lists<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let (which, player) = {
            let state = self.model.lock();
            (state.tech_filter as i32, state.player_selector.index() as i32 + 1)
        };
        call(h, EE_SCREENS_SEPL_OP_FILL_TECHS, [self.tech_list, self.other_tech_list, 0], [which, player, 0, 0]);
    }

    /// `RebuildTechLists`.
    pub fn rebuild_tech_lists<H: SeplHost + ?Sized>(&self, h: &mut H) {
        call(h, EE_SCREENS_SEPL_OP_REBUILD_TECHS, [self.tech_list, self.other_tech_list, 0], [0; 4]);
    }

    /// `SelectPage`: the page's control groups enabled, its headers and rows shown; nothing if already there.
    pub fn select_page<H: SeplHost + ?Sized>(&self, h: &mut H, page: PlayerPage) {
        {
            let mut model = self.model.lock();
            if model.player_page == page {
                return;
            }
            model.player_page = page;
        }
        // Group operations use any live control's owning form.
        let form = self.tech_list;
        let page = page as u32;
        match page {
            EE_SCREENS_SEPL_PAGE1 | EE_SCREENS_SEPL_PAGE2 | EE_SCREENS_SEPL_AI_SETTINGS => {
                group(h, form, 4, true);
                group(h, form, 5, false);
                group(h, form, 8, false);
                self.model.lock().player_selector.visible = false;
                self.model.lock().player_headings.page = page;
                let count = self.player_count();
                self.show_rows(h, page, count);
            }
            EE_SCREENS_SEPL_TECH_TREE => {
                group(h, form, 4, false);
                group(h, form, 5, true);
                group(h, form, 8, false);
                self.model.lock().player_selector.visible = true;
            }
            EE_SCREENS_SEPL_OPTIONS => {
                group(h, form, 4, false);
                group(h, form, 5, false);
                group(h, form, 8, true);
                self.model.lock().player_selector.visible = false;
            }
            _ => {}
        }
    }

    /// The destructor: every control deleted in the original's order, the game page's among them.
    pub fn destroy<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.game.destroy(h);
        for c in [self.tech_list, self.other_tech_list] {
            delete(h, c);
        }
        for row in &self.rows {
            for c in [row.start_epoch, row.end_epoch, row.color, row.control, row.engine, row.slider, row.slider_label]
            {
                delete(h, c);
            }
        }
    }

    /// A player row's control by `EE_SCREENS_SEPL_ROW_*` (the editor gate's epoch step); 0 for none.
    pub fn row_control(&self, row: u32, which: u32) -> usize {
        match (self.rows.get(row as usize), which) {
            (Some(r), EE_SCREENS_SEPL_ROW_START_EPOCH) => r.start_epoch,
            (Some(r), EE_SCREENS_SEPL_ROW_END_EPOCH) => r.end_epoch,
            _ => 0,
        }
    }
}

/// A row's start and end epoch combo boxes (`ee_screens_sepl_row_control`).
pub const EE_SCREENS_SEPL_ROW_START_EPOCH: u32 = 1;
pub const EE_SCREENS_SEPL_ROW_END_EPOCH: u32 = 2;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A recording host: controls are handles from 1 with their records; a rectangle is its record's (right and
    /// bottom one less than left + width and top + height, as `GERectangle(point, w, h)`); display modes, checks,
    /// selections and sliders are kept; every other op is logged.
    #[derive(Default)]
    struct Rec {
        made: Vec<EeScreensSeplCtl>,
        mode: HashMap<usize, i32>,
        on: HashMap<usize, bool>,
        sel: HashMap<usize, u32>,
        value: HashMap<usize, i32>,
        log: Vec<(u32, [usize; 3], [i32; 4])>,
        players: u32,
        computer: bool,
        current_epoch: i32,
        names: std::collections::HashMap<u32, Vec<u8>>,
    }

    impl SeplHost for Rec {
        fn player_name(&mut self, player: u32) -> Vec<u8> {
            self.names.get(&player).cloned().unwrap_or_default()
        }

        fn set_player_name(&mut self, player: u32, name: &[u8]) {
            self.names.insert(player, name.to_vec());
        }

        fn diplomacy_name(&mut self, player: u32) -> String {
            format!("Player {player}")
        }

        fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
            match op {
                EE_SCREENS_SEPL_OP_MAKE => {
                    let c = unsafe { *(p[1] as *const EeScreensSeplCtl) };
                    self.made.push(c);
                    unsafe { *(p[0] as *mut usize) = self.made.len() };
                    0
                }
                EE_SCREENS_SEPL_OP_RECT => {
                    let c = self.made[p[0] - 1];
                    let h = if c.flags & EE_SCREENS_SEPL_FONT_HEIGHT != 0 { 16.0 + c.h } else { c.h.max(24.0) };
                    *f = [c.x, c.y, c.x + c.w.max(100.0) - 1.0, c.y + h - 1.0];
                    0
                }
                EE_SCREENS_SEPL_OP_SET_DISPLAY => {
                    self.mode.insert(p[0], i[0]);
                    0
                }
                EE_SCREENS_SEPL_OP_DISPLAY => *self.mode.get(&p[0]).unwrap_or(&1),
                EE_SCREENS_SEPL_OP_SET_CHECKED => {
                    self.on.insert(p[0], i[0] != 0);
                    0
                }
                EE_SCREENS_SEPL_OP_CHECKED => *self.on.get(&p[0]).unwrap_or(&false) as i32,
                EE_SCREENS_SEPL_OP_SET_SELECTION => {
                    self.sel.insert(p[0], i[0] as u32);
                    0
                }
                EE_SCREENS_SEPL_OP_COMBO_SELECTION => *self.sel.get(&p[0]).unwrap_or(&u32::MAX) as i32,
                EE_SCREENS_SEPL_OP_SET_SLIDER => {
                    self.value.insert(p[0], i[0]);
                    0
                }
                EE_SCREENS_SEPL_OP_SLIDER => *self.value.get(&p[0]).unwrap_or(&0),
                EE_SCREENS_SEPL_OP_NUM_PLAYERS => self.players as i32,
                EE_SCREENS_SEPL_OP_PLAYER_EXISTS => ((i[0] as u32) < self.players) as i32,
                // Asymmetric on purpose, player 2 considers player 1 an enemy.
                EE_SCREENS_SEPL_OP_ENEMY => i32::from(i[0] == 2 && i[1] == 1),
                EE_SCREENS_SEPL_OP_IS_COMPUTER => self.computer as i32,
                EE_SCREENS_SEPL_OP_PLAYER_GET if i[1] == EE_SCREENS_SEPL_PV_CURRENT_EPOCH => self.current_epoch,
                EE_SCREENS_SEPL_OP_MAX_PLAYERS => 4,
                _ => {
                    self.log.push((op, p, *i));
                    0
                }
            }
        }
    }

    fn made() -> (Rec, Players, u32) {
        let mut h = Rec { players: 5, ..Default::default() };
        let mut index = 270;
        let p = Players::new(&mut h, 99, &mut index, Default::default());
        (h, p, index)
    }

    #[test]
    fn pair_index_packs_the_upper_triangle() {
        assert_eq!(pair_index(1), 0);
        assert_eq!(pair_index(2), 15);
        assert_eq!(pair_index(3), 29);
        assert_eq!(pair_index(15), 119);
        assert_eq!(pair_index(16), 120);
    }

    #[test]
    fn the_tab_makes_its_controls_in_the_originals_order_and_ids() {
        let (h, p, index) = made();
        // 25 headers, the combo, Set All Players, row 0 (18), rows 1..16 (24 each), 5 tabs; 4 tech labels, 4 type
        // buttons, 2 lists, 4 arrows, the check box; 15 + 30 grid labels, 120 buttons, 2 titles, 6 labels, 2
        // sliders, 5 boxes
        let player_controls = 1 + 1 + 18 + 16 * 24 + 5;
        let count = 25 + player_controls + 4 + 4 + 2 + 4 + 1 + 45 + 120 + 2 + 6 + 2 + 5;
        let checks = 8 + 16 * 10;
        assert_eq!(h.made.len(), count - 212 - checks - 17 * 5 - 16 * 2);
        assert_eq!(index, 270 + count as u32);
        let headings = p.model.lock().player_headings;
        let slots: Vec<_> = (270..index)
            .filter(|&slot| {
                if let Some(id) = headings.player_row_id(slot) {
                    return PlayerCheck::by_id(id).is_none()
                        && PlayerResource::by_id(id).is_none()
                        && PlayerIdentity::title_row(id).is_none()
                        && PlayerIdentity::name_row(id).is_none();
                }
                let offset = (slot - 270) as usize;
                offset == 25 + player_controls + 8
                    || offset == 25 + player_controls + 13
                    || offset >= 25 + player_controls + 15 + 167
            })
            .collect();
        assert_eq!(h.made.iter().map(|c| c.index).collect::<Vec<_>>(), slots);
        // the rows' ids from 400: row 0 takes 18, the others 24 (the title keeps 0x13d but takes an id)
        assert_eq!(PlayerResource::by_id(400).unwrap().row, 0);
        assert_eq!(PlayerResource::by_id(419).unwrap().row, 1);
        assert_eq!(PlayerIdentity::title_row(418), Some(1));
        assert_eq!(PlayerIdentity::name_row(427), Some(1));
        assert_eq!(PlayerResource::by_id(443).unwrap().row, 2);
        assert_eq!(h.made[p.rows[16].slider_label - 1].id, 418 + 16 * 24 - 1);
        // the game page's ids from 1200: 15 columns, 15 rows with names, then the grid
        let grid = p.model.lock().diplomacy.clone();
        let first = grid.first_slot.unwrap();
        assert_eq!(grid.label_at(first - 45), Some(1200));
        assert_eq!(grid.label_at(first - 1), Some(1244));
        assert_eq!(grid.label_at(first), None);
        assert_eq!(grid.control_at(first), Some(1245));
        assert_eq!(grid.control_at(first + 15), Some(1260));
        assert_eq!(grid.control_at(first + 119), Some(1364));
        assert_eq!(grid.control_at(first + 120), None);
        // Build/Repair's header is the one in gU531930
        let headings = p.model.lock().player_headings;
        assert_eq!(headings.by_id(0x17a).unwrap().font_height, 20);
        assert_eq!(headings.at(first + 121).unwrap().id, 0x17b);
        assert_eq!(headings.at(270 + 19).unwrap().font_height, 11);
        assert_eq!(headings.by_id(0x145).unwrap(), headings.at(270 + 25 + player_controls as u32).unwrap());
        assert!(headings.at(270 + 25).is_none());
        for (i, page) in PlayerPage::ALL.into_iter().enumerate() {
            assert_eq!(headings.tab_at(270 + 25 + player_controls as u32 - 5 + i as u32), Some(page));
            assert_eq!(PlayerPage::from_id(page.id()), Some(page));
        }
        assert_eq!(PlayerPage::Options.string(), 20546);
        // the start epochs' events over their end epochs
        let starts = h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_EVENT && e.2[1] == 1).count();
        assert_eq!(starts, 17);
    }

    #[test]
    fn max_players_uses_world_limit_updates_rows_and_posts_the_count_including_gaia() {
        let (mut h, tab, _) = made();
        assert!(tab.model.lock().player_headings.is_max_players(295));
        assert_eq!(tab.model.lock().player_counts.selection(), None);
        tab.refresh(&mut h);
        assert_eq!(tab.model.lock().player_counts.labels("Players"), ["2 Players", "3 Players", "4 Players"]);
        assert_eq!(tab.player_count(), 3);
        h.log.clear();
        tab.choose_count(&mut h, 4);
        tab.choose_count(&mut h, 5);
        assert_eq!(tab.model.lock().player_counts.selection(), Some(2));
        assert_eq!(tab.player_count(), 4);
        let posts: Vec<_> =
            h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_POST_PLAYER_COUNT).map(|e| e.2[0]).collect();
        assert_eq!(posts, [5]);
        tab.choose_count(&mut h, 2);
        assert_eq!(tab.model.lock().player_counts.selection(), Some(0));
    }

    #[test]
    fn switching_owner_updates_tech_lists_and_changing_player_count_resets_to_human() {
        let (mut host, tab, _) = made();
        tab.refresh(&mut host);
        let selector = tab.model.lock().player_selector;
        assert_eq!(
            selector.labels(|id| if id == EE_SCREENS_SEPL_IDS_SE_HUMAN { "Human".into() } else { "Player".into() }),
            ["Human", "Player 2", "Player 3"]
        );
        assert_eq!(selector.selected, None);
        assert!(tab.model.lock().player_selector.select(0));
        assert_eq!(tab.model.lock().player_selector.selected, None);
        assert!(tab.model.lock().player_selector.select(2));
        assert!(!tab.model.lock().player_selector.select(3));
        tab.fill_tech_lists(&mut host);
        assert_eq!(host.log.last().unwrap().2[1], 3);
        tab.choose_count(&mut host, 2);
        assert_eq!(tab.model.lock().player_selector.selected, None);
        tab.fill_tech_lists(&mut host);
        assert_eq!(host.log.last().unwrap().2[1], 1);
    }

    #[test]
    fn transfer_arrows_use_inclusive_ranges_and_skip_empty_lists() {
        let (_, tab, _) = made();
        let headers = tab.model.lock().player_headings;
        let first = headers.tech.unwrap() + 9;
        assert!(headers.is_display_epochs(first + 5));
        assert!(!headers.is_display_epochs(first + 4));
        for (i, arrow) in TechArrow::ALL.into_iter().enumerate() {
            assert_eq!(headers.tech_arrow_at(first + i as u32), Some(arrow));
            assert_eq!(TechArrow::from_id(0x156 + i as u32), Some(arrow));
            assert_eq!(arrow.moves_from_enabled(), i % 2 == 0);
            assert_eq!(arrow.range(0, 0), None);
            if i < 2 {
                assert_eq!(arrow.range(8, 7), Some([7, 7]));
                assert_eq!(arrow.range(8, -1), None);
                assert_eq!(arrow.range(8, 8), None);
            } else {
                assert_eq!(arrow.range(5, -1), Some([0, 4]));
            }
        }
        assert_eq!(headers.tech_arrow_at(first + 4), None);
    }

    #[test]
    fn technology_filters_fill_both_lists_for_the_active_player() {
        let (mut host, tab, _) = made();
        let first = tab.model.lock().player_headings.tech.unwrap() + PlayerHeadings::TECH;
        for (index, filter) in TechFilter::ALL.into_iter().enumerate() {
            assert_eq!(TechFilter::from_id(0x14a + index as u32), Some(filter));
            assert_eq!(tab.model.lock().player_headings.tech_filter_at(first + index as u32), Some(filter));
            tab.model.lock().tech_filter = filter;
            host.log.clear();
            tab.fill_tech_lists(&mut host);
            let call = host.log.last().unwrap();
            assert_eq!(call.0, EE_SCREENS_SEPL_OP_FILL_TECHS);
            assert_eq!(call.1, [tab.tech_list, tab.other_tech_list, 0]);
            assert_eq!(call.2[0], index as i32);
        }
        assert_eq!(TechFilter::from_id(0x14e), None);
    }

    #[test]
    fn select_page_switches_groups_once() {
        let (mut h, p, _) = made();
        h.log.clear();
        p.select_page(&mut h, PlayerPage::Resources);
        assert!(h.log.is_empty(), "already on page 1");
        p.select_page(&mut h, PlayerPage::Tech);
        let groups: Vec<[i32; 4]> = h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_GROUP).map(|e| e.2).collect();
        assert_eq!(groups, vec![[4, 0, 0, 0], [5, 1, 0, 0], [8, 0, 0, 0]]);
        assert!(p.model.lock().player_selector.visible);
        p.select_page(&mut h, PlayerPage::Players);
        let headings = p.model.lock().player_headings;
        assert!(headings.by_id(0x13e).unwrap().shown);
        assert!(!headings.by_id(0x12e).unwrap().shown);
        assert!(headings.by_id(0x143).unwrap().shown);
        p.select_page(&mut h, PlayerPage::Ai);
        let headings = p.model.lock().player_headings;
        assert!(!headings.by_id(0x13e).unwrap().shown);
        assert!(headings.by_id(0x175).unwrap().shown);
        p.enter(&mut h);
        assert_eq!(p.model.lock().player_page, PlayerPage::Resources);
        assert!(p.model.lock().player_headings.by_id(0x12e).unwrap().shown);
        assert!(!p.model.lock().player_selector.visible);
    }

    #[test]
    fn rows_show_their_page_controls_by_player_kind() {
        let (mut h, p, _) = made();
        let r = p.rows[2];
        r.show(&mut h, EE_SCREENS_SEPL_PAGE2, &p.model);
        assert!(p.model.lock().player_checks[2].show_los);
        assert!(!p.model.lock().player_checks[2].show_cpu, "a human player has no CPU-only box");
        r.show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model);
        assert!(!p.model.lock().player_checks[2].show_ai);
        h.computer = true;
        r.show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model);
        assert!(p.model.lock().player_checks[2].show_ai);
        assert_eq!(h.mode[&r.slider_label], EE_SCREENS_SEPL_SHOWN);
        // a row past the players: the AI settings shown (no player to ask)
        h.computer = false;
        p.rows[9].show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model);
        assert!(p.model.lock().player_checks[9].show_ai);
    }

    #[test]
    fn player_names_survive_page_changes_and_set_all_without_replacing_row_titles() {
        let (mut h, tab, _) = made();
        let row = tab.rows[2];
        h.names.insert(2, vec![b'A', 0x81]);
        row.load(&mut h, &tab.model);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE2, &tab.model);
        {
            let state = tab.model.lock();
            let identity = &state.player_identities[2];
            assert!(identity.title_shown && identity.name_shown);
            assert_eq!(&*identity.name, &[b'A', 0x81]);
        }
        tab.model.lock().player_identities[2].edit("é".repeat(51).as_bytes());
        row.show(&mut h, EE_SCREENS_SEPL_PAGE1, &tab.model);
        tab.copy_first_to_all(&mut h);
        tab.apply_row(&mut h, 2);
        assert_eq!(h.names[&2], "é".repeat(50).as_bytes());
        let state = tab.model.lock();
        assert!(state.player_identities[2].title_shown && !state.player_identities[2].name_shown);
        assert_eq!(PlayerIdentity::title(2, |_| "Player".into()), "Player 2");
        assert_eq!(PlayerIdentity::name_row(427 + 16 * 24), None);
    }

    #[test]
    fn all_players_copies_ai_only_to_visible_computer_rows() {
        let (mut host, tab, _) = made();
        let all = PlayerCheck::by_id(409).unwrap();
        let second = PlayerCheck::by_id(418 + 24 + 15).unwrap();
        let mut state = tab.model.lock();
        *all.value(&mut state.player_checks) = true;
        drop(state);
        host.computer = true;
        tab.rows[2].show(&mut host, EE_SCREENS_SEPL_AI_SETTINGS, &tab.model);
        tab.copy_first_to_all(&mut host);
        let state = tab.model.lock();
        assert_eq!(second.state(&state.player_checks), (true, true));
        assert!(!state.player_checks[1].ai[1]);
        assert_eq!(second.origin(), (232, 156));
        assert_eq!(PlayerCheck::by_id(418 + 24 + 13), None);
        assert_eq!(PlayerCheck::by_id(418 + 16 * 24 + 14), None);
    }

    #[test]
    fn set_all_players_copies_visible_resources_to_current_players_only() {
        let (mut host, tab, _) = made();
        let headings = tab.model.lock().player_headings;
        assert!(headings.is_set_all(270 + 26));
        assert!(!headings.is_set_all(270 + 25));
        let all = PlayerResource::by_id(400).unwrap();
        all.edit(&mut tab.model.lock().player_resources, "0034");
        for i in [1, 3, 4, 5] {
            tab.rows[i].show(&mut host, EE_SCREENS_SEPL_PAGE1, &tab.model);
        }
        tab.copy_first_to_all(&mut host);
        let state = tab.model.lock();
        let read = |id| PlayerResource::by_id(id).unwrap().read(&state.player_resources);
        assert_eq!(read(419), (true, "0034"));
        assert_eq!(read(443), (false, "1000"));
        assert_eq!(read(467), (true, "0034"));
        assert_eq!(read(491), (true, "0034"));
        assert_eq!(read(515), (true, "1000"));
        assert_eq!(&*PlayerResource::text("76d5c4a99"), "7654");
        assert_eq!(&*PlayerResource::text("12345678"), "123456");
        assert_eq!(PlayerResource::by_id(405), None);
        assert_eq!(PlayerResource::by_id(418), None);
        assert_eq!(PlayerResource::by_id(419 + 16 * 24), None);
    }

    #[test]
    fn copy_from_fills_only_shown_controls_and_shifts_the_end_epoch() {
        let (mut h, p, _) = made();
        let (src, dst) = (p.rows[0], p.rows[3]);
        h.sel.insert(src.start_epoch, 4);
        h.sel.insert(src.end_epoch, 6);
        h.sel.insert(dst.start_epoch, 1);
        p.model.lock().player_checks[0].ai[1] = true;
        h.value.insert(src.slider, 40);
        p.model.lock().player_resources[0].caps = ["0", "", "27", "045", "900000"].map(Into::into);
        p.model.lock().player_resources[3].shown = true;
        p.model.lock().player_checks[3].show_ai = false;
        h.log.clear();
        dst.copy_from(&mut h, &src, &p.model);
        assert_eq!(h.sel[&dst.start_epoch], 4);
        assert_eq!(h.sel[&dst.end_epoch], 6 - 1 + 4);
        assert!(!p.model.lock().player_checks[3].ai[1], "hidden: not copied");
        assert_eq!(h.value[&dst.slider], 40);
        let state = p.model.lock();
        assert_eq!(state.player_resources[3].caps, state.player_resources[0].caps);
    }

    #[test]
    fn store_posts_the_changed_players_then_clears_them() {
        let (mut h, p, _) = made();
        p.mark_changed(2, false);
        p.mark_changed(5, true);
        p.mark_changed(5, false);
        // no row's start epoch moved: none selected, the players' current epoch "none" too
        h.current_epoch = -1;
        h.log.clear();
        p.store(&mut h);
        let posts: Vec<[i32; 4]> =
            h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_LOAD_THREAD).map(|e| e.2).collect();
        assert_eq!(
            posts,
            vec![[406, 2, 0, 0], [406, 5, 0, 0], [403, 2, 0, 0], [403, 5, 1, 0], [407, 2, 0, 0], [407, 5, 0, 0]]
        );
        assert!(p.changes.iter().all(|c| c.get() == (false, false)));
    }

    #[test]
    fn a_moved_start_epoch_marks_the_player_for_a_reload() {
        let (mut h, p, _) = made();
        h.sel.insert(p.rows[1].start_epoch, 2);
        h.sel.insert(p.rows[1].end_epoch, 3);
        h.sel.insert(p.rows[2].start_epoch, 0);
        h.sel.insert(p.rows[2].end_epoch, 0);
        h.current_epoch = 0;
        h.log.clear();
        p.save_row(&mut h, 1);
        p.save_row(&mut h, 2);
        assert_eq!(p.changes[1].get(), (true, true));
        assert_eq!(p.changes[2].get(), (false, false));
        let range = h.log.iter().find(|e| e.0 == EE_SCREENS_SEPL_OP_EPOCH_RANGE).unwrap().2;
        assert_eq!(range, [1, 2, 5, 0]);
    }

    #[test]
    fn the_grid_shows_the_pairs_of_the_players_and_the_limit_per_player() {
        let (mut h, p, _) = made();
        h.value.insert(p.game.unit_limit, 1000);
        h.log.clear();
        p.game.set_player_count(&mut h, 3);
        p.game.load(&mut h, &p.model);
        let grid = p.model.lock().diplomacy.clone();
        assert_eq!(grid.label(1201, 3), Some(("3".into(), true, [324, 100, 346, 122])));
        assert_eq!(grid.label(1218, 3), Some(("Player 2".into(), true, [7, 150, 131, 172])));
        assert!(!grid.label(1202, 3).unwrap().1);
        assert!(!grid.label(1219, 3).unwrap().1);
        assert_eq!(grid.stance(1245), Some(PairStance { allies: false, drawn: true }));
        assert_eq!(grid.stance(1246), Some(PairStance { allies: true, drawn: true }));
        // (1, 2), (1, 3), (2, 3) shown; (1, 4), (2, 4), (3, 4) hidden
        for (k, shown) in [(0, true), (1, true), (2, false), (15, true), (16, false), (29, false)] {
            let (row, col) = DiplomacyGrid::position(DIPLOMACY_FIRST + k).unwrap();
            let hit = DiplomacyGrid::hit(274 + (col as i32 - 1) * 25, 125 + (row as i32 - 1) * 25, 3);
            assert_eq!(hit.is_some(), shown, "button {k}");
        }
        let per = h.log.iter().find(|e| e.0 == EE_SCREENS_SEPL_OP_LABEL_NUMBER).unwrap().2;
        assert_eq!(per, [333, 1, 0, 0]);
    }

    #[test]
    fn diplomacy_pairs_toggle_save_both_ways_and_skip_gaps() {
        let (mut h, tab, _) = made();
        let mut grid = tab.model.lock().diplomacy.clone();
        assert!(!grid.stance(1245).unwrap().drawn);
        assert_eq!(grid.toggle(1245).unwrap().help(), 8600);
        assert_eq!(grid.toggle(1245).unwrap().help(), 8601);
        assert!(grid.stance(1245).unwrap().drawn);
        assert!(grid.toggle(1365).is_none());
        assert_eq!(DiplomacyGrid::hit(322, 125, 16), None);
        assert_eq!(DiplomacyGrid::hit(299, 148, 16), None);
        assert_eq!(DiplomacyGrid::hit(299, 150, 16), None);
        for id in 1245..=1364 {
            let (row, col) = DiplomacyGrid::position(id).unwrap();
            assert_eq!(DiplomacyGrid::hit(274 + (col as i32 - 1) * 25, 125 + (row as i32 - 1) * 25, 16), Some(id));
        }
        grid.toggle(1260);
        tab.game.save(&mut h, grid);
        let pairs: Vec<_> = h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_SET_STANCE).map(|e| e.2).collect();
        assert_eq!(pairs.len(), 12);
        assert!(pairs.contains(&[2, 3, 0, 0]) && pairs.contains(&[3, 2, 0, 0]));
        assert!(pairs.contains(&[1, 2, 1, 0]) && pairs.contains(&[2, 1, 1, 0]));
    }

    #[test]
    fn destroy_deletes_every_control_once() {
        let (mut h, p, _) = made();
        h.log.clear();
        p.destroy(&mut h);
        let mut deleted: Vec<usize> =
            h.log.iter().filter(|e| e.0 == EE_SCREENS_SEPL_OP_DELETE).map(|e| e.1[0]).collect();
        assert_eq!(deleted[0], p.game.unit_limit_label);
        let n = deleted.len();
        deleted.sort_unstable();
        deleted.dedup();
        assert_eq!(deleted.len(), n);
        assert_eq!(n, h.made.len());
    }
}
