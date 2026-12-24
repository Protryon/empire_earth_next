//! The main game form's per-frame work (`EEUIFMainGame`, `User Interface Thread/EEUIFMainGame.cpp`): `CopyData`
//! (the status refresh each poll, the panel group, edge scrolling, the gate, wall and placement
//! previews), `RefreshStatus` (the resources, population, wonder countdowns, clock or frame rate, pause and result
//! texts, the lag icons, the briefing and previous-messages buttons, the cursor), `DisplayChatLine` (the seven chat
//! lines, a long message wrapped onto further lines) and `ShowInformation` (a scenario's dialog message: text,
//! portrait, sound, scrolling).
//!
//! Every read and call on the form, its controls and the world is one method of [`FormHost`], asked where and as
//! often as the original asked it; the chat lines have their own, [`ChatHost`]. Texts cross as UTF-8 bytes through
//! the host's one held text (a `UWideString`): [`FormHost::set_text`] fills it, [`FormHost::text`] reads it, the
//! label methods show it.

use crate::hud::main_game::*;
use crate::hud::main_group::Behavior;
use crate::hud::resource::Resource;
use crate::input::camera::*;
use crate::input::hot_keys::*;
use crate::input::mouse_modes::MouseMode;
use crate::ui_runtime::cpp_events::ScreenEvent;
use ee_audio::sound::managerobj::SampleId;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::um::lrintf;
use ee_sim::game_ids::EESoundID;
use ee_sim::tech::calamity_class::TargetKind;
use ee_sim::World;

// ---- the form's controls (`EEUIManager.h`'s kMainGame*), the states and the strings

/// The controls the form shows, hides or writes. The screen keeps them by [`HudControl::id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudControl {
    /// The count of a resource, 0 to 4.
    Resource(Resource),
    /// The game's result, or that it is paused.
    Result,
    /// A team's time left until its wonders win, 0 to 4.
    WonderCountdown(u32),
    Population,
    MiniMap,
    /// The game time or the frame rate.
    Clock,
    Briefing,
    /// The large button that blinks while a briefing waits.
    BriefingAlert,
    DialogMessage,
    DialogPortrait,
    /// The button that leaves a mouse mode.
    CancelMode,
    /// A lagging player's icon, 0 for player 1.
    LagIcon(u32),
    PreviousMessages,
}

impl HudControl {
    /// The control's place in the form.
    pub(crate) fn id(self) -> u32 {
        use crate::iced_ui::hud::*;
        match self {
            Self::Resource(resource) => CTL_FOOD + resource.index() as u32,
            Self::Result => CTL_WIN_LOSE,
            Self::WonderCountdown(row) => CTL_WONDER_FIRST + row,
            Self::Population => CTL_POPULATION,
            Self::MiniMap => CTL_MINIMAP,
            Self::Clock => CTL_GAME_CLOCK,
            Self::Briefing => CTL_BRIEFING,
            Self::BriefingAlert => CTL_LARGE_SCEN_BRIEFING_ALERT,
            Self::DialogMessage => CTL_DIALOG_MESSAGE,
            Self::DialogPortrait => CTL_DIALOG_PORTRAIT,
            Self::CancelMode => CTL_CANCEL_UI_MODE,
            // Player 1's icon is the last.
            Self::LagIcon(player) => CTL_LAG_ICON_FIRST + 7 - player,
            Self::PreviousMessages => CTL_PREV_MESSAGES,
        }
    }
}

/// The error log's lines (`mStrings`).
#[cfg(test)]
pub const EE_SCREENS_MF_ERROR_LINES: i64 = 0x24;
pub const EE_SCREENS_MF_IDS_FPS: i64 = 30324;
pub const EE_SCREENS_MF_IDS_GAME_PAUSED: i64 = 30614;

/// What the clock's label shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockMode {
    #[default]
    Hidden,
    GameTime,
    FrameRate,
}

/// The form's controls that are shown and hidden together (`dbuicontrols`' `mGroup`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlGroup {
    /// The resources and the epoch, the map's and the menus' buttons.
    Always = 0,
    /// The selected unit's panel.
    Unit = 1,
    Statistics = 2,
    /// The chat lines, the clock and the game's result.
    Messages = 3,
    Formations = 8,
    Behaviors = 9,
}

/// What the form's main panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainPanel {
    #[default]
    Unit,
    Statistics,
}

/// A menu that opens over the selected unit's panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitMenu {
    Behaviors,
    Formations,
}

impl UnitMenu {
    pub const ALL: [Self; 2] = [Self::Behaviors, Self::Formations];

    pub fn controls(self) -> ControlGroup {
        match self {
            Self::Behaviors => ControlGroup::Behaviors,
            Self::Formations => ControlGroup::Formations,
        }
    }

    pub fn background(self) -> u32 {
        match self {
            Self::Behaviors => crate::iced_ui::hud::BG_UNIT_BEHAVIOR,
            Self::Formations => crate::iced_ui::hud::BG_FORMATION,
        }
    }
}

/// Which of the form's two hot key groups listen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HotKeyMode {
    #[default]
    First,
    Second,
    Both,
}

/// The originals' numbers, which the recorded traces hold.
#[cfg(test)]
impl ClockMode {
    pub fn from_number(number: i64) -> Self {
        match number {
            1 => Self::GameTime,
            2 => Self::FrameRate,
            // The original hid the clock for every other number, and its next change showed the game's time.
            _ => Self::Hidden,
        }
    }
}

#[cfg(test)]
impl ControlGroup {
    /// None for a number no control of the form has.
    pub fn from_number(number: i64) -> Option<Self> {
        [Self::Always, Self::Unit, Self::Statistics, Self::Messages, Self::Formations, Self::Behaviors]
            .into_iter()
            .find(|&group| group as i64 == number)
    }
}

#[cfg(test)]
impl HotKeyMode {
    /// None for a number the game never set.
    pub fn from_number(number: i64) -> Option<Self> {
        [Self::First, Self::Second, Self::Both].get(usize::try_from(number).ok()?).copied()
    }
}

/// What `gUnitPicker` finds under the mouse for the gate preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Nothing,
    Unit,
    Wall,
}

/// The unit held for a build order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldUnit {
    Missing,
    /// It has no complex unit, so it cannot build.
    Simple,
    Complex,
}

/// The form's mouse actions, made with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormAction {
    MouseClick,
    Lasso,
    Build,
    Calamity,
}

/// The rows of the form's chat.
pub(crate) const CHAT_LINES: usize = 7;

/// The chat lines, from the top, and the message being shown on them.
pub trait ChatHost {
    /// The line shows a message.
    fn line_used(&mut self, line: usize) -> bool;
    /// The line takes over the next line's message.
    fn copy_next_line(&mut self, line: usize);
    /// As much of the message as fits is shown on the line: its length.
    fn show_on_line(&mut self, line: usize) -> usize;
    /// The message's length, in the units of [`Self::show_on_line`].
    fn message_length(&mut self) -> usize;
    /// The message loses the part already shown (and the line feed after it) and its sender.
    fn drop_shown(&mut self, shown: usize);
}

pub(crate) trait StatusHost: FormHost {
    /// Winner handles and seconds left for the teams with a countdown.
    fn wonder_countdowns(&mut self, world: &mut World) -> Vec<(i64, u32)>;
}

/// The form, its controls, the local player and the services around them.
pub(crate) trait FormHost {
    /// A call the game no longer makes. Only the recorded traces still hold it.
    #[cfg(test)]
    fn retired(&mut self, _call: Retired) {}

    // ---- the held text and the labels

