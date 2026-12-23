//! Front-end menu commands shared by iced, the driver and recorded replays.
//!
//! Never hold the campaign cache lock over a
//! host call because opening a screen may synchronously open another.

use std::cell::RefCell;

use crate::menu::menu_event::MenuEvent;
use crate::menu::single_player::{self, EeScreensSinglePlayerSlot};

/// The picker preloads the three regular campaigns. The tutorial loads on demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltInCampaign {
    Roman,
    Pacific,
    Asian,
    Tutorial,
}

impl BuiltInCampaign {
    fn index(self) -> usize {
        match self {
            Self::Roman => 0,
            Self::Pacific => 1,
            Self::Asian => 2,
            Self::Tutorial => 3,
        }
    }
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

/// The numbers the commands have for the simulation driver, the fixture and the recorded calls.
const NUMBERS: [(u32, MenuCommand); 25] = [
    (0x0601, MenuCommand::SinglePlayerOpened),
    (0x0602, MenuCommand::CampaignPicker),
    (0x0603, MenuCommand::LoadScenario),
    (0x0604, MenuCommand::LearningButton),
    (0x0605, MenuCommand::LoadGame),
    (0x0606, MenuCommand::LeaveSinglePlayer),
    (0x0607, MenuCommand::RandomMap),
    (0x0801, MenuCommand::LeaveCampaign),
    (0x0802, MenuCommand::Play(BuiltInCampaign::Roman)),
    (0x0803, MenuCommand::Play(BuiltInCampaign::Pacific)),
    (0x0804, MenuCommand::Play(BuiltInCampaign::Asian)),
    (0x0806, MenuCommand::CampaignOpened),
    (0x0807, MenuCommand::CustomCampaign),
    (0x0808, MenuCommand::Play(BuiltInCampaign::Tutorial)),
    (0x0901, MenuCommand::GameTools),
    (0x0902, MenuCommand::ScenarioEditor),
    (0x0903, MenuCommand::CampaignEditor),
    (0x0904, MenuCommand::LeaveTools),
    (0x0905, MenuCommand::CivilizationBuilder),
    (0x0c01, MenuCommand::MainOpened),
    (0x0c02, MenuCommand::SinglePlayer),
    (0x0c03, MenuCommand::Multiplayer),
    (0x0c04, MenuCommand::Quit),
    (0x0c05, MenuCommand::Settings),
    (0x0c06, MenuCommand::TestButton),
];

impl MenuCommand {
    pub(crate) fn number(self) -> u32 {
        NUMBERS.iter().find(|&&(_, command)| command == self).expect("every command has a number").0
    }

    pub(crate) fn from_number(number: u32) -> Option<Self> {
        NUMBERS.iter().find(|&&(n, _)| n == number).map(|&(_, command)| command)
    }

    /// The command of a row of `dbuicontrolevents`, as the original's factories `EECreateMainScreenEvent`,
    /// `EECreateSinglePlayerEvent` and `EECreatePlayCampaignEvent` chose it.
    #[cfg(test)]
    pub(crate) fn of_control(id: u32) -> Option<Self> {
        Some(match id {
            28 => Self::SinglePlayer,
            29 => Self::ScenarioEditor,
            30 => Self::Multiplayer,
            31 => Self::Quit,
            32 => Self::Settings,
            33 => Self::TestButton,
            35 => Self::CampaignPicker,
            36 => Self::LoadScenario,
            37 => Self::LearningButton,
            38 => Self::LoadGame,
            39 => Self::LeaveSinglePlayer,
            40 => Self::RandomMap,
            85 => Self::LeaveCampaign,
            86 => Self::Play(BuiltInCampaign::Roman),
            87 => Self::Play(BuiltInCampaign::Pacific),
            88 => Self::Play(BuiltInCampaign::Asian),
            90 => Self::LoadGame,
            92 => Self::CustomCampaign,
            93 => Self::Play(BuiltInCampaign::Tutorial),
            186 => Self::GameTools,
            187 => Self::ScenarioEditor,
            188 => Self::LeaveTools,
            189 => Self::CampaignEditor,
            240 => Self::CivilizationBuilder,
            _ => return None,
        })
    }
}

/// Changes requested by a menu command. The game and replay host both
/// handle these exhaustively, including the historical lobby cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEffect {
    Quit,
    OpenLobby,
    LeaveEditor,
    Multiplayer(bool),
    DeleteEditor,
    DisconnectLegacyLobby,
    CreateEditor,
    StartEditor,
    NewCivilization,
    ForgetMainForm,
    BeginOptions,
    ReleaseOptions,
    ShowSinglePlayer,
    UnlockScenarios(bool),
}

