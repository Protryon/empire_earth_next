//! The textures that the mods give units (`ee.retexture`, a trait's `retexture`): a unit of a player's is drawn with
//! another texture on the parts that have its graphic's own.
//!
//! What a player's units are drawn with follows from the player's traits and its epoch; it is worked out once a frame
//! for each player and unit class on the screen. The pictures are read by a thread of their own, not while a frame is
//! made: until one is there, the unit has its own texture.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{mpsc, Arc, Weak};

use crate::gamecpp::texture_layers::TextureLayers;
use ee_data::traits::Retexture;
use ee_render::gfx::effect_reads::Gobj;
use ee_render::renderer::textures::{AnimatedTextureId, TextureLibrary};
use ee_sim::ids::PlayerId;
use ee_sim::World;

/// Whether a mod gives any unit another texture.
fn any() -> bool {
    static ANY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ANY.get_or_init(|| {
        let mods = super::active();
        !mods.retextures.is_empty() || mods.civilizations.traits.iter().any(|t| !t.retextures.is_empty())
    })
}

/// The texture of a unit class: the first of the player's traits' that covers it in the epoch, else of everyone's.
fn chosen<'a>(all: impl IntoIterator<Item = &'a Retexture>, class: i32, epoch: i32) -> Option<&'a str> {
    let covers = |r: &&Retexture| r.unit == class && r.epochs.contains(&epoch);
    all.into_iter().find(covers).map(|r| r.texture.as_str())
}

/// The layers go on the texture that the mods give (`given`), else on the unit's own.
fn layered<T: Copy>(own: Option<T>, given: Option<T>, lay: impl FnOnce(T) -> Option<T>) -> Option<T> {
    given.or(own).and_then(lay).or(given)
}

/// The textures that the mods give units, as far as units were drawn with them. The graphics thread's.
#[derive(Default)]
pub(crate) struct ModTextures {
    given: Given,
    layers: TextureLayers,
}

/// The textures of the units of one frame.
pub(crate) struct UnitTextures<'a> {
    textures: RefCell<&'a mut ModTextures>,
    /// None when no mod gives a unit another texture.
    library: Option<Arc<TextureLibrary>>,
    /// By player and unit class, as far as a unit was drawn.
    names: RefCell<BTreeMap<(PlayerId, i32), Option<String>>>,
}

impl<'a> UnitTextures<'a> {
    /// A frame's lists are filled from here on.
    pub(crate) fn of_frame(textures: &'a mut ModTextures, library: &Arc<TextureLibrary>, world: &World) -> Self {
        textures.given.take_read();
        textures.layers.begin_frame(library, world);
        Self { textures: RefCell::new(textures), library: any().then(|| library.clone()), names: RefCell::default() }
    }

    /// What a unit is drawn with in the place of `own`, which its graphic has for the part that is drawn (`None`: that
    /// one): the mods' texture for it, and the layers laid on that. A unit without a player has its own texture.
    pub(crate) fn drawn(
        &self,
        world: &World,
        player: Option<PlayerId>,
        class: i32,
        graphic: &Gobj,
        own: Option<AnimatedTextureId>,
    ) -> Option<AnimatedTextureId> {
        let player = player?;
        let given = own.and_then(|own| self.of_unit(world, player, class, graphic, own));
        layered(own, given, |under| self.textures.borrow_mut().layers.texture_for(player, class, under, world))
    }

    fn of_unit(
        &self,
        world: &World,
        player: PlayerId,
        class: i32,
        graphic: &Gobj,
        own: AnimatedTextureId,
    ) -> Option<AnimatedTextureId> {
        let library = self.library.as_ref().filter(|_| graphic.shared_texture() == Some(own))?;
        let mut names = self.names.borrow_mut();
        let name = names.entry((player, class)).or_insert_with(|| Self::name(world, player, class)).as_deref()?;
        let fields = graphic.fields();
        self.textures.borrow_mut().given.texture(
            library,
            name,
            (fields.has_alpha, fields.create_mip_maps, fields.mip_map_bias),
        )
    }

    fn name(world: &World, player: PlayerId, class: i32) -> Option<String> {
        let player = world.player(player)?;
        let tree = ee_sim::tech::nodes::active_tree(world, player.handle())?;
        let epoch = world.tech().tree_fields(tree).current_epoch;
        let traits = world.player_traits(player);
        let all = traits.into_iter().flat_map(|t| &t.retextures).chain(&super::active().retextures);
        chosen(all, class, epoch).map(str::to_string)
    }
}

/// What a thread that read a picture found.
struct Read {
    library: Weak<TextureLibrary>,
    name: String,
    texture: Option<AnimatedTextureId>,
}