    /// The held text = `text`.
    fn set_text(&mut self, text: &[u8]);
    /// The held text's bytes.
    fn text(&mut self) -> Vec<u8>;
    /// The held text = the string `id` (`gResource->GetString`), kept as it was when there is none.
    fn hold_string(&mut self, id: i64);
    /// The held text = `gPhysics->GetTimeString()`.
    fn hold_game_time(&mut self);
    /// The held text = `IDS_TIME_LEFT_UNTIL_WINS_WONDER_VICTORY` with the player's name and the seconds left.
    fn hold_wonder_countdown(&mut self, winner: i64, seconds: u32, world: &mut World);
    /// The held text = the current player's epoch's title.
    fn hold_epoch_title(&mut self, world: &mut World);
    /// `atoi` of the label's text.
    fn label_number(&mut self, label: HudControl) -> i32;
    fn set_label_number(&mut self, label: HudControl, value: i32);
    /// The label's text differs from the held text.
    fn label_differs(&mut self, label: HudControl) -> bool;
    /// The label shows the held text.
    fn show_text(&mut self, label: HudControl);
    /// `SetStatusText(held text)`: the title label.
    fn show_title(&mut self);
    /// The label's text takes the player's colour.
    fn color_label(&mut self, label: HudControl, player: i64, world: &mut World);
    /// The lag icon takes the colour of the player at `index` in the world's table.
    fn color_lag_icon(&mut self, icon: HudControl, index: i64, world: &mut World);
    /// The control's `SetDisplayMode`.
    fn set_shown(&mut self, control: HudControl, shown: bool);

    // ---- the local player and the selection

    /// `gWorld.GetCurrentPlayer() != NULL`.
    fn has_player(&mut self, world: &mut World) -> bool;
    /// How much of `resource` the current player has.
    fn resource(&mut self, resource: Resource, world: &mut World) -> i32;
    fn population(&mut self, world: &mut World) -> i32;
    fn population_limit(&mut self, world: &mut World) -> i32;
    /// The current player's `mGameResult`: 0 none yet, 1 won.
    fn game_result(&mut self, world: &mut World) -> i32;
    /// The current player has a tech tree.
    fn has_technologies(&mut self, world: &mut World) -> bool;
    /// The current player's selected group's `GetNumUnits()`.
    fn selected_count(&mut self, world: &mut World) -> u32;

    // ---- the form's record

    /// `mElapsed`.
    fn elapsed(&mut self) -> u32;
    fn set_elapsed(&mut self, ticks: u32);
    /// `mRefreshGroup`.
    fn refresh_group_wanted(&mut self) -> bool;
    fn set_refresh_group_wanted(&mut self, wanted: bool);
    /// `gUIManager->mMainGameForm->mRefreshGroup = true` when there is a main game form.
    fn refresh_main_form(&mut self);
    /// `mUIState`.
    fn ui_state(&mut self) -> MouseMode;
    fn set_ui_state_field(&mut self, mode: MouseMode);
    fn clock_mode(&mut self) -> ClockMode;
    fn set_clock_mode(&mut self, mode: ClockMode);
    /// `mIsCursorLocked`.
    fn cursor_locked(&mut self) -> bool;
    fn set_cursor_locked(&mut self, locked: bool);
    /// `mInfoBlinking`.
    fn info_blinking(&mut self) -> bool;
    fn set_info_blinking(&mut self, blinking: bool);
    /// `mIsButtonBlinking`.
    fn button_blinking(&mut self) -> bool;
    fn set_button_blinking(&mut self, blinking: bool);
    /// `mDrawToolTipShadow`.
    fn set_tooltip_shadow(&mut self, shadow: bool);
    /// The controls the main panel shows, `None` before some were set.
    fn entity_group(&mut self) -> Option<ControlGroup>;
    fn set_entity_group_field(&mut self, group: ControlGroup);
    fn clear_entity_group(&mut self);
    fn set_main_panel(&mut self, panel: MainPanel);
    /// `mMediaID`, -1 for none.
    fn set_media_id(&mut self, media: i32);
    /// `mB5F0`.
    fn set_b5f0(&mut self, value: bool);
    fn hot_key_mode(&mut self) -> HotKeyMode;
    fn set_hot_key_mode_field(&mut self, mode: HotKeyMode);
    fn set_build_technology(&mut self, technology: i64);

    // ---- the frame

    /// `mPoll->Poll()`: the elapsed ticks.
    fn poll(&mut self) -> u32;
    /// `UIForm::CopyData()`.
    fn base_copy_data(&mut self) -> i64;
    /// `GetMouseCaptured() != NULL`.
    fn mouse_captured(&mut self) -> bool;
    /// `mScroll->Update(gMouse->mPosition)`.
    fn scroll_at_edges(&mut self, world: &mut World);
    /// `UpdateCursorKind()`.
    fn update_cursor(&mut self, world: &mut World);
    /// `GetManager()->GetCurrentForm() == this`.
    fn is_current(&mut self) -> bool;
    /// `GetManager()->IsFormVisible(this)`.
    fn is_visible(&mut self) -> bool;
    /// `GetManager()->ForceUIUpdate()`.
    fn force_ui_update(&mut self);
    /// `gUserInterface->UpdateJITManufacturing()` when there is a `gUserInterface`.
    fn update_jit(&mut self);

    // ---- the current panel group (`mGroups[mCurrentGroup]`) and the main one

    fn reset_group(&mut self, world: &mut World);
    fn refresh_group(&mut self, world: &mut World);
    fn group_wants_refresh(&mut self, world: &mut World) -> bool;
    fn select_group(&mut self, world: &mut World);
    /// The main panel group's `Open(this)`.
    fn open_main_group(&mut self, world: &mut World);
    /// The main panel group's `mL20 = 0`.
    fn clear_main_group_kind(&mut self);

    // ---- the previews

    /// `gUnitPicker.PickUnit(gMouse->mPosition, 0)`, held by the host.
    fn pick_under_mouse(&mut self, world: &mut World) -> Picked;
    /// The picked unit's tile.
    fn picked_tile(&mut self, world: &mut World) -> [i64; 2];
    /// The picked unit's `Dereference()`.
    fn release_picked(&mut self, world: &mut World);
    /// `EEPointUnitOrTileXY(gMouse->mPosition, ..., true)`'s tile.
    fn mouse_tile(&mut self, world: &mut World) -> [i64; 2];
    /// `mBuildGate.mDirection`.
    fn gate_direction(&mut self) -> i64;
    fn set_gate_direction(&mut self, direction: i64);
    /// `EEFindGateWall(tile, direction)`: the gate's direction on the wall there, `None` without one.
    fn find_gate_wall(&mut self, tile: [i64; 2], direction: i64, world: &mut World) -> Option<i64>;
    /// `EEGhostUnit::CreateGate` of the gate mode's class and player, then `PreviewGate(mouse, direction)`: the
    /// direction it takes.
    fn preview_gate_at_mouse(&mut self, direction: i64, world: &mut World) -> i64;
    /// `gWorld.mGhostUnitsLock`.
    fn lock_ghosts(&mut self);
    fn unlock_ghosts(&mut self);
    /// `gWorld.ClearGhostUnits()`.
    fn clear_ghosts(&mut self, world: &mut World);
    /// The wall mode's `mState`: 0 no start, 1 dragging.
    fn wall_state(&mut self) -> i64;
    /// The wall mode's `mStart`.
    fn wall_start(&mut self) -> [f32; 2];
    /// `EEPreviewWall` of `tiles` for the wall mode's technology and player.
    fn preview_wall(&mut self, tiles: &[[i32; 2]], world: &mut World);
    /// `EEPreviewPlacement(gMouse->mPosition)`.
    fn preview_placement(&mut self, world: &mut World);

    // ---- the game's state

    /// `gWorld.mVictoryEnabled`.
    fn victory_enabled(&mut self, world: &mut World) -> bool;
    /// `gWorld.mInCinematic`.
    fn in_cinematic(&mut self, world: &mut World) -> bool;
    /// `gRasterizer->GetFramesPerSecond(...)`.
    fn frames_per_second(&mut self) -> f32;
    /// `gCommunications != NULL`.
    fn has_communications(&mut self) -> bool;
    /// `gCommunications->GetIsGamePaused()`.
    fn game_paused(&mut self) -> bool;
    /// `gWorld.mUserPaused`.
    fn user_paused(&mut self, world: &mut World) -> bool;
    /// `gCommunications->IsServer() == true`.
    fn is_server(&mut self) -> bool;
    /// The server's `UnpauseGame()`, then `gUserInterface->PostPauseInformation(false)`.
    fn unpause(&mut self);
    /// `gWorld.mTeams.size() > 0`.
    fn has_teams(&mut self, world: &mut World) -> bool;
    /// `gWorld.mLagStatus`: a bit for each player, player 1's the lowest.
    fn lag_status(&mut self, world: &mut World) -> u16;
    /// The scenario's instructions are not empty.
    fn has_instructions(&mut self, world: &mut World) -> bool;
    /// `EEUIECLEFormManager::GetEntryCount()`.
    fn log_entries(&mut self) -> u32;
    /// `SetPauseText(victory)`.
    fn show_result(&mut self, victory: bool, world: &mut World);

