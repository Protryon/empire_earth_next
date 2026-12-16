//! AI command dispatch, borrowed player slots, building placement and improvement costs.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::ffi::c_void;

use super::more;
use super::*;

use crate::ai::units_command::{CommandSlot, BORROWED_SLOT};

/// The next level's cost of class `ty`'s improvement `imp`, as the improve verb pays it (ai.improve_cost): false for
/// no class, no tech tree, no available node now or no such improvement.
pub(super) fn improve_cost(g: &Game<'_>, ty: i32, imp: i32, out: &mut more::EeAiUnitsImproveCost) -> bool {
    if !(0..16).contains(&imp) {
        return false;
    }
    let owner = crate::cp::Owner::Player(g.me_ptr.0);
    let Some((upg, costs)) = g
        .world_owner()
        .inspect(|world| {
            owner.read_in(world, |world, player| {
                let class = ClassView::from_class(world.unit_classes().at(usize::try_from(ty).ok()?)?);
                let tech = world.tech();
                let node = tech.tree_get(player.objects.mTechnologies?, class.technology() as i32)?;
                let costs = tech.node_data(node)?.fields.mCosts;
                if !tech.is_available(node) || tech.is_obsolete(node) {
                    return None;
                }
                let upgrade = world.data.upgrade_by_addr(class.links().mImprovements.raw())?;
                Some((upgrade, costs))
            })
        })
        .flatten()
    else {
        return false;
    };
    let upgrade = g.me.player().objects.upgrades.get(ty as usize).copied().unwrap_or(0);
    out.level = crate::units::player::refs_of(g.world_owner(), g.me_ptr.0)
        .map_or(0, |refs| refs.economy(|e| e.level(ty as u32, imp as i32)));
    out.max = upg.mMaxLevel as i32;
    let cost_factor = upg.mFactors[imp as usize].mScale;
    let factor = cost_factor * out.level as f32;
    out.cost = g
        .world_owner()
        .inspect(|world| {
            crate::cp::Owner::Player(g.me_ptr.0).read_in(world, |world, player| {
                let scale = world.upgrade(upgrade).map_or(0.0, |u| u.fields.mCostScale);
                let cp = player.computer();
                std::array::from_fn(|i| {
                    let value = ee_base::math::um::lrintf(costs[2 + i] as f32 * scale * factor);
                    cp.map_or(0, |p| p.fields.scale_cost(value as i32))
                })
            })
        })
        .unwrap_or_default();
    true
}

pub(super) fn block_takes(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: *mut c_void,
    unit_type: i32,
    x: i32,
    y: i32,
    size: i32,
) -> bool {
    let me64 = me as usize as u64;
    let x = x.wrapping_sub(1);
    let y = y.wrapping_sub(1);
    let span = size.wrapping_add(2);
    crate::units::uu_ffi::block_takes_in(owner, me64, unit_type, [x, y], [span; 2])
}

/// A command: run as it is, or under the borrowed slot (the
/// player's own slot put back after; on the selection the selection is cleared after).
pub(super) fn exec(g: &Game<'_>, m: &EeAiUnitsMessage) {
    let owner = g.world_owner();
    let me = g.me_ptr.0;

    if m.mode == Execution::AsIs {
        execute_local(g, m, 0xff);
        return;
    }

    let (restore, accepted) =
        owner.update(|w| CommandSlot { roster: Some(g.world), player: me, mode: m.mode }.borrow_in(w));
    if accepted {
        execute_local(g, m, BORROWED_SLOT);
    }
    if let Some(group) = owner.update(|w| restore.restore_in(w)) {
        clear_group(owner, group);
    }
}

/// Resolve the same published roster as the network path. Even for an
/// unchecked borrow the first player with the slot wins. An unmodified
/// local message has the default originating slot 0xff.
fn execute_local(g: &Game<'_>, message: &EeAiUnitsMessage, slot: u8) {
    use crate::message_ids::EEMessageID::*;
    use crate::netmsg::bodies::{decode_order, Order, Record};

    let owner = g.world_owner();
    let kind = message.kind as u8;
    let mut fields = message.fields();
    let mut record = Record::new(kind, &mut fields);
    let sender = (1..g.world.num_players())
        .filter_map(|i| g.world.player(i as usize))
        .find(|p| p.slot() == slot)
        .map_or(0, |p| p.handle());

    if let Some(order) = decode_order(&record, kind) {
        let player = match order {
            Order::BuildWall { .. } => g.world.player(record.i32(4) as usize).map_or(0, |p| p.handle()),
            _ => sender,
        };
        let group = match order {
            Order::SetRallyGoal { .. } | Order::HackNewUnit { .. } => 0,
            _ => {
                owner.inspect(|world| world.player_by_handle(player).map_or(0, |p| p.objects.mActiveGroup.raw() as u64))
            }
        };
        // No outbound record survives this order, so there is no path or
        // created class to write back into the network message store.
        crate::units::ffi::unit_order(owner, player, group, order);
        return;
    }
    match message.kind {
        kMessageChangeFormation => crate::ai::command_improve::change_formation(owner, sender, &record),
        kMessageImproveUnit => {
            if let Some(reason) = crate::ai::command_improve::improve_unit(owner, sender, &record) {
                owner.update(|w| w.improvement_rejected(reason));
            }
        }
        kMessageBuildGate => crate::ai::command_gate::build_gate(owner, sender, &record),
        kMessageExchangeResources => crate::ai::command_trade::exchange(owner, sender, &record),
        _ => {
            assert!(
                crate::netmsg::ai_units::execute(owner, sender, kind, &mut record),
                "unsupported AI order {:?}",
                message.kind
            );
        }
    }
}

/// Snapshot just the current group before dispatch. Group updates may re-enter the game.
pub(super) fn clear_selection(owner: &dyn crate::world::game_hooks::GameWorld, player: &PlayerView<'_>) -> bool {
    clear_group(owner, player.player().objects.mActiveGroup)
}

fn clear_group(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: crate::units::player_objects::SelectedGroupHandle,
) -> bool {
    if group.is_null() {
        return false;
    }
    crate::units::group_obj::clear(&mut crate::units::group_host::GameGroups::for_owner(owner), group.cast());
    true
}
