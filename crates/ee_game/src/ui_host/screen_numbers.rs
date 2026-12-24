//! The numbers of the original screens' host calls: which question or action a recorded line is. Only the recordings
//! ([`super::screen_replay`] and the golden files of the menus) speak them; the screens have typed hosts.
//!
//! The recorded operations are `call(op, a, b, c, d)`, the texts `text(which, arg)` or `put_text(which, arg, text)`.

// menu/menus.rs
pub const EE_SCREENS_GAME_EXTERNAL_LOBBY: u32 = 2; // EEStartExternalLobby()
pub const EE_SCREENS_GAME_SINGLE: u32 = 4; // gGameState.game_options.is_multiplayer = false
pub const EE_SCREENS_GAME_MULTI: u32 = 5; // ... = true
pub const EE_SCREENS_GAME_DELETE_EDITOR: u32 = 6; // the manager's DeleteScenarioEditor()
pub const EE_SCREENS_GAME_DELETE_WON: u32 = 7; // delete gWonNet (when there is one), gWonNet = NULL
pub const EE_SCREENS_GAME_CREATE_EDITOR: u32 = 8; // the manager's CreateScenarioEditor()
pub const EE_SCREENS_GAME_START_EDITOR: u32 = 9; // the manager's StartScenarioEditor()
pub const EE_SCREENS_GAME_CIV_BUILDER: u32 = 10; // a fresh custom civilization into OpenCivilizationBuilder
pub const EE_SCREENS_GAME_FORGET_MAIN_FORM: u32 = 11; // gSavedMainGameForm = NULL
pub const EE_SCREENS_GAME_LOBBY_BEGIN: u32 = 12; // gGameOptions = the last game's
pub const EE_SCREENS_GAME_SHOW_SINGLE_PLAYER: u32 = 14; // EEShowSinglePlayerScreen()
pub const EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN: u32 = 15; // (open) the campaign form manager's mAllScenariosOpen
/// The game's texts (MenuHost::text).
pub const EE_SCREENS_TEXT_VERSION: u32 = 1; // gGameVersion
pub const EE_SCREENS_TEXT_PLAYER: u32 = 2; // gPlayerName (put: sets it)
pub const EE_SCREENS_TEXT_CAMPAIGN: u32 = 8; // (0..3) gCampaignAOCRoman, ..Pacific, ..Asian, gCampaignEELearning
pub const EE_SCREENS_OP_PUSH: u32 = 0x101; // (form)
pub const EE_SCREENS_OP_POP: u32 = 0x102;
pub const EE_SCREENS_OP_SWITCH: u32 = 0x103; // (form)
pub const EE_SCREENS_OP_OPEN_EVENT: u32 = 0x104; // (form, event)
pub const EE_SCREENS_OP_SHOW: u32 = 0x105; // (control, mode)
pub const EE_SCREENS_OP_CLOSE_EVENT: u32 = 0x107; // (form, event)
pub const EE_SCREENS_OP_TRIGGER: u32 = 0x108; // (form, control, trigger, event): SetTriggerEvent
pub const EE_SCREENS_OP_OPEN_FORM: u32 = 0x109; // (form): gUserInterface->OpenForm
pub const EE_SCREENS_OP_ENTITY_INDEX: u32 = 0x10a; // -> the event's entity's control index
pub const EE_SCREENS_TEXT_STRING: u32 = 4; // (id) a resource string
pub const EE_SCREENS_TEXT_LABEL: u32 = 5; // put (control): a text label's text
pub const EE_SCREENS_TEXT_MESSAGE: u32 = 6; // put (the last flag): the message box

