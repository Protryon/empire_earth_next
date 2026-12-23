//! Saving and loading a game (was EESaveLoad.cpp, 0x14c6b1..0x14e839, and EEGameStateLoader.cpp, 0x14a009..0x14ac35):
//! the save's chunk list and header, the chunks' write, the auto-saves' trim, the sound muted around a save or a
//! load, the save file's open, the file's validation and header check, the lobby's check of a save's players, and
//! the loader (the chunks restored into the game state in tag order, the players moved into it, one chunk read out of
//! a file).

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast, clippy::bool_comparison)]

use crate::sim_world::ReleasedWorld;

use ee_base::fs::FileHandle;
use ee_base::math::types::Ge3DPoint;
use ee_sim::save_versions::LoadSource;
use ee_sim::world::restore::Restorable;

use super::persistent::{Pf, SaveChunk, SavedObject, PF_OK};
use super::P;

use ee_base::fs::ResultCode as _;

/// The string ids (ee/EEStringIDs.h, ee/EESaveLoad.h; cpp_consts_tests.rs checks them).
pub(super) const PS_IDS_FILE_COULDNT_BE_OPENED: i64 = 7152;
pub(super) const PS_IDS_SAVE_GAME_INCOMPATIBLE: i64 = 7154;
pub(super) const PS_IDS_SAVE_GAME_INVALID_DATA: i64 = 7156;
pub(super) const PS_IDS_SAVE_GAME_MISSING_DATA: i64 = 7157;
pub(super) const PS_IDS_TOO_MANY_PLAYERS_IN_LOBBY: i64 = 10034;
pub(super) const PS_IDS_PLAYER_NOT_IN_SAVED: i64 = 10037;
pub(super) const PS_IDS_SAVED_GAME_REQUIRES_PLAYERS: i64 = 10038;
pub(super) const PS_IDS_TOO_MANY_PLAYERS_TO_PLAY: i64 = 10039;
pub(super) const PS_IDS_NOT_VALID_MULTIPLAYER_SCENARIO: i64 = 10040;
pub(super) const PS_IDS_ERROR_CREATING_FILE: i64 = 10049;
pub(super) const PS_IDS_ERROR_SAVING_FILE: i64 = 10050;
pub(super) const PS_IDS_INVALID_FILE_NAME: i64 = 10068;
pub(super) const PS_IDS_FILE_NEEDS_OTHER_CONTENT: i64 = ee_base::string_ids::IDS_FILE_NEEDS_OTHER_CONTENT as i64;
pub(super) const PS_KEESL_SAVE_GAME_INVALID: i64 = 0x1bf1;

/// The chunk tags (ee/EEPersistentTag.h): `kPersistentChecksum` .. `kPersistentCalamities`.
pub(super) const PS_TAG_CHECKSUM: i64 = 1;
pub(super) const PS_TAG_SEED: i64 = 2;
pub(super) const PS_TAG_CAMERA: i64 = 3;
pub(super) const PS_TAG_MAP: i64 = 4;
pub(super) const PS_TAG_PLAYERS: i64 = 5;
pub(super) const PS_TAG_SCENARIO: i64 = 6;
pub(super) const PS_TAG_WORLD: i64 = 7;
pub(super) const PS_TAG_EFFECTS: i64 = 10;
pub(super) const PS_TAG_MULTIPLAYER: i64 = 8;
pub(super) const PS_TAG_ENVIRONMENT: i64 = 12;
pub(super) const PS_TAG_CALAMITIES: i64 = 11;

/// `kFileAccessRead`, `kFileAccessWrite`.
const PS_READ: i64 = 1;
const PS_WRITE: i64 = 2;
/// `kSlotNone`, `kSlotServer`.
const PS_SLOT_NONE: u8 = 0xff;
const PS_SLOT_SERVER: u8 = 0xfe;
/// The load result for a file that is not a valid save, or a load that failed.
const PS_NOT_LOADED: i64 = 9;

/// The volumes from before a save or a load, which `unmute` restores. A failed load leaves the sound muted.
struct Muted {
    master: f32,
    music: f32,
}

fn major() -> i64 {
    super::global_objects::kSaveGameMajorVersion as i64
}

fn minor() -> i64 {
    super::global_objects::kSaveGameMinorVersion as i64
}

