//! `ee.rules`: the rules documents (combat.yaml, gameoptions.yaml, civbuilder.yaml, civpowers.yaml,
//! aipersonalities.yaml) by the names of their keys. This is this game's own: OpenEE64 keeps these rules in its code.
//!
//! A script reads and writes the document's text. Each write is checked whole by the game's own reader
//! (`ee_data::rules::check_document`), so a script gets the error at its line, and what stays always loads.

use crate::civilizations::simulation_only;
use crate::database::{failure_text, Database};
use crate::emit::{keys_of, name_row, next_id};
use crate::manifest::Mod;
use crate::table::Value;
use crate::things::{whole_list, Arg, Done, Key, RowRef, Things};
use ee_data::generated::rules_gen::DOCUMENTS;
use ee_data::node::{Bytes, Kind, Node};
use ee_data::rules::check_document;
use ee_data::spec::table;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The keys whose value is a row's id, or a list of them: the document, the key and the table. An entry of a list goes
/// with the row it names (`emit`).
pub const REFERENCES: [(&str, &str, &str); 9] = [
    ("combat", "buildings", "dbobjects"),
    ("civbuilder", "power", "dbcivpowers"),
    ("civbuilder", "unit_set", "dbunitset"),
    ("civpowers", "power", "dbcivpowers"),
    ("civpowers", "tech", "dbtechtree"),
    ("civpowers", "if_researched", "dbtechtree"),
    ("civpowers", "sound", "dbsounds"),
    ("civpowers", "effect", "dbgfxeffects"),
    ("civpowers", "unit_type", "dbobjects"),
];
/// The first keys of every document, which say what it is.
const HEAD: [&[u8]; 2] = [b"eedata", b"format"];
/// The key whose number is a string's.
const STRING: &[u8] = b"name";

/// A map size's least and most side, in tiles.
const SIDES: std::ops::RangeInclusive<f64> = 42.0..=500.0;

/// One of the documents as the scripts have left it.
#[derive(Clone, Debug)]
pub struct Document {
    pub node: Node,
    pub changed: bool,
}

/// A step down a document.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    Key(Vec<u8>),
    /// An entry of a list by its id.
    Entry(Vec<u8>),
    /// A value of a list by its place, from 0.
    Place(usize),
}

/// A place in the documents: `ee.rules` itself has no document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RulePath {
    document: Option<&'static str>,
    steps: Vec<Step>,
}

pub enum Got {
    Nil,
    Bool(bool),
    Value(Value),
    Path(RulePath),
}

/// What tells an entry of a list from the others: its id, or the power that it is of.
fn entry_id(entry: &Node) -> Option<&Bytes> {
    let id = entry.find(b"id").or_else(|| entry.find(b"power").filter(|_| entry.find(b"effects").is_some()))?;
    (id.kind == Kind::Scalar).then_some(&id.text)
}

fn entry_at(list: &Node, id: &[u8]) -> Option<usize> {
    list.items.iter().position(|e| entry_id(e).is_some_and(|i| i == id))
}

fn place_of(node: &Node, step: &Step) -> Option<usize> {
    match step {
        Step::Key(key) => node.keys.iter().position(|k| k == key),
        Step::Entry(id) => entry_at(node, id),
        Step::Place(at) => (*at < node.items.len()).then_some(*at),
    }
}

fn remove_key(map: &mut Node, at: usize) {
    map.items.remove(at);
    map.keys = map.keys.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, k)| k.clone()).collect();
}

fn set_key(map: &mut Node, key: &[u8], value: Node) {
    if let Some(at) = map.keys.iter().position(|k| k == key) {
        map.items[at] = value;
    } else {
        map.keys = map.keys.iter().cloned().chain([Bytes::copy_from_slice(key)]).collect();
        map.items.push(value);
    }
}

