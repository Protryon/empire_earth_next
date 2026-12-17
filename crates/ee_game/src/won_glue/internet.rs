//! An Internet game's network session as the game's options and players (docs/progress/lobby-protocol-plan.md P5):
//! the lobby service's [`Staging`] mapped the way the LAN maps its WON staging room (`ee_won_lobby` eeglue.rs
//! `fill_game_options`, `fill_players`, `slot_to_player`). The settings hold the staging screen's indexes (as the
//! LAN's room options do; a missing one is the screen's default); the game's options and players are made from them
//! with the glue's ops ([`session`]).
//!
//! Not carried: a saved game's or scenario's file (only random maps start; the file transfer is the lobby's P4),
//! observers, a computer slot's own difficulty (the game has the one `Difficulty` option) and civilizations.

use ee_lobby_api::{GameMode, Id, SlotKind, Staging};

use crate::iced_ui::won_staging::GameSettings as ScreenSettings;

/// The game's player slots (`EEGameOptions::mPlayers`) and the staging room's player slots.
pub const GAME_PLAYERS: usize = 16;
pub const ROOM_PLAYERS: usize = 8;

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
}

impl Player {
    fn none() -> Self {
        Self { kind: 4, name: String::new(), color: None, team: None, is_local: false }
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
    }
}

/// The session of `staging` for the account `me` (`None`: `me` is not seated). The room's player slots in index
/// order become the game's players 0..8 (`slot_to_player`), the host's first: the game's server seats the host
/// from player 0 and the clients from player 1, by name.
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
            (SlotKind::Computer, _) => {
                Player { kind: 0, name: String::new(), color: None, team: Some(u32::from(slot.team)), is_local: false }
            }
            (SlotKind::Human, Some(user)) => Player {
                kind: 1,
                name: user.name.clone(),
                color: Some(u32::from(slot.color.unwrap_or(slot.index))),
                team: Some(u32::from(slot.team)),
                is_local: &user.id == me,
            },
            _ => Player::none(),
        })
        .collect();
    players.resize(ROOM_PLAYERS, Player::none());
    // an observer: no colour, team or citizens (the game gives them its own colour and team 0)
    players.extend(observers.iter().filter_map(|slot| slot.user.as_ref()).map(|user| Player {
        kind: 2,
        name: user.name.clone(),
        color: None,
        team: None,
        is_local: &user.id == me,
    }));
    players.resize(GAME_PLAYERS, Player::none());
    let name = players.iter().find(|player| player.is_local).map(|player| player.name.clone())?;
    let humans = players.iter().filter(|player| player.connects()).count();
    Some(Plan { options: options(&staging.settings), players, name, humans })
}

#[cfg(test)]
#[path = "internet_tests.rs"]
mod tests;

/// The session made with the glue's ops (the LAN's `host_game` / `join_game` statements, on the game's UI thread),
/// over the relay `relay_host::install` chose for the next session.
#[cfg(not(test))]
pub(crate) mod session {
    use super::{Options, Plan, Player};
    use crate::gamecpp::global_objects as gobj;
    use crate::gamecpp::records::{lobby_options_ptr, opt_player_mut};
    use crate::won_glue::{field, glue_host, host, lobby_host_me, lobby_player_record, Op, JOIN};

    /// One glue op: a record field's, else the host's.
    fn op(op: Op, a: isize, b: isize) -> isize {
        field(op, a, &glue_host).or_else(|| host(op, a, b, 0)).unwrap_or(0)
    }

    /// The game's player name (`SetPlayerNameFromClient`: the account's).
    fn set_player_name(name: &str) {
        crate::gamecpp::wstr::assign(gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_PLAYER_NAME, name.as_bytes());
    }

    /// Any network object deleted (a new one is made over the relay).
    fn delete_communications() {
        if op(Op::CommExists, 0, 0) != 0 {
            op(Op::CommDelete, 0, 0);
            op(Op::CommClear, 0, 0);
        }
    }

    /// `OptionsBegin`: the lobby options locked for writing, from the defaults, multiplayer, no cheats.
    fn options_begin() {
        for step in [Op::OptionsWriteLock, Op::OptionsCopyLobby, Op::OptionsSetMultiplayer, Op::OptionsClearCheats] {
            op(step, 0, 0);
        }
    }

