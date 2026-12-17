//! The bytes the blit shader reads.

use crate::gx::abi::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlitUniform {
    pub destination: [f32; 4],
    pub source: [f32; 4],
    pub key: [f32; 4],
    pub color: [f32; 4],
    pub mode: [u32; 4],
    pub misc: [f32; 4],
}

/// 32-bit words as the shader's bytes (native order, as the GPU reads a buffer written from this machine).
fn word_bytes<const N: usize>(words: impl IntoIterator<Item = u32>) -> [u8; N] {
    let mut out = [0; N];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *bytes = word.to_ne_bytes();
    }
    out
}

impl BlitUniform {
    /// The uniform block's bytes, in the shader's field order.
    pub fn to_bytes(&self) -> [u8; 96] {
        let floats = |v: [f32; 4]| v.map(f32::to_bits);
        let head = [self.destination, self.source, self.key, self.color].into_iter().flat_map(floats);
        word_bytes(head.chain(self.mode).chain(floats(self.misc)))
    }
}

/// A D3D ARGB dword as r, g, b, a floats.
pub fn color(argb: u32) -> [f32; 4] {
    [
        ((argb >> 16) & 0xff) as f32 / 255.0,
        ((argb >> 8) & 0xff) as f32 / 255.0,
        (argb & 0xff) as f32 / 255.0,
        ((argb >> 24) & 0xff) as f32 / 255.0,
    ]
}

/// A rectangle in a surface's pixels as clip-space left, top, right, bottom.
pub fn to_ndc(rect: &Rect, width: u32, height: u32) -> [f32; 4] {
    [
        2.0 * rect.left as f32 / width as f32 - 1.0,
        1.0 - 2.0 * rect.top as f32 / height as f32,
        2.0 * rect.right as f32 / width as f32 - 1.0,
        1.0 - 2.0 * rect.bottom as f32 / height as f32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_splits_argb() {
        assert_eq!(color(0xff00_00ff), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(color(0x8000_ff00), [0.0, 1.0, 0.0, 128.0 / 255.0]);
    }

    #[test]
    fn ndc_of_the_whole_surface_is_the_clip_square() {
        assert_eq!(to_ndc(&Rect::new(0, 0, 640, 480), 640, 480), [-1.0, 1.0, 1.0, -1.0]);
        assert_eq!(to_ndc(&Rect::new(160, 120, 480, 360), 640, 480), [-0.5, 0.5, 0.5, -0.5]);
    }

    #[test]
    fn the_bytes_follow_the_field_order() {
        let blit = BlitUniform { destination: [1.0, 0.0, 0.0, 0.0], mode: [7, 0, 0, 0], ..BlitUniform::default() };
        let bytes = blit.to_bytes();
        assert_eq!(bytes[..4], 1.0f32.to_ne_bytes());
        assert_eq!(bytes[64..68], 7u32.to_ne_bytes());
    }
}
