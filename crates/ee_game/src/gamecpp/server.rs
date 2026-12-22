//! Game-side implementation of the lockstep session host. The frame keeps
//! network handles and the incoming join request local to a single call.
//! Session decisions and message order live in ee_sim::netmsg::session.

use crate::app::game_options::EeAppOptionsPlayerFields;
use ee_base::fs::FileHandle;

use ee_sim::ids::PlayerHandle;
use ee_sim::netmsg::session::*;

use super::server_direct as sd;
use super::wstr::{self, WStr};
use super::{net, session_objs, P};
use crate::editor::editor_selt::EeScreensSeltArg as Arg;
use ee_net::msgid::NEMessageID;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::ffi_server::{self as sv, EeNetSvGet, EeNetSvSet};

/// The network engine's handles of the session's communications object (the frame's).
fn n(f: &session_objs::Frame) -> net::Net {
    session_objs::handles(f.comms)
}

/// `kSlotServer`, `kSlotNone` (rust/net/msgid.h).
pub const SS_SLOT_SERVER: i64 = 0xfe;
pub const SS_SLOT_NONE: i64 = 0xff;
/// The strings the session's lines show (ee/EEStringIDs.h; cpp_consts_tests.rs checks them): `IDS_MSG_GAME`,
/// `IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT`, `IDS_SECONDS`.
pub const SS_IDS_MSG_GAME: i64 = 31813;
pub const SS_IDS_HOST_IS_NOT_RESPONDING: i64 = 30621;
pub const SS_IDS_SECONDS: i64 = 30379;

/// An action posted to the UI thread, then the poster's reference dropped (EESessionPost).
fn post(action: P, sim_world: &mut ee_sim::World) {
    super::post_action(action, sim_world);
    super::game_actions_cpp_host::release(action, sim_world);
}

/// A string resource shown in the UI manager's message box (`cancel`: the cancel-game callback).
fn display(text: i64, cancel: bool, flag: bool) {
    let s = WStr::new();
    wstr::resource(s.0, text);
    sd::display_message(&wstr::bytes(s.0), cancel, flag);
}

/// A header's versions set to the game's (`kSaveGameMajorVersion`, `kSaveGameMinorVersion`).
pub(crate) fn set_header_versions(header: &super::persist_parts::Header) {
    let (major, minor) = (super::global_objects::kSaveGameMajorVersion, super::global_objects::kSaveGameMinorVersion);
    header.edit(|f| {
        f.mMajorVersion = major;
        f.mMinorVersion = minor;
    });
}

/// Send a saved game or scenario to the client occupying this lobby slot.
fn xfer_game_file(f: &session_objs::Frame, load_type: u32, slot: i64, sim_world: &ee_sim::World) {
    if let Some(file) = sd::open_lobby_game_file(load_type == 2, sim_world) {
        let header = super::persist_parts::Header::new(sim_world);
        set_header_versions(&header);
        let loaded = super::persist_parts::load_header_file(&header, file, sim_world) == 0;
        if loaded && !crate::gamecpp::records::lobby_options(&sim_world.shared).mIsMultiplayer {
            let send_to = session_objs::send_to_slot(f.comms, slot as u8);
            let checksum = header.read(|f| f.mChecksum);
            if let Some(s) = n(f).server {
                // (nothing waits on the transfer's id; a slot that takes none gets no file)
                s.xfer_file_to_client(file, checksum, send_to).ok();
            }
        }
    }
}

fn protocol_0(out: &mut P) {
    let mut p: usize = 0;
    if ee_net::net::ffi_protocol::pr_get(0, &mut p) == 0 {
        *out = p as P;
    }
}

/// EEClient::HandleSlotUpdate: this client booted from the canceled game when the host's slot (0) has become open
/// (closed), else the slot's line refreshed.
pub fn ee_gamecpp_client_slot_update(slot: u8, player: &EeAppOptionsPlayerFields, sim_world: &mut ee_sim::World) {
    if player.mSlot == 0 && player.mType == 3 {
        // new EEABootClientFromCanceledGame (no string)
        post(super::app_direct::boot_client_action(0), sim_world);
    } else {
        super::msg_direct::ui_lobby_update_player(slot as i64, 8);
    }
}

