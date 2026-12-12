//! Terrain preview colours follow the four corners of the original bitmap.
use super::TerrainTab;
use ee_iced::Rgba;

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

fn tinted(source: &Rgba, corners: [[f32; 3]; 4]) -> Rgba {
    let mut pixels = source.pixels.clone();
    let [tl, tr, br, bl] = corners;
    for (k, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (k as u32 % source.width) as f32 / (source.width - 1).max(1) as f32;
        let y = (k as u32 / source.width) as f32 / (source.height - 1).max(1) as f32;
        for c in 0..3 {
            let top = tl[c] + x * (tr[c] - tl[c]);
            let bottom = bl[c] + x * (br[c] - bl[c]);
            pixel[c] = (f32::from(pixel[c]) * (top + y * (bottom - top))).round() as u8;
        }
    }
    Rgba { width: source.width, height: source.height, pixels }
}

impl TerrainTab {
    pub(crate) fn load_previews(&mut self, mut load: impl FnMut(usize) -> Option<Rgba>) {
        self.previews = self
            .terrains
            .iter()
            .map(|t| {
                let mut image = load(t.table)?;
                while image.width >= 128 && image.height >= 128 {
                    image = image.downsample_2x();
                }
                Some(image)
            })
            .collect();
    }

    pub(super) fn refresh_preview(&self) {
        let selection = self.model.lock().terrain;
        let Some(image) = selection.kind.and_then(|k| self.previews.get(k as usize)).and_then(Option::as_ref) else {
            return;
        };
        let ramp = selection.colour.and_then(|k| self.ramps.get(k as usize)).map_or(&[][..], Vec::as_slice);
        let corners = corners(ramp);
        self.model.lock().terrain_preview = Some(Preview { image: tinted(image, corners).handle(), corners });
    }
}

#[test]
fn tints_match_the_bitmap_corners_and_keep_alpha() {
    let source = Rgba { width: 2, height: 2, pixels: [210, 180, 150, 32].repeat(4) };
    let ramp = std::array::from_fn::<_, 8, _>(|i| [i as f32 / 7.; 3]);
    let colors = corners(&ramp);
    assert_eq!(colors, [ramp[0], ramp[2], ramp[5], ramp[7]]);
    let result = tinted(&source, colors);
    assert_eq!(result.pixels.as_chunks::<4>().0.iter().map(|p| p[0]).collect::<Vec<_>>(), [0, 60, 210, 150]);
    assert!(result.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 32));
    assert_eq!(corners(&[]), [[1.; 3]; 4]);
    assert_eq!(corners(&ramp[..2]), [ramp[0], ramp[0], ramp[1], ramp[1]]);
}
