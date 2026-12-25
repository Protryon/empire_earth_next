//! The ordered route and clipped footprint are gameplay data. The renderer
//! mirrors them for drawing and for the legacy save's effect section.
use super::{EeAppStormFields, StormRoute};
use crate::app::{
    capture::Recording,
    capture_record::{tag, Payload},
};
use crate::astar::{request, world_view::storm_map};
use crate::ids::PathRequestId;
use crate::world::{
    environment::{StormArea, StormRect},
    game_hooks::GameWorld,
    WorldView,
};

/// What the game draws a storm with. The storm owns it, and the simulation only hands it on: a headless match has none.
pub trait StormVisual: std::fmt::Debug + Send + Sync {
    /// The storm moved, or got its first geometry.
    fn moved(&self, state: &StormState, world: &crate::World);
    fn set_intensity(&self, intensity: f32);
    /// The effect is told to end.
    fn end(&self);
    /// The storm is gone.
    fn release(&self, world: &mut crate::World);
}

/// Two storms never share a visual, so it equals only itself.
impl PartialEq for dyn StormVisual {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}
impl Eq for dyn StormVisual {}

#[derive(Debug, Default, Clone)]
pub struct StormState {
    pub fields: EeAppStormFields,
    /// Last tile first.
    pub path: Vec<[i32; 2]>,
    pub route: StormRoute,
    pub area: StormArea,
    pub request: Option<PathRequestId>,
    pub tiles: Vec<[i32; 2]>,
    pub center: [i32; 2],
    pub visual: Option<std::sync::Arc<dyn StormVisual>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct StormOutput {
    pub end_effect: bool,
    pub reset_color: bool,
    pub intensity: Option<f32>,
}

fn near([x, y]: [i32; 2], target: [i32; 2]) -> bool {
    let dx = x.wrapping_sub(target[0]);
    let dy = y.wrapping_sub(target[1]);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= 9
}

pub(super) fn later_in(world: &crate::World, time: u32, delay: f32) -> u32 {
    // A draw observer can change game speed before the deadline is set.
    let speed = match WorldView::from_world(world) {
        Some(view) => view.game_speed(),
        None => world.standalone_speed().expect("published or standalone storm clock"),
    };
    time.wrapping_add(ee_base::math::um::lrintf(speed * delay) as u32)
}

pub(crate) enum StormInput {
    Start,
    Clip { index: usize, at: [i32; 2] },
    Delay { delay: f32, moving: bool },
    Requested,
}

pub(crate) enum StormAction {
    Tile(usize),
    Draw { moved: bool },
    Request,
    Complete(StormOutput),
}

impl StormState {
    /// STRM records creation as phase zero and each tick as phase one,
    /// including a tick at time zero. Preserve the stored path's reverse order.
    pub fn capture(&self, recording: &Recording, tick: Option<u32>) {
        if !recording.active() {
            return;
        }
        let fields = &self.fields;
        let mut record = Payload::default();
        record.u32(u32::from(tick.is_some())).u32(tick.unwrap_or_default());
        record.i32(super::StormKind::saved(fields.kind)).i32(fields.state);
        record.f32(fields.target_intensity).f32(fields.intensity).f32(fields.step);
        record.u32(fields.next_move_time).u32(fields.end_time).u32(u32::from(fields.is_severe));
        for [x, y] in [self.route.start, self.route.goal] {
            record.i32(x).i32(y);
        }
        let bounds = self.area.bounds();
        record.i32(bounds.top).i32(bounds.left).i32(bounds.bottom).i32(bounds.right);
        record.u32(self.path.len() as u32);
        for &[x, y] in &self.path {
            record.i32(x).i32(y);
        }
        record.u32(u32::from(self.request.is_some()));
        record.i32(self.center[0]).i32(self.center[1]).u32(self.tiles.len() as u32);
        recording.commit(tag(b"STRM"), &record.0);
    }

    pub fn begin(&mut self, owner: &dyn GameWorld, tiles: Vec<[i32; 2]>, sim_world: &mut crate::World) {
        self.tiles = tiles;
        if let Some(&last) = self.tiles.last() {
            self.recenter(last);
        }
        self.request_route(owner, sim_world);
    }