/// EEClient::CreateXferFile: the file a transfer writes (a saved game, scenario or campaign by its extension, under
/// the data folder); None for another extension, a name under five characters, a file already there with the same
/// checksum, or one that cannot be created and opened for writing.
pub(crate) fn create_transfer_file(name: &[u8], size: u32, sim_world: &ee_sim::World) -> Option<FileHandle> {
    let wide = WStr::from_text(name);
    let name = wide.0;
    let length = wstr::len(name);
    if length < 5 {
        return None;
    }
    let extension = sd::last_characters(name, length);
    let file = super::file_spec_new();
    sd::file_set_volume_startup(file);
    let folder: &[u8] = match sd::extension_kind(&extension) {
        Some(folder) => folder,
        None => {
            sd::file_free(file);
            return None;
        }
    };
    sd::file_set_data_directory(file, folder);
    sd::file_set_file(file, &wstr::bytes(name));
    let ok = if sd::file_open(file, 1) {
        sd::file_close(file);
        let header = super::persist_parts::Header::new(sim_world);
        set_header_versions(&header);
        super::persist_parts::load_header_file(&header, file, sim_world);
        if header.read(|f| f.mChecksum) == size {
            false
        } else {
            sd::file_delete_on_disk(file);
            sd::file_create_write(file)
        }
    } else {
        sd::file_delete_on_disk(file);
        sd::file_create_write(file)
    };
    if !ok {
        sd::file_free(file);
        return None;
    }
    Some(file)
}

/// EEClient::HandleConnectionTimeoutWarning: the server migration's countdown in the chat log ("host not
/// responding (%d seconds)").
pub fn ee_gamecpp_client_timeout_warning(remaining: u32) {
    let (text, seconds) = (WStr::new(), WStr::new());
    wstr::resource(text.0, SS_IDS_HOST_IS_NOT_RESPONDING);
    wstr::resource(seconds.0, SS_IDS_SECONDS);
    // text + "  (%d " + seconds + ")", formatted with the seconds left
    let mut format = wstr::bytes(text.0);
    format.extend_from_slice(b"  (%d ");
    format.extend_from_slice(&wstr::bytes(seconds.0));
    format.push(b')');
    sd::sprintf(text.0, &format, &[Arg::Number((remaining / 1000) as i64)]);
    wstr::add_chat(text.0);
}

/// Physical locks and the temporary ping pause share the protocol's
/// lifetime rules. Retain the original target until that scope ends.
pub(super) enum SessionGuard {
    Section { _guard: Option<session_objs::SectionGuard> },
    Options(std::sync::Arc<ee_base::ts::ReadWriteLock>),
    World,
    Ping(net::Net),
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        match self {
            Self::Options(lock) => lock.write_unlock(),
            Self::World => super::world_write_lock(false),
            Self::Ping(transport) => transport.sv_set(EeNetSvSet::Ping, 1),
            Self::Section { .. } => {}
        }
    }
}

impl SessHost for session_objs::Frame {
    fn record_bytes(&self, message: u64) -> [u8; ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES] {
        super::mrecord::fixed_fields(message as P)
    }

    fn server<R>(&mut self, edit: impl FnOnce(&mut ee_sim::records::EeServerFields) -> R) -> R {
        session_objs::with_server_tail(self.comms, edit)
    }
    fn client<R>(&mut self, edit: impl FnOnce(&mut ee_sim::records::EeClientFields) -> R) -> R {
        session_objs::with_client_tail(self.comms, edit)
    }
    type Guard = SessionGuard;

