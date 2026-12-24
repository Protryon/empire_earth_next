//! Read-only projections of simulation records. Unit, player, class, map,
//! stats and tile views borrow their records directly. A unit's links are
//! resolved in its arena. Holding a session token alone does not extend
//! the lifetime of a record beyond its owner's read closure.
//!
//! The header is the game's own record of the session. The World owns it. An operation that edits the World
//! keeps a [`Header`] and reads the records again after each edit.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{
    GoalId, GroupId, HandleKey, HerdHandle, MapHandle, PatrolGroupId, PlayerHandle, StatsHandle, TileHandle,
    TownHandle, UnitClassHandle, UnitHandle,
};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::world::game_hooks::{Access, GameWorld, Host, ScriptCommand, WorldStore};
use crate::world::unit::UnitKey;
use std::marker::PhantomData;

use crate::app::options_fields::EeAppOptionsFields;
use crate::records::{EeRtsWorldFields, EeWorldFields};
use crate::units::physics_save::EeUnitsPhysicsSaved;
use crate::units::player_lists::EeUnitsPlayerLists;
use crate::units::player_objects::EeUnitsPlayerObjects;
use crate::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};
use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

// `RTSUnit::mObjectKind`'s values: an `EEUnit`, an `EEComplexUnit` (0: an `RTSUnit`).
use crate::units::hidden::HiddenFlags;
use crate::units::kinds::{EE_OBJECT_COMPLEX_UNIT as OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT as OBJECT_UNIT};
/// The world's player slots (`RTSWorld::mPlayers`).
pub const EE_WORLD_PLAYER_SLOTS: usize = 17;

/// A thread-bound read token borrowed by every view. No separate end operation
/// exists, so a caller cannot accidentally end another live token.
///
/// ```compile_fail,E0277
/// fn move_read(token: ee_sim::world::WorldRead) {
///     std::thread::spawn(move || drop(token));
/// }
/// ```
///
/// ```compile_fail,E0382
/// fn end_twice(token: ee_sim::world::WorldRead) {
///     drop(token);
///     drop(token);
/// }
/// ```
///
/// ```compile_fail,E0515
/// use ee_sim::world::{UnitView, WorldRead};
/// fn escape<'a>(token: WorldRead, unit: u64) -> Option<UnitView<'a>> {
///     token.with_unit(unit, |view| view)
/// }
/// ```
#[must_use = "hold this token while reading world views"]
pub struct WorldRead<'w> {
    /// The header of the World the token was made for, if that was published.
    header: Option<Header>,
    handles: RecordRead<'w>,
}

impl<'w> std::ops::Deref for WorldRead<'w> {
    type Target = RecordRead<'w>;

    fn deref(&self) -> &Self::Target {
        &self.handles
    }
}

/// Lifetime and thread checks for live handle views. Queries on an existing
/// handle have no need to fetch the game's published RTS or lobby records.
/// The caller still owns simulation access for the duration of the scope.
#[must_use]
pub struct RecordRead<'w> {
    session: ReadSession<'w>,
    _thread: PhantomData<std::rc::Rc<()>>,
    #[cfg(debug_assertions)]
    owner: std::thread::ThreadId,
}

/// Which publication an operation belongs to, if its World had one. Mint a new
/// thread-bound read token on each callback. No player or tile is retained.
#[derive(Clone)]
pub(crate) struct WorldPublication {
    records: Option<Publication>,
}

enum ReadSession<'w> {
    Borrowed(&'w crate::World),
    Resources(std::sync::Arc<super::game_hooks::SharedWorld>),
    /// A caller before installation can probe for a unit without creating a world.
    Uninstalled,
    /// Pin only the arena identity. Every projection still borrows the live store.
    Live(&'w WorldStore),
    Host(&'w dyn Host),
    StandaloneVm(std::rc::Weak<WorldStore>),
    #[cfg(any(test, feature = "test-world"))]
    Fixture(&'w dyn GameWorld),
}

impl<'w> ReadSession<'w> {
    #[track_caller]
    fn bind(owner: &'w dyn GameWorld) -> Self {
        match owner.access(std::panic::Location::caller()) {
            Access::Standalone(store) => Self::Live(store),
            Access::Connected(host) => Self::Host(host),
            Access::StandaloneVm(store) => Self::StandaloneVm(store.clone()),
            Access::ScriptCommand(command) => Self::Live(&command.0),
            #[cfg(any(test, feature = "test-world"))]
            Access::Fixture => Self::Fixture(owner),
        }
    }
}

impl<'w> RecordRead<'w> {
    fn new(session: ReadSession<'w>) -> Self {
        Self {
            session,
            _thread: PhantomData,
            #[cfg(debug_assertions)]
            owner: std::thread::current().id(),
        }
    }

    /// Live unit and group links always resolve against this session.
    #[cfg(test)]
    #[track_caller]
    pub(crate) fn scope_for<R>(owner: &'w dyn GameWorld, read: impl FnOnce(&Self) -> R) -> R {
        read(&Self::new(ReadSession::bind(owner)))
    }
}

impl WorldPublication {
    /// A replay belongs to the original publication.
    #[cfg(not(test))]
    pub(crate) fn matches_world(&self, world: &crate::World) -> bool {
        match (&self.records, &world.publication) {
            (Some(old), Some(current)) => old.same(current),
            (None, None) => true,
            _ => false,
        }
    }

    /// The header, for an operation that edits the World between its reads.
    pub(crate) fn header(&self) -> Option<Header> {
        self.records.as_ref().map(Publication::header)
    }

    /// The records of this publication in the World it belongs to.
    pub(crate) fn view_in<'a>(&self, world: &'a crate::World) -> Option<WorldView<'a>> {
        self.header().map(|header| header.of(world))
    }

    pub(crate) fn for_player(player: Option<PlayerView<'_>>) -> Self {
        let records = player.and_then(|p| p.player().publication.clone());
        Self { records }
    }

    pub(crate) fn from_world(world: &crate::World) -> Self {
        Self { records: world.publication.clone() }
    }

    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self { records: None }
    }

    /// The publication of the World a token was made for.
    #[cfg(not(test))]
    pub(crate) fn of_token(token: &WorldRead<'_>, world: &crate::World) -> Self {
        Self { records: token.header.and(world.publication.clone()) }
    }

    /// Bind a fresh script callback to a weak store on the current thread.
    pub(crate) fn read_for_vm(self, store: &std::rc::Weak<WorldStore>) -> WorldRead<'static> {
        WorldRead { header: self.header(), handles: RecordRead::new(ReadSession::StandaloneVm(store.clone())) }
    }

    #[track_caller]
    pub(crate) fn read_for(self, owner: &dyn GameWorld) -> WorldRead<'_> {
        WorldRead { header: self.header(), handles: RecordRead::new(ReadSession::bind(owner)) }
    }
}

/// Published player slots can differ from installed players while loading.
#[derive(Clone, Copy)]
pub enum PlayerSlots {
    Published,
    Installed,
    /// All arena slots, even before a matching RTS roster is published.
    AllInstalled,
}

/// A diagnostic projection of ordered player chains. Copy the needed data
/// here and run model access, game callbacks or save operations afterwards.
pub trait PlayerUnitScan {
    /// Return false to stop before the first player, e.g. on a missing map.
    /// An all-installed scan can run before the RTS world is published.
    fn begin(&mut self, _arena: &crate::World, _published: Option<&WorldView<'_>>) -> bool {
        true
    }

    fn player<'a>(&mut self, world: &'a crate::World, slot: usize, units: impl Iterator<Item = UnitView<'a>>);
}

impl PlayerSlots {
    pub(super) fn scan_in<'a>(
        self,
        arena: &'a crate::World,
        published: Option<&WorldView<'a>>,
        first: usize,
        scan: &mut impl PlayerUnitScan,
    ) -> bool {
        let end = match (self, published) {
            (Self::AllInstalled, _) => EE_WORLD_PLAYER_SLOTS,
            (_, Some(world)) => world.num_players() as usize,
            (_, None) => return false,
        };
        if !scan.begin(arena, published) {
            return false;
        }
        for slot in first..end {
            let player = match self {
                Self::Published => published.and_then(|p| p.in_arena(arena).player(slot)),
                Self::Installed | Self::AllInstalled => {
                    crate::ids::PlayerId::from_index(slot).and_then(|id| PlayerView::from_world(arena, id))
                }
            };
            if let Some(player) = player {
                scan.player(arena, slot, player.units_in(arena));
            }
        }
        true
    }
}

