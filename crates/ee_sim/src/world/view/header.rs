//! Published headers copy each record under its owner's lock. No borrowed
//! host record survives the call, and a publication carries no arena access.

use super::{EeAppOptionsFields, EeRtsWorldFields, EeWorldFields};
use crate::world::game_hooks::{ScenarioHeader, SharedWorld};

use parking_lot::RwLock;
use std::sync::{Arc, Weak};

/// Show the reader a session's record in place, once. Most readers want one member of it.
pub type ShowRecord<R> = fn(&SharedWorld, &mut dyn FnMut(&R));

/// A session's copy operations. Each function reads only the supplied owner.
#[derive(Debug)]
pub struct HeaderReaders {
    pub rts: ShowRecord<EeRtsWorldFields>,
    pub fields: ShowRecord<EeWorldFields>,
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
enum Source {
    Host { session: Weak<SharedWorld>, readers: &'static HeaderReaders },
    Standalone(Arc<RwLock<OwnedHeader>>),
}

/// Numeric identities are used for comparison only. The host reads via
/// session-bound functions, and standalone games own all four records.
#[derive(Clone, Debug)]
pub struct WorldRecords {
    source: Source,
}

impl WorldRecords {
    pub(super) fn host(session: &Arc<SharedWorld>, readers: &'static HeaderReaders) -> Self {
        Self { source: Source::Host { session: Arc::downgrade(session), readers } }
    }

    pub fn standalone(
        rts: EeRtsWorldFields,
        fields: EeWorldFields,
        options: EeAppOptionsFields,
        lobby: EeAppOptionsFields,
    ) -> Self {
        let owned = Arc::new(RwLock::new(OwnedHeader { rts, fields, options, lobby }));
        Self { source: Source::Standalone(owned) }
    }

