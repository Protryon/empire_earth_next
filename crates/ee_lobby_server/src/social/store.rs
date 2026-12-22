//! The in-memory side of the lobby: rooms, their members, everyone's presence and the chat rate limit.
//!
//! One mutex guards it all and is never held across an `.await`. Events are published under it, so the order of
//! the pushed changes is the order they were made in.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use ee_lobby_api::event::{PresenceEvent, RoomRemovedEvent, RoomUpdatedEvent};
use ee_lobby_api::{Event, Id, Presence, ProblemCode, Room, UserSummary};

use crate::events::Audience;
use crate::ids::{new_id, secret_hash};
use crate::state::AppState;

/// Rooms, their members and everyone's presence (in memory). Reach it through [`Social`].
#[derive(Clone, Default)]
pub struct SocialStore {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    /// The configured official rooms exist (made on first use: the store is built before the config is read).
    seeded: bool,
    rooms: HashMap<Id, RoomState>,
    /// Who is present: an open event stream, or a stream closed less than the grace ago.
    users: HashMap<Id, UserState>,
    buckets: HashMap<Id, Bucket>,
}

struct RoomState {
    name: String,
    /// The password's SHA-256 (never kept in the clear, even in memory).
    password: Option<Vec<u8>>,
    official: bool,
    members: BTreeSet<Id>,
}

struct UserState {
    name: String,
    /// Open event streams.
    streams: u32,
    /// Bumped whenever the stream count drops to zero; a pending expiry only fires for its own generation.
    generation: u64,
    room: Option<Id>,
    game: Option<GamePlace>,
}

/// A user's place in a game ([`crate::games`] sets it with [`Social::set_game`]).
pub use ee_lobby_rooms::GamePlace;

/// A token bucket: `burst` lines at once, then one per `chat_interval`.
struct Bucket {
    tokens: f64,
    at: Instant,
}

/// The lobby's in-memory operations, with the state they publish to and are configured by.
pub struct Social<'a> {
    state: &'a AppState,
}

/// The social operations on `state`.
pub fn social(state: &AppState) -> Social<'_> {
    Social { state }
}

impl RoomState {
    fn view(&self, id: &Id) -> Room {
        Room {
            id: id.clone(),
            name: self.name.clone(),
            members: u32::try_from(self.members.len()).unwrap_or(u32::MAX),
            password_protected: self.password.is_some(),
            official: self.official,
        }
    }
}

impl UserState {
    fn new(name: &str) -> Self {
        Self { name: name.to_owned(), streams: 0, generation: 0, room: None, game: None }
    }

    fn summary(&self, id: &Id) -> UserSummary {
        let (presence, game_id) = match &self.game {
            Some(GamePlace::Staging(game)) => (Presence::InStaging, Some(game.clone())),
            Some(GamePlace::Playing(game)) => (Presence::InGame, Some(game.clone())),
            None if self.room.is_some() => (Presence::InRoom, None),
            None => (Presence::Online, None),
        };
        UserSummary { id: id.clone(), name: self.name.clone(), presence, room_id: self.room.clone(), game_id }
    }
}

/// How an absent user is shown. The spec's `Presence` has no `offline`; `away` is the closest it has.
pub fn offline(id: &Id, name: &str) -> UserSummary {
    UserSummary { id: id.clone(), name: name.to_owned(), presence: Presence::Away, room_id: None, game_id: None }
}

