//! The game messages' own bodies that called the game's C++ (was EEMessage.cpp: the record types' Execute bodies
//! the C++ kept, the world's, the units' and the players' actions and the fast selection of the messages' host,
//! the group command's markers, the saved game's request). Most of their C++ calls are Rust since game core round 24
//! (msg_direct.rs, wstr.rs); the rest are cases of Empire Earth.cpp's `EEGameStateOp` ([`super::EeGameCpp`]). The
//! decisions of the other types are ee_sim netmsg's (bodies.rs), which asks the C++ host for these.
//!
//! Single-player games execute these too (the local server hands the records straight to the physics); the network
//! halves (the lobby's, the loading's, the migration's) only a LAN game runs.

#![allow(non_snake_case)]
// the C++'s own casts, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::bool_comparison,
    clippy::nonminimal_bool,
    clippy::collapsible_else_if,
    clippy::collapsible_match,
    clippy::manual_is_multiple_of
)]

use std::ffi::c_void;

use super::msg_direct as md;
use super::session_objs::{with_client_tail, with_server_tail};
use super::wstr::{self, WStr};
use super::{ptr, P};
use ee_base::math::types::Ge3DPoint;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::ffi_server::EeNetSvSet;
use ee_sim::netmsg::bodies::*;

use ee_sim::units::group_obj::EeUnitsGroup;
use ee_sim::units::{group_host as gh, group_obj, selection};

// ---- the constants the bodies pass (EEMessage.cpp static_asserts them)
/// `kGraphicEffectCommandConfirmationMove`, `...Attack`, `...GatherOther`.
const EFFECT_MOVE: i64 = 0xb8;
const EFFECT_ATTACK: i64 = 0xb9;
const EFFECT_TARGET: i64 = 0xba;
/// `kSoundButton2`, `kSoundIncomingChatMessage`, `kSoundClockTick`, `kSoundCashRegister`.
const SOUND_BUTTON2: i64 = 0x208;
const SOUND_INCOMING_CHAT: i64 = 0x3ae;
fn message_sound_id(sound: MessageSound) -> i64 {
    match sound {
        MessageSound::ClockTick => 0x3a8,
        MessageSound::CashRegister => 0xe,
    }
}
/// `kSlotNone`, `kSlotServer`.
const MSG_SLOT_NONE: u8 = 0xff;
const MSG_SLOT_SERVER: u8 = 0xfe;
/// `kEECPChoiceClassic`.
const ENGINE_CLASSIC: u32 = 0;
/// the resource strings (ee/EEStringIDs.h; EEMessage.cpp static_asserts them)
const IDS_LOADING: i64 = 30663;
const IDS_SAVING_GAME_AS: i64 = 30661;
const IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME: i64 = 30612;
const IDS_NEW_HOST_ESTABLISHED: i64 = 30634;
const IDS_HOSTILE: i64 = 29514;
const IDS_FRIENDLY: i64 = 29513;
const IDS_CHANGES_DIPLOMATIC_STANCE_TO: i64 = 31601;
const IDS_YOU_TRIBUTE: i64 = 31602;
const IDS_TRIBUTES_YOU: i64 = 31600;
const IDS_CARBON: i64 = 30121;
const IDS_PLAYER_HAS_RESIGNED_FROM_GAME: i64 = 31808;
const IDS_MSG_GAME: i64 = 31813;
/// port: "%s (computer): difficulty changed to %s" (%s the computer's civilization)
const IDS_COMPUTER_DIFFICULTY: i64 = 33177;
/// port: "%s (computer): AI changed to %s (%s)"
const IDS_COMPUTER_AI: i64 = 33178;
/// "Computer": the classic's name in the computer menu (the lobby's)
const IDS_COMPUTER: i64 = 30241;
/// `kNames`: the tribute's resource names (food, wood, stone, gold, iron by resource 2..6)
const RESOURCE_NAMES: [i64; 7] = [0, 0, 30116, 30117, 30118, 30119, 30120];

// ---- the unit groups: Rust objects (ee_sim units group_host.rs), called by path as EEGroup's inline members call
// them (ee/EEPlayer.h; `g` an EEGroup*, EESelectedGroup* or EEActiveGroup*, all at the record's address)

pub(crate) fn group(g: P) -> *mut EeUnitsGroup {
    g as *mut EeUnitsGroup
}

/// Use a single borrow for the player, the selection handle and its members.
pub(crate) fn with_selected_members<R>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    pl: P,
    read: impl FnOnce(&[u64]) -> R,
) -> R {
    owner.inspect(|world| {
        let selected = ee_sim::units::player::with_player_in(world, pl as u64, |p| p.objects.mSelectedGroup.raw() as P)
            .unwrap_or(0);
        read(group_obj::members(world, group(selected)))
    })
}

fn with_members<R>(owner: &dyn ee_sim::world::game_hooks::GameWorld, g: P, read: impl FnOnce(&[u64]) -> R) -> R {
    owner.inspect(|world| read(group_obj::members(world, group(g))))
}

pub(crate) fn group_len(owner: &dyn ee_sim::world::game_hooks::GameWorld, g: P) -> u32 {
    with_members(owner, g, |members| members.len() as u32)
}

/// Check the bound and read the handle in the same generation, including null members.
fn group_member(owner: &dyn ee_sim::world::game_hooks::GameWorld, g: P, i: usize) -> Option<P> {
    with_members(owner, g, |members| members.get(i).map(|&unit| unit as P))
}