    fn acquire(&mut self, lock: Lock) -> SessionGuard {
        use session_objs::SessionLock;
        let section = match lock {
            Lock::CommunicationsTick => n(self).server.and_then(|server| server.lock_send_communications_tick()),
            Lock::WriteOptions => {
                let shared = self.owner().expect("live session owner").shared();
                let options = super::records::lobby_options_ptr(&shared);
                let lock = super::ts_lock(super::global_objects::options_lock(options));
                lock.write_lock();
                return SessionGuard::Options(lock);
            }
            Lock::WriteWorld => {
                super::world_write_lock(true);
                return SessionGuard::World;
            }
            Lock::Ping => {
                let transport = n(self);
                transport.sv_set(EeNetSvSet::Ping, 0);
                return SessionGuard::Ping(transport);
            }
            Lock::SlotSearch => Some(session_objs::session_lock(self.comms, SessionLock::Search)),
            Lock::Removal => Some(session_objs::session_lock(self.comms, SessionLock::Attempt)),
            Lock::FastSelection => Some(session_objs::session_lock(self.comms, SessionLock::Fast)),
            Lock::PhysicsQueue => {
                let queue = self
                    .owner()
                    .expect("live session owner")
                    .physics()
                    .worker()
                    .rts
                    .mServerMessageQueueLock
                    .get()
                    .expect("live server queue lock");
                Some(queue.lock_arc())
            }
        };
        SessionGuard::Section { _guard: section }
    }

    fn multiplayer_game(&self) -> bool {
        crate::gamecpp::records::lobby_options(&self.owner().expect("live session owner").shared()).mIsMultiplayer
    }
    fn load_type(&self) -> u32 {
        crate::gamecpp::records::lobby_options(&self.owner().expect("live session owner").shared()).mLoadType
    }
    fn game_state(&self) -> u8 {
        n(self).sv_get(EeNetSvGet::GameState) as u8
    }
    fn default_color(&self, index: usize) -> i32 {
        crate::app::game_options::DEFAULT_PLAYER_COLORS[index]
    }
    fn citizens_default(&self) -> u32 {
        session_objs::citizens_default()
    }
    fn version_match(&self) -> bool {
        sd::mbs_equal(&self.version, &session_objs::build_identity(self.comms).version)
    }
    fn binary_checksum(&self) -> u32 {
        session_objs::build_identity(self.comms).checksum
    }
    fn current_ct(&self) -> u32 {
        n(self).current_ct()
    }
    fn cts_in_physics(&self) -> u32 {
        net::global().get(EeNetCommsField::CtsProcessed)
    }
    fn humans(&self) -> u8 {
        net::global().get(EeNetCommsField::NumHumanPlayers) as u8
    }
    fn mp_session(&self) -> bool {
        n(self).get(EeNetCommsField::IsMultiplayerSession) != 0
    }
    fn player_number(&self) -> u32 {
        n(self).get(EeNetCommsField::PlayerNumber)
    }
    fn current_pt(&self) -> u32 {
        // (no live client: the tick a game starts at)
        n(self).client.and_then(|c| c.current_physics_tick()).unwrap_or(0)
    }
    fn my_send_to_slot(&self) -> u8 {
        // (no live client: slot 0; nothing reaches a slot without one)
        n(self).client.and_then(|c| c.my_send_to_slot()).unwrap_or(0)
    }
    fn num_players(&self) -> u8 {
        n(self).sv_get(EeNetSvGet::NumberOfPlayers) as u8
    }
    fn world_players(&self) -> u32 {
        super::records::world_rts(&self.owner().expect("live session owner").shared()).mNumPlayers
    }
    fn time(&self) -> u32 {
        ee_base::time::current_time()
    }
    fn screen_active(&self) -> bool {
        crate::gamecpp::records::world_fields(&self.owner().expect("live session owner").shared()).mGameScreenActive
    }
    fn engine_choices(&self) -> u32 {
        crate::cp_engine::ee_cp_engine_choice_count() as u32
    }
    fn form_is_current(&self, form: i64) -> bool {
        sd::form_is_current(form)
    }
    fn send_to_slot(&self, slot: u8) -> u8 {
        session_objs::send_to_slot(self.comms, slot)
    }
    fn player_send_to(&self, slot: u8, sim_world: &ee_sim::World) -> u8 {
        session_objs::player_send_to_slot(slot, sim_world)
    }
    fn default_player(&self) -> LobbyPlayer {
        LobbyPlayer { fields: crate::app::game_options::player_default(), name: Vec::new() }
    }
    fn incoming(&self) -> &LobbyPlayer {
        &self.incoming
    }
    fn load_slot(&self, slot: usize) -> LobbyPlayer {
        super::global_objects::with_lobby_options(&self.owner().expect("live session owner").shared(), |options| {
            let (fields, name) = options.lobby_slot_mut(slot);
            LobbyPlayer { fields: *fields, name: name.bytes_vec() }
        })
    }
    fn store_slot(&mut self, slot: usize, player: &LobbyPlayer) {
        super::global_objects::with_lobby_options(&self.owner().expect("live session owner").shared(), |options| {
            let (fields, name) = options.lobby_slot_mut(slot);
            *fields = player.fields;
            name.assign_bytes(&player.name);
        });
    }
    fn same_name(&self, a: &[u8], b: &[u8], ignore: bool) -> bool {
        if ignore {
            sd::mbs_iequal(a, b)
        } else {
            sd::mbs_equal(a, b)
        }
    }
    fn player_name_matches(&self, name: &[u8], player: PlayerHandle, sim_world: &ee_sim::World) -> bool {
        let _world = super::WorldReadGuard::acquire();
        sd::mbs_iequal(name, &super::player_name(player.raw(), sim_world))
    }
    fn record_name(&self, message: u64) -> Vec<u8> {
        super::mrecord::string(message as P).to_vec()
    }
    fn send_player(&mut self, player: &LobbyPlayer, slot: u8, from_server: bool) {
        let info = super::mrecord::new_full_player(&player.fields, &player.name);
        if from_server {
            crate::lle::nemsg::set_originating_slot(info as usize, session_objs::SLOT_SERVER);
        }
        n(self).local_input(info, slot).ok();
    }
    fn slot_update(&mut self, slot: u8, player: &EeAppOptionsPlayerFields, sim_world: &mut ee_sim::World) {
        ee_gamecpp_client_slot_update(slot, player, sim_world);
    }