    // ---- the sound manager

    fn set_muted(&mut self, muted: bool);
    fn muted(&mut self) -> bool;
    fn set_sound_latency(&mut self, milliseconds: u32);
    /// `SetMasterVolume(gMasterVolume)`.
    fn apply_master_volume(&mut self);
    /// `gSoundManager->Play(EESoundObject::Get(sound)->GetSampleID(), ...)`.
    fn play_sound(&mut self, sound: EESoundID);
    /// `GetTotalPlayTimeInMilli(sample)` (None: it loops, or there is no sound manager).
    fn play_time(&mut self, sample: SampleId) -> Option<i32>;

    // ---- the dialog message

    /// The scrolling text control (0xd3) exists.
    fn has_message_text(&mut self) -> bool;
    /// It takes the message's text, then is shown.
    fn show_message_text(&mut self);
    /// The portrait control (0xdf) exists.
    fn has_message_portrait(&mut self) -> bool;
    /// The message's unit type has a class and the current player's upgrade of it a button object.
    fn message_has_button(&mut self, world: &mut World) -> bool;
    /// The portrait = the button object's face, shown.
    fn show_message_portrait(&mut self, world: &mut World);
    /// The message's sound loaded and played.
    fn load_message_sound(&mut self) -> Option<SampleId>;
    /// The message's `mDuration`.
    fn message_duration(&mut self) -> u32;
    /// The scrolling text's `ScrollText(time, delay)`.
    fn scroll_message(&mut self, time: u32, delay: u32);
    /// The scrolling text's rectangle's bottom and top.
    fn message_bottom_and_top(&mut self) -> [f32; 2];
    /// The scrolling text is shown.
    fn message_shown(&mut self) -> bool;
    fn stop_message(&mut self);
    fn pause_message(&mut self, paused: bool);
    /// `SetChatTop(top)`.
    fn move_chat(&mut self, top: i64, world: &mut World);
    /// Every chat line's `SetShadowOffset(offset)`.
    fn set_chat_offset(&mut self, offset: i64);
    /// `HideMessages()`.
    fn hide_messages(&mut self, world: &mut World);
    /// `gPhysics->PostShowDialogMessage()`.
    fn post_show_dialog(&mut self);

    // ---- the construction

    /// `CreateGroup(index)`.
    fn create_group(&mut self, index: i64);
    /// `mUnitHack = new EEUIFMGUnitHack(form)`.
    fn create_unit_hack(&mut self, world: &mut World);
    /// `mUnitHack->FillComboBox()`.
    fn fill_unit_hack(&mut self);
    /// `mPoll = new TMPoll(milliseconds, 0, false)`, then `mPoll->Start()`.
    fn start_poll(&mut self, milliseconds: u32);
    /// `gGameWindowWidth`, `gGameWindowHeight`.
    fn game_size(&mut self) -> [u32; 2];
    /// `gGameWindow`'s `GetWidth()`, `GetHeight()`.
    fn window_size(&mut self) -> [u32; 2];
    /// `mScroll = new EEAScroll` with `mEdges` (left, top, right, bottom).
    fn create_scroll(&mut self, edges: [f32; 4]);
    fn set_scroll_edges(&mut self, edges: [f32; 4]);
    fn create_action(&mut self, action: FormAction);
    /// `AddHotKey`, its events made (`EECreateScreenEvent`).
    fn add_hot_key(&mut self, key: &FormHotKey);
    /// `SetHotKeyGroupEnabled(group, enabled)`.
    fn enable_hot_keys(&mut self, group: usize, enabled: bool);
    /// `GetEntityGroup(group)->Enable()` or `Disable()`.
    fn enable_entity_group(&mut self, group: ControlGroup, enabled: bool);
    /// The same on `gUIManager->GetMainGameForm()`.
    fn enable_main_entity_group(&mut self, group: ControlGroup, enabled: bool) {
        self.enable_entity_group(group, enabled);
    }
    /// `GetBackgroundByID(id)->SetVisibility(shown)`.
    fn show_background(&mut self, id: u32, shown: bool);
    /// The same on `gUIManager->GetMainGameForm()`.
    fn show_main_background(&mut self, id: u32, shown: bool) {
        self.show_background(id, shown);
    }
    /// The saved-group button's `Refresh()`.
    fn refresh_saved_group(&mut self, group: u32, world: &mut World);
    /// The icon bar's `Update()`.
    fn update_icon_bar(&mut self, world: &mut World);

    // ---- the build, gate, wall and calamity modes

    /// The current player's tech tree node of `technology`, held: it exists.
    fn hold_node(&mut self, technology: i64, world: &mut World) -> bool;
    /// The held node exists and its unit class too.
    fn node_has_class(&mut self, world: &mut World) -> bool;
    /// The held node's `mData->mCalamity`.
    fn node_calamity(&mut self, world: &mut World) -> i32;
    /// The current player's unit, held.
    fn hold_unit(&mut self, unit: i64, world: &mut World) -> HeldUnit;
    /// `CanProduce(technology, the held unit's complex class's type, 1, true, 3, &error)`, the error the held text.
    fn can_produce(&mut self, technology: i64, world: &mut World) -> bool;
    /// `gUserInterface->AddChatLogEntry(held text, 0)`.
    fn log_held_text(&mut self);
    /// A ghost at the mouse of the held node's unit class.
    fn ghost_of_node(&mut self, world: &mut World);
    /// A ghost at the mouse of the held calamity's volcano class.
    fn ghost_of_calamity(&mut self, world: &mut World);
    /// `mBuildGate`'s technology, wall type and class, then `Initialize(the player's id)`.
    fn begin_gate(&mut self, technology: i64, world: &mut World);
    /// `mBuildWall.mTechnology`, then `Initialize(the player's id)`.
    fn begin_wall(&mut self, technology: i64, world: &mut World);
    /// `mBuildGate.Terminate()`.
    fn end_gate(&mut self, world: &mut World);
    /// `mBuildWall.Terminate()`.
    fn end_wall(&mut self, world: &mut World);
    /// The caster (the selected group's first unit when it has units), held: it exists.
    fn hold_caster(&mut self, world: &mut World) -> bool;
    /// The calamity manager's class of the calamity, held: it exists.
    fn hold_calamity(&mut self, calamity: i32, world: &mut World) -> bool;
    /// `mCalamity->SetCalamity(technology, the held class)`, `SetCasterID(the caster's id)`: the class's
    /// `GetTargetKind()`.
    fn set_calamity(&mut self, technology: i64, world: &mut World) -> Option<TargetKind>;
    /// `mCalamity->Cast(GetMouseLocation())`.
    fn cast_calamity(&mut self, world: &mut World);

    // ---- the form opened, activated and closed

    /// `UIForm`'s members.
    fn base_activate(&mut self);
    fn base_deactivate(&mut self);
    fn base_open(&mut self);
    fn base_close(&mut self);
    /// `gMouse->mIsFrozen = frozen`.
    fn freeze_mouse(&mut self, frozen: bool);
    /// `gMouse`'s `mShiftMode = false`, `mPointer = 0`, `SetBounds(bounds)`.
    fn reset_mouse(&mut self, bounds: [f32; 4]);
    /// `gMouse->SetPosition(x, y)`.
    fn place_mouse(&mut self, at: [f32; 2]);
    /// With a `gGraphics`: `PostClearRenderObjects()`, `PostPushRenderObject` of the UI's render object.
    fn post_ui_render_object(&mut self);
    /// `EEPostGraphicsAll()`, `gGraphics->PostFadeIn(0)`.
    fn fade_in(&mut self);
    /// `EESetCivBuilderButtonBlinking(blinking)`.
    fn blink_civ_builder_button(&mut self, blinking: bool, world: &mut World);
    /// `EEUISCIFormManager::Get()->SetBlinking(blinking)`.
    fn blink_briefing(&mut self, blinking: bool);
    /// The old media = `EEMedia::Get(mMediaID)`, held: it exists.
    fn hold_old_media(&mut self) -> bool;
    /// The current player's `mTechnologies->mMediaID`.
    fn player_media(&mut self, world: &mut World) -> i32;
    /// `gWorld.mUsingCarbon`.
    fn uses_carbon(&mut self, world: &mut World) -> bool;
    /// The media = `EEMedia::Get(media)`, held: it exists.
    fn hold_media(&mut self, media: i32) -> bool;
    /// The held media's `LoadMedia()`.
    fn load_media(&mut self);
    /// The old media's `UnloadMedia()`.
    fn unload_old_media(&mut self);
}