/// What a scalar says: a number, yes or no, or a text.
fn scalar(node: &Node) -> Got {
    let text = String::from_utf8_lossy(&node.text);
    let number = text.strip_prefix("0x").map_or_else(
        || text.parse::<f64>().ok().filter(|n| n.is_finite()),
        |hex| i64::from_str_radix(hex, 16).ok().map(|n| n as f64),
    );
    match (&*text, number) {
        ("true", _) => Got::Bool(true),
        ("false", _) => Got::Bool(false),
        (_, Some(n)) if !node.quoted => Got::Value(Value::Number(n)),
        _ => Got::Value(Value::Text(node.text.to_vec())),
    }
}

/// A text of a script as a scalar; quoted when a document would read it as something else.
fn text_node(text: &[u8]) -> Node {
    let plain = text.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.')) && text != b"null";
    Node::scalar(Bytes::copy_from_slice(text), !plain || text.is_empty(), 0)
}

impl RulePath {
    fn down(&self, step: Step) -> RulePath {
        let steps = self.steps.iter().cloned().chain([step]).collect();
        RulePath { document: self.document, steps }
    }

    fn title(&self) -> String {
        let mut title = "ee.rules".to_string();
        if let Some(name) = self.document {
            title += &format!(".{name}");
        }
        for step in &self.steps {
            match step {
                Step::Key(name) | Step::Entry(name) => title += &format!(".{}", String::from_utf8_lossy(name)),
                Step::Place(at) => title += &format!("[{}]", at + 1),
            }
        }
        title
    }

    fn find<'a>(&self, document: &'a Node) -> Done<&'a Node> {
        let step = |node: &'a Node, step: &Step| Some(&node.items[place_of(node, step)?]);
        let found = self.steps.iter().try_fold(document, step);
        found.ok_or_else(|| format!("{}: a script took it out", self.title()))
    }

    fn find_mut<'a>(&self, document: &'a mut Node) -> Done<&'a mut Node> {
        let mut node = document;
        for step in &self.steps {
            let at = place_of(node, step).ok_or_else(|| format!("{}: a script took it out", self.title()))?;
            node = &mut node.items[at];
        }
        Ok(node)
    }

    /// The key that the values here are of: a list's own for what is in it.
    fn key(&self) -> &[u8] {
        self.steps.iter().rev().find_map(|s| if let Step::Key(key) = s { Some(&key[..]) } else { None }).unwrap_or(b"")
    }
}

