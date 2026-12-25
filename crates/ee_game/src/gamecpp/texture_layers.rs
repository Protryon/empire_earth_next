//! The mods' texture layers on the units that are drawn (docs/MODS.md "Texture layers"): the texture a unit type has
//! for its player, in place of its graphic object's.
//!
//! A layered texture is made at its first drawing, on a thread of its own: until then the unit has its own texture. It
//! is made of the file that one was loaded from, so it has the size of the texture pack in use. The ones that nothing
//! draws any more go, the oldest first, when they take more than [`MOST_BYTES`].

use ee_data::traits::{layers_on, LayerMode, TextureLayer};
use ee_render::openformats::find::{find_picture_in_path, find_texture_in_path};
use ee_render::openformats::layers::{lay, Layer};
use ee_render::renderer::textures::{AnimatedTextureId, MadeFrom, TextureLibrary};
use ee_sim::ids::PlayerId;
use ee_sim::World;
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

/// About fifty textures of the 4x pack, of 1024 x 1024 with their MIP levels.
const MOST_BYTES: usize = 256 << 20;
/// Textures that mods lay nothing on are remembered too. This many of all.
const MOST_ENTRIES: usize = 2048;
/// How many frames a texture is kept after it was drawn last, however much memory all take.
const KEPT_FRAMES: u32 = 120;

/// What of a layer changes the texture.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Coat {
    name: String,
    mode: LayerMode,
    color: Option<[u8; 3]>,
}

/// The coats of a unit in their order: at least one.
type Coats = Arc<[Coat]>;
/// A graphic object's texture and what is laid on it.
type Key = (AnimatedTextureId, Coats);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Made {
    Waiting,
    /// No layer has a picture for this texture.
    Plain,
    Ready {
        texture: AnimatedTextureId,
        bytes: usize,
    },
}

struct Entry {
    made: Made,
    /// The frame it was drawn in last.
    drawn: u32,
}

#[derive(Default)]
struct Layered {
    /// The textures that the entries are of: another renderer has others.
    library: Option<Arc<TextureLibrary>>,
    entries: HashMap<Key, Entry>,
    frame: u32,
    /// Whether the running mods lay anything.
    any: bool,
    /// This frame's coats, by the player's number and the unit type.
    coats: HashMap<(PlayerId, i32), Option<Coats>>,
}

struct Job {
    library: Arc<TextureLibrary>,
    key: Key,
}

/// A job that is done, with the texture and its size, or none when no layer has a picture for it.
type Done = (Job, Option<(AnimatedTextureId, usize)>);

/// The thread that makes the textures. It ends with the graphics thread, which has the other ends.
struct Maker {
    wanted: mpsc::Sender<Job>,
    done: mpsc::Receiver<Done>,
}

impl Maker {
    fn start() -> Self {
        let (wanted, jobs) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("texture layers".into())
            .spawn(move || {
                for job in jobs {
                    let made = job.library.made_from(job.key.0).and_then(|from| make(&job.library, &from, &job.key.1));
                    if finished.send((job, made)).is_err() {
                        break;
                    }
                }
            })
            .expect("a thread for the texture layers");
        Self { wanted, done }
    }
}

/// The layered textures and the thread that makes them, from the first one on. The graphics thread's: it takes what is
/// made at a frame's start.
#[derive(Default)]
pub(crate) struct TextureLayers {
    layered: Layered,
    maker: Option<Maker>,
}

/// The texture with the layers laid on it, and its size in bytes. None when no layer has a picture for it.
fn make(library: &TextureLibrary, from: &MadeFrom, coats: &[Coat]) -> Option<(AnimatedTextureId, usize)> {
    let path = super::startup::data_path();
    let name = from.name.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    let picture = |coat: &Coat, frame: usize| {
        let frame = if frame == 0 { String::new() } else { format!("@{frame}") };
        find_picture_in_path(path.as_deref(), &format!("layers\\{}\\{name}{frame}.png", coat.name))
    };
    let layers: Vec<Layer> = coats
        .iter()
        .map(|coat| Layer {
            mode: coat.mode,
            color: coat.color,
            frames: (0..from.frames).map(|frame| picture(coat, frame)).collect(),
        })
        .filter(|layer| layer.frames.iter().any(Option::is_some))
        .collect();
    if layers.is_empty() {
        return None;
    }
    let start = std::time::Instant::now();
    let mut texture = find_texture_in_path(path.as_deref(), from.file.as_bytes()).ok()?;
    texture.frames.truncate(from.frames);
    lay(&mut texture, &layers);
    let made = library.insert_made(from, texture.frames)?;
    ee_render::renderer::system::log_line(&format!(
        "texture layers: {} with {} layer(s), {} KB, in {} ms",
        from.file,
        layers.len(),
        made.1 >> 10,
        start.elapsed().as_millis()
    ));
    Some(made)
}

