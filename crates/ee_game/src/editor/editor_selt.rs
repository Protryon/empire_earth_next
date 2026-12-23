//! Scenario editor load thread, media updates and scenario text import and export.
//! Localization requests carry the filename captured from the instructions model.
//! Each probe and queued action opens a separate file in the scenario directory.

// (the casts of the C `unsigned long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

#[path = "editor_selt_queue.rs"]
pub(crate) mod queue;
use crate::editor::editor_players::GAIA;
use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::world_form::FormKey;
use ee_base::fs::FileHandle;
use ee_base::util::fp;
use ee_sim::ids::PlayerId;
use queue::{Command, Inbox};

use crate::hud::hud_direct::{atoi, resource_string};

/// The trigger text files' version (`{Version_1}`; the original's `gSETextVersion` 0x4c2cb8, .data = 1).
pub const EE_SCREENS_SELT_TEXT_VERSION: u32 = 1;
/// A dialog and the resulting action each own the chosen scenario filename.
/// The open file and its stream never cross a thread or outlive a single operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Localization {
    Export(Vec<u8>),
    Import { file: Vec<u8>, validate: bool },
}

/// The trigger text's file, the scenario it belongs to and the dialogs. A file is one that `new_file` made.
pub(crate) trait TextHost {
    /// The name typed on the Instructions page.
    fn typed_name(&mut self, form: Option<FormKey>) -> Vec<u8>;
    /// The file `name` of the scenarios' directory, not open yet.
    fn new_file(&mut self, name: &[u8]) -> FileHandle;
    fn delete_file(&mut self, file: FileHandle);
    /// Whether the file opened.
    fn open(&mut self, file: FileHandle, mode: OpenMode) -> bool;
    fn close(&mut self, file: FileHandle);
    /// The next line, `None` at the end of the file.
    fn read_line(&mut self, file: FileHandle) -> Option<Vec<u8>>;
    /// Whether the version header was written.
    fn write_header(&mut self, file: FileHandle) -> bool;

    /// The scenario's text to the file and back; whether it succeeded.
    fn export_text(&mut self, file: FileHandle) -> bool;
    fn import_text(&mut self, file: FileHandle, version: u32, validate: bool) -> bool;
    /// What the last import that failed found.
    fn import_errors(&mut self) -> Vec<Vec<u8>>;
    /// Whether the scenario's text was last exported to another file, and the file remembered.
    fn is_new_export_name(&mut self, file: FileHandle) -> bool;
    fn set_export_name(&mut self, file: FileHandle);
    /// The active tab's edits stored before an export, and the tab filled again after an import.
    fn store_group(&mut self);
    fn resume_group(&mut self);

    fn message(&mut self, text: &[u8]);
    /// Queue the job now, or once the question is answered with yes.
    fn post(&mut self, job: Localization);
    fn ask(&mut self, job: Localization, question: &[u8]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenMode {
    Read,
    Write,
}

impl Localization {
    pub(crate) fn run<H: TextHost + ?Sized>(&self, h: &mut H) {
        match self {
            Self::Export(name) => {
                let file = h.new_file(name);
                export(h, file);
                h.delete_file(file);
            }
            Self::Import { file: name, validate } => {
                let file = h.new_file(name);
                import(h, file, name, *validate);
                h.delete_file(file);
            }
        }
    }
}

/// Work for the load thread. A loaded object stays referenced until the thread has handled it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LoadJob {
    /// The editor closes. This and the tests end the thread.
    Quit,
    /// The scenario saved and tested, or tested as it was loaded.
    TestFromEditor,
    TestFromGame,
    /// The placement ghost of a unit class, by its index.
    Ghost {
        class: u32,
        player: PlayerId,
    },
    ReloadTech {
        player: PlayerId,
        full: bool,
    },
    /// The player's unit media and the first `count` epochs' technology media.
    LoadEpochs {
        player: PlayerId,
        count: u32,
    },
    UnloadEpochs {
        player: PlayerId,
        count: u32,
    },
    LoadTerrain(u32),
    UnloadTerrain(u32),
    PostEvent(UiEvent),
    ShowLoaded(usize),
}

/// The world, the media and the user interface as the load thread uses them. A `player` is a player's handle.
pub(crate) trait LoadHost {
    /// Hold the world's read or write lock over the whole of `work`.
    fn reading<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R;
    fn writing<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R;
    /// 0 for a slot without a player.
    fn player(&mut self, slot: PlayerId) -> usize;
    fn class(&mut self, index: u32) -> Option<PlacementClass>;
    fn terrain(&mut self, index: u32) -> Option<TerrainMedia>;
    fn has_map(&mut self) -> bool;
    fn epoch_titles(&mut self) -> ee_sim::tech::tech_ids::EpochTitles;

