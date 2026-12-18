//! `EEScreens.cpp`'s and `EEUserInterface.cpp`'s one-statement shims answered in Rust (UI round 15, Fork A): the
//! calls of [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= ui15a_direct::name` in `game_cpp.rs`. Each was a C++
//! shim whose statement called a Rust export, read or wrote a Rust record or global, or manipulated a Rust-owned
//! toolkit/render/net/file/sim object. The logic over `Cpp` and its tests on the recording fake are unchanged.
//!
//! As the other direct modules do, a NULL object the C++ would have crashed on is the caller's contract.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use core::ffi::c_void;

use crate::ui_host::scratch::geometry;
use crate::ui_runtime::world_stack::Handle as Cpp;
use ee_base::fs::cppobj::archive_find_file;
use ee_base::fs::spec::TempSpec;
use ee_base::fs::{FileHandle, FsFile, FsWrite};
use ee_base::input::bindings::CachedBinding;
use ee_base::input::hotkey::{HotKey, HotKeyEvent, ScanCode};
use ee_base::lle_enums::MouseEntity;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_base::ustring::UString;
use ee_net::net::ffi_protocol::{pr_get, pr_send_single};
use ee_sim::units::player_civ::EeGameCivFields;

use crate::commands::game_actions::ActionKind;
use crate::editor::es_direct;
use crate::gamecpp::global_objects::{self as gobj, GameOptionsM};
use crate::gamecpp::globals::get;
use crate::gamecpp::map::tile_height;
use crate::gamecpp::{cheats, net, options, persist_parts, persist_save, records as r, server_direct, startup, wstr};
use crate::hud::main_form_ffi;
use crate::hud::main_form_fields::with_objects;
use crate::menu::form_managers::with_sci;
use crate::preload_media;
use crate::ui_host::fs_direct;
use crate::ui_host::game_cpp::{EeScreensShimLongOut, EeScreensShimOut, EeScreensShimText, EeScreensShimULongOut};
use crate::ui_host::scratch::{Object, WideSlot as S};
use crate::ui_host::str_direct;
use ee_base::fs::ResultCode as _;

/// cbindgen:ignore
mod sys {

    pub(crate) use crate::gamecpp::editor_actions_host::sea_new as ee_screenscpp_sea_new;
    pub(crate) use crate::gamecpp::ghost_preview::{preview_at, preview_gate_at};
    pub(crate) use ee_sim::units::ucp_people::game::ee_units_ucp_can_convert;
    pub(crate) use ee_sim::units::uu_ffi::ee_units_uu_pick_wall_pieces;
    pub(crate) use ee_sim::units::uu_fill::game::ee_units_lf_can_heal;
}

use crate::ui_host::scratch::values as slots;

#[inline]
fn ptr<T>(h: usize) -> *mut T {
    core::ptr::with_exposed_provenance_mut(h)
}

/// `gUserInterface->Post(message, p1, p2)`.
fn ui_post(message: u32, p1: usize, p2: usize) {
    crate::ui_runtime::ui_objects::ui_post(message, ptr(p1), ptr(p2));
}

/// A shim's text slice (empty for NULL/len 0).
fn shim_bytes(t: EeScreensShimText<'_>) -> &[u8] {
    t.bytes()
}

/// `gViewport` (`gU4E8F08`): the main 3D viewport's center.
fn viewport_center() -> Ge2DPoint {
    let vp = crate::gamecpp::rast::game_viewport();
    Ge2DPoint { x: vp.x_center, y: vp.y_center }
}

use crate::campaign_host::editor_campaign;

// ---- hot keys (EEScreens.cpp)

/// Resolve the aircraft target under the viewport centre.
pub(crate) fn hk_location_at(sim_world: &ee_sim::World) -> bool {
    let center = viewport_center();
    let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap.cast();
    let mut point = geometry::HOT_KEY_TARGET.get();
    let tile = crate::gamecpp::map_more::ee_gamecpp_mx_location_at(map, &center, &mut point, true);
    geometry::HOT_KEY_TARGET.set(point);
    !tile.is_null()
}

/// `ee_gamecpp_map_tile_at(gWorld.mMap, (gU4E8F08.GetXCenter(), GetYCenter()), inX, inY)`.
pub(crate) fn hk_tile_at(x: EeScreensShimLongOut, y: EeScreensShimLongOut, sim_world: &ee_sim::World) {
    let center = viewport_center();
    let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap.cast();
    crate::gamecpp::map::ee_gamecpp_map_tile_at(map, &center, x.0, y.0);
}

// ---- campaign editor (EEScreens.cpp)

/// `CEC.Load(EEShimText(file), kScratchCampaignEditorKept, true)`.
pub(crate) fn cem_load(file: EeScreensShimText, sim_world: &mut ee_sim::World) -> u32 {
    let err = str_direct::scratch_handle(S::kScratchCampaignEditorKept);
    crate::campaign::campaign_load(editor_campaign(), file.bytes(), err as usize, true, sim_world) as u32
}

/// `CEC.Save(kScratchCampaignEditorKept)`.
pub(crate) fn cem_save(sim_world: &mut ee_sim::World) -> u32 {
    let err = str_direct::scratch_handle(S::kScratchCampaignEditorKept);
    crate::campaign::campaign_save(editor_campaign(), err as usize, sim_world) as u32
}

/// `EEScratch<FSPath*[2]>(kScratchCampaignEditorPaths)[0]->FindFile(CEC.GetCampaignName() + gCampaignExtension, kScratchCampaignEditorSpec)`.
pub(crate) fn cem_find_campaign() -> i64 {
    let mut joined = Vec::new();
    es_direct::cem_name(EeScreensShimOut::of(&mut joined));
    str_direct::campaign_extension(EeScreensShimOut::of(&mut joined));
    let name = UString::from_bytes(&joined);
    let mut directory = ee_base::fs::spec::TempSpec::startup();
    let status = slots::with_campaign_path(0, |path| match path.find_file(&name, &mut directory.0) {
        Ok(found) => {
            slots::CAMPAIGN_EDITOR_SPEC.set(found.into_handle());
            0
        }
        Err(error) => error.code(),
    });
    i64::from(status)
}

/// `archive->FindFile("Scenarios\\" + gU52A280 + EEShimText(text) + gScenarioExtension, kScratchCampaignEditorFile)`.
pub(crate) fn cem_archive_find(archive: usize, text: EeScreensShimText) -> ee_base::fs::Result<()> {
    let mut joined = Vec::from(&b"Scenarios\\"[..]);
    str_direct::scenario_prefix(EeScreensShimOut::of(&mut joined));
    let t = shim_bytes(text);
    let t_cut = &t[..t.iter().position(|&b| b == 0).unwrap_or(t.len())];
    joined.extend_from_slice(t_cut);
    str_direct::scenario_extension(EeScreensShimOut::of(&mut joined));
    let name = UString::from_bytes(&joined);
    crate::menu::file_archive::with(archive, |a| {
        let (found, status) = archive_find_file(a, &name).ok_or(ee_base::fs::Error::NotFound)?;
        slots::CAMPAIGN_EDITOR_FILE.set(found.into_handle());
        status
    })
}

/// `delete EEScratch<FSMemoryFile*>(kScratchCampaignEditorFile)`.
pub(crate) fn cem_file_delete() {
    fs_direct::spec_delete(slots::CAMPAIGN_EDITOR_FILE.take());
}

// ---- sounds (EEScreens.cpp)

/// `EESoundObject::Get(id)`.
pub(crate) fn sound_object(id: u32) -> usize {
    preload_media::sound_get(id)
}

/// `sound->LoadMedia()`.
pub(crate) fn sound_load_media(sound: usize) {
    let _ = preload_media::sound_load_media(sound);
}

/// `gSoundManager->Play(sound->GetSampleID(), 1.0f, 0.0f, 1.0f, false, NULL)`.
pub(crate) fn sound_play(sound: usize) {
    let sm = crate::gamecpp::globals::sound_manager();
    let sample = preload_media::sound_sample_id(sound);
    if let Some(sm) = sm {
        sm.play(sample, 1.0, 0.0, 1.0, false);
    }
}

/// `EESoundObject::Get(kSoundHotKeyAlarm)`.
pub(crate) fn sound_hot_key_alarm() -> usize {
    sound_object(ee_sim::game_ids::EESoundID::kSoundHotKeyAlarm as u32)
}

// A distinct menu source for an editable civilization. Player and editor
// identities refer to aligned allocations and cannot have this key.
pub(crate) const MENU_CIV: usize = 1;
static BUILDER_CIV: std::sync::LazyLock<std::sync::Mutex<EeGameCivFields>> = std::sync::LazyLock::new(|| {
    std::sync::Mutex::new(EeGameCivFields {
        mName: ee_sim::wide_text::WideText::new(),
        mNoPointsAdded: true,
        mUnchanged: true,
        ..Default::default()
    })
});

pub(crate) fn read_menu_civ<R>(read: impl FnOnce(&EeGameCivFields) -> R) -> R {
    read(&BUILDER_CIV.lock().unwrap())
}

pub(crate) fn civ_clear_upgrades() {
    BUILDER_CIV.lock().unwrap().mPurchasedUpgrades.clear();
}

pub(crate) fn civ_reset_points() {
    let mut civ = BUILDER_CIV.lock().unwrap();
    civ.mAvailablePoints = civ.mMaxPoints;
}

pub(crate) fn civ_set_points_and_max(points: i32) {
    let mut civ = BUILDER_CIV.lock().unwrap();
    civ.mMaxPoints = points as u32;
    civ.mAvailablePoints = points as u32;
}

pub(crate) fn open_civ_builder() {
    ui_post(0x420, MENU_CIV, 0);
}

// ---- options, sound load, communications, actions, media, cheats, campaign, network

/// `gWorld.mLobbyOptions = gGamePreferences.GetLastGameOptions()`.
pub(crate) fn options_from_last_game(sim_world: &ee_sim::World) {
    let dst = r::lobby_options_ptr(&sim_world.shared);
    let src = gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_OPTIONS;
    options::assign(r::user_interface().owner, dst, src, sim_world);
}

/// `EELoadSound(EEShimString(file), 0x31, *sample, *id, 0)`.
pub(crate) fn load_sound(file: EeScreensShimText, sample: EeScreensShimULongOut, id: EeScreensShimULongOut) {
    (*sample.0, *id.0) = startup::load_sound(&str_direct::shim_c_text(file), false).unwrap_or(startup::NO_SOUND);
}

/// `EEDeleteCommunications(gCommunications)`.
pub(crate) fn delete_communications() {
    crate::gamecpp::h(crate::gamecpp::O::CommDelete, 0, &[]);
}

/// `static_cast<EEServer*>(gCommunications)->ResetXfer()`.
pub(crate) fn server_reset_xfer() {
    if let Some(s) = net::global().server {
        // (a freed server has no transfer to reset)
        s.reset_xfer().ok();
    }
}

/// `static_cast<NESynchronousServer*>(gCommunications)->XferFileToClient(*lobby_file, lobby_header->mChecksum, send_to, *id, false)`.
pub(crate) fn server_xfer_lobby_file(slot: u8, id: EeScreensShimULongOut) {
    let Some(sv) = net::global().server else { return };
    // (the lobby's file is still kept as a number in the screens' slots)
    let file = es_direct::lobby_file();
    let header = es_direct::lobby_header();
    let checksum = persist_parts::with_header(header, |f| f.mChecksum);
    let send_to = crate::gamecpp::session_objs::ee_gamecpp_server_send_to_slot(slot);
    // (a slot that takes no transfer leaves the id as it was)
    if let Ok(out_id) = sv.xfer_file_to_client(file, checksum, send_to) {
        *id.0 = out_id;
    }
}