pub(crate) fn group_unit(owner: &dyn ee_sim::world::game_hooks::GameWorld, g: P, i: i32) -> P {
    group_member(owner, g, i as usize).unwrap_or(0)
}

// ---- the records

fn get_i32(m: P, index: u32) -> i32 {
    i32::from_le_bytes(super::mrecord::field(m, index))
}
fn get_byte(m: P, index: u32) -> u8 {
    super::mrecord::field::<1>(m, index)[0]
}
fn get_bool(m: P, index: u32) -> bool {
    get_byte(m, index) != 0
}

pub(super) fn world() -> P {
    crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize
}

fn current() -> P {
    crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize
}

fn world_player(i: i64) -> P {
    crate::gamecpp::records::g_player(i as usize)
}

fn sender(m: P) -> P {
    player_by_slot(i64::from(crate::lle::nemsg::originating_slot(m)))
}

/// `gWorld.GetPlayerBySlot(slot)` (gamecpp world.rs, which the inline member calls).
pub(super) fn player_by_slot(slot: i64) -> P {
    super::world::ee_gamecpp_world_player_by_slot(world() as *mut c_void, slot as u8) as P
}

pub(super) fn num_players() -> u32 {
    // SAFETY: the world's member
    crate::gamecpp::records::world_rts().mNumPlayers
}

fn new_str() -> WStr {
    WStr::new()
}

fn res(s: &WStr, id: i64) -> i64 {
    wstr::resource(s.0, id)
}

/// `gUserInterface->AddChatLogEntry(text, kind)` (the kind unused: ee/EEUserInterface.h).
fn chat(text: P, _kind: i64) {
    wstr::add_chat(text);
}

/// `sprintf(out, format, args...)` over `%s` texts.
fn format_into(out: P, format: &[u8], args: &[&[u8]]) {
    use crate::screens::editor_selt::{c_format, EeScreensSeltArg};
    let args: Vec<EeScreensSeltArg> = args.iter().map(|a| EeScreensSeltArg::Text(a)).collect();
    wstr::assign(out, &c_format(format, &args));
}

/// `sprintf(out, format, (const char*)arg)` (three live strings).
fn format_s(out: P, format: P, arg: &[u8]) {
    format_into(out, &wstr::bytes(format), &[arg]);
}

/// Localized string IDs from EEStringIDs.h.
fn chat_text_id(text: ChatText) -> i64 {
    match text {
        ChatText::RunningOut => 31811,
        ChatText::SelectionExpired => 31812,
        ChatText::MayNotUnpack => 10067,
        ChatText::SetupAll => 7174,
        ChatText::SetupAllies => 7171,
        ChatText::SetupEnemies => 7172,
        ChatText::SetupCustom => 7173,
        ChatText::Observers => 7202,
    }
}

/// A game line in white (`AddChatLogEntry(GEColor(1, 1, 1), "Game", text, the display time * 2, 0)`).
fn chat_game_line(text: P) {
    let name = new_str();
    res(&name, IDS_MSG_GAME);
    wstr::add_chat_game_line(text, name.0);
}

// ---- the Execute bodies the C++ kept (kNetMsgBodies' order; ee_sim netmsg's GameMessage)

/// Decode the approved choice and resolve its localized name. The simulation
/// owns the purchase, including duplicate handling and remote player locks.
fn civ_upgrades_purchased(owner: &dyn ee_sim::world::game_hooks::GameWorld, m: P) {
    use ee_sim::ids::PlayerId;
    use ee_sim::tech::{civ_file::Civilization, civ_session::GrantRules};
    let Some(slot) = PlayerId::new(get_byte(m, 1)) else { return };
    let rules = GrantRules {
        can_buy: md::can_buy_civilization(),
        allow_custom: crate::civilization::allow_custom(),
        local: PlayerId::from_index(super::records::world_fields().mCurrentPlayer as usize),
    };
    let name = new_str();
    wstr::assign(name.0, &super::mrecord::string(m));
    let resource = get_i32(m, 2);
    if resource != 0 {
        res(&name, i64::from(resource));
    }
    let choice = Civilization { name: wstr::bytes(name.0), upgrades: civ_upgrades(m) };
    let Some(application) = choice.accept(owner, slot, rules) else { return };
    #[cfg(not(test))]
    if let Some(files) = application.capture() {
        crate::screens::civ_capture::manager(&mut Ffi, files);
    }
    application.finish();
}

/// A message's list as civilization upgrades (`GetList<EECivUpgrade>()`).
fn civ_upgrades(m: P) -> Vec<u32> {
    super::mrecord::with_list(m, |bytes| bytes.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes).collect())
}

#[cfg(test)]
fn civ_upgrades_requested(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    _m: P,
    _random: &ee_base::random::RandomStream,
) {
    unreachable!("live civilization request in a message replay")
}

#[cfg(not(test))]
use crate::screens::game_cpp::{Cpp, Ffi};

#[cfg(not(test))]
pub(crate) fn execute_local_civ_request(m: P) {
    let owner = crate::sim_world::cell();
    civ_upgrades_requested(owner, m, &owner.shared().random);
}