    fn respond(&mut self, reply: ConnectionReply) {
        session_objs::send_connection_response(
            self.comms,
            i64::from(reply.slot),
            i64::from(reply.error),
            i64::from(reply.send_to),
            i64::from(reply.lobby_slot),
            reply.unregister,
        );
    }
    fn local_response(&mut self, error: i64, slots: ResponseSlots) {
        let response = sd::new_connection_response(self.comms, error, slots.send_to, slots.lobby);
        n(self).local_input(response, slots.origin).ok();
    }
    fn send_options(&mut self, slot: u8) {
        net::global()
            .local_input(super::mrecord::new_full_options(&self.owner().expect("live session owner").shared()), slot)
            .ok();
    }
    fn new_record(&mut self, message_type: u8, values: &[i64]) -> u64 {
        let fields: Vec<_> = values.iter().copied().map(super::mrecord::EeGamecppMrValue::integer).collect();
        super::mrecord::new_record(message_type, &fields) as u64
    }
    fn ping_stat(&mut self, slot: u8, quality: f32) {
        session_objs::send_ping_stat(
            self.comms,
            i64::from(slot),
            quality,
            &self.owner().expect("live session owner").shared(),
        );
    }
    fn slot_info(&mut self, player: u8, send_to: u8) {
        let message = if send_to == SS_SLOT_SERVER as u8 {
            sd::new_slot_info(self.comms, player, send_to, sd::local_address(self.protocol))
        } else {
            let address = WStr::new();
            if send_to != SS_SLOT_NONE as u8 {
                sd::client_address(self.comms, send_to, address.0);
            }
            sd::new_slot_info(self.comms, player, send_to, address.0)
        };
        net::global().local_input(message, SS_SLOT_NONE as u8).ok();
    }
    fn physics_tick(&mut self, values: [u32; 5]) -> u64 {
        crate::lle::nemsg::make_fixed(NEMessageID::kNetMessagePhysicsTick as u8, &values) as u64
    }
    fn check_response(&mut self, id: u32) {
        let response =
            crate::lle::nemsg::make_fixed(NEMessageID::kNetMessagePlayerConnectionCheckResponse as u8, &[id]);
        n(self).local_input(response, 0xff).ok();
    }