/// The calls that ended with the toolkit: the selection flag of the panels' drawing, the error log's list, the damage
/// rectangles, the mouse events the form registered. The recorded traces are checked to the end, so the test host
/// still answers for them.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Retired {
    /// `CopyData`'s start: under the error log's lock whether a unit is selected and the log's lines, then the view
    /// rectangle damaged when another form is on top.
    CopyDataStart,
    /// `mErrorCriticalSection` made.
    CreateErrorLock,
    ClearEntityGroupSet,
    /// `mStringsChanged = false`.
    ClearLogChanged,
    AppendLogLine,
    /// The damage below the view rectangle, and of the whole window.
    DamageBottomPanel,
    DamageWindow,
    /// `SetAllControlsDirty()`, and the manager's `RedrawAll()`: every frame draws the whole interface.
    SetAllControlsDirty,
    RedrawAll,
    /// The control's `SetDirty(true)`.
    SetDirty(HudControl),
    /// `mMouseModes` and `mKeyboardModes` filled: what each state's mouse and keyboard did.
    ModeTables,
    WheelZoom,
    GrabScroll,
    /// The cancel button's event on both releases.
    CancelEvent,
}

/// `UMCeil`: rounded to nearest (`lrintf`), then up when below the value.
fn um_ceil(value: f32) -> i32 {
    let r = lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

/// `EEUIFMainGame::CopyData` (0x264dc4): `UIForm::CopyData`'s result.
pub(crate) fn copy_data(h: &mut impl StatusHost, world: &mut World) -> i64 {
    // Iced draws the entire overlay. Only the original replay needs damage rectangles.
    #[cfg(test)]
    h.retired(Retired::CopyDataStart);
    let elapsed = h.poll();
    if elapsed > 0 {
        let total = h.elapsed().wrapping_add(elapsed);
        h.set_elapsed(total);
        refresh_status(h, world);
    }
    if h.refresh_group_wanted() {
        h.reset_group(world);
        h.refresh_group(world);
        h.set_refresh_group_wanted(false);
    } else if h.group_wants_refresh(world) || elapsed > 0 {
        h.refresh_group(world);
    }
    if !h.mouse_captured() && h.ui_state() != MouseMode::Cinematic {
        h.scroll_at_edges(world);
    }
    preview(h, world);
    h.base_copy_data()
}

/// What is to be placed, shown at the pointer.
pub(crate) fn preview(h: &mut impl FormHost, world: &mut World) {
    match h.ui_state() {
        MouseMode::Gate => preview_gate(h, world),
        MouseMode::Wall => preview_wall(h, world),
        // every other mode, the calamity's included
        _ => h.preview_placement(world),
    }
}

/// The ghosts cleared under their lock.
pub(crate) fn clear_ghosts(h: &mut (impl FormHost + ?Sized), world: &mut World) {
    h.lock_ghosts();
    h.clear_ghosts(world);
    h.unlock_ghosts();
}

/// The gate mode's preview: the wall under the mouse (a picked wall's tile, else the mouse's tile) and its direction.
fn preview_gate(h: &mut impl FormHost, world: &mut World) {
    let picked = h.pick_under_mouse(world);
    let tile = if picked == Picked::Wall { h.picked_tile(world) } else { h.mouse_tile(world) };
    if picked != Picked::Nothing {
        h.release_picked(world);
    }
    let direction = h.gate_direction();
    if let Some(direction) = h.find_gate_wall(tile, direction, world) {
        let direction = h.preview_gate_at_mouse(direction, world);
        h.set_gate_direction(direction);
    } else {
        clear_ghosts(h, world);
    }
}

/// The wall's tiles previewed under the ghosts' lock.
pub(crate) fn preview_wall_tiles(h: &mut (impl FormHost + ?Sized), tiles: &[[i32; 2]], world: &mut World) {
    h.lock_ghosts();
    h.preview_wall(tiles, world);
    h.unlock_ghosts();
}

/// The wall mode's preview: the mouse's tile alone (state 0), or the tiles from the start to it (state 1).
fn preview_wall(h: &mut impl FormHost, world: &mut World) {
    let tile = h.mouse_tile(world);
    let mut end = Ge2DPoint::new(tile[0] as i32 as f32, tile[1] as i32 as f32);
    if h.wall_state() == 0 {
        end = Ge2DPoint::new(end.x + 0.5, end.y + 0.5);
        preview_wall_tiles(h, &[[end.x as i32, end.y as i32]], world);
    }
    if h.wall_state() == 1 {
        end = Ge2DPoint::new(end.x + 0.5, end.y + 0.5);
        let start = h.wall_start();
        let mut tiles = Vec::new();
        Ge2DPoint::new(start[0], start[1]).interpolate_to(end, 1.0, |p| tiles.push([p.x as i32, p.y as i32]));
        preview_wall_tiles(h, &tiles, world);
    }
}

/// `EEUIFMainGame::RefreshStatus` (0x266a3b).
pub(crate) fn refresh_status(h: &mut impl StatusHost, world: &mut World) {
    // the five resources, set when the label's number differs
    for resource in Resource::ALL {
        let value = h.resource(resource, world);
        let label = HudControl::Resource(resource);
        if value != h.label_number(label) {
            h.set_label_number(label, value);
        }
    }
    // the population "%ld/%ld", set when the text differs
    let population = h.population(world);
    let limit = h.population_limit(world);
    h.set_text(format!("{population}/{limit}").as_bytes());
    if h.label_differs(HudControl::Population) {
        h.show_text(HudControl::Population);
    }
    if h.victory_enabled(world) {
        wonder_countdowns(h, world);
    }
    // the clock or the frame rate
    let clock = HudControl::Clock;
    if !h.in_cinematic(world) {
        match h.clock_mode() {
            ClockMode::GameTime => {
                h.set_shown(clock, true);
                h.hold_game_time();
                h.show_text(clock);
            }
            ClockMode::FrameRate => {
                h.set_shown(clock, true);
                h.hold_string(EE_SCREENS_MF_IDS_FPS);
                let mut text = h.text();
                let fps = h.frames_per_second();
                // "%s: %ld" of the (unsigned long) ceiling
                text.extend_from_slice(format!(": {}", um_ceil(fps)).as_bytes());
                h.set_text(&text);
                h.show_text(clock);
            }
            ClockMode::Hidden => h.set_shown(clock, false),
        }
    } else {
        h.set_shown(clock, false);
    }
    // pause, then the game's result
    if h.has_communications() && h.game_paused() && h.has_teams(world) {
        h.hold_string(EE_SCREENS_MF_IDS_GAME_PAUSED);
        h.show_text(HudControl::Result);
        h.set_shown(HudControl::Result, true);
        h.set_muted(true);
    } else {
        let result = h.game_result(world);
        if result != 0 {
            h.set_muted(true);
            h.show_result(result == 1, world);
        } else {
            h.set_shown(HudControl::Result, false);
            if h.muted() {
                h.set_muted(false);
            }
        }
    }
    if h.elapsed() > 2 {
        // The HUD refreshes the minimap every frame.
        #[cfg(test)]
        h.retired(Retired::SetDirty(HudControl::MiniMap));
        h.set_elapsed(0);
    }
    let mask = h.lag_status(world);
    for player in 0..8u32 {
        let icon = HudControl::LagIcon(player);
        let lagging = mask & (1 << player) != 0;
        if lagging {
            h.color_lag_icon(icon, i64::from(player) + 1, world);
        }
        h.set_shown(icon, lagging);
    }
    if h.has_instructions(world) {
        h.set_shown(HudControl::Briefing, true);
    } else {
        h.set_shown(HudControl::Briefing, false);
        h.set_shown(HudControl::BriefingAlert, false);
    }
    let entries = h.log_entries();
    h.set_shown(HudControl::PreviousMessages, entries > 0);
    if !h.cursor_locked() {
        h.update_cursor(world);
    }
}

/// The wonder countdowns: each team's winner and time left, shortest first (a stable sort: `std::sort`'s insertion
/// sort for so few rows); the labels left over hidden.
fn wonder_countdowns(h: &mut impl StatusHost, world: &mut World) {
    let mut rows = h.wonder_countdowns(world);
    rows.sort_by_key(|r| r.1);
    let labels = (0..5).map(HudControl::WonderCountdown);
    for (&(winner, seconds), label) in rows.iter().zip(labels.clone()) {
        h.set_shown(label, true);
        h.color_label(label, winner, world);
        h.hold_wonder_countdown(winner, seconds, world);
        h.show_text(label);
    }
    for unused in labels.skip(rows.len()) {
        h.set_shown(unused, false);
    }
}

/// `EEUIFMainGame::DisplayChatLine` (0x2649a2) of the host's message: the next free chat line (the lines scrolled up
/// when all seven are used), the rest of a long text on further lines (the original's recursion, a loop here).
pub fn display_chat_line(h: &mut impl ChatHost) {
    const LAST: usize = CHAT_LINES - 1;
    loop {
        let line = if !h.line_used(LAST) {
            // below the first used line from the bottom, else the first line
            (0..LAST).rev().find(|&i| h.line_used(i)).map_or(0, |used| used + 1)
        } else {
            // all seven used: the lines from the last free one (or all) scrolled up, the text on the last
            let from = (0..LAST).rev().find(|&i| !h.line_used(i)).unwrap_or(0);
            for i in from..LAST {
                h.copy_next_line(i);
            }
            LAST
        };
        let shown = h.show_on_line(line);
        if shown < h.message_length() {
            h.drop_shown(shown);
        } else {
            return;
        }
    }
}

/// `EEUIFMainGame::ShowInformation` (0x26533e) of the host's dialog message.
pub(crate) fn show_information(h: &mut impl FormHost, world: &mut World) {
    if !h.has_message_text() {
        h.hide_messages(world);
        return;
    }
    h.show_message_text();
    if h.has_message_portrait() {
        if h.message_has_button(world) {
            h.show_message_portrait(world);
        } else {
            h.set_shown(HudControl::DialogPortrait, false);
        }
    }
    if let Some(sound) = h.load_message_sound() {
        // (the original added to the engine's -1 for none)
        let time = h.play_time(sound).unwrap_or(-1).wrapping_add(300);
        let duration = h.message_duration();
        h.scroll_message(time as u32, duration);
    } else {
        let duration = h.message_duration();
        h.scroll_message(duration, 0);
    }
    let [bottom, top] = h.message_bottom_and_top();
    h.move_chat(lrintf(bottom - top + 5.0) as i64, world);
}

// ---- the form's construction and modes: the panel group's select, the tests, the hot keys

/// The volcano's tech (its calamity mode shows a volcano ghost).
pub const EE_SCREENS_MF_TECH_VOLCANO: i64 = 0x3f9;

// the keys (rust/base/lle_enums.h: DirectInput's codes and the three modifiers)
const K_ESCAPE: u16 = 0x01;
const K_BACK: u16 = 0x0e;
const K_TAB: u16 = 0x0f;
const K_Q: u16 = 0x10;
const K_W: u16 = 0x11;
const K_R: u16 = 0x13;
const K_Y: u16 = 0x15;
const K_U: u16 = 0x16;
const K_I: u16 = 0x17;
const K_LBRACKET: u16 = 0x1a;
const K_RBRACKET: u16 = 0x1b;
const K_RETURN: u16 = 0x1c;
const K_A: u16 = 0x1e;
const K_S: u16 = 0x1f;
const K_D: u16 = 0x20;
const K_F: u16 = 0x21;
const K_G: u16 = 0x22;
const K_H: u16 = 0x23;
const K_GRAVE: u16 = 0x29;
const K_BACKSLASH: u16 = 0x2b;
const K_Z: u16 = 0x2c;
const K_X: u16 = 0x2d;
const K_C: u16 = 0x2e;
const K_V: u16 = 0x2f;
const K_B: u16 = 0x30;
const K_N: u16 = 0x31;
const K_M: u16 = 0x32;
const K_COMMA: u16 = 0x33;
const K_PERIOD: u16 = 0x34;
const K_SLASH: u16 = 0x35;
const K_SPACE: u16 = 0x39;
const K_F1: u16 = 0x3b;
const K_F2: u16 = 0x3c;
const K_F3: u16 = 0x3d;
const K_F4: u16 = 0x3e;
const K_F5: u16 = 0x3f;
const K_F10: u16 = 0x44;
const K_SUBTRACT: u16 = 0x4a;
const K_ADD: u16 = 0x4e;
const K_F11: u16 = 0x57;
const K_NUMPAD_ENTER: u16 = 0x9c;
const K_UP: u16 = 0xc8;
const K_PRIOR: u16 = 0xc9;
const K_LEFT: u16 = 0xcb;
const K_RIGHT: u16 = 0xcd;
const K_DOWN: u16 = 0xd0;
const K_DELETE: u16 = 0xd3;
const K_CONTROL: u16 = 0xe0;
const K_SHIFT: u16 = 0xe1;
const K_ALT: u16 = 0xe2;
const K_NONE: u16 = 0x7fff;

// the unit types of the selection hot keys (EEUnitClassIDs.h)
const T_CITIZEN: i32 = ee_data::known::unit::CITIZEN;
const T_BARRACKS: i32 = ee_data::known::unit::B_BARRACKS;
const T_TOWN_CENTER: i32 = ee_data::known::unit::B_TOWN_CENTER;
const T_TEMPLE: i32 = ee_data::known::unit::B_TEMPLE;
const T_SETTLEMENT: i32 = ee_data::known::unit::B_SETTLEMENT;
const T_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
const T_ARCHERY_RANGE: i32 = ee_data::known::unit::B_ARCHERY_RANGE;
const T_UNIVERSITY: i32 = ee_data::known::unit::B_UNIVERSITY;
const T_HOSPITAL: i32 = ee_data::known::unit::B_HOSPITAL;
const T_SIEGE_FACTORY: i32 = ee_data::known::unit::B_SIEGE_FACTORY;
const T_STABLE: i32 = ee_data::known::unit::B_STABLE;
const T_NAVY_YARD: i32 = ee_data::known::unit::B_NAVY_YARD;
const T_AIRPORT: i32 = ee_data::known::unit::B_AIRPORT;
const T_MISSILE_BASE: i32 = ee_data::known::unit::X_MISSILE_BASE;
const T_TANK_FACTORY: i32 = ee_data::known::unit::B_TANK_FACTORY;
const T_CYBER_FACTORY: i32 = ee_data::known::unit::B_CYBER_FACTORY;
const T_CYBER_LABORATORY: i32 = ee_data::known::unit::B_CYBER_LABORATORY;
const T_CP_MISSILE_BASE: i32 = ee_data::known::unit::CP_MISSILE_BASE;
const T_PRIEST_TOWER: i32 = ee_data::known::unit::B_PRIEST_TOWER;
const T_MARKET_CP: i32 = ee_data::known::unit::B_MARKET_CP;

/// One hot key of the form: the key, its three modifiers, its four events (just pressed, pressed, just unpressed,
/// double pressed) and whether it always fires (group 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FormHotKey {
    pub key: u16,
    pub modifiers: [u16; 3],
    pub events: [Option<ScreenEvent>; 4],
    pub always: bool,
}