impl RecordRead<'_> {
    pub fn arena(&self) -> Option<&crate::World> {
        if let ReadSession::Borrowed(world) = self.session {
            Some(world)
        } else {
            None
        }
    }

    /// Visit nonempty slots in RTS order under one arena borrow. A game's
    /// neutral player occupies slot zero. Do not renumber holes or skip
    /// empty unit chains, which delimit players in capture output.
    pub fn scan_player_units(&self, slots: PlayerSlots, first: usize, scan: &mut impl PlayerUnitScan) -> bool {
        self.inspect(|arena| {
            let world = WorldView::header_of(arena);
            Some(slots.scan_in(arena, world.as_ref(), first, scan))
        })
        .unwrap_or(false)
    }

    /// Resolve a live key under the store borrow. Only the result escapes.
    pub fn with_unit<R>(&self, key: impl Into<UnitKey>, read: impl FnOnce(UnitView<'_>) -> R) -> Option<R> {
        if matches!(self.session, ReadSession::Uninstalled) {
            return None;
        }
        self.inspect(|arena| UnitView::from_world_key(arena, key).map(read))
    }

    /// Token-backed unit views must validate each link in the live arena.
    #[track_caller]
    pub(crate) fn inspect<R>(&self, read: impl FnOnce(&crate::World) -> Option<R>) -> Option<R> {
        match self.session {
            ReadSession::Borrowed(world) => read(world),
            ReadSession::Live(store) => store.inspect(read),
            ReadSession::Host(host) => host.inspect(std::panic::Location::caller(), read),
            ReadSession::StandaloneVm(ref store) => store.upgrade()?.inspect(read),
            #[cfg(any(test, feature = "test-world"))]
            ReadSession::Fixture(owner) => owner.inspect(read),
            _ => panic!("unit and group views require a world owner"),
        }
    }
}

impl<'w> WorldRead<'w> {
    /// Preserve published records and shared resources without retaining an arena borrow.
    pub fn for_outputs(world: &crate::World) -> WorldRead<'static> {
        WorldRead { header: world.published(), handles: RecordRead::new(ReadSession::Resources(world.shared.clone())) }
    }

    /// Resolve projections directly in the caller's arena for the lifetime of this borrow.
    pub fn borrowed(world: &'w crate::World) -> Self {
        Self { header: world.published(), handles: RecordRead::new(ReadSession::Borrowed(world)) }
    }

    /// Only for a Rust command between Lua argument parsing and returning
    /// its result. The token and the player mutation must share one store.
    #[track_caller]
    pub(crate) fn script_command(&self, owner: &dyn GameWorld) -> Option<ScriptCommand> {
        let ReadSession::StandaloneVm(store) = &self.handles.session else { return None };
        let Access::StandaloneVm(actual) = owner.access(std::panic::Location::caller()) else {
            panic!("missing Lua command owner");
        };
        assert!(store.ptr_eq(actual), "foreign Lua command owner");
        Some(ScriptCommand(store.upgrade().expect("closed Lua session")))
    }

    /// Bind media setup to the session that admitted this effect. A retained
    /// header alone cannot supply random draws. No arena borrow spans loading.
    pub fn effect_media_setup<'a>(
        &'a self,
        resources: &'a super::game_hooks::EffectResources,
        effect: impl Into<Option<super::graphic_effects::GraphicEffectId>>,
    ) -> Option<super::graphic_effects::EffectMediaSetup<'a>> {
        let session = match &self.handles.session {
            ReadSession::Resources(resources) => resources.clone(),
            ReadSession::Borrowed(world) => world.shared.clone(),
            ReadSession::Live(store) => store.shared(),
            ReadSession::Host(host) => host.session().clone(),
            ReadSession::StandaloneVm(store) => store.upgrade()?.shared(),
            #[cfg(any(test, feature = "test-world"))]
            ReadSession::Fixture(owner) => owner.inspect(|world| world.shared.clone()),
            ReadSession::Uninstalled => return None,
        };
        session.effect_media_setup(resources, effect)
    }

    /// The header, for an operation that edits the World between its reads.
    pub fn header(&self) -> Option<Header> {
        self.header
    }

    /// The published header of `world`, the World of this read.
    pub fn view_in<'a>(&self, world: &'a crate::World) -> Option<WorldView<'a>> {
        self.header.map(|header| header.of(world))
    }

    /// Resolve live links only when the token directly borrows the arena.
    /// With a store-backed token use the store's read closure instead.
    pub fn arena_view(&self) -> Option<ArenaView<'_>> {
        let world = self.handles.arena()?;
        Some(self.view_in(world)?.in_arena(world))
    }

    /// Read the specified store. Arena operations borrow the store for each read
    /// closure. A callback that already borrows the world can use
    /// [WorldRead::borrowed] to avoid taking a second borrow.
    pub fn from_store(store: &'w WorldStore) -> Self {
        Self { header: Some(Header::of_session(&store.shared())), handles: RecordRead::new(ReadSession::Live(store)) }
    }

    /// The same for a World whose store the host does not lend.
    pub fn from_host(host: &'w dyn Host) -> Self {
        Self { header: Some(Header::of_session(host.session())), handles: RecordRead::new(ReadSession::Host(host)) }
    }

    /// A live session may have arena objects before an RTS world is published.
    #[track_caller]
    pub fn unpublished_for(owner: &'w dyn GameWorld) -> Self {
        Self { header: None, handles: RecordRead::new(ReadSession::bind(owner)) }
    }

    /// Before installation, unit probes return None and no implicit world is created.
    pub fn unpublished() -> WorldRead<'static> {
        WorldRead { header: None, handles: RecordRead::new(ReadSession::Uninstalled) }
    }
}

#[test]
fn a_header_shows_the_clock_of_its_world_while_a_worker_is_registered() {
    let header = super::view_tests::FakeWorld::default();
    let mut world = crate::World::new();
    world.publish(WorldView::fixture(&header).fixture_records());
    let header = world.published().unwrap();
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 35, ..world.saved_physics() });
    assert!(header.of(&world).physics().is_none());
    assert_eq!(header.of(&world).game_time(), 0);
    world.publish_clock();
    assert_eq!(header.of(&world).game_time(), 35);
    let frozen = header.of(&world).physics().unwrap();
    world.set_time_of_day_running(true);
    assert!(header.of(&world).physics().unwrap().time_of_day_runs);
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 89, tick_time_ms: 12, ..world.saved_physics() });
    assert_eq!(header.of(&world).tick_ms(), 12);
    assert_eq!((frozen.game_time, header.of(&world).game_time()), (35, 89));
    world.retire_clock();
    assert!(header.of(&world).physics().is_none());
}

impl Drop for RecordRead<'_> {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        debug_assert_eq!(self.owner, std::thread::current().id(), "read token ended on another thread");
    }
}

/// One of the Rust records inside a viewed object (the record types of this module's siblings), read member by
/// member with [`Record::get`]; never a raw offset calculation.
pub struct Record<'t, T> {
    value: &'t T,
}

impl<T> Clone for Record<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Record<'_, T> {}

impl<'t, T> Record<'t, T> {
    pub(crate) fn from_ref(value: &'t T) -> Self {
        Self { value }
    }
    pub fn get(&self) -> &'t T {
        self.value
    }
}

// ---- the views (partitioned by Phase 3 family ownership: WP-A..E)

// ============================================================================
// WP-E: Units (`UnitView`)
// ============================================================================

/// A unit object (`RTSUnit`, `EEUnit` or `EEComplexUnit`) of `ee_sim::world::unit::Units`
/// (`Arena<UnitId, UnitEntry>`): every view is made from an arena lookup.
#[derive(Clone, Copy)]
pub struct UnitView<'t> {
    object: crate::ids::UnitHandle,
    unit_id: crate::ids::UnitId,
    kind: u8,
    world: &'t crate::World,
    unit: &'t crate::world::Unit,
}