// menu/settings_form.rs
pub const EE_SCREENS_OP_GROUP: u32 = 0x120; // (group, enable, form + 1 or 0: the event's form)
pub const EE_SCREENS_OP_BACKGROUND: u32 = 0x121; // (id, visible, form + 1 or 0)
pub const EE_SCREENS_OP_CHECKBOX: u32 = 0x122; // (control) -> UICheckBox::GetIsChecked
pub const EE_SCREENS_OP_SET_CHECKBOX: u32 = 0x123; // (control, checked) UICheckBox::SetChecked
pub const EE_SCREENS_OP_CHECK_RADIO: u32 = 0x125; // (control) UIRadioButton::Check
pub const EE_SCREENS_OP_COMBO_SELECT: u32 = 0x129; // (control, line) UIComboBox::SetCurrentSelection
pub const EE_SCREENS_OP_COMBO_CLEAR: u32 = 0x12b; // (control) DeleteAllEntries
pub const EE_SCREENS_OP_LABEL_NUMBER: u32 = 0x12e; // (control, value) UITextLabel::SetText(long)
pub const EE_SCREENS_OP_CONTROL_ID: u32 = 0x130; // (control) -> GetId
pub const EE_SCREENS_OP_TRIGGER_HERE: u32 = 0x131; // (control, trigger, event) on the event's form
pub const EE_SCREENS_OP_CLOSE_FORM: u32 = 0x133; // gUserInterface->CloseForm(NULL)
pub const EE_SCREENS_OP_DISPLAY_CHANGED: u32 = 0x134; // gUserInterface->PostDisplayChanged(false)
pub const EE_SCREENS_OP_RESIZE_MENU: u32 = 0x135; // ResizeGameScreen(EEMenuWidth(), EEMenuHeight(), true, false)
pub const EE_SCREENS_OP_SRAND_TIME: u32 = 0x136; // srand(TMGetTime())
pub const EE_SCREENS_OP_RAND: u32 = 0x137; // -> rand()
pub const EE_SCREENS_GAME_CONDUCTOR_VOLUME: u32 = 0x140; // (bits)
pub const EE_SCREENS_GAME_GET_CONDUCTOR_VOLUME: u32 = 0x141; // -> bits
pub const EE_SCREENS_GAME_REVERB: u32 = 0x142; // (on) SetReverb
pub const EE_SCREENS_GAME_CONDUCTOR_STATE: u32 = 0x143; // (state) SetConductorState
pub const EE_SCREENS_GAME_GET_CONDUCTOR_STATE: u32 = 0x144; // -> GetConductorState
pub const EE_SCREENS_GAME_UI_MUSIC_VOLUME: u32 = 0x145; // (bits) gUIManager->SetMusicVolume
pub const EE_SCREENS_GAME_MASTER_VOLUME: u32 = 0x146; // (bits)
pub const EE_SCREENS_GAME_GET_MASTER_VOLUME: u32 = 0x147; // -> bits
pub const EE_SCREENS_GAME_GET_CHANNELS: u32 = 0x148; // -> GetMaxChannels
pub const EE_SCREENS_GAME_CHANNELS: u32 = 0x149; // (count) SetMaxChannels
pub const EE_SCREENS_GAME_MUSIC_START: u32 = 0x14a; // gMusicManager->Start()
pub const EE_SCREENS_GAME_MUSIC_STOP: u32 = 0x14b;
pub const EE_SCREENS_GAME_MOUSE_SENSITIVITY: u32 = 0x14c; // (bits) gMouse->SetSensitivity
pub const EE_SCREENS_GAME_LEFT_HANDED: u32 = 0x14d; // (left) UIManager::SetMouseLeftHanded
pub const EE_SCREENS_GAME_IS_SERVER: u32 = 0x14e; // -> gCommunications->IsServer()
pub const EE_SCREENS_GAME_PAUSE: u32 = 0x14f; // gWorld.PauseGame()
pub const EE_SCREENS_GAME_CURRENT_RASTERIZER: u32 = 0x150; // -> gRasterizer's index in GERasterizer's list, else 0
pub const EE_SCREENS_GAME_CHANGE_RASTERIZER: u32 = 0x151; // (rasterizer, screen) PostChangeRasterizer
pub const EE_SCREENS_GAME_APPLY_PORT: u32 = 0x152; // EEApplyPortSettings(the settings)
pub const EE_SCREENS_GAME_VIEW: u32 = 0x153; // (left, top, right, bottom bits) EESetGameViewRectangle
pub const EE_SCREENS_GAME_TEXTURE_RESOLUTION: u32 = 0x155; // (value) EESetTextureResolution
pub const EE_SCREENS_GAME_AMBIENT: u32 = 0x156; // (on) gAmbientSoundManager.SetEnabled
pub const EE_SCREENS_GAME_SAVE: u32 = 0x157; // -> gGamePreferences.Save()
pub const EE_SCREENS_GAME_NOT_KOREAN: u32 = 0x158; // -> gGamePreferences.IsNotKorean()
pub const EE_SCREENS_GAME_TEST_SOUND: u32 = 0x159; // (sound) EESoundObject::Get: LoadMedia, Play
pub const EE_SCREENS_GAME_WINDOW_MODE: u32 = 0x15a; // the settings' window mode on the game window
pub const EE_SCREENS_GAME_RASTERIZER_COUNT: u32 = 0x15c; // -> gDisplayRasterizers' size
pub const EE_SCREENS_GAME_SCREEN_COUNT: u32 = 0x15d; // (rasterizer) -> its screens (0 past the list)
pub const EE_SCREENS_TEXT_LIST_DATA: u32 = 0x26; // (control << 16 | line) a list box's line
pub const EE_SCREENS_TEXT_COMBO_APPEND: u32 = 0x2a; // put (control) AppendLine
pub const EE_SCREENS_TEXT_COMBO_INSERT: u32 = 0x2b; // put (control << 16 | line) InsertLine

