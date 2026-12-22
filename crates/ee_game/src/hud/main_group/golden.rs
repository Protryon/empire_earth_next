//! The main group against the real C++: a scratch driver (`build/sc28/mg`) ran the unmodified `EEUIFMGMainGroup`'s
//! `Refresh`, `SetUnit`, `GetSelectedUnit`, `Open`, `ShowCommandButton`, `ShowSpecialButtons`, `Update` and
//! `WantsRefresh` (cut from 2cac466f) and the new ones (forwarders and host over this module) over one fake world per
//! case (selections of 0-4 units or a viewed unit, dead units, units without a complex unit or off the map, the local
//! player's or not, citizens, markets and airports, cloaked markets, behaviours and formations past the faces, button
//! objects missing or without hot keys, goal queues running or not, epochs before and after WW2, build queues with
//! runs of the same technology), each case a sequence of 1-4 calls, comparing every effect and the group's members
//! after. `golden_main_group.txt` is the new side's host log: per call `> kind unit b`, then `|op a b c answer` per op
//! (units as stable handles), then `= result`.

use super::*;

const GOLDEN: &str = include_str!("../golden_main_group.txt");

/// The operations of the archived trace: `golden_main_group.txt` records them by these numbers. Only the replay uses
/// them; the panel calls [`GroupHost`]'s methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Op {
    Get = 1,
    Set = 2,
    UiState = 3,
    InCinematic = 4,
    SetMode = 5,
    PanelsOff = 6,
    SelectedCount = 7,
    SelectedUnit = 8,
    ViewedUnit = 9,
    UnitHitPoints = 10,
    UnitId = 11,
    WorldUnit = 12,
    PlayerUnit = 13,
    Cloak = 14,
    UnitKind = 15,
    UnitClassValue = 16,
    StatusBox = 17,
    BoxBind = 18,
    BoxPair = 19,
    IconBar = 20,
    ShowCommands = 21,
    RemoveHotKeys = 22,
    ButtonObject = 23,
    SetCommand = 24,
    Behavior = 25,
    Formation = 26,
    CopyBitmaps = 27,
    Verify = 28,
    HasHotKey = 29,
    HotKey = 30,
    Airport = 31,
    TimeLeft = 32,
    TimerText = 33,
    ComplexLocal = 34,
    Command = 35,
    BeforeWw2 = 36,
    ResetCount = 37,
    OnMapLocal = 38,
    Worker = 39,
    QueueSize = 40,
    QueueTechnology = 41,
    ButtonTechnology = 42,
    AddCount = 43,
}

/// The trace's status box calls, the first argument of [`Op::StatusBox`].
const BOX_FILL: i64 = 0;
const BOX_REFRESH: i64 = 1;
const BOX_HIDE: i64 = 2;
const BOX_QUEUE: i64 = 3;

/// The trace's answer to [`Op::ButtonTechnology`] for a command button.
const COMMAND_BUTTON: i64 = i64::MIN;

struct Replay<'a> {
    ops: std::slice::Iter<'a, [i64; 5]>,
    case: String,
}

