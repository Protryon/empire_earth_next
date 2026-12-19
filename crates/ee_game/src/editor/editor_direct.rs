//! Shared player and object editor operations.

// (the casts of the C `unsigned long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::editor::editor_trigx::Statement;

use crate::hud::hud_direct::resource_string;

/// The language string `id` (`gResource->GetString` into an empty string: empty when there is none).
fn string(id: i32) -> Vec<u8> {
    resource_string(id as u32 as i64).unwrap_or_default().to_vec()
}

/// Shared world and player operations for the scenario editor.
#[cfg(not(test))]
pub(crate) fn sepl(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    q: [usize; 3],
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> i32 {
    if op == crate::editor::editor_players::EE_SCREENS_SEPL_OP_MAX_PLAYERS {
        return crate::gamecpp::records::world_fields(&sim_world.shared).mMaxPlayers as i32;
    }
    // the statement sequences composed in Rust (editor_sepl.rs) over the C++'s single statements
    let mut x = |op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]| -> i32 {
        if let Some(r) = crate::editor::editor_seplx::record(sim_world, op, i)
            .or_else(|| crate::editor::editor_seplx::counted(op, p, sim_world))
        {
            return r;
        }
        if let Some(r) = crate::editor::editor_seplx::lists(op, p, i, sim_world) {
            return r;
        }
        if let Some(r) = crate::editor::editor_sefmx_direct::sepx(op, p, sim_world)
            .or_else(|| crate::editor::editor_seunx_direct::sepx(op, i, sim_world))
        {
            return r;
        }
        if let Some(r) = crate::editor::editor_tech::sepx(owner, op, i, f, sim_world) {
            return r;
        }
        crate::editor::editor_more_direct::sepx(op, i, sim_world).unwrap_or(0)
    };
    if let Some(r) = crate::editor::editor_sepl::compose(&mut x, op, q, i, f) {
        return r;
    }
    if let Some(r) = crate::editor::editor_tech::sepl(owner, op, i, sim_world) {
        return r;
    }
    // (the C++ host, `ee_screenscpp_sepl`, is gone since UI round 14: an op nothing answers is 0, as its default was)
    crate::editor::editor_more_direct::sepl(op, i, sim_world).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------- the object screen's host

/// Read the object editor's localized strings.
pub fn seob(op: u32, call: &mut Statement<'_>, i: &[i32; 4]) -> Option<i32> {
    use crate::editor::editor_object::*;
    Some(match op {
        EE_SCREENS_SEOB_OP_TEXT if i[0] == EE_SCREENS_SEOB_TEXT_STRING => {
            let text = string(i[1]);
            call.write(&text)
        }
        _ => return None,
    })
}

#[cfg(test)]
#[path = "editor_direct_tests.rs"]
mod tests;
