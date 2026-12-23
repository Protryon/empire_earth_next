//! The menus' events. The fixture, the simulation driver and the recorded calls know them by number.

use crate::menu::chat::{ChatEvent, ChatLogEvent};
use crate::menu::diplomacy::DiplomacyEvent;
use crate::menu::main_game_options::OptionsEvent;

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
    Options(OptionsEvent),
    Chat(ChatEvent),
    ChatLog(ChatLogEvent),
    Diplomacy(DiplomacyEvent),
    /// Of a screen that still numbers its events, or of the main game form. 0 is none.
    Numbered(u32),
}

impl MenuEvent {
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Options(event) => event.number(),
            Self::Chat(event) => event.number(),
            Self::ChatLog(event) => event.number(),
            Self::Diplomacy(event) => event.number(),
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
        options.or_else(chat).or_else(chat_log).or_else(diplomacy).unwrap_or(Self::Numbered(number))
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
from_screen!(Options(OptionsEvent), Chat(ChatEvent), ChatLog(ChatLogEvent), Diplomacy(DiplomacyEvent));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_scripts_send_name_the_screens_events() {
        for number in 0..0x3000 {
            assert_eq!(MenuEvent::from(number).number(), number);
        }
        for (number, event) in [
            (0x1c01, OptionsEvent::ReturnToGame.into()),
            (0x1c14, OptionsEvent::LoadScenarioPosted.into()),
            (0x1201, ChatEvent::Open.into()),
            (0x120c, ChatEvent::PreviousType.into()),
            (0x1d01, ChatLogEvent::Open.into()),
            (0x1d03, ChatLogEvent::MousePressed.into()),
            (0x1b01, DiplomacyEvent::Open.into()),
            (0x1b08, DiplomacyEvent::Cancel.into()),
            (0, MenuEvent::Numbered(0)),
            (0x1c00, MenuEvent::Numbered(0x1c00)),
            (0x1c15, MenuEvent::Numbered(0x1c15)),
            (0x120d, MenuEvent::Numbered(0x120d)),
        ] {
            assert_eq!(MenuEvent::from(number), event);
        }
    }
}
