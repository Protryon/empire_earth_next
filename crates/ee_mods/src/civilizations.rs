//! What scripts say of civilizations: `ee.trait`, `ee.civilization_tag`, `ee.civilization(file):tag(tag)`,
//! `ee.add_civilization` and `ee.civ_builder`. The simulation has no part in reading them: when every mod has run, `resolve` gives them in
//! the numbers the game holds (`ee_data::traits`).

use crate::database::{Database, TECH_TREE, UNITS};
use crate::kinds::KindId;
use crate::manifest::{find_file, Mod};
use crate::table::{ModTable, Serial, Value};
use crate::things::{Arg, Done, Key, RowRef, Things, EPOCH_GIVEN};
use crate::upgrade_line::{technology, BUTTONS};
use ee_data::ids::ClassId;
use ee_data::node::{Kind, Node};
use ee_data::traits::{
    tag_key, AddedCategory, AddedPower, CivilizationMods, DeclaredCivilization, LayerMode, Look, LookModel,
    Replacement, Retexture, TextureLayer, Trait,
};
use std::collections::BTreeMap;
use std::fs;

pub const PREMADES: &str = "dbpremadecivs";
const CATEGORIES: &str = "dbcivilization";
const GRAPHICS: &str = "dbgraphics";
/// How many letters a premade civilization's file name has at most.
const LONGEST_FILE: usize = 99;
const POWERS_LABEL: &str = "Special Powers";
/// What a power of a mod's may cost, in the civilization builder's points.
const COSTS: std::ops::RangeInclusive<f64> = 1.0..=100_000.0;
/// The first level of the civilization builder's that a mod's power can have.
const FIRST_LEVEL: i64 = 61;
/// How many bits of an upgrade's number in a civilization file are its level's.
const LEVEL_BITS: u32 = 6;

/// What the mods have declared so far. A mod that fails takes its own back with it: this is copied before each runs.
#[derive(Clone, Debug, Default)]
pub struct Declarations {
    traits: Vec<Declared>,
    tags: Vec<(String, String)>,
    civilizations: Vec<Civilization>,
    /// The texture layers of every player, each with its mod's folder.
    layers: Vec<(String, Laid)>,
    /// The premade civilizations scripts have a handle of, by their files' names.
    named: Vec<String>,
    categories: Vec<DeclaredCategory>,
    pub roles: crate::roles::DeclaredRoles,
    /// The retextures that every player has (`ee.retexture`), in the mods' order.
    retextures: Vec<Painted>,
    pub camera: CameraShape,
    /// The map sizes that scripts added (`rules`): the mod's id, and the name.
    pub map_sizes: Vec<(String, String)>,
    /// The forms and controls of the mods' own screens (`ee.ui`).
    pub screens: crate::ui::Rows,
}

/// `ee.civ_builder.category(name)`
#[derive(Clone, Debug)]
struct DeclaredCategory {
    /// The mod's id.
    owner: String,
    name: String,
    /// The string that names it.
    title: i64,
}

/// What makes a trait an upgrade of the civilization builder's.
#[derive(Clone, Copy, Debug)]
struct Power {
    /// Its category's place among the declared.
    category: usize,
    cost: i64,
    /// The string that names it.
    title: i64,
}

/// What mods say of the camera (`ee.camera_shape`): of each field what the last one said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraShape {
    /// In degrees, in place of the game's 30.
    pub field_of_view: Option<f32>,
    /// How far the normal view goes at the normal zoom, in place of the game's 35.
    pub view_distance: Option<f32>,
    /// Where the fog starts, as a part of the distance at which the view ends.
    pub fog_start: Option<f32>,
}

#[derive(Clone, Debug)]
struct Declared {
    owner: String,
    name: String,
    /// The tag whose own trait it is (`ee.civilization_tag`).
    of_tag: bool,
    tags: Vec<String>,
    replacements: Vec<(RowRef, RowRef)>,
    looks: Vec<Drawn>,
    power: Option<Power>,
    layers: Vec<Laid>,
    retextures: Vec<Painted>,
}

/// A unit with another texture.
#[derive(Clone, Debug)]
struct Painted {
    unit: RowRef,
    texture: String,
    epochs: Epochs,
}

#[derive(Clone, Debug)]
struct Drawn {
    unit: RowRef,
    model: RowRef,
    epochs: Epochs,
}

/// A texture layer, its units and epochs by their rows.
#[derive(Clone, Debug)]
pub struct Laid {
    name: String,
    mode: LayerMode,
    color: Option<[u8; 3]>,
    units: Vec<RowRef>,
    epochs: Epochs,
}

#[derive(Clone, Debug)]
enum Epochs {
    Range(Option<Serial>, Option<Serial>),
    Listed(Vec<Serial>),
}

#[derive(Clone, Debug)]
struct Civilization {
    /// The mod's folder.
    owner: String,
    file: String,
    row: Serial,
    upgrades: Upgrades,
    computers: Option<(Serial, Serial)>,
}

#[derive(Clone, Debug)]
enum Upgrades {
    /// A category's label and the key of the level's name.
    Named(Vec<(String, String)>),
    /// `<category's id>.<attribute's id>`, as a keyed civilization file has them.
    Keyed(Vec<String>),
    /// A category's place and a level, as an old civilization file has them.
    Numbered(Vec<u32>),
}

/// An upgrade that the merged tables have.
struct Upgrade {
    category: Category,
    attribute: String,
    level: i64,
}

#[derive(Clone, Copy)]
struct Category {
    /// Its place among the categories.
    place: usize,
    of: CategoryOf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CategoryOf {
    /// A row of dbcivilization.
    Row(usize),
    /// The special powers', which civbuilder.yaml has.
    Powers,
    /// A mod's, by its place among [`AddedCategories`].
    Added(usize),
}

/// The mods' categories that have a power, with the ids of their powers' attributes, in the builder's order.
#[derive(Clone, Debug, Default)]
struct AddedCategories(Vec<MadeCategory>);

#[derive(Clone, Debug)]
struct MadeCategory {
    name: String,
    made: AddedCategory,
    /// Each power's trait, by its place among the declared.
    traits: Vec<usize>,
}

/// A handle of a mod's category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuilderCategory(pub usize);

/// A handle of a trait that is a tag's own, by its place among the traits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagTrait(pub usize);

/// A handle of a premade civilization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Premade(pub usize);

/// The entries of `{ a, b, ... }` in order; what has a name is not among them.
fn places(value: &Arg) -> Vec<&Arg> {
    let Arg::Table(entries) = value else { return Vec::new() };
    let at = |place: i64| entries.iter().find(|(key, _)| *key == Key::Place(place)).map(|(_, v)| v);
    (1..).map_while(at).collect()
}

pub fn table<'a>(value: &'a Arg, what: &str) -> Done<&'a [(Key, Arg)]> {
    if let Arg::Table(entries) = value {
        Ok(entries)
    } else {
        Err(format!("{what} is a table"))
    }
}

