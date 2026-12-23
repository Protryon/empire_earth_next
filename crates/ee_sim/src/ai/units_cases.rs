//! AI command dispatch, borrowed player slots, building placement and improvement costs.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use super::more;
use super::*;
use crate::ids::PlayerHandle;

use crate::ai::units_command::{CommandSlot, CommandStep, RestoreSlot};
use crate::netmsg::{
    ai_units::{Action, Orders},
    bodies::Record,
};
use std::ops::ControlFlow::{self, Break, Continue};

/// Price the next improvement against the same class, queue and player balance.
pub(super) fn improve_cost(
    world: &crate::World,
    handle: PlayerHandle,
    order: crate::units::player::ImprovementOrder,
) -> Option<more::EeAiUnitsImproveCost> {
    let ty = order.unit_type as usize;
    let player = world.player_by_handle(handle)?;
    let class = ClassView::from_class(world.unit_classes().at(ty)?);
    let tech = world.tech();
    let node = tech.tree_get(player.objects.mTechnologies?, world.technology_of(Some(player), class.unit_class()))?;
    let costs = tech.node_data(node)?.fields.mCosts;
    if !world.tech_available(node) || tech.is_obsolete(node) {
        return None;
    }
    let upgrade = world.data.upgrade_by_addr(class.links().mImprovements.raw())?;
    let slot = player.objects.upgrades.get(ty).copied().unwrap_or(0);
    let scale = world.upgrade(slot).map_or(0.0, |u| u.fields.mCostScale);
    let modifier = player.computer().map(|cp| cp.fields.cost_scale());
    let cost_factor = upgrade.mFactors[order.index as usize].mScale;
    let level = order.level_in(world, Some(handle));
    let factor = cost_factor * level as f32;
    let cost = std::array::from_fn(|i| {
        let value = ee_base::math::um::lrintf(costs[2 + i] as f32 * scale * factor);
        modifier.map_or(0, |adjust| adjust.apply(value))
    });
    Some(more::EeAiUnitsImproveCost { level, max: upgrade.mMaxLevel as i32, cost })
}

/// Selection, dispatch and slot restoration are one program. Continue in
/// the same edit until a group or order actually needs a callback.
struct Command<'a, 't> {
    g: &'a CommandSeat<'t>,
    selection: Option<CommandSelection>,
    message: &'a EeAiUnitsMessage,
    record: Record<'a>,
    slot: Option<CommandSlot>,
    restore: Option<RestoreSlot>,
    orders: Orders,
}

impl PlayerMutation for &mut Command<'_, '_> {
    type Output = ControlFlow<Option<crate::ids::GroupId>, Action>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        if let Some(selection) = &mut self.selection {
            let g = self.g;
            if let Some(unit) = selection.next_in(world, |world, st, id| g.own_in(world, st, id)?.unit_id()) {
                let group = crate::units::player_lists::active_group(world, g.me_handle.0);
                return Continue(Action::Select(group, crate::ids::UnitHandle::from_u64(unit)));
            }
            self.selection = None;
        }
        let action = if let Some(slot) = self.slot.take() {
            match slot.begin(world, self.message.mode, &self.record) {
                CommandStep::Complete(group) => return Break(group),
                CommandStep::Dispatch { sender, restore } => {
                    self.restore = restore;
                    self.orders.start_in(world, self.g.t.header(), sender, self.message.kind, &self.record)
                }
            }
        } else {
            self.orders.resume_in(world)
        };
        if let Some(action) = action {
            return Continue(action);
        }
        Break(self.restore.take().and_then(|slot| slot.restore_in(world)))
    }
}

pub(super) fn exec(
    g: &CommandSeat<'_>,
    state: StateRef,
    m: &EeAiUnitsMessage,
    selection: Option<CommandSelection>,
    sim_world: &mut crate::World,
) {
    // No Lua API may run until this program returns. Keep the store
    // alive across selection, draws and slot restoration, never a borrow.
    let command = state.command();
    let state = command.state();
    let owner = state.owner;
    if selection.is_some()
        && !clear_group(owner, crate::units::player_lists::active_group(sim_world, g.me_handle.0), sim_world)
    {
        return;
    }
    let mut fields = m.fields();
    let record = Record::new(m.kind as u8, &mut fields);
    if m.mode == Execution::AsIs && matches!(m.kind, EEMessageID::kMessageBuildGate) {
        record.gate_order().apply(owner, sim_world);
        return;
    }
    let mut cmd = Command {
        g,
        selection,
        message: m,
        record,
        slot: Some(CommandSlot { roster: g.t.header(), player: g.me_handle.0 }),
        restore: None,
        orders: Orders::default(),
    };
    loop {
        match state.notify(&mut cmd, sim_world) {
            Continue(action) => cmd.orders.apply(owner, action, sim_world),
            Break(group) => {
                if let Some(group) = group {
                    clear_group(owner, Some(group), sim_world);
                }
                break;
            }
        }
    }
}

fn clear_group(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: Option<crate::ids::GroupId>,
    sim_world: &mut crate::World,
) -> bool {
    let Some(group) = group else {
        return false;
    };
    crate::units::group_obj::clear(&mut crate::units::group_host::GameGroups::for_owner(owner), group, sim_world);
    true
}