/// Validate the same immutable message snapshot used for grant or refusal.
#[cfg(not(test))]
pub(crate) fn civ_upgrades_requested(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: P,
    random: &ee_base::random::RandomStream,
) {
    use ee_sim::tech::civ_file::{RequestRules, UpgradeRequest};
    let index = get_byte(m, 1);
    let requester = world_player(i64::from(index)) as u64;
    let local = current() as u64;
    let name = super::mrecord::string(m);
    let upgrades = civ_upgrades(m);
    let request = UpgradeRequest { name: &name, upgrades: &upgrades };
    let rules = RequestRules {
        game: crate::screens::civ_direct::request_options(),
        editor: Ffi.civf_in_scenario_editor(),
        lobby_custom: crate::civilization::allow_custom(),
    };
    match owner.inspect(|world| {
        debug_assert!(std::ptr::eq(random, world.shared.random.as_ref()));
        request.validate(world, requester, local, rules)
    }) {
        Ok(name_id) => {
            use super::mrecord::{new_record, EeGamecppMrValue as V};
            let list = V::ids(crate::gamecpp::mrecord::Ids::Upgrades(&upgrades));
            let message = new_record(
                ee_sim::message_ids::EEMessageID::kMessageCivUpgradesPurchased as u8,
                &[V::integer(i64::from(index)), V::integer(i64::from(name_id)), list, V::string(&name)],
            );
            if Ffi.civf_multiplayer() {
                Ffi.civf_send(message);
            } else {
                civ_upgrades_purchased(owner, message);
                Ffi.civf_release(message);
            }
        }
        Err(refusal) => {
            use crate::screens::scratch::WideSlot as S;
            use crate::screens::str_direct::scratch;
            Ffi.civf_strings_clear();
            Ffi.civf_text_clear();
            Ffi.civf_refuse_format();
            let format = super::records::ref_of(scratch(S::kScratchCFFormat)).bytes().to_vec();
            let names = [refusal.requester.as_slice(), name.as_ref(), refusal.local.as_slice()];
            use crate::screens::editor_selt::{c_format, EeScreensSeltArg};
            let args: Vec<EeScreensSeltArg> = names.into_iter().map(EeScreensSeltArg::Text).collect();
            let text = c_format(&format, &args);
            super::records::ref_mut(scratch(S::kScratchCFText)).assign_bytes(&text);
            Ffi.civf_chat_type();
            Ffi.civf_chat();
            refusal.finish(random);
        }
    }
}

/// With the flag set, the graphics thread restarted and waited for; otherwise paused, the game (or scenario editor)
/// screen shown and the server answered with a load-main-screen response.
fn load_main_screen(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: P,
    session: &ee_sim::world::game_hooks::SharedWorld,
) {
    if get_byte(m, 1) != 0 {
        super::globals::graphics_post_resume();
        loop {
            if !crate::rts::graphics::is_paused() {
                break;
            }
            ee_base::plat_core::time::sleep(1);
        }
    } else {
        super::globals::graphics_post_pause();
        let mut started = crate::rts::graphics::is_paused();
        while !started {
            ee_base::plat_core::time::sleep(1);
            started = crate::rts::graphics::is_paused();
        }
        if crate::gamecpp::records::world_fields().mGameScreenActive {
            md::ui_swap_to_main_game();
            super::records::with_main_form(|f| {
                f.mInfoBlinking = false;
                f.mIsButtonBlinking = false;
            });
            md::main_form_set_ui_state(0x11);
        } else {
            md::ui_swap_to_scenario_editor();
        }
        super::camera_host::update(owner, session, 1.0);
        // gCommunications->ProcessLocalUserInput(new EEMRecord(kMessageLoadMainScreenResponse, {the local
        // player's slot, its index}), kSlotServer)
        let response = super::mrecord::new_record(
            ee_sim::message_ids::EEMessageID::kMessageLoadMainScreenResponse as u8,
            &[
                super::mrecord::EeGamecppMrValue::integer(super::records::player_rts(current()).mSlot as i64),
                super::mrecord::EeGamecppMrValue::integer(
                    crate::gamecpp::records::world_fields().mCurrentPlayer as i64,
                ),
            ],
        );
        super::net::global().local_input(response, MSG_SLOT_SERVER).ok();
    }
}

/// A single-player server's load: the saved game loaded and the response logged; anything else queues the save
/// with the physics thread; the chat log told, and the error box shown if loading failed.
fn load_or_save_game(m: P) {
    let text = new_str();
    let format = new_str();
    let result;
    if get_byte(m, 1) != 0 && crate::gamecpp::net::global().is_server() && !super::cheats::multiplayer_session() {
        res(&format, IDS_LOADING);
        format_s(text.0, format.0, &super::mrecord::string(m));
        chat(text.0, 0);
        result = with_save_names(m, |name, directory| {
            super::persist_save::ee_gamecpp_ps_load_from_directory(name, true, get_bool(m, 2), directory, true)
        }) as i64;
        let response = super::mrecord::new_record(
            ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGameResponse as u8,
            &[super::mrecord::EeGamecppMrValue::integer(get_i32(m, 3) as i64)],
        );
        crate::lle::nemsg::set_originating_slot(response, super::records::player_rts(current()).mSlot);
        if let Some(s) = super::net::global().server {
            s.log_response(response).ok();
        }
    } else {
        crate::physics::ee_physics_queue_message(super::globals::get!(gPhysics), m);
        res(&format, IDS_SAVING_GAME_AS);
        format_s(text.0, format.0, &super::mrecord::string(m));
        chat(text.0, 0);
        result = 0;
    }
    if result != 0 {
        md::ui_show_load_save_error();
    }
}

