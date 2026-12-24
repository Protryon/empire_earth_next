//! Translation only for the historical icon-bar trace. Live HUD code
//! uses typed reads and orders and has no numeric operation dispatcher.
use super::*;
use ee_sim::ids::FamilyId;

// ---- the trace's calls (op, a, b, f): units are handles (0: none), f the op's floats.
/// -> the local player's selected group's unit count (-1: no group).
pub const EE_SCREENS_IB_OP_GROUP_COUNT: u32 = 0;
/// (i) -> the group's unit i.
pub const EE_SCREENS_IB_OP_GROUP_UNIT: u32 = 1;
/// (unit) -> its cargo count.
pub const EE_SCREENS_IB_OP_CARGO_COUNT: u32 = 2;
/// (unit, j) -> its cargo unit j.
pub const EE_SCREENS_IB_OP_CARGO: u32 = 3;
/// (unit) -> its id.
pub const EE_SCREENS_IB_OP_UNIT_ID: u32 = 4;
/// (unit) -> its class's unit type.
pub const EE_SCREENS_IB_OP_UNIT_TYPE: u32 = 5;
/// (unit) -> its class: `EE_SCREENS_IB_CLASS_*` flags | the family << 8.
pub const EE_SCREENS_IB_OP_CLASS: u32 = 6;
/// (unit, k) -> whether its queued goal k is set.
pub const EE_SCREENS_IB_OP_QUEUED_GOAL: u32 = 7;
/// (unit) -> whether its goal queue 1 is empty or has no front.
pub const EE_SCREENS_IB_OP_NO_GOALS: u32 = 8;
/// (unit) -> its tile: x (low 32 bits) | y << 32.
pub const EE_SCREENS_IB_OP_TILE: u32 = 9;
/// (unit) -> its hit points.
pub const EE_SCREENS_IB_OP_HIT_POINTS: u32 = 10;
/// (unit) -> its stats' maximum hit points.
pub const EE_SCREENS_IB_OP_MAX_HIT_POINTS: u32 = 11;
/// (unit) -> its stats' button.
pub const EE_SCREENS_IB_OP_BUTTON: u32 = 12;
/// Historical replay operation for selecting a list of units.
#[cfg(test)]
pub const EE_SCREENS_IB_OP_SELECT_THESE: u32 = 13;
/// (id) sends "select the unit".
pub const EE_SCREENS_IB_OP_SELECT: u32 = 14;
/// (transport id, cargo id) sends the immediate cargo unload.
pub const EE_SCREENS_IB_OP_UNLOAD: u32 = 15;
/// (id, tile as [`EE_SCREENS_IB_OP_TILE`]) sends "scramble the aircraft".
pub const EE_SCREENS_IB_OP_SCRAMBLE: u32 = 16;
/// (id) sends "remove the unit from the selection".
pub const EE_SCREENS_IB_OP_REMOVE: u32 = 17;
/// (0 the press sound, 1 the collect sound) plays it.
pub const EE_SCREENS_IB_OP_SOUND: u32 = 18;
/// `SetDirty(true)`.
pub const EE_SCREENS_IB_OP_DIRTY: u32 = 19;
/// -> Ctrl held.
pub const EE_SCREENS_IB_OP_CTRL: u32 = 20;
/// -> Shift held.
pub const EE_SCREENS_IB_OP_SHIFT: u32 = 21;
/// -> f[0] the mouse's x.
pub const EE_SCREENS_IB_OP_MOUSE: u32 = 22;
/// -> whether the bar's rectangle contains the mouse.
pub const EE_SCREENS_IB_OP_CONTAINS: u32 = 23;
/// -> f[0..4] the bar's rectangle (left, top, right, bottom).
pub const EE_SCREENS_IB_OP_RECT: u32 = 24;
/// Releases the captured mouse.
pub const EE_SCREENS_IB_OP_RELEASE_MOUSE: u32 = 25;
/// (button) `Acquire`.
pub const EE_SCREENS_IB_OP_ACQUIRE: u32 = 26;
/// (button) `Release`.
pub const EE_SCREENS_IB_OP_RELEASE: u32 = 27;
/// -> `UIControl::CopyData()`.
pub const EE_SCREENS_IB_OP_COPY_BASE: u32 = 28;
/// -> `UIControl::DrawPolygons()`.
pub const EE_SCREENS_IB_OP_DRAW_BASE: u32 = 29;
/// -> f[0..4] the copied draw rectangle.
pub const EE_SCREENS_IB_OP_DRAW_RECT: u32 = 30;
/// (button) the icon bitmap in the button's texture and face over the rectangle f[2..6], at f[0..2], drawn.
pub const EE_SCREENS_IB_OP_ICON: u32 = 31;
/// (colour: 0 black, 1 red, 2 green) a rhombus over the rectangle f[0..4] drawn.
pub const EE_SCREENS_IB_OP_RHOMBUS: u32 = 32;
/// -> the frame bitmap at f[0..2] drawn: the draw's result.
pub const EE_SCREENS_IB_OP_FRAME: u32 = 33;
/// -> a red line from f[0..2] to f[2..4] drawn: the draw's result.
pub const EE_SCREENS_IB_OP_LINE: u32 = 34;

