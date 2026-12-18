//! Published headers copy each record under its owner's lock. No borrowed
//! host record survives the call, and a publication carries no arena access.

use super::{EeAppOptionsFields, EeRtsWorldFields, EeWorldFields};
use crate::world::game_hooks::SharedWorld;
use ee_base::math::types as m;
use parking_lot::RwLock;
use std::sync::{Arc, Weak};

/// A session's copy operations. Each function reads only the supplied owner.
#[derive(Debug)]
pub struct HeaderReaders {
    pub rts: fn(&SharedWorld) -> EeRtsWorldFields,
    pub fields: fn(&SharedWorld) -> EeWorldFields,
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
        let owned = Arc::new(RwLock::new(OwnedHeader { rts: rts.into(), fields: fields.into(), options, lobby }));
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
        self.standalone_header().write().rts = rts.into();
    }

    pub fn replace_standalone_fields(&self, fields: EeWorldFields) {
        self.standalone_header().write().fields = fields.into();
    }

    /// Publish changed lobby settings without replacing the source observed by an ongoing grant.
    pub fn replace_standalone_lobby_options(&self, options: EeAppOptionsFields) {
        self.standalone_header().write().lobby = options;
    }

    pub(super) fn project(&self, change: crate::world::game_hooks::ScenarioHeader) {
        use crate::world::game_hooks::ScenarioHeader;
        let mut header = self.standalone_header().write();
        match change {
            ScenarioHeader::Cinematic(enabled) => header.fields.mInCinematic = enabled,
            ScenarioHeader::SavedSpeed(speed) => header.fields.mSavedGameSpeed = speed,
            ScenarioHeader::Speed(speed) => header.rts.mGameSpeed = speed,
            ScenarioHeader::Daylight(hour) => {
                let (sun, moon) = crate::scenario::player_effects::daylight(hour);
                header.fields.mTimeOfDay = hour;
                header.fields.mSunDirection = sun;
                header.fields.mMoonDirection = moon;
            }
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
                Source::Host { session, .. } => session.upgrade().map_or(0, |owner| owner.host_world_ptr().addr()),
                Source::Standalone(records) => Arc::as_ptr(records).addr(),
            },
            #[cfg(test)]
            Self::Fixture(f) => crate::world::view_tests::addr(f),
        }
    }

    pub(super) fn rts(self) -> EeRtsWorldFields {
        match self {
            Self::Published(records) => records.read(|r, s| (r.rts)(s), |o| o.rts.into()),
            #[cfg(test)]
            Self::Fixture(f) => f.rts,
        }
    }

    pub(super) fn fields(self) -> EeWorldFields {
        match self {
            Self::Published(records) => records.read(|r, s| (r.fields)(s), |o| o.fields.into()),
            #[cfg(test)]
            Self::Fixture(f) => f.fields,
        }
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
    rts: OwnedRts,
    fields: OwnedFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

// The ABI records contain opaque pointers. Store each link as an inert
// number, and keep the scalar fields typed. Exhaustive construction in the
// reverse conversion catches any new fields added to the ABI.
macro_rules! owned_record {
    ($name:ident, $abi:ident, [$($link:ident),*], [$($array:ident),*], {$($field:ident: $ty:ty,)*}) => {
        #[allow(non_snake_case)]
        #[derive(Clone, Copy, Debug)]
        struct $name { $($link: usize,)* $($array: [usize; super::EE_WORLD_PLAYER_SLOTS],)* $($field: $ty,)* }
        impl From<$abi> for $name {
            fn from(record: $abi) -> Self {
                Self { $($link: record.$link.addr(),)* $($array: record.$array.map(|p| p.addr()),)* $($field: record.$field,)* }
            }
        }
        impl From<$name> for $abi {
            fn from(record: $name) -> Self {
                Self {
                    $($link: std::ptr::without_provenance_mut(record.$link),)*
                    $($array: record.$array.map(std::ptr::without_provenance_mut),)*
                    $($field: record.$field,)*
                }
            }
        }
    };
}

owned_record!(OwnedRts, EeRtsWorldFields, [mLock, mMap], [mPlayers], {
    mGameSpeed: f32,
    mCameraYaw: f32,
    mCameraPitch: f32,
    mNumPlayers: u32,
    mPopulationLimit: i32,
    mPlayerPopulationLimit: i32,
    mTransformation: m::GeTransformation,
    mLine: m::Ge3DLine,
});

owned_record!(OwnedFields, EeWorldFields, [mEffectManager, mScenarioManager, mEnvironmentManager, mCalamityHelper], [], {
    mReservedGhostLock: usize,
    mReservedInfluenceTable: usize,
    mUB30: [i32; 10],
    mUB58: i32,
    mReservedAreaIds: [u32; 2],
    mSavedGameSpeed: f32,
    mTimeOfDay: f32,
    mWindYaw: f32,
    mReservedCollisionFlags: i32,
    mUB80: i32,
    mCurrentPlayer: i32,
    mNumberOfWondersToWin: u32,
    mMaxPlayers: i32,
    mStartTime: i32,
    mLagStatus: u16,
    mVictoryEnabled: bool,
    mGameScreenActive: bool,
    mLoadingSavedGame: bool,
    mClearing: bool,
    mCheatsEnabled: bool,
    mUnitImprovementsAllowed: bool,
    mShowCollisionSpheres: bool,
    mBB9D: bool,
    mReservedSelectionFlag: bool,
    mTeamsLocked: bool,
    mInCinematic: bool,
    mMediaLoaded: bool,
    mUserPaused: bool,
    mLoadingPlayerMedia: bool,
    mUsingCarbon: bool,
    mU928: m::GeVector,
    mU934: m::GeVector,
    mU940: m::GeTransformation,
    mMoonDirection: m::GeVector,
    mSunDirection: m::GeVector,
    mWindDirection: m::GeVector,
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::view::{PublishedWorld, WorldRead};

    #[test]
    fn host_reads_follow_only_the_publishing_session_and_do_not_keep_it_alive() {
        static READERS: HeaderReaders = HeaderReaders {
            rts: |s| EeRtsWorldFields { mNumPlayers: if s.shutting_down() { 1 } else { 2 }, ..Default::default() },
            fields: |s| EeWorldFields { mClearing: s.shutting_down(), ..Default::default() },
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
        rts.mPlayers[1] = std::ptr::without_provenance_mut(41);
        rts.mMap = std::ptr::without_provenance_mut(51);
        let mut fields = EeWorldFields { mScenarioManager: std::ptr::without_provenance_mut(61), ..Default::default() };
        let records = WorldRecords::standalone(rts, fields, Default::default(), Default::default());
        let retained = records.clone();
        assert!(records.same_source(&retained));
        assert!(!records.same_source(&WorldRecords::standalone(rts, fields, Default::default(), Default::default())));
        let header = HeaderRef::Published(&retained);
        let before = header.rts();
        assert_eq!(before.mPlayers[1].addr(), 41);
        assert_eq!(before.mMap.addr(), 51);
        assert_eq!(header.fields().mScenarioManager.addr(), 61);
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
        let xyz = |v: m::GeVector| [v.x, v.y, v.z];
        assert_eq!(xyz(fields.mSunDirection), xyz(sun));
        assert_eq!(xyz(fields.mMoonDirection), xyz(moon));
        assert!(!HeaderRef::Published(&other).fields().mInCinematic);
    }

    #[test]
    fn arena_view_resolves_only_the_published_handles_in_the_supplied_world() {
        use crate::world::{Map, Player};
        let mut world = crate::World::new();
        let first = world.install_map(Box::new(Map::new(1.)));
        let active = world.install_map(Box::new(Map::new(1.)));
        assert_ne!(first, active);
        let player = Box::new(Player::new());
        let player_id = player.as_handle();
        let mut rts = EeRtsWorldFields {
            mMap: std::ptr::without_provenance_mut(first as usize),
            mNumPlayers: 2,
            ..Default::default()
        };
        rts.mPlayers[1] = std::ptr::without_provenance_mut(player_id as usize);
        let fields = EeWorldFields { mCurrentPlayer: 1, ..Default::default() };
        let published = PublishedWorld::new(
            WorldRecords::standalone(rts, fields, Default::default(), Default::default()),
            &world.shared,
        );
        world.published_rts = Some(published.clone());
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let token = WorldRead::borrowed(&world);
        let live = token.arena_view().unwrap();
        assert_eq!(live.current_player().unwrap().handle(), player_id);
        assert_eq!(live.map().unwrap().handle(), first);
        let records = WorldRead::records_only(&published);
        let header = records.view().unwrap();
        assert_eq!(header.current_player_handle(), Some(player_id));
        assert_eq!(header.map_handle(), Some(first));
        assert_eq!(header.in_arena(&world).map().unwrap().handle(), first);
        let other = crate::World::new();
        assert!(header.in_arena(&other).current_player().is_none());
        assert!(header.in_arena(&other).map().is_none());
    }
}
