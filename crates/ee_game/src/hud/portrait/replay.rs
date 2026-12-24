//! Historical controls and the numeric trace format are test-only.
use super::*;

/// The original's "no improvement".
const NO_IMPROVEMENT: i64 = 0x10;
/// (unit, technology) sends "remove the technology".
pub const EE_SCREENS_PT_OP_REMOVE_TECHNOLOGY: u32 = 30;
/// (unit, improvement) sends "remove the improvement".
pub const EE_SCREENS_PT_OP_REMOVE_IMPROVEMENT: u32 = 31;

/// -> the portrait's level | its first bar shown << 32 | its second << 33.
pub const EE_SCREENS_PT_OP_STATE: u32 = 0;
/// (state as [`EE_SCREENS_PT_OP_STATE`]) stores the level and the two flags.
pub const EE_SCREENS_PT_OP_SET_STATE: u32 = 1;
/// -> the shown unit's complex unit (`GetComplexUnit`).
pub const EE_SCREENS_PT_OP_COMPLEX: u32 = 2;
/// (unit) -> whether its player is the local one.
pub const EE_SCREENS_PT_OP_LOCAL: u32 = 3;
/// (unit) -> its production time left.
pub const EE_SCREENS_PT_OP_PRODUCTION: u32 = 4;
/// `SetDirty(true)`.
pub const EE_SCREENS_PT_OP_DIRTY: u32 = 5;
/// (unit) -> the improvement its player researches for its type (0x10: none).
pub const EE_SCREENS_PT_OP_RESEARCHED: u32 = 6;
/// (unit) -> its current research.
pub const EE_SCREENS_PT_OP_RESEARCH: u32 = 7;
/// (technology) -> the local player's tech tree node.
pub const EE_SCREENS_PT_OP_NODE: u32 = 8;
/// (node) -> f32 bits of the shown unit's player's build time scale of the node's unit class when the node makes
/// a unit and that class has an upgrade; -1 otherwise.
pub const EE_SCREENS_PT_OP_SCALE: u32 = 9;
/// (node) -> its build time.
pub const EE_SCREENS_PT_OP_BUILD_TIME: u32 = 10;
/// -> f[0..4] the portrait's rectangle.
pub const EE_SCREENS_PT_OP_RECT: u32 = 11;
/// (bar: 0 first, 1 second, 2 the background) its rectangle f[0..4].
pub const EE_SCREENS_PT_OP_SET_BAR: u32 = 12;
/// (unit, improvement) -> its stats' level of the improvement.
pub const EE_SCREENS_PT_OP_IMPROVEMENT_LEVEL: u32 = 13;
/// (1 or 2, improvement) -> the world table's improvement time (its first or second value, unsigned).
pub const EE_SCREENS_PT_OP_IMPROVEMENT_TIME: u32 = 14;
/// (unit) -> f32 bits of its player's improvement progress for its type.
pub const EE_SCREENS_PT_OP_PROGRESS: u32 = 15;
/// (unit) -> its stats' improvements' total cost.
pub const EE_SCREENS_PT_OP_TOTAL_COST: u32 = 16;
/// -> the world table's improvement points maximum (unsigned).
pub const EE_SCREENS_PT_OP_POINTS_MAX: u32 = 17;
/// Original text update retained only for the recorded control traces.
pub const EE_SCREENS_PT_OP_TEXT: u32 = 18;
/// The form's help text updated.
pub const EE_SCREENS_PT_OP_UPDATE_HELP: u32 = 19;
/// -> `UIControl::DrawPolygons()`.
pub const EE_SCREENS_PT_OP_DRAW_BASE: u32 = 20;
/// (0 the portrait, 1 the first bar, 2 the second, 3 the background) -> drawn: the draw's result.
pub const EE_SCREENS_PT_OP_DRAW: u32 = 21;
/// (bar: 0 first, 1 second) -> f[0..4] its rectangle.
pub const EE_SCREENS_PT_OP_BAR: u32 = 22;
/// -> f[0..4] the copied draw rectangle.
pub const EE_SCREENS_PT_OP_DRAW_RECT: u32 = 23;
/// (f[0..4] a rectangle) -> whether it contains the mouse.
pub const EE_SCREENS_PT_OP_CONTAINS: u32 = 24;
/// -> whether the shown unit's class is a building.
pub const EE_SCREENS_PT_OP_BUILDING: u32 = 25;
/// (node) the tooltip: "cancel the research" of the node's unit class's or its own name.
pub const EE_SCREENS_PT_OP_HELP_RESEARCH: u32 = 26;
/// The tooltip: "cancel the improvement" of the shown unit's researched improvement's name.
pub const EE_SCREENS_PT_OP_HELP_IMPROVEMENT: u32 = 27;
/// -> whether the shown unit is set, alive and on the map.
pub const EE_SCREENS_PT_OP_ALIVE: u32 = 28;
/// -> the shown unit's complex unit (its field).
pub const EE_SCREENS_PT_OP_COMPLEX_FIELD: u32 = 29;
/// Plays the button sound.
pub const EE_SCREENS_PT_OP_SOUND: u32 = 32;
/// -> the portrait shows a unit (`unit != NULL`).
pub const EE_SCREENS_PT_OP_HAS_UNIT: u32 = 33;
/// The shown button's `Release()`, the shown unit's `Dereference()`.
pub const EE_SCREENS_PT_OP_RELEASE: u32 = 34;
/// `unit` = the unit a (0: none).
pub const EE_SCREENS_PT_OP_SET_UNIT: u32 = 35;
/// The unit's `Reference()`; `button` = its stats' button, `Acquire()`d.
pub const EE_SCREENS_PT_OP_ACQUIRE: u32 = 36;
/// The portrait bitmap's texture = the button's; the button's face on it (`SetFaceBitmap`, the portrait's rectangle).
pub const EE_SCREENS_PT_OP_FACE: u32 = 37;

