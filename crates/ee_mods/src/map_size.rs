//! The map sizes that scripts add (`ee.map_size`): entries of gameoptions.yaml's `map_sizes`, after the game's own.

use crate::civilizations::{simulation_only, table};
use crate::emit::{next_id, plain, write_document, Texts};
use crate::manifest::Mod;
use crate::things::{Arg, Done, Key, Things};
use ee_data::node::{Bytes, Kind, Node};
use std::collections::BTreeSet;

/// The rules document with the sizes.
const DOCUMENT: &str = "gameoptions";
/// A size's least and most side, in tiles.
const SIDES: std::ops::RangeInclusive<f64> = 42.0..=500.0;

/// A map size a script added.
#[derive(Clone, Debug, PartialEq)]
pub struct MapSize {
    /// The mod's id: two mods may each have a size of one name.
    owner: String,
    name: String,
    /// The string that lists show.
    title: i64,
    tiles: i64,
}

impl Things {
    /// `ee.map_size("Enormous", { text = "map_size_enormous", width = 300, height = 300 })`
    pub fn add_map_size(&mut self, m: &Mod, name: &str, options: &Arg) -> Done<()> {
        let what = format!("ee.map_size(\"{name}\")");
        simulation_only(m, &what)?;
        let (mut text, mut width, mut height) = (None, None, None);
        for (key, value) in table(options, &format!("{what}: what the size is"))? {
            match (key, value) {
                (Key::Name(key), _) if key == "text" => {
                    text = Some(value.text().ok_or_else(|| format!("{what}: text is a string's key"))?);
                }
                (Key::Name(key), Arg::Number(side)) if key == "width" => width = Some(*side),
                (Key::Name(key), Arg::Number(side)) if key == "height" => height = Some(*side),
                _ => return Err(format!("{what}: a size has a text, a width and a height (whole numbers)")),
            }
        }
        let side = |side: Option<f64>| side.filter(|s| SIDES.contains(s) && s.fract() == 0.0).map(|s| s as i64);
        let (Some(width), Some(height)) = (side(width), side(height)) else {
            return Err(format!("{what}: its sides (width, height) are 42 to 500 tiles"));
        };
        if width != height {
            return Err(format!("{what}: {width} x {height}: this game's maps are square"));
        }
        if self.declared.map_sizes.iter().any(|s| s.owner.eq_ignore_ascii_case(&m.id) && s.name == name) {
            return Err(format!("{what}: the mod has a size of that name"));
        }
        // (a size without a text of its own shows its name)
        let title = text.and_then(|key| self.strings.find(&key));
        let title = title.or_else(|| self.strings.set(&format!("map size {} {name}", m.id), name, false));
        let title = title.ok_or_else(|| format!("{what}: no number is left for its name"))?;
        self.declared.map_sizes.push(MapSize { owner: m.id.clone(), name: name.to_string(), title, tiles: width });
        Ok(())
    }
}

/// Puts the sizes into gameoptions.yaml: into the text of it that `texts` has, else the game's own, `own`.
pub fn write(sizes: &[MapSize], own: Option<Node>, texts: &mut Texts) -> Result<(), String> {
    let told = |why: &str| format!("{DOCUMENT}.yaml: {why}");
    let changed = texts.get(DOCUMENT).map(|text| ee_data::text::parse_yaml(text));
    let mut doc = match changed {
        Some(doc) => doc.map_err(|_| told("the mods' text of it cannot be read"))?,
        None => own.ok_or_else(|| told("missing"))?,
    };
    let at = doc.keys.iter().position(|key| &key[..] == b"map_sizes").ok_or_else(|| told("no map_sizes"))?;
    let list = &mut doc.items[at].items;
    let number = |entry: &Node, key: &str| -> Option<i64> {
        std::str::from_utf8(&entry.find(key.as_bytes())?.text).ok()?.trim().parse().ok()
    };
    // the scripts have a part for each of the game's sizes: a new size takes the one of the next larger, or the largest
    let mut classes: Vec<(i64, i64)> =
        list.iter().filter_map(|e| Some((number(e, "tiles")?, number(e, "script_size")?))).collect();
    classes.sort();
    let mut used: BTreeSet<Bytes> = list.iter().filter_map(|e| Some(e.find(b"id")?.text.clone())).collect();
    for size in sizes {
        let class = classes.iter().find(|(tiles, _)| *tiles >= size.tiles).or(classes.last());
        let (_, class) = class.ok_or_else(|| told("no map size has tiles and a script_size"))?;
        let entry = [
            ("id", next_id(&size.name, "size", &mut used)),
            ("name", Bytes::from(size.title.to_string())),
            ("tiles", Bytes::from(size.tiles.to_string())),
            ("script_size", Bytes::from(class.to_string())),
        ];
        let keys: Vec<Bytes> = entry.iter().map(|(key, _)| Bytes::from_static(key.as_bytes())).collect();
        let items = entry.iter().map(|(_, text)| plain(text)).collect();
        list.push(Node { keys: keys.into(), items, ..Node::collection(Kind::Map, 0) });
    }
    texts.insert(DOCUMENT, write_document(&doc));
    Ok(())
}