pub enum MenuText {
    Version,
    Player,
    Campaign(BuiltInCampaign),
}

/// The recording's numbers.
#[cfg(test)]
impl MenuText {
    pub(crate) fn view_request(self) -> (u32, u32) {
        match self {
            Self::Version => (EE_SCREENS_TEXT_VERSION, 0),
            Self::Player => (EE_SCREENS_TEXT_PLAYER, 0),
            Self::Campaign(campaign) => (EE_SCREENS_TEXT_CAMPAIGN, campaign.index() as u32),
        }
    }
}

#[derive(Debug)]
pub enum CampaignField {
    Name,
    Description,
    FirstScenario,
}

// Original navigation operations used by the recording tests.

#[cfg(test)]
pub const EE_SCREENS_GAME_EXTERNAL_LOBBY: u32 = 2; // EEStartExternalLobby()
#[cfg(test)]
pub const EE_SCREENS_GAME_SINGLE: u32 = 4; // gGameState.mGameOptions.mIsMultiplayer = false
#[cfg(test)]
pub const EE_SCREENS_GAME_MULTI: u32 = 5; // ... = true
#[cfg(test)]
pub const EE_SCREENS_GAME_DELETE_EDITOR: u32 = 6; // the manager's DeleteScenarioEditor()
#[cfg(test)]
pub const EE_SCREENS_GAME_DELETE_WON: u32 = 7; // delete gWonNet (when there is one), gWonNet = NULL
#[cfg(test)]
pub const EE_SCREENS_GAME_CREATE_EDITOR: u32 = 8; // the manager's CreateScenarioEditor()
#[cfg(test)]
pub const EE_SCREENS_GAME_START_EDITOR: u32 = 9; // the manager's StartScenarioEditor()
#[cfg(test)]
pub const EE_SCREENS_GAME_CIV_BUILDER: u32 = 10; // a fresh custom civilization into OpenCivilizationBuilder
#[cfg(test)]
pub const EE_SCREENS_GAME_FORGET_MAIN_FORM: u32 = 11; // gSavedMainGameForm = NULL
#[cfg(test)]
pub const EE_SCREENS_GAME_LOBBY_BEGIN: u32 = 12; // the lobby options' write lock, gGameOptions = the last game's
#[cfg(test)]
pub const EE_SCREENS_GAME_LOBBY_END: u32 = 13; // the write unlock
#[cfg(test)]
pub const EE_SCREENS_GAME_SHOW_SINGLE_PLAYER: u32 = 14; // EEShowSinglePlayerScreen()
#[cfg(test)]
pub const EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN: u32 = 15; // (open) the campaign form manager's mAllScenariosOpen

/// The game's texts (MenuHost::text).
#[cfg(test)]
pub const EE_SCREENS_TEXT_VERSION: u32 = 1; // gGameVersion
#[cfg(test)]
pub const EE_SCREENS_TEXT_PLAYER: u32 = 2; // gPlayerName (put: sets it)
#[cfg(test)]
pub const EE_SCREENS_TEXT_CAMPAIGN: u32 = 8; // (0..3) gCampaignAOCRoman, ..Pacific, ..Asian, gCampaignEELearning

// ---- the host's C calls (menus_ffi.rs; EEScreens.cpp): ee_screenscpp_call's toolkit ops (the game's are above),
// ee_screenscpp_text's and ee_screenscpp_put_text's texts

