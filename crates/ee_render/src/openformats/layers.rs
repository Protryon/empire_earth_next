//! A mod's texture layers laid on a texture (docs/MODS.md "Texture layers"). A layer's picture covers the texture as
//! far as its alpha says, or its grey where it has none, and each mode changes the covered texels in its own way. The
//! modes are OpenEE64's. The texture's alpha stays: with it the player's colour and the holes.

use ee_base::png::{PngFrame, PngTexture};
use ee_data::traits::LayerMode;

/// A layer and its pictures, one for each frame of the texture; a frame without one is left as it is.
pub struct Layer {
    pub mode: LayerMode,
    pub color: Option<[u8; 3]>,
    pub frames: Vec<Option<PngFrame>>,
}

type Rgb = [f64; 3];

fn lightness(c: Rgb) -> f64 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn rgb(texel: &[u8]) -> Rgb {
    [texel[0], texel[1], texel[2]].map(f64::from)
}

/// How far a layer covers one texel, 0 to 1, and its own colour there.
#[derive(Clone, Copy, Default)]
struct Covered {
    cover: f64,
    color: Rgb,
}

fn texel(picture: &PngFrame, x: usize, y: usize) -> Covered {
    let channels = picture.channels as usize;
    let texel = &picture.pixels[(y * picture.width as usize + x) * channels..][..channels];
    let color = rgb(texel);
    Covered { cover: texel.get(3).map_or_else(|| lightness(color), |&a| f64::from(a)) / 255.0, color }
}

/// The two of a picture's `count` texels in a line that lie beside the middle of the place `at`, in texels of the
/// picture, and how much the second one counts.
fn beside(at: f64, count: usize) -> (usize, usize, f64) {
    let last = count - 1;
    let place = (at - 0.5).clamp(0.0, last as f64);
    let first = place as usize;
    (first, (first + 1).min(last), place - first as f64)
}

/// A layer's picture at the size of the frame it lies on. A smaller one is smoothed: on a texture of the 4x pack its
/// edges would be steps of four texels.
fn fitted(picture: &PngFrame, frame: &PngFrame) -> Vec<Covered> {
    let (width, height) = (frame.width as usize, frame.height as usize);
    let (from_width, from_height) = (picture.width as usize, picture.height as usize);
    let smooth = from_width < width || from_height < height;
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            if !smooth {
                out.push(texel(picture, x * from_width / width, y * from_height / height));
                continue;
            }
            let (x0, x1, right) = beside((x as f64 + 0.5) * from_width as f64 / width as f64, from_width);
            let (y0, y1, below) = beside((y as f64 + 0.5) * from_height as f64 / height as f64, from_height);
            let corners = [
                (x0, y0, (1.0 - right) * (1.0 - below)),
                (x1, y0, right * (1.0 - below)),
                (x0, y1, (1.0 - right) * below),
                (x1, y1, right * below),
            ];
            // (a colour counts as far as it covers: what lies under no cover is not seen)
            let mut sum = Covered::default();
            for (x, y, share) in corners {
                let c = texel(picture, x, y);
                sum.cover += share * c.cover;
                for (sum, color) in sum.color.iter_mut().zip(c.color) {
                    *sum += share * c.cover * color;
                }
            }
            if sum.cover > 0.0 {
                sum.color = sum.color.map(|c| c / sum.cover);
            }
            out.push(sum);
        }
    }
    out
}

/// What a mode makes of a covered texel, once the whole texture is measured.
enum Way {
    Times(Rgb),
    /// Times the layer's own colour.
    TimesOwn,
    Paint(Rgb),
    PaintOwn,
    /// The colour, lighter and darker as the texel is off the mean lightness.
    Tone {
        color: Rgb,
        mean: f64,
        most: f64,
        keep: f64,
        light: f64,
    },
}

impl Way {
    fn lay(&self, texel: Rgb, own: Rgb) -> Rgb {
        let times = |by: Rgb| [texel[0] * by[0], texel[1] * by[1], texel[2] * by[2]];
        match *self {
            Way::Times(by) => times(by),
            Way::TimesOwn => times(own.map(|c| c / 255.0)),
            Way::Paint(color) => color,
            Way::PaintOwn => own,
            Way::Tone { color, mean, most, keep, light } => {
                let off = (lightness(texel) - mean).clamp(-most, most);
                color.map(|c| c * (light + off * keep) / light)
            }
        }
    }
}

