//! Orthographic projection and its inverse. All input and HUD coordinates use CSS pixels.
use ee_web_api::Terrain;
use std::f32::consts::FRAC_PI_4;

pub type Point = [f32; 2];
pub type World = [f32; 3];
const SIN: f32 = 0.59;
const COS: f32 = 0.8074;

pub fn index(terrain: &Terrain, x: i32, y: i32) -> Option<usize> {
    let side = terrain.side as i32;
    if x < 0 || y < 0 || x >= side || y >= side {
        return None;
    }
    let i = (y * side + x) as usize;
    (terrain.ground.get(i).copied().unwrap_or(-1) >= 0).then_some(i)
}

pub fn height(terrain: &Terrain, p: Point) -> f32 {
    let x = p[0] - 0.5;
    let y = p[1] - 0.5;
    let ax = x.floor() as i32;
    let ay = y.floor() as i32;
    let dx = x - x.floor();
    let dy = y - y.floor();
    let z = |a, b| index(terrain, a, b).map_or(0., |i| terrain.height[i].max(-0.08));
    let mix = |a: f32, b: f32, f: f32| a + (b - a) * f;
    mix(mix(z(ax, ay), z(ax + 1, ay), dx), mix(z(ax, ay + 1), z(ax + 1, ay + 1), dx), dy)
}

pub struct Camera {
    pub size: Point,
    pub focus: World,
    pub zoom: f32,
    min_zoom: f32,
    pub angle: f32,
    sin: f32,
    cos: f32,
}

impl Default for Camera {
    fn default() -> Self {
        let angle = FRAC_PI_4;
        let (sin, cos) = angle.sin_cos();
        Self { size: [1024., 600.], focus: [0.; 3], zoom: 82., min_zoom: 22., angle, sin, cos }
    }
}

impl Camera {
    /// Scale the original field of view. Projection uses pixels per tile,
    /// so twice the visible distance is half as many pixels per tile.
    pub fn maximum_zoom_out(&mut self, percent: u32) {
        self.min_zoom = 44. * 100. / percent.clamp(100, 300) as f32;
        self.set_zoom(self.zoom);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(self.min_zoom, 210.);
    }

    pub fn turn(&mut self, radians: f32) {
        self.angle += radians;
        (self.sin, self.cos) = self.angle.sin_cos();
    }

    pub fn project(&self, [x, y, z]: World) -> World {
        let dx = x - self.focus[0];
        let dy = y - self.focus[1];
        let dz = z - self.focus[2];
        let along = dx * self.sin + dy * self.cos;
        [
            self.size[0] * 0.5 + (dx * self.cos - dy * self.sin) * self.zoom,
            self.size[1] * 0.5 + (along * SIN - dz * COS) * self.zoom,
            0.5 - (along * COS + dz * SIN) * 0.002,
        ]
    }

    pub fn clip(&self, [x, y, z]: World) -> World {
        [x * 2. / self.size[0] - 1., 1. - y * 2. / self.size[1], z]
    }

    fn inverse(&self, dx: f32, dy: f32) -> Point {
        [dx * self.cos + dy * self.sin, -dx * self.sin + dy * self.cos]
    }

    pub fn pick(&self, terrain: &Terrain, [x, y]: Point) -> Point {
        let dx = (x - self.size[0] * 0.5) / self.zoom;
        let dy = (y - self.size[1] * 0.5) / self.zoom;
        let mut at = [0.; 2];
        let mut z = self.focus[2];
        for _ in 0..5 {
            let delta = self.inverse(dx, (dy + (z - self.focus[2]) * COS) / SIN);
            at = [self.focus[0] + delta[0], self.focus[1] + delta[1]];
            let next = height(terrain, at);
            if (z - next).abs() < 0.001 {
                break;
            }
            z = next;
        }
        at
    }

    pub fn jump(&mut self, terrain: &Terrain, p: Point) {
        let bound = terrain.side as f32;
        if bound < 1. {
            return;
        }
        let mut at = p.map(|v| v.clamp(0., bound - 0.001));
        // Clip scrolling to the playable diamond, including its shoreline.
        if index(terrain, at[0] as i32, at[1] as i32).is_none() {
            let mut center = [bound * 0.5; 2];
            for _ in 0..10 {
                let test = [0.5 * (at[0] + center[0]), 0.5 * (at[1] + center[1])];
                if index(terrain, test[0] as i32, test[1] as i32).is_some() {
                    center = test
                } else {
                    at = test
                }
            }
            at = center;
        }
        self.focus = [at[0], at[1], height(terrain, at)];
    }

    pub fn pan(&mut self, terrain: &Terrain, dx: f32, dy: f32) {
        let delta = self.inverse(dx / self.zoom, dy / (self.zoom * SIN));
        self.jump(terrain, [self.focus[0] + delta[0], self.focus[1] + delta[1]]);
    }

    pub fn wheel(&mut self, terrain: &Terrain, p: Point, steps: f32) {
        let before = self.pick(terrain, p);
        self.set_zoom(self.zoom * (steps * 0.16).exp());
        let after = self.pick(terrain, p);
        self.jump(terrain, [self.focus[0] + before[0] - after[0], self.focus[1] + before[1] - after[1]]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_out_preference_limits_wheel_and_restored_zoom() {
        let terrain = Terrain { side: 32, ground: vec![0; 1024], height: vec![0.; 1024] };
        let mut c = Camera::default();
        for percent in [100, 200, 300] {
            c.maximum_zoom_out(percent);
            c.wheel(&terrain, [512., 300.], -100.);
            assert_eq!(c.zoom, 4400. / percent as f32);
            c.wheel(&terrain, [512., 300.], 100.);
            assert_eq!(c.zoom, 210.);
            c.set_zoom(1.);
            assert_eq!(c.zoom, 4400. / percent as f32);
        }
        c.maximum_zoom_out(100);
        assert_eq!(c.zoom, 44.);
    }

    #[test]
    fn pointer_stays_on_the_same_tile_through_zoom_and_rotation() {
        let terrain = Terrain { side: 32, ground: vec![0; 1024], height: vec![0.25; 1024] };
        let mut c = Camera::default();
        c.jump(&terrain, [15., 18.]);
        for _ in 0..8 {
            c.turn(FRAC_PI_4);
            let [x, y, _] = c.project([14., 19., 0.25]);
            c.wheel(&terrain, [x, y], 1.);
            let [a, b] = c.pick(&terrain, [x, y]);
            assert!((a - 14.).abs() < 0.001 && (b - 19.).abs() < 0.001);
        }
    }
}