// menu/save_load.rs
pub const EE_SCREENS_OP_CURRENT_FORM_IS: u32 = 0x171; // (form) -> the manager's current form is it
pub const EE_SCREENS_OP_POST_EVENT: u32 = 0x172; // (code) gUserInterface->PostEvent(the code's event, NULL)
pub const EE_SCREENS_OP_FORM_LIST_SELECTED: u32 = 0x173; // (form + 1 or 0: the event's, control) -> the selection, MAX: none
pub const EE_SCREENS_GAME_MULTIPLAYER_SESSION: u32 = 0x175; // -> gCommunications->GetIsMultiplayerSession()
pub const EE_SCREENS_GAME_IN_EDITOR: u32 = 0x177; // -> the manager's in_scenario_editor
pub const EE_SCREENS_GAME_PAUSE_SERVER: u32 = 0x178; // the local server, when running: PauseGame, the pause posted
pub const EE_SCREENS_GAME_CTS_PROCESSED: u32 = 0x179; // -> gCommunications->GetNumberOfCTsProcessedInPhysics()
pub const EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM: u32 = 0x17d; // OpenForm(gSavedMainGameForm)
/// Texts.
pub const EE_SCREENS_TEXT_SAVED_EXTENSION: u32 = 0x40; // gSavedGameExtension
pub const EE_SCREENS_TEXT_SCENARIO_EXTENSION: u32 = 0x41; // gScenarioExtension
pub const EE_SCREENS_TEXT_LOAD_SAVED_NAME: u32 = 0x42; // gLoadSavedGameName; put: the settings' SetLoadSavedGameName
pub const EE_SCREENS_TEXT_LOAD_SCENARIO_NAME: u32 = 0x43; // gLoadScenarioName; put: SetLoadScenarioName
pub const EE_SCREENS_TEXT_FILE_LIST: u32 = 0x44; // put (form << 16 | control, extension\0directory\0name): the fill