pub(super) trait Replay {
    fn level_text(&mut self, _text: &str) {}
    fn op(&mut self, op: u32, a: i64, b: i64, floats: &mut [f32]) -> i64;
}

impl<T: Replay + ?Sized> PortraitHost for T {
    fn state(&mut self) -> State {
        let v = self.op(EE_SCREENS_PT_OP_STATE, 0, 0, &mut []);
        State { level: v as u32, training: v >> 32 & 1 != 0, improvement: v >> 33 & 1 != 0 }
    }
    fn set_state(&mut self, state: State) {
        self.op(
            EE_SCREENS_PT_OP_SET_STATE,
            state.level as i64 | (state.training as i64) << 32 | (state.improvement as i64) << 33,
            0,
            &mut [],
        );
    }
    fn complex(&mut self) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.op(EE_SCREENS_PT_OP_COMPLEX, 0, 0, &mut []) as u64)
    }
    fn click_unit(&mut self) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.op(EE_SCREENS_PT_OP_COMPLEX_FIELD, 0, 0, &mut []) as u64)
    }
    fn local(&mut self, unit: UnitHandle) -> bool {
        self.op(EE_SCREENS_PT_OP_LOCAL, unit.raw() as i64, 0, &mut []) != 0
    }
    fn production(&mut self, unit: UnitHandle) -> i32 {
        self.op(EE_SCREENS_PT_OP_PRODUCTION, unit.raw() as i64, 0, &mut []) as i32
    }
    fn research(&mut self, unit: UnitHandle) -> Option<TechnologyId> {
        TechnologyId::from_record(self.op(EE_SCREENS_PT_OP_RESEARCH, unit.raw() as i64, 0, &mut []) as i32)
    }
    fn improvement(&mut self, unit: UnitHandle) -> Option<EEImprovementKind> {
        let improvement = self.op(EE_SCREENS_PT_OP_RESEARCHED, unit.raw() as i64, 0, &mut []);
        (improvement != NO_IMPROVEMENT)
            .then(|| EEImprovementKind::from_id(improvement as u32).expect("a recorded improvement"))
    }
    fn cost(&mut self, unit: UnitHandle) -> u32 {
        self.op(EE_SCREENS_PT_OP_TOTAL_COST, unit.raw() as i64, 0, &mut []) as u32
    }
    fn max_points(&mut self) -> u32 {
        self.op(EE_SCREENS_PT_OP_POINTS_MAX, 0, 0, &mut []) as u32
    }
    fn node(&mut self, technology: TechnologyId) -> Option<TechNodeId> {
        let node = self.op(EE_SCREENS_PT_OP_NODE, technology.raw().into(), 0, &mut []);
        (node != 0).then_some(TechNodeId::from_parts(node as u32, 1))
    }
    fn build_scale(&mut self, node: TechNodeId) -> Option<f32> {
        let bits = self.op(EE_SCREENS_PT_OP_SCALE, node.index().into(), 0, &mut []);
        (bits != -1).then(|| f32::from_bits(bits as u32))
    }
    fn build_time(&mut self, node: TechNodeId) -> i32 {
        self.op(EE_SCREENS_PT_OP_BUILD_TIME, node.index().into(), 0, &mut []) as i32
    }
    fn improvement_time(&mut self, unit: UnitHandle, improvement: EEImprovementKind) -> i32 {
        let improvement = improvement as i64;
        let level = self.op(EE_SCREENS_PT_OP_IMPROVEMENT_LEVEL, unit.raw() as i64, improvement, &mut []);
        self.op(EE_SCREENS_PT_OP_IMPROVEMENT_TIME, if level as i32 == 1 { 1 } else { 2 }, improvement, &mut []) as i32
    }
    fn progress(&mut self, unit: UnitHandle) -> f32 {
        f32::from_bits(self.op(EE_SCREENS_PT_OP_PROGRESS, unit.raw() as i64, 0, &mut []) as u32)
    }
    fn rect(&mut self) -> [f32; 4] {
        read_rect(self, EE_SCREENS_PT_OP_RECT, 0)
    }
    fn set_bar(&mut self, bar: Bar, rect: [f32; 4]) {
        let mut rect = rect;
        self.op(
            EE_SCREENS_PT_OP_SET_BAR,
            match bar {
                Bar::Training => 0,
                Bar::Improvement => 1,
            },
            0,
            &mut rect,
        );
    }
    fn contains(&mut self, rect: [f32; 4]) -> bool {
        let mut rect = rect;
        self.op(EE_SCREENS_PT_OP_CONTAINS, 0, 0, &mut rect) != 0
    }
    fn building(&mut self) -> bool {
        self.op(EE_SCREENS_PT_OP_BUILDING, 0, 0, &mut []) != 0
    }
    fn alive(&mut self) -> bool {
        self.op(EE_SCREENS_PT_OP_ALIVE, 0, 0, &mut []) != 0
    }
    fn research_help(&mut self, node: TechNodeId) {
        self.op(EE_SCREENS_PT_OP_HELP_RESEARCH, node.index().into(), 0, &mut []);
    }
    fn improvement_help(&mut self) {
        self.op(EE_SCREENS_PT_OP_HELP_IMPROVEMENT, 0, 0, &mut []);
    }
    fn cancel(&mut self, unit: UnitHandle, action: Cancellation) {
        let (key, value) = match action {
            Cancellation::Research(id) => (EE_SCREENS_PT_OP_REMOVE_TECHNOLOGY, id.raw().into()),
            Cancellation::Improvement(id) => (EE_SCREENS_PT_OP_REMOVE_IMPROVEMENT, id as i64),
        };
        self.op(key, unit.raw() as i64, value, &mut []);
        self.op(EE_SCREENS_PT_OP_SOUND, 0, 0, &mut []);
    }
    fn dirty(&mut self) {
        self.op(EE_SCREENS_PT_OP_DIRTY, 0, 0, &mut []);
    }
    fn update_help(&mut self) {
        self.op(EE_SCREENS_PT_OP_UPDATE_HELP, 0, 0, &mut []);
    }
    fn level_text(&mut self, text: &str) {
        Replay::level_text(self, text);
    }
}
const BAR_FIRST: i64 = 0;
const BAR_SECOND: i64 = 1;
const BAR_BACKGROUND: i64 = 2;
const DRAW_PORTRAIT: i64 = 0;
const DRAW_BACKGROUND: i64 = 3;

