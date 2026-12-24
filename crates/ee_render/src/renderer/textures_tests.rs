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

/// A texture's frame and addressing are set on its id; a stale id resolves to nothing.
#[test]
fn the_frame_and_addressing_follow_the_id_and_a_stale_id_finds_nothing() {
    let mut textures = Textures::default();
    let (a, b) = (textures.insert(image(1), TextureLoad::default()), textures.insert(image(2), TextureLoad::default()));
    let mut animated = AnimatedTextures::default();
    let id = animated.insert(vec![Some(a), Some(b)], 0, TextureStage::default());
    animated.set_frame(id, 1);
    animated.set_address_mode(id, AddressMode::Clamp);
    assert_eq!(animated.frame_count(id), 2);
    let (shown, stage) = animated.resolve(MaterialTexture::current(id)).unwrap();
    assert_eq!((shown, stage.address_mode), (Some(b), AddressMode::Clamp));

    let mut other = AnimatedTextures::default();
    let gone = other.insert(vec![Some(a)], 0, TextureStage::default());
    let _ = other.table.remove(gone);
    assert_eq!(other.resolve(MaterialTexture::current(gone)), None);
    assert_eq!(other.frame_count(gone), 0);
    assert_eq!(animated.len(), 1);
}

/// A texture the renderer loaded is found again by its cache name while one of its loads is not released (GE's
/// cache: the first load decides); after the last release the next load makes a new one. Its name and load stay
/// known for the session.
#[test]
fn a_loaded_texture_is_found_by_name_until_its_last_release() {
    let mut animated = AnimatedTextures::default();
    let load = TextureLoad { drop_levels: 1, mip_maps: true, opaque: false };
    assert_eq!(animated.use_loaded("t"), None);
    let id = animated.insert_loaded("t", load, vec![None], TextureStage::default());
    assert_eq!(animated.use_loaded("t"), Some(id), "a second use");
    animated.release_loaded(id);
    assert_eq!(animated.use_loaded("t"), Some(id), "one use left, then a third");
    animated.release_loaded(id);
    animated.release_loaded(id);
    assert_eq!(animated.use_loaded("t"), None, "every use released");
    assert_eq!(animated.loaded_as(id), Some(("t", load)));
    let again = animated.insert_loaded("t", TextureLoad::default(), vec![None], TextureStage::default());
    assert_ne!(again, id);
    animated.release_loaded(id);
    assert_eq!(animated.use_loaded("t"), Some(again), "a released id's release leaves the new load alone");
    let other = animated.insert(vec![None], 0, TextureStage::default());
    assert_eq!(animated.loaded_as(other), None);
    animated.release_loaded(other);
}

fn model_pack() -> TexturePack {
    let mut pack = TexturePack::default();
    pack.set(b"textures-4x", 2, 1);
    pack
}

fn model_png() -> ee_base::png::PngTexture {
    use ee_base::png::{PngFrame, PngTexture};
    PngTexture {
        width: 4,
        height: 4,
        frames: vec![
            PngFrame { width: 4, height: 4, channels: 4, pixels: [9, 7, 5, 3].repeat(16) },
            PngFrame { width: 2, height: 2, channels: 3, pixels: [2, 4, 6].repeat(4) },
        ],
    }
}

const MODEL: TextureRequest = TextureRequest {
    pixel_depth: 32,
    has_alpha: false,
    mip_maps: false,
    drop_levels: 0,
    frame_format: 0,
    use_pack: true,
};