impl<'t> UnitView<'t> {
    /// Safe view of a live or dying unit in `world`'s `Units` arena by its generational [`crate::ids::UnitId`],
    /// borrowing `world` directly without a [`WorldRead`] token.
    pub fn from_world_id(world: &'t crate::World, id: crate::ids::UnitId) -> Option<UnitView<'t>> {
        Self::of_record(world, id, world.units().get(id)?)
    }

    /// Safe view of a live or dying unit in `world`'s `Units` arena by its handle (`None` for 0 or unknown),
    /// borrowing `world` directly without a [`WorldRead`] token.
    pub fn from_world_handle(world: &'t crate::World, handle: impl crate::ids::UnitHandleKey) -> Option<UnitView<'t>> {
        Self::from_world_id(world, world.units().id_of_handle(handle)?)
    }

    /// A retained handle may have a generation from the original
    /// attachment or only a live handle after a repair.
    pub fn retained_in(
        world: &'t crate::World,
        handle: Option<UnitHandle>,
        id: Option<crate::ids::UnitId>,
    ) -> Option<Self> {
        let handle = handle?;
        id.and_then(|id| Self::from_world_id(world, id))
            .filter(|u| u.key() == handle)
            .or_else(|| Self::from_world_handle(world, handle))
    }

    /// Safe view of a unit by its serialized [`crate::ids::SavedUnitId`] in `world`'s `Units` arena,
    /// borrowing `world` directly without a [`WorldRead`] token.
    pub fn from_world_saved_id(world: &'t crate::World, id: u32) -> Option<UnitView<'t>> {
        let uid = world.units().id_by_saved(crate::ids::SavedUnitId::new(id))?;
        Self::from_world_id(world, uid)
    }

    /// Resolve a key within the lifetime of this particular arena borrow.
    pub fn from_world_key(world: &'t crate::World, key: impl Into<UnitKey>) -> Option<Self> {
        let (unit_id, unit) = key.into().resolve(world)?;
        Self::of_record(world, unit_id, unit)
    }

    fn of_record(world: &'t crate::World, unit_id: crate::ids::UnitId, unit: &'t crate::world::Unit) -> Option<Self> {
        let kind = unit.rts.object_kind.value;
        debug_assert!(kind <= OBJECT_COMPLEX_UNIT, "ee_sim::world: {unit_id:?} is not a unit (kind byte {kind})");
        Some(Self { object: unit.key()?, unit_id, kind, world, unit })
    }
    /// Resolve the complex link only within this view's owning world.
    pub fn complex_unit_in(&self, world: &crate::World) -> Option<Self> {
        if !std::ptr::eq(world, self.world) {
            return None;
        }
        self.view_of_id(self.unit_fields().complex_unit)
    }

    /// Returns the generational [`crate::ids::UnitId`] of this unit.
    pub fn unit_id(&self) -> Option<crate::ids::UnitId> {
        Some(self.unit_id)
    }

    /// Returns the H6 lifecycle state (`Live` or `Dying`) of this unit in `world`.
    pub fn life_in(&self, world: &crate::World) -> Option<crate::world::unit::UnitLife> {
        world.units().life(self.unit_id)
    }

    #[inline]
    fn unit_ref(&self) -> &'t crate::world::unit::Unit {
        self.unit
    }

    fn need_unit(&self) {
        debug_assert!(
            self.kind >= OBJECT_UNIT,
            "ee_sim::world: an EEUnit member of an RTSUnit {:#x}",
            self.object.raw()
        );
    }

    fn need_complex(&self) {
        debug_assert!(
            self.kind == OBJECT_COMPLEX_UNIT,
            "ee_sim::world: an EEComplexUnit member of a kind {} unit {:#x}",
            self.kind,
            self.object.raw()
        );
    }

    /// The unit's handle, as the integer of code not yet converted.
    pub fn handle(&self) -> u64 {
        self.object.raw_u64()
    }
    /// The unit's handle.
    pub fn key(&self) -> crate::ids::UnitHandle {
        self.object
    }
    /// `object_kind` (ee_sim::units::kinds' `EE_OBJECT_*`: 0 an `RTSUnit`, 1 an `EEUnit`, 2 an `EEComplexUnit`).
    pub fn kind(&self) -> u8 {
        self.kind
    }
    /// An `EEUnit` (or an `EEComplexUnit`).
    pub fn is_unit(&self) -> bool {
        self.kind >= OBJECT_UNIT
    }
    pub fn is_complex(&self) -> bool {
        self.kind == OBJECT_COMPLEX_UNIT
    }

    // -- the records
    /// `RTSUnit`'s record (`EeUnitsRtsUnitFields`).
    pub fn rts(&self) -> Record<'t, EeUnitsRtsUnitFields> {
        Record::from_ref(&self.unit_ref().rts)
    }
    /// Direct shared reference to `RTSUnit`'s record (`EeUnitsRtsUnitFields`).
    pub fn rts_fields(&self) -> &'t EeUnitsRtsUnitFields {
        &self.unit_ref().rts
    }
    /// `EEUnit`'s record (`EeUnitsUnitFields`): an `EEUnit`'s only.
    pub fn fields(&self) -> Record<'t, EeUnitsUnitFields> {
        self.need_unit();
        Record::from_ref(&self.unit_ref().unit)
    }
    /// Direct shared reference to `EEUnit`'s record (`EeUnitsUnitFields`).
    pub fn unit_fields(&self) -> &'t EeUnitsUnitFields {
        self.need_unit();
        &self.unit_ref().unit
    }
    /// `EEComplexUnit`'s record (`EeUnitsComplexUnitFields`): an `EEComplexUnit`'s only.
    pub fn complex(&self) -> Record<'t, EeUnitsComplexUnitFields> {
        self.need_complex();
        Record::from_ref(&self.unit_ref().complex)
    }

    // -- RTSUnit
    /// `unit_id` (0xffffffff: none; the owner in its top byte)
    pub fn id(&self) -> u32 {
        self.rts_fields().unit_id
    }
    /// `tile_x`, `tile_y` (-10000: off the map)
    pub fn tile_xy(&self) -> (i64, i64) {
        let rts = self.rts_fields();
        (rts.tile_x as i64, rts.tile_y as i64)
    }
    pub fn valid(&self) -> bool {
        self.rts_fields().is_valid
    }
    pub fn queued_for_delete(&self) -> bool {
        self.rts_fields().is_queued_for_delete
    }
    pub fn node_freed(&self) -> bool {
        self.rts_fields().is_node_freed
    }
    /// `next`'s [`crate::ids::UnitId`]
    pub fn next_id(&self) -> Option<crate::ids::UnitId> {
        self.rts_fields().next
    }
    /// `next`: the next unit of its owner's list
    pub fn next(&self) -> Option<UnitView<'t>> {
        self.view_of_id(self.rts_fields().next)
    }
    /// `next` resolved against `world` without re-entering the global world lock.
    pub fn next_in(&self, world: &crate::World) -> Option<UnitView<'t>> {
        let id = self.rts_fields().next?;
        if !std::ptr::eq(world, self.world) {
            return None;
        }
        Self::from_world_id(self.world, id)
    }
    /// `tile`'s [`crate::ids::TilePos`] (`None` off the map)
    pub fn tile_pos(&self) -> Option<crate::ids::TilePos> {
        self.rts_fields().tile
    }
    /// `tile` resolved against `world` without re-entering the global world lock (`None` off the map).
    pub fn tile_in<'a>(&self, world: &'a crate::World) -> Option<TileView<'a>> {
        let pos = self.rts_fields().tile?;
        TileView::from_world(world, pos)
    }
    /// `tile` (None off the map)
    pub fn tile(&self) -> Option<TileView<'t>> {
        self.tile_pos()?;
        self.tile_in(self.world)
    }
    /// `player`'s [`crate::ids::PlayerId`]
    pub fn player_id(&self) -> Option<crate::ids::PlayerId> {
        self.rts_fields().player
    }
    /// `player` resolved against `world` without re-entering the global world lock.
    pub fn player_in<'a>(&self, world: &'a crate::World) -> Option<PlayerView<'a>> {
        let pid = self.rts_fields().player?;
        PlayerView::from_slot_in(world, pid)
    }
    /// `player` (its owner)
    pub fn player(&self) -> Option<PlayerView<'t>> {
        self.player_id()?;
        self.player_in(self.world)
    }
    /// `tile_node != NULL` (0: not a valid target)
    pub fn has_tile_node(&self) -> bool {
        self.rts_fields().tile_node.is_some()
    }

    // -- EEUnit
    /// `hit_points` (> 0: alive)
    pub fn hit_points(&self) -> i64 {
        self.unit_fields().hit_points as i64
    }
    pub fn resource_amount(&self) -> i64 {
        self.unit_fields().resource_amount as i64
    }
    pub fn resource_type(&self) -> ResourceType {
        self.unit_fields().resource_type
    }
    pub fn hidden_flags(&self) -> HiddenFlags {
        self.need_unit();
        self.unit_ref().hidden_flags.get()
    }
    pub fn set_hidden_flags(&self, flags: HiddenFlags) {
        self.need_unit();
        self.unit_ref().hidden_flags.set(flags);
    }
    /// `unit_class`'s [`crate::ids::ClassId`]
    pub fn class_id(&self) -> Option<crate::ids::ClassId> {
        self.unit_fields().unit_class
    }
    /// `unit_class` resolved against `world`.
    pub fn class_in<'a>(&self, world: &'a crate::World) -> Option<ClassView<'a>> {
        let cid = self.unit_fields().unit_class?;
        ClassView::from_world(world, cid)
    }
    /// `unit_class`
    pub fn class(&self) -> Option<ClassView<'t>> {
        self.class_id()?;
        self.class_in(self.world)
    }
    /// `stats` (its player's upgrade of its class)
    pub fn stats(&self) -> Option<StatsView<'t>> {
        StatsView::from_world_handle(self.world, self.unit_fields().stats)
    }
    /// `complex_unit`'s [`crate::ids::UnitId`] (`None`: not a complex unit)
    pub fn complex_unit_id(&self) -> Option<crate::ids::UnitId> {
        self.unit_fields().complex_unit
    }
    /// `complex_unit`'s handle resolved against `world` without re-entering the global world lock.
    pub fn complex_key_in(&self, world: &crate::World) -> Option<crate::ids::UnitHandle> {
        match self.unit_fields().complex_unit? {
            id if self.unit_id == id => Some(self.object),
            id => world.units().key_of(id),
        }
    }
    /// [`Self::complex_key_in`] in this view's own world
    pub fn complex_key(&self) -> Option<crate::ids::UnitHandle> {
        self.complex_key_in(self.world)
    }
    /// `complex_unit`
    pub fn complex_unit(&self) -> Option<UnitView<'t>> {
        match self.unit_fields().complex_unit {
            None => None,
            Some(id) if self.unit_id == id => Some(*self),
            Some(id) => self.view_of_id(Some(id)),
        }
    }

    // -- EEComplexUnit
    pub fn height(&self) -> f32 {
        self.complex_fields().height
    }
    pub fn sight(&self) -> f32 {
        self.complex_fields().sight
    }
    pub fn facing(&self) -> u64 {
        self.complex_fields().facing as u64
    }
    pub fn is_built(&self) -> bool {
        self.complex_fields().is_built
    }
    pub fn commandable(&self) -> bool {
        self.complex_fields().is_commandable
    }
    pub fn cloaked(&self) -> bool {
        self.complex_fields().is_cloaked
    }
    pub fn cloakable(&self) -> bool {
        self.complex_fields().is_cloakable
    }
    pub fn experience(&self) -> u16 {
        self.complex_fields().experience
    }
    pub fn formation_slot(&self) -> u64 {
        self.complex_fields().formation_slot as u64
    }
    pub fn power(&self) -> i64 {
        self.complex_fields().power as i64
    }
    /// `mPhysicalModel.GetLocation()` resolved against `world`.
    pub fn transform_in(&self, world: &crate::World) -> [[f32; 4]; 4] {
        self.need_complex();
        if let Some(u) = world.units().get(self.unit_id) {
            return u.physical_model.location.m;
        }
        self.unit_ref().physical_model.location.m
    }
    /// `mPhysicalModel.GetLocation()`: the transformation's rows
    pub fn transform(&self) -> [[f32; 4]; 4] {
        self.need_complex();
        self.unit_ref().physical_model.location.m
    }
    /// The location's x, y, z resolved against `world`.
    pub fn location_in(&self, world: &crate::World) -> [f32; 3] {
        let m = self.transform_in(world);
        [m[0][3], m[1][3], m[2][3]]
    }
    /// The location's x, y, z (`GETransformation::GetX` etc.: the last column)
    pub fn location(&self) -> [f32; 3] {
        let m = self.transform();
        [m[0][3], m[1][3], m[2][3]]
    }
    /// `command`'s handle (an `EEUnitAction*`)
    pub fn command_key(&self) -> Option<crate::ids::ActionHandle> {
        self.complex_fields().command
    }
    /// `mCommand ? mCommand->mType : 0`
    pub fn command_type(&self) -> EEUnitActionID {
        crate::units::script::command_kind(self.world, self.complex_fields().command)
    }
    /// Number of queued waypoints in the unit's movement path.
    pub(crate) fn waypoint_count(&self) -> usize {
        self.unit_ref().waypoints.as_deref().map_or(0, |path| path.len())
    }
    /// `goal_state`'s [`GoalId`]
    pub fn goal_id(&self) -> Option<GoalId> {
        self.complex_fields().goal_state
    }
    /// `goal_state`'s `kind` and `id` (None: no goal)
    pub fn goal(&self) -> Option<(Option<EEUnitGoalKind>, u32)> {
        self.goal_in(self.world)
    }
    /// `goal_state`'s `kind` and `id` resolved against `world` (no re-entrant lock).
    pub fn goal_in(&self, world: &crate::World) -> Option<(Option<EEUnitGoalKind>, u32)> {
        goal_kind_id_in(world, self.goal_id())
    }
    /// The number of goal queues, resolved against `world`; 0 for a unit that is not complex.
    pub fn goal_queue_count_in(&self, world: &crate::World) -> usize {
        if !self.is_complex() {
            return 0;
        }
        world.units().get(self.unit_id).unwrap_or(self.unit_ref()).goal_queue_count()
    }
    /// `active_goal`'s [`GoalId`]
    pub fn active_goal_id(&self) -> Option<GoalId> {
        self.complex_fields().active_goal
    }
    /// `active_goal`'s `kind` and `id` (None: none)
    pub fn active_goal(&self) -> Option<(Option<EEUnitGoalKind>, u32)> {
        self.active_goal_in(self.world)
    }
    /// `active_goal`'s `kind` and `id` resolved against `world` (no re-entrant lock).
    pub fn active_goal_in(&self, world: &crate::World) -> Option<(Option<EEUnitGoalKind>, u32)> {
        goal_kind_id_in(world, self.active_goal_id())
    }
    /// `active_group`'s [`crate::ids::GroupId`]
    pub fn active_group_id(&self) -> Option<crate::ids::GroupId> {
        self.complex_fields().active_group
    }
    fn key_of(&self, id: Option<crate::ids::UnitId>) -> Option<crate::ids::UnitHandle> {
        self.world.units().key_of(id?)
    }

    fn view_of_id(&self, id: Option<crate::ids::UnitId>) -> Option<Self> {
        let id = id?;
        // A unit's complex link is itself.
        if id == self.unit_id {
            return Some(*self);
        }
        Self::from_world_id(self.world, id)
    }

    /// `container`'s [`crate::ids::UnitId`]
    pub fn container_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().container
    }
    /// `container`'s handle
    pub fn container_key(&self) -> Option<crate::ids::UnitHandle> {
        self.key_of(self.complex_fields().container)
    }
    /// `container` (an airport holding an aircraft, a transport its cargo)
    pub fn container(&self) -> Option<UnitView<'t>> {
        self.view_of_id(self.complex_fields().container)
    }
    /// `previous_part`'s [`crate::ids::UnitId`]
    pub fn previous_part_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().previous_part
    }
    /// `previous_part`'s handle (none: the first part of a linked group or a single unit)
    pub fn previous_part_key(&self) -> Option<crate::ids::UnitHandle> {
        self.key_of(self.complex_fields().previous_part)
    }
    /// `previous_part`
    pub fn previous_part(&self) -> Option<UnitView<'t>> {
        self.view_of_id(self.complex_fields().previous_part)
    }
    /// `next_part`'s [`crate::ids::UnitId`]
    pub fn next_part_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().next_part
    }
    /// `next_part`'s handle
    pub fn next_part_key(&self) -> Option<crate::ids::UnitHandle> {
        self.key_of(self.complex_fields().next_part)
    }
    /// `current_research`
    pub fn current_research(&self) -> Option<TechnologyId> {
        self.complex_fields().current_research
    }
    /// `GetBuildQueueSize()`
    pub fn build_queue_len(&self) -> usize {
        self.complex_fields().build_queue.len()
    }
    /// `build_queue[i].technology` (None past the end)
    pub fn build_queue_technology(&self, i: usize) -> Option<TechnologyId> {
        self.complex_fields().build_queue.get(i).map(|e| e.technology)
    }
    /// The complex unit's record (its containers: units round 18).
    pub fn complex_fields(&self) -> &'t EeUnitsComplexUnitFields {
        self.complex().get()
    }
    /// `cargo.size()`
    pub fn cargo_len(&self) -> usize {
        self.complex_fields().cargo.len()
    }
    /// `cargo[i]`'s [`crate::ids::UnitId`] (`None` past the end or for a NULL entry).
    pub fn cargo_id(&self, i: usize) -> Option<crate::ids::UnitId> {
        self.complex_fields().cargo.get(i).copied().flatten()
    }
    /// `cargo[i]`'s handle (none past the end or for a NULL entry)
    pub fn cargo_key(&self, i: usize) -> Option<crate::ids::UnitHandle> {
        self.key_of(self.cargo_id(i))
    }
    /// `cargo[i]` resolved against `world` without re-entering the global world lock.
    pub fn cargo_in(&self, world: &'t crate::World, i: usize) -> Option<UnitView<'t>> {
        UnitView::from_world_id(world, self.cargo_id(i)?)
    }
    /// `cargo[i]`
    pub fn cargo(&self, i: usize) -> Option<UnitView<'t>> {
        self.view_of_id(self.cargo_id(i))
    }
}