/// `static_cast<EEAction*>(new EEAUserPauseGame)`.
pub(crate) fn user_pause_new() -> usize {
    crate::gamecpp::game_actions_cpp_host::ga_new(ActionKind::Pause) as usize
}

/// `static_cast<EEAction*>(new EEAPlayerEvent)`.
pub(crate) fn player_event_new() -> usize {
    crate::gamecpp::game_actions_cpp_host::ga_new(ActionKind::PlayerEvent) as usize
}

pub(crate) fn new_local_server(owner: &'static crate::sim_world::WorldCell) {
    crate::gamecpp::entry_new_server(owner);
}

pub(crate) fn new_client(owner: &'static crate::sim_world::WorldCell) {
    crate::gamecpp::entry_new_client(owner);
}

pub(crate) fn uim_delete_form(form: usize, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_make::drop_form(ptr::<c_void>(form), sim_world);
}

/// `EEPreviewWall(tiles, technology, player)` (was EEGraphics.cpp's `ee_screenscpp_preview_wall`).
pub(crate) fn preview_wall_rust(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    tiles: &[[i32; 2]],
    technology: i32,
    player: i32,
    sim_world: &mut ee_sim::World,
) {
    let mut t: Vec<[i32; 2]> = tiles.iter().map(|&[x, y]| [x as i32, y as i32]).collect();
    ee_sim::units::uu_tiles::drop_repeated_tiles(&mut t);
    ee_sim::units::uu_tiles::drop_diagonal_corners(&mut t);
    let long_tiles: Vec<[i32; 2]> = t.iter().map(|&[x, y]| [x as i32, y as i32]).collect();
    let mut corners = vec![0 as i32; long_tiles.len()];
    let world = r::world_rts(&sim_world.shared);
    let world_player = world.mPlayers[player as usize];
    sys::ee_units_uu_pick_wall_pieces(owner, world.mMap as usize as u64, &long_tiles, &mut corners, sim_world);
    ee_sim::units::ghost_make::build_wall_ghosts(
        &mut crate::gamecpp::ghost_preview::footprint(owner, &session.ghost_units),
        &long_tiles,
        &corners,
        i64::from(technology),
        world_player as usize as u64,
        0.0,
        sim_world,
    );
}

fn boot_action(id: i32, no_pop: bool) -> usize {
    crate::gamecpp::game_actions_cpp_host::ga_new_with(crate::commands::game_actions::ActionKind::Boot, |act| {
        act.mStringID = id;
        act.mNoPop = no_pop;
    }) as usize
}

pub(crate) fn boot_client_new(id: i32) -> usize {
    boot_action(id, true)
}

pub(crate) fn boot_client_host_gone_new() -> usize {
    boot_action(ee_base::string_ids::IDS_HOST_OF_THIS_GAME_HAS_GONE as i32, false)
}

pub(crate) fn tp_save_action(name: EeScreensShimText, description: EeScreensShimText) {
    use crate::menu::dialog::request::PendingSave;
    let action = crate::gamecpp::game_actions_cpp_host::GameAction::new_with(
        crate::commands::game_actions::ActionKind::SaveGame,
        |act| {
            act.mFlag = true;
            act.data.file_name = name.bytes().to_vec();
            act.data.description = description.bytes().to_vec();
        },
    );
    crate::menu::question_answers_ffi::SAVE.set(PendingSave::Action(action));
}