/// The sender's cheat unit class changed: the old class's data unloaded for every player and the new one preloaded.
fn load_unit_data(m: P, shared: &ee_sim::world::game_hooks::SharedWorld) {
    let pl = sender(m);
    let class = get_i32(m, 1) as u32;
    if super::records::with_player(pl, |p| p.fields.mHackUnitClass) != class {
        let preload = |load: bool, hack: u32| {
            if crate::tech_tree::objects::class_at(i64::from(hack)) == 0 {
                return;
            }
            let players = super::records::PublishedWorld::capture();
            for i in 1..players.count {
                shared.preload.post_media(
                    ee_sim::world::preload::MediaPost::class(load),
                    super::records::player_rts(players.at(i64::from(i))).mPlayerID as i32,
                    hack as i32,
                );
            }
        };
        preload(false, super::records::with_player(pl, |p| p.fields.mHackUnitClass));
        super::records::with_player_mut(pl, |p| p.fields.mHackUnitClass = class);
        preload(true, class);
    }
}

/// After a host migration, a player moved to its new slot; one left without a slot announced as dropped and (unless
/// observing) removed as defeated; the local client told a new host is set.
fn migration_slot_info(owner: &crate::sim_world::WorldCell, m: P) {
    let text = new_str();
    let format = new_str();
    let index = get_byte(m, 1) as i64;
    let migration = ee_sim::units::game_over::Migration { seat: index as u8, slot: get_byte(m, 2) };
    if migration.slot == MSG_SLOT_NONE {
        let slot = super::records::player_rts(world_player(index)).mSlot;
        if slot != MSG_SLOT_NONE && slot != MSG_SLOT_SERVER {
            res(&format, IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME);
            format_into(text.0, &wstr::bytes(format.0), &[&crate::gamecpp::player_name(world_player(index))]);
            chat(text.0, 1);
        }
    }
    if let Some(loss) = owner.update(std::panic::Location::caller(), |world| migration.begin(world)) {
        super::world::ee_gamecpp_world_remove_player(owner, world() as *mut c_void, false, index as u32);
        super::world::finish_result(owner, loss);
    }
    if index as u32 == super::records::player_rts(current()).mPlayerID && super::net::global().is_client() {
        res(&text, IDS_NEW_HOST_ESTABLISHED);
        chat(text.0, 0);
    }
}

fn with_save_names(m: P, f: impl FnOnce(&[u8], &[u8]) -> i32) -> i32 {
    f(&super::mrecord::string(m), b"data\\Saved Games\\")
}

/// Snapshot the viewer before selection notifications can reenter the game.
/// Only local hot-key recalls need additional panel, camera and sound work.
pub(super) fn apply_selection(
    owner: &crate::sim_world::WorldCell,
    input: AcceptedSelection,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) {
    let local = input.recall().and_then(|recall| {
        let pl = player_by_slot(i64::from(recall.slot));
        let form = crate::screens::ui_objects::main_game_form() as usize;
        let panel = crate::screens::main_form_fields::main_group_key(form);
        (pl != 0 && recall.slot == super::records::player_rts(current()).mSlot).then_some((
            pl,
            panel,
            recall.center_camera,
        ))
    });
    input.apply(owner);
    let Some((pl, main_group, center_camera)) = local else { return };
    if owner.inspect(std::panic::Location::caller(), |world| world.executing_local_selection) {
        crate::rts::mouse::with(|m| m.set_pointer(0));
        md::game_ui_show_commands(main_group);
        md::main_group_reset(main_group);
        md::main_form_set_ui_state(0);
        super::records::with_main_form(|f| {
            f.mIsCursorLocked = false;
        });
        let unit = with_selected_members(owner, pl, |members| members.first().copied().unwrap_or(0) as P);
        if unit != 0 {
            if center_camera {
                let mut location = Ge3DPoint::default();
                crate::gamecpp::gameops_direct::un_position(unit, &[ptr(&mut location)], &[]);
                let mut camera = super::camera_io::CameraIoHost::new(owner, &shared.camera);
                camera.set_changed();
                camera.set_location(location, false, true);
                super::minimap::ee_gamecpp_minimap_refresh();
                shared.camera.set_following(false);
            }
            // The UI and camera callbacks may have changed the selection.
            owner.update(std::panic::Location::caller(), |world| {
                ee_sim::units::upgrade_media::GroupCue::SavedSelection(unit as u64).queue_in(world, pl as u64)
            });
        }
    }
}

/// A flare shown at the tile to the sender and each ally, and each ally told it received one.
fn send_flare(owner: &crate::sim_world::WorldCell, m: P) {
    let pl = sender(m);
    let batch = ee_sim::units::player_events::EventBatch::flare(pl as u64, (get_i32(m, 1), get_i32(m, 2)));
    super::player_hosts::deliver_events(owner, batch);
}

/// Read the displayed stance after redraw and team reconciliation, since
/// a synchronous handler can edit the original record.
pub(super) fn announce_stance(pl: P, m: P) {
    let ally = new_str();
    let enemy = new_str();
    let is_now = new_str();
    let text = WStr::with_characters(0x400);
    res(&ally, IDS_HOSTILE);
    res(&enemy, IDS_FRIENDLY);
    res(&is_now, IDS_CHANGES_DIPLOMATIC_STANCE_TO);
    let stance = if get_i32(m, 2) == 0 { enemy.0 } else { ally.0 };
    let (name, is_now, stance) = (crate::gamecpp::player_name(pl), wstr::bytes(is_now.0), wstr::bytes(stance));
    format_into(text.0, b"%s %s %s", &[&name, &is_now, &stance]);
    wstr::add_chat_player_line(pl, &wstr::bytes(text.0));
}

