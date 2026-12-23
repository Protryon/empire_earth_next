//! A lobby game's network session as the game's options and players (docs/progress/lobby-protocol-plan.md P5; the
//! one launch of Internet, LAN and Direct Connect games since docs/progress/lan-on-lobby-protocol-plan.md L5): the
//! lobby service's [`Staging`] mapped the way the old LAN lobby mapped its staging room (its `fill_game_options`,
//! `fill_players` and `slot_to_player`). The settings hold the staging screen's indexes (a missing one is the
//! screen's default); [`session`] writes the game's options and players from them and makes the network objects.
//!
//! Carried: the options, the player slots (humans with their colour and team, computers with their team), and the
//! observers: an observer slot's player is a game player of type 2 after the room's eight (the game makes them a
//! player who sees all, with no team; the host's server seats them by name as the humans). A scenario or saved game:
//! the room's file (shared by the host, fetched by every other player's service before the launch) is written where
//! the game loads it (`lobby_launch`), and its name is the game's map type, with each player's loaded type set
//! (`Options::file_name`). The host picks the file in the staging room (`game_files`: the list, and a saved game's
//! seats as the original's `EELobbySetupSavedGame` set them, so room slot `i` is the saved game's player `i`).
//!
//! port: a computer slot's AI and own difficulty go to its game player (`mEngine`, `mComputerDifficulty`), and the
//! room's Lock Difficulty to the game's options (`mLockDifficulty`).
//!
//! Not carried, as the game has nowhere to put them:
//! - civilizations: a game player record (`EEGameOptionsPlayer`) has no civilization; the game's own civilization
//!   choice at the start (custom civilizations allowed or not) stands, as on the LAN.

use std::io::{self, Write};
use std::path::Path;

use ee_lobby_api::{GameMode, Id, SlotKind, Staging};

use crate::iced_ui::lobby_staging::GameSettings as ScreenSettings;

/// The game's player slots (`EEGameOptions::mPlayers`) and the staging room's player slots.
pub const GAME_PLAYERS: usize = 16;
pub const ROOM_PLAYERS: usize = ee_net::lobby::seats::ROOM_PLAYERS;

/// The game's options (`EEGameOptions`' fields the lobby sets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// 0 a new (random map) game, 1 a scenario, 2 a saved game.
    pub load_type: u32,
    /// `None`: out of range, the defaults' kept.
    pub map_size: Option<u32>,
    /// The random map generator's index.
    pub map_type: u32,
    pub resources: u32,
    pub epoch_start: i32,
    pub epoch_end: i32,
    pub variant: u32,
    pub difficulty: u32,
    /// `None`: out of range, the defaults' kept.
    pub speed: Option<u32>,
    pub unit_limit: u32,
    pub wonders: u32,
    pub reveal_map: bool,
    pub custom_civs: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub victory: bool,
    /// port: Lock Difficulty (the host alone changes a computer in the game, and not under the lock)
    pub lock_difficulty: bool,
    /// A scenario's or saved game's file name (the game's map type then, as the LAN's `OptionMapTypeName`); `None`:
    /// a random map, from `map_type`'s generator.
    pub file_name: Option<String>,
}

/// A game player (`EEGameOptionsPlayer`) as the lobby fills it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// `mType`: 0 a computer, 1 a human, 2 an observer, 4 none (open, closed, past the room's slots).
    pub kind: u32,
    pub name: String,
    /// A human's colour (the others keep the default).
    pub color: Option<u32>,
    /// The team and starting citizens of a human or computer (`None` citizens: the game's default).
    pub team: Option<u32>,
    pub is_local: bool,
    /// port: a computer's AI (the lobby's engine choice) and own difficulty (None: the game's).
    pub engine: u32,
    pub computer_difficulty: Option<u8>,
}

impl Player {
    fn none() -> Self {
        Self {
            kind: 4,
            name: String::new(),
            color: None,
            team: None,
            is_local: false,
            engine: 0,
            computer_difficulty: None,
        }
    }

