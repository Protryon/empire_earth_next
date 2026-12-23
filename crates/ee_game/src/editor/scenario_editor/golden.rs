//! The trigger tab's events against the real C++: a scratch driver (`build/sc14/se_driver.cpp`) ran the unmodified
//! `EESEEvents.cpp`'s event classes on a fake editor form (its trigger tab and five screens with probe vtables, the
//! form's controls, the editor's selected units, the scenario manager), each case drawing the event, its control (id,
//! check box, string list or combo box selection), the map flag's answer and the area's centre, and printing every
//! call out of the unit and the state after; the driver relinked over the new unit (`EEScreenEvent`s over this module
//! and `ee_screenscpp_se`) printed the same on seeds 1-4 (3,000 cases each). Its host log is
//! `golden_scenario_editor.txt` (seed 1): per case `case N code id checked units manager-is-form map centre`, then
//! the host calls `op a b answer`. The replay dispatches each case's code over a host that numbers the typed calls (`captured.rs`) and checks every one against
//! the log and gives its answer.

use super::captured::*;
use super::*;

const GOLDEN: &str = include_str!("../golden_scenario_editor.txt");

struct Replay<'a> {
    calls: std::slice::Iter<'a, [u32; 4]>,
    case: &'a str,
}

impl NumberedLog for Replay<'_> {
    fn call(&mut self, op: Op, a: u32, b: u32) -> u32 {
        let want = self.calls.next().unwrap_or_else(|| panic!("{}: an extra call {op:?} {a} {b}", self.case));
        assert_eq!([op as u32, a, b], want[..3], "{}", self.case);
        want[3]
    }
    fn text(&mut self, text: LookupText) -> Vec<u8> {
        panic!("{}: a text {text:?}", self.case)
    }
    fn set_edit_text(&mut self, _: &[u8]) {
        panic!("{}: a text set", self.case)
    }
}

/// The log as (header, calls) blocks.
fn blocks() -> Vec<(&'static str, Vec<[u32; 4]>)> {
    let mut out: Vec<(&'static str, Vec<[u32; 4]>)> = Vec::new();
    for line in GOLDEN.lines() {
        if let Some(call) = line.strip_prefix(' ') {
            let v: Vec<u32> = call.split(' ').map(|x| x.parse().unwrap()).collect();
            out.last_mut().unwrap().1.push([v[0], v[1], v[2], v[3]]);
        } else {
            out.push((line, Vec::new()));
        }
    }
    out
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let blocks = blocks();
    let mut seen = [0u32; 23];
    for (header, expected) in &blocks {
        let code: u32 = header.split(' ').nth(2).unwrap().parse().unwrap();
        let mut h = Captured::new(Replay { calls: expected.iter(), case: header });
        assert_eq!(dispatch_captured(&mut h, code, sim_world), Some(0), "{header}");
        assert!(h.log.calls.next().is_none(), "{header}: calls left");
        seen[(code - ControlEvent::ShowTab.number()) as usize] += 1;
    }
    assert_eq!(blocks.len(), 3000);
    assert!(seen.iter().all(|&n| n > 80), "{seen:?}");
}

/// Every branch of the events with decisions reached by the golden.
#[test]
fn the_golden_reaches_every_branch() {
    let blocks = blocks();
    let has = |code: u32, op: Op, a: Option<u32>, b: Option<u32>| {
        blocks.iter().any(|(header, calls)| {
            header.split(' ').nth(2).unwrap().parse::<u32>().unwrap() == code
                && calls.iter().any(|c| c[0] == op as u32 && a.is_none_or(|a| c[1] == a) && b.is_none_or(|b| c[2] == b))
        })
    };
    assert!(has(ControlEvent::ObjectDetail.number(), Op::ObjectClearIds, None, None));
    assert!(has(ControlEvent::ObjectDetail.number(), Op::ObjectSetMap, Some(1), None));
    assert!(has(ControlEvent::ObjectUnitSelect.number(), Op::CenterOnUnit, None, None));
    assert!(has(ControlEvent::AreaCheck.number(), Op::AreaMode, Some(1), None));
    assert!(has(ControlEvent::AreaCheck.number(), Op::AreaMode, Some(0), None));
    assert!(has(ScenarioEvent::CenterCameraOnArea.number(), Op::CenterOnArea, None, None));
    assert!(has(ControlEvent::ConditionPlayerResource.number(), Op::Show, Some(SE_CONDITION_AMOUNT), Some(1)));
    assert!(has(ControlEvent::ConditionPlayerResource.number(), Op::Show, Some(SE_CONDITION_AMOUNT), Some(0)));
    assert!(has(ControlEvent::TriggerConditionTimer.number(), Op::Show, None, Some(1)));
    assert!(has(ControlEvent::TriggerConditionTimer.number(), Op::Show, None, Some(0)));
    for step in 0..4 {
        assert!(has(ControlEvent::TriggerChangeIndex.number(), Op::TriggerStep, Some(step), None));
    }
}

/// A host that answers from a table and records the calls.
#[derive(Default)]
struct Record {
    calls: Vec<(Op, u32, u32)>,
    id: u32,
    selection: u32,
    units: u32,
}

impl NumberedLog for Record {
    fn call(&mut self, op: Op, a: u32, b: u32) -> u32 {
        self.calls.push((op, a, b));
        match op {
            Op::EntityId => self.id,
            Op::ListSelection | Op::ComboSelection => self.selection,
            Op::SelectedUnitCount => self.units,
            _ => 0,
        }
    }
    fn text(&mut self, _: LookupText) -> Vec<u8> {
        Vec::new()
    }
    fn set_edit_text(&mut self, _: &[u8]) {}
}

#[test]
fn a_unit_list_pick_past_the_selection_centres_nothing() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Captured::new(Record { selection: 2, units: 2, ..Default::default() });
    dispatch_captured(&mut h, ControlEvent::ObjectUnitSelect.number(), sim_world);
    assert!(!h.log.calls.iter().any(|c| c.0 == Op::CenterOnUnit));
    let mut h = Captured::new(Record { selection: 1, units: 2, ..Default::default() });
    dispatch_captured(&mut h, ControlEvent::ObjectUnitSelect.number(), sim_world);
    assert_eq!(h.log.calls.last(), Some(&(Op::CenterOnUnit, 1, 0)));
}

#[test]
fn a_combo_box_without_a_selection_leaves_rectangle_mode() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Captured::new(Record { selection: u32::MAX, ..Default::default() });
    dispatch_captured(&mut h, ControlEvent::AreaCheck.number(), sim_world);
    assert_eq!(h.log.calls.last(), Some(&(Op::AreaMode, 0, 0)));
}

#[test]
fn another_forms_code_is_not_the_editors() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Captured::new(Record::default());
    assert_eq!(dispatch_captured(&mut h, 0x2418, sim_world), None);
    assert_eq!(dispatch_captured(&mut h, 0x242f, sim_world), None);
    assert_eq!(dispatch_captured(&mut h, 0x2400, sim_world), None);
    assert!(h.log.calls.is_empty());
}
