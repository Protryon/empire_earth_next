//! The civilization builder whole: the original `EECivilizationBuilder.cpp` (the builder forms' helpers, the
//! civilization timer, the upgrade moves) and the builder's half of `EECBCivilizationFiles.cpp` (its state, the
//! saved civilization files' writing, the load into the builder, its open and close, its buy, return, delete and
//! accept), with the edited civilization ([`crate::civ_edit`], the original `EECBEditableCivilization` and
//! `EECBCivilizationCreator`) and the upgrade list box's logic ([`crate::civ_list`], `EECBUIListBox`), over the
//! builder's forms ([`CivBuilderForms`]) and three layers of host calls: the civilization tables and the language
//! ([`CivCatalog`]), the game, its sounds and the saved file ([`CivGame`]), and the screen stack ([`CbHost`]).
//!
//! The forms: 7 the builder (203 the available upgrades, 204 the bought ones, 196 the name, 206 the points spent,
//! 209/210 the points left, 448 accept), 15 the name dialog (410 the name), 16 save (420 the files, 562 the name),
//! 17 load (425 the files), 35 the predefined civilizations' choice. A civilization file is the keyed text when
//! every upgrade has a key, else the legacy binary form ([`legacy_file`]); `EELoadCivilization`, the AI's and the
//! campaign's `EEApplyCivilizationFile` stays C++ (the simulation's; the server's upgrade request is gamecpp message.rs').

use std::num::NonZeroU32;
use std::sync::Arc;

use ee_sim::tech::civ_file::Civilization;

use crate::civilization::civ_builder::{BuilderButton, CivBuilderHost, NoFile};
use crate::civilization::civ_builder_model::{CivBuilderForms, FileDialog, UpgradeList};
use crate::civilization::civ_edit::Editable;
use crate::civilization::civ_list::{self, SelectedUpgrade};
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::CivSource;

// the forms and controls
pub(crate) const FORM_BUILDER: i64 = 7;
pub(crate) const FORM_NAME: i64 = 15;
pub(crate) const FORM_SAVE: i64 = 16;
pub(crate) const FORM_LOAD: i64 = 17;
pub(crate) const FORM_CHOICE: i64 = 35;
pub(crate) const CTL_NAME_TITLE: i64 = 0xc4;
pub(crate) const CTL_POINTS_LEFT_LABEL: i64 = 0xd1;
pub(crate) const CTL_POINTS_LEFT: i64 = 0xd2;
pub(crate) const CTL_POINTS_SPENT: i64 = 0xce;
pub(crate) const CTL_ACCEPT: i64 = 0x1c0;
pub(crate) const CTL_NEW_NAME: i64 = 0x19a;
pub(crate) const CTL_SAVE_LIST: i64 = 0x1a4;
pub(crate) const CTL_LOAD_LIST: i64 = 0x1a9;
pub(crate) const CTL_SAVE_NAME: i64 = 0x232;
pub(crate) const LIST_AVAILABLE: i64 = 0xcb;
pub(crate) const LIST_BOUGHT: i64 = 0xcc;
pub(crate) const ERROR_FAILED: i32 = 3;
const ERROR_NOT_ALLOWED: i32 = 0xd;
const ERROR_INVALID_NAME: i32 = 9;

// the language's strings (include/ee/EEStringIDs.h; the tests check them)
pub(crate) const IDS_CIVILIZATION_NAME: i32 = 7064;
pub(crate) const IDS_ERROR_DELETING_FILE: i32 = 10048;
pub(crate) const IDS_ERROR_CREATING_FILE: i32 = 10049;
pub(crate) const IDS_ERROR_SAVING_FILE: i32 = 10050;
pub(crate) const IDS_INVALID_FILE_NAME: i32 = 10068;
pub(crate) const IDS_DEFAULT_CIVILIZATION: i32 = 29780;
pub(crate) const IDS_CIVILIZATION_WITH_THAT_NAME_EXISTS_OVERWRITE: i32 = 29781;
pub(crate) const IDS_ARE_YOU_SURE_YOU_WANT_TO_DELETE: i32 = 29782;
pub(crate) const IDS_YOU_CANT_LOAD_CIVILIZATION_AFTER: i32 = 29784;
pub(crate) const IDS_YOU_HAVE_NOT_SPENT_ALL: i32 = 29795;
pub(crate) const IDS_CUSTOM_CIVILIZATION: i32 = 30492;
pub(crate) const IDS_SPECIAL_POWERS: i32 = 32850;

/// The events this module's code gives the forms (`EEScreenEvent` codes, `civ_builder.rs`).
const EVENT_BUTTONS: i64 = crate::civilization::civ_builder::EE_SCREENS_CB_BUTTONS as i64;
const EVENT_CLEAN_UP: i64 = crate::civilization::civ_builder::EE_SCREENS_CB_CLEAN_UP as i64;

/// A string of the language: the text even when `GetString` fails (what the lookup left).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LangString {
    pub error: i32,
    pub text: Vec<u8>,
}

impl LangString {
    /// The text when the language has it.
    pub fn found(self) -> Option<Vec<u8>> {
        (self.error == 0).then_some(self.text)
    }
}

/// An upgrade's level (`LookupLevel`): its value and its bonus.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelValues {
    pub value: f32,
    pub bonus: f32,
}

