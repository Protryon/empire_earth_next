//! The lobby as the UI reads it: plain data, changed only by the service's `poll` (results and events reduced
//! into it here, without any network).

use std::collections::{BTreeMap, VecDeque};

use ee_lobby_api::{
    Account, ChatLine, ChatScope, Event, GameSummary, Id, Launch, Room, ServerInfo, Sha256, Staging, UserSummary,
};

use super::action::{FileData, LobbyNotice, LobbyProblem};
use super::lan::LanMember;

/// The most chat entries kept (the oldest go first).
pub const CHAT_LIMIT: usize = 500;

/// The connection and the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    /// No lobby server is configured (LAN only), or its settings are refused.
    Disabled,
    SignedOut,
    /// Signing in (a password, a new account, or the remembered token).
    SigningIn,
    SignedIn {
        account: Account,
    },
    /// Signed in, but the event stream dropped; it reconnects by itself.
    Reconnecting {
        account: Account,
    },
    /// The session could not be started or kept (the server unreachable at start-up, the stream refused).
    Failed(LobbyProblem),
    /// LAN mode: in a LAN game's pocket lobby by LAN name (no account; `SignedOut` between games).
    InLan {
        member: LanMember,
    },
}

impl Connection {
    /// The signed-in account (also while reconnecting).
    pub fn account(&self) -> Option<&Account> {
        match self {
            Self::SignedIn { account } | Self::Reconnecting { account } => Some(account),
            _ => None,
        }
    }

    /// The LAN member this client is in a LAN game (LAN mode).
    pub fn lan_member(&self) -> Option<&LanMember> {
        match self {
            Self::InLan { member } => Some(member),
            _ => None,
        }
    }

    /// Whether a session is held: an account's, or a LAN game's.
    pub fn in_session(&self) -> bool {
        self.account().is_some() || self.lan_member().is_some()
    }
}

/// The room the player is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentRoom {
    pub room: Room,
    pub members: Vec<UserSummary>,
}

/// Where a chat line was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatPlace {
    Room(Id),
    /// A game's staging room (`line.scope` tells team lines apart).
    Game(Id),
    Whisper,
    /// A whisper this player sent to the user (the server does not echo it back).
    WhisperTo(Id),
}

/// An entry of the chat log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEntry {
    Line {
        place: ChatPlace,
        line: ChatLine,
    },
    /// A server announcement.
    Announcement(String),
}

/// The fetch of the current game's file: its hash, the bytes received and the size (once the server says it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub file: Sha256,
    pub received: u64,
    pub total: Option<u64>,
}

impl Download {
    /// How much has arrived, 0 to 100 (0 while the size is unknown).
    pub fn percent(&self) -> u8 {
        match self.total {
            Some(0) => 100,
            Some(total) => (self.received.min(total) * 100 / total) as u8,
            None => 0,
        }
    }
}

/// Everything the lobby screens show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyState {
    pub connection: Connection,
    /// The server's name, MOTD, news and terms (loaded at start, before signing in).
    pub server: Option<ServerInfo>,
    pub rooms: Vec<Room>,
    pub room: Option<CurrentRoom>,
    /// Room, staging and whisper chat and announcements, oldest first, at most [`CHAT_LIMIT`].
    pub chat: VecDeque<ChatEntry>,
    /// The entries dropped from the front of [`Self::chat`] so far (the cap, the end of a session): `chat[i]` is the
    /// service's `chat_dropped + i`-th entry, a number that stays with the entry (a view's `/clear` mark).
    pub chat_dropped: u64,
    /// Friends with their presence.
    pub friends: Vec<UserSummary>,
    /// The game list.
    pub games: Vec<GameSummary>,
    /// The staging room of the game the player is in.
    pub staging: Option<Staging>,
    /// The launched game to connect to (its relay ticket); taken by the game with `LobbyService::take_launch`.
    pub launch: Option<Launch>,
    /// The scenarios and saved games this session holds (shared as the host, or fetched), by their hash.
    pub files: BTreeMap<Sha256, FileData>,
    /// The current game's file being fetched ([`Self::file_needed`]), until it is held.
    pub download: Option<Download>,
    /// The game last left: a staging for it that arrives late (an event or a list loaded before the leave) is
    /// dropped, until the player hosts or joins it again.
    left: Option<Id>,
    /// Bumped on every change: a view can skip rebuilding when it has not moved.
    pub revision: u64,
}