/// The members the units' saves read (the units' state lane, round 1: unit_save_views.rs).
impl<'t> UnitView<'t> {
    /// `launcher_class`'s [`crate::ids::ClassId`]
    pub fn launcher_class_id(&self) -> Option<crate::ids::ClassId> {
        self.complex_fields().launcher_class
    }
    pub fn patrol_group_id(&self) -> Option<crate::ids::PatrolGroupId> {
        self.complex_fields().patrol_group
    }
    pub fn home_base_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().home_base
    }
    pub fn gathered_resource_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().gathered_resource
    }
    pub fn last_attacker_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().last_attacker
    }
    pub fn owner_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().owner
    }
    pub fn mine_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().mine
    }
    pub fn holder_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().holder
    }
    pub fn behavior_id(&self) -> Option<crate::ids::BehaviorId> {
        self.complex_fields().behavior
    }
    pub fn last_resource_id(&self) -> Option<crate::ids::UnitId> {
        self.complex_fields().last_resource
    }
    /// `held_units`' [`crate::ids::UnitId`]s
    pub fn held_unit_ids(&self) -> &[Option<crate::ids::UnitId>] {
        &self.complex_fields().held_units
    }
    /// `unit_variables` (`long`s)
    pub fn unit_variables(&self) -> Vec<i64> {
        self.complex_fields().unit_variables.iter().map(|&v| v as i64).collect()
    }
    /// `bounded_path_tiles` (`U2DPoint<long>`s: x, y)
    pub fn bounded_path_tiles(&self) -> Vec<(i64, i64)> {
        self.complex_fields().bounded_path_tiles.iter().map(|t| (t.x as i64, t.y as i64)).collect()
    }
    /// `mContacts.count` and the contact unit handles in H5 prepend order, resolved against `world`.
    pub fn contacts_in(&self, world: &crate::World) -> (u64, Vec<crate::ids::UnitHandle>) {
        self.need_complex();
        if let Some(u) = world.units().get(self.unit_id) {
            let list = u.contacts().to_vec();
            return (list.len() as u64, list);
        }
        (0, Vec::new())
    }
    /// `mContacts.count` and the contact unit handles in H5 prepend order (from `Unit::contacts`).
    pub fn contacts(&self) -> (u64, Vec<crate::ids::UnitHandle>) {
        self.need_complex();
        let list = self.unit_ref().contacts().to_vec();
        (list.len() as u64, list)
    }
    /// `collision_tile`'s x and y
    pub fn collision_tile(&self) -> (i64, i64) {
        let t = self.complex_fields().collision_tile;
        (t.x as i64, t.y as i64)
    }
    /// `initial_contact_location`'s x, y, z
    pub fn contact_location(&self) -> [f32; 3] {
        let p = self.complex_fields().initial_contact_location;
        [p.x, p.y, p.z]
    }
    /// `mPhysicalModel.GetScale()` resolved against `world`.
    pub fn model_scale_in(&self, world: &crate::World) -> f32 {
        self.need_complex();
        if let Some(u) = world.units().get(self.unit_id) {
            return u.physical_model.scale;
        }
        self.unit_ref().physical_model.scale
    }
    /// `mPhysicalModel.GetScale()`
    pub fn model_scale(&self) -> f32 {
        self.need_complex();
        self.unit_ref().physical_model.scale
    }
    /// `mPhysicalModel.GetFrame()` resolved against `world`.
    pub fn model_frame_in(&self, world: &crate::World) -> u64 {
        self.need_complex();
        if let Some(u) = world.units().get(self.unit_id) {
            return u.physical_model.frame as u64;
        }
        self.unit_ref().physical_model.frame as u64
    }
    /// `mPhysicalModel.GetFrame()`
    pub fn model_frame(&self) -> u64 {
        self.need_complex();
        self.unit_ref().physical_model.frame as u64
    }
    /// `conversion_effect.value`
    pub fn conversion_effect(&self) -> u32 {
        self.complex_fields().conversion_effect.value
    }
    /// `heal_effect.value`
    pub fn heal_effect(&self) -> u32 {
        self.complex_fields().heal_effect.value
    }
    /// `build_queue[i]`'s `technology` and `flag`, in order
    pub fn build_queue(&self) -> Vec<(i64, i64)> {
        self.complex_fields().build_queue.iter().map(|e| (e.technology.raw().into(), e.flag.into())).collect()
    }
}