/// The civilization tables and the language, as the upgrade lists read them.
pub trait CivCatalog {
    /// The edited civilization, whose costs an upgrade's line shows. Each reader keeps the edit it started with, even
    /// when another callback closes the form or opens a new edit.
    fn edited(&mut self) -> Option<Arc<Editable>> {
        None
    }
    /// `gResource->GetString`.
    fn string(&mut self, id: i32) -> LangString;
    /// The value as `IDS_FORMAT_PERCENT_6_2G` prints it.
    fn percent(&mut self, value: f32) -> Vec<u8>;
    /// `gCivilizationManager.LookupLevel`.
    fn level(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> Option<LevelValues>;
    /// `GetExtraCost`: the category's cost for each upgrade of it already picked.
    fn extra_cost(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> i32;
    /// `GetBaseCost`: the upgrade's own cost.
    fn base_cost(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> i32;
    /// `GetCategoryNameID`.
    fn category_name_id(&mut self, category: u32, sim_world: &ee_sim::World) -> Option<i32>;
    /// `EECivilizationManager::LevelNameID`.
    fn level_name_id(&mut self, level: u32, sim_world: &ee_sim::World) -> i32;
    /// Every upgrade (`gCivilizationManager.GetUpgrades()`).
    fn upgrades(&mut self, sim_world: &ee_sim::World) -> Vec<u32>;
    /// The upgrades the civilization `civ` owns (`GetPurchasedUpgrades`).
    fn purchased_upgrades(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<u32>;
}

/// The builder's two sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuilderSound {
    /// `sounds\button1.wav`: an upgrade bought or returned.
    Moved,
    /// `sounds\button2.wav`: an upgrade that is not affordable.
    Refused,
}

/// The builder's questions, by what their Yes does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivQuestion {
    /// The file written over the existing one.
    Overwrite,
    /// The dialog's selected file deleted.
    Delete,
    /// The changes accepted with points left.
    Accept,
}

impl CivQuestion {
    /// Its number in a dialog's answer (`Question::Civilization`).
    pub(crate) const fn code(self) -> u32 {
        match self {
            CivQuestion::Overwrite => 0,
            CivQuestion::Delete => 1,
            CivQuestion::Accept => 2,
        }
    }

    pub(crate) const fn from_code(code: i64) -> Self {
        match code {
            0 => CivQuestion::Overwrite,
            1 => CivQuestion::Delete,
            _ => CivQuestion::Accept,
        }
    }
}

/// The main game form's controls that call the player to the builder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainControl {
    BuilderButton,
    LargeAlert,
}

/// How the saved civilization's file opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccess {
    Read,
    Write,
}