impl Layered {
    fn begin(&mut self, library: Option<Arc<TextureLibrary>>, any: bool) {
        let same = match (&self.library, &library) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.forget();
            self.library = library;
        }
        (self.frame, self.any) = (self.frame.wrapping_add(1), any);
        self.coats.clear();
        for texture in self.outdated() {
            if let Some(library) = &self.library {
                library.remove_made(texture);
            }
        }
    }

    /// Every texture gone. (A game without layers may follow one with some, in the same renderer.)
    fn forget(&mut self) {
        let library = self.library.take();
        for (_, entry) in self.entries.drain() {
            if let (Made::Ready { texture, .. }, Some(library)) = (entry.made, &library) {
                library.remove_made(texture);
            }
        }
    }

    /// Drops the entries that were not drawn of late, the oldest first, until the rest is small enough -> their
    /// textures.
    fn outdated(&mut self) -> Vec<AnimatedTextureId> {
        let size = |entry: &Entry| if let Made::Ready { bytes, .. } = entry.made { bytes } else { 0 };
        let mut bytes: usize = self.entries.values().map(size).sum();
        if bytes <= MOST_BYTES && self.entries.len() <= MOST_ENTRIES {
            return Vec::new();
        }
        let age = |entry: &Entry| self.frame.wrapping_sub(entry.drawn);
        let mut old: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| age(entry) > KEPT_FRAMES && entry.made != Made::Waiting)
            .map(|(key, entry)| (age(entry), key.clone()))
            .collect();
        old.sort_by_key(|(age, _)| std::cmp::Reverse(*age));
        let mut gone = Vec::new();
        for (_, key) in old {
            if bytes <= MOST_BYTES && self.entries.len() <= MOST_ENTRIES {
                break;
            }
            if let Some(Entry { made: Made::Ready { texture, bytes: size }, .. }) = self.entries.remove(&key) {
                bytes -= size;
                gone.push(texture);
            }
        }
        gone
    }

    /// The texture for the key, when it is made. The second: it is to be made.
    fn texture(&mut self, key: Key) -> (Option<AnimatedTextureId>, bool) {
        let mut is_new = false;
        let frame = self.frame;
        let entry = self.entries.entry(key).or_insert_with(|| {
            is_new = true;
            Entry { made: Made::Waiting, drawn: frame }
        });
        entry.drawn = frame;
        (if let Made::Ready { texture, .. } = entry.made { Some(texture) } else { None }, is_new)
    }

    fn finish(&mut self, library: &Arc<TextureLibrary>, key: &Key, made: Option<(AnimatedTextureId, usize)>) {
        let is_ours = self.library.as_ref().is_some_and(|own| Arc::ptr_eq(own, library));
        match (self.entries.get_mut(key).filter(|_| is_ours), made) {
            (Some(entry), Some((texture, bytes))) => entry.made = Made::Ready { texture, bytes },
            (Some(entry), None) => entry.made = Made::Plain,
            (None, Some((texture, _))) => library.remove_made(texture),
            (None, None) => {}
        }
    }
}

/// The layers of a player's unit type now, those of its graphic object's texture among them or not.
fn coats(player: PlayerId, unit_type: i32, world: &World) -> Option<Coats> {
    if player.raw() == 0 {
        return None; // nature has none
    }
    let layers = world.texture_layers(world.player(player)?, everyones());
    let coat = |l: &&TextureLayer| Coat { name: l.name.clone(), mode: l.mode, color: l.color };
    let coats: Vec<Coat> = layers_on(unit_type, &layers).iter().map(coat).collect();
    (!coats.is_empty()).then(|| coats.into())
}

fn everyones() -> &'static [TextureLayer] {
    &crate::mods::active().layers
}

impl TextureLayers {
    /// A frame's lists are filled from here on.
    pub(crate) fn begin_frame(&mut self, library: &Arc<TextureLibrary>, world: &World) {
        let any = !everyones().is_empty() || world.has_texture_layers();
        // (a game without layers holds nothing of them)
        if any || self.layered.library.is_some() {
            self.layered.begin(any.then(|| library.clone()), any);
        }
        self.take_made();
    }

    fn take_made(&mut self) {
        for (Job { library, key }, made) in self.maker.iter().flat_map(|maker| maker.done.try_iter()) {
            self.layered.finish(&library, &key, made);
        }
    }

    /// The texture that a unit is drawn with in place of `own`, the one it has without layers; None: with that one.
    pub(crate) fn texture_for(
        &mut self,
        player: PlayerId,
        unit_type: i32,
        own: AnimatedTextureId,
        world: &World,
    ) -> Option<AnimatedTextureId> {
        let l = &mut self.layered;
        if !l.any {
            return None;
        }
        let coats = l.coats.entry((player, unit_type)).or_insert_with(|| coats(player, unit_type, world)).clone()?;
        self.texture((own, coats))
    }