    fn message_type(&mut self, m: u64) -> u8 {
        crate::lle::nemsg::message_type(m as P)
    }
    fn origin(&mut self, m: u64) -> u8 {
        crate::lle::nemsg::originating_slot(m as P)
    }
    fn destination(&mut self, m: u64) -> u8 {
        crate::lle::nemsg::for_specific_slot(m as P)
    }
    fn value(&mut self, m: u64, index: u32) -> usize {
        crate::lle::netrecord::value(m as usize, index)
    }
    fn input_count(&mut self, m: u64) -> usize {
        crate::lle::netrecord::input_count(m as usize)
    }
    fn input(&mut self, m: u64, index: usize) -> u64 {
        let mut input = 0;
        if crate::lle::netrecord::player_input(m as usize, index as u32, &mut input) != 0 {
            return 0;
        }
        input as u64
    }
    fn retain(&mut self, m: u64) {
        crate::lle::nemsg::reference(m as usize);
    }
    fn release(&mut self, m: u64) {
        crate::lle::nemsg::release(m as P);
    }
    fn execute(&mut self, m: u64, sim_world: &mut ee_sim::World) {
        let _scope = crate::sim_world::WorldScope::read_guard();
        let Some(owner) = self.owner() else { return };
        if let Some(shared) = self.message_world(&owner.shared()) {
            crate::lle::nemsg::execute(owner, m as P, &shared, sim_world);
        }
    }
    fn queue(&mut self, m: u64) {
        crate::rts::physics::server_queue_push(
            self.owner().expect("live session owner").physics().worker(),
            m as usize,
        );
    }
    fn log_response(&mut self, m: u64) {
        if let Some(s) = n(self).server {
            s.log_response(m as usize).ok();
        }
    }
    fn broadcast(&mut self, m: u64) {
        crate::lle::nemsg::set_originating_slot(m as usize, session_objs::SLOT_SERVER);
        if let Some(s) = n(self).server {
            s.broadcast_message(m as usize).ok();
        }
    }
    fn send_all(&mut self, m: u64) {
        crate::lle::nemsg::set_originating_slot(m as usize, session_objs::SLOT_SERVER);
        if let Some(s) = n(self).server {
            super::net::lag_status(s, m as usize);
        } else {
            crate::lle::nemsg::release(m as P);
        }
    }
    fn set_fast_id(&mut self, m: u64, id: u8) {
        super::mrecord::set_fast_id(m as P, id);
    }
    fn is_game(&mut self, m: u64) -> bool {
        m != 0 && crate::lle::nemsg::is_game(m as usize)
    }
    fn local_input(&mut self, m: u64, slot: u8) {
        n(self).local_input(m as P, slot).ok();
    }
    fn take_request(&mut self, m: u64, sim_world: &ee_sim::World) {
        session_objs::take_connection_request(self.comms, m as P, sim_world);
    }