impl LobbyState {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection,
            server: None,
            rooms: Vec::new(),
            room: None,
            chat: VecDeque::new(),
            chat_dropped: 0,
            friends: Vec::new(),
            games: Vec::new(),
            staging: None,
            launch: None,
            files: BTreeMap::new(),
            download: None,
            left: None,
            revision: 0,
        }
    }

    pub(crate) fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// The current game's id.
    pub fn game_id(&self) -> Option<&Id> {
        self.staging.as_ref().map(|staging| &staging.game.id)
    }

    /// The file the current game names that this session does not hold yet (to fetch before the launch).
    pub fn file_needed(&self) -> Option<&Sha256> {
        self.staging.as_ref()?.settings.file.as_ref().filter(|file| !self.files.contains_key(*file))
    }

    /// The current game's scenario or saved game, once held: its name (the settings') and bytes.
    pub fn game_file(&self) -> Option<(&str, &FileData)> {
        let settings = &self.staging.as_ref()?.settings;
        Some((settings.file_name.as_deref()?, self.files.get(settings.file.as_ref()?)?))
    }

    /// The current room's id.
    pub fn room_id(&self) -> Option<&Id> {
        self.room.as_ref().map(|current| &current.room.id)
    }

    pub(crate) fn set_connection(&mut self, connection: Connection) {
        if self.connection != connection {
            self.connection = connection;
            self.touch();
        }
    }

    /// Forgets everything that belongs to a session (the server info stays).
    pub(crate) fn clear_session(&mut self) {
        self.rooms.clear();
        self.room = None;
        self.chat_dropped += self.chat.len() as u64;
        self.chat.clear();
        self.friends.clear();
        self.games.clear();
        self.staging = None;
        self.launch = None;
        self.files.clear();
        self.download = None;
        self.touch();
    }

    /// Adds `entry` to the chat log; at [`CHAT_LIMIT`] the oldest goes.
    pub fn push_chat(&mut self, entry: ChatEntry) {
        if self.chat.len() >= CHAT_LIMIT {
            self.chat.pop_front();
            self.chat_dropped += 1;
        }
        self.chat.push_back(entry);
        self.touch();
    }

    /// A new staging state: kept unless it is older than the one held for the same game.
    pub(crate) fn set_staging(&mut self, staging: Staging) {
        if self.left.as_ref() == Some(&staging.game.id) {
            return;
        }
        if let Some(held) = &self.staging {
            if held.game.id == staging.game.id && held.revision > staging.revision {
                return;
            }
        }
        self.staging = Some(staging);
        self.touch();
    }

    /// In a game the player hosted or joined (again).
    pub(crate) fn enter_game(&mut self, staging: Staging) {
        self.left = None;
        self.set_staging(staging);
    }

    /// Out of the current game (left, dissolved, removed).
    pub(crate) fn leave_game(&mut self, game: &Id) {
        self.left = Some(game.clone());
        if self.game_id() == Some(game) {
            self.staging = None;
        }
        if self.launch.as_ref().is_some_and(|launch| &launch.game_id == game) {
            self.launch = None;
        }
        self.touch();
    }

    /// Entered a room with its members.
    pub(crate) fn enter_room(&mut self, room: Room, members: Vec<UserSummary>) {
        upsert(&mut self.rooms, room.clone(), |r| &r.id);
        self.room = Some(CurrentRoom { room, members });
        self.touch();
    }

    pub(crate) fn leave_room(&mut self, room: &Id) {
        if self.room_id() == Some(room) {
            self.room = None;
            self.touch();
        }
    }

    /// One pushed event; some also tell the UI something once.
    pub(crate) fn apply_event(&mut self, event: Event) -> Option<LobbyNotice> {
        self.touch();
        match event {
            Event::Chat(chat) => {
                let place = match (chat.room_id, chat.game_id) {
                    (Some(room), _) => ChatPlace::Room(room),
                    (None, Some(game)) => ChatPlace::Game(game),
                    (None, None) if chat.line.scope == ChatScope::Announcement => {
                        self.push_chat(ChatEntry::Announcement(chat.line.text));
                        return None;
                    }
                    (None, None) => ChatPlace::Whisper,
                };
                self.push_chat(ChatEntry::Line { place, line: chat.line });
            }
            Event::Presence(presence) => self.apply_presence(presence.user),
            Event::RoomUpdated(update) => {
                if let Some(current) = self.room.as_mut().filter(|current| current.room.id == update.room.id) {
                    current.room = update.room.clone();
                }
                upsert(&mut self.rooms, update.room, |room| &room.id);
            }
            Event::RoomRemoved(removed) => {
                self.rooms.retain(|room| room.id != removed.room_id);
                self.leave_room(&removed.room_id);
            }
            Event::GameListed(listed) => {
                if let Some(staging) = self.staging.as_mut().filter(|staging| staging.game.id == listed.game.id) {
                    staging.game = listed.game.clone();
                }
                upsert(&mut self.games, listed.game, |game| &game.id);
            }
            Event::GameUnlisted(unlisted) => self.games.retain(|game| game.id != unlisted.game_id),
            Event::Staging(update) => self.set_staging(update.staging),
            Event::RemovedFromGame(removed) => {
                self.leave_game(&removed.game_id);
                return Some(LobbyNotice::RemovedFromGame { game: removed.game_id, reason: removed.reason });
            }
            Event::Launch(launch) => self.launch = Some(launch.launch),
            Event::Announcement(announcement) => self.push_chat(ChatEntry::Announcement(announcement.text)),
            Event::SessionEnded(ended) => {
                self.clear_session();
                self.connection = Connection::SignedOut;
                return Some(LobbyNotice::SessionEnded(ended.reason));
            }
        }
        None
    }

    /// A user's presence: their entry among the friends, and in or out of the current room's members.
    fn apply_presence(&mut self, user: UserSummary) {
        if let Some(friend) = self.friends.iter_mut().find(|friend| friend.id == user.id) {
            *friend = user.clone();
        }
        if let Some(current) = &mut self.room {
            if user.room_id.as_ref() == Some(&current.room.id) {
                upsert(&mut current.members, user, |member| &member.id);
            } else {
                current.members.retain(|member| member.id != user.id);
            }
        }
    }
}

