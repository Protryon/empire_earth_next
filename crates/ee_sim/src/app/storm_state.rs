//! The ordered route and clipped footprint are gameplay data. The renderer
//! mirrors them for drawing and for the legacy save's effect section.
use super::{EeAppStormFields, StormRoute};
use crate::app::capture::Recording;
use crate::astar::{request, world_view::published_map};
use crate::world::{
    environment::{StormArea, StormRect},
    game_hooks::GameWorld,
    WorldView,
};
use ee_base::random::RandomStream;

#[derive(Default)]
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

#[derive(Default)]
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
    let speed = owner.inspect(|w| WorldView::from_world(w).expect("published storm clock").game_speed());
    time.wrapping_add(ee_base::math::um::lrintf(speed * delay) as u32)
}

impl StormState {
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
                let map = published_map(world);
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