static MF_TILES: std::sync::Mutex<Vec<[i32; 2]>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn mf_tiles_clear() {
    MF_TILES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub(crate) fn mf_tiles_add() {
    let tile = geometry::WALL_TILE.get();
    MF_TILES.lock().unwrap_or_else(|e| e.into_inner()).push(tile);
}

pub(crate) fn mf_preview_wall_call(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    let wall = rec.o.mWall.as_ref().expect("active wall placement").snapshot();
    let tiles = MF_TILES.lock().unwrap_or_else(|e| e.into_inner());
    preview_wall_rust(owner, session, &tiles, wall.technology as i32, wall.player as i32, sim_world);
}

pub(crate) fn mf_preview_wall_form(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    let form = rec.o.mForm;
    let Some(wall) = crate::hud::main_form_fields::wall(form as usize).map(|p| p.snapshot()) else { return };
    let tiles = MF_TILES.lock().unwrap_or_else(|e| e.into_inner());
    preview_wall_rust(owner, session, &tiles, wall.technology as i32, wall.player as i32, sim_world);
}

fn copy_intro_media(media: [Vec<u8>; 7]) {
    let intro = crate::menu::sci_calls::ffi::ee_screens_sci_get() as usize;
    with_sci(intro, |form| {
        for (dst, src) in form.mMediaStrings.iter_mut().zip(media) {
            *dst = crate::menu::form_managers::CampaignManager::text(&src);
        }
    });
}

/// `sci->mMediaStrings = header->mMediaStrings`.
pub(crate) fn intro_media_from_header(header: usize) {
    let strings = persist_parts::hdr_media(header, |media| media.each_ref().map(|s| s.bytes().to_vec()));
    copy_intro_media(strings);
}

/// `gCheatCodes->ParseCheatCode(EEShimText(text), *code, *parameter)`.
pub(crate) fn parse_cheat(
    text: EeScreensShimText,
    code: EeScreensShimLongOut,
    parameter: EeScreensShimLongOut,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    cheats::parse(owner, text.bytes(), code.0, parameter.0, sim_world);
}

/// `gUserInterface->PostLoadSavedGame(*spec)`.
pub(crate) fn post_load_saved_game(spec: FileHandle) {
    let copy = spec.with(|source| TempSpec::clone_from(source.spec()));
    POSTED_LOADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push_back(FileHandle::own(copy));
    ui_post(0x408, 0, 0);
}

/// The saved games posted to the UI thread to load (message 0x408, one each), oldest first.
static POSTED_LOADS: std::sync::Mutex<std::collections::VecDeque<FileHandle>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

/// The next posted saved game (message 0x408's file); NULL when none is left.
pub(crate) fn take_posted_load() -> FileHandle {
    POSTED_LOADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front().unwrap_or(FileHandle::NULL)
}

/// `gUserInterface->PostLoadSavedGame(EEScreensScenario())`.
pub(crate) fn rc_si_post_load() {
    post_load_saved_game(fs_direct::spec_slot(crate::ui_host::scratch::SpecSlot::kScratchScenario));
}

/// `EECampaignOf(EECampaignForm()).Load(EEShimText(file), kScratchCampaignError, false)`.
pub(crate) fn campaign_load(file: EeScreensShimText, sim_world: &mut ee_sim::World) -> bool {
    let file = file.bytes().split(|&b| b == 0).next().unwrap_or_default();
    let err = str_direct::scratch_handle(S::kScratchCampaignError);
    crate::campaign::campaign_load(es_direct::active_campaign(), file, err as usize, false, sim_world)
}

/// `gCommunications->ProcessLocalUserInput(EENewNEMRecord(kNetMessageClientConnectionRequest, {false, gBinaryChecksum}, {gGameVersion, EEShimText(name)}), kSlotNone)`.
pub(crate) fn send_connection_request(name: EeScreensShimText) {
    let m = server_direct::connection_request(false, shim_bytes(name));
    es_direct::send_local(m);
}

/// `EEScratch<NEProtocol*>(kScratchPgsProtocol)->SendSingle(EEShimString(host), port, payload.ptr, payload.len)`.
pub(crate) fn pgs_send(host: EeScreensShimText, port: u32, payload: EeScreensShimText) {
    let proto = slots::PGS_PROTOCOL.get();
    let h = str_direct::shim_c_text(host);
    // SAFETY: payload bytes valid for payload.len
    let data = payload.bytes();
    pr_send_single(proto, &h[..h.len().saturating_sub(1)], port as u16, data);
}

fn load_protocol(slot: &slots::Handle) {
    let mut proto = 0usize;
    if pr_get(0, &mut proto) == 0 {
        slot.set(proto);
    }
}

pub(crate) fn protocol_load() {
    load_protocol(&slots::SHIM_PROTOCOL);
}

pub(crate) fn sc_pgs_protocol() {
    load_protocol(&slots::PGS_PROTOCOL);
}

pub(crate) fn tt_adapters_protocol() {
    load_protocol(&slots::ADAPTERS_PROTOCOL);
}

/// `ee_gamecpp_world_move_to_slot(0xfe, gWorld.GetCurrentPlayer()->GetSlot(), 1, &protocol->GetLocalAddress(gNetworkAdapter))`.
pub(crate) fn world_move_player_to_editor(sim_world: &mut ee_sim::World) {
    let owner = crate::ui_runtime::ui_objects::ui().expect("active UI").owner;
    let slot = crate::gamecpp::records::player_rts(es_direct::current_player(sim_world), sim_world).mSlot;
    let addr = server_direct::local_address(slots::SHIM_PROTOCOL.get());
    crate::gamecpp::world::ee_gamecpp_world_move_to_slot(owner, 0xfe, slot, 1, ptr::<c_void>(addr as usize), sim_world);
}

/// The unit shown in the command panel.
pub(crate) fn main_group_selected_unit(sim_world: &mut ee_sim::World) -> usize {
    let group = crate::hud::main_form_fields::main_group_key(crate::ui_runtime::ui_objects::main_game_form() as usize);
    crate::hud::main_group::selected_unit(&mut crate::hud::main_group_ffi::Panel { group }, sim_world) as usize
}

/// The group selected after posting takes the menu's initial reference.
pub(crate) fn selected_group_take_formation(
    formation: ee_sim::formations::units::Formation,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::units::group_obj::{set_player_formation_in, FormationOrder};
    set_player_formation_in(es_direct::current_player(sim_world) as u64, FormationOrder::Menu(formation), sim_world);
}

// ---- lobby options scratch (`kScratchLobbyCopy`, `kScratchLLOptions`, `kScratchLLCurrent`)

type OptionsSlot = Object<core::mem::MaybeUninit<GameOptionsM>>;
static LOBBY_OPTIONS: OptionsSlot = Object::new();
static CURRENT_OPTIONS: OptionsSlot = Object::new();

fn options_slot(slot: &OptionsSlot, sim_world: &ee_sim::World) -> usize {
    slot.get(|| {
        let mut storage = Box::<GameOptionsM>::new_zeroed();
        options::construct_in_place(storage.as_mut_ptr() as usize, sim_world);
        storage
    }) as usize
}

/// `EEScratch<EEGameOptions*>(kScratchLobbyCopy) = new EEGameOptions`.
pub(crate) fn lobby_copy_new(sim_world: &ee_sim::World) {
    let p = Box::into_raw(Box::new(core::mem::MaybeUninit::<GameOptionsM>::zeroed())) as usize;
    options::construct_in_place(p, sim_world);
    slots::LOBBY_COPY.set(p);
}

pub(crate) fn lobby_copy_from_options(sim_world: &ee_sim::World) {
    options::assign(
        r::user_interface().owner,
        es_direct::lobby_copy(),
        r::lobby_options_ptr(&sim_world.shared),
        sim_world,
    );
}

pub(crate) fn lobby_copy_clear_load_type() {
    crate::gamecpp::records::edit_options(es_direct::lobby_copy(), |r| r.mLoadType = 0);
}

pub(crate) fn options_from_lobby_copy(sim_world: &ee_sim::World) {
    options::assign(
        r::user_interface().owner,
        r::lobby_options_ptr(&sim_world.shared),
        es_direct::lobby_copy(),
        sim_world,
    );
}

pub(crate) fn lobby_header_options(header: usize) -> usize {
    persist_parts::hdr_options(header)
}

/// The save game file into `slot` (left as it was when the file is not found).
fn open_into(file: EeScreensShimText, directory: EeScreensShimText, slot: &slots::FileSlot) -> ee_base::fs::Result<()> {
    slot.set(find_save_game_file(file.bytes(), directory.bytes())?);
    Ok(())
}

pub(crate) fn ll_open_lobby(file: EeScreensShimText, directory: EeScreensShimText) -> ee_base::fs::Result<()> {
    open_into(file, directory, &slots::LOBBY_FILE)
}

pub(crate) fn ll_open_check(file: EeScreensShimText, directory: EeScreensShimText) -> ee_base::fs::Result<()> {
    open_into(file, directory, &slots::LL_CHECK)
}

pub(crate) fn ll_options_from_header(header: usize, sim_world: &ee_sim::World) {
    options::assign(
        r::user_interface().owner,
        options_slot(&LOBBY_OPTIONS, sim_world),
        persist_parts::hdr_options(header),
        sim_world,
    );
}

fn header_max_players(header: usize) -> i32 {
    persist_parts::with_header(header, |f| f.mNumPlayers).wrapping_sub(1) as i32
}

pub(crate) fn ll_check_start(header: usize, sim_world: &ee_sim::World) -> bool {
    persist_save::ee_gamecpp_ps_check_saved_options(
        options_slot(&LOBBY_OPTIONS, sim_world) as *mut c_void,
        r::lobby_options_ptr(&sim_world.shared) as *mut c_void,
        true,
        header_max_players(header),
    )
}

pub(crate) fn ll_current_from_game(sim_world: &ee_sim::World) {
    options::assign(
        r::user_interface().owner,
        options_slot(&CURRENT_OPTIONS, sim_world),
        r::lobby_options_ptr(&sim_world.shared),
        sim_world,
    );
}

pub(crate) fn ll_current_load_type(load_type: u32, sim_world: &ee_sim::World) {
    crate::gamecpp::records::edit_options(options_slot(&CURRENT_OPTIONS, sim_world) as usize, |r| {
        r.mLoadType = load_type
    });
}

pub(crate) fn ll_check_load(header: usize, sim_world: &ee_sim::World) -> bool {
    persist_save::ee_gamecpp_ps_check_saved_options(
        options_slot(&LOBBY_OPTIONS, sim_world) as *mut c_void,
        options_slot(&CURRENT_OPTIONS, sim_world) as *mut c_void,
        false,
        header_max_players(header),
    )
}

// ---- display, screens calls, mouse entities, PDCS, debug sound, texts, editor start

/// `GXGameSize(percent, windowed, width, height)`.
pub(crate) fn disp_game_size(
    percent: u32,
    windowed: bool,
    width: EeScreensShimULongOut,
    height: EeScreensShimULongOut,
) {
    use ee_render::gx::{gx::Platform, modes, plat::RealPlatform};
    (*width.0, *height.0) = modes::game_size(&RealPlatform.display_info(), percent, windowed);
}

/// `gWorld.GetCurrentPlayer()->mSavedGroups.Reset(0x14, true)`.
pub(crate) fn sc_hk_reset_saved(sim_world: &mut ee_sim::World) {
    ee_sim::units::player_stats::record_hotkey(sim_world);
}

/// `MGF(form)->SetUIState(state)`.
pub(crate) fn sc_mg_set_ui_state(form: usize, state: i32, sim_world: &mut ee_sim::World) {
    main_form_ffi::set_ui_state_of(ptr::<c_void>(form as usize), state as i32 as i64, sim_world);
}

/// `MGF(form)->SetEntityGroup(group)`.
pub(crate) fn sc_mg_entity_group(form: usize, group: u32, sim_world: &mut ee_sim::World) {
    crate::ui_host::ui14a_direct::with_form_call(crate::sim_world::WorldScope::outputs(sim_world), ptr(form), |call| {
        main_form_ffi::ee_screens_main_form_entity_group(call, group as i32 as i64, sim_world);
    });
}

/// `static_cast<EEUnit*>(unit->mTileNode->mNext)`.
pub(crate) fn sc_unit_next(unit: usize, sim_world: &ee_sim::World) -> usize {
    r::unit_tile_next(unit, sim_world)
}

const SCREENS_AXES: [u32; 4] =
    [MouseEntity::XAxis as u32, MouseEntity::YAxis as u32, MouseEntity::MiddleButton as u32, MouseEntity::ZAxis as u32];

pub(crate) static SCREEN_AXIS: CachedBinding = CachedBinding::empty();

pub(crate) fn sc_mouse_entity_load(axis: u32) {
    SCREEN_AXIS.bind_mouse(SCREENS_AXES[(axis & 3) as usize]);
}

pub(crate) fn sc_mouse_entity_value() -> i64 {
    i64::from(SCREEN_AXIS.value())
}

pub(crate) fn sc_mouse_entity_normalized() -> i64 {
    i64::from(SCREEN_AXIS.normalized_value())
}

fn dsu_model_sound(second: bool, index: usize, sim_world: &ee_sim::World) {
    let unit = slots::DSU_UNIT.get();
    let model =
        r::try_with_unit_class(r::complex_of(unit, sim_world), |class| class.links.mModel.as_ptr() as usize, sim_world)
            .unwrap_or(0);
    slots::DEBUG_SOUND.set(preload_media::graphic_sound(model, second, index));
}

pub(crate) fn sc_dsu_sound7(sim_world: &ee_sim::World) {
    dsu_model_sound(false, 0, sim_world);
}
pub(crate) fn sc_dsu_sound8(sim_world: &ee_sim::World) {
    dsu_model_sound(true, 0, sim_world);
}
pub(crate) fn sc_dsu_sound9(sim_world: &ee_sim::World) {
    dsu_model_sound(false, 13, sim_world);
}
pub(crate) fn sc_dsu_sound10(sim_world: &ee_sim::World) {
    dsu_model_sound(true, 13, sim_world);
}

/// `EEScratch<EESoundObject*>(kScratchDebugSound)->SetVolume(volume)`.
pub(crate) fn sc_dsu_volume(volume: f32) {
    preload_media::sound_set_volume(slots::DEBUG_SOUND.get(), volume);
}

/// `EECampaignOf(kScratchPgsCampaign).Load(kScratchPgsFileName, kScratchPgsError, false)`.
pub(crate) fn tp_pgs_campaign_load(sim_world: &mut ee_sim::World) -> u32 {
    let file = crate::gamecpp::records::ref_of(str_direct::scratch(S::kScratchPgsFileName));
    let name = file.as_cstr().to_bytes().to_vec();
    let err = str_direct::scratch_handle(S::kScratchPgsError);
    crate::campaign::campaign_load(es_direct::active_campaign(), &name, err as usize, false, sim_world) as u32
}

pub(crate) fn tt_cs_progress_load(sim_world: &mut ee_sim::World) -> i64 {
    let mut name = Vec::new();
    es_direct::gt_campaign_name(EeScreensShimOut::of(&mut name));
    let checksum = es_direct::gv_campaign_checksum();
    // The load can reenter the UI. Release the lock before invoking the archive host.
    let mut progress = fs_direct::TEXT_PROGRESS.lock().unwrap().take().expect("live campaign progress");
    let result = progress.load(b"default", &name, checksum, false, sim_world);
    *fs_direct::TEXT_PROGRESS.lock().unwrap() = Some(progress);
    result as i64
}

pub(crate) fn tt_engine_ai(choice: u64) -> usize {
    crate::ui_host::ui15a_values::ai_handle(crate::cp_engine::by_choice(choice))
}

/// The lobby uses the manifest name through its first NUL.
pub(crate) fn tt_engine_ai_name(ai: usize, out: EeScreensShimOut) {
    if let Some(entry) = crate::ui_host::ui15a_values::ai_index(ai).and_then(crate::cp_engine::entry_at) {
        out.0.extend(entry.name.iter().copied().take_while(|&b| b != 0));
    }
}

// ---- Batch 2: hud_ctl, shell host cases, icon bar, shell/bars/sf shims

/// `gUserInterface->CloseForm(form)` (`Post(0x419, form)`).
pub(crate) fn ui_close_form(form: Cpp) {
    ui_post(0x419, form as usize, 0);
}

/// `(new EESEARust(kind, NULL, args[0..4]))->Dereference()`.
fn sea_new_and_release(kind: u32, args: [i32; 4], sim_world: &mut ee_sim::World) {
    let action = sys::ee_screenscpp_sea_new(kind, 0, args, sim_world);
    crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
}

/// Live camera bounds in editor coordinate order.
pub(crate) fn editor_scroll_edges() -> [f32; 4] {
    let scroll = crate::editor::editor_form_ffi::editor_handle(crate::editor::editor_form::EE_SCREENS_SEFM_EDGE_SCROLL);
    crate::gamecpp::game_actions_cpp_host::with_fields(scroll, |r| {
        let e = r.data.edges;
        [e.left, e.top, e.right, e.bottom]
    })
    .unwrap_or_default()
}

/// `EEARust::mEdges = GERectangle(left, top, right, bottom)`.
pub(crate) fn ga_set_edges(action: usize, left: f32, top: f32, right: f32, bottom: f32) {
    crate::gamecpp::game_actions_cpp_host::with_fields(action, |r| {
        r.data.edges = ee_base::math::types::GeRectangle { bottom, left, right, top };
    });
}

pub(crate) fn copy_first_player_to_all(sim_world: &mut ee_sim::World) {
    se_player_call(|tab, h| tab.copy_first_to_all(h, sim_world));
}

pub(crate) fn select_player_page(page: crate::editor::editor_players::PlayerPage, sim_world: &mut ee_sim::World) {
    se_player_call(|tab, h| tab.select_page(h, page, sim_world));
}

pub(crate) fn choose_player_count(line: usize, sim_world: &mut ee_sim::World) {
    if line < 15 {
        se_player_call(|tab, h| tab.choose_count(h, line as u32 + 2, sim_world));
    }
}

fn se_player_call(
    run: impl FnOnce(&crate::editor::editor_players::Players, &mut dyn crate::editor::editor_players::SeplHost),
) {
    let group = crate::editor::editor_form_ffi::editor_handle(
        crate::editor::editor_form::EE_SCREENS_SEFM_GROUP + crate::editor::editor_groups::TAB_PLAYERS,
    );
    crate::editor::editor_calls::with_players(group, run);
}

// ---- icon bar shims

pub(crate) fn ib_queued_goal(unit: usize, goal: u64, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::goals::queued_goal_in(unit as u64, goal as u32 as usize, sim_world) != 0
}

pub(crate) fn ib_select_these(ids: &[i32]) -> usize {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    let v = V::ids(crate::gamecpp::mrecord::Ids::Units(ids));
    new_record(ee_sim::message_ids::EEMessageID::kMessageSelectTheseUnits as u8, &[v])
}

// ---- shell / bars / sf shims

pub(crate) fn shim_tile_height() -> f32 {
    geometry::PICK_HEIGHT.get().unwrap_or_default()
}

pub(crate) fn map_tile_height(x: u32, y: u32, height: &mut f32, sim_world: &ee_sim::World) -> bool {
    let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap as usize;
    let tile = crate::gamecpp::map::map_tile(map, x as i64, y as i64);
    if tile == 0 {
        return false;
    }
    *height = tile_height(tile);
    true
}

/// Resolve the live list on every repeat so the previous transfer can change its selection.
pub(crate) fn move_technology(
    form: usize,
    arrow: crate::editor::editor_players::TechArrow,
    sim_world: &mut ee_sim::World,
) {
    let from_enabled = arrow.moves_from_enabled();
    let Some((lists, owner, _, _)) = crate::editor::editor_form_ffi::technologies(form) else { return };
    let list = &lists[usize::from(!from_enabled)];
    let selected = list.selected.map_or(-1, |i| i as i32);
    let count = list.ids.len();
    let Some([first, last]) = arrow.range(count as i32, selected) else { return };
    let player = owner as i32;
    if (0..16).contains(&player) {
        sea_new_and_release(
            crate::editor::editor_whole::EE_SCREENS_SEW_TECH_TREE,
            [first, last, player + 1, i32::from(from_enabled)],
            sim_world,
        );
    }
}

pub(crate) fn sh_tree_mark_player(tree: usize, sim_world: &ee_sim::World) {
    // SetPlayer records the owner's ID in the tree, including on reset and copy.
    let pid = crate::tech_tree::objects::with_tree(tree, |t| t.mPlayerIndex, sim_world) as u32;
    se_player_call(|tab, _| tab.mark_changed(pid, false));
}

pub(crate) fn remove_cargo(shell: usize, sim_world: &mut ee_sim::World) {
    let cargo = crate::editor::editor_form_ffi::cargo(shell);
    if let Some(id) = cargo.selected_id().filter(|_| cargo.shown) {
        sea_new_and_release(crate::editor::editor_whole::EE_SCREENS_SEW_DELETE_UNIT, [id as i32, 0, 0, 0], sim_world);
    }
}

// A placement edit copies the transform in, changes its orientation, then writes it back.
// Keep the zero initial matrix and release the lock before calling into the simulation.
static PLACEMENT: std::sync::Mutex<GeTransformation> = std::sync::Mutex::new(GeTransformation { m: [[0.0; 4]; 4] });

pub(crate) fn sh_tr_orient(angle: f32) {
    PLACEMENT.lock().unwrap_or_else(|e| e.into_inner()).set_orientation(
        ee_base::math::transform::RotationOrder::Ypr,
        angle,
        0.0,
        0.0,
    );
}

pub(crate) fn sh_editor_selected_count() -> u32 {
    crate::editor::editor_form_ffi::selected_unit_count()
}

pub(crate) fn sh_editor_selected(index: u32, sim_world: &ee_sim::World) -> usize {
    crate::editor::editor_form_ffi::selected_unit(index, sim_world)
}

pub(crate) fn sh_tr_from_unit(unit: usize, sim_world: &ee_sim::World) {
    let loc = r::complex_location_in(unit, sim_world);
    *PLACEMENT.lock().unwrap_or_else(|e| e.into_inner()) = loc;
}

pub(crate) fn sh_tr_to_unit(unit: usize, sim_world: &mut ee_sim::World, world_cell: &crate::sim_world::WorldCell) {
    let cx = r::complex_ptr(unit, sim_world);
    let m = PLACEMENT.lock().unwrap_or_else(|e| e.into_inner()).m;
    ee_sim::units::u12a_small::game::set_transformation_of(world_cell, cx as usize as u64, &m, true, sim_world);
}

const SH_KEYS: [u32; 3] = [
    ee_base::lle_enums::KeyCode::Comma as u32,
    ee_base::lle_enums::KeyCode::Period as u32,
    ee_base::lle_enums::KeyCode::Space as u32,
];

static SH_KEY: CachedBinding = CachedBinding::empty();

pub(crate) fn sh_key_load(which: u32) -> i64 {
    SH_KEY.bind_key(ScanCode(SH_KEYS[which as usize])).map_or_else(|e| i64::from(e.code()), |()| 0)
}

pub(crate) fn sh_key_just_pressed() -> bool {
    SH_KEY.test(HotKeyEvent::JustPressed)
}

pub(crate) fn sh_key_just_unpressed() -> bool {
    SH_KEY.test(HotKeyEvent::JustUnpressed)
}

pub(crate) fn sh_key_value() -> i64 {
    i64::from(SH_KEY.value())
}

pub(crate) fn sh_screen_line(x: f32, y: f32) {
    let p = Ge2DPoint { x, y };
    let mut line = ee_base::math::types::Ge3DLine::default();
    crate::gamecpp::map::ee_gamecpp_map_screen_line(&p, &mut line);
    geometry::SCREEN_LINE.set(line);
}

pub(crate) fn improvement_name(unit: i64, attr: i32, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
    let fields = r::read_unit_in(
        r::UnitKey::Handle(unit as usize),
        |world, u| {
            let upgrade = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(u.unit.mStats))?;
            Some(world.class(upgrade.class_id()?)?.fields)
        },
        sim_world,
    )?;
    ee_sim::units::improve::ee_units_improvement_name(&fields, attr)
}