    fn player(&mut self, index: usize) -> Option<PlayerHandle> {
        let shared = self.owner().expect("live session owner").shared();
        PlayerHandle::from_raw(crate::gamecpp::records::player_at(&shared, index))
    }
    fn player_by_slot(&mut self, slot: i64, sim_world: &ee_sim::World) -> Option<PlayerHandle> {
        PlayerHandle::from_raw(super::message::player_by_slot(slot, sim_world))
    }
    fn human(&mut self, player: PlayerHandle, sim_world: &ee_sim::World) -> bool {
        let _world = super::WorldReadGuard::acquire();
        crate::gamecpp::records::player_is_human(player, sim_world)
    }
    fn player_slot(&mut self, player: PlayerHandle, sim_world: &ee_sim::World) -> u8 {
        super::records::player_rts(player, sim_world).mSlot
    }
    fn has_human(&mut self, player: PlayerHandle, sim_world: &ee_sim::World) -> bool {
        !super::records::with_player(player, |p| p.objects.mHumanPlayer, sim_world).is_null()
    }
    fn player_id(&mut self, player: PlayerHandle, sim_world: &ee_sim::World) -> u32 {
        super::records::player_rts(player, sim_world).mPlayerID
    }
    fn set_slot(&mut self, player: PlayerHandle, slot: u8, sim_world: &mut ee_sim::World) {
        let _world = super::WorldReadGuard::acquire();
        super::records::with_player_mut(player, |p| p.rts.mSlot = slot, sim_world);
    }
    fn set_firewall(&mut self, player: PlayerHandle, behind: bool, sim_world: &mut ee_sim::World) {
        let _world = super::WorldReadGuard::acquire();
        super::records::with_player_mut(player, |p| p.fields.mBehindFirewall = behind, sim_world);
    }
    fn set_player_name(&mut self, player: PlayerHandle, m: u64, sim_world: &mut ee_sim::World) {
        let _world = super::WorldReadGuard::acquire();
        // the player's own text (a `WideText`, not a `UWideString` handle: writing it as one broke its buffer, freed
        // with the world after a network game)
        let bytes = super::mrecord::string(m as P);
        super::records::with_player_mut(player, |p| p.names.mHumanName.assign_bytes(&bytes), sim_world);
    }
    fn reconnect(&mut self, index: usize, slot: u8, sim_world: &mut ee_sim::World) {
        let _world = super::WorldReadGuard::acquire();
        super::records::with_player_mut(
            crate::gamecpp::records::player_at(&self.owner().expect("live session owner").shared(), index),
            |p| p.rts.mSlot = slot,
            sim_world,
        );
    }
    fn remove_player(&mut self, index: u32, sim_world: &mut ee_sim::World) {
        use ee_sim::units::player_diplomacy::Departure;
        let _scope = crate::sim_world::WorldScope::read_guard();
        let Some(owner) = self.owner() else { return };
        // Unregistering a peer can retire this transport before we get here.
        let Some(_session) = self.message_world(&owner.shared()) else { return };
        if Departure::disconnect_in(sim_world, index) {
            super::world::mark_options_out(index, sim_world);
        }
    }
    fn execute_selection(&mut self, m: u64, sim_world: &mut ee_sim::World) {
        let _scope = crate::sim_world::WorldScope::read_guard();
        let Some(owner) = self.owner() else { return };
        let Some(shared) = self.message_world(&owner.shared()) else { return };
        let cur = crate::gamecpp::map::local_player(sim_world);
        ee_sim::units::player_body::LocalSelection::Server(cur as u64).execute(
            &mut ee_sim::units::group_host::GameGroups::for_owner(owner),
            |sim_world| crate::lle::nemsg::execute(owner, m as usize, &shared, sim_world),
            sim_world,
        );
    }

