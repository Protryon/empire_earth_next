//! The civilization builder whole: the original `EECivilizationBuilder.cpp` (the builder forms' helpers, the
//! civilization timer, the upgrade moves) and the builder's half of `EECBCivilizationFiles.cpp` (its state, the
//! saved civilization files' writing, the load into the builder, its open and close, its buy, return, delete and
//! accept), with the edited civilization ([`super::civ_edit`], the original `EECBEditableCivilization` and
//! `EECBCivilizationCreator`) and the upgrade list box's logic ([`super::civ_list`], `EECBUIListBox`), over the
//! builder's forms ([`CivBuilderForms`]) and three layers of host calls: the civilization tables and the language
//! ([`CivCatalog`]), the game, its sounds and the saved file ([`CivGame`]), and the screen stack ([`CbHost`]).
//!
//! The forms: 7 the builder (203 the available upgrades, 204 the bought ones, 196 the name, 206 the points spent,
//! 209/210 the points left, 448 accept), 15 the name dialog (410 the name), 16 save (420 the files, 562 the name), 17
//! load (425 the files), 35 the predefined civilizations' choice. A civilization file is the keyed text when every
//! upgrade has a key, else the legacy binary form ([`legacy_file`]); `EELoadCivilization`, the AI's and the campaign's
//! `EEApplyCivilizationFile` is the simulation's (the server's upgrade request is gamecpp message.rs').

use std::sync::Arc;

use ee_audio::sound::managerobj::SampleId;
use ee_sim::ids::{CivUpgrade, PlayerId};
use ee_sim::tech::civ_file::Civilization;

use crate::civilization::civ_builder::{
    BuilderButton, BuilderError, BuilderResult, CivBuilderHost, NoFile, OpenButtons,
};
use crate::civilization::civ_builder_model::{BuilderForm, CivBuilderForms, FileDialog, ShownPoints, UpgradeList};
use crate::civilization::civ_edit::Editable;
use crate::civilization::civ_list::{self, SelectedLine, UpgradeLine};
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::saved_file::SaveError;
use crate::civilization::CivSource;
use crate::iced_ui::ScreenId;
use ee_base::string_ids::{
    IDS_ARE_YOU_SURE_YOU_WANT_TO_DELETE, IDS_CIVILIZATION_NAME, IDS_CIVILIZATION_WITH_THAT_NAME_EXISTS_OVERWRITE,
    IDS_CUSTOM_CIVILIZATION, IDS_ERROR_CREATING_FILE, IDS_ERROR_DELETING_FILE, IDS_ERROR_SAVING_FILE,
    IDS_INVALID_FILE_NAME, IDS_YOU_CANT_LOAD_CIVILIZATION_AFTER, IDS_YOU_HAVE_NOT_SPENT_ALL,
};

/// A string of the language: the text even when `GetString` fails (what the lookup left).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LangString {
    pub missing: bool,
    pub text: Vec<u8>,
}

