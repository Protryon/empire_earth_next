//! Transport the desktop map texture and its projection with the HUD.
//! The camera can move between updates and never needs a simulation turn.
use super::super::MinimapSnapshot;
use ee_hud::minimap::{apply, outline};
use ee_play::game::{Game, Modifiers};
use serde::{Deserialize, Serialize};

const SIDE: usize = 128;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Image {
    pub map_to_pixel: [f32; 6],
    pub pixel_to_map: [f32; 6],
    pub bounds: [f32; 4],
    // Lower 24 bits are RGB. A run of n opaque pixels stores n-1 in
    // the high byte. Unexplored territory normally fills most of the map.
    pub runs: Vec<u32>,
}

impl Image {
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn pack(rgba: &[u8]) -> Vec<u32> {
        let mut runs: Vec<u32> = Vec::new();
        for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
            let rgb = u32::from_le_bytes([r, g, b, 0]);
            match runs.last_mut() {
                Some(run) if *run & 0x00ff_ffff == rgb && *run >> 24 < 255 => *run += 1 << 24,
                _ => runs.push(rgb),
            }
        }
        runs
    }
    fn unpack(&self) -> Option<Vec<u8>> {
        let mut rgba = Vec::with_capacity(4 * SIDE * SIDE);
        for &run in &self.runs {
            let [r, g, b, n] = run.to_le_bytes();
            if rgba.len() + 4 * (usize::from(n) + 1) > 4 * SIDE * SIDE {
                return None;
            }
            for _ in 0..=n {
                rgba.extend([r, g, b, 255]);
            }
        }
        (rgba.len() == 4 * SIDE * SIDE).then_some(rgba)
    }
}

#[derive(Default)]
pub(super) struct Map {
    projection: Image,
    texture: MinimapSnapshot,
}

impl Map {
    pub(super) fn replace(&mut self, mut image: Image) {
        let Some(pixels) = image.unpack() else { return };
        image.runs = Vec::new();
        self.projection = image;
        self.texture = MinimapSnapshot::from_gpu_readback(SIDE as u32, SIDE as u32, pixels, [[0.; 4]; 4], false);
    }
    pub(super) fn snapshot(
        &self,
        game: &Game,
        sprite: Option<&mut crate::iced_ui::minimap_flare::Sprite>,
    ) -> MinimapSnapshot {
        let mut frame = self.texture.clone();
        let [w, h] = game.camera.size;
        let corners = [[0., 0.], [w, 0.], [0., h], [w, h]]
            .map(|p| apply(&self.projection.map_to_pixel, game.camera.pick(&game.terrain, p)));
        let scale = [1. / SIDE as f32; 2];
        frame.camera_lines = outline(corners, scale);
        let point = game.flare().map(|tile| apply(&self.projection.map_to_pixel, tile));
        frame.flare = sprite.and_then(|blink| blink.next(point, scale));
        frame
    }
    pub(super) fn target(&self, game: &mut Game, event: ee_iced::MinimapEvent) {
        let [left, top, right, bottom] = self.projection.bounds;
        if !(left < right && top < bottom && event.u.is_finite() && event.v.is_finite()) {
            return;
        }
        let pixel = [(event.u * SIDE as f32).clamp(left, right), (event.v * SIDE as f32).clamp(top, bottom)];
        let point = apply(&self.projection.pixel_to_map, pixel);
        if game.intent == "flare" {
            game.send_flare(point)
        } else if event.button == ee_iced::hud_widgets::MinimapButton::Right {
            game.context(point, None, Modifiers { shift: event.shift, ctrl: event.ctrl })
        } else {
            game.follow = None;
            game.camera.jump(&game.terrain, point);
            game.dirty = true;
        }
    }
}

#[test]
fn runs_preserve_every_opaque_pixel_and_bound_the_output() {
    let mut bytes = [0, 0, 0, 255].repeat(SIDE * SIDE);
    for (i, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().skip(255).take(500).enumerate() {
        pixel[1] = i as u8;
    }
    let mut image = Image { runs: Image::pack(&bytes), ..Default::default() };
    assert_eq!(image.unpack().unwrap(), bytes);
    image.runs.push(u32::MAX);
    assert!(image.unpack().is_none());
    image.runs.clear();
    assert!(image.unpack().is_none());
}