/// How the layer changes the covered texels of `frames`; None when it covers nothing or lacks the colour it needs.
fn way(layer: &Layer, frames: &[Vec<Rgb>], covers: &[Vec<Covered>]) -> Option<Way> {
    let color = layer.color.map(|c| c.map(f64::from));
    let covered = || {
        frames.iter().zip(covers).flat_map(|(frame, cover)| frame.iter().zip(cover)).map(|(&texel, c)| (texel, c.cover))
    };
    let weight = || Some(covered().map(|(_, cover)| cover).sum::<f64>()).filter(|w| *w > 0.0);
    Some(match layer.mode {
        LayerMode::Multiply => color.map_or(Way::TimesOwn, |c| Way::Times(c.map(|c| c / 255.0))),
        LayerMode::Paint => color.map_or(Way::PaintOwn, Way::Paint),
        LayerMode::Scale => Way::Times(color?.map(|c| c / 128.0)),
        LayerMode::Recolor => {
            let (color, weight) = (color?, weight()?);
            let mut by = [0.0; 3];
            for (i, by) in by.iter_mut().enumerate() {
                let mean = covered().map(|(texel, cover)| cover * texel[i]).sum::<f64>() / weight;
                *by = color[i] / mean.max(1.0);
            }
            Way::Times(by)
        }
        LayerMode::Tone => {
            let (color, weight) = (color?, weight()?);
            let mean = covered().map(|(texel, cover)| cover * lightness(texel)).sum::<f64>() / weight;
            let squares = covered().map(|(texel, cover)| cover * lightness(texel).powi(2)).sum::<f64>() / weight;
            let light = lightness(color).max(1.0);
            // half way between the differences as they are drawn and in proportion to the new lightness
            let keep = f64::midpoint(1.0, light / mean.max(1.0)).min(2.0);
            Way::Tone { color, mean, most: 2.0 * (squares - mean * mean).max(0.0).sqrt(), keep, light }
        }
    })
}