/// The game around the builder: the edited civilization's record, the current player, the sounds, the messages, the
/// main form's buttons and the civilization file being saved (the original's file spec 0x565518). A file call
/// answers its result code, 0 for success.
pub trait CivGame: CivCatalog {
    /// The message that a file name is reserved, when a premade civilization's file has it (`PlatStrICmp`).
    fn reserved_name_message(&mut self, file: &[u8], sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// `UpgradeKey`.
    fn upgrade_key(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// The text as a quoted YAML scalar (`EEDataText::QuoteText`).
    fn quote(&mut self, text: &[u8]) -> Vec<u8>;

    fn available_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32;
    fn max_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32;
    fn is_unchanged(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> bool;
    fn civilization_name(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<u8>;
    /// `EEMCivUpgradesRequested`: to the server in a multiplayer session, else executed at once.
    fn request_upgrades(&mut self, player: u8, name: &[u8], upgrades: &[u32], sim_world: &mut ee_sim::World);

    fn is_multiplayer(&mut self) -> bool;
    /// The current player's `mGameResult`.
    fn game_result(&mut self, sim_world: &ee_sim::World) -> i32;
    /// `gWorld.PauseGame()` -> its result.
    fn pause(&mut self) -> i32;
    fn unpause(&mut self);
    /// The current player's civilization, `None` without a current player.
    fn player_civilization(&mut self, sim_world: &ee_sim::World) -> Option<CivSource>;
    /// `gWorld.mCurrentPlayer`.
    fn player_id(&mut self, sim_world: &ee_sim::World) -> u8;
    /// The current player's `mCivilizationChosen` and `mCivilizationLocked`.
    fn civilization_chosen(&mut self, sim_world: &ee_sim::World) -> bool;
    fn civilization_locked(&mut self, sim_world: &ee_sim::World) -> bool;
    fn set_civilization_chosen(&mut self, sim_world: &mut ee_sim::World);
    fn set_civilization_locked(&mut self, sim_world: &mut ee_sim::World);
    /// `gWorld.mGameOptions.CanBuyCivilization()`.
    fn can_buy_civilization(&mut self, sim_world: &ee_sim::World) -> bool;
    /// `GetCampaignMapName`.
    fn campaign_name(&mut self, sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// `gAllowCustomCivs`.
    fn allows_custom_civilizations(&mut self, sim_world: &ee_sim::World) -> bool;

    /// `gSoundManager->Load` -> the sound, 0 without one.
    fn load_sound(&mut self, sound: BuilderSound) -> u32;
    fn unload_sound(&mut self, sound: u32);
    fn play_sound(&mut self, sound: u32);
    /// `DisplayMessage(text, 1, NULL, NULL, true)`.
    fn message(&mut self, text: &[u8]);
    /// `DisplayQuestion`, about the form `form` (0 for none).
    fn ask(&mut self, text: &[u8], question: CivQuestion, form: i64);

    /// The main game form's `mIsButtonBlinking`.
    fn set_main_form_blinking(&mut self, blinking: bool);
    fn has_main_form(&mut self) -> bool;
    fn set_main_control_blinking(&mut self, control: MainControl, blinking: bool);
    fn set_main_control_shown(&mut self, control: MainControl, shown: bool);

    /// The file's directory, on the startup volume.
    fn set_file_directory(&mut self, directory: &[u8]);
    fn set_file_name(&mut self, name: &[u8]);
    fn file_name(&mut self) -> Vec<u8>;
    fn open_file(&mut self, access: FileAccess) -> i32;
    fn close_file(&mut self) -> i32;
    fn delete_file(&mut self);
    fn create_file(&mut self) -> i32;
    fn write_file(&mut self, bytes: &[u8]) -> i32;
    /// `gStartupDirectory`.
    fn startup_directory(&mut self) -> Vec<u8>;
    /// The players using the saved file (its name) reset (`EEAResetAllPlayerInfo`).
    fn reload_players(&mut self, file: &[u8], sim_world: &mut ee_sim::World);
    /// `EELoadCivilization` from the game's directory, else (into the same name and upgrades) the user's; the
    /// error of the second.
    fn load_civilization_file(&mut self, name: &[u8], sim_world: &ee_sim::World) -> Result<Civilization, i32>;
}

/// The builder's screens: their model and the screen stack they are on.
pub trait CbHost: CivGame + Sized {
    /// The builder's forms, for `f`. `f` must not reach the screen stack.
    fn forms<R>(&mut self, f: impl FnOnce(&mut CivBuilderForms) -> R) -> R;
    /// The edited civilization (the original's `gEditableCivilization`): made by the builder's open paths, dropped by
    /// the builder form's close event and the world's reset.
    fn set_edited(&mut self, edit: Option<Arc<Editable>>);
    /// The form of the top screen of all, when it is a model-backed one.
    fn top_form(&mut self) -> Option<i64>;
    /// One of the builder's forms pushed, then its open event.
    fn push(&mut self, form: i64, sim_world: &mut ee_sim::World);
    /// The predefined civilizations' choice pushed (it runs its own open event).
    fn push_choice(&mut self, sim_world: &mut ee_sim::World);
    /// `gUserInterface->CloseForm(NULL)` -> its result.
    fn close_top_form(&mut self) -> i32;
    /// The dialog's file list filled from `Users\default\Civilizations\*.civ`.
    fn fill_files(&mut self, dialog: FileDialog);
    /// The dialog's selected file deleted, with its line; whether it was.
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool;

    /// The upgrade list `which` for `f`, which may ask the catalog and the game (but not for this list) meanwhile.
    fn with_list<R>(&mut self, which: UpgradeList, f: impl FnOnce(&mut Self, &mut CivListBox) -> R) -> R {
        let mut list = self.forms(|m| std::mem::take(m.upgrades(which)));
        let r = f(self, &mut list);
        self.forms(|m| *m.upgrades(which) = list);
        r
    }
}

/// The builder's state: the original's globals (the last saved file's name, the two sounds, whether the builder
/// paused the game, whether the upgrade lists are read-only, whether a premade civilization was loaded, whether the
/// next accepted name is an unchanged civilization's save). It lives with the forms' model, which outlives a screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CbState {
    pub last_file: Vec<u8>,
    pub buy_sound: u32,
    pub refused_sound: u32,
    pub paused: bool,
    pub locked: bool,
    pub premade_loaded: bool,
    pub naming_a_save: bool,
}

/// `f` of what the builder keeps.
fn with_state<H: CbHost, R>(h: &mut H, f: impl FnOnce(&mut CbState) -> R) -> R {
    h.forms(|m| f(&mut m.state))
}

// ---------------------------------------------------------------------------------------------- the files

/// The legacy binary civilization file: the name's length and bytes, the upgrade count, each upgrade's legacy
/// `(category << 6) | level` id, little-endian u32s (the original's `FSFile::Write`s).
pub fn legacy_file(name: &[u8], upgrades: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + name.len() + 4 * upgrades.len());
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(&(upgrades.len() as u32).to_le_bytes());
    for &u in upgrades {
        out.extend_from_slice(&to_legacy(u).0.to_le_bytes());
    }
    out
}

/// `EECivilizationManager::ToLegacy`: the legacy id and whether it fits.
pub fn to_legacy(upgrade: u32) -> (u32, bool) {
    let category = upgrade >> 16;
    let level = upgrade & 0xffff;
    ((category << 6) | (level & 0x3f), category < 0x400 && level < 0x40)
}

/// The keyed civilization text (the port's form): the header comment, `eedata: civ`, `format: 3`, the quoted name
/// and the upgrades' keys.
pub fn keyed_file(quoted_name: &[u8], keys: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"# a civilization (the civilization builder): its upgrades as <category id>.<attribute id>\n\
eedata: civ\nformat: 3\nname: "
        .to_vec();
    out.extend_from_slice(quoted_name);
    out.extend_from_slice(b"\nupgrades: [");
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(k);
    }
    out.extend_from_slice(b"]\n");
    out
}

// ---------------------------------------------------------------------------------------------- the helpers

/// `CivBuilderAcceptName`: a non-empty typed name the builder's title, then the dialog closed.
pub fn accept_name<H: CbHost>(h: &mut H) -> i32 {
    let text = typed_name(h, NameField::Civilization);
    if text.is_empty() {
        return ERROR_FAILED;
    }
    set_name(h, &text);
    h.close_top_form()
}

/// `CivBuilderGetName`: the builder's title.
fn get_name<H: CbHost>(h: &mut H) -> Vec<u8> {
    h.forms(|m| m.text(FORM_BUILDER, CTL_NAME_TITLE))
}

/// The builder's two boxes for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameField {
    /// The name dialog's (`CivBuilderGetTypedName`).
    Civilization,
    /// The save dialog's (`CivBuilderGetTypedFileName`).
    File,
}

impl NameField {
    /// Its form and control.
    const fn control(self) -> (i64, i64) {
        match self {
            NameField::Civilization => (FORM_NAME, CTL_NEW_NAME),
            NameField::File => (FORM_SAVE, CTL_SAVE_NAME),
        }
    }
}

/// The name typed in a box.
fn typed_name<H: CbHost>(h: &mut H, field: NameField) -> Vec<u8> {
    let (form, control) = field.control();
    h.forms(|m| m.text(form, control))
}

fn set_typed_name<H: CbHost>(h: &mut H, field: NameField, text: &[u8]) {
    let (form, control) = field.control();
    h.forms(|m| m.set_edit_text(form, control, text));
}

/// `CivBuilderGetSelectedUpgrade`: the selected line's upgrade (0 when it does not read); `None` without a selection
/// past the first line.
fn selected_upgrade<H: CbHost>(h: &mut H, list: UpgradeList) -> Option<u32> {
    let selected = h.forms(|m| civ_list::selected_upgrade(m.upgrades(list), SelectedUpgrade::default()));
    selected.map(|s| s.upgrade)
}

/// `CivBuilderHidePoints`: the points left's label and number and the accept button hidden.
fn hide_points<H: CbHost>(h: &mut H) {
    h.forms(|m| {
        for control in [CTL_POINTS_LEFT_LABEL, CTL_POINTS_LEFT, CTL_ACCEPT] {
            m.set_shown(FORM_BUILDER, control, false);
        }
    });
}

/// `CivBuilderFillUpgradeLists`: the bought list the civilization's upgrades, the available one every other; both
/// selectable unless the lists are read-only (the bought list first, as the original).
fn fill_upgrade_lists<H: CbHost>(h: &mut H, upgrades: &[u32], sim_world: &ee_sim::World) {
    let selectable = !with_state(h, |s| s.locked);
    h.with_list(UpgradeList::Bought, |h, list| {
        civ_list::set_civilization_upgrades(h, list, upgrades, sim_world);
        list.upgrades_only = selectable;
    });
    h.with_list(UpgradeList::Available, |h, list| {
        civ_list::set_upgrades_except(h, list, upgrades, sim_world);
        list.upgrades_only = selectable;
    });
}

/// `CivBuilderSetName`: the builder's title.
fn set_name<H: CbHost>(h: &mut H, name: &[u8]) {
    h.forms(|m| m.set_label(FORM_BUILDER, CTL_NAME_TITLE, name));
}

/// The edited civilization's points shown (`EEShowCivBuilderPoints(GetPointsLeft(), GetMaxPoints())`: the points
/// left an unsigned long passed as a long): the points spent (max - left) and left (0 when negative).
fn show_edit_points<H: CbHost>(h: &mut H, e: &Editable, sim_world: &ee_sim::World) {
    let left = e.points_left() as i32;
    let spent = e.max_points(h, sim_world).wrapping_sub(left);
    h.forms(|m| {
        m.set_label(FORM_BUILDER, CTL_POINTS_SPENT, spent.to_string().as_bytes());
        m.set_label(FORM_BUILDER, CTL_POINTS_LEFT, left.max(0).to_string().as_bytes());
    });
}

/// `CivBuilderSaveAs`: the civilization saved under the save dialog's typed name, which is remembered.
pub fn save_as<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let name = typed_name(h, NameField::File);
    let r = save_civilization(h, &name, sim_world);
    with_state(h, |s| s.last_file = name);
    r
}