/// BuildSaveGameChunks: the chunks a save writes, in chunk order (each new; the game objects only borrowed).
pub(crate) fn build_chunks(owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> Vec<SaveChunk> {
    let mut checksum = ee_base::error::checksum::ErrorChecksum::new(false);
    super::utilities::world_checksum(&mut checksum, sim_world);
    let ui = super::records::user_interface();
    let camera = super::camera_io::CameraIoHost::new(sim_world, ui.owner, &ui.owner.camera).location();
    let fields = sim_world.world_record;
    let weather = fields.mEnvironmentManager.expect("the weather of a game in play");
    vec![
        SaveChunk::Checksum(checksum),
        SaveChunk::Seed(ui.seed()),
        SavedObject::Map(super::map::map_in(sim_world)).borrowed(ui.owner),
        SaveChunk::Camera(camera),
        SavedObject::Scenario(fields.mScenarioManager as P).borrowed(ui.owner),
        SavedObject::Effects(fields.mEffectManager as P).borrowed(ui.owner),
        SavedObject::Environment(weather).borrowed(ui.owner),
        SaveChunk::Players(super::persist_parts::PlayerChunk::of_world(ui.owner, sim_world)),
        super::persistent::save_world(ui.owner, &ui.owner.camera, sim_world),
        SaveChunk::Multiplayer(owner.try_physics()),
        SaveChunk::Calamities(None),
    ]
}

/// The most bytes of player names a save's header holds.
const PLAYER_NAMES_LENGTH: usize = 255;

/// The header's player names, a space between them. A list too long for the header is cut there, inside a
/// character if need be: saves have always held it like that.
fn player_names_text(names: &[Vec<u8>]) -> Vec<u8> {
    let mut text = names.join(&b' ');
    text.truncate(PLAYER_NAMES_LENGTH);
    text
}

/// FillSaveGameHeader: name, versions, player names, date, chunk tags, scenario media strings and game options.
fn fill_header(name: &[u8], header: &super::persist_parts::Header, list: &[SaveChunk], sim_world: &ee_sim::World) {
    let players = super::message::num_players(sim_world);
    #[cfg(not(test))]
    let scenario = sim_world.world_record.mScenarioManager as P;
    let names: Vec<Vec<u8>> =
        (1..players).map(|i| super::player_name(super::records::player_at(sim_world, i as usize), sim_world)).collect();
    let date = super::persist_text::date_text();
    header.edit(|f| {
        f.mName.assign_bytes(name);
        f.mDescription.assign_bytes(b"No game description provided.");
        f.mMajorVersion = major() as u32;
        f.mMinorVersion = minor() as u32;
        f.mPlayerNames.assign_bytes(&player_names_text(&names));
        f.mDate.assign_bytes(&date);
        f.mRows = sim_world.tech().rows().clone();
        f.mChunkTypes.clear();
        f.mChunkTypes.extend(list.iter().map(SaveChunk::tag));
    });
    #[cfg(not(test))]
    if let Some(mid) = ee_sim::ids::ScenarioManagerId::from_raw(scenario as u64) {
        // `header->mMediaStrings = gWorld.mScenarioManager->mMediaStrings` (the seven strings)
        ({
            let world = sim_world;
            if let Some(mgr) = world.scenario().manager(mid) {
                header.media(|to| {
                    for (dst, src) in to.iter_mut().zip(mgr.media_strings.as_array().iter()) {
                        dst.assign_bytes(src.bytes());
                    }
                });
            }
        });
    }
    super::options::assign(
        super::records::user_interface().owner,
        header.options(),
        super::records::world_options_ptr(super::records::world_handle(&sim_world.shared)),
        sim_world,
    );
    let max_players = sim_world.world_record.mMaxPlayers as u32;
    header.edit(|f| f.mNumPlayers = max_players);
}

/// `TrimAutoSaves("AutoSave*" + gSavedGameExtension, "data\\Saved Games\\", gAutoSaveCount)`: the autosaves past
/// the preferences' count deleted.
pub fn trim_auto_saves_now() {
    let extension = super::global_objects::gSavedGameExtension.to_vec();
    let mut pattern = b"AutoSave*".to_vec();
    pattern.extend_from_slice(&extension);
    let max = super::records::with_settings(|s| s.mNumberOfAutoSaves) as u32;
    trim_auto_saves(&pattern, b"data\\Saved Games\\", max);
}

/// `TrimAutoSaves`: the files matching a pattern in a directory deleted, lowest (FSFileSpec order) first, until at
/// most `max` remain.
fn trim_auto_saves(pattern: &[u8], directory: &[u8], max: u32) {
    use ee_base::fs::spec::TempSpec;
    use ee_base::ustring::startup_path;
    let (mut dir, mut file) = (new_spec(), new_spec());
    // the list (player/tech round 12: was a C++ std::vector<FSFileSpec>): each found file's copy. Its sorted insert
    // compared two FSFileSpecs with `<`, which since LLE round 13 (FSFileSpec::operator< gone) was the specs' FILE*
    // streams (both null: never less), so every file goes last, in the directory's order
    let mut files = std::collections::VecDeque::new();
    let pattern_c = std::ffi::CString::new(pattern).unwrap_or_default();
    let volume = startup_path(false);
    let start = startup_path(true);
    dir.0.directory.assign_bytes(directory);
    let mut r = dir.0.first_file(pattern_c.as_c_str(), &mut file.0, volume, start).code() as i64;
    while r == PF_OK {
        files.push_back(TempSpec::clone_from(&file.0));
        if files.len() as u32 > max {
            if let Some(oldest) = files.pop_front() {
                let _ = oldest.0.basic_delete();
            }
        }
        r = dir.0.next_file(&mut file.0).code() as i64;
    }
}

/// `FSFileSpec()` as a Rust temporary (freed on drop): the startup volume and directory, no file, closed.
fn new_spec() -> ee_base::fs::spec::TempSpec {
    ee_base::fs::spec::TempSpec::startup()
}

/// `EEGameState::SetScenarioManager`: the old manager deleted, the new one stored.
pub(super) fn set_scenario(manager: P, sim_world: &mut ee_sim::World) {
    super::app_direct_ops::st_delete_scenario(sim_world.staged_game.fields.mScenarioManager as P, sim_world);
    sim_world.staged_game.fields.mScenarioManager = manager;
}

/// An `FSChunk` the save or the load uses (player/tech round 11: its Rust state alone, was a C++ `new FSChunk` and a
/// `std::vector<FSChunk>`), its data freed when it goes.
pub(crate) struct Chunk(ee_base::fs::Chunk);

impl Chunk {
    pub(crate) fn new() -> Chunk {
        Chunk(ee_base::fs::Chunk::new())
    }
    /// Serialize one persistent from the save list and write its chunk only on success.
    pub(crate) fn write_persistent(
        &mut self,
        item: &SaveChunk,
        mut file: FileHandle,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        let result =
            i64::from(super::persistent::save_chunk(&mut self.0, major() as u32, minor() as u32, item, sim_world));
        if result != PF_OK {
            return result;
        }
        self.0.save_to_file(&mut file).code() as i64
    }

    /// `LoadChunkFromFile(file)`.
    pub(crate) fn load_from_file(&mut self, mut file: FileHandle) -> i64 {
        self.0.load_from_file(&mut file).code() as i64
    }
}

/// The writer owns the chunk wrappers from before the header write until
/// the last payload or the first error. Individual wrappers retain their
/// existing ownership rules for game objects.
struct SaveChunks<'a>(Vec<SaveChunk>, &'a mut ee_sim::World);

impl Drop for SaveChunks<'_> {
    fn drop(&mut self) {
        for item in self.0.drain(..) {
            item.release(self.1);
        }
    }
}

fn write_chunks(list: &[SaveChunk], file: FileHandle, sim_world: &mut ee_sim::World) -> i64 {
    let mut chunks: Vec<Chunk> = list.iter().map(|_| Chunk::new()).collect();
    let mut r = PF_OK;
    for (chunk, item) in chunks.iter_mut().zip(list.iter()) {
        r = chunk.write_persistent(item, file, sim_world);
        if r != PF_OK {
            break;
        }
    }
    drop(chunks);
    r
}

/// WriteSaveGame: a whole saved game (the header, then every chunk); the first error.
pub(crate) fn write_save(
    owner: &crate::sim_world::WorldCell,
    name: &[u8],
    time: u32,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
) -> i64 {
    // The game goes on as if it had not been saved: the other players' do not know of it.
    let kept = sim_world.mods.before_save();
    sim_world.announce(ee_data::mod_events::SimEvent::GameSaving, &[]);
    let header = super::persist_parts::Header::new(sim_world);
    let list = SaveChunks(build_chunks(owner, sim_world), sim_world);
    fill_header(name, &header, &list.0, list.1);
    header.edit(|f| f.mChecksum = time);
    let mut r = super::persist_parts::save_header(&header, file) as i64;
    if r == PF_OK {
        r = write_chunks(&list.0, file, list.1);
    }
    drop(list);
    sim_world.mods.after_save(kept);
    r
}

/// `EELoadSavedGameFile`: a saved game opened from a directory, validated, and the world restarted from it with the
/// sound muted; the first error. After a host's reload that is not `quiet` the main game form is opened and its picture
/// waited for.
pub fn reload_from_directory(
    name: &[u8],
    quiet: bool,
    directory: &[u8],
    world: &mut ReleasedWorld<'_>,
    owner: &'static crate::sim_world::WorldCell,
) -> i32 {
    let mut file = new_spec();
    let r = open_save_file(&mut file.0, true, name, directory);
    if r != PF_OK {
        return r as i32;
    }
    let r = FileHandle::lend_spec(&mut file.0, |file| reload_file(file, world, owner));
    if i64::from(r) == PF_OK && !quiet && super::net::global().is_server() {
        // `gUserInterface->OpenForm(gUIManager->GetMainGameForm())`, then `gGraphics->mRenderNow->Wait(kTSWaitInfinite)`
        super::server_direct::ui_open_main_game_form();
        if let Some(graphics) = crate::rts::graphics::GraphicsId::current() {
            crate::rts::graphics::wait_render_now(graphics);
        }
    }
    r
}

/// `LoadSavedGameFile`: a saved game validated and the world restarted from it with the sound muted; 9 when the file is
/// not a valid save.
pub fn reload_file(
    file: FileHandle,
    world: &mut ReleasedWorld<'_>,
    owner: &'static crate::sim_world::WorldCell,
) -> i32 {
    let muted = mute();
    if !world.command(|sim_world| validate(file, error_message(), sim_world)) {
        return PS_NOT_LOADED as i32;
    }
    let r = reload_into_game(file, world, owner);
    if r == PF_OK {
        unmute(muted);
    }
    r as i32
}