pub(crate) fn improvement_gain(unit: r::UnitKey, level: i32, attr: i32, sim_world: &ee_sim::World) -> String {
    r::read_unit_in(
        unit,
        |world, u| {
            let up = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(u.unit.mStats))?;
            let class = world.class(up.class_id()?)?;
            let table = class.links.mImprovements;
            let table = (!table.is_null()).then(|| r::ref_of(table.as_ptr()));
            Some(ee_sim::units::improve::ee_units_improve_gain_records(
                &class.fields,
                table,
                &up.fields,
                up.levels(),
                level,
                attr,
            ))
        },
        sim_world,
    )
    .map(|gain| format!(" + {gain}"))
    .unwrap_or_default()
}

pub(crate) fn begin_improvement(
    owner: &'static crate::sim_world::WorldCell,
    unit: i64,
    attribute: i32,
    buy: bool,
    game: bool,
    sim_world: &mut ee_sim::World,
) {
    let action =
        crate::gamecpp::game_actions_cpp_host::GameAction::new(crate::commands::game_actions::ActionKind::Upgrade);
    crate::commands::game_actions_ffi::upgrade_begin(
        owner,
        &mut action.fields(),
        unit as usize,
        attribute,
        buy,
        game,
        sim_world,
    );
}

pub(crate) fn delete_unit(unit: usize, sim_world: &mut ee_sim::World) {
    let id = crate::gamecpp::records::with_unit(unit, |rec| rec.rts.mUnitID, sim_world) as i32;
    sea_new_and_release(crate::editor::editor_whole::EE_SCREENS_SEW_DELETE_UNIT, [id, 0, 0, 0], sim_world);
}

/// The arrow's model (`CreateModel(2, 4, 1, 0, 1, 0, "Unit Direction Model", 1)` and the constructor's quad), built
/// in Rust (R4.5b step 3): its mesh, material 0's ranges, its bounding volumes.
pub(crate) fn arrow_mesh_model(graphics: &ee_render::renderer::system::Graphics) -> ee_render::gfx::raster::EeGfxModel {
    use ee_render::renderer::built_models::ModelCounts;
    crate::gamecpp::ro_raster::media(graphics, |x| {
        let model = x.create_model(ModelCounts { polygons: 2, vertices: 4, sub_models: 0 }, "Unit Direction Model", 1);
        let (vertices, triangles) = crate::input::command_units_calls::arrow_mesh();
        x.store_mesh(model, &vertices, &triangles);
        x.material_ranges(model, 2, 4);
        x.model_bounds(model);
        model
    })
}
pub(crate) fn pt_improvement_level(unit: usize, kind: i64, sim_world: &ee_sim::World) -> i64 {
    r::read_unit_in(
        r::UnitKey::Handle(unit),
        |world, u| {
            let upgrade = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(u.unit.mStats))?;
            upgrade.levels().get(kind as i32 as usize).copied()
        },
        sim_world,
    )
    .map_or(0, i64::from)
}

pub(crate) fn pt_improvement_time(kind: i64) -> i64 {
    let row =
        (ee_data::world_constants::EEWorldConstant::kWorldImprovementTimeAreaEffect as i64 + kind as i32 as i64) as u32;
    ee_data::tables::world_entry_or_default(row).mLongValue as u32 as i64
}

pub(crate) fn pt_improvement_time2(kind: i64) -> i64 {
    let row =
        (ee_data::world_constants::EEWorldConstant::kWorldImprovementTimeAreaEffect as i64 + kind as i32 as i64) as u32;
    ee_data::tables::world_entry_or_default(row).mLongValue2 as u32 as i64
}

pub(crate) fn pt_total_cost(unit: usize, sim_world: &ee_sim::World) -> i64 {
    r::read_unit_in(
        r::UnitKey::Handle(unit),
        |world, u| Some(world.upgrade(ee_sim::ids::StatsHandle::opt_u64(u.unit.mStats))?.total_cost as i64),
        sim_world,
    )
    .unwrap_or_default()
}

pub(crate) fn portrait_unit_building(unit: usize, sim_world: &ee_sim::World) -> bool {
    let uc = r::unit_class_in(unit, sim_world);
    let cat = crate::gamecpp::records::with_class(uc, |rec| rec.fields.mCategory, sim_world) as usize;
    ee_sim::units::cls_dispatch::is_building(cat)
}

pub(crate) fn portrait_improvement_name(u: usize, sim_world: &ee_sim::World) {
    let name = crate::hud::hud_views::unit_owner(
        r::UnitKey::Handle(u),
        |w, unit, owner| {
            let stats = w.upgrade(unit.unit.mStats?.raw() as u64)?;
            let base = w.class(stats.class_id()?)?;
            let kind = w.class(unit.unit.mUnitClass?)?.fields.mUnitType;
            let improvement = owner.player().fields.mQueued.first_improvement(kind);
            ee_sim::units::improve::ee_units_improvement_name(&base.fields, improvement as i32)
        },
        sim_world,
    );
    if let Some(name) = name {
        str_direct::assign_shim_text(str_direct::scratch(S::kScratchPTName), EeScreensShimText::of(&name));
    }
}

pub(super) fn select_visible_type(
    owner: &'static crate::sim_world::WorldCell,
    lasso: &mut crate::commands::game_actions::EeScreensGaFields,
    unit: usize,
    mode: i64,
    sim_world: &mut ee_sim::World,
) {
    let rect = crate::gamecpp::rast::game_viewport().view_rectangle;
    let Some((unit_type, unit_id)) = r::read_unit_in(
        r::UnitKey::Handle(unit),
        |world, unit| {
            let ty = world.class(unit.unit.mUnitClass?)?.fields.mUnitType;
            Some((crate::commands::game_actions::lasso_type(ty, world.class_count()), unit.rts.mUnitID as i32))
        },
        sim_world,
    ) else {
        return;
    };
    crate::commands::game_actions_ffi::select_units(owner, lasso, &rect, mode as i32, unit_type, unit_id, sim_world);
}

pub(crate) fn selection_point(p: Ge2DPoint, sim_world: &ee_sim::World) {
    let (_, _, point) = crate::ui_runtime::uit_pick::ground_point(p, false, sim_world);
    geometry::UNIT_POINT.set(point);
}

pub(crate) fn uh_point(x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
    let (found, _, point) = crate::ui_runtime::uit_pick::ground_point(Ge2DPoint { x, y }, true, sim_world);
    geometry::UNIT_POINT.set(point);
    found
}