impl Things {
    fn document(&mut self, path: &RulePath) -> Done<&'static str> {
        let name = path.document.ok_or_else(|| format!("ee.rules holds the documents: {}", DOCUMENTS.join(", ")))?;
        self.db.rules(name)?;
        Ok(name)
    }

    pub fn rule_get(&mut self, path: &RulePath, key: &Arg) -> Done<Got> {
        let title = path.title();
        if path.document.is_none() {
            let name = key.text().unwrap_or_default();
            let found = DOCUMENTS.iter().find(|d| **d == name);
            let found = found.ok_or_else(|| format!("there is no ee.rules.{name} (there is {})", DOCUMENTS.join(", ")));
            return Ok(Got::Path(RulePath { document: Some(found?), steps: Vec::new() }));
        }
        let name = self.document(path)?;
        let key = &self.rule_key(key)?;
        let node = path.find(&self.db.rules(name)?.node)?;
        let step = match (node.kind, key) {
            (Kind::Map, Arg::Text(key)) if node.find(key).is_some_and(|v| !v.is_missing()) => Step::Key(key.clone()),
            // (an entry of a list says only what it needs)
            (Kind::Map, Arg::Text(_)) if path.steps.iter().any(|s| !matches!(s, Step::Key(_))) => return Ok(Got::Nil),
            (Kind::Map, _) => {
                let keys = node.keys.iter().filter(|k| !HEAD.contains(&&***k)).map(|k| String::from_utf8_lossy(k));
                let keys: Vec<_> = keys.collect();
                return Err(format!("{title} does not say {} (it says {})", shown(key), keys.join(", ")));
            }
            (_, Arg::Number(n)) => {
                let at = (*n as usize).wrapping_sub(1);
                let Some(entry) = node.items.get(at).filter(|_| n.trunc() == *n) else { return Ok(Got::Nil) };
                entry_id(entry).map_or(Step::Place(at), |id| Step::Entry(id.to_vec()))
            }
            (_, Arg::Text(id)) if entry_at(node, id).is_some() => Step::Entry(id.clone()),
            _ => return Ok(Got::Nil),
        };
        let below = path.down(step);
        let value = below.find(&self.db.rules(name)?.node)?;
        if value.kind != Kind::Scalar {
            return Ok(Got::Path(below));
        }
        let got = scalar(value);
        Ok(match got {
            Got::Value(Value::Number(id)) if below.key() == STRING => match self.strings.key(id as i64) {
                Some(key) => Got::Value(Value::Text(key.as_bytes().to_vec())),
                None => got,
            },
            _ => got,
        })
    }

    pub fn rule_len(&mut self, path: &RulePath) -> Done<usize> {
        let name = self.document(path)?;
        let node = path.find(&self.db.rules(name)?.node)?;
        if node.kind == Kind::List {
            Ok(node.items.len())
        } else {
            Err(format!("{} is not a list", path.title()))
        }
    }

    /// Changes the document: the change stays when the game can read what it makes.
    fn change_document(&mut self, path: &RulePath, change: impl FnOnce(&mut Node) -> Done<()>) -> Done<()> {
        let name = self.document(path)?;
        let mut document = self.db.rules(name)?.node.clone();
        change(path.find_mut(&mut document)?)?;
        self.db.set_rules(name, document).map_err(|e| format!("{}: {e}", path.title()))
    }

    /// `ee.rules.combat.damage.minimum = 2`; nil takes a list's entry out, and gives a key its default.
    pub fn rule_set(&mut self, m: &Mod, path: &RulePath, key: &Arg, value: &Arg) -> Done<()> {
        simulation_only(m, &path.title())?;
        let name = self.document(path)?;
        let key = &self.rule_key(key)?;
        let node = path.find(&self.db.rules(name)?.node)?;
        let (count, is_list) = (node.items.len(), node.kind == Kind::List);
        let step = match key {
            Arg::Text(key) if !is_list && !HEAD.contains(&&**key) => Step::Key(key.clone()),
            Arg::Text(id) if entry_at(node, id).is_some() => Step::Entry(id.clone()),
            Arg::Number(n) if is_list && n.trunc() == *n && *n >= 1.0 && *n <= count as f64 + 1.0 => {
                Step::Place(*n as usize - 1)
            }
            _ => return Err(format!("{} has no {}", path.title(), shown(key))),
        };
        let below = path.down(step.clone());
        let value = if *value == Arg::Nil { None } else { Some(self.rule_value(&below, value)?) };
        self.change_document(path, |node| {
            let at = place_of(node, &step);
            match (value, step, at) {
                (Some(value), Step::Key(key), _) => set_key(node, &key, value),
                (Some(value), _, Some(at)) => node.items[at] = value,
                (Some(value), _, None) => node.items.push(value),
                (None, Step::Key(_), Some(at)) => remove_key(node, at),
                (None, _, Some(at)) => drop(node.items.remove(at)),
                (None, _, None) => {}
            }
            Ok(())
        })
    }

    /// `ee.rules.combat.damage { minimum = 2, ally_factor = 0.5 }`: several keys at once, and those of the parts below.
    pub fn rule_change(&mut self, m: &Mod, path: &RulePath, block: &Arg) -> Done<()> {
        simulation_only(m, &path.title())?;
        let name = self.document(path)?;
        let mut part = path.find(&self.db.rules(name)?.node)?.clone();
        self.merge(path, &mut part, block)?;
        self.change_document(path, |node| {
            *node = part;
            Ok(())
        })
    }

    fn merge(&mut self, path: &RulePath, part: &mut Node, block: &Arg) -> Done<()> {
        let title = path.title();
        let Arg::Table(entries) = block else { return Err(format!("{title}: a block is a table")) };
        if part.kind != Kind::Map {
            return Err(format!("{title} is a list: it is changed by its places, append() and remove()"));
        }
        for (key, value) in sorted(entries) {
            let key = key.filter(|k| !HEAD.contains(&k.as_bytes()));
            let key = key.ok_or_else(|| format!("{title}: a block has the names of its keys"))?;
            let below = path.down(Step::Key(key.as_bytes().to_vec()));
            let at = part.keys.iter().position(|k| k == key.as_bytes());
            match (at, value) {
                (Some(at), Arg::Table(_)) if part.items[at].kind == Kind::Map => {
                    self.merge(&below, &mut part.items[at], value)?;
                }
                _ => set_key(part, key.as_bytes(), self.rule_value(&below, value)?),
            }
        }
        Ok(())
    }

    /// `list:append(value)`
    pub fn rule_append(&mut self, m: &Mod, path: &RulePath, value: &Arg) -> Done<()> {
        let count = self.rule_len(path)?;
        self.rule_set(m, path, &Arg::Number(count as f64 + 1.0), value)
    }

    /// `list:remove("id")`, or a value of a list of values.
    pub fn rule_remove(&mut self, m: &Mod, path: &RulePath, value: &Arg) -> Done<()> {
        simulation_only(m, &path.title())?;
        self.rule_len(path)?;
        let wanted = self.rule_key(value)?;
        let wanted = self.rule_value(path, &wanted)?;
        self.change_document(path, |list| {
            let is = |e: &Node| match entry_id(e) {
                Some(id) => *id == wanted.text,
                None => e.kind == Kind::Scalar && e.text == wanted.text,
            };
            let at = list.items.iter().position(is);
            list.items.remove(at.ok_or_else(|| format!("{} has no {}", path.title(), shown(value)))?);
            Ok(())
        })
    }

    /// `ee.leave_out_maps { "Mars", ... }`: more of `ee.rules.gameoptions.maps_left_out`.
    pub fn leave_out_maps(&mut self, m: &Mod, maps: &Arg) -> Done<()> {
        simulation_only(m, "ee.leave_out_maps()")?;
        let names = if let Arg::Table(entries) = maps { whole_list(entries) } else { None };
        let names: Option<Vec<_>> = names.and_then(|n| n.into_iter().map(Arg::text).collect());
        let names = names.ok_or("ee.leave_out_maps { \"a random map's name\", ... }")?;
        let key = b"maps_left_out";
        let path = RulePath { document: Some("gameoptions"), steps: Vec::new() };
        self.change_document(&path, |options| {
            let mut left_out = options.find(key).filter(|l| l.kind == Kind::List).cloned();
            let list = left_out.get_or_insert_with(|| Node::collection(Kind::List, 0));
            for name in names {
                if !list.items.iter().any(|n| n.text.eq_ignore_ascii_case(name.as_bytes())) {
                    list.items.push(text_node(name.as_bytes()));
                }
            }
            set_key(options, key, left_out.unwrap_or_default());
            Ok(())
        })
    }

    /// `ee.map_size("Enormous", { text = "map_size_enormous", width = 300, height = 300 })`: one more of
    /// `ee.rules.gameoptions.map_sizes`.
    pub fn map_size(&mut self, m: &Mod, name: &str, options: &Arg) -> Done<()> {
        let what = format!("ee.map_size(\"{name}\")");
        simulation_only(m, &what)?;
        let (mut text, mut width, mut height) = (None, None, None);
        for (key, value) in crate::civilizations::table(options, &format!("{what}: what the size is"))? {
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
        let made = (m.id.to_ascii_lowercase(), name.to_string());
        if self.declared.map_sizes.contains(&made) {
            return Err(format!("{what}: the mod has a size of that name"));
        }
        // (a size without a text of its own shows its name)
        let title = text.and_then(|key| self.strings.find(&key));
        let title = title.or_else(|| self.strings.set(&format!("map size {} {name}", m.id), name, false));
        let title = title.ok_or_else(|| format!("{what}: no number is left for its name"))?;
        let steps = vec![Step::Key(b"map_sizes".to_vec())];
        self.change_document(&RulePath { document: Some("gameoptions"), steps }, |sizes| {
            let number = |entry: &Node, key: &[u8]| -> Option<i64> {
                std::str::from_utf8(&entry.find(key)?.text).ok()?.trim().parse().ok()
            };
            // the map scripts have a part for each of the game's sizes: a new size takes that of the next larger one,
            // or the largest's
            let parts = sizes.items.iter().filter_map(|e| Some((number(e, b"tiles")?, number(e, b"script_size")?)));
            let mut parts: Vec<_> = parts.collect();
            parts.sort();
            let part = parts.iter().find(|(tiles, _)| *tiles >= width).or(parts.last());
            let (_, part) = part.ok_or_else(|| format!("{what}: no map size is left that says its script_size"))?;
            let mut used = sizes.items.iter().filter_map(entry_id).cloned().collect();
            let mut entry = Node::collection(Kind::Map, 0);
            set_key(&mut entry, b"id", text_node(&next_id(name, "size", &mut used)));
            for (key, value) in [(STRING, title), (b"tiles", width), (b"script_size", *part)] {
                set_key(&mut entry, key, Node::scalar(value.to_string(), false, 0));
            }
            sizes.items.push(entry);
            Ok(())
        })?;
        self.declared.map_sizes.push(made);
        Ok(())
    }

    /// A script's value as the document's.
    fn rule_value(&mut self, path: &RulePath, value: &Arg) -> Done<Node> {
        let title = path.title();
        Ok(match value {
            Arg::Bool(b) => Node::scalar(if *b { "true" } else { "false" }, false, 0),
            Arg::Number(n) if n.is_finite() => Node::scalar(n.to_string(), false, 0),
            Arg::Text(key) if path.key() == STRING => {
                let key = String::from_utf8_lossy(key);
                let id = self.strings.find(&key).ok_or_else(|| format!("{title}: there is no string \"{key}\""))?;
                Node::scalar(id.to_string(), false, 0)
            }
            Arg::Text(text) => text_node(text),
            Arg::Row(row) => Node::scalar(self.rule_reference(path, *row)?, false, 0),
            Arg::Table(entries) => match whole_list(entries) {
                Some(values) => {
                    let mut list = Node::collection(Kind::List, 0);
                    for (at, value) in values.into_iter().enumerate() {
                        list.items.push(self.rule_value(&path.down(Step::Place(at)), value)?);
                    }
                    list
                }
                None => {
                    let mut map = Node::collection(Kind::Map, 0);
                    for (key, value) in sorted(entries) {
                        let key = key.ok_or_else(|| format!("{title}: a table is a list, or has names alone"))?;
                        let below = path.down(Step::Key(key.as_bytes().to_vec()));
                        map.items.push(self.rule_value(&below, value)?);
                    }
                    let names = sorted(entries).into_iter().filter_map(|(key, _)| key);
                    map.keys = names.map(|n| Bytes::copy_from_slice(n.as_bytes())).collect::<Arc<[_]>>();
                    map
                }
            },
            _ => return Err(format!("{title}: it cannot be {}", shown(value))),
        })
    }

    /// The id of a row given for a key that names one.
    fn rule_reference(&mut self, path: &RulePath, row: RowRef) -> Done<Bytes> {
        let kind = row.kind.get();
        let is = |r: &(&str, &str, &str)| (path.document, r.1.as_bytes(), r.2) == (Some(r.0), path.key(), kind.table);
        if REFERENCES.iter().any(is) {
            self.row_id(row)
        } else {
            Err(format!("{}: it does not name a {}", path.title(), kind.word))
        }
    }

    fn row_id(&mut self, row: RowRef) -> Done<Bytes> {
        let t = self.table(row.kind)?;
        let at = t.find_serial(row.serial).ok_or("this row was removed")?;
        name_row(t, at).ok_or_else(|| "an empty row has no id".to_string())
    }

    /// A key as a script gives it: a row stands for its id.
    fn rule_key(&mut self, key: &Arg) -> Done<Arg> {
        Ok(if let Arg::Row(row) = key { Arg::Text(self.row_id(*row)?.to_vec()) } else { key.clone() })
    }
}