/// `CivBuilderShowNameDialog`: the name dialog with the builder's name (or "Civilization Name") selected.
fn show_name_dialog<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.push(FORM_NAME, sim_world);
    let mut text = get_name(h);
    if text.is_empty() {
        text = h.string(IDS_CIVILIZATION_NAME).text;
    }
    set_typed_name(h, NameField::Civilization, &text);
    h.forms(|m| m.focus = Some(NameField::Civilization.control()));
}

/// `CivBuilderShowFileDialog`: a dialog opened, its file list filled.
fn show_file_dialog<H: CbHost>(h: &mut H, dialog: FileDialog, sim_world: &mut ee_sim::World) {
    h.push(dialog.form(), sim_world);
    h.fill_files(dialog);
}

/// `CivBuilderShowSaveDialog`: the save dialog with the last saved file's name (or the civilization's).
fn show_save_dialog<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    show_file_dialog(h, FileDialog::Save, sim_world);
    let last = with_state(h, |s| s.last_file.clone());
    let text = if last.is_empty() { get_name(h) } else { last };
    set_typed_name(h, NameField::File, &text);
}

/// The way an upgrade moves between the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Buy,
    Return,
}

/// `CivBuilderMoveUpgrade`: an upgrade (the source list's selected line when `None`) moved to the bought list or
/// back; then the lines reformatted (on a buy only the source list's).
fn move_upgrade<H: CbHost>(h: &mut H, way: Move, upgrade: Option<NonZeroU32>, sim_world: &ee_sim::World) {
    let (source, target) = match way {
        Move::Buy => (UpgradeList::Available, UpgradeList::Bought),
        Move::Return => (UpgradeList::Bought, UpgradeList::Available),
    };
    h.with_list(source, |h, from| {
        h.with_list(target, |h, to| {
            let index = match upgrade {
                None => from.current(),
                Some(u) => civ_list::find_upgrade(from, u.get()),
            };
            if let Some(index) = index {
                let line = from.lines.get(index as usize).cloned().unwrap_or_default();
                if civ_list::token(&line, civ_list::TOKEN_NAME).is_some() {
                    civ_list::delete_line(from, index);
                    civ_list::reset_selection(from);
                    civ_list::add_line(h, to, &line);
                }
            }
            match way {
                Move::Buy => civ_list::reformat(h, from, true, sim_world),
                Move::Return => {
                    civ_list::reformat(h, from, false, sim_world);
                    civ_list::reformat(h, to, true, sim_world);
                }
            }
        });
    });
}