use crate::hud::hud_direct::{BoxCallHead, EeScreensCursorRead as CursorRead, FormCallHead};

fn can_attack_class(ctx: &CursorRead, index: u32, cargo: Option<u32>, sim_world: &ee_sim::World) -> bool {
    (|world: &ee_sim::World| {
        let group = crate::gamecpp::message::group(ctx.group as usize);
        let selected = *ee_sim::units::group_obj::members(world, group).get(index as usize)?;
        let units = world.units();
        let unit = units.get_by_handle(selected)?;
        let mut attacker = units.get(unit.unit.mComplexUnit?)?;
        if let Some(index) = cargo {
            attacker = units.get(attacker.complex.mCargo.get(index as usize).copied().flatten()?)?;
        }
        let target = units.get_by_handle(ctx.target as usize as u64)?;
        let class = world.class(target.unit.mUnitClass?)?;
        let view = ee_sim::world::UnitView::from_world_handle(world, attacker.as_handle())?;
        Some(ee_sim::units::ag_host::can_attack_class_in(world, view, class))
    })(sim_world)
    .unwrap_or(false)
}

/// Copy the two cursor properties while the target's graphic object is live.
/// A missing model has no aim point.
fn cursor_model(ctx: &CursorRead, sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
    let target = ctx.target as usize;
    let object = crate::gamecpp::gameops_direct::un_get_model(target, &[], &[], sim_world) as usize;
    crate::preload_media::graphic_default_point(object)
}

pub(crate) fn cur_t_has_model(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    cursor_model(ctx, sim_world).is_some()
}

pub(crate) fn cur_t_default_point(
    ctx: &CursorRead,
    point: crate::ui_host::game_cpp::EeScreensShimF32Out,
    sim_world: &ee_sim::World,
) {
    let p = cursor_model(ctx, sim_world).unwrap_or_default();
    *point.0 = [p.x, p.y, p.z];
}

pub(crate) fn cur_t_place(
    ctx: &CursorRead,
    x: f32,
    y: f32,
    z: f32,
    aim: crate::ui_host::game_cpp::EeScreensShimF32Out,
    sim_world: &ee_sim::World,
) {
    let target = ctx.target as u64;
    let loc = r::complex_location_in(target as usize, sim_world);
    let p = loc.apply_point(Ge3DPoint { x, y, z });
    *aim.0 = [p.x, p.y, p.z];
}

pub(crate) fn cur_can_gather(ctx: &CursorRead, flags: u32, sim_world: &ee_sim::World) -> bool {
    let group = crate::gamecpp::message::group(ctx.group as usize);
    let target = ctx.target as usize;
    r::read_unit_in(
        r::UnitKey::Handle(target),
        |world, unit| {
            let tile = (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY));
            let worker = ee_sim::units::group_obj::find_unit_with_flags(world, group, flags);
            Some(
                ee_sim::units::eu_body::gather_class_in(world, (worker, target as u64), tile, (false, false)).is_some(),
            )
        },
        sim_world,
    )
    .expect("live unit")
}

pub(crate) fn cur_convert(ctx: &CursorRead, index: u32, sim_world: &mut ee_sim::World) -> bool {
    let grp = ctx.group as usize;
    let target_cx = r::complex_ptr(ctx.target as usize, sim_world);
    let owner = ctx.owner.unwrap_or_else(|| r::user_interface().owner);
    let u = crate::gamecpp::message::group_unit(owner, grp, index as i32, sim_world) as *mut c_void;
    let mut shielded = crate::ui_host::obj_direct::cur_shielded();
    let result = sys::ee_units_ucp_can_convert(owner, u, target_cx, &mut shielded, sim_world);
    crate::ui_host::obj_direct::cur_set_shielded(shielded);
    result
}

pub(crate) fn cur_seen(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    ctx.owner.is_some_and(|owner| {
        ee_sim::combat::cg_query::is_seen_by_for(
            owner,
            ctx.target as usize as u64,
            ctx.player as usize as u64,
            true,
            sim_world,
        )
    })
}

pub(crate) fn cur_can_heal(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    let target_cx = r::complex_of(ctx.target as usize, sim_world) as u64;
    ctx.owner
        .is_some_and(|owner| sys::ee_units_lf_can_heal(owner, ctx.first as usize as u64, target_cx, sim_world) != 0)
}

pub(crate) fn cur_sel_can_attack(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    can_attack_class(ctx, index, None, sim_world)
}

pub(crate) fn cur_cargo_can_attack(ctx: &CursorRead, index: u32, cargo: u32, sim_world: &ee_sim::World) -> bool {
    can_attack_class(ctx, index, Some(cargo), sim_world)
}

// ---- Batch 2: MainGame shims (mf_*, mff_*, md_*, mfb_*, gate/mouse/bitmap)

pub(crate) fn picked_seen_by_current(call: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    let picked = r::unit_handle_opt(call.o.mPicked, sim_world) as u64;
    let player = es_direct::current_player(sim_world) as u64;
    call.owner
        .or(call.scope.owner)
        .is_some_and(|owner| ee_sim::combat::cg_query::is_seen_by_for(owner, picked, player, true, sim_world))
}

pub(crate) fn mf_first_selected(call: &mut FormCallHead, sim_world: &ee_sim::World) -> bool {
    let first = crate::gamecpp::utilities::first_selected_unit(
        call.owner.or(call.scope.owner).unwrap_or_else(|| r::user_interface().owner),
        sim_world,
    );
    if let Some(first) = first {
        call.o.mFirst = r::arena_unit_id(first, sim_world);
    }
    first.is_some()
}

pub(crate) fn first_distance_squared(call: &FormCallHead, x: f32, y: f32, z: f32, sim_world: &ee_sim::World) -> f32 {
    let owner = call.owner.or(call.scope.owner).expect("selected unit requires world owner");
    let cx = (|w: &ee_sim::World| {
        let Some(first) = call.o.mFirst.and_then(|id| w.units().get(id)) else { return 0 };
        w.units().handle_of_opt(first.unit.mComplexUnit)
    })(sim_world);
    ee_sim::units::uc_rest::game::distance_3d(owner, cx, [x, y, z], sim_world)
}

pub(crate) fn player_add_event(x: i64, y: i64, kind: i32, sim_world: &mut ee_sim::World) {
    let pl = es_direct::current_player(sim_world);
    let Some(ui) = crate::ui_runtime::ui_objects::ui() else { return };
    let batch = ee_sim::units::player_events::EventBatch::message(pl as u64, (x as i32, y as i32), kind);
    crate::gamecpp::player_hosts::deliver_events(ui.owner, batch, sim_world);
}

pub(crate) fn cinematic_ending(sim_world: &ee_sim::World) -> bool {
    ee_sim::ids::ScenarioManagerId::from_raw(
        crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as usize as u64,
    )
    .and_then(|mid| {
        let world = &*sim_world;
        world.scenario().manager(mid).map(|mgr| mgr.fields.mIsEndingCinematic)
    })
    .unwrap_or(false)
}

pub(crate) fn mf_start_selection(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    crate::ui_host::ui14a_direct::update_selection(
        call.owner.or(call.scope.owner).expect("selection world"),
        call.o.mForm,
        true,
        sim_world,
    );
}

pub(crate) fn mf_start_command(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(session) = call.session.as_deref() {
        crate::ui_host::ui14a_direct::update_command(
            call.owner.or(call.scope.owner).expect("command session"),
            call.o.mForm,
            Some(&session.camera),
            sim_world,
        );
    }
}

pub(crate) fn gate_preview(
    rec: &FormCallHead,
    x: f32,
    y: f32,
    direction: EeScreensShimLongOut,
    sim_world: &mut ee_sim::World,
) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    sys::preview_gate_at(owner, session, Ge2DPoint { x, y }, direction.0, sim_world);
}

pub(crate) fn mf_wall_update(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    let form = call.o.mForm;
    let (x, y) = crate::ui_runtime::uit_direct::sh_form_mouse(form);
    let Some(wall) = crate::hud::main_form_fields::wall(form as usize) else { return };
    crate::ui_host::ui14a_direct::with_form_args(
        crate::sim_world::WorldScope::outputs(sim_world),
        crate::ui_runtime::ui_objects::main_game_form(),
        |o| o.mWall = Some(wall),
        |c| main_form_ffi::ee_screens_wall_update(c, x, y, sim_world),
    );
}

pub(crate) fn mf_gate_update(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    let form = call.o.mForm;
    let (x, y) = crate::ui_runtime::uit_direct::sh_form_mouse(form);
    let Some(gate) = crate::hud::main_form_fields::gate(form as usize) else { return };
    crate::ui_host::ui14a_direct::with_form_args(
        crate::sim_world::WorldScope::outputs(sim_world),
        crate::ui_runtime::ui_objects::main_game_form(),
        |o| o.mGate = Some(gate),
        |c| main_form_ffi::ee_screens_gate_update(c, x, y, sim_world),
    );
}

pub(crate) fn mouse_tile(x: EeScreensShimLongOut, y: EeScreensShimLongOut, sim_world: &ee_sim::World) {
    crate::ui_runtime::uit_pick::ground_tile(crate::rts::mouse::position(), x, y, true, sim_world);
}

pub(crate) fn gate_preview_at_mouse(
    rec: &FormCallHead,
    direction: EeScreensShimLongOut,
    sim_world: &mut ee_sim::World,
) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    sys::preview_gate_at(owner, session, crate::rts::mouse::position(), direction.0, sim_world);
}