/// `SaveGame`: the game saved to a file in a directory with the sound muted; the first error.
pub fn save_game(
    owner: &crate::sim_world::WorldCell,
    name: &[u8],
    time: u32,
    directory: &[u8],
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut file = new_spec();
    // the original reads the physics CT count into a local it never uses (0x14d080)
    let mut r = open_save_file(&mut file.0, false, name, directory);
    if r != PF_OK {
        return r as i32;
    }
    let muted = mute();
    r = save_to_file(owner, &mut file.0, name, time, sim_world);
    show_selection_areas(owner, sim_world);
    unmute(muted);
    r as i32
}

/// What a save's file is called until it is whole: its name and this.
const UNFINISHED: &[u8] = b".tmp";

/// OpenSaveFile: a file spec pointed at the startup directory plus a subdirectory and name and opened (for a save, a new
/// file beside the old one, which stays until [`finish_file`]); the load/save error message set on failure.
fn open_save_file(file: &mut ee_base::fs::spec::FileSpec, loading: bool, name: &[u8], directory: &[u8]) -> i64 {
    file.directory.append_bytes(directory);
    match open_named(file, loading, name) {
        Ok(()) => PF_OK,
        Err((error, message)) => {
            super::wstr::resource(error_message(), message);
            i64::from(error.code())
        }
    }
}

/// [`open_save_file`] in the spec's directory; the error with its message. The name can come from another player's
/// machine, so nothing is done with one that is not a plain file name.
fn open_named(
    file: &mut ee_base::fs::spec::FileSpec,
    loading: bool,
    name: &[u8],
) -> Result<(), (ee_base::fs::Error, i64)> {
    use ee_base::fs::Error;
    if !ee_base::fs::is_plain_file_name(name) {
        return Err((Error::Failed, PS_IDS_INVALID_FILE_NAME));
    }
    file.file.assign_bytes(name);
    if !loading {
        file.file.append_bytes(UNFINISHED);
        let _ = file.basic_delete(); // left by a save that never ended
        file.create()
            .map_err(|e| (e, if e == Error::Failed { PS_IDS_INVALID_FILE_NAME } else { PS_IDS_ERROR_CREATING_FILE }))?;
    }
    let access = if loading { PS_READ } else { PS_WRITE };
    file.open(access as u32).map_err(|e| {
        if !loading {
            let _ = file.basic_delete();
        }
        (e, PS_IDS_FILE_COULDNT_BE_OPENED)
    })
}

/// The end of a save: the `written` file takes the place of the old one of its name. A save that failed is removed
/// instead, and the old file stays.
fn finish_file(file: &mut ee_base::fs::spec::FileSpec, name: &[u8], written: i64) -> i64 {
    let closed = i64::from(file.close().code());
    let mut r = if written == PF_OK { closed } else { written };
    if r == PF_OK {
        r = i64::from(file.rename_over(name).code());
    }
    if r != PF_OK {
        let _ = file.basic_delete();
    }
    r
}

/// `&gLoadSaveErrorMessage` (a Rust-owned `WideText`: the last save/load error message).
#[cfg(not(test))]
pub(crate) fn error_message() -> P {
    static LOAD_SAVE_ERROR_MSG: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LOAD_SAVE_ERROR_MSG.get_or_init(crate::gamecpp::str_new)
}

/// The tests have no C++ objects: a call is a bug of the test.
#[cfg(test)]
pub(crate) fn error_message() -> P {
    unreachable!("gLoadSaveErrorMessage in a test")
}

/// `ESVERIFY_AT` of EESaveLoad.cpp's cases (their file and line).
fn verify(ok: bool, line: u32, expression: &std::ffi::CStr) {
    if !ok {
        ee_base::error::verify_bytes(b"C:\\EEX\\Empire Earth\\Persistent\\EESaveLoad.cpp", line, expression.to_bytes());
    }
}

use ee_audio::sound::conductorobj::ConductorId;
use ee_audio::sound::mixerobj::active_conductor;

/// `gSoundManager->GetMasterVolume()`, or (`music`) `gConductor->GetConductor().GetVolume()`.
pub(crate) fn volume(music: bool) -> f32 {
    if music {
        active_conductor().and_then(ConductorId::fields).unwrap_or_default().volume
    } else {
        sound_manager().and_then(|m| m.master_volume()).unwrap_or(0.0)
    }
}

/// `gSoundManager->SetMasterVolume(v)`, or (`music`) `gConductor->GetConductor().SetVolume(v)`.
pub(crate) fn set_volume(music: bool, v: f32) -> i64 {
    if music {
        if let Some(c) = active_conductor() {
            // (the result is not looked at)
            let _ = c.set_volume(v);
        }
    } else if let Some(m) = sound_manager() {
        let _ = m.set_master_volume(v);
    }
    0
}

fn sound_manager() -> Option<ee_audio::sound::managerobj::SoundManagerId> {
    ee_audio::sound::managerobj::current()
}

/// MuteForSaveLoad: the sound and music muted (their volumes returned) and 642 ms waited before a save or a load.
/// (Before a save the original applied the map's queued vertex colours, which nothing queued: the queue is gone.)
fn mute() -> Muted {
    let muted = Muted { master: volume(false), music: volume(true) };
    set_volume(false, 0.0);
    set_volume(true, 0.0);
    ee_base::plat_core::time::sleep(0x282);
    muted
}

/// UnmuteAfterSaveLoad: the volumes restored after a save or a load.
fn unmute(muted: Muted) {
    set_volume(false, muted.master);
    set_volume(true, muted.music);
}

/// The local player's selection areas shown again after a save.
fn show_selection_areas(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let player = crate::gamecpp::map::local_player(sim_world);
    if let Some(group) = super::records::with_player(player, |p| p.objects.mActiveGroup, sim_world) {
        ee_sim::units::group_obj::show_selection_areas(
            &mut ee_sim::units::group_host::GameGroups::for_owner(owner),
            group,
            sim_world,
        );
    }
}

/// LoadIntoGame and ReloadSavedGame: a saved game file loaded into the staged game state and, when it worked, the world
/// restarted from it (the scenario editor's reload), while the saved-game flag is set; the "save game invalid" message
/// set on failure.
///
/// The media loader takes the World for each media still queued, so the wait for it stands between two edits. The
/// loading of a game ([`crate::preload`]) has the same gap: until the second edit the World is still the old one, and
/// the loaded state is of no use to anybody but its owner.
fn reload_into_game(
    file: FileHandle,
    world: &mut ReleasedWorld<'_>,
    owner: &'static crate::sim_world::WorldCell,
) -> i64 {
    let launch = world.command(|sim_world| {
        sim_world.world_record.mLoadingSavedGame = true;
        super::state::clear(owner, sim_world);
        let launch = load_state(file, sim_world, owner);
        if launch.is_none() {
            verify(
                super::wstr::resource(error_message(), PS_KEESL_SAVE_GAME_INVALID) == PF_OK,
                669,
                c"::gResource->GetString((long)a[0], ::gLoadSaveErrorMessage) == keseOK",
            );
            sim_world.world_record.mLoadingSavedGame = false;
        } else if sim_world.staged_game.fields.mIsLoadedGame && crate::ui_runtime::ui_objects::editor_form().is_some() {
            super::ui_editor_clear_selection(sim_world);
        }
        launch
    });
    let Some(launch) = launch else { return PS_NOT_LOADED };
    // What that edit has asked of the loader is delivered by now, and goes ahead of the wait's own message.
    crate::preload::ee_preload_wait_for_queue(&owner.preload, world);
    world.command(|sim_world| {
        if sim_world.staged_game.fields.mIsLoadedGame {
            super::world::clear_g_world(owner, sim_world);
            super::world::start_game(owner, launch, sim_world);
            super::state::reset(sim_world);
        }
        sim_world.world_record.mLoadingSavedGame = false;
        crate::mods::running::announce_beginning(true, sim_world);
    });
    PF_OK
}