/// A goal's `kind` and `id` resolved against `world`: `None` without a goal, no kind and 0 for one that is gone.
fn goal_kind_id_in(world: &crate::World, goal: Option<GoalId>) -> Option<(Option<EEUnitGoalKind>, u32)> {
    goal.map(|goal| world.goals().get(goal).map_or((None, 0), |g| (Some(g.kind), g.id)))
}

// ============================================================================
// WP-A: Unit classes and stats (`ClassView`, `StatsView`)
// ============================================================================

/// A unit class (`EEUnitClass`).
#[derive(Clone, Copy)]
pub struct ClassView<'t> {
    cls: &'t crate::world::unit_class::UnitClass,
}
impl<'t> ClassView<'t> {
    /// Safe view of a borrowed [`UnitClass`](crate::world::unit_class::UnitClass).
    pub fn from_class(cls: &'t crate::world::unit_class::UnitClass) -> Self {
        ClassView { cls }
    }
    /// Safe view of a unit class in `world` by its typed [`crate::ids::ClassId`].
    pub fn from_world(world: &'t crate::World, id: crate::ids::ClassId) -> Option<Self> {
        world.class(id).map(Self::from_class)
    }
    /// Safe view of a unit class in `world` by its handle (`None` for an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl Into<Option<UnitClassHandle>>) -> Option<Self> {
        world.unit_classes().by_handle(handle).map(Self::from_class)
    }
    pub fn handle(&self) -> UnitClassHandle {
        self.cls.as_handle()
    }
    /// The underlying [`UnitClass`](crate::world::unit_class::UnitClass).
    pub fn unit_class(&self) -> &'t crate::world::unit_class::UnitClass {
        self.cls
    }
    /// The class's record (`EeUnitsUnitClassFields`).
    pub fn fields(&self) -> Record<'t, EeUnitsUnitClassFields> {
        Record::from_ref(&self.unit_class().fields)
    }
    /// The class's links record (`EeUnitsUnitClassLinks`).
    pub fn links(&self) -> &'t crate::world::unit_class_fields::EeUnitsUnitClassLinks {
        &self.unit_class().links
    }
    pub fn category(&self) -> EEUnitCategory {
        self.unit_class().fields.category
    }
    pub fn unit_type(&self) -> u64 {
        self.unit_class().fields.unit_type as u64
    }
    pub fn family(&self) -> FamilyId {
        self.unit_class().fields.family
    }
    pub fn range(&self) -> f32 {
        self.unit_class().fields.range
    }
    pub fn technology(&self) -> Option<TechnologyId> {
        self.unit_class().fields.technology
    }
    pub fn ai_kind(&self) -> crate::unit_ids::AiKind {
        self.unit_class().fields.ai_kind
    }
    /// `IsLandBuilding()` (`is_land_building_class`)
    pub fn land_building(&self) -> bool {
        self.unit_class().fields.is_land_building_class
    }
    pub fn vital(&self) -> bool {
        self.unit_class().fields.is_vital
    }
    pub fn inactive(&self) -> bool {
        self.unit_class().fields.is_inactive
    }
    pub fn blocks_tile(&self) -> bool {
        self.unit_class().fields.blocks_tile
    }
    pub fn wall(&self) -> bool {
        self.unit_class().fields.is_wall
    }
    pub fn tree(&self) -> bool {
        self.unit_class().fields.is_tree
    }
    /// `tile_size` (tiles per side)
    pub fn tile_size(&self) -> i64 {
        self.unit_class().fields.tile_size as i64
    }
    pub fn unload_range(&self) -> f32 {
        self.unit_class().fields.unload_range
    }
    pub fn inner_collision_sphere(&self) -> f32 {
        self.unit_class().fields.inner_collision_sphere
    }
    pub fn domains(&self) -> Domains {
        self.unit_class().fields.domains
    }
}

