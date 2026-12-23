//! The menus' events. The fixture, the simulation driver and the recorded calls know them by number.

use crate::civilization::civ_builder::CivBuilderEvent;
use crate::civilization::civ_choice::CivChoiceEvent;
use crate::menu::chat::{ChatEvent, ChatLogEvent};
use crate::menu::debug_sound;
use crate::menu::diplomacy::DiplomacyEvent;
use crate::menu::main_game_options::OptionsEvent;
use crate::menu::menus::MenuCommand;
use crate::menu::post_game::PostGameEvent;

/// A screen's events and their numbers.
macro_rules! screen_events {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$doc:meta])* $event:ident = $number:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($(#[$doc])* $event = $number,)*
        }

        impl $name {
            pub(crate) fn from_number(number: u32) -> Option<Self> {
                match number {
                    $($number => Some(Self::$event),)*
                    _ => None,
                }
            }

            pub(crate) fn number(self) -> u32 {
                self as u32
            }
        }
    };
}
pub(crate) use screen_events;

/// An event of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    /// Of the main menu, the single player menu, the game tools and the campaign picker.
    Menu(MenuCommand),
    Options(OptionsEvent),
    Chat(ChatEvent),
    ChatLog(ChatLogEvent),
    Diplomacy(DiplomacyEvent),
    PostGame(PostGameEvent),
    DebugSound(debug_sound::Command),
    CivBuilder(CivBuilderEvent),
    CivChoice(CivChoiceEvent),
    /// Of a screen that still numbers its events, or of the main game form. 0 is none.
    Numbered(u32),
}

impl MenuEvent {
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Menu(command) => command.number(),
            Self::Options(event) => event.number(),
            Self::Chat(event) => event.number(),
            Self::ChatLog(event) => event.number(),
            Self::Diplomacy(event) => event.number(),
            Self::PostGame(event) => event.number(),
            Self::DebugSound(command) => command.number(),
            Self::CivBuilder(event) => event.number(),
            Self::CivChoice(event) => event.number(),
            Self::Numbered(number) => number,
        }
    }
}

impl From<u32> for MenuEvent {
    fn from(number: u32) -> Self {
        let chat = || ChatEvent::from_number(number).map(Self::Chat);
        let chat_log = || ChatLogEvent::from_number(number).map(Self::ChatLog);
        let diplomacy = || DiplomacyEvent::from_number(number).map(Self::Diplomacy);
        let options = OptionsEvent::from_number(number).map(Self::Options);
        let menu = || MenuCommand::from_number(number).map(Self::Menu);
        let post_game = || PostGameEvent::from_number(number).map(Self::PostGame);
        let debug_sound = || debug_sound::Command::from_number(number).map(Self::DebugSound);
        let named = options.or_else(chat).or_else(chat_log).or_else(diplomacy).or_else(post_game).or_else(debug_sound);
        let civ_builder = || CivBuilderEvent::from_number(number).map(Self::CivBuilder);
        let civ_choice = || CivChoiceEvent::from_number(number).map(Self::CivChoice);
        let named = named.or_else(civ_builder).or_else(civ_choice);
        named.or_else(menu).unwrap_or(Self::Numbered(number))
    }
}

macro_rules! from_screen {
    ($($screen:ident($event:ty)),*) => {
        $(impl From<$event> for MenuEvent {
            fn from(event: $event) -> Self {
                Self::$screen(event)
            }
        })*
    };
}
from_screen!(
    Menu(MenuCommand),
    Options(OptionsEvent),
    Chat(ChatEvent),
    ChatLog(ChatLogEvent),
    Diplomacy(DiplomacyEvent),
    PostGame(PostGameEvent),
    DebugSound(debug_sound::Command),
    CivBuilder(CivBuilderEvent),
    CivChoice(CivChoiceEvent)
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::debug_sound::Slider;
    use crate::menu::post_game::Tab;

    #[test]
    fn the_numbers_scripts_send_name_the_screens_events() {
        for number in 0..0x3000 {
            assert_eq!(MenuEvent::from(number).number(), number);
        }
        for (number, event) in [
            (0x0605, MenuCommand::LoadGame.into()),
            (0x0c01, MenuCommand::MainOpened.into()),
            (0x1c01, OptionsEvent::ReturnToGame.into()),
            (0x1c14, OptionsEvent::LoadScenarioPosted.into()),
            (0x1201, ChatEvent::Open.into()),
            (0x120c, ChatEvent::PreviousType.into()),
            (0x1d01, ChatLogEvent::Open.into()),
            (0x1d03, ChatLogEvent::MousePressed.into()),
            (0x1b01, DiplomacyEvent::Open.into()),
            (0x1b08, DiplomacyEvent::Cancel.into()),
            (0x1904, PostGameEvent::Page(Tab::Economy).into()),
            (0x1908, PostGameEvent::Exit.into()),
            (0x1909, MenuEvent::Numbered(0x1909)),
            (0x1911, PostGameEvent::Player { row: 1, shown: true }.into()),
            (0x192f, PostGameEvent::Player { row: 15, shown: false }.into()),
            (0x1932, PostGameEvent::NextGraph.into()),
            (0x1602, debug_sound::Command::Adjust { slider: Slider::AcknowledgeTwo, range: None }.into()),
            (0x160b, debug_sound::Command::Close.into()),
            (0x0701, CivBuilderEvent::ShowChangeName.into()),
            (0x0712, CivBuilderEvent::Delete.into()),
            (0x2301, CivChoiceEvent::Open.into()),
            (0x0003_2307, CivChoiceEvent::Load(3).into()),
            (0, MenuEvent::Numbered(0)),
            (0x1c00, MenuEvent::Numbered(0x1c00)),
            (0x1c15, MenuEvent::Numbered(0x1c15)),
            (0x120d, MenuEvent::Numbered(0x120d)),
        ] {
            assert_eq!(MenuEvent::from(number), event);
        }
    }
}