/// `EEProcessTimerExpired`: unless a builder form is on top, the predefined civilizations' choice once (the choice
/// locked), or the builder when custom civilizations are allowed.
pub fn process_timer_expired<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) -> i32 {
    if matches!(h.top_form(), Some(FORM_BUILDER | FORM_CHOICE)) {
        return 0;
    }
    if h.allows_custom_civilizations(sim_world) {
        return edit_civilization(h, camera, sim_world);
    }
    if !h.civilization_chosen(sim_world) {
        set_blinking(h, false);
        h.set_civilization_chosen(sim_world);
        h.set_civilization_locked(sim_world);
        h.push_choice(sim_world);
    }
    0
}

/// `CivBuilderReturnAllUpgrades`: every bought upgrade moved back.
fn return_all_upgrades<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) {
    let lines = h.forms(|m| m.bought.lines.clone());
    for upgrade in lines.iter().filter_map(|line| civ_list::number(line, civ_list::TOKEN_UPGRADE)) {
        move_upgrade(h, Move::Return, NonZeroU32::new(upgrade), sim_world);
    }
}

/// The dialog's selected file (its name without the extension), if there is a selection.
fn selected_file<H: CbHost>(h: &mut H, dialog: FileDialog) -> Option<Vec<u8>> {
    h.forms(|m| m.files(dialog).current_line())
}

/// `CivBuilderSaveNameSelected`: the save dialog's selected file into its name box.
fn save_name_selected<H: CbHost>(h: &mut H) -> i32 {
    let Some(file) = selected_file(h, FileDialog::Save) else { return ERROR_NOT_ALLOWED };
    set_typed_name(h, NameField::File, &file);
    0
}

/// `EESetCivBuilderButtonBlinking`: the main game form's builder button and its large alert blink (the alert
/// shown) or not.
pub fn set_blinking<H: CivGame>(h: &mut H, blinking: bool) {
    h.set_main_form_blinking(blinking);
    if !h.has_main_form() {
        return;
    }
    h.set_main_control_blinking(MainControl::BuilderButton, blinking);
    h.set_main_control_shown(MainControl::LargeAlert, blinking);
    h.set_main_control_blinking(MainControl::LargeAlert, blinking);
}

/// `CivBuilderMoveToBought` / `CivBuilderMoveToAvailable`: the move, then the button sound.
fn move_to<H: CbHost>(h: &mut H, way: Move, upgrade: Option<NonZeroU32>, sim_world: &ee_sim::World) {
    move_upgrade(h, way, upgrade, sim_world);
    let sound = with_state(h, |s| s.buy_sound);
    h.play_sound(sound);
}

// ---------------------------------------------------------------------------------------------- the files unit's

/// `CivBuilderCanChange`.
fn can_change<H: CivGame>(h: &mut H, sim_world: &ee_sim::World) -> bool {
    h.edited().is_some_and(|e| e.can_change(h, sim_world))
}

/// `CivBuilderClose`: a game the builder paused resumed, the edits applied when asked, the form closed, the
/// sounds unloaded.
fn close<H: CbHost>(h: &mut H, apply: bool, sim_world: &mut ee_sim::World) {
    if with_state(h, |s| s.paused) {
        h.unpause();
    }
    if apply {
        if let Some(e) = h.edited() {
            e.apply(h, sim_world);
        }
    }
    h.close_top_form();
    let (buy, refused) = with_state(h, |s| (s.buy_sound, s.refused_sound));
    h.unload_sound(buy);
    h.unload_sound(refused);
}

/// `CivBuilderLoadSounds`: the buy/sell and refused sounds; whether both loaded.
fn load_sounds<H: CbHost>(h: &mut H) -> bool {
    let buy = h.load_sound(BuilderSound::Moved);
    let refused = h.load_sound(BuilderSound::Refused);
    with_state(h, |s| {
        s.buy_sound = buy;
        s.refused_sound = refused;
    });
    buy != 0 && refused != 0
}

/// `CivBuilderGetUserDirectory`: `Users\default\Civilizations\` under the startup directory.
fn user_directory<H: CivGame>(h: &mut H) -> Vec<u8> {
    let mut d = h.startup_directory();
    d.extend_from_slice(b"Users\\default\\Civilizations\\");
    d
}

/// The overwrite question's close flag: the original passed a local bool's address that the answer read after the
/// function returned; false (what the unmodified port read: the save dialog stays open).
const OVERWRITE_CLOSE: bool = false;

/// `CivBuilderSaveCivilization`: a premade civilization's file name refused; an existing file's overwrite asked
/// first; else written.
fn save_civilization<H: CbHost>(h: &mut H, name: &[u8], sim_world: &mut ee_sim::World) -> i32 {
    if let Some(message) = h.reserved_name_message(name, sim_world) {
        h.message(&message);
        return ERROR_INVALID_NAME;
    }
    if open_saved_file(h, name) == 0 {
        ask(h, IDS_CIVILIZATION_WITH_THAT_NAME_EXISTS_OVERWRITE, CivQuestion::Overwrite, 0)
    } else {
        write_civilization(h, true, sim_world);
        0
    }
}

/// The current player's civilization written to the user's file `name`, over the one that is there. The end of a
/// campaign's scenario saves it from the physics thread: the civilization the player may be editing meanwhile is not
/// touched.
pub fn save_player_civilization<H: CivGame>(h: &mut H, name: &[u8], sim_world: &mut ee_sim::World) {
    let edit = Editable::of_player(h, sim_world);
    open_saved_file(h, name);
    write_edit(h, Some(&edit), sim_world);
}

/// The saved file made the user's file `name` and opened for reading; 0 when it is there.
fn open_saved_file<H: CivGame>(h: &mut H, name: &[u8]) -> i32 {
    let directory = user_directory(h);
    h.set_file_directory(&directory);
    h.set_file_name(&[name, b".civ"].concat());
    h.open_file(FileAccess::Read)
}

