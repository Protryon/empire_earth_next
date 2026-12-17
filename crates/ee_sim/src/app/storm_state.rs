//! The ordered route and clipped footprint are gameplay data. The renderer
//! mirrors them for drawing and for the legacy save's effect section.
use super::{EeAppStormFields, StormRoute};
use crate::app::{
    capture::Recording,
    capture_record::{tag, Payload},
};
use crate::astar::{request, world_view::published_map};
use crate::world::{
    environment::{StormArea, StormRect},
    game_hooks::GameWorld,
    WorldView,
};
use ee_base::random::RandomStream;

#[derive(Debug, Default, Clone)]
pub struct StormState {
    pub fields: EeAppStormFields,
    /// Last tile first.
    pub path: Vec<[i32; 2]>,
    pub route: StormRoute,
    pub area: StormArea,
    pub request: u64,
    pub tiles: Vec<[i32; 2]>,
    pub center: [i32; 2],
}

#[derive(Debug, Default)]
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

pub(super) fn later(owner: &dyn GameWorld, time: u32, delay: f32) -> u32 {
    // A draw observer can change game speed before the deadline is set.
    let speed = owner.inspect(|world| match WorldView::from_world(world) {
        Some(view) => view.game_speed(),
        None => world.shared.clock.standalone_speed().expect("published or standalone storm clock"),
    });
    time.wrapping_add(ee_base::math::um::lrintf(speed * delay) as u32)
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
        record.i32(fields.mType).i32(fields.mState);
        record.f32(fields.mTargetIntensity).f32(fields.mIntensity).f32(fields.mStep);
        record.u32(fields.mNextMoveTime).u32(fields.mEndTime).u32(u32::from(fields.mIsSevere));
        for [x, y] in [self.route.start, self.route.goal] {
            record.i32(x).i32(y);
        }
        let bounds = self.area.bounds();
        record.i32(bounds.top).i32(bounds.left).i32(bounds.bottom).i32(bounds.right);
        record.u32(self.path.len() as u32);
        for &[x, y] in &self.path {
            record.i32(x).i32(y);
        }
        record.u32(u32::from(self.request != 0));
        record.i32(self.center[0]).i32(self.center[1]).u32(self.tiles.len() as u32);
        recording.commit(tag(b"STRM"), &record.0);
    }

    pub fn begin(&mut self, owner: &dyn GameWorld, tiles: Vec<[i32; 2]>) {
        self.tiles = tiles;
        if let Some(&last) = self.tiles.last() {
            self.recenter(last);
        }
        self.request_route(owner);
    }

    /// The legacy archive stores the center and tiles in the effect record,
    /// but the storm has its own saved bounds. Never recalculate them here.
    pub fn restore(&mut self, center: [i32; 2], tiles: &[[i32; 2]]) {
        self.center = center;
        self.tiles = tiles.to_vec();
        if self.fields.mState == 2 {
            self.fields.mState = 8;
        }
    }

    pub fn is_over(&self) -> bool {
        self.fields.mState == 6
    }

    pub fn cancel(&mut self, owner: &dyn GameWorld) {
        if self.request != 0 {
            request::cancel_and_release(owner, self.request);
            self.request = 0;
        }
    }

    fn request_route(&mut self, owner: &dyn GameWorld) {
        self.cancel(owner);
        self.request = self.route.request(owner, self.fields.mType.into());
        self.fields.mState = 2;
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

    /// Publish this move before the stay or pause draw. The old center
    /// contributes to the new bounds even when every tile has left it.
    pub fn move_due(&mut self, owner: &dyn GameWorld, time: u32, recording: &Recording) -> bool {
        if self.fields.mState != 3 || self.fields.mNextMoveTime > time {
            return false;
        }
        let Some(&next) = self.path.last() else { return false };
        if near(self.center, next) {
            self.path.pop();
        }
        if self.tiles.is_empty() {
            return false;
        }
        let to = self.path.last().copied().unwrap_or(self.route.goal);
        let [cx, cy] = self.center;
        // Preserve reverse UUTL order. Release the world for each pair of
        // capture writes, then test against the currently published map.
        let step = |[x, y]: [i32; 2]| {
            use crate::units::uu_note::{tile_direction, tile_in_direction};
            let target = (to[0].wrapping_add(x.wrapping_sub(cx)), to[1].wrapping_add(y.wrapping_sub(cy)));
            let direction = tile_direction(recording, (x, y), target);
            tile_in_direction(recording, x, y, direction, 1)
        };
        let mut tiles = self.tiles.iter_mut().rev();
        while let Some(tile) = tiles.next() {
            let candidate = step(*tile);
            owner.inspect(|world| {
                // The editor may stage another map before publishing it.
                // An empty published slot must never select that staged map.
                let map = if WorldView::from_world(world).is_none() && world.shared.clock.standalone_speed().is_some() {
                    Some(world.map().expect("standalone storm movement requires an installed map"))
                } else {
                    published_map(world)
                };
                let clip = |tile: &mut [i32; 2], at: [i32; 2]| {
                    if map.is_some_and(|m| m.tile(i64::from(at[0] as u32), i64::from(at[1] as u32)).is_some()) {
                        *tile = at;
                    }
                };
                clip(tile, candidate);
                if !recording.active() {
                    for tile in tiles.by_ref() {
                        let at = step(*tile);
                        clip(tile, at);
                    }
                }
            });
        }
        self.recenter([cx, cy]);
        true
    }

    /// Finish the weather tick after publishing any due movement.
    pub fn finish(&mut self, owner: &dyn GameWorld, time: u32, random: &RandomStream) -> StormOutput {
        let mut output = StormOutput::default();
        // The simulation's fixed hour is 10.
        let mut intensity = 0.4;
        match self.fields.mState {
            2 => {
                if self.request == 0 {
                    self.fields.mState = 3;
                } else if let Some(mut path) = owner.update(|world| request::take_completed(world, self.request)) {
                    path.reverse();
                    self.path = path;
                    self.request = 0;
                    self.fields.mState = 3;
                }
            }
            3 => {
                if self.fields.mNextMoveTime <= time {
                    let delay = if near(self.center, self.route.goal) {
                        self.fields.mState = 7;
                        random.generate() * (super::MAXIMUM_STAY - 15000.) + 15000.
                    } else {
                        if random.generate() <= 0.25 {
                            self.fields.mState = 4;
                        }
                        15000.
                    };
                    self.fields.mNextMoveTime = later(owner, time, delay);
                }
                if self.tiles.len() < 45 {
                    self.fields.mState = 5;
                }
            }
            4 => {
                if random.generate() <= 0.4 {
                    self.fields.mState = 3;
                }
                self.fields.mNextMoveTime = later(owner, time, 15000.);
            }
            5 => {
                intensity = 0.;
                self.fields.mState = 6;
            }
            6 => {
                intensity = 0.;
                output.end_effect = true;
            }
            7 if self.fields.mNextMoveTime <= time => self.fields.mState = 5,
            8 => self.request_route(owner),
            _ => {}
        }
        let fields = &mut self.fields;
        if fields.mEndTime <= time {
            output.reset_color = super::is_rain(fields.mType);
            fields.mState = 5;
        }
        super::set_target_intensity(fields, intensity);
        if fields.mIntensity < fields.mTargetIntensity {
            super::grow(fields);
            output.intensity = Some(fields.mIntensity);
        } else if fields.mIntensity > fields.mTargetIntensity {
            super::shrink(fields);
            output.intensity = Some(fields.mIntensity);
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        capture::tests::recorded,
        storm::{new_fields, STORM_BLIZZARD},
    };

    #[test]
    fn capture_keeps_legacy_field_order_and_distinguishes_the_first_tick_from_creation() {
        let mut storm = StormState {
            fields: EeAppStormFields {
                mTargetIntensity: 0.25,
                mIntensity: 0.5,
                mNextMoveTime: 123,
                ..new_fields(STORM_BLIZZARD)
            },
            path: vec![[9, -10], [11, 12]],
            route: StormRoute { start: [1, -2], goal: [3, 4] },
            request: 1u64 << 40,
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