impl LangString {
    /// The text when the language has it.
    pub fn found(self) -> Option<Vec<u8>> {
        (!self.missing).then_some(self.text)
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
    fn string(&mut self, id: u32) -> LangString;
    /// The value as `IDS_FORMAT_PERCENT_6_2G` prints it.
    fn percent(&mut self, value: f32) -> Vec<u8>;
    /// `gCivilizationManager.LookupLevel`.
    fn level(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> Option<LevelValues>;
    /// `GetExtraCost`: the category's cost for each upgrade of it already picked.
    fn extra_cost(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32;
    /// `GetBaseCost`: the upgrade's own cost.
    fn base_cost(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32;
    /// `GetCategoryNameID`.
    fn category_name_id(&mut self, category: u32, sim_world: &ee_sim::World) -> Option<u32>;
    /// `EECivilizationManager::LevelNameID`.
    fn level_name_id(&mut self, level: u32, sim_world: &ee_sim::World) -> u32;
    /// Every upgrade (`gCivilizationManager.GetUpgrades()`).
    fn upgrades(&mut self, sim_world: &ee_sim::World) -> Vec<CivUpgrade>;
    /// The upgrades the civilization `civ` owns (`GetPurchasedUpgrades`).
    fn purchased_upgrades(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<CivUpgrade>;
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CivQuestion {
    /// The user's file written over the existing one.
    Overwrite { file: Vec<u8> },
    /// The dialog's selected file deleted.
    Delete(FileDialog),
    /// The changes accepted with points left.
    Accept,
}

/// The main game form's controls that call the player to the builder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainControl {
    BuilderButton,
    LargeAlert,
}

/// The game around the builder: the edited civilization's record, the current player, the sounds, the messages, the
/// main form's buttons and the player's own civilization files.
pub trait CivGame: CivCatalog {
    /// The message that a file name is reserved, when a premade civilization's file has it (`PlatStrICmp`).
    fn reserved_name_message(&mut self, file: &[u8], sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// `UpgradeKey`.
    fn upgrade_key(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// The text as a quoted YAML scalar (`EEDataText::QuoteText`).
    fn quote(&mut self, text: &[u8]) -> Vec<u8>;

    fn available_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32;
    fn max_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32;
    fn is_unchanged(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> bool;
    fn civilization_name(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<u8>;
    /// `EEMCivUpgradesRequested`: to the server in a multiplayer session, else executed at once.
    fn request_upgrades(
        &mut self,
        player: PlayerId,
        name: &[u8],
        upgrades: &[CivUpgrade],
        sim_world: &mut ee_sim::World,
    );

    fn is_multiplayer(&mut self) -> bool;
    /// A recorded result ends the current player's opportunity to change civilization.
    fn has_game_result(&mut self, sim_world: &ee_sim::World) -> bool;
    /// Whether closing the builder should also unpause the game.
    fn pause(&mut self) -> BuilderResult<bool>;
    fn unpause(&mut self);
    /// The current player's civilization, `None` without a current player.
    fn player_civilization(&mut self, sim_world: &ee_sim::World) -> Option<CivSource>;
    /// `gWorld.current_player`.
    fn player_id(&mut self, sim_world: &ee_sim::World) -> PlayerId;
    /// The current player's `civilization_chosen` and `civilization_locked`.
    fn civilization_chosen(&mut self, sim_world: &ee_sim::World) -> bool;
    fn civilization_locked(&mut self, sim_world: &ee_sim::World) -> bool;
    fn set_civilization_chosen(&mut self, sim_world: &mut ee_sim::World);
    fn set_civilization_locked(&mut self, sim_world: &mut ee_sim::World);
    /// `gWorld.game_options.CanBuyCivilization()`.
    fn can_buy_civilization(&mut self, sim_world: &ee_sim::World) -> bool;
    /// `GetCampaignMapName`.
    fn campaign_name(&mut self, sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// `gAllowCustomCivs`.
    fn allows_custom_civilizations(&mut self, sim_world: &ee_sim::World) -> bool;

    /// `gSoundManager->Load`: the sound (`None`: no sound manager, or the file does not load).
    fn load_sound(&mut self, sound: BuilderSound) -> Option<SampleId>;
    fn unload_sound(&mut self, sound: SampleId);
    fn play_sound(&mut self, sound: SampleId);
    /// `DisplayMessage(text, 1, NULL, NULL, true)`.
    fn message(&mut self, text: &[u8]);
    /// `DisplayQuestion`.
    fn ask(&mut self, text: &[u8], question: CivQuestion);

    /// The main game form's `mIsButtonBlinking`.
    fn set_main_form_blinking(&mut self, blinking: bool);
    fn has_main_form(&mut self) -> bool;
    fn set_main_control_blinking(&mut self, control: MainControl, blinking: bool);
    fn set_main_control_shown(&mut self, control: MainControl, shown: bool);

    /// Whether the user has the civilization file `file`.
    fn has_saved_file(&mut self, file: &[u8]) -> bool;
    /// The user's file `file` made anew with `bytes`.
    fn write_saved_file(&mut self, file: &[u8], bytes: &[u8]) -> Result<(), SaveError>;
    /// The players using the saved file (its name) reset (`EEAResetAllPlayerInfo`).
    fn reload_players(&mut self, file: &[u8], sim_world: &mut ee_sim::World);
    /// `EELoadCivilization` from the game's directory, else (into the same name and upgrades) the user's; the
    /// error of the second.
    fn load_civilization_file(&mut self, name: &[u8], sim_world: &ee_sim::World) -> ee_base::fs::Result<Civilization>;
}

/// The builder's screens: their model and the screen stack they are on.
pub trait CbHost: CivGame + Sized {
    /// The builder's forms, for `f`. `f` must not reach the screen stack.
    fn forms<R>(&mut self, f: impl FnOnce(&mut CivBuilderForms) -> R) -> R;
    /// The edited civilization (the original's `gEditableCivilization`): made by the builder's open paths, dropped by
    /// the builder form's close event and the world's reset.
    fn set_edited(&mut self, edit: Option<Arc<Editable>>);
    /// The form (its id) of the top screen of all, when it is a model-backed one.
    fn top_screen(&mut self) -> Option<ScreenId>;
    /// One of the builder's forms pushed, then its open event.
    fn push(&mut self, form: BuilderForm, sim_world: &mut ee_sim::World);
    /// The predefined civilizations' choice pushed (it runs its own open event).
    fn push_choice(&mut self, sim_world: &mut ee_sim::World);
    /// `gUserInterface->CloseForm(NULL)`.
    fn close_top_form(&mut self);
    /// The dialog's file list filled from `Users\default\Civilizations\*.civ`.
    fn fill_files(&mut self, dialog: FileDialog);
    /// The dialog's selected file deleted, with its line; whether it was.
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool;

    /// The upgrade list `which` for `f`, which may ask the catalog and the game (but not for this list) meanwhile.
    fn with_list<R>(&mut self, which: UpgradeList, f: impl FnOnce(&mut Self, &mut CivListBox<UpgradeLine>) -> R) -> R {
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
    pub buy_sound: Option<SampleId>,
    pub refused_sound: Option<SampleId>,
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
pub fn legacy_file(name: &[u8], upgrades: &[CivUpgrade]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + name.len() + 4 * upgrades.len());
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(&(upgrades.len() as u32).to_le_bytes());
    for &u in upgrades {
        out.extend_from_slice(&u.to_file().to_le_bytes());
    }
    out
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
pub fn accept_name<H: CbHost>(h: &mut H) -> BuilderResult {
    let text = typed_name(h, NameField::Civilization);
    if text.is_empty() {
        return Err(BuilderError::NotFound);
    }
    set_name(h, &text);
    h.close_top_form();
    Ok(())
}

/// `CivBuilderGetName`: the builder's title.
fn get_name<H: CbHost>(h: &mut H) -> Vec<u8> {
    h.forms(|m| m.title.clone())
}

/// The builder's two boxes for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameField {
    /// The name dialog's (`CivBuilderGetTypedName`).
    Civilization,
    /// The save dialog's (`CivBuilderGetTypedFileName`).
    File,
}

/// The name typed in a box.
fn typed_name<H: CbHost>(h: &mut H, field: NameField) -> Vec<u8> {
    h.forms(|m| m.typed(field).clone())
}

fn set_typed_name<H: CbHost>(h: &mut H, field: NameField, text: &[u8]) {
    h.forms(|m| *m.typed(field) = text.to_vec());
}

/// `CivBuilderGetSelectedUpgrade`.
fn selected_line<H: CbHost>(h: &mut H, list: UpgradeList) -> SelectedLine {
    h.forms(|m| civ_list::selected_line(m.upgrades(list)))
}

/// The points left's label and number shown, or hidden with the accept button (`CivBuilderHidePoints`).
fn show_points<H: CbHost>(h: &mut H, shown: bool) {
    h.forms(|m| {
        m.shown.hide_points = !shown;
        if !shown {
            m.shown.accept = false;
        }
    });
}

/// `CivBuilderFillUpgradeLists`: the bought list the civilization's upgrades, the available one every other; both
/// selectable unless the lists are read-only (the bought list first, as the original).
fn fill_upgrade_lists<H: CbHost>(h: &mut H, upgrades: &[CivUpgrade], sim_world: &ee_sim::World) {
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
    h.forms(|m| m.title = name.to_vec());
}

/// The edited civilization's points shown (`EEShowCivBuilderPoints(GetPointsLeft(), GetMaxPoints())`: the points
/// left an unsigned long passed as a long): the points spent (max - left) and left (0 when negative).
fn show_edit_points<H: CbHost>(h: &mut H, e: &Editable, sim_world: &ee_sim::World) {
    let left = e.points_left() as i32;
    let spent = e.max_points(h, sim_world).wrapping_sub(left);
    h.forms(|m| m.points = Some(ShownPoints { spent, left: left.max(0) }));
}

/// `CivBuilderSaveAs`: the civilization saved under the save dialog's typed name, which is remembered.
pub fn save_as<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    let name = typed_name(h, NameField::File);
    let r = save_civilization(h, &name, sim_world);
    with_state(h, |s| s.last_file = name);
    r
}

/// `CivBuilderShowNameDialog`: the name dialog with the builder's name (or "Civilization Name") selected.
fn show_name_dialog<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.push(BuilderForm::Name, sim_world);
    let mut text = get_name(h);
    if text.is_empty() {
        text = h.string(IDS_CIVILIZATION_NAME).text;
    }
    set_typed_name(h, NameField::Civilization, &text);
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
fn move_upgrade<H: CbHost>(h: &mut H, way: Move, upgrade: Option<CivUpgrade>, sim_world: &ee_sim::World) {
    let (source, target) = match way {
        Move::Buy => (UpgradeList::Available, UpgradeList::Bought),
        Move::Return => (UpgradeList::Bought, UpgradeList::Available),
    };
    h.with_list(source, |h, from| {
        h.with_list(target, |h, to| {
            let index = match upgrade {
                None => from.current(),
                Some(u) => civ_list::find_upgrade(from, u),
            };
            if let Some((index, line)) = index.and_then(|i| Some((i, from.lines.get(i as usize)?.clone()))) {
                civ_list::delete_line(from, index);
                civ_list::reset_selection(from);
                civ_list::add_line(h, to, line);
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
) -> BuilderResult {
    if h.top_screen().is_some_and(|screen| matches!(screen, ScreenId::CivBuilder | ScreenId::CivChoice)) {
        return Ok(());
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
    Ok(())
}

/// `CivBuilderReturnAllUpgrades`: every bought upgrade moved back.
fn return_all_upgrades<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) {
    let bought: Vec<CivUpgrade> = h.forms(|m| m.bought.lines.iter().filter_map(UpgradeLine::upgrade).collect());
    for upgrade in bought {
        move_upgrade(h, Move::Return, Some(upgrade), sim_world);
    }
}

/// The dialog's selected file (its name without the extension), if there is a selection.
fn selected_file<H: CbHost>(h: &mut H, dialog: FileDialog) -> Option<Vec<u8>> {
    h.forms(|m| m.files(dialog).current_line().cloned())
}

/// `CivBuilderSaveNameSelected`: the save dialog's selected file into its name box.
fn save_name_selected<H: CbHost>(h: &mut H) -> BuilderResult {
    let Some(file) = selected_file(h, FileDialog::Save) else { return Err(BuilderError::NotAllowed) };
    set_typed_name(h, NameField::File, &file);
    Ok(())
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
fn move_to<H: CbHost>(h: &mut H, way: Move, upgrade: Option<CivUpgrade>, sim_world: &ee_sim::World) {
    move_upgrade(h, way, upgrade, sim_world);
    if let Some(sound) = with_state(h, |s| s.buy_sound) {
        h.play_sound(sound);
    }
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
    let sounds = with_state(h, |s| [s.buy_sound.take(), s.refused_sound.take()]);
    for sound in sounds.into_iter().flatten() {
        h.unload_sound(sound);
    }
}

/// `CivBuilderLoadSounds`: the buy/sell and refused sounds. Without one the builder is only silent (the original then
/// left its lists empty).
fn load_sounds<H: CbHost>(h: &mut H) {
    let buy = h.load_sound(BuilderSound::Moved);
    let refused = h.load_sound(BuilderSound::Refused);
    with_state(h, |s| {
        s.buy_sound = buy;
        s.refused_sound = refused;
    });
}

/// The overwrite question's close flag: the original passed a local bool's address that the answer read after the
/// function returned; false (what the unmodified port read: the save dialog stays open).
const OVERWRITE_CLOSE: bool = false;

/// `CivBuilderSaveCivilization`: a premade civilization's file name refused; an existing file's overwrite asked
/// first; else written.
fn save_civilization<H: CbHost>(h: &mut H, name: &[u8], sim_world: &mut ee_sim::World) -> BuilderResult {
    if let Some(message) = h.reserved_name_message(name, sim_world) {
        h.message(&message);
        return Err(BuilderError::ReservedName);
    }
    let file = saved_file(name);
    if h.has_saved_file(&file) {
        ask(h, IDS_CIVILIZATION_WITH_THAT_NAME_EXISTS_OVERWRITE, CivQuestion::Overwrite { file })
    } else {
        write_civilization(h, &file, true, sim_world);
        Ok(())
    }
}

/// The current player's civilization written to the user's file `name`, over the one that is there. The end of a
/// campaign's scenario saves it from the physics thread: the civilization the player may be editing meanwhile is not
/// touched.
pub fn save_player_civilization<H: CivGame>(h: &mut H, name: &[u8], sim_world: &mut ee_sim::World) {
    let edit = Editable::of_player(h, sim_world);
    write_edit(h, &saved_file(name), Some(&edit), sim_world);
}

/// The file of the civilization saved as `name`.
fn saved_file(name: &[u8]) -> Vec<u8> {
    [name, b".civ"].concat()
}

/// Ask only when the language has the text.
fn ask<H: CivGame>(h: &mut H, text: u32, question: CivQuestion) -> BuilderResult {
    let message = h.string(text).found().ok_or(BuilderError::MissingText)?;
    h.ask(&message, question);
    Ok(())
}

/// `CivBuilderWriteCivilization`: the edited civilization written to `file`; the builder's form closed after a clean
/// write when asked (`close`).
fn write_civilization<H: CbHost>(h: &mut H, file: &[u8], close: bool, sim_world: &mut ee_sim::World) {
    let edit = h.edited();
    if write_edit(h, file, edit.as_deref(), sim_world) && close {
        h.close_top_form();
    }
}

/// An edit written to `file` (the keyed text, or the legacy form when an upgrade has no key), the scenario editor's
/// players using that file told to reload it, an error shown. Whether it was written.
fn write_edit<H: CivGame>(h: &mut H, file: &[u8], edit: Option<&Editable>, sim_world: &mut ee_sim::World) -> bool {
    let (name, upgrades) = edit.map(|e| (e.name(), e.copy_upgrade_ids(h, sim_world))).unwrap_or_default();
    let bytes = keyed_text(h, &name, &upgrades, sim_world).unwrap_or_else(|| legacy_file(&name, &upgrades));
    if let Err(error) = h.write_saved_file(file, &bytes) {
        let message = h.string(match error {
            SaveError::Name => IDS_INVALID_FILE_NAME,
            SaveError::Create => IDS_ERROR_CREATING_FILE,
            SaveError::Write => IDS_ERROR_SAVING_FILE,
        });
        if !message.text.is_empty() {
            h.message(&message.text);
        }
        return false;
    }
    if edit.is_some_and(Editable::is_of_scenario_editor) {
        h.reload_players(file, sim_world);
    }
    true
}

/// The keyed text of a civilization, `None` when an upgrade has no key.
fn keyed_text<H: CivGame>(
    h: &mut H,
    name: &[u8],
    upgrades: &[CivUpgrade],
    sim_world: &ee_sim::World,
) -> Option<Vec<u8>> {
    let keys: Vec<Vec<u8>> = upgrades.iter().map(|&u| h.upgrade_key(u, sim_world)).collect::<Option<_>>()?;
    Some(keyed_file(&h.quote(name), &keys))
}

/// `CivBuilderLoadCivilization`: a civilization file (the game's, else the user's) into the builder: the edit reset
/// and named, every bought upgrade returned, its upgrades bought.
fn load_civilization<H: CbHost>(h: &mut H, name: &[u8], sim_world: &ee_sim::World) -> BuilderResult {
    let civilization = h.load_civilization_file(name, sim_world).map_err(BuilderError::File)?;
    if let Some(e) = h.edited() {
        e.reset_to_start(h, sim_world);
        e.set_name(&civilization.name);
    }
    with_state(h, |s| s.premade_loaded = true);
    return_all_upgrades(h, sim_world);
    for u in civilization.upgrades {
        let _ = buy_upgrade(h, Some(u), sim_world);
    }
    Ok(())
}

/// `CivBuilderEditCurrentCivilization`: the current player's civilization edited.
fn edit_current_civilization<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) {
    let edit = Editable::of_player(h, sim_world);
    h.set_edited(Some(Arc::new(edit)));
}

/// `CivBuilderOpenForm`: the builder for the current player (its buttons by the kind of
/// game), its lists, name and points shown, its sounds loaded.
fn open_form<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) -> BuilderResult {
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
    h.forms(|m| m.open_buttons = Some(buttons));
    h.push(BuilderForm::Builder, sim_world);
    load_sounds(h);
    let Some(e) = h.edited() else { return Err(BuilderError::NotFound) };
    let upgrades = e.civilization_upgrades(h, sim_world);
    fill_upgrade_lists(h, &upgrades, sim_world);
    let name = h.campaign_name(sim_world).unwrap_or_else(|| e.name());
    set_name(h, &name);
    show_edit_points(h, &e, sim_world);
    set_blinking(h, false);
    Ok(())
}

/// `CivBuilderShowLoad`: the load dialog, or the message that the civilization may no longer change.
fn show_load<H: CbHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    if can_change(h, sim_world) {
        show_file_dialog(h, FileDialog::Load, sim_world);
        Ok(())
    } else {
        let refused = h.string(IDS_YOU_CANT_LOAD_CIVILIZATION_AFTER);
        h.message(&refused.text);
        if refused.missing {
            Err(BuilderError::MissingText)
        } else {
            Ok(())
        }
    }
}

/// Only unpause on close if this builder acquired the pause. A failure also clears an old flag.
fn pause_for_builder<H: CbHost>(h: &mut H) -> BuilderResult {
    let paused = h.pause();
    with_state(h, |s| s.paused = matches!(paused, Ok(true)));
    paused.map(|_| ())
}

/// `CivBuilderEditCivilization`: the game paused, the builder opened on the current player's civilization, which
/// is then chosen.
pub fn edit_civilization<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) -> BuilderResult {
    pause_for_builder(h)?;
    edit_current_civilization(h, sim_world);
    open_form(h, camera, sim_world)?;
    h.set_civilization_chosen(sim_world);
    Ok(())
}

/// `CivBuilderCreateCivilization`: the game paused, the builder opened on a new civilization made from `civ`
/// (unlimited points with the free camera). The scenario editor's players read their files again after it.
pub(crate) fn create_civilization<H: CbHost>(
    h: &mut H,
    camera: &ee_render::camera::GameCamera,
    civ: CivSource,
    sim_world: &mut ee_sim::World,
) -> BuilderResult {
    pause_for_builder(h)?;
    let edit = Editable::new(h, Some(civ), PlayerId::GAIA, Some(camera.free()), sim_world);
    h.set_edited(Some(Arc::new(edit)));
    open_form(h, camera, sim_world)
}

/// `CivBuilderBuyUpgrade`: an upgrade (the selected available one when `None`) bought and the points shown; the
/// refused sound when it is not affordable.
fn buy_upgrade<H: CbHost>(h: &mut H, upgrade: Option<CivUpgrade>, sim_world: &ee_sim::World) -> BuilderResult {
    if !can_change(h, sim_world) {
        return Err(BuilderError::NotAllowed);
    }
    let chosen = match upgrade.map_or_else(|| selected_line(h, UpgradeList::Available), SelectedLine::Upgrade) {
        SelectedLine::Upgrade(chosen) => Some(chosen),
        // (refused, with the sound)
        SelectedLine::Heading => None,
        SelectedLine::None => return Err(BuilderError::NotFound),
    };
    let Some(e) = h.edited() else { return Ok(()) };
    if chosen.is_some_and(|chosen| e.add_upgrade(h, chosen, sim_world)) {
        move_to(h, Move::Buy, upgrade, sim_world);
        show_edit_points(h, &e, sim_world);
    } else {
        if let Some(sound) = with_state(h, |s| s.refused_sound) {
            h.play_sound(sound);
        }
    }
    Ok(())
}

/// `CivBuilderReturnUpgrade`: the selected bought upgrade sold back, unless the civilization owned it before the
/// edit.
fn return_upgrade<H: CbHost>(h: &mut H, sim_world: &ee_sim::World) -> BuilderResult {
    if !can_change(h, sim_world) {
        return Err(BuilderError::NotFound);
    }
    let line = selected_line(h, UpgradeList::Bought);
    if line == SelectedLine::None {
        return Err(BuilderError::NotFound);
    }
    let Some(e) = h.edited() else { return Err(BuilderError::NotFound) };
    if let SelectedLine::Upgrade(upgrade) = line {
        if e.civilization_upgrades(h, sim_world).contains(&upgrade) {
            return Err(BuilderError::NotFound);
        }
        e.remove_upgrade(h, upgrade, sim_world);
    }
    move_to(h, Move::Return, None, sim_world);
    show_edit_points(h, &e, sim_world);
    Ok(())
}

/// `CivBuilderDeleteSelected`: the file selected in the dialog deleted; a failure shown.
fn delete_selected<H: CbHost>(h: &mut H, dialog: FileDialog) {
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

/// A question's Yes.
pub fn answer<H: CbHost>(h: &mut H, question: CivQuestion, sim_world: &mut ee_sim::World) {
    match question {
        CivQuestion::Overwrite { file } => write_civilization(h, &file, OVERWRITE_CLOSE, sim_world),
        CivQuestion::Delete(dialog) => delete_selected(h, dialog),
        CivQuestion::Accept => accept_changes(h, sim_world),
    }
}

// ---------------------------------------------------------------------------------------------- the events' host

/// The builder's helpers for an event on one of its forms.
pub struct BuilderEvent<H> {
    pub host: H,
    /// The event's form.
    pub form: BuilderForm,
}

impl<H: CbHost> CivBuilderHost for BuilderEvent<H> {
    fn form(&self) -> BuilderForm {
        self.form
    }
    fn is_multiplayer(&mut self) -> bool {
        self.host.is_multiplayer()
    }
    fn show_name_dialog(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult {
        show_name_dialog(&mut self.host, sim_world);
        Ok(())
    }
    fn typed_name(&mut self, field: NameField) -> BuilderResult<Vec<u8>> {
        Ok(typed_name(&mut self.host, field))
    }
    fn accept_name(&mut self) -> BuilderResult {
        accept_name(&mut self.host)
    }
    fn close(&mut self, apply: bool, sim_world: &mut ee_sim::World) -> BuilderResult {
        close(&mut self.host, apply, sim_world);
        Ok(())
    }
    fn save_as(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult {
        save_as(&mut self.host, sim_world)
    }
    fn show_load(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult {
        show_load(&mut self.host, sim_world)
    }
    fn show_save(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult {
        show_save_dialog(&mut self.host, sim_world);
        Ok(())
    }
    fn selected_file(&mut self, dialog: FileDialog) -> Result<Vec<u8>, NoFile> {
        // the load list is any form's, the save list on the event's form
        if dialog == FileDialog::Save && self.form != BuilderForm::Save {
            return Err(NoFile::NoList);
        }
        selected_file(&mut self.host, dialog).ok_or(NoFile::NoSelection)
    }
    fn set_name_from_civilization(&mut self) -> BuilderResult {
        let name = self.host.edited().map(|e| e.name()).unwrap_or_default();
        self.set_name(&name)
    }
    fn close_form(&mut self) -> BuilderResult {
        self.host.close_top_form();
        Ok(())
    }
    fn is_unchanged(&mut self, sim_world: &ee_sim::World) -> bool {
        self.host.edited().is_some_and(|e| e.is_unchanged(&mut self.host, sim_world))
    }
    fn save_name_selected(&mut self) -> BuilderResult {
        save_name_selected(&mut self.host)
    }
    fn can_change(&mut self, sim_world: &ee_sim::World) -> bool {
        can_change(&mut self.host, sim_world)
    }
    fn reset_selection(&mut self, list: UpgradeList) -> BuilderResult {
        if self.form != BuilderForm::Builder {
            return Err(BuilderError::NotFound);
        }
        self.host.forms(|m| civ_list::reset_selection(m.upgrades(list)));
        Ok(())
    }
    fn is_locked(&mut self) -> bool {
        with_state(&mut self.host, |s| s.locked)
    }
    fn buy(&mut self, sim_world: &ee_sim::World) -> BuilderResult {
        buy_upgrade(&mut self.host, None, sim_world)
    }
    fn return_upgrade(&mut self, sim_world: &ee_sim::World) -> BuilderResult {
        return_upgrade(&mut self.host, sim_world)
    }
    fn points_left(&mut self) -> u32 {
        self.host.edited().map_or(0, |e| e.points_left())
    }
    fn ask_accept(&mut self) -> BuilderResult {
        ask(&mut self.host, IDS_YOU_HAVE_NOT_SPENT_ALL, CivQuestion::Accept)
    }
    fn accept_changes(&mut self, sim_world: &mut ee_sim::World) {
        accept_changes(&mut self.host, sim_world);
    }
    fn ask_delete(&mut self, dialog: FileDialog) -> BuilderResult {
        ask(&mut self.host, IDS_ARE_YOU_SURE_YOU_WANT_TO_DELETE, CivQuestion::Delete(dialog))
    }
    fn clean_up(&mut self) {
        self.host.set_edited(None);
    }
    fn show_button(&mut self, button: BuilderButton, shown: bool) {
        self.host.forms(|m| m.show_button(button, shown));
    }
    fn show_points(&mut self, shown: bool) {
        show_points(&mut self.host, shown);
    }
    fn set_naming_a_save(&mut self, on: bool) -> bool {
        with_state(&mut self.host, |s| std::mem::replace(&mut s.naming_a_save, on))
    }
    fn set_civilization_name(&mut self, name: &[u8]) {
        if let Some(e) = self.host.edited() {
            e.set_name(name);
        }
    }
    fn set_name(&mut self, name: &[u8]) -> BuilderResult {
        set_name(&mut self.host, name);
        Ok(())
    }
    fn load_civilization(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> BuilderResult {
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