/// The class flags of [`EE_SCREENS_IB_OP_CLASS`].
pub const EE_SCREENS_IB_CLASS_TRANSPORT: i64 = 1;
pub const EE_SCREENS_IB_CLASS_AIR_BASE: i64 = 2;
pub const EE_SCREENS_IB_CLASS_PARATROOPER_BOMBER: i64 = 4;

pub(super) const SOUND_DOWN: i64 = 0;
pub(super) const SOUND_UP: i64 = 1;

/// The number the trace has for the unit.
fn trace(unit: IconUnit) -> i64 {
    unit.0.raw() as i64
}

/// The bar's calls.
pub(super) trait ReplayHost {
    fn select_these(&mut self, ids: &[i32]);
    /// `EE_SCREENS_IB_OP_*` with its arguments and floats; its answer.
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64;
}

impl<T: ReplayHost + ?Sized> IconBarHost for T {
    fn width(&mut self, _: &ee_sim::World) -> f32 {
        read_rect(self, EE_SCREENS_IB_OP_RECT).width()
    }
    fn group_count(&mut self, _: &ee_sim::World) -> usize {
        self.op(EE_SCREENS_IB_OP_GROUP_COUNT, 0, 0, &mut []).max(0) as usize
    }
    fn group_unit(&mut self, index: usize, _: &ee_sim::World) -> Option<IconUnit> {
        UnitHandle::from_u64(self.op(EE_SCREENS_IB_OP_GROUP_UNIT, index as i64, 0, &mut []) as u64).map(IconUnit)
    }
    fn cargo_count(&mut self, unit: IconUnit, _: &ee_sim::World) -> usize {
        self.op(EE_SCREENS_IB_OP_CARGO_COUNT, trace(unit), 0, &mut []) as usize
    }
    fn cargo(&mut self, unit: IconUnit, index: usize, _: &ee_sim::World) -> Option<IconUnit> {
        UnitHandle::from_u64(self.op(EE_SCREENS_IB_OP_CARGO, trace(unit), index as i64, &mut []) as u64).map(IconUnit)
    }
    fn icon(&mut self, unit: IconUnit, _: &ee_sim::World) -> (Option<ButtonHandle>, f32) {
        let read = |h: &mut Self, key| h.op(key, trace(unit), 0, &mut []);
        let button = read(self, EE_SCREENS_IB_OP_BUTTON);
        let hit_points = read(self, EE_SCREENS_IB_OP_HIT_POINTS) as i32;
        let max = read(self, EE_SCREENS_IB_OP_MAX_HIT_POINTS) as i32;
        (ButtonHandle::from_raw(button as usize), hit_points as f32 / max as f32)
    }
    fn id(&mut self, unit: IconUnit, _: &ee_sim::World) -> SavedUnitId {
        SavedUnitId::new(self.op(EE_SCREENS_IB_OP_UNIT_ID, trace(unit), 0, &mut []) as u32)
    }
    fn unit_type(&mut self, unit: IconUnit, _: &ee_sim::World) -> ClassId {
        ClassId::new(self.op(EE_SCREENS_IB_OP_UNIT_TYPE, trace(unit), 0, &mut []) as u16)
    }
    fn class(&mut self, unit: IconUnit, _: &ee_sim::World) -> UnitClass {
        let flags = self.op(EE_SCREENS_IB_OP_CLASS, trace(unit), 0, &mut []);
        UnitClass {
            air_base: flags & EE_SCREENS_IB_CLASS_AIR_BASE != 0,
            transport: flags & EE_SCREENS_IB_CLASS_TRANSPORT != 0,
            paratrooper_bomber: flags & EE_SCREENS_IB_CLASS_PARATROOPER_BOMBER != 0,
            family: FamilyId::new((flags >> 8) as i32),
        }
    }
    fn queued_goal(&mut self, unit: IconUnit, queue: u8, _: &ee_sim::World) -> bool {
        self.op(EE_SCREENS_IB_OP_QUEUED_GOAL, trace(unit), i64::from(queue), &mut []) != 0
    }
    fn no_goals(&mut self, unit: IconUnit, _: &ee_sim::World) -> bool {
        self.op(EE_SCREENS_IB_OP_NO_GOALS, trace(unit), 0, &mut []) != 0
    }
    fn tile(&mut self, unit: IconUnit, _: &ee_sim::World) -> (i32, i32) {
        let raw = self.op(EE_SCREENS_IB_OP_TILE, trace(unit), 0, &mut []);
        (raw as i32, (raw >> 32) as i32)
    }
    fn sound(&mut self, sound: Sound) {
        let button = match sound {
            Sound::Press => SOUND_DOWN,
            Sound::Collect => SOUND_UP,
        };
        self.op(EE_SCREENS_IB_OP_SOUND, button, 0, &mut []);
    }
    fn send(&mut self, order: Order) {
        let id = |id: SavedUnitId| i64::from(id.raw());
        let (key, a, b) = match order {
            Order::Select(unit) => (EE_SCREENS_IB_OP_SELECT, id(unit), 0),
            Order::Remove(unit) => (EE_SCREENS_IB_OP_REMOVE, id(unit), 0),
            Order::Unload { transport, cargo } => (EE_SCREENS_IB_OP_UNLOAD, id(transport), id(cargo)),
            Order::Scramble { aircraft, tile: (x, y) } => {
                (EE_SCREENS_IB_OP_SCRAMBLE, id(aircraft), i64::from(x as u32) | i64::from(y) << 32)
            }
        };
        self.op(key, a, b, &mut []);
    }
    fn select_these(&mut self, ids: &[i32]) {
        ReplayHost::select_these(self, ids);
    }
    fn dirty(&mut self) {
        self.op(EE_SCREENS_IB_OP_DIRTY, 0, 0, &mut []);
    }
    fn ctrl(&mut self) -> bool {
        self.op(EE_SCREENS_IB_OP_CTRL, 0, 0, &mut []) != 0
    }
    fn shift(&mut self) -> bool {
        self.op(EE_SCREENS_IB_OP_SHIFT, 0, 0, &mut []) != 0
    }
}

