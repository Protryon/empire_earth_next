//! AI command dispatch, borrowed player slots, building placement and improvement costs.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::ffi::c_void;

use super::more;
use super::*;

use crate::ai::units_command::{owns_slot, BORROWED_SLOT};

/// Execution modes: 0 on the selection under the borrowed slot (the selection cleared after), 1 as it
/// is, 2 under the borrowed slot unchecked, 3 under it when it names the player (the selection kept)
const MODE_SELECTION: i32 = 0;
const MODE_AS_IS: i32 = 1;
const MODE_BORROWED: i32 = 2;

/// The next level's cost of class `ty`'s improvement `imp`, as the improve verb pays it (ai.improve_cost): false for
/// no class, no tech tree, no available node now or no such improvement.
pub(super) fn improve_cost(g: &Game<'_>, ty: i32, imp: i32, out: &mut more::EeAiUnitsImproveCost) -> bool {
    let Some(class) = class_at(g, ty) else { return false };
    let table = class.links().mImprovements.raw();
    let Some(node) = tech_ops::player_node(&g.me, class.technology() as i32) else { return false };
    let Some(data) = crate::tech::store::data_fields(node) else { return false };
    if !tech_ops::available(node) || crate::tech::tree_objects::is_obsolete(node) {
        return false;
    }
    if !(0..16).contains(&imp) || table == 0 {
        return false;
    }
    let Some(upg) = ee_data::tables::upgrade_by_addr(table as usize) else {
        return false;
    };
    let upgrade = g.me.player().objects.upgrades.get(ty as usize).copied().unwrap_or(0);
    out.level = crate::units::player::refs_of(g.me_ptr.0).map_or(0, |refs| {
        crate::units::player_econ::game::ee_units_player_econ(
            &refs,
            crate::units::player_econ::EE_UNITS_ECON_IMPROVEMENT_LEVEL,
            std::ptr::null_mut(),
            i64::from(ty),
            i64::from(imp),
            0,
            0,
            0,
            0.0,
            std::ptr::null_mut(),
        ) as i32
    });
    out.max = upg.mMaxLevel as i32;
    let cost_factor = upg.mFactors[imp as usize].mScale;
    let factor = cost_factor * out.level as f32;
    let scale = crate::world::unit_class_upgrade::with_upgrade(upgrade as u64, |u| u.fields.mCostScale).unwrap_or(0.0);
    for i in 0..5 {
        let base = data.mCosts[2 + i];
        let value = ee_base::math::um::lrintf(base as f32 * scale * factor);
        out.cost[i] = more::scale_cost(g, value as i32);
    }
    true
}

pub(super) fn block_takes(me: *mut c_void, unit_type: i32, x: i32, y: i32, size: i32) -> bool {
    let me64 = me as usize as u64;
    let x = x.wrapping_sub(1);
    let y = y.wrapping_sub(1);
    let span = size.wrapping_add(2);
    crate::units::uu_ffi::ee_units_uu_block_takes(me64, unit_type, x, y, span, span, 0) != 0
}

/// A command: run as it is, or under the borrowed slot (the
/// player's own slot put back after; on the selection the selection is cleared after).
pub(super) fn exec(g: &Game<'_>, m: &EeAiUnitsMessage) {
    let commands = g.commands.expect("orders originate from Lua command bindings");
    let me = g.me_ptr.0;

    if m.mode == MODE_AS_IS {
        commands.execute(m, 0);
        return;
    }

    // the computer player's RTSPlayer record (its EEPlayer base at 0)
    let slot = crate::ai::ai_world_mut(|w| {
        let pid = w.player_id_of_addr(me as usize)?;
        let p = w.player_mut(pid)?;
        let prev = p.rts.mSlot;
        p.rts.mSlot = BORROWED_SLOT;
        Some((pid, prev))
    });
    if m.mode == MODE_BORROWED
        || owns_slot(
            me,
            (1..g.world.num_players()).filter_map(|i| g.world.player(i as usize)).map(|p| (p.handle(), p.slot())),
        )
    {
        commands.execute(m, BORROWED_SLOT);
    }
    if let Some((pid, prev)) = slot {
        crate::ai::ai_world_mut(|w| {
            if let Some(p) = w.player_mut(pid) {
                p.rts.mSlot = prev;
            }
        });
    }
    if m.mode == MODE_SELECTION {
        clear_selection(&g.me);
    }
}

/// Snapshot just the current group before dispatch. Group updates may re-enter the game.
pub(super) fn clear_selection(player: &PlayerView<'_>) -> bool {
    let group = player.player().objects.mActiveGroup;
    if group.is_null() {
        return false;
    }
    crate::units::group_obj::clear(&mut crate::units::group_host::GameGroups, group.cast());
    true
}
