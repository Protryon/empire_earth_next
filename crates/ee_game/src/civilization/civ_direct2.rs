//! Civilization builder and database file operations.

use std::ffi::CString;
use std::sync::{Mutex, OnceLock};

use ee_base::fs::spec::FileSpec;
use ee_base::fs::{self, FileHandle};
use ee_base::ustring::startup_path;

use crate::ui_host::game_cpp::{Cpp as _, EeScreensShimFileOut, EeScreensShimOut, EeScreensShimText, Ffi};
use ee_base::fs::ResultCode as _;

// ---- the civilization manager's db file (civ_manager_obj.rs)

struct Chunk {
    bytes: [u8; 0x1000],
    byte: u8,
}

static CHUNK: Mutex<Chunk> = Mutex::new(Chunk { bytes: [0; 0x1000], byte: 0 });

fn chunk<R>(f: impl FnOnce(&mut Chunk) -> R) -> R {
    f(&mut CHUNK.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `file->Open(kFileAccessRead)`.
pub(crate) fn civm_file_open(file: FileHandle) -> fs::Result<()> {
    file.open(1)
}

/// `file->Read(chunk, 0x1000, read)` (the count is not used: the chunk's bytes are taken whole).
pub(crate) fn civm_read_chunk(file: FileHandle) -> fs::Result<()> {
    chunk(|c| file.with(|f| f.as_file_mut().read(&mut c.bytes)).map(drop))
}

/// The chunk's 0x1000 bytes.
pub(crate) fn civm_chunk_bytes(o: EeScreensShimOut) {
    chunk(|c| shim_out(o, &c.bytes))
}

/// `file->Read(byte)`.
pub(crate) fn civm_read_byte(file: FileHandle) -> fs::Result<()> {
    let byte = ee_base::fs::FsFile::read_u8(&mut { file })?;
    chunk(|c| c.byte = byte);
    Ok(())
}

/// The byte `civm_read_byte` read.
pub(crate) fn civm_byte() -> u8 {
    chunk(|c| c.byte)
}

/// `file->Close()`.
pub(crate) fn civm_file_close(file: FileHandle) {
    let _ = file.close();
}

// The civilization save/load spec lives for the process. Keep the mutable
// borrow of its disk record scoped to a single operation.
fn with_global_spec<R>(f: impl FnOnce(&mut FileSpec) -> R) -> R {
    static SPEC: OnceLock<FileHandle> = OnceLock::new();
    SPEC.get_or_init(|| Ffi.spec_new()).with(|file| f(file.spec_mut()))
}

/// A shim's text as a C string, stopping at the first NUL.
fn c_text(t: EeScreensShimText) -> CString {
    CString::from_vec_with_nul(crate::ui_host::str_direct::shim_c_text(t)).expect("single trailing NUL")
}

fn shim_out(o: EeScreensShimOut, bytes: &[u8]) {
    o.0.extend_from_slice(bytes);
}

pub(crate) fn cbh_f_volume() {
    with_global_spec(|spec| spec.volume.assign(&startup_path(false)));
}

pub(crate) fn cbh_f_directory(t: EeScreensShimText) {
    with_global_spec(|spec| spec.directory.assign_bytes(raw_bytes(&t)));
}

pub(crate) fn cbh_f_name(t: EeScreensShimText) {
    with_global_spec(|spec| spec.file.assign_bytes(raw_bytes(&t)));
}

pub(crate) fn cbh_f_open_read() -> i32 {
    with_global_spec(|spec| spec.open(1)).code()
}

pub(crate) fn cbh_f_open_write() -> i32 {
    with_global_spec(|spec| spec.open(2)).code()
}

pub(crate) fn cbh_f_close() -> i32 {
    with_global_spec(FileSpec::close).code()
}

pub(crate) fn cbh_f_delete() -> i32 {
    with_global_spec(|spec| spec.basic_delete()).code()
}

pub(crate) fn cbh_f_create() -> i32 {
    with_global_spec(FileSpec::create).code()
}

pub(crate) fn cbh_f_write(t: EeScreensShimText) -> i32 {
    with_global_spec(|spec| spec.write_bytes(raw_bytes(&t)).code())
}

pub(crate) fn cbh_f_file(o: EeScreensShimOut) {
    with_global_spec(|spec| shim_out(o, spec.file_name_bytes()));
}

pub(crate) fn cbh_startup_directory(o: EeScreensShimOut) {
    shim_out(o, startup_path(true).bytes());
}

pub(crate) fn civl_global_close() {
    cbh_f_close();
}

pub(crate) fn civl_global_volume() {
    cbh_f_volume();
}

pub(crate) fn civl_global_directory(t: EeScreensShimText) {
    cbh_f_directory(t);
}

pub(crate) fn civl_global_file(t: EeScreensShimText) {
    cbh_f_name(t);
}

/// `*spec = gU565518`.
pub(crate) fn civl_spec_assign_global(s: FileHandle) {
    with_global_spec(|spec| s.with(|f| f.as_file_mut().as_spec_mut().assign(spec)));
}

// ---- EELoadCivilization's file (civ_load.rs): a C++ spec of the data path's or the global's copy

static BYTES: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `gDataPath->FindFile(path, *out)` (EEScreens.cpp's data_find_file).
pub(crate) fn civl_find(t: EeScreensShimText, out: EeScreensShimFileOut) -> fs::Result<()> {
    Ffi.data_find_file(t, out)
}

/// `new FSFileSpec` (EEScreens.cpp's spec_new).
pub(crate) fn civl_spec_new() -> FileHandle {
    Ffi.spec_new()
}

pub(crate) fn civl_open(s: FileHandle) -> i32 {
    s.open(1).code()
}

/// `spec->GetLength(*out)`.
pub(crate) fn civl_length(s: FileHandle) -> fs::Result<u32> {
    s.length()
}

pub(crate) fn civl_buffer_resize(size: u64) {
    BYTES.lock().unwrap_or_else(|e| e.into_inner()).resize(size as usize, 0);
}

/// `spec->Read(buffer, size, read)`.
pub(crate) fn civl_read(s: FileHandle, size: u64) -> fs::Result<()> {
    let mut b = BYTES.lock().unwrap_or_else(|e| e.into_inner());
    let length = size as u32 as usize;
    s.with(|f| f.as_file_mut().read(&mut b[..length])).map(drop)
}

pub(crate) fn civl_buffer(o: EeScreensShimOut) {
    let b = BYTES.lock().unwrap_or_else(|e| e.into_inner());
    shim_out(o, &b);
}

/// `PlatMessageShow("Empire Earth: civilization", text, PLAT_MESSAGE_ERROR)`.
pub(crate) fn civl_message(t: EeScreensShimText) {
    let s = c_text(t);
    ee_base::plat_core::message::show_message(c"Empire Earth: civilization", &s, 0x10);
}

pub(crate) fn civl_close(s: FileHandle) {
    let _ = s.close();
}

/// `delete spec` (EEScreens.cpp's spec_delete).
pub(crate) fn civl_delete(s: FileHandle) {
    Ffi.spec_delete(s);
}

// ---- the builder's file list's search path (civ_host.rs): a C++ path and spec of the builder's

// ---- the builder's calls other hosts already make (EEScreens.cpp's shims)

pub(crate) fn cbh_send_server(message: usize) {
    Ffi.send_to_server(message);
}

pub(crate) fn cbh_message_release(message: usize) {
    Ffi.message_dereference(message);
}

/// `gUIManager->DisplayMessage(text, 1, NULL, NULL, true)`.
pub(crate) fn cbh_message(t: EeScreensShimText) {
    Ffi.display_message(t, true);
}

pub(crate) fn cbh_post_action(action: usize, sim_world: &mut ee_sim::World) {
    Ffi.post_action(action, sim_world);
}

pub(crate) fn cbh_action_release(action: usize, sim_world: &mut ee_sim::World) {
    Ffi.action_dereference(action, sim_world);
}

pub(crate) fn civf_release(message: usize) {
    Ffi.message_dereference(message);
}

// ---- the civilizations' and the players' names (their Rust records)

/// A shim's text up to a NUL (as `strcmp` reads it).
fn text_bytes(t: EeScreensShimText) -> Vec<u8> {
    c_text(t).into_bytes()
}

/// The civilization record's name (`EECivilization::mName`, a UWideString handle).
fn civ_name(civ: usize, sim_world: &ee_sim::World) -> Vec<u8> {
    crate::civilization::civ_direct::civ(civ, |c| c.mName.bytes_vec(), sim_world)
}

/// `EEShimOut(out, civ->mName)`.
pub(crate) fn cbh_civ_name(civ: usize, o: EeScreensShimOut, sim_world: &ee_sim::World) {
    shim_out(o, &civ_name(civ, sim_world));
}

/// `gWorld.mPlayers[player]->mCivilizationFile + ".civ" == file`.
pub(crate) fn cbh_player_civ_file_is(player: u32, file: EeScreensShimText, sim_world: &ee_sim::World) -> bool {
    let published = crate::gamecpp::records::PublishedWorld::from_world(sim_world);
    let handle = published.at(player as i64) as u64;
    let Some(mut name) =
        ee_sim::units::player::with_player_in(sim_world, handle, |p| p.names.mCivilizationFile.bytes_vec())
    else {
        return false;
    };
    name.extend_from_slice(b".civ");
    name == text_bytes(file)
}

// ---- the civilization files' loads and the upgrade lists (player/tech round 13: the lists were
// `std::vector<EECivUpgrade>` scratch slots and a C++ context's member behind EECivilizationBuilder.cpp's and
// EEScreens.cpp's shims; they are Rust lists, the messages made from them Rust's)

use crate::civilization::civ_load::{load_civilization, upgrades_of};

/// `EEGetCivilizationDirectory(user)`: the user's full path (`gStartupDirectory + "Users\\default\\Civilizations\\"`)
/// or the relative one (`"Civilizations\\"`).
pub(crate) fn civl_directory(user: bool, o: EeScreensShimOut) {
    if user {
        o.0.extend_from_slice(startup_path(true).bytes());
        o.0.extend_from_slice(b"Users\\default\\");
    }
    o.0.extend_from_slice(b"Civilizations\\");
}

/// CVLD (TEST ONLY: the capture's record of one load; `out_name` the `UWideString*` as a C string).
pub(crate) fn civl_capture(
    name: EeScreensShimText,
    user: bool,
    result: i32,
    out_name: usize,
    upgrades: &[u32],
    owner: &ee_sim::app::capture::Recording,
) {
    if !owner.active() {
        return;
    }
    let civ_name = if out_name == 0 { Vec::new() } else { crate::gamecpp::wstr::bytes(out_name) };
    let payload = crate::civilization::civ_capture::load(&mut Ffi, raw_bytes(&name), user, result, &civ_name, upgrades);
    owner.commit(u32::from_le_bytes(*b"CVLD"), &payload);
}

/// A shim text's bytes.
fn raw_bytes<'a>(t: &EeScreensShimText<'a>) -> &'a [u8] {
    t.bytes()
}

/// `new EEMRecord(kind, {player, points, upgrades, name})`: a civilization's upgrades
/// requested or purchased.
pub(crate) fn civ_upgrades_message(kind: u8, player: u8, points: i32, upgrades: &[u32], name: &[u8]) -> usize {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    let list = V::ids(crate::gamecpp::mrecord::Ids::Upgrades(upgrades));
    new_record(kind, &[V::integer(i64::from(player)), V::integer(points as i64), list, V::string(name)])
}

/// `new EEMRecord(kMessageCivUpgradesRequested, {player, 0, the upgrades, UWideString(name)})`.
pub(crate) fn cbh_request_new(player: u8, name: EeScreensShimText, upgrades: EeScreensShimText) -> usize {
    let kind = ee_sim::message_ids::EEMessageID::kMessageCivUpgradesRequested as u8;
    let list = upgrades_of(raw_bytes(&upgrades));
    civ_upgrades_message(kind, player, 0, &list, name.bytes())
}

/// The predefined civilizations' form's loaded upgrades (was EEScreens.cpp's sPdcsUpgrades).
static PDCS_UPGRADES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn pdcs_upgrades() -> std::sync::MutexGuard<'static, Vec<u32>> {
    PDCS_UPGRADES.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn pdcs_upgrades_clear() {
    pdcs_upgrades().clear();
}

/// `EELoadCivilization(file, EEGetCivilizationDirectory(false), the form's name, the form's upgrades)`.
pub(crate) fn pdcs_load(file: EeScreensShimText, sim_world: &ee_sim::World) -> u32 {
    let mut list = std::mem::take(&mut *pdcs_upgrades());
    let name = crate::ui_host::str_direct::pdcs_name_at();
    let result = load_civilization(
        &mut Ffi,
        crate::civilization::civ_host::Host::default().files(sim_world),
        raw_bytes(&file),
        false,
        name,
        &mut list,
    );
    *pdcs_upgrades() = list;
    result as u32
}

/// `new EEMRecord(kMessageCivUpgradesRequested, {gWorld.mCurrentPlayer, 0, the form's upgrades, the form's name})`.
pub(crate) fn civ_request_new(sim_world: &ee_sim::World) -> usize {
    let list = pdcs_upgrades().clone();
    let kind = ee_sim::message_ids::EEMessageID::kMessageCivUpgradesRequested as u8;
    let player = crate::civilization::civ_direct::cbh_player_id(sim_world);
    let name = crate::gamecpp::wstr::bytes(crate::ui_host::str_direct::pdcs_name_at());
    civ_upgrades_message(kind, player, 0, &list, &name)
}

/// The upgrades of the civilization last loaded for the choice form (its statistics list shows them).
pub(crate) fn pdcs_loaded_upgrades() -> Vec<u32> {
    pdcs_upgrades().clone()
}

// ---- the list's line rectangle (`EEScratch<GERectangle>(kScratchCBRect)`: the record is Rust's) and the campaign's
// map name (player/tech round 13: were EECivilizationBuilder.cpp's one-statement shims)

/// `campaign_map_name(&gWorld.mGameOptions, &EEScratch<UWideString>(kScratchCBString))`.
pub(crate) fn cbh_campaign_name(sim_world: &ee_sim::World) -> bool {
    let name = crate::ui_host::str_direct::cbh_string_at();
    crate::gamecpp::options::campaign_map_name(crate::civilization::civ_direct::game_options(sim_world), name)
}

// ---- the remaining shims of EECivilizationBuilder.cpp (deleted in sim round 2)

static CB_PLAYERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub(crate) fn cbh_close_form() -> i32 {
    crate::gamecpp::msg_direct::ui_close_form();
    0
}

fn print_builder_label(value: crate::civilization::civ_whole::LabelValue<'_>) {
    use crate::gamecpp::records::{ref_mut, ref_of};
    use crate::ui_host::scratch::WideSlot as S;
    let format = ref_of(crate::ui_host::str_direct::scratch(S::kScratchCBFormat));
    let bytes = crate::civilization::civ_whole::format_label(format.bytes(), value);
    ref_mut(crate::ui_host::str_direct::scratch(S::kScratchCBString)).assign_bytes(&bytes);
}

pub(crate) fn cbh_print_float(value: f32) {
    print_builder_label(crate::civilization::civ_whole::LabelValue::Percent(value));
}

pub(crate) fn cbh_print_text(text: EeScreensShimText) {
    print_builder_label(crate::civilization::civ_whole::LabelValue::FileName(text.bytes()));
}

pub(crate) fn cbh_quote(text: EeScreensShimText, out: EeScreensShimOut) {
    shim_out(out, &ee_data::text::quote_text(raw_bytes(&text)));
}

pub(crate) fn cbh_question(text: EeScreensShimText, form: usize, answer: u32) {
    use crate::menu::dialog::request::{Answer, Question, Request};
    if answer > 2 {
        return;
    }
    let b = raw_bytes(&text);
    let line = b.split(|&v| v == 0).next().unwrap_or_default();
    let yes = Question::Civilization { which: i64::from(answer), form };
    crate::menu::dialog_inputs_ffi::show(
        crate::menu::dialog::EE_SCREENS_DIALOG_QUESTION,
        Request::new(line.to_vec(), [Some(Answer::Question(yes)), None]),
        false,
    );
}

pub(crate) fn cbh_set_blink_flag(value: bool) {
    crate::gamecpp::records::with_main_form(|f| {
        f.mIsButtonBlinking = value;
    });
}

pub(crate) fn cbh_players_clear() {
    CB_PLAYERS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub(crate) fn cbh_players_push(player: u32) {
    CB_PLAYERS.lock().unwrap_or_else(|e| e.into_inner()).push(player);
}

pub(crate) fn cbh_reset_players_new() -> usize {
    let players = CB_PLAYERS.lock().unwrap_or_else(|e| e.into_inner());
    crate::gamecpp::game_actions_cpp_host::reset_players_new(&players)
}

pub(crate) fn civf_send(message: usize) {
    crate::editor::es_direct::send_local(message);
}

pub(crate) fn civf_chat_type() {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    use ee_sim::message_ids::EEMessageID as M;
    let m = new_record(M::kMessageSelectPlayerChatType as u8, &[V::integer(0)]);
    crate::editor::es_direct::send_local(m);
}

pub(crate) fn civf_chat() {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    use crate::ui_host::scratch::WideSlot as S;
    use ee_sim::message_ids::EEMessageID as M;
    let text = crate::ui_host::str_direct::scratch_handle(S::kScratchCFText);
    let m = new_record(M::kMessageInGameChat as u8, &[V::string(&crate::gamecpp::wstr::bytes(text as usize))]);
    crate::editor::es_direct::send_local(m);
}

pub(crate) fn civm_powers_cost() -> i64 {
    crate::gamecpp::options::rule_long(&ee_data::ffi::game_rules().civ_builder.powers_cost) as i32 as i64
}
