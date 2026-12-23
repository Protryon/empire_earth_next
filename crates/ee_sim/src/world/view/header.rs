//! The published header: the game's own records of a session, which its World owns, and the token that lets an
//! operation come back to them after it has changed the World.

use super::{EeAppOptionsFields, EeRtsWorldFields, EeWorldFields};
use crate::world::game_hooks::{ScenarioHeader, SharedWorld};
use std::sync::Arc;

/// Where a game keeps its options. The host still owns these two records.
#[derive(Debug)]
pub struct HeaderReaders {
    pub game_options: fn(&SharedWorld) -> EeAppOptionsFields,
    pub lobby_options: fn(&SharedWorld) -> EeAppOptionsFields,
}

/// A point-in-time copy, independent of any subsequent scenario edit.
#[derive(Clone, Copy, Debug)]
pub struct HeaderValue<T>(pub(super) T);

impl<T> HeaderValue<T> {
    pub fn get(&self) -> &T {
        &self.0
    }
}

#[derive(Clone, Debug)]
enum Options {
    Host(&'static HeaderReaders),
    Owned(Box<[EeAppOptionsFields; 2]>),
}

/// The records a session is published with ([`crate::world::game_hooks::GameSession::publish`]).
#[derive(Clone, Debug)]
pub struct PublishedWorld {
    records: Option<Box<(EeRtsWorldFields, EeWorldFields)>>,
    options: Options,
}

impl PublishedWorld {
    /// A game fills in the records of its World itself. Only its options stay with the host.
    pub fn host(readers: &'static HeaderReaders) -> Self {
        Self { records: None, options: Options::Host(readers) }
    }

    /// A standalone session starts with all four records.
    pub fn standalone(
        rts: EeRtsWorldFields,
        fields: EeWorldFields,
        options: EeAppOptionsFields,
        lobby: EeAppOptionsFields,
    ) -> Self {
        Self { records: Some(Box::new((rts, fields))), options: Options::Owned(Box::new([options, lobby])) }
    }
}

/// One publication of a World: compared by identity, it says whether the World was published anew.
#[derive(Clone, Debug)]
pub(crate) struct Publication {
    id: Arc<()>,
    header: Header,
    options: Options,
}

impl Publication {
    pub(super) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.id, &other.id)
    }

    pub(super) fn header(&self) -> Header {
        self.header
    }
}

impl crate::World {
    pub(crate) fn publish(&mut self, header: PublishedWorld) {
        if let Some(records) = header.records {
            (self.rts_record, self.world_record) = *records;
        }
        self.publication = Some(Publication {
            id: Default::default(),
            header: Header::of_session(&self.shared),
            options: header.options,
        });
    }

    /// Whether a game has published its header. A standalone match can run without one.
    pub fn published(&self) -> Option<Header> {
        self.publication.as_ref().map(|p| p.header)
    }

    /// Change the lobby settings of a standalone session. Its publication stays the same.
    pub fn set_published_lobby_options(&mut self, lobby: EeAppOptionsFields) {
        match self.publication.as_mut().map(|p| &mut p.options) {
            Some(Options::Owned(options)) => options[1] = lobby,
            _ => panic!("expected standalone world records"),
        }
    }

    /// A scenario's change to the header, visible to its next instruction.
    pub fn project_header(&mut self, change: ScenarioHeader) {
        match change {
            ScenarioHeader::Cinematic(enabled) => self.world_record.mInCinematic = enabled,
            ScenarioHeader::SavedSpeed(speed) => self.world_record.mSavedGameSpeed = speed,
            ScenarioHeader::Speed(speed) => self.rts_record.mGameSpeed = speed,
            ScenarioHeader::Daylight(hour) => {
                let (sun, moon) = crate::scenario::player_effects::daylight(hour);
                self.world_record.mTimeOfDay = hour;
                self.world_record.mSunDirection = sun;
                self.world_record.mMoonDirection = moon;
            }
        }
    }
}

/// Says that the World of an operation has a published header, across the operation's edits. It holds no record:
/// [`Header::of`] reads the World as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Header {
    /// Which session, for the check in [`Header::of`] only.
    session: usize,
}

impl Header {
    pub(super) fn of_session(session: &Arc<SharedWorld>) -> Self {
        Self { session: Arc::as_ptr(session).addr() }
    }

