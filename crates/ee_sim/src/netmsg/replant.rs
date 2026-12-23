//! Replant proposals leave the simulation through the transport. Only an
//! accepted record comes back through the command stream. No proposal ID or
//! sender address crosses that boundary.

use super::{is_granary, Simulation, View};
#[cfg(test)]
use crate::ids::SavedUnitId;
use crate::ids::{GroupId, PlayerHandle, UnitHandle};
use crate::units::uc_create::FarmPlot;
#[cfg(not(test))]
use crate::world::game_hooks::GameWorld;
use crate::World;

/// One accepted queue entry. The driver consumes it at its original input
/// position, after fast-selection checks. Equal farm IDs in separate accepted
/// entries are separate commands. Never deduplicate on the ID.
#[derive(Debug, PartialEq, Eq)]
pub struct AcceptedReplant {
    slot: u8,
    target: u32,
}

impl AcceptedReplant {
    /// The two fields of an accepted kMessageReplantFarms. The high bits
    /// of a saved unit ID are significant. Only all ones means selection.
    pub fn new(slot: u8, target: u32) -> Self {
        Self { slot, target }
    }

    fn resolve(self, world: &World) -> Option<ReplantOrders> {
        let selection = if self.target == u32::MAX {
            let player = super::accepted::sender(world, self.slot)?;
            (Some(player.handle()), player.objects.mActiveGroup)
        } else {
            (None, None)
        };
        ReplantOrders::start_in(world, self.target, selection)
    }

    /// Both connected games and standalone playback use this entry point.
    /// WorldStore playback has no live route to resubmit proposals.
    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        self.into_pass().apply(owner, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn into_pass(self) -> super::UnitPass {
        super::UnitPass::Replant(ReplantPass::Accepted(self))
    }
}

/// Resolve the first action under the accepting read. Keep only the original
/// count across replant callbacks, as they can change later group slots.
pub(crate) struct ReplantOrders {
    player: Option<PlayerHandle>,
    group: Option<GroupId>,
    first: Option<UnitHandle>,
    remaining: std::ops::Range<u32>,
}

impl ReplantOrders {
    pub(crate) fn start_in(
        world: &World,
        target: u32,
        (player, group): (Option<PlayerHandle>, Option<GroupId>),
    ) -> Option<Self> {
        let mut view = View(world);
        if target != u32::MAX {
            let linked = super::accepted::linked_unit(world, target);
            if !view.has_tile(linked) {
                return None;
            }
            let farm = view.complex(linked);
            if !is_granary(view.unit_type(farm)) {
                return None;
            }
            return Some(Self { player: view.owner(farm), group: None, first: farm, remaining: 0..0 });
        }
        let first = view.group_unit(group, 0);
        if first.is_none() || !is_granary(view.unit_type(first)) {
            return None;
        }
        let count = view.group_count(group);
        Some(Self { player, group, first, remaining: 1..count })
    }

    fn next_member(&mut self, world: &World) -> Option<UnitHandle> {
        if let Some(first) = self.first.take() {
            return Some(first);
        }
        let mut view = View(world);
        for i in self.remaining.by_ref() {
            let unit = view.group_unit(self.group, i);
            if is_granary(view.unit_type(unit)) {
                return unit;
            }
        }
        None
    }

    #[cfg(not(test))]
    pub(crate) fn apply(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        super::UnitPass::Replant(ReplantPass::Selected(self)).apply(owner, sim_world);
    }
}

/// AI commands already selected their first granary in the sender's edit.
/// Read its plot after that edit returns, just as for subsequent members.
pub(super) enum ReplantPass {
    Accepted(AcceptedReplant),
    Selected(ReplantOrders),
}

impl ReplantPass {
    pub(super) fn advance(self, world: &World) -> Option<(ReplantOrders, Option<FarmPlot>)> {
        let mut orders = match self {
            Self::Accepted(input) => input.resolve(world)?,
            Self::Selected(orders) => orders,
        };
        while let Some(farm) = orders.next_member(world) {
            if let Some(plot) = FarmPlot::resolve(world, farm.raw_u64(), PlayerHandle::opt_u64(orders.player)) {
                return Some((orders, Some(plot)));
            }
        }
        // A valid order still flushes outputs when no class was installed.
        Some((orders, None))
    }
}

#[cfg(not(test))]
impl ReplantOrders {
    pub(super) fn approve(&self, world: &mut World, plot: FarmPlot) -> Option<FarmPlot> {
        self.player.is_some_and(|player| plot.approved(world, player)).then_some(plot)
    }