/// Replaces the entry with `item`'s id, or appends `item`.
fn upsert<T>(list: &mut Vec<T>, item: T, id: impl Fn(&T) -> &Id) {
    match list.iter_mut().find(|entry| id(entry) == id(&item)) {
        Some(entry) => *entry = item,
        None => list.push(item),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_lobby_api::event::RemovalReason;
    use serde_json::{json, Value};

    fn event(value: Value) -> Event {
        serde_json::from_value(value).unwrap()
    }

    fn user(id: &str, name: &str, room: Option<&str>) -> Value {
        let mut user = json!({"id": id, "name": name, "presence": if room.is_some() { "in_room" } else { "online" }});
        if let Some(room) = room {
            user["roomId"] = json!(room);
        }
        user
    }

    fn room(id: &str, members: u32) -> Value {
        json!({"id": id, "name": "Lobby", "members": members, "passwordProtected": false, "official": true})
    }

    fn game(id: &str, players: u8) -> Value {
        json!({"id": id, "name": "Game", "host": user("user_host", "Host", None), "players": players,
               "maxPlayers": 4, "status": "open", "passwordProtected": false})
    }

    fn staging(id: &str, revision: u64) -> Value {
        json!({"game": game(id, 1), "slots": [], "settings": {"file": null, "fileName": null}, "revision": revision})
    }

    fn signed_in() -> LobbyState {
        LobbyState::new(Connection::SignedOut)
    }

    fn id(text: &str) -> Id {
        text.parse().unwrap()
    }

    #[test]
    fn chat_lines_go_to_their_place_and_the_log_is_bounded() {
        let mut state = signed_in();
        let line = |text: &str, scope: &str| {
            json!({"from": user("user_000a", "A", None), "text": text,
                                                    "at": "2026-12-16T10:00:00Z", "scope": scope})
        };
        state.apply_event(event(json!({"type": "chat", "roomId": "room_0001", "line": line("hi", "room")})));
        state.apply_event(event(json!({"type": "chat", "gameId": "game_0001", "line": line("gl", "game")})));
        state.apply_event(event(json!({"type": "chat", "line": line("psst", "whisper")})));
        state.apply_event(event(json!({"type": "announcement", "text": "restart"})));
        let places: Vec<_> = state
            .chat
            .iter()
            .map(|entry| match entry {
                ChatEntry::Line { place, .. } => place.clone(),
                ChatEntry::Announcement(_) => ChatPlace::Whisper,
            })
            .collect();
        assert_eq!(
            places[..3],
            [ChatPlace::Room(id("room_0001")), ChatPlace::Game(id("game_0001")), ChatPlace::Whisper]
        );
        assert_eq!(state.chat[3], ChatEntry::Announcement("restart".into()));

        for n in 0..CHAT_LIMIT {
            state.apply_event(event(json!({"type": "announcement", "text": n.to_string()})));
        }
        assert_eq!(state.chat.len(), CHAT_LIMIT);
        assert_eq!(state.chat[0], ChatEntry::Announcement("0".into()));
        assert_eq!(state.chat_dropped, 4, "the first four went");
    }

    #[test]
    fn rooms_and_presence() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "room_updated", "room": room("room_0001", 1)})));
        state.apply_event(event(json!({"type": "room_updated", "room": room("room_0002", 0)})));
        state.apply_event(event(json!({"type": "room_updated", "room": room("room_0001", 2)})));
        assert_eq!(state.rooms.iter().map(|room| room.members).collect::<Vec<_>>(), [2, 0]);

        let me: UserSummary = serde_json::from_value(user("user_mine", "Me", Some("room_0001"))).unwrap();
        let first = state.rooms[0].clone();
        state.enter_room(first, vec![me]);
        // a friend comes into the room, then goes elsewhere
        state.friends.push(serde_json::from_value(user("user_000f", "F", None)).unwrap());
        state.apply_event(event(json!({"type": "presence", "user": user("user_000f", "F", Some("room_0001"))})));
        assert_eq!(state.room.as_ref().unwrap().members.len(), 2);
        assert_eq!(state.friends[0].room_id, Some(id("room_0001")));
        state.apply_event(event(json!({"type": "presence", "user": user("user_000f", "F", Some("room_0002"))})));
        assert_eq!(state.room.as_ref().unwrap().members.len(), 1);
        assert_eq!(state.friends[0].room_id, Some(id("room_0002")));

        // the room's count follows; its removal takes the player out
        state.apply_event(event(json!({"type": "room_updated", "room": room("room_0001", 5)})));
        assert_eq!(state.room.as_ref().unwrap().room.members, 5);
        state.apply_event(event(json!({"type": "room_removed", "roomId": "room_0001"})));
        assert!(state.room.is_none());
        assert_eq!(state.rooms.len(), 1);
    }

    #[test]
    fn the_game_list() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "game_listed", "game": game("game_0001", 1)})));
        state.apply_event(event(json!({"type": "game_listed", "game": game("game_0002", 1)})));
        state.apply_event(event(json!({"type": "game_listed", "game": game("game_0001", 3)})));
        assert_eq!(state.games.iter().map(|game| game.players).collect::<Vec<_>>(), [3, 1]);
        state.apply_event(event(json!({"type": "game_unlisted", "gameId": "game_0001"})));
        assert_eq!(state.games.len(), 1);
    }

    #[test]
    fn staging_replaces_unless_older_and_removal_clears_it() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 3)})));
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 2)})));
        assert_eq!(state.staging.as_ref().unwrap().revision, 3);
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 4)})));
        assert_eq!(state.staging.as_ref().unwrap().revision, 4);

        let notice = state.apply_event(event(json!({"type": "removed_from_game", "gameId": "game_0001",
                                                     "reason": "kicked"})));
        assert_eq!(notice, Some(LobbyNotice::RemovedFromGame { game: id("game_0001"), reason: RemovalReason::Kicked }));
        assert!(state.staging.is_none());
    }

    #[test]
    fn a_launch_is_held_until_taken() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 1)})));
        state.apply_event(event(json!({"type": "launch", "launch": {"gameId": "game_0001", "ticket": "t",
                                       "relay": "wss://lobby.example.org/v1/games/game_0001/relay", "peer": 1}})));
        let launch = state.launch.as_ref().unwrap();
        assert_eq!((launch.game_id.as_str(), launch.peer), ("game_0001", 1));
        assert!(launch.relay().is_some());
    }

    #[test]
    fn a_direct_launch_carries_the_hosts_address() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 1)})));
        state.apply_event(event(json!({"type": "launch", "launch": {"gameId": "game_0001", "peer": 1,
            "direct": {"host": "192.168.1.20", "gamePort": 33334, "transferPort": 33335}}})));
        let direct = state.launch.as_ref().and_then(|launch| launch.direct()).expect("a direct launch");
        assert_eq!(
            (direct.host.to_string().as_str(), direct.game_port, direct.transfer_port),
            ("192.168.1.20", 33334, 33335)
        );
    }

    #[test]
    fn the_end_of_the_session_clears_it() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "room_updated", "room": room("room_0001", 1)})));
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 1)})));
        let before = state.revision;
        let notice = state.apply_event(event(json!({"type": "session_ended", "reason": "signed_in_elsewhere"})));
        assert!(matches!(notice, Some(LobbyNotice::SessionEnded(Some(_)))));
        assert!(state.rooms.is_empty() && state.staging.is_none());
        assert_eq!(state.connection, Connection::SignedOut);
        assert!(state.revision > before);
    }

    #[test]
    fn the_named_file_is_needed_until_held() {
        let mut state = signed_in();
        assert_eq!(state.file_needed(), None, "no game");
        let sha = "b".repeat(64);
        let mut staged = staging("game_0001", 1);
        staged["settings"] = json!({"mode": "saved_game", "file": sha, "fileName": "Siege.sav"});
        state.apply_event(event(json!({"type": "staging", "staging": staged})));
        let hash: Sha256 = sha.parse().unwrap();
        assert_eq!(state.file_needed(), Some(&hash));
        assert!(state.game_file().is_none());
        state.files.insert(hash.clone(), FileData::new(vec![1u8, 2, 3]));
        assert_eq!(state.file_needed(), None);
        let (name, data) = state.game_file().unwrap();
        assert_eq!((name, data.bytes()), ("Siege.sav", &[1u8, 2, 3][..]));
        assert_eq!(format!("{data:?}"), "FileData(3 bytes)", "the bytes stay out of Debug");
        state.clear_session();
        assert!(state.files.is_empty(), "files belong to the session");
    }

    #[test]
    fn a_late_staging_for_a_left_game_is_dropped_until_it_is_entered_again() {
        let mut state = signed_in();
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 1)})));
        state.leave_game(&id("game_0001"));
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0001", 2)})));
        assert!(state.staging.is_none(), "queued before the leave, applied after it");
        state.apply_event(event(json!({"type": "staging", "staging": staging("game_0002", 1)})));
        assert_eq!(state.game_id(), Some(&id("game_0002")), "another game is not held back");
        state.leave_game(&id("game_0002"));
        let again: Staging = serde_json::from_value(staging("game_0002", 3)).unwrap();
        state.enter_game(again);
        assert_eq!(state.game_id(), Some(&id("game_0002")), "joined again");
    }
}
