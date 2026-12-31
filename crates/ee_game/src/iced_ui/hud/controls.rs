//! The controls and backgrounds of the game's main form, and the controls' names for probes and mods.

// Form 11 uses the database numbers across the graphics boundary.
macro_rules! numbered {
    ($id:ty) => {
        impl serde::Serialize for $id {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_u32(self.number())
            }
        }
        impl<'de> serde::Deserialize<'de> for $id {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Ok(Self::from_number(serde::Deserialize::deserialize(deserializer)?))
            }
        }
    };
}
numbered!(Control);
numbered!(Background);

use super::{Behavior, BoxBar, BoxControl, FormationKind, IdleUnit, RallyTimer, Resource};

#[cfg(not(target_os = "unknown"))]
use super::super::hud_mods::button_name;

/// A control of the main form. The tables (`dbuicontrols`, `mFormIndex`) and the live tests number them:
/// [`Control::number`]. The variants with a number count from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Control {
    #[default]
    Diplomacy,
    Chat,
    Options,
    CivBuilder,
    /// The amount of a resource.
    Resource(Resource),
    /// The line of help over the button under the pointer.
    Help,
    /// The game's result, or that it is paused.
    Result,
    /// A team's time left until its wonders win.
    WonderCountdown(u32),
    Population,
    Title,
    MiniMap,
    ErrorLog,
    /// The area of the world where units are selected, and the one where they take orders.
    SelectUnits,
    CommandUnits,
    /// A control of the selected unit's status box.
    Box(BoxControl),
    /// One of the nine command buttons.
    Action(u32),
    /// One of the buttons that train and research.
    Research(u32),
    Conversions,
    WondersToWin,
    WondersAvailable,
    ChatLine(u32),
    /// The game time or the frame rate.
    Clock,
    Briefing,
    Idle(IdleUnit),
    Rally(RallyTimer),
    DialogMessage,
    /// A button of a saved group.
    SavedGroup(u32),
    /// The icons of the selected units.
    UnitIcons,
    DialogPortrait,
    HiddenUnits,
    Flare,
    /// A button of the menu of behaviors.
    Behavior(Behavior),
    /// The large button that blinks when the player may choose a civilization.
    CivBuilderAlert,
    /// The large button that blinks while a briefing waits.
    BriefingAlert,
    /// A button of the menu of formations.
    Formation(FormationKind),
    /// The button that leaves a mouse mode.
    CancelMode,
    /// A lagging player's icon, 0 for player 1.
    LagIcon(u32),
    PreviousMessages,
    /// A row of the table that no code uses.
    Unused(u32),
    /// A button that a mod adds.
    Mod(usize),
}

/// The number of the first of the mods' buttons, after the game's own controls.
const FIRST_MOD_BUTTON: u32 = 0x1_0000;

impl Control {
    pub const ACTIONS: u32 = 9;
    pub const RESEARCHES: u32 = 96;
    /// The status box's icons, and their labels.
    pub const ICONS: u32 = 9;
    pub const CHAT_LINES: u32 = crate::hud::types::CHAT_LINES as u32;
    pub const SAVED_GROUPS: u32 = 10;

    pub(crate) const PORTRAIT: Self = Self::Box(BoxControl::Portrait);
    pub(crate) const UNIT_NAME: Self = Self::Box(BoxControl::Name);
    pub(crate) const CIV_NAME: Self = Self::Box(BoxControl::Civilization);
    pub(crate) const HP_BAR: Self = Self::Box(BoxControl::Bar(BoxBar::HitPoints));
    #[cfg(test)]
    pub(crate) const MIDDLE_BAR: Self = Self::Box(BoxControl::Bar(BoxBar::Middle));