/// A unit's stats (`EEUnitClassUpgrade`: its player's upgrade of its class).
#[derive(Clone, Copy)]
pub struct StatsView<'t> {
    upgrade: &'t crate::world::unit_class_upgrade::UnitClassUpgrade,
}
impl<'t> StatsView<'t> {
    /// Safe view of a borrowed [`UnitClassUpgrade`](crate::world::unit_class_upgrade::UnitClassUpgrade).
    pub fn from_upgrade(upgrade: &'t crate::world::unit_class_upgrade::UnitClassUpgrade) -> Self {
        StatsView { upgrade }
    }
    /// Safe view of a unit-class upgrade in `world` by its handle (`None` for 0 or an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<StatsHandle>) -> Option<Self> {
        world.upgrade(handle).map(Self::from_upgrade)
    }
    /// The underlying [`UnitClassUpgrade`](crate::world::unit_class_upgrade::UnitClassUpgrade).
    pub fn upgrade(&self) -> &'t crate::world::unit_class_upgrade::UnitClassUpgrade {
        self.upgrade
    }
    /// The stats' record (`EeUnitsUnitClassUpgradeFields`).
    pub fn fields(&self) -> Record<'t, EeUnitsUnitClassUpgradeFields> {
        Record::from_ref(&self.upgrade().fields)
    }
    /// The stats' links record (`EeUnitsUnitClassUpgradeLinks`).
    pub fn links(&self) -> &'t crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks {
        &self.upgrade().links
    }
    pub fn range(&self) -> f32 {
        self.upgrade().fields.range
    }
    pub fn scale(&self) -> f32 {
        self.upgrade().fields.scale
    }
    pub fn max_hit_points(&self) -> i64 {
        self.upgrade().fields.max_hit_points as i64
    }
    pub fn power(&self) -> i64 {
        self.upgrade().fields.power as i64
    }
}

// ============================================================================
// WP-D: Goals and groups (`GroupView`)
// ============================================================================

/// A generation-checked group link. Resolve it against the token on every
/// access because selection callbacks can change membership or retire it.
#[derive(Clone, Copy)]
pub struct GroupView<'t> {
    id: GroupId,
    token: &'t RecordRead<'t>,
}

impl<'t> GroupView<'t> {
    pub fn of(token: &'t RecordRead<'t>, id: GroupId) -> Option<Self> {
        (!matches!(token.session, ReadSession::Uninstalled)).then_some(Self { id, token })
    }
    pub fn id(&self) -> GroupId {
        self.id
    }
    pub fn kind_flags(&self) -> crate::unit_ids::UnitKinds {
        self.token.inspect(|w| w.groups().get(self.id).map(|g| g.kind_flags)).unwrap_or_default()
    }
    pub fn unit_type_count(&self, unit_type: i32) -> i32 {
        self.token.inspect(|w| w.groups().get(self.id)?.type_counts.get(&i64::from(unit_type)).copied()).unwrap_or(0)
            as i32
    }
    /// `GetNumUnits()`
    pub fn len(&self) -> usize {
        self.token.inspect(|w| w.groups().get(self.id).map(|g| g.units.len())).unwrap_or(0)
    }
    /// `GetNumUnits() == 0`
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// `GetUnit(i)` (none past the end, where the C++ read past it)
    pub fn unit_key(&self, i: usize) -> Option<UnitHandle> {
        self.token.inspect(|w| w.groups().get(self.id)?.units.get(i).copied())
    }
    /// `GetFirstUnit()` (none when empty)
    pub fn first_unit_key(&self) -> Option<UnitHandle> {
        self.unit_key(0)
    }
    /// `Contains(unit)` (`EEGroup`'s: the first equal pointer in `units`)
    pub fn contains(&self, unit: UnitHandle) -> bool {
        self.token.inspect(|w| w.groups().get(self.id).map(|g| g.units.contains(&unit))).unwrap_or(false)
    }
}

// ============================================================================
// WP-B: Players and computer players (`PlayerView`)
// ============================================================================

/// A player (`Player`, stored in `World::players`).
#[derive(Clone, Copy)]
pub struct PlayerView<'t> {
    player: &'t crate::world::player::Player,
}
impl<'t> PlayerView<'t> {
    /// Safe view of a borrowed [`Player`](crate::world::player::Player).
    pub fn from_player(player: &'t crate::world::player::Player) -> Self {
        PlayerView { player }
    }
    /// Safe view of a player in `world` by its typed [`crate::ids::PlayerId`].
    pub fn from_world(world: &'t crate::World, id: crate::ids::PlayerId) -> Option<Self> {
        world.player(id).map(Self::from_player)
    }
    /// Resolve a published slot while a save is being loaded. Prefer an installed
    /// player, then validate the staged handle against the world's live players.
    pub fn from_slot_in(world: &'t crate::World, id: crate::ids::PlayerId) -> Option<Self> {
        let player = world.player(id).or_else(|| world.player_by_handle(world.player_key(id)))?;
        Some(Self::from_player(player))
    }
    /// Safe view of a player in `world` by its handle (`None` for 0 or an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl crate::ids::PlayerKey) -> Option<Self> {
        world.player_by_handle(handle).map(Self::from_player)
    }
    /// [`Self::key`] as an integer, for the callers that still pass one.
    pub fn handle(&self) -> u64 {
        self.player.handle().raw_u64()
    }
    pub fn key(&self) -> PlayerHandle {
        self.player.handle()
    }
    /// Direct shared reference to the underlying [`crate::world::player::Player`].
    pub fn player(&self) -> &'t crate::world::player::Player {
        self.player
    }
    /// `RTSPlayer`'s record (`EeUnitsRtsPlayerFields`)
    pub fn rts(&self) -> Record<'t, EeUnitsRtsPlayerFields> {
        Record::from_ref(&self.player().rts)
    }
    /// `EEPlayer`'s saved numbers (`EeUnitsPlayerSaved`)
    pub fn saved(&self) -> Record<'t, EeUnitsPlayerSaved> {
        Record::from_ref(&self.player().saved)
    }
    /// `EEPlayer`'s other plain members (`EeUnitsPlayerFields`)
    pub fn fields(&self) -> Record<'t, EeUnitsPlayerFields> {
        Record::from_ref(&self.player().fields)
    }
    /// `EEPlayer`'s pointer members (`EeUnitsPlayerObjects`)
    pub fn objects(&self) -> Record<'t, EeUnitsPlayerObjects> {
        Record::from_ref(&self.player().objects)
    }
    /// `player_id` (the index into another player's `enemies`)
    pub fn id(&self) -> u32 {
        self.player().rts.player_id as u32
    }
    /// [`PlayerView::id`] by type.
    pub fn player_id(&self) -> Option<crate::ids::PlayerId> {
        crate::ids::PlayerId::from_index(self.id() as usize)
    }
    /// `slot` (the lobby slot, 0xff none)
    pub fn slot(&self) -> u8 {
        self.player().rts.slot
    }
    pub fn sees_all(&self) -> bool {
        self.player().rts.sees_all
    }
    pub fn observer(&self) -> bool {
        self.player().rts.observer_mode
    }
    /// `color`'s red, green, blue
    pub fn color(&self) -> [f32; 3] {
        let c = self.player().objects.color;
        [c.red, c.green, c.blue]
    }
    /// `selected_group`'s id
    pub fn selected_group_id(&self) -> Option<GroupId> {
        self.player().objects.selected_group
    }
    /// `selected_group`
    pub fn selected_group(&self, token: &'t RecordRead<'t>) -> Option<GroupView<'t>> {
        GroupView::of(token, self.selected_group_id()?)
    }
    /// `viewed_unit`'s handle (an `RTSUnit*`)
    pub fn viewed_unit_key(&self) -> Option<UnitHandle> {
        self.player().objects.viewed_unit
    }
    /// `selected_viewed_unit`'s handle (an `RTSUnit*`)
    pub fn selected_viewed_unit_key(&self) -> Option<UnitHandle> {
        self.player().objects.selected_viewed_unit
    }
    /// `computer_player != NULL`
    pub fn has_computer_player(&self) -> bool {
        self.player().objects.computer_player.is_some()
    }
    /// `computer_player`'s handle (none: a human player)
    pub fn computer_player_key(&self) -> Option<PlayerHandle> {
        self.player().objects.computer_player
    }
    /// `active_group`'s id
    pub fn active_group_id(&self) -> Option<GroupId> {
        self.player().objects.active_group
    }
    /// `groups[i]`: a hot-key group (none past the 20)
    pub fn hot_key_group_id(&self, i: usize) -> Option<GroupId> {
        self.player().objects.groups.get(i).copied().flatten()
    }
    /// `enemies[player]` (non-zero: at war; 0 past the table)
    pub fn enemy(&self, player: usize) -> u64 {
        self.player().saved.enemies.get(player).map_or(0, |&v| v as u64)
    }
    /// `first_unit` resolved against `world` without re-entering the global world lock.
    pub fn first_unit_in(&self, world: &'t crate::World) -> Option<UnitView<'t>> {
        UnitView::from_world_handle(world, self.player().objects.first_unit)
    }
    /// Its units in list order resolved against `world` without re-entering the global world lock.
    pub fn units_in(&self, world: &'t crate::World) -> impl Iterator<Item = UnitView<'t>> + 't {
        std::iter::successors(self.first_unit_in(world), UnitView::next)
    }
    /// `shared_los` (the saved record's)
    pub fn shared_los(&self) -> bool {
        self.player().saved.shared_los
    }
    /// `save_vis_map`
    pub fn save_vis_map(&self) -> bool {
        self.player().rts.save_vis_map
    }
    fn list<T>(&self, list: impl FnOnce(&EeUnitsPlayerLists) -> &Vec<T>) -> &[T] {
        self.player().lists.as_deref().map_or(&[], |lists| list(lists))
    }
    pub fn allies(&self) -> &[PlayerHandle] {
        self.list(|l| &l.allies)
    }
    pub fn sight_sharers(&self) -> &[PlayerHandle] {
        self.list(|l| &l.sight_sharers)
    }
    pub fn pending_units(&self) -> &[UnitHandle] {
        self.list(|l| &l.pending)
    }
    pub fn pending_units_len(&self) -> usize {
        self.pending_units().len()
    }
    pub fn pending_unit_key(&self, i: usize) -> Option<UnitHandle> {
        self.pending_units().get(i).copied()
    }
    /// The town slots, holes included
    pub fn towns(&self) -> &[Option<TownHandle>] {
        self.list(|l| &l.towns)
    }
    /// The herd slots, holes included
    pub fn herds(&self) -> &[Option<HerdHandle>] {
        self.list(|l| &l.herds)
    }
    pub fn wonders(&self) -> &[UnitHandle] {
        self.list(|l| &l.wonders)
    }
    pub fn patrols(&self) -> &[PatrolGroupId] {
        self.list(|l| &l.patrols)
    }
}

