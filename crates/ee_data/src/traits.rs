//! What the running mods say of civilizations (docs/MODS.md "Civilizations"): the traits that civilizations with a tag
//! have, the tags of the premade ones, and the premade ones that mods add. `ee_mods` fills it, the simulation reads it.
//! Without mods it is empty. The texture layers are here too, since a trait may have some: only the drawing reads them.

use crate::ids::{CivUpgrade, ClassId};

/// Everything of it, in the order the mods declared it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CivilizationMods {
    pub traits: Vec<Trait>,
    /// The tags mods gave premade civilizations: the premade's key (`tag_key` of its file's name) and the tag's.
    pub tags: Vec<(String, String)>,
    pub declared: Vec<DeclaredCivilization>,
    /// Each premade civilization's file name and its upgrades' numbers, sorted: by them the game knows which one a
    /// player has. The game reads them from the files, when a mod says something of civilizations.
    pub premades: Vec<(String, Vec<CivUpgrade>)>,
    /// The civilization builder's categories that mods add, after the game's own.
    pub categories: Vec<AddedCategory>,
}

/// A category of the civilization builder's whose upgrades each give a mod's trait.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddedCategory {
    /// Names it in a civilization's file.
    pub id: String,
    /// The string that names it.
    pub name: i32,
    pub powers: Vec<AddedPower>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedPower {
    /// Its attribute's id (civbuilder.yaml), which names it in a civilization's file.
    pub id: String,
    /// The level of that attribute, which no other upgrade has.
    pub level: i32,
    /// In the builder's points.
    pub cost: i32,
}

impl AddedPower {
    /// The cost as a level's bonus, of which the game takes the hundredfold, rounded in one place and cut in another.
    pub fn bonus(&self) -> f32 {
        let bonus = self.cost as f32 / 100.0;
        if ((bonus * 100.0) as i32) < self.cost {
            bonus.next_up()
        } else {
            bonus
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trait {
    /// Names it among all mods' traits, and in a saved game: `<mod's id>/<name>`.
    pub name: String,
    /// The keys of the tags that give it.
    pub tags: Vec<String>,
    /// The level of the upgrade that gives it: it is a power of a mod's category.
    pub level: Option<i32>,
    pub replacements: Vec<Replacement>,
    pub looks: Vec<Look>,
    pub layers: Vec<TextureLayer>,
    pub retextures: Vec<Retexture>,
}

/// A unit that a player has in the place of another, by their unit types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub old: ClassId,
    pub new: ClassId,
    /// The row of dbbuttons with the new unit's picture at the old one's place; None when one of them has no button.
    pub button: Option<i32>,
    /// The string that names an upgrade into the new unit.
    pub upgrade_name: Option<i32>,
}

/// A unit drawn as something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub unit: ClassId,
    pub model: LookModel,
    /// The epochs it is drawn so in, by their places, in order.
    pub epochs: Vec<i32>,
    /// The row of dbbuttons with the other unit's picture at this one's place.
    pub button: Option<i32>,
}

/// A unit drawn with another texture on the parts that have its graphic's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retexture {
    pub unit: ClassId,
    /// The texture's name as the tables have one (`textures\\name`), without an extension.
    pub texture: String,
    /// The epochs it is drawn so in, by their places, in order.
    pub epochs: Vec<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookModel {
    /// The model of another unit type.
    Unit(ClassId),
    /// A row of dbgraphics.
    Graphic(i32),
}

/// How a texture layer changes the texels it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerMode {
    /// Their mean becomes the colour.
    Recolor,
    /// Times the colour, or the layer's own.
    Multiply,
    /// The colour, or the layer's own, in their place.
    Paint,
    /// Times the colour, of which 128 changes nothing.
    Scale,
    /// The colour, as much lighter and darker as they were.
    Tone,
}

impl LayerMode {
    pub const ALL: [Self; 5] = [Self::Recolor, Self::Multiply, Self::Paint, Self::Scale, Self::Tone];