/// A question asked when the language has its text -> the lookup's result.
fn ask<H: CivGame>(h: &mut H, text: i32, question: CivQuestion, form: i64) -> i32 {
    let string = h.string(text);
    if string.error == 0 {
        h.ask(&string.text, question, form);
    }
    string.error
}

/// `CivBuilderWriteCivilization`: the edited civilization written to the file; the builder's form closed after a clean
/// write when asked (`close`).
fn write_civilization<H: CbHost>(h: &mut H, close: bool, sim_world: &mut ee_sim::World) {
    let edit = h.edited();
    if write_edit(h, edit.as_deref(), sim_world) && close {
        h.close_top_form();
    }
}

/// An edit written to the file (the keyed text, or the legacy form when an upgrade has no key), the scenario editor's
/// players using that file told to reload it, an error shown. Whether it was written.
fn write_edit<H: CivGame>(h: &mut H, edit: Option<&Editable>, sim_world: &mut ee_sim::World) -> bool {
    let file = h.file_name();
    let mut message = Vec::new();
    let closed = h.close_file() == 0;
    h.delete_file();
    if closed {
        let error = match h.create_file() {
            0 => write_new_file(h, edit, sim_world).err(),
            ERROR_INVALID_NAME => Some(IDS_INVALID_FILE_NAME),
            _ => Some(IDS_ERROR_CREATING_FILE),
        };
        if let Some(id) = error {
            message = h.string(id).text;
            h.delete_file();
        } else if edit.is_some_and(Editable::is_of_scenario_editor) {
            h.reload_players(&file, sim_world);
        }
    }
    h.close_file();
    if !message.is_empty() {
        h.message(&message);
    }
    message.is_empty()
}

/// The edit into the file just created; `Err` with the message's string.
fn write_new_file<H: CivGame>(h: &mut H, edit: Option<&Editable>, sim_world: &ee_sim::World) -> Result<(), i32> {
    if h.open_file(FileAccess::Write) != 0 {
        return Err(IDS_ERROR_SAVING_FILE);
    }
    let (name, upgrades) = edit.map(|e| (e.name(), e.copy_upgrade_ids(h, sim_world))).unwrap_or_default();
    let bytes = keyed_text(h, &name, &upgrades, sim_world).unwrap_or_else(|| legacy_file(&name, &upgrades));
    if h.write_file(&bytes) != 0 {
        return Err(IDS_ERROR_SAVING_FILE);
    }
    Ok(())
}

/// The keyed text of a civilization, `None` when an upgrade has no key.
fn keyed_text<H: CivGame>(h: &mut H, name: &[u8], upgrades: &[u32], sim_world: &ee_sim::World) -> Option<Vec<u8>> {
    let keys: Vec<Vec<u8>> = upgrades.iter().map(|&u| h.upgrade_key(u, sim_world)).collect::<Option<_>>()?;
    Some(keyed_file(&h.quote(name), &keys))
}

/// `CivBuilderLoadCivilization`: a civilization file (the game's, else the user's) into the builder: the edit reset
/// and named, every bought upgrade returned, its upgrades bought.
fn load_civilization<H: CbHost>(h: &mut H, name: &[u8], sim_world: &ee_sim::World) -> i32 {
    let civilization = match h.load_civilization_file(name, sim_world) {
        Ok(civilization) => civilization,
        Err(error) => return error,
    };
    if let Some(e) = h.edited() {
        e.reset_to_start(h, sim_world);
        e.set_name(&civilization.name);
    }
    with_state(h, |s| s.premade_loaded = true);
    return_all_upgrades(h, sim_world);
    for u in civilization.upgrades {
        buy_upgrade(h, NonZeroU32::new(u), sim_world);
    }
    0
}

/// `CivBuilderEditCurrentCivilization`: the current player's civilization edited.
fn edit_current_civilization<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) {
    let edit = Editable::of_player(h, sim_world);
    h.set_edited(Some(Arc::new(edit)));
}

/// The builder's open event's flags: the buttons shown, the points hidden.
#[derive(Clone, Copy, Default)]
struct OpenButtons {
    accept: bool,
    exit: bool,
    load: bool,
    save: bool,
    hide_points: bool,
}

impl OpenButtons {
    fn event(self) -> i64 {
        EVENT_BUTTONS
            + (i64::from(self.accept)
                | i64::from(self.exit) << 1
                | i64::from(self.load) << 2
                | i64::from(self.save) << 3
                | i64::from(self.hide_points) << 4)
    }
}

/// `CivBuilderOpenForm`: the builder for the current player (its buttons by the kind of game: the open event's
/// flags), its lists, name and points shown, its sounds loaded.
fn open_form<H: CbHost>(h: &mut H, camera: &ee_render::camera::GameCamera, sim_world: &mut ee_sim::World) -> i32 {
    let hidden = OpenButtons::default();
    let buttons = if h.player_civilization(sim_world).is_none() {
        with_state(h, |s| s.locked = false);
        OpenButtons { exit: true, load: true, save: true, ..hidden }
    } else if camera.free() {
        with_state(h, |s| {
            s.locked = false;
            s.premade_loaded = false;
        });
        OpenButtons { exit: true, load: true, save: true, hide_points: true, ..hidden }
    } else {
        let locked = h.civilization_locked(sim_world);
        with_state(h, |s| s.locked = locked);
        if h.can_buy_civilization(sim_world) {
            with_state(h, |s| s.premade_loaded = false);
            let was_open = h.civilization_chosen(sim_world);
            h.set_civilization_locked(sim_world);
            if was_open {
                OpenButtons { exit: true, ..hidden }
            } else {
                OpenButtons { accept: true, load: true, ..hidden }
            }
        } else {
            OpenButtons { accept: true, exit: true, ..hidden }
        }
    };
    h.forms(|m| m.events.insert(FORM_BUILDER, (buttons.event(), EVENT_CLEAN_UP)));
    h.push(FORM_BUILDER, sim_world);
    if !load_sounds(h) {
        return ERROR_FAILED;
    }
    let Some(e) = h.edited() else { return ERROR_FAILED };
    let upgrades = e.civilization_upgrades(h, sim_world);
    fill_upgrade_lists(h, &upgrades, sim_world);
    let name = h.campaign_name(sim_world).unwrap_or_else(|| e.name());
    set_name(h, &name);
    show_edit_points(h, &e, sim_world);
    let directory = user_directory(h);
    h.set_file_directory(&directory);
    set_blinking(h, false);
    0
}