impl Social<'_> {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        let mut inner = self.state.social.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !inner.seeded {
            inner.seeded = true;
            for name in &self.state.config.social.default_rooms {
                let room = RoomState { name: name.clone(), password: None, official: true, members: BTreeSet::new() };
                inner.rooms.insert(new_id(), room);
            }
        }
        inner
    }

    fn publish(&self, audience: Audience, event: Event) {
        self.state.events.publish(audience, event);
    }

    fn publish_presence(&self, id: &Id, user: &UserState) {
        self.publish(Audience::Everyone, Event::Presence(PresenceEvent { user: user.summary(id) }));
    }

    /// The user's entry, made if absent. A new entry without a stream gets an expiry, like a closed stream: the
    /// user stays present for the grace only (an action without a stream does not make anyone present for good).
    fn enter<'i>(&self, inner: &'i mut Inner, id: &Id, name: &str) -> &'i mut UserState {
        if !inner.users.contains_key(id) {
            self.schedule_expiry(id.clone(), 0);
        }
        inner.users.entry(id.clone()).or_insert_with(|| UserState::new(name))
    }

    fn schedule_expiry(&self, account: Id, generation: u64) {
        let state = self.state.clone();
        let grace = state.config.social.presence_grace;
        let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
        runtime.spawn(async move {
            tokio::time::sleep(grace).await;
            social(&state).expire(&account, generation);
        });
    }

    /// Every room, the official ones first, then by name.
    pub fn rooms(&self) -> Vec<Room> {
        let inner = self.lock();
        let mut rooms: Vec<Room> = inner.rooms.iter().map(|(id, room)| room.view(id)).collect();
        rooms.sort_by_cached_key(|room| (!room.official, room.name.to_lowercase(), room.id.clone()));
        rooms
    }

    /// A room's members, by name.
    pub fn members(&self, room: &Id) -> Result<Vec<UserSummary>, ProblemCode> {
        let inner = self.lock();
        let room = inner.rooms.get(room).ok_or(ProblemCode::NotFound)?;
        let mut members: Vec<UserSummary> =
            room.members.iter().filter_map(|id| inner.users.get(id).map(|user| user.summary(id))).collect();
        members.sort_by_cached_key(|user| (user.name.to_lowercase(), user.id.clone()));
        Ok(members)
    }

    /// A new room named `name` (`name_taken` if a room has that name, in any case), joined by its creator.
    pub fn create_room(
        &self,
        account: &Id,
        user_name: &str,
        name: &str,
        password: Option<&str>,
    ) -> Result<Room, ProblemCode> {
        let mut inner = self.lock();
        let folded = name.to_lowercase();
        if inner.rooms.values().any(|room| room.name.to_lowercase() == folded) {
            return Err(ProblemCode::NameTaken);
        }
        let password = password.filter(|password| !password.is_empty()).map(secret_hash);
        let room_id = new_id();
        self.enter(&mut inner, account, user_name);
        inner.rooms.insert(
            room_id.clone(),
            RoomState { name: name.to_owned(), password, official: false, members: BTreeSet::new() },
        );
        self.join_locked(&mut inner, account, &room_id);
        Ok(inner.rooms[&room_id].view(&room_id))
    }

    /// Joins `room` (leaving the current one). `wrong_password` unless the password matches, if it has one.
    pub fn join_room(&self, account: &Id, name: &str, room: &Id, password: Option<&str>) -> Result<(), ProblemCode> {
        let mut inner = self.lock();
        let target = inner.rooms.get(room).ok_or(ProblemCode::NotFound)?;
        if let Some(expected) = &target.password {
            if password.map(secret_hash).as_ref() != Some(expected) {
                return Err(ProblemCode::WrongPassword);
            }
        }
        if target.members.contains(account) {
            return Ok(());
        }
        self.enter(&mut inner, account, name);
        self.join_locked(&mut inner, account, room);
        Ok(())
    }

    /// Moves a present user into an existing room and publishes the changes.
    fn join_locked(&self, inner: &mut Inner, account: &Id, room_id: &Id) {
        self.leave_locked(inner, account);
        let Some(room) = inner.rooms.get_mut(room_id) else { return };
        room.members.insert(account.clone());
        let view = room.view(room_id);
        self.publish(Audience::Everyone, Event::RoomUpdated(RoomUpdatedEvent { room: view }));
        if let Some(user) = inner.users.get_mut(account) {
            user.room = Some(room_id.clone());
            self.publish_presence(account, user);
        }
    }

    /// Leaves `room`, if the user is in it (leaving a room one is not in is not an error).
    pub fn leave_room(&self, account: &Id, room: &Id) {
        let mut inner = self.lock();
        if inner.users.get(account).and_then(|user| user.room.as_ref()) != Some(room) {
            return;
        }
        self.leave_locked(&mut inner, account);
        if let Some(user) = inner.users.get(account) {
            self.publish_presence(account, user);
        }
    }

    /// Takes the user out of their room (no presence event: the caller publishes the new place). An emptied room
    /// a user made is removed; the official rooms stay.
    fn leave_locked(&self, inner: &mut Inner, account: &Id) {
        let Some(room_id) = inner.users.get_mut(account).and_then(|user| user.room.take()) else { return };
        let Some(room) = inner.rooms.get_mut(&room_id) else { return };
        room.members.remove(account);
        if room.members.is_empty() && !room.official {
            inner.rooms.remove(&room_id);
            self.publish(Audience::Everyone, Event::RoomRemoved(RoomRemovedEvent { room_id }));
        } else {
            let view = room.view(&room_id);
            self.publish(Audience::Everyone, Event::RoomUpdated(RoomUpdatedEvent { room: view }));
        }
    }

    /// The members of `room` and the sender as they appear on the line; `forbidden` unless the sender is a member.
    pub fn room_audience(&self, account: &Id, room: &Id) -> Result<(Vec<Id>, UserSummary), ProblemCode> {
        let inner = self.lock();
        let room = inner.rooms.get(room).ok_or(ProblemCode::NotFound)?;
        let sender =
            inner.users.get(account).filter(|_| room.members.contains(account)).ok_or(ProblemCode::Forbidden)?;
        Ok((room.members.iter().cloned().collect(), sender.summary(account)))
    }

    /// How `account` appears now (`away` when absent).
    pub fn summary(&self, account: &Id, name: &str) -> UserSummary {
        let inner = self.lock();
        inner.users.get(account).map_or_else(|| offline(account, name), |user| user.summary(account))
    }

    /// Whether `account` is present (a stream open, or closed within the grace).
    pub fn is_present(&self, account: &Id) -> bool {
        self.lock().users.contains_key(account)
    }

    /// Spends one of `account`'s chat tokens; `false` when the bucket is empty (`rate_limited`).
    pub fn take_chat_token(&self, account: &Id) -> bool {
        let config = &self.state.config.social;
        let burst = f64::from(config.chat_burst);
        let per_second = 1.0 / config.chat_interval.as_secs_f64().max(f64::EPSILON);
        let now = Instant::now();
        let mut inner = self.lock();
        let bucket = inner.buckets.entry(account.clone()).or_insert(Bucket { tokens: burst, at: now });
        bucket.tokens = (bucket.tokens + now.duration_since(bucket.at).as_secs_f64() * per_second).min(burst);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// An event stream opened: the user is online (a presence event if they were not present).
    pub fn stream_opened(&self, account: &Id, name: &str) {
        let mut inner = self.lock();
        let new = !inner.users.contains_key(account);
        let user = inner.users.entry(account.clone()).or_insert_with(|| UserState::new(name));
        user.streams += 1;
        // Cancels any pending expiry.
        user.generation += 1;
        if new {
            self.publish_presence(account, user);
        }
    }

    /// An event stream closed: with none left, the user goes offline after the grace unless one opens again.
    pub fn stream_closed(&self, account: &Id) {
        let mut inner = self.lock();
        let Some(user) = inner.users.get_mut(account) else { return };
        user.streams = user.streams.saturating_sub(1);
        if user.streams == 0 {
            user.generation += 1;
            self.schedule_expiry(account.clone(), user.generation);
        }
    }

    /// The grace of `generation` is over: if no stream opened since, the user leaves their room and goes offline.
    fn expire(&self, account: &Id, generation: u64) {
        let mut inner = self.lock();
        match inner.users.get(account) {
            Some(user) if user.streams == 0 && user.generation == generation => {}
            _ => return,
        }
        self.leave_locked(&mut inner, account);
        inner.buckets.remove(account);
        if let Some(user) = inner.users.remove(account) {
            let summary = offline(account, &user.name);
            self.publish(Audience::Everyone, Event::Presence(PresenceEvent { user: summary }));
        }
    }

    /// The account's session ended (sign-out, a ban): it leaves its room and goes offline now, without the grace,
    /// whether or not a stream is still open (one closing later changes nothing).
    pub fn end_session(&self, account: &Id) {
        let mut inner = self.lock();
        self.leave_locked(&mut inner, account);
        inner.buckets.remove(account);
        if let Some(user) = inner.users.remove(account) {
            let summary = offline(account, &user.name);
            self.publish(Audience::Everyone, Event::Presence(PresenceEvent { user: summary }));
        }
    }

    /// Sets (or clears) the user's place in a game: their presence becomes `in_staging` or `in_game`.
    pub fn set_game(&self, account: &Id, name: &str, place: Option<GamePlace>) {
        let mut inner = self.lock();
        let user = self.enter(&mut inner, account, name);
        if user.game != place {
            user.game = place;
            let summary = user.summary(account);
            self.publish(Audience::Everyone, Event::Presence(PresenceEvent { user: summary }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ServerConfig;
    use std::time::Duration;

    fn state(config: ServerConfig) -> AppState {
        let db = sqlx::PgPool::connect_lazy("postgres://unused@127.0.0.1/unused").unwrap();
        AppState::new(config, db)
    }

    fn id(text: &str) -> Id {
        text.parse().unwrap()
    }

    #[tokio::test]
    async fn official_rooms_are_seeded_and_kept_when_empty() {
        let state = state(ServerConfig::default());
        let social = social(&state);
        let rooms = social.rooms();
        assert_eq!(
            rooms.iter().map(|room| (room.name.as_str(), room.official)).collect::<Vec<_>>(),
            [("General", true)]
        );
        let alice = id("aliceAAAA");
        social.join_room(&alice, "alice", &rooms[0].id, None).unwrap();
        assert_eq!(social.rooms()[0].members, 1);
        social.leave_room(&alice, &rooms[0].id);
        assert_eq!(social.rooms()[0].members, 0);
    }

    #[tokio::test]
    async fn user_rooms_go_when_emptied_and_passwords_are_checked() {
        let state = state(ServerConfig::default());
        let social = social(&state);
        let (alice, bob) = (id("aliceAAAA"), id("bobBBBBBB"));
        let room = social.create_room(&alice, "alice", "Den", Some("pw")).unwrap();
        assert!(room.password_protected);
        assert_eq!(social.create_room(&bob, "bob", "den", None), Err(ProblemCode::NameTaken));
        assert_eq!(social.join_room(&bob, "bob", &room.id, Some("no")), Err(ProblemCode::WrongPassword));
        assert_eq!(social.join_room(&bob, "bob", &room.id, None), Err(ProblemCode::WrongPassword));
        social.join_room(&bob, "bob", &room.id, Some("pw")).unwrap();
        assert_eq!(social.members(&room.id).unwrap().len(), 2);
        social.leave_room(&alice, &room.id);
        social.leave_room(&bob, &room.id);
        assert_eq!(social.members(&room.id), Err(ProblemCode::NotFound));
    }

    #[tokio::test]
    async fn the_chat_bucket_refills() {
        let mut config = ServerConfig::default();
        config.social.chat_burst = 2;
        config.social.chat_interval = Duration::from_millis(50);
        let state = state(config);
        let social = social(&state);
        let alice = id("aliceAAAA");
        assert!(social.take_chat_token(&alice) && social.take_chat_token(&alice));
        assert!(!social.take_chat_token(&alice));
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(social.take_chat_token(&alice));
    }

    // The clock is paused (it moves only through the sleeps), so the 50 ms grace and the 80 ms waits never race.
    #[tokio::test(start_paused = true)]
    async fn presence_follows_streams_with_a_grace() {
        let mut config = ServerConfig::default();
        config.social.presence_grace = Duration::from_millis(50);
        let state = state(config);
        let social = social(&state);
        let alice = id("aliceAAAA");
        social.stream_opened(&alice, "alice");
        assert_eq!(social.summary(&alice, "alice").presence, Presence::Online);
        social.set_game(&alice, "alice", Some(GamePlace::Staging(id("game0001"))));
        assert_eq!(social.summary(&alice, "alice").presence, Presence::InStaging);
        social.stream_closed(&alice);
        // Reconnecting within the grace keeps the user present.
        social.stream_opened(&alice, "alice");
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(social.is_present(&alice));
        social.stream_closed(&alice);
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(!social.is_present(&alice));
        assert_eq!(social.summary(&alice, "alice").presence, Presence::Away);
    }
}