    /// The control's `mFormIndex`.
    pub fn number(self) -> u32 {
        match self {
            Self::Diplomacy => 0,
            Self::Chat => 2,
            Self::Options => 3,
            Self::CivBuilder => 5,
            Self::Resource(resource) => 6 + resource.index() as u32,
            Self::Help => 12,
            Self::Result => 13,
            Self::WonderCountdown(row) => 14 + row,
            Self::Population => 24,
            Self::Title => 25,
            Self::MiniMap => 26,
            Self::ErrorLog => 27,
            Self::SelectUnits => 28,
            Self::CommandUnits => 29,
            Self::Box(control) => match control {
                BoxControl::Bar(BoxBar::HitPoints) => 30,
                BoxControl::Bar(BoxBar::Middle) => 31,
                BoxControl::Label(icon) => 32 + icon,
                BoxControl::ArmorTitle => 41,
                BoxControl::Portrait => 42,
                BoxControl::Name => 43,
                BoxControl::Bar(BoxBar::Fourth) => 50,
                BoxControl::Bar(BoxBar::Third) => 51,
                BoxControl::Icon(icon) => 69 + icon,
                BoxControl::Civilization => 100,
            },
            Self::Action(slot) => 78 + slot,
            Self::Conversions => 95,
            Self::WondersToWin => 96,
            Self::WondersAvailable => 97,
            Self::ChatLine(line) => 101 + line,
            Self::Clock => 108,
            Self::Briefing => 109,
            // (a button's position in the database can be negative)
            Self::Research(slot) => slot.wrapping_add(110),
            Self::Idle(IdleUnit::Citizen) => 206,
            Self::Idle(IdleUnit::Military) => 207,
            Self::Rally(RallyTimer::Fighter) => 208,
            Self::Rally(RallyTimer::Bomber) => 209,
            Self::Rally(RallyTimer::Atomic) => 210,
            Self::DialogMessage => 211,
            Self::SavedGroup(group) => 212 + group,
            Self::UnitIcons => 222,
            Self::DialogPortrait => 223,
            Self::HiddenUnits => 225,
            Self::Flare => 227,
            Self::Behavior(Behavior::StandGround) => 228,
            Self::Behavior(Behavior::Aggressive) => 229,
            Self::Behavior(Behavior::Scout) => 232,
            Self::Behavior(Behavior::Guard) => 233,
            Self::CivBuilderAlert => 234,
            Self::BriefingAlert => 235,
            Self::Formation(formation) => 236 + formation as u32,
            Self::CancelMode => 244,
            // Preserve the original row's control numbers. A second row
            // lives past the form's last database control.
            Self::LagIcon(player) if player < 8 => 252 - player,
            Self::LagIcon(player) => 256 + (player - 8),
            Self::PreviousMessages => 253,
            Self::Unused(number) => number,
            Self::Mod(button) => FIRST_MOD_BUTTON + button as u32,
        }
    }

    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Diplomacy,
            2 => Self::Chat,
            3 => Self::Options,
            5 => Self::CivBuilder,
            6..=10 => Self::Resource(Resource::ALL[(number - 6) as usize]),
            12 => Self::Help,
            13 => Self::Result,
            14..=23 => Self::WonderCountdown(number - 14),
            24 => Self::Population,
            25 => Self::Title,
            26 => Self::MiniMap,
            27 => Self::ErrorLog,
            28 => Self::SelectUnits,
            29 => Self::CommandUnits,
            30 => Self::Box(BoxControl::Bar(BoxBar::HitPoints)),
            31 => Self::Box(BoxControl::Bar(BoxBar::Middle)),
            32..=40 => Self::Box(BoxControl::Label(number - 32)),
            41 => Self::Box(BoxControl::ArmorTitle),
            42 => Self::Box(BoxControl::Portrait),
            43 => Self::Box(BoxControl::Name),
            50 => Self::Box(BoxControl::Bar(BoxBar::Fourth)),
            51 => Self::Box(BoxControl::Bar(BoxBar::Third)),
            69..=77 => Self::Box(BoxControl::Icon(number - 69)),
            78..=86 => Self::Action(number - 78),
            95 => Self::Conversions,
            96 => Self::WondersToWin,
            97 => Self::WondersAvailable,
            100 => Self::Box(BoxControl::Civilization),
            101..=107 => Self::ChatLine(number - 101),
            108 => Self::Clock,
            109 => Self::Briefing,
            110..=205 => Self::Research(number - 110),
            206 => Self::Idle(IdleUnit::Citizen),
            207 => Self::Idle(IdleUnit::Military),
            208 => Self::Rally(RallyTimer::Fighter),
            209 => Self::Rally(RallyTimer::Bomber),
            210 => Self::Rally(RallyTimer::Atomic),
            211 => Self::DialogMessage,
            212..=221 => Self::SavedGroup(number - 212),
            222 => Self::UnitIcons,
            223 => Self::DialogPortrait,
            225 => Self::HiddenUnits,
            227 => Self::Flare,
            228 => Self::Behavior(Behavior::StandGround),
            229 => Self::Behavior(Behavior::Aggressive),
            232 => Self::Behavior(Behavior::Scout),
            233 => Self::Behavior(Behavior::Guard),
            234 => Self::CivBuilderAlert,
            235 => Self::BriefingAlert,
            236..=243 => Self::Formation(FormationKind::ALL[(number - 236) as usize]),
            244 => Self::CancelMode,
            245..=252 => Self::LagIcon(252 - number),
            253 => Self::PreviousMessages,
            256..=263 => Self::LagIcon(8 + (number - 256)),
            FIRST_MOD_BUTTON.. => Self::Mod((number - FIRST_MOD_BUTTON) as usize),
            _ => Self::Unused(number),
        }
    }

    pub fn actions() -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        (0..Self::ACTIONS).map(Self::Action)
    }

    pub fn researches() -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        (0..Self::RESEARCHES).map(Self::Research)
    }

    /// A button that holds a command or a technology of the selected unit.
    pub fn is_command(self) -> bool {
        matches!(self, Self::Action(_) | Self::Research(_))
    }

    /// One of the nine attributes' buttons of the selected unit.
    pub(crate) fn is_icon(self) -> bool {
        matches!(self, Self::Box(BoxControl::Icon(_)))
    }

    /// The key of the button for probes (`iclick`, the simulator).
    pub fn probe_key(self) -> &'static str {
        match self {
            Self::Options => "hud_options",
            Self::Diplomacy => "hud_diplomacy",
            Self::CivBuilder => "hud_civ_builder",
            Self::Clock => "hud_clock",
            Self::Briefing => "hud_briefing",
            Self::PreviousMessages => "hud_prev_messages",
            Self::Chat => "hud_chat",
            Self::Idle(IdleUnit::Citizen) => "hud_idle_citizen",
            Self::HiddenUnits => "hud_hidden_units",
            Self::Flare => "hud_flare",
            Self::CancelMode => "hud_cancel_mode",
            Self::MiniMap => "hud_minimap",
            Self::Box(BoxControl::Bar(BoxBar::HitPoints)) => "hud_hp_bar",
            Self::Box(BoxControl::Bar(BoxBar::Middle)) => "hud_middle_status",
            Self::Box(BoxControl::Bar(BoxBar::Fourth)) => "hud_small_status",
            Self::Box(BoxControl::Bar(BoxBar::Third)) => "hud_secondary_bar",
            Self::Action(slot) => COMMAND_KEYS[slot as usize],
            Self::SavedGroup(group) => SAVED_GROUP_KEYS[group as usize],
            #[cfg(not(target_os = "unknown"))]
            Self::Mod(button) => button_name(button),
            _ => "",
        }
    }
}