/// The entries `name = value`.
fn named(value: &Arg) -> impl Iterator<Item = (&str, &Arg)> {
    let entries = if let Arg::Table(entries) = value { &entries[..] } else { &[] };
    entries.iter().filter_map(|(key, value)| if let Key::Name(key) = key { Some((key.as_str(), value)) } else { None })
}

const EPOCH_FIELDS: [&str; 3] = ["from", "to", "ages"];

/// A texture layer's name: that of its folder in `Data/Layers`, in lower case.
pub fn layer_name(value: &Arg, what: &str) -> Done<String> {
    let is_name = |n: &String| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let name = value.text().filter(is_name).map(|name| name.to_ascii_lowercase());
    name.ok_or_else(|| {
        format!("{what}: a texture layer is named by its folder in Data/Layers: letters, digits, _ and -")
    })
}

/// `"#8d5524"`, `"8d5524"` or `{ 141, 85, 36 }`
fn color_of(value: &Arg, what: &str) -> Done<[u8; 3]> {
    let of_text = |text: String| {
        let digits = text.strip_prefix('#').unwrap_or(&text);
        let is_color = digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok().filter(|_| is_color)?.to_be_bytes();
        Some([red, green, blue])
    };
    let part = |value: &Arg| match value {
        Arg::Number(n) if n.trunc() == *n && (0.0..=255.0).contains(n) => Some(*n as u8),
        _ => None,
    };
    let color = match (value, &places(value)[..]) {
        (Arg::Table(_), &[red, green, blue]) => part(red).zip(part(green)).zip(part(blue)).map(|((r, g), b)| [r, g, b]),
        _ => value.text().and_then(of_text),
    };
    color.ok_or_else(|| format!("{what}: a colour is \"#rrggbb\" or {{ red, green, blue }}, each 0 to 255"))
}

/// A field, or a list of such: the lists' own entries are lists.
fn one_or_more(value: &Arg) -> Vec<&Arg> {
    match places(value) {
        list if matches!(list.first(), Some(Arg::Table(_))) => list,
        _ => vec![value],
    }
}

fn tag(value: &Arg, what: &str) -> Done<String> {
    let key = value.text().map(|t| tag_key(&t)).filter(|key| !key.trim_matches('_').is_empty());
    key.ok_or_else(|| format!("{what}: a tag is a text with a letter or a digit"))
}

pub fn simulation_only(m: &Mod, what: &str) -> Done<()> {
    if m.cosmetic {
        return Err(format!("{what}: a cosmetic mod changes nothing of a game (kind = simulation in its mod.ini)"));
    }
    Ok(())
}

fn units() -> KindId {
    KindId::of(UNITS).expect("units are a kind")
}

impl Things {
    // ---- premade civilizations

    fn premade(&mut self, file: &str) -> Done<Option<usize>> {
        let t = self.db.open(PREMADES)?;
        let (at, _) = t.find_name("mFileName").ok_or("a premade civilization has no file name")?;
        let is =
            |i: &usize| matches!(t.get(*i, at, 0), Ok(Value::Text(name)) if name.eq_ignore_ascii_case(file.as_bytes()));
        Ok((0..t.rows.len()).find(is))
    }

    pub fn has_civilization(&mut self, file: &str) -> Done<bool> {
        self.premade(file).map(|row| row.is_some())
    }

    fn premade_handle(&mut self, file: &str) -> Premade {
        self.declared.named.push(file.to_string());
        Premade(self.declared.named.len() - 1)
    }

    /// `ee.civilization("Great Britain")`
    pub fn civilization(&mut self, m: &Mod, file: &str) -> Done<Premade> {
        simulation_only(m, "ee.civilization()")?;
        if !self.has_civilization(file)? {
            return Err(format!("ee.civilization(\"{file}\"): no premade civilization of that file"));
        }
        Ok(self.premade_handle(file))
    }

    /// `civilization:tag("england")`
    pub fn add_tag(&mut self, civilization: Premade, value: &Arg) -> Done<()> {
        let given = (tag_key(&self.declared.named[civilization.0]), tag(value, "civilization:tag()")?);
        if !self.declared.tags.contains(&given) {
            self.declared.tags.push(given);
        }
        Ok(())
    }

    /// `ee.add_civilization("Japan", { name = key, era = key, upgrades = { { category, level }, ... } })`: a premade
    /// civilization, unless there is one of its file's name.
    pub fn add_civilization(&mut self, m: &Mod, file: &str, options: &Arg, log: &mut Vec<String>) -> Done<Premade> {
        let what = format!("ee.add_civilization(\"{file}\")");
        simulation_only(m, &what)?;
        if file.is_empty() || file.len() > LONGEST_FILE || file.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        {
            return Err(format!("{what}: a civilization is named by a file's name, of {LONGEST_FILE} letters at most"));
        }
        let (mut name, mut era, mut upgrades, mut computers) = (None, None, None, None);
        for (key, value) in table(options, &format!("{what}: what the civilization is"))? {
            let Key::Name(key) = key else { return Err(format!("{what}: an entry is name = value")) };
            match key.as_str() {
                "name" | "era" => {
                    let id = value.text().and_then(|key| self.strings.find(&key));
                    let id = id.ok_or_else(|| {
                        format!(
                            "{what}: {key} is a string's key (of the mod's Strings files, of ee.text or of the game)"
                        )
                    })?;
                    *(if key == "name" { &mut name } else { &mut era }) = Some(id);
                }
                "upgrades" | "file" if upgrades.is_some() => {
                    return Err(format!("{what}: a civilization has upgrades or a file, one of them"));
                }
                "upgrades" => {
                    table(value, &format!("{what}: upgrades"))?;
                    let pair = |pair: &Arg| match places(pair)[..] {
                        [Arg::Text(_), Arg::Text(_)] => {
                            let text = |at: usize| places(pair)[at].text().unwrap_or_default();
                            Ok((text(0), text(1)))
                        }
                        _ => Err(format!("{what}: upgrades: one is {{ a category's name, a level's string key }}")),
                    };
                    let pairs: Done<Vec<_>> = places(value).into_iter().map(pair).collect();
                    upgrades = Some(Upgrades::Named(pairs?));
                }
                "file" => upgrades = Some(read_file(m, value).map_err(|e| format!("{what}: {e}"))?),
                "computers" => {
                    table(value, &format!("{what}: computers"))?;
                    let (from, to) = (self.age(value, "from", &what)?, self.age(value, "to", &what)?);
                    let both = from.zip(to).ok_or_else(|| format!("{what}: computers has a from and a to"))?;
                    computers = Some(both);
                }
                _ => return Err(format!("{what}: a civilization has no {key} (name, era, upgrades, file, computers)")),
            }
        }
        let (Some(name), Some(era)) = (name, era) else {
            return Err(format!("{what}: a civilization has a name and an era"));
        };
        let upgrades = upgrades.ok_or_else(|| format!("{what}: a civilization has upgrades or a file"))?;
        if self.has_civilization(file)? {
            let by = self.declared.civilizations.iter().find(|c| c.file.eq_ignore_ascii_case(file));
            let by = by.map_or("the game", |c| c.owner.as_str());
            log.push(format!("{}: its civilization {file} is left out: {by} has it", m.folder));
            return Ok(self.premade_handle(file));
        }
        let t = self.db.open(PREMADES)?;
        let numbers = |field: &str| (0..t.rows.len()).map(|i| t.number(i, field)).collect::<Vec<_>>();
        let (eras, index) = (numbers("mEraNameID"), numbers("mIndex").into_iter().max().map_or(0, |last| last + 1));
        // (its sum is made when its upgrades are found: `resolve_civilizations`)
        let row = match eras.iter().rposition(|e| *e == era).or(eras.len().checked_sub(1)) {
            Some(from) => t.add_row(from),
            None => t.add_first_row(),
        };
        let (at, _) = t.find_name("mFileName").ok_or("a premade civilization has no file name")?;
        t.set(row, at, 0, &Value::Text(file.as_bytes().to_vec()))?;
        for (field, value) in [("mIndex", index), ("mNameID", name), ("mEraNameID", era), ("mChecksum", 0)] {
            t.set_number(row, field, value);
        }
        let row = t.rows[row].serial;
        let made = Civilization { owner: m.folder.clone(), file: file.to_string(), row, upgrades, computers };
        self.declared.civilizations.push(made);
        Ok(self.premade_handle(file))
    }