    fn set_ct(&mut self, tick: u32) {
        net::global().set_current_ct(tick);
    }
    fn set_cts_in_physics(&mut self, tick: u32) {
        net::global().set(EeNetCommsField::CtsProcessed, tick);
    }
    fn increment_cts(&mut self) {
        net::global().increment_cts();
    }
    fn set_mp_session(&mut self, active: bool) {
        net::global().set(EeNetCommsField::IsMultiplayerSession, active as u32);
    }
    fn set_humans(&mut self, count: u8) {
        n(self).set(EeNetCommsField::NumHumanPlayers, u32::from(count));
    }
    fn set_pt(&mut self, tick: u32) {
        if let Some(c) = n(self).client {
            c.set_current_physics_tick(tick).ok();
        }
    }
    fn register(&mut self, slot: u8) {
        if let Some(s) = n(self).server {
            s.register_slot(slot).ok();
        }
    }
    fn unregister(&mut self, slot: u8) {
        if let Some(s) = n(self).server {
            s.unregister_slot(slot).ok();
        }
    }
    fn clear_slots(&mut self) {
        session_objs::with_seats(self.comms, |seats| seats.clear_slots());
    }
    fn insert_slot(&mut self, lobby: u8, slot: u8) {
        session_objs::with_seats(self.comms, |seats| seats.insert(lobby, slot));
    }
    fn erase_slot(&mut self, lobby: u8) {
        session_objs::with_seats(self.comms, |seats| seats.erase(lobby));
    }
    fn abort_transfer(&mut self, id: u32) {
        if let Some(s) = n(self).server {
            s.abort_xfer(id).ok();
        }
    }
    fn remove_in_progress(&mut self, slot: u8, booted: bool, exiting: bool) {
        if let Some(s) = n(self).server {
            s.remove_player_from_game_in_progress(slot, booted, false, exiting).ok();
        }
    }
    fn transfer_game_file(&mut self, load_type: u32, slot: i64, sim_world: &ee_sim::World) {
        xfer_game_file(self, load_type, slot, sim_world);
    }
    fn start_game(&mut self) {
        if let Some(s) = n(self).server {
            s.set_event(sv::EeNetSvEvent::StartGame).ok();
        }
    }
    fn pause_game(&mut self) {
        if let Some(s) = n(self).server {
            s.pause_game(true).ok();
        }
    }
    fn become_client(&mut self) {
        let Some(world_cell) = self.owner() else { return };
        // the host removed: the server deleted, a client in its place
        let host = net::global();
        host.sv_set(EeNetSvSet::Ping, 0);
        // ResetXfer: protocol 0's reset of the published server's transfer
        if let Some(s) = host.server {
            // (a freed server has no transfer to reset)
            s.reset_xfer().ok();
        }
        if let Some(s) = n(self).server {
            s.unregister_slot(SS_SLOT_SERVER as u8).ok();
            s.register_slot(SS_SLOT_SERVER as u8).ok();
        }
        if net::present() {
            super::comm_delete(false);
            super::entry_new_client(world_cell);
            if let Some(c) = net::global().client {
                c.start_threads().ok();
            }
        }
    }
    fn set_lowest_cts(&mut self, tick: u32) {
        if let Some(s) = net::global().server {
            s.set_message_manager_lowest_cts(tick).ok();
        }
    }
    fn disconnect(&mut self) {
        if let Some(c) = n(self).client {
            c.disconnect().ok();
        }
    }
    fn set_local_out(&mut self, out: bool) {
        let owner = self.owner().expect("live session owner");
        owner.shared().local_player_out.store(out, std::sync::atomic::Ordering::Release);
    }
    fn sleep(&mut self, ms: u32) {
        ee_base::plat_core::time::sleep(ms);
    }
    fn load_protocol(&mut self) {
        protocol_0(&mut self.protocol);
    }
    fn prepare_start(&mut self, m: u64, sim_world: &mut ee_sim::World) {
        // the offset start time, the physics' draw, the protocol's status
        let mut protocol: P = 0;
        // gWorld.mStartTime = the start message's first member
        let start = crate::lle::netrecord::value(m as usize, 0) as u32;
        crate::gamecpp::records::with_world_fields_mut(&self.owner().expect("live session owner").shared(), |r| {
            r.mStartTime = start as i32
        });
        if let Some(owner) = self.owner() {
            self.start_draw(owner, sim_world);
        }
        protocol_0(&mut protocol);
        ee_net::net::ffi_protocol::pr_status(protocol);
    }
    fn resume_graphics(&mut self) {
        super::gfx_resume_pause(true);
        while crate::rts::graphics::is_paused() {
            ee_base::plat_core::time::sleep(1);
        }
    }
    fn start_physics(&mut self, sim_world: &mut ee_sim::World) {
        let owner = self.owner().expect("live session owner");
        let physics = owner.physics();
        super::msg_direct::physics_post(owner, 0x404);
        while !physics.worker().rts.timer_running() {
            ee_base::plat_core::time::sleep(1);
        }
        super::msg_direct::main_form_set_ui_state(0, sim_world);
    }