#[cfg(test)]
pub const EE_SCREENS_OP_PUSH: u32 = 0x101; // (form)
#[cfg(test)]
pub const EE_SCREENS_OP_POP: u32 = 0x102;
#[cfg(test)]
pub const EE_SCREENS_OP_SWITCH: u32 = 0x103; // (form)
#[cfg(test)]
pub const EE_SCREENS_OP_OPEN_EVENT: u32 = 0x104; // (form, event)
#[cfg(test)]
pub const EE_SCREENS_OP_SHOW: u32 = 0x105; // (control, mode)
#[cfg(test)]
pub const EE_SCREENS_OP_CLOSE_EVENT: u32 = 0x107; // (form, event)
#[cfg(test)]
pub const EE_SCREENS_OP_TRIGGER: u32 = 0x108; // (form, control, trigger, event): SetTriggerEvent
#[cfg(test)]
pub const EE_SCREENS_OP_OPEN_FORM: u32 = 0x109; // (form): gUserInterface->OpenForm
#[cfg(test)]
pub const EE_SCREENS_OP_ENTITY_INDEX: u32 = 0x10a; // -> the event's entity's control index
#[cfg(test)]
pub const EE_SCREENS_TEXT_STRING: u32 = 4; // (id) a resource string
#[cfg(test)]
pub const EE_SCREENS_TEXT_LABEL: u32 = 5; // put (control): a text label's text
#[cfg(test)]
pub const EE_SCREENS_TEXT_MESSAGE: u32 = 6; // put (the last flag): the message box

// the forms, controls, keys and strings the menus name (ee/EEUIManager.h, rust/base/lle_enums.h, ee/EEStringIDs.h)
const FORM_GAME_SETTINGS: u32 = 5;
const FORM_SINGLE_PLAYER: u32 = 6;
const FORM_PLAY_CAMPAIGN: u32 = 8;
const FORM_GAME_TOOLS: u32 = 9;
const FORM_SINGLE_PLAYER_LOAD: u32 = 13;
const FORM_SCENARIO_LOAD: u32 = 20;
const FORM_CAMPAIGN_EDITOR: u32 = 24;
const FORM_LOBBY: u32 = 26;
const FORM_CAMPAIGN_SELECT: u32 = 33;
const FORM_CUSTOM_CAMPAIGN: u32 = 34;
const IDS_NO_DESCRIPTION_PROVIDED: u32 = 7124;
const IDS_PLEASE_WAIT: u32 = 31842;
const SP_NAME_BOX: u32 = 8;
const IDS_PLAYER_NAME_IS_INVALID: u32 = 10004;
const IDS_SE_HUMAN: u32 = 20552;
const IDS_COMPUTER: u32 = 30241;