/// The main game form's hot keys in the constructor's order: the ten control groups' four keys each, then the rest.
pub(crate) fn hot_keys() -> Vec<FormHotKey> {
    use ScrollDirection::*;
    let key = |key: u16, m1: u16, m2: u16, events: [Option<ScreenEvent>; 4], always: bool| FormHotKey {
        key,
        modifiers: [m1, m2, K_NONE],
        events,
        always,
    };
    let press = |k: u16, m: u16, event: ScreenEvent| key(k, m, K_NONE, [Some(event), None, None, None], false);
    let held =
        |k: u16, event: CameraEvent| key(k, K_NONE, K_NONE, [None, Some(ScreenEvent::Camera(event)), None, None], true);
    let select = |t: i32, workers: bool, military: bool, all: bool| {
        ScreenEvent::Shortcut(Shortcut::units(t, workers, military, all))
    };
    let game = ScreenEvent::Game;
    let mut out = Vec::new();
    for i in 0..10u16 {
        let group = |action| ScreenEvent::Shortcut(Shortcut::Group { action, group: i as u8 });
        let add = group(GroupAction::Select { add: true });
        out.push(key(
            i + 2,
            K_NONE,
            K_NONE,
            [Some(group(GroupAction::Select { add: false })), None, None, Some(add)],
            false,
        ));
        out.push(press(i + 2, K_SHIFT, group(GroupAction::AddSelection)));
        out.push(press(i + 2, K_CONTROL, group(GroupAction::Create)));
        out.push(press(i + 2, K_ALT, add));
    }
    out.push(press(K_S, K_ALT, game(MainGameEvent::Behavior(Behavior::Scout))));
    out.push(press(K_D, K_ALT, game(MainGameEvent::Behavior(Behavior::StandGround))));
    out.push(press(K_G, K_ALT, game(MainGameEvent::Behavior(Behavior::Guard))));
    out.push(press(K_A, K_ALT, game(MainGameEvent::Behavior(Behavior::Aggressive))));
    let aircraft = [K_B, K_A, K_F, K_D, K_S, K_W];
    for (k, kind) in aircraft.into_iter().zip(Aircraft::ALL) {
        out.push(press(k, K_NONE, ScreenEvent::Shortcut(Shortcut::Aircraft(kind))));
    }
    out.push(key(K_PRIOR, K_NONE, K_NONE, [Some(game(MainGameEvent::PreviousMessages)), None, None, None], true));
    for (k, kind) in aircraft.into_iter().zip(Aircraft::ALL) {
        out.push(press(k, K_SHIFT, ScreenEvent::Shortcut(Shortcut::Aircraft(kind))));
    }
    out.push(held(K_UP, CameraEvent::Scroll(Up)));
    out.push(held(K_DOWN, CameraEvent::Scroll(Down)));
    out.push(held(K_LEFT, CameraEvent::Scroll(Left)));
    out.push(held(K_RIGHT, CameraEvent::Scroll(Right)));
    out.push(key(
        K_SHIFT,
        K_NONE,
        K_NONE,
        [Some(game(MainGameEvent::Shift(true))), None, Some(game(MainGameEvent::Shift(false))), None],
        true,
    ));
    out.push(press(K_DELETE, K_NONE, game(MainGameEvent::Kill { all: false })));
    out.push(press(K_DELETE, K_SHIFT, game(MainGameEvent::Kill { all: true })));
    // New: Backspace deletes too (a Mac keyboard's "delete" key is Backspace; it has no forward Delete key)
    out.push(press(K_BACK, K_NONE, game(MainGameEvent::Kill { all: false })));
    out.push(press(K_BACK, K_SHIFT, game(MainGameEvent::Kill { all: true })));
    out.push(press(K_ADD, K_NONE, game(MainGameEvent::Speed { faster: true })));
    out.push(press(K_SUBTRACT, K_NONE, game(MainGameEvent::Speed { faster: false })));
    out.push(press(K_ESCAPE, K_NONE, game(MainGameEvent::Escape)));
    out.push(press(K_RETURN, K_NONE, game(MainGameEvent::Chat)));
    out.push(press(K_NUMPAD_ENTER, K_NONE, game(MainGameEvent::Chat)));
    out.push(held(K_RBRACKET, CameraEvent::Zoom { out: false }));
    out.push(held(K_LBRACKET, CameraEvent::Zoom { out: true }));
    out.push(press(K_COMMA, K_NONE, select(0, false, true, false)));
    out.push(press(K_COMMA, K_SHIFT, select(0, false, true, false)));
    out.push(press(K_COMMA, K_CONTROL, select(0, false, true, true)));
    out.push(key(
        K_GRAVE,
        K_NONE,
        K_NONE,
        [Some(CameraEvent::Freeze(true)), Some(CameraEvent::Rotate), Some(CameraEvent::Freeze(false)), None]
            .map(|event| event.map(ScreenEvent::Camera)),
        true,
    ));
    out.push(press(K_PERIOD, K_NONE, game(MainGameEvent::Follow)));
    let building = |k: u16, t: i32| press(k, K_CONTROL, select(t, false, false, false));
    out.push(building(K_A, T_ARCHERY_RANGE));
    out.push(building(K_B, T_BARRACKS));
    out.push(building(K_C, T_SIEGE_FACTORY));
    out.push(press(K_F, K_ALT, game(MainGameEvent::Flare)));
    out.push(building(K_F, T_TANK_FACTORY));
    out.push(building(K_G, T_GRANARY));
    out.push(press(K_H, K_NONE, select(T_TOWN_CENTER, false, false, false)));
    out.push(building(K_I, T_MISSILE_BASE));
    out.push(building(K_N, T_SETTLEMENT));
    out.push(building(K_Q, T_AIRPORT));
    out.push(building(K_R, T_CYBER_FACTORY));
    out.push(building(K_S, T_STABLE));
    out.push(building(K_V, T_NAVY_YARD));
    out.push(building(K_X, T_CYBER_LABORATORY));
    out.push(building(K_Y, T_TEMPLE));
    out.push(key(
        K_Z,
        K_CONTROL,
        K_ALT,
        [Some(game(MainGameEvent::Attack { allies: false })), None, None, None],
        false,
    ));
    out.push(key(
        K_Z,
        K_CONTROL,
        K_SHIFT,
        [Some(game(MainGameEvent::Attack { allies: true })), None, None, None],
        false,
    ));
    out.push(press(K_TAB, K_NONE, select(T_CITIZEN, true, false, false)));
    out.push(press(K_TAB, K_SHIFT, select(T_CITIZEN, true, false, false)));
    out.push(press(K_TAB, K_CONTROL, select(T_CITIZEN, true, false, true)));
    out.push(press(K_SPACE, K_NONE, ScreenEvent::Shortcut(Shortcut::PlayerEvent)));
    out.push(press(K_F1, K_NONE, game(MainGameEvent::EnterEditor)));
    out.push(press(K_F2, K_NONE, game(MainGameEvent::Perspective)));
    out.push(press(K_F3, K_NONE, game(MainGameEvent::Pause)));
    out.push(building(K_BACKSLASH, T_CP_MISSILE_BASE));
    out.push(building(K_SLASH, T_PRIEST_TOWER));
    out.push(building(K_M, T_MARKET_CP));
    out.push(building(K_U, T_UNIVERSITY));
    out.push(building(K_Z, T_HOSPITAL));
    out.push(press(K_F4, K_NONE, game(MainGameEvent::QuickSave)));
    out.push(press(K_F4, K_SHIFT, game(MainGameEvent::QuickLoad(QuickSave::Last))));
    out.push(press(K_F4, K_CONTROL, game(MainGameEvent::QuickLoad(QuickSave::Auto))));
    out.push(press(K_F5, K_NONE, game(MainGameEvent::ToggleHidden)));
    out.push(key(K_F10, K_NONE, K_NONE, [None, None, Some(game(MainGameEvent::Options)), None], false));
    out.push(press(K_F11, K_NONE, game(MainGameEvent::ToggleClock)));
    out
}