    // ---- traits

    /// `ee.trait(name, { tags = { ... }, replace_unit = ..., look_of = ... })`
    pub fn add_trait(&mut self, m: &Mod, name: &str, options: &Arg) -> Done<()> {
        let what = format!("ee.trait(\"{name}\")");
        simulation_only(m, &what)?;
        let made = self.read_trait(m, name, options, &what, None)?;
        self.declared.traits.push(made);
        Ok(())
    }

    /// `ee.civ_builder.category("Elite Infantry")`: the mod's category of that name, made when there is none.
    pub fn builder_category(&mut self, m: &Mod, name: &str) -> Done<BuilderCategory> {
        let what = format!("ee.civ_builder.category(\"{name}\")");
        simulation_only(m, &what)?;
        let key = tag_key(name);
        named_with_a_letter(&key, &what)?;
        if let Some(at) = self.declared.categories.iter().position(|c| tag_key(&c.name) == key) {
            let of = &self.declared.categories[at].owner;
            let mine = *of == m.id;
            return mine.then_some(BuilderCategory(at)).ok_or_else(|| format!("{what}: the mod {of} has it"));
        }
        let t = self.db.open(CATEGORIES)?;
        let mut names = (0..t.rows.len()).filter(|&i| t.number(i, "mIndex") > 0).map(|i| t.row_name(i));
        if tag_key(POWERS_LABEL) == key || names.any(|name| tag_key(&name) == key) {
            return Err(format!("{what}: the game has a category of that name"));
        }
        let id = builder_id(&m.id, name);
        if self.declared.categories.iter().any(|c| builder_id(&c.owner, &c.name) == id) {
            return Err(format!("{what}: another category has the id {id}, which a civilization's file would give it"));
        }
        let title = self.builder_text(&format!("civ_category_{key}"), name, &what)?;
        self.declared.categories.push(DeclaredCategory { owner: m.id.clone(), name: name.to_string(), title });
        Ok(BuilderCategory(self.declared.categories.len() - 1))
    }

    /// `category:power("British Infantry", { cost = 4, replace_unit = ..., look_of = ... })`: an upgrade of the
    /// category, which gives the trait of its name.
    pub fn builder_power(&mut self, m: &Mod, at: BuilderCategory, name: &str, options: &Arg) -> Done<()> {
        let what = format!("category:power(\"{name}\")");
        named_with_a_letter(&tag_key(name), &what)?;
        let id = builder_id(&m.id, name);
        if self.declared.traits.iter().any(|t| t.power.is_some() && builder_id(&t.owner, &t.name) == id) {
            return Err(format!("{what}: another power has the id {id}, which a civilization's file would give it"));
        }
        let title = self.builder_text(&format!("civ_power_{}", tag_key(name)), name, &what)?;
        let made = self.read_trait(m, name, options, &what, Some(Power { category: at.0, cost: 0, title }))?;
        self.declared.traits.push(made);
        Ok(())
    }

    /// The string of a name in the builder: a mod's text of that key, else the name.
    fn builder_text(&mut self, key: &str, name: &str, what: &str) -> Done<i64> {
        let id = self.strings.find(key).or_else(|| self.strings.set(key, name, false));
        id.ok_or_else(|| format!("{what}: no number is left for the new string \"{key}\""))
    }

    fn read_trait(&mut self, m: &Mod, name: &str, options: &Arg, what: &str, power: Option<Power>) -> Done<Declared> {
        let same = |t: &Declared| t.owner == m.id && tag_key(&t.name) == tag_key(name);
        if self.declared.traits.iter().any(same) {
            return Err(format!("{what}: the mod declares a trait of that name already"));
        }
        let mut made = Declared {
            owner: m.id.clone(),
            name: name.to_string(),
            of_tag: false,
            tags: Vec::new(),
            replacements: Vec::new(),
            looks: Vec::new(),
            power,
            layers: Vec::new(),
            retextures: Vec::new(),
        };
        for (key, value) in table(options, &format!("{what}: what the trait does"))? {
            let Key::Name(key) = key else { return Err(format!("{what}: an entry is name = value")) };
            match key.as_str() {
                "cost" if power.is_some() => {
                    let cost = if let Arg::Number(n) = value { *n } else { 0.0 };
                    if !COSTS.contains(&cost) || cost.fract() != 0.0 {
                        return Err(format!("{what}: cost is a whole number of points, 1 to 100000"));
                    }
                    made.power.as_mut().expect("a power").cost = cost as i64;
                }
                "tags" if power.is_none() => {
                    table(value, &format!("{what}: tags"))?;
                    made.tags = places(value).into_iter().map(|v| tag(v, what)).collect::<Done<_>>()?;
                }
                "replace_unit" => {
                    for pair in one_or_more(value) {
                        let [old, new] = places(pair)[..] else {
                            return Err(format!("{what}: replace_unit is {{ the old unit, the new one }}, or a list"));
                        };
                        self.replace(&mut made, old, new, what)?;
                    }
                }
                "look_of" => {
                    for look in one_or_more(value) {
                        let [unit, model] = places(look)[..] else {
                            return Err(format!(
                                "{what}: look_of is {{ a unit, its look, from = epoch }}, or a list of such"
                            ));
                        };
                        self.look(&mut made, unit, model, look, what)?;
                    }
                }
                "texture_layers" => {
                    let what = format!("{what}: texture_layers");
                    for layer in one_or_more(value) {
                        let name = places(layer).first().copied().unwrap_or(&Arg::Nil);
                        made.layers.push(self.layer(name, layer, &what)?);
                    }
                }
                "retexture" => {
                    for paint in one_or_more(value) {
                        let [unit, texture] = places(paint)[..] else {
                            return Err(format!(
                                "{what}: retexture is {{ a unit, \"textures\\\\name\", from = epoch }}, or a list of such"
                            ));
                        };
                        let paint = self.painted(unit, texture, paint, &format!("{what}: retexture"))?;
                        made.retextures.push(paint);
                    }
                }
                _ if power.is_some() => {
                    return Err(format!(
                        "{what}: a power has no {key} (cost, replace_unit, look_of, texture_layers, retexture)"
                    ));
                }
                _ => {
                    return Err(format!(
                        "{what}: a trait has no {key} (tags, replace_unit, look_of, texture_layers, retexture)"
                    ))
                }
            }
        }
        if made.power.is_some_and(|p| p.cost == 0) {
            return Err(format!("{what}: a power has a cost"));
        }
        Ok(made)
    }

