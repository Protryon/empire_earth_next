//! The ids the UI's tables give their forms, and the positions of the few controls the game names in them.
#![allow(non_camel_case_types)]

/// UI database form ids (dbuiforms form id field +0xcc: UIManager::GetFormByID, the controls' form field); names from
/// the form names.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EEFormID {
    /// dbuiforms form id 3 'In Game Scenario & Save Game Screen'
    kFormSaveGame = 3,
    /// dbuiforms form id 11 'Scott Main Game Form'
    kFormMainGame = 11,
    /// dbuiforms form id 12 'Main Menu Screen'
    kFormMainMenu = 12,
    /// dbuiforms form id 19 'Scenario Intro Screen(Briefing Screen)'
    kFormScenarioIntro = 19,
    /// dbuiforms form id 20 'Scenario Load Screen'
    kFormScenarioLoad = 20,
    /// dbuiforms form id 22 'DS Debug Sound Screen'
    kFormDebugSound = 22,
    /// dbuiforms form id 23 'Splash Screen'
    kFormSplash = 23,
    /// dbuiforms form id 25 'Post Game Summary Screen'
    kFormPostGameSummary = 25,
    /// dbuiforms form id 26 'Multi/Single Setup Screen(Lobby)'
    kFormLobby = 26,
    /// dbuiforms form id 28 'In-game Options form'
    kFormGameOptions = 28,
    /// dbuiforms form id 29 'Chat Log Form'
    kFormChatLog = 29,
    /// dbuiforms form id 30 'Multiplayer Menu Form'
    kFormMultiplayer = 30,
    /// dbuiforms form id 31 'Available Rooms (Sierra) Form'
    kFormAvailableRooms = 31,
    /// dbuiforms form id 32 'Available Games (Sierra) Form'
    kFormAvailableGames = 32,
    /// dbuiforms form id 33 'Campaign Scenario Select Form'
    kFormCampaignScenarioSelect = 33,
    /// dbuiforms form id 35 'Predefined Civ Form'
    kFormPredefinedCiv = 35,
    /// dbuiforms form id 37 'Update Sierra Account Form'
    kFormUpdateSierraAccount = 37,
    /// dbuiforms form id 38 'Select Server Form'
    kFormSelectServer = 38,
}

/// The controls of the in-game load screen, by position.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EELoadGameControl {
    kLoadGameLoadButton = 1,
    kLoadGameLoadFileListBox = 4,
}

/// The controls of the single player load screen, by position.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EESinglePlayerLoadGameControl {
    kSPLoadGameFileListBox = 4,
}