impl Trace for Replay<'_> {
    fn record(&mut self, op: Op, a: i64, b: i64, c: i64) -> i64 {
        let want = self.ops.next().unwrap_or_else(|| panic!("{}: an extra op {op:?} {a} {b} {c}", self.case));
        assert_eq!([op as i64, a, b, c], want[..4], "{}", self.case);
        want[4]
    }
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let mut case = String::new();
    let mut call: Option<(char, i64, i64)> = None;
    let mut ops: Vec<[i64; 5]> = Vec::new();
    let mut kinds = std::collections::BTreeMap::new();
    for line in GOLDEN.lines() {
        if line.starts_with("case ") {
            case = line.to_string();
        } else if let Some(rest) = line.strip_prefix("> ") {
            let f: Vec<&str> = rest.split(' ').collect();
            call = Some((f[0].chars().next().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap()));
        } else if let Some(r) = line.strip_prefix("= ") {
            let (kind, unit, b) = call.take().unwrap();
            let want: i64 = r.parse().unwrap();
            let mut h = Replay { ops: ops.iter(), case: format!("{case} {kind}") };
            match kind {
                'R' => refresh(&mut h, sim_world),
                'W' => assert_eq!(wants_refresh(&mut h, sim_world) as i64, want, "{case} {kind}"),
                'G' => assert_eq!(selected_unit(&mut h, sim_world), want, "{case} {kind}"),
                'O' => open(&mut h, sim_world),
                'S' => set_unit(&mut h, unit, sim_world),
                'C' => show_command_button(&mut h, unit, b as u32, (b >> 32) as u32, sim_world),
                'P' => show_special_buttons(&mut h, unit, sim_world),
                'U' => update(&mut h, unit, sim_world),
                // The K records have an empty operation log and no return value.
                'K' => assert_eq!(want, 0),
                _ => panic!("unexpected main group record {kind}"),
            }
            assert!(h.ops.next().is_none(), "{case} {kind}: ops left");
            *kinds.entry(kind).or_insert(0) += 1;
            ops.clear();
        } else {
            for field in line.split('|').skip(1) {
                let v: Vec<i64> = field.split(' ').map(|x| x.parse().unwrap()).collect();
                ops.push([v[0], v[1], v[2], v[3], v[4]]);
            }
        }
    }
    for kind in ['R', 'W', 'G', 'O', 'S', 'C', 'P', 'U'] {
        assert!(kinds.get(&kind).copied().unwrap_or(0) >= 150, "{kinds:?}");
    }
}

/// A run of equal queued technologies counts once on its research button, by its length.
#[test]
fn a_queued_run_counts_on_its_button() {
    let sim_world = &mut ee_sim::World::new();
    struct Log(Vec<(Op, i64, i64)>);
    impl Trace for Log {
        fn record(&mut self, op: Op, a: i64, b: i64, c: i64) -> i64 {
            self.0.push((op, a, b));
            match op {
                Op::UnitHitPoints => 10,
                Op::OnMapLocal => 1,
                Op::QueueSize => 4,
                Op::QueueTechnology => [100, 100, 100, 7][c as usize],
                Op::ButtonTechnology if a == 0x70 => 100,
                Op::ButtonTechnology if a == 0x71 => 7,
                Op::ButtonTechnology => COMMAND_BUTTON,
                _ => 0,
            }
        }
    }
    let mut h = Log(Vec::new());
    update(&mut h, 1, sim_world);
    let adds: Vec<_> = h.0.iter().filter(|o| o.0 == Op::AddCount).collect();
    assert_eq!(adds, [&(Op::AddCount, 0x70, 3), &(Op::AddCount, 0x71, 1)]);
}