// ============================================================================
// Shared / World (`WorldView`)
// ============================================================================

mod header;
use header::HeaderRef;
pub(crate) use header::Publication;
pub use header::{Header, HeaderValue, PublishedWorld};

/// Published fields and numeric identities. To follow live links, bind the
/// header to the borrowed world with [WorldView::in_arena].
///
/// ```compile_fail,E0599
/// fn player(header: ee_sim::world::WorldView<'_>) {
///     let _ = header.current_player();
/// }
/// ```
#[derive(Clone, Copy)]
pub struct WorldView<'t> {
    records: HeaderRef<'t>,
}

impl<'t> WorldView<'t> {
    fn over(world: &'t crate::World) -> Self {
        Self { records: HeaderRef::World(world) }
    }
    #[cfg(test)]
    pub(crate) fn fixture(world: &'t super::view_tests::FakeWorld) -> Self {
        Self { records: HeaderRef::Fixture(world) }
    }
    pub fn handle(&self) -> u64 {
        self.records.handle() as u64
    }
    #[cfg(test)]
    pub(crate) fn fixture_records(self) -> PublishedWorld {
        PublishedWorld::standalone(
            *self.records.rts(),
            *self.records.fields(),
            self.records.game_options(),
            self.records.lobby_options(),
        )
    }
    pub fn rts(&self) -> Record<'t, EeRtsWorldFields> {
        Record::from_ref(self.records.rts())
    }
    pub fn fields(&self) -> Record<'t, EeWorldFields> {
        Record::from_ref(self.records.fields())
    }
    /// `num_players`
    pub fn num_players(&self) -> u64 {
        self.records.rts().num_players as u64
    }
    /// `current_player` (the local player's index)
    pub fn current_player_index(&self) -> i64 {
        self.records.fields().current_player as i64
    }
    /// [`WorldView::current_player_index`] by type; none before a game has its local player.
    pub fn current_player_id(&self) -> Option<crate::ids::PlayerId> {
        crate::ids::PlayerId::from_index(usize::try_from(self.current_player_index()).ok()?)
    }
    /// Read an installed slot by index, even when a different player is published there.
    pub fn player_in(&self, world: &'t crate::World, index: usize) -> Option<PlayerView<'t>> {
        if index >= EE_WORLD_PLAYER_SLOTS {
            return None;
        }
        let pid = crate::ids::PlayerId::new(index as u8)?;
        PlayerView::from_world(world, pid)
    }
    /// Read the installed slot at the published local index.
    pub fn current_player_in(&self, world: &'t crate::World) -> Option<PlayerView<'t>> {
        usize::try_from(self.current_player_index()).ok().and_then(|i| self.player_in(world, i))
    }
    /// Bind the published identities to a borrowed arena for this operation.
    pub fn in_arena<'a>(self, world: &'a crate::World) -> ArenaView<'a>
    where
        't: 'a,
    {
        ArenaView { header: self, arena: world }
    }
    /// Published identity only. Reading a handle never follows a pointer.
    pub fn player_key(&self, index: usize) -> Option<PlayerHandle> {
        *self.records.rts().players.get(index)?
    }
    /// [`Self::player_key`] as an integer, for the callers that still pass one.
    pub fn player_handle(&self, index: usize) -> Option<u64> {
        self.player_key(index).map(PlayerHandle::raw_u64)
    }
    pub fn current_player_key(&self) -> Option<PlayerHandle> {
        self.player_key(usize::try_from(self.current_player_index()).ok()?)
    }
    /// [`Self::current_player_key`] as an integer, for the callers that still pass one.
    pub fn current_player_handle(&self) -> Option<u64> {
        self.current_player_key().map(PlayerHandle::raw_u64)
    }
    pub fn map_handle(&self) -> Option<MapHandle> {
        self.records.rts().map
    }
    /// `game_speed`
    pub fn game_speed(&self) -> f32 {
        self.records.rts().game_speed
    }
    /// `population_limit`
    pub fn population_limit(&self) -> i64 {
        self.records.rts().population_limit as i64
    }
    /// `player_population_limit`
    pub fn player_population_limit(&self) -> i64 {
        self.records.rts().player_population_limit as i64
    }
    /// `number_of_wonders_to_win`
    pub fn wonders_to_win(&self) -> u64 {
        self.records.fields().number_of_wonders_to_win as u64
    }
    pub fn game_options(&self) -> HeaderValue<EeAppOptionsFields> {
        HeaderValue(self.records.game_options())
    }
    pub fn lobby_options(&self) -> HeaderValue<EeAppOptionsFields> {
        HeaderValue(self.records.lobby_options())
    }
    pub fn victory_enabled(&self) -> bool {
        self.records.fields().victory_enabled
    }
    pub fn game_screen_active(&self) -> bool {
        self.records.fields().game_screen_active
    }
    pub fn loading_saved_game(&self) -> bool {
        self.records.fields().loading_saved_game
    }
    pub fn cheats_enabled(&self) -> bool {
        self.records.fields().cheats_enabled
    }
    pub fn in_cinematic(&self) -> bool {
        self.records.fields().in_cinematic
    }
    pub fn user_paused(&self) -> bool {
        self.records.fields().user_paused
    }
    pub fn using_carbon(&self) -> bool {
        self.records.fields().using_carbon
    }
    pub fn teams_locked(&self) -> bool {
        self.records.fields().teams_locked
    }
    /// `clearing`
    pub fn clearing(&self) -> bool {
        self.records.fields().clearing
    }
    /// The clock's record, while a physics worker is registered.
    pub fn physics(&self) -> Option<EeUnitsPhysicsSaved> {
        match self.records {
            HeaderRef::World(world) => world.published_physics(),
            #[cfg(test)]
            HeaderRef::Fixture(_) => None,
        }
    }

    /// `gPhysics->mGameTime` (0 before the physics exists)
    pub fn game_time(&self) -> i64 {
        self.physics().map_or(0, |p| p.game_time as i64)
    }
    /// `gPhysics->mTickTimeMs` (0 before the physics exists)
    pub fn tick_ms(&self) -> i64 {
        self.physics().map_or(0, |p| p.tick_time_ms as i64)
    }
    /// Borrow the published header without following links.
    pub fn header_of(world: &'t crate::World) -> Option<Self> {
        world.published().map(|header| header.of(world))
    }

    /// Borrow the published header and its arena together.
    pub fn from_world(world: &'t crate::World) -> Option<ArenaView<'t>> {
        Some(Self::header_of(world)?.in_arena(world))
    }
}

/// A publication with a live arena borrow. Only this view resolves object links.
#[derive(Clone, Copy)]
pub struct ArenaView<'t> {
    header: WorldView<'t>,
    arena: &'t crate::World,
}

