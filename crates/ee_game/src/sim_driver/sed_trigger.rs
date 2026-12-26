//! Control addresses in EE-SIM's trigger statement commands. Only the
//! script refers to these by database ID or by position on the form.

use crate::editor::editor_trigger::{ClauseEdit, ClauseRow, StatementAction, StepTo};
use ee_render::cformat::strtoul_0;
use ee_sim::scenario::kinds::Join;
use ee_sim::scenario::trigger_members::TriggerList;
use TriggerList::{Conditions, Effects};

/// The two visible rows use adjacent controls, starting with an even ID.
fn control(word: &str) -> Option<u32> {
    let Some(raw) = word.strip_prefix('%') else { return Some(strtoul_0(word)) };
    let slot = strtoul_0(raw).checked_sub(128)?;
    (slot < 18).then(|| 0x9ce + slot)
}

pub(super) fn combo(word: &str, line: u32) -> Option<ClauseEdit> {
    let id = control(word)?;
    let row = |list| ClauseRow { list, slot: (id & 1) as usize };
    let operator = || [Join::And, Join::Or].get(line as usize).copied();
    Some(match id {
        0x9ce..=0x9cf => ClauseEdit::Target(row(Conditions), line),
        0x9d0..=0x9d1 => ClauseEdit::Operator(row(Conditions), operator()?),
        0x9d4..=0x9d5 => ClauseEdit::Target(row(Effects), line),
        0x9d6..=0x9d7 => ClauseEdit::Operator(row(Effects), operator()?),
        _ => return None,
    })
}

pub(super) fn button(word: &str) -> Option<StatementAction> {
    let id = control(word)?;
    let remove = |list| StatementAction::Remove(ClauseRow { list, slot: (id & 1) as usize });
    Some(match id {
        0x9d8..=0x9d9 => remove(Conditions),
        0x9da..=0x9db => remove(Effects),
        0x9dc => StatementAction::Step(Conditions, StepTo::Back),
        0x9dd => StatementAction::Step(Conditions, StepTo::On),
        0x9de => StatementAction::Step(Effects, StepTo::Back),
        0x9df => StatementAction::Step(Effects, StepTo::On),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_slots_and_control_ids_select_the_same_rows() {
        for i in 128..=145 {
            let slot = format!("%{i}");
            let word = format!("0x{:x}", 0x9ce + i - 128);
            assert_eq!(combo(&slot, 1), combo(&word, 1));
            assert_eq!(button(&slot), button(&word));
            assert_eq!(button(&slot).is_some(), i >= 138);
            assert_eq!(combo(&slot, 1).is_some(), matches!(i, 128..=131 | 134..=137));
        }
        for outside in ["%127", "%146", "%4294967295", "0x9cd", "0x9e0"] {
            assert_eq!(combo(outside, 0), None);
            assert_eq!(button(outside), None);
        }
    }

    #[test]
    fn a_control_names_its_row() {
        for (first, list) in [(0x9ce, Conditions), (0x9d4, Effects)] {
            for slot in 0..2 {
                let row = ClauseRow { list, slot };
                let id = first + slot as u32;
                assert_eq!(combo(&id.to_string(), 7), Some(ClauseEdit::Target(row, 7)));
                assert_eq!(combo(&(id + 2).to_string(), 0), Some(ClauseEdit::Operator(row, Join::And)));
                assert_eq!(combo(&(id + 2).to_string(), 1), Some(ClauseEdit::Operator(row, Join::Or)));
                assert_eq!(combo(&(id + 2).to_string(), 2), None);
            }
        }
        for id in [0x9cd, 0x9d2, 0x9d3, 0x9d8] {
            assert_eq!(combo(&id.to_string(), 0), None);
        }
        let remove = |list, slot| Some(StatementAction::Remove(ClauseRow { list, slot }));
        let step = |list, to| Some(StatementAction::Step(list, to));
        let actions: Vec<_> = (0x9d7..=0x9e0).map(|id| button(&id.to_string())).collect();
        assert_eq!(
            actions,
            [
                None,
                remove(Conditions, 0),
                remove(Conditions, 1),
                remove(Effects, 0),
                remove(Effects, 1),
                step(Conditions, StepTo::Back),
                step(Conditions, StepTo::On),
                step(Effects, StepTo::Back),
                step(Effects, StepTo::On),
                None,
            ]
        );
    }
}
