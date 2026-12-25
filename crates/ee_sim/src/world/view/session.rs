//! A read of the world: who holds it, and what it shows of the players' slots.

use super::*;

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
    pub(super) header: Option<Header>,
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
    pub(super) session: ReadSession<'w>,
    _thread: PhantomData<std::rc::Rc<()>>,
    #[cfg(debug_assertions)]
    pub(super) owner: std::thread::ThreadId,
}

/// Which publication an operation belongs to, if its World had one. Mint a new
/// thread-bound read token on each callback. No player or tile is retained.
#[derive(Clone)]
pub(crate) struct WorldPublication {
    records: Option<Publication>,
}

pub(super) enum ReadSession<'w> {
    Borrowed(&'w crate::World),
    Resources(std::sync::Arc<super::super::game_hooks::SharedWorld>),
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
    pub(super) fn new(session: ReadSession<'w>) -> Self {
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
    pub(in crate::world) fn scan_in<'a>(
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
        resources: &'a super::super::game_hooks::EffectResources,
        effect: impl Into<Option<super::super::graphic_effects::GraphicEffectId>>,
    ) -> Option<super::super::graphic_effects::EffectMediaSetup<'a>> {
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

impl Drop for RecordRead<'_> {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        debug_assert_eq!(self.owner, std::thread::current().id(), "read token ended on another thread");
    }
}