    /// Whether the player is a person who connects (a human or an observer).
    pub fn connects(&self) -> bool {
        matches!(self.kind, 1 | 2)
    }
}

/// The session: the options, the sixteen players, who this player is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub options: Options,
    pub players: Vec<Player>,
    /// This player's name (the connection request's; the host's matches its player's by it).
    pub name: String,
    /// The humans and observers who must be connected before the host starts.
    pub humans: usize,
}

/// The game's options from the staging room's settings (`fill_game_options`' mapping of the room options).
pub fn options(settings: &ee_lobby_api::GameSettings) -> Options {
    let d = ScreenSettings::default();
    let index = |value: Option<u16>, default: usize| value.map_or(default as u32, u32::from);
    let flag = |name: &str, default: bool| settings.flags.get(name).copied().unwrap_or(default);
    let size = index(settings.map_size, d.map_size_idx);
    let speed = index(settings.speed, d.game_speed_idx);
    let file_name = match settings.mode {
        Some(GameMode::Scenario | GameMode::SavedGame) if settings.file.is_some() => settings.file_name.clone(),
        _ => None,
    };
    Options {
        // the room's game type 0 random map, 1 saved game, 2 scenario -> the load type 0, 2, 1
        load_type: match settings.mode {
            None | Some(GameMode::RandomMap) => 0,
            Some(GameMode::SavedGame) => 2,
            Some(GameMode::Scenario) => 1,
        },
        map_size: (size <= 5).then_some(size),
        map_type: index(settings.map_type, d.map_type_idx),
        resources: index(settings.resources, d.resources_idx),
        epoch_start: index(settings.start_epoch, d.starting_epoch_idx) as i32,
        epoch_end: index(settings.end_epoch, d.ending_epoch_idx) as i32,
        // the room's variant counts from 0, the game's from 1
        variant: index(settings.variant, d.variant_idx) + 1,
        difficulty: index(settings.difficulty, d.difficulty_idx),
        speed: (speed <= 3).then_some(speed),
        unit_limit: settings.unit_limit.map_or(d.unit_limit, u32::from),
        wonders: index(settings.wonders, d.wonders_idx),
        reveal_map: flag("reveal_map", d.reveal_map),
        custom_civs: flag("custom_civs_allowed", d.custom_civs_allowed),
        lock_teams: flag("lock_teams", d.lock_teams),
        lock_speed: flag("lock_speed", d.lock_speed),
        victory: flag("victory_allowed", d.victory_allowed),
        lock_difficulty: flag("lock_difficulty", false),
        file_name,
    }
}

/// The data folder a file of load type `load_type` is loaded from (`None`: a random map has no file).
pub fn file_folder(load_type: u32) -> Option<&'static str> {
    match load_type {
        1 => Some("Scenarios"),
        2 => Some("Saved Games"),
        _ => None,
    }
}

/// `name` when it is a plain file name on every system, and not a hidden one: a host's file name is written as is.
pub fn safe_file_name(name: &str) -> Option<&str> {
    let plain = ee_base::fs::is_plain_file_name(name.as_bytes()) && !name.starts_with('.') && name.trim() == name;
    plain.then_some(name)
}

