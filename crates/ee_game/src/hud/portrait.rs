//! Progress bars, hover help and cancellation for the selected unit.
//! The live adapter borrows a world for one refresh or input event.
//! Test replays also verify the original binding and drawing order.

#[cfg(test)]
mod golden;
#[cfg(test)]
mod replay;

use ee_sim::ids::{TechNodeId, UnitHandle};

/// The number of "no technology": what a unit that researches nothing has.
const TECH_NONE: i32 = 100_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    pub level: u32,
    pub training: bool,
    pub improvement: bool,
}

pub(crate) enum Bar {
    Training,
    Improvement,
}

pub(crate) enum Cancellation {
    Research(i32),
    Improvement(u32),
}

/// The adapter retains the world borrow for one input or refresh.
pub(crate) trait PortraitHost {
    fn state(&mut self) -> State;
    fn set_state(&mut self, state: State);
    /// The shown unit's complex unit. One without it has no level.
    fn complex(&mut self) -> Option<UnitHandle>;
    fn click_unit(&mut self) -> Option<UnitHandle> {
        self.complex()
    }
    fn local(&mut self, unit: UnitHandle) -> bool;
    fn production(&mut self, unit: UnitHandle) -> i32;
    /// The technology it researches ([`TECH_NONE`]: none).
    fn research(&mut self, unit: UnitHandle) -> i32;
    /// The improvement its owner researches for its type.
    fn improvement(&mut self, unit: UnitHandle) -> Option<u32>;
    fn cost(&mut self, unit: UnitHandle) -> u32;
    fn max_points(&mut self) -> u32;
    /// The local player's node of a technology.
    fn node(&mut self, technology: i32) -> Option<TechNodeId>;
    fn build_scale(&mut self, node: TechNodeId) -> Option<f32>;
    fn build_time(&mut self, node: TechNodeId) -> i32;
    fn improvement_time(&mut self, unit: UnitHandle, improvement: u32) -> i32;
    fn progress(&mut self, unit: UnitHandle) -> f32;
    fn rect(&mut self) -> [f32; 4];
    fn set_bar(&mut self, bar: Bar, rect: [f32; 4]);
    fn contains(&mut self, rect: [f32; 4]) -> bool;
    fn building(&mut self) -> bool;
    fn alive(&mut self) -> bool;
    fn research_help(&mut self, node: TechNodeId);
    fn improvement_help(&mut self);
    fn cancel(&mut self, unit: UnitHandle, action: Cancellation);
    fn dirty(&mut self) {}
    fn update_help(&mut self) {}
    #[cfg(test)]
    fn level_text(&mut self, _text: &str) {}
}

/// `GetBarRectangles`: both the portrait's rectangle; with both bars shown the second the top half and the first
/// below its top (left, top, right, bottom).
fn bar_rectangles(rect: [f32; 4], state: State) -> ([f32; 4], [f32; 4]) {
    let (mut first, mut second) = (rect, rect);
    if state.improvement && state.training {
        second[3] = (second[3] - second[1]) * 0.5 + second[1];
        first[1] = second[1] + 1.0;
    }
    (first, second)
}

/// The x86 float to `long` conversion: truncation, `i32::MIN` for NaN and out of range.
fn cvtt(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

/// Production may outlive its tech node. The improvement timer still
/// advances independently in that case.
pub(crate) fn update<H: PortraitHost + ?Sized>(h: &mut H) {
    let old = h.state();
    let mut state = old;
    let unit = h.complex();
    if let Some(unit) = unit.filter(|&unit| h.local(unit)) {
        let production = h.production(unit);
        state.training = production > 0;
        if state.training || old.training {
            h.dirty();
        }
        let improvement = h.improvement(unit);
        state.improvement = improvement.is_some();
        if state.improvement || old.improvement {
            h.dirty();
        }
        let [left, top, right, bottom] = h.rect();
        let (width, height) = (right - left, bottom - top);
        if state.training {
            let research = h.research(unit);
            if let Some(node) = h.node(research) {
                let scale = h.build_scale(node).unwrap_or(1.0);
                let total = cvtt(h.build_time(node) as f32 * scale + 0.5);
                let end = width * (total.wrapping_sub(production) as f32 / total as f32) + left;
                let base = if state.improvement { height * 0.5 + top + 1.0 } else { height + top };
                h.set_bar(Bar::Training, [left, top, end, base]);
            }
        }
        if let Some(improvement) = improvement {
            let maximum = h.improvement_time(unit, improvement) as f32;
            let end = (maximum - h.progress(unit)) / maximum * width + left + 1.0;
            let start = if state.training { height * 0.5 + top } else { top };
            h.set_bar(Bar::Improvement, [left, start, end, bottom + 1.0]);
        }
    }
    let cost = unit.map_or(0, |unit| h.cost(unit));
    state.level = cost.min(h.max_points());
    h.set_state(state);
    #[cfg(test)]
    if state.level != old.level {
        let text = if state.level > 0 { (state.level as i32).to_string() } else { String::new() };
        h.level_text(&text);
    }
    if old.training != state.training || old.improvement != state.improvement {
        h.update_help();
    }
}

/// Both bars share the same hit region when only one is active.
pub(crate) fn help<H: PortraitHost + ?Sized>(h: &mut H) -> bool {
    let state = h.state();
    let research = if state.improvement && state.training {
        let (_, upper) = bar_rectangles(h.rect(), state);
        h.contains(upper) && h.building()
    } else {
        state.training && h.building()
    };
    if research {
        let Some(unit) = h.complex() else { return false };
        let technology = h.research(unit);
        let Some(node) = h.node(technology) else { return false };
        h.research_help(node);
        true
    } else if state.improvement {
        h.improvement_help();
        true
    } else {
        false
    }
}

/// Both mouse buttons cancel the hovered activity. Only buildings can
/// cancel research through the portrait.
pub(crate) fn mouse_down<H: PortraitHost + ?Sized>(h: &mut H) {
    if !h.alive() {
        return;
    }
    let Some(unit) = h.click_unit() else { return };
    let technology = h.research(unit);
    let improvement = h.improvement(unit);
    let action = match (technology != TECH_NONE, improvement) {
        (true, Some(improvement)) => {
            let state = h.state();
            let (_, upper) = bar_rectangles(h.rect(), state);
            if state.training && h.contains(upper) {
                if !h.building() {
                    return;
                }
                Cancellation::Research(technology)
            } else if state.improvement {
                Cancellation::Improvement(improvement)
            } else {
                return;
            }
        }
        (true, None) if h.building() => Cancellation::Research(technology),
        (false, Some(improvement)) => Cancellation::Improvement(improvement),
        _ => return,
    };
    h.cancel(unit, action);
}