    pub fn word(self) -> &'static str {
        match self {
            Self::Recolor => "recolor",
            Self::Multiply => "multiply",
            Self::Paint => "paint",
            Self::Scale => "scale",
            Self::Tone => "tone",
        }
    }

    pub fn needs_color(self) -> bool {
        matches!(self, Self::Recolor | Self::Scale | Self::Tone)
    }
}

/// A picture laid on the textures of a player's units: `Data/Layers/<name>/<the texture's name>.png`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextureLayer {
    /// Its folder, in lower case.
    pub name: String,
    pub mode: LayerMode,
    pub color: Option<[u8; 3]>,
    /// The unit types it is for; empty: all.
    pub units: Vec<i32>,
    /// The epochs it is drawn in, by their places, in order.
    pub epochs: Vec<i32>,
}

/// What a mod's handler chose for a player of the layers of a name, in place of every declared one of that name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenLayer {
    pub name: String,
    /// None: the player has no layer of that name.
    pub laid: Option<TextureLayer>,
}

/// What a handler asks for the layers of a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerChoice {
    Laid(TextureLayer),
    Hidden,
    /// As the traits and `ee.texture_layer` say.
    Declared,
}

/// The layers a player has in an epoch, in the order they are laid: the chosen ones, its `traits`', then those that
/// every player has.
pub fn layers_of<'a>(
    epoch: i32,
    chosen: &'a [ChosenLayer],
    traits: &[&'a Trait],
    everyone: &'a [TextureLayer],
) -> Vec<&'a TextureLayer> {
    let declared = traits.iter().flat_map(|t| &t.layers).chain(everyone);
    let declared = declared.filter(|l| !chosen.iter().any(|c| c.name == l.name));
    let all = chosen.iter().filter_map(|c| c.laid.as_ref()).chain(declared);
    all.filter(|l| l.epochs.contains(&epoch)).collect()
}

/// Those of a player's layers that a unit type has: of each name the first that is for it.
pub fn layers_on<'a>(unit: i32, layers: &[&'a TextureLayer]) -> Vec<&'a TextureLayer> {
    let mut on: Vec<&TextureLayer> = Vec::new();
    for layer in layers {
        if (layer.units.is_empty() || layer.units.contains(&unit)) && !on.iter().any(|l| l.name == layer.name) {
            on.push(layer);
        }
    }
    on
}

/// A premade civilization that no file of the game's holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclaredCivilization {
    /// Its file's name, without the extension.
    pub file: String,
    /// What the file would hold: a keyed text.
    pub text: Vec<u8>,
    /// The first and the last epoch, by their places, in which computer players take it.
    pub computers: Option<(i32, i32)>,
}

/// A tag, or a premade civilization's file name, as tags are compared: in lower case, an underscore for each space.
pub fn tag_key(tag: &str) -> String {
    tag.to_ascii_lowercase().replace(' ', "_")
}

