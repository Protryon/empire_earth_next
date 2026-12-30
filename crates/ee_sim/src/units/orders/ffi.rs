//! RTS unit ID resolution, active unit selection, and orders.
//! Each World reserves 0xffffffff for units without an assigned ID.

use crate::ids::{PlayerHandle, UnitHandle};
#[cfg(not(test))]
use crate::netmsg::bodies::{Order, OrderResult};
#[cfg(not(test))]
use crate::units::host::{GameHost, GroupRef};
use std::collections::HashMap;

/// Units are named by their issued handles. Each registration and its deferred references are
/// updated under the same World borrow. Reload may temporarily install a second
/// generation before holders of the old unit release their references.
#[derive(Debug, Default)]
pub(crate) struct UnitIds {
    live: HashMap<u32, UnitHandle, std::hash::BuildHasherDefault<crate::world::handle_map::HandleHasher>>,
    shadowed: Vec<(u32, UnitHandle)>,
    dying: Vec<(u32, UnitHandle)>,
    clearing: bool,
}

impl UnitIds {
    /// Both generations can occur during reload. Resolve each key through
    /// the normal live lookup so the clearing generation keeps precedence.
    pub(super) fn live_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.live.keys().copied().chain(self.shadowed.iter().map(|&(id, _)| id))
    }

    #[cfg(test)]
    pub(crate) fn reload_fixture(units: &[(u32, UnitHandle)], clearing: bool) -> Self {
        let mut ids = Self { clearing, ..Self::default() };
        for &(id, handle) in units {
            ids.register(id, handle);
        }
        ids
    }

    pub(crate) fn register(&mut self, id: u32, unit: impl Into<Option<UnitHandle>>) {
        let unit = unit.into();
        let old = match unit {
            Some(unit) => self.live.insert(id, unit),
            None => self.live.remove(&id),
        };
        if let Some(old) = old.filter(|&old| Some(old) != unit) {
            self.shadowed.push((id, old));
        }
    }

    pub(crate) fn unregister(&mut self, id: u32, unit: impl Into<Option<UnitHandle>>) -> bool {
        let Some(unit) = unit.into() else { return false };
        self.shadowed.retain(|&entry| entry != (id, unit));
        if self.live.get(&id) == Some(&unit) {
            self.live.remove(&id);
            self.dying.push((id, unit));
            true
        } else {
            self.dying.retain(|&(_, dying)| dying != unit);
            false
        }
    }

    pub(crate) fn resolve(&self, id: u32, lookup: UnitLookup) -> Option<UnitHandle> {
        if id == crate::units::host::EE_UNIT_ID_NONE {
            return None;
        }
        if self.clearing {
            if let Some(&(_, unit)) = self.shadowed.iter().find(|&&(key, _)| key == id) {
                return Some(unit);
            }
        }
        let live = self.live.get(&id).copied();
        if live.is_some() || matches!(lookup, UnitLookup::Live) {
            return live;
        }
        self.dying.iter().rev().find(|&&(key, _)| key == id).map(|&(_, unit)| unit)
    }
}

/// During reload, old holders release the oldest live unit, not the incoming generation.
/// Return the same session for teardown operations that must run without
/// borrowing the unit arena, including clearing placement ghosts.
/// The database stays installed through teardown, so its slot count also
/// bounds the hacked class media released after player units are removed.
pub fn set_clearing_in(
    w: &mut crate::World,
    on: bool,
) -> (std::sync::Arc<crate::world::game_hooks::SharedWorld>, usize) {
    if !on {
        // All outgoing unit callbacks, including the active queues' final
        // releases, have finished. Publish both changes together.
        w.patrol_groups_mut().reset_ids();
    }
    w.set_aside_incoming_maps(on);
    w.unit_ids.clearing = on;
    (w.shared.clone(), w.class_count())
}

/// Resolve an active RTS ID in this world, respecting shadowed entries during reload.
/// The registry may retain the handle of a unit that is gone, so validate membership in the same arena.
pub fn resolve_unit_in(world: &crate::World, id: u32) -> Option<&crate::world::unit::Unit> {
    let handle = world.unit_ids.resolve(id, UnitLookup::Live);
    world.units().get_by_handle(handle)
}

