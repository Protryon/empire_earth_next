//! Game-side AI catalog, physics counters and command execution. Simulation decisions
//! and unit orders remain in ee_sim.

use std::ffi::c_void;

use ee_sim::ai::next_game::{engine_ai, next_state_set_ai};
#[cfg(not(test))]
use ee_sim::ai::units_command::{Message, Value};

use crate::cp_engine::{classic_entry, entry_by_choice, entry_by_id};

/// `kEECPEngineNext`: the computer player's engine kind of a seat with an AI (EeCpObjects::mEngine)
const ENGINE_NEXT: u8 = 1;
/// The computer player's objects (`mEngine`, `mNextState`, `mUnitsState`).
fn cp_objects(cp: *mut c_void) -> *mut ee_sim::cp::objects::EeCpObjects {
    ee_sim::cp::objects::objects_of(cp as u64)
}

/// `EECPNextSetAI`: the computer player's AI id (its state made when missing).
pub fn set_ai(cp: *mut c_void, ai: &[u8]) {
    next_state_set_ai(ee_sim::ai::CpHandle::from_ptr(cp), ai);
}

/// The manifest entry of the seat's AI.
fn engine_entry(cp: *mut c_void) -> Option<&'static ee_sim::ai::manifest::Entry> {
    let ai = engine_ai(cp);
    entry_by_id(&ai)
}

/// `EECPEngineSeesAll`: whether the seat's AI declares "sees_all" in the manifest.
pub fn ee_cp_engine_sees_all(cp: *mut c_void) -> bool {
    engine_entry(cp).is_some_and(|e| e.sees_all)
}

/// `EECPEngineFillsGarrison`: whether the seat's AI declares "fills_garrison" in the manifest.
pub fn ee_cp_engine_fills_garrison(cp: *mut c_void) -> bool {
    engine_entry(cp).is_some_and(|e| e.fills_garrison)
}

/// `EECPEngineSet`: a computer player's AI from a resolved lobby choice (classic or 2 + k; none: the seat stands
/// idle, ee_ai_next_prepare logs it).
pub fn engine_set(cp: *mut c_void, choice: u64) {
    crate::gamecpp::records::at_head_mut::<ee_sim::cp::objects::EeCpObjects>(cp_objects(cp) as usize, 0).mEngine =
        ENGINE_NEXT;
    let ai = entry_by_choice(choice).map_or(b"none".as_slice(), |e| e.id.as_slice());
    set_ai(cp, ai);
}

/// A computer player's AI for a scenario, a campaign or the editor's test: the seat starts its new AI with no state
/// from the map it was saved in (a scenario file can carry the editor's previous test's state).
pub fn engine_set_fresh(cp: *mut c_void, choice: u64) {
    // the old AI's next state (its script and memory) and per-unit state are not the new AI's
    ee_sim::ai::reset_cp_states(cp as u64);
    engine_set(cp, choice);
}

/// The manifest's "classic" AI's id (None: the manifest has none).
pub fn classic_ai_id() -> Option<Vec<u8>> {
    classic_entry().map(|e| e.id.clone())
}

/// `EECPEngineLog("%s", text)`: the engine's log line (at most 899 bytes, as the C++'s 900-byte buffer).
pub fn engine_log(line: &str) {
    crate::cp_engine::log(line.as_bytes());
}

/// Typed lookup into the AI catalog: `None` -> classic AI id, `Some(id)` -> script path for `id`.
pub fn next_catalog(id: Option<&[u8]>) -> Option<Vec<u8>> {
    match id {
        None => classic_entry().map(|e| e.id.clone()),
        Some(id) => entry_by_id(id).map(|e| e.script.clone()),
    }
}

#[cfg(not(test))]
pub(crate) fn physics_counters() -> (i64, i64) {
    let physics = crate::gamecpp::records::physics_obj(crate::gamecpp::globals::get!(gPhysics) as usize);
    (physics.random.seed as i64, physics.members.mInputMessagesProcessed as i64)
}

/// A command's message as the human's (`EECPUnitsExec`): the record of type `kind` with the values (an integer, a
/// float, a point; the C++ built the counts 0..5 and 7 only), run from slot `slot` (0: as it is), then freed.
#[cfg(not(test))]
pub(crate) fn exec(m: &Message, slot: u8) {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue};
    if !matches!(m.values().len(), 0..=5 | 7) {
        return;
    }
    let values: Vec<EeGamecppMrValue> = m
        .values()
        .iter()
        .map(|v| match *v {
            Value::P(x, y) => EeGamecppMrValue { floats: [x, y, 0.0], is_float: true, ..EeGamecppMrValue::integer(0) },
            Value::F(x) => EeGamecppMrValue::float(x),
            Value::I(i) => EeGamecppMrValue::integer(i),
        })
        .collect();
    let message = new_record(m.kind, &values);
    if slot != 0 {
        crate::lle::nemsg::set_originating_slot(message, slot);
    }
    crate::lle::nemsg::execute(message);
    crate::lle::nemsg::release(message);
}

/// `EECPUnitsOnAttackPlayer`: the order to attack (or defend) a player, as the computer player's per-unit event.
pub fn units_on_attack_player(cp: *mut c_void, player: i32, defend: bool) {
    ee_sim::ai::units_bind::units_on_player(
        ee_sim::ai::CpHandle::from_ptr(cp),
        if defend { 9 } else { 8 },
        player,
        0,
        0,
    );
}
