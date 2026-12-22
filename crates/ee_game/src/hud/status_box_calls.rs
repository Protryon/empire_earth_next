//! The name the status box shows for its unit.
use crate::hud::hud_direct::BoxCallHead;
use crate::ui_host::game_cpp::Cpp;

/// The call's text = the unit's name with the gate's lock state. A new selection compares the stats' name with the
/// pooled empty string, a refresh with "".
pub(crate) fn unit_name(c: &mut impl Cpp, call: &mut BoxCallHead, refresh: bool, world: &ee_sim::World) {
    c.sb_suffix_clear();
    let empty = if refresh { c.sb_name_empty(call, world) } else { c.sb_name_empty_fill(call, world) };
    if empty {
        c.sb_text_class_name(call, world);
    } else {
        c.sb_text_stats_name(call, world);
    }
    let gate = if refresh { c.sb_is_gate(call, world) } else { c.sb_is_gate_fill(call, world) };
    if gate {
        if c.sb_gate_locked(call, world) {
            c.sb_suffix_locked();
        } else {
            c.sb_suffix_unlocked();
        }
        c.sb_text_append_suffix(call);
    }
}

#[cfg(test)]
#[path = "status_box_calls_tests.rs"]
mod tests;