/// `EEUIFMainGame`'s constructor (0x262e73) after `UIForm`'s: the error lock, the flags, the six panel groups, the
/// unit hack, the 200 ms poll, the mouse actions, the entity groups, every mode's mouse and keyboard test, the wheel
/// zoom and grab scroll, the hot keys. It reads no control (the form's controls are made after it).
pub(crate) fn construct(h: &mut impl FormHost, world: &mut World) {
    #[cfg(test)]
    h.retired(Retired::CreateErrorLock);
    h.set_info_blinking(false);
    h.set_button_blinking(false);
    h.set_tooltip_shadow(false);
    h.set_cursor_locked(false);
    h.set_ui_state_field(MouseMode::Normal);
    h.clear_entity_group();
    h.set_main_panel(MainPanel::Unit);
    for index in 0..6 {
        h.create_group(index);
    }
    h.create_unit_hack(world);
    h.set_elapsed(0);
    h.start_poll(200);
    let [width, height] = h.game_size();
    h.create_scroll([0.0, 0.0, width as f32 - 1.0, height as f32 - 1.0]);
    for action in [FormAction::MouseClick, FormAction::Lasso, FormAction::Build, FormAction::Calamity] {
        h.create_action(action);
    }
    h.set_media_id(-1);
    #[cfg(test)]
    h.retired(Retired::ClearEntityGroupSet);
    #[cfg(test)]
    h.retired(Retired::ClearLogChanged);
    h.set_clock_mode(ClockMode::Hidden);
    h.enable_entity_group(ControlGroup::Always, true);
    set_entity_group(h, ControlGroup::Unit, world);
    h.enable_entity_group(ControlGroup::Behaviors, false);
    h.enable_entity_group(ControlGroup::Formations, false);
    // Only the recorded constructor trace fills the mode tables and registers toolkit mouse events.
    #[cfg(test)]
    {
        h.retired(Retired::ModeTables);
        h.retired(Retired::WheelZoom);
        h.retired(Retired::GrabScroll);
    }
    for key in hot_keys() {
        h.add_hot_key(&key);
    }
    set_hot_key_mode(h, HotKeyMode::First);
    h.set_b5f0(false);
    h.set_refresh_group_wanted(true);
}

