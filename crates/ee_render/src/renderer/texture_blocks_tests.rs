use super::*;

/// Mode 5 blocks of one colour: every index 0, so each texel is the first endpoint.
fn flat(rgb: [u8; 3], alpha: u8) -> [u8; 16] {
    // mode 5: six mode bits (100000 from the low end), two of rotation, 7-bit R0 R1 G0 G1 B0 B1, 8-bit A0 A1, the indices
    let mut bits = 1u128 << 5;
    let mut at = 8;
    for c in rgb {
        for _ in 0..2 {
            bits |= u128::from(c >> 1) << at;
            at += 7;
        }
    }
    for _ in 0..2 {
        bits |= u128::from(alpha) << at;
        at += 8;
    }
    bits.to_le_bytes()
}

/// A `width` x `height` texture whose level k is of one colour, (10 * k + 2, 0, 0).
pub(crate) fn texture(width: u32, height: u32, alpha: u8) -> BlockTexture {
    let (mut w, mut h) = (width, height);
    let levels = (0..chain_levels(width, height))
        .map(|k| {
            let blocks = flat([10 * k as u8 + 2, 0, 0], alpha).repeat(block_bytes(w, h) / BLOCK_BYTES);
            let level = BlockLevel { width: w, height: h, blocks };
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
            level
        })
        .collect();
    BlockTexture { levels, opaque: alpha == 255 }
}

#[test]
fn a_file_holds_the_whole_texture() {
    for texture in [texture(16, 8, 255), texture(12, 4, 100), texture(1, 1, 0)] {
        assert_eq!(BlockTexture::from_dds(&texture.to_dds()), Ok(texture));
    }
}

#[test]
fn a_level_smaller_than_a_block_is_decoded_to_its_own_size() {
    let texture = texture(16, 8, 100);
    assert_eq!(
        texture.levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(),
        [(16, 8), (8, 4), (4, 2), (2, 1), (1, 1)]
    );
    for (k, level) in texture.levels.iter().enumerate() {
        let image = level.image();
        assert_eq!((image.width, image.height), (level.width, level.height));
        assert_eq!(image.rgba, [10 * k as u8 + 2, 0, 0, 100].repeat((level.width * level.height) as usize));
    }
}

#[test]
fn a_file_of_another_kind_or_cut_off_is_refused() {
    let file = texture(16, 8, 255).to_dds();
    assert!(BlockTexture::from_dds(b"").is_err());
    for end in [4, 100, 147, 148, file.len() - 1] {
        assert!(BlockTexture::from_dds(&file[..end]).is_err(), "{end} bytes");
    }
    assert!(BlockTexture::from_dds(&[&file[..], &[0]].concat()).is_err());
    let with = |at: usize, value: u32| {
        let mut file = file.clone();
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        BlockTexture::from_dds(&file)
    };
    for (at, value, what) in [
        (0, 0, "the magic"),
        (12, 0, "a height of 0"),
        (16, u32::MAX, "a huge width"),
        (28, 1, "only the top level"),
        (84, 0, "no DX10 header"),
        (128, 99, "BC7 sRGB"),
        (140, 6, "an array"),
    ] {
        assert!(with(at, value).is_err(), "{what}");
    }
}