impl CivilizationMods {
    pub const fn none() -> Self {
        Self {
            traits: Vec::new(),
            tags: Vec::new(),
            declared: Vec::new(),
            premades: Vec::new(),
            categories: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.traits.is_empty() && self.tags.is_empty() && self.declared.is_empty()
    }

    /// The text of the added civilization of that file name.
    pub fn file(&self, name: &[u8]) -> Option<&[u8]> {
        let declared = self.declared.iter().find(|d| d.file.as_bytes().eq_ignore_ascii_case(name));
        declared.map(|d| d.text.as_slice())
    }

    /// The file name of the premade civilization with exactly these upgrades, in any order.
    pub fn premade_of(&self, upgrades: &[CivUpgrade]) -> Option<&str> {
        let mut sorted = upgrades.to_vec();
        sorted.sort_unstable();
        self.premades.iter().find(|(_, own)| !own.is_empty() && *own == sorted).map(|(file, _)| file.as_str())
    }

    /// The tags of a premade civilization, by its file's name: that name, and what mods gave it.
    pub fn tags_of(&self, premade: &str) -> Vec<String> {
        let own = tag_key(premade);
        let given = self.tags.iter().filter(|(file, _)| *file == own).map(|(_, tag)| tag.clone());
        std::iter::once(own.clone()).chain(given).collect()
    }

    /// The traits that these tags give.
    pub fn traits_of(&self, tags: &[String]) -> Vec<&Trait> {
        self.traits.iter().filter(|t| t.tags.iter().any(|tag| tags.contains(tag))).collect()
    }

    /// The names of the civilizations that computer players may take in an epoch.
    pub fn for_computers(&self, epoch: i32) -> impl Iterator<Item = &str> {
        let fits = move |d: &&DeclaredCivilization| d.computers.is_some_and(|(from, to)| (from..=to).contains(&epoch));
        self.declared.iter().filter(fits).map(|d| d.file.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_premade_civilization_has_its_file_s_name_and_what_mods_give_it() {
        let named = |name: &str, tag: &str| Trait { name: name.into(), tags: vec![tag.into()], ..Default::default() };
        let mods = CivilizationMods {
            traits: vec![named("a/1", "great_britain"), named("a/2", "asian"), named("a/3", "island")],
            tags: vec![("great_britain".into(), "island".into()), ("japan".into(), "island".into())],
            ..Default::default()
        };
        let tags = mods.tags_of("Great Britain");
        assert_eq!(tags, ["great_britain", "island"]);
        assert_eq!(mods.traits_of(&tags).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["a/1", "a/3"]);
        assert_eq!(mods.traits_of(&mods.tags_of("China")).len(), 0);
    }

    #[test]
    fn a_power_s_cost_comes_back_whole() {
        for cost in 1..=100_000 {
            let bonus = AddedPower { id: String::new(), level: 61, cost }.bonus() * 100.0;
            assert_eq!((bonus as i32, bonus.round_ties_even() as i32), (cost, cost));
        }
    }

    #[test]
    fn a_unit_has_the_first_layer_of_each_name_that_is_for_it() {
        let layer = |name: &str, red: u8, units: &[i32], epochs: &[i32]| TextureLayer {
            name: name.into(),
            mode: LayerMode::Paint,
            color: Some([red, 0, 0]),
            units: units.to_vec(),
            epochs: epochs.to_vec(),
        };
        let reds = |layers: &[&TextureLayer]| layers.iter().map(|l| l.color.unwrap()[0]).collect::<Vec<_>>();
        let of = |layers: Vec<TextureLayer>| Trait { layers, ..Default::default() };
        let one = of(vec![layer("skin", 1, &[7], &[2, 3]), layer("skin", 2, &[], &[3]), layer("cloth", 3, &[], &[3])]);
        let everyone = [layer("skin", 4, &[], &[3]), layer("dirt", 5, &[], &[3])];
        let all = layers_of(3, &[], &[&one], &everyone);
        assert_eq!(reds(&all), [1, 2, 3, 4, 5]);
        assert_eq!((reds(&layers_on(7, &all)), reds(&layers_on(8, &all))), (vec![1, 3, 5], vec![2, 3, 5]));
        assert_eq!(reds(&layers_of(2, &[], &[&one], &everyone)), [1]);

        // a choice stands for every layer of its name, in any epoch and for any unit
        let choice = |name: &str, laid| ChosenLayer { name: name.into(), laid };
        let chosen = [choice("skin", Some(layer("skin", 9, &[7], &[3]))), choice("dirt", None)];
        let all = layers_of(3, &chosen, &[&one], &everyone);
        assert_eq!((reds(&layers_on(7, &all)), reds(&layers_on(8, &all))), (vec![9, 3], vec![3]));
        assert!(layers_of(2, &chosen, &[&one], &everyone).is_empty());
    }

    #[test]
    fn computers_take_an_added_civilization_in_its_epochs() {
        let of = |file: &str, computers| DeclaredCivilization { file: file.into(), text: b"x".to_vec(), computers };
        let mods =
            CivilizationMods { declared: vec![of("Inca", Some((2, 4))), of("Moors", None)], ..Default::default() };
        assert_eq!([1, 2, 4, 5].map(|epoch| mods.for_computers(epoch).count()), [0, 1, 1, 0]);
        assert!(mods.file(b"INCA").is_some() && mods.file(b"Persia").is_none() && !mods.is_empty());
    }
}
