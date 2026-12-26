//! Front-end commands passed from Iced to either host.

/// Version before the multiplayer lobby adds a network checksum.
pub const BUILD_VERSION: &str = "2002.8.17.v1.00";

/// The picker preloads the three regular campaigns. The tutorial loads on demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltInCampaign {
    Roman,
    Pacific,
    Asian,
    Tutorial,
}

/// An action or open notification from the front-end screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCommand {
    MainOpened,
    SinglePlayer,
    Multiplayer,
    Quit,
    Settings,
    TestButton,
    GameTools,
    ScenarioEditor,
    CampaignEditor,
    LeaveTools,
    CivilizationBuilder,
    SinglePlayerOpened,
    CampaignPicker,
    LoadScenario,
    LearningButton,
    LoadGame,
    LeaveSinglePlayer,
    RandomMap,
    LeaveCampaign,
    Play(BuiltInCampaign),
    CampaignOpened,
    CustomCampaign,
}

/// The control of the single player menu's name box.
pub(crate) const SP_NAME_BOX: u32 = 8;