const RHOMBUS_BLACK: i64 = 0;
const RHOMBUS_RED: i64 = 1;
const RHOMBUS_GREEN: i64 = 2;

fn read_rect<H: ReplayHost + ?Sized>(h: &mut H, op: u32) -> Rect {
    let mut f = [0.0f32; 4];
    h.op(op, 0, 0, &mut f);
    Rect { left: f[0], top: f[1], right: f[2], bottom: f[3] }
}

impl IconBar {
    /// The destructor's work: releases the snapshot's buttons.
    pub(super) fn release<H: ReplayHost + ?Sized>(&mut self, h: &mut H, _sim_world: &ee_sim::World) {
        for &b in &self.copied_buttons {
            h.op(EE_SCREENS_IB_OP_RELEASE, ButtonHandle::opt_raw(b) as i64, 0, &mut []);
        }
        self.copied_buttons.clear();
    }

    /// `CopyData`: the snapshot (the old buttons released, the new acquired), then the control's.
    pub(super) fn copy_data<H: ReplayHost + ?Sized>(&mut self, h: &mut H, _sim_world: &ee_sim::World) -> i64 {
        for &b in &self.copied_buttons {
            h.op(EE_SCREENS_IB_OP_RELEASE, ButtonHandle::opt_raw(b) as i64, 0, &mut []);
        }
        self.copied_buttons.clear();
        self.copied_health.clear();
        self.copied_select_icons.clear();
        for &b in &self.buttons {
            self.copied_buttons.push(b);
            h.op(EE_SCREENS_IB_OP_ACQUIRE, ButtonHandle::opt_raw(b) as i64, 0, &mut []);
        }
        self.copied_health.extend_from_slice(&self.health);
        self.copied_select_icons.extend_from_slice(&self.selection.select_icons);
        self.copied_spacing = self.spacing;
        self.copied_icon = self.icon;
        h.op(EE_SCREENS_IB_OP_COPY_BASE, 0, 0, &mut [])
    }