    /// The legacy archive stores the center and tiles in the effect record,
    /// but the storm has its own saved bounds. Never recalculate them here.
    pub fn restore(&mut self, center: [i32; 2], tiles: &[[i32; 2]]) {
        self.center = center;
        self.tiles = tiles.to_vec();
        if self.fields.state == 2 {
            self.fields.state = 8;
        }
    }

    pub fn is_over(&self) -> bool {
        self.fields.state == 6
    }

    pub fn cancel(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        if let Some(request) = self.request {
            request::cancel_and_release(owner, request, sim_world);
            self.request = None;
        }
    }

    pub(crate) fn request_route(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        self.cancel(owner, sim_world);
        self.request = self.route.request(owner, self.fields.kind.into(), sim_world);
        self.fields.state = 2;
    }

    fn recenter(&mut self, origin: [i32; 2]) {
        let mut bounds = StormRect::at(origin);
        let mut sum = [0u32; 2];
        for &[x, y] in self.tiles.iter().rev() {
            sum[0] = sum[0].wrapping_add(x as u32);
            sum[1] = sum[1].wrapping_add(y as u32);
            bounds.left = bounds.left.min(x);
            bounds.top = bounds.top.min(y);
            bounds.right = bounds.right.max(x);
            bounds.bottom = bounds.bottom.max(y);
        }
        // Original signed wrapping sums were divided as unsigned values.
        self.center = sum.map(|x| (x as usize / self.tiles.len()) as i32);
        self.area.set(bounds);
    }

    /// Consume a request only in its routing phase. The new path is
    /// eligible for movement on the following weather tick.
    pub fn resolve_route(&mut self, world: &mut crate::World) {
        if self.fields.state != 2 {
            return;
        }
        let Some(request) = self.request else {
            self.fields.state = 3;
            return;
        };
        if let Some(mut path) = request::take_completed(world, request) {
            path.reverse();
            self.path = path;
            self.request = None;
            self.fields.state = 3;
        }
    }

    fn start_motion(&mut self) -> usize {
        let Some(&next) = self.path.last() else {
            return 0;
        };
        if near(self.center, next) {
            self.path.pop();
        }
        self.tiles.len()
    }

    pub(crate) fn candidate(&self, world: &crate::World, index: usize) -> [i32; 2] {
        use crate::units::uu_note::{tile_direction, tile_in_direction};
        let [x, y] = self.tiles[index];
        let [cx, cy] = self.center;
        let to = self.path.last().copied().unwrap_or(self.route.goal);
        let target = [to[0].wrapping_add(x.wrapping_sub(cx)), to[1].wrapping_add(y.wrapping_sub(cy))];
        let direction = tile_direction(world, [x, y], target);
        tile_in_direction(world, [x, y], direction, 1)
    }

    /// Each recorded tile pair can replace the published map. With no
    /// writer the remaining footprint clips against the same borrowed map.
    fn clip(&mut self, world: &crate::World, recording: &Recording, mut index: usize, mut at: [i32; 2]) -> StormAction {
        let map = storm_map(world);
        loop {
            if map.is_some_and(|m| m.tile(i64::from(at[0] as u32), i64::from(at[1] as u32)).is_some()) {
                self.tiles[index] = at;
            }
            if index == 0 {
                break;
            }
            index -= 1;
            if recording.active() {
                return StormAction::Tile(index);
            }
            at = self.candidate(world, index);
        }
        self.recenter(self.center);
        StormAction::Draw { moved: true }
    }

    /// The driver publishes the footprint and releases the world before
    /// drawing. The observer sees the motion but not the new deadline.
    pub(crate) fn draw_delay(&mut self, world: &mut crate::World) -> f32 {
        if self.fields.state == 4 {
            if world.draw() <= 0.4 {
                self.fields.state = 3;
            }
        } else if near(self.center, self.route.goal) {
            self.fields.state = 7;
            return world.draw() * (super::MAXIMUM_STAY - 15000.) + 15000.;
        } else if world.draw() <= 0.25 {
            self.fields.state = 4;
        }
        15000.
    }