// In the order of the table.
impl Ord for Control {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.number().cmp(&other.number())
    }
}

impl PartialOrd for Control {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::hash::Hash for Control {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.number().hash(state);
    }
}

/// A background of the main form. The table (`dbuiback`, `mBackgroundID`) numbers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Background {
    #[default]
    UnitInfo,
    MinimapLeft,
    Epoch,
    UnitIconsLeft,
    UnitIconsMiddle,
    UnitIconsRight,
    SavedGroupsEnd,
    SavedGroups,
    TopBar,
    EpochLeftEnd,
    EpochRightEnd,
    UnitInfoTopEdge,
    UnitInfoTopRight,
    UnitInfoBottomRight,
    MinimapBottomLeft,
    MinimapTopLeft,
    MinimapTopEdge,
    ResourceBar,
    Stone,
    Gold,
    Wood,
    Food,
    Iron,
    Population,
    /// The plain stone in the place of a selected unit's panel.
    NoUnitInfo,
    MinimapTop,
    MinimapRight,
    MinimapBottom,
    Behaviors,
    Formations,
    /// A row that a mod added.
    Other(u32),
}

/// The game's backgrounds and their numbers.
const BACKGROUNDS: [(Background, u32); 30] = [
    (Background::UnitInfo, 100),
    (Background::MinimapLeft, 101),
    (Background::Epoch, 102),
    (Background::UnitIconsLeft, 103),
    (Background::UnitIconsMiddle, 104),
    (Background::UnitIconsRight, 105),
    (Background::SavedGroupsEnd, 106),
    (Background::SavedGroups, 107),
    (Background::TopBar, 108),
    (Background::EpochLeftEnd, 109),
    (Background::EpochRightEnd, 110),
    (Background::UnitInfoTopEdge, 111),
    (Background::UnitInfoTopRight, 112),
    (Background::UnitInfoBottomRight, 113),
    (Background::MinimapBottomLeft, 114),
    (Background::MinimapTopLeft, 115),
    (Background::MinimapTopEdge, 116),
    (Background::ResourceBar, 117),
    (Background::Stone, 118),
    (Background::Gold, 119),
    (Background::Wood, 120),
    (Background::Food, 121),
    (Background::Iron, 122),
    (Background::Population, 123),
    (Background::NoUnitInfo, 124),
    (Background::MinimapTop, 143),
    (Background::MinimapRight, 144),
    (Background::MinimapBottom, 145),
    (Background::Behaviors, 151),
    (Background::Formations, 152),
];