/// SaveGameToFile: the game written into memory, then to the file (the old text twin deleted first), and "Game saved."
/// or an error reported; the first error.
fn save_to_file(
    owner: &crate::sim_world::WorldCell,
    spec: &mut ee_base::fs::spec::FileSpec,
    name: &[u8],
    time: u32,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let mut memory = super::persistent::MemFile::new(0x400, 1000);
    let mut r = write_save(owner, name, time, memory.handle(), sim_world);
    if r == PF_OK {
        r = FileHandle::lend_spec(spec, |file| memory.save(file));
    }
    r = finish_file(spec, name, r);
    if r == PF_OK {
        delete_text_twin(spec);
    } else {
        super::wstr::resource(error_message(), PS_IDS_ERROR_SAVING_FILE);
    }
    let report: &std::ffi::CStr =
        if r == PF_OK { c"Game saved.  " } else { c"Error saving game.  Please report this bug." };
    super::utilities::report_load_failure(report, false, None, sim_world);
    r
}

pub(crate) struct Roster {
    scenario: bool,
    slots: [PlayerSlot; 16],
}

enum PlayerSlot {
    Open { optional: bool },
    Human(Vec<u8>),
    Computer(Vec<u8>),
    Closed,
}

impl Roster {
    pub(crate) fn read(options: P) -> Self {
        let slots = std::array::from_fn(|i| {
            let i = i as u32;
            let slot = crate::gamecpp::records::options_player(super::global_objects::opt_slot(options, i));
            let name = || super::wstr::bytes(super::global_objects::opt_slot_name(options, i));
            match slot.mType {
                0 => PlayerSlot::Open { optional: slot.mB36 },
                1 => PlayerSlot::Human(name()),
                2 => PlayerSlot::Computer(name()),
                _ => PlayerSlot::Closed,
            }
        });
        let mut roster = Self { scenario: false, slots };
        roster.set_load_type(crate::gamecpp::records::options(options).mLoadType);
        roster
    }

    pub(crate) fn set_load_type(&mut self, load_type: u32) {
        self.scenario = load_type == 1;
    }
}