    /// Load the media, or unload them.
    fn all_media(&mut self, player: usize, load: bool);
    fn epoch_media(&mut self, player: usize, epoch: u32, load: bool);
    fn class_media(&mut self, player: usize, class: i32, load: bool);
    fn class_buttons(&mut self, player: usize, class: i32, load: bool);
    fn terrain_mesh(&mut self, terrain: usize, load: bool);

    /// Make the ghost at the mouse, turned as the Units tab's when `turned`.
    fn make_ghost(&mut self, player: usize, unit_type: i32, turned: bool);
    fn reload_tech(&mut self, player: usize, full: bool);
    fn flush_placements(&mut self);
    fn add_pending_units(&mut self, player: usize);
    fn remove_killed_units(&mut self, player: usize);
    fn release_pending_units(&mut self, player: usize);

    /// Show what is loading, nothing when empty.
    fn show_progress(&mut self, text: &[u8]);
    fn leave_editor(&mut self);
    fn test_from_editor(&mut self);
    fn test_from_game(&mut self);
    fn post_event(&mut self, event: UiEvent);
    fn show_loaded(&mut self, object: usize);
    fn release_object(&mut self, object: usize);
}

// ---- the numbers
/// The strings (ee/EEStringIDs.h; EESELoadThread.cpp asserts them).
pub const EE_SCREENS_SELTX_IDS_LOADING_EPOCH_FOR_PLAYER: i64 = 30297;
pub const EE_SCREENS_SELTX_IDS_LOADING_FOR_PLAYER: i64 = 30298;
pub const EE_SCREENS_SELTX_IDS_LOADING_TERRAIN: i64 = 31527;
pub const EE_SCREENS_SELTX_IDS_YOU_MUST_ENTER_FILE_NAME_BEFORE: i64 = 10015;
pub const EE_SCREENS_SELTX_IDS_REPLACE_FILE_ON_DISK: i64 = 10018;
pub const EE_SCREENS_SELTX_IDS_FILE_NAME_NOT_FOUND: i64 = 10019;
pub const EE_SCREENS_SELTX_IDS_FILE_ERROR: i64 = 10024;
pub const EE_SCREENS_SELTX_IDS_FILE_EXPORTED_SUCCESSFULLY: i64 = 10025;
pub const EE_SCREENS_SELTX_IDS_EXPORTED_FILE_NAME_HAS_CHANGED: i64 = 10026;
pub const EE_SCREENS_SELTX_IDS_FILE_IMPORTED_SUCCESSFULLY: i64 = 10031;
pub const EE_SCREENS_SELTX_IDS_IMPORTING_FILE_REPLACES_ALL_TEXT: i64 = 10032;
pub const EE_SCREENS_SELTX_IDS_FOLLOWING_ERRORS_OCCURRED_WHILE_IMPORTING: i64 = 10033;
pub const EE_SCREENS_SELTX_IDS_LCL_FILE_HAS_INVALID_VERSION: i64 = 10057;
/// The instructions screen's localization edit box (`kSEInstructionsLocalizationEditBox`).
pub const EE_SCREENS_SELTX_LOCALIZATION_EDIT: i64 = 0x45b;
/// A terrain type, the string of its name and the unit classes it needs.
#[derive(Clone, Debug)]
pub struct TerrainMedia {
    pub terrain: usize,
    pub name_id: i32,
    pub classes: Box<[i32]>,
}

/// Values copied while holding the world read lock. No class borrow survives the unlock.
#[derive(Default, Clone, Copy, Debug)]
pub struct PlacementClass {
    pub name_id: i64,
    pub unit_type: i32,
    pub land_building: bool,
}

/// `gResource->GetString(id, out)`: the string, or `out` left as it was when there is none.
fn get_string(id: i64, out: &mut Vec<u8>) {
    if let Some(s) = resource_string(id) {
        *out = s.to_vec();
    }
}

/// One argument of [`c_format`].
pub enum EeScreensSeltArg<'a> {
    Text(&'a [u8]),
    Number(i64),
}

/// The CRT's `sprintf` over the conversions the loading lines use: `%s`, `%d` / `%i` / `%ld` (the `int`), `%u` /
/// `%lu`, `%%`; any other conversion is copied as written.
pub fn c_format(format: &[u8], args: &[EeScreensSeltArg]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut next = args.iter();
    let mut i = 0;
    while i < format.len() {
        let c = format[i];
        if c != b'%' {
            out.push(c);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < format.len() && format[j] == b'l' {
            j += 1;
        }
        match format.get(j) {
            Some(b'%') if j == i + 1 => out.push(b'%'),
            Some(b's') => {
                if let Some(EeScreensSeltArg::Text(t)) = next.next() {
                    out.extend_from_slice(t);
                }
            }
            Some(b'd') | Some(b'i') => {
                if let Some(EeScreensSeltArg::Number(n)) = next.next() {
                    out.extend_from_slice((*n as i32).to_string().as_bytes());
                }
            }
            Some(b'u') => {
                if let Some(EeScreensSeltArg::Number(n)) = next.next() {
                    out.extend_from_slice((*n as u32).to_string().as_bytes());
                }
            }
            Some(_) => out.extend_from_slice(&format[i..=j]),
            None => {
                out.extend_from_slice(&format[i..]);
                j = format.len();
            }
        }
        i = j + 1;
    }
    out
}

// ------------------------------------------------------------------------------------------------ the load thread

/// Return the references retained by the editor for a job that never ran.
fn discard<H: LoadHost>(h: &mut H, item: Command) {
    match item {
        Command::Job(LoadJob::ShowLoaded(object)) => h.release_object(object),
        Command::Job(_) | Command::Barrier(_) => {}
    }
}

/// Run the jobs as they come, rounding to the nearest. Between jobs the thread waits without the world: a host's call
/// takes its write lock, and a sleep under it kept the graphics thread from drawing.
pub(crate) fn main<H: LoadHost>(h: &mut H, inbox: Inbox) {
    while let Some(item) = inbox.wait() {
        fp::round_to_nearest();
        match item {
            Command::Job(job) => {
                let last = matches!(job, LoadJob::Quit | LoadJob::TestFromEditor | LoadJob::TestFromGame);
                run_job(h, job);
                if last {
                    break;
                }
            }
            Command::Barrier(reply) => {
                let _ = reply.send(());
            }
        }
    }
    inbox.close();
    while let Some(item) = inbox.receive() {
        discard(h, item);
    }
}

/// `EESELoadThread::HandleMessage`.
fn run_job<H: LoadHost>(h: &mut H, job: LoadJob) {
    match job {
        LoadJob::Quit => h.leave_editor(),
        LoadJob::TestFromEditor => h.test_from_editor(),
        LoadJob::TestFromGame => h.test_from_game(),
        LoadJob::Ghost { class, player } => make_ghost(h, class, player),
        LoadJob::ReloadTech { player, full } => reload_tech(h, player, full),
        LoadJob::LoadEpochs { player, count } => load_epochs(h, player, count),
        LoadJob::UnloadEpochs { player, count } => unload_epochs(h, player, count),
        LoadJob::LoadTerrain(index) => load_terrain(h, index),
        LoadJob::UnloadTerrain(index) => unload_terrain(h, index),
        LoadJob::PostEvent(event) => h.post_event(event),
        LoadJob::ShowLoaded(object) => {
            h.show_loaded(object);
            h.release_object(object);
        }
    }
}

/// `Handle406`: "Loading <epoch>" is shown for each epoch.
fn load_epochs<H: LoadHost>(h: &mut H, slot: PlayerId, count: u32) {
    let (mut format, mut text, mut name) = (Vec::new(), Vec::new(), Vec::new());
    let player = h.reading(|h| h.player(slot));
    get_string(EE_SCREENS_SELTX_IDS_LOADING_EPOCH_FOR_PLAYER, &mut format);
    let line =
        |name: &[u8]| c_format(&format, &[EeScreensSeltArg::Text(name), EeScreensSeltArg::Number(slot.raw().into())]);
    let titles = (!format.is_empty()).then(|| h.epoch_titles());
    if let Some(titles) = &titles {
        get_string(i64::from(titles.title_id(0)), &mut name);
        text = line(&name);
    }
    h.show_progress(&text);
    h.all_media(player, true);
    for epoch in 0..count {
        if let Some(titles) = &titles {
            get_string(i64::from(titles.title_id(epoch as i32)), &mut name);
            text = line(&name);
        }
        h.show_progress(&text);
        h.epoch_media(player, epoch, true);
    }
    h.show_progress(b"");
}

/// The terrain type, when there is one and a map to load it for.
fn terrain<H: LoadHost>(h: &mut H, index: u32) -> Option<TerrainMedia> {
    let media = h.terrain(index)?;
    h.has_map().then_some(media)
}

/// `Handle408`: a terrain type and its unit classes' media and buttons loaded for player 0, "Loading <terrain>" shown.
fn load_terrain<H: LoadHost>(h: &mut H, index: u32) {
    let player = h.player(GAIA);
    let Some(media) = terrain(h, index) else { return };
    let format = string(EE_SCREENS_SELTX_IDS_LOADING_TERRAIN);
    let name = string(i64::from(media.name_id));
    h.show_progress(&c_format(&format, &[EeScreensSeltArg::Text(&name)]));
    terrain_media(h, player, &media, true);
    h.show_progress(b"");
}

/// `Handle409`: the same unloaded.
fn unload_terrain<H: LoadHost>(h: &mut H, index: u32) {
    let player = h.player(GAIA);
    let Some(media) = terrain(h, index) else { return };
    terrain_media(h, player, &media, false);
}

fn terrain_media<H: LoadHost>(h: &mut H, player: usize, media: &TerrainMedia, load: bool) {
    h.terrain_mesh(media.terrain, load);
    for &class in media.classes.iter() {
        if h.class(class as u32).is_some() {
            h.class_media(player, class, load);
            h.class_buttons(player, class, load);
        }
    }
}

/// Same class-body selection as the simulation's IsLandBuilding dispatcher.
pub fn is_land_building(category: u32) -> bool {
    ee_sim::units::cls_dispatch::is_land_building(category as usize)
}

/// `Handle402`: a unit class's media loaded for a player, its placement ghost made at the mouse (turned as the unit
/// tab's unless it is a land building), the media unloaded again.
fn make_ghost<H: LoadHost>(h: &mut H, class: u32, slot: PlayerId) {
    let (mut format, mut name, mut text) = (Vec::new(), Vec::new(), Vec::new());
    let (class, player) = h.reading(|h| (h.class(class), h.player(slot)));
    let Some(class) = class else { return };
    if player == 0 {
        return;
    }
    get_string(EE_SCREENS_SELTX_IDS_LOADING_FOR_PLAYER, &mut format);
    get_string(class.name_id, &mut name);
    if !format.is_empty() {
        text = c_format(&format, &[EeScreensSeltArg::Text(&name), EeScreensSeltArg::Number(slot.raw().into())]);
    }
    h.show_progress(&text);
    h.class_media(player, class.unit_type, true);
    h.make_ghost(player, class.unit_type, !class.land_building);
    h.class_media(player, class.unit_type, false);
    h.show_progress(b"");
}

/// `Handle403`: the player's tech tree reloaded under the world's write lock, its pending and killed units settled.
fn reload_tech<H: LoadHost>(h: &mut H, slot: PlayerId, full: bool) {
    h.writing(|h| {
        let player = h.player(slot);
        h.reload_tech(player, full);
        h.flush_placements();
        h.add_pending_units(player);
        h.remove_killed_units(player);
        h.release_pending_units(player);
    });
}

/// `Handle407`: the player's unit media and the first `count` epochs' tech media unloaded.
fn unload_epochs<H: LoadHost>(h: &mut H, slot: PlayerId, count: u32) {
    let player = h.reading(|h| h.player(slot));
    h.all_media(player, false);
    for epoch in 0..count {
        h.epoch_media(player, epoch, false);
    }
}

// ------------------------------------------------------------------------------------------- the text actions

fn string(id: i64) -> Vec<u8> {
    let mut s = Vec::new();
    get_string(id, &mut s);
    s
}

/// `EESEIAExport::Virtual4`: the scenario's text written to the chosen file under its version header, the success
/// (and a changed file name) or a file error shown.
fn export<H: TextHost + ?Sized>(h: &mut H, file: FileHandle) {
    let mut error = Vec::new();
    if h.open(file, OpenMode::Write) {
        h.store_group();
        if h.write_header(file) {
            if h.export_text(file) {
                let mut text = string(EE_SCREENS_SELTX_IDS_FILE_EXPORTED_SUCCESSFULLY);
                if h.is_new_export_name(file) {
                    get_string(EE_SCREENS_SELTX_IDS_EXPORTED_FILE_NAME_HAS_CHANGED, &mut error);
                    text.push(b'\n');
                    text.extend_from_slice(&error);
                }
                h.set_export_name(file);
                h.message(&text);
            } else {
                get_string(EE_SCREENS_SELTX_IDS_FILE_ERROR, &mut error);
                h.message(&error);
            }
            h.close(file);
            return;
        }
        h.close(file);
    }
    get_string(EE_SCREENS_SELTX_IDS_FILE_ERROR, &mut error);
    h.message(&error);
}

/// Bind the filename at the time of the click. A later edit must not change a pending answer.
fn chosen_name<H: TextHost + ?Sized>(h: &mut H, form: Option<FormKey>) -> Option<Vec<u8>> {
    let mut name = h.typed_name(form);
    if name.is_empty() {
        h.message(&string(EE_SCREENS_SELTX_IDS_YOU_MUST_ENTER_FILE_NAME_BEFORE));
        return None;
    }
    name.extend_from_slice(b".lcl");
    Some(name)
}

/// `EESEIEExport::ProcessEvent`: the export to `data\Scenarios\<name>.lcl`, asking first when the file exists.
pub(crate) fn export_event<H: TextHost + ?Sized>(h: &mut H, form: Option<FormKey>) {
    let Some(name) = chosen_name(h, form) else { return };
    let file = h.new_file(&name);
    if h.open(file, OpenMode::Read) {
        h.close(file);
        h.ask(Localization::Export(name), &string(EE_SCREENS_SELTX_IDS_REPLACE_FILE_ON_DISK));
    } else {
        h.post(Localization::Export(name));
    }
    h.delete_file(file);
}

/// `EESEIEImport::ProcessEvent`: asks to confirm the import of `data\Scenarios\<name>.lcl` (validating first).
pub(crate) fn import_event<H: TextHost + ?Sized>(h: &mut H, form: Option<FormKey>) {
    let Some(name) = chosen_name(h, form) else { return };
    let file = h.new_file(&name);
    if h.open(file, OpenMode::Read) {
        let question = string(EE_SCREENS_SELTX_IDS_IMPORTING_FILE_REPLACES_ALL_TEXT);
        h.ask(Localization::Import { file: name, validate: true }, &question);
        h.close(file);
    } else {
        h.message(&string(EE_SCREENS_SELTX_IDS_FILE_NAME_NOT_FOUND));
    }
    h.delete_file(file);
}

/// The `{Version_n}` header's number: the text after the first `{Version_` up to the next `}`, `None` without both.
pub fn header_version(line: &[u8]) -> Option<u32> {
    const TAG: &[u8] = b"{Version_";
    let start = line.windows(TAG.len()).position(|w| w == TAG)? + TAG.len();
    let rest = &line[start..];
    let end = rest.iter().position(|&c| c == b'}')?;
    Some(atoi(&rest[..end]) as u32)
}

/// `EESEIAImport::Virtual4`: the trigger text read from the file after its version header is checked; a validation
/// run lists the errors and asks to import anyway; the file closed on every path.
fn import<H: TextHost + ?Sized>(h: &mut H, file: FileHandle, name: &[u8], validate: bool) {
    let mut line = Vec::new();
    if h.open(file, OpenMode::Read) {
        line = h.read_line(file).unwrap_or_default();
        if let Some(version) = header_version(&line).filter(|&v| v <= EE_SCREENS_SELT_TEXT_VERSION) {
            if h.import_text(file, version, validate) {
                h.message(&string(EE_SCREENS_SELTX_IDS_FILE_IMPORTED_SUCCESSFULLY));
            } else if validate {
                get_string(EE_SCREENS_SELTX_IDS_FOLLOWING_ERRORS_OCCURRED_WHILE_IMPORTING, &mut line);
                line.extend_from_slice(b"\n\n");
                for error in h.import_errors() {
                    line.extend_from_slice(&error);
                    line.extend_from_slice(b"\n\n");
                }
                h.ask(Localization::Import { file: name.to_vec(), validate: false }, &line);
            }
            h.resume_group();
            h.close(file);
            return;
        }
        get_string(EE_SCREENS_SELTX_IDS_LCL_FILE_HAS_INVALID_VERSION, &mut line);
    } else {
        get_string(EE_SCREENS_SELTX_IDS_FILE_ERROR, &mut line);
    }
    h.close(file);
    h.message(&line);
}

#[cfg(test)]
#[path = "editor_selt_tests.rs"]
mod tests;