    /// `ee.civilization_tag("great_britain")`: the trait that every civilization with the tag has.
    pub fn tag_trait(&mut self, m: &Mod, value: &Arg) -> Done<TagTrait> {
        let what = "ee.civilization_tag()";
        simulation_only(m, what)?;
        let key = tag(value, what)?;
        let same = |t: &Declared| t.of_tag && t.owner == m.id && t.tags == [key.clone()];
        if let Some(at) = self.declared.traits.iter().position(same) {
            return Ok(TagTrait(at));
        }
        self.declared.traits.push(Declared {
            owner: m.id.clone(),
            name: format!("tag {key}"),
            of_tag: true,
            tags: vec![key],
            replacements: Vec::new(),
            looks: Vec::new(),
            power: None,
            layers: Vec::new(),
            retextures: Vec::new(),
        });
        Ok(TagTrait(self.declared.traits.len() - 1))
    }

    /// `tag:replace_unit("Grenadier", "British Infantry")`
    pub fn tag_replace(&mut self, TagTrait(at): TagTrait, old: &Arg, new: &Arg) -> Done<()> {
        let mut changed = self.declared.traits[at].clone();
        self.replace(&mut changed, old, new, "civilization_tag:replace_unit(old, new)")?;
        self.declared.traits[at] = changed;
        Ok(())
    }

    /// `tag:look_of("b  House", "x House - Asian", { from = ee.epochs.middle })`
    pub fn tag_look(&mut self, TagTrait(at): TagTrait, unit: &Arg, model: &Arg, options: &Arg) -> Done<()> {
        let mut changed = self.declared.traits[at].clone();
        self.look(&mut changed, unit, model, options, "civilization_tag:look_of(unit, look, { from = epoch })")?;
        self.declared.traits[at] = changed;
        Ok(())
    }

    /// `tag:texture_layer("skin", { color = "#8d5524" })`
    pub fn tag_layer(&mut self, TagTrait(at): TagTrait, name: &Arg, options: &Arg) -> Done<()> {
        let layer = self.layer(name, options, "civilization_tag:texture_layer(name, { color = ... })")?;
        self.declared.traits[at].layers.push(layer);
        Ok(())
    }

    /// `ee.texture_layer("skin", { color = "#8d5524" })`: for every player. A cosmetic mod may.
    pub fn everyones_layer(&mut self, m: &Mod, name: &Arg, options: &Arg) -> Done<()> {
        let layer = self.layer(name, options, "ee.texture_layer(name, { color = ... })")?;
        self.declared.layers.push((m.folder.clone(), layer));
        Ok(())
    }

    /// `tag:retexture("Inf02 - Spearman", "textures\\men_egypt", { from = ee.epochs.bronze })`
    pub fn tag_retexture(&mut self, TagTrait(at): TagTrait, unit: &Arg, texture: &Arg, options: &Arg) -> Done<()> {
        let paint =
            self.painted(unit, texture, options, "civilization_tag:retexture(unit, texture, { from = epoch })")?;
        self.declared.traits[at].retextures.push(paint);
        Ok(())
    }

    /// `ee.retexture(unit, texture, { from = epoch, to = epoch })`: for every player, a cosmetic mod's too.
    pub fn retexture(&mut self, unit: &Arg, texture: &Arg, options: &Arg) -> Done<()> {
        let paint = self.painted(unit, texture, options, "ee.retexture(unit, texture, { from = epoch })")?;
        self.declared.retextures.push(paint);
        Ok(())
    }

    fn painted(&mut self, unit: &Arg, texture: &Arg, options: &Arg, what: &str) -> Done<Painted> {
        let unit = self.named_row(units(), unit, what)?;
        let texture = if let Arg::Text(_) = texture { texture.text() } else { None };
        let texture = texture.filter(|t| !t.is_empty() && !t.contains('|'));
        let texture = texture
            .ok_or_else(|| format!("{what}: a retexture names a texture (\"textures\\\\name\"), without a '|'"))?;
        let epochs = self.epochs(options, "a retexture", what)?;
        if let Epochs::Range(Some(from), Some(to)) = &epochs {
            let mut place = |serial: Serial| {
                let kind = KindId::of(TECH_TREE).expect("epochs are a kind");
                self.epoch_number(&Arg::Row(RowRef { kind, serial }))
            };
            if place(*to) < place(*from) {
                return Err(format!("{what}: a retexture's to is an age before its from"));
            }
        }
        let texture = texture.replace('/', "\\");
        let base = [".sst", ".tga", ".png"].into_iter().find(|end| texture.to_ascii_lowercase().ends_with(end));
        let texture = texture[..texture.len() - base.map_or(0, str::len)].to_string();
        Ok(Painted { unit, texture, epochs })
    }

    /// `ee.camera_shape { field_of_view = 50, view_distance = 100, fog_start = 0.5 }`
    pub fn camera_shape(&mut self, value: &Arg) -> Done<CameraShape> {
        let what = "ee.camera_shape";
        let mut shape = CameraShape::default();
        for (key, value) in table(value, &format!("{what}: what the camera has"))? {
            let Key::Name(key) = key else { return Err(format!("{what}: an entry is name = value")) };
            let Arg::Number(n) = value else { return Err(format!("{what}: {key} is a number")) };
            let n = *n as f32;
            let (field, fits, rule) = match key.as_str() {
                "field_of_view" => (&mut shape.field_of_view, n > 0.0 && n < 180.0, "above 0 and below 180 degrees"),
                "view_distance" => (&mut shape.view_distance, n > 0.0 && n.is_finite(), "above 0"),
                "fog_start" => (
                    &mut shape.fog_start,
                    n > 0.0 && n < 1.0,
                    "above 0 and below 1 (a fraction of the rear clipping distance)",
                ),
                _ => return Err(format!("{what}: no {key} (field_of_view, view_distance, fog_start)")),
            };
            if !fits {
                return Err(format!("{what}: {key} is {rule}"));
            }
            *field = Some(n);
        }
        let camera = &mut self.declared.camera;
        camera.field_of_view = shape.field_of_view.or(camera.field_of_view);
        camera.view_distance = shape.view_distance.or(camera.view_distance);
        camera.fog_start = shape.fog_start.or(camera.fog_start);
        Ok(shape)
    }