    /// Request reissue, pause draws and recorded tile candidates do not
    /// need a world. Only clipping consults the map after the candidate.
    pub(crate) fn prepare_step(
        &mut self,
        world: &crate::World,
        time: u32,
        recording: &Recording,
    ) -> std::ops::ControlFlow<StormAction, StormInput> {
        use std::ops::ControlFlow::{Break, Continue};
        match self.fields.state {
            3 if self.fields.next_move_time <= time => {
                let Some(index) = self.start_motion().checked_sub(1) else {
                    return Break(StormAction::Draw { moved: false });
                };
                if recording.active() {
                    Break(StormAction::Tile(index))
                } else {
                    Continue(StormInput::Clip { index, at: self.candidate(world, index) })
                }
            }
            4 => Break(StormAction::Draw { moved: false }),
            8 => Break(StormAction::Request),
            _ => Continue(StormInput::Start),
        }
    }

    pub(crate) fn advance_in(
        &mut self,
        world: &mut crate::World,
        time: u32,
        recording: &Recording,
        input: StormInput,
    ) -> StormAction {
        let mut output = StormOutput::default();
        let mut intensity = 0.4;
        match input {
            StormInput::Clip { index, at } => return self.clip(world, recording, index, at),
            StormInput::Delay { delay, moving } => {
                self.fields.next_move_time = later_in(world, time, delay);
                if moving && self.tiles.len() < 45 {
                    self.fields.state = 5;
                }
            }
            StormInput::Requested => {}
            StormInput::Start => match self.fields.state {
                2 => self.resolve_route(world),
                3 if self.tiles.len() < 45 => self.fields.state = 5,
                5 => {
                    intensity = 0.;
                    self.fields.state = 6;
                }
                6 => {
                    intensity = 0.;
                    output.end_effect = true;
                }
                7 if self.fields.next_move_time <= time => self.fields.state = 5,
                _ => {}
            },
        }
        let fields = &mut self.fields;
        if fields.end_time <= time {
            output.reset_color = fields.kind.is_some_and(super::StormKind::is_rain);
            fields.state = 5;
        }
        super::set_target_intensity(fields, intensity);
        if fields.intensity < fields.target_intensity {
            super::grow(fields);
            output.intensity = Some(fields.intensity);
        } else if fields.intensity > fields.target_intensity {
            super::shrink(fields);
            output.intensity = Some(fields.intensity);
        }
        StormAction::Complete(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        capture::tests::recorded,
        storm::{new_fields, StormKind},
    };

    #[test]
    fn capture_keeps_legacy_field_order_and_distinguishes_the_first_tick_from_creation() {
        let mut storm = StormState {
            fields: EeAppStormFields {
                target_intensity: 0.25,
                intensity: 0.5,
                next_move_time: 123,
                ..new_fields(StormKind::Blizzard)
            },
            path: vec![[9, -10], [11, 12]],
            route: StormRoute { start: [1, -2], goal: [3, 4] },
            request: Some(PathRequestId::from_parts(0, 0x100)),
            tiles: vec![[3, 5]; 15],
            center: [13, 14],
            ..Default::default()
        };
        storm.area.set(StormRect { top: 5, left: 6, bottom: 7, right: 8 });
        let snapshot = storm.clone();
        storm.area.set(StormRect::default());
        let bytes = recorded(|recording| {
            snapshot.capture(recording, None);
            snapshot.capture(recording, Some(0));
            snapshot.capture(recording, Some(999));
        });
        let mut expected = Vec::new();
        for (phase, time) in [(0, 0), (1, 0), (1, 999)] {
            expected.extend_from_slice(b"STRM");
            let words: [u32; 28] = [
                108,
                phase,
                time,
                4,
                1,
                0.25f32.to_bits(),
                0.5f32.to_bits(),
                0.02f32.to_bits(),
                123,
                u32::MAX,
                1,
                1,
                (-2i32) as u32,
                3,
                4,
                5,
                6,
                7,
                8,
                2,
                9,
                (-10i32) as u32,
                11,
                12,
                1,
                13,
                14,
                15,
            ];
            expected.extend(words.into_iter().flat_map(u32::to_le_bytes));
        }
        assert_eq!(bytes, expected);
        assert_eq!(storm.area.bounds(), StormRect::default());
    }
}