/// Live lookups ignore invalidated units. A holder of a reference may keep
/// resolving one until its final FreeNode releases the deferred entry.
#[derive(Clone, Copy)]
pub enum UnitLookup {
    Live,
    Held,
}

impl UnitLookup {
    /// Use this world's registry, including its temporary reload mappings.
    pub fn resolve_in(self, world: &crate::World, id: u32) -> Option<UnitHandle> {
        world.unit_ids.resolve(id, self)
    }
}

/// A pick returns unit IDs. A formation fill returns positions in the input list.
pub(super) enum Selection {
    Pick(PlayerHandle),
    Fill { player: Option<PlayerHandle>, slot: i64 },
}

/// A filter only needs a reference to the current refreshed row. Keep
/// that row local so selecting units never writes to the shared store.
pub(super) struct SelectionRows<'a> {
    world: &'a crate::World,
    current: Option<crate::units::store::EeUnitRecord>,
}

impl<'a> SelectionRows<'a> {
    pub(super) fn new(world: &'a crate::World) -> Self {
        Self { world, current: None }
    }
}

impl crate::units::store::UnitView for SelectionRows<'_> {
    fn unit(&mut self, id: u32) -> Option<&crate::units::store::EeUnitRecord> {
        self.current = self.world.unit_record(id);
        self.current.as_ref()
    }
}

/// A pick or fill can emit a capture once the group releases its World borrow.
#[must_use]
pub struct SelectedMembers {
    members: Vec<u32>,
    capture: Option<SelectionCapture>,
}

struct SelectionCapture {
    owner: std::sync::Arc<crate::app::capture::Recording>,
    tag: u32,
    bytes: Vec<u8>,
}

impl SelectedMembers {
    pub fn unrecorded(members: Vec<u32>) -> Self {
        Self { members, capture: None }
    }

    /// An unrecorded pick can publish members in the same world edit.
    /// A recorded pick must first complete the stream write outside it.
    pub(super) fn into_unrecorded(self) -> Result<Vec<u32>, Self> {
        if self.capture.is_some() {
            Err(self)
        } else {
            Ok(self.members)
        }
    }

    pub(super) fn finish(self) -> Vec<u32> {
        if let Some(SelectionCapture { owner, tag, bytes }) = self.capture {
            owner.commit(tag, &bytes);
        }
        self.members
    }
}

impl Selection {
    /// Resolve the live rows and recording owner together. Even an empty
    /// live selection records case 100, while dry fills never record.
    pub(super) fn read(self, world: &crate::World, ids: &[u32]) -> SelectedMembers {
        use crate::units::pick_sweep::{fill_record, pick_record, player_index, FILL_TAG, PICK_TAG};
        let mut rows = SelectionRows::new(world);
        let mut result = SelectedMembers::unrecorded(Vec::with_capacity(ids.len()));
        let player = match self {
            Self::Pick(player) => {
                crate::units::select::select_pick(&mut rows, Some(player), ids, &mut result.members);
                Some(player)
            }
            Self::Fill { player, slot } => {
                crate::units::group::fill_members(&mut rows, ids, slot, &mut result.members);
                player
            }
        };
        if let Some(player) = player.filter(|_| world.shared.recording.active()) {
            let index = crate::world::WorldView::from_world(world).map_or(-1, |v| player_index(&v, Some(player)));
            let (tag, bytes) = match self {
                Self::Pick(_) => (PICK_TAG, pick_record(100, index, ids, &result.members)),
                Self::Fill { slot, .. } => (FILL_TAG, fill_record(100, index, slot, ids, &result.members)),
            };
            result.capture = Some(SelectionCapture { owner: world.shared.recording.clone(), tag, bytes });
        }
        result
    }

    #[cfg(test)]
    fn collect(self, ids: &[u32]) -> Vec<u32> {
        crate::world::game_hooks::with_world(|world| self.read(world, ids)).finish()
    }
}

#[cfg(test)]
pub(super) fn fill_members(ids: &[u32], slot: i64) -> Vec<u32> {
    if ids.is_empty() {
        return Vec::new();
    }
    Selection::Fill { player: None, slot }.collect(ids)
}