/// `EECheckSavedGameOptions`: a save's players against the lobby (the scenario slots for a multiplayer scenario, else
/// every lobby player a saved one and all saved humans present): the problems' texts, in order.
pub(crate) fn saved_options_problems(saved: Roster, current: Roster, mut all_found: bool, count: i32) -> Vec<Vec<u8>> {
    use crate::editor::editor_selt::{c_format, EeScreensSeltArg as Arg};
    let string = |id: i64| crate::ui_host::game_calls::string(id as u32);
    let (mut humans, mut computers, mut lobby) = (Vec::new(), Vec::new(), Vec::new());
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut open: u32 = 0;
    let mut needed: u32 = 1;
    for (i, slot) in saved.slots.into_iter().enumerate() {
        match slot {
            PlayerSlot::Human(name) => humans.push(name),
            PlayerSlot::Computer(name) => computers.push(name),
            PlayerSlot::Open { optional } => {
                open += 1;
                if !optional && (i as i32) < count {
                    needed += 1;
                }
            }
            PlayerSlot::Closed => {}
        }
    }
    for slot in current.slots {
        if let PlayerSlot::Human(name) | PlayerSlot::Computer(name) = slot {
            lobby.push(name);
        }
    }
    let n_humans = humans.len() as u32;
    let n_computers = computers.len() as u32;
    let n_lobby = lobby.len() as u32;
    if current.scenario {
        if n_humans != 1 || open != 15 {
            out.push(string(PS_IDS_NOT_VALID_MULTIPLAYER_SCENARIO));
        }
        if n_lobby > needed {
            out.push(c_format(&string(PS_IDS_TOO_MANY_PLAYERS_TO_PLAY), &[Arg::Number(needed as i64)]));
        }
    } else if n_lobby <= n_humans + n_computers {
        let mut found: u32 = 0;
        for name in &lobby {
            if humans.contains(name) {
                found += 1;
            } else if !computers.contains(name) {
                out.push(c_format(&string(PS_IDS_PLAYER_NOT_IN_SAVED), &[Arg::Text(name)]));
                all_found = false;
            }
        }
        if all_found && found != n_humans {
            let numbers = [Arg::Number(n_humans as i64), Arg::Number(found as i64)];
            out.push(c_format(&string(PS_IDS_SAVED_GAME_REQUIRES_PLAYERS), &numbers));
        }
    } else {
        out.push(string(PS_IDS_TOO_MANY_PLAYERS_IN_LOBBY));
    }
    out
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum SaveError {
    Open,
    /// The mods the file was made with that do not run now; without any, the rows it names that this game does not
    /// have, or has at another number.
    OtherContent(Vec<String>),
    Incompatible,
    InvalidTag,
    MissingData,
    Corrupt,
}

fn tell_other_content(message: P, ids: &[String]) {
    super::wstr::resource(message, PS_IDS_FILE_NEEDS_OTHER_CONTENT);
    let text = String::from_utf8_lossy(&super::wstr::bytes(message)).replace("%s", &id_list(ids));
    super::wstr::assign(message, text.as_bytes());
    ee_base::error::debug_out(format!("EE load failure: {text}\n").as_bytes());
}

/// The mods the file was made with that do not run now.
fn missing_mods(header: &super::persist_parts::Header, sim_world: &ee_sim::World) -> Vec<String> {
    let running = &sim_world.tech().rows().mods;
    header.read(|f| f.mRows.mods.iter().filter(|m| !running.contains(m)).cloned().collect())
}

/// Why a file that [`validate`] found whole did not load: the mods it misses, one of which may have brought a computer
/// player that is in the game. False when it misses none.
pub(super) fn tell_missing_mods(file: FileHandle, message: P, sim_world: &ee_sim::World) -> bool {
    Pf(file).close();
    let header = super::persist_parts::Header::new(sim_world);
    let mut memory = super::persistent::MemFile::new(1000, 1);
    let read = Pf(file).open(PS_READ) == PF_OK
        && memory.load(file) == PF_OK
        && super::persist_parts::load_save_header(&header, &mut memory, sim_world) == PF_OK;
    Pf(file).close();
    let mods = if read { missing_mods(&header, sim_world) } else { Vec::new() };
    if !mods.is_empty() {
        tell_other_content(message, &mods);
    }
    !mods.is_empty()
}

/// Keep localization and the fallback for missing resources at the UI boundary.
pub(crate) fn validate(file: FileHandle, message: P, sim_world: &ee_sim::World) -> bool {
    super::wstr::assign(message, b"");
    let Err(error) = validate_file(file, sim_world) else { return true };
    let resource = match &error {
        SaveError::OtherContent(ids) => {
            tell_other_content(message, ids);
            return false;
        }
        SaveError::Open => PS_IDS_FILE_COULDNT_BE_OPENED,
        SaveError::Incompatible => PS_IDS_SAVE_GAME_INCOMPATIBLE,
        SaveError::InvalidTag => PS_IDS_SAVE_GAME_INVALID_DATA,
        SaveError::MissingData => PS_IDS_SAVE_GAME_MISSING_DATA,
        SaveError::Corrupt => PS_KEESL_SAVE_GAME_INVALID,
    };
    if error != SaveError::Corrupt {
        super::wstr::resource(message, resource);
    }
    if error != SaveError::Open && super::wstr::len(message) == 0 {
        verify(
            super::wstr::resource(message, PS_KEESL_SAVE_GAME_INVALID) == PF_OK,
            967,
            c"::gResource->GetString((long)a[0], WSTR) == keseOK",
        );
    }
    false
}

/// The rows a file names that the loaded tables lack or have at another number: its numbers would mean other things.
fn misplaced_rows(header: &super::persist_parts::Header, sim_world: &ee_sim::World) -> Vec<String> {
    header.read(|f| f.mRows.misplaced(sim_world.tech().rows()).into_iter().map(str::to_string).collect())
}

/// The first ids and how many more there are.
fn id_list(ids: &[String]) -> String {
    let shown = ids.len().min(5);
    let mut text = ids[..shown].join(", ");
    if ids.len() > shown {
        text += &format!(" (+{})", ids.len() - shown);
    }
    text
}

fn validate_file(file: FileHandle, sim_world: &ee_sim::World) -> Result<(), SaveError> {
    Pf(file).close();
    if Pf(file).open(PS_READ) != PF_OK {
        return Err(SaveError::Open);
    }
    let header = super::persist_parts::Header::new(sim_world);
    let mut memory = super::persistent::MemFile::new(1000, 1);
    if memory.load(file) != PF_OK || super::persist_parts::load_save_header(&header, &mut memory, sim_world) != PF_OK {
        return Err(SaveError::Corrupt);
    }
    let (hmaj, hmin) = header.read(|f| (f.mMajorVersion, f.mMinorVersion));
    if hmaj > major() as u32 || hmin > minor() as u32 {
        return Err(SaveError::Incompatible);
    }
    let misplaced = misplaced_rows(&header, sim_world);
    if !misplaced.is_empty() {
        let mods = missing_mods(&header, sim_world);
        return Err(SaveError::OtherContent(if mods.is_empty() { misplaced } else { mods }));
    }
    let tags = header.tags();
    validate_tags(&tags)?;
    let mut input = memory.handle();
    for _ in tags {
        let mut chunk = Chunk::new();
        if chunk.0.load_header(&mut input).code() as i64 != PF_OK {
            return Err(SaveError::Corrupt);
        }
        let size = chunk.0.size().ok_or(SaveError::Corrupt)?;
        if size as u64 > 0x8000_0000 || chunk.0.skip(&mut input).code() as i64 != PF_OK {
            return Err(SaveError::Corrupt);
        }
    }
    // The loader reads the same file from its beginning on success.
    Pf(file).close();
    Pf(file).open(PS_READ);
    Ok(())
}

fn validate_tags(tags: &[i32]) -> Result<(), SaveError> {
    if tags.contains(&0) {
        return Err(SaveError::InvalidTag);
    }
    for required in [
        PS_TAG_CHECKSUM,
        PS_TAG_SEED,
        PS_TAG_CAMERA,
        PS_TAG_MAP,
        PS_TAG_PLAYERS,
        PS_TAG_SCENARIO,
        PS_TAG_WORLD,
        PS_TAG_EFFECTS,
        PS_TAG_CALAMITIES,
    ] {
        if tags.iter().filter(|&&tag| i64::from(tag) == required).count() != 1 {
            return Err(SaveError::MissingData);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------- the loader

/// `EEGameStateLoader::Load`: a saved game or scenario file loaded into memory and the game state restored from it.
pub(super) fn load_state(
    file: FileHandle,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> Option<super::state::Launch> {
    let mut memory = super::persistent::MemFile::new(1000, 1);
    let scenario = super::persist_text::is_scenario_file(&file.file_name());
    let owner = world_cell;
    let source = if scenario { LoadSource::Scenario } else { LoadSource::SavedGame };
    if !(Pf(file).is_open() || Pf(file).open(PS_READ) == PF_OK) || memory.load(file) != PF_OK {
        return None;
    }
    Pf(file).close();
    let result = load_game(owner, &mut memory, source, sim_world);
    Pf(memory.handle()).close();
    result
}

fn load_game(
    owner: &'static crate::sim_world::WorldCell,
    memory: &mut super::persistent::MemFile,
    source: LoadSource,
    sim_world: &mut ee_sim::World,
) -> Option<super::state::Launch> {
    let header = super::persist_parts::Header::new(sim_world);
    // The destination owns every restored chunk and, on a reload,
    // the subsequent teardown and installation of the new game.
    let mut result = None;
    super::state::initialize(sim_world);
    if crate::ui_runtime::ui_objects::in_scenario_editor() {
        sim_world.staged_game.fields.mInScenarioEditor = true;
    }
    if super::persist_parts::load_save_header(&header, memory, sim_world) == PF_OK
        && misplaced_rows(&header, sim_world).is_empty()
    {
        // SAFETY: the header's versions
        let (hmaj, hmin) = header.read(|f| (f.mMajorVersion, f.mMinorVersion));
        sim_world.staged_game.fields.mMajorVersion = hmaj as i32;
        sim_world.staged_game.fields.mMinorVersion = hmin;
        super::options::assign(owner, super::records::state_options_ptr(), header.options(), sim_world);
        let tags = header.tags();
        result = restore_persistents(owner, &tags, memory.handle(), source, sim_world).ok();
    }
    if result.is_none() {
        super::utilities::report_load_failure(c"Load game file is corrupt.", false, None, sim_world);
        super::state::clear(owner, sim_world);
        // port: the failed load's teardown done (EE-SIM ends its wait for the game with it: a clean failure)
        ee_base::error::debug_out(b"EE load failure: Load game file is corrupt.\n");
    }
    sim_world.staged_game.fields.mIsLoadedGame = result.is_some();
    result
}

/// ReadPersistent: the next chunk of a saved game and its persistent object made, or the read error.
fn read_persistent(
    file: FileHandle,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> Result<SaveChunk, i64> {
    let mut chunk = Chunk::new();
    match chunk.load_from_file(file) {
        PF_OK => super::persistent::load_chunk(&mut chunk.0, destination, sim_world).map_err(|e| i64::from(e.code())),
        error => Err(error),
    }
}

/// A replacement may destroy the previous manager and reenter the loader.
/// Retire the old repair first and register the replacement only after it
/// owns the slot. Nested image loads then keep their original positions.
fn replace_restorable(
    _owner: &crate::sim_world::WorldCell,
    previous: Option<Restorable>,
    replacement: Restorable,
    install: impl FnOnce(&mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    if let Some(old) = previous {
        ({
            let world = &mut *sim_world;
            world.restorables.unregister(old)
        });
    }
    install(sim_world);
    ({
        let world = &mut *sim_world;
        world.restorables.push(replacement)
    });
}

/// `EEGameStateLoader::RestorePersistents`: every saved chunk in tag order into the game state while the load
/// progress bar advances; the first read error.
fn restore_persistents(
    owner: &'static crate::sim_world::WorldCell,
    tags: &[i32],
    file: FileHandle,
    source: LoadSource,
    sim_world: &mut ee_sim::World,
) -> Result<super::state::Launch, i64> {
    let mut launch = super::state::Launch {
        start: super::state::Start::Loaded(source),
        teams: Vec::new(),
        pending_replants: Vec::new(),
    };
    // Keep the same destination for each chunk, including during partial
    // setup before the game has published any RTS records.
    let session = owner.shared();
    let destination = super::persistent::LoadDestination { owner, session: &session, source };
    let mut tile_types = None;
    let n = tags.len();
    for i in 0..n {
        crate::ui_runtime::ui_objects::ui_set_load_progress(i as f32 / n as f32 * 0.4 + 0.1);
        match read_persistent(file, destination, sim_world)? {
            // `st->mChecksum = *chunk` (ESChecksum's operator=)
            SaveChunk::Checksum(set) => sim_world.staged_game.checksum = set,
            SaveChunk::Seed(seed) => sim_world.staged_game.fields.mRandomSeed = seed as i32,
            SaveChunk::Camera(point) => {
                if sim_world.staged_game.fields.mMinorVersion > 0x42 {
                    sim_world.staged_game.fields.mMapCenter = point;
                } else {
                    default_map_center(sim_world);
                }
            }
            SaveChunk::Object(chunk) => restore_object(owner, &chunk, sim_world),
            SaveChunk::Players(players) => restore_players(&players, sim_world),
            SaveChunk::World(chunk) => {
                let mut world = chunk.snapshot;
                launch.pending_replants = std::mem::take(&mut world.pending_replants);
                tile_types = world.tile_types.take();
                launch.teams = super::persist_world::restore_world(world, sim_world);
            }
            SaveChunk::Calamities(helper) => {
                let helper = *helper.expect("a chunk made for loading");
                let helper = sim_world.calamity_helpers.insert(helper);
                let old = sim_world.staged_game.fields.mCalamityHelper;
                replace_restorable(
                    owner,
                    old.map(Restorable::Calamities),
                    Restorable::Calamities(helper),
                    |sim_world| super::state::set_calamity_helper(helper, sim_world),
                    sim_world,
                );
            }
            SaveChunk::Multiplayer(_) => {}
        }
    }
    let staged = sim_world.staged_game.fields;
    if let Some(types) = tile_types {
        super::persist_world::install_tile_types(
            sim_world,
            ee_sim::ids::MapHandle::from_raw(staged.mMap as usize),
            types,
        );
    }
    if let Some(weather) = staged.mEnvironmentManager {
        super::weather::restore_geometry(owner, weather, staged.mEffectManager, sim_world);
    }
    Ok(launch)
}

/// The staged game takes the chunk's object in place of its own.
fn restore_object(
    owner: &'static crate::sim_world::WorldCell,
    chunk: &super::persistent::ObjectChunk,
    sim_world: &mut ee_sim::World,
) {
    match chunk.object {
        SavedObject::Map(object) => {
            let old = sim_world.staged_game.fields.mMap as P;
            super::app_direct_ops::st_delete_map(owner, old, sim_world);
            sim_world.staged_game.fields.mMap = object;
        }
        SavedObject::Scenario(object) => set_scenario(object, sim_world),
        SavedObject::Effects(object) => {
            let old = sim_world.staged_game.fields.mEffectManager as P;
            replace_restorable(
                owner,
                (old != 0).then_some(Restorable::Effects(old)),
                Restorable::Effects(object),
                |sim_world| {
                    if old != 0 {
                        super::app_direct_ops::st_delete_effects(old, sim_world);
                    }
                    sim_world.staged_game.fields.mEffectManager = object;
                },
                sim_world,
            );
        }
        SavedObject::Environment(manager) => {
            let old = sim_world.staged_game.fields.mEnvironmentManager;
            replace_restorable(
                owner,
                old.map(Restorable::Environment),
                Restorable::Environment(manager),
                |sim_world| super::state::set_environment(owner, manager, sim_world),
                sim_world,
            );
        }
    }
}

/// `EEGameState::SetDefaultMapCenter`: the camera centred on the middle of the map, if there is one.
fn default_map_center(sim_world: &mut ee_sim::World) {
    let map = sim_world.staged_game.fields.mMap as P;
    if map == 0 {
        return;
    }
    let mut center = {
        // SAFETY: the live map's record
        let r = super::map::rts(map, sim_world);
        r.mL195610 + r.mL195614
    } as f32
        * 0.5;
    center += 0.5;
    sim_world.staged_game.fields.mMapCenter = Ge3DPoint::new(center, center, 0.0);
}

/// `EEGameStateLoader::RestorePlayers`: the loaded players moved into the game state (players past the slot count
/// become closed loaded players) and, when hosting, the server slot given to the local player.
fn restore_players(chunk: &super::persist_parts::PlayerChunk, sim_world: &mut ee_sim::World) {
    // A chunk that was not loaded leaves the staged game without players and its local index unset.
    let Ok(local) = chunk.local_index() else { return };
    let max = chunk.fields.mMaxPlayers;
    let players = &chunk.players;
    let staged = &mut sim_world.staged_game.fields;
    staged.mLocalPlayer = local;
    staged.mNumPlayersMade = max as i32;
    let in_editor = sim_world.staged_game.fields.mInScenarioEditor;
    sim_world.staged_game.players.resize(if in_editor { players.len() } else { max as usize }, None);
    for (i, &pl) in players.iter().enumerate() {
        if in_editor || (i as u32) < max {
            super::state::player_set(i, pl, None, sim_world);
            continue;
        }
        if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(pl) {
            let staged = &mut sim_world.staged_game;
            staged.closed.push(player);
            let retained: Vec<_> = staged.players.iter().flatten().copied().collect();
            ee_sim::units::player_rest::remove_ally(sim_world, &retained, player);
        }
        let options = crate::gamecpp::records::state_options_ptr();
        crate::gamecpp::records::edit_options_player(super::global_objects::opt_slot(options, i as u32 - 1), |r| {
            r.mType = 4
        });
    }
    if super::net::present() && crate::gamecpp::net::global().is_server() {
        if players.len() > 1 {
            super::records::with_player_mut(players[1], |p| p.rts.mSlot = PS_SLOT_NONE, sim_world);
        }
        if let Some(&local) = players.get(local as u32 as usize) {
            super::records::with_player_mut(local, |p| p.rts.mSlot = PS_SLOT_SERVER, sim_world);
        }
    }
}

/// Reads `(mType, mMediaAction, mFileName)` tuples for all effects in a saved scenario file's `PS_TAG_SCENARIO`
/// chunk without allocating a persistent object or touching `World`.
pub fn load_scenario_effects(name: &[u8], sim_world: &ee_sim::World) -> Result<Vec<(i32, i32, Vec<u8>)>, i32> {
    let header = super::persist_parts::Header::new(sim_world);
    let mut memory = super::persistent::MemFile::new(1000, 1);
    let name = if name.contains(&0) { &[] } else { name };
    let (mut r, found) = match super::startup::with_data_path(|path| path.find_owned(name)) {
        Some(Ok(found)) => (PF_OK, Some(found.into_handle())),
        Some(Err(error)) => (i64::from(error.code()), None),
        None => (i64::from(ee_base::fs::Error::NotFound.code()), None),
    };
    let mut effects = None;
    if let Some(found) = found {
        r = Pf(found).open(PS_READ);
        if r == PF_OK {
            memory.load(found);
            r = super::persist_parts::load_save_header(&header, &mut memory, sim_world);
            let tags = header.tags();
            for &t in &tags {
                let mut chunk = Chunk::new();
                if i64::from(t) == PS_TAG_SCENARIO {
                    r = chunk.load_from_file(memory.handle());
                    if r == PF_OK {
                        let (cmaj, cmin) = (chunk.0.major, chunk.0.minor);
                        if let Some(payload) = chunk.0.payload_mut() {
                            match ee_sim::scenario::save::scan_manager_effects(payload, cmaj, cmin) {
                                Ok(list) => effects = Some(list),
                                Err(err) => r = i64::from(err),
                            }
                        } else {
                            r = i64::from(ee_base::fs::Error::AlreadyExists.code());
                        }
                    }
                    break;
                }
                let _ = chunk.0.skip(&mut memory.handle());
            }
        }
        super::file_spec_delete(found);
    }
    match (r, effects) {
        (r, Some(list)) if r == PF_OK => Ok(list),
        (r, None) if r == PF_OK => Ok(Vec::new()),
        (r, _) => Err(r as i32),
    }
}

/// `PLAT_MAX_PATH`.
const PS_MAX_PATH: usize = 260;

/// The text twin's path of a save (its volume, directory and `GetSaveTextName(file, false)`), or None when it is
/// longer than `PLAT_MAX_PATH`.
fn text_twin_path(volume: &[u8], directory: &[u8], file: &[u8]) -> Option<Vec<u8>> {
    let name = super::persist_text::save_text_name(file, u32::try_from(file.len()).ok()?, false);
    let name = ee_base::ustring::until_nul(&name);
    if volume.len().checked_add(directory.len())?.checked_add(name.len())? > PS_MAX_PATH {
        return None;
    }
    Some([volume, directory, name, &[0]].concat())
}

/// DeleteSaveTextTwin: the old text twin (".txt") of a save deleted, as the original's unused debug file's Delete did
/// (FSBasicFile::Delete: a path longer than PLAT_MAX_PATH is left alone, a failure records the native error).
fn delete_text_twin(s: &ee_base::fs::spec::FileSpec) {
    let path = text_twin_path(s.volume.bytes(), s.directory.bytes(), s.file.bytes());
    #[cfg(not(test))]
    if let Some(path) = path {
        let name = std::ffi::CStr::from_bytes_until_nul(&path).expect("text_twin_path appends NUL");
        let _ = ee_base::plat_sys::game_file::delete_file(name.to_bytes()); // most saves have no text twin
    }
    #[cfg(test)]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the system's, as a spec of its directory; removed at the end.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("ee_{name}_{}", std::process::id()));
            std::fs::create_dir_all(path.join("saves")).unwrap();
            Self(path)
        }

        fn saves(&self) -> ee_base::fs::spec::TempSpec {
            let native = format!("{}{}", self.0.join("saves").display(), std::path::MAIN_SEPARATOR);
            // the game's form: a volume of 2 bytes, then the directory (the POSIX layer maps it back)
            let game = if cfg!(windows) { native } else { format!("C:{}", native.replace('/', "\\")) };
            let mut spec = new_spec();
            spec.0.volume.assign_bytes(&game.as_bytes()[..2]);
            spec.0.directory.assign_bytes(&game.as_bytes()[2..]);
            spec
        }

        /// Every file in the folder and in the one for saves, with its contents.
        fn files(&self) -> Vec<(String, String)> {
            let mut files = Vec::new();
            for folder in ["", "saves"] {
                for entry in std::fs::read_dir(self.0.join(folder)).unwrap().map(Result::unwrap) {
                    if entry.path().is_file() {
                        let name = entry.file_name().into_string().unwrap();
                        files.push((format!("{folder}/{name}"), std::fs::read_to_string(entry.path()).unwrap()));
                    }
                }
            }
            files.sort();
            files
        }

        fn put(&self, file: &str, text: &str) {
            std::fs::write(self.0.join(file), text).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The name as it arrives in the message that asks for a save.
    fn received(name: &[u8]) -> std::sync::Arc<[u8]> {
        use super::super::mrecord::{new_record, string, EeGamecppMrValue as V};
        let numbers = [0, 1, 3, 6, 0, 0].map(V::integer);
        let values = [&numbers[..], &[V::string(name)]].concat();
        let message = new_record(ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGame as u8, &values);
        let name = string(message);
        crate::lle::nemsg::release(message);
        name
    }

    #[test]
    fn a_save_or_load_under_a_name_that_leaves_the_folder_touches_no_file() {
        let folder = Folder::new("save_names");
        folder.put("outside.txt", "mine");
        folder.put("saves/old.ees", "old");
        let before = folder.files();
        for name in [&b"..\\outside.txt"[..], b"../outside.txt", b".\\old.ees", b"old.ees:x", b"..", b"", b"NUL.ees"] {
            for loading in [false, true] {
                let mut spec = folder.saves();
                let refused = open_named(&mut spec.0, loading, &received(name));
                assert_eq!(
                    refused,
                    Err((ee_base::fs::Error::Failed, PS_IDS_INVALID_FILE_NAME)),
                    "{}",
                    name.escape_ascii()
                );
                assert_eq!(folder.files(), before, "{}", name.escape_ascii());
            }
        }
        assert_eq!(open_named(&mut folder.saves().0, true, &received(b"old.ees")), Ok(()));
    }

    #[test]
    fn a_save_replaces_the_old_file_only_when_it_is_whole() {
        let folder = Folder::new("save_whole");
        folder.put("saves/game.ees", "old");
        // (what a game that stopped in the middle of a save left)
        folder.put("saves/game.ees.tmp", "part of a save");
        let old = vec![("saves/game.ees".to_string(), "old".to_string())];
        let mut spec = folder.saves();
        assert_eq!(open_named(&mut spec.0, false, b"game.ees"), Ok(()));
        assert_eq!(spec.0.write_bytes(b"ne"), Ok(2));
        assert_eq!(folder.files()[0], old[0]);
        assert_eq!(finish_file(&mut spec.0, b"game.ees", PS_NOT_LOADED), PS_NOT_LOADED);
        assert_eq!(folder.files(), old);

        let mut spec = folder.saves();
        assert_eq!(open_named(&mut spec.0, false, b"game.ees"), Ok(()));
        assert_eq!(spec.0.write_bytes(b"new"), Ok(3));
        assert_eq!(finish_file(&mut spec.0, b"game.ees", PF_OK), PF_OK);
        assert_eq!(spec.0.file.bytes(), b"game.ees");
        assert_eq!(folder.files(), [("saves/game.ees".to_string(), "new".to_string())]);

        // A file marked as read-only is kept.
        let path = folder.0.join("saves/game.ees");
        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&path, read_only).unwrap();
        let mut spec = folder.saves();
        assert_eq!(open_named(&mut spec.0, false, b"game.ees"), Ok(()));
        assert_ne!(finish_file(&mut spec.0, b"game.ees", PF_OK), PF_OK);
        std::fs::set_permissions(&path, writable).unwrap();
        assert_eq!(folder.files(), [("saves/game.ees".to_string(), "new".to_string())]);
    }

    /// The saved bytes: the header was built in a fixed buffer, and saves hold what fitted.
    #[test]
    fn the_saved_player_names_stop_at_255_bytes() {
        let long = |byte: &str, n: usize| byte.repeat(n).into_bytes();
        let cut = vec![long("a", 200), long("b", 53), long("\u{e9}", 9), b"last".to_vec()];
        let mut want = [long("a", 200), b" ".to_vec(), long("b", 53), b" ".to_vec()].concat();
        assert_eq!(want.len(), 255);
        assert_eq!(player_names_text(&cut), want);
        let inside = vec![long("a", 200), long("b", 52), long("\u{e9}", 9)];
        want.remove(253);
        want.push(0xc3);
        assert_eq!(player_names_text(&inside), want);
        let exact = vec![long("a", 255), b"b".to_vec()];
        assert_eq!(player_names_text(&exact), exact[0]);
        assert_eq!(player_names_text(&[b"One".to_vec(), vec![], b"Two".to_vec()]), b"One  Two");
        assert_eq!(player_names_text(&[]), b"");
        let space = [long("a", 254), b" ".to_vec()].concat();
        assert_eq!(player_names_text(&[long("a", 254), vec![], b"b".to_vec()]), space);
    }

    #[test]
    fn a_file_with_rows_the_game_lacks_names_them() {
        use super::super::persist_parts::{load_save_header, save_header, Header};
        let rows = |text| ee_data::saved_rows::Rows::from_text(text).unwrap();
        let mut world = ee_sim::World::new();
        world.tech_mut().set_rows(rows("dbobjects\n 32 citizen\n 900 bear\n"));
        let round_trip = |minor| {
            let header = Header::new(&world);
            header.edit(|f| {
                (f.mMajorVersion, f.mMinorVersion) = (0, minor);
                f.mRows = world.tech().rows().clone();
            });
            let mut memory = super::super::persistent::MemFile::new(1000, 1);
            assert_eq!(i64::from(save_header(&header, memory.handle())), PF_OK);
            memory.with_state(|file| file.set_position(0, 0)).unwrap();
            let loaded = Header::new(&world);
            assert_eq!(load_save_header(&loaded, &mut memory, &world), PF_OK);
            loaded
        };
        let loaded = round_trip(minor() as u32);
        loaded.read(|f| assert_eq!(f.mRows, *world.tech().rows()));
        assert!(misplaced_rows(&loaded, &world).is_empty());
        // (an older file holds no ids: it loads as it did)
        let old = round_trip(293);
        world.tech_mut().set_rows(rows("dbobjects\n 32 citizen\n"));
        assert_eq!(misplaced_rows(&loaded, &world), ["bear"]);
        assert!(misplaced_rows(&old, &world).is_empty());
        let many: Vec<String> = ["a", "b", "c", "d", "e", "f", "g"].map(str::to_string).to_vec();
        assert_eq!((id_list(&many[..2]), id_list(&many)), ("a, b".into(), "a, b, c, d, e (+2)".into()));
    }

    #[test]
    fn save_tags_require_one_of_each_mandatory_chunk_and_allow_extensions() {
        let mut tags = vec![11, 10, 7, 6, 5, 4, 3, 2, 1, 8, 8, 42];
        assert_eq!(validate_tags(&tags), Ok(()));
        tags.push(1);
        assert_eq!(validate_tags(&tags), Err(SaveError::MissingData));
        tags.push(0);
        assert_eq!(validate_tags(&tags), Err(SaveError::InvalidTag));
        assert_eq!(validate_tags(&tags[1..9]), Err(SaveError::MissingData));
    }

    #[test]
    fn staged_replacement_releases_the_destination_for_nested_registrations() {
        use std::panic::Location;
        let receiving = crate::sim_world::WorldCell::isolated();
        let running = crate::sim_world::WorldCell::isolated();
        let old = Restorable::Environment(ee_sim::ids::EnvironmentHandle::from_raw(10).unwrap());
        let next = Restorable::Environment(ee_sim::ids::EnvironmentHandle::from_raw(11).unwrap());
        let nested = Restorable::Doppelganger(ee_sim::ids::DoppelgangerId::from_raw(1 << 32).unwrap());
        for cell in [&receiving, &running] {
            cell.update(Location::caller(), |world| world.restorables.push(old));
        }
        (&receiving as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| {
            replace_restorable(
                &receiving,
                Some(old),
                next,
                |world| {
                    assert!(world.restorables.is_empty());
                    world.restorables.push(nested);
                },
                sim_world,
            )
        });
        receiving.inspect(Location::caller(), |world| {
            assert_eq!(world.restorables.at(0), Some(nested));
            assert_eq!(world.restorables.at(1), Some(next));
        });
        receiving.update(Location::caller(), ee_sim::World::abandon_load);
        receiving.inspect(Location::caller(), |world| assert!(world.restorables.is_empty()));
        running.inspect(Location::caller(), |world| assert_eq!(world.restorables.at(0), Some(old)));
    }

    #[test]
    fn failed_write_releases_only_owned_objects_including_unwritten_chunks() {
        let sim_world = &mut ee_sim::World::new();
        use super::super::{persistent, weather};
        use std::sync::Arc;

        let session = ee_sim::World::new().shared.clone();
        let env = &session.environment;
        let live = weather::new_manager(env.clone(), sim_world);
        let before = Arc::strong_count(env);
        let borrowed = SavedObject::Environment(live).borrowed(crate::sim_world::cell());
        {
            let mut world = ee_sim::World::new();
            let manager = weather::new_manager(env.clone(), &mut world);
            let owned = SavedObject::Environment(manager).owned(crate::sim_world::cell());
            let chunks = SaveChunks(vec![SaveChunk::Seed(1), borrowed, owned], &mut world);
            let file = persistent::MemFile::new(32, 1);
            assert_eq!(file.handle().delete(), Ok(()));
            assert_ne!(write_chunks(&chunks.0, file.handle(), chunks.1), PF_OK);
        }
        assert_eq!(Arc::strong_count(env), before);
        assert!(Arc::ptr_eq(&weather::owner(live, sim_world).unwrap(), env));
        weather::delete_manager(crate::sim_world::cell(), live, sim_world);
    }

    #[test]
    fn the_text_twin_is_the_save_with_a_txt_extension() {
        assert_eq!(text_twin_path(b"C:", b"\\Saved\\", b"game.ees").unwrap(), b"C:\\Saved\\game.txt\0");
        // 200 + 52 + 8 = PLAT_MAX_PATH: still deleted; one more is left alone
        assert!(text_twin_path(&[b'x'; 200], &[b'y'; 52], b"long.ees").is_some());
        assert!(text_twin_path(&[b'x'; 200], &[b'y'; 53], b"long.ees").is_none());
    }

    #[test]
    fn the_tags_a_save_needs_once() {
        let need =
            [PS_TAG_CHECKSUM, PS_TAG_SEED, PS_TAG_CAMERA, PS_TAG_MAP, PS_TAG_PLAYERS, PS_TAG_SCENARIO, PS_TAG_WORLD];
        assert_eq!(need, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!((PS_TAG_MULTIPLAYER, PS_TAG_EFFECTS, PS_TAG_CALAMITIES), (8, 10, 11));
    }
}
