//! The terrain mesh's water animation: `SetGlobalWaterState`'s texture grid and `UpdateWaterAnimation`'s step
//! (`GETerrainMesh.cpp`). Drawing only: the simulation never reads them.

use ee_base::math::um::lrintf;

/// The side of `SetGlobalWaterState`'s water texture grid.
pub const WATER_GRID: usize = 33;

/// `SetGlobalWaterState`'s 33 x 33 grid of water texture indices over `texture_count` textures: a fresh `URandom`
/// (seed 1) draws one in 0..texture_count per cell, `UMFloatToLong` of `Generate() * count`, the count itself clamped
/// to the last.
pub fn water_texture_indices(texture_count: i32) -> Vec<Vec<u32>> {
    let mut random = ee_base::random::URandom::new(0);
    let last = texture_count.wrapping_sub(1);
    let mut grid = vec![vec![0u32; WATER_GRID]; WATER_GRID];
    for row in grid.iter_mut() {
        for cell in row.iter_mut() {
            let mut index = lrintf(random.generate() * (last.wrapping_add(1)) as f32) as i32;
            if index == last.wrapping_add(1) {
                index = last;
            }
            *cell = index as u32;
        }
    }
    grid
}

/// The period and frame are local to each map. Only the time of the last
/// step lives in the shared scene clock.
#[derive(Debug)]
pub(super) struct WaterAnimation {
    pub period: u32,
    pub frame: u32,
}

impl WaterAnimation {
    /// Keep the fraction of a period for the next update, even across
    /// clock wrap. A missing set or a zero period leaves both clocks alone.
    pub fn advance(&mut self, clock: &mut super::terrain_state::WaterClock, now: u32, frames: u32) -> Option<u32> {
        use super::terrain_state::WaterClock;
        let (last, from) = match *clock {
            WaterClock::At(last) => (last, self.frame),
            WaterClock::Restarted => (0, 0),
        };
        let steps = now.wrapping_sub(last).checked_div(self.period)?;
        if steps == 0 {
            return None;
        }
        self.frame = from.wrapping_add(steps).checked_rem(frames)?;
        *clock = WaterClock::At(last.wrapping_add(steps * self.period));
        Some(self.frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_water_grid_draws_from_a_fresh_generator_in_range() {
        let g = water_texture_indices(6);
        assert_eq!(g.len(), WATER_GRID);
        assert!(g.iter().all(|r| r.len() == WATER_GRID && r.iter().all(|&i| i < 6)));
        // URandom(1): the first draw is 0x343fd + 0x269ec3 over 2^31; its index at 6 textures
        let mut r = ee_base::random::URandom::new(1);
        let first = lrintf(r.generate() * 6.0) as u32;
        assert_eq!(g[0][0], first);
        assert_eq!(water_texture_indices(6), g); // the same every time
        assert!(water_texture_indices(1).iter().all(|r| r.iter().all(|&i| i == 0)));
    }

    #[test]
    fn the_water_animation_advances_by_whole_periods() {
        use super::super::terrain_state::WaterClock;
        let mut state = WaterAnimation { period: 80, frame: 0 };
        let mut clock = WaterClock::At(50);
        assert_eq!(state.advance(&mut clock, 100, 4), None);
        assert_eq!(clock, WaterClock::At(50));
        assert_eq!(state.advance(&mut clock, 130, 4), Some(1));
        assert_eq!(clock, WaterClock::At(130));
        state.frame = 3;
        clock = WaterClock::At(50);
        assert_eq!(state.advance(&mut clock, 300, 4), Some(2));
        assert_eq!(clock, WaterClock::At(290));
        clock = WaterClock::At(0xffff_fff0);
        assert_eq!(state.advance(&mut clock, 10, 4), None);
        assert_eq!(state.advance(&mut clock, 65, 4), Some(3));
        assert_eq!(clock, WaterClock::At(64));
    }
}