    pub(super) fn same_source(&self, other: &Self) -> bool {
        match (&self.source, &other.source) {
            (Source::Host { session: a, readers: x }, Source::Host { session: b, readers: y }) => {
                a.ptr_eq(b) && std::ptr::eq(*x, *y)
            }
            (Source::Standalone(a), Source::Standalone(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn standalone_header(&self) -> &RwLock<OwnedHeader> {
        let Source::Standalone(records) = &self.source else { panic!("expected standalone world records") };
        records
    }

    pub fn replace_standalone_rts(&self, rts: EeRtsWorldFields) {
        self.standalone_header().write().rts = rts;
    }

    pub fn replace_standalone_fields(&self, fields: EeWorldFields) {
        self.standalone_header().write().fields = fields;
    }

    /// Publish changed lobby settings without replacing the source observed by an ongoing grant.
    pub fn replace_standalone_lobby_options(&self, options: EeAppOptionsFields) {
        self.standalone_header().write().lobby = options;
    }

    fn project(&self, change: ScenarioHeader) {
        match &self.source {
            Source::Host { session, .. } => {
                let Some(session) = session.upgrade() else { return };
                match change {
                    ScenarioHeader::Speed(speed) => session.rts_record.write().mGameSpeed = speed,
                    change => change.set_field(&mut session.world_record.write()),
                }
            }
            Source::Standalone(records) => {
                let header = &mut *records.write();
                match change {
                    ScenarioHeader::Speed(speed) => header.rts.mGameSpeed = speed,
                    change => change.set_field(&mut header.fields),
                }
            }
        }
    }

    /// Read a record in place; a session that ended reads as an empty record.
    fn with<R: Default, T>(
        &self,
        host: impl FnOnce(&HeaderReaders) -> ShowRecord<R>,
        owned: impl FnOnce(&OwnedHeader) -> &R,
        read: impl FnOnce(&R) -> T,
    ) -> T {
        match &self.source {
            Source::Host { session, readers } => {
                let Some(owner) = session.upgrade() else { return read(&R::default()) };
                let mut read = Some(read);
                let mut value = None;
                host(readers)(&owner, &mut |record| value = read.take().map(|read| read(record)));
                value.expect("a header reader shows its record once")
            }
            Source::Standalone(records) => read(owned(&records.read())),
        }
    }

    fn read<T: Default>(
        &self,
        host: impl FnOnce(&HeaderReaders, &SharedWorld) -> T,
        owned: impl FnOnce(&OwnedHeader) -> T,
    ) -> T {
        match &self.source {
            Source::Host { session, readers } => {
                session.upgrade().map(|owner| host(readers, &owner)).unwrap_or_default()
            }
            Source::Standalone(records) => owned(&records.read()),
        }
    }
}

impl ScenarioHeader {
    fn set_field(self, fields: &mut EeWorldFields) {
        match self {
            Self::Cinematic(enabled) => fields.mInCinematic = enabled,
            Self::SavedSpeed(speed) => fields.mSavedGameSpeed = speed,
            Self::Speed(_) => unreachable!("the game speed is a field of the RTS record"),
            Self::Daylight(hour) => {
                let (sun, moon) = crate::scenario::player_effects::daylight(hour);
                fields.mTimeOfDay = hour;
                fields.mSunDirection = sun;
                fields.mMoonDirection = moon;
            }
        }
    }
}

impl crate::World {
    /// Whether a game has published its header. A standalone match can run without one.
    pub fn published(&self) -> Option<Header> {
        self.published_rts.as_ref().map(Header::new)
    }

    /// A scenario's change to the header, visible to its next instruction.
    pub(crate) fn project_header(&mut self, change: ScenarioHeader) {
        self.published_rts.as_ref().expect("a scenario requires a published header").records.project(change);
    }
}

/// Says that the World of an operation has a published header, across the operation's edits. It holds no record:
/// [`Header::of`] reads the World as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Header {
    session: usize,
}

impl Header {
    pub(super) fn new(published: &super::PublishedWorld) -> Self {
        Self { session: published.clock.session() }
    }

    /// The current records of `world`, which must be the World of the session this header came from.
    #[track_caller]
    pub fn of(self, world: &crate::World) -> super::WorldView<'_> {
        let published = world.published_rts.as_ref().expect("the World has no published header");
        debug_assert_eq!(self.session, published.clock.session(), "a header of another session");
        super::WorldView::at(published)
    }
}

#[derive(Clone, Copy)]
pub(super) enum HeaderRef<'t> {
    Published(&'t WorldRecords),
    #[cfg(test)]
    Fixture(&'t crate::world::view_tests::FakeWorld),
}

impl HeaderRef<'_> {
    pub(super) fn handle(self) -> usize {
        match self {
            Self::Published(records) => match &records.source {
                Source::Host { session, .. } => session.upgrade().map_or(0, |owner| owner.host_world_id()),
                // A world publishes one header, so any handle but zero says all of it.
                Source::Standalone(_) => 1,
            },
            #[cfg(test)]
            Self::Fixture(_) => crate::world::view_tests::FAKE_HEADER,
        }
    }

    pub(super) fn with_rts<T>(self, read: impl FnOnce(&EeRtsWorldFields) -> T) -> T {
        match self {
            Self::Published(records) => records.with(|r| r.rts, |o| &o.rts, read),
            #[cfg(test)]
            Self::Fixture(f) => read(&f.rts),
        }
    }

    pub(super) fn with_fields<T>(self, read: impl FnOnce(&EeWorldFields) -> T) -> T {
        match self {
            Self::Published(records) => records.with(|r| r.fields, |o| &o.fields, read),
            #[cfg(test)]
            Self::Fixture(f) => read(&f.fields),
        }
    }

    pub(super) fn rts(self) -> EeRtsWorldFields {
        self.with_rts(|rts| *rts)
    }

    pub(super) fn fields(self) -> EeWorldFields {
        self.with_fields(|fields| *fields)
    }

    pub(super) fn game_options(self) -> EeAppOptionsFields {
        match self {
            Self::Published(records) => records.read(|r, s| (r.game_options)(s), |o| o.options),
            #[cfg(test)]
            Self::Fixture(f) => f.options,
        }
    }

    pub(super) fn lobby_options(self) -> EeAppOptionsFields {
        match self {
            Self::Published(records) => records.read(|r, s| (r.lobby_options)(s), |o| o.lobby),
            #[cfg(test)]
            Self::Fixture(f) => f.lobby,
        }
    }
}

#[derive(Debug)]
struct OwnedHeader {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::view::{PublishedWorld, WorldRead};

    #[test]
    fn host_reads_follow_only_the_publishing_session_and_do_not_keep_it_alive() {
        static READERS: HeaderReaders = HeaderReaders {
            rts: |s, read| {
                read(&EeRtsWorldFields { mNumPlayers: if s.shutting_down() { 1 } else { 2 }, ..Default::default() })
            },
            fields: |s, read| read(&EeWorldFields { mClearing: s.shutting_down(), ..Default::default() }),
            game_options: |_| EeAppOptionsFields { mDifficulty: 3, ..Default::default() },
            lobby_options: |_| EeAppOptionsFields { mDifficulty: 7, ..Default::default() },
        };
        let owner = Arc::new(SharedWorld::default());
        let other = Arc::new(SharedWorld::default());
        let publication = PublishedWorld::host(&owner, &READERS);
        let other_publication = PublishedWorld::host(&other, &READERS);
        assert!(!publication.records.same_source(&other_publication.records));
        assert!(publication.records.same_source(&PublishedWorld::host(&owner, &READERS).records));
        let token = WorldRead::records_only(&publication);
        let view = token.view().unwrap();
        let before = view.rts();
        other.begin_shutdown();
        assert!(!view.fields().get().mClearing);
        assert_eq!(view.game_options().get().mDifficulty, 3);
        assert_eq!(view.lobby_options().get().mDifficulty, 7);
        owner.begin_shutdown();
        assert!(view.fields().get().mClearing);
        assert_eq!(view.num_players(), 1);
        assert_eq!(before.get().mNumPlayers, 2);
        drop(owner);
        assert_eq!(view.handle(), 0);
        assert_eq!(view.num_players(), 0);
        assert_eq!(view.game_options().get().mDifficulty, 0);
    }

    #[test]
    fn retained_standalone_copies_preserve_handles_and_observe_explicit_edits() {
        let mut rts = EeRtsWorldFields { mNumPlayers: 2, ..Default::default() };
        rts.mPlayers[1] = 41;
        rts.mMap = 51;
        let mut fields = EeWorldFields { mScenarioManager: 61, ..Default::default() };
        let records = WorldRecords::standalone(rts, fields, Default::default(), Default::default());
        let retained = records.clone();
        assert!(records.same_source(&retained));
        assert!(!records.same_source(&WorldRecords::standalone(rts, fields, Default::default(), Default::default())));
        let header = HeaderRef::Published(&retained);
        let before = header.rts();
        assert_eq!(before.mPlayers[1], 41);
        assert_eq!(before.mMap, 51);
        assert_eq!(header.fields().mScenarioManager, 61);
        rts.mNumPlayers = 3;
        fields.mInCinematic = true;
        assert_eq!(header.rts().mNumPlayers, 2);
        assert!(!header.fields().mInCinematic);
        records.replace_standalone_rts(rts);
        records.replace_standalone_fields(fields);
        assert_eq!(header.rts().mNumPlayers, 3);
        assert!(header.fields().mInCinematic);
        assert_eq!(before.mNumPlayers, 2);
    }

    #[test]
    fn scenario_edits_change_only_the_owned_header_and_keep_daylight_consistent() {
        use crate::world::game_hooks::ScenarioHeader;
        let empty =
            || WorldRecords::standalone(Default::default(), Default::default(), Default::default(), Default::default());
        let records = empty();
        let other = empty();
        let retained = records.clone();
        let header = HeaderRef::Published(&retained);
        records.project(ScenarioHeader::SavedSpeed(1.5));
        records.project(ScenarioHeader::Speed(2.0));
        records.project(ScenarioHeader::Cinematic(true));
        records.project(ScenarioHeader::Daylight(0.75));
        assert_eq!(header.rts().mGameSpeed, 2.0);
        let fields = header.fields();
        assert!(fields.mInCinematic);
        assert_eq!(fields.mSavedGameSpeed, 1.5);
        assert_eq!(fields.mTimeOfDay, 0.75);
        let (sun, moon) = crate::scenario::player_effects::daylight(0.75);
        let xyz = |v: ee_base::math::types::GeVector| [v.x, v.y, v.z];
        assert_eq!(xyz(fields.mSunDirection), xyz(sun));
        assert_eq!(xyz(fields.mMoonDirection), xyz(moon));
        assert!(!HeaderRef::Published(&other).fields().mInCinematic);
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_header_refuses_the_world_of_another_session() {
        let publish = |world: &mut crate::World| {
            let records = WorldRecords::standalone(
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            );
            world.published_rts = Some(PublishedWorld::new(records, &world.shared));
            world.published().unwrap()
        };
        let mut old = crate::World::new();
        let header = publish(&mut old);
        assert_eq!(header.of(&old).num_players(), 0);
        let mut new = crate::World::new();
        publish(&mut new);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| header.of(&new).num_players())).is_err());
    }