impl Background {
    pub fn number(self) -> u32 {
        match self {
            Self::Other(number) => number,
            _ => BACKGROUNDS.iter().find(|(background, _)| *background == self).map_or(0, |(_, number)| *number),
        }
    }

    pub fn from_number(number: u32) -> Self {
        let known = BACKGROUNDS.iter().find(|(_, of)| *of == number);
        known.map_or(Self::Other(number), |(background, _)| *background)
    }
}

/// The probe keys of the command buttons, from the lower left one.
pub const COMMAND_KEYS: [&str; Control::ACTIONS as usize] = [
    "hud_cmd_1",
    "hud_cmd_2",
    "hud_cmd_3",
    "hud_cmd_4",
    "hud_cmd_5",
    "hud_cmd_6",
    "hud_cmd_7",
    "hud_cmd_8",
    "hud_cmd_9",
];

const SAVED_GROUP_KEYS: [&str; Control::SAVED_GROUPS as usize] = [
    "hud_grp_1",
    "hud_grp_2",
    "hud_grp_3",
    "hud_grp_4",
    "hud_grp_5",
    "hud_grp_6",
    "hud_grp_7",
    "hud_grp_8",
    "hud_grp_9",
    "hud_grp_10",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_is_one_control() {
        for number in (0..300).chain(FIRST_MOD_BUTTON..FIRST_MOD_BUTTON + 3) {
            assert_eq!(Control::from_number(number).number(), number);
        }
    }

    #[test]
    fn every_background_has_its_number() {
        for (background, number) in BACKGROUNDS {
            assert_eq!((background.number(), Background::from_number(number)), (number, background));
        }
        assert_eq!((Background::from_number(125), Background::Other(125).number()), (Background::Other(125), 125));
    }
}