    /// A declared trait's name among all mods': the mod's own of that name, or `other mod's id/name`.
    pub fn trait_key(&self, mod_id: &str, name: &str) -> Option<String> {
        let key = |t: &Declared| format!("{}/{}", t.owner, tag_key(&t.name));
        let of = |owner: &str, name: &str| {
            let named = |t: &&Declared| !t.of_tag && t.owner.eq_ignore_ascii_case(owner);
            self.declared.traits.iter().filter(named).find(|t| tag_key(&t.name) == tag_key(name)).map(key)
        };
        of(mod_id, name).or_else(|| name.split_once('/').and_then(|(owner, name)| of(owner, name)))
    }

    fn named_row(&mut self, kind: KindId, value: &Arg, what: &str) -> Done<RowRef> {
        let place = self.named(kind, value, what)?;
        self.row_ref(kind, place)
    }

    fn replace(&mut self, into: &mut Declared, old: &Arg, new: &Arg, what: &str) -> Done<()> {
        let (old, new) = (self.named_row(units(), old, what)?, self.named_row(units(), new, what)?);
        if old == new {
            return Err(format!("{what}: a unit replaced by itself"));
        }
        if into.replacements.iter().any(|(other, _)| *other == old) {
            return Err(format!("{what}: {} is replaced already", self.row_name(old)?));
        }
        into.replacements.push((old, new));
        Ok(())
    }

    fn look(&mut self, into: &mut Declared, unit: &Arg, model: &Arg, options: &Arg, what: &str) -> Done<()> {
        let unit = self.named_row(units(), unit, what)?;
        let graphics = KindId::of(GRAPHICS).expect("graphics are a kind");
        let model = match model {
            Arg::Row(row) if row.kind == graphics => *row,
            _ => self.named_row(units(), model, what)?,
        };
        if unit == model {
            return Err(format!("{what}: a unit drawn as itself"));
        }
        let epochs = self.epochs(options, "a look", what)?;
        into.looks.push(Drawn { unit, model, epochs });
        Ok(())
    }

    /// The epochs that a look or a retexture is for, which has no other options.
    fn epochs(&mut self, options: &Arg, of: &str, what: &str) -> Done<Epochs> {
        for (key, _) in named(options) {
            if !EPOCH_FIELDS.contains(&key) {
                return Err(format!("{what}: {of} has no {key} (from, to, ages)"));
            }
        }
        // (`resolve` counts them, also when no script touches the table)
        self.db.open(TECH_TREE)?;
        self.epochs_of(options, of, what)
    }

    /// The epochs of a declaration: its `from` and `to`, or its `ages`.
    fn epochs_of(&mut self, options: &Arg, of: &str, what: &str) -> Done<Epochs> {
        let (from, to) = (self.age(options, "from", what)?, self.age(options, "to", what)?);
        let Some((_, listed)) = named(options).find(|(key, _)| *key == "ages") else {
            return Ok(Epochs::Range(from, to));
        };
        let ages: Done<Vec<Serial>> = places(listed).into_iter().map(|age| self.epoch_serial(age, what)).collect();
        match ages? {
            ages if ages.is_empty() => Err(format!("{what}: ages is a list of epochs")),
            _ if from.is_some() || to.is_some() => Err(format!("{what}: {of} has ages, or from and to, not both")),
            ages => Ok(Epochs::Listed(ages)),
        }
    }

    /// A texture layer: `{ color = "#8d5524", mode = "tone", units = { ... }, from = epoch }`, all of it optional.
    pub fn layer(&mut self, name: &Arg, options: &Arg, what: &str) -> Done<Laid> {
        let name = layer_name(name, what)?;
        let entries = if *options == Arg::Nil { &[] } else { table(options, &format!("{what}: a texture layer"))? };
        let (mut mode, mut color, mut units) = (None, None, Vec::new());
        for (key, value) in entries {
            // (in a trait the layer's name is the first entry)
            let Key::Name(key) = key else {
                if *key == Key::Place(1) && value.text().is_some() {
                    continue;
                }
                return Err(format!("{what}: a texture layer's name is its first entry, the rest are name = value"));
            };
            match key.as_str() {
                "color" | "colour" => color = Some(color_of(value, what)?),
                "mode" => {
                    let word = value.text().unwrap_or_default();
                    let found = LayerMode::ALL.into_iter().find(|m| m.word() == word);
                    mode = Some(found.ok_or_else(|| {
                        let words = LayerMode::ALL.map(LayerMode::word).join(", ");
                        format!("{what}: a texture layer's mode is one of {words}")
                    })?);
                }
                "units" => {
                    table(value, &format!("{what}: units"))?;
                    let rows = places(value).into_iter().map(|unit| self.named_row(self::units(), unit, what));
                    units = rows.collect::<Done<_>>()?;
                    if units.is_empty() {
                        return Err(format!("{what}: units is a list of units (without it the layer is for all)"));
                    }
                }
                key if EPOCH_FIELDS.contains(&key) => {}
                _ => {
                    let fields = "color, mode, units, from, to, ages";
                    return Err(format!("{what}: a texture layer has no {key} ({fields})"));
                }
            }
        }
        // (its epochs are counted in the tree when the mods have run)
        self.db.open(TECH_TREE)?;
        let mode = mode.unwrap_or(if color.is_some() { LayerMode::Recolor } else { LayerMode::Paint });
        if mode.needs_color() && color.is_none() {
            return Err(format!("{what}: a texture layer with the mode {} has a colour", mode.word()));
        }
        let mut place = |key: &str| {
            let given = named(options).find(|(name, _)| *name == key);
            given.and_then(|(_, epoch)| self.epoch_number(epoch))
        };
        if place("from").zip(place("to")).is_some_and(|(from, to)| to < from) {
            return Err(format!("{what}: to is an epoch before from"));
        }
        let epochs = self.epochs_of(options, "a texture layer", what)?;
        Ok(Laid { name, mode, color, units, epochs })
    }

    /// The layer in the numbers of the game a handler runs in.
    pub fn layer_in_numbers(&mut self, layer: &Laid) -> Done<Option<TextureLayer>> {
        for name in [UNITS, TECH_TREE] {
            self.db.open(name)?;
        }
        Ok(numbered(&self.db, layer))
    }

    fn epoch_serial(&mut self, value: &Arg, what: &str) -> Done<Serial> {
        self.epoch_number(value).ok_or_else(|| format!("{what}: {EPOCH_GIVEN}"))?;
        if let Arg::Row(row) = value {
            Ok(row.serial)
        } else {
            Err(format!("{what}: {EPOCH_GIVEN}"))
        }
    }