/// `CivBuilderShowLoad`: the load dialog, or the message that the civilization may no longer change.
fn show_load<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    if can_change(h, sim_world) {
        show_file_dialog(h, FileDialog::Load, sim_world);
        0
    } else {
        let refused = h.string(IDS_YOU_CANT_LOAD_CIVILIZATION_AFTER);
        h.message(&refused.text);
        refused.error
    }
}

/// The game paused for the builder; `Err` with the pause's result when the builder may not open.
fn pause_for_builder<H: CbHost>(h: &mut H) -> Result<(), i32> {
    let r = h.pause();
    with_state(h, |s| s.paused = r == 0);
    if matches!(r, 0 | 2 | 9) {
        Ok(())
    } else {
        Err(r)
    }
}

/// `CivBuilderEditCivilization`: the game paused, the builder opened on the current player's civilization, which
/// is then chosen.
pub fn edit_civilization<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) -> i32 {
    if let Err(r) = pause_for_builder(h) {
        return r;
    }
    edit_current_civilization(h, sim_world);
    let r = open_form(h, camera, sim_world);
    if r == 0 {
        h.set_civilization_chosen(sim_world);
    }
    r
}

/// `CivBuilderCreateCivilization`: the game paused, the builder opened on a new civilization made from `civ`
/// (unlimited points with the free camera). The scenario editor's players read their files again after it.
pub(crate) fn create_civilization<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    civ: CivSource,
    sim_world: &mut ee_sim::World,
) -> i32 {
    if let Err(r) = pause_for_builder(h) {
        return r;
    }
    let edit = Editable::new(h, Some(civ), 0, Some(camera.free()), sim_world);
    h.set_edited(Some(Arc::new(edit)));
    open_form(h, camera, sim_world)
}

/// `CivBuilderBuyUpgrade`: an upgrade (the selected available one when `None`) bought and the points shown; the
/// refused sound when it is not affordable.
fn buy_upgrade<H: CbHost>(h: &mut H, upgrade: Option<NonZeroU32>, sim_world: &ee_sim::World) -> i32 {
    if !can_change(h, sim_world) {
        return ERROR_NOT_ALLOWED;
    }
    let chosen = match upgrade {
        Some(u) => u.get(),
        None => match selected_upgrade(h, UpgradeList::Available) {
            Some(u) => u,
            None => return ERROR_FAILED,
        },
    };
    let Some(e) = h.edited() else { return 0 };
    if e.add_upgrade(h, chosen, sim_world) {
        move_to(h, Move::Buy, upgrade, sim_world);
        show_edit_points(h, &e, sim_world);
    } else {
        let sound = with_state(h, |s| s.refused_sound);
        h.play_sound(sound);
    }
    0
}

/// `CivBuilderReturnUpgrade`: the selected bought upgrade sold back, unless the civilization owned it before the
/// edit.
fn return_upgrade<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) -> i32 {
    if !can_change(h, sim_world) {
        return ERROR_FAILED;
    }
    let Some(upgrade) = selected_upgrade(h, UpgradeList::Bought) else { return ERROR_FAILED };
    let Some(e) = h.edited() else { return ERROR_FAILED };
    if e.civilization_upgrades(h, sim_world).contains(&upgrade) {
        return ERROR_FAILED;
    }
    e.remove_upgrade(h, upgrade, sim_world);
    move_to(h, Move::Return, None, sim_world);
    show_edit_points(h, &e, sim_world);
    0
}

/// `CivBuilderDeleteSelected`: the file selected in the load or save dialog `form` deleted; a failure shown.
fn delete_selected<H: CbHost>(h: &mut H, form: i64) {
    let Some(dialog) = FileDialog::of_form(form) else { return };
    if selected_file(h, dialog).is_some() && !h.delete_selected_file(dialog) {
        let text = h.string(IDS_ERROR_DELETING_FILE).text;
        h.message(&text);
    }
}

/// `CivBuilderAcceptChanges`: the builder closed, a changed civilization applied (an unchanged one named from the
/// campaign's map, else "Custom Civilization" unless a premade one was loaded).
fn accept_changes<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    let e = h.edited();
    let choices = can_change(h, sim_world) && e.as_ref().is_some_and(|e| e.has_choices(h, sim_world));
    if let Some(e) = e.filter(|e| choices && e.is_unchanged(h, sim_world)) {
        if let Some(name) = h.campaign_name(sim_world) {
            set_name(h, &name);
            e.set_name(&name);
        } else if !with_state(h, |s| s.premade_loaded) {
            e.set_name(&h.string(IDS_CUSTOM_CIVILIZATION).text);
        }
    }
    close(h, choices, sim_world);
}

/// A question's Yes, with the form it was about.
pub fn answer<H: CbHost>(h: &mut H, question: CivQuestion, form: i64, sim_world: &mut ee_sim::World) {
    match question {
        CivQuestion::Overwrite => write_civilization(h, OVERWRITE_CLOSE, sim_world),
        CivQuestion::Delete => delete_selected(h, form),
        CivQuestion::Accept => accept_changes(h, sim_world),
    }
}

// ---------------------------------------------------------------------------------------------- the events' host

