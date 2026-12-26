//! Texture primitives shared by the native and streamed renderers.
pub mod shadow;

/// `UMFloatToLong`: round to nearest, ties to even (x87 `fistp` / `lrintf` in the default mode). An unrepresentable
/// value gives the x87 "integer indefinite", `i32::MIN` (x86-64 `lrintf` too; only garbage colours reach this).
#[inline]
pub fn round_to_int(value: f32) -> i32 {
    let rounded = crate::math::um::rint(value);
    if (-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// A source/destination rectangle in float pixels (`GERectangle`'s left, top, right, bottom, right/bottom exclusive).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub fn from_size([width, height]: [u32; 2]) -> Self {
        Self { left: 0., top: 0., right: width as f32, bottom: height as f32 }
    }

    fn width(&self) -> f32 {
        self.right - self.left
    }
    fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// Each component is interpolated along the two rows first and then
/// vertically. Round to even just once, after both passes.
pub fn filter_rgba(
    source: Rect,
    destination: Rect,
    source_pitch: u32,
    destination_pitch: u32,
    mut read: impl FnMut(i64) -> [u8; 4],
    mut write: impl FnMut(u64, [u8; 4]),
) {
    // (unsigned long)float: truncation
    let top = destination.top as u32;
    let bottom = destination.bottom as u32;
    let left = destination.left as u32;
    let right = destination.right as u32;
    let x_step = 1.0f32 / destination.width();
    let y_step = 1.0f32 / destination.height();
    let x_offset = 1.0f32 / (2.0f32 * destination.width());
    let y_offset = 1.0f32 / (2.0f32 * destination.height());
    let min_x = source.left as i32;
    let max_x = source.right as i32 - 1;
    let min_y = source.top as i32;
    let max_y = source.bottom as i32 - 1;
    for y in top..bottom {
        for x in left..right {
            let tx = source.width() * ((x.wrapping_sub(left).wrapping_add(1)) as f32 * x_step - x_offset) + source.left
                - 0.5;
            let ty =
                source.height() * ((y.wrapping_sub(top).wrapping_add(1)) as f32 * y_step - y_offset) + source.top - 0.5;
            let mut sx = round_to_int(tx);
            let mut sy = round_to_int(ty);
            let mut fx = tx - sx as f32;
            let mut fy = ty - sy as f32;
            if fx < 0.0 {
                fx += 1.0;
                sx -= 1;
            }
            if fy < 0.0 {
                fy += 1.0;
                sy -= 1;
            }
            if sx < min_x {
                sx = min_x;
                fx = 0.0;
            }
            if sx > max_x {
                sx = max_x;
            }
            if sy < min_y {
                sy = min_y;
                fy = 0.0;
            }
            if sy > max_y {
                sy = max_y;
            }
            let next_x: i64 = i64::from(sx < max_x);
            let next_y: i64 = if sy < max_y { source_pitch as i64 } else { 0 };
            let ix = 1.0f32 - fx;
            let iy = 1.0f32 - fy;
            let index = (sy as i64) * (source_pitch as i64) + sx as i64;
            let p00 = read(index).map(f32::from);
            let p01 = read(index + next_x).map(f32::from);
            let p10 = read(index + next_y).map(f32::from);
            let p11 = read(index + next_y + next_x).map(f32::from);
            let rgba = std::array::from_fn(|c| {
                let top = p00[c] * ix + p01[c] * fx;
                let bottom = p10[c] * ix + p11[c] * fx;
                round_to_int(top * iy + bottom * fy) as u8
            });
            write(u64::from(y) * u64::from(destination_pitch) + u64::from(x), rgba);
        }
    }
}

/// Both enhanced resolutions use the 4x pack. At 2x its first level is omitted.
pub fn pack_drop(resolution: i32) -> Option<u32> {
    match resolution {
        2 => Some(1),
        4 => Some(0),
        _ => None,
    }
}

/// Build one lower level without copying the top-level image.
pub fn half_rgba(w: u32, h: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (width, height) = ((w / 2).max(1), (h / 2).max(1));
    // PNG channels already arrive in the order the filter needs.
    let source = rgba.as_chunks::<4>().0;
    let mut rgba = vec![0; width as usize * height as usize * 4];
    let pixels = rgba.as_chunks_mut::<4>().0;
    filter_rgba(
        Rect::from_size([w, h]),
        Rect::from_size([width, height]),
        w,
        width,
        |i| source[i as usize],
        |i, v| pixels[i as usize] = v,
    );
    (width, height, rgba)
}

/// RGBA8 memory including all lower levels, down to 1×1.
pub fn mip_bytes(mut w: u32, mut h: u32) -> usize {
    let mut bytes = 0usize;
    while w != 0 && h != 0 {
        bytes = bytes.saturating_add((w as usize).saturating_mul(h as usize).saturating_mul(4));
        if w == 1 && h == 1 {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    bytes
}

/// How the terrain's textures are sampled: clamped, linear, MIP levels by point or linearly, anisotropic (the
/// texture filtering setting), the MIP bias.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainSampler {
    pub mip_linear: bool,
    pub anisotropy: u16,
    pub lod_bias: f32,
}

impl Default for TerrainSampler {
    fn default() -> Self {
        TerrainSampler { mip_linear: false, anisotropy: 1, lod_bias: -1.0 }
    }
}

impl TerrainSampler {
    /// The terrain textures' sampling (`EETerrainTable::LoadTexture`: MIP point, or linear when `trilinear`; bias
    /// -1) under the texture filtering setting (1: MIP linear; 2: and anisotropic, 8).
    pub fn for_settings(trilinear: bool, filtering: u32) -> TerrainSampler {
        TerrainSampler {
            mip_linear: trilinear || filtering >= 1,
            anisotropy: if filtering >= 2 { 8 } else { 1 },
            lod_bias: -1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_levels_end_at_one_pixel_even_for_rectangles() {
        assert_eq!(mip_bytes(1, 1), 4);
        assert_eq!(mip_bytes(2, 3), 28);
        assert_eq!(mip_bytes(8, 2), (16 + 4 + 2 + 1) * 4);
        assert_eq!(mip_bytes(0, 0), 0);
        assert_eq!(half_rgba(1, 2, &[0, 0, 4, 255, 1, 3, 8, 255]), (1, 1, vec![0, 2, 6, 255]));
    }
}