/// `EEUIFMainGame::SetHotKeyMode` (0x2668a0): group 2 always, groups 0 and 1 by the mode.
pub(crate) fn set_hot_key_mode(h: &mut impl FormHost, mode: HotKeyMode) {
    h.set_hot_key_mode_field(mode);
    h.enable_hot_keys(2, true);
    let (first, second) = match h.hot_key_mode() {
        HotKeyMode::First => (true, false),
        HotKeyMode::Second => (false, true),
        HotKeyMode::Both => (true, true),
    };
    h.enable_hot_keys(0, first);
    h.enable_hot_keys(1, second);
}

/// `EEUIFMainGame::SetUIState` (0x2668ee): the ghosts cleared, the manager's update forced, the JIT manufacturing
/// updated, a wall or gate placement ended, the new mode.
pub(crate) fn set_ui_state(h: &mut impl FormHost, mode: MouseMode, world: &mut World) {
    clear_ghosts(h, world);
    h.force_ui_update();
    h.update_jit();
    match h.ui_state() {
        MouseMode::Wall => h.end_wall(world),
        MouseMode::Gate => h.end_gate(world),
        _ => {}
    }
    h.set_ui_state_field(mode);
}

/// `EEUIFMainGame::SetEntityGroup` (0x2655da): the old entity group off (once one was set), the new one on, the
/// current panel group selected, mode 0, the bottom panel redrawn.
pub(crate) fn set_entity_group(h: &mut impl FormHost, group: ControlGroup, world: &mut World) {
    if let Some(old) = h.entity_group() {
        h.enable_entity_group(old, false);
    }
    h.enable_entity_group(group, true);
    h.set_entity_group_field(group);
    h.select_group(world);
    set_ui_state(h, MouseMode::Normal, world);
    #[cfg(test)]
    {
        h.retired(Retired::DamageBottomPanel);
        h.retired(Retired::SetAllControlsDirty);
    }
}

/// `EEUIFMainGame::BuildUnit` (0x266384): the build mode for a unit's tech when the player can produce it (a click,
/// the tech, mode 1, the building's ghost at the mouse), else the refusal's sound and its text in the chat log.
pub(crate) fn build_unit(h: &mut impl FormHost, unit: i64, tech: i64, world: &mut World) {
    let node = h.hold_node(tech, world);
    let unit = h.hold_unit(unit, world);
    if unit != HeldUnit::Complex || !node {
        return;
    }
    if h.can_produce(tech, world) {
        h.play_sound(EESoundID::kSoundButton1);
        h.set_build_technology(tech);
        set_ui_state(h, MouseMode::Build, world);
        h.ghost_of_node(world);
    } else {
        h.play_sound(EESoundID::kSoundButton2);
        h.log_held_text();
    }
}

/// The tech's node is held and has a unit class.
fn hold_node_with_class(h: &mut impl FormHost, tech: i64, world: &mut World) -> bool {
    let node = h.hold_node(tech, world);
    h.node_has_class(world) && node
}

/// `EEUIFMainGame::StartGate` (0x2664b4): the gate placement (mode 0xb) of a tech whose node has a unit class.
pub(crate) fn start_gate(h: &mut impl FormHost, tech: i64, world: &mut World) {
    if !hold_node_with_class(h, tech, world) {
        return;
    }
    h.set_build_technology(tech);
    h.begin_gate(tech, world);
    set_ui_state(h, MouseMode::Gate, world);
    h.play_sound(EESoundID::kSoundButton1);
}

/// `EEUIFMainGame::StartWall` (0x266594): the wall placement (mode 6) of a tech whose node has a unit class.
pub(crate) fn start_wall(h: &mut impl FormHost, tech: i64, world: &mut World) {
    if !hold_node_with_class(h, tech, world) {
        return;
    }
    h.set_build_technology(tech);
    h.begin_wall(tech, world);
    set_ui_state(h, MouseMode::Wall, world);
    h.play_sound(EESoundID::kSoundButton1);
}

/// `EEUIFMainGame::StartCalamity` (0x26662d): a tech's calamity with the selection's first unit as its caster, cast
/// at once at the mouse when it targets nothing, else the calamity mode (5) with the cancel
/// button (and the volcano's ghost).
pub(crate) fn start_calamity(h: &mut impl FormHost, tech: i64, world: &mut World) {
    let node = h.hold_node(tech, world);
    if !h.hold_caster(world) || !node {
        return;
    }
    let calamity = h.node_calamity(world);
    if calamity <= 0 || !h.hold_calamity(calamity, world) {
        return;
    }
    if h.set_calamity(tech, world) == Some(TargetKind::Global) {
        h.cast_calamity(world);
        return;
    }
    set_ui_state(h, MouseMode::Calamity, world);
    h.set_shown(HudControl::CancelMode, true);
    if tech == EE_SCREENS_MF_TECH_VOLCANO {
        h.ghost_of_calamity(world);
    }
    h.refresh_main_form();
}

/// `EEUIFMainGame::StartFlare` (0x26679a) and `StartPatrol` (0x26681d): the convert or the heal mode (whatever the
/// original's names say) when units are selected.
pub(crate) fn start_targeting(h: &mut impl FormHost, mode: MouseMode, world: &mut World) {
    if h.selected_count(world) == 0 {
        return;
    }
    set_ui_state(h, mode, world);
    h.play_sound(EESoundID::kSoundButton1);
    h.set_shown(HudControl::CancelMode, true);
    h.refresh_main_form();
}

// ---- the form's members (round 28): Activate, Deactivate, Open, Close, DrawPolygons, UpdateBackgroundMedia,
// ShowAllBackgrounds, HideAllBackgrounds, HideMessages, SetPauseText, Pause/ResumeInformation, SetChatTop,
// RefreshSavedGroups, UpdateIconBar

/// Work requested by the UI thread, a form callback or the graphics worker.
/// Each request carries only the data its handler needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HudUpdate {
    BackgroundMedia { only_if_visible: bool },
    BackgroundVisibility(bool),
    HideMessages,
    PauseText { victory: bool },
    PauseInformation(bool),
    ChatTop(i64),
    IconBar,
}

impl HudUpdate {
    pub(crate) fn apply(self, host: &mut impl FormHost, world: &mut World) {
        match self {
            Self::BackgroundMedia { only_if_visible } => update_background_media(host, only_if_visible, world),
            Self::BackgroundVisibility(true) => show_all_backgrounds(host),
            Self::BackgroundVisibility(false) => hide_all_backgrounds(host),
            Self::HideMessages => hide_messages(host),
            Self::PauseText { victory } => set_pause_text(host, victory),
            Self::PauseInformation(paused) => pause_information(host, paused),
            Self::ChatTop(top) => set_chat_top(host, top),
            Self::IconBar => host.update_icon_bar(world),
        }
    }
}

/// `IDS_YOU_ARE_VICTORIOUS`, `IDS_YOU_HAVE_BEEN_DEFEATED`.
pub const EE_SCREENS_MF_IDS_VICTORIOUS: i64 = 30401;
pub const EE_SCREENS_MF_IDS_DEFEATED: i64 = 30402;
/// The form's default background media (`mMediaID` when none), the carbon one.
pub const EE_SCREENS_MF_MEDIA_CARBON: i32 = 0x377;

/// The game window's size as the original's floats.
fn window_size(h: &mut impl FormHost) -> (f32, f32) {
    let [width, height] = h.window_size();
    (width as f32, height as f32)
}