    /// The epoch a table has under a name.
    fn age(&mut self, options: &Arg, name: &str, what: &str) -> Done<Option<Serial>> {
        let Arg::Table(entries) = options else { return Ok(None) };
        let given = entries.iter().find(|(key, _)| matches!(key, Key::Name(key) if key == name));
        given.map(|(_, value)| self.epoch_serial(value, &format!("{what}: {name}"))).transpose()
    }

    // ---- when every mod has run

    /// Finds the added civilizations' upgrades in the tables as the mods left them, and gives their rows the sums by
    /// which the game knows a premade civilization -> each one's upgrades, for `resolve`.
    pub fn resolve_civilizations(&mut self, log: &mut Vec<String>) -> Done<Resolved> {
        let shown = self.show_traits()?;
        let added = self.make_categories()?;
        let civilizations = self.declared.civilizations.clone();
        if civilizations.is_empty() {
            return Ok(Resolved { added, shown, ..Resolved::default() });
        }
        let rules = self.db.civilization_rules(added)?;
        let mut resolved = Vec::new();
        for c in civilizations {
            let categories = self.db.open(CATEGORIES)?;
            let mut upgrades = Vec::new();
            let mut left_out = |upgrade: &str| {
                log.push(format!("{}: its civilization {}: no upgrade {upgrade}, left out", c.owner, c.file));
            };
            match &c.upgrades {
                Upgrades::Named(pairs) => {
                    for (category, level) in pairs {
                        let id = self.strings.find(level);
                        let found = rules.category(categories, |t, of| {
                            let name = match of {
                                CategoryOf::Row(row) => t.row_name(row),
                                CategoryOf::Powers => POWERS_LABEL.to_string(),
                                CategoryOf::Added(at) => rules.added.0[at].name.clone(),
                            };
                            tag_key(&name) == tag_key(category)
                        });
                        let found = found
                            .zip(id)
                            .and_then(|(category, id)| rules.upgrade(categories, category, |a| a.name == id));
                        match found {
                            Some(upgrade) => upgrades.push(upgrade),
                            None => left_out(&format!("{level} of the category \"{category}\"")),
                        }
                    }
                }
                Upgrades::Keyed(keys) => {
                    for key in keys {
                        let (category, attribute) = key.split_once('.').unwrap_or((key, ""));
                        let found = rules.category(categories, |t, of| {
                            let id = match of {
                                CategoryOf::Row(row) => t.rows[row].id.as_deref(),
                                CategoryOf::Powers => Some(rules.powers_id.as_bytes()),
                                CategoryOf::Added(at) => Some(rules.added.0[at].made.id.as_bytes()),
                            };
                            id == Some(category.as_bytes())
                        });
                        let found = found.and_then(|c| rules.upgrade(categories, c, |a| a.id == attribute));
                        match found {
                            Some(upgrade) => upgrades.push(upgrade),
                            None => left_out(key),
                        }
                    }
                }
                Upgrades::Numbered(numbers) => {
                    for number in numbers {
                        let place = (number >> LEVEL_BITS) as usize;
                        let level = i64::from(number & ((1 << LEVEL_BITS) - 1));
                        // (such a file has no mod's upgrade)
                        let own = |c: &Category| c.place == place && !matches!(c.of, CategoryOf::Added(_));
                        let category = rules.categories(categories).into_iter().find(own);
                        let found = category.and_then(|c| rules.upgrade(categories, c, |a| a.level == level));
                        match found {
                            Some(upgrade) => upgrades.push(upgrade),
                            None => left_out(&number.to_string()),
                        }
                    }
                }
            }
            let premades = self.db.open(PREMADES)?;
            if let Some(row) = premades.find_serial(c.row) {
                premades.set_number(row, "mChecksum", checksum(&c.file, &upgrades));
            }
            resolved.push((c, upgrades));
        }
        Ok(Resolved { civilizations: resolved, powers_id: rules.powers_id, added: rules.added, shown })
    }

    /// Gives the mods' powers their places in the civilization builder: each is an attribute of its own in
    /// civbuilder.yaml that raises nothing, at a level that no other has.
    fn make_categories(&mut self) -> Done<AddedCategories> {
        let (categories, traits) = (self.declared.categories.clone(), self.declared.traits.clone());
        let mut added = AddedCategories::default();
        for (at, category) in categories.iter().enumerate() {
            let rules = self.db.civilization_rules(added.clone())?;
            let mut level = rules.attributes.iter().map(|a| a.level + 1).max().unwrap_or(0).max(FIRST_LEVEL);
            let mut made = MadeCategory {
                name: category.name.clone(),
                made: AddedCategory {
                    id: builder_id(&category.owner, &category.name),
                    name: category.title as i32,
                    powers: Vec::new(),
                },
                traits: Vec::new(),
            };
            for (place, declared) in traits.iter().enumerate() {
                let Some(power) = declared.power.filter(|p| p.category == at) else { continue };
                let id = builder_id(&declared.owner, &declared.name);
                self.db.add_attribute(&id, level, power.title)?;
                made.made.powers.push(AddedPower { id, level: level as i32, cost: power.cost as i32 });
                made.traits.push(place);
                level += 1;
            }
            if !made.traits.is_empty() {
                added.0.push(made);
            }
        }
        Ok(added)
    }

    /// The buttons and the names that the traits' units need in the game -> for each trait, those of its replacements
    /// and of its looks.
    fn show_traits(&mut self) -> Done<Vec<Shown>> {
        let traits = self.declared.traits.clone();
        if traits.is_empty() {
            return Ok(Vec::new());
        }
        for name in [UNITS, TECH_TREE, BUTTONS] {
            self.db.open(name)?;
        }
        let mut made = BTreeMap::new();
        let mut shown = Vec::new();
        for t in traits {
            let mut of = Shown::default();
            for (old, new) in t.replacements {
                let units = &self.db.tables[UNITS];
                let new_unit = units.find_serial(new.serial);
                let name = new_unit.map(|u| (units.number(u, "mNameStringID"), units.number(u, "mUnitType")));
                let name = name.and_then(|(name, class)| self.strings.upgrade_name(name, class));
                of.replacements.push((self.button_in_place(new, old, &mut made)?, name));
            }
            for look in t.looks {
                let is_unit = look.model.kind == units();
                of.looks.push(if is_unit { self.button_in_place(look.model, look.unit, &mut made)? } else { None });
            }
            shown.push(of);
        }
        Ok(shown)
    }

