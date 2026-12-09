//! The animated textures materials hold (R4.5b step 2).

use super::*;

fn image(v: u8) -> Image {
    Image { width: 1, height: 1, rgba: vec![v, v, v, 255] }
}

/// A material holding an animated texture draws the frame the texture shows when the material is drawn (set after
/// the material took it), or the fixed frame it holds; a still texture shows its one frame whatever is asked.
#[test]
fn a_material_draws_the_frame_its_texture_shows_when_drawn() {
    let mut textures = Textures::default();
    let frames: Vec<_> = (0..3).map(|i| Some(textures.insert(image(i), TextureLoad::default()))).collect();
    let still = textures.insert(image(9), TextureLoad::default());
    let mut animated = AnimatedTextures::default();
    let stage = TextureStage { mip_map_bias: -1.0, address_mode: AddressMode::Clamp, ..TextureStage::default() };
    let fire = animated.insert(frames.clone(), 0, stage);
    let held = MaterialTexture::current(fire);

    assert_eq!(animated.resolve(held), Some((frames[0], stage)));
    animated.set_frame(fire, 2);
    assert_eq!(animated.resolve(held), Some((frames[2], stage)), "the frame set after the material took it");
    assert_eq!(animated.resolve(MaterialTexture { texture: fire, frame: Some(1) }), Some((frames[1], stage)));
    assert_eq!(animated.resolve(MaterialTexture { texture: fire, frame: Some(7) }), Some((None, stage)), "past");

    let one = animated.insert(vec![Some(still)], 0, TextureStage::default());
    animated.set_frame(one, 5);
    assert_eq!(animated.resolve(MaterialTexture::current(one)).unwrap().0, Some(still), "a still texture's frame");

    let wrap = TextureStage::default();
    animated.set_stage(fire, wrap);
    assert_eq!(animated.resolve(held), Some((frames[2], wrap)), "the stage follows the texture");
}

/// A reloaded texture's frames are made again into the id its materials hold; a stale id resolves to nothing.
#[test]
fn a_refill_keeps_the_id_and_a_stale_id_finds_nothing() {
    let mut textures = Textures::default();
    let (a, b) = (textures.insert(image(1), TextureLoad::default()), textures.insert(image(2), TextureLoad::default()));
    let mut animated = AnimatedTextures::default();
    let id = animated.insert(vec![Some(a)], 0, TextureStage::default());
    assert!(animated.refill(id, vec![Some(b)], 0, TextureStage::default()));
    assert_eq!(animated.resolve(MaterialTexture::current(id)).unwrap().0, Some(b));

    let mut other = AnimatedTextures::default();
    let gone = other.insert(vec![Some(a)], 0, TextureStage::default());
    let _ = other.table.remove(gone);
    assert_eq!(other.resolve(MaterialTexture::current(gone)), None);
    assert!(!other.refill(gone, vec![Some(b)], 0, TextureStage::default()));
    assert_eq!(animated.len(), 1);
}
