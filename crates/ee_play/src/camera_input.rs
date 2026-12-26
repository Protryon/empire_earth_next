//! Both window hosts send physical key edges and pointer deltas. Movement,
//! priority over command keys and application of preferences live here.
use crate::camera::Point;
use crate::game::{Game, Modifiers};

#[derive(Clone, Copy)]
pub struct Settings {
    pub wasd: bool,
    pub side_scroll: f32,
    pub grab_scroll: f32,
    pub sensitivity: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { wasd: false, side_scroll: 2., grab_scroll: 0.2, sensitivity: 0.3125 }
    }
}

#[derive(Default)]
pub struct Controls {
    pub settings: Settings,
    held: Held,
}

#[derive(Default)]
struct Held {
    arrows: [bool; 4],
    alternate: [bool; 6],
    zoom_in: bool,
    zoom_out: bool,
    grave: i8,
}

impl Controls {
    pub fn clear(&mut self) {
        self.held = Held::default();
    }

    /// Never lose a release to a modifier pressed after the key.
    pub fn key(&mut self, code: &str, mods: Modifiers, alt: bool, released: bool) -> bool {
        if !released && (mods.ctrl || alt) {
            return false;
        }
        let down = !released;
        let h = &mut self.held;
        if let Some(index) = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].iter().position(|&k| k == code) {
            h.arrows[index] = down;
        } else if let Some(index) = ["KeyA", "KeyD", "KeyW", "KeyS", "KeyQ", "KeyE"].iter().position(|&k| k == code) {
            if !self.settings.wasd {
                return false;
            }
            h.alternate[index] = down;
        } else {
            match code {
                "BracketLeft" => h.zoom_out = down,
                "BracketRight" => h.zoom_in = down,
                "Backquote" => {
                    h.grave = if released {
                        0
                    } else if mods.shift {
                        -1
                    } else {
                        1
                    }
                }
                _ => return false,
            }
        }
        true
    }
}

impl Game {
    pub fn move_camera(&mut self, elapsed: f32) {
        let elapsed = elapsed.clamp(0., 0.1);
        let input = &self.camera_input;
        let h = &input.held;
        let direction = |positive: bool, negative: bool| f32::from(i8::from(positive) - i8::from(negative));
        let held = |i: usize| h.arrows[i] || h.alternate[i];
        let x = direction(held(1), held(0));
        let y = direction(held(3), held(2));
        let turn = direction(h.alternate[4] || h.grave > 0, h.alternate[5] || h.grave < 0);
        let zoom = direction(h.zoom_in, h.zoom_out);
        let speed = 325. * elapsed * input.settings.side_scroll;
        if x != 0. || y != 0. {
            self.pan_camera([x * speed, y * speed]);
        }
        if turn != 0. {
            self.camera.turn(turn * elapsed * 1.6);
            self.dirty = true;
        }
        if zoom != 0. {
            self.camera.wheel(&self.terrain, self.camera.size.map(|v| v * 0.5), zoom * elapsed * 6.);
            self.dirty = true;
        }
    }

    pub fn pan_camera(&mut self, delta: Point) {
        self.follow = None;
        self.camera.pan(&self.terrain, delta[0], delta[1]);
        self.dirty = true;
    }

    pub fn grab_camera(&mut self, delta: Point) {
        let gain = self.camera_input.settings.grab_scroll / 0.2;
        self.pan_camera(delta.map(|d| d * gain));
    }

    pub fn wheel_camera(&mut self, at: Point, steps: f32, shift: bool) {
        if shift {
            self.camera.turn(steps * 0.15);
        } else {
            self.camera.wheel(&self.terrain, at, steps * self.camera_input.settings.sensitivity / 0.3125);
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_web_api::Terrain;

    #[test]
    fn releasing_a_modifier_or_hiding_the_game_never_leaves_the_camera_held() {
        let mut g = Game::new(Default::default());
        g.terrain = Terrain { side: 32, height: vec![0.; 1024], ground: vec![0; 1024] };
        g.camera.jump(&g.terrain, [16., 16.]);
        let plain = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..plain };
        assert!(!g.camera_input.key("KeyA", plain, false, false));
        g.camera_input.settings.wasd = true;
        assert!(!g.camera_input.key("KeyA", ctrl, false, false));
        assert!(g.camera_input.key("KeyA", plain, false, false));
        assert!(g.camera_input.key("ArrowRight", plain, false, false));
        let start = g.camera.focus;
        g.move_camera(0.05);
        assert_eq!(g.camera.focus, start);
        assert!(g.camera_input.key("KeyA", ctrl, false, true));
        g.move_camera(0.05);
        assert_ne!(g.camera.focus, start);
        let now = g.camera.focus;
        g.camera_input.clear();
        g.move_camera(0.05);
        assert_eq!(g.camera.focus, now);
    }
}
