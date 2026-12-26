//! The published header: the game's own records of a session, which its World owns, and the token that lets an
//! operation come back to them after it has changed the World.

use super::{EeAppOptionsFields, EeRtsWorldFields, EeWorldFields};
use crate::world::game_hooks::{ScenarioHeader, SharedWorld};
use std::sync::Arc;

/// A point-in-time copy, independent of any subsequent scenario edit.
#[derive(Clone, Copy, Debug)]
pub struct HeaderValue<T>(pub(super) T);

impl<T> HeaderValue<T> {
    pub fn get(&self) -> &T {
        &self.0
    }
}

/// The records a session is published with ([`crate::world::game_hooks::GameSession::publish`]).
#[derive(Clone, Debug)]
pub struct PublishedWorld {
    records: Option<Box<Standalone>>,
}

#[derive(Clone, Debug)]
struct Standalone {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

impl PublishedWorld {
    /// The World's records as they are: a game has filled them in itself.
    pub fn as_it_is() -> Self {
        Self { records: None }
    }

    /// A standalone session starts with all four records.
    pub fn standalone(
        rts: EeRtsWorldFields,
        fields: EeWorldFields,
        options: EeAppOptionsFields,
        lobby: EeAppOptionsFields,
    ) -> Self {
        Self { records: Some(Box::new(Standalone { rts, fields, options, lobby })) }
    }
}

/// One publication of a World: compared by identity, it says whether the World was published anew.
#[derive(Clone, Debug)]
pub(crate) struct Publication {
    id: Arc<()>,
    header: Header,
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
            let Standalone { rts, fields, options, lobby } = *records;
            (self.rts_record, self.world_record) = (rts, fields);
            (self.game_options.fields, self.lobby_options.fields) = (options, lobby);
        }
        self.publication = Some(Publication { id: Default::default(), header: Header::of_session(&self.shared) });
    }

    /// The worker takes sole ownership before any tick or Lua state exists.
    /// Player-scoped reads must follow the new standalone arena too.
    pub(crate) fn detach_game_host(&mut self) {
        self.publication = None;
        for (_, player) in self.players_mut() {
            player.publication = None;
        }
    }

    /// Whether a game has published its header. A standalone match can run without one.
    pub fn published(&self) -> Option<Header> {
        self.publication.as_ref().map(|p| p.header)
    }

    /// A scenario's change to the header, visible to its next instruction.
    pub fn project_header(&mut self, change: ScenarioHeader) {
        match change {
            ScenarioHeader::Cinematic(enabled) => self.world_record.in_cinematic = enabled,
            ScenarioHeader::SavedSpeed(speed) => self.world_record.saved_game_speed = speed,
            ScenarioHeader::Speed(speed) => self.rts_record.game_speed = speed,
            ScenarioHeader::Daylight(hour) => {
                let (sun, moon) = crate::scenario::player_effects::daylight(hour);
                self.world_record.time_of_day = hour;
                self.world_record.sun_direction = sun;
                self.world_record.moon_direction = moon;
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
            // A world publishes one header, so any handle but zero says all of it.
            Self::World(world) => usize::from(world.publication.is_some()),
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

    /// The defaults of a World without a header.
    pub(super) fn game_options(self) -> EeAppOptionsFields {
        match self {
            Self::World(world) if world.publication.is_none() => Default::default(),
            Self::World(world) => world.game_options.fields,
            #[cfg(test)]
            Self::Fixture(f) => f.options,
        }
    }

    /// As [`Self::game_options`].
    pub(super) fn lobby_options(self) -> EeAppOptionsFields {
        match self {
            Self::World(world) if world.publication.is_none() => Default::default(),
            Self::World(world) => world.lobby_options.fields,
            #[cfg(test)]
            Self::Fixture(f) => f.lobby,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Map, Player, WorldRead, WorldView};
    use crate::World;

    #[test]
    fn a_games_options_and_records_come_from_its_own_world() {
        let mut owner = World::new();
        let mut other = World::new();
        owner.rts_record.num_players = 2;
        owner.game_options.fields.difficulty = 3;
        owner.lobby_options.fields.difficulty = 7;
        owner.publish(PublishedWorld::as_it_is());
        other.publish(PublishedWorld::as_it_is());
        assert!(!owner.publication.as_ref().unwrap().same(other.publication.as_ref().unwrap()));
        let header = owner.published().unwrap();
        assert_eq!(header.of(&owner).num_players(), 2);
        assert_eq!(header.of(&owner).game_options().get().difficulty, 3);
        assert_eq!(header.of(&owner).lobby_options().get().difficulty, 7);
        let copy = header.of(&owner).game_options();
        owner.game_options.fields.difficulty = 1;
        assert_eq!((header.of(&owner).game_options().get().difficulty, copy.get().difficulty), (1, 3));
        let other = other.published().unwrap().of(&other);
        assert_eq!((other.num_players(), *other.game_options().get()), (0, Default::default()));
    }

    #[test]
    fn a_header_reads_the_edits_made_since_it_was_taken() {
        let mut rts =
            EeRtsWorldFields { num_players: 2, map: Some(crate::ids::MapHandle::fixture(51)), ..Default::default() };
        rts.players[1] = Some(crate::ids::PlayerHandle::fixture(41));
        let manager = crate::ids::ScenarioManagerId::from_parts(61, 1);
        let fields = EeWorldFields { scenario_manager: Some(manager), ..Default::default() };
        let mut world = World::new();
        assert!(world.published().is_none());
        world.publish(PublishedWorld::standalone(rts, fields, Default::default(), Default::default()));
        let header = world.published().unwrap();
        let before = *header.of(&world).rts().get();
        assert_eq!(
            (before.players[1], before.map),
            (Some(crate::ids::PlayerHandle::fixture(41)), Some(crate::ids::MapHandle::fixture(51)))
        );
        assert_eq!(header.of(&world).fields().get().scenario_manager, Some(manager));
        world.rts_record.num_players = 3;
        world.world_record.in_cinematic = true;
        assert_eq!(header.of(&world).num_players(), 3);
        assert!(header.of(&world).in_cinematic());
        let first = world.publication.clone().unwrap();
        world.lobby_options.fields.difficulty = 4;
        assert_eq!(header.of(&world).lobby_options().get().difficulty, 4);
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
        assert_eq!(world.rts_record.game_speed, 2.0);
        let fields = &world.world_record;
        assert!(fields.in_cinematic);
        assert_eq!(fields.saved_game_speed, 1.5);
        assert_eq!(fields.time_of_day, 0.75);
        let (sun, moon) = crate::scenario::player_effects::daylight(0.75);
        let xyz = |v: ee_base::math::types::GeVector| [v.x, v.y, v.z];
        assert_eq!(xyz(fields.sun_direction), xyz(sun));
        assert_eq!(xyz(fields.moon_direction), xyz(moon));
        assert!(!other.world_record.in_cinematic);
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
        let mut rts = EeRtsWorldFields { map: Some(first), num_players: 2, ..Default::default() };
        rts.players[1] = Some(player_id);
        let fields = EeWorldFields { current_player: 1, ..Default::default() };
        world.publish(PublishedWorld::standalone(rts, fields, Default::default(), Default::default()));
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let token = WorldRead::borrowed(&world);
        let live = token.arena_view().unwrap();
        assert_eq!(live.current_player().unwrap().key(), player_id);
        assert_eq!(live.map().unwrap().key(), Some(first));
        let header = WorldView::header_of(&world).unwrap();
        assert_eq!(header.current_player_key(), Some(player_id));
        assert_eq!(header.map_handle(), Some(first));
        assert_eq!(header.in_arena(&world).map().unwrap().key(), Some(first));
        let other = World::new();
        assert!(header.in_arena(&other).current_player().is_none());
        assert!(header.in_arena(&other).map().is_none());
    }
}