fn dialog_portrait(
    call: &FormCallHead,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::world::unit_class_fields::ButtonHandle> {
    let kind = call.o.mMessage.as_ref().map_or(0, |m| m.mFields.mUnitType);
    {
        let w = &*sim_world;
        ee_sim::scenario::store::dialog_portrait_in(w, kind)
    }
}

pub(crate) fn mf_info_has_button(call: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    dialog_portrait(call, sim_world).is_some()
}

/// Recheck the player's upgrade after any intervening UI action.
pub(crate) fn mf_info_portrait_id(call: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    dialog_portrait(call, sim_world).map_or(-1, |button| crate::ui_runtime::uit_direct::mg_object_id(button.raw()))
}

pub(crate) fn mf_info_load_sound(call: &FormCallHead, sample: EeScreensShimULongOut, length: EeScreensShimULongOut) {
    let mut joined = Vec::from(&b"Sounds\\"[..]);
    if let Some(dialog) = &call.o.mMessage {
        joined.extend_from_slice(dialog.mSound.bytes());
    }
    (*sample.0, *length.0) = startup::load_sound(&joined, true).unwrap_or(startup::NO_SOUND);
}

pub(crate) fn mf_scroll_set_edges(call: &FormCallHead, left: f32, top: f32, right: f32, bottom: f32) {
    let form = call.o.mForm;
    let Some(scroll) = with_objects(form as usize, |o| o.mScroll.handle()) else { return };
    if scroll != 0 {
        ga_set_edges(scroll, left, top, right, bottom);
    }
}

pub(crate) fn mf_unit_load(call: &mut FormCallHead, unit: u32, sim_world: &ee_sim::World) {
    call.o.mUnit = crate::hud::hud_views::local_unit(call.scope, unit, sim_world).map(|(_, generation)| generation);
}

pub(crate) fn mf_ghost_of_node(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (call.owner, call.session.as_deref()) else { return };
    let node = call.o.mNode.expect("the form's tech node");
    let unit_class = crate::tech_tree::objects::nd(node, sim_world).mUnitClass as i64;
    let pl = es_direct::current_player(sim_world) as u64;
    ee_sim::units::ghost_make::create(
        &mut crate::gamecpp::ghost_preview::footprint(owner, &session.ghost_units),
        unit_class,
        pl,
        0.0,
        false,
        sim_world,
    );
}

pub(crate) fn mf_ghost_of_calamity(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (call.owner, call.session.as_deref()) else { return };
    let kl = call.o.mCalamity as usize;
    let unit_class = crate::gamecpp::records::calamity_class(kl).mUnitClassIndex as i64;
    let pl = es_direct::current_player(sim_world) as u64;
    ee_sim::units::ghost_make::create(
        &mut crate::gamecpp::ghost_preview::footprint(owner, &session.ghost_units),
        unit_class,
        pl,
        0.0,
        false,
        sim_world,
    );
}

pub(crate) fn mf_fps(_call: &FormCallHead) -> f32 {
    let scr = crate::ui_host::obj_direct::screen_index();
    crate::gamecpp::rast::rast_on(scr).frames_per_second()
}

pub(crate) fn mff_read_bool(mut file: FileHandle, field: &mut bool) -> i64 {
    file.read_bool().store_in(field) as i64
}

pub(crate) fn mff_write_bool(mut file: FileHandle, value: bool) -> i64 {
    file.write_bool(value).code() as i64
}

pub(crate) fn mf_find_gate_wall(
    direction: EeScreensShimLongOut,
    sim_world: &ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) -> bool {
    use ee_sim::units::ucb_gate::{self, game::OwnedGate};
    let Some(dir) =
        ucb_gate::find_gate_wall(&mut OwnedGate(world_cell), geometry::WALL_TILE.get(), sim_world).filter(|d| *d >= 0)
    else {
        return false;
    };
    *direction.0 = dir as i32;
    true
}

pub(crate) fn mf_preview_placement_mouse(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    sys::preview_at(owner, session, crate::rts::mouse::position(), sim_world);
}

pub(crate) fn mf_population_limit(_rec: &FormCallHead, sim_world: &mut ee_sim::World) -> i64 {
    {
        let world = &mut *sim_world;
        let player = ee_sim::world::WorldView::from_world(world)
            .and_then(|view| view.current_player())
            .expect("live current player")
            .handle();
        i64::from(ee_sim::cp::player_game::production_limit(world, player))
    }
}

pub(crate) fn mf_label_player_color(_call: &FormCallHead, control: i64, player: i64, sim_world: &ee_sim::World) {
    crate::iced_ui::hud_model::record_player_color(control as u32, crate::gamecpp::pcolor(player as usize, sim_world));
}

/// Formats `sprintf(out, fmt, name, time)` for wonder victory countdown (`%s`, `%u`/`%lu`/`%d`/`%ld`, `%%`).
fn format_str_ulong(fmt: &[u8], name: &[u8], time: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(fmt.len() + name.len() + 16);
    let mut i = 0;
    while i < fmt.len() {
        if fmt[i] == b'%' && i + 1 < fmt.len() {
            i += 1;
            if fmt[i] == b'%' {
                out.push(b'%');
                i += 1;
                continue;
            }
            while i < fmt.len() && matches!(fmt[i], b'-' | b'+' | b' ' | b'#' | b'0'..=b'9' | b'.' | b'l' | b'h') {
                i += 1;
            }
            if i < fmt.len() {
                match fmt[i] {
                    b's' => out.extend_from_slice(name),
                    b'u' => out.extend_from_slice(time.to_string().as_bytes()),
                    b'd' | b'i' => out.extend_from_slice((time as i32).to_string().as_bytes()),
                    other => out.push(other),
                }
                i += 1;
            }
        } else {
            out.push(fmt[i]);
            i += 1;
        }
    }
    out
}

pub(crate) fn mf_wonder_print(call: &mut FormCallHead, player: i64, time: i64, sim_world: &ee_sim::World) {
    let name = crate::gamecpp::player_name(player as usize, sim_world);
    let fmt = crate::gamecpp::records::ref_of(str_direct::scratch(S::kScratchMFFormat));
    let text = format_str_ulong(fmt.bytes(), &name, time as u32);
    call.text.assign_bytes(&text);
}

pub(crate) fn mf_text_time(call: &mut FormCallHead) {
    let time = crate::physics::physics_time_string(get!(gPhysics) as usize);
    call.text.assign_bytes(time.as_bytes());
}

pub(crate) fn mf_lag_color(_call: &FormCallHead, control: i64, player: i64, sim_world: &ee_sim::World) {
    let pl = r::player_at(&sim_world.shared, player as usize);
    let rgb = if pl == 0 { [1.0; 3] } else { crate::gamecpp::pcolor(pl, sim_world) };
    crate::iced_ui::hud_model::record_player_color(control as u32, rgb);
}

pub(crate) fn mf_has_instructions(sim_world: &ee_sim::World) -> bool {
    ee_sim::ids::ScenarioManagerId::from_raw(
        crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as usize as u64,
    )
    .and_then(|mid| {
        let world = &*sim_world;
        world.scenario().manager(mid).map(|mgr| !mgr.media_strings.mInstructions.bytes_vec().is_empty())
    })
    .unwrap_or(false)
}

pub(crate) fn mf_calamity_load(call: &mut FormCallHead, calamity: i64) {
    call.o.mCalamity = sbt_calamity_class(calamity) as *mut c_void;
}

pub(crate) fn md_point(call: &mut FormCallHead, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
    let (found, tile, point) = crate::ui_runtime::uit_pick::ground_point(Ge2DPoint { x, y }, true, sim_world);
    call.o.mTile = tile;
    geometry::MOUSE_POINT.set(point);
    found
}

pub(crate) fn md_point_xy(
    call: &mut FormCallHead,
    x: f32,
    y: f32,
    tile_x: EeScreensShimLongOut,
    tile_y: EeScreensShimLongOut,
    sim_world: &ee_sim::World,
) -> bool {
    let (found, tile) = crate::ui_runtime::uit_pick::ground_tile(Ge2DPoint { x, y }, tile_x, tile_y, true, sim_world);
    call.o.mTile = tile;
    found
}

pub(crate) fn md_tile_seen(call: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    let tile = call.o.mTile as usize;
    let pl = es_direct::current_player(sim_world);
    let player = r::player_rts(pl, sim_world);
    player.mSeesAll || crate::gamecpp::map::tile_visibility(tile, player.mPlayerID as usize) > 1
}

pub(crate) fn md_can_convert(call: &FormCallHead, unit: i64, sim_world: &mut ee_sim::World) -> bool {
    let pl = es_direct::current_player(sim_world);
    let owner = call.owner.or(call.scope.owner).expect("live conversion owner");
    let u = crate::gamecpp::message::with_selected_members(
        pl,
        |members| members.get(unit as u32 as usize).copied().unwrap_or(0) as usize as *mut c_void,
        sim_world,
    );
    let picked_cx = r::complex_ptr(r::unit_handle_opt(call.o.mPicked, sim_world), sim_world);
    let mut in_range = crate::ui_host::obj_direct::md_in_range();
    let result = sys::ee_units_ucp_can_convert(owner, u, picked_cx, &mut in_range, sim_world);
    crate::ui_host::obj_direct::md_in_range_set(in_range);
    result
}

pub(crate) fn md_order_at_picked(call: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    let Some(owner) = call.owner.or(call.scope.owner) else { return };
    let session = call.session.clone().unwrap_or_else(|| owner.shared());
    let p = Ge2DPoint { x, y };
    crate::gamecpp::utilities::order_at_cursor(
        owner,
        &session,
        &p,
        r::unit_handle_opt_in(call.o.mPicked, sim_world),
        sim_world,
    );
}

pub(crate) fn md_order_at_complex(call: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    let Some(owner) = call.owner.or(call.scope.owner) else { return };
    let session = call.session.clone().unwrap_or_else(|| owner.shared());
    let p = Ge2DPoint { x, y };
    let cx = r::complex_of_in(r::unit_handle_opt_in(call.o.mPicked, sim_world), sim_world);
    crate::gamecpp::utilities::order_at_cursor(owner, &session, &p, cx, sim_world);
}

pub(crate) fn md_calamity_effect(call: &FormCallHead, x: f32, y: f32, z: f32, sim_world: &mut ee_sim::World) {
    let Some(owner) = call.owner.or(call.scope.owner) else { return };
    let session = call.session.clone().unwrap_or_else(|| owner.shared());
    let p = Ge3DPoint { x, y, z };
    crate::gamecpp::utilities::make_click_effect(
        owner,
        &session,
        &p,
        r::unit_handle_opt_in(call.o.mPicked, sim_world),
        sim_world,
    );
}

pub(crate) fn md_preview(call: &FormCallHead, sim_world: &mut ee_sim::World) {
    let (Some(owner), Some(session)) = (call.owner, call.session.as_deref()) else { return };
    let (x, y) = crate::ui_runtime::uit_direct::sh_form_mouse(call.o.mForm);
    sys::preview_at(owner, session, Ge2DPoint { x, y }, sim_world);
}

// ---- Batch 3: PanelGroups, MainGroup and StatusBox

/// Latest value of the local player’s statistics series 5.
pub(crate) fn group_conversions(sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::world_stats::player_last(
        crate::gamecpp::records::user_interface().owner,
        es_direct::current_player(sim_world),
        [5],
        sim_world,
    )[0] as i32
}

use crate::hud::main_form_fields::{with_group, StatusFields};

pub(crate) fn mg_owner(group: usize) -> *mut c_void {
    with_group(group, |g| g.owner as *mut c_void).unwrap_or_default()
}

pub(crate) fn mg_mode(group: usize) -> i64 {
    with_group(group, |g| i64::from(g.fields.mMode)).unwrap_or_default()
}

pub(crate) fn mg_remove_hot_keys(group: usize) {
    if let Some(owner) = with_group(group, |g| g.owner) {
        crate::ui_host::ui14a_direct::Shortcuts(owner as *mut _).clear(2);
    }
}

pub(crate) fn mg_research_queued(complex: usize, node: usize, sim_world: &ee_sim::World) -> bool {
    let id = crate::tech_tree::objects::nd(crate::tech_tree::objects::live(node), sim_world).mID;
    crate::gamecpp::records::with_unit(
        complex,
        |rec| rec.complex.mBuildQueue.iter().any(|e| e.mTechnology == id),
        sim_world,
    )
}

pub(crate) fn mg_add_hot_key(group: usize, key: usize) {
    if let Some(owner) = with_group(group, |g| g.owner) {
        crate::ui_host::ui14a_direct::Shortcuts(owner as *mut _).copy_command(HotKey(key));
    }
}

pub(crate) fn mg_saved_groups_reset(sim_world: &mut ee_sim::World) {
    sc_hk_reset_saved(sim_world);
}

fn with_box_call(
    box_: StatusFields,
    unit: usize,
    complex: usize,
    f: impl FnOnce(&mut BoxCallHead),
    sim_world: &ee_sim::World,
) {
    f(&mut BoxCallHead {
        o: crate::hud::hud_fields::EeScreensStatusBoxCallObjects {
            mBox: box_,
            mUnit: r::arena_unit_id_in(unit as u64, sim_world),
            mComplex: r::arena_unit_id_in(complex as u64, sim_world),
        },
        text: Default::default(),
    });
}

pub(crate) fn mg_box_fill(group: usize, unit: usize, sim_world: &ee_sim::World) {
    let Some(box_) = with_group(group, |g| g.status.clone()) else { return };
    with_box_call(
        box_,
        unit,
        0,
        |c| {
            crate::hud::status_box_ffi::ee_screens_status_box_fill(c, unit != 0, sim_world);
        },
        sim_world,
    );
}

pub(crate) fn mfb_group_main(form: usize) {
    crate::hud::main_form_fields::replace_group(form, true);
}

pub(crate) fn mfb_group_delete(form: usize) {
    crate::hud::main_form_fields::replace_group(form, false);
}

pub(crate) fn mg_box_refresh(group: usize, unit: usize, sim_world: &ee_sim::World) {
    let Some(box_) = with_group(group, |g| g.status.clone()) else { return };
    with_box_call(
        box_,
        unit,
        0,
        |c| {
            crate::hud::status_box_ffi::ee_screens_status_box_refresh(c, sim_world);
        },
        sim_world,
    );
}

pub(crate) fn mg_box_hide(group: usize, sim_world: &ee_sim::World) {
    let Some(box_) = with_group(group, |g| g.status.clone()) else { return };
    with_box_call(
        box_,
        0,
        0,
        |c| {
            crate::hud::status_box_ffi::ee_screens_status_box_hide_backgrounds(c, sim_world);
        },
        sim_world,
    );
}

pub(crate) fn mg_box_queued(group: usize, unit: usize, sim_world: &ee_sim::World) {
    let Some(box_) = with_group(group, |g| g.status.clone()) else { return };
    let cx = r::complex_of(unit, sim_world);
    with_box_call(
        box_,
        0,
        cx,
        |c| {
            crate::hud::status_box_ffi::ee_screens_status_box_update_queued(c, sim_world);
        },
        sim_world,
    );
}

pub(crate) fn mg_unit_behavior_is(unit: usize, behavior: i64, sim_world: &ee_sim::World) -> bool {
    r::read_unit_in(
        r::UnitKey::Handle(unit),
        |world, unit| {
            let cx = world.units().get(unit.unit.mComplexUnit?)?;
            Some(ee_sim::world::unit_fields::behavior_matches(world, cx.complex.mBehavior, behavior as usize))
        },
        sim_world,
    )
    .unwrap_or(false)
}

pub(crate) fn mg_timer_text(_group: usize, control: u32, text: EeScreensShimText) {
    crate::iced_ui::hud_model::record_label(control, shim_bytes(text));
}

pub(crate) fn mg_verify(line: i64) {
    ee_base::error::verify("EEUserInterface.cpp", line as i32 as u32, "false");
}

fn box_unit(call: &BoxCallHead, sim_world: &ee_sim::World) -> usize {
    r::unit_handle_opt_in(call.o.mUnit, sim_world)
}

/// Resolve the generation-checked unit and its live upgrade together.
fn box_upgrade_name(call: &BoxCallHead, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
    r::read_unit_in(
        r::UnitKey::Id(call.o.mUnit?),
        |world, unit| {
            let upgrade = world.upgrade(unit.unit.mStats?.raw_u64())?;
            Some(upgrade.name().bytes_vec())
        },
        sim_world,
    )
}

pub(crate) fn sb_name_empty_fill(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    box_upgrade_name(call, sim_world).is_none_or(|name| name.is_empty())
}

pub(crate) fn sb_name_empty(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    sb_name_empty_fill(call, sim_world)
}

pub(crate) fn sb_text_stats_name(call: &mut BoxCallHead, sim_world: &ee_sim::World) {
    let name = box_upgrade_name(call, sim_world).unwrap_or_default();
    call.text.assign_bytes(&name);
}

pub(crate) fn sb_text_civ(call: &mut BoxCallHead, sim_world: &ee_sim::World) {
    let pl = r::unit_player_in(box_unit(call, sim_world), sim_world);
    let mut name = Vec::new();
    es_direct::gt_player_civilization(pl, EeScreensShimOut(&mut name), sim_world);
    call.text.assign_bytes(&name);
}

pub(crate) fn sb_verify_armor_count() {
    ee_base::error::verify("EEUserInterface.cpp", 367, "this->mArmorAttributeCount <= keeuifmgsbMaxAttributes");
}

pub(crate) fn sb_verify_count() {
    ee_base::error::verify("EEUserInterface.cpp", 708, "this->mAttributeCount <= keeuifmgsbMaxAttributes");
}

pub(crate) fn sbt_conversion_cost(unit: usize, sim_world: &ee_sim::World) -> i64 {
    let cx = r::complex_of(unit, sim_world);
    let base = ee_data::tables::world_entry_or_default(
        ee_data::world_constants::EEWorldConstant::kWorldConversionFaithCost as u32,
    )
    .mLongValue;
    let power = crate::gamecpp::records::with_upgrade(
        ee_sim::ids::StatsHandle::opt_raw(crate::gamecpp::records::with_unit(cx, |rec| rec.unit.mStats, sim_world)),
        |rec| rec.fields.mPower,
        sim_world,
    ) as i32;
    ee_sim::combat::conversion_cost(&ee_sim::combat::EeCombatConversionCostIn { cost: base, power }) as i32 as i64
}

pub(crate) fn sbt_node_calamity_class(node: usize, sim_world: &ee_sim::World) -> usize {
    let cal = crate::tech_tree::objects::nd(crate::tech_tree::objects::live(node), sim_world).mCalamity;
    sbt_calamity_class(i64::from(cal))
}

pub(crate) fn sbt_calamity_class(calamity: i64) -> usize {
    crate::ui_runtime::ui_objects::ui().map_or(0, |ui| {
        crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_of(
            &ui.session.environment.calamities,
            calamity as u32,
        ) as usize
    })
}

fn class_upgrade_name(
    _owner: &crate::sim_world::WorldCell,
    key: ee_sim::units::rec::ClassRef,
    sim_world: &ee_sim::World,
) -> Option<Vec<u8>> {
    {
        let world = &*sim_world;
        ee_sim::units::player::current_upgrade_name(world, key)
    }
}

pub(crate) fn sbt_class_upgrade_named(class: usize, sim_world: &ee_sim::World) -> bool {
    class_upgrade_name(r::user_interface().owner, ee_sim::units::rec::ClassRef::Handle(class as u64), sim_world)
        .is_some_and(|name| !name.is_empty())
}

pub(crate) fn sbt_text_upgrade_name(call: &mut FormCallHead, class: i64, sim_world: &ee_sim::World) {
    let owner = call.owner.or(call.scope.owner).unwrap_or_else(|| r::user_interface().owner);
    let name = ee_sim::units::rec::ClassRef::at(class as usize)
        .and_then(|key| class_upgrade_name(owner, key, sim_world))
        .unwrap_or_default();
    call.text.assign_bytes(&name);
}

// ================================================================================================
// Batch 4: sbt_hot_key_name, UIManager (um_*, ct_*), MiniMap (mm_*), UI thread (ug_*, uim_*, ui_*,
// misc window/world/rasterizer/music/intro shims)
// ================================================================================================

/// `reinterpret_cast<UIHotKey*>(hk)->GetHotKeyName(reinterpret_cast<EEUIFMGFormCall*>(rec)->mText)`.
pub(crate) fn sbt_hot_key_name(rec: &mut FormCallHead, hk: usize) {
    let name = crate::input::hotkeyobj::display_name(HotKey(hk));
    rec.text.assign_bytes(&name);
}

/// `EEUIManager::SetMusicVolume(!mMusicEnabled ? 0.0f : mMusicVolume)`.
pub(crate) fn um_music() {
    let s = r::settings_snapshot();
    crate::ui_host::scr_direct::rc_ui_music_volume(if s.mMusicEnabled { s.mMusicVolume } else { 0.0 });
}

/// Install the gameplay form before loading the hotkeys it receives.
pub(crate) fn um_load_database(manager: usize, sim_world: &mut ee_sim::World) {
    use crate::gamecpp::db_text;
    use crate::ui_runtime::ui_manager_calls::{database, EE_SCREENS_UMC_FORM_MAIN_GAME};
    database::load(
        db_text::find_in_data_path,
        |table, file, sim_world| match table {
            database::Table::Hud => match file.with(|f| database::hud_layout(f, EE_SCREENS_UMC_FORM_MAIN_GAME)) {
                Ok(Some(layout)) => {
                    let Some(owner) = crate::ui_runtime::ui_objects::manager_for(manager) else { return 0 };
                    crate::ui_runtime::ui_make::new_hud(layout, owner.owner, owner.session.clone(), sim_world);
                    0
                }
                Ok(None) => 0,
                Err(status) => status,
            },
            database::Table::Hotkeys => {
                file.with(crate::ui_runtime::game_event::shortcuts::load);
                0
            }
        },
        db_text::file_delete,
        |line, expression| ee_base::error::verify_bytes(b"User Interface.cpp", line, expression),
        sim_world,
    );
}

pub(crate) fn um_player_name(id: u32, out: EeScreensShimOut) {
    if let Some(name) = crate::hud::hud_direct::resource_string(i64::from(id)) {
        out.0.extend_from_slice(name);
    }
}

/// `gWorld.GetLobbyOptions().mPlayers[slot] = EEGameOptionsPlayer()`.
pub(crate) fn lobby_player_reset(slot: u32, sim_world: &ee_sim::World) {
    let player = crate::gamecpp::global_objects::opt_slot(r::lobby_options_ptr(&sim_world.shared), slot);
    crate::gamecpp::records::edit_options_player(player, |r| *r = crate::app::game_options::player_default());
    es_direct::lp_set_name(player, EeScreensShimText::of(&[]));
}

/// Only the HUD and editor have world records.
pub(crate) fn uh_in_game_form() -> bool {
    !crate::ui_runtime::world_stack::current_form_ptr().is_null()
}

// ---- EEUserInterface.cpp's UI thread game host (ug_*)

/// `gPathManager.Reset()`.
pub(crate) fn ug_path_reset(sim_world: &mut ee_sim::World, world_cell: &crate::sim_world::WorldCell) {
    crate::gamecpp::app_direct::path_manager_call(2, sim_world, world_cell);
}

/// `gPhysics->mThread->Post(message, NULL, NULL, true)`.
pub(crate) fn ug_physics_post(message: u64) {
    es_direct::physics_post(message as u32);
}

fn scenario_extension() -> Vec<u8> {
    let mut extension = Vec::new();
    str_direct::scenario_extension(EeScreensShimOut::of(&mut extension));
    extension
}

fn scen_default_name() -> UString {
    // Preserve the original UString's fixed-capacity append semantics.
    let mut name = UString::from_bytes(b"ScenDefault");
    name.append_bytes(&scenario_extension());
    name
}

/// `SaveGame(UString("ScenDefault") + gScenarioExtension, TMGetTime(), true, UString("data\\Scenarios\\"))`.
pub(crate) fn ug_save_scenario(sim_world: &mut ee_sim::World) -> i64 {
    let owner = crate::ui_runtime::ui_objects::ui().expect("active UI").owner;
    let name = scen_default_name();
    persist_save::ee_gamecpp_ps_save_game(
        owner,
        name.bytes(),
        ee_base::time::current_time() as u32,
        true,
        b"data\\Scenarios\\",
        sim_world,
    ) as i64
}

/// `gUIManager->DisplayMessage(gLoadSaveErrorMessage, true, NULL, NULL, true)`.
pub(crate) fn ug_save_error() {
    let message = wstr::bytes(persist_save::error_message());
    crate::gamecpp::server_direct::display_message(&message, false, true);
}

/// `reinterpret_cast<FSFile*>(file)->GetFile().GetLength()`.
pub(crate) fn ug_file_name_length(file: FileHandle) -> u64 {
    file.with(|f| f.spec().file.length() as u64)
}

/// `reinterpret_cast<FSFile*>(file)->GetFile().Find(gScenarioExtension, 0)`.
pub(crate) fn ug_file_scenario_at(file: FileHandle) -> u64 {
    let name = file.with(|f| f.spec().file.text_bytes().to_vec());
    ee_base::ustring::find(&name, &scenario_extension(), 0) as u64
}

/// `SIM_RUN`.
pub(crate) fn ug_sim_run() -> bool {
    ee_base::plat_core::sim::SIM_RUN.get() != 0
}

/// `EELoadSavedGameFile(UString("ScenDefault") + gScenarioExtension, true, true, UString("data\\Scenarios\\"), 0)`.
pub(crate) fn ug_load_scendefault(
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i64 {
    let name = scen_default_name();
    persist_save::ee_gamecpp_ps_load_from_directory(
        name.bytes(),
        true,
        true,
        b"data\\Scenarios\\",
        false,
        sim_world,
        world_cell,
    ) as i64
}

// ---- EEUserInterface.cpp's UI thread message host (uim_*)

use crate::gamecpp::render_to::ScreenCapture;

pub(crate) fn uim_capture_event(capture: usize) -> bool {
    ScreenCapture::prepare(capture)
}

pub(crate) fn uim_capture_wait(capture: usize) {
    ScreenCapture::wait(capture);
}

pub(crate) fn uim_capture_event_free(capture: usize) {
    ScreenCapture::release_event(capture);
}

pub(crate) fn uim_capture_width(capture: usize) -> i64 {
    ScreenCapture::get(capture).map_or(-1, |request| request.width as i64)
}

pub(crate) fn uim_capture_surface_release(capture: usize) {
    ScreenCapture::release_surface(capture);
}

/// `ESVerify(__FILE__, line, "TSScheduler::CreateEvent(theCapture->mCaptureComplete) == keseOK")`.
pub(crate) fn uim_verify(line: u32) {
    ee_base::error::verify(
        "C:\\EEX\\Empire Earth\\User Interface Thread\\EEUserInterface.cpp",
        line,
        "TSScheduler::CreateEvent(theCapture->mCaptureComplete) == keseOK",
    );
}

/// `((EEUIFMainGame*)main)->ShowInformation(info)`.
pub(crate) fn uim_show_information(main: usize, info: usize, sim_world: &mut ee_sim::World) {
    let Some(message) = crate::ui_runtime::ui_objects::ui().and_then(|ui| ui.dialog(info)) else { return };
    crate::iced_ui::hud_model::dialog::select(info);
    crate::ui_host::ui14a_direct::with_form_args(
        crate::sim_world::WorldScope::outputs(sim_world),
        ptr::<c_void>(main as usize),
        |fc| fc.mMessage = Some(message),
        |call| crate::hud::main_form_ffi::ee_screens_main_form_show_information(call, sim_world),
    );
}

/// `gUIManager->GetScenarioEditorForm()->SelectTab(tab, b)`.
pub(crate) fn uim_select_tab(tab: u8, page: i64, sim_world: &mut ee_sim::World) {
    if let Ok(index) = usize::try_from(page) {
        crate::editor::editor_form_ffi::select_group(tab.into(), index, sim_world);
    }
}

// ---- EEUserInterface.cpp's window events & misc shims

/// `gConductor->GetConductor().SetVolume(volume)`.
pub(crate) fn ui_set_music_volume(volume: f32) {
    crate::gamecpp::persist_save::set_volume(true, volume);
}

/// `gConductor->GetConductor().GetVolume()`.
pub(crate) fn conductor_volume() -> f32 {
    crate::gamecpp::persist_save::volume(true)
}

/// `gRasterizer->GetScreen(index)->Release(gGameWindow)`.
pub(crate) fn rasterizer_release_screen(
    owner: &crate::sim_world::WorldCell,
    index: u32,
    sim_world: &mut ee_sim::World,
) {
    crate::gamecpp::app_direct_ops::release_window_on(&owner.graphics(), index, sim_world);
}

/// `ESVERIFY_AT(result == keseOK, 252)`.
pub(crate) fn verify_rasterizer_deactivated(result: i32) {
    if result != 0 {
        ee_base::error::verify(
            "C:\\EEX\\Empire Earth\\User Interface Thread\\EEUserInterface.cpp",
            252,
            "inResult == keseOK",
        );
    }
}

/// `gRasterizer = GERasterizer::GetRasterizer(index)`.
pub(crate) fn rasterizer_select(index: i32) {
    crate::gamecpp::rast::select(ee_render::ge::rastobj::list::get(index as usize));
}

/// `gWorld.mLobbyOptions.mMapType = UWideString(reinterpret_cast<FSFile*>(file)->GetFile())`.
pub(crate) fn options_map_type_from_file(file: FileHandle, sim_world: &ee_sim::World) {
    es_direct::lobby_options_map_type_from_spec(file, sim_world);
}

/// `gMusicManager->Pause()`.
pub(crate) fn music_pause() {
    crate::gamecpp::music_io::request_pause();
}

/// `sci->mMediaStrings = gWorld.mScenarioManager->mMediaStrings` (the 7 media strings).
pub(crate) fn uh_intro_media_copy(sim_world: &ee_sim::World) {
    let Some(mid) = ee_sim::ids::ScenarioManagerId::from_raw(
        crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as usize as u64,
    ) else {
        return;
    };
    let media = {
        let world = &*sim_world;
        world.scenario().manager(mid).map(|mgr| mgr.media_strings.as_array().map(|s| s.bytes().to_vec()))
    };
    if let Some(media) = media {
        copy_intro_media(media);
    }
}

/// `new UIHotKey(group->mOwner, *key)` (Rust-allocated `UIHotKey`).
pub(crate) fn mg_hot_key_copy(group: usize, key: usize) -> usize {
    crate::ui_runtime::game_event::shortcuts::copy(mg_owner(group).expose_provenance(), HotKey(key)).0
}

// ---- UI round 20: shims moved out of EEGraphics.cpp --------------------------------------------------------

/// `EEOpenSaveGameFile(name, directory, spec)` = `gDataPath->FindFile(directory + name, spec)`: the file found.
pub(crate) fn find_save_game_file(name: &[u8], directory: &[u8]) -> ee_base::fs::Result<FileHandle> {
    fs_direct::find_data_file(&[directory, name].concat())
}

/// `EEOpenSaveGameFile(name, directory, *spec)` (`*spec` left as it was when the file is not found).
pub(crate) fn open_save_game_file(
    name: EeScreensShimText,
    directory: EeScreensShimText,
    spec: crate::ui_host::game_cpp::EeScreensShimFileOut,
) -> ee_base::fs::Result<()> {
    *spec.0 = find_save_game_file(name.bytes(), directory.bytes())?;
    Ok(())
}

// Staged names, the editor's media report and the text screen's list are distinct.
// No list lock may span file I/O or a callback to the simulation.
type NameList = std::sync::Mutex<Vec<Vec<u8>>>;
static EDITOR_SCENARIOS: NameList = NameList::new(Vec::new());
static EDITOR_LINES: NameList = NameList::new(Vec::new());
static TEXT_LIST: NameList = NameList::new(Vec::new());

pub(crate) fn cem_scenarios_clear() {
    EDITOR_SCENARIOS.lock().unwrap().clear();
}
pub(crate) fn cem_scenarios_add(text: EeScreensShimText) {
    crate::campaign::list_push(&mut EDITOR_SCENARIOS.lock().unwrap(), text.bytes());
}
pub(crate) fn cem_set_scenarios() {
    let names = EDITOR_SCENARIOS.lock().unwrap().clone();
    crate::campaign::replace_editor_scenarios(&names);
}
pub(crate) fn cem_lines_clear() {
    EDITOR_LINES.lock().unwrap().clear();
}
pub(crate) fn cem_list(sim_world: &mut ee_sim::World) -> u32 {
    let err = str_direct::scratch_handle(S::kScratchCampaignEditorKept);
    // ListScenarioFiles appends, deduplicating against previous entries even if a later file fails.
    let mut lines = std::mem::take(&mut *EDITOR_LINES.lock().unwrap());
    let result =
        crate::campaign::list_scenario_files(editor_campaign(), &mut lines, err as usize, false, false, sim_world);
    *EDITOR_LINES.lock().unwrap() = lines;
    result as u32
}
pub(crate) fn cem_scenario_count() -> u32 {
    crate::campaign::scenario_count(editor_campaign()) as u32
}
pub(crate) fn cem_scenario(index: u32, out: EeScreensShimOut) {
    out.0.extend_from_slice(&crate::campaign::scenario_at(editor_campaign(), index as usize));
}
pub(crate) fn cem_line_count() -> u32 {
    EDITOR_LINES.lock().unwrap().len() as u32
}
pub(crate) fn cem_line(index: u32, out: EeScreensShimOut) {
    out.0.extend_from_slice(&EDITOR_LINES.lock().unwrap()[index as usize]);
}

pub(crate) fn tt_spec_scan_server(spec: FileHandle) {
    let Some(fields) = spec.with(|file| {
        let stream = file.spec_mut();
        if !stream.has_stream() {
            return None;
        }
        let bytes = core::iter::from_fn(|| {
            let mut byte = [0];
            (stream.read_stream_chunk(&mut byte) == 1).then_some(byte[0])
        });
        Some(crate::ui_host::ui15a_values::server_fields(bytes))
    }) else {
        return;
    };
    *slots::SERVER.lock().unwrap() = fields;
}

pub(crate) fn tt_list_clear() {
    TEXT_LIST.lock().unwrap().clear();
}
pub(crate) fn tt_adapters_enumerate() {
    let proto = slots::ADAPTERS_PROTOCOL.get();
    let mut names = Vec::new();
    for adapter in ee_net::net::ffi_protocol::pr_enumerate_adapters(proto) {
        crate::campaign::list_push(&mut names, &adapter);
    }
    *TEXT_LIST.lock().unwrap() = names;
}
pub(crate) fn tt_list_count() -> u32 {
    TEXT_LIST.lock().unwrap().len() as u32
}
pub(crate) fn tt_list_item(index: u32, out: EeScreensShimOut) {
    out.0.extend_from_slice(&TEXT_LIST.lock().unwrap()[index as usize]);
}
pub(crate) fn tt_cs_scenarios() {
    let names = crate::campaign::scenarios(es_direct::active_campaign());
    *TEXT_LIST.lock().unwrap() = names;
}
pub(crate) fn tt_cs_progress_completed() {
    let names = {
        let slot = fs_direct::TEXT_PROGRESS.lock().unwrap();
        let progress = slot.as_ref().expect("live campaign progress");
        let mut names = Vec::with_capacity(progress.completed.len());
        for scenario in &progress.completed {
            crate::campaign::list_push(&mut names, scenario);
        }
        names
    };
    *TEXT_LIST.lock().unwrap() = names;
}

pub(crate) fn mg_research_count(unit: usize, sim_world: &ee_sim::World) -> i64 {
    r::try_with_unit_class(unit, |class| class.research_technologies().len() as i64, sim_world).unwrap_or(0)
}

pub(crate) fn mg_research_tech(unit: usize, index: i64, sim_world: &ee_sim::World) -> i64 {
    r::try_with_unit_class(unit, |class| class.research_technologies()[index as usize] as i64, sim_world)
        .expect("live research unit class")
}
