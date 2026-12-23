//! Civilization builder and database file operations.

use std::ffi::CString;

use ee_base::fs;
use ee_base::fs::spec::TempSpec;
use ee_base::ustring::startup_path;

use crate::civilization::civ_whole::{CivQuestion, SaveError};
use crate::civilization::CivSource;
use crate::ui_host::game_cpp::{Cpp as _, EeScreensShimOut, EeScreensShimText, Ffi};
use ee_sim::ids::PlayerId;

/// A shim's text as a C string, stopping at the first NUL.
fn c_text(t: EeScreensShimText) -> CString {
    CString::from_vec_with_nul(crate::ui_host::str_direct::shim_c_text(t)).expect("single trailing NUL")
}

fn shim_out(o: EeScreensShimOut, bytes: &[u8]) {
    o.0.extend_from_slice(bytes);
}

/// The file `name` of the player's own civilizations.
fn user_file(name: &EeScreensShimText) -> TempSpec {
    TempSpec::startup_file(b"Users\\default\\Civilizations\\", name.bytes())
}

pub(crate) fn cbh_has_file(name: EeScreensShimText) -> bool {
    user_file(&name).0.open(1).is_ok()
}

/// `bytes` written to the player's own file `name`, over the one that is there. No file is left after an error.
pub(crate) fn cbh_save_file(name: EeScreensShimText, bytes: &[u8]) -> Result<(), SaveError> {
    let mut file = user_file(&name);
    let _ = file.0.basic_delete();
    let saved = match file.0.create() {
        Ok(()) => file.0.open(2).and_then(|()| file.0.write_bytes(bytes)).map(|_| ()).map_err(|_| SaveError::Write),
        Err(fs::Error::Failed) => Err(SaveError::Name),
        Err(_) => Err(SaveError::Create),
    };
    let _ = file.0.close();
    if saved.is_err() {
        let _ = file.0.basic_delete();
    }
    saved
}

// ---- EELoadCivilization's file (civ_load.rs)

/// The civilization file `name` of `directory`, found on the data path, else on the startup volume. An error is the
/// open's; what cannot be read then adds nothing to `out`.
pub(crate) fn civl_file(
    directory: EeScreensShimText,
    name: EeScreensShimText,
    out: EeScreensShimOut,
) -> fs::Result<()> {
    let path = [directory.bytes(), name.bytes()].concat();
    let found = crate::gamecpp::startup::with_data_path(|data| data.find_owned(&path));
    let mut file = found.and_then(Result::ok).map(|found| found.into_spec()).unwrap_or_else(|| {
        let mut file = TempSpec::startup();
        file.0.directory.assign_bytes(directory.bytes());
        file.0.file.assign_bytes(name.bytes());
        file
    });
    file.0.as_file_mut().open(1)?;
    let mut bytes = vec![0; file.0.as_file().length().unwrap_or(0) as usize];
    if !bytes.is_empty() && file.0.as_file_mut().read(&mut bytes).is_ok() {
        shim_out(out, &bytes);
    }
    Ok(())
}

/// `PlatMessageShow("Empire Earth: civilization", text, PLAT_MESSAGE_ERROR)`.
pub(crate) fn civl_message(t: EeScreensShimText) {
    let s = c_text(t);
    ee_base::plat_core::message::show_message(c"Empire Earth: civilization", &s, 0x10);
}

// ---- the builder's file list's search path (civ_host.rs): a C++ path and spec of the builder's

// ---- the builder's calls other hosts already make (EEScreens.cpp's shims)

/// `gUIManager->DisplayMessage(text, 1, NULL, NULL, true)`.
pub(crate) fn cbh_message(t: EeScreensShimText) {
    Ffi.display_message(t, true);
}

// ---- the civilizations' and the players' names (their Rust records)

/// A shim's text up to a NUL (as `strcmp` reads it).
fn text_bytes(t: EeScreensShimText) -> Vec<u8> {
    c_text(t).into_bytes()
}

/// The civilization record's name (`EECivilization::mName`, a UWideString handle).
fn civ_name(civ: CivSource, sim_world: &ee_sim::World) -> Vec<u8> {
    crate::civilization::civ_direct::civ(civ, |c| c.mName.bytes_vec(), sim_world)
}