/// Dispatch one message on one host. The returned point reflects any path
/// adjustment and a cheat returns the class it created.
#[cfg(not(test))]
pub fn unit_order(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    group: Option<crate::ids::GroupId>,
    order: Order,
    sim_world: &mut crate::World,
) -> OrderResult {
    use crate::units::{boarding, commands, group, hack, rally, research};
    let h = &mut GameHost::orders(owner);
    use Order::*;
    let g = group.map_or(GroupRef::Missing, GroupRef::Live);
    match order {
        AddPatrolPoint { x, y } => group::add_patrol_point(h, player, g, x, y, sim_world),
        AttackGround { x, y } => group::attack_ground(h, player, g, x, y, sim_world),
        AttackUnit { target, queued, convert } => group::attack_unit(h, player, g, target, queued, convert, sim_world),
        BuildGate(gate) => gate.apply(owner, sim_world),
        BuildUnit { technology, x, y, queued } => {
            commands::build_unit(h, player, g, technology, x, y, queued, sim_world)
        }
        BuildWall { technology, start, end } => group::build_wall(h, player, g, technology, start, end, sim_world),
        CastCalamity { caster, target, tile, technology } => {
            commands::cast_calamity(h, player, g, caster, target, tile, technology, sim_world)
        }
        ClearAirportCommands => rally::clear_airport_commands(h, g, sim_world),
        DropoffResource { target } => group::dropoff_resource(h, player, g, target, sim_world),
        Explore => group::explore(h, player, g, sim_world),
        Gather { target, queued } => group::gather(h, player, g, target, queued, sim_world),
        HackNewUnit { unit_type, x, y, player: owner } => {
            let made = hack::hack_new_unit(h, player, unit_type, x, y, owner, sim_world);
            return made.map_or(OrderResult::Done, OrderResult::Created);
        }
        HealUnit { target } => group::heal_unit(h, player, g, target, sim_world),
        LoadGarrison { target } => boarding::load_garrison(h, player, g, target, sim_world),
        LoadTransport { transport, passenger } => {
            boarding::load_transport(h, player, g, transport, passenger, sim_world)
        }
        PathTo { x, y, facing, forced, rotating, queued, group_movement } => {
            let opts = group::PathToOptions { facing, forced, rotating, queued, group_movement };
            let (x, y) = group::path_to(h, player, g, x, y, opts, sim_world).unwrap_or((x, y));
            return OrderResult::Moved { x, y };
        }
        Patrol { target } => group::patrol(h, player, g, target, sim_world),
        Repair { target, queued } => group::repair(h, player, g, target, queued, sim_world),
        Research { building, technology, five } => {
            let mut order = research::Research::new(player, research::Selection::Group(g), building, technology, five);
            while let Some(queue) = {
                let mut world = &*sim_world;
                order.next(&mut world, |_, _| {})
            } {
                queue.issue(h, technology, sim_world);
            }
        }
        SetAirportCommand { x, y, command, target, queued } => {
            rally::set_airport_command(h, player, g, x, y, command, target, queued, sim_world)
        }
        SetRallyGoal { building, x, y, target, queued } => {
            rally::set_rally_goal(h, player, building, x, y, target, queued, sim_world)
        }
        SmartFarmers { target, queued } => commands::smart_farmers(h, player, g, target, queued, sim_world),
        StopActiveGroup => rally::stop_active_group(h, g, sim_world),
        UnloadTransport { x, y } => group::unload_transport(h, player, g, x, y, sim_world),
    }
    OrderResult::Done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerHandle;
    use crate::unit_ids::Domains;
    use crate::units::store::{stage, EeUnitRecord};
    use crate::world::game_hooks::with_world_mut;

    fn clear_player(player: PlayerHandle) -> u32 {
        crate::world::game_hooks::with_world_mut(|w| crate::units::us_fill::clear_player(w, player))
    }

    #[test]
    fn dump_preserves_list_positions_when_units_are_missing_or_retired() {
        use crate::app::active::StepList;
        use crate::app::active_ffi::{active_record_ids_in, active_set_list_in};
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.rts.unit_id = 123;
        let (_, handle) = world.units_mut().insert(unit, false);
        world.unit_ids.register(7, Some(handle));
        active_set_list_in(&mut world, StepList::Activate, &[7, u32::MAX, 88, 7]);
        assert_eq!(active_record_ids_in(&world, StepList::Activate), [123, 0, 0, 123]);
        assert!(world.unit_ids.unregister(7, Some(handle)));
        assert_eq!(active_record_ids_in(&world, StepList::Activate), [0; 4]);
    }

    #[test]
    fn worlds_do_not_share_live_or_deferred_ids() {
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        a.unit_ids.register(1, Some(UnitHandle::fixture(123)));
        b.unit_ids.register(1, Some(UnitHandle::fixture(456)));
        assert!(a.unit_ids.unregister(1, Some(UnitHandle::fixture(123))));
        assert_eq!(UnitLookup::Held.resolve_in(&a, 1), Some(UnitHandle::fixture(123)));
        assert_eq!(UnitLookup::Live.resolve_in(&a, 1), None);
        assert_eq!(UnitLookup::Live.resolve_in(&b, 1), Some(UnitHandle::fixture(456)));
        a.clear();
        assert_eq!(a.unit_ids.resolve(1, UnitLookup::Held), None);
        assert_eq!(b.unit_ids.resolve(1, UnitLookup::Live), Some(UnitHandle::fixture(456)));
    }

    #[test]
    fn active_unit_reads_follow_reload_and_reject_dead_and_foreign_handles() {
        use crate::world::unit::Unit;
        let mut world = crate::World::new();
        let (_, old) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (_, new) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        world.unit_ids.register(7, Some(old));
        world.unit_ids.register(7, Some(new));
        assert_eq!(resolve_unit_in(&world, 7).unwrap().key(), Some(new));
        world.unit_ids.clearing = true;
        assert_eq!(resolve_unit_in(&world, 7).unwrap().key(), Some(old));
        world.unit_ids.clearing = false;
        assert!(world.unit_ids.unregister(7, Some(new)));
        assert!(resolve_unit_in(&world, 7).is_none());
        world.unit_ids.register(u32::MAX, Some(old));
        assert!(resolve_unit_in(&world, u32::MAX).is_none());
        let mut other = crate::World::new();
        other.unit_ids.register(7, Some(old));
        assert!(resolve_unit_in(&other, 7).is_none());
    }

    #[test]
    fn active_handles_keep_save_order_and_resolve_the_selected_generation() {
        use crate::app::active::{Lists, StepList};
        let mut world = crate::World::new();
        world.unit_ids.register(4, Some(UnitHandle::fixture(41)));
        world.unit_ids.register(4, Some(UnitHandle::fixture(42)));
        world.unit_ids.register(9, Some(UnitHandle::fixture(99)));
        assert!(world.unit_ids.unregister(9, Some(UnitHandle::fixture(99))));
        world.unit_ids.register(u32::MAX, Some(UnitHandle::fixture(1)));
        let h = UnitHandle::from_raw;
        let cell = std::cell::RefCell::new(&mut world);
        let lists = Lists::InWorld(&cell);
        lists.set_list(StepList::Activate, &[9, 4, u32::MAX, 0, 4]);
        assert_eq!(
            crate::app::active_ffi::active_handles_in(&cell.borrow(), StepList::Activate),
            [None, h(42), None, None, h(42)]
        );
        cell.borrow_mut().unit_ids.clearing = true;
        assert_eq!(
            crate::app::active_ffi::active_handles_in(&cell.borrow(), StepList::Activate),
            [None, h(41), None, None, h(41)]
        );
    }

    #[test]
    fn the_world_registry_round_trips() {
        let mut world = crate::World::new();
        let id = 0xfe00_0042;
        let unit = UnitHandle::fixture(0x1000);
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), None);
        world.unit_ids.register(id, unit);
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), Some(unit));
        assert!(!world.unit_ids.unregister(id, Some(UnitHandle::fixture(0x2000))));
        assert!(world.unit_ids.unregister(id, unit));
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), None);
    }

    #[test]
    fn a_referenced_unit_resolves_after_invalidation_until_it_is_freed() {
        let mut world = crate::World::new();
        let id = 0xfe00_0044;
        let unit = UnitHandle::fixture(0x5000);
        world.unit_ids.register(id, unit);
        assert_eq!(UnitLookup::Held.resolve_in(&world, id), Some(unit));
        // the invalidation's FreeNode: out of the registry, still referenced (a path node, an active list)
        assert!(world.unit_ids.unregister(id, unit));
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), None);
        assert_eq!(UnitLookup::Held.resolve_in(&world, id), Some(unit));
        // the freeing FreeNode: the last reference went
        assert!(!world.unit_ids.unregister(id, unit));
        assert_eq!(UnitLookup::Held.resolve_in(&world, id), None);
    }

    #[test]
    fn a_unit_whose_id_is_taken_over_resolves_while_the_world_clears() {
        let mut world = crate::World::new();
        let id = 0xfe00_0043;
        let [old, new] = [0x3000, 0x4000].map(UnitHandle::fixture);
        world.unit_ids.register(id, old);
        world.unit_ids.register(id, new); // a loaded unit takes the id while the old one lives
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), Some(new));
        let (outgoing, slots) = set_clearing_in(&mut world, true);
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), Some(old));
        world.unit_ids.register(id, new); // the same unit again: nothing new shadowed
        assert!(!world.unit_ids.unregister(id, old)); // the old one freed: the entry stays the new one's
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), Some(new));
        let (current, after) = set_clearing_in(&mut world, false);
        assert_eq!(slots, after);
        assert!(std::sync::Arc::ptr_eq(&outgoing, &current));
        assert!(world.unit_ids.unregister(id, new));
        assert_eq!(UnitLookup::Live.resolve_in(&world, id), None);
    }

    #[test]
    fn independent_worlds_isolate_shadowing_invalid_ids_and_deferred_releases() {
        use crate::units::host::EE_UNIT_ID_NONE;
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        let id = 42;

        a.unit_ids.register(EE_UNIT_ID_NONE, Some(UnitHandle::fixture(0xdead)));
        b.unit_ids.register(EE_UNIT_ID_NONE, Some(UnitHandle::fixture(0xbeef)));
        assert_eq!(UnitLookup::Live.resolve_in(&a, EE_UNIT_ID_NONE), None);
        assert_eq!(UnitLookup::Held.resolve_in(&a, EE_UNIT_ID_NONE), None);
        assert_eq!(UnitLookup::Live.resolve_in(&b, EE_UNIT_ID_NONE), None);
        assert_eq!(UnitLookup::Held.resolve_in(&b, EE_UNIT_ID_NONE), None);

        a.unit_ids.register(id, Some(UnitHandle::fixture(0x1100)));
        b.unit_ids.register(id, Some(UnitHandle::fixture(0x2100)));
        a.unit_ids.register(id, Some(UnitHandle::fixture(0x1200)));
        b.unit_ids.register(id, Some(UnitHandle::fixture(0x2200)));
        assert_eq!(UnitLookup::Live.resolve_in(&a, id), Some(UnitHandle::fixture(0x1200)));
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));

        set_clearing_in(&mut a, true);
        assert_eq!(UnitLookup::Live.resolve_in(&a, id), Some(UnitHandle::fixture(0x1100)));
        assert_eq!(UnitLookup::Held.resolve_in(&a, id), Some(UnitHandle::fixture(0x1100)));
        assert_eq!(UnitLookup::Live.resolve_in(&a, EE_UNIT_ID_NONE), None);
        assert_eq!(UnitLookup::Held.resolve_in(&a, EE_UNIT_ID_NONE), None);
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));

        set_clearing_in(&mut b, true);
        assert!(!a.unit_ids.unregister(id, Some(UnitHandle::fixture(0x1100))));
        set_clearing_in(&mut a, false);
        assert_eq!(UnitLookup::Live.resolve_in(&a, id), Some(UnitHandle::fixture(0x1200)));
        assert_eq!(UnitLookup::Held.resolve_in(&a, id), Some(UnitHandle::fixture(0x1200)));
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), Some(UnitHandle::fixture(0x2100)));
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), Some(UnitHandle::fixture(0x2100)));

        assert!(!b.unit_ids.unregister(id, Some(UnitHandle::fixture(0x2100))));
        set_clearing_in(&mut b, false);
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));

        assert!(a.unit_ids.unregister(id, Some(UnitHandle::fixture(0x1200))));
        assert_eq!(UnitLookup::Live.resolve_in(&a, id), None);
        assert_eq!(UnitLookup::Held.resolve_in(&a, id), Some(UnitHandle::fixture(0x1200)));
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));

        assert!(b.unit_ids.unregister(id, Some(UnitHandle::fixture(0x2200))));
        assert_eq!(UnitLookup::Live.resolve_in(&b, id), None);
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));
        assert_eq!(UnitLookup::Held.resolve_in(&a, id), Some(UnitHandle::fixture(0x1200)));

        assert!(!a.unit_ids.unregister(id, Some(UnitHandle::fixture(0x1200))));
        assert_eq!(UnitLookup::Held.resolve_in(&a, id), None);
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), Some(UnitHandle::fixture(0x2200)));

        assert!(!b.unit_ids.unregister(id, Some(UnitHandle::fixture(0x2200))));
        assert_eq!(UnitLookup::Held.resolve_in(&b, id), None);
    }

    #[test]
    fn linked_edits_follow_the_complex_link_and_reject_retired_parts() {
        let sim_world = &mut crate::World::new();
        use crate::units::uc_body::{ready_placed_unit, EditTarget};
        use crate::world::Unit;
        let editor_id = 0xe500_0023;
        let (parent, handle, part) = with_world_mut(|w| {
            let mut linked = Box::new(Unit::new(true));
            linked.complex.power = 13;
            linked.complex.reload_timer = 17;
            let (part, _) = w.units_mut().insert(linked, false);
            let mut unit = Box::new(Unit::new(false));
            unit.unit.complex_unit = Some(part);
            let (parent, handle) = w.units_mut().insert(unit, false);
            w.unit_ids.register(editor_id, handle);
            (parent, handle, part)
        });
        let matrix = [[42.; 4]; 4];
        assert!(EditTarget::EditorUnit(u32::MAX).set_transform(matrix, sim_world).is_none());
        let direct = [[13.; 4]; 4];
        EditTarget::Direct(Some(handle)).set_transform(direct, sim_world).unwrap();
        EditTarget::EditorUnit(editor_id).set_transform(matrix, sim_world).unwrap();
        with_world_mut(|w| {
            assert_eq!(ready_placed_unit(w, Some(handle)), None);
            assert_eq!(w.units().get(part).unwrap().complex.reload_timer, 17);
            w.units_mut().get_mut(parent).unwrap().rts.tile_node = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
            ready_placed_unit(w, Some(handle)).unwrap();
            let linked = w.units().get(part).unwrap();
            assert_eq!(linked.physical_model.location.m, matrix);
            assert_eq!(linked.complex.power, 0); // absent stats
            assert_eq!(linked.complex.reload_timer, 0);
            assert_eq!(w.units().get(parent).unwrap().physical_model.location.m, direct);
            w.units_mut().remove(part);
        });
        assert_eq!(EditTarget::EditorUnit(editor_id).set_transform(matrix, sim_world), None);
        with_world_mut(|w| {
            assert_eq!(ready_placed_unit(w, Some(handle)), None);
            w.units_mut().remove(parent);
            assert!(w.unit_ids.unregister(editor_id, handle));
            assert!(!w.unit_ids.unregister(editor_id, handle));
        });
    }

    fn live_record(id: u32) -> Option<EeUnitRecord> {
        with_world_mut(|w| w.unit_record(id))
    }

    #[test]
    fn a_dry_fill_retains_the_read_generation_and_never_records() {
        let mut world = crate::World::new();
        let mut rec = EeUnitRecord {
            id: 27,
            player: Some(PlayerHandle::fixture(1)),
            object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
            valid: true,
            hit_points: 5,
            domains: Domains::LAND,
            ..Default::default()
        };
        stage(&mut world, rec);
        let read = |world: &crate::World| Selection::Fill { player: None, slot: 2 }.read(world, &[9, 27, 27]);
        let first = read(&world);
        assert!(first.capture.is_none());
        rec.hit_points = 0;
        stage(&mut world, rec);
        assert!(read(&world).finish().is_empty());
        assert_eq!(first.finish(), [1, 2]);
    }

    #[test]
    fn only_a_recorded_pick_must_yield_before_publishing_members() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::units::pick_sweep::{pick_record, PICK_TAG};
        let mut world = crate::World::new();
        let unit = EeUnitRecord {
            id: 15,
            player: Some(PlayerHandle::fixture(0x55)),
            object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
            complex: true,
            valid: true,
            built: true,
            goal_kind: None,
            ..Default::default()
        };
        stage(&mut world, unit);
        let ids = [15, 8, 15];
        let pick = |world: &crate::World, ids: &[u32]| {
            Selection::Pick(PlayerHandle::fixture(0x55)).read(world, ids).into_unrecorded()
        };
        assert!(matches!(pick(&world,&ids),Ok(result) if result==[15]));
        let bytes = recorded_on("pick", world.shared.recording.clone(), |_| {
            let recorded = pick(&world, &ids).unwrap_err();
            stage(&mut world, EeUnitRecord { built: false, ..unit });
            assert_eq!(recorded.finish(), [15]);
            assert!(pick(&world, &[]).unwrap_err().finish().is_empty());
        });
        let mut expected = record_bytes(PICK_TAG, &pick_record(100, -1, &ids, &[15]));
        expected.extend(record_bytes(PICK_TAG, &pick_record(100, -1, &[], &[])));
        assert_eq!(bytes, expected);
    }

    #[test]
    fn the_pick_reads_the_process_store() {
        // ids and a player no other test of this crate uses
        let rec = |id: u32| EeUnitRecord {
            id,
            owner: 0xfb,
            player: Some(PlayerHandle::fixture(0xfb00)),
            object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
            complex: true,
            valid: true,
            built: true,
            goal_kind: None,
            ..Default::default()
        };
        for id in [0xfb00_0001, 0xfb00_0002] {
            with_world_mut(|w| stage(w, rec(id)));
        }
        let ids = [0xfb00_0002u32, 0xfb00_0009, 0xfb00_0001, 0xfb00_0002];
        assert_eq!(Selection::Pick(PlayerHandle::fixture(0xfb00)).collect(&ids), &[0xfb00_0002, 0xfb00_0001]);
        assert!(Selection::Pick(PlayerHandle::fixture(0xfb00)).collect(&[]).is_empty());
        assert_eq!(clear_player(PlayerHandle::fixture(0xfb00)), 2);
    }

    #[test]
    fn fill_reads_the_process_store() {
        // ids and a player no other test of this crate uses
        let rec = |id: u32, hit_points: i64| EeUnitRecord {
            id,
            player: Some(PlayerHandle::fixture(0xfa00)),
            object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
            valid: true,
            hit_points,
            domains: Domains::LAND,
            ..Default::default()
        };
        for (id, hp) in [(0xfa00_0001, 5), (0xfa00_0002, 0)] {
            with_world_mut(|w| stage(w, rec(id, hp)));
        }
        let ids = [0xfa00_0002u32, 0xfa00_0009, 0xfa00_0001];
        assert_eq!(fill_members(&ids, 2), &[2]);
        assert!(fill_members(&ids, 1).is_empty());
        assert!(fill_members(&[], 0).is_empty());
        assert_eq!(Selection::Fill { player: Some(PlayerHandle::fixture(0xfb00)), slot: 2 }.collect(&ids), &[2]);
        assert!(Selection::Fill { player: Some(PlayerHandle::fixture(0xfb00)), slot: 0 }.collect(&[]).is_empty());
        assert_eq!(clear_player(PlayerHandle::fixture(0xfa00)), 2);
    }

    #[test]
    fn the_ground_attackers_test_reads_the_process_store() {
        // an id and a player no other test of this crate uses
        let rec = EeUnitRecord {
            id: 0xf900_0001,
            player: Some(PlayerHandle::fixture(0xf900)),
            object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
            can_attack_ground: true,
            ..Default::default()
        };
        with_world_mut(|w| stage(w, rec));
        let keeps = |id| crate::units::group::keeps_ground_attacker(live_record(id).as_ref());
        assert!(keeps(0xf900_0001));
        assert!(!keeps(0xf900_0002));
        assert_eq!(clear_player(PlayerHandle::fixture(0xf900)), 1);
        assert!(!keeps(0xf900_0001));
    }
}
