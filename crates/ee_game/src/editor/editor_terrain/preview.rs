//! Terrain preview colours follow the four corners of the original bitmap.
use super::TerrainTab;
use ee_iced::Rgba;
use iced_core::image::Handle;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Preview {
    pub image: iced_core::image::Handle,
    pub corners: [[f32; 3]; 4],
}

fn corners(ramp: &[[f32; 3]]) -> [[f32; 3]; 4] {
    let n = ramp.len();
    if n == 0 {
        return [[1.; 3]; 4];
    }
    let third = n.saturating_sub(2) / 3;
    [ramp[0], ramp[third], ramp[n - third - 1], ramp[n - 1]]
}

fn tinted(source: &Handle, corners: [[f32; 3]; 4]) -> Handle {
    let Handle::Rgba { width, height, pixels, .. } = source else { return source.clone() };
    let (width, height) = (*width, *height);
    let mut pixels = pixels.to_vec();
    let [tl, tr, br, bl] = corners;
    for (k, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (k as u32 % width) as f32 / (width - 1).max(1) as f32;
        let y = (k as u32 / width) as f32 / (height - 1).max(1) as f32;
        for c in 0..3 {
            let top = tl[c] + x * (tr[c] - tl[c]);
            let bottom = bl[c] + x * (br[c] - bl[c]);
            pixel[c] = (f32::from(pixel[c]) * (top + y * (bottom - top))).round() as u8;
        }
    }
    Handle::from_rgba(width, height, pixels)
}

/// A terrain texture as its preview: halved until its logical (original) size is under 128 pixels, with a texture
/// pack's file keeping its extra pixels (docs/DATA_FORMATS.md "Texture packs": the size is measured in logical pixels;
/// the preview is drawn to its box, so the pack's file only makes it sharper).
fn preview_pixels(mut image: Rgba) -> Rgba {
    let (mut width, mut height) = (image.logical_width(), image.logical_height());
    while width >= 128 && height >= 128 {
        image = image.downsample_2x();
        (width, height) = (width / 2, height / 2);
    }
    image
}

impl TerrainTab {
    pub(crate) fn load_previews(
        &mut self,
        mut load: impl FnMut(crate::gamecpp::db_media::TerrainIndex) -> Option<Rgba>,
    ) {
        self.previews = self
            .terrains
            .iter()
            .map(|t| {
                let image = preview_pixels(load(t.table)?);
                Some(Handle::from_rgba(image.width, image.height, image.pixels))
            })
            .collect();
    }

    pub(super) fn refresh_preview(&self) {
        let selection = self.model.edit().terrain;
        let Some(image) = selection.kind.and_then(|k| self.previews.get(k as usize)).and_then(Option::as_ref) else {
            return;
        };
        let ramp = selection.colour.and_then(|k| self.ramps.get(k as usize)).map_or(&[][..], Vec::as_slice);
        let corners = corners(ramp);
        self.model.edit().terrain_preview = Some(Preview { image: tinted(image, corners), corners });
    }
}

#[test]
fn tints_match_the_bitmap_corners_and_keep_alpha() {
    let source = Rgba { width: 2, height: 2, pixels: [210, 180, 150, 32].repeat(4), scale: 1 };
    let ramp = std::array::from_fn::<_, 8, _>(|i| [i as f32 / 7.; 3]);
    let colors = corners(&ramp);
    assert_eq!(colors, [ramp[0], ramp[2], ramp[5], ramp[7]]);
    let Handle::Rgba { pixels, .. } = tinted(&source.handle(), colors) else { panic!("preview must be decoded") };
    assert_eq!(pixels.as_chunks::<4>().0.iter().map(|p| p[0]).collect::<Vec<_>>(), [0, 60, 210, 150]);
    assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 32));
    assert_eq!(corners(&[]), [[1.; 3]; 4]);
    assert_eq!(corners(&ramp[..2]), [ramp[0], ramp[0], ramp[1], ramp[1]]);
}

#[test]
fn previews_halve_by_the_logical_size_and_keep_a_packs_pixels() {
    let picture =
        |side: u32, scale: u32| Rgba { width: side, height: side, pixels: vec![9; (side * side * 4) as usize], scale };
    assert_eq!(preview_pixels(picture(256, 1)).width, 64, "the original's 256 pixels: 64");
    assert_eq!(preview_pixels(picture(1024, 4)).width, 256, "the pack's file of it: 4 x 64");
    assert_eq!(preview_pixels(picture(512, 2)).width, 128, "resolution 2: 2 x 64");
    assert_eq!(preview_pixels(picture(64, 1)).width, 64);
}