impl<'t> std::ops::Deref for ArenaView<'t> {
    type Target = WorldView<'t>;

    fn deref(&self) -> &Self::Target {
        &self.header
    }
}

impl<'t> ArenaView<'t> {
    pub fn header(self) -> WorldView<'t> {
        self.header
    }
    pub(crate) fn world(&self) -> &'t crate::World {
        self.arena
    }
    /// Nonempty published slots in RTS order. During setup this order can
    /// differ from the installed simulation roster. Read the header once.
    pub(crate) fn published_players(&self) -> impl Iterator<Item = PlayerView<'t>> + 't {
        let rts = self.rts();
        let arena = self.arena;
        rts.get()
            .players
            .into_iter()
            .take(rts.get().num_players as usize)
            .filter_map(move |player| PlayerView::from_world_handle(arena, player))
    }
    /// `players[index]` (None past the 17 slots or for an empty slot)
    pub fn player(&self, index: usize) -> Option<PlayerView<'t>> {
        if index >= EE_WORLD_PLAYER_SLOTS {
            return None;
        }
        PlayerView::from_world_handle(self.arena, self.player_key(index)?)
    }
    /// `GetCurrentPlayer()`: `players[current_player]`
    pub fn current_player(&self) -> Option<PlayerView<'t>> {
        usize::try_from(self.current_player_index()).ok().and_then(|i| self.player(i))
    }
    /// Resolve the published map, including a staged editor map.
    pub fn map(&self) -> Option<MapView<'t>> {
        self.arena.map_by_handle(self.map_handle()?).map(MapView::from_map)
    }
}

impl crate::World {
    /// Worker-owned timers can run before an RTS header is installed.
    /// Unlike game_time_ms, these follow the simulation's own running
    /// clock even when a different header is visible during a load.
    pub(crate) fn simulation_time_ms(&self) -> u32 {
        self.simulation_clock().map_or(0, |p| p.game_time as u32)
    }

    /// Installed maps and rosters may substitute for published records
    /// only in an explicit standalone match, never during staged loading.
    pub(crate) fn standalone_match(&self) -> bool {
        self.publication.is_none() && self.standalone_speed().is_some()
    }

    /// Live games always follow their published state, even during setup.
    /// A staged live clock is not an installed standalone simulation clock.
    pub(crate) fn unit_clock(&self) -> Option<EeUnitsPhysicsSaved> {
        match WorldView::from_world(self) {
            Some(view) => view.physics(),
            None => self.standalone_physics(),
        }
    }

    pub(crate) fn in_cinematic(&self) -> bool {
        match WorldView::from_world(self) {
            Some(view) => view.in_cinematic(),
            None => self.standalone_cinematic.is_some_and(|id| self.scenario().manager(id).is_some()),
        }
    }
}

/// Read the live option first, including a published selection of zero.
/// A standalone match has its own selection even when it shares the data.
pub fn game_variant_id(world: &crate::World) -> usize {
    WorldView::from_world(world).map_or_else(
        || world.standalone_options.as_ref().map_or(world.standalone_variant, |options| options.variant),
        |view| view.game_options().get().variant,
    ) as usize
}

/// Resolve a game's selected variant against its own installed data.
pub fn game_variant(world: &crate::World) -> Option<ee_data::tables::EeDataGameVariantFields> {
    world.data.game_variant(game_variant_id(world))
}

// ============================================================================
// WP-C: Map, tiles and areas (`MapView`, `TileView`)
// ============================================================================

/// The map (`Map`; its handle is the one the `World` gave it).
#[derive(Clone, Copy)]
pub struct MapView<'t> {
    map: &'t crate::world::map::Map,
}

impl<'t> MapView<'t> {
    /// The view of a borrowed [`Map`](crate::world::map::Map).
    pub fn from_map(map: &'t crate::world::map::Map) -> Self {
        MapView { map }
    }
    /// Safe view of `world`'s active [`Map`](crate::world::map::Map).
    pub fn from_world(world: &'t crate::World) -> Option<Self> {
        world.map().map(Self::from_map)
    }
    /// Safe view of `world`'s active [`Map`](crate::world::map::Map) if its handle matches `handle`.
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<MapHandle>) -> Option<Self> {
        let key = handle.key()?;
        world.map().filter(|m| m.key() == Some(key)).map(Self::from_map)
    }
    /// Underlying [`Map`](crate::world::map::Map) reference.
    pub fn as_map(&self) -> &'t crate::world::map::Map {
        self.map
    }
    pub fn key(&self) -> Option<crate::ids::MapHandle> {
        self.map.key()
    }
    /// The engine half's record (`EeUnitsRtsMapFields`, the original's RTSMap)
    pub fn rts(&self) -> Record<'t, EeUnitsRtsMapFields> {
        Record::from_ref(&self.map.rts)
    }
    /// `EEMap`'s record (`EeUnitsMapFields`)
    pub fn fields(&self) -> Record<'t, EeUnitsMapFields> {
        Record::from_ref(&self.map.fields)
    }
    /// `size` (tiles per side)
    pub fn size(&self) -> i64 {
        self.map.size()
    }
    /// `u19561c`: the player count the tiles' visibility words are for
    pub fn player_count(&self) -> u64 {
        self.map.player_count()
    }
    /// Safe shared reference to the map's unit regions for `'t` (`None` before the map has them).
    pub fn unit_regions_ref(&self) -> Option<&'t crate::combat::regions::EeCombatUnitRegions> {
        self.map.unit_regions_ref()
    }
    /// The visibility words per tile (two players a word)
    pub fn visibility_words(&self) -> usize {
        self.map.words_per_tile()
    }
    /// `GetTile(x, y)`: None off the map (the unsigned compare) or where the map has no tile
    pub fn tile(&self, x: i64, y: i64) -> Option<TileView<'t>> {
        self.map.tile(x, y).map(TileView::from_tile)
    }
}

/// A map tile (`Tile`; its handle names the map and the tile's index in it).
#[derive(Clone, Copy)]
pub struct TileView<'t> {
    tile: &'t crate::world::map::Tile,
}

impl<'t> TileView<'t> {
    /// The view of a borrowed [`Tile`](crate::world::map::Tile).
    pub fn from_tile(tile: &'t crate::world::map::Tile) -> Self {
        TileView { tile }
    }
    /// Safe view of a tile in `world`'s map at `pos`.
    pub fn from_world(world: &'t crate::World, pos: crate::ids::TilePos) -> Option<Self> {
        world.map()?.tile_at_pos(pos).map(Self::from_tile)
    }
    /// Safe view of a tile in `world`'s map by its handle (`None` for 0 or an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<TileHandle>) -> Option<Self> {
        let map = world.map()?;
        let idx = map.array_index_of_handle(handle)?;
        map.tile_by_array_index(idx as usize).map(Self::from_tile)
    }
    /// Underlying [`Tile`](crate::world::map::Tile) reference.
    pub fn as_tile(&self) -> &'t crate::world::map::Tile {
        self.tile
    }
    pub fn key(&self) -> Option<TileHandle> {
        self.tile.key()
    }
    /// `terrain_type`
    pub fn terrain_type(&self) -> TerrainType {
        self.tile.terrain_type()
    }
    /// `height`
    pub fn height(&self) -> f32 {
        self.tile.height()
    }
    /// `mAIValue`
    pub fn ai_value(&self) -> i8 {
        self.tile.ai_value()
    }
    /// `mVisibility[word]`, None while the tile has no words.
    pub fn visibility_word(&self, word: usize) -> Option<u32> {
        self.tile.visibility_word(word)
    }
    /// `mVisibility != NULL` (the tile has allocated visibility words).
    pub fn has_visibility(&self) -> bool {
        self.tile.has_visibility()
    }
    /// `GetVisibility(player)`: the player's count in its 16-bit half of the word, as the C++ masks it (0xff); 0
    /// while the tile has no words.
    pub fn visibility(&self, player: usize) -> u32 {
        self.tile.visibility(player)
    }
    /// The units on the tile resolved against `world` without re-entering the global world lock.
    pub fn units_in(&self, world: &'t crate::World) -> impl Iterator<Item = Option<UnitView<'t>>> + 't {
        self.tile.units().iter().copied().map(move |unit| UnitView::from_world_handle(world, unit))
    }
}