/// The textures read so far for one library, by their names: None while one is read, and for one that is not there.
struct Given {
    library: Weak<TextureLibrary>,
    textures: BTreeMap<String, Option<AnimatedTextureId>>,
    /// for the threads that read, and what they read since the last frame
    answer: mpsc::Sender<Read>,
    read: mpsc::Receiver<Read>,
}

impl Default for Given {
    fn default() -> Self {
        let (answer, read) = mpsc::channel();
        Self { library: Weak::new(), textures: BTreeMap::new(), answer, read }
    }
}

impl Given {
    fn take_read(&mut self) {
        for Read { library, name, texture } in self.read.try_iter() {
            if library.ptr_eq(&self.library) {
                self.textures.insert(name, texture);
            }
        }
    }

    /// The texture of that name, once its picture is read: the first who asks has it read, as the graphic loads its own.
    fn texture(
        &mut self,
        library: &Arc<TextureLibrary>,
        name: &str,
        (has_alpha, mip_maps, mip_bias): (bool, bool, f32),
    ) -> Option<AnimatedTextureId> {
        if self.library.as_ptr() != Arc::as_ptr(library) {
            (self.library, self.textures) = (Arc::downgrade(library), BTreeMap::new());
        }
        if let Some(texture) = self.textures.get(name) {
            return *texture;
        }
        self.textures.insert(name.to_string(), None);
        let (library, name, answer) = (library.clone(), name.to_string(), self.answer.clone());
        let load = crate::gamecpp::global_objects::with_settings(|p| {
            let detail = (p.texture_bit_depth as u32, p.mip_levels_to_drop);
            ee_render::gfx::gobj_media::object_texture_load(detail, has_alpha, mip_maps, mip_bias)
        });
        let started = std::thread::Builder::new().name("mods' textures".into()).spawn(move || {
            let texture = crate::gamecpp::ro_models::load_animated(&library, &name, &load);
            if texture.is_none() {
                super::running::tell(vec![format!(
                    "the texture {name} cannot be read: its units are drawn with their own"
                )]);
            }
            // (nobody takes it when the graphics thread is gone, and the library with it)
            let _ = answer.send(Read { library: Arc::downgrade(&library), name, texture });
        });
        if let Err(why) = started {
            super::running::tell(vec![format!("the mods' textures are not read: {why}")]);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_lie_on_the_texture_that_the_unit_is_drawn_with() {
        // (a layered texture is its base with a mark)
        let lay = |under: &'static str| match under {
            "own" => Some("own, layered"),
            "given" => Some("given, layered"),
            _ => None,
        };
        assert_eq!(layered(Some("own"), Some("given"), lay), Some("given, layered"));
        assert_eq!(layered(Some("own"), None, lay), Some("own, layered"));
        assert_eq!(layered(Some("own"), Some("without layers"), lay), Some("without layers"));
        assert_eq!(layered(Some("without layers"), None, lay), None);
        assert_eq!(layered(None, None, lay), None);
    }

    #[test]
    fn a_texture_that_was_read_is_there_from_the_next_frame_on() {
        let library = Arc::new(TextureLibrary::default());
        let mut given = Given { library: Arc::downgrade(&library), ..Given::default() };
        given.textures.insert("a".into(), None);
        let texture = AnimatedTextureId::from_raw(7);
        let read = |library: &Arc<TextureLibrary>, name: &str| Read {
            library: Arc::downgrade(library),
            name: name.into(),
            texture,
        };
        given.answer.send(read(&library, "a")).unwrap();
        // (of another renderer, which is gone)
        given.answer.send(read(&Arc::default(), "b")).unwrap();
        let ask = |given: &mut Given| given.texture(&library, "a", (false, false, 0.0));
        assert_eq!(ask(&mut given), None);
        given.take_read();
        assert_eq!(ask(&mut given), texture);
        assert_eq!(given.textures.len(), 1);
    }

    #[test]
    fn the_first_texture_that_covers_the_unit_in_the_epoch_is_drawn() {
        let of = |unit, texture: &str, epochs: &[i32]| Retexture {
            unit,
            texture: texture.to_string(),
            epochs: epochs.to_vec(),
        };
        let all = [of(1, "a", &[2, 3]), of(1, "b", &[3, 4]), of(2, "c", &[0])];
        let cases = [((1, 3), Some("a")), ((1, 4), Some("b")), ((1, 5), None), ((2, 0), Some("c")), ((3, 0), None)];
        for ((class, epoch), want) in cases {
            assert_eq!(chosen(&all, class, epoch), want);
        }
    }
}