/// Seed the game that received the record, including the local interface
/// when it still belongs to this session. Zero is a valid protocol seed.
fn apply_start_seed(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    ui: Option<&crate::screens::ui_objects::EeScreensUserInterfaceFields>,
    seed: u32,
) -> bool {
    if !crate::rts::physics::install_gameplay_seed(owner, shared, seed) {
        return false;
    }
    if let Some(ui) = ui.filter(|ui| std::ptr::eq(ui.session.as_ref(), shared)) {
        ui.set_seed(seed);
    }
    true
}

/// port: computer player `mPlayerID`'s AI (`mEngine`, the lobby's engine choice) and own difficulty (an index into
/// gameoptions.yaml `difficulties`) set: the difficulty at once (ee_sim cp/difficulty.rs), another AI started afresh
/// over the running game (its scripts reset, as a scenario's seat: [`crate::ai_host::engine_set_fresh`]). The sender's
/// line: "<civilization> (computer): AI changed to <AI> (<difficulty>)", or "<civilization> (computer): difficulty
/// changed to <difficulty>" when the AI stays (the player's civilization, as Diplomacy shows it: every computer is
/// named "Computer"; the player's name without one). Nothing for another player, an AI the manifest does not list (or
/// Random) or a difficulty the rules do not list; nothing under Lock Difficulty, nor in a multiplayer game from any but
/// the host (the server's slot: the server stamps its clients' messages with their own), so every machine decides
/// alike from the message and the world's options.
fn computer_ai(owner: &crate::sim_world::WorldCell, m: P) {
    let from_host = crate::lle::nemsg::originating_slot(m) == MSG_SLOT_SERVER;
    let multiplayer = super::records::world_options(world()).mIsMultiplayer;
    if crate::computer_menu::difficulty_locked() || (multiplayer && !from_host) {
        crate::cp_engine::log(b"computer change ignored: Lock Difficulty, or not the host's");
        return;
    }
    let Ok(id) = usize::try_from(get_i32(m, 1)) else { return };
    let Some((choice, ai)) =
        u64::try_from(get_i32(m, 2)).ok().and_then(|c| Some((c, crate::cp_engine::entry_by_choice(c)?)))
    else {
        return;
    };
    let Ok(difficulty) = u8::try_from(get_i32(m, 3)) else { return };
    let Some((player, difficulty_id, old)) = owner.update(std::panic::Location::caller(), |world| {
        let name_id = world.data().rules.game_options.difficulties.get(usize::from(difficulty))?.name_id;
        let player = ee_sim::world::WorldView::from_world(world)?.player(id)?.handle();
        let old = ee_sim::ai::next_game::engine_ai_of(world.player_by_handle(player).filter(|p| p.is_computer())?);
        ee_sim::cp::difficulty::set_in(world, player, Some(difficulty));
        Some((player, name_id, old))
    }) else {
        return;
    };
    let switched = !old.is_empty() && old != ai.id;
    if switched {
        crate::ai_host::engine_set_fresh(owner, std::ptr::with_exposed_provenance_mut(player as usize), choice);
        crate::ai_host::engine_log(&format!(
            "p{id}: plays the AI '{}' from now on (was '{}')",
            String::from_utf8_lossy(&ai.id),
            String::from_utf8_lossy(&old)
        ));
    }
    let string = |id: i64| {
        let s = new_str();
        res(&s, id);
        wstr::bytes(s.0)
    };
    let civilization = crate::civilization::profile::Text::Civilization.read(crate::sim_world::cell(), player as u64);
    let player_name = if civilization.is_empty() { crate::gamecpp::player_name(player as P) } else { civilization };
    let difficulty_name = string(i64::from(difficulty_id));
    let text = WStr::with_characters(0x400);
    if switched {
        let ai_name = if choice == crate::cp_engine::CHOICE_CLASSIC { string(IDS_COMPUTER) } else { ai.name.clone() };
        format_into(text.0, &string(IDS_COMPUTER_AI), &[&player_name, &ai_name, &difficulty_name]);
    } else {
        format_into(text.0, &string(IDS_COMPUTER_DIFFICULTY), &[&player_name, &difficulty_name]);
    }
    wstr::add_chat_player_line(sender(m), &wstr::bytes(text.0));
}

/// The loading started: the random generator seeded, the human player count and the multiplayer flag set (members:
/// the humans, the seed). Out of line: the legacy harness's seed pin breaks at its entry and writes the seed into the
/// record (tools/harness/game_session.py SEED_SYMBOL).
#[inline(never)]
pub fn msg_start_loading(m: P, shared: &ee_sim::world::game_hooks::SharedWorld, owner: &crate::sim_world::WorldCell) {
    if ee_base::plat_core::sim::SIM_SEED_SET.get() != 0 {
        // TEST ONLY: the headless simulation's seed (platform/PlatSim.h; the harness's --seed pin)
        let seed = ee_base::plat_core::sim::SIM_SEED.get() as i32;
        super::mrecord::set_field(m, 2, &seed.to_le_bytes());
    }
    md::lobby_read_lock();
    md::lobby_read_unlock();
    if !apply_start_seed(owner, shared, crate::screens::ui_objects::ui().as_deref(), get_i32(m, 2) as u32) {
        return;
    }
    let comms = super::net::global();
    comms.set(EeNetCommsField::NumHumanPlayers, get_byte(m, 1) as u32);
    comms.set(EeNetCommsField::IsMultiplayerSession, (get_byte(m, 1) > 1) as u32);
    if !crate::lobby::launch::defer_join_loading() {
        crate::screens::ui_objects::ui_post_start_loading();
    }
}