/// A value as an error shows it.
fn shown(value: &Arg) -> String {
    match value {
        Arg::Text(t) => format!("\"{}\"", String::from_utf8_lossy(t)),
        Arg::Number(n) => format!("[{n}]"),
        other => format!("a {}", other.type_name()),
    }
}

/// A table's entries by name, the id first: Lua's own order is no order to write a document in.
fn sorted(entries: &[(Key, Arg)]) -> Vec<(Option<&str>, &Arg)> {
    let mut entries: Vec<_> = entries
        .iter()
        .map(|(key, value)| (if let Key::Name(n) = key { Some(n.as_str()) } else { None }, value))
        .collect();
    entries.sort_by_key(|(key, _)| (*key != Some("id"), *key));
    entries
}

impl Database {
    /// One of the rules documents, as the scripts have left it.
    pub fn rules(&mut self, name: &'static str) -> Result<&mut Document, String> {
        if !self.rules.contains_key(name) {
            let node = self.document(name)?.ok_or_else(|| format!("{name}.yaml is not there"))?;
            self.rules.insert(name, Document { node, changed: false });
        }
        Ok(self.rules.get_mut(name).expect("just read"))
    }

    /// Adds an attribute that raises nothing to civbuilder.yaml: a mod's power (`civilizations`).
    pub fn add_attribute(&mut self, id: &str, level: i64, name: i64) -> Result<(), String> {
        let mut node = self.rules("civbuilder")?.node.clone();
        let mut entry = Node::collection(Kind::Map, 0);
        for (key, value) in [("id", id.to_string()), ("level", level.to_string()), ("name", name.to_string())] {
            set_key(&mut entry, key.as_bytes(), Node::scalar(value, false, 0));
        }
        let at = node.keys.iter().position(|k| k.as_ref() == b"attributes");
        node.items[at.ok_or("civbuilder.yaml has no attributes")?].items.push(entry);
        self.set_rules("civbuilder", node)
    }