// menu/scenario_screens.rs
pub const EE_SCREENS_OP_REMOVE_BACKGROUND: u32 = 0x180; // (id) RemoveBackground(GetBackgroundByID(id)) when there is one
pub const EE_SCREENS_GAME_SI_SET_FLAG: u32 = 0x189; // (flag, on) sets one
pub const EE_SCREENS_GAME_SI_BLINK_OFF: u32 = 0x18a; // the intro manager's SetBlinking(false)
pub const EE_SCREENS_GAME_SI_OPEN_MAP: u32 = 0x18d; // -> the intro manager's OpenMap()
pub const EE_SCREENS_GAME_SI_OPEN_SOUND: u32 = 0x18f; // -> OpenSound()
pub const EE_SCREENS_GAME_SI_PLAY_SOUND: u32 = 0x191; // (id) GetSound, the briefing sound loaded and registered -> its id
pub const EE_SCREENS_GAME_SI_GET_SCENARIO: u32 = 0x193; // -> GetScenario (the host keeps the spec)
pub const EE_SCREENS_GAME_SI_POST_LOAD: u32 = 0x194; // PostLoadSavedGame(that spec)
pub const EE_SCREENS_GAME_SI_START_GAME: u32 = 0x195; // (campaign) the options, a local server, start loading
pub const EE_SCREENS_GAME_CAMPAIGN_UPDATE_CHECKSUM: u32 = 0x196; // the campaign form manager's UpdateChecksum()
pub const EE_SCREENS_GAME_CS_SET_DIFFICULTY: u32 = 0x19a; // (level) the campaign's, the game's and the options'

// menu/chat.rs
pub const EE_SCREENS_OP_CH_MOUSE_INSIDE: u32 = 0x24a; // -> the form's rectangle holds its mouse location
pub const EE_SCREENS_GAME_CL_UNPAUSE: u32 = 0x250; // gWorld.UnpauseGame()

// menu/main_game_options.rs
pub const EE_SCREENS_GAME_GO_TO_EDITOR: u32 = 0x202; // the physics' 0x402, PostEnterScenarioEditor, PostPauseInformation
pub const EE_SCREENS_GAME_GO_USER_PAUSE: u32 = 0x203; // PostAction(new EEAUserPauseGame)
pub const EE_SCREENS_GAME_GO_REQUEST_PAUSE: u32 = 0x204; // NEMClientRequestPause to the local input
pub const EE_SCREENS_GAME_GO_TO_SCENARIO_LOAD: u32 = 0x206; // the scenario load form swapped in, the game paused
pub const EE_SCREENS_GAME_GO_BRIEFING: u32 = 0x207; // EEDisplayScenarioIntro
pub const EE_SCREENS_GAME_GO_EXIT: u32 = 0x209; // EEExitGame

// menu/post_game.rs
pub const EE_SCREENS_GAME_PGS_PAGE: u32 = 0x2d1;
/// Record `i`'s name; the history's campaign name.
pub const EE_SCREENS_TEXT_PGS_NAME: u32 = 0x88;
pub const EE_SCREENS_TEXT_PGS_CAMPAIGN: u32 = 0x89;

// civilization/civ_choice.rs
/// `gWorld.PauseGame()` in the screens' call traces (`ui_host/screen_replay.rs`).
pub const EE_SCREENS_GAME_PDCS_PAUSE: u32 = 0x2c0;
/// The loaded civilization requested for the current player, in the screens' call traces.
pub const EE_SCREENS_GAME_PDCS_REQUEST: u32 = 0x2c8;

// input/hot_keys.rs
pub const EE_SCREENS_GAME_HK_SHIFT: u32 = 0x265;

// The lobby's.
pub const EE_SCREENS_GAME_LE_IS_CLIENT: u32 = 0x1c1;
pub const EE_SCREENS_GAME_LE_PLAYER_INFO: u32 = 0x1c2;
pub const EE_SCREENS_GAME_LE_SEND_OPTION: u32 = 0x1c3;
pub const EE_SCREENS_GAME_LE_SET_OPTION: u32 = 0x1c4;
pub const EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS: u32 = 0x1c5;
pub const EE_SCREENS_GAME_LE_DISCONNECT: u32 = 0x1d5;
pub const EE_SCREENS_GAME_LE_REMOVE_HOST: u32 = 0x1d6;
pub const EE_SCREENS_GAME_LE_START_SERVER: u32 = 0x1d9;
pub const EE_SCREENS_GAME_LE_START_LOADING: u32 = 0x1da;
pub const EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS: u32 = 0x1db;
pub const EE_SCREENS_GAME_LE_FULL_PLAYER: u32 = 0x1dd;
pub const EE_SCREENS_GAME_LE_APPLY_SAVED: u32 = 0x1e5;
pub const EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS: u32 = 0x1e6;