    fn fill_options(o: &Options) {
        let set = |step: Op, value: isize| {
            op(step, value, 0);
        };
        set(Op::OptSetLoadType, o.load_type as isize);
        if let Some(size) = o.map_size {
            set(Op::OptSetMapSize, size as isize);
        }
        set(Op::OptionMapTypeGenerator, o.map_type as isize);
        set(Op::OptSetResources, o.resources as isize);
        set(Op::OptSetEpochStart, o.epoch_start as isize);
        set(Op::OptSetEpochEnd, o.epoch_end as isize);
        set(Op::OptSetVariant, o.variant as isize);
        set(Op::OptSetDifficulty, o.difficulty as isize);
        if let Some(speed) = o.speed {
            set(Op::OptSetGameSpeed, speed as isize);
        }
        set(Op::OptSetUnitLimit, o.unit_limit as isize);
        set(Op::OptSetWondersForVictory, o.wonders as isize);
        set(Op::OptSetRevealMap, o.reveal_map as isize);
        set(Op::OptSetAllowCustomCivs, o.custom_civs as isize);
        set(Op::OptSetLockTeams, o.lock_teams as isize);
        set(Op::OptSetLockSpeed, o.lock_speed as isize);
        set(Op::OptSetVictory, o.victory as isize);
    }

    /// `fill_players`: each player made in the glue's record and committed to its slot; the local one also copied
    /// to the host's own (`HostMe`).
    fn fill_players(players: &[Player]) {
        let citizens = crate::gamecpp::session_objs::citizens_default();
        for (index, player) in players.iter().enumerate() {
            op(Op::PlayerNew, 0, 0);
            let record = lobby_player_record() as usize;
            let fields = opt_player_mut(record);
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
            fields.mSlot = index as u32;
            fields.mIsLocal = player.is_local;
            if !player.name.is_empty() {
                crate::gamecpp::wstr::assign(gobj::opt_player_name(record), player.name.as_bytes());
            }
            if player.is_local {
                op(Op::PlayerCopyTo, lobby_host_me(), 0);
            }
            op(Op::PlayerCommit, index as isize, 0);
        }
    }

    /// EELobbyHostGame for an Internet game: the server (over the relay), the options and players from the plan,
    /// then the host's own connection request. False when the server was not published.
    ///
    /// The options and players are filled before the server's threads start: over the relay a client connects as
    /// soon as the launch reaches it, and one seated into the defaults would lose its ready mark to `fill_players`
    /// (the host then waits for a player who is already connected). The relay holds the clients until the host's
    /// own connection request is in ([`ee_net::net::relay_host::admit_peers`]): that request clears the server's
    /// seats, and a client seated before it is dropped at the start (an observer who cannot leave).
    pub(crate) fn host_game(plan: &Plan) -> bool {
        op(Op::HostMeNew, 0, 0);
        set_player_name(&plan.name);
        op(Op::SetNetworkAdapter, 0, 0);
        delete_communications();
        op(Op::ServerNew, 0, 0);
        options_begin();
        fill_options(&plan.options);
        fill_players(&plan.players);
        op(Op::OptionsEnd, 0, 0);
        op(Op::HostMeReady, 0, 0);
        op(Op::HostMeHuman, 0, 0);
        op(Op::ServerStartThreads, 0, 0);
        if op(Op::ServerPublished, 0, 0) == 0 {
            delete_communications();
            return false;
        }
        op(Op::HostRequest, 0, 0);
        // the server forgets every client's seat at the host's own request: the clients' frames, held by the relay
        // until now, come after it
        ee_net::net::relay_host::admit_peers();
        true
    }

    /// EELobbyJoinGame for an Internet game: a client (over the relay; any name it connects to is the host), then
    /// its connection request. False when the connect could not start.
    pub(crate) fn join_game(plan: &Plan) -> bool {
        set_player_name(&plan.name);
        op(Op::SetNetworkAdapter, 0, 0);
        delete_communications();
        op(Op::ClientNew, 0, 0);
        op(Op::ClientStartThreads, 0, 0);
        if op(Op::CommExists, 0, 0) == 0 {
            return false;
        }
        options_begin();
        op(Op::OptionsEnd, 0, 0);
        {
            let mut join = JOIN.lock().unwrap_or_else(|e| e.into_inner());
            join.service = b"EEService".to_vec();
            join.game_name = Vec::new();
            join.address = b"relay-host".to_vec();
            join.name = plan.name.as_bytes().to_vec();
        }
        if op(Op::JoinConnect, 0, 0) == 0 {
            return false;
        }
        op(Op::JoinRequestNew, 0, 0);
        op(Op::JoinSendStart, 0, 0);
        op(Op::JoinProcessRequest, 0, 0);
        true
    }

    /// The host's wait: every human player and observer connected (the server marks a seated player ready).
    pub(crate) fn all_connected() -> bool {
        op(Op::OptionsReadLock, 0, 0);
        let all = (0..super::GAME_PLAYERS as u32).all(|index| {
            let player = opt_player_mut(gobj::opt_slot(lobby_options_ptr(), index));
            !matches!(player.mType, 1 | 2) || player.mIsReady
        });
        op(Op::OptionsReadUnlock, 0, 0);
        all
    }

    /// Discards the session (a failed launch).
    pub(crate) fn abandon() {
        delete_communications();
    }
}