    /// `DrawPolygons`: up to 35 icons left to right from the copied rectangle's corner, each with its black, red
    /// and green (health) bar above, the frame, and a red outline when marked; the result of the last frame or
    /// outline drawn (the control's when none).
    pub(super) fn draw<H: ReplayHost + ?Sized>(&self, h: &mut H, _sim_world: &ee_sim::World) -> i64 {
        let mut result = h.op(EE_SCREENS_IB_OP_DRAW_BASE, 0, 0, &mut []);
        let draw = read_rect(h, EE_SCREENS_IB_OP_DRAW_RECT);
        let offset = draw.height() * 0.1;
        let step = self.copied_icon.width() * self.copied_spacing;
        let (mut x, y) = (draw.left, draw.top);
        let mut icon_y = draw.height() * 0.18 + y + offset;
        let icon_top = icon_y;
        let icon = Rect {
            left: 0.0,
            top: icon_top,
            right: self.copied_icon.width(),
            bottom: self.copied_icon.height() + icon_top - (draw.height() * 0.18 + offset),
        };
        let black_top = y;
        let black_bottom = draw.height() * 0.18 + black_top + offset;
        let bar_top = draw.height() * 0.09 + y;
        let bar_bottom = bar_top + offset;
        let width = self.copied_icon.width();
        let height = self.copied_icon.height();
        for i in 0..self.copied_buttons.len().min(MAX_ICONS) {
            let black = Rect { left: x, top: black_top, right: width + x, bottom: black_bottom };
            let left = width * 0.1 + x;
            let green =
                Rect { left, top: bar_top, right: width * 0.8 * self.copied_health[i] + left, bottom: bar_bottom };
            let red = Rect { left: green.right, top: bar_top, right: width * 0.9 + x, bottom: bar_bottom };
            let r = icon.floats();
            h.op(
                EE_SCREENS_IB_OP_ICON,
                ButtonHandle::opt_raw(self.copied_buttons[i]) as i64,
                0,
                &mut [x, icon_y, r[0], r[1], r[2], r[3]],
            );
            h.op(EE_SCREENS_IB_OP_RHOMBUS, RHOMBUS_BLACK, 0, &mut black.floats());
            h.op(EE_SCREENS_IB_OP_RHOMBUS, RHOMBUS_RED, 0, &mut red.floats());
            h.op(EE_SCREENS_IB_OP_RHOMBUS, RHOMBUS_GREEN, 0, &mut green.floats());
            result = h.op(EE_SCREENS_IB_OP_FRAME, 0, 0, &mut [x, y]);
            if self.copied_select_icons.iter().any(|&s| s as u32 == i as u32) {
                let (right, bottom) = (width + x, height + y);
                h.op(EE_SCREENS_IB_OP_LINE, 0, 0, &mut [x, y, right, y]);
                h.op(EE_SCREENS_IB_OP_LINE, 0, 0, &mut [x, y, x, bottom]);
                h.op(EE_SCREENS_IB_OP_LINE, 0, 0, &mut [right, bottom, x, bottom]);
                result = h.op(EE_SCREENS_IB_OP_LINE, 0, 0, &mut [right, bottom, right, y]);
            }
            x = x + step + 1.0;
            icon_y = draw.height() * 0.18 + y + offset;
        }
        result
    }

    /// `GetIconIndex`: the icon under the mouse (its x from the bar's left over the icon pitch), none when empty.
    fn icon_index<H: ReplayHost + ?Sized>(&self, h: &mut H) -> Option<i32> {
        if self.buttons.is_empty() {
            return None;
        }
        let mut m = [0.0f32; 1];
        h.op(EE_SCREENS_IB_OP_MOUSE, 0, 0, &mut m);
        let rect = read_rect(h, EE_SCREENS_IB_OP_RECT);
        Some(cvtt((m[0] - rect.left) / (self.icon.width() * self.spacing + 1.0)))
    }

    /// `MouseLButtonUp`: on an icon, selects its unit (Ctrl: all of its type; Shift or collecting: marks it), or
    /// unloads the cargo unit, or scrambles the idle aircraft from the air base; the mouse released.
    pub(super) fn mouse_l_up<H: ReplayHost + ?Sized>(&mut self, h: &mut H, sim_world: &ee_sim::World) -> i64 {
        if h.op(EE_SCREENS_IB_OP_CONTAINS, 0, 0, &mut []) != 0 {
            if let Some(index) = self.icon_index(h) {
                self.selection.left_click(h, self.buttons.len(), index, None, sim_world);
            }
        }
        h.op(EE_SCREENS_IB_OP_RELEASE_MOUSE, 0, 0, &mut []);
        0
    }