/// The builder's helpers for an event on one of its forms.
pub struct BuilderEvent<H> {
    pub host: H,
    /// The event's form (its id).
    pub form: i64,
}

impl<H: CbHost> CivBuilderHost for BuilderEvent<H> {
    fn form(&self) -> i64 {
        self.form
    }
    fn is_multiplayer(&mut self) -> bool {
        self.host.is_multiplayer()
    }
    fn show_name_dialog(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        show_name_dialog(&mut self.host, sim_world);
        0
    }
    fn typed_name(&mut self, field: NameField) -> Result<Vec<u8>, i32> {
        Ok(typed_name(&mut self.host, field))
    }
    fn accept_name(&mut self) -> i32 {
        accept_name(&mut self.host)
    }
    fn close(&mut self, apply: bool, sim_world: &mut ee_sim::World) -> i32 {
        close(&mut self.host, apply, sim_world);
        0
    }
    fn save_as(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        save_as(&mut self.host, sim_world)
    }
    fn show_load(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        show_load(&mut self.host, sim_world)
    }
    fn show_save(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        show_save_dialog(&mut self.host, sim_world);
        0
    }
    fn selected_file(&mut self, dialog: FileDialog) -> Result<Vec<u8>, NoFile> {
        // the load list is found by its form's id, the save list on the event's form
        if dialog == FileDialog::Save && self.form != FORM_SAVE {
            return Err(NoFile::NoList);
        }
        selected_file(&mut self.host, dialog).ok_or(NoFile::NoSelection)
    }
    fn set_name_from_civilization(&mut self) -> i32 {
        let name = self.host.edited().map(|e| e.name()).unwrap_or_default();
        self.set_name(&name)
    }
    fn close_form(&mut self) -> i32 {
        self.host.close_top_form()
    }
    fn is_unchanged(&mut self, sim_world: &ee_sim::World) -> bool {
        self.host.edited().is_some_and(|e| e.is_unchanged(&mut self.host, sim_world))
    }
    fn save_name_selected(&mut self) -> i32 {
        save_name_selected(&mut self.host)
    }
    fn can_change(&mut self, sim_world: &ee_sim::World) -> bool {
        can_change(&mut self.host, sim_world)
    }
    fn reset_selection(&mut self, list: UpgradeList) -> i32 {
        if self.form != FORM_BUILDER {
            return ERROR_FAILED;
        }
        self.host.forms(|m| civ_list::reset_selection(m.upgrades(list)));
        0
    }
    fn is_locked(&mut self) -> bool {
        with_state(&mut self.host, |s| s.locked)
    }
    fn buy(&mut self, sim_world: &ee_sim::World) -> i32 {
        buy_upgrade(&mut self.host, None, sim_world)
    }
    fn return_upgrade(&mut self, sim_world: &ee_sim::World) -> i32 {
        return_upgrade(&mut self.host, sim_world)
    }
    fn points_left(&mut self) -> u32 {
        self.host.edited().map_or(0, |e| e.points_left())
    }
    fn ask_accept(&mut self) -> i32 {
        ask(&mut self.host, IDS_YOU_HAVE_NOT_SPENT_ALL, CivQuestion::Accept, self.form)
    }
    fn accept_changes(&mut self, sim_world: &mut ee_sim::World) {
        accept_changes(&mut self.host, sim_world);
    }
    fn ask_delete(&mut self) -> i32 {
        ask(&mut self.host, IDS_ARE_YOU_SURE_YOU_WANT_TO_DELETE, CivQuestion::Delete, self.form)
    }
    fn clean_up(&mut self) {
        self.host.set_edited(None);
    }
    fn show_button(&mut self, button: BuilderButton, shown: bool) {
        self.host.forms(|m| m.set_shown(FORM_BUILDER, button.control(), shown));
    }
    fn hide_points(&mut self) {
        hide_points(&mut self.host);
    }
    fn set_naming_a_save(&mut self, on: bool) -> bool {
        with_state(&mut self.host, |s| std::mem::replace(&mut s.naming_a_save, on))
    }
    fn set_civilization_name(&mut self, name: &[u8]) {
        if let Some(e) = self.host.edited() {
            e.set_name(name);
        }
    }
    fn set_name(&mut self, name: &[u8]) -> i32 {
        set_name(&mut self.host, name);
        0
    }
    fn load_civilization(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> i32 {
        load_civilization(&mut self.host, file, sim_world)
    }
}

/// The builder displays resource strings through a 1024-byte buffer including
/// its terminator. Keep the byte boundary even for multibyte names.
pub(super) enum LabelValue<'a> {
    Percent(f32),
    FileName(&'a [u8]),
}

pub(super) fn format_label(format: &[u8], value: LabelValue<'_>) -> Vec<u8> {
    use crate::editor::editor_selt::{c_format, EeScreensSeltArg};
    let mut bytes = match value {
        LabelValue::Percent(n) => crate::editor::editor_tabsx::c_float_text(format, f64::from(n)),
        LabelValue::FileName(name) => {
            let name = ee_base::ustring::until_nul(name);
            c_format(format, &[EeScreensSeltArg::Text(name)])
        }
    };
    bytes.truncate(1023);
    bytes
}

#[test]
fn civilization_labels_preserve_resource_format_and_buffer_bounds() {
    assert_eq!(format_label(b"%6.2g%%", LabelValue::Percent(12.5)), b"    12%");
    assert_eq!(format_label(b"%6.2g%%", LabelValue::Percent(100.0)), b" 1e+02%");
    assert_eq!(format_label(b"('%s') %%", LabelValue::FileName(b"40%\0file")), b"('40%') %");
    assert_eq!(format_label(b"%s", LabelValue::FileName(&[b'a'; 1025])), vec![b'a'; 1023]);
}

#[cfg(test)]
pub(crate) mod tests;
