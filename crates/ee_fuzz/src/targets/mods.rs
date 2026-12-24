//! A mod's files in the original game's binary forms, which the game turns into its own when it starts.

use ee_base::png::png_to_texture;

/// A `.cem` model. What converts is read back and compared by the conversion itself.
pub fn models(data: &[u8]) {
    let _ = ee_models::cem::cem_to_glb(data);
}

/// A `.tga` picture and a `.sst` texture: what converts are PNG files that the game reads.
pub fn textures(data: &[u8]) {
    if let Ok(file) = ee_mods::texture::tga_to_png(data) {
        assert!(png_to_texture(&[&file]).is_ok(), "the game does not read the converted picture");
    }
    if let Ok(files) = ee_mods::texture::sst_to_png(data) {
        for file in files {
            assert!(png_to_texture(&[&file]).is_ok(), "the game does not read a converted frame");
        }
    }
}