/// The simulation only returns a rejection for the local owner. Even a
/// rejection without a reason plays the button sound.
pub(crate) fn improvement_feedback(bytes: &[u8]) {
    let button = super::gameops_direct::sound_object_get(0, &[SOUND_BUTTON2], &[]) as usize;
    super::gameops_direct::so_play_once(button, &[], &[1.0, 0.0, 1.0]);
    if !bytes.is_empty() {
        wstr::add_chat_text(bytes);
    }
}

/// The record type's body the C++ kept, by GameMessage (ee_sim netmsg bodies.rs).
pub fn msg_body(
    owner: &crate::sim_world::WorldCell,
    index: GameMessage,
    m: P,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) {
    match index {
        GameMessage::CivUpgradesPurchased => civ_upgrades_purchased(owner, m),
        GameMessage::CivUpgradesRequested => civ_upgrades_requested(owner, m, &shared.random),
        GameMessage::LoadMainScreen => load_main_screen(owner, m, shared),
        GameMessage::LoadOrSaveGame => load_or_save_game(m),
        GameMessage::LoadUnitData => load_unit_data(m, shared),
        GameMessage::MigrationSlotInfo => migration_slot_info(owner, m),
        GameMessage::SendFlare => send_flare(owner, m),
        GameMessage::StartLoading => {
            // Start loading (the legacy harness's seed pin breaks at its entry)
            msg_start_loading(m, shared, owner);
        }
        GameMessage::ComputerAi => computer_ai(owner, m),
    }
}

/// The saved game's request (the old EEMLoadOrSaveGame::LoadOrSave; EEPhysics::ServeLoadSaveRequests): the game
/// saved under the requested name, the auto-saves rotated for an auto-save, the mouse restored and an error box
/// shown on failure; the request's tick.
pub fn ee_gamecpp_msg_load_or_save(owner: &crate::sim_world::WorldCell, m: P) -> i32 {
    let position = md::mouse_position();
    md::system_mouse_buffered(false);
    let result = with_save_names(m, |name, directory| {
        super::persist_save::ee_gamecpp_ps_save_game(owner, name, get_i32(m, 4) as u32, get_bool(m, 2), directory)
    }) as i64;
    if result == 0 {
        if let Some(tape) = crate::sim_driver::input_tape::current() {
            tape.saved(owner.shared().clock.saved().mNumTicksDone);
        }
    }
    if get_byte(m, 5) == 1 {
        super::persist_save::trim_auto_saves_now();
    }
    if crate::gamecpp::net::global().is_server() && !get_bool(m, 2) && result == 0 {
        md::ui_close_form();
    }
    md::system_mouse_refresh();
    md::system_mouse_buffered(true);
    md::mouse_update();
    md::mouse_set_position(position);
    if result != 0 {
        md::ui_show_load_save_error();
    }
    get_i32(m, 3) as i32
}

// ---- the messages' host's actions