    /// A button with one unit's picture at the place and with the hot key of another's, one for the two.
    fn button_in_place(
        &mut self,
        picture: RowRef,
        place: RowRef,
        made: &mut BTreeMap<(Serial, Serial), i64>,
    ) -> Done<Option<i64>> {
        if let Some(button) = made.get(&(picture.serial, place.serial)) {
            return Ok(Some(*button));
        }
        let (units, tree) = (&self.db.tables[UNITS], &self.db.tables[TECH_TREE]);
        let buttons = &self.db.tables[BUTTONS];
        let of = |unit: RowRef| {
            let button =
                tree.number(technology(tree, units.number(units.find_serial(unit.serial)?, "mTechnology"))?, "mButton");
            (button > 0 && button < buttons.rows.len() as i64).then_some(button)
        };
        let Some((picture_button, place_button)) = of(picture).zip(of(place)) else { return Ok(None) };
        let at = |field: &str| buttons.number(place_button as usize, field);
        let (slot, key, name) = (at("mPosition"), at("mHotKey"), buttons.row_name(picture_button as usize));
        let button = self.add_button(picture_button, crate::upgrade_line::Place { slot, key }, &name)?;
        made.insert((picture.serial, place.serial), button);
        Ok(Some(button))
    }
}

/// The added civilizations with the upgrades the tables have.
#[derive(Default)]
pub struct Resolved {
    civilizations: Vec<(Civilization, Vec<Upgrade>)>,
    powers_id: String,
    added: AddedCategories,
    shown: Vec<Shown>,
}

/// The rows a trait's units are shown with.
#[derive(Default)]
struct Shown {
    /// The button and the name of an upgrade into the unit, for each replacement.
    replacements: Vec<(Option<i64>, Option<i64>)>,
    /// The button for each look.
    looks: Vec<Option<i64>>,
}

/// What the declarations say in the numbers of the tables as they were written: the epochs in their order, the rows
/// with their ids.
pub fn resolve(
    db: &Database,
    declared: &Declarations,
    civilizations: Resolved,
    log: &mut Vec<String>,
) -> (CivilizationMods, Vec<Retexture>) {
    let unit = |row: RowRef| number_in(db, UNITS, row.serial, "mUnitType").and_then(ClassId::from_record);
    let epoch = |row: Serial| number_in(db, TECH_TREE, row, "mID");
    let last = last_epoch(db);
    let painted = |paint: &Painted| {
        let epochs = epoch_places(db, &paint.epochs);
        Some(Retexture { unit: unit(paint.unit)?, texture: paint.texture.clone(), epochs })
    };
    let mut lost = |of: &Declared, what: &str| {
        log.push(format!("{}: its trait \"{}\": {what} is not there any more, left out", of.owner, of.name));
    };
    let mut traits = Vec::new();
    for (place, (t, shown)) in declared.traits.iter().zip(&civilizations.shown).enumerate() {
        let level = civilizations.added.level_of(place);
        let name = format!("{}/{}", t.owner, tag_key(&t.name));
        let mut made = Trait { name, tags: t.tags.clone(), level, ..Trait::default() };
        for ((old, new), (button, name)) in t.replacements.iter().zip(&shown.replacements) {
            match unit(*old).zip(unit(*new)) {
                Some((old, new)) => made.replacements.push(Replacement {
                    old,
                    new,
                    button: button.map(|n| n as i32),
                    upgrade_name: name.map(|n| n as i32),
                }),
                None => lost(t, "a unit it replaces"),
            }
        }
        for (look, button) in t.looks.iter().zip(&shown.looks) {
            let button = button.map(|n| n as i32);
            let model = if look.model.kind == units() {
                unit(look.model).map(LookModel::Unit)
            } else {
                let place = db.tables.get(GRAPHICS).and_then(|t| t.find_serial(look.model.serial));
                place.map(|at| LookModel::Graphic(at as i32))
            };
            let epochs = epoch_places(db, &look.epochs);
            match unit(look.unit).zip(model) {
                Some((unit, model)) => made.looks.push(Look { unit, model, epochs, button }),
                None => lost(t, "a unit it draws"),
            }
        }
        for layer in &t.layers {
            match numbered(db, layer) {
                Some(layer) => made.layers.push(layer),
                None => lost(t, "each unit of a texture layer"),
            }
        }
        for paint in &t.retextures {
            match painted(paint) {
                Some(paint) => made.retextures.push(paint),
                None => lost(t, "a unit it paints"),
            }
        }
        traits.push(made);
    }
    let Resolved { powers_id, added: AddedCategories(categories), civilizations, .. } = civilizations;
    let added = civilizations.into_iter().map(|(c, upgrades)| {
        let id = |category: Category| match category.of {
            CategoryOf::Row(row) => {
                let id = db.tables.get(CATEGORIES).and_then(|t| t.rows[row].id.as_deref());
                String::from_utf8_lossy(id.unwrap_or_default()).into_owned()
            }
            CategoryOf::Powers => powers_id.clone(),
            CategoryOf::Added(at) => categories[at].made.id.clone(),
        };
        let keys = upgrades.iter().map(|u| format!("  - {}.{}\n", id(u.category), u.attribute));
        let name = c.file.replace('"', "");
        let upgrades: String = keys.collect();
        let empty = if upgrades.is_empty() { " []" } else { "" };
        DeclaredCivilization {
            text: format!("eedata: civ\nname: \"{name}\"\nupgrades:{empty}\n{upgrades}").into_bytes(),
            computers: c.computers.and_then(|(from, to)| Some((epoch(from)?, epoch(to).unwrap_or(last)))),
            file: c.file,
        }
    });
    let declared_civilizations = added.collect();
    let of_everyone = declared.retextures.iter().filter_map(painted).collect();
    let civilizations = CivilizationMods {
        traits,
        tags: declared.tags.clone(),
        declared: declared_civilizations,
        premades: Vec::new(),
        categories: categories.into_iter().map(|c| c.made).collect(),
    };
    (civilizations, of_everyone)
}

fn number_in(db: &Database, table: &str, row: Serial, field: &str) -> Option<i32> {
    let t = db.tables.get(table)?;
    t.find_serial(row).map(|row| t.number(row, field) as i32)
}

fn last_epoch(db: &Database) -> i32 {
    db.tables.get(TECH_TREE).map_or(0, |t| t.epochs().count() as i32 - 1)
}

/// The epochs by their places, in order.
fn epoch_places(db: &Database, epochs: &Epochs) -> Vec<i32> {
    let epoch = |row: Serial| number_in(db, TECH_TREE, row, "mID");
    match epochs {
        Epochs::Listed(rows) => {
            let mut places: Vec<i32> = rows.iter().filter_map(|row| epoch(*row)).collect();
            places.sort();
            places.dedup();
            places
        }
        // (from an epoch that was left out on is never, and up to one is to the end)
        Epochs::Range(from, to) => match from.map(epoch) {
            Some(None) => Vec::new(),
            from => (from.flatten().unwrap_or(0)..=to.and_then(epoch).unwrap_or(last_epoch(db))).collect(),
        },
    }
}

