//! Energy wall post geometry and periodic neighbor scans. The caller
//! answers one tile at a time in post order with a friendly piece height.

use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;

/// The segment ends around a post (`sEnergyWallOffsetX/Y`, `sEnergyWallTileX/Y`: 1..4 around the first post, 5..8
/// around a gate's second).
const OFFSET_X: [i32; 9] = [0, -1, -1, 0, 1, -1, -1, 0, 1];
const OFFSET_Y: [i32; 9] = [0, 0, -1, -1, -1, 0, -1, -1, -1];
/// ms between two searches for the segments.
const SEGMENT_TIME: i32 = 500;

/// `EEE3DEnergyWall`'s state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnergyWall {
    /// `mPoints`: slots 0 and 9 the posts, slots 1–4 and 5–8 the segment ends (saved)
    pub points: [Ge3DPoint; 10],
    /// `mSegments`: bit i, segment i is drawn (saved)
    pub segments: u32,
    /// `mTimer`: ms to the next search (saved)
    pub timer: i32,
    /// `mPlaced` (saved)
    pub placed: bool,
    /// `mGate`: two posts (saved)
    pub gate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    index: usize,
    pub tile: [i32; 2],
}

impl EnergyWall {
    pub fn place_posts(&mut self, position: Ge3DPoint, posts: Option<(Ge3DPoint, Ge3DPoint)>, height: f32) {
        self.gate = posts.is_some();
        let first = if let Some((first, second)) = posts {
            self.points[9] = Ge3DPoint { z: height + second.z, ..second };
            first
        } else {
            position
        };
        self.points[0] = Ge3DPoint { z: height + first.z, ..first };
        self.place();
    }

    pub fn place(&mut self) {
        for i in self.indices() {
            let post = self.points[if i < 5 { 0 } else { 9 }];
            self.points[i].x = post.x + OFFSET_X[i] as f32;
            self.points[i].y = post.y + OFFSET_Y[i] as f32;
        }
        self.timer = 0;
        self.segments = 0;
        self.placed = true;
    }

    fn indices(&self) -> std::ops::Range<usize> {
        1..if self.gate { 9 } else { 5 }
    }

    /// Reset the previous mask before the first query. Invalid neighbors
    /// leave their saved height intact while the mask suppresses drawing.
    pub fn search(&mut self) -> impl Iterator<Item = Segment> + use<> {
        self.segments = 0;
        let posts = [self.points[0], self.points[9]];
        self.indices().map(move |index| {
            let p = posts[usize::from(index >= 5)];
            let x = um::floor(p.x).wrapping_add(OFFSET_X[index]);
            let y = um::floor(p.y).wrapping_add(OFFSET_Y[index]);
            Segment { index, tile: [x, y] }
        })
    }

    pub fn connect(&mut self, segment: Segment, height: f32, z: f32) {
        self.segments |= 1 << segment.index;
        self.points[segment.index].z = height + z;
    }

    pub fn scan_due(&mut self, tick_time: f32) -> bool {
        self.timer = self.timer.wrapping_sub(tick_time as i32);
        if self.timer > 0 {
            return false;
        }
        self.timer = SEGMENT_TIME;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_scans_both_posts_and_invalidates_only_the_mask() {
        let mut wall = EnergyWall::default();
        let p = Ge3DPoint { x: 1.5, y: 1.5, z: 1.0 };
        wall.place_posts(p, Some((p, Ge3DPoint { x: 4.5, ..p })), 0.5);
        assert!(wall.scan_due(10.0));
        let mut visited = Vec::new();
        for segment in wall.search() {
            visited.push(segment.tile);
            if segment.tile == [3, 1] {
                wall.connect(segment, 0.5, 2.0);
            }
        }
        assert_eq!(visited, [[0, 1], [0, 0], [1, 0], [2, 0], [3, 1], [3, 0], [4, 0], [5, 0]]);
        assert_eq!(wall.segments, 1 << 5);
        assert_eq!(wall.points[5].z, 2.5);
        assert!(!wall.scan_due(499.9));
        assert!(wall.scan_due(1.0));
        assert_eq!(wall.search().count(), 8);
        assert_eq!(wall.segments, 0);
        assert_eq!(wall.points[5].z, 2.5);
    }
}
