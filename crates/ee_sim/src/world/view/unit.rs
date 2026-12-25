//! A unit's view.

use super::*;

// ---- the views (partitioned by Phase 3 family ownership: WP-A..E)

// ============================================================================
// WP-E: Units (`UnitView`)
// ============================================================================

/// A unit object (`RTSUnit`, `EEUnit` or `EEComplexUnit`) of `ee_sim::world::unit::Units`
/// (`Arena<UnitId, UnitEntry>`): every view is made from an arena lookup.
#[derive(Clone, Copy)]
pub struct UnitView<'t> {
    pub(super) object: crate::ids::UnitHandle,
    pub(super) unit_id: crate::ids::UnitId,
    kind: ObjectKind,
    pub(super) world: &'t crate::World,
    pub(super) unit: &'t crate::world::Unit,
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
        let kind = unit.rts.object_kind;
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
        debug_assert!(self.kind.is_unit(), "ee_sim::world: an EEUnit member of an RTSUnit {:#x}", self.object.raw());
    }

    fn need_complex(&self) {
        debug_assert!(
            self.kind.is_complex(),
            "ee_sim::world: an EEComplexUnit member of a kind {:?} unit {:#x}",
            self.kind,
            self.object.raw()
        );
    }

    /// The unit's handle.
    pub fn key(&self) -> crate::ids::UnitHandle {
        self.object
    }
    /// The object's class.
    pub fn kind(&self) -> ObjectKind {
        self.kind
    }
    /// An `EEUnit` (or an `EEComplexUnit`).
    pub fn is_unit(&self) -> bool {
        self.kind.is_unit()
    }
    pub fn is_complex(&self) -> bool {
        self.kind.is_complex()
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
    /// Its tile, as (x, y) (`None` off the map).
    pub fn tile_xy(&self) -> Option<(i64, i64)> {
        self.rts_fields().tile_xy.map(|xy| xy.map(i64::from).into())
    }
    /// Its tile for what measures from it: far from everything while it is off the map (`tile_or_far` of its fields).
    pub fn tile_or_far(&self) -> (i64, i64) {
        self.rts_fields().tile_or_far().map(i64::from).into()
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
