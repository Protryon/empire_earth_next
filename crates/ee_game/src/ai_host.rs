//! Game-side AI catalog and notifications. Simulation decisions
//! and unit orders remain in ee_sim.

use std::ffi::c_void;

use ee_sim::ai::next_game::next_state_set_ai;

use crate::cp_engine::{classic_entry, entry_by_choice};

/// The driver has already applied command-line overrides. Snapshot the
/// environment once so a player never consults it during a decision or save.
#[cfg(not(test))]
pub(crate) fn inputs() -> ee_sim::ai::Inputs {
    let read = |name: &str| std::env::var(name).ok();
    let flag = |name: &str| read(name).is_some_and(|v| v.starts_with('1'));
    ee_sim::ai::Inputs {
        scripts: read("EE_AI_NEXT_SCRIPT")
            .filter(|v| !v.is_empty())
            .map_or_else(Vec::new, |v| v.split([',', '/']).map(str::to_owned).collect()),
        test_spawn: flag("EE_AI_TEST_SPAWN"),
        save_check: flag("EE_AI_SAVE_CHECK"),
        trace: read("EE_AI_TRACE").is_some_and(|v| !v.is_empty() && v != "0"),
        binding_trace: read("EE_AI_BINDING_TRACE"),
        personalities: read("EE_AI_PERSONALITY"),
        demand: read("EE_AI_DEMAND"),
        cheats: read("EE_AI_CHEATS"),
        experiments: read("EE_AI_EXP"),
    }
}

/// `EECPNextSetAI`: the computer player's AI id (its state made when missing).
pub fn set_ai(owner: &dyn ee_sim::world::game_hooks::GameWorld, cp: *mut c_void, ai: &[u8]) {
    next_state_set_ai(owner, ee_sim::ai::CpHandle::from_ptr(cp), ai);
}

/// `EECPEngineSet`: a computer player's AI from a resolved lobby choice (classic or 2 + k; none: the seat stands
/// idle, ee_ai_next_prepare logs it).
pub fn engine_set(owner: &dyn ee_sim::world::game_hooks::GameWorld, cp: *mut c_void, choice: u64) {
    ee_sim::ai::next_game::select_next_in(owner, ee_sim::ai::CpHandle::from_ptr(cp));
    let ai = entry_by_choice(choice).map_or(b"none".as_slice(), |e| e.id.as_slice());
    set_ai(owner, cp, ai);
}

/// A computer player's AI for a scenario, a campaign or the editor's test: the seat starts its new AI with no state
/// from the map it was saved in (a scenario file can carry the editor's previous test's state).
pub fn engine_set_fresh(owner: &dyn ee_sim::world::game_hooks::GameWorld, cp: *mut c_void, choice: u64) {
    // the old AI's next state (its script and memory) and per-unit state are not the new AI's
    ee_sim::ai::reset_cp_states(owner, cp as u64);
    engine_set(owner, cp, choice);
}

/// The manifest's "classic" AI's id (None: the manifest has none).
pub fn classic_ai_id() -> Option<Vec<u8>> {
    classic_entry().map(|e| e.id.clone())
}

/// `EECPEngineLog("%s", text)`: the engine's log line (at most 899 bytes, as the C++'s 900-byte buffer).
pub fn engine_log(line: &str) {
    crate::cp_engine::log(line.as_bytes());
}

/// `EECPUnitsOnAttackPlayer`: the order to attack (or defend) a player, as the computer player's per-unit event.
pub fn units_on_attack_player(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    cp: *mut c_void,
    player: i32,
    defend: bool,
) {
    ee_sim::ai::units_bind::units_on_player(
        owner,
        ee_sim::ai::CpHandle::from_ptr(cp),
        if defend { 9 } else { 8 },
        player,
        0,
        0,
    );
}