#[test]
fn one_unlocked_pack_read_supplies_all_frames_and_their_distinct_loads() {
    let library = TextureLibrary::default();
    let mut reads = 0;
    let stage = TextureStage::default();
    let anim = library
        .load_animated(r"textures\Fire.sst", stage, &MODEL, model_pack, |file| {
            assert!(library.textures().is_empty(), "reading can take the library lock");
            assert_eq!(file, r"textures-4x\Fire");
            reads += 1;
            Some(model_png())
        })
        .unwrap();
    assert_eq!(reads, 1);
    let load = TextureLoad { drop_levels: 1, mip_maps: true, opaque: true };
    let first = library.named(r"textures-4x\fire", load, || panic!("read twice")).unwrap();
    let bare = TextureLoad { drop_levels: 0, mip_maps: false, opaque: true };
    let second = library.named(r"textures-4x\fire@1", bare, || panic!("read twice")).unwrap();
    let mut tables = library.lock();
    let TextureTables { textures, animated } = &mut *tables;
    assert_eq!(animated.loaded_as(anim), Some((r"textures\Fire", TextureLoad { drop_levels: 0, ..load })));
    assert_eq!(animated.packed_as(anim), Some((r"textures-4x\Fire", load)));
    assert_eq!(animated.frame_count(anim), 2);
    for (frame, id) in [(0, first), (1, second)] {
        animated.set_frame(anim, frame);
        assert_eq!(animated.resolve(MaterialTexture::current(anim)), Some((Some(id), stage)));
        assert_eq!(textures.size(id), Some((2, 2)));
    }
    assert!(textures.mip_mapped(first));
    assert!(!textures.mip_mapped(second));
    for (id, pixel) in [(first, [9, 7, 5, 255]), (second, [2, 4, 6, 255])] {
        let Pixels::Decoded(levels) = &textures.table.get(id).unwrap().pixels else { panic!("nothing drew it") };
        assert_eq!(levels[0].rgba, pixel.repeat(4));
    }
}

#[test]
fn grid_fallback_uses_only_frame_zero_and_preserves_cached_hits_and_misses() {
    let library = TextureLibrary::default();
    let request = TextureRequest { frame_format: 1, has_alpha: true, ..MODEL };
    let stage = TextureStage::default();
    let load = |name| {
        library.load_animated(name, stage, &request, model_pack, |file| file.starts_with("textures\\").then(model_png))
    };
    let id = load(r"textures\fire").unwrap();
    assert_eq!(library.animated().packed_as(id), None);
    assert_eq!(library.animated().frame_count(id), 1);
    library.animated().release_loaded(id);
    let again = load(r"textures\fire").unwrap();
    assert_ne!(id, again);
    assert_eq!(library.textures().len(), 1);
    library.named(r"textures\missing", TextureLoad::default(), || None);
    assert_eq!(load(r"textures\missing"), None);
    assert_eq!(library.textures().len(), 1);
}

#[test]
fn overlapping_loads_share_the_winner_and_balance_both_uses() {
    let library = TextureLibrary::default();
    let stage = TextureStage { mip_map_bias: -1.0, ..TextureStage::default() };
    let name = r"textures\fire";
    let mut winner = None;
    let outer = library
        .load_animated(name, stage, &MODEL, model_pack, |_| {
            winner = library.load_animated(name, TextureStage::default(), &MODEL, model_pack, |_| Some(model_png()));
            Some(model_png())
        })
        .unwrap();
    assert_eq!(winner, Some(outer));
    assert_eq!(library.textures().len(), 2);
    assert_eq!(library.animated().resolve(MaterialTexture::current(outer)).unwrap().1, stage);
    library.animated().release_loaded(outer);
    let hit = library.load_animated(name, stage, &MODEL, || panic!("pack lookup on hit"), |_| panic!("read on hit"));
    assert_eq!(hit, Some(outer));
    let mut animated = library.animated();
    animated.release_loaded(outer);
    animated.release_loaded(outer);
    assert_eq!(animated.use_loaded(name), None);
}

#[test]
fn overlapping_loads_of_one_name_keep_the_first_texture() {
    let library = TextureLibrary::default();
    let load = TextureLoad::default();
    let mut winner = None;
    let outer = library.named("fire", load, || {
        winner = library.named("FIRE", load, || Some(model_png()));
        Some(model_png())
    });
    assert!(outer.is_some());
    assert_eq!(winner, outer);
    assert_eq!(library.textures().len(), 1);
}

#[test]
fn the_library_is_shared_between_threads() {
    let library = std::sync::Arc::new(TextureLibrary::default());
    let id = {
        let other = std::sync::Arc::clone(&library);
        std::thread::spawn(move || {
            let image = Image { width: 1, height: 1, rgba: vec![1, 2, 3, 4] };
            let texture = other.textures().insert(image, TextureLoad::default());
            other.animated().insert_loaded("a", TextureLoad::default(), vec![Some(texture)], TextureStage::default())
        })
        .join()
        .expect("the loader thread")
    };
    let mut tables = library.lock();
    assert_eq!(tables.textures.len(), 1);
    assert_eq!(tables.animated.use_loaded("a"), Some(id));
}