/// The toolkit's and the game's calls the menus make. Texts are the game's UTF-8 bytes.
pub trait MenuHost {
    /// The form's manager pushes form `form`.
    fn push(&mut self, form: u32, sim_world: &mut ee_sim::World);
    fn pop(&mut self, sim_world: &mut ee_sim::World);
    /// `gUserInterface->SwitchToForm(form)`.
    fn switch_to(&mut self, form: u32, sim_world: &mut ee_sim::World);
    /// Form `form`'s open event becomes `event`.
    fn set_open_event(&mut self, form: u32, event: MenuEvent, sim_world: &mut ee_sim::World);
    /// An edit box's first line, and setting its text.
    fn edit_text(&mut self, control: u32) -> Vec<u8>;
    fn set_edit_text(&mut self, control: u32, text: &[u8]);
    /// Form `form`'s close event becomes `event`.
    fn set_close_event(&mut self, form: u32, event: MenuEvent, sim_world: &mut ee_sim::World);
    /// `gUserInterface->OpenForm(form)`.
    fn open_form(&mut self, form: u32, sim_world: &mut ee_sim::World);
    /// A resource string (whatever `GetString` left when it fails), and one that may be missing.
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8>;
    fn string_checked(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Option<Vec<u8>>;
    /// The message box (`DisplayMessage(text, true, NULL, 0, last)`).
    fn message(&mut self, text: &[u8], last: bool, sim_world: &mut ee_sim::World);
    /// Read the named field from the game view.
    fn text(&mut self, field: MenuText, sim_world: &mut ee_sim::World) -> Vec<u8>;
    /// Update one field of the selected campaign.
    fn set_campaign(&mut self, field: CampaignField, text: &[u8], sim_world: &mut ee_sim::World);
    /// The campaign `name`'s file: its description and first scenario when it loads.
    fn campaign_info(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> Option<(Vec<u8>, Vec<u8>)>;
    fn set_player_name(&mut self, name: &[u8], sim_world: &mut ee_sim::World);
    fn apply(&mut self, effect: MenuEffect, sim_world: &mut ee_sim::World);
    /// The random map's lobby options (inside `LOBBY_BEGIN`): not multiplayer, the slots from the table with the
    /// human's and the computer's names; then the write unlock.
    fn lobby_fill(
        &mut self,
        slots: &[EeScreensSinglePlayerSlot; 16],
        human: &[u8],
        computer: &[u8],
        sim_world: &ee_sim::World,
    );
    /// A new local server (the old communications deleted), its threads, and the human's connection request.
    fn start_local_server(&mut self, human: &[u8], sim_world: &mut ee_sim::World);
}

/// The menus' state: the campaigns' descriptions and first scenarios (Roman, Pacific, Asian, learning), as the play
/// campaign screen loaded them (the original's file statics; its unused demo campaign's are gone).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menus {
    pub descriptions: [Vec<u8>; 4],
    pub first_scenarios: [Vec<u8>; 4],
}

/// Each character's first byte, as `EEIsValidName` reads a `UWideString` (`operator[]` over `PlatMbsNInc`).
fn first_bytes(text: &[u8]) -> Vec<u8> {
    ee_base::plat_core::utf8::chars(text).map(|(at, _, _)| text[at]).collect()
}

/// The single player screen's typed name into the player name, unless the box is empty (`SPESavePlayerName`).
fn save_player_name<H: MenuHost>(host: &mut H, sim_world: &mut ee_sim::World) {
    let name = host.edit_text(SP_NAME_BOX);
    if !name.is_empty() {
        host.set_player_name(&name, sim_world);
    }
}

/// Opening a form from the menus outside the scenario editor, single or multiplayer.
fn leave_editor<H: MenuHost>(host: &mut H, multi: bool, sim_world: &mut ee_sim::World) {
    host.apply(MenuEffect::LeaveEditor, sim_world);
    host.apply(MenuEffect::Multiplayer(multi), sim_world);
}

/// The random map: you against one computer in the lobby on a new local server; an empty name is the default
/// human's, an invalid one shows a message and changes nothing but the lobby's options (the last game's) and the
/// player name.
fn random_map<H: MenuHost>(host: &mut H, sim_world: &mut ee_sim::World) {
    let guard = crate::ui_host::game_calls::LobbyOptionsGuard::acquire(
        host,
        |h, sim_world| h.apply(MenuEffect::BeginOptions, sim_world),
        |h, sim_world| h.apply(MenuEffect::ReleaseOptions, sim_world),
        sim_world,
    );
    let typed = guard.host.edit_text(SP_NAME_BOX);
    let name = if typed.is_empty() {
        guard.host.string(IDS_SE_HUMAN, guard.world)
    } else {
        guard.host.set_player_name(&typed, guard.world);
        typed
    };
    if single_player::valid_name(&first_bytes(&name)) {
        let computer = guard.host.string(IDS_COMPUTER, guard.world);
        guard.host.lobby_fill(&single_player::random_map_slots(), &name, &computer, guard.world);
        guard.hand_off(); // lobby_fill released the lock before returning
        host.set_open_event(FORM_LOBBY, crate::lobby::lobby_form::EE_SCREENS_LE_ACTIVATE_SINGLE.into(), sim_world);
        host.start_local_server(&name, sim_world);
    } else {
        let text = guard.host.string(IDS_PLAYER_NAME_IS_INVALID, guard.world);
        guard.host.message(&text, true, guard.world);
    }
}

/// The description the play campaign screen shows while the pointer is over campaign `campaign`'s button (0..3, as
/// its open loaded it; none for another), as the mouse over put it into the form's label.
pub fn campaign_description(state: &Menus, campaign: usize) -> Vec<u8> {
    if campaign < 3 {
        state.descriptions[campaign].clone()
    } else {
        Vec::new()
    }
}

/// A campaign's description and first scenario from its file (`LoadCampaignInfo`); a campaign that does not load
/// gets the no-description text and keeps its first scenario.
fn load_campaign_info<H: MenuHost>(
    host: &mut H,
    state: &RefCell<Menus>,
    campaign: BuiltInCampaign,
    sim_world: &mut ee_sim::World,
) {
    let name = host.text(MenuText::Campaign(campaign), sim_world);
    let index = campaign.index();
    match host.campaign_info(&name, sim_world) {
        Some((description, first)) => {
            let mut s = state.borrow_mut();
            s.descriptions[index] = description;
            s.first_scenarios[index] = first;
        }
        None => {
            let text = host.string(IDS_NO_DESCRIPTION_PROVIDED, sim_world);
            state.borrow_mut().descriptions[index] = text;
        }
    }
}

/// Opens a campaign's scenario choice form with its name, description and first scenario (every scenario open for
/// the learning campaign), with Please wait while it opens (`StartCampaign`).
fn start_campaign<H: MenuHost>(
    host: &mut H,
    state: &RefCell<Menus>,
    campaign: BuiltInCampaign,
    sim_world: &mut ee_sim::World,
) {
    let name = host.text(MenuText::Campaign(campaign), sim_world);
    let index = campaign.index();
    let (description, first) = {
        let s = state.borrow();
        (s.descriptions[index].clone(), s.first_scenarios[index].clone())
    };
    host.set_campaign(CampaignField::Name, &name, sim_world);
    host.set_campaign(CampaignField::Description, &description, sim_world);
    host.apply(MenuEffect::UnlockScenarios(campaign == BuiltInCampaign::Tutorial), sim_world);
    host.set_campaign(CampaignField::FirstScenario, &first, sim_world);
    host.set_open_event(FORM_CAMPAIGN_SELECT, crate::menu::scenario_screens::EE_SCREENS_CS_OPEN.into(), sim_world);
    host.set_close_event(FORM_CAMPAIGN_SELECT, crate::menu::scenario_screens::EE_SCREENS_CS_CLOSE.into(), sim_world);
    match host.string_checked(IDS_PLEASE_WAIT, sim_world) {
        Some(text) => {
            host.message(&text, false, sim_world);
            host.open_form(FORM_CAMPAIGN_SELECT, sim_world);
        }
        None => host.switch_to(FORM_CAMPAIGN_SELECT, sim_world),
    }
}

pub fn execute<H: MenuHost>(host: &mut H, state: &RefCell<Menus>, command: MenuCommand, sim_world: &mut ee_sim::World) {
    match command {
        MenuCommand::MainOpened => {
            // (the copyright label shown, the build label's version and the media dump's two hot keys are the main
            // menu's screen model's: iced_ui::main_menu)
            host.apply(MenuEffect::DeleteEditor, sim_world);
            host.apply(MenuEffect::DisconnectLegacyLobby, sim_world);
        }
        MenuCommand::Settings => {
            host.set_open_event(
                FORM_GAME_SETTINGS,
                crate::menu::settings_form::EE_SCREENS_GS_OUT_OF_GAME_OPEN.into(),
                sim_world,
            );
            host.push(FORM_GAME_SETTINGS, sim_world);
        }
        MenuCommand::Quit => host.apply(MenuEffect::Quit, sim_world),
        MenuCommand::SinglePlayer => {
            leave_editor(host, false, sim_world);
            host.set_open_event(FORM_SINGLE_PLAYER, MenuCommand::SinglePlayerOpened.into(), sim_world);
            host.push(FORM_SINGLE_PLAYER, sim_world);
        }
        MenuCommand::Multiplayer => {
            // the original's multiplayer form branch could never run (EEIsMultiplayerGame(false) is always true)
            leave_editor(host, true, sim_world);
            host.apply(MenuEffect::OpenLobby, sim_world);
        }
        MenuCommand::TestButton | MenuCommand::LearningButton => {}
        MenuCommand::GameTools => {
            leave_editor(host, false, sim_world);
            host.push(FORM_GAME_TOOLS, sim_world);
        }
        MenuCommand::CampaignEditor => {
            leave_editor(host, false, sim_world);
            host.push(FORM_CAMPAIGN_EDITOR, sim_world);
        }
        MenuCommand::LeaveTools => host.pop(sim_world),
        MenuCommand::ScenarioEditor => {
            host.apply(MenuEffect::CreateEditor, sim_world);
            host.apply(MenuEffect::StartEditor, sim_world);
        }
        MenuCommand::CivilizationBuilder => host.apply(MenuEffect::NewCivilization, sim_world),
        MenuCommand::SinglePlayerOpened => {
            let name = host.text(MenuText::Player, sim_world);
            host.set_edit_text(SP_NAME_BOX, &name);
        }
        MenuCommand::CampaignPicker => {
            save_player_name(host, sim_world);
            host.set_open_event(FORM_PLAY_CAMPAIGN, MenuCommand::CampaignOpened.into(), sim_world);
            host.switch_to(FORM_PLAY_CAMPAIGN, sim_world);
        }
        MenuCommand::LoadScenario => {
            host.apply(MenuEffect::ForgetMainForm, sim_world);
            save_player_name(host, sim_world);
            host.push(FORM_SCENARIO_LOAD, sim_world);
        }
        MenuCommand::LoadGame => host.push(FORM_SINGLE_PLAYER_LOAD, sim_world),
        MenuCommand::LeaveSinglePlayer => {
            save_player_name(host, sim_world);
            host.pop(sim_world);
        }
        MenuCommand::RandomMap => random_map(host, sim_world),
        MenuCommand::LeaveCampaign => {
            host.pop(sim_world);
            host.apply(MenuEffect::ShowSinglePlayer, sim_world);
        }
        MenuCommand::Play(campaign) => {
            if campaign == BuiltInCampaign::Tutorial {
                load_campaign_info(host, state, campaign, sim_world);
            }
            start_campaign(host, state, campaign, sim_world)
        }
        MenuCommand::CampaignOpened => {
            // (the campaign buttons' mouse-over descriptions are the screen's: campaign_description)
            for campaign in [BuiltInCampaign::Roman, BuiltInCampaign::Pacific, BuiltInCampaign::Asian] {
                load_campaign_info(host, state, campaign, sim_world);
            }
        }
        MenuCommand::CustomCampaign => {
            host.set_open_event(
                FORM_CUSTOM_CAMPAIGN,
                crate::menu::custom_campaign::EE_SCREENS_CC_OPEN.into(),
                sim_world,
            );
            host.set_close_event(
                FORM_CUSTOM_CAMPAIGN,
                crate::menu::custom_campaign::EE_SCREENS_CC_CLOSE.into(),
                sim_world,
            );
            host.switch_to(FORM_CUSTOM_CAMPAIGN, sim_world);
        }
    }
}

/// A recording host (the menus' tests, and the iced screens' that read through the host).
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    /// A host that records its calls.
    #[derive(Default)]
    pub(crate) struct Rec {
        pub(crate) calls: Vec<String>,
        pub(crate) box_text: Vec<u8>,
        pub(crate) missing: bool,
    }
    impl MenuHost for Rec {
        fn push(&mut self, form: u32, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("push {form}"));
        }
        fn pop(&mut self, _sim_world: &mut ee_sim::World) {
            self.calls.push("pop".into());
        }
        fn switch_to(&mut self, form: u32, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("switch {form}"));
        }
        fn set_open_event(&mut self, form: u32, event: MenuEvent, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("open {form} {:#x}", event.number()));
        }
        fn edit_text(&mut self, _: u32) -> Vec<u8> {
            self.box_text.clone()
        }
        fn set_edit_text(&mut self, control: u32, text: &[u8]) {
            self.calls.push(format!("edit {control} {}", String::from_utf8_lossy(text)));
        }
        fn set_close_event(&mut self, form: u32, event: MenuEvent, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("close {form} {:#x}", event.number()));
        }
        fn open_form(&mut self, form: u32, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("openform {form}"));
        }
        fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
            format!("S{id}").into_bytes()
        }
        fn string_checked(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
            (!self.missing).then(|| self.string(id, sim_world))
        }
        fn message(&mut self, text: &[u8], last: bool, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("message {} {}", String::from_utf8_lossy(text), last as u8));
        }
        fn text(&mut self, field: MenuText, _sim_world: &mut ee_sim::World) -> Vec<u8> {
            let (which, arg) = field.view_request();
            format!("T{which}.{arg}").into_bytes()
        }
        fn set_campaign(&mut self, field: CampaignField, text: &[u8], _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("campaign {field:?} {}", String::from_utf8_lossy(text)));
        }
        fn campaign_info(&mut self, name: &[u8], _sim_world: &mut ee_sim::World) -> Option<(Vec<u8>, Vec<u8>)> {
            let n = String::from_utf8_lossy(name).into_owned();
            (!n.ends_with(".1")).then(|| (format!("D{n}").into_bytes(), format!("F{n}").into_bytes()))
        }
        fn set_player_name(&mut self, name: &[u8], _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("player {}", String::from_utf8_lossy(name)));
        }
        fn apply(&mut self, effect: MenuEffect, _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("{effect:?}"));
        }
        fn lobby_fill(
            &mut self,
            slots: &[EeScreensSinglePlayerSlot; 16],
            human: &[u8],
            computer: &[u8],
            _sim_world: &ee_sim::World,
        ) {
            assert_eq!(slots, &single_player::random_map_slots());
            self.calls.push(format!("fill {} {}", String::from_utf8_lossy(human), String::from_utf8_lossy(computer)));
        }
        fn start_local_server(&mut self, human: &[u8], _sim_world: &mut ee_sim::World) {
            self.calls.push(format!("server {}", String::from_utf8_lossy(human)));
        }
    }
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests {
    use super::*;

    use super::fake::Rec;

    fn run(command: MenuCommand, typed: &str, sim_world: &mut ee_sim::World) -> Vec<String> {
        let mut h = Rec { box_text: typed.as_bytes().to_vec(), ..Default::default() };
        execute(&mut h, &RefCell::default(), command, sim_world);
        h.calls
    }

    #[test]
    fn every_command_has_its_own_number() {
        for (k, &(number, command)) in NUMBERS.iter().enumerate() {
            assert_eq!((command.number(), MenuCommand::from_number(number)), (number, Some(command)));
            assert!(NUMBERS[..k].iter().all(|&(n, c)| n != number && c != command));
        }
        // The mouse over a campaign's button, which is the screen's own, and other screens' events.
        for number in [0, 0x0500, 0x0501, 0x0600, 0x0805] {
            assert_eq!(MenuCommand::from_number(number), None);
        }
    }

    #[test]
    fn the_control_table() {
        // the original factories' cases, and nothing else in their ranges
        let mine: Vec<u32> = (0..300).filter(|&i| MenuCommand::of_control(i).is_some()).collect();
        assert_eq!(
            mine,
            [28, 29, 30, 31, 32, 33, 35, 36, 37, 38, 39, 40, 85, 86, 87, 88, 90, 92, 93, 186, 187, 188, 189, 240]
        );
        assert_eq!(MenuCommand::of_control(90), MenuCommand::of_control(38));
        assert_eq!(MenuCommand::of_control(29), MenuCommand::of_control(187));
    }

    #[test]
    fn the_test_buttons_do_nothing() {
        let sim_world = &mut ee_sim::World::new();
        assert!(run(MenuCommand::TestButton, "", sim_world).is_empty());
        assert!(run(MenuCommand::LearningButton, "", sim_world).is_empty());
    }

    #[test]
    fn the_main_menu() {
        let sim_world = &mut ee_sim::World::new();
        assert_eq!(run(MenuCommand::MainOpened, "", sim_world), ["DeleteEditor", "DisconnectLegacyLobby"]);
        assert_eq!(
            run(MenuCommand::SinglePlayer, "", sim_world),
            ["LeaveEditor", "Multiplayer(false)", "open 6 0x601", "push 6"]
        );
        assert_eq!(run(MenuCommand::Multiplayer, "", sim_world), ["LeaveEditor", "Multiplayer(true)", "OpenLobby"]);
        assert_eq!(run(MenuCommand::Settings, "", sim_world), ["open 5 0x501", "push 5"]);
    }

    #[test]
    fn the_single_player_screen() {
        let sim_world = &mut ee_sim::World::new();
        assert_eq!(run(MenuCommand::LeaveSinglePlayer, "", sim_world), ["pop"]);
        assert_eq!(run(MenuCommand::LeaveSinglePlayer, "Max", sim_world), ["player Max", "pop"]);
        assert_eq!(
            run(MenuCommand::RandomMap, "", sim_world),
            ["BeginOptions", "fill S20552 S30241", "open 26 0x1a25", "server S20552"]
        );
        assert_eq!(
            run(MenuCommand::RandomMap, " x", sim_world),
            ["BeginOptions", "player  x", "message S10004 1", "ReleaseOptions"]
        );
        // a name's characters are checked by their first bytes: a lone lead byte is a character of its own
        assert_eq!(run(MenuCommand::RandomMap, "Zo\u{eb}", sim_world)[2], "fill Zo\u{eb} S30241");
    }

    #[test]
    fn the_play_campaign_screen() {
        let sim_world = &mut ee_sim::World::new();
        let state = RefCell::default();
        let mut h = Rec::default();
        // the descriptions are loaded on open (the Pacific campaign's file does not load), then shown and used
        execute(&mut h, &state, MenuCommand::CampaignOpened, sim_world);
        assert_eq!(campaign_description(&state.borrow(), 1), b"S7124");
        assert_eq!(campaign_description(&state.borrow(), 0), b"DT8.0");
        assert_eq!(campaign_description(&state.borrow(), 3), b"");
        execute(&mut h, &state, MenuCommand::Play(BuiltInCampaign::Roman), sim_world);
        assert_eq!(
            h.calls,
            [
                "campaign Name T8.0",
                "campaign Description DT8.0",
                "UnlockScenarios(false)",
                "campaign FirstScenario FT8.0",
                "open 33 0x2101",
                "close 33 0x2102",
                "message S31842 0",
                "openform 33"
            ]
        );
        h.calls.clear();
        h.missing = true;
        execute(&mut h, &state, MenuCommand::Play(BuiltInCampaign::Tutorial), sim_world);
        execute(&mut h, &state, MenuCommand::CustomCampaign, sim_world);
        execute(&mut h, &state, MenuCommand::LeaveCampaign, sim_world);
        assert_eq!(
            h.calls,
            [
                "campaign Name T8.3",
                "campaign Description DT8.3",
                "UnlockScenarios(true)",
                "campaign FirstScenario FT8.3",
                "open 33 0x2101",
                "close 33 0x2102",
                "switch 33",
                "open 34 0x2201",
                "close 34 0x2202",
                "switch 34",
                "pop",
                "ShowSinglePlayer"
            ]
        );
        assert_eq!(state.borrow().first_scenarios[1], b"");
    }

    #[test]
    fn first_bytes_are_the_characters_leads() {
        assert_eq!(first_bytes("a\u{eb}b".as_bytes()), [b'a', 0xc3, b'b']);
        assert_eq!(first_bytes(&[0xc3]), [0xc3]);
        assert_eq!(first_bytes(&[0x80, b'a']), [0x80, b'a']);
    }
}