// Only the archived trace uses the original field numbers.
pub(crate) trait Trace {
    fn record(&mut self, op: Op, a: i64, b: i64, c: i64) -> i64;
    fn get(&mut self, field: i64) -> i64 {
        self.record(Op::Get, field, 0, 0)
    }
    fn set(&mut self, field: i64, value: i64) {
        self.record(Op::Set, field, value, 0);
    }
}
/// The trace has a command button's control sign-extended.
fn signed(control: u32) -> i64 {
    (control as i32).into()
}
impl<T: Trace> GroupHost for T {
    fn ui_state(&mut self) -> i32 {
        self.record(Op::UiState, 0, 0, 0) as i32
    }
    fn show_control(&mut self, control: u32, shown: bool) {
        self.record(Op::SetMode, signed(control), shown.into(), 0);
    }
    fn close_unit_panels(&mut self) {
        self.record(Op::PanelsOff, 0, 0, 0);
    }
    fn show_commands(&mut self, unit: i64, _: &mut World) {
        self.record(Op::ShowCommands, unit, 0, 0);
    }
    fn remove_hot_keys(&mut self, group: u32) {
        self.record(Op::RemoveHotKeys, group.into(), 0, 0);
    }
    fn update_icon_bar(&mut self, _: &mut World) {
        self.record(Op::IconBar, 0, 0, 0);
    }
    fn in_cinematic(&mut self, _: &World) -> bool {
        self.record(Op::InCinematic, 0, 0, 0) != 0
    }
    fn selected_count(&mut self, _: &World) -> u32 {
        self.record(Op::SelectedCount, 0, 0, 0) as u32
    }
    fn selected_unit(&mut self, index: u32, _: &World) -> i64 {
        self.record(Op::SelectedUnit, index.into(), 0, 0)
    }
    fn viewed_unit(&mut self, _: &World) -> i64 {
        self.record(Op::ViewedUnit, 0, 0, 0)
    }
    fn world_unit(&mut self, id: u32, _: &World) -> i64 {
        self.record(Op::WorldUnit, id.into(), 0, 0)
    }
    fn player_unit(&mut self, id: u32, _: &World) -> i64 {
        self.record(Op::PlayerUnit, id.into(), 0, 0)
    }
    fn formation(&mut self, _: &World) -> i32 {
        self.record(Op::Formation, 0, 0, 0) as i32
    }
    fn unit_hit_points(&mut self, unit: i64, _: &World) -> i32 {
        self.record(Op::UnitHitPoints, unit, 0, 0) as i32
    }
    fn unit_id(&mut self, unit: i64, _: &World) -> u32 {
        self.record(Op::UnitId, unit, 0, 0) as u32
    }
    fn unit_kind(&mut self, unit: i64, _: &World) -> UnitKind {
        let kind = self.record(Op::UnitKind, unit, 0, 0);
        UnitKind { complex: kind & 1 != 0, local: kind & 2 != 0, land_citizen: kind & 4 != 0, market: kind & 8 != 0 }
    }
    fn unit_class_value(&mut self, unit: i64, _: &World) -> i32 {
        self.record(Op::UnitClassValue, unit, 0, 0) as i32
    }
    fn on_map_and_local(&mut self, unit: i64, _: &World) -> bool {
        self.record(Op::OnMapLocal, unit, 0, 0) != 0
    }
    fn set_cloaked(&mut self, unit: i64, cloaked: bool, _: &mut World) {
        self.record(Op::Cloak, cloaked.into(), unit, 0);
    }
    fn behavior(&mut self, unit: i64, _: &World) -> Option<u32> {
        u32::try_from(self.record(Op::Behavior, unit, 0, 0)).ok()
    }
    fn is_airport(&mut self, unit: i64, _: &World) -> bool {
        self.record(Op::Airport, unit, 0, 0) != 0
    }
    fn complex_is_local(&mut self, unit: i64, _: &World) -> bool {
        self.record(Op::ComplexLocal, unit, 0, 0) != 0
    }
    fn is_worker(&mut self, unit: i64, _: &World) -> bool {
        self.record(Op::Worker, unit, 0, 0) != 0
    }
    fn before_ww2(&mut self, unit: i64, _: &World) -> bool {
        self.record(Op::BeforeWw2, unit, 0, 0) != 0
    }
    fn command(&mut self, unit: i64, slot: u32, _: &World) -> u32 {
        self.record(Op::Command, unit, slot.into(), 0) as u32
    }
    fn time_left(&mut self, unit: i64, queue: u32, _: &World) -> u32 {
        self.record(Op::TimeLeft, unit, queue.into(), 0) as u32
    }
    fn queue_len(&mut self, unit: i64, worker: bool, _: &World) -> u32 {
        self.record(Op::QueueSize, unit, worker.into(), 0) as u32
    }
    fn queued_technology(&mut self, unit: i64, worker: bool, index: u32, _: &World) -> i32 {
        self.record(Op::QueueTechnology, unit, worker.into(), index.into()) as i32
    }
    fn has_button_object(&mut self, button: u32) -> bool {
        self.record(Op::ButtonObject, button.into(), 0, 0) != 0
    }
    fn has_hot_key(&mut self, button: u32) -> bool {
        self.record(Op::HasHotKey, button.into(), 0, 0) != 0
    }
    fn hot_key(&mut self, button: u32, control: u32, step: HotKeyStep) {
        let step = match step {
            HotKeyStep::Press => 0,
            HotKeyStep::Add => 1,
            HotKeyStep::AddShifted => 2,
        };
        self.record(Op::HotKey, button.into(), step, signed(control));
    }
    fn set_command(&mut self, control: u32, button: u32) {
        self.record(Op::SetCommand, signed(control), button.into(), 0);
    }
    fn copy_bitmaps(&mut self, control: u32, source: u32) {
        self.record(Op::CopyBitmaps, signed(control), source.into(), 0);
    }
    fn show_timer(&mut self, control: u32, time: u32, _: &World) {
        self.record(Op::TimerText, control.into(), time.into(), 0);
    }
    fn button_technology(&mut self, control: u32) -> Option<i32> {
        let technology = self.record(Op::ButtonTechnology, control.into(), 0, 0);
        (technology != COMMAND_BUTTON).then_some(technology as i32)
    }
    fn reset_count(&mut self, control: u32) {
        self.record(Op::ResetCount, control.into(), 0, 0);
    }
    fn add_count(&mut self, control: u32, count: i32) {
        self.record(Op::AddCount, control.into(), count.into(), 0);
    }
    fn verify_failed(&mut self, line: u32) {
        self.record(Op::Verify, line.into(), 0, 0);
    }
    fn fill_status_box(&mut self, unit: i64, _: &World) {
        self.record(Op::StatusBox, BOX_FILL, unit, 0);
    }
    fn refresh_status_box(&mut self, unit: i64, _: &World) {
        self.record(Op::StatusBox, BOX_REFRESH, unit, 0);
    }
    fn update_queued_counts(&mut self, unit: i64, _: &World) {
        self.record(Op::StatusBox, BOX_QUEUE, unit, 0);
    }
    fn hide_status_box(&mut self, _: &World) {
        self.record(Op::StatusBox, BOX_HIDE, 0, 0);
    }
    fn bind_status_box(&mut self, slot: u32, control: u32) {
        self.record(Op::BoxBind, slot.into(), control.into(), 0);
    }
    fn bind_status_box_pair(&mut self, index: u32) {
        self.record(Op::BoxPair, index.into(), 0, 0);
    }
    fn mode(&mut self) -> i32 {
        self.get(0) as i32
    }
    fn set_mode(&mut self, mode: i32) {
        self.set(0, mode.into());
    }
    fn hit_points(&mut self) -> i32 {
        self.get(1) as i32
    }
    fn set_hit_points(&mut self, hp: i32) {
        self.set(1, hp.into());
    }
    fn shown_id(&mut self) -> u32 {
        self.get(2) as u32
    }
    fn set_shown_id(&mut self, id: u32) {
        self.set(2, id.into());
    }
    fn previous_id(&mut self) -> u32 {
        self.get(3) as u32
    }
    fn set_previous_id(&mut self, id: u32) {
        self.set(3, id.into());
    }
    fn reset_status(&mut self) {
        self.set(4, 0);
    }
    fn set_class_value(&mut self, value: i32) {
        self.set(5, value.into());
    }
    fn has_unit(&mut self) -> bool {
        self.get(6) != 0
    }
    fn set_has_unit(&mut self, shown: bool) {
        self.set(6, shown.into());
    }
    fn reset_pending(&mut self) -> bool {
        self.get(7) != 0
    }
    fn clear_reset(&mut self) {
        self.set(7, 0);
    }
}
