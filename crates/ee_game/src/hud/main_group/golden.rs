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

struct Replay<'a> {
    ops: std::slice::Iter<'a, [i64; 5]>,
    case: String,
}

impl Numbered for Replay<'_> {
    fn record(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        let want = self.ops.next().unwrap_or_else(|| panic!("{}: an extra op {op} {a} {b} {c}", self.case));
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
            let (kind, handle, b) = call.take().unwrap();
            let want: i64 = r.parse().unwrap();
            let mut h = Replay { ops: ops.iter(), case: format!("{case} {kind}") };
            match kind {
                'R' => refresh(&mut h, sim_world),
                'W' => assert_eq!(wants_refresh(&mut h, sim_world) as i64, want, "{case} {kind}"),
                'G' => assert_eq!(selected_unit(&mut h, sim_world).map_or(0, word), want, "{case} {kind}"),
                'O' => open(&mut h, sim_world),
                'S' => set_unit(&mut h, unit(handle), sim_world),
                'C' => show_command_button(
                    &mut h,
                    unit(handle),
                    Command::from_button(b as u32),
                    Control::from_number((b >> 32) as u32),
                    sim_world,
                ),
                'P' => show_special_buttons(&mut h, unit(handle).unwrap(), sim_world),
                'U' => update(&mut h, unit(handle).unwrap(), sim_world),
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
    struct Log(Vec<(u32, i64, i64)>);
    impl Numbered for Log {
        fn record(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
            self.0.push((op, a, b));
            match op {
                op::UNIT_HP => 10,
                op::ON_MAP_LOCAL => 1,
                op::QUEUE_SIZE => 4,
                op::QUEUE_KEY => [100, 100, 100, 7][c as usize],
                op::BUTTON_TECH if a == 0x70 => 100,
                op::BUTTON_TECH if a == 0x71 => 7,
                op::BUTTON_TECH => NO_TECHNOLOGY,
                _ => 0,
            }
        }
    }
    let mut h = Log(Vec::new());
    update(&mut h, unit(1).unwrap(), sim_world);
    let adds: Vec<_> = h.0.iter().filter(|o| o.0 == op::ADD_COUNT).collect();
    assert_eq!(adds, [&(op::ADD_COUNT, 0x70, 3), &(op::ADD_COUNT, 0x71, 1)]);
}

/// The archived trace's numbers of the calls.
pub(crate) mod op {
    pub(super) const GET_FIELD: u32 = 1;
    pub(super) const SET_FIELD: u32 = 2;
    pub(super) const UI_STATE: u32 = 3;
    pub(super) const IN_CINEMATIC: u32 = 4;
    pub(super) const SET_MODE: u32 = 5;
    pub(super) const PANELS_OFF: u32 = 6;
    pub(super) const SELECTED_COUNT: u32 = 7;
    pub(super) const SELECTED_UNIT: u32 = 8;
    pub(super) const VIEWED_UNIT: u32 = 9;
    pub(super) const UNIT_HP: u32 = 10;
    pub(super) const UNIT_ID: u32 = 11;
    pub(super) const WORLD_UNIT: u32 = 12;
    pub(super) const PLAYER_UNIT: u32 = 13;
    pub(super) const CLOAK: u32 = 14;
    pub(super) const UNIT_KIND: u32 = 15;
    pub(super) const UNIT_L294: u32 = 16;
    pub(super) const BOX: u32 = 17;
    pub(super) const BOX_BIND: u32 = 18;
    pub(super) const BOX_PAIR: u32 = 19;
    pub(super) const ICON_BAR: u32 = 20;
    pub(super) const SHOW_COMMANDS: u32 = 21;
    pub(super) const REMOVE_HOT_KEYS: u32 = 22;
    pub(crate) const BUTTON_OBJECT: u32 = 23;
    pub(super) const SET_COMMAND: u32 = 24;
    pub(super) const BEHAVIOR: u32 = 25;
    pub(super) const FORMATION: u32 = 26;
    pub(super) const COPY_BITMAPS: u32 = 27;
    pub(super) const VERIFY: u32 = 28;
    pub(super) const HAS_HOT_KEY: u32 = 29;
    pub(super) const HOT_KEY: u32 = 30;
    pub(crate) const AIRPORT: u32 = 31;
    pub(super) const TIME_LEFT: u32 = 32;
    pub(super) const TIMER_TEXT: u32 = 33;
    pub(super) const COMPLEX_LOCAL: u32 = 34;
    pub(super) const COMMAND: u32 = 35;
    pub(super) const BEFORE_WW2: u32 = 36;
    pub(super) const RESET_COUNT: u32 = 37;
    pub(super) const ON_MAP_LOCAL: u32 = 38;
    pub(super) const WORKER: u32 = 39;
    pub(super) const QUEUE_SIZE: u32 = 40;
    pub(super) const QUEUE_KEY: u32 = 41;
    pub(super) const BUTTON_TECH: u32 = 42;
    pub(super) const ADD_COUNT: u32 = 43;
}

/// The trace's answer for a button that researches nothing.
const NO_TECHNOLOGY: i64 = i64::MIN;

fn unit(handle: i64) -> Option<PanelUnit> {
    UnitHandle::from_u64(handle as u64).map(PanelUnit)
}
fn word(unit: PanelUnit) -> i64 {
    unit.0.raw() as i64
}

/// A host that sees the calls as the archived trace numbers them.
pub(crate) trait Numbered {
    fn record(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64;
    fn get(&mut self, field: i64) -> i64 {
        self.record(op::GET_FIELD, field, 0, 0)
    }
    fn set(&mut self, field: i64, value: i64) {
        self.record(op::SET_FIELD, field, value, 0);
    }
    fn of_unit(&mut self, op: u32, unit: PanelUnit) -> i64 {
        self.record(op, word(unit), 0, 0)
    }
}

impl<T: Numbered> GroupHost for T {
    fn mode(&mut self) -> PanelMode {
        PanelMode::from_number(self.get(0))
    }
    fn set_mode(&mut self, mode: PanelMode) {
        self.set(0, mode as i64);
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

    fn ui_state(&mut self) -> MouseMode {
        crate::hud::main_form::golden::state_mode(self.record(op::UI_STATE, 0, 0, 0))
    }
    fn in_cinematic(&mut self, _: &World) -> bool {
        self.record(op::IN_CINEMATIC, 0, 0, 0) != 0
    }
    fn show_control(&mut self, control: Control, shown: bool) {
        self.record(op::SET_MODE, control.number().into(), shown.into(), 0);
    }
    fn close_unit_panels(&mut self) {
        self.record(op::PANELS_OFF, 0, 0, 0);
    }
    fn selected_count(&mut self, _: &World) -> usize {
        self.record(op::SELECTED_COUNT, 0, 0, 0) as usize
    }
    fn selected(&mut self, index: usize, _: &World) -> Option<PanelUnit> {
        unit(self.record(op::SELECTED_UNIT, index as i64, 0, 0))
    }
    fn viewed_unit(&mut self, _: &World) -> Option<PanelUnit> {
        unit(self.record(op::VIEWED_UNIT, 0, 0, 0))
    }
    fn world_unit(&mut self, id: u32, _: &World) -> Option<PanelUnit> {
        unit(self.record(op::WORLD_UNIT, id.into(), 0, 0))
    }
    fn player_unit(&mut self, id: u32, _: &World) -> Option<PanelUnit> {
        unit(self.record(op::PLAYER_UNIT, id.into(), 0, 0))
    }
    fn unit_hit_points(&mut self, unit: PanelUnit, _: &World) -> i32 {
        self.of_unit(op::UNIT_HP, unit) as i32
    }
    fn unit_id(&mut self, unit: PanelUnit, _: &World) -> u32 {
        self.of_unit(op::UNIT_ID, unit) as u32
    }
    fn unit_traits(&mut self, unit: PanelUnit, _: &World) -> UnitTraits {
        let bits = self.of_unit(op::UNIT_KIND, unit);
        UnitTraits { complex: bits & 1 != 0, local: bits & 2 != 0, land_citizen: bits & 4 != 0, market: bits & 8 != 0 }
    }
    fn unit_class_value(&mut self, unit: PanelUnit, _: &World) -> i32 {
        self.of_unit(op::UNIT_L294, unit) as i32
    }
    fn on_map_and_local(&mut self, unit: PanelUnit, _: &World) -> bool {
        self.of_unit(op::ON_MAP_LOCAL, unit) != 0
    }
    fn is_airport(&mut self, unit: PanelUnit, _: &World) -> bool {
        self.of_unit(op::AIRPORT, unit) != 0
    }
    fn is_local(&mut self, unit: PanelUnit, _: &World) -> bool {
        self.of_unit(op::COMPLEX_LOCAL, unit) != 0
    }
    fn is_worker(&mut self, unit: PanelUnit, _: &World) -> bool {
        self.of_unit(op::WORKER, unit) != 0
    }
    fn behavior(&mut self, unit: PanelUnit, _: &World) -> Option<Behavior> {
        match self.of_unit(op::BEHAVIOR, unit) {
            0 => Some(Behavior::Scout),
            1 => Some(Behavior::StandGround),
            2 => Some(Behavior::Guard),
            5 => Some(Behavior::Aggressive),
            _ => None,
        }
    }
    fn class_command(&mut self, unit: PanelUnit, index: usize, _: &World) -> Command {
        Command::from_button(self.record(op::COMMAND, word(unit), index as i64, 0) as u32)
    }
    fn before_ww2(&mut self, unit: PanelUnit, _: &World) -> bool {
        self.of_unit(op::BEFORE_WW2, unit) != 0
    }
    fn goal_time_left(&mut self, unit: PanelUnit, queue: u32, _: &World) -> u32 {
        self.record(op::TIME_LEFT, word(unit), queue.into(), 0) as u32
    }
    fn queue_len(&mut self, unit: PanelUnit, queue: BuildQueue, _: &World) -> u32 {
        self.record(op::QUEUE_SIZE, word(unit), (queue == BuildQueue::Citizen).into(), 0) as u32
    }
    fn queued_technology(&mut self, unit: PanelUnit, queue: BuildQueue, index: u32, _: &World) -> Option<TechnologyId> {
        TechnologyId::from_record(self.record(
            op::QUEUE_KEY,
            word(unit),
            (queue == BuildQueue::Citizen).into(),
            index.into(),
        ) as i32)
    }
    fn cloak(&mut self, unit: PanelUnit, on: bool, _: &mut World) {
        self.record(op::CLOAK, on.into(), word(unit), 0);
    }
    fn formation(&mut self, _: &World) -> Option<FormationKind> {
        FormationKind::from_id(self.record(op::FORMATION, 0, 0, 0) as u32)
    }
    fn hide_status_box(&mut self, _: &World) {
        self.record(op::BOX, 2, 0, 0);
    }
    fn bind_box_control(&mut self, index: usize, control: BoxControl) {
        self.record(op::BOX_BIND, index as i64, Control::Box(control).number().into(), 0);
    }
    fn bind_box_icon(&mut self, index: u32) {
        self.record(op::BOX_PAIR, index.into(), 0, 0);
    }
    fn fill_status_box(&mut self, unit: Option<PanelUnit>, _: &World) {
        self.record(op::BOX, 0, unit.map_or(0, word), 0);
    }
    fn refresh_status_box(&mut self, unit: PanelUnit, _: &World) {
        self.record(op::BOX, 1, word(unit), 0);
    }
    fn update_box_queue(&mut self, unit: PanelUnit, _: &World) {
        self.record(op::BOX, 3, word(unit), 0);
    }
    fn update_icon_bar(&mut self, _: &mut World) {
        self.record(op::ICON_BAR, 0, 0, 0);
    }
    fn show_commands(&mut self, unit: Option<PanelUnit>, _: &mut World) {
        self.record(op::SHOW_COMMANDS, unit.map_or(0, word), 0, 0);
    }
    fn button_exists(&mut self, command: Command) -> bool {
        self.record(op::BUTTON_OBJECT, command.button().into(), 0, 0) != 0
    }
    fn set_command(&mut self, control: Control, command: Command) {
        self.record(op::SET_COMMAND, control.number().into(), command.button().into(), 0);
    }
    fn copy_face(&mut self, control: Control, source: Control) {
        self.record(op::COPY_BITMAPS, control.number().into(), source.number().into(), 0);
    }
    fn missing_face(&mut self, face: MissingFace) {
        let line = match face {
            MissingFace::Behavior => 415,
            MissingFace::Formation => 462,
        };
        self.record(op::VERIFY, line, 0, 0);
    }
    fn remove_command_hot_keys(&mut self) {
        self.record(op::REMOVE_HOT_KEYS, 2, 0, 0);
    }
    fn has_hot_key(&mut self, command: Command) -> bool {
        self.record(op::HAS_HOT_KEY, command.button().into(), 0, 0) != 0
    }
    fn hot_key(&mut self, command: Command, step: HotKeyStep, control: Control) {
        let step = match step {
            HotKeyStep::Press => 0,
            HotKeyStep::Add => 1,
            HotKeyStep::AddShifted => 2,
        };
        self.record(op::HOT_KEY, command.button().into(), step, control.number().into());
    }
    fn show_timer(&mut self, control: Control, time: u32, _: &World) {
        self.record(op::TIMER_TEXT, control.number().into(), time.into(), 0);
    }
    fn reset_queued(&mut self, control: Control) {
        self.record(op::RESET_COUNT, control.number().into(), 0, 0);
    }
    fn add_queued(&mut self, control: Control, count: i32) {
        self.record(op::ADD_COUNT, control.number().into(), count.into(), 0);
    }
    fn research_technology(&mut self, control: Control) -> Option<TechnologyId> {
        let answer = self.record(op::BUTTON_TECH, control.number().into(), 0, 0);
        (answer != NO_TECHNOLOGY).then_some(TechnologyId::new(answer as i32))
    }
}
