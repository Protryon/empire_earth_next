//! The minimap ping is drawn over the current texture so it can blink even when the GPU texture is unchanged.

use ee_iced::hud_widgets::MinimapFlare;
use iced_core::image::Handle;

#[cfg(not(any(test, target_os = "unknown")))]
use super::mailbox::mailbox;

/// The ping's two pictures, in the mailbox while the game's media are loaded, and which of them is next.
pub(super) struct Sprite {
    red: Handle,
    white: Handle,
    blink_white: bool,
}

impl Sprite {
    pub(super) fn from_skin() -> Option<Self> {
        let image = super::theme::texture("flare").ok()?;
        Self::new(ee_base::png::PngFrame {
            width: image.width,
            height: image.height,
            channels: 4,
            pixels: image.pixels,
        })
    }

    fn new(frame: ee_base::png::PngFrame) -> Option<Self> {
        let ee_base::png::PngFrame { width, height, channels, pixels } = frame;
        let count = (width as usize).checked_mul(height as usize)?;
        if count == 0 || !matches!(channels, 3 | 4) || pixels.len() != count.checked_mul(channels as usize)? {
            return None;
        }
        let mut rgba = if channels == 4 {
            pixels
        } else {
            pixels.as_chunks::<3>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect()
        };
        let white = Handle::from_rgba(width, height, rgba.clone());
        // The original blink alternates white and red modulation, retaining alpha.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[1] = 0;
            pixel[2] = 0;
        }
        Some(Self { red: Handle::from_rgba(width, height, rgba), white, blink_white: false })
    }

    pub(super) fn next(&mut self, point: Option<[f32; 2]>, [sx, sy]: [f32; 2]) -> Option<MinimapFlare> {
        let Some([x, y]) = point else {
            self.blink_white = false;
            return None;
        };
        let image = if self.blink_white { self.white.clone() } else { self.red.clone() };
        self.blink_white = !self.blink_white;
        // Flare.png is 16 logical pixels at 75% scale. Upscaled textures have the same footprint.
        let size = 16.0 * 0.75;
        let bounds = [(x - size * 0.5) * sx, (y - size * 0.5) * sy, size * sx, size * sy];
        Some(MinimapFlare { image, bounds })
    }
}

#[cfg(not(any(test, target_os = "unknown")))]
pub(crate) fn load(library: &ee_render::renderer::textures::TextureLibrary) {
    use ee_render::renderer::texture_blocks::TextureFile;
    // the texture pack's flare while the pack is on (drawn at the same 16 logical pixels: only sharper)
    let sprite = crate::gamecpp::preferences::pack_texture_png("textures\\Flare")
        .or_else(|| library.picture("textures\\Flare").map(TextureFile::into_png))
        .and_then(|texture| texture.frames.into_iter().next())
        .and_then(Sprite::new);
    mailbox(|m| m.minimap_flare = sprite);
}

#[cfg(not(any(test, target_os = "unknown")))]
pub(crate) fn unload() {
    mailbox(|m| m.minimap_flare = None);
}

#[cfg(not(any(test, target_os = "unknown")))]
pub(crate) fn current(point: Option<[f32; 2]>, w: u32, h: u32, rect_w: f32, rect_h: f32) -> Option<MinimapFlare> {
    let scale = crate::hud::mini_map::fractional_scale(w, h, rect_w, rect_h);
    mailbox(|m| m.minimap_flare.as_mut()?.next(point, scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::png::PngFrame;

    #[test]
    fn ping_blinks_over_the_same_map_and_resets_when_hidden() {
        let mut sprite =
            Sprite::new(PngFrame { width: 1, height: 1, channels: 4, pixels: vec![200, 100, 40, 88] }).unwrap();
        let scale = [1.0 / 128.0; 2];
        let center = Some([64.0, 64.0]);
        let first = sprite.next(center, scale).unwrap();
        assert_eq!(first.image, sprite.red);
        assert_eq!(first.bounds, [58.0 / 128.0, 58.0 / 128.0, 12.0 / 128.0, 12.0 / 128.0]);
        let second = sprite.next(center, scale).unwrap();
        assert_eq!(second.image, sprite.white);
        let Handle::Rgba { pixels: red, .. } = &first.image else { panic!("expected red RGBA sprite") };
        let Handle::Rgba { pixels: white, .. } = &second.image else { panic!("expected white RGBA sprite") };
        assert_eq!(&red[..], &[200, 0, 0, 88]);
        assert_eq!(&white[..], &[200, 100, 40, 88]);
        assert_eq!(first.bounds, second.bounds);
        assert_eq!(sprite.next(center, scale), Some(first.clone()));
        assert!(sprite.next(None, scale).is_none());
        assert_eq!(sprite.next(center, scale), Some(first));
    }

    #[test]
    fn ping_near_an_edge_keeps_its_center_for_clipping() {
        let mut sprite =
            Sprite::new(PngFrame { width: 64, height: 64, channels: 3, pixels: vec![255; 64 * 64 * 3] }).unwrap();
        let flare = sprite.next(Some([0.0, 128.0]), [1.0 / 128.0; 2]).unwrap();
        assert_eq!(flare.bounds, [-6.0 / 128.0, 122.0 / 128.0, 12.0 / 128.0, 12.0 / 128.0]);
    }
}