/// None when it is for units and none of them is there any more.
fn numbered(db: &Database, layer: &Laid) -> Option<TextureLayer> {
    let units: Vec<i32> =
        layer.units.iter().filter_map(|unit| number_in(db, UNITS, unit.serial, "mUnitType")).collect();
    (layer.units.is_empty() || !units.is_empty()).then(|| TextureLayer {
        name: layer.name.clone(),
        mode: layer.mode,
        color: layer.color,
        units,
        epochs: epoch_places(db, &layer.epochs),
    })
}

/// The layers of every player, in the numbers of the tables as they were written.
pub fn resolve_layers(db: &Database, declared: &Declarations, log: &mut Vec<String>) -> Vec<TextureLayer> {
    let mut layers = Vec::new();
    for (owner, layer) in &declared.layers {
        match numbered(db, layer) {
            Some(layer) => layers.push(layer),
            None => log.push(format!(
                "{owner}: its texture layer {}: none of its units is there any more, left out",
                layer.name
            )),
        }
    }
    layers
}

/// The sum by which the game knows a premade civilization's file: its upgrades' count and numbers and its letters.
fn checksum(file: &str, upgrades: &[Upgrade]) -> i64 {
    let letters: i64 = file.chars().map(|c| i64::from(c.to_string().as_bytes()[0] as i8)).sum();
    let number = |u: &Upgrade| ((u.category.place as i64) << LEVEL_BITS) | (u.level & ((1 << LEVEL_BITS) - 1));
    upgrades.len() as i64 + letters + upgrades.iter().map(number).sum::<i64>()
}

/// A civilization file of the mod's Data/Civilizations.
fn read_file(m: &Mod, value: &Arg) -> Done<Upgrades> {
    let wrong = "file is a file's name in the mod's Data/Civilizations";
    let name = value.text().filter(|n| !n.is_empty() && !n.contains(['\\', '/', ':'])).ok_or(wrong)?;
    let found = find_file(&m.directory, &format!("Data/Civilizations/{name}"));
    let bytes = found.and_then(|p| fs::read(p).ok()).ok_or_else(|| format!("{wrong}: there is no \"{name}\""))?;
    if bytes.starts_with(b"eedata") || bytes.first() == Some(&b'#') {
        let (_, keys) = ee_data::civ_text::civ_read(&bytes, name.as_bytes())
            .map_err(|e| String::from_utf8_lossy(&e).into_owned())?;
        return Ok(Upgrades::Keyed(keys.iter().map(|(key, _)| String::from_utf8_lossy(key).into_owned()).collect()));
    }
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let numbers = word(0).and_then(|length| {
        let at = 4 + length as usize;
        (0..word(at)? as usize).map(|i| word(at + 4 + 4 * i)).collect::<Option<Vec<u32>>>()
    });
    numbers.map(Upgrades::Numbered).ok_or_else(|| format!("\"{name}\" is no civilization file"))
}

// ---- the civilization builder's rules

struct Attribute {
    id: String,
    level: i64,
    name: i64,
    is_power: bool,
}

/// What civbuilder.yaml says of the upgrades: the levels' names, and the category of the special powers.
struct CivilizationRules {
    attributes: Vec<Attribute>,
    powers_id: String,
    added: AddedCategories,
}

impl AddedCategories {
    /// The level that gives the trait at that place among the declared.
    fn level_of(&self, place: usize) -> Option<i32> {
        let of = |c: &MadeCategory| Some(c.made.powers[c.traits.iter().position(|&at| at == place)?].level);
        self.0.iter().find_map(of)
    }
}

fn named_with_a_letter(key: &str, what: &str) -> Done<()> {
    let is_name = key.bytes().any(|c| c.is_ascii_alphanumeric()) && !key.contains('/');
    is_name.then_some(()).ok_or_else(|| format!("{what}: a name has a letter or a digit, and no \"/\""))
}

/// The id of a mod's category, or of a power of it, among the game's own ids.
fn builder_id(owner: &str, name: &str) -> String {
    let letter = |c: u8| match c {
        b'a'..=b'z' | b'0'..=b'9' | b'_' => (c as char).to_string(),
        _ => format!("{c:02x}"),
    };
    format!("mod_{}", tag_key(&format!("{owner}_{name}")).bytes().map(letter).collect::<String>())
}

impl Database {
    fn civilization_rules(&mut self, added: AddedCategories) -> Done<CivilizationRules> {
        let doc = &self.rules("civbuilder")?.node;
        let text = |n: &Node, key: &str| n.find(key.as_bytes()).map(|v| String::from_utf8_lossy(&v.text).into_owned());
        let number = |n: &Node, key: &str| text(n, key).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        let is_power = |a: &Node| {
            let applies = a.find(b"applies").filter(|l| l.kind == Kind::List).map_or(&[][..], |l| &l.items);
            applies.iter().any(|apply| text(apply, "stat").as_deref() == Some("power"))
        };
        let attribute = |a: &Node| Attribute {
            id: text(a, "id").unwrap_or_default(),
            level: number(a, "level"),
            name: number(a, "name"),
            is_power: is_power(a),
        };
        let attributes = doc.find(b"attributes").map_or(&[][..], |l| &l.items).iter().map(attribute).collect();
        let powers = doc.find(b"powers_category").and_then(|p| text(p, "id"));
        let powers_id = powers.unwrap_or_else(|| "special_powers".to_string());
        Ok(CivilizationRules { attributes, powers_id, added })
    }
}

impl CivilizationRules {
    /// The categories as the game numbers them: those with an index, then the special powers', then the mods'.
    fn categories(&self, t: &ModTable) -> Vec<Category> {
        let rows = (0..t.rows.len()).filter(|&i| t.number(i, "mIndex") > 0).map(CategoryOf::Row);
        let added = (0..self.added.0.len()).map(CategoryOf::Added);
        let all = rows.chain([CategoryOf::Powers]).chain(added);
        all.enumerate().map(|(place, of)| Category { place, of }).collect()
    }

    fn category(&self, t: &ModTable, is: impl Fn(&ModTable, CategoryOf) -> bool) -> Option<Category> {
        self.categories(t).into_iter().find(|c| is(t, c.of))
    }

    /// The category's level that `is` tells, when the category has it.
    fn upgrade(&self, t: &ModTable, category: Category, is: impl Fn(&Attribute) -> bool) -> Option<Upgrade> {
        let levels = t.find_name("mLevels").map(|(at, _)| at)?;
        let has = |a: &&Attribute| match category.of {
            CategoryOf::Row(row) => {
                matches!(t.get(row, levels, 2 * (a.level - 1) as usize), Ok(Value::Number(v)) if v != 0.0)
            }
            CategoryOf::Powers => a.is_power,
            CategoryOf::Added(at) => self.added.0[at].made.powers.iter().any(|p| p.id == a.id),
        };
        let found = self.attributes.iter().filter(|a| a.level > 0 && is(a)).find(has)?;
        Some(Upgrade { category, attribute: found.id.clone(), level: found.level })
    }
}