/// the lobby's, the loading's, the chat's and the world's one calls (a the sender, b the
/// local player where the act names them).
///
pub fn msg_world_act(
    m: P,
    command: WorldCommand,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
) {
    match command {
        WorldCommand::MigratingOff => {
            // the host migration over as the game restarts
            if super::net::present() && super::net::global().is_client() {
                with_client_tail(super::globals::get!(gCommunications) as P, |t| t.mIsMigrating = false);
            } else if super::net::present() {
                with_host_tail(|t| t.mIsMigrating = false);
            }
        }
        WorldCommand::Lag { status, detail } => {
            // SAFETY: the world's member
            crate::gamecpp::records::with_world_fields_mut(|r| r.mLagStatus = status as u16);
            md::ui_set_lag_status(status as u16, detail as u8);
        }
        WorldCommand::LoadPercent { player, percent } => {
            md::ui_set_load_percent(player as i32, percent as u32);
        }
        WorldCommand::Zoom { zoom } => {
            super::camera_io::CameraIoHost::new(owner, &shared.camera).set_zoom(zoom);
        }
        WorldCommand::RecordFrames { slow } => {
            // slow or normal playback
            md::graphics_post_flag_5b(slow);
            md::physics_set_slow_playback(shared, slow);
            if let Some(client) = super::net::global().client {
                if slow {
                    client.set_slow_playback().ok();
                } else {
                    client.set_normal_playback().ok();
                }
            }
        }
        WorldCommand::OptionsLock { lock } => {
            if lock {
                super::entry_options_write_lock(true);
            } else {
                super::entry_options_write_lock(false);
                md::ui_lobby_update_options();
            }
        }
        WorldCommand::PlayerInfo { slot_index, field, raw, ping } => {
            // lobby slot i1's field i2 (6 a computer's engine) set to i3, the ping f0
            let slot = super::OwnedPtr::new(super::options_player_new(), super::options_player_delete);
            let value = raw as u32;
            super::entry_options_write_lock(true);
            super::opt_player_assign(slot.0, md::lobby_slot(slot_index));
            crate::gamecpp::records::edit_options_player(slot.0, |s| match field {
                6 => {
                    s.mEngine = if (value as i64) < crate::cp_engine::ee_cp_engine_choice_count() as u32 as i64 {
                        value as u32
                    } else {
                        ENGINE_CLASSIC
                    };
                }
                5 => s.mIsReady = value > 0,
                4 => s.mStartingCitizens = value as u32,
                3 => s.mTeam = value as u32,
                2 => s.mColor = value as u32,
                1 => s.mPing = ping,
                0 => s.mType = value as u32,
                _ => {}
            });
            super::opt_player_assign(md::lobby_slot(slot_index), slot.0);
            super::entry_options_write_lock(false);
            md::ui_lobby_update_player(slot_index, field);
        }
        WorldCommand::TimerExpired => {
            let event = super::server_direct::new_screen_event(crate::screens::cpp_events::EE_SCREENS_EV_TIMER_EXPIRED);
            md::ui_post_event(event);
            crate::screens::game_event::release(event);
        }
        WorldCommand::StartGame => {
            // every human has shown the main screen: the start at the offset time
            let time = ee_base::time::current_time() as i64;
            // new NEMRecord(kNetMessageStartGame, {(unsigned long)time})
            let message =
                crate::lle::nemsg::make_fixed(ee_net::msgid::NEMessageID::kNetMessageStartGame as u8, &[(time as u32)]);
            with_host_tail(|t| t.mLoadState = 0);
            super::net::global().local_input(message, MSG_SLOT_NONE).ok();
            super::net::global().sv_set(EeNetSvSet::GameState, 2);
        }
        WorldCommand::ClearSendToSlots => {
            if let Some(s) = super::net::global().server {
                s.clear_send_to_slot_array().ok();
            }
        }
        WorldCommand::LoadResponses { count } => {
            with_host_tail(|t| t.mNumLoadResponses = count);
        }
        WorldCommand::SendToSlot { player, index } => {
            let to = super::session_objs::ee_gamecpp_server_send_to_slot(index as u8) as i64;
            if let Some(server) = super::net::global().server {
                server.set_send_to_slot_for_player(player as u8, to as u8).ok();
            }
        }
        WorldCommand::AllLoaded => {
            // every human has loaded: the slots sent, the main screen shown everywhere
            // EEServer::SendPlayerSlotInfo: the session's member on the host's server
            let server = super::globals::get!(gCommunications) as P;
            super::session_objs::send_slot_info(server);
            with_host_tail(|t| t.mLoadState = 2);
            let message = super::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageLoadMainScreen as u8,
                &[super::mrecord::EeGamecppMrValue::integer(0)],
            );
            super::net::global().local_input(message, MSG_SLOT_NONE).ok();
        }
        WorldCommand::ChatLog { sender } => {
            let text = super::mrecord::string(m);
            crate::game_log::ee_game_log_chat(
                &shared.log,
                super::records::player_rts(sender as P).mPlayerID as u32,
                &text,
            );
        }
        WorldCommand::ShowChat { sender, local, text, observers } => {
            // the sender's chat target's text (an observer's: the observers'), the line
            let kind = new_str();
            for label in [text, observers].into_iter().flatten() {
                wstr::resource(kind.0, chat_text_id(label));
            }
            if wstr::len(kind.0) != 0 {
                wstr::append(kind.0, b" ");
            }
            let mut line = wstr::bytes(kind.0);
            line.extend_from_slice(&super::mrecord::string(m));
            wstr::add_chat_player_line(sender as P, &line);
            let sound = if sender != local {
                crate::gamecpp::gameops_direct::sound_object_get(0, &[SOUND_INCOMING_CHAT], &[]) as usize
            } else {
                0
            };
            if sound != 0 {
                md::sound_play(sound);
            }
        }
        WorldCommand::LastChat => {
            md::scenario_set_last_chat(owner, &super::mrecord::string(m));
        }
        WorldCommand::TributeText { from, to_player, viewer, order, amounts } => {
            // "<you tribute> <to> " (viewer 1) or "<from> <tributes you> ", the amounts
            let you = new_str();
            let name = new_str();
            let text = WStr::with_characters(0x400);
            res(&you, if viewer == 1 { IDS_YOU_TRIBUTE } else { IDS_TRIBUTES_YOU });
            if viewer == 1 {
                let (you, to) = (wstr::bytes(you.0), crate::gamecpp::player_name(to_player as P));
                format_into(text.0, b"%s %s ", &[&you, &to]);
            } else {
                let (from, you) = (crate::gamecpp::player_name(from as P), wstr::bytes(you.0));
                format_into(text.0, b"%s %s ", &[&from, &you]);
            }
            for resource in order {
                let r = resource as usize;
                // wood's name is carbon's on the carbon maps
                let carbon = crate::gamecpp::records::world_fields().mUsingCarbon;
                res(&name, if r == 3 && carbon { IDS_CARBON } else { RESOURCE_NAMES[r] });
                // PlatIToA's decimal digits
                wstr::append(text.0, (amounts[r]).to_string().as_bytes());
                wstr::append(text.0, b" ");
                wstr::append(text.0, &wstr::bytes(name.0));
                wstr::append(text.0, b" ");
            }
            wstr::add_chat_player_line(from as P, &wstr::bytes(text.0));
        }
        WorldCommand::ResignText { player } => {
            // "<name> has resigned" for the others
            let text = new_str();
            let format = new_str();
            res(&format, IDS_PLAYER_HAS_RESIGNED_FROM_GAME);
            format_into(text.0, &wstr::bytes(format.0), &[&crate::gamecpp::player_name(player as P)]);
            chat_game_line(text.0);
        }
    }
}

