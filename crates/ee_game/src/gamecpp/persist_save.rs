//! Saving and loading a game (was EESaveLoad.cpp, 0x14c6b1..0x14e839, and EEGameStateLoader.cpp, 0x14a009..0x14ac35):
//! the save's chunk list and header, the chunks' write, the auto-saves' trim, the sound muted around a save or a
//! load, the save file's open, the file's validation and header check, the lobby's check of a save's players, and
//! the loader (the chunks restored into the game state in tag order, the players moved into it, one chunk read out of
//! a file).

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast, clippy::bool_comparison)]

use super::state::StagedGame;
use crate::sim_world::ReleasedWorld;

use ee_base::fs::FileHandle;
use ee_base::math::types::Ge3DPoint;
use ee_sim::save_versions::LoadSource;
use ee_sim::world::restore::Restorable;

use super::persistent::{ObjectKind, Pf, PF_FAILED, PF_OK};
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
pub(super) const PS_IDS_FILE_NEEDS_OTHER_CONTENT: i64 = 33184;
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
pub(crate) fn build_chunks(owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> Vec<P> {
    let mut list = Vec::new();
    let checksum = super::persistent::new_checksum(false);
    super::persistent::with_checksum(checksum, |checksum| super::utilities::world_checksum(checksum, sim_world));
    list.push(checksum);
    let ui = super::records::user_interface();
    list.push(super::persistent::new_seed(ui.seed()));
    list.push(ObjectKind::Map.borrowed(ui.owner, super::map::map_in(sim_world)));
    list.push(super::persistent::new_camera(
        super::camera_io::CameraIoHost::new(sim_world.shared.clone(), ui.owner, &ui.owner.camera).location(),
    ));
    let fields = crate::gamecpp::records::world_fields(&sim_world.shared);
    list.push(ObjectKind::Scenario.borrowed(ui.owner, fields.mScenarioManager as P));
    list.push(ObjectKind::Effects.borrowed(ui.owner, fields.mEffectManager as P));
    list.push(ObjectKind::Environment.borrowed(ui.owner, fields.mEnvironmentManager as P));
    list.push(super::persist_parts::new_players(Some(ui.owner)));
    list.push(super::persistent::new_world(Some((ui.owner, &ui.owner.camera, sim_world))));
    list.push(super::persistent::new_multiplayer(owner.try_physics()));
    list.push(super::persist_parts::save_calamities(ui.owner));
    list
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
fn fill_header(name: &[u8], header: &super::persist_parts::Header, list: &[P], sim_world: &ee_sim::World) {
    let players = super::message::num_players(sim_world);
    #[cfg(not(test))]
    let scenario = crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as P;
    let names: Vec<Vec<u8>> = (1..players)
        .map(|i| super::player_name(super::records::player_at(&sim_world.shared, i as usize), sim_world))
        .collect();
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
        f.mChunkTypes.extend(list.iter().map(|&item| super::persistent::tag_of(item)));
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
    let max_players = crate::gamecpp::records::world_fields(&sim_world.shared).mMaxPlayers as u32;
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
    let mut r = dir.0.first_file(pattern_c.as_c_str(), &mut file.0, &volume, &start).code() as i64;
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
pub(super) fn set_scenario(
    owner: &crate::sim_world::WorldCell,
    state: StagedGame,
    manager: P,
    sim_world: &mut ee_sim::World,
) {
    let st = state.address();
    super::app_direct_ops::st_delete_scenario(
        owner,
        crate::gamecpp::records::state_record(st).mScenarioManager as P,
        sim_world,
    );
    crate::gamecpp::records::edit_state(st, |r| r.mScenarioManager = manager);
}

/// An `FSChunk` the save or the load uses (player/tech round 11: its Rust state alone, was a C++ `new FSChunk` and a
/// `std::vector<FSChunk>`), its data freed when it goes.
pub(crate) struct Chunk(ee_base::fs::Chunk);

impl Chunk {
    pub(crate) fn new() -> Chunk {
        Chunk(ee_base::fs::Chunk::new())
    }
    /// Serialize one persistent from the save list and write its chunk only on success.
    pub(crate) fn write_persistent(&mut self, item: P, mut file: FileHandle, sim_world: &mut ee_sim::World) -> i64 {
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

/// A saved-game persistent deleted by kind (none for 0).
fn delete_persistent(item: P, sim_world: &mut ee_sim::World) {
    // SAFETY: a persistent of the save's list or the load's, deleted once
    super::persistent::delete_handle(item, sim_world)
}

/// The writer owns the chunk wrappers from before the header write until
/// the last payload or the first error. Individual wrappers retain their
/// existing ownership rules for game objects.
struct SaveChunks<'a>(Vec<P>, &'a mut ee_sim::World);

impl Drop for SaveChunks<'_> {
    fn drop(&mut self) {
        for item in self.0.drain(..) {
            delete_persistent(item, self.1);
        }
    }
}

fn write_chunks(list: &[P], file: FileHandle, sim_world: &mut ee_sim::World) -> i64 {
    let mut chunks: Vec<Chunk> = list.iter().map(|_| Chunk::new()).collect();
    let mut r = PF_OK;
    for (chunk, &item) in chunks.iter_mut().zip(list.iter()) {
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
    let header = super::persist_parts::Header::new(sim_world);
    let list = SaveChunks(build_chunks(owner, sim_world), sim_world);
    fill_header(name, &header, &list.0, list.1);
    header.edit(|f| f.mChecksum = time);
    let mut r = super::persist_parts::save_header(&header, file) as i64;
    if r == PF_OK {
        r = write_chunks(&list.0, file, list.1);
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
    let muted = world.command(|sim_world| mute(true, true, sim_world));
    if !world.command(|sim_world| validate(file, error_message(), sim_world)) {
        return PS_NOT_LOADED as i32;
    }
    let mut r = reload_into_game(file, world, owner);
    if r == PF_OK {
        r = world.command(|sim_world| unmute(muted, None, true, true, sim_world));
    }
    r as i32
}

/// `EELoadSavedGameFile` of a reload: a saved game opened from a directory and the world restarted from it
/// ([`reload_file`]); the first error.
pub fn reload_from_directory(
    name: &[u8],
    directory: &[u8],
    world: &mut ReleasedWorld<'_>,
    owner: &'static crate::sim_world::WorldCell,
) -> i32 {
    let mut file = new_spec();
    let r = open_save_file(&mut file.0, true, name, directory);
    if r != PF_OK {
        return r as i32;
    }
    FileHandle::lend_spec(&mut file.0, |file| reload_file(file, world, owner))
}

/// `EELoadSavedGameFile`: a saved game opened from a directory, validated and loaded into the game state with the sound
/// muted, the graphics resumed after when asked; the first error.
pub fn load_from_directory(
    name: &[u8],
    reload: bool,
    quiet: bool,
    directory: &[u8],
    resume: bool,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i32 {
    let mut file = new_spec();
    let mut r = open_save_file(&mut file.0, true, name, directory);
    if r != PF_OK {
        return r as i32;
    }
    let muted = mute(false, quiet, sim_world);
    if FileHandle::lend_spec(&mut file.0, |file| validate(file, error_message(), sim_world)) {
        r = FileHandle::lend_spec(&mut file.0, |file| {
            load_into_game(file, reload, StagedGame::current(), sim_world, world_cell)
        });
        if r == PF_OK {
            r = unmute(muted, None, true, quiet, sim_world);
        }
    } else {
        r = PF_FAILED;
    }
    if resume {
        crate::ui_runtime::ui_objects::ui_resume_graphics();
    }
    r as i32
}

/// `SaveGame`: the game saved to a file in a directory with the sound muted; the first error.
pub fn save_game(
    owner: &crate::sim_world::WorldCell,
    name: &[u8],
    time: u32,
    quiet: bool,
    directory: &[u8],
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut file = new_spec();
    // the original reads the physics CT count into a local it never uses (0x14d080)
    let mut r = open_save_file(&mut file.0, false, name, directory);
    if r != PF_OK {
        return r as i32;
    }
    let muted = mute(false, quiet, sim_world);
    r = save_to_file(owner, &mut file.0, time, sim_world);
    unmute(muted, Some(owner), false, quiet, sim_world);
    r as i32
}

/// OpenSaveFile: a file spec pointed at the startup directory plus a subdirectory and name and opened (recreated
/// first for a save); the load/save error message set on failure.
fn open_save_file(file: &mut ee_base::fs::spec::FileSpec, loading: bool, name: &[u8], directory: &[u8]) -> i64 {
    let mut r = PF_OK;
    file.directory.append_bytes(directory);
    file.file.assign_bytes(name);
    let access = if loading { PS_READ } else { PS_WRITE };
    if access == PS_WRITE {
        let _ = file.basic_delete();
        r = i64::from(file.create().code());
        if r != PF_OK {
            if r == PF_FAILED {
                super::wstr::resource(error_message(), PS_IDS_INVALID_FILE_NAME);
            } else {
                super::wstr::resource(error_message(), PS_IDS_ERROR_CREATING_FILE);
            }
        }
    }
    if r == PF_OK {
        r = i64::from(file.open(access as u32).code());
        if r != PF_OK {
            super::wstr::resource(error_message(), PS_IDS_FILE_COULDNT_BE_OPENED);
        }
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

/// MuteForSaveLoad: the sound and music muted (their volumes returned) and 642 ms waited before a save or a load; before a
/// host's non-quiet load the splash form shown. (Before a save the original applied the map's queued vertex colours,
/// which nothing queued: the queue is gone.)
fn mute(loading: bool, quiet: bool, sim_world: &mut ee_sim::World) -> Muted {
    let muted = Muted { master: volume(false), music: volume(true) };
    set_volume(false, 0.0);
    set_volume(true, 0.0);
    ee_base::plat_core::time::sleep(0x282);
    if quiet || !super::net::present() || !crate::gamecpp::net::global().is_server() || loading != true {
        return muted;
    }
    let _frame = crate::frame::FrameGuard::hold();
    super::msg_direct::ui_swap_to_splash(sim_world);
    muted
}

/// UnmuteAfterSaveLoad: the volumes restored after a save or a load; after a save the selection areas shown again,
/// after a host's non-quiet load the main game form opened and the next render waited for.
fn unmute(
    muted: Muted,
    owner: Option<&crate::sim_world::WorldCell>,
    loading: bool,
    quiet: bool,
    sim_world: &mut ee_sim::World,
) -> i64 {
    if !loading {
        if let Some(group) = super::records::with_player(
            crate::gamecpp::map::local_player(sim_world),
            |p| p.objects.mActiveGroup,
            sim_world,
        ) {
            ee_sim::units::group_obj::show_selection_areas(
                &mut ee_sim::units::group_host::GameGroups::for_owner(owner.expect("live save world owner")),
                group,
                sim_world,
            );
        }
    }
    set_volume(false, muted.master);
    set_volume(true, muted.music);
    if !quiet && crate::gamecpp::net::global().is_server() && loading == true {
        // `gUserInterface->OpenForm(gUIManager->GetMainGameForm())`, then `gGraphics->mRenderNow->Wait(kTSWaitInfinite)`
        super::server_direct::ui_open_main_game_form();
        if let Some(graphics) = crate::rts::graphics::GraphicsId::current() {
            crate::rts::graphics::wait_render_now(graphics);
        }
    }
    0
}

/// LoadIntoGame: a saved game file loaded into a game state, or for a reload into the world, while the saved-game flag
/// is set; the "save game invalid" message set on failure.
fn load_into_game(
    file: FileHandle,
    reload: bool,
    state: StagedGame,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i64 {
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingSavedGame = true);
    let r = if !reload {
        load_game_state(state, file, sim_world, world_cell)
    } else {
        reload_saved_game(state, file, sim_world, world_cell)
    };
    if r != PF_OK {
        verify(
            super::wstr::resource(error_message(), PS_KEESL_SAVE_GAME_INVALID) == PF_OK,
            669,
            c"::gResource->GetString((long)a[0], ::gLoadSaveErrorMessage) == keseOK",
        );
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingSavedGame = false);
    r
}

/// LoadIntoGame of a reload that starts with the World let go.
///
/// The media loader takes the World for each media still queued, so the wait for it stands between two edits. Inside
/// one it could last forever: letting the frame gate go does not let the World's own mutex go.
fn reload_into_game(
    file: FileHandle,
    world: &mut ReleasedWorld<'_>,
    owner: &'static crate::sim_world::WorldCell,
) -> i64 {
    let state = StagedGame::current();
    let loading = |on: bool, sim_world: &mut ee_sim::World| {
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingSavedGame = on);
    };
    let is_loaded = || crate::gamecpp::records::state_record(state.address()).mIsLoadedGame;
    let launch = world.command(|sim_world| {
        loading(true, sim_world);
        super::state::clear(owner, state, sim_world);
        let launch = load_state(state, file, sim_world, owner);
        if launch.is_none() {
            verify(
                super::wstr::resource(error_message(), PS_KEESL_SAVE_GAME_INVALID) == PF_OK,
                669,
                c"::gResource->GetString((long)a[0], ::gLoadSaveErrorMessage) == keseOK",
            );
            loading(false, sim_world);
        } else if is_loaded() && crate::ui_runtime::ui_objects::editor_form().is_some() {
            super::ui_editor_clear_selection(sim_world);
        }
        launch
    });
    let Some(launch) = launch else { return PS_NOT_LOADED };
    // What that edit has asked of the loader is delivered by now, and goes ahead of the wait's own message.
    crate::preload::ee_preload_wait_for_queue(&owner.preload);
    world.command(|sim_world| {
        if is_loaded() {
            super::world::clear_g_world(owner, sim_world);
            super::world::start_game(owner, state, launch, sim_world);
            super::state::reset(state);
        }
        loading(false, sim_world);
    });
    PF_OK
}

/// SaveGameToFile: the game written into memory, then to the file (the old text twin deleted first), and "Game saved."
/// or an error reported; the first error.
fn save_to_file(
    owner: &crate::sim_world::WorldCell,
    spec: &mut ee_base::fs::spec::FileSpec,
    time: u32,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let mut memory = super::persistent::MemFile::new(0x400, 1000);
    delete_text_twin(spec);
    let mut r = write_save(owner, spec.file.bytes(), time, memory.handle(), sim_world);
    if r == PF_OK {
        r = FileHandle::lend_spec(spec, |file| {
            let r = memory.save(file);
            if r == PF_OK {
                Pf(file).close()
            } else {
                r
            }
        });
    } else {
        super::wstr::resource(error_message(), PS_IDS_ERROR_SAVING_FILE);
    }
    let report: &std::ffi::CStr =
        if r == PF_OK { c"Game saved.  " } else { c"Error saving game.  Please report this bug." };
    super::utilities::report_load_failure(report, false, None, sim_world);
    r
}

/// LoadGameState: a saved game file loaded into a game state; 9 when it failed.
fn load_game_state(
    state: StagedGame,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i64 {
    if load_state(state, file, sim_world, world_cell).is_some() {
        PF_OK
    } else {
        PS_NOT_LOADED
    }
}

/// ReloadSavedGame: a saved game file loaded into the global game state and, when it worked, the world restarted from
/// it (the scenario editor and the multiplayer reload).
fn reload_saved_game(
    state: StagedGame,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i64 {
    let st = state.address();
    let owner = world_cell;
    super::state::clear(owner, state, sim_world);
    let Some(launch) = load_state(state, file, sim_world, world_cell) else { return PS_NOT_LOADED };
    if crate::gamecpp::records::state_record(st).mIsLoadedGame {
        if crate::ui_runtime::ui_objects::editor_form().is_some() {
            super::ui_editor_clear_selection(sim_world);
        }
        // What this edit has asked of the loader goes ahead of the barrier.
        (owner as &dyn ee_sim::world::game_hooks::GameWorld).flush_outputs_in(sim_world);
        crate::preload::ee_preload_wait_for_queue(&owner.preload);
        super::world::clear_g_world(owner, sim_world);
        super::world::start_game(owner, state, launch, sim_world);
        super::state::reset(state);
    }
    PF_OK
}

/// The problems the lobby's last saved-game check found (the screens' `kScratchLLMissing`, a C++
/// `std::vector<UWideString>` until player/tech round 12): their texts, in order.
static MISSING: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

fn missing() -> std::sync::MutexGuard<'static, Vec<Vec<u8>>> {
    MISSING.lock().unwrap_or_else(|e| e.into_inner())
}

/// `EEScratch<std::vector<UWideString>>(kScratchLLMissing).clear()`.
#[cfg_attr(test, allow(dead_code))] // (the screens' tests answer them on their fake)
pub(crate) fn ll_missing_clear() {
    missing().clear();
}

/// `EEScratch<std::vector<UWideString>>(kScratchLLMissing).size()`.
#[cfg_attr(test, allow(dead_code))] // (the screens' tests answer them on their fake)
pub(crate) fn ll_missing_count() -> u32 {
    missing().len() as u32
}

/// `EEScratch<UWideString>(kScratchLobbyMissing) += missing[index] + "\n"`.
#[cfg_attr(test, allow(dead_code))] // (the screens' tests answer them on their fake)
pub(crate) fn lobby_missing_add(index: u32) {
    let mut line = missing()[index as usize].clone();
    line.push(b'\n');
    let target = crate::ui_host::str_direct::scratch(crate::ui_host::scratch::WideSlot::kScratchLobbyMissing);
    super::wstr::append(target as P, &line);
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
        Self { scenario: crate::gamecpp::records::options(options).mLoadType == 1, slots }
    }
}

/// `EECheckSavedGameOptions`: a save's players against the lobby (the scenario slots for a multiplayer scenario, else
/// every lobby player a saved one and all saved humans present); the problems listed (the lobby's missing list);
/// whether there are none.
pub(crate) fn check_saved_options(saved: Roster, current: Roster, mut all_found: bool, count: i32) -> bool {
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
    let none = out.is_empty();
    *missing() = out;
    none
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

/// Keep localization and the fallback for missing resources at the UI boundary.
pub(crate) fn validate(file: FileHandle, message: P, sim_world: &ee_sim::World) -> bool {
    super::wstr::assign(message, b"");
    let Err(error) = validate_file(file, sim_world) else { return true };
    let resource = match &error {
        SaveError::OtherContent(ids) => {
            super::wstr::resource(message, PS_IDS_FILE_NEEDS_OTHER_CONTENT);
            let text = String::from_utf8_lossy(&super::wstr::bytes(message)).replace("%s", &id_list(ids));
            super::wstr::assign(message, text.as_bytes());
            ee_base::error::debug_out(format!("EE load failure: {text}\n").as_bytes());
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
        let running = &sim_world.tech().rows().mods;
        let mods: Vec<String> =
            header.read(|f| f.mRows.mods.iter().filter(|m| !running.contains(m)).cloned().collect());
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
    state: StagedGame,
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
    let result = load_game(owner, state, &mut memory, source, sim_world);
    Pf(memory.handle()).close();
    result
}

fn load_game(
    owner: &'static crate::sim_world::WorldCell,
    state: StagedGame,
    memory: &mut super::persistent::MemFile,
    source: LoadSource,
    sim_world: &mut ee_sim::World,
) -> Option<super::state::Launch> {
    let st = state.address();
    let header = super::persist_parts::Header::new(sim_world);
    // The destination owns every restored chunk and, on a reload,
    // the subsequent teardown and installation of the new game.
    let mut result = None;
    super::ts_lock(crate::gamecpp::records::state_record(st).mLock as P).write_lock();
    super::state::initialize(state);
    if crate::ui_runtime::ui_objects::in_scenario_editor() {
        crate::gamecpp::records::edit_state(st, |r| r.mInScenarioEditor = true);
    }
    if super::persist_parts::load_save_header(&header, memory, sim_world) == PF_OK
        && misplaced_rows(&header, sim_world).is_empty()
    {
        // SAFETY: the header's versions
        let (hmaj, hmin) = header.read(|f| (f.mMajorVersion, f.mMinorVersion));
        crate::gamecpp::records::edit_state(st, |r| r.mMajorVersion = hmaj as i32);
        crate::gamecpp::records::edit_state(st, |r| r.mMinorVersion = hmin);
        super::options::assign(owner, super::records::state_options_ptr(st), header.options(), sim_world);
        let tags = header.tags();
        result = restore_persistents(owner, state, &tags, memory.handle(), source, sim_world).ok();
    }
    if result.is_none() {
        super::utilities::report_load_failure(c"Load game file is corrupt.", false, None, sim_world);
        super::state::clear(owner, state, sim_world);
        // port: the failed load's teardown done (EE-SIM ends its wait for the game with it: a clean failure)
        ee_base::error::debug_out(b"EE load failure: Load game file is corrupt.\n");
    }
    {
        let value = result.is_some();
        crate::gamecpp::records::edit_state(st, |r| r.mIsLoadedGame = value)
    };
    super::ts_lock(crate::gamecpp::records::state_record(st).mLock as P).write_unlock();
    result
}

/// ReadPersistent: the next chunk of a saved game and its persistent object made; the read error.
fn read_persistent(
    file: FileHandle,
    out: &mut P,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let mut chunk = Chunk::new();
    *out = 0;
    let mut r = chunk.load_from_file(file);
    if r == PF_OK {
        r = i64::from(super::persistent::load_chunk(&mut chunk.0, out, destination, sim_world));
    }
    r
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
/// progress bar advances; 3 for an unknown tag or a chunk of the wrong type.
fn restore_persistents(
    owner: &'static crate::sim_world::WorldCell,
    state: StagedGame,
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
    let st = state.address();
    // Keep the same destination for each chunk, including during partial
    // setup before the game has published any RTS records.
    let session = owner.shared();
    let destination = super::persistent::LoadDestination { owner, session: &session, source };
    let mut tile_types = None;
    let mut r = PF_OK;
    let n = tags.len();
    let mut i = 0;
    while i < n && r == PF_OK {
        crate::ui_runtime::ui_objects::ui_set_load_progress(i as f32 / n as f32 * 0.4 + 0.1);
        let mut item: P = 0;
        r = read_persistent(file, &mut item, destination, sim_world);
        if r != PF_OK {
            i += 1;
            continue;
        }
        use super::persistent::ChunkKind;
        let c = item;
        match ChunkKind::of(item) {
            Some(ChunkKind::Checksum) => {
                // `st->mChecksum = *chunk` (ESChecksum's operator=)
                // (the chunk owns its set: never the state's)
                let set = super::persistent::with_checksum(c, |src| src.clone());
                super::records::edit_state_checksum(st, |dst| dst.clone_from(&set));
            }
            Some(ChunkKind::Seed) => {
                let value = super::persistent::seed_value(c) as i32;
                crate::gamecpp::records::edit_state(st, |r| r.mRandomSeed = value)
            }
            Some(ChunkKind::Object(ObjectKind::Effects)) => {
                let manager = super::persistent::chunk_object(c);
                let old = crate::gamecpp::records::state_record(st).mEffectManager as P;
                replace_restorable(
                    owner,
                    (old != 0).then_some(Restorable::Effects(old)),
                    Restorable::Effects(manager),
                    |sim_world| {
                        if old != 0 {
                            super::app_direct_ops::st_delete_effects(old, sim_world);
                        }
                        crate::gamecpp::records::edit_state(st, |r| r.mEffectManager = manager);
                    },
                    sim_world,
                );
                super::persistent::chunk_unown(c);
            }
            Some(ChunkKind::Camera) => {
                if crate::gamecpp::records::state_record(st).mMinorVersion > 0x42 {
                    {
                        let value = super::persistent::camera_value(c);
                        crate::gamecpp::records::edit_state(st, |r| r.mMapCenter = value)
                    };
                } else {
                    default_map_center(state, sim_world);
                }
            }
            Some(ChunkKind::Object(ObjectKind::Map)) => {
                super::app_direct_ops::st_delete_map(
                    owner,
                    crate::gamecpp::records::state_record(st).mMap as P,
                    sim_world,
                );
                {
                    let value = super::persistent::chunk_object(c);
                    crate::gamecpp::records::edit_state(st, |r| r.mMap = value)
                };
                super::persistent::chunk_unown(c);
            }
            Some(ChunkKind::Players) => {
                restore_players(state, c, sim_world);
            }
            Some(ChunkKind::World) => {
                let mut world = super::persistent::take_world(c);
                launch.pending_replants = std::mem::take(&mut world.pending_replants);
                tile_types = world.tile_types.take();
                launch.teams = super::persist_world::restore_world(world, state);
            }
            Some(ChunkKind::Object(ObjectKind::Scenario)) => {
                set_scenario(owner, state, super::persistent::chunk_object(c), sim_world);
                super::persistent::chunk_unown(c);
            }
            Some(ChunkKind::Calamities) => {
                let old = crate::gamecpp::records::state_record(st).mCalamityHelper as P;
                replace_restorable(
                    owner,
                    (old != 0).then_some(Restorable::Calamities(old)),
                    Restorable::Calamities(c),
                    |_sim_world| {
                        super::state::set_calamity_helper(state, c);
                    },
                    sim_world,
                );
                item = 0;
            }
            Some(ChunkKind::Object(ObjectKind::Environment)) => {
                let manager = super::persistent::chunk_object(c);
                let old = crate::gamecpp::records::state_record(st).mEnvironmentManager as P;
                replace_restorable(
                    owner,
                    (old != 0).then_some(Restorable::Environment(old)),
                    Restorable::Environment(manager),
                    |sim_world| {
                        super::state::set_environment(owner, state, manager, sim_world);
                    },
                    sim_world,
                );
                super::persistent::chunk_unown(c);
            }
            Some(ChunkKind::Multiplayer) => {}
            None => r = 3,
        }
        delete_persistent(item, sim_world);
        i += 1;
    }
    if r == PF_OK {
        let state = crate::gamecpp::records::state_record(st);
        if let Some(types) = tile_types {
            super::persist_world::install_tile_types(sim_world, state.mMap as u64, types);
        }
        super::weather::restore_geometry(owner, state.mEnvironmentManager as P, state.mEffectManager as P, sim_world);
        Ok(launch)
    } else {
        Err(r)
    }
}

/// `EEGameState::SetDefaultMapCenter`: the camera centred on the middle of the map, if there is one.
fn default_map_center(state: StagedGame, sim_world: &ee_sim::World) {
    let st = state.address();
    let map = crate::gamecpp::records::state_record(st).mMap as P;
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
    {
        let value = Ge3DPoint::new(center, center, 0.0);
        crate::gamecpp::records::edit_state(st, |r| r.mMapCenter = value)
    };
}

/// `EEGameStateLoader::RestorePlayers`: the loaded players moved into the game state (players past the slot count
/// become closed loaded players) and, when hosting, the server slot given to the local player; the helper's error.
fn restore_players(state: StagedGame, helper: P, sim_world: &mut ee_sim::World) -> i64 {
    let st = state.address();
    let mut local: i32 = 0;
    let max = super::persist_parts::fields(helper).mMaxPlayers;
    let mut players: Vec<P> = Vec::new();
    let r = super::persist_parts::pph_local_index(helper, &mut local) as i64;
    if r == PF_OK {
        crate::gamecpp::records::edit_state(st, |r| r.mLocalPlayer = local);
        // GetPlayers: the same test GetLocalPlayerIndex passed, so its players
        players = super::persist_parts::players(helper);
        if crate::gamecpp::records::state_record(st).mInScenarioEditor == true {
            super::state::players_resize(players.len());
            crate::gamecpp::records::edit_state(st, |r| r.mNumPlayersMade = max as i32);
        } else {
            super::state::players_resize(max as usize);
            crate::gamecpp::records::edit_state(st, |r| r.mNumPlayersMade = max as i32);
        }
        if r == PF_OK {
            for (i, &pl) in players.iter().enumerate() {
                if crate::gamecpp::records::state_record(st).mInScenarioEditor == false && i as u32 >= max {
                    super::state::loaded_push(pl);
                    let retained: Vec<_> =
                        (0..super::state::players_len()).map(|j| super::state::player(j) as u64).collect();
                    ({
                        let world = &mut *sim_world;
                        ee_sim::units::player_rest::remove_ally(world, &retained, pl as u64);
                    });
                    let options = crate::gamecpp::records::state_options_ptr(st);
                    crate::gamecpp::records::edit_options_player(
                        super::global_objects::opt_slot(options, i as u32 - 1),
                        |r| r.mType = 4,
                    );
                } else {
                    super::state::player_set(i, pl, sim_world);
                }
            }
        }
    }
    // only with the players read: a failed read left the list empty and the local index unset
    if r == PF_OK && super::net::present() && crate::gamecpp::net::global().is_server() {
        if players.len() > 1 {
            super::records::with_player_mut(players[1], |p| p.rts.mSlot = PS_SLOT_NONE, sim_world);
        }
        if (local as u32 as usize) < players.len() {
            super::records::with_player_mut(players[local as usize], |p| p.rts.mSlot = PS_SLOT_SERVER, sim_world);
        }
    }
    r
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
        if let Err(error) = ee_base::plat_sys::game_file::delete_file(name.to_bytes()) {
            ee_base::error::record_native_error(error.raw_os_error().unwrap_or(0) as u32);
        }
    }
    #[cfg(test)]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let old = Restorable::Environment(10);
        let next = Restorable::Environment(11);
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
        let live = weather::new_manager(env.clone());
        let before = Arc::strong_count(env);
        let borrowed = ObjectKind::Environment.borrowed(crate::sim_world::cell(), live);
        let owned = ObjectKind::Environment.owned(crate::sim_world::cell(), weather::new_manager(env.clone()));
        {
            let mut world = ee_sim::World::new();
            let chunks = SaveChunks(vec![persistent::new_seed(1), borrowed, owned], &mut world);
            let file = persistent::MemFile::new(32, 1);
            assert_eq!(file.handle().delete(), Ok(()));
            assert_ne!(write_chunks(&chunks.0, file.handle(), chunks.1), PF_OK);
        }
        assert_eq!(Arc::strong_count(env), before);
        assert!(Arc::ptr_eq(&weather::owner(live).unwrap(), env));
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