/// Lays the layers on the texture in their order, each on what the ones before it left.
pub fn lay(texture: &mut PngTexture, layers: &[Layer]) {
    let channels = |frame: &PngFrame| frame.channels as usize;
    let mut frames: Vec<Vec<Rgb>> =
        texture.frames.iter().map(|f| f.pixels.chunks_exact(channels(f)).map(rgb).collect()).collect();
    for layer in layers {
        let picture = |i: usize| layer.frames.get(i).and_then(Option::as_ref);
        let covers: Vec<Vec<Covered>> = texture
            .frames
            .iter()
            .enumerate()
            .map(|(i, frame)| picture(i).map_or_else(Vec::new, |picture| fitted(picture, frame)))
            .collect();
        let Some(way) = way(layer, &frames, &covers) else { continue };
        for (texel, covered) in frames.iter_mut().zip(&covers).flat_map(|(frame, cover)| frame.iter_mut().zip(cover)) {
            if covered.cover > 0.0 {
                let laid = way.lay(*texel, covered.color);
                for (texel, laid) in texel.iter_mut().zip(laid) {
                    *texel += (laid.clamp(0.0, 255.0) - *texel) * covered.cover;
                }
            }
        }
    }
    for (frame, texels) in texture.frames.iter_mut().zip(&frames) {
        let channels = channels(frame);
        for (to, from) in frame.pixels.chunks_exact_mut(channels).zip(texels) {
            for (to, from) in to.iter_mut().zip(from) {
                *to = (from + 0.5).floor().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, channels: u32, pixels: &[u8]) -> PngFrame {
        PngFrame { width, height: pixels.len() as u32 / channels / width, channels, pixels: pixels.to_vec() }
    }

    fn texture(frames: Vec<PngFrame>) -> PngTexture {
        PngTexture { width: frames[0].width, height: frames[0].height, frames }
    }

    /// Two texels, light and dark, both covered, laid in a mode.
    fn laid(mode: LayerMode, color: Option<[u8; 3]>, layer: &[u8]) -> Vec<u8> {
        let mut t = texture(vec![frame(2, 4, &[100, 80, 60, 7, 50, 40, 20, 200])]);
        lay(&mut t, &[Layer { mode, color, frames: vec![Some(frame(2, layer.len() as u32 / 2, layer))] }]);
        t.frames.remove(0).pixels
    }

    #[test]
    fn each_mode_changes_the_covered_texels_its_way_and_keeps_the_alpha() {
        let all = &[255; 6];
        // the mean (75, 60, 40) becomes the colour
        assert_eq!(laid(LayerMode::Recolor, Some([150, 60, 20]), all), [200, 80, 30, 7, 100, 40, 10, 200]);
        assert_eq!(laid(LayerMode::Multiply, Some([255, 51, 0]), all), [100, 16, 0, 7, 50, 8, 0, 200]);
        assert_eq!(laid(LayerMode::Paint, Some([1, 2, 3]), all), [1, 2, 3, 7, 1, 2, 3, 200]);
        assert_eq!(laid(LayerMode::Scale, Some([128, 192, 0]), all), [100, 120, 0, 7, 50, 60, 0, 200]);
        // without a colour, the layer's own; its alpha is then the cover
        let own = &[200, 100, 50, 255, 9, 9, 9, 0];
        assert_eq!(laid(LayerMode::Paint, None, own), [200, 100, 50, 7, 50, 40, 20, 200]);
        assert_eq!(laid(LayerMode::Multiply, None, own), [78, 31, 12, 7, 50, 40, 20, 200]);
        for mode in [LayerMode::Recolor, LayerMode::Scale, LayerMode::Tone] {
            assert_eq!(laid(mode, None, all), [100, 80, 60, 7, 50, 40, 20, 200], "{mode:?} needs a colour");
        }
    }

    #[test]
    fn tone_keeps_the_light_and_shade_of_the_covered_texels() {
        // grey texels of 100 and 50: their mean is 75, off by 25; grey 150 is twice that, so 1.5 of it is kept
        let mut t = texture(vec![frame(2, 3, &[100, 100, 100, 50, 50, 50])]);
        let all = Some(frame(1, 3, &[255; 3]));
        lay(&mut t, &[Layer { mode: LayerMode::Tone, color: Some([150; 3]), frames: vec![all] }]);
        assert_eq!(t.frames[0].pixels, [188, 188, 188, 113, 113, 113]);
    }

    #[test]
    fn a_grey_layer_covers_as_far_as_it_is_light() {
        assert_eq!(laid(LayerMode::Paint, Some([0; 3]), &[0, 0, 0, 51, 51, 51]), [100, 80, 60, 7, 40, 32, 16, 200]);
        // a recolour's mean is that of what is covered, and nothing covered is nothing changed
        let first = &[255, 255, 255, 0, 0, 0];
        assert_eq!(laid(LayerMode::Recolor, Some([50, 40, 30]), first), [50, 40, 30, 7, 50, 40, 20, 200]);
        assert_eq!(laid(LayerMode::Recolor, Some([50, 40, 30]), &[0; 6]), [100, 80, 60, 7, 50, 40, 20, 200]);
    }

    #[test]
    fn a_frame_without_a_picture_is_left_and_the_mean_is_of_all_the_others() {
        let one = |v: u8| frame(1, 3, &[v; 3]);
        let mut t = texture(vec![one(20), one(60), one(40)]);
        let all = || Some(one(255));
        lay(&mut t, &[Layer { mode: LayerMode::Recolor, color: Some([90; 3]), frames: vec![all(), None, all()] }]);
        assert_eq!(t.frames.iter().map(|f| f.pixels[0]).collect::<Vec<_>>(), [60, 60, 120]);
    }

    #[test]
    fn a_layer_of_another_size_is_fitted() {
        let paint = |t: PngFrame, layer: PngFrame| {
            let mut t = texture(vec![t]);
            lay(&mut t, &[Layer { mode: LayerMode::Paint, color: Some([200; 3]), frames: vec![Some(layer)] }]);
            t.frames[0].pixels.iter().step_by(3).copied().collect::<Vec<_>>()
        };
        let halves = frame(2, 3, &[0, 0, 0, 255, 255, 255]);
        // smoothed on a larger texture, the nearest texel's on a smaller one
        assert_eq!(paint(frame(8, 3, &[0; 24]), halves), [0, 0, 25, 75, 125, 175, 200, 200]);
        let quarters = frame(4, 3, &[0, 0, 0, 9, 9, 9, 255, 255, 255, 0, 0, 0]);
        assert_eq!(paint(frame(2, 3, &[0; 6]), quarters), [0, 200]);
        // the colour under no cover does not show at an edge
        let mut t = texture(vec![frame(4, 3, &[0; 12])]);
        let own = frame(2, 4, &[200, 0, 0, 255, 0, 250, 0, 0]);
        lay(&mut t, &[Layer { mode: LayerMode::Paint, color: None, frames: vec![Some(own)] }]);
        assert_eq!(t.frames[0].pixels, [200, 0, 0, 150, 0, 0, 50, 0, 0, 0, 0, 0]);
    }
}