    /// The current records of `world`, which must be the World of the session this header came from.
    #[track_caller]
    pub fn of(self, world: &crate::World) -> super::WorldView<'_> {
        assert!(world.publication.is_some(), "the World has no published header");
        debug_assert_eq!(self.session, Arc::as_ptr(&world.shared).addr(), "a header of another session");
        super::WorldView::over(world)
    }
}

#[derive(Clone, Copy)]
pub(super) enum HeaderRef<'t> {
    World(&'t crate::World),
    #[cfg(test)]
    Fixture(&'t crate::world::view_tests::FakeWorld),
}

impl<'t> HeaderRef<'t> {
    pub(super) fn handle(self) -> usize {
        match self {
            Self::World(world) => match world.publication.as_ref().map(|p| &p.options) {
                Some(Options::Host(_)) => world.shared.host_world_id(),
                // A world publishes one header, so any handle but zero says all of it.
                Some(Options::Owned(_)) => 1,
                None => 0,
            },
            #[cfg(test)]
            Self::Fixture(_) => crate::world::view_tests::FAKE_HEADER,
        }
    }

    pub(super) fn rts(self) -> &'t EeRtsWorldFields {
        match self {
            Self::World(world) => &world.rts_record,
            #[cfg(test)]
            Self::Fixture(f) => &f.rts,
        }
    }

    pub(super) fn fields(self) -> &'t EeWorldFields {
        match self {
            Self::World(world) => &world.world_record,
            #[cfg(test)]
            Self::Fixture(f) => &f.fields,
        }
    }

    fn options(
        self,
        host: fn(&HeaderReaders) -> fn(&SharedWorld) -> EeAppOptionsFields,
        index: usize,
    ) -> EeAppOptionsFields {
        match self {
            Self::World(world) => match world.publication.as_ref().map(|p| &p.options) {
                Some(Options::Host(readers)) => host(readers)(&world.shared),
                Some(Options::Owned(options)) => options[index],
                None => Default::default(),
            },
            #[cfg(test)]
            Self::Fixture(f) => [f.options, f.lobby][index],
        }
    }

    pub(super) fn game_options(self) -> EeAppOptionsFields {
        self.options(|r| r.game_options, 0)
    }

    pub(super) fn lobby_options(self) -> EeAppOptionsFields {
        self.options(|r| r.lobby_options, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Map, Player, WorldRead, WorldView};
    use crate::World;

    #[test]
    fn a_games_options_come_from_its_own_session_and_its_records_from_its_world() {
        static READERS: HeaderReaders = HeaderReaders {
            game_options: |s| EeAppOptionsFields {
                mDifficulty: if s.shutting_down() { 1 } else { 3 },
                ..Default::default()
            },
            lobby_options: |_| EeAppOptionsFields { mDifficulty: 7, ..Default::default() },
        };
        let mut owner = World::new();
        let mut other = World::new();
        owner.rts_record.mNumPlayers = 2;
        owner.publish(PublishedWorld::host(&READERS));
        other.publish(PublishedWorld::host(&READERS));
        assert!(!owner.publication.as_ref().unwrap().same(other.publication.as_ref().unwrap()));
        let header = owner.published().unwrap();
        other.shared.begin_shutdown();
        assert_eq!(header.of(&owner).num_players(), 2);
        assert_eq!(header.of(&owner).game_options().get().mDifficulty, 3);
        assert_eq!(header.of(&owner).lobby_options().get().mDifficulty, 7);
        owner.shared.begin_shutdown();
        assert_eq!(header.of(&owner).game_options().get().mDifficulty, 1);
        assert_eq!(other.published().unwrap().of(&other).num_players(), 0);
    }

    #[test]
    fn a_header_reads_the_edits_made_since_it_was_taken() {
        let mut rts =
            EeRtsWorldFields { mNumPlayers: 2, mMap: crate::ids::MapHandle::from_raw(51), ..Default::default() };
        rts.mPlayers[1] = crate::ids::PlayerHandle::from_raw(41);
        let manager = crate::ids::ScenarioManagerId::from_parts(61, 1);
        let fields = EeWorldFields { mScenarioManager: Some(manager), ..Default::default() };
        let mut world = World::new();
        assert!(world.published().is_none());
        world.publish(PublishedWorld::standalone(rts, fields, Default::default(), Default::default()));
        let header = world.published().unwrap();
        let before = *header.of(&world).rts().get();
        assert_eq!(
            (before.mPlayers[1], before.mMap),
            (crate::ids::PlayerHandle::from_raw(41), crate::ids::MapHandle::from_raw(51))
        );
        assert_eq!(header.of(&world).fields().get().mScenarioManager, Some(manager));
        world.rts_record.mNumPlayers = 3;
        world.world_record.mInCinematic = true;
        assert_eq!(header.of(&world).num_players(), 3);
        assert!(header.of(&world).in_cinematic());
        let first = world.publication.clone().unwrap();
        world.set_published_lobby_options(EeAppOptionsFields { mDifficulty: 4, ..Default::default() });
        assert_eq!(header.of(&world).lobby_options().get().mDifficulty, 4);
        assert!(first.same(world.publication.as_ref().unwrap()));
        world.publish(PublishedWorld::standalone(rts, fields, Default::default(), Default::default()));
        assert!(!first.same(world.publication.as_ref().unwrap()));
    }

    #[test]
    fn scenario_edits_change_only_their_world_and_keep_daylight_consistent() {
        let empty = || {
            PublishedWorld::standalone(Default::default(), Default::default(), Default::default(), Default::default())
        };
        let mut world = World::new();
        let mut other = World::new();
        world.publish(empty());
        other.publish(empty());
        world.project_header(ScenarioHeader::SavedSpeed(1.5));
        world.project_header(ScenarioHeader::Speed(2.0));
        world.project_header(ScenarioHeader::Cinematic(true));
        world.project_header(ScenarioHeader::Daylight(0.75));
        assert_eq!(world.rts_record.mGameSpeed, 2.0);
        let fields = &world.world_record;
        assert!(fields.mInCinematic);
        assert_eq!(fields.mSavedGameSpeed, 1.5);
        assert_eq!(fields.mTimeOfDay, 0.75);
        let (sun, moon) = crate::scenario::player_effects::daylight(0.75);
        let xyz = |v: ee_base::math::types::GeVector| [v.x, v.y, v.z];
        assert_eq!(xyz(fields.mSunDirection), xyz(sun));
        assert_eq!(xyz(fields.mMoonDirection), xyz(moon));
        assert!(!other.world_record.mInCinematic);
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_header_refuses_the_world_of_another_session() {
        let publish = |world: &mut World| {
            world.publish(PublishedWorld::standalone(
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            ));
            world.published().unwrap()
        };
        let mut old = World::new();
        let header = publish(&mut old);
        assert_eq!(header.of(&old).num_players(), 0);
        let mut new = World::new();
        publish(&mut new);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| header.of(&new).num_players())).is_err());
    }

    #[test]
    fn arena_view_resolves_only_the_published_handles_in_the_supplied_world() {
        let mut world = World::new();
        let first = world.install_map(Box::new(Map::new(1.)));
        let active = world.install_map(Box::new(Map::new(1.)));
        assert_ne!(first, active);
        let mut player = Box::new(Player::new());
        let player_id = world.name_player(&mut player);
        let mut rts = EeRtsWorldFields { mMap: Some(first), mNumPlayers: 2, ..Default::default() };
        rts.mPlayers[1] = Some(player_id);
        let fields = EeWorldFields { mCurrentPlayer: 1, ..Default::default() };
        world.publish(PublishedWorld::standalone(rts, fields, Default::default(), Default::default()));
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let token = WorldRead::borrowed(&world);
        let live = token.arena_view().unwrap();
        assert_eq!(live.current_player().unwrap().key(), player_id);
        assert_eq!(live.map().unwrap().key(), Some(first));
        let header = WorldView::header_of(&world).unwrap();
        assert_eq!(header.current_player_handle(), Some(player_id.raw_u64()));
        assert_eq!(header.map_handle(), Some(first));
        assert_eq!(header.in_arena(&world).map().unwrap().key(), Some(first));
        let other = World::new();
        assert!(header.in_arena(&other).current_player().is_none());
        assert!(header.in_arena(&other).map().is_none());
    }
}