/// Writes the host's file `name` into `directory`. A different file the player has under that name is kept under a free
/// one, which is returned: `Island.scn` as `Island (2).scn`. The player's file has a whole copy under one of the two
/// names at every moment, whatever fails.
pub fn write_shared_file(directory: &Path, name: &str, bytes: &[u8]) -> io::Result<Option<String>> {
    let path = directory.join(name);
    let own = match std::fs::read(&path) {
        // (the host's own file too: it shared it from there)
        Ok(held) if held == bytes => return Ok(None),
        Ok(held) => Some(held),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    std::fs::create_dir_all(directory)?;
    let unfinished = directory.join(format!("{name}.tmp"));
    let written = std::fs::write(&unfinished, bytes).and_then(|()| {
        let kept = own.map(|own| keep_own(directory, name, &own)).transpose()?;
        std::fs::rename(&unfinished, &path)?;
        Ok(kept)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&unfinished);
    }
    written
}

/// The player's file `name` of these contents copied to the first free name. Only a file made here is ever written.
fn keep_own(directory: &Path, name: &str, own: &[u8]) -> io::Result<String> {
    let changed = std::fs::metadata(directory.join(name)).and_then(|meta| meta.modified());
    for n in 2..10_000 {
        let free = numbered_name(name, n);
        let path = directory.join(&free);
        let mut file = match std::fs::File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = file.write_all(own).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        if let Ok(changed) = changed {
            let _ = file.set_modified(changed); // the lists of files show it
        }
        return Ok(free);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// `Island.scn` as `Island (2).scn`: a plain file name when `name` is one, so a long name loses its end.
fn numbered_name(name: &str, n: u32) -> String {
    let (stem, extension) = name.rfind('.').map_or((name, ""), |dot| name.split_at(dot));
    let mut stem = stem.to_owned();
    loop {
        let numbered = format!("{stem} ({n}){extension}");
        if ee_base::fs::is_plain_file_name(numbered.as_bytes()) || stem.pop().is_none() {
            return numbered;
        }
    }
}

/// The session of `staging` for the account `me` (`None`: `me` is not seated). The room's player slots in index
/// order become the game's players 0..8 (`slot_to_player`), the host's first: the game's server seats the host
/// from player 0 and the clients from player 1, by name. The observers follow, from player 8, in slot order.
pub fn plan(staging: &Staging, me: &Id) -> Option<Plan> {
    let mut seats: Vec<_> = staging.slots.iter().filter(|slot| slot.kind != SlotKind::Observer).collect();
    seats.sort_by_key(|slot| slot.index);
    seats.truncate(ROOM_PLAYERS);
    let host = &staging.game.host.id;
    if let Some(at) = seats.iter().position(|slot| slot.user.as_ref().is_some_and(|user| &user.id == host)) {
        seats.swap(0, at);
    }
    let mut observers: Vec<_> =
        staging.slots.iter().filter(|slot| slot.kind == SlotKind::Observer && slot.user.is_some()).collect();
    observers.sort_by_key(|slot| slot.index);
    observers.truncate(GAME_PLAYERS - ROOM_PLAYERS);
    let mut players: Vec<Player> = seats
        .iter()
        .map(|slot| match (slot.kind, &slot.user) {
            (SlotKind::Computer, _) => Player {
                kind: 0,
                team: Some(u32::from(slot.team)),
                engine: slot.computer_engine.map_or(0, u32::from),
                computer_difficulty: slot.computer_difficulty,
                ..Player::none()
            },
            (SlotKind::Human, Some(user)) => Player {
                kind: 1,
                name: user.name.clone(),
                color: Some(u32::from(slot.color.unwrap_or(slot.index))),
                team: Some(u32::from(slot.team)),
                is_local: &user.id == me,
                ..Player::none()
            },
            _ => Player::none(),
        })
        .collect();
    players.resize(ROOM_PLAYERS, Player::none());
    // an observer: no colour, team or citizens (the game gives them its own colour and team 0)
    players.extend(observers.iter().filter_map(|slot| slot.user.as_ref()).map(|user| Player {
        kind: 2,
        name: user.name.clone(),
        is_local: &user.id == me,
        ..Player::none()
    }));
    players.resize(GAME_PLAYERS, Player::none());
    let name = players.iter().find(|player| player.is_local).map(|player| player.name.clone())?;
    let humans = players.iter().filter(|player| player.connects()).count();
    Some(Plan { options: options(&staging.settings), players, name, humans })
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;

/// A joining player's start of loading may arrive before its own launch has hidden the lobby: the splash is posted
/// then, once the lobby is hidden ([`finish_join_loading`]), so the game form does not open under the lobby.
#[derive(Debug, PartialEq, Eq)]
enum JoinLoad {
    Idle,
    Connecting,
    Pending,
}

impl JoinLoad {
    fn defer(&mut self) -> bool {
        if *self == Self::Idle {
            return false;
        }
        *self = Self::Pending;
        true
    }

    fn finish(&mut self) -> bool {
        std::mem::replace(self, Self::Idle) == Self::Pending
    }
}

fn join_load() -> std::sync::MutexGuard<'static, JoinLoad> {
    static LOAD: std::sync::Mutex<JoinLoad> = std::sync::Mutex::new(JoinLoad::Idle);
    LOAD.lock().unwrap_or_else(|e| e.into_inner())
}

/// The start of loading arrived: true when it waits for the lobby to hide (a client still connecting).
pub(crate) fn defer_join_loading() -> bool {
    join_load().defer()
}

/// The lobby is hidden: a start of loading that waited is posted now.
#[cfg(not(test))]
pub(crate) fn finish_join_loading() {
    if join_load().finish() {
        crate::ui_runtime::ui_objects::ui_post_start_loading();
    }
}

/// The session made on the game's UI thread, over the relay `relay_host::install` chose for the next session (an
/// Internet game) or `tokio_host`'s LAN sockets (a LAN or Direct Connect game).
#[cfg(not(test))]
pub(crate) mod session {
    use super::{join_load, JoinLoad, Options, Plan, Player};
    use crate::gamecpp::global_objects as gobj;
    use crate::gamecpp::records::{edit_options_player, lobby_options_ptr, options_player};
    use crate::ui_host::game_cpp::{Cpp, Ffi};
    use ee_net::net::ffi_server::{EeNetSvGet, EeNetSvSet};

    /// The game's player name (the account's, or the LAN name).
    fn set_player_name(name: &str) {
        crate::gamecpp::wstr::assign(gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_PLAYER_NAME, name.as_bytes());
    }

    /// The default network adapter for the session's sockets.
    fn default_adapter() {
        gobj::with_settings_mut(|settings| settings.mNetworkAdapter = 0);
    }

    /// Any network object deleted (a new one is made for the session).
    fn delete_communications() {
        if crate::gamecpp::net::present() {
            Ffi.delete_communications();
            // a cancelled connection cannot start loading on a later launch
            *join_load() = JoinLoad::Idle;
            crate::gamecpp::session_objs::clear_communications();
        }
    }

    /// The lobby options written from the defaults, multiplayer, no cheats: `fill` runs under the write lock.
    fn write_options(fill: impl FnOnce(), sim_world: &ee_sim::World) {
        let lock = &crate::gamecpp::records::user_interface().owner.lobby_lock;
        lock.write_lock();
        let defaults = gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_OPTIONS;
        crate::gamecpp::options::assign(
            crate::gamecpp::records::user_interface().owner,
            lobby_options_ptr(&sim_world.shared),
            defaults,
            sim_world,
        );
        crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |options| {
            options.mIsMultiplayer = true;
            options.mCheatCodes = false;
        });
        fill();
        lock.write_unlock();
    }

    fn fill_options(o: &Options, sim_world: &ee_sim::World) {
        crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |options| {
            options.mLoadType = o.load_type;
            if let Some(size) = o.map_size {
                options.mMapSize = size;
            }
        });
        // a game file's name is the map type, else a random map generator's
        let map_type = lobby_options_ptr(&sim_world.shared) + gobj::OPT_MAP_TYPE;
        match &o.file_name {
            Some(name) => crate::gamecpp::wstr::assign(map_type, name.as_bytes()),
            None => {
                let name = crate::ui_runtime::ui_objects::map_generators().text(o.map_type, false);
                crate::gamecpp::preferences::set_text(map_type, true, name.as_bytes());
            }
        }
        crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |options| {
            options.mResources = o.resources;
            options.mEpochStart = o.epoch_start;
            options.mEpochEnd = o.epoch_end;
            options.mVariant = o.variant;
            options.mDifficulty = o.difficulty;
            if let Some(speed) = o.speed {
                options.mGameSpeed = speed;
            }
            options.mUnitLimit = o.unit_limit;
            options.mWondersForVictory = o.wonders;
            options.mRevealMap = o.reveal_map;
            options.mAllowCustomCivs = o.custom_civs;
            options.mLockTeams = o.lock_teams;
            options.mLockSpeed = o.lock_speed;
            options.mVictory = o.victory;
            options.mLockDifficulty = o.lock_difficulty;
        });
    }

    /// Each player written to its slot of the options. With a game file each player's loaded type is its type.
    fn fill_players(players: &[Player], file: bool, sim_world: &ee_sim::World) {
        let citizens = crate::gamecpp::session_objs::citizens_default();
        for (index, player) in players.iter().enumerate() {
            let slot = gobj::opt_slot(lobby_options_ptr(&sim_world.shared), index as u32);
            edit_options_player(slot, |fields| {
                *fields = crate::app::game_options::player_default();
                fields.mType = player.kind;
                if player.kind != 4 {
                    fields.mIsReady = false;
                    fields.mB36 = false;
                    if let Some(color) = player.color {
                        fields.mColor = color;
                    }
                    if let Some(team) = player.team {
                        fields.mTeam = team;
                        fields.mStartingCitizens = citizens;
                    }
                }
                if player.kind == 0 {
                    fields.mEngine = player.engine;
                    fields.mComputerDifficulty = player.computer_difficulty;
                }
                fields.mSlot = index as u32;
                fields.mIsLocal = player.is_local;
                if file {
                    fields.mLoadedType = player.kind as i32;
                }
            });
            crate::gamecpp::wstr::assign(gobj::opt_player_name(slot), player.name.as_bytes());
        }
    }

    /// A connection request (`kMessageConnectionRequest`) from `name`; the request owns one message reference
    /// until the network takes it.
    struct Request(usize);

    impl Request {
        fn new(name: &str) -> Self {
            Self(crate::gamecpp::server_direct::connection_request(false, name.as_bytes()))
        }

        fn into_message(mut self) -> usize {
            std::mem::take(&mut self.0)
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            if self.0 != 0 {
                crate::lle::nemsg::release(self.0);
            }
        }
    }

    /// The host's game: the server (over the relay, or listening on the LAN game ports), the options and players
    /// from the plan, then the host's own connection request. False when the server was not published.
    ///
    /// The options and players are filled before the server's threads start: a client connects as soon as the
    /// launch reaches it, and one seated into the defaults would lose its ready mark to `fill_players` (the host
    /// then waits for a player who is already connected). The host's own connection request is sent after this edit,
    /// so on the LAN a client can be seated before the host.
    pub(crate) fn host_game(
        plan: &Plan,
        sim_world: &ee_sim::World,
        world_cell: &'static crate::sim_world::WorldCell,
    ) -> bool {
        set_player_name(&plan.name);
        default_adapter();
        delete_communications();
        let network = ee_net::net::ffi_server::NetworkGame { announce: false, adapter: 0 };
        crate::gamecpp::session_objs::server_new(b"TestGame", Some(network), 0, 0, world_cell);
        write_options(
            || {
                fill_options(&plan.options, sim_world);
                fill_players(&plan.players, plan.options.file_name.is_some(), sim_world);
            },
            sim_world,
        );
        let net = crate::gamecpp::net::global();
        if let Some(server) = &net.server {
            server.start_threads().ok();
        }
        if net.sv_get(EeNetSvGet::GameWasPublished) == 0 {
            delete_communications();
            return false;
        }
        net.local_input(Request::new(&plan.name).into_message(), 0xff).ok();
        // the clients' frames, held by the relay until now
        ee_net::net::relay_host::admit_peers();
        true
    }

    /// A client's game: connecting to `address` (over the relay any name is the host; on the LAN the host's
    /// address, on the game port with this slot's offset), then its connection request. False when the connect
    /// could not start.
    pub(crate) fn join_game(
        plan: &Plan,
        address: &str,
        sim_world: &ee_sim::World,
        world_cell: &'static crate::sim_world::WorldCell,
    ) -> bool {
        set_player_name(&plan.name);
        default_adapter();
        delete_communications();
        Ffi.new_client(world_cell);
        let net = crate::gamecpp::net::global();
        let Some(client) = net.client else { return false };
        client.start_threads().ok();
        write_options(|| {}, sim_world);
        *join_load() = JoinLoad::Connecting;
        if client.connect_text(address.as_bytes(), b"EEService", b"").is_err() {
            return false;
        }
        let request = Request::new(&plan.name);
        client.send_start_connect_message(request.0).ok();
        let net = crate::gamecpp::net::global();
        if net.is_client() {
            net.local_input(request.into_message(), 0xff).ok();
        }
        true
    }

    /// The host's wait: every human player and observer connected (the server marks a seated player ready).
    pub(crate) fn all_connected(sim_world: &ee_sim::World) -> bool {
        let lock = &crate::gamecpp::records::user_interface().owner.lobby_lock;
        lock.read_lock();
        let all = (0..super::GAME_PLAYERS as u32).all(|index| {
            let player = options_player(gobj::opt_slot(lobby_options_ptr(&sim_world.shared), index));
            !matches!(player.mType, 1 | 2) || player.mIsReady
        });
        lock.read_unlock();
        all
    }

    /// Discards the session (a failed launch).
    pub(crate) fn abandon() {
        delete_communications();
    }

    /// The host's start (`EELobbyStartHostedGame`): the server closed to new players and loading, the humans
    /// counted, the start-loading message sent with a fresh random seed, the options kept as the last game's.
    pub(crate) fn start_hosted_game(sim_world: &ee_sim::World) {
        let lock = &crate::gamecpp::records::user_interface().owner.lobby_lock;
        lock.read_lock();
        let net = crate::gamecpp::net::global();
        if let Some(server) = &net.server {
            server.allow_new_players(false).ok();
        }
        net.sv_set(EeNetSvSet::GameState, 2);
        crate::editor::es_direct::server_set_load_responses(false);
        let humans = (0..super::GAME_PLAYERS as u32)
            .filter(|&index| {
                matches!(options_player(gobj::opt_slot(lobby_options_ptr(&sim_world.shared), index)).mType, 1 | 2)
            })
            .count() as u8;
        net.sv_set(EeNetSvSet::Ping, 0);
        crate::editor::es_direct::server_set_load_state(true);
        if let Some(server) = &net.server {
            server.allow_new_players(false).ok();
        }
        crate::native_runtime::seed_ui_random_from_clock();
        // `ProcessGuaranteedLocalUserInput(new EEMRecord(kMessageStartLoading, {humans, rand()}), 0xff)`
        let values = [i64::from(humans), i64::from(crate::native_runtime::ui_random())]
            .map(crate::gamecpp::mrecord::EeGamecppMrValue::integer);
        let id = ee_sim::message_ids::EEMessageID::kMessageStartLoading as u8;
        crate::editor::es_direct::guaranteed_local(crate::gamecpp::mrecord::new_record(id, &values));
        crate::gamecpp::preferences::set_last_lobby_options(sim_world);
        lock.read_unlock();
    }
}

#[cfg(test)]
mod join_load_tests {
    use super::JoinLoad;

    #[test]
    fn join_loading_posts_once_in_either_order() {
        let mut early = JoinLoad::Connecting;
        assert!(early.defer());
        assert!(early.finish());
        assert!(!early.finish());

        let mut late = JoinLoad::Connecting;
        assert!(!late.finish());
        assert!(!late.defer());
    }
}