    #[test]
    fn arena_view_resolves_only_the_published_handles_in_the_supplied_world() {
        use crate::world::{Map, Player};
        let mut world = crate::World::new();
        let first = world.install_map(Box::new(Map::new(1.)));
        let active = world.install_map(Box::new(Map::new(1.)));
        assert_ne!(first, active);
        let mut player = Box::new(Player::new());
        let player_id = world.name_player(&mut player);
        let mut rts = EeRtsWorldFields { mMap: first as usize, mNumPlayers: 2, ..Default::default() };
        rts.mPlayers[1] = player_id.raw();
        let fields = EeWorldFields { mCurrentPlayer: 1, ..Default::default() };
        let published = PublishedWorld::new(
            WorldRecords::standalone(rts, fields, Default::default(), Default::default()),
            &world.shared,
        );
        world.published_rts = Some(published.clone());
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let token = WorldRead::borrowed(&world);
        let live = token.arena_view().unwrap();
        assert_eq!(live.current_player().unwrap().key(), player_id);
        assert_eq!(live.map().unwrap().handle(), first);
        let records = WorldRead::records_only(&published);
        let header = records.view().unwrap();
        assert_eq!(header.current_player_handle(), Some(player_id.raw_u64()));
        assert_eq!(header.map_handle(), Some(first));
        assert_eq!(header.in_arena(&world).map().unwrap().handle(), first);
        let other = crate::World::new();
        assert!(header.in_arena(&other).current_player().is_none());
        assert!(header.in_arena(&other).map().is_none());
    }
}