fn read_rect<H: Replay + ?Sized>(h: &mut H, op: u32, a: i64) -> [f32; 4] {
    let mut f = [0.0f32; 4];
    h.op(op, a, 0, &mut f);
    f
}

/// `SetUnit` (0x258f82): the shown unit and button released, the unit (0 none) shown: referenced, its button
/// acquired and its face on the portrait, both bars off, redrawn and updated.
pub(super) fn set_unit<H: Replay + ?Sized>(h: &mut H, unit: i64) {
    if h.op(EE_SCREENS_PT_OP_HAS_UNIT, 0, 0, &mut []) != 0 {
        h.op(EE_SCREENS_PT_OP_RELEASE, 0, 0, &mut []);
    }
    h.op(EE_SCREENS_PT_OP_SET_UNIT, unit, 0, &mut []);
    if unit == 0 {
        return;
    }
    h.op(EE_SCREENS_PT_OP_ACQUIRE, 0, 0, &mut []);
    h.op(EE_SCREENS_PT_OP_FACE, 0, 0, &mut []);
    let state = State { training: false, improvement: false, ..h.state() };
    h.set_state(state);
    h.op(EE_SCREENS_PT_OP_DIRTY, 0, 0, &mut []);
    update(h);
}

/// `DrawPolygons`: the portrait, then each shown bar with the background over the rest of its row to the copied
/// rectangle's right; the last draw's result.
pub(super) fn draw<H: Replay + ?Sized>(h: &mut H) -> i64 {
    h.op(EE_SCREENS_PT_OP_DRAW_BASE, 0, 0, &mut []);
    let s = h.state();
    let mut result = h.op(EE_SCREENS_PT_OP_DRAW, DRAW_PORTRAIT, 0, &mut []);
    for (shown, bar) in [(s.training, BAR_FIRST), (s.improvement, BAR_SECOND)] {
        if !shown {
            continue;
        }
        h.op(EE_SCREENS_PT_OP_DRAW, bar + 1, 0, &mut []);
        let b = read_rect(h, EE_SCREENS_PT_OP_BAR, bar);
        let copied = read_rect(h, EE_SCREENS_PT_OP_DRAW_RECT, 0);
        h.op(EE_SCREENS_PT_OP_SET_BAR, BAR_BACKGROUND, 0, &mut [b[2], b[1], copied[2] + 1.0, b[3]]);
        result = h.op(EE_SCREENS_PT_OP_DRAW, DRAW_BACKGROUND, 0, &mut []);
    }
    result
}