    pub(super) fn plant(
        self,
        owner: &dyn GameWorld,
        plot: Option<FarmPlot>,
        sim_world: &mut crate::World,
    ) -> Option<ReplantPass> {
        if let Some(plot) = plot {
            crate::units::uc_create::game::replant(owner, plot, PlayerHandle::opt_u64(self.player), sim_world);
        }
        // A refusal on one plot does not cancel later group members.
        if !self.remaining.is_empty() {
            return Some(ReplantPass::Selected(self));
        }
        crate::app::active::flush_world(owner, sim_world);
        owner.flush_outputs_in(sim_world);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::{
        ids::{ClassId, PlayerId, TileNodeHandle},
        world::{outputs::Output, Group, Player, Unit, UnitClass},
    };

    fn granary(world: &mut World, player: PlayerId, id: u32) -> UnitHandle {
        let class = ClassId::new(1);
        if world.class(class).is_none() {
            let mut building = UnitClass::new();
            building.fields.mUnitType = super::super::UNIT_TYPE_GRANARY;
            world.unit_classes_mut().insert(class, building);
        }
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = id;
        unit.rts.mPlayer = Some(player);
        unit.unit.mUnitClass = Some(class);
        unit.rts.mTileNode = TileNodeHandle::from_u64(1);
        let (key, handle) = world.units_mut().insert_unit(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        let bucket = &mut world.player_mut(player).unwrap().buckets[id as usize & 0x7f];
        bucket.first = handle.raw();
        bucket.count = 1;
        handle
    }

    #[test]
    fn duplicate_proposals_are_not_inputs_and_late_acceptance_resolves_the_live_owner() {
        let mut world = World::new();
        let origin = PlayerId::new(1).unwrap();
        let current = PlayerId::new(2).unwrap();
        assert!(world.set_player(origin, Box::new(Player::new())).is_none());
        assert!(world.set_player(current, Box::new(Player::new())).is_none());
        let id = SavedUnitId::from_parts(origin, 7);
        let farm = granary(&mut world, origin, id.raw());
        for _ in 0..2 {
            world.request_replant(id.raw());
        }
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::ProposeReplant { unit_id: id }, Output::ProposeReplant { unit_id: id }]
        );
        // A single accepted command arrives later. Its originating slot is
        // immaterial for a named granary. No address survived the delay.
        let delayed = AcceptedReplant::new(0xff, id.raw());
        world.units_mut().get_by_handle_mut(farm).unwrap().rts.mPlayer = Some(current);
        let mut orders = delayed.resolve(&world).unwrap();
        assert_eq!(orders.player, world.player_key(current));
        assert_eq!(orders.next_member(&world), Some(farm));
        assert!(orders.next_member(&world).is_none());
        assert!(world.take_outputs().is_none());

        // A distinct later queue entry can name the same farm. Its state
        // must be checked again, including removal from the tile.
        assert!(AcceptedReplant::new(3, id.raw()).resolve(&world).is_some());
        world.units_mut().get_by_handle_mut(farm).unwrap().rts.mTileNode = None;
        assert!(AcceptedReplant::new(3, id.raw()).resolve(&world).is_none());
        assert!(AcceptedReplant::new(3, 0x8000_0007).resolve(&world).is_none());
    }

    #[test]
    fn selected_replant_uses_sender_and_reloads_later_group_slots_after_callbacks() {
        let mut world = World::new();
        let id = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mSlot = 8;
        assert!(world.set_player(id, player).is_none());
        let [a, b, c] = [1, 2, 3].map(|n| granary(&mut world, id, SavedUnitId::from_parts(id, n).raw()));
        let group = world.groups_mut().alloc(Group {
            units: [a, b].map(|unit| UnitHandle::from_u64(unit.raw_u64()).unwrap()).to_vec(),
            ..Default::default()
        });
        world.player_mut(id).unwrap().objects.mActiveGroup = Some(group);
        assert!(AcceptedReplant::new(7, u32::MAX).resolve(&world).is_none());
        let mut orders = AcceptedReplant::new(8, u32::MAX).resolve(&world).unwrap();
        assert_eq!(orders.player, world.player_key(id));
        assert_eq!(orders.next_member(&world), Some(a));
        let accepted = || ReplantPass::Accepted(AcceptedReplant::new(8, u32::MAX));
        let (_, missing) = accepted().advance(&world).unwrap();
        assert!(missing.is_none());
        // Missing technology tree chooses slot zero. The second plot must
        // reflect a change to the group after the first production check.
        world.unit_classes_mut().insert(ClassId::new(0), UnitClass::new());
        let (batch, first) = accepted().advance(&world).unwrap();
        assert!(first.is_some());
        world.groups_mut().get_mut(group).unwrap().units = vec![UnitHandle::from_u64(a.raw_u64()).unwrap()];
        let (_, second) = ReplantPass::Selected(batch).advance(&world).unwrap();
        assert!(second.is_none());
        world.groups_mut().get_mut(group).unwrap().units =
            [a, c, b].map(|unit| UnitHandle::from_u64(unit.raw_u64()).unwrap()).to_vec();
        assert_eq!(orders.next_member(&world), Some(c));
        assert_eq!(orders.next_member(&world), None);
        assert_eq!(orders.next_member(&world), None);
    }
}
