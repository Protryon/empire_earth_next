//! The views of a group and of a player.

use super::*;

/// A generation-checked group link. Resolve it against the token on every
/// access because selection callbacks can change membership or retire it.
#[derive(Clone, Copy)]
pub struct GroupView<'t> {
    pub(super) id: GroupId,
    pub(super) token: &'t RecordRead<'t>,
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
    pub fn unit_type_count(&self, unit_type: ClassId) -> i32 {
        self.token.inspect(|w| w.groups().get(self.id)?.type_counts.get(&unit_type).copied()).unwrap_or(0) as i32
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
    pub(super) player: &'t crate::world::player::Player,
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