/// `EEUIFMainGame::Activate` (0x2648d4): the mouse freed, the scroll edges the window less a pixel, the base's
/// activation, a game paused only by leaving the form resumed (by its server), the cursor unlocked, the saved
/// groups refreshed.
pub(crate) fn activate(h: &mut impl FormHost, world: &mut World) {
    h.freeze_mouse(false);
    let (width, height) = window_size(h);
    h.set_scroll_edges([0.0, 0.0, width - 1.0, height - 1.0]);
    h.base_activate();
    if !h.user_paused(world) && h.game_paused() && h.is_server() {
        h.unpause();
    }
    h.set_cursor_locked(false);
    refresh_saved_groups(h, world);
}

/// `EEUIFMainGame::Deactivate` (0x264d40): the mouse freed and reset (no shift mode, the first pointer, the
/// window's bounds), the cursor locked, mode 0, the base's deactivation.
pub(crate) fn deactivate(h: &mut impl FormHost, world: &mut World) {
    h.freeze_mouse(false);
    let (width, height) = window_size(h);
    h.reset_mouse([0.0, 0.0, width, height]);
    h.set_cursor_locked(true);
    set_ui_state(h, MouseMode::Normal, world);
    h.base_deactivate();
}

/// `EEUIFMainGame::Open` (0x266038): the sound's latency and volume, the mouse centred, the base's opening, an empty
/// error log, the cancel button's event, the two blinkings, the unit hack's list, the main panel, the backgrounds'
/// media, the mini map, entity groups 1 and 3, the epoch's title, the unit panel's background, the graphics posted
/// and faded in, the main form's unit panels off.
pub(crate) fn open(h: &mut impl FormHost, world: &mut World) {
    h.set_sound_latency(100);
    h.apply_master_volume();
    let [width, height] = h.window_size();
    h.place_mouse([(width / 2) as f32, (height / 2) as f32]);
    h.base_open();
    #[cfg(test)]
    {
        for _ in 0..EE_SCREENS_MF_ERROR_LINES {
            h.retired(Retired::AppendLogLine);
        }
        // Both releases are bound by the HUD's action_for_control_click.
        h.retired(Retired::CancelEvent);
    }
    let button = h.button_blinking();
    h.blink_civ_builder_button(button, world);
    let info = h.info_blinking();
    h.blink_briefing(info);
    h.fill_unit_hack();
    h.open_main_group(world);
    update_background_media(h, false, world);
    h.set_shown(HudControl::MiniMap, true);
    h.set_main_panel(MainPanel::Unit);
    set_entity_group(h, ControlGroup::Unit, world);
    h.enable_entity_group(ControlGroup::Messages, true);
    if h.has_player(world) && h.has_technologies(world) {
        h.hold_epoch_title(world);
    } else {
        h.set_text(b"");
    }
    h.show_title();
    h.clear_main_group_kind();
    h.fade_in();
    unit_panels_off(h);
}

/// The main game form's two unit menus closed (`gUIManager->GetMainGameForm()`'s).
pub(crate) fn unit_panels_off(h: &mut impl FormHost) {
    for menu in UnitMenu::ALL {
        h.enable_main_entity_group(menu.controls(), false);
        h.show_main_background(menu.background(), false);
    }
}

/// `EEUIFMainGame::Close` (0x264cf1): the messages hidden, the UI's render object back to the graphics thread, the
/// backgrounds' media unloaded, the sound's latency 200, the base's closing.
pub(crate) fn close(h: &mut impl FormHost, world: &mut World) {
    hide_messages(h);
    h.post_ui_render_object();
    update_background_media(h, false, world);
    h.set_sound_latency(200);
    h.base_close();
}

/// `EEUIFMainGame::UpdateBackgroundMedia` (0x264b4b): with a player whose tech tree exists (and the form visible
/// when asked), the backgrounds take the epoch's media (the carbon one when carbon is used): textures 8 on 0x67..0x6a
/// and 0x64, 4 on 0x6b..0x7c, the old media unloaded once the new one loaded, the whole window redrawn when the form
/// is current; otherwise the old media unloaded and none kept.
pub(crate) fn update_background_media(h: &mut impl FormHost, only_if_visible: bool, world: &mut World) {
    let old = h.hold_old_media();
    if h.has_player(world) && h.has_technologies(world) && (!only_if_visible || h.is_visible()) {
        let mut media = h.player_media(world);
        h.set_media_id(media);
        if h.uses_carbon(world) {
            media = EE_SCREENS_MF_MEDIA_CARBON;
            h.set_media_id(media);
        }
        if h.hold_media(media) {
            h.load_media();
            if old {
                h.unload_old_media();
            }
        }
        if h.is_current() {
            #[cfg(test)]
            {
                h.retired(Retired::SetAllControlsDirty);
                h.retired(Retired::DamageWindow);
            }
        }
    } else {
        if old {
            h.unload_old_media();
        }
        h.set_media_id(-1);
    }
}

/// `EEUIFMainGame::ShowAllBackgrounds` (0x26568e): the backgrounds 0x67..0x7c but 0x6b and the unit panels'
/// (0x6f..0x71), then 0x65, 0x90, 0x8f, 0x91 shown, the standing and the unit's controls on, everything redrawn.
pub(crate) fn show_all_backgrounds(h: &mut impl FormHost) {
    for id in 0x67..0x7d {
        if id != 0x6b && !(0x6f..=0x71).contains(&id) {
            h.show_background(id, true);
        }
    }
    for id in [0x65, 0x90, 0x8f, 0x91] {
        h.show_background(id, true);
    }
    for group in [ControlGroup::Always, ControlGroup::Unit] {
        h.enable_entity_group(group, true);
    }
    #[cfg(test)]
    h.retired(Retired::RedrawAll);
}

/// `EEUIFMainGame::HideAllBackgrounds` (0x266960): the backgrounds 0x67..0x7c, then 0x64, 0x65, 0x90, 0x8f, 0x91
/// hidden, the standing, the unit's and the statistics' controls off.
pub(crate) fn hide_all_backgrounds(h: &mut impl FormHost) {
    for id in (0x67..0x7d).chain([0x64, 0x65, 0x90, 0x8f, 0x91]) {
        h.show_background(id, false);
    }
    for group in [ControlGroup::Always, ControlGroup::Unit, ControlGroup::Statistics] {
        h.enable_entity_group(group, false);
    }
}

/// `EEUIFMainGame::HideMessages` (0x2669e8): the information's scrolling text stopped and hidden (without one, the
/// physics told to show the dialog message), its portrait hidden, the chat lines back up.
pub(crate) fn hide_messages(h: &mut impl FormHost) {
    if h.has_message_text() {
        h.stop_message();
        h.set_shown(HudControl::DialogMessage, false);
    } else {
        h.post_show_dialog();
    }
    if h.has_message_portrait() {
        h.set_shown(HudControl::DialogPortrait, false);
    }
    set_chat_top(h, 0);
}

/// `EEUIFMainGame::SetPauseText` (0x26572f): the win/lose label shows the victory (true) or defeat text.
pub(crate) fn set_pause_text(h: &mut impl FormHost, victory: bool) {
    h.hold_string(if victory { EE_SCREENS_MF_IDS_VICTORIOUS } else { EE_SCREENS_MF_IDS_DEFEATED });
    h.show_text(HudControl::Result);
    h.set_shown(HudControl::Result, true);
}

/// `EEUIFMainGame::PauseInformation` (0x2662d7, `pause`) and `ResumeInformation` (0x266367): the information's
/// scrolling text, when shown.
pub(crate) fn pause_information(h: &mut impl FormHost, pause: bool) {
    if h.has_message_text() && h.message_shown() {
        h.pause_message(pause);
    }
}

/// `EEUIFMainGame::SetChatTop` (0x26676e): how far the chat lines are moved.
pub(crate) fn set_chat_top(h: &mut impl FormHost, top: i64) {
    h.set_chat_offset(top);
}

/// `EEUIFMainGame::RefreshSavedGroups` (0x26716e): the ten saved-group buttons.
pub(crate) fn refresh_saved_groups(h: &mut impl FormHost, world: &mut World) {
    for group in 0..10 {
        h.refresh_saved_group(group, world);
    }
}

#[cfg(test)]
pub(crate) mod golden;
#[cfg(test)]
mod tests;