    /// Takes a changed document, if the game can read it.
    fn set_rules(&mut self, name: &'static str, node: Node) -> Result<(), String> {
        let tables: BTreeSet<_> = REFERENCES.iter().filter(|r| r.0 == name).map(|r| r.2).collect();
        for of in tables {
            if let Some(ids) = self.ids_for_rules(of)? {
                self.checks.set_ids(table(of), ids);
            }
        }
        check_document(name, &node, &mut self.checks).map_err(|e| {
            // (the lines are the file's, where a script's own have none)
            let text = failure_text(&e);
            text.split_once(": ").map_or(text.clone(), |(_, why)| why.to_string())
        })?;
        self.rules.insert(name, Document { node, changed: true });
        Ok(())
    }

    /// The ids that a document may name of a table: those of its rows now, and of the rows a mod took out, whose
    /// entries go when the tables are written. None when no script has read the table: they are the game's.
    fn ids_for_rules(&mut self, name: &'static str) -> Result<Option<BTreeMap<i64, Bytes>>, String> {
        let base = self.ids(name)?;
        let Some(t) = self.tables.get(name) else { return Ok(None) };
        let mut ids = keys_of(t, false);
        let there: BTreeSet<Bytes> = ids.values().cloned().collect();
        let gone = base.ids.values().filter(|id| !there.contains(*id)).cloned();
        ids.extend((1 << 30..).zip(gone));
        Ok(Some(ids))
    }
}