    /// `MouseRButtonUp`: on an icon, drops its unit from the selection, or unloads the cargo unit; the mouse
    /// released.
    pub(super) fn mouse_r_up<H: ReplayHost + ?Sized>(&mut self, h: &mut H, sim_world: &ee_sim::World) -> i64 {
        if h.op(EE_SCREENS_IB_OP_CONTAINS, 0, 0, &mut []) != 0 {
            if let Some(index) = self.icon_index(h) {
                self.selection.right_click(h, index, sim_world);
            }
        }
        h.op(EE_SCREENS_IB_OP_RELEASE_MOUSE, 0, 0, &mut []);
        0
    }

    /// `MouseMove`: while collecting, sends the marked units as the selection once Shift is up.
    pub(super) fn mouse_move<H: ReplayHost + ?Sized>(&mut self, h: &mut H, _sim_world: &ee_sim::World) -> i64 {
        if self.selection.selecting && h.op(EE_SCREENS_IB_OP_SHIFT, 0, 0, &mut []) == 0 {
            self.selection.finish(h);
        }
        0
    }
}

/// The op as the shared control host's (hud_ctl.rs): the toolkit's calls it answers
/// itself (dirty, the rectangles, the base's draws, the mouse's release) as its ops, the others as the class's own
/// (`EE_SCREENS_HC_CLASS + op`, `RustOp`); with its a.
pub fn hud_op(op: u32, a: i64) -> (u32, i64) {
    use crate::hud::hud_ctl::{
        EE_SCREENS_HC_CLASS, EE_SCREENS_HC_COPIED_RECT, EE_SCREENS_HC_COPY_BASE, EE_SCREENS_HC_DRAW_BASE,
        EE_SCREENS_HC_RECT, EE_SCREENS_HC_RELEASE_MOUSE, EE_SCREENS_HC_SET_DIRTY,
    };
    match op {
        EE_SCREENS_IB_OP_DIRTY => (EE_SCREENS_HC_SET_DIRTY, 1),
        EE_SCREENS_IB_OP_RECT => (EE_SCREENS_HC_RECT, a),
        EE_SCREENS_IB_OP_DRAW_RECT => (EE_SCREENS_HC_COPIED_RECT, a),
        EE_SCREENS_IB_OP_COPY_BASE => (EE_SCREENS_HC_COPY_BASE, a),
        EE_SCREENS_IB_OP_DRAW_BASE => (EE_SCREENS_HC_DRAW_BASE, a),
        EE_SCREENS_IB_OP_RELEASE_MOUSE => (EE_SCREENS_HC_RELEASE_MOUSE, a),
        _ => (EE_SCREENS_HC_CLASS + op, a),
    }
}

mod hud_op_tests {
    use super::*;
    use crate::hud::hud_ctl::*;

    #[test]
    fn the_shared_ops_are_the_hosts_and_the_others_the_classs() {
        assert_eq!(hud_op(EE_SCREENS_IB_OP_DIRTY, 0), (EE_SCREENS_HC_SET_DIRTY, 1));
        assert_eq!(hud_op(EE_SCREENS_IB_OP_RECT, 0), (EE_SCREENS_HC_RECT, 0));
        assert_eq!(hud_op(EE_SCREENS_IB_OP_DRAW_RECT, 0), (EE_SCREENS_HC_COPIED_RECT, 0));
        assert_eq!(hud_op(EE_SCREENS_IB_OP_COPY_BASE, 0), (EE_SCREENS_HC_COPY_BASE, 0));
        assert_eq!(hud_op(EE_SCREENS_IB_OP_DRAW_BASE, 0), (EE_SCREENS_HC_DRAW_BASE, 0));
        assert_eq!(hud_op(EE_SCREENS_IB_OP_RELEASE_MOUSE, 0), (EE_SCREENS_HC_RELEASE_MOUSE, 0));
        let shared = [
            EE_SCREENS_IB_OP_DIRTY,
            EE_SCREENS_IB_OP_RECT,
            EE_SCREENS_IB_OP_DRAW_RECT,
            EE_SCREENS_IB_OP_COPY_BASE,
            EE_SCREENS_IB_OP_DRAW_BASE,
            EE_SCREENS_IB_OP_RELEASE_MOUSE,
        ];
        for op in (0..=34).filter(|op| !shared.contains(op)) {
            assert_eq!(hud_op(op, -3), (EE_SCREENS_HC_CLASS + op, -3));
        }
    }
}
