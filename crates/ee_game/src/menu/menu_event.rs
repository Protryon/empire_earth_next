//! The menus' events. The fixture, the simulation driver and the recorded calls know them by number.

use crate::civilization::civ_builder::CivBuilderEvent;
use crate::civilization::civ_choice::CivChoiceEvent;
use crate::editor::scenario_editor::ScenarioEvent;
use crate::hud::main_game::MainGameEvent;
use crate::lobby::lobby_form::LobbyEvent;
use crate::menu::campaign_editor::CampaignEditorEvent;
use crate::menu::chat::{ChatEvent, ChatLogEvent};
use crate::menu::custom_campaign;
use crate::menu::debug_sound;
use crate::menu::diplomacy::DiplomacyEvent;
use crate::menu::main_game_options::OptionsEvent;
use crate::menu::menus::MenuCommand;
use crate::menu::post_game::PostGameEvent;
use crate::menu::save_load::SaveLoadEvent;
use crate::menu::scenario_screens::{CampaignEvent, IntroEvent};
use crate::menu::settings_form::SettingsEvent;

/// A screen's events or controls and their numbers. Some are only read from a number, others only written as one.
macro_rules! screen_events {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$doc:meta])* $event:ident = $number:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($(#[$doc])* $event = $number,)*
        }

        #[allow(dead_code)]
        impl $name {
            pub(crate) fn from_number(number: u32) -> Option<Self> {
                match number {
                    $($number => Some(Self::$event),)*
                    _ => None,
                }
            }

            /// Its number: a control's for its row, an event's for the recorded cases only.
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
    CustomCampaign(custom_campaign::Command),
    CampaignScenarios(CampaignEvent),
    ScenarioIntro(IntroEvent),
    SaveLoad(SaveLoadEvent),
    CampaignEditor(CampaignEditorEvent),
    Settings(SettingsEvent),
    /// Of the scenario editor.
    Editor(ScenarioEvent),
    /// Of the random map setup and its load screens.
    Lobby(LobbyEvent),
    /// Of the main game form.
    Game(MainGameEvent),
    /// A recorded number that no screen has.
    #[cfg(test)]
    Numbered(u32),
}

impl MenuEvent {
    /// Its number, for the recorded cases.
    #[cfg(test)]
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
            Self::CustomCampaign(command) => command.number(),
            Self::CampaignScenarios(event) => event.number(),
            Self::ScenarioIntro(event) => event.number(),
            Self::SaveLoad(event) => event.number(),
            Self::CampaignEditor(event) => event.number(),
            Self::Settings(event) => event.number(),
            Self::Editor(event) => event.number(),
            Self::Lobby(event) => event.number(),
            Self::Game(event) => event.number(),
            Self::Numbered(number) => number,
        }
    }
}

#[cfg(test)]
impl From<u32> for MenuEvent {
    fn from(number: u32) -> Self {
        Self::from_number(number).unwrap_or(Self::Numbered(number))
    }
}

impl MenuEvent {
    /// The event a script names by its number.
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        let chat = || ChatEvent::from_number(number).map(Self::Chat);
        let chat_log = || ChatLogEvent::from_number(number).map(Self::ChatLog);
        let diplomacy = || DiplomacyEvent::from_number(number).map(Self::Diplomacy);
        let options = OptionsEvent::from_number(number).map(Self::Options);
        let menu = || MenuCommand::from_number(number).map(Self::Menu);
        let post_game = || PostGameEvent::from_number(number).map(Self::PostGame);
        let debug_sound = || debug_sound::Command::from_number(number).map(Self::DebugSound);
        let named = options.or_else(chat).or_else(chat_log).or_else(diplomacy).or_else(post_game).or_else(debug_sound);
        let civ_builder = || CivBuilderEvent::from_number(number).map(Self::CivBuilder);
        // (before the others: its posted loads' codes carry a slot in bits 16..23)
        let civ_choice = || CivChoiceEvent::from_number(number).map(Self::CivChoice);
        let named = named.or_else(civ_builder).or_else(civ_choice);
        let custom_campaign = || custom_campaign::Command::from_number(number).map(Self::CustomCampaign);
        let scenarios = || CampaignEvent::from_number(number).map(Self::CampaignScenarios);
        let intro = || IntroEvent::from_number(number).map(Self::ScenarioIntro);
        let named = named.or_else(custom_campaign).or_else(scenarios).or_else(intro);
        let save_load = || SaveLoadEvent::from_number(number).map(Self::SaveLoad);
        let campaign_editor = || CampaignEditorEvent::from_number(number).map(Self::CampaignEditor);
        let settings = || SettingsEvent::from_number(number).map(Self::Settings);
        let editor = || ScenarioEvent::from_number(number).map(Self::Editor);
        let lobby = || LobbyEvent::from_number(number).map(Self::Lobby);
        let game = || MainGameEvent::from_number(number).map(Self::Game);
        named
            .or_else(menu)
            .or_else(save_load)
            .or_else(campaign_editor)
            .or_else(settings)
            .or_else(editor)
            .or_else(lobby)
            .or_else(game)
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
    CivChoice(CivChoiceEvent),
    CustomCampaign(custom_campaign::Command),
    CampaignScenarios(CampaignEvent),
    ScenarioIntro(IntroEvent),
    SaveLoad(SaveLoadEvent),
    CampaignEditor(CampaignEditorEvent),
    Settings(SettingsEvent),
    Editor(ScenarioEvent),
    Lobby(LobbyEvent),
    Game(MainGameEvent)
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::debug_sound::Slider;
    use crate::menu::post_game::Tab;
    use crate::menu::save_load::{FileKind, PickerEvent};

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
            (0x2201, custom_campaign::Command::Open.into()),
            (0x2206, custom_campaign::Command::NoneFound.into()),
            (0x2101, CampaignEvent::Open.into()),
            (0x2108, CampaignEvent::MessageClosed.into()),
            (0x1301, IntroEvent::Open.into()),
            (0x130b, IntroEvent::Mouse.into()),
            (0x0402, SaveLoadEvent::Load(FileKind::Scenario).into()),
            (0x0d03, SaveLoadEvent::SavedGames(PickerEvent::Load).into()),
            (0x0001_0001, SaveLoadEvent::CancelLoad.into()),
            (0x1801, CampaignEditorEvent::Open.into()),
            (0x1818, CampaignEditorEvent::DeleteYes.into()),
            (0x0501, SettingsEvent::OpenInMenu.into()),
            (0x0513, SettingsEvent::RestoreYes.into()),
            (0x2402, ScenarioEvent::SelectEntry.into()),
            (0x1a01, LobbyEvent::CancelLoad.into()),
            (0x1a25, LobbyEvent::ActivateSingle.into()),
            (0x1a26, MenuEvent::Numbered(0x1a26)),
            (0x242d, ScenarioEvent::ExitWithoutSaving.into()),
            (0x2401, MenuEvent::Numbered(0x2401)),
            (0, MenuEvent::Numbered(0)),
            (0x1c00, MenuEvent::Numbered(0x1c00)),
            (0x1c15, MenuEvent::Numbered(0x1c15)),
            (0x120d, MenuEvent::Numbered(0x120d)),
        ] {
            assert_eq!(MenuEvent::from(number), event);
        }
    }
}