/// `EEShimOut(out, civ->mName)`.
pub(crate) fn cbh_civ_name(civ: CivSource, o: EeScreensShimOut, sim_world: &ee_sim::World) {
    shim_out(o, &civ_name(civ, sim_world));
}

/// `gWorld.mPlayers[player]->mCivilizationFile + ".civ" == file`.
pub(crate) fn cbh_player_civ_file_is(player: u32, file: EeScreensShimText, sim_world: &ee_sim::World) -> bool {
    let published = crate::gamecpp::records::PublishedWorld::from_world(sim_world);
    let handle = published.at(player as i64);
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

fn civ_request(player: u8, name: EeScreensShimText, upgrades: &[u32]) -> usize {
    let kind = ee_sim::message_ids::EEMessageID::kMessageCivUpgradesRequested as u8;
    civ_upgrades_message(kind, player, 0, upgrades, name.bytes())
}

/// Asks the server for a civilization's upgrades for `player`.
pub(crate) fn civ_request_send(player: u8, name: EeScreensShimText, upgrades: &[u32]) {
    crate::editor::es_direct::send_to_server(civ_request(player, name, upgrades));
}

/// Without a server the request is answered here.
pub(crate) fn civ_request_run(
    player: u8,
    name: EeScreensShimText,
    upgrades: &[u32],
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    let request = civ_request(player, name, upgrades);
    crate::gamecpp::message::civ_upgrades_requested(owner, request, sim_world);
    crate::lle::nemsg::release(request);
}

// ---- the list's line rectangle (`EEScratch<GERectangle>(kScratchCBRect)`: the record is Rust's) and the campaign's
// map name (player/tech round 13: were EECivilizationBuilder.cpp's one-statement shims)

/// `campaign_map_name(&gWorld.mGameOptions, &EEScratch<UWideString>(kScratchCBString))`.
pub(crate) fn cbh_campaign_name(sim_world: &ee_sim::World) -> bool {
    let name = crate::ui_host::str_direct::cbh_string_at();
    crate::gamecpp::options::campaign_map_name(crate::civilization::civ_direct::game_options(sim_world), name)
}

// ---- the remaining shims of EECivilizationBuilder.cpp (deleted in sim round 2)

pub(crate) fn cbh_close_form() -> i32 {
    crate::gamecpp::msg_direct::ui_close_form();
    0
}

fn print_builder_label(value: crate::civilization::civ_whole::LabelValue<'_>) {
    use crate::gamecpp::wstr;
    use crate::ui_host::scratch::WideSlot as S;
    let format = wstr::bytes(crate::ui_host::str_direct::scratch(S::kScratchCBFormat));
    let bytes = crate::civilization::civ_whole::format_label(&format, value);
    wstr::assign(crate::ui_host::str_direct::scratch(S::kScratchCBString), &bytes);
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

pub(crate) fn cbh_question(text: EeScreensShimText, form: i64, question: CivQuestion) {
    use crate::menu::dialog::request::{Answer, Question, Request};
    let b = raw_bytes(&text);
    let line = ee_base::ustring::until_nul(b);
    let yes = Question::Civilization { question, form };
    crate::menu::dialog_inputs_ffi::show(
        crate::menu::dialog::Display::Question,
        Request::new(line.to_vec(), [Some(Answer::Question(yes)), None]),
    );
}

pub(crate) fn cbh_set_blink_flag(value: bool) {
    crate::gamecpp::records::with_main_form(|f| {
        f.mIsButtonBlinking = value;
    });
}

/// These players' civilization is read again from its file.
pub(crate) fn cbh_reset_players(players: &[PlayerId]) {
    use crate::gamecpp::game_actions_cpp_host::GameAction;
    let kind = crate::commands::game_actions::ActionKind::ResetPlayers;
    crate::commands::runtime::post_owned(GameAction::new_with(kind, |action| {
        action.data.players.extend_from_slice(players);
    }));
}

pub(crate) fn civm_powers_cost() -> i64 {
    crate::gamecpp::options::rule_long(&crate::gamecpp::database::data().rules.civ_builder.powers_cost) as i32 as i64
}