    /// The texture for the key when it is made; the first who asks has it made.
    fn texture(&mut self, key: Key) -> Option<AnimatedTextureId> {
        let (texture, is_new) = self.layered.texture(key.clone());
        if let Some(library) = self.layered.library.clone().filter(|_| is_new) {
            // (a thread that ended makes nothing more: the unit keeps its own texture)
            let _ = self.maker.get_or_insert_with(Maker::start).wanted.send(Job { library, key });
        }
        texture
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::png::{PngFrame, PngTexture};
    use ee_render::renderer::texture_blocks::TextureFile;
    use ee_render::renderer::texture_files::{TexturePack, TextureRequest};
    use ee_render::renderer::textures::{TextureSource, TextureStage};
    use ee_render::scene::draw_names::TextureLoading;

    fn picture() -> PngTexture {
        PngTexture {
            width: 1,
            height: 1,
            frames: vec![PngFrame { width: 1, height: 1, channels: 3, pixels: vec![1, 2, 3] }],
        }
    }

    /// Every name is the one picture.
    struct OnePicture;

    impl TextureSource for OnePicture {
        fn pack(&self) -> TexturePack {
            TexturePack::default()
        }
        fn read(&self, _: &str) -> Option<TextureFile> {
            Some(picture().into())
        }
        fn picture(&self, _: &str) -> Option<TextureFile> {
            Some(picture().into())
        }
    }

    fn library() -> (Arc<TextureLibrary>, AnimatedTextureId) {
        let library = Arc::new(TextureLibrary::new(Box::new(OnePicture)));
        let request = TextureRequest {
            pixel_depth: 32,
            has_alpha: false,
            mip_maps: false,
            drop_levels: 0,
            frame_format: 0,
            use_pack: false,
        };
        let load = library.load("textures\\x", &TextureLoading { request, stage: TextureStage::default() });
        (library, load.unwrap())
    }

    fn key(own: AnimatedTextureId, name: &str) -> Key {
        (own, [Coat { name: name.into(), mode: LayerMode::Paint, color: None }].into())
    }

    /// As the thread does it, with a size of its own choice.
    fn made(layered: &mut Layered, library: &Arc<TextureLibrary>, key: &Key, bytes: usize) -> AnimatedTextureId {
        let (texture, _) = library.insert_made(&library.made_from(key.0).unwrap(), picture().frames).unwrap();
        layered.finish(library, key, Some((texture, bytes)));
        texture
    }

    #[test]
    fn a_texture_is_asked_for_once_and_there_when_it_is_made() {
        let (library, own) = library();
        let mut layered = Layered::default();
        layered.begin(Some(library.clone()), true);
        let (one, other) = (key(own, "one"), key(own, "other"));
        assert_eq!(layered.texture(one.clone()), (None, true));
        assert_eq!(layered.texture(one.clone()), (None, false));
        assert_eq!(layered.texture(other.clone()), (None, true));
        let texture = made(&mut layered, &library, &one, 4);
        layered.finish(&library, &other, None);
        layered.begin(Some(library.clone()), true);
        assert_eq!(layered.texture(one), (Some(texture), false));
        assert_eq!(layered.texture(other), (None, false), "no layer has a picture for it: not asked again");
    }

    #[test]
    fn the_thread_s_answer_is_taken_at_a_frame_s_start() {
        let (library, own) = library();
        let mut layers = TextureLayers::default();
        layers.layered.begin(Some(library.clone()), true);
        let key = key(own, "no such layer");
        assert_eq!(layers.texture(key.clone()), None);
        let made = |layers: &TextureLayers| layers.layered.entries[&key].made;
        assert_eq!(made(&layers), Made::Waiting);
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while made(&layers) == Made::Waiting {
            assert!(std::time::Instant::now() < patience, "the thread answers");
            std::thread::sleep(std::time::Duration::from_millis(1));
            layers.take_made();
        }
        assert_eq!(made(&layers), Made::Plain);
        // the thread ends when nobody has the layers any more
        let maker = layers.maker.take().unwrap();
        drop(layers);
        drop(maker.wanted);
        assert!(maker.done.recv().is_err());
    }

    #[test]
    fn the_textures_drawn_longest_ago_go_when_all_are_too_large() {
        let (library, own) = library();
        let mut layered = Layered::default();
        layered.begin(Some(library.clone()), true);
        let keys = ["a", "b", "c"].map(|name| key(own, name));
        for key in &keys {
            layered.texture(key.clone());
            made(&mut layered, &library, key, MOST_BYTES / 2);
        }
        let count = || library.animated().len();
        layered.begin(Some(library.clone()), true);
        assert_eq!((layered.entries.len(), count()), (3, 4), "all of them were drawn a moment ago");
        for _ in 0..=KEPT_FRAMES {
            layered.texture(keys[0].clone());
            layered.begin(Some(library.clone()), true);
        }
        assert_eq!((layered.entries.len(), count()), (2, 3), "one is enough");
        assert!(layered.entries.contains_key(&keys[0]));

        // what is made for an entry that is gone, or for another renderer, goes at once
        let gone = key(own, "gone");
        made(&mut layered, &library, &gone, 4);
        assert_eq!(count(), 3);
        layered.begin(None, false);
        made(&mut layered, &library, &keys[0], 4);
        assert_eq!((layered.entries.len(), count()), (0, 1), "only the unit's own is left");
    }
}