#[test]
#[should_panic(expected = "the texture library is locked again on the thread that holds it")]
fn the_library_is_not_locked_again_by_its_holder() {
    let library = TextureLibrary::default();
    let _textures = library.textures();
    let _animated = library.animated();
}

#[test]
fn the_library_is_free_again_after_its_holder_lets_it_go() {
    let library = TextureLibrary::default();
    drop(library.animated());
    assert!(library.textures().is_empty());
}

#[test]
fn a_texture_made_of_a_loaded_one_is_decoded_as_that_and_can_go() {
    let library = TextureLibrary::default();
    let stage = TextureStage { address_mode: AddressMode::Clamp, ..TextureStage::default() };
    let fire = library.load_animated(r"textures\Fire", stage, &MODEL, model_pack, |_| Some(model_png())).unwrap();
    let from = library.made_from(fire).unwrap();
    assert_eq!((from.name.as_str(), from.file.as_str(), from.frames), (r"textures\Fire", r"textures-4x\Fire", 2));

    let before = library.textures().len();
    let (made, bytes) = library.insert_made(&from, model_png().frames).unwrap();
    // 2 x 2 and its MIP level, and the second frame's 2 x 2
    assert_eq!((bytes, library.textures().len()), (4 * (4 + 1 + 4), before + 2));
    let shown = |texture| library.animated().resolve(MaterialTexture::current(texture));
    let (own, layered) = (shown(fire).unwrap(), shown(made).unwrap());
    assert_eq!((own.1, layered.1), (stage, stage));
    assert_ne!(own.0, layered.0);

    library.remove_made(made);
    assert_eq!((shown(made), shown(fire)), (None, Some(own)));
    assert_eq!(library.textures().len(), before);
    assert_eq!(library.made_from(made), None);
}

/// The decoded levels of every texture drawn so far once took as much memory again as the textures on the device.
#[test]
fn an_uploaded_texture_drops_its_decoded_levels() {
    let Some(gpu) = crate::renderer::test_gpu::fallback() else { return };
    let library = TextureLibrary::default();
    let load = TextureLoad { mip_maps: true, ..TextureLoad::default() };
    let top = Image { width: 4, height: 2, rgba: vec![7; 32] };
    let id = library.textures().insert(top, load);
    let decoded = match &library.textures().table.get(id).unwrap().pixels {
        Pixels::Decoded(levels) => Arc::downgrade(levels),
        Pixels::Uploaded(_) => panic!("nothing drew it"),
    };

    let first = library.views(&gpu.device, &gpu.queue, [Some(id)]);
    assert!(decoded.upgrade().is_none());
    let second = library.views(&gpu.device, &gpu.queue, [Some(id)]);
    assert_eq!(first.get(Some(id)), second.get(Some(id)), "uploaded once");
    assert!(second.mip_mapped(Some(id)));
    assert_eq!(library.textures().size(id), Some((4, 2)));
}

#[test]
fn a_texture_knows_whether_every_texel_is_opaque() {
    let image = |alpha: &[u8]| Image {
        width: alpha.len() as u32,
        height: 1,
        rgba: alpha.iter().flat_map(|&a| [9, 9, 9, a]).collect(),
    };
    let mut many = vec![255; 5000];
    assert!(image(&many).opaque());
    many[4999] = 254;
    assert!(!image(&many).opaque());
    let opaque = |alpha: &[u8], load| Texture::new(levels(image(alpha), load)).opaque;
    let chain = TextureLoad { mip_maps: true, ..TextureLoad::default() };
    assert!(opaque(&[255; 8], chain), "every level of the chain");
    assert!(!opaque(&[255, 255, 255, 0], chain));
    assert!(opaque(&[255, 255, 255, 0], TextureLoad { opaque: true, ..chain }), "loaded without its alpha");
    let keyed = levels(image(&[255; 4]).with_color_key([9, 9, 9]), TextureLoad::default());
    assert!(!Texture::new(keyed).opaque, "the colour key's holes");
}