#[test]
fn missing_research_node_still_updates_the_improvement_bar() {
    struct Host(Option<[f32; 4]>);
    impl Replay for Host {
        fn op(&mut self, op: u32, a: i64, _: i64, f: &mut [f32]) -> i64 {
            match op {
                EE_SCREENS_PT_OP_COMPLEX | EE_SCREENS_PT_OP_LOCAL => 1,
                EE_SCREENS_PT_OP_PRODUCTION => 10,
                EE_SCREENS_PT_OP_RESEARCHED => 3,
                EE_SCREENS_PT_OP_RESEARCH => 5,
                EE_SCREENS_PT_OP_NODE => 0,
                EE_SCREENS_PT_OP_SCALE | EE_SCREENS_PT_OP_BUILD_TIME => panic!("missing node lookup"),
                EE_SCREENS_PT_OP_IMPROVEMENT_TIME => 40,
                EE_SCREENS_PT_OP_PROGRESS => 10.0f32.to_bits() as i64,
                EE_SCREENS_PT_OP_RECT => {
                    f.copy_from_slice(&[0.0, 0.0, 80.0, 80.0]);
                    0
                }
                EE_SCREENS_PT_OP_SET_BAR => {
                    assert_eq!(a, BAR_SECOND);
                    self.0 = Some([f[0], f[1], f[2], f[3]]);
                    0
                }
                _ => 0,
            }
        }
    }
    let mut host = Host(None);
    update(&mut host);
    assert_eq!(host.0, Some([0.0, 40.0, 61.0, 81.0]));
}