    fn lobby_player(&mut self, slot: i64) {
        super::msg_direct::ui_lobby_update_player(slot, 8);
    }
    fn post_remove(&mut self, slot: u8, exiting: bool, sim_world: &mut ee_sim::World) {
        post(super::app_direct::remove_player_action(slot, exiting), sim_world);
    }
    fn post_boot(&mut self, text: i32, sim_world: &mut ee_sim::World) {
        post(super::app_direct::boot_client_action(text), sim_world);
    }
    fn post_migration(&mut self, sim_world: &mut ee_sim::World) {
        post(super::app_direct::server_migration_action(), sim_world);
    }
    fn post_pause(&mut self) {
        if let Some(event) = sd::new_screen_event(crate::hud::main_game::EE_SCREENS_MG_PAUSE) {
            super::msg_direct::ui_post_event(event);
            crate::ui_runtime::game_event::release(event);
        }
    }
    fn display(&mut self, text: i64, cancel: bool, flag: bool) {
        display(text, cancel, flag);
    }
    fn chat_player(&mut self, text_id: i64, player: Option<PlayerHandle>, sim_world: &ee_sim::World) {
        // Format the lobby line using the player's name.
        let (text, format, name) = (WStr::new(), WStr::new(), WStr::new());
        wstr::resource(format.0, text_id);
        sd::sprintf(
            text.0,
            &wstr::bytes(format.0),
            &[Arg::Text(&super::player_name(PlayerHandle::opt_raw(player), sim_world))],
        );
        wstr::resource(name.0, SS_IDS_MSG_GAME);
        wstr::add_chat_game_line(text.0, name.0);
    }
    fn chat_text(&mut self, text_id: i64) {
        let text = WStr::new();
        wstr::resource(text.0, text_id);
        wstr::add_chat(text.0);
    }
    fn close_form(&mut self) {
        super::msg_direct::ui_close_form();
    }
    fn open_form(&mut self, id: i64, sim_world: &mut ee_sim::World) {
        sd::ui_open_form(id, sim_world);
    }
    fn push_form(&mut self, id: i64, sim_world: &mut ee_sim::World) {
        sd::push_form(id, sim_world);
    }
    fn cancel_game(&mut self) {
        sd::ui_cancel_game();
    }
    fn lobby_form(&mut self) {
        sd::ui_lobby_form();
    }
    fn host_migrated(&mut self) {
        sd::ui_host_migrated();
    }
    fn transfer_progress(&mut self, slot: i64, percent: i64) {
        sd::ui_transfer(slot, percent);
    }
    fn connect_status(&mut self, connected: bool) {
        sd::lobby_connect_status(connected);
    }
    fn retry(&mut self, text: i64) {
        // the connecting box with the retries ("%s Retry: %ld times")
        let format = WStr::new();
        wstr::resource(format.0, text);
        // (no live client: no tries made)
        let tries = n(self).client.and_then(|c| c.num_connection_trys()).unwrap_or(0);
        let mut line = wstr::bytes(format.0);
        line.extend_from_slice(format!(" Retry: {} times", tries as i32).as_bytes());
        sd::display_message(&line, false, false);
    }
    fn leave(&mut self, text_id: i64, how: Leave, message: u64, sim_world: &mut ee_sim::World) {
        // back to the game list, the reason shown (with the host's version and ours) or the boot posted, then
        // disconnected
        let (text, format) = (WStr::new(), WStr::new());
        if how == Leave::Boot {
            post(super::app_direct::boot_client_action(text_id as i32), sim_world);
        } else if how != Leave::Quiet {
            super::msg_direct::ui_close_form();
            wstr::resource(format.0, text_id);
            let versions = how == Leave::Versions;
            if versions {
                let host = crate::lle::netrecord::string(message as P, 4);
                let ours = &session_objs::build_identity(self.comms).version;
                sd::sprintf(text.0, &wstr::bytes(format.0), &[Arg::Text(&host), Arg::Text(ours)]);
            }
            let shown = if versions { text.0 } else { format.0 };
            sd::display_message(&wstr::bytes(shown), false, true);
        }
        if let Some(c) = n(self).client {
            c.disconnect().ok();
        }
    }
    fn play_server_sound(&mut self, out_of_sync: bool) {
        sd::play_server_sound(out_of_sync);
    }
    fn load_sound(&mut self, out_of_sync: bool) {
        sd::load_session_sound(out_of_sync);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_player_copies_own_their_names_and_keep_typed_fields() {
        let frame = session_objs::Frame::new(session_objs::SessionId::from_raw(usize::MAX).unwrap(), true);
        let mut player = frame.default_player();
        player.name = b"Player".to_vec();
        player.fields.mTeam = 3;
        player.fields.mPing = 0.25;
        player.fields.mLoadedType = -1;
        player.fields.mIsReady = true;
        player.fields.mEngine = 3;
        let other = player.clone();
        player.name.clear();
        player.fields.mTeam = 0;
        assert!(frame.same_name(&other.name, b"Player", false));
        assert!(!frame.same_name(&player.name, &other.name, false));
        assert_eq!(other.fields.mTeam, 3);
        assert_eq!(other.fields.mPing, 0.25);
        assert_eq!(other.fields.mLoadedType, -1);
        assert!(other.fields.mIsReady);
        assert_eq!(other.fields.mEngine, 3);
    }
}