/// Post a game notice, optionally skipping an empty localized string.
pub fn msg_chat_text(text: ChatText, unless_empty: bool) {
    let s = new_str();
    wstr::resource(s.0, chat_text_id(text));
    if !unless_empty || wstr::len(s.0) > 0 {
        chat(s.0, 0);
    }
}

/// Play a loaded notice sound.
pub fn msg_sound(cue: MessageSound) {
    let sound = crate::gamecpp::gameops_direct::sound_object_get(0, &[message_sound_id(cue)], &[]) as usize;
    if sound != 0 {
        md::sound_play(sound);
    }
}

/// a player's one action.
pub fn msg_player_act(owner: &dyn ee_sim::world::game_hooks::GameWorld, command: PlayerCommand, pl: P) {
    match command {
        PlayerCommand::ShowShiftMode { enabled } => {
            if pl == current() {
                crate::rts::mouse::with(|m| m.set_shift_mode(enabled));
            }
        }
        PlayerCommand::RedrawMinimap => {
            if pl == current() {
                super::minimap::ee_gamecpp_minimap_redraw();
            }
        }
        PlayerCommand::UpdateJit => {
            if pl == current() {
                md::ui_update_jit();
            }
        }
        PlayerCommand::Acknowledge { unit } => {
            selection::play_acknowledgement(&mut gh::GameGroups::for_owner(owner), pl as u64, unit as u64);
        }
    }
}

/// The host's server's plain tail (`gCommunications`).
fn with_host_tail<R>(f: impl FnOnce(&mut super::session_objs::EeGamecppServerTail) -> R) -> R {
    with_server_tail(super::globals::get!(gCommunications) as P, f)
}

/// The command captured the queue and destination. Only effect attachments
/// need a live generation, never the current group or its replacement goals.
pub(crate) fn group_marker(owner: &crate::sim_world::WorldCell, marker: ee_sim::units::ag::GroupMarker) {
    use crate::gamecpp::fx_world::{self, EffectSite};
    use ee_sim::units::ag::MarkerPlacement;
    if super::net::global().get(EeNetCommsField::IsGamePaused) != 0 {
        return;
    }
    let resolve = |id| owner.inspect(std::panic::Location::caller(), |world| world.units().handle_of(id));
    let (effect, unit, point) = match marker.placement {
        MarkerPlacement::Move { unit, point } => {
            let Some(handle) = resolve(unit) else { return };
            (EFFECT_MOVE, handle, Some(point))
        }
        MarkerPlacement::AttackGround(point) => (EFFECT_ATTACK, 0, Some(point)),
        MarkerPlacement::TargetUnit(id) => {
            let Some(handle) = resolve(id) else { return };
            (EFFECT_TARGET, handle, None)
        }
        MarkerPlacement::TargetPoint(point) => (EFFECT_TARGET, 0, Some(point)),
    };
    let effect = owner.shared().graphic_effects.get(effect as u32);
    if effect == 0 {
        return;
    }
    let queue = marker.queue;
    let made = if let Some([x, y, z]) = point {
        fx_world::create(effect, EffectSite::UnitToPoint { unit, at: Ge3DPoint { x, y, z }, goal_index: queue })
    } else {
        fx_world::create(effect, EffectSite::Unit { unit, keeps_unit: false, goal_index: queue })
    };
    fx_world::set_local(made.handle.and_then(fx_world::find), marker.player_id as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_seeds_only_the_receiving_game_and_its_interface() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let ui = crate::screens::ui_objects::construct(
            crate::sim_world::cell(),
            None,
            5,
            Default::default(),
            shared.clone(),
        );
        let other = crate::sim_world::WorldCell::isolated();
        assert!(apply_start_seed(&owner, &shared, Some(&ui), 0));
        assert_eq!((shared.random.seed(), ui.seed()), (0, 0));
        assert!(apply_start_seed(&other, &other.shared(), Some(&ui), u32::MAX));
        assert_eq!(other.shared().random.seed(), u32::MAX);
        assert!(!apply_start_seed(&other, &shared, Some(&ui), 31));
        assert_eq!((shared.random.seed(), ui.seed()), (0, 0));
        assert!(apply_start_seed(&owner, &shared, None, 17));
        assert_eq!(shared.random.seed(), 17);
        assert_eq!(other.shared().random.seed(), u32::MAX);
    }

    #[test]
    fn the_tribute_names_and_sounds_are_the_tables() {
        assert_eq!(RESOURCE_NAMES[2..].len(), 5);
        assert_eq!(message_sound_id(MessageSound::ClockTick), 0x3a8);
        assert_eq!(message_sound_id(MessageSound::CashRegister), 0xe);
        assert_eq!(
            [
                ChatText::RunningOut,
                ChatText::SelectionExpired,
                ChatText::MayNotUnpack,
                ChatText::SetupAll,
                ChatText::SetupAllies,
                ChatText::SetupEnemies,
                ChatText::SetupCustom,
                ChatText::Observers
            ]
            .map(chat_text_id),
            [31811, 31812, 10067, 7174, 7171, 7172, 7173, 7202]
        );
        assert_eq!(EFFECT_MOVE + 1, EFFECT_ATTACK);
        assert_eq!(EFFECT_ATTACK + 1, EFFECT_TARGET);
    }
}
