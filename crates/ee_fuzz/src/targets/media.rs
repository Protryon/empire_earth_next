//! Models and pictures, from the game's folder or a mod's.

use ee_base::jpeg::{decode_argb, SliceInput};
use ee_base::png::{png_to_picture, png_to_texture};
use ee_models::model_store::SharedFrames;

/// A PNG as a texture and as a picture.
pub fn png(data: &[u8]) {
    if let Ok(texture) = png_to_texture(&[data]) {
        for frame in &texture.frames {
            assert_eq!(frame.pixels.len(), (frame.width * frame.height * frame.channels) as usize);
        }
    }
    if let Ok(picture) = png_to_picture(data) {
        assert_eq!(picture.bgra.len(), picture.width as usize * picture.height as usize * 4);
    }
}

/// A JPEG's pixels (a campaign's or scenario's pictures, the screens' backgrounds).
pub fn jpeg(data: &[u8]) {
    if let Ok((width, height, pixels)) = decode_argb(&mut SliceInput { data, pos: 0 }) {
        assert_eq!(pixels.len(), width as usize * height as usize);
    }
}

/// A `.gltf` document. Outside files are refused, as a missing file is.
pub fn gltf(data: &[u8]) {
    let mut missing = |_: &[u8]| -> Option<Vec<u8>> { None };
    let _ = ee_models::gltf_to_model(data, Some(&mut missing), SharedFrames(&[(0, 1)]));
    let _ = ee_models::geometry(data, None, SharedFrames::default());
}

/// A `.glb`, as it is and with its lengths corrected: `[12-byte header][JSON chunk][binary chunk]`.
pub fn glb(data: &[u8]) {
    gltf(data);
    let mut whole = data.to_vec();
    if whole.len() < 20 {
        return;
    }
    let total = whole.len() as u32;
    whole[8..12].copy_from_slice(&total.to_le_bytes());
    // the JSON chunk ends at its last closing brace before the binary chunk's tag
    let binary = whole.windows(4).rposition(|w| w == b"BIN\0").filter(|&at| at >= 24);
    let json_end = binary.map_or(whole.len(), |at| at - 4);
    let json = (json_end - 20) as u32;
    whole[12..16].copy_from_slice(&json.to_le_bytes());
    if let Some(at) = binary {
        let length = (whole.len() - at - 4) as u32;
        whole[at - 4..at].copy_from_slice(&length.to_le_bytes());
    }
    gltf(&whole);
}
